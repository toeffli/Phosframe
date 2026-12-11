//! Prototype shell: custom title bar, navigation, pages, capture flow.

use crate::shell::{ShellEvent, Startup};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, ViewportCommand, pos2, vec2,
};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use fluent_bundle::FluentValue;
use image::RgbaImage;
use phosframe_capture::{self as capture, DesktopShot, MonitorInfo, PxRect, WindowInfo};
use phosframe_config::{CaptureOptions, Folders, Hotkeys, Preset, PresetMode, Renderer, Settings};
use phosframe_editor::{Doc, Tool};
use phosframe_i18n::{I18n, Lang};
use phosframe_ui::theme::{self, Palette, ThemeMode, bold, mono, radius, sans, space};
use phosframe_ui::widgets::{
    self, Anim, BtnKind, Icon, ascii_frame, button, chip, icon_button, lerp_color,
};
use std::path::PathBuf;
use std::sync::Arc;

mod bar;
mod capture_flow;
mod capture_page;
mod chrome;
mod design_page;
mod editor_page;
mod library_page;
mod pins;
mod popup;
mod send;
mod settings_page;
mod shell_events;
mod steps_page;
mod taskbar;
mod video_editor;
mod video_page;
mod viewer;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Capture,
    Editor,
    Library,
    Video,
    Steps,
    Viewer,
    Settings,
    Design,
}

