//! Step recorder: low-level mouse and keyboard hooks on their own thread report clicks and keys; a
//! worker thread turns them into steps:
//! - a click → screenshot (whole monitor or just the clicked window) + the UI Automation element,
//! - two quick clicks on the same spot → one double-click step,
//! - typing → attached to the step of the field it went into ("type … into …"); password fields
//!   are never recorded in clear text,
//! - shortcuts (Ctrl/Alt/Win + key) and special keys (Esc, F-keys, arrows …) → their own steps,
//!   repeated keys merged ("press Down 3×").
//!
//! Clicks and keys in Phosframe's own windows (the recorder bar) are ignored.
//!
//! Password safety is fail-closed: a field counts as secret when UI Automation says so, when the
//! query fails, when the field's name looks like a password / PIN, and in console windows
//! (ssh, sudo, `Read-Host` …), where UI Automation cannot tell. It is checked again for every
//! typed character, so a focus moved by the application (user name → password) is noticed.
//! Text of a secret field is never kept, not even in memory: only the number of characters.
//! Card numbers and IBANs in recorded text are masked.

use crate::{Element, Step};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow,
    GetMessageW, GetWindowTextW, GetWindowThreadProcessId, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WindowFromPoint,
};

#[derive(Clone, Debug)]
enum Ev {
    Click {
        x: i32,
        y: i32,
        right: bool,
        at: Instant,
    },
    Key {
        vk: u32,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        ch: Option<String>,
    },
}

static HOOK_TX: Mutex<Option<Sender<Ev>>> = Mutex::new(None);

