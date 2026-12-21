//! TONIQ by CDB Logic.
//! Highlight text in any Windows app, press Ctrl+Shift+G, and get grammar,
//! clarity and tone coaching from Claude. Press Enter to put the fix back.

mod claude;
mod input;
mod prompts;
mod settings;

use serde::Serialize;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;

pub const HOTKEY: &str = "ctrl+shift+g";
pub const HOTKEY_LABEL: &str = "Ctrl+Shift+G";

#[derive(Default)]
struct AppState {
    /// The window the user was typing in when they pressed the hotkey.
    target: Mutex<input::WindowHandle>,
    /// The latest selection, in case the popup asks for it after the event fired.
    pending: Mutex<Option<Selection>>,
    /// True while a copy is in progress, so a double press does nothing.
    busy: Mutex<bool>,
}

#[derive(Clone, Serialize)]
struct Selection {
    text: String,
    mode: String,
}

#[derive(Serialize)]
struct SettingsView {
    settings: settings::Settings,
    has_key: bool,
    hotkey: String,
    autostart: bool,
    max_chars: usize,
}

// ---------- commands the React UI can call ----------

#[tauri::command]
fn get_pending(state: State<'_, AppState>) -> Option<Selection> {
    state.pending.lock().ok().and_then(|p| p.clone())
}

#[tauri::command]
async fn check_text(app: AppHandle, text: String, mode: String) -> Result<claude::Report, String> {
    let key = settings::api_key().ok_or("Add your Claude API key in Settings first.")?;
    let s = settings::load(&app);
    claude::check(&key, &s.check_model, &mode, &text).await
}

#[tauri::command]
async fn rewrite_text(app: AppHandle, text: String, mode: String, style: String) -> Result<String, String> {
    let key = settings::api_key().ok_or("Add your Claude API key in Settings first.")?;
    let s = settings::load(&app);
    claude::rewrite(&key, &s.rewrite_model, &mode, &style, &text).await
}

#[tauri::command]
async fn apply_text(app: AppHandle, state: State<'_, AppState>, text: String) -> Result<(), String> {
    let target = *state.target.lock().map_err(|e| e.to_string())?;
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.hide();
    }
    tauri::async_runtime::spawn_blocking(move || input::paste_into(target, &text))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn close_popup(app: AppHandle) {
    if let Some(popup) = app.get_webview_window("popup") {
        let _ = popup.hide();
    }
}

#[tauri::command]
fn get_settings(app: AppHandle) -> SettingsView {
    SettingsView {
        settings: settings::load(&app),
        has_key: settings::api_key().is_some(),
        hotkey: HOTKEY_LABEL.into(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        max_chars: claude::MAX_CHARS,
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: settings::Settings) -> Result<(), String> {
    settings::save(&app, &settings)?;
    let _ = app.emit("toniq:mode", settings.mode.clone());
    Ok(())
}

#[tauri::command]
fn save_api_key(key: String) -> Result<bool, String> {
    settings::set_api_key(&key)?;
    Ok(settings::api_key().is_some())
}

#[tauri::command]
async fn test_api_key(app: AppHandle, key: Option<String>) -> Result<(), String> {
    let key = key
        .filter(|k| !k.trim().is_empty())
        .or_else(settings::api_key)
        .ok_or("Enter an API key first.")?;
    let s = settings::load(&app);
    claude::test_key(key.trim(), &s.check_model).await
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if enabled { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| format!("Could not change the start-up setting: {e}"))?;
    Ok(launcher.is_enabled().unwrap_or(enabled))
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    show_settings(&app);
}

// ---------- windows, tray and hotkey ----------

fn show_settings(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn show_popup(app: &AppHandle) {
    let Some(win) = app.get_webview_window("popup") else { return };

    // Open the popup next to the mouse, kept fully on screen.
    if let Ok(cursor) = win.cursor_position() {
        let size = win.outer_size().unwrap_or(PhysicalSize::new(460, 600));
        let mut x = cursor.x as i32 + 16;
        let mut y = cursor.y as i32 + 16;
        if let Ok(Some(monitor)) = win.monitor_from_point(cursor.x, cursor.y) {
            let pos = monitor.position();
            let area = monitor.size();
            let max_x = pos.x + area.width as i32 - size.width as i32 - 8;
            let max_y = pos.y + area.height as i32 - size.height as i32 - 56;
            x = x.min(max_x).max(pos.x + 8);
            y = y.min(max_y).max(pos.y + 8);
        }
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }

    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_focus();
}

fn on_hotkey(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        {
            let mut busy = match state.busy.lock() {
                Ok(b) => b,
                Err(_) => return,
            };
            if *busy {
                return;
            }
            *busy = true;
        }

        let (target, text) = input::capture_selection().unwrap_or((0, String::new()));
        if let Ok(mut busy) = state.busy.lock() {
            *busy = false;
        }

        let selection = Selection {
            text,
            mode: settings::load(&app).mode,
        };
        if let Ok(mut t) = state.target.lock() {
            *t = target;
        }
        if let Ok(mut p) = state.pending.lock() {
            *p = Some(selection.clone());
        }

        show_popup(&app);
        let _ = app.emit_to("popup", "toniq:selection", selection);
    });
}

fn set_mode(app: &AppHandle, mode: &str) {
    let mut s = settings::load(app);
    s.mode = mode.into();
    let _ = settings::save(app, &s);
    let _ = app.emit("toniq:mode", mode.to_string());
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let hint = MenuItem::with_id(app, "hint", format!("Highlight text, then press {HOTKEY_LABEL}"), false, None::<&str>)?;
    let general = MenuItem::with_id(app, "mode_general", "Mode: General", true, None::<&str>)?;
    let sales = MenuItem::with_id(app, "mode_sales", "Mode: Sales", true, None::<&str>)?;
    let service = MenuItem::with_id(app, "mode_service", "Mode: Service", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit TONIQ", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&hint, &sep1, &general, &sales, &service, &sep2, &settings_item, &quit],
    )?;

    let mut tray = TrayIconBuilder::with_id("toniq")
        .tooltip(format!("TONIQ: highlight text and press {HOTKEY_LABEL}"))
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "mode_general" => set_mode(app, "general"),
            "mode_sales" => set_mode(app, "sales"),
            "mode_service" => set_mode(app, "service"),
            "settings" => show_settings(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shortcuts = tauri_plugin_global_shortcut::Builder::new()
        .with_shortcuts([HOTKEY])
        .expect("invalid hotkey")
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                on_hotkey(app);
            }
        })
        .build();

    tauri::Builder::default()
        // A second launch just opens Settings in the running copy.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_settings(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(shortcuts)
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_pending,
            check_text,
            rewrite_text,
            apply_text,
            close_popup,
            get_settings,
            save_settings,
            save_api_key,
            test_api_key,
            set_autostart,
            open_settings
        ])
        // Closing a window only hides it. TONIQ keeps running in the tray.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            build_tray(app.handle())?;
            if settings::api_key().is_none() {
                show_settings(app.handle());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running TONIQ");
}
