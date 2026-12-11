//! Global hotkeys via `RegisterHotKey` on a dedicated message-loop thread.

use crate::shell::ShellEvent;
use eframe::egui;
use phosframe_config::{Hotkey, Hotkeys};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_APP, WM_HOTKEY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotAction {
    Region,
    Fullscreen,
    Window,
    RepeatLast,
    Record,
    ColorPick,
    Compact,
}

impl HotAction {
    pub const ALL: [HotAction; 7] = [
        HotAction::Region,
        HotAction::Fullscreen,
        HotAction::Window,
        HotAction::RepeatLast,
        HotAction::Record,
        HotAction::ColorPick,
        HotAction::Compact,
    ];

    pub fn get(self, h: &Hotkeys) -> &Option<Hotkey> {
        match self {
            HotAction::Region => &h.region,
            HotAction::Fullscreen => &h.fullscreen,
            HotAction::Window => &h.window,
            HotAction::RepeatLast => &h.repeat_last,
            HotAction::Record => &h.record,
            HotAction::ColorPick => &h.color_pick,
            HotAction::Compact => &h.compact,
        }
    }

    pub fn get_mut(self, h: &mut Hotkeys) -> &mut Option<Hotkey> {
        match self {
            HotAction::Region => &mut h.region,
            HotAction::Fullscreen => &mut h.fullscreen,
            HotAction::Window => &mut h.window,
            HotAction::RepeatLast => &mut h.repeat_last,
            HotAction::Record => &mut h.record,
            HotAction::ColorPick => &mut h.color_pick,
            HotAction::Compact => &mut h.compact,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            HotAction::Region => "capture-region",
            HotAction::Fullscreen => "capture-fullscreen",
            HotAction::Window => "capture-window",
            HotAction::RepeatLast => "capture-repeat-last",
            HotAction::Record => "video-record-toggle",
            HotAction::ColorPick => "color-pick",
            HotAction::Compact => "bar-toggle",
        }
    }
}

/// Everything that should be registered: built-in actions + one optional key per preset.
#[derive(Clone, Default, PartialEq)]
pub struct Wanted {
    pub actions: Hotkeys,
    pub presets: Vec<Option<Hotkey>>,
}

pub fn enabled_actions(saved: &Hotkeys, features: &phosframe_config::Features) -> Hotkeys {
    let mut keys = saved.clone();
    if !features.compact_bar {
        keys.compact = None;
    }
    if !features.color_picker {
        keys.color_pick = None;
    }
    keys
}

const PRESET_BASE: i32 = 100;

/// Registration results by hotkey id: `false` = taken by another program.
type Status = Vec<(i32, bool)>;

pub struct HotkeyService {
    thread_id: u32,
    wanted: Arc<Mutex<Wanted>>,
    status: Arc<Mutex<Status>>,
}

const WM_RELOAD: u32 = WM_APP + 1;

fn mods(k: &Hotkey) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    if k.ctrl {
        m |= MOD_CONTROL;
    }
    if k.alt {
        m |= MOD_ALT;
    }
    if k.shift {
        m |= MOD_SHIFT;
    }
    if k.win {
        m |= MOD_WIN;
    }
    m
}