impl Page {
    const MAIN: [Page; 6] = [
        Page::Capture,
        Page::Editor,
        Page::Viewer,
        Page::Library,
        Page::Video,
        Page::Steps,
    ];
    fn icon(self) -> Icon {
        match self {
            Page::Capture => Icon::Capture,
            Page::Editor => Icon::Editor,
            Page::Library => Icon::Library,
            Page::Video => Icon::Video,
            Page::Steps => Icon::Steps,
            Page::Viewer => Icon::Viewer,
            Page::Settings => Icon::Settings,
            Page::Design => Icon::Design,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Page::Capture => "nav-capture",
            Page::Editor => "nav-editor",
            Page::Library => "nav-library",
            Page::Video => "nav-video",
            Page::Steps => "nav-steps",
            Page::Viewer => "nav-viewer",
            Page::Settings => "nav-settings",
            Page::Design => "nav-design",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CapMode {
    Region,
    Fullscreen,
    /// From the window picker list.
    Window(u32),
    /// Hotkey: the window under the mouse pointer.
    WindowUnderCursor,
    /// Hotkey: the same desktop rectangle as the last region capture.
    RepeatLast,
    /// All open pop-up menus.
    Menu,
    /// Select a region/window, then scroll it and stitch the frames.
    Scroll,
    /// Select a region/window to record as video.
    VideoRegion,
    /// Screen colour picker: click copies the colour code.
    ColorPick,
}

/// Repeating (time-lapse) capture in progress.
struct Series {
    mode: CapMode,
    interval: Duration,
    /// `None` = until stopped.
    remaining: Option<u32>,
    next: Instant,
    taken: u32,
}

enum Flow {
    Idle,
    Countdown {
        mode: CapMode,
        until: Instant,
    },
    Hiding {
        mode: CapMode,
        at: Instant,
    },
    /// Frozen desktop shown full-screen while the user selects.
    /// `areas`: regions already collected with Ctrl (multi-area capture).
    Selecting {
        shot: Arc<DesktopShot>,
        tex: TextureHandle,
        start: Option<Pos2>,
        now: Option<Pos2>,
        areas: Vec<PxRect>,
        scroll: bool,
        video: bool,
        /// Colour picker instead of a capture.
        pick: bool,
    },
    /// Scrolling capture running on a worker thread.
    Scrolling {
        stop: Arc<std::sync::atomic::AtomicBool>,
        frames: u32,
        length: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdTab {
    Canvas,
    Props,
    Objects,
    History,
    CanvasOps,
}

/// Screen recording and the video editor.
struct VideoState {
    /// Threads finishing stopped recordings (MP4 finalised, parts joined): waited for on exit.
    stopping: Vec<std::thread::JoinHandle<()>>,
    video_note: Option<(String, f64)>,
    last_video_path: Option<PathBuf>,
    auto_stop_at: Option<Instant>,
    /// Video capture devices (names), enumerated once when the Video page is first shown.
    cameras: Vec<String>,
    cameras_loaded: bool,
    video_ed: Option<video_editor::VideoEditor>,
    slides: Vec<PathBuf>,
    slide_secs: f32,
    narration: Option<Vec<i16>>,
    narration_rec: Option<phosframe_video::audio::MicRecorder>,
    video_opts: phosframe_config::VideoOptions,
    /// Clicks during a video recording (for the click-by-click text file), and the recording start time.
    video_log: Option<(
        phosframe_steps::recorder::Recorder,
        Vec<phosframe_steps::Step>,
        String,
    )>,
    video_log_done: Option<(Vec<phosframe_steps::Step>, String)>,
}

/// Sending to other programs and the virtual printer.
struct ShareState {
    send_targets: Arc<send::Targets>,
    print_busy: bool,
    last_print_check: Instant,
    print_seen: Option<(u64, Option<std::time::SystemTime>)>,
    /// Jobs taken over earlier but not finished (crash, quit, failed page) were looked for:
    /// once per start, so a job that keeps failing is not retried every two seconds.
    print_resumed: bool,
    /// Virtual printer installed? (checked when the settings page is shown)
    printer_ok: Option<bool>,
    send_lookup_started: bool,
}

/// Scripted runs (test hooks, screenshots) and the design page demo widgets.
struct ScriptState {
    /// "pin-through" check: when to look which window is under the pin.
    pin_probe_at: Option<Instant>,
    /// "pin-menu" check: when to open the menu of a small pin (0) and when to look at it (1).
    pin_menu_at: Option<(u8, Instant)>,
    demo_toggle: bool,
    demo_text: String,
    demo_slider: f32,
    /// Scripted viewer check: stage and when it started.
    viewer_demo: Option<(u8, Instant)>,
    viewer_demo_start_idx: usize,
    auto_wait: bool,
    /// Scripted self-test action (PHOSFRAME_AUTOCAPTURE), started ~1 s after launch.
    pending_auto: Option<String>,
    /// Scripted visual checks: close at this time.
    auto_exit_at: Option<Instant>,
    /// Dev hook (env PHOSFRAME_SHOT): render, save a PNG of the window, exit. Used for visual regression checks.
    shot: Option<(String, Arc<std::sync::atomic::AtomicBool>, bool)>,
}

/// Library database, its page and thumbnail cache.
struct LibraryState {
    lib: Option<phosframe_library::Library>,
    /// Library thumbnails on the GPU: (texture, last frame used); the least recently used are dropped.
    lib_tex: std::collections::HashMap<i64, (TextureHandle, u64)>,
    /// Thumbnails that may still be decoded in this frame (keeps scrolling smooth).
    lib_decode_budget: usize,
    lib_ui: library_page::LibUi,
    lib_wake: Option<std::sync::mpsc::Sender<()>>,
    /// Auto-saved files waiting to be catalogued: path → (kind, application).
    pending_index: std::collections::HashMap<PathBuf, (&'static str, String)>,
}

/// Capture options, presets, series and the capture in progress.
struct CaptureState {
    /// Ruler on the capture overlay (M): start and end point, None = selecting as usual.
    measure: Option<(Option<Pos2>, Option<Pos2>)>,
    capture_seq: u32,
    cursor_snap: Option<capture::CursorImage>,
    capture_title: Option<String>,
    capture_origin: Option<(i32, i32)>,
    last_region: Option<PxRect>,
    presets: Vec<Preset>,
    preset_edit: Option<usize>,
    /// Options of the capture in progress when it came from a preset or a series.
    active_opts: Option<CaptureOptions>,
    pending_delay: Option<u32>,
    series: Option<Series>,
    series_cfg: (bool, u32, u32),
    delay: u32,
    capture_opts: CaptureOptions,
}

pub struct App {
    i18n: I18n,
    mode: ThemeMode,
    p: Palette,
    anim_on: bool,
    crt: bool,
    crt_intensity: f32,
    /// AS/400 pixel icons (Settings → Appearance).
    pixel_icons: bool,
    glow: bool,
    ui_scale: f32,
    page: Page,
    page_t0: f64,
    boot_t0: Option<f64>,
    flow: Flow,
    monitors: Vec<MonitorInfo>,
    windows: Vec<WindowInfo>,
    viewer: viewer::Viewer,
    /// Scale that fits the current picture into the viewer (for the zoom buttons).
    viewer_fit_scale: f32,
    /// In the tray (window hidden, nothing recording) since; caches are freed once after a while.
    tray_since: Option<Instant>,
    tray_trimmed: bool,
    /// Native window handle (for OLE drag-and-drop).
    hwnd: isize,
    /// What the recovery file holds: document revision and effects (set once the write succeeded).
    recovery_mark: Option<(u64, phosframe_doc::Effects)>,
    /// The recovery save running in the background (one at a time) and what it writes.
    recovery_job: Option<(std::thread::JoinHandle<bool>, (u64, phosframe_doc::Effects))>,
    last_recovery: Instant,
    recovery_offer: bool,
    doc: Option<Doc>,
    dock: DockState<EdTab>,
    restore: Option<(Rect, bool)>,
    /// Main window geometry saved in the settings, and a new one waiting to settle (1 s).
    win_geom: Option<phosframe_config::WindowGeom>,
    win_cand: Option<(phosframe_config::WindowGeom, f64)>,
    /// Last keyboard / mouse input (egui time): the title-bar cursor blinks only shortly after it.
    last_input: f64,
    error: Option<(String, f64)>,
    /// Short confirmation toast (green), e.g. "#33FF66 copied".
    note: Option<(String, f64)>,
    tray: Option<crate::shell::Tray>,
    startup: Startup,
    saved: Settings,
    folders: Folders,
    close_to_tray: bool,
    renderer: Renderer,
    quitting: bool,
    hotkey_cfg: Hotkeys,
    hotkeys: Option<crate::hotkeys::HotkeyService>,
    was_visible: bool,
    hidden_to_tray: bool,
    hk_edit: Option<(crate::hotkeys::HotAction, phosframe_config::Hotkey)>,
    hk_edit_cancel: bool,
    floating_panel: bool,
    /// Compact bar: buttons, place, tray clicks (saved) and its runtime state.
    bar_cfg: phosframe_config::BarSettings,
    bar_state: bar::BarState,
    taskbar: taskbar::TaskbarState,
    paint_while_hidden: bool,
    styles: Vec<(Color32, f32)>,
    /// UI Automation element rectangles per window handle (`None` = being enumerated).
    objects: Arc<std::sync::Mutex<std::collections::HashMap<isize, Option<Vec<PxRect>>>>>,
    rec: Option<video_page::RecSession>,
    steps: steps_page::StepsUi,
    steps_opts: phosframe_config::StepsOptions,
    steps_auto_finish: Option<Instant>,
    ocr_lang: String,
    features: phosframe_config::Features,
    pins: Vec<pins::Pin>,
    pin_seq: u64,
    /// The open menu of a pinned picture (its id), in a window of its own.
    pin_menu: Option<(u64, popup::PopupState)>,
    quick: Option<pins::Quick>,
    /// Desktop icons hidden by us (Features → hide desktop) – shown again when done.
    icons_hidden: bool,
    video: VideoState,
    share: ShareState,
    script: ScriptState,
    library: LibraryState,
    cap: CaptureState,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, startup: Startup) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let s = startup.settings.clone();
        let mode = match s.theme {
            phosframe_config::Theme::Dark => ThemeMode::Dark,
            phosframe_config::Theme::Light => ThemeMode::Light,
        };
        theme::apply(&cc.egui_ctx, mode);
        cc.egui_ctx.set_zoom_factor(s.ui_scale);
        let lang = s
            .language
            .as_deref()
            .and_then(Lang::from_code)
            .unwrap_or_else(Lang::detect_system);
        let mut dock = DockState::new(vec![EdTab::Canvas]);
        let [_, right] = dock.main_surface_mut().split_right(
            NodeIndex::root(),
            0.77,
            vec![EdTab::Props, EdTab::Objects, EdTab::CanvasOps],
        );
        dock.main_surface_mut()
            .split_below(right, 0.58, vec![EdTab::History]);
        let mut app = Self {
            tray: None,
            i18n: I18n::new(lang),
            mode,
            p: glow_palette(mode, s.glow),
            anim_on: s.animations,
            crt: s.crt,
            crt_intensity: s.crt_intensity,
            pixel_icons: s.pixel_icons,
            glow: s.glow,
            ui_scale: s.ui_scale,
            page: Page::Capture,
            page_t0: 0.0,
            boot_t0: None,
            flow: Flow::Idle,
            monitors: capture::monitors(),
            windows: capture::windows(),
            viewer: Default::default(),
            viewer_fit_scale: 1.0,
            tray_since: None,
            tray_trimmed: false,
            hwnd: {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                match cc.window_handle().map(|h| h.as_raw()) {
                    Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
                    _ => 0,
                }
            },
            recovery_mark: None,
            recovery_job: None,
            last_recovery: Instant::now(),
            recovery_offer: false,
            doc: None,
            dock,
            restore: None,
            win_geom: s.window,
            win_cand: None,
            last_input: 0.0,
            note: None,
            error: None,
            saved: s.clone(),
            folders: s.folders.clone(),
            close_to_tray: s.close_to_tray,
            renderer: s.renderer,
            hotkey_cfg: s.hotkeys.clone(),
            hotkeys: None,
            was_visible: true,
            hidden_to_tray: false,
            hk_edit: None,
            hk_edit_cancel: false,
            floating_panel: s.floating_panel,
            bar_cfg: {
                let mut b = s.bar.clone();
                b.normalise();
                b
            },
            bar_state: Default::default(),
            taskbar: Default::default(),
            paint_while_hidden: false,
            styles: s
                .styles
                .iter()
                .map(|q| {
                    (
                        Color32::from_rgba_unmultiplied(q.rgba[0], q.rgba[1], q.rgba[2], q.rgba[3]),
                        q.width,
                    )
                })
                .collect(),
            objects: Default::default(),
            rec: None,
            steps: Default::default(),
            steps_opts: s.steps.clone(),
            steps_auto_finish: None,
            ocr_lang: s.ocr_lang.clone(),
            features: s.features.clone(),
            pins: vec![],
            pin_seq: 0,
            pin_menu: None,
            quick: None,
            icons_hidden: false,
            startup,
            quitting: false,
            video: VideoState {
                stopping: vec![],
                video_note: None,
                last_video_path: None,
                auto_stop_at: None,
                cameras: vec![],
                cameras_loaded: false,
                video_ed: None,
                slides: vec![],
                slide_secs: 3.0,
                narration: None,
                narration_rec: None,
                video_opts: s.video.clone(),
                video_log: None,
                video_log_done: None,
            },
            share: ShareState {
                send_targets: Default::default(),
                print_busy: false,
                last_print_check: Instant::now(),
                print_seen: None,
                print_resumed: false,
                printer_ok: None,
                send_lookup_started: false,
            },
            script: ScriptState {
                demo_toggle: true,
                demo_text: "Phosframe".into(),
                demo_slider: 0.6,
                viewer_demo: None,
                viewer_demo_start_idx: 0,
                pin_probe_at: None,
                pin_menu_at: None,
                auto_wait: false,
                pending_auto: None,
                auto_exit_at: None,
                shot: std::env::var("PHOSFRAME_SHOT").ok().map(|p| {
                    (
                        p,
                        Arc::new(std::sync::atomic::AtomicBool::new(false)),
                        false,
                    )
                }),
            },
            library: LibraryState {
                lib: None,
                lib_tex: Default::default(),
                lib_decode_budget: 0,
                lib_ui: Default::default(),
                lib_wake: None,
                pending_index: Default::default(),
            },
            cap: CaptureState {
                measure: None,
                capture_seq: 0,
                cursor_snap: None,
                capture_title: None,
                capture_origin: None,
                last_region: None,
                presets: s.presets.clone(),
                preset_edit: None,
                active_opts: None,
                pending_delay: None,
                series: None,
                series_cfg: (true, 10, 6),
                delay: s.capture_delay_s,
                capture_opts: s.capture.clone(),
            },
        };
        app.tray = crate::shell::Tray::create(
            &app.i18n,
            app.startup.events_tx.clone(),
            cc.egui_ctx.clone(),
        );
        let scripted = (std::env::var("PHOSFRAME_SHOT").is_ok()
            || std::env::var("PHOSFRAME_AUTOCAPTURE").is_ok())
            && !app.startup.paths.portable;
        if !scripted {
            match phosframe_library::Library::open(&app.startup.paths.library_db) {
                Ok(l) => {
                    app.library.lib = Some(l);
                    let (wtx, wrx) = std::sync::mpsc::channel();
                    crate::libworker::spawn(
                        app.startup.paths.library_db.clone(),
                        vec![app.folders.captures.clone()],
                        app.i18n.lang.code().to_owned(),
                        app.ocr_lang.clone(),
                        wrx,
                        app.startup.events_tx.clone(),
                        cc.egui_ctx.clone(),
                    );
                    app.library.lib_wake = Some(wtx);
                }
                Err(e) => tracing::error!("library: {e}"),
            }
        }
        if std::env::var("PHOSFRAME_SHOT").is_err()
            && std::env::var("PHOSFRAME_AUTOCAPTURE").is_err()
        {
            app.hotkeys = crate::hotkeys::HotkeyService::start(
                app.wanted_hotkeys(),
                app.startup.events_tx.clone(),
                cc.egui_ctx.clone(),
            );
        }
        let recovery = app.recovery_file();
        app.recovery_offer = !scripted && recovery.exists();
        if app.recovery_offer {
            test_log("recovery offered");
        }
        if app.startup.open_mode == crate::shell::OpenMode::Action {
            // started from a jump list task: run it once the window is up
            app.bar_state.pending_action = app
                .startup
                .open_file
                .take()
                .map(|p| p.to_string_lossy().into_owned());
        }
        if let Some(f) = app.startup.open_file.clone() {
            if app.wants_viewer(&f, app.startup.open_mode) {
                app.viewer_open(&cc.egui_ctx, &f);
            } else {
                app.open_path(&cc.egui_ctx, &f);
                if app.doc.is_some() {
                    app.page = Page::Editor;
                }
            }
        }
        if app.startup.start_hidden && app.startup.open_file.is_none() {
            app.hidden_to_tray = true;
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Visible(false));
        }
        widgets::set_pixel_icons(app.pixel_icons);
        if app.startup.first_run {
            // remember the detected language so later runs do not depend on the OS setting
            app.persist(&cc.egui_ctx);
        }
        app
    }

    fn current_settings(&self) -> Settings {
        Settings {
            language: Some(self.i18n.lang.code().to_owned()),
            theme: match self.mode {
                ThemeMode::Dark => phosframe_config::Theme::Dark,
                ThemeMode::Light => phosframe_config::Theme::Light,
            },
            animations: self.anim_on,
            glow: self.glow,
            crt: self.crt,
            crt_intensity: self.crt_intensity,
            pixel_icons: self.pixel_icons,
            ui_scale: self.ui_scale,
            renderer: self.renderer,
            close_to_tray: self.close_to_tray,
            capture_delay_s: self.cap.delay,
            folders: self.folders.clone(),
            hotkeys: self.hotkey_cfg.clone(),
            capture: self.cap.capture_opts.clone(),
            presets: self.cap.presets.clone(),
            floating_panel: self.floating_panel,
            bar: self.bar_cfg.clone(),
            styles: self
                .styles
                .iter()
                .map(|(c, w)| phosframe_config::QuickStyle {
                    rgba: c.to_array(),
                    width: *w,
                })
                .collect(),
            video: self.video.video_opts.clone(),
            steps: self.steps_opts.clone(),
            ocr_lang: self.ocr_lang.clone(),
            features: self.features.clone(),
            window: self.win_geom,
        }
    }

    /// Seconds to the title-bar cursor's next on/off change while it blinks; `None`: steady.
    fn blink_next(&mut self, ctx: &egui::Context) -> Option<f64> {
        let (t, focused, input) = ctx.input(|i| {
            (
                i.time,
                i.focused,
                !i.events.is_empty() || i.pointer.is_moving(),
            )
        });
        if input {
            self.last_input = t;
        }
        if !self.anim_on || !focused || t - self.last_input > 10.0 {
            return None;
        }
        // period 1/1.6 s: on for 60 %, off for 40 %
        let phase = (t * 1.6).fract();
        let to = if phase < 0.6 {
            0.6 - phase
        } else {
            1.0 - phase
        };
        Some((to / 1.6).max(0.02))
    }

    /// Whether the title-bar cursor is drawn now.
    fn blink_on(&self, ctx: &egui::Context) -> bool {
        let (t, focused) = ctx.input(|i| (i.time, i.focused));
        !self.anim_on || !focused || t - self.last_input > 10.0 || (t * 1.6).fract() < 0.6
    }

    /// Follows the main window's size, place and maximized state while it is the normal window
    /// (not a capture overlay, not hidden); a change counts once it has been stable for 1 s.
    fn track_window(&mut self, ctx: &egui::Context) {
        if !matches!(self.flow, Flow::Idle) || self.restore.is_some() || self.hidden_to_tray {
            self.win_cand = None;
            return;
        }
        let (rect, max, min, now) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.maximized, v.minimized, i.time)
        });
        if min == Some(true) {
            return;
        }
        let from_rect = |r: Rect| phosframe_config::WindowGeom {
            x: r.min.x,
            y: r.min.y,
            w: r.width(),
            h: r.height(),
            maximized: false,
        };
        let g = if max == Some(true) {
            // maximized: keep the normal size and place for "restore down"
            let Some(base) = self.win_geom.or(rect.map(from_rect)) else {
                return;
            };
            phosframe_config::WindowGeom {
                maximized: true,
                ..base
            }
        } else {
            let Some(r) = rect else {
                return;
            };
            from_rect(r)
        };
        if Some(g) == self.win_geom {
            self.win_cand = None;
            return;
        }
        match self.win_cand {
            Some((c, t0)) if c == g => {
                if now - t0 >= 1.0 {
                    self.win_geom = Some(g);
                    self.win_cand = None;
                } else {
                    ctx.request_repaint_after(Duration::from_millis(1100));
                }
            }
            _ => {
                self.win_cand = Some((g, now));
                ctx.request_repaint_after(Duration::from_millis(1100));
            }
        }
    }

