//! Settings (TOML), data locations and portable mode.
//!
//! Installed mode: settings in `%APPDATA%\Phosframe`, logs/recovery in `%LOCALAPPDATA%\Phosframe`,
//! captures in `Pictures\Phosframe`, videos in `Videos\Phosframe`.
//! Portable mode (a `portable.flag` file next to the exe): everything under `<exe dir>\Data`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// ASCII identifier used for folders and registry keys (the display name keeps the "ö").
pub const APP_ID: &str = "Phosframe";
pub const APP_NAME: &str = "Phosframe";
/// Folder name the program used before it was renamed from SlipTöff (1.9.8 and earlier).
pub const LEGACY_APP_ID: &str = "SlipToeff";

/// Copies the data folder of the old program name (`old`) to `new` when `new` does not exist yet.
/// The old folder is left untouched, so going back to SlipTöff loses nothing. Logs are not copied.
/// Returns whether anything was taken over.
pub fn adopt_legacy(old: &Path, new: &Path) -> bool {
    if new.exists() || !old.is_dir() {
        return false;
    }
    fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let ty = e.file_type()?;
            let target = to.join(e.file_name());
            if ty.is_dir() {
                if e.file_name() != "logs" {
                    copy_dir(&e.path(), &target)?;
                }
            } else if ty.is_file() {
                std::fs::copy(e.path(), &target)?;
            }
            // links and junctions are not followed
        }
        Ok(())
    }
    // copy into a temporary sibling first: a half-copied folder must not look like a finished one
    let tmp = new.with_extension("adopting");
    let _ = std::fs::remove_dir_all(&tmp);
    match copy_dir(old, &tmp).and_then(|()| std::fs::rename(&tmp, new)) {
        Ok(()) => true,
        Err(_) => {
            let _ = std::fs::remove_dir_all(&tmp);
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    /// OpenGL via glow: lowest memory use; falls back to wgpu if GL init fails.
    #[default]
    Auto,
    Gl,
    Wgpu,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    /// Where captures are saved automatically (the library store).
    pub captures: PathBuf,
    /// Where video recordings are saved.
    pub videos: PathBuf,
    /// Default target of "Export / Save as".
    pub exports: PathBuf,
}

impl Default for Folders {
    fn default() -> Self {
        let pics = dirs::picture_dir().unwrap_or_else(home);
        let vids = dirs::video_dir().unwrap_or_else(home);
        let docs = dirs::document_dir().unwrap_or_else(home);
        Self {
            captures: pics.join(APP_NAME),
            videos: vids.join(APP_NAME),
            exports: docs.join(APP_NAME),
        }
    }
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// A global shortcut: modifiers + one key name (see `KEY_NAMES`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: String,
}

/// Keys that can be bound, by their stable names.
pub const KEY_NAMES: &[&str] = &[
    "Print",
    "Pause",
    "ScrollLock",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
];

impl Hotkey {
    pub fn new(ctrl: bool, alt: bool, shift: bool, key: &str) -> Self {
        Self {
            ctrl,
            alt,
            shift,
            win: false,
            key: key.to_owned(),
        }
    }

    /// Windows virtual-key code of `key`, if it is a bindable key.
    pub fn vk(&self) -> Option<u32> {
        let k = self.key.as_str();
        Some(match k {
            "Print" => 0x2C,
            "Pause" => 0x13,
            "ScrollLock" => 0x91,
            "Insert" => 0x2D,
            "Home" => 0x24,
            "End" => 0x23,
            "PageUp" => 0x21,
            "PageDown" => 0x22,
            _ if k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase() => k.as_bytes()[0] as u32,
            _ if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => k.as_bytes()[0] as u32,
            _ => {
                let n: u32 = k.strip_prefix('F')?.parse().ok()?;
                if !(1..=24).contains(&n) {
                    return None;
                }
                0x6F + n
            }
        })
    }

    /// Letters and digits need a modifier, otherwise typing would trigger captures.
    pub fn is_valid(&self) -> bool {
        let needs_mod = self.key.len() == 1;
        self.vk().is_some() && (!needs_mod || self.ctrl || self.alt || self.win)
    }

    pub fn label(&self) -> String {
        let mut parts = vec![];
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.win {
            parts.push("Win");
        }
        parts.push(&self.key);
        parts.join("+")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub region: Option<Hotkey>,
    pub fullscreen: Option<Hotkey>,
    pub window: Option<Hotkey>,
    pub repeat_last: Option<Hotkey>,
    /// Start a region recording / stop the running one.
    pub record: Option<Hotkey>,
    /// Screen colour picker.
    pub color_pick: Option<Hotkey>,
    /// Compact bar on / off (main window ↔ thin bar).
    pub compact: Option<Hotkey>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            region: Some(Hotkey::new(false, false, false, "Print")),
            fullscreen: Some(Hotkey::new(true, false, false, "Print")),
            window: Some(Hotkey::new(false, false, true, "Print")),
            repeat_last: Some(Hotkey::new(true, false, true, "Print")),
            record: Some(Hotkey::new(true, false, true, "R")),
            color_pick: Some(Hotkey::new(true, true, false, "C")),
            compact: Some(Hotkey::new(true, true, false, "B")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureOptions {
    /// Save every capture as PNG into `folders.captures` right away.
    pub auto_save: bool,
    /// Copy every capture to the clipboard right away.
    pub copy_to_clipboard: bool,
    /// Draw the mouse pointer into full-screen and window captures.
    pub include_cursor: bool,
    /// Open the editor after a capture (otherwise stay in the background).
    pub open_editor: bool,
    /// Fixed selection size in pixels (`None` = free selection).
    pub fixed_size: Option<[u32; 2]>,
    /// Scrolling capture: Phosframe scrolls (true) or the user scrolls (false).
    pub scroll_auto: bool,
    pub scroll_horizontal: bool,
    /// After the capture: pin the picture to the screen.
    pub pin_after: bool,
    /// After the capture: recognised text to the clipboard (OCR).
    pub ocr_copy: bool,
    /// After the capture: look for QR codes and copy the first one.
    pub qr_after: bool,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            auto_save: true,
            copy_to_clipboard: false,
            include_cursor: false,
            open_editor: true,
            fixed_size: None,
            scroll_auto: true,
            scroll_horizontal: false,
            pin_after: false,
            ocr_copy: false,
            qr_after: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PresetMode {
    #[default]
    Region,
    Fullscreen,
    Window,
    RepeatLast,
    Menu,
}

/// A saved capture profile ("preset"): what to capture and what to do with the result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub mode: PresetMode,
    pub delay_s: u32,
    pub options: CaptureOptions,
    pub hotkey: Option<Hotkey>,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            name: String::new(),
            mode: PresetMode::Region,
            delay_s: 0,
            options: CaptureOptions::default(),
            hotkey: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` until the first run has detected the Windows language.
    pub language: Option<String>,
    pub theme: Theme,
    pub animations: bool,
    pub glow: bool,
    pub crt: bool,
    pub crt_intensity: f32,
    /// Icons as chunky AS/400-terminal pixel art instead of thin lines.
    pub pixel_icons: bool,
    pub ui_scale: f32,
    pub renderer: Renderer,
    /// Closing the main window keeps Phosframe running in the notification area.
    pub close_to_tray: bool,
    pub capture_delay_s: u32,
    pub folders: Folders,
    pub hotkeys: Hotkeys,
    pub capture: CaptureOptions,
    pub presets: Vec<Preset>,
    /// Always-on-top quick capture panel / compact bar is shown.
    pub floating_panel: bool,
    /// Compact bar and notification-area icon.
    pub bar: BarSettings,
    /// Saved annotation styles (quick styles): colour + stroke width.
    pub styles: Vec<QuickStyle>,
    pub video: VideoOptions,
    pub steps: StepsOptions,
    /// OCR language: "auto" (best of the installed hu/de/en packs) or "hu", "de", "en".
    pub ocr_lang: String,
    /// Optional features (each can be switched off) and naming rules.
    pub features: Features,
    /// Main window size and place at the last exit (logical points); `None`: fit the screen.
    pub window: Option<WindowGeom>,
}

/// Main window geometry (logical points, the outer frame).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WindowGeom {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub maximized: bool,
}

impl WindowGeom {
    /// Smallest main window: fits a 1366×768 screen at 125 % with the taskbar.
    pub const MIN: [f32; 2] = [900.0, 560.0];

    /// Size and place for a work area (`x, y, w, h` in points): the saved one if it is still on
    /// that area (at least a 120×60 corner of it), otherwise at most 1440×900 and 90 %, centred.
    pub fn fit(saved: Option<WindowGeom>, area: [f32; 4]) -> WindowGeom {
        let [ax, ay, aw, ah] = area;
        // at least the minimum, at most the work area (a smaller area wins)
        let clamp_size =
            |w: f32, h: f32| (w.max(Self::MIN[0]).min(aw), h.max(Self::MIN[1]).min(ah));
        let saved = saved
            .filter(|g| g.w.is_finite() && g.h.is_finite() && g.x.is_finite() && g.y.is_finite());
        if let Some(g) = saved {
            let visible_w = (g.x + g.w).min(ax + aw) - g.x.max(ax);
            let visible_h = (g.y + g.h).min(ay + ah) - g.y.max(ay);
            if visible_w >= 120.0 && visible_h >= 60.0 {
                let (w, h) = clamp_size(g.w, g.h);
                return WindowGeom { w, h, ..g };
            }
        }
        // the place is lost (or there is none): the saved size stays, only the place is centred
        let (w, h) = match saved {
            Some(g) if g.w > 0.0 && g.h > 0.0 => clamp_size(g.w, g.h),
            _ => clamp_size((aw * 0.9).min(1440.0), (ah * 0.9).min(900.0)),
        };
        WindowGeom {
            x: ax + (aw - w) / 2.0,
            y: ay + (ah - h) / 2.0,
            w,
            h,
            maximized: saved.is_some_and(|g| g.maximized),
        }
    }
}

/// Switchable features. Defaults: on, except the ones that change the desktop or the video.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Features {
    /// Ctrl+V outside the editor opens the clipboard picture for editing.
    pub open_clipboard: bool,
    pub color_picker: bool,
    pub qr: bool,
    pub pin: bool,
    /// Floating thumbnail after a capture (copy · save · edit · pin · drag out).
    pub quick_overlay: bool,
    /// Tone-map HDR monitors to SDR so captures are not washed out.
    pub hdr: bool,
    /// Hide the desktop icons while capturing / recording.
    pub hide_desktop: bool,
    pub ruler: bool,
    /// Show pressed keys (Ctrl+C, Enter …) in screen recordings.
    pub keystrokes_video: bool,
    /// Fragmented MP4: a recording survives a crash or power loss.
    pub crash_safe_video: bool,
    /// Step pictures zoomed to the area around the click.
    pub step_zoom: bool,
    pub beautify: bool,
    /// Tip / warning / note blocks under the steps of a guide.
    pub guide_tips: bool,
    /// Joining several guides into one manual (chapters and contents).
    pub guide_manual: bool,
    /// Exporting a guide as an animated GIF or a short MP4.
    pub guide_animation: bool,
    /// Pen, eraser, curved arrow, letter / Roman step numbers in the editor.
    pub drawing_tools: bool,
    /// "Discard last step" on the step recorder bar.
    pub discard_step: bool,
    /// Text typed during a step recording is written into the steps (off: only "type the text").
    /// Password fields, consoles and failed checks are never recorded either way.
    pub typed_text: bool,
    /// Click-by-click text file after a step recording and next to every video (video: clicks only).
    pub click_log: bool,
    /// Actions after a capture (pin, OCR text to the clipboard, QR scan) offered in the settings.
    pub after_capture: bool,
    /// Editor toolbar: the rarely used tools in a "…" menu (off: every tool in the row).
    pub editor_more_menu: bool,
    /// Step recorder: one "Export ▾" menu instead of a button per format.
    pub steps_export_menu: bool,
    /// Image viewer page; double-clicked pictures open in it.
    pub image_viewer: bool,
    /// Seconds per picture in the viewer's slideshow.
    pub viewer_slideshow_secs: f32,
    /// Compact bar: the main window folds into a thin always-on-top bar.
    pub compact_bar: bool,
    /// How the colour picker copies a colour: "hex" (#1E3A5F), "rgb" (rgb(30, 58, 95)) or
    /// "hsl" (hsl(214, 52%, 25%)).
    pub color_format: String,
    /// Pinned pictures can be made click-through (clicks go to the window below).
    pub pin_click_through: bool,
    /// Ruler on the capture overlay (M while selecting) – part of the ruler feature.
    pub overlay_ruler: bool,
    /// Reminder (with a button to Windows' "Do not disturb") on the Video and Step recorder pages
    /// while Windows shows notification banners. Windows offers no supported way to switch
    /// "Do not disturb" on from a program.
    pub mute_notifications: bool,
    /// File name of captures: {date} {time} {year} {month} {day} {hour} {minute} {second} {app} {kind} {counter}.
    pub name_template: String,
    /// Sub-folder of the capture folder (same placeholders; empty = none), e.g. "{year}-{month}" or "{app}".
    pub folder_template: String,
    /// Colours picked from the screen (newest first).
    pub color_history: Vec<String>,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            open_clipboard: true,
            color_picker: true,
            qr: true,
            pin: true,
            quick_overlay: true,
            hdr: true,
            hide_desktop: false,
            ruler: true,
            keystrokes_video: false,
            crash_safe_video: true,
            step_zoom: false,
            beautify: true,
            guide_tips: true,
            guide_manual: true,
            guide_animation: true,
            drawing_tools: true,
            discard_step: true,
            typed_text: true,
            click_log: true,
            after_capture: true,
            editor_more_menu: true,
            steps_export_menu: true,
            image_viewer: true,
            viewer_slideshow_secs: 4.0,
            compact_bar: true,
            color_format: "hex".into(),
            pin_click_through: true,
            overlay_ruler: true,
            mute_notifications: true,
            name_template: "Phosframe_{date}_{time}".into(),
            folder_template: String::new(),
            color_history: vec![],
        }
    }
}

/// File name from a template (see `Features::name_template`); characters Windows forbids become "_".
/// `/` or `\` in the template make sub-folders.
/// Compact bar: which buttons it shows (in order), layout, remembered place, tray clicks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarSettings {
    /// Button ids in their order (see `BAR_BUTTONS`).
    pub buttons: Vec<String>,
    pub vertical: bool,
    /// Position per monitor (monitor name, x, y in points).
    pub positions: Vec<(String, f32, f32)>,
    /// What clicking the notification-area icon does: "window", "bar", "region", "fullscreen",
    /// "color", "none".
    pub tray_left: String,
    pub tray_middle: String,
    pub tray_double: String,
    /// Named button sets ("profiles"); `buttons` is the active one's list.
    pub profiles: Vec<BarProfile>,
    /// Index of the active profile.
    pub active: usize,
    /// Faded while the mouse is not over it.
    pub fade: bool,
    /// Opacity while faded (0.2–1.0).
    pub idle_opacity: f32,
    /// Hidden while a full-screen program (game, presentation, video) is in front.
    pub hide_fullscreen: bool,
    /// Button size: 0 small, 1 medium, 2 large.
    pub size: u8,
    /// A short text under / next to every icon.
    pub labels: bool,
    /// A thumbnail of the last capture at the end of the bar (click: editor, drag: other program).
    pub last_shot: bool,
    /// Buttons under the taskbar preview of the main window (thumbnail toolbar).
    pub taskbar_buttons: bool,
    /// Which ones (up to 7, `BAR_BUTTONS` ids).
    pub thumb_buttons: Vec<String>,
    /// Capture modes as tasks in the jump list (right click on the taskbar button).
    pub jump_list: bool,
    /// Taskbar button: a dot while recording, progress while exporting.
    pub taskbar_state: bool,
}

/// A named set of bar buttons (e.g. "Pictures", "Video", "Documenting").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarProfile {
    pub name: String,
    pub buttons: Vec<String>,
}

impl BarSettings {
    /// Built-in profiles for a first start; `name` keys are translated by the app.
    pub fn default_profiles() -> Vec<BarProfile> {
        let p = |name: &str, b: &[&str]| BarProfile {
            name: name.to_owned(),
            buttons: b.iter().map(|s| s.to_string()).collect(),
        };
        vec![
            p(
                "bar-profile-pictures",
                &[
                    "region",
                    "fullscreen",
                    "window",
                    "repeat",
                    "color",
                    "clipboard",
                ],
            ),
            p(
                "bar-profile-video",
                &["video", "region", "fullscreen", "editor"],
            ),
            p(
                "bar-profile-docs",
                &["steps", "region", "window", "scroll", "library"],
            ),
        ]
    }

    /// Makes sure there are profiles and the active one holds `buttons` (settings from 1.6).
    pub fn normalise(&mut self) {
        if self.profiles.is_empty() {
            let mut ps = Self::default_profiles();
            ps[0].buttons = self.buttons.clone();
            self.profiles = ps;
            self.active = 0;
        }
        self.active = self.active.min(self.profiles.len() - 1);
        self.buttons = self.profiles[self.active].buttons.clone();
        // `nan` is valid TOML; clamp would keep it
        self.idle_opacity = if self.idle_opacity.is_finite() {
            self.idle_opacity.clamp(0.2, 1.0)
        } else {
            0.45
        };
        self.size = self.size.min(2);
    }
}

/// Every button the compact bar can show.
pub const BAR_BUTTONS: [&str; 13] = [
    "region",
    "fullscreen",
    "window",
    "repeat",
    "menu",
    "scroll",
    "video",
    "steps",
    "color",
    "clipboard",
    "editor",
    "library",
    "viewer",
];

/// Actions the notification-area icon can run on a click.
pub const TRAY_ACTIONS: [&str; 6] = ["window", "bar", "region", "fullscreen", "color", "none"];

impl Default for BarSettings {
    fn default() -> Self {
        Self {
            buttons: [
                "region",
                "fullscreen",
                "window",
                "repeat",
                "video",
                "steps",
                "color",
            ]
            .map(String::from)
            .to_vec(),
            vertical: false,
            positions: vec![],
            profiles: vec![],
            active: 0,
            fade: false,
            idle_opacity: 0.45,
            hide_fullscreen: true,
            size: 1,
            labels: false,
            last_shot: true,
            taskbar_buttons: true,
            thumb_buttons: ["region", "fullscreen", "window", "video", "steps"]
                .map(String::from)
                .to_vec(),
            jump_list: true,
            taskbar_state: true,
            tray_left: "window".into(),
            tray_middle: "region".into(),
            tray_double: "bar".into(),
        }
    }
}

/// A colour "#RRGGBB" written as `format` ("hex", "rgb", "hsl"; anything else: hex).
pub fn format_color(hex: &str, format: &str) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    match format {
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "hsl" => {
            let (rf, gf, bf) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
            let max = rf.max(gf).max(bf);
            let min = rf.min(gf).min(bf);
            let l = (max + min) / 2.0;
            let d = max - min;
            let (h, s) = if d == 0.0 {
                (0.0, 0.0)
            } else {
                let s = d / (1.0 - (2.0 * l - 1.0).abs());
                let h = if max == rf {
                    60.0 * (((gf - bf) / d).rem_euclid(6.0))
                } else if max == gf {
                    60.0 * ((bf - rf) / d + 2.0)
                } else {
                    60.0 * ((rf - gf) / d + 4.0)
                };
                (h, s)
            };
            format!(
                "hsl({}, {}%, {}%)",
                h.round() as u32 % 360,
                (s * 100.0).round() as u32,
                (l * 100.0).round() as u32
            )
        }
        _ => format!("#{:02X}{:02X}{:02X}", r, g, b),
    }
}

pub fn render_name(
    tpl: &str,
    t: (u16, u16, u16, u16, u16, u16),
    app: &str,
    kind: &str,
    counter: u32,
) -> String {
    let (y, mo, d, h, mi, s) = t;
    let clean = |v: &str| -> String {
        v.chars()
            .map(|c| {
                if r#"\/:*?"<>|"#.contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect::<String>()
            .trim()
            .to_owned()
    };
    let out = tpl
        .replace("{date}", &format!("{y:04}-{mo:02}-{d:02}"))
        .replace("{time}", &format!("{h:02}-{mi:02}-{s:02}"))
        .replace("{year}", &format!("{y:04}"))
        .replace("{month}", &format!("{mo:02}"))
        .replace("{day}", &format!("{d:02}"))
        .replace("{hour}", &format!("{h:02}"))
        .replace("{minute}", &format!("{mi:02}"))
        .replace("{second}", &format!("{s:02}"))
        .replace(
            "{app}",
            &clean(app.split(" – ").next().unwrap_or(app))
                .chars()
                .take(40)
                .collect::<String>(),
        )
        .replace("{kind}", &clean(kind))
        .replace("{counter}", &format!("{counter:03}"));
    let parts: Vec<String> = out
        .split(['/', '\\'])
        .map(clean)
        // Windows drops trailing dots and spaces, and reserves device names (CON, NUL, COM1 …)
        .map(|p| p.trim_end_matches(['.', ' ']).to_owned())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let stem = p
                .split('.')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.len() == 4
                    && stem.as_bytes()[3].is_ascii_digit());
            if reserved { format!("_{p}") } else { p }
        })
        .collect();
    let joined = parts.join("\\");
    if joined.is_empty() {
        "Phosframe".into()
    } else {
        joined
    }
}

/// Step recorder defaults: template and branding used for new guides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepsOptions {
    /// "classic", "compact" or "branded".
    pub template: String,
    pub company: String,
    pub color: [u8; 3],
    /// PNG/JPEG file of the company logo.
    pub logo: Option<PathBuf>,
    pub highlight_clicks: bool,
    /// Step pictures show only the window that was used (not the whole screen).
    pub crop_window: bool,
}

impl Default for StepsOptions {
    fn default() -> Self {
        Self {
            template: "classic".into(),
            company: String::new(),
            color: [0x0A, 0x8F, 0x3C],
            logo: None,
            highlight_clicks: true,
            crop_window: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VideoQuality {
    Low,
    #[default]
    Medium,
    High,
}

impl VideoQuality {
    /// Bits per pixel per frame for H.264 (roughly: low 0.05, medium 0.1, high 0.18).
    pub fn bitrate(self, w: u32, h: u32, fps: u32) -> u32 {
        let bpp = match self {
            VideoQuality::Low => 0.05,
            VideoQuality::Medium => 0.10,
            VideoQuality::High => 0.18,
        };
        ((w as f64 * h as f64 * fps as f64 * bpp) as u32).clamp(1_000_000, 80_000_000)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoOptions {
    pub fps: u32,
    pub quality: VideoQuality,
    pub hevc: bool,
    pub system_audio: bool,
    pub microphone: bool,
    pub show_cursor: bool,
    pub highlight_cursor: bool,
    pub click_rings: bool,
    /// Countdown before recording starts (seconds).
    pub countdown_s: u32,
    pub webcam: bool,
    pub webcam_device: usize,
    /// 0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right
    pub pip_corner: u8,
    pub pip_circle: bool,
    pub pip_size: f32,
    pub chroma_key: bool,
}

impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            fps: 30,
            quality: VideoQuality::Medium,
            hevc: false,
            system_audio: true,
            microphone: false,
            show_cursor: true,
            highlight_cursor: false,
            click_rings: true,
            countdown_s: 3,
            webcam: false,
            webcam_device: 0,
            pip_corner: 3,
            pip_circle: true,
            pip_size: 0.2,
            chroma_key: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuickStyle {
    pub rgba: [u8; 4],
    pub width: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            theme: Theme::Dark,
            animations: true,
            glow: true,
            crt: true,
            crt_intensity: 0.5,
            pixel_icons: false,
            ui_scale: 1.0,
            renderer: Renderer::Auto,
            close_to_tray: true,
            capture_delay_s: 0,
            folders: Folders::default(),
            hotkeys: Hotkeys::default(),
            capture: CaptureOptions::default(),
            presets: vec![],
            floating_panel: false,
            bar: BarSettings::default(),
            video: VideoOptions::default(),
            steps: StepsOptions::default(),
            ocr_lang: "auto".into(),
            features: Features::default(),
            window: None,
            styles: vec![
                QuickStyle {
                    rgba: [0xFF, 0x4D, 0x4D, 255],
                    width: 4.0,
                },
                QuickStyle {
                    rgba: [0x33, 0xFF, 0x66, 255],
                    width: 3.0,
                },
                QuickStyle {
                    rgba: [0xFF, 0xB0, 0x00, 255],
                    width: 6.0,
                },
            ],
        }
    }
}

impl Settings {
    /// Clamps values a hand-edited file could put out of range.
    pub fn sanitize(&mut self) {
        // the old name's default file name follows the rename; a template the user wrote stays
        if self.features.name_template == "SlipT\u{f6}ff_{date}_{time}" {
            self.features.name_template = Features::default().name_template;
        }
        self.crt_intensity = self.crt_intensity.clamp(0.1, 1.0);
        self.ui_scale = self.ui_scale.clamp(0.8, 1.6);
        self.capture_delay_s = self.capture_delay_s.min(60);
        for p in &mut self.presets {
            p.delay_s = p.delay_s.min(60);
        }
    }
}

/// Resolved storage locations for this run.
#[derive(Clone, Debug)]
pub struct Paths {
    pub portable: bool,
    pub settings_file: PathBuf,
    pub logs: PathBuf,
    pub recovery: PathBuf,
    /// SQLite catalogue of the capture library.
    pub library_db: PathBuf,
}

impl Paths {
    pub fn resolve() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if let Some(dir) = exe_dir.filter(|d| d.join("portable.flag").exists()) {
            return Self::under(&dir.join("Data"), true);
        }
        let roaming = dirs::config_dir().unwrap_or_else(home).join(APP_ID);
        let local = dirs::data_local_dir().unwrap_or_else(home).join(APP_ID);
        // first start after the rename: take over the settings and library of SlipTöff
        if let Some(old) = dirs::config_dir().map(|d| d.join(LEGACY_APP_ID)) {
            adopt_legacy(&old, &roaming);
        }
        if let Some(old) = dirs::data_local_dir().map(|d| d.join(LEGACY_APP_ID)) {
            adopt_legacy(&old, &local);
        }
        Self {
            portable: false,
            settings_file: roaming.join("settings.toml"),
            logs: local.join("logs"),
            recovery: local.join("recovery"),
            library_db: local.join("library.db"),
        }
    }

    pub fn under(root: &Path, portable: bool) -> Self {
        Self {
            portable,
            settings_file: root.join("settings.toml"),
            logs: root.join("logs"),
            recovery: root.join("recovery"),
            library_db: root.join("library.db"),
        }
    }

    /// Portable mode keeps the default capture folders inside `Data` too.
    pub fn default_folders(&self) -> Folders {
        if self.portable {
            let root = self
                .settings_file
                .parent()
                .unwrap_or(Path::new("."))
                .to_path_buf();
            Folders {
                captures: root.join("Captures"),
                videos: root.join("Videos"),
                exports: root.join("Exports"),
            }
        } else {
            Folders::default()
        }
    }
}

#[derive(Debug)]
pub enum LoadOutcome {
    Loaded,
    FirstRun,
    /// The file existed but could not be parsed; it was renamed to `settings.toml.bad`.
    Recovered(String),
}

pub fn load(paths: &Paths) -> (Settings, LoadOutcome) {
    let defaults = || Settings {
        folders: paths.default_folders(),
        ..Settings::default()
    };
    match std::fs::read_to_string(&paths.settings_file) {
        Err(_) => (defaults(), LoadOutcome::FirstRun),
        Ok(text) => match toml::from_str::<Settings>(&text) {
            Ok(mut s) => {
                s.sanitize();
                // keys missing from the file default to the *mode-specific* folders (portable → Data\…)
                if let Ok(t) = toml::from_str::<toml::Table>(&text) {
                    let defaults = paths.default_folders();
                    let given = t.get("folders").and_then(|v| v.as_table());
                    let has = |k: &str| given.map(|g| g.contains_key(k)).unwrap_or(false);
                    if !has("captures") {
                        s.folders.captures = defaults.captures.clone();
                    }
                    if !has("videos") {
                        s.folders.videos = defaults.videos.clone();
                    }
                    if !has("exports") {
                        s.folders.exports = defaults.exports;
                    }
                }
                (s, LoadOutcome::Loaded)
            }
            Err(e) => {
                let bad = paths.settings_file.with_extension("toml.bad");
                let _ = std::fs::rename(&paths.settings_file, &bad);
                tracing::warn!("settings file unreadable, moved to {}: {e}", bad.display());
                (defaults(), LoadOutcome::Recovered(e.to_string()))
            }
        },
    }
}

/// Atomic save: write a temp file next to the target, then rename over it.
pub fn save(paths: &Paths, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = paths.settings_file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = toml::to_string_pretty(settings).map_err(std::io::Error::other)?;
    let tmp = paths.settings_file.with_extension("toml.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &paths.settings_file)
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_fits_small_and_lost_screens() {
        // 1366×768 at 125 % with a 48 px taskbar: 1092.8 × 576 points
        let small = [0.0, 0.0, 1092.8, 576.0];
        let g = WindowGeom::fit(None, small);
        assert!(
            g.w <= 1092.8 && g.h <= 576.0 && g.x >= 0.0 && g.y >= 0.0,
            "{g:?}"
        );
        assert!(g.w >= WindowGeom::MIN[0] && g.h >= WindowGeom::MIN[1]);
        // a big screen: at most 1440×900, centred
        let g = WindowGeom::fit(None, [0.0, 0.0, 2048.0, 1112.0]);
        assert_eq!((g.w, g.h), (1440.0, 900.0));
        assert_eq!((g.x, g.y), (304.0, 106.0));
        // a saved place on a monitor that is gone: centred again, the size and the maximized
        // state kept
        let lost = WindowGeom {
            x: 3000.0,
            y: 100.0,
            w: 1200.0,
            h: 800.0,
            maximized: true,
        };
        let g = WindowGeom::fit(Some(lost), [0.0, 0.0, 2048.0, 1112.0]);
        assert_eq!((g.x, g.y, g.w, g.h), (424.0, 156.0, 1200.0, 800.0));
        assert!(g.maximized);
        // ... and on a smaller screen the saved size is clamped to it
        let g = WindowGeom::fit(Some(lost), small);
        assert_eq!((g.w, g.h), (1092.8, 576.0));
        // a saved place that is still visible is kept (size clamped to the area)
        let here = WindowGeom {
            x: 100.0,
            y: 50.0,
            w: 3000.0,
            h: 800.0,
            maximized: false,
        };
        let g = WindowGeom::fit(Some(here), [0.0, 0.0, 2048.0, 1112.0]);
        assert_eq!((g.x, g.y, g.w, g.h), (100.0, 50.0, 2048.0, 800.0));
        // garbage from a hand-edited file
        let bad = WindowGeom {
            x: f32::NAN,
            ..here
        };
        assert!(WindowGeom::fit(Some(bad), small).x.is_finite());
    }

    use super::*;

    #[test]
    fn old_default_file_name_follows_the_rename() {
        let mut s = Settings::default();
        s.features.name_template = "SlipT\u{f6}ff_{date}_{time}".into();
        s.sanitize();
        assert_eq!(s.features.name_template, "Phosframe_{date}_{time}");
        // a template the user wrote stays, even with the old name in it
        s.features.name_template = "SlipT\u{f6}ff_{app}_{counter}".into();
        s.sanitize();
        assert_eq!(s.features.name_template, "SlipT\u{f6}ff_{app}_{counter}");
    }

    #[test]
    fn legacy_data_is_copied_once_and_kept() {
        let root = temp_root("legacy");
        let (old, new) = (root.join("SlipToeff"), root.join("Phosframe"));
        std::fs::create_dir_all(old.join("logs")).unwrap();
        std::fs::create_dir_all(old.join("recovery")).unwrap();
        std::fs::write(old.join("settings.toml"), "lang = \"hu\"\n").unwrap();
        std::fs::write(old.join("recovery").join("a.bin"), b"x").unwrap();
        std::fs::write(old.join("logs").join("x.log"), b"log").unwrap();
        assert!(adopt_legacy(&old, &new));
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "lang = \"hu\"\n"
        );
        assert!(new.join("recovery").join("a.bin").exists());
        assert!(!new.join("logs").exists(), "logs stay behind");
        assert!(old.join("settings.toml").exists(), "the old folder is kept");
        // an existing new folder is never overwritten
        std::fs::write(old.join("settings.toml"), "lang = \"de\"\n").unwrap();
        assert!(!adopt_legacy(&old, &new));
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "lang = \"hu\"\n"
        );
        // nothing to take over
        assert!(!adopt_legacy(&root.join("missing"), &root.join("other")));
        assert!(!root.join("other").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn temp_root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phosframe-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn first_run_then_round_trip() {
        let root = temp_root("rt");
        let paths = Paths::under(&root, true);
        let (mut s, outcome) = load(&paths);
        assert!(matches!(outcome, LoadOutcome::FirstRun));
        assert_eq!(s.folders.captures, root.join("Captures"));
        s.language = Some("de".into());
        s.crt = false;
        s.folders.exports = PathBuf::from(r"D:\Export");
        save(&paths, &s).unwrap();
        let (back, outcome) = load(&paths);
        assert!(matches!(outcome, LoadOutcome::Loaded));
        assert_eq!(back, s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn portable_partial_file_keeps_folders_inside_data() {
        let root = temp_root("partial");
        let paths = Paths::under(&root, true);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            &paths.settings_file,
            "language = \"en\"\n[folders]\nvideos = 'D:\\V'\n",
        )
        .unwrap();
        let (s, _) = load(&paths);
        assert_eq!(s.folders.captures, root.join("Captures"));
        assert_eq!(s.folders.videos, PathBuf::from(r"D:\V"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn presets_round_trip() {
        let mut s = Settings::default();
        s.presets.push(Preset {
            name: "Doksi".into(),
            mode: PresetMode::Window,
            delay_s: 3,
            hotkey: Some(Hotkey::new(true, true, false, "F9")),
            ..Preset::default()
        });
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.presets, s.presets);
    }

    #[test]
    fn corrupt_file_is_set_aside_and_defaults_used() {
        let root = temp_root("bad");
        let paths = Paths::under(&root, true);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&paths.settings_file, "theme = [not toml").unwrap();
        let (s, outcome) = load(&paths);
        assert!(matches!(outcome, LoadOutcome::Recovered(_)));
        assert_eq!(s.theme, Theme::Dark);
        assert!(root.join("settings.toml.bad").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hotkeys_map_to_virtual_keys_and_reject_bare_letters() {
        assert_eq!(Hotkey::new(false, false, false, "Print").vk(), Some(0x2C));
        assert_eq!(Hotkey::new(true, false, false, "F12").vk(), Some(0x7B));
        assert_eq!(Hotkey::new(true, false, false, "S").vk(), Some(0x53));
        assert_eq!(Hotkey::new(true, false, false, "F25").vk(), None);
        assert!(!Hotkey::new(false, false, true, "S").is_valid());
        assert!(Hotkey::new(true, false, true, "S").is_valid());
        assert_eq!(
            Hotkey::new(true, false, true, "Print").label(),
            "Ctrl+Shift+Print"
        );
        for k in KEY_NAMES {
            assert!(Hotkey::new(true, false, false, k).vk().is_some(), "{k}");
        }
    }

    #[test]
    fn missing_keys_take_defaults_and_values_are_clamped() {
        let s: Settings = toml::from_str("ui_scale = 9.0\ncrt = false").unwrap();
        let mut s2 = s.clone();
        s2.sanitize();
        assert!(!s2.crt);
        assert_eq!(s2.ui_scale, 1.6);
        assert!(s2.animations);
    }

    #[test]
    fn bar_profiles_are_created_from_older_settings() {
        let mut b = BarSettings {
            buttons: vec!["video".into(), "region".into()],
            idle_opacity: 5.0,
            size: 9,
            ..BarSettings::default()
        };
        b.normalise();
        assert_eq!(b.profiles.len(), 3);
        assert_eq!(
            b.profiles[0].buttons,
            vec!["video", "region"],
            "1.6 buttons become the first profile"
        );
        assert_eq!((b.idle_opacity, b.size), (1.0, 2));
        b.active = 2;
        b.normalise();
        assert_eq!(b.buttons, b.profiles[2].buttons);
    }

    #[test]
    fn color_formats() {
        assert_eq!(format_color("#1E3A5F", "hex"), "#1E3A5F");
        assert_eq!(format_color("#1e3a5f", "rgb"), "rgb(30, 58, 95)");
        assert_eq!(format_color("#1E3A5F", "hsl"), "hsl(214, 52%, 25%)");
        assert_eq!(format_color("#FF0000", "hsl"), "hsl(0, 100%, 50%)");
        assert_eq!(format_color("#00FF00", "hsl"), "hsl(120, 100%, 50%)");
        assert_eq!(format_color("#0000FF", "hsl"), "hsl(240, 100%, 50%)");
        assert_eq!(format_color("#808080", "hsl"), "hsl(0, 0%, 50%)");
        assert_eq!(format_color("#FFFFFF", "hsl"), "hsl(0, 0%, 100%)");
    }

    #[test]
    fn name_templates() {
        let t = (2026, 12, 3, 9, 5, 7);
        // reserved device names and trailing dots (a "." or ".." folder is dropped altogether)
        assert_eq!(render_name("{kind}", t, "", "CON", 1), "_CON");
        assert_eq!(render_name("{app}/x", t, "nul.exe", "", 1), r"_nul.exe\x");
        assert_eq!(
            render_name("lpt1/com9x/a...", t, "", "", 1),
            r"_lpt1\com9x\a"
        );
        assert_eq!(render_name("../{kind}", t, "", "x", 1), "x");
        assert_eq!(
            render_name("Phosframe_{date}_{time}", t, "", "", 1),
            "Phosframe_2026-12-03_09-05-07"
        );
        assert_eq!(
            render_name(
                "{year}-{month}/{app}_{counter}",
                t,
                "EXCEL.EXE – Q4: Bericht",
                "",
                7
            ),
            "2026-12\\EXCEL.EXE_007"
        );
        assert_eq!(render_name("../{kind}", t, "", "a:b", 1), "a_b");
        assert_eq!(render_name("", t, "", "", 1), "Phosframe");
    }
}