fn send(ev: Ev) {
    if let Ok(g) = HOOK_TX.try_lock()
        && let Some(tx) = g.as_ref()
    {
        let _ = tx.send(ev);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && (wp.0 == WM_LBUTTONDOWN as usize || wp.0 == WM_RBUTTONDOWN as usize) {
        // SAFETY: for WH_MOUSE_LL lParam points to an MSLLHOOKSTRUCT.
        let m = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
        send(Ev::Click {
            x: m.pt.x,
            y: m.pt.y,
            right: wp.0 == WM_RBUTTONDOWN as usize,
            at: Instant::now(),
        });
    }
    // SAFETY: passing the event on unchanged.
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

fn down(vk: i32) -> bool {
    // SAFETY: no preconditions.
    unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

unsafe extern "system" fn key_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && (wp.0 == WM_KEYDOWN as usize || wp.0 == WM_SYSKEYDOWN as usize) {
        // SAFETY: for WH_KEYBOARD_LL lParam points to a KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let (ctrl, alt, shift) = (down(0x11), down(0x12), down(0x10));
        let win = down(0x5B) || down(0x5C);
        // the character this key produces with the foreground window's keyboard layout
        // (flag 4: do not change the keyboard state, so dead keys keep working for the user)
        let ch = {
            let mut state = [0u8; 256];
            if shift {
                state[0x10] = 0x80;
            }
            if ctrl {
                state[0x11] = 0x80;
            }
            if alt {
                state[0x12] = 0x80;
            }
            // SAFETY: plain queries; buffers are local.
            unsafe {
                if GetKeyState(0x14) & 1 != 0 {
                    state[0x14] = 1;
                }
                let tid = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let layout = GetKeyboardLayout(tid);
                let mut buf = [0u16; 8];
                let n = ToUnicodeEx(k.vkCode, k.scanCode, &state, &mut buf, 4, Some(layout));
                (n > 0)
                    .then(|| String::from_utf16_lossy(&buf[..n as usize]))
                    .filter(|s| s.chars().all(|c| !c.is_control()))
            }
        };
        send(Ev::Key {
            vk: k.vkCode,
            ctrl,
            alt,
            shift,
            win,
            ch,
        });
    }
    // SAFETY: passing the event on unchanged.
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// UIA control type ids → a stable slug the UI translates (`steps-kind-<slug>`).
pub fn control_kind(ct: i32) -> &'static str {
    match ct {
        50000 => "button",
        50002 => "checkbox",
        50003 => "combobox",
        50004 => "edit",
        50005 => "link",
        50007 => "listitem",
        50011 => "menuitem",
        50013 => "radio",
        50019 => "tab",
        50024 => "treeitem",
        50031 => "button", // split button
        50010 => "menu",
        50033 => "pane",
        50032 => "window",
        50020 => "text",
        50030 => "edit", // document
        _ => "element",
    }
}

fn uia() -> windows::core::Result<IUIAutomation> {
    // SAFETY: COM initialised for this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    }
}

fn window_info(root: HWND) -> (String, String, u32) {
    // SAFETY: plain queries on a window handle.
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(root, Some(&mut pid));
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(root, &mut buf);
        (
            exe_name(pid).unwrap_or_default(),
            String::from_utf16_lossy(&buf[..n.max(0) as usize]),
            pid,
        )
    }
}

/// Info about what is at a screen point (physical pixels): element, application, window title, pid.
pub fn probe(x: i32, y: i32) -> (Element, String, String, u32) {
    let pt = POINT { x, y };
    // SAFETY: plain Win32 queries.
    let root = unsafe { GetAncestor(WindowFromPoint(pt), GA_ROOT) };
    let (app, title, pid) = window_info(root);
    let element = (|| -> windows::core::Result<Element> {
        // SAFETY: COM call on a live automation object.
        let e = unsafe { uia()?.ElementFromPoint(pt)? };
        // SAFETY: as above.
        let (name, ct) = unsafe {
            (
                e.CurrentName().map(|b| b.to_string()).unwrap_or_default(),
                e.CurrentControlType().map(|c| c.0).unwrap_or(0),
            )
        };
        Ok(Element {
            name: name.trim().chars().take(120).collect(),
            control_type: ct,
        })
    })()
    .unwrap_or_default();
    (element, app, title, pid)
}

/// Window classes of consoles and terminals: what is typed there (passwords for ssh, sudo, git …)
/// cannot be told apart by UI Automation, so it always counts as secret.
const CONSOLE_CLASSES: [&str; 8] = [
    "ConsoleWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "PseudoConsoleWindow",
    "mintty",
    "PuTTY",
    "VirtualConsoleClass",
    "KiTTY",
    "Window Class", // Alacritty / WezTerm use generic class names: matched with the exe below
];
const TERMINAL_EXES: [&str; 8] = [
    "wt.exe",
    "windowsterminal.exe",
    "conhost.exe",
    "openconsole.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "mintty.exe",
    "putty.exe",
];

fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: plain query into a local buffer.
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// True for a console / terminal window.
pub fn is_console(class: &str, exe: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    (CONSOLE_CLASSES.contains(&class) && class != "Window Class")
        || TERMINAL_EXES.contains(&exe.as_str())
}

/// True when a field's name looks like a password, PIN or one-time code field.
pub fn looks_secret(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "password",
        "passwort",
        "kennwort",
        "jelszó",
        "jelszo",
        "passphrase",
        "passcode",
        "geheimzahl",
        "kennung",
        "secret",
        "titkos",
    ]
    .iter()
    .any(|w| n.contains(w))
        || n.split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "pin" | "otp" | "tan" | "cvv" | "cvc" | "2fa"))
}

/// The keyboard focus: element, whether it is a password field (fail-closed), application,
/// window title, pid.
fn focused() -> (Element, bool, String, String, u32) {
    // SAFETY: plain Win32 query.
    let root = unsafe { GetForegroundWindow() };
    let (app, title, pid) = window_info(root);
    let console = is_console(&class_name(root), &app);
    let (element, secret) = (|| -> windows::core::Result<(Element, bool)> {
        // SAFETY: COM calls on live automation objects.
        unsafe {
            let e = uia()?.GetFocusedElement()?;
            let name = e.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let ct = e.CurrentControlType().map(|c| c.0).unwrap_or(0);
            // fail-closed: when UI Automation cannot answer, the field counts as secret
            let secret =
                e.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(true) || looks_secret(&name);
            Ok((
                Element {
                    name: name.trim().chars().take(120).collect(),
                    control_type: ct,
                },
                secret,
            ))
        }
    })()
    .unwrap_or((Element::default(), true));
    (element, secret || console, app, title, pid)
}