    fn recovery_file(&self) -> PathBuf {
        self.startup.paths.recovery.join("recovery.phosframe")
    }

    /// Writes the open document to the recovery file when it changed (every 10 s at most).
    fn autosave_recovery(&mut self, ctx: &egui::Context) {
        // one writer at a time; what it wrote counts as saved only if the write succeeded, so a
        // failed save is tried again
        if let Some((h, _)) = &self.recovery_job {
            if !h.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            if let Some((h, mark)) = self.recovery_job.take()
                && h.join().unwrap_or(false)
            {
                self.recovery_mark = Some(mark);
            }
        }
        let Some(d) = &self.doc else { return };
        let unchanged = self
            .recovery_mark
            .as_ref()
            .is_some_and(|(rev, fx)| *rev == d.revision && *fx == d.effects);
        if unchanged || self.quitting || self.recovery_offer {
            return;
        }
        // an idle window does not repaint by itself: wake up when the change is due to be written
        let wait = Duration::from_secs(10).saturating_sub(self.last_recovery.elapsed());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        self.last_recovery = Instant::now();
        let mark = (d.revision, d.effects.clone());
        let project = d.to_project();
        let path = self.recovery_file();
        let h = std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
            match phosframe_doc::project::save(&path, &project) {
                Ok(()) => {
                    test_log("recovery saved");
                    true
                }
                Err(e) => {
                    tracing::warn!("recovery save: {e}");
                    false
                }
            }
        });
        self.recovery_job = Some((h, mark));
    }

    /// Normal exit: nothing to recover. A save still running is waited for first, otherwise it
    /// would write the file again after it was removed.
    fn clear_recovery(&mut self) {
        if let Some((h, _)) = self.recovery_job.take() {
            let _ = h.join();
        }
        let _ = std::fs::remove_file(self.recovery_file());
    }

    fn wanted_hotkeys(&self) -> crate::hotkeys::Wanted {
        crate::hotkeys::Wanted {
            actions: crate::hotkeys::enabled_actions(&self.hotkey_cfg, &self.features),
            presets: self.cap.presets.iter().map(|p| p.hotkey.clone()).collect(),
        }
    }

    /// Options for the capture in progress (preset/series override, else the global ones).
    fn opts(&self) -> &CaptureOptions {
        self.cap
            .active_opts
            .as_ref()
            .unwrap_or(&self.cap.capture_opts)
    }

    fn run_preset(&mut self, ctx: &egui::Context, i: usize) {
        let Some(p) = self.cap.presets.get(i).cloned() else {
            return;
        };
        if !matches!(self.flow, Flow::Idle) {
            return;
        }
        tracing::info!("preset {:?}", p.name);
        self.cap.active_opts = Some(p.options.clone());
        self.cap.pending_delay = Some(p.delay_s);
        let mode = match p.mode {
            PresetMode::Region => CapMode::Region,
            PresetMode::Fullscreen => CapMode::Fullscreen,
            PresetMode::Window => CapMode::WindowUnderCursor,
            PresetMode::RepeatLast => CapMode::RepeatLast,
            PresetMode::Menu => CapMode::Menu,
        };
        self.start_capture(ctx, mode);
    }

    fn open_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(&self.folders.captures)
            .add_filter(
                "Phosframe / images",
                &[
                    "phosframe",
                    "sliptoff",
                    "png",
                    "jpg",
                    "jpeg",
                    "bmp",
                    "gif",
                    "webp",
                    "tif",
                    "tiff",
                    "snagx",
                ],
            )
            .pick_file()
        else {
            return;
        };
        self.open_path(ctx, &path);
    }

    /// Opens a `.phosframe` project or an image file in the editor.
    /// True when `path` (from the command line or Explorer) opens in the image viewer.
    /// Only in the tray for a few seconds (not recording): textures and decoded pictures that are
    /// cheap to load again are freed and the working set is given back to Windows.
    fn tray_idle(&mut self, ctx: &egui::Context) {
        if self.rec.is_some() || self.steps.rec.is_some() || self.tray_trimmed {
            return;
        }
        let since = *self.tray_since.get_or_insert_with(Instant::now);
        if since.elapsed() < Duration::from_secs(3) {
            ctx.request_repaint_after(Duration::from_secs(4));
            return;
        }
        self.library.lib_tex.clear();
        self.viewer.free_caches();
        self.steps.thumbs.iter_mut().for_each(|t| *t = None);
        self.steps.preview = None;
        crate::shell::trim_working_set();
        self.tray_trimmed = true;
        test_log("tray trimmed");
    }

    fn wants_viewer(&self, path: &std::path::Path, mode: crate::shell::OpenMode) -> bool {
        opens_in_viewer(path, mode, self.features.image_viewer)
    }

    pub fn open_path(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let t = ctx.input(|i| i.time);
        if path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            e.eq_ignore_ascii_case("phosguide") || e.eq_ignore_ascii_case("slipguide")
        }) {
            return self.steps_load(ctx, path);
        }
        self.steps.editing = None;
        let initial = self.i18n.t("history-initial");
        let is_project = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            e.eq_ignore_ascii_case("phosframe") || e.eq_ignore_ascii_case("sliptoff")
        });
        let is_snagx = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("snagx"));
        let result = if is_project {
            phosframe_doc::project::load(path)
                .map(|p| Doc::from_project(ctx, p, path.to_path_buf(), initial))
        } else if is_snagx {
            phosframe_doc::project::import_snagx(path).map(|img| {
                let title = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "snagx".into());
                Doc::new(ctx, title, Arc::new(img), initial)
            })
        } else {
            open_image(path).map(|img| {
                let title = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "image".into());
                Doc::new(ctx, title, Arc::new(img.to_rgba8()), initial)
            })
        };
        match result {
            Ok(d) => {
                tracing::info!("opened {}", path.display());
                self.doc = Some(d);
                self.go(ctx, Page::Editor);
            }
            Err(e) => {
                self.error = Some((
                    self.i18n
                        .ta("editor-open-error", &[("error", FluentValue::from(e))]),
                    t,
                ))
            }
        }
    }

    /// Saves settings when they differ from the last saved state (skipped while a slider is being dragged).
    fn persist(&mut self, ctx: &egui::Context) {
        let first = self.startup.first_run;
        if !first && ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let now = self.current_settings();
        if !first && now == self.saved {
            return;
        }
        if now.language != self.saved.language
            && let Some(t) = &self.tray
        {
            t.relabel(&self.i18n);
        }
        let preset_keys = |s: &Settings| {
            s.presets
                .iter()
                .map(|p| p.hotkey.clone())
                .collect::<Vec<_>>()
        };
        if (now.features.color_picker != self.saved.features.color_picker
            || now.features.compact_bar != self.saved.features.compact_bar
            || now.hotkeys != self.saved.hotkeys
            || preset_keys(&now) != preset_keys(&self.saved))
            && let Some(h) = &self.hotkeys
        {
            h.reload(self.wanted_hotkeys());
        }
        self.startup.first_run = false;
        if self.script.shot.is_some() || std::env::var("PHOSFRAME_AUTOCAPTURE").is_ok() {
            // scripted runs must not touch the user's settings
            self.saved = now;
            return;
        }
        match phosframe_config::save(&self.startup.paths, &now) {
            Ok(()) => tracing::debug!("settings saved"),
            Err(e) => {
                tracing::error!("settings save failed: {e}");
                self.error = Some((
                    self.i18n.ta(
                        "settings-save-error",
                        &[("error", FluentValue::from(e.to_string()))],
                    ),
                    ctx.input(|i| i.time),
                ));
            }
        }
        self.saved = now;
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    /// Close button / Alt+F4: hide to tray or quit, depending on the setting.
    fn request_close(&mut self, ctx: &egui::Context) {
        if self.close_to_tray && self.tray.is_some() && !self.quitting {
            self.hidden_to_tray = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        } else {
            self.exit(ctx, true);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// The program really ends (not to the tray): a running recording is stopped, and every
    /// recording still being finished is waited for, so its file is complete. The recovery copy
    /// is removed unless `clear_recovery` is false (the installer asked to quit: unsaved work
    /// stays offered). Persists the settings. Only the first call does anything.
    fn exit(&mut self, ctx: &egui::Context, clear_recovery: bool) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        if self.rec.is_some() {
            self.stop_recording(ctx);
        }
        for h in std::mem::take(&mut self.video.stopping) {
            let _ = h.join();
        }
        if clear_recovery {
            self.clear_recovery();
        }
        // the window's last place: the settled one, or the one before a capture overlay
        if let Some((c, _)) = self.win_cand.take() {
            self.win_geom = Some(c);
        } else if let Some((r, m)) = self.restore {
            self.win_geom = Some(phosframe_config::WindowGeom {
                x: r.min.x,
                y: r.min.y,
                w: r.width(),
                h: r.height(),
                maximized: m,
            });
        }
        self.persist(ctx);
    }

    /// Applies the PHOSFRAME_* environment overrides used by the scripted screenshot checks.
    pub fn with_env(mut self, ctx: &egui::Context) -> Self {
        if let Ok(l) = std::env::var("PHOSFRAME_LANG")
            && let Some(l) = Lang::ALL.into_iter().find(|x| x.code() == l)
        {
            self.i18n.lang = l;
        }
        if std::env::var("PHOSFRAME_THEME").as_deref() == Ok("light") {
            self.set_theme(ctx, ThemeMode::Light);
        }
        if std::env::var("PHOSFRAME_ICONS").as_deref() == Ok("as400") {
            self.pixel_icons = true;
            widgets::set_pixel_icons(true);
        }
        if std::env::var("PHOSFRAME_DEMO").is_ok() || std::env::var("PHOSFRAME_SHOT").is_ok() {
            // scripted screenshots must not leak the real desktop: show sample window titles
            self.windows = [
                ("Jelentés_2026_Q4.xlsx – Excel", "EXCEL.EXE"),
                ("Projektterv – Word", "WINWORD.EXE"),
                ("Beállítások", "SystemSettings.exe"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (t, a))| WindowInfo {
                id: 0xDEAD_0000 + i as u32,
                title: t.into(),
                app: a.into(),
                width: 1920,
                height: 1040,
            })
            .collect();
        }
        if std::env::var("PHOSFRAME_DEMO").is_ok() {
            let img = Arc::new(demo_image());
            let mut d = Doc::new(
                ctx,
                "Phosframe_demo".into(),
                img,
                self.i18n.t("history-initial"),
            );
            d.demo_annotations(&self.i18n);
            if std::env::var("PHOSFRAME_DEMO").as_deref() == Ok("simplify") {
                d.objs.clear();
                d.simplify(&self.i18n);
            }
            if let Ok(out) = std::env::var("PHOSFRAME_EXPORT") {
                // scripted check: rendered export + project round trip of the demo document
                let out = std::path::PathBuf::from(out);
                let r1 = phosframe_doc::export::save_image(&d.rendered(), &out);
                let proj = out.with_extension("phosframe");
                let r2 = phosframe_doc::project::save(&proj, &d.to_project());
                let same = phosframe_doc::project::load(&proj).map(|p| p == d.to_project());
                test_log(&format!("export={r1:?} project={r2:?} roundtrip={same:?}"));
            }
            if std::env::var("PHOSFRAME_DEMO").as_deref() == Ok("objects") {
                // screenshot of the Objects tab with a selected object
                d.selected = Some(0);
                if let Some(t) = self.dock.find_tab(&EdTab::Objects) {
                    let _ = self.dock.set_active_tab(t);
                }
            }
            self.doc = Some(d);
            // sample guide for the Steps page screenshots
            let base = demo_image();
            let mut g = self.steps_new_guide();
            g.title = self.i18n.t("steps-demo-title");
            g.brand.company = "Példa Kft.".into();
            for (i, (x, y, key)) in [
                (220.0, 130.0, "steps-demo-1"),
                (520.0, 300.0, "steps-demo-2"),
                (760.0, 420.0, "steps-demo-3"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut img = base.clone();
                image::imageops::colorops::brighten_in_place(&mut img, i as i32 * -12);
                g.steps.push(phosframe_steps::Step {
                    image: img,
                    click: Some((x, y)),
                    element: phosframe_steps::Element {
                        name: String::new(),
                        control_type: 50000,
                    },
                    app: "Demo.exe".into(),
                    description: self.i18n.t(key),
                    right: false,
                    time: format!("10:0{i}:00"),
                    screen: Some((x as i32, y as i32)),
                    ..Default::default()
                });
            }
            if std::env::var("PHOSFRAME_DEMO").as_deref() == Ok("manual") {
                // manual made of two guides, with a warning block on the first step
                g.steps[0].tip = Some(phosframe_steps::Tip {
                    kind: phosframe_steps::TipKind::Warning,
                    text: self.i18n.t("steps-demo-2"),
                });
                let mut second = g.clone();
                second.title = self.i18n.t("steps-chapter") + " 2";
                second.steps[0].tip = None;
                g = phosframe_steps::merge(vec![g, second], &self.i18n.t("steps-manual-title"));
            }
            if let Ok(dir) = std::env::var("PHOSFRAME_GUIDE_EXPORT") {
                // scripted check: every guide export of the demo guide, with this language's labels
                let labels = self.steps_labels();
                let dir = std::path::PathBuf::from(dir);
                for f in phosframe_steps::export::Format::ALL {
                    let out = dir.join(format!("guide.{}", f.ext()));
                    test_log(&format!(
                        "guide {} {:?}",
                        f.ext(),
                        phosframe_steps::export::export(&g, &labels, &out)
                    ));
                }
                test_log(&format!(
                    "guide mp4 {:?}",
                    steps_page::guide_mp4(&g, &labels, &dir.join("guide.mp4"))
                ));
            }
            self.steps.guide = g;
        }
        if let Ok(d) = std::env::var("PHOSFRAME_DEMO") {
            self.viewer.demo(&d);
        }
        // only scripted runs choose the page here (a file opened at start-up already chose one)
        if let Ok(pg) = std::env::var("PHOSFRAME_PAGE") {
            self.page = match pg.as_str() {
                "editor" => Page::Editor,
                "library" => Page::Library,
                "settings" => Page::Settings,
                "design" => Page::Design,
                "video" => Page::Video,
                "steps" => Page::Steps,
                "viewer" => Page::Viewer,
                _ => Page::Capture,
            };
        }
        if let Ok(a) = std::env::var("PHOSFRAME_AUTOCAPTURE") {
            self.boot_t0 = Some(-1000.0);
            self.script.pending_auto = Some(a);
        }
        if let Ok(v) = std::env::var("PHOSFRAME_VIDEO") {
            self.open_video_editor(ctx, PathBuf::from(v));
            if let Some(ed) = &mut self.video.video_ed {
                ed.playhead = 1.0;
                ed.project.captions.push(phosframe_video::edit::Caption {
                    start: 0.5,
                    end: 2.0,
                    text: "Felirat".into(),
                });
                ed.project.zooms.push(phosframe_video::edit::Zoom {
                    at: 1.5,
                    dur: 1.0,
                    rect: (0.25, 0.25, 0.5, 0.5),
                });
            }
        }
        if self.script.shot.is_some() && std::env::var("PHOSFRAME_BOOT").is_err() {
            self.boot_t0 = Some(-1000.0);
        }
        self
    }

    fn anim(&self) -> Anim {
        Anim {
            enabled: self.anim_on,
        }
    }

    fn go(&mut self, ctx: &egui::Context, page: Page) {
        if self.page != page {
            self.page = page;
            if page == Page::Settings {
                self.share.printer_ok = None;
            }
            self.page_t0 = ctx.input(|i| i.time);
            if page == Page::Capture {
                self.windows = capture::windows();
                self.monitors = capture::monitors();
            }
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.mode = mode;
        self.p = glow_palette(mode, self.glow);
        theme::apply(ctx, mode);
    }

    // ------------------------------------------------------------ capture flow
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // only windows created transparent (pins, the compact bar) show through
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shell_events(ctx);
        phosframe_capture::HDR_CAPTURE
            .store(self.features.hdr, std::sync::atomic::Ordering::Relaxed);
        self.tick_series(ctx);
        self.tick_recording(ctx);
        self.tick_steps(ctx);
        if self.script.shot.is_none() {
            self.tick_print_inbox(ctx);
        }
        if self
            .script
            .auto_exit_at
            .is_some_and(|t| Instant::now() >= t)
        {
            self.script.auto_exit_at = None;
            self.script.auto_wait = false;
        }
        if let Some(t) = self.script.auto_exit_at {
            // keep asking: a frame in between (another window) uses up a single request
            ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
        }
        if self.video.auto_stop_at.is_some_and(|t| Instant::now() >= t) {
            self.video.auto_stop_at = None;
            self.stop_recording(ctx);
        }
        self.autosave_recovery(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.icons_hidden {
            capture::set_desktop_icons_visible(true);
            self.icons_hidden = false;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.close_to_tray
                && self.tray.is_some()
                && self.script.shot.is_none()
                && std::env::var("PHOSFRAME_AUTOCAPTURE").is_err()
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else {
                self.exit(ctx, true);
            }
        }
        if ctx.input(|i| i.time) > 1.0 {
            if let Some(a) = self.script.pending_auto.take() {
                test_log("auto-start");
                match a.as_str() {
                    "fullscreen" => self.start_capture(ctx, CapMode::Fullscreen),
                    "series" => {
                        self.cap.series_cfg = (true, 1, 3);
                        self.start_series(ctx);
                    }
                    "preset" => self.run_preset(ctx, 0),
                    "vid-export" => {
                        // export the opened video (with its caption/zoom) through the real pipeline
                        if let Some(ed) = &mut self.video.video_ed {
                            // the smoke test gives a path inside its own folder
                            let out = std::env::var_os("PHOSFRAME_VIDEO_OUT")
                                .map(PathBuf::from)
                                .unwrap_or_else(|| {
                                    std::env::temp_dir().join("phosframe-vid-export.mp4")
                                });
                            let project = ed.project.clone();
                            let tx = self.startup.events_tx.clone();
                            let c2 = ctx.clone();
                            self.script.auto_wait = true;
                            std::thread::spawn(move || {
                                let r = phosframe_video::edit::export(&project, &out, &|_| {})
                                    .map(|_| out);
                                let _ = tx.send(ShellEvent::ExportDone(r));
                                c2.request_repaint();
                            });
                        }
                    }
                    "scroll" => self.start_capture(ctx, CapMode::Scroll),
                    "send-share" => self.do_send(ctx, send::SendAct::Share),
                    "color-pick" => self.start_capture(ctx, CapMode::ColorPick),
                    "viewer-demo" => {
                        // scripted check of the viewer on the picture given on the command line.
                        // Always on top: a covered window may get no frames at all (the check
                        // then stalled once); a watchdog ends the process should it stall anyway.
                        self.script.viewer_demo = Some((0, Instant::now()));
                        self.script.auto_wait = true;
                        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                            egui::WindowLevel::AlwaysOnTop,
                        ));
                        std::thread::spawn(|| {
                            std::thread::sleep(Duration::from_secs(30));
                            test_log("demo watchdog: no progress for 30 s, exiting");
                            std::process::exit(3);
                        });
                    }
                    "bar-demo" => {
                        // compact bar: fold, check it, move it near an edge (snap), unfold
                        self.features.compact_bar = true;
                        self.bar_set_last(Arc::new(demo_image()));
                        self.enter_compact(ctx);
                        self.bar_state.demo = Some((0, Instant::now()));
                        self.script.auto_wait = true;
                    }
                    "pin-through" => {
                        // a click-through pin: the window under its centre must be another one
                        self.features.pin_click_through = true;
                        self.pin_image(ctx, Arc::new(demo_image()));
                        if let Some(p) = self.pins.last_mut() {
                            p.through = true;
                        }
                        self.script.pin_probe_at =
                            Some(Instant::now() + Duration::from_millis(1500));
                        self.script.auto_wait = true;
                    }
                    "pin-menu" => {
                        // a small pin: its menu must open whole, in a window of its own
                        let img = demo_image();
                        let small = image::imageops::thumbnail(&img, 200, 125);
                        self.pin_image(ctx, Arc::new(small));
                        if let Some(p) = self.pins.last_mut() {
                            p.scale = 1.0;
                        }
                        self.script.pin_menu_at =
                            Some((0, Instant::now() + Duration::from_millis(1200)));
                        self.script.auto_wait = true;
                    }
                    "quick-demo" => {
                        // quick panel + a pinned picture for a visual check
                        let img = Arc::new(demo_image());
                        self.quick = Some(pins::Quick::new(img.clone(), "Phosframe_demo".into()));
                        self.pin_image(
                            ctx,
                            Arc::new(image::imageops::crop_imm(&*img, 0, 0, 640, 400).to_image()),
                        );
                        self.script.auto_wait = true;
                        self.script.auto_exit_at =
                            Some(Instant::now() + Duration::from_millis(3000));
                    }
                    "clipboard" => {
                        let img = RgbaImage::from_pixel(64, 48, image::Rgba([10, 200, 90, 255]));
                        let ok = self.open_clipboard_image(
                            ctx,
                            arboard::ImageData {
                                width: 64,
                                height: 48,
                                bytes: std::borrow::Cow::Borrowed(img.as_raw()),
                            },
                        );
                        test_log(&format!(
                            "clipboard open {ok} doc={}",
                            self.doc
                                .as_ref()
                                .map(|d| format!("{}x{}", d.image.width(), d.image.height()))
                                .unwrap_or_default()
                        ));
                    }
                    "print" => {
                        // the smoke script dropped a PDF into the print inbox; wait for the import
                        self.script.auto_wait = true;
                    }
                    "steps" => {
                        // click twice inside the test window given by the smoke script, then export everything
                        let at: Vec<i32> = std::env::var("PHOSFRAME_STEPS_AT")
                            .unwrap_or_default()
                            .split(',')
                            .filter_map(|v| v.trim().parse().ok())
                            .collect();
                        if at.len() == 4 {
                            use steps_page::AutoAct::{Click, Keys};
                            self.script.auto_wait = true;
                            self.steps_start(ctx);
                            let t0 = Instant::now();
                            let ms = |m| t0 + Duration::from_millis(m);
                            // button click · click into the "Name" field, type "Anna" + Enter · Down Down
                            self.steps.auto_clicks = vec![
                                (Click(at[0], at[1]), ms(900)),
                                (Click(at[2], at[3]), ms(2600)),
                                (
                                    Keys(&[
                                        (0x41, true),
                                        (0x4E, false),
                                        (0x4E, false),
                                        (0x41, false),
                                        (0x0D, false),
                                    ]),
                                    ms(3400),
                                ),
                                (Keys(&[(0x28, false), (0x28, false)]), ms(4400)),
                            ];
                        } else {
                            test_log("steps: PHOSFRAME_STEPS_AT missing");
                        }
                    }
                    "video" => {
                        // record 640x360 at (100,100) of the primary monitor for 3 s
                        let (mx, my) = capture::monitors()
                            .iter()
                            .find(|m| m.primary)
                            .map(|m| (m.x, m.y))
                            .unwrap_or((0, 0));
                        self.video.video_opts.countdown_s = 0;
                        self.script.auto_wait = true;
                        self.start_recording(
                            ctx,
                            PxRect {
                                x: mx + 100,
                                y: my + 100,
                                w: 640,
                                h: 360,
                            },
                        );
                        self.video.auto_stop_at = Some(Instant::now() + Duration::from_secs(4));
                    }
                    "lib-redact" => {
                        // wait for the indexer, then redact everything that is in the library
                        if self.library.lib_ui.dirty || self.library.lib_ui.results.is_empty() {
                            self.lib_refresh();
                        }
                        if self.library.lib_ui.results.is_empty() {
                            self.script.pending_auto = Some(a);
                            ctx.request_repaint_after(Duration::from_millis(300));
                        } else {
                            self.library.lib_ui.selected =
                                self.library.lib_ui.results.iter().map(|i| i.id).collect();
                            test_log(&format!(
                                "library items {}",
                                self.library.lib_ui.results.len()
                            ));
                            self.script.auto_wait = true;
                            self.batch_redact(ctx);
                        }
                    }
                    _ => self.start_capture(ctx, CapMode::Region),
                }
            }
        } else if self.script.pending_auto.is_some() {
            ctx.request_repaint();
        }
        if std::env::var("PHOSFRAME_AUTOCAPTURE").is_ok()
            && matches!(self.flow, Flow::Idle)
            && self.script.pending_auto.is_none()
            && self.cap.series.is_none()
            && !self.script.auto_wait
            && ctx.input(|i| i.time) > 1.0
        {
            let vp = ctx.input(|i| i.viewport().clone());
            test_log(&format!(
                "idle page={:?} outer={:?} fullscreen={:?} doc={}",
                self.page,
                vp.outer_rect,
                vp.fullscreen,
                self.doc
                    .as_ref()
                    .map(|d| format!("{}x{}", d.image.width(), d.image.height()))
                    .unwrap_or_default()
            ));
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.drive_flow(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.p;
        if !self.paint_while_hidden {
            // the floating panel lives inside our frame, so we must keep running while the main window is hidden
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            self.paint_while_hidden = true;
        }
        let capturing = !matches!(self.flow, Flow::Idle | Flow::Countdown { .. });
        if self.rec.is_some() {
            self.recording_hud(&ctx);
        }
        self.steps_bar(&ctx);
        if !capturing {
            self.pins_ui(&ctx);
            self.quick_ui(&ctx);
        }
        self.tray_tick(&ctx);
        self.taskbar_tick(&ctx);
        self.track_window(&ctx);
        if self.bar_visible()
            && !capturing
            && self.script.shot.is_none()
            && !self.bar_stepped_aside(&ctx)
        {
            // compact bar: also during recordings (it then shows their state)
            self.bar_ui(&ctx);
        } else if self.floating_panel
            && !self.features.compact_bar
            && !capturing
            && self.script.shot.is_none()
            && self.rec.is_none()
        {
            self.floating_panel_ui(&ctx);
        }
        if self.hidden_to_tray && !capturing {
            self.tray_idle(&ctx);
            self.persist(&ctx);
            return;
        }
        self.tray_since = None;
        self.tray_trimmed = false;
        if matches!(self.flow, Flow::Selecting { .. }) {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(ui, |ui| self.region_ui(ui));
            return;
        }
        if matches!(self.flow, Flow::Hiding { .. }) {
            return;
        }
        if self.page == Page::Viewer && self.viewer.fullscreen {
            // full-screen viewer: nothing but the picture
            self.viewer_fullscreen_ui(ui);
            return;
        }
        self.resize_borders(&ctx);
        // Ctrl+V outside the editor: edit the picture on the clipboard
        if self.features.open_clipboard
            && self.page != Page::Editor
            && self.page != Page::Settings
            && !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::V))
            && !self.open_clipboard(&ctx)
        {
            self.note = Some((self.i18n.t("combine-no-image"), ctx.input(|i| i.time)));
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if let Some(first) = dropped.first() {
            self.open_path(&ctx, first);
        }
        let cpu_ms = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;

        egui::Panel::top("title")
            .exact_size(44.0)
            .frame(egui::Frame::new().fill(p.bg))
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(26.0)
            .frame(egui::Frame::new().fill(p.bg))
            .show(ui, |ui| self.status_bar(ui, cpu_ms));
        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(212.0)
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin {
                left: 12,
                right: 12,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin {
                left: 8,
                right: 20,
                top: 18,
                bottom: 12,
            }))
            .show(ui, |ui| {
                let now = ui.input(|i| i.time);
                let t = if self.anim_on {
                    (((now - self.page_t0) / 0.22) as f32).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let ease = 1.0 - (1.0 - t).powi(3);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                ui.multiply_opacity(0.15 + 0.85 * ease);
                ui.add_space((1.0 - ease) * 10.0);
                match self.page {
                    Page::Capture => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.page_capture(ui));
                    }
                    Page::Editor => self.page_editor(ui),
                    Page::Library => self.page_library(ui),
                    Page::Video => self.page_video(ui),
                    Page::Steps => self.page_steps(ui),
                    Page::Viewer => self.page_viewer(ui),
                    Page::Settings => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.page_settings(ui));
                    }
                    Page::Design => self.page_design(ui),
                }
            });

        // countdown + error toasts
        if let Flow::Countdown { until, .. } = &self.flow {
            let secs = until
                .saturating_duration_since(Instant::now())
                .as_secs_f32()
                .ceil() as u32;
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::unique("countdown"),
            ));
            let r = ctx.content_rect();
            painter.rect_filled(r, CornerRadius::ZERO, p.bg.gamma_multiply(0.7));
            widgets::glow_text(
                &painter,
                r.center(),
                Align2::CENTER_CENTER,
                &secs.to_string(),
                mono(96.0),
                p.accent,
                1.0,
            );
            painter.text(
                r.center() + vec2(0.0, 70.0),
                Align2::CENTER_CENTER,
                self.i18n
                    .ta("capture-countdown", &[("seconds", FluentValue::from(secs))]),
                sans(14.0),
                p.text2,
            );
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // errors stay until closed (×), wrap, and can be copied; one raised while the window was
        // hidden (e.g. during a capture) is simply still there when it comes back
        if let Some((msg, _)) = self.error.clone() {
            let r = ctx.content_rect();
            let w = (r.width() - 80.0).clamp(200.0, 640.0);
            let mut close = false;
            egui::Area::new(Id::unique("err"))
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -48.0))
                .show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(p.panel)
                        .stroke(Stroke::new(1.0, p.danger))
                        .corner_radius(CornerRadius::same(radius::M))
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(w);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&msg)
                                            .font(theme::font::body())
                                            .color(p.text),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.horizontal(|ui| {
                                if widgets::button(
                                    ui,
                                    &p,
                                    &self.anim(),
                                    widgets::BtnKind::Ghost,
                                    Some(Icon::Copy),
                                    &self.i18n.t("error-copy"),
                                    true,
                                )
                                .clicked()
                                {
                                    ui.ctx().copy_text(msg.clone());
                                }
                                if widgets::button(
                                    ui,
                                    &p,
                                    &self.anim(),
                                    widgets::BtnKind::Ghost,
                                    Some(Icon::Close),
                                    &self.i18n.t("error-close"),
                                    true,
                                )
                                .clicked()
                                {
                                    close = true;
                                }
                            });
                        });
                });
            if close {
                self.error = None;
            }
        }
        if let Some((msg, t0)) = &self.note {
            let now = ctx.input(|i| i.time);
            if now - t0 < 4.0 {
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    Id::unique("note"),
                ));
                let r = ctx.content_rect();
                let g = painter.layout_no_wrap(msg.clone(), theme::font::body(), p.text);
                let br = Rect::from_center_size(
                    pos2(r.center().x, r.bottom() - 104.0),
                    g.size() + vec2(28.0, 14.0),
                );
                painter.rect(
                    br,
                    CornerRadius::same(radius::M),
                    p.panel,
                    Stroke::new(1.0, p.accent),
                    StrokeKind::Inside,
                );
                painter.galley(br.min + vec2(14.0, 7.0), g, p.text);
                ctx.request_repaint_after(Duration::from_secs_f64((4.0 - (now - t0)).max(0.05)));
            } else {
                self.note = None;
            }
        }

        // window outline (frameless window needs its own edge)
        let r = ctx.content_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("edge"),
        ))
        .rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0, p.border_strong),
            StrokeKind::Inside,
        );

        // no scanlines over photos in the image viewer: the picture is shown as it is
        if self.crt && self.mode == ThemeMode::Dark && self.page != Page::Viewer {
            widgets::crt_overlay(&ctx, &p, self.crt_intensity);
        } else {
            widgets::crt_clear_holes(&ctx);
        }
        if self.boot_t0.map(|t| t > -1.0).unwrap_or(true) {
            self.boot_overlay(&ctx);
        }
        if let Some((path, done, requested)) = &mut self.script.shot {
            let t = ctx.input(|i| i.time);
            if done.load(std::sync::atomic::Ordering::SeqCst) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if !*requested
                && t > std::env::var("PHOSFRAME_SHOT_AT")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1.5)
            {
                *requested = true;
                let (path, done) = (path.clone(), done.clone());
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                    move |img| {
                        let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                        if let Some(buf) =
                            RgbaImage::from_raw(img.width() as u32, img.height() as u32, raw)
                        {
                            let _ = buf.save(&path);
                        }
                        done.store(true, std::sync::atomic::Ordering::SeqCst);
                    },
                )));
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.persist(&ctx);
        if std::env::var("PHOSFRAME_FRAMELOG").is_ok() {
            let n = ctx.cumulative_frame_nr();
            if n.is_multiple_of(60) {
                tracing::info!(
                    "frame {n} t={:.1} flow_idle={} page={:?}",
                    ctx.input(|i| i.time),
                    matches!(self.flow, Flow::Idle),
                    self.page
                );
            }
        }
        // title-bar cursor blink: only in the focused window and up to 10 s after the last input,
        // with a repaint exactly at the next on/off change (idle: no frames at all)
        if let Some(next) = self.blink_next(&ctx) {
            ctx.request_repaint_after(Duration::from_secs_f64(next));
        }
    }
}

