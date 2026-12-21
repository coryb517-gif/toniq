import { invoke } from "@tauri-apps/api/core";

export type Mode = "general" | "sales" | "service";
export type Style = "direct" | "warm" | "short";

export interface Issue {
  original: string;
  suggestion: string;
  category: "grammar" | "clarity" | "tone" | "sales" | "service" | string;
  explanation: string;
}

export interface Report {
  overall: number;
  parts: { name: string; value: number }[];
  issues: Issue[];
  summary: string;
}

export interface Selection {
  text: string;
  mode: Mode;
}

export interface Settings {
  mode: Mode;
  check_model: string;
  rewrite_model: string;
  hotkey: string;
  selection_button: boolean;
}

export interface SettingsView {
  settings: Settings;
  has_key: boolean;
  hotkey: string;
  autostart: boolean;
  max_chars: number;
}

export const MODES: { id: Mode; label: string }[] = [
  { id: "general", label: "General" },
  { id: "sales", label: "Sales" },
  { id: "service", label: "Service" },
];

export const api = {
  getPending: () => invoke<Selection | null>("get_pending"),
  check: (text: string, mode: Mode) => invoke<Report>("check_text", { text, mode }),
  rewrite: (text: string, mode: Mode, style: Style) =>
    invoke<string>("rewrite_text", { text, mode, style }),
  apply: (text: string) => invoke<void>("apply_text", { text }),
  closePopup: () => invoke<void>("close_popup"),
  getSettings: () => invoke<SettingsView>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  saveApiKey: (key: string) => invoke<boolean>("save_api_key", { key }),
  testApiKey: (key?: string) => invoke<void>("test_api_key", { key: key ?? null }),
  setAutostart: (enabled: boolean) => invoke<boolean>("set_autostart", { enabled }),
  openSettings: () => invoke<void>("open_settings"),
  setHotkey: (hotkey: string) => invoke<string>("set_hotkey", { hotkey }),
};

/** Tauri returns command errors as plain strings. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Something went wrong.";
}

/** Replace the first exact match of `original` with `suggestion`. */
export function applyIssue(text: string, issue: Issue): string {
  const at = text.indexOf(issue.original);
  if (at < 0) return text;
  return text.slice(0, at) + issue.suggestion + text.slice(at + issue.original.length);
}

export function prettyPart(name: string): string {
  return name.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}