fn exe_name(pid: u32) -> Option<String> {
    // SAFETY: handle is closed before returning.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut n,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        String::from_utf16_lossy(&buf[..n as usize])
            .rsplit('\\')
            .next()
            .map(str::to_owned)
    }
}

/// Screenshot of the monitor containing (x, y); returns the image and the point inside it.
pub fn shot_at(x: i32, y: i32) -> Result<(image::RgbaImage, (f32, f32)), String> {
    let m = xcap::Monitor::from_point(x, y).map_err(|e| e.to_string())?;
    let (mx, my) = (m.x().unwrap_or(0), m.y().unwrap_or(0));
    let img = m.capture_image().map_err(|e| e.to_string())?;
    Ok((img, ((x - mx) as f32, (y - my) as f32)))
}

/// Visible frame of a top-level window (physical pixels).
fn window_rect(root: HWND) -> Option<RECT> {
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    let mut r = RECT::default();
    // SAFETY: out-pointer of the right size.
    unsafe {
        DwmGetWindowAttribute(
            root,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?
    };
    (r.right - r.left > 50 && r.bottom - r.top > 30).then_some(r)
}

/// What a step picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop {
    /// The whole monitor.
    Screen,
    /// Only the window that was used.
    Window,
    /// A 1000×600 area around the click (zoomed in on what matters).
    AroundClick,
}

/// Screenshot for a step (falls back to the monitor for maximised/odd windows).
fn shot(
    x: i32,
    y: i32,
    crop: Crop,
    root: Option<HWND>,
) -> Result<(image::RgbaImage, (f32, f32)), String> {
    let m = xcap::Monitor::from_point(x, y).map_err(|e| e.to_string())?;
    let (mx, my) = (m.x().unwrap_or(0), m.y().unwrap_or(0));
    let img = m.capture_image().map_err(|e| e.to_string())?;
    if crop == Crop::AroundClick {
        let (cw, ch) = (1000.min(img.width()), 600.min(img.height()));
        let (lx, ly) = ((x - mx).max(0) as u32, (y - my).max(0) as u32);
        let x0 = lx.saturating_sub(cw / 2).min(img.width() - cw);
        let y0 = ly.saturating_sub(ch / 2).min(img.height() - ch);
        let part = image::imageops::crop_imm(&img, x0, y0, cw, ch).to_image();
        return Ok((
            part,
            ((x - mx) as f32 - x0 as f32, (y - my) as f32 - y0 as f32),
        ));
    }
    if crop == Crop::Window
        && let Some(r) = root.and_then(window_rect)
    {
        let x0 = (r.left - mx).max(0) as u32;
        let y0 = (r.top - my).max(0) as u32;
        let x1 = ((r.right - mx).max(0) as u32).min(img.width());
        let y1 = ((r.bottom - my).max(0) as u32).min(img.height());
        let covers_monitor =
            x1 - x0 >= img.width() * 95 / 100 && y1 - y0 >= img.height() * 90 / 100;
        if x1 > x0 + 50 && y1 > y0 + 30 && !covers_monitor {
            let part = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
            return Ok((
                part,
                ((x - mx) as f32 - x0 as f32, (y - my) as f32 - y0 as f32),
            ));
        }
    }
    Ok((img, ((x - mx) as f32, (y - my) as f32)))
}

/// One step for the point without a click (manual "add step").
pub fn step_at(x: i32, y: i32) -> Result<Step, String> {
    let (element, app, title, _) = probe(x, y);
    let (image, _) = shot_at(x, y)?;
    Ok(Step {
        image,
        element,
        app: label(&app, &title),
        window: title,
        time: now(),
        screen: Some((x, y)),
        ..Step::default()
    })
}

/// Local wall-clock time, HH:MM:SS.
pub fn now() -> String {
    // SAFETY: no preconditions.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
}

fn label(app: &str, title: &str) -> String {
    match (app.is_empty(), title.is_empty()) {
        (false, false) => format!("{app} – {title}"),
        (false, true) => app.to_owned(),
        _ => title.to_owned(),
    }
}