struct EdViewer<'a> {
    doc: &'a mut Doc,
    styles: &'a mut Vec<(Color32, f32)>,
    p: &'a Palette,
    anim: &'a Anim,
    i18n: &'a I18n,
}

impl TabViewer for EdViewer<'_> {
    type Tab = EdTab;

    fn id(&mut self, tab: &mut EdTab) -> Id {
        Id::unique(("edtab", *tab as u8))
    }

    fn title(&mut self, tab: &mut EdTab) -> egui::WidgetText {
        let key = match tab {
            EdTab::Canvas => "editor-tab-canvas",
            EdTab::Props => "editor-tab-props",
            EdTab::Objects => "editor-tab-objects",
            EdTab::History => "editor-tab-history",
            EdTab::CanvasOps => "editor-tab-canvas-ops",
        };
        egui::RichText::new(self.i18n.t(key).to_uppercase())
            .font(theme::font::label())
            .into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut EdTab) {
        match tab {
            EdTab::Canvas => self.doc.canvas_ui(ui, self.p, self.i18n),
            EdTab::Props => {
                self.doc.props_ui(ui, self.p, self.anim, self.i18n);
                ui.add_space(10.0);
                self.doc
                    .styles_ui(ui, self.p, self.anim, self.i18n, self.styles);
            }
            EdTab::Objects => self.doc.objects_ui(ui, self.p, self.anim, self.i18n),
            EdTab::History => self.doc.history_ui(ui, self.p),
            EdTab::CanvasOps => self.doc.canvas_ops_ui(ui, self.p, self.i18n),
        }
    }

    fn is_closeable(&self, _tab: &EdTab) -> bool {
        false
    }

    fn scroll_bars(&self, tab: &EdTab) -> [bool; 2] {
        match tab {
            EdTab::Canvas => [false, false],
            _ => [false, true],
        }
    }
}

