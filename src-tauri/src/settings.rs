//! User settings (a small JSON file) and the API key (Windows Credential Manager).

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

const KEYRING_SERVICE: &str = "toniq";
const KEYRING_USER: &str = "anthropic_api_key";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "general", "sales" or "service"
    pub mode: String,
    /// Fast model for checks
    pub check_model: String,
    /// Stronger model for rewrites
    pub rewrite_model: String,
    /// Global hotkey, for example "ctrl+shift+g"
    pub hotkey: String,
    /// Show the small TONIQ button after you highlight text
    pub selection_button: bool,
}

pub const DEFAULT_HOTKEY: &str = "ctrl+shift+g";

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "general".into(),
            check_model: "claude-haiku-5-5".into(),
            rewrite_model: "claude-sonnet-5-5".into(),
            hotkey: DEFAULT_HOTKEY.into(),
            selection_button: true,
        }
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Could not find the settings folder: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create the settings folder: {e}"))?;
    Ok(dir.join("settings.json"))
}

pub fn load(app: &AppHandle) -> Settings {
    settings_path(app)
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app)?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| format!("Could not save settings: {e}"))
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())
}

/// The API key comes from the OS credential store, or the ANTHROPIC_API_KEY
/// environment variable as a fallback for developers.
pub fn api_key() -> Option<String> {
    if let Ok(key) = entry().and_then(|e| e.get_password().map_err(|e| e.to_string())) {
        if !key.trim().is_empty() {
            return Some(key);
        }
    }
    std::env::var("ANTHROPIC_API_KEY").ok().filter(|k| !k.trim().is_empty())
}

pub fn set_api_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    let e = entry()?;
    if key.is_empty() {
        let _ = e.delete_credential();
        return Ok(());
    }
    e.set_password(key)
        .map_err(|e| format!("Could not save the key to Windows Credential Manager: {e}"))
}