/// English key name (the UI translates the modifier words): "Ctrl+Shift+S", "Enter", "F5", "Down".
pub fn key_name(vk: u32) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "PrintScreen".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from).unwrap_or_default(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0xBB => "+".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        _ => format!("0x{vk:02X}"),
    }
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// Text typed into one field, not yet written into a step.
struct Typing {
    element: Element,
    secret: bool,
    /// Typed text; stays empty for secret fields and when typed text is not recorded.
    text: String,
    /// Number of characters typed.
    chars: u32,
    app: String,
    window: String,
    root: HWND,
}

struct Worker {
    shots: bool,
    crop: Crop,
    /// Record what is typed (else only the number of characters).
    typed_text: bool,
    own: u32,
    out: Sender<Result<Step, String>>,
    /// The last click, held back briefly: a second click may make it a double-click, typing may follow.
    pending: Option<(Step, Instant)>,
    typing: Option<Typing>,
    /// Last special key step (for "press Down 3×").
    repeat: Option<(Step, u32)>,
}

impl Worker {
    fn emit(&mut self, s: Step) -> bool {
        self.out.send(Ok(s)).is_ok()
    }

    fn flush_repeat(&mut self) -> bool {
        match self.repeat.take() {
            Some((mut s, n)) => {
                if n > 1 {
                    s.keys = format!("{}×{n}", s.keys);
                }
                self.emit(s)
            }
            None => true,
        }
    }

