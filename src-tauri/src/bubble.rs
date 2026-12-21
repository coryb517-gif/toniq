//! The TONIQ button that appears after you highlight text, so you don't need the hotkey.
//!
//! How it works on Windows:
//! 1. A low-level mouse hook watches left-button presses in every app.
//! 2. If you press over text (the mouse shows the text I-beam) and then drag or
//!    double-click, you probably selected something, so a small TONIQ button
//!    appears next to the mouse. It never takes focus, so your selection stays.
//! 3. Clicking the button is caught by the hook before it reaches any window, and
//!    runs the same check as the hotkey. Clicking anywhere else, or waiting a few
//!    seconds, hides it.

use std::sync::atomic::{AtomicBool, Ordering};

/// Turned on and off from Settings.
pub static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if !on {
        hide();
    }
}

#[cfg(windows)]
pub use platform::{hide, start};

#[cfg(not(windows))]
pub fn start(_app: &tauri::AppHandle) {}
#[cfg(not(windows))]
pub fn hide() {}

#[cfg(windows)]
mod platform {
    use super::ENABLED;
    use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::time::Duration;
    use tauri::{AppHandle, Manager};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorInfo, GetForegroundWindow, GetMessageW, GetSystemMetrics,
        GetWindowLongPtrW, GetWindowThreadProcessId, LoadCursorW, SetWindowLongPtrW, SetWindowPos,
        SetWindowsHookExW, ShowWindow, CURSORINFO, GWL_EXSTYLE, HWND_TOPMOST, IDC_IBEAM, MSG,
        MSLLHOOKSTRUCT, SM_CXDOUBLECLK, SM_CYDOUBLECLK, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
        SW_HIDE, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };

    /// How far the mouse must move while held down to count as a drag-select.
    const DRAG_PIXELS: i32 = 8;
    /// How long the button stays up if you ignore it.
    const SHOW_FOR: Duration = Duration::from_millis(3500);

    enum Event {
        /// Text was probably selected; the mouse was let go at this point.
        Selected(i32, i32),
        /// The TONIQ button was clicked.
        Clicked,
        /// The user clicked somewhere else.
        Dismiss,
    }

    /// Where the button is on screen while it is showing: left, top, right, bottom.
    static RECT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);
    static BUBBLE_HWND: AtomicIsize = AtomicIsize::new(0);
    /// Bumped every time the button shows or hides, so old auto-hide timers do nothing.
    static GENERATION: AtomicU64 = AtomicU64::new(0);
    static EVENTS: OnceLock<Mutex<mpsc::Sender<Event>>> = OnceLock::new();

    /// State only the hook thread touches.
    struct Press {
        x: i32,
        y: i32,
        over_text: bool,
        swallow_up: bool,
        last_up_time: u32,
        last_up: (i32, i32),
    }
    static PRESS: Mutex<Press> = Mutex::new(Press {
        x: 0,
        y: 0,
        over_text: false,
        swallow_up: false,
        last_up_time: 0,
        last_up: (0, 0),
    });
    static IBEAM: AtomicIsize = AtomicIsize::new(0);

    fn send(e: Event) {
        if let Some(tx) = EVENTS.get() {
            if let Ok(tx) = tx.lock() {
                let _ = tx.send(e);
            }
        }
    }

    fn cursor_is_ibeam() -> bool {
        let mut info = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            if GetCursorInfo(&mut info).is_err() {
                return false;
            }
        }
        let ibeam = IBEAM.load(Ordering::Relaxed);
        ibeam != 0 && info.hCursor.0 as isize == ibeam
    }

    fn foreground_is_ours() -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            pid == GetCurrentProcessId()
        }
    }

    unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            let POINT { x, y } = info.pt;
            let msg = wparam.0 as u32;
            let rect = RECT.lock().ok().and_then(|r| *r);

            if msg == WM_LBUTTONDOWN {
                if let Some((l, t, r, b)) = rect {
                    if x >= l && x < r && y >= t && y < b {
                        // A click on the TONIQ button: keep it from the window below,
                        // so focus and the selection stay where they are.
                        if let Ok(mut p) = PRESS.lock() {
                            p.swallow_up = true;
                        }
                        send(Event::Clicked);
                        return LRESULT(1);
                    }
                    send(Event::Dismiss);
                }
                if let Ok(mut p) = PRESS.lock() {
                    p.x = x;
                    p.y = y;
                    p.over_text = ENABLED.load(Ordering::Relaxed) && cursor_is_ibeam();
                }
            } else if msg == WM_LBUTTONUP {
                if let Ok(mut p) = PRESS.lock() {
                    if p.swallow_up {
                        p.swallow_up = false;
                        return LRESULT(1);
                    }
                    let dragged = (x - p.x).abs() >= DRAG_PIXELS || (y - p.y).abs() >= DRAG_PIXELS;
                    let double = info.time.wrapping_sub(p.last_up_time) <= GetDoubleClickTime()
                        && (x - p.last_up.0).abs() <= GetSystemMetrics(SM_CXDOUBLECLK)
                        && (y - p.last_up.1).abs() <= GetSystemMetrics(SM_CYDOUBLECLK);
                    if p.over_text && (dragged || double) {
                        send(Event::Selected(x, y));
                    }
                    p.last_up_time = info.time;
                    p.last_up = (x, y);
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    fn bubble_hwnd() -> HWND {
        HWND(BUBBLE_HWND.load(Ordering::Relaxed) as *mut core::ffi::c_void)
    }

    pub fn hide() {
        GENERATION.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut r) = RECT.lock() {
            if r.take().is_none() {
                return;
            }
        }
        let hwnd = bubble_hwnd();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    fn show_at(app: &AppHandle, x: i32, y: i32) {
        let hwnd = bubble_hwnd();
        if hwnd.0.is_null() {
            return;
        }
        let size = app
            .get_webview_window("bubble")
            .and_then(|w| w.outer_size().ok())
            .map(|s| (s.width as i32, s.height as i32))
            .unwrap_or((40, 40));
        // Just below and to the right of where the mouse was let go.
        let (left, top) = (x + 10, y + 14);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                left,
                top,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }
        if let Ok(mut r) = RECT.lock() {
            *r = Some((left, top, left + size.0, top + size.1));
        }
        let gen = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(SHOW_FOR);
            if GENERATION.load(Ordering::Relaxed) == gen {
                hide();
            }
        });
    }

    /// Prepare the button window and start watching the mouse.
    pub fn start(app: &AppHandle) {
        let Some(win) = app.get_webview_window("bubble") else { return };
        let Ok(handle) = win.hwnd() else { return };
        let raw = handle.0 as isize;
        BUBBLE_HWND.store(raw, Ordering::Relaxed);
        let hwnd = bubble_hwnd();
        unsafe {
            // Never take focus and never show in Alt+Tab.
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as isize,
            );
            if let Ok(c) = LoadCursorW(None, IDC_IBEAM) {
                IBEAM.store(c.0 as isize, Ordering::Relaxed);
            }
        }

        let (tx, rx) = mpsc::channel::<Event>();
        let _ = EVENTS.set(Mutex::new(tx));

        // Worker: does the slow parts, so the hook itself always returns quickly.
        let worker_app = app.clone();
        std::thread::spawn(move || {
            for event in rx {
                match event {
                    Event::Selected(x, y) => {
                        // Let the other app finish selecting first.
                        std::thread::sleep(Duration::from_millis(60));
                        if ENABLED.load(Ordering::Relaxed) && !foreground_is_ours() {
                            show_at(&worker_app, x, y);
                        }
                    }
                    Event::Clicked => {
                        hide();
                        crate::on_hotkey(&worker_app);
                    }
                    Event::Dismiss => hide(),
                }
            }
        });

        // Hook thread: a low-level hook needs a thread with a message loop.
        std::thread::spawn(|| unsafe {
            if SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0).is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        });
    }
}