/// Synthetic "settings dialog" bitmap for scripted editor screenshots (no real screen content).
fn demo_image() -> RgbaImage {
    let (w, h) = (1280u32, 800u32);
    let mut img = RgbaImage::from_pixel(w, h, image::Rgba([236, 239, 243, 255]));
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 3]| {
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                img.put_pixel(x, y, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
    };
    fill(0, 0, w, 48, [32, 44, 64]);
    fill(0, 48, 240, h, [222, 226, 232]);
    for i in 0..8 {
        fill(
            24,
            80 + i * 44,
            200,
            100 + i * 44,
            if i == 2 {
                [70, 120, 220]
            } else {
                [190, 196, 206]
            },
        );
    }
    fill(280, 90, 1220, 380, [255, 255, 255]);
    fill(280, 410, 740, 740, [255, 255, 255]);
    fill(770, 410, 1220, 740, [255, 255, 255]);
    for i in 0..6 {
        fill(
            310,
            120 + i * 40,
            700 + (i % 3) * 120,
            136 + i * 40,
            [205, 210, 218],
        );
    }
    fill(310, 600, 520, 650, [40, 110, 230]);
    fill(800, 440, 1190, 470, [205, 210, 218]);
    fill(800, 490, 1100, 506, [120, 128, 140]);
    fill(800, 520, 1150, 536, [120, 128, 140]);
    fill(800, 560, 960, 600, [230, 80, 70]);
    img
}