impl HotkeyService {
    pub fn start(initial: Wanted, tx: Sender<ShellEvent>, ctx: egui::Context) -> Option<Self> {
        let wanted = Arc::new(Mutex::new(initial));
        let status = Arc::new(Mutex::new(Status::new()));
        let (id_tx, id_rx) = std::sync::mpsc::channel();
        let (w, s) = (wanted.clone(), status.clone());
        std::thread::Builder::new()
            .name("hotkeys".into())
            .spawn(move || {
                // SAFETY: thread-local Win32 message loop; hotkeys are registered to this thread (hwnd = None).
                unsafe {
                    let _ = id_tx.send(GetCurrentThreadId());
                    let mut registered: Vec<i32> = vec![];
                    let register = |registered: &mut Vec<i32>| {
                        for id in registered.drain(..) {
                            let _ = UnregisterHotKey(None, id);
                        }
                        let want = w.lock().map(|g| g.clone()).unwrap_or_default();
                        let mut list: Vec<(i32, Hotkey)> = vec![];
                        for (i, a) in HotAction::ALL.iter().enumerate() {
                            if let Some(k) = a.get(&want.actions) {
                                list.push((i as i32 + 1, k.clone()));
                            }
                        }
                        for (i, k) in want.presets.iter().enumerate() {
                            if let Some(k) = k {
                                list.push((PRESET_BASE + i as i32, k.clone()));
                            }
                        }
                        let mut st = Status::new();
                        for (id, k) in list.into_iter().filter(|(_, k)| k.is_valid()) {
                            let ok =
                                RegisterHotKey(None, id, mods(&k), k.vk().unwrap_or(0)).is_ok();
                            if ok {
                                registered.push(id);
                            } else {
                                tracing::warn!("hotkey {} (id {id}) is taken", k.label());
                            }
                            st.push((id, ok));
                        }
                        if let Ok(mut g) = s.lock() {
                            *g = st;
                        }
                    };
                    register(&mut registered);
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        match msg.message {
                            WM_HOTKEY => {
                                let id = msg.wParam.0 as i32;
                                let ev = if id >= PRESET_BASE {
                                    Some(ShellEvent::PresetHotkey((id - PRESET_BASE) as usize))
                                } else {
                                    id.checked_sub(1)
                                        .and_then(|i| HotAction::ALL.get(i as usize))
                                        .map(|a| ShellEvent::Hotkey(*a))
                                };
                                if let Some(ev) = ev {
                                    tracing::info!("hotkey {ev:?}");
                                    let _ = tx.send(ev);
                                    ctx.request_repaint();
                                }
                            }
                            WM_RELOAD => register(&mut registered),
                            _ => {}
                        }
                    }
                }
            })
            .ok()?;
        let thread_id = id_rx.recv().ok()?;
        Some(Self {
            thread_id,
            wanted,
            status,
        })
    }

    pub fn reload(&self, want: Wanted) {
        if let Ok(mut g) = self.wanted.lock() {
            *g = want;
        }
        // SAFETY: posting to our own live thread.
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_RELOAD, WPARAM(0), LPARAM(0));
        }
    }

    fn status_by_id(&self, id: i32) -> Option<bool> {
        self.status
            .lock()
            .ok()
            .and_then(|s| s.iter().find(|(x, _)| *x == id).map(|(_, ok)| *ok))
    }

    pub fn status_of(&self, a: HotAction) -> Option<bool> {
        let id = HotAction::ALL
            .iter()
            .position(|x| *x == a)
            .map(|i| i as i32 + 1)?;
        self.status_by_id(id)
    }

    pub fn status_of_preset(&self, i: usize) -> Option<bool> {
        self.status_by_id(PRESET_BASE + i as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an isolated Windows desktop with a free shortcut"]
    fn disabled_feature_releases_the_registered_key() {
        let chord = Hotkey::new(true, true, true, "F24");
        let saved = Hotkeys {
            region: None,
            fullscreen: None,
            window: None,
            repeat_last: None,
            record: None,
            color_pick: Some(chord.clone()),
            compact: None,
        };
        let wanted = |on| Wanted {
            actions: enabled_actions(
                &saved,
                &phosframe_config::Features {
                    color_picker: on,
                    ..Default::default()
                },
            ),
            presets: vec![],
        };
        let (tx, _) = std::sync::mpsc::channel();
        let service = HotkeyService::start(wanted(true), tx, egui::Context::default()).unwrap();
        let wait = |status| {
            let start = std::time::Instant::now();
            while service.status_of(HotAction::ColorPick) != status {
                assert!(start.elapsed() < std::time::Duration::from_secs(3));
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        wait(Some(true));
        service.reload(wanted(false));
        wait(None);
        // SAFETY: this test thread owns id 47, independently of the service thread.
        unsafe { RegisterHotKey(None, 47, mods(&chord), chord.vk().unwrap()) }.unwrap();
        service.reload(wanted(true));
        wait(Some(false));
        unsafe { UnregisterHotKey(None, 47) }.unwrap();
        service.reload(wanted(true));
        wait(Some(true));
        service.reload(wanted(false));
        wait(None);
        unsafe {
            PostThreadMessageW(
                service.thread_id,
                windows::Win32::UI::WindowsAndMessaging::WM_QUIT,
                WPARAM(0),
                LPARAM(0),
            )
        }
        .unwrap();
    }

    #[test]
    fn filtering_preserves_stored_shortcuts() {
        let mut keys = Hotkeys::default();
        keys.compact = keys.region.clone();
        keys.color_pick = keys.region.clone();
        assert!(keys.region.is_some());
        let mut features = phosframe_config::Features {
            compact_bar: false,
            color_picker: false,
            ..Default::default()
        };
        let filtered = enabled_actions(&keys, &features);
        assert!(filtered.compact.is_none() && filtered.color_pick.is_none());
        features.compact_bar = true;
        features.color_picker = true;
        assert!(enabled_actions(&keys, &features) == keys);
    }
}