    /// Finishes typing: into the held-back click step when it went into that field, else its own step.
    fn flush_typing(&mut self, enter: bool) {
        let Some(t) = self.typing.take() else { return };
        if t.chars == 0 && !enter {
            return;
        }
        let text = if t.secret || !self.typed_text {
            String::new()
        } else {
            phosframe_vision::sensitive::mask_payment_data(&t.text).0
        };
        let hidden = if !t.secret && !self.typed_text {
            t.chars
        } else {
            0
        };
        if let Some((s, _)) = &mut self.pending
            && s.element == t.element
            && s.typed.is_empty()
            && s.typed_hidden == 0
        {
            s.typed = text;
            s.secret = t.secret;
            s.typed_hidden = hidden;
            s.enter = enter;
            return;
        }
        self.flush_pending();
        let (image, click) = if self.shots {
            // SAFETY: plain Win32 query.
            let center = window_rect(t.root)
                .map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2))
                .unwrap_or((0, 0));
            match shot(center.0, center.1, self.crop, Some(t.root)) {
                Ok((img, _)) => (img, None),
                Err(_) => (image::RgbaImage::new(1, 1), None),
            }
        } else {
            (image::RgbaImage::new(1, 1), None)
        };
        let s = Step {
            image,
            click,
            element: t.element,
            app: label(&t.app, &t.window),
            window: t.window,
            typed: text,
            secret: t.secret,
            typed_hidden: hidden,
            enter,
            time: now(),
            ..Step::default()
        };
        self.emit(s);
    }

    fn flush_pending(&mut self) -> bool {
        match self.pending.take() {
            Some((s, _)) => self.emit(s),
            None => true,
        }
    }

    fn click(&mut self, x: i32, y: i32, right: bool, at: Instant) -> bool {
        let (element, app, title, pid) = probe(x, y);
        if pid == self.own {
            return true; // our own recorder bar / main window
        }
        self.flush_typing(false);
        if !self.flush_repeat() {
            return false;
        }
        // second quick click on the same spot: double-click
        if let Some((s, t)) = &mut self.pending
            && !right
            && !s.right
            && at.duration_since(*t) < Duration::from_millis(500)
            && s.screen
                .is_some_and(|(px, py)| (px - x).abs() <= 6 && (py - y).abs() <= 6)
        {
            s.double = true;
            return true;
        }
        if !self.flush_pending() {
            return false;
        }
        let root = {
            // SAFETY: plain Win32 queries.
            unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
        };
        let (image, click) = if self.shots {
            match shot(x, y, self.crop, Some(root)) {
                Ok((img, c)) => (img, Some(c)),
                Err(e) => return self.out.send(Err(e)).is_ok(),
            }
        } else {
            (image::RgbaImage::new(1, 1), None)
        };
        let s = Step {
            image,
            click,
            element,
            app: label(&app, &title),
            window: title,
            right,
            time: now(),
            screen: Some((x, y)),
            ..Step::default()
        };
        self.pending = Some((s, at));
        true
    }

    fn key(
        &mut self,
        vk: u32,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        ch: Option<String>,
    ) -> bool {
        if is_modifier(vk) {
            return true;
        }
        let altgr = ctrl && alt && ch.is_some();
        let shortcut = (ctrl || alt || win) && !altgr;
        // typing: printable characters, Backspace inside a typing burst
        if !shortcut {
            if let Some(c) = &ch {
                // the focus is checked for every character: the application may move it on its own
                // (user name → password field) without a click, Tab or Enter
                let (element, secret, app, window, pid) = focused();
                if pid == self.own {
                    return true;
                }
                // SAFETY: plain Win32 query.
                let root = unsafe { GetForegroundWindow() };
                if self
                    .typing
                    .as_ref()
                    // the element's name may follow its value: compare window and control type only
                    // (a move to a secret field of the same type is caught by `secret` below)
                    .is_some_and(|t| {
                        t.root != root || t.element.control_type != element.control_type
                    })
                {
                    self.flush_typing(false);
                }
                if self.typing.is_none() {
                    if !self.flush_repeat() {
                        return false;
                    }
                    self.typing = Some(Typing {
                        element,
                        secret,
                        text: String::new(),
                        chars: 0,
                        app,
                        window,
                        root,
                    });
                }
                let keep = self.typed_text;
                if let Some(t) = &mut self.typing {
                    if secret && !t.secret {
                        t.secret = true;
                        t.text.clear();
                    }
                    t.chars += c.chars().count() as u32;
                    if keep && !t.secret {
                        t.text.push_str(c);
                    }
                }
                return true;
            }
            if vk == 0x08
                && let Some(t) = &mut self.typing
            {
                t.text.pop();
                t.chars = t.chars.saturating_sub(1);
                return true;
            }
            if vk == 0x0D && self.typing.is_some() {
                self.flush_typing(true);
                return true;
            }
            if vk == 0x09 && self.typing.is_some() {
                // Tab ends the field; the next typing goes into the next field
                self.flush_typing(false);
                return true;
            }
        }
        // a key step (shortcut or special key)
        // SAFETY: plain Win32 query.
        let root = unsafe { GetForegroundWindow() };
        let (app, title, pid) = window_info(root);
        if pid == self.own {
            return true;
        }
        self.flush_typing(false);
        let mut name = String::new();
        for (on, m) in [
            (ctrl, "Ctrl"),
            (alt, "Alt"),
            (shift && shortcut, "Shift"),
            (win, "Win"),
        ] {
            if on {
                name.push_str(m);
                name.push('+');
            }
        }
        name.push_str(&key_name(vk));
        if let Some((s, n)) = &mut self.repeat
            && s.keys == name
        {
            *n += 1;
            return true;
        }
        if !self.flush_repeat() || !self.flush_pending() {
            return false;
        }
        let image = if self.shots {
            let center = window_rect(root)
                .map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2))
                .unwrap_or((0, 0));
            shot(center.0, center.1, self.crop, Some(root))
                .map(|(i, _)| i)
                .unwrap_or_else(|_| image::RgbaImage::new(1, 1))
        } else {
            image::RgbaImage::new(1, 1)
        };
        let s = Step {
            image,
            app: label(&app, &title),
            window: title,
            keys: name,
            time: now(),
            ..Step::default()
        };
        self.repeat = Some((s, 1));
        true
    }

    /// Nothing happened for a while: release what is held back.
    fn idle(&mut self) -> bool {
        let old = self
            .pending
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(1500));
        if old && self.typing.is_none() {
            return self.flush_pending();
        }
        true
    }

    fn finish(&mut self) {
        self.flush_typing(false);
        self.flush_repeat();
        self.flush_pending();
    }
}