/// Developer elements (the "developer version" badge, the Design system page, the UI time in the
/// status bar): debug builds, or PHOSFRAME_DEV=1.
fn dev_mode() -> bool {
    static DEV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DEV.get_or_init(|| {
        cfg!(debug_assertions) || std::env::var("PHOSFRAME_DEV").is_ok_and(|v| v == "1")
    })
}

/// Appends a line to the file named by PHOSFRAME_LOG (scripted self-tests only).
fn test_log(msg: &str) {
    if let Ok(path) = std::env::var("PHOSFRAME_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{msg}");
        }
    }
}

fn preset_mode_key(m: PresetMode) -> &'static str {
    match m {
        PresetMode::Region => "capture-region",
        PresetMode::Fullscreen => "capture-fullscreen",
        PresetMode::Window => "capture-window",
        PresetMode::RepeatLast => "capture-repeat-last",
        PresetMode::Menu => "capture-menu",
    }
}

/// Multi-area capture: the areas keep their relative positions on a transparent canvas.
fn compose_areas(shot: &DesktopShot, areas: &[PxRect]) -> Option<RgbaImage> {
    let x0 = areas.iter().map(|a| a.x).min()?;
    let y0 = areas.iter().map(|a| a.y).min()?;
    let x1 = areas.iter().map(|a| a.x + a.w).max()?;
    let y1 = areas.iter().map(|a| a.y + a.h).max()?;
    let mut canvas = RgbaImage::new((x1 - x0) as u32, (y1 - y0) as u32);
    for a in areas {
        if let Some(part) = shot.crop(*a) {
            image::imageops::replace(
                &mut canvas,
                &part,
                (a.x.max(shot.origin.0) - x0) as i64,
                (a.y.max(shot.origin.1) - y0) as i64,
            );
        }
    }
    Some(canvas)
}

