//! Keystrokes shown in screen recordings (Ctrl+C, Enter, F5 …). Only shortcuts and special keys are
//! shown – plain typing never appears in the video (it could be a password).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    KBDLLHOOKSTRUCT, MSG, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

pub type Shown = Arc<Mutex<VecDeque<(Instant, String)>>>;

static SINK: Mutex<Option<Shown>> = Mutex::new(None);

fn down(vk: i32) -> bool {
    // SAFETY: no preconditions.
    unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

fn special(vk: u32) -> Option<String> {
    Some(match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x1B => "Esc".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2D => "Ins".into(),
        0x2E => "Del".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => return None,
    })
}

fn base(vk: u32) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from),
        0x20 => Some("Space".into()),
        0xBB => Some("+".into()),
        0xBC => Some(",".into()),
        0xBD => Some("-".into()),
        0xBE => Some(".".into()),
        _ => special(vk),
    }
}

/// Label for a key press, or `None` for plain typing / modifiers alone.
pub fn label(vk: u32, ctrl: bool, alt: bool, shift: bool, win: bool) -> Option<String> {
    if matches!(vk, 0x10 | 0x11 | 0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return None;
    }
    if ctrl || alt || win {
        let mut s = String::new();
        for (on, m) in [(ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift"), (win, "Win")] {
            if on {
                s.push_str(m);
                s.push('+');
            }
        }
        s.push_str(&base(vk)?);
        return Some(s);
    }
    special(vk).map(|k| if shift { format!("Shift+{k}") } else { k })
}

/// True when Ctrl+Alt+key is AltGr typing a character (Hungarian AltGr+V = "@" …): that is text,
/// possibly part of a password, so it is never shown.
fn altgr_char(k: &KBDLLHOOKSTRUCT, shift: bool) -> bool {
    let mut state = [0u8; 256];
    state[0x11] = 0x80;
    state[0x12] = 0x80;
    if shift {
        state[0x10] = 0x80;
    }
    // SAFETY: plain queries; buffers are local. Flag 4: the keyboard state is not changed.
    unsafe {
        if GetKeyState(0x14) & 1 != 0 {
            state[0x14] = 1;
        }
        let tid = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let mut buf = [0u16; 8];
        let n = ToUnicodeEx(
            k.vkCode,
            k.scanCode,
            &state,
            &mut buf,
            4,
            Some(GetKeyboardLayout(tid)),
        );
        n > 0
            && String::from_utf16_lossy(&buf[..n as usize])
                .chars()
                .all(|c| !c.is_control())
    }
}

unsafe extern "system" fn proc_(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && (wp.0 == WM_KEYDOWN as usize || wp.0 == WM_SYSKEYDOWN as usize) {
        // SAFETY: for WH_KEYBOARD_LL lParam points to a KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let (ctrl, alt, shift) = (down(0x11), down(0x12), down(0x10));
        if !(ctrl && alt && altgr_char(k, shift))
            && let Some(l) = label(k.vkCode, ctrl, alt, shift, down(0x5B) || down(0x5C))
            && let Ok(g) = SINK.try_lock()
            && let Some(sink) = g.as_ref()
            && let Ok(mut q) = sink.lock()
        {
            q.push_back((Instant::now(), l));
            while q.len() > 4 {
                q.pop_front();
            }
        }
    }
    // SAFETY: event passed on unchanged.
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

pub struct KeyHook {
    thread: u32,
    handle: Option<std::thread::JoinHandle<()>>,
    pub shown: Shown,
}

impl KeyHook {
    pub fn start() -> Result<Self, String> {
        let shown: Shown = Default::default();
        *SINK.lock().map_err(|_| "key sink")? = Some(shown.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("video-keys".into())
            .spawn(move || {
                // SAFETY: hook installed and removed on this message-pumping thread.
                unsafe {
                    let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc_), None, 0);
                    let _ = tx.send(
                        h.as_ref()
                            .map(|_| GetCurrentThreadId())
                            .map_err(|e| e.to_string()),
                    );
                    let Ok(h) = h else { return };
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = UnhookWindowsHookEx(h);
                }
            })
            .map_err(|e| e.to_string())?;
        let thread = rx.recv().map_err(|e| e.to_string())??;
        Ok(Self {
            thread,
            handle: Some(handle),
            shown,
        })
    }

    /// The text to show now (keys pressed in the last 1.5 s, newest last).
    pub fn current(shown: &Shown) -> Option<String> {
        let q = shown.lock().ok()?;
        let recent: Vec<&str> = q
            .iter()
            .filter(|(t, _)| t.elapsed() < Duration::from_millis(1500))
            .map(|(_, s)| s.as_str())
            .collect();
        (!recent.is_empty()).then(|| recent.join("  "))
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        // SAFETY: ends the hook thread's message loop.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        if let Ok(mut g) = SINK.lock() {
            *g = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shortcuts_and_special_keys() {
        assert_eq!(
            label(0x43, true, false, false, false).as_deref(),
            Some("Ctrl+C")
        );
        assert_eq!(
            label(0x53, true, false, true, false).as_deref(),
            Some("Ctrl+Shift+S")
        );
        assert_eq!(
            label(0x0D, false, false, false, false).as_deref(),
            Some("Enter")
        );
        assert_eq!(
            label(0x74, false, false, false, false).as_deref(),
            Some("F5")
        );
        assert_eq!(
            label(0x41, false, false, false, false),
            None,
            "plain typing never shown"
        );
        assert_eq!(label(0x41, false, false, true, false), None);
        assert_eq!(
            label(0x11, true, false, false, false),
            None,
            "modifier alone"
        );
    }
}