/// What a recorder records.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Take a screenshot for every step (off: only the actions are logged).
    pub screenshots: bool,
    pub crop: Crop,
    /// Watch the keyboard (typing, shortcuts). Off: only mouse clicks, no keyboard hook at all.
    pub keyboard: bool,
    /// Record what is typed into non-secret fields (off: only the number of characters).
    pub typed_text: bool,
}

pub struct Recorder {
    hook_thread: u32,
    pub paused: Arc<AtomicBool>,
    steps: Receiver<Result<Step, String>>,
    handles: Vec<std::thread::JoinHandle<()>>,
}

impl Recorder {
    pub fn start() -> Result<Self, String> {
        Self::start_with(true, Crop::Screen)
    }

    /// `screenshots: false` only logs the actions (used next to a video recording);
    /// `crop_window`: what the step pictures show.
    pub fn start_with(screenshots: bool, crop_window: Crop) -> Result<Self, String> {
        Self::start_opts(Options {
            screenshots,
            crop: crop_window,
            keyboard: true,
            typed_text: true,
        })
    }

    pub fn start_opts(o: Options) -> Result<Self, String> {
        let Options {
            screenshots,
            crop: crop_window,
            keyboard,
            typed_text,
        } = o;
        let (etx, erx) = channel::<Ev>();
        let (stx, srx) = channel();
        let paused = Arc::new(AtomicBool::new(false));
        let (idtx, idrx) = channel();
        *HOOK_TX.lock().map_err(|_| "hook lock")? = Some(etx);
        let hook = std::thread::Builder::new()
            .name("steps-hook".into())
            .spawn(move || {
                // SAFETY: the hooks are installed and removed on this thread, which pumps messages.
                unsafe {
                    let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0);
                    let k = if keyboard {
                        SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), None, 0)
                    } else {
                        Err(windows::core::Error::empty())
                    };
                    let _ = idtx.send(
                        m.as_ref()
                            .map(|_| GetCurrentThreadId())
                            .map_err(|e| e.to_string()),
                    );
                    let Ok(m) = m else { return };
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = UnhookWindowsHookEx(m);
                    if let Ok(k) = k {
                        let _ = UnhookWindowsHookEx(k);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let hook_thread = idrx.recv().map_err(|e| e.to_string())??;
        let p = paused.clone();
        let own = std::process::id();
        let worker = std::thread::Builder::new()
            .name("steps-worker".into())
            .spawn(move || {
                let mut w = Worker {
                    shots: screenshots,
                    crop: crop_window,
                    typed_text,
                    own,
                    out: stx,
                    pending: None,
                    typing: None,
                    repeat: None,
                };
                loop {
                    let ok = match erx.recv_timeout(Duration::from_millis(400)) {
                        Ok(_) if p.load(Ordering::Relaxed) => true,
                        Ok(Ev::Click { x, y, right, at }) => w.click(x, y, right, at),
                        Ok(Ev::Key {
                            vk,
                            ctrl,
                            alt,
                            shift,
                            win,
                            ch,
                        }) => w.key(vk, ctrl, alt, shift, win, ch),
                        Err(RecvTimeoutError::Timeout) => w.idle(),
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if !ok {
                        return;
                    }
                }
                w.finish();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            hook_thread,
            paused,
            steps: srx,
            handles: vec![hook, worker],
        })
    }

    /// Steps recorded since the last call (errors are logged and skipped).
    pub fn poll(&self) -> Vec<Step> {
        self.steps
            .try_iter()
            .filter_map(|r| r.map_err(|e| tracing::warn!("step capture: {e}")).ok())
            .collect()
    }

    /// Stops the hooks and returns the steps not yet polled (including held-back ones).
    pub fn stop(mut self) -> Vec<Step> {
        self.shutdown();
        self.poll()
    }

    fn shutdown(&mut self) {
        // SAFETY: posting WM_QUIT to the hook thread ends its message loop.
        unsafe {
            let _ = PostThreadMessageW(self.hook_thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Ok(mut g) = HOOK_TX.lock() {
            *g = None; // closes the event channel → the worker flushes and ends
        }
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if !self.handles.is_empty() {
            self.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names() {
        assert_eq!(key_name(0x53), "S");
        assert_eq!(key_name(0x74), "F5");
        assert_eq!(key_name(0x28), "Down");
        assert!(is_modifier(0xA2) && !is_modifier(0x41));
    }

    fn worker() -> (Worker, Receiver<Result<Step, String>>) {
        let (tx, rx) = channel();
        (
            Worker {
                shots: false,
                crop: Crop::Screen,
                typed_text: true,
                own: 0,
                out: tx,
                pending: None,
                typing: None,
                repeat: None,
            },
            rx,
        )
    }

    #[test]
    fn typing_goes_into_the_clicked_field_and_passwords_stay_secret() {
        let (mut w, rx) = worker();
        let field = Element {
            name: "Name".into(),
            control_type: 50004,
        };
        w.pending = Some((
            Step {
                element: field.clone(),
                ..Step::default()
            },
            Instant::now(),
        ));
        w.typing = Some(Typing {
            element: field.clone(),
            secret: false,
            text: "Anna".into(),
            chars: 4,
            app: String::new(),
            window: String::new(),
            root: HWND::default(),
        });
        w.flush_typing(true);
        w.finish();
        let s = rx.try_recv().unwrap().unwrap();
        assert_eq!((s.typed.as_str(), s.enter), ("Anna", true));
        // password: no text kept
        w.pending = Some((
            Step {
                element: field.clone(),
                ..Step::default()
            },
            Instant::now(),
        ));
        w.typing = Some(Typing {
            element: field,
            secret: true,
            text: String::new(),
            chars: 7,
            app: String::new(),
            window: String::new(),
            root: HWND::default(),
        });
        w.finish();
        let s = rx.try_recv().unwrap().unwrap();
        assert!(s.secret && s.typed.is_empty());
    }

    #[test]
    fn repeated_keys_are_merged() {
        let (mut w, rx) = worker();
        w.repeat = Some((
            Step {
                keys: "Down".into(),
                ..Step::default()
            },
            3,
        ));
        w.finish();
        assert_eq!(rx.try_recv().unwrap().unwrap().keys, "Down×3");
    }

    #[test]
    fn secret_detection_is_fail_closed() {
        for n in [
            "Password",
            "Kennwort:",
            "Jelszó",
            "PIN",
            "Enter OTP code",
            "TAN-Nummer",
            "CVV",
        ] {
            assert!(looks_secret(n), "{n}");
        }
        for n in [
            "Name",
            "Shipping address",
            "Spinner",
            "Tanár neve",
            "E-Mail",
        ] {
            assert!(!looks_secret(n), "{n}");
        }
        assert!(is_console("ConsoleWindowClass", "cmd.exe"));
        assert!(is_console(
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "WindowsTerminal.exe"
        ));
        assert!(is_console("Window Class", "alacritty.exe"));
        assert!(!is_console("Window Class", "notepad.exe"));
        assert!(!is_console("Notepad", "notepad.exe"));
    }

    #[test]
    fn typed_text_off_keeps_only_the_count_and_cards_are_masked() {
        let (mut w, rx) = worker();
        w.typing = Some(Typing {
            element: Element::default(),
            secret: false,
            text: "4111 1111 1111 1111".into(),
            chars: 19,
            app: String::new(),
            window: String::new(),
            root: HWND::default(),
        });
        w.finish();
        let s = rx.try_recv().unwrap().unwrap();
        assert!(
            !s.typed.contains("4111") && s.typed.contains('•'),
            "{}",
            s.typed
        );
        w.typed_text = false;
        w.typing = Some(Typing {
            element: Element::default(),
            secret: false,
            text: String::new(),
            chars: 5,
            app: String::new(),
            window: String::new(),
            root: HWND::default(),
        });
        w.finish();
        let s = rx.try_recv().unwrap().unwrap();
        assert_eq!((s.typed.as_str(), s.typed_hidden, s.secret), ("", 5, false));
    }
}