/// Local time as `YYYY-MM-DD_HH-MM-SS` (file-name safe).
fn local_stamp() -> String {
    // SAFETY: GetLocalTime has no preconditions.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// True when a file from the command line / Explorer opens in the image viewer: `--view` for
/// any picture, `--edit` never, otherwise pictures when the viewer is switched on.
fn opens_in_viewer(path: &std::path::Path, mode: crate::shell::OpenMode, viewer_on: bool) -> bool {
    use crate::shell::OpenMode;
    let picture = phosframe_doc::picture::is_picture(path);
    match mode {
        OpenMode::Edit | OpenMode::Action => false,
        OpenMode::View => picture,
        OpenMode::Auto => viewer_on && picture,
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// The palette for a theme; with "Neon glow" off its glow colour is transparent, so every
/// `widgets::glow_rect` caller (buttons, icon buttons, panels) follows the setting.
pub(crate) fn glow_palette(mode: ThemeMode, glow: bool) -> Palette {
    let mut p = Palette::for_mode(mode);
    if !glow {
        p.glow = egui::Color32::TRANSPARENT;
    }
    p
}

/// Shortens a path in the middle (`C:\Users\…\Képek`): the drive and the last folders stay.
fn ellipsize_middle(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n || n < 5 {
        return s.to_owned();
    }
    let head = (n - 1) / 3;
    let tail = n - 1 - head;
    format!(
        "{}…{}",
        c[..head].iter().collect::<String>(),
        c[c.len() - tail..].iter().collect::<String>()
    )
}

/// The longest middle-ellipsized form of `s` that `measure` says fits in `max_w` (at least
/// 9 characters). Shortens only once, in the middle, so the last folder name stays visible.
fn fit_middle(s: &str, max_w: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(s) <= max_w {
        return s.to_owned();
    }
    let (mut lo, mut hi) = (9usize, s.chars().count());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&ellipsize_middle(s, mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    ellipsize_middle(s, lo)
}

/// A path label in the space left in the row: shortened once, in the middle, full path on hover.
pub(crate) fn path_label(ui: &mut egui::Ui, path: &str, font: egui::FontId, color: egui::Color32) {
    let max_w = ui.available_width().max(60.0);
    let text = fit_middle(path, max_w, |t| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font.clone(), color)
            .size()
            .x
    });
    ui.add(egui::Label::new(
        egui::RichText::new(text).font(font).color(color),
    ))
    .on_hover_text(path);
}

/// Opens a picture file chosen or double-clicked by the user, with decoding limits (no memory
/// exhaustion from a crafted file).
pub(crate) fn open_image(path: &std::path::Path) -> Result<image::DynamicImage, String> {
    use phosframe_doc::project::decode_image_file;
    decode_image_file(path, image::ImageFormat::from_path(path).ok())
        .or_else(|_| decode_image_file(path, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::OpenMode;
    use std::path::Path;

    #[test]
    fn files_open_in_the_right_place() {
        let jpg = Path::new(r"C:\x\photo.JPG");
        let proj = Path::new(r"C:\x\a.phosframe");
        assert!(opens_in_viewer(jpg, OpenMode::Auto, true));
        assert!(
            !opens_in_viewer(jpg, OpenMode::Auto, false),
            "viewer switched off: editor"
        );
        assert!(
            !opens_in_viewer(jpg, OpenMode::Edit, true),
            "Edit with Phosframe"
        );
        assert!(opens_in_viewer(jpg, OpenMode::View, false), "--view always");
        assert!(!opens_in_viewer(proj, OpenMode::Auto, true));
        assert!(!opens_in_viewer(proj, OpenMode::View, true));
        assert_eq!(
            OpenMode::from_args(&["--edit".into(), "a.png".into()]),
            OpenMode::Edit
        );
        assert_eq!(OpenMode::from_args(&["--view".into()]), OpenMode::View);
        assert_eq!(OpenMode::from_args(&["a.png".into()]), OpenMode::Auto);
    }

    #[test]
    fn open_requests_are_read_in_both_formats() {
        use crate::shell::parse_request;
        assert_eq!(
            parse_request("view\nC:\\a.png"),
            (OpenMode::View, "C:\\a.png".into())
        );
        assert_eq!(
            parse_request("edit\r\nC:\\b.png\r\n"),
            (OpenMode::Edit, "C:\\b.png".into())
        );
        assert_eq!(
            parse_request("C:\\old.png"),
            (OpenMode::Auto, "C:\\old.png".into()),
            "before 1.3.0"
        );
    }

    #[test]
    fn ellipsize_middle_keeps_both_ends() {
        let p = r"C:\Users\nagyon.hosszu.nev\AppData\Roaming\Phosframe\Képek";
        let e = ellipsize_middle(p, 30);
        assert_eq!(e.chars().count(), 30);
        assert!(
            e.starts_with(r"C:\Users") && e.ends_with("Képek") && e.contains('…'),
            "{e}"
        );
        assert_eq!(ellipsize_middle("rövid", 30), "rövid");
    }

    #[test]
    fn fit_middle_keeps_the_last_folder() {
        let p = "C:/Users/nagyon.hosszu.nev/Pictures/Phosframe";
        // 7 points a character
        let m = |t: &str| t.chars().count() as f32 * 7.0;
        assert_eq!(fit_middle(p, 1000.0, m), p);
        let e = fit_middle(p, 210.0, m);
        assert_eq!(e.chars().count(), 30);
        assert!(
            e.ends_with("Phosframe") && e.starts_with("C:") && e.contains('…'),
            "{e}"
        );
        // shortened once: a single ellipsis
        assert_eq!(e.matches('…').count(), 1);
        // a very narrow place still keeps 9 characters
        assert_eq!(fit_middle(p, 10.0, m).chars().count(), 9);
    }

    #[test]
    fn truncate_counts_characters() {
        assert_eq!(truncate("árvíztűrő", 20), "árvíztűrő");
        assert_eq!(truncate("árvíztűrő tükörfúrógép", 6), "árvíz…");
    }

    #[test]
    fn every_page_and_preset_has_text_in_every_language() {
        for lang in ["hu", "en", "de"] {
            let ftl = std::fs::read_to_string(format!(
                "{}/../../i18n/{lang}/app.ftl",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap();
            let has = |k: &str| ftl.lines().any(|l| l.starts_with(&format!("{k} =")));
            for pg in Page::MAIN.into_iter().chain([Page::Settings, Page::Design]) {
                assert!(has(pg.key()), "{lang}: {}", pg.key());
            }
            for m in [
                PresetMode::Region,
                PresetMode::Fullscreen,
                PresetMode::Window,
                PresetMode::RepeatLast,
                PresetMode::Menu,
            ] {
                assert!(has(preset_mode_key(m)), "{lang}: {}", preset_mode_key(m));
            }
        }
    }
}
