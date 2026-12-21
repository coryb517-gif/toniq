//! Calls to the Claude Messages API. The key never leaves the Rust side.

use crate::prompts;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2023-06-01";
/// Longest text TONIQ will send in one check, to keep costs predictable.
pub const MAX_CHARS: usize = 6000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub original: String,
    pub suggestion: String,
    pub category: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScorePart {
    pub name: String,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub overall: u8,
    pub parts: Vec<ScorePart>,
    pub issues: Vec<Issue>,
    pub summary: String,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())
}

fn report_tool() -> Value {
    json!({
        "name": "report",
        "description": "Report the writing issues found in the user's text, plus scores.",
        "input_schema": {
            "type": "object",
            "properties": {
                "summary": {
                    "type": "string",
                    "description": "One short sentence on the overall state of the text."
                },
                "overall": { "type": "integer", "minimum": 0, "maximum": 100 },
                "parts": {
                    "type": "array",
                    "description": "The score parts named for this mode.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "value": { "type": "integer", "minimum": 0, "maximum": 100 }
                        },
                        "required": ["name", "value"]
                    }
                },
                "issues": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "original": { "type": "string", "description": "Exact text copied from the input." },
                            "suggestion": { "type": "string", "description": "Replacement for original." },
                            "category": { "type": "string", "enum": ["grammar", "clarity", "tone", "sales", "service"] },
                            "explanation": { "type": "string" }
                        },
                        "required": ["original", "suggestion", "category", "explanation"]
                    }
                }
            },
            "required": ["summary", "overall", "parts", "issues"]
        }
    })
}

async fn post(key: &str, body: Value) -> Result<Value, String> {
    let res = client()?
        .post(API_URL)
        .header("x-api-key", key)
        .header("anthropic-version", API_VERSION)
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Could not reach Claude. Check your internet connection. ({e})"))?;

    let status = res.status();
    let value: Value = res
        .json()
        .await
        .map_err(|e| format!("Claude sent a response TONIQ could not read. ({e})"))?;

    if !status.is_success() {
        let msg = value["error"]["message"].as_str().unwrap_or("Unknown error");
        return Err(match status.as_u16() {
            401 => "Your API key was rejected. Open Settings and check it.".into(),
            404 => format!("Model not found. Check the model names in Settings. ({msg})"),
            429 => "Rate limit or usage limit reached. Try again in a minute.".into(),
            529 | 503 => "Claude is busy right now. Try again in a moment.".into(),
            _ => format!("Claude returned an error ({status}): {msg}"),
        });
    }
    Ok(value)
}

fn clip(text: &str) -> Result<&str, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("No text was selected.".into());
    }
    if trimmed.chars().count() > MAX_CHARS {
        return Err(format!(
            "That selection is too long. TONIQ checks up to {MAX_CHARS} characters at a time."
        ));
    }
    Ok(trimmed)
}

pub async fn check(key: &str, model: &str, mode: &str, text: &str) -> Result<Report, String> {
    let text = clip(text)?;
    let body = json!({
        "model": model,
        "max_tokens": 2000,
        "system": prompts::for_mode(mode),
        "tools": [report_tool()],
        "tool_choice": { "type": "tool", "name": "report" },
        "messages": [{
            "role": "user",
            "content": format!("Review this text:\n\n<text>\n{text}\n</text>")
        }]
    });
    let value = post(key, body).await?;
    let input = value["content"]
        .as_array()
        .and_then(|blocks| blocks.iter().find(|b| b["type"] == "tool_use"))
        .map(|b| b["input"].clone())
        .ok_or("Claude did not return a report. Try again.")?;

    let mut report: Report = serde_json::from_value(input)
        .map_err(|e| format!("Claude's report was in an unexpected shape. ({e})"))?;

    // Build rule: never trust the model's positions. Keep only issues whose
    // original text really appears in the selection, and drop no-op fixes.
    report
        .issues
        .retain(|i| !i.original.is_empty() && text.contains(&i.original) && i.original != i.suggestion);
    Ok(report)
}

pub async fn rewrite(key: &str, model: &str, mode: &str, style: &str, text: &str) -> Result<String, String> {
    let text = clip(text)?;
    let body = json!({
        "model": model,
        "max_tokens": 2000,
        "system": prompts::rewrite(mode, style),
        "messages": [{
            "role": "user",
            "content": format!("Rewrite this text:\n\n<text>\n{text}\n</text>")
        }]
    });
    let value = post(key, body).await?;
    let out: String = value["content"]
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    let out = out.trim().to_string();
    if out.is_empty() {
        return Err("Claude returned an empty rewrite. Try again.".into());
    }
    Ok(out)
}

/// Cheapest possible call, used by the Test button in Settings.
pub async fn test_key(key: &str, model: &str) -> Result<(), String> {
    let body = json!({
        "model": model,
        "max_tokens": 5,
        "messages": [{ "role": "user", "content": "Reply with OK." }]
    });
    post(key, body).await.map(|_| ())
}
