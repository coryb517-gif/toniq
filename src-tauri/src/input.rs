//! Reading the user's selection from any app and pasting the fix back.
//!
//! How it works on Windows:
//! 1. Remember which window was in front when the hotkey fired.
//! 2. Wait for the user to let go of the hotkey keys.
//! 3. Save the clipboard, send Ctrl+C, read the copied text, then put the
//!    user's clipboard back the way it was.
//! 4. To apply a fix, bring the original window back to the front, put the
//!    new text on the clipboard, send Ctrl+V, then restore the clipboard.

use std::{
    thread,
    time::{Duration, Instant},
};

/// A window handle stored as a plain number so it can live in app state.
pub type WindowHandle = isize;

#[cfg(windows)]
mod platform {
    use super::*;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

    pub fn foreground() -> WindowHandle {
        unsafe { GetForegroundWindow().0 as isize }
    }

    pub fn focus(handle: WindowHandle) {
        if handle != 0 {
            unsafe {
                let _ = SetForegroundWindow(HWND(handle as *mut core::ffi::c_void));
            }
        }
    }

    fn is_down(vk: VIRTUAL_KEY) -> bool {
        unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Wait (briefly) until the hotkey keys are released, so our Ctrl+C is
    /// not read as something like Ctrl+Shift+C by the other app. The hotkey can
    /// be changed, so this checks every keyboard key, not just G.
    pub fn wait_for_keys_released() {
        let any_down = || {
            [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| is_down(*k))
                || (0x08u16..=0xFE).any(|vk| is_down(VIRTUAL_KEY(vk)))
        };
        let start = Instant::now();
        while any_down() && start.elapsed() < Duration::from_millis(900) {
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    /// Press Ctrl + a letter key (for example b'C' or b'V').
    pub fn ctrl_plus(letter: u8) {
        let vk = VIRTUAL_KEY(letter as u16);
        let inputs = [key(VK_CONTROL, false), key(vk, false), key(vk, true), key(VK_CONTROL, true)];
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    //! Placeholders so the project builds on other systems. TONIQ v0.1 is Windows only.
    use super::WindowHandle;
    pub fn foreground() -> WindowHandle {
        0
    }
    pub fn focus(_handle: WindowHandle) {}
    pub fn wait_for_keys_released() {}
    pub fn ctrl_plus(_letter: u8) {}
}

fn clipboard() -> Result<arboard::Clipboard, String> {
    arboard::Clipboard::new().map_err(|e| format!("Could not open the clipboard: {e}"))
}

fn restore(cb: &mut arboard::Clipboard, previous: Option<String>) {
    match previous {
        Some(text) => {
            let _ = cb.set_text(text);
        }
        None => {
            let _ = cb.clear();
        }
    }
}

/// Copy whatever is selected in the front window. Returns the window and the text
/// (empty text means nothing was selected).
pub fn capture_selection() -> Result<(WindowHandle, String), String> {
    let window = platform::foreground();
    platform::wait_for_keys_released();

    let mut cb = clipboard()?;
    let previous = cb.get_text().ok();
    let _ = cb.clear();

    platform::ctrl_plus(b'C');

    let start = Instant::now();
    let mut text = String::new();
    while start.elapsed() < Duration::from_millis(700) {
        thread::sleep(Duration::from_millis(30));
        if let Ok(t) = cb.get_text() {
            if !t.trim().is_empty() {
                text = t;
                break;
            }
        }
    }

    restore(&mut cb, previous);
    Ok((window, text))
}

/// Put the window back in front and paste the new text over the selection.
pub fn paste_into(window: WindowHandle, text: &str) -> Result<(), String> {
    platform::focus(window);
    thread::sleep(Duration::from_millis(150));

    let mut cb = clipboard()?;
    let previous = cb.get_text().ok();
    cb.set_text(text.to_string())
        .map_err(|e| format!("Could not put the text on the clipboard: {e}"))?;
    thread::sleep(Duration::from_millis(40));

    platform::ctrl_plus(b'V');

    // Give the other app time to read the clipboard before restoring it.
    thread::sleep(Duration::from_millis(400));
    restore(&mut cb, previous);
    Ok(())
}
