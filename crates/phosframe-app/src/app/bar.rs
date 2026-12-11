//! Compact bar: the main window folds into a thin, always-on-top, movable bar with the buttons the
//! user picked (Settings → Features). While a video or a step recording runs, the bar shows its
//! state instead: time / step count, pause, stop, microphone. The bar is kept out of every capture,
//! remembers its place per monitor and snaps to the screen edges.

use super::*;
use egui::Vec2;
use phosframe_config::BAR_BUTTONS;

/// Window title of the bar (also used to keep it out of captures).
pub(super) const BAR_WINDOW: &str = "Phosframe bar";
/// Buttons shown on the bar itself; the rest go into the "…" menu.
const MAX_VISIBLE: usize = 10;
/// Snap to a screen edge closer than this (points).
const SNAP: f32 = 16.0;
/// Window title of the bar's menus (also kept out of captures).
pub(super) const BAR_MENU_WINDOW: &str = "Phosframe bar menu";

/// Which menu of the bar is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum BarMenuKind {
    Profile,
    More,
}

/// A menu of the bar. It opens in a small window of its own next to the bar, because the bar's
/// window is only as large as the bar and would clip it.
pub(super) struct BarMenu {
    kind: BarMenuKind,
    st: popup::PopupState,
}

#[derive(Default)]
pub(super) struct BarState {
    /// The bar window was kept out of captures.
    excluded: bool,
    /// Position the bar was last seen at (points), to notice the end of a move.
    last_pos: Option<Pos2>,
    /// Size the bar asked for last.
    last_size: Option<Vec2>,
    /// A left click on the tray icon waits for a possible double click.
    pub tray_left_at: Option<Instant>,
    /// Last capture shown at the end of the bar, and its thumbnail texture.
    pub last_img: Option<Arc<RgbaImage>>,
    last_tex: Option<TextureHandle>,
    /// A full-screen program is in front (checked once a second): the bar steps aside.
    fullscreen: bool,
    fullscreen_checked: Option<Instant>,
    /// What the bar showed last (0 buttons, 1 video, 2 steps), to log a change.
    last_mode: u8,
    /// A jump list task given on the command line, run after the first frames.
    pub pending_action: Option<String>,
    /// Scripted check (PHOSFRAME_AUTOCAPTURE=bar-demo): stage and its start.
    pub demo: Option<(u8, Instant)>,
    /// The open menu, if any.
    menu: Option<BarMenu>,
    /// A menu closed because the bar got the click: the same click must not open it again.
    menu_closed: Option<BarMenuKind>,
    /// The "…" button on the screen (points), for the scripted check.
    more_anchor: Option<Rect>,
}

pub(super) fn icon_of(id: &str) -> Icon {
    match id {
        "region" => Icon::Region,
        "fullscreen" => Icon::Fullscreen,
        "window" => Icon::Window,
        "repeat" => Icon::Fit,
        "menu" => Icon::Select,
        "scroll" => Icon::Scroll,
        "video" => Icon::Video,
        "steps" => Icon::Steps,
        "color" => Icon::Pipette,
        "clipboard" => Icon::Copy,
        "editor" => Icon::Editor,
        "library" => Icon::Library,
        "viewer" => Icon::Viewer,
        _ => Icon::Capture,
    }
}

/// i18n key of a bar button / tray action.
pub(super) fn label_of(id: &str) -> &'static str {
    match id {
        "region" => "capture-region",
        "fullscreen" => "capture-fullscreen",
        "window" => "capture-window",
        "repeat" => "capture-repeat-last",
        "menu" => "capture-menu",
        "scroll" => "capture-scrolling",
        "video" => "video-record-toggle",
        "steps" => "steps-record",
        "color" => "color-pick",
        "clipboard" => "bar-clipboard",
        "editor" => "nav-editor",
        "library" => "nav-library",
        "viewer" => "nav-viewer",
        "bar" => "bar-toggle",
        "none" => "bar-tray-none",
        _ => "tray-open",
    }
}

pub(super) fn available(
    id: &str,
    features: &phosframe_config::Features,
    previous_region: bool,
) -> bool {
    match id {
        "viewer" => features.image_viewer,
        "color" => features.color_picker,
        "clipboard" => features.open_clipboard,
        "bar" => features.compact_bar,
        "repeat" => previous_region,
        _ => true,
    }
}

impl App {
    /// The bar is measured again (buttons or layout changed).
    pub(super) fn bar_state_reset_size(&mut self) {
        self.bar_state.last_size = None;
    }

    /// The bar is on screen.
    pub(super) fn bar_visible(&self) -> bool {
        self.floating_panel && self.features.compact_bar
    }

    /// A full-screen program (game, presentation, video) is in front and the bar should step
    /// aside (checked at most once a second). Never during a recording.
    pub(super) fn bar_stepped_aside(&mut self, ctx: &egui::Context) -> bool {
        if !self.bar_cfg.hide_fullscreen || self.rec.is_some() || self.steps.rec.is_some() {
            return false;
        }
        if self
            .bar_state
            .fullscreen_checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            let now = crate::shell::fullscreen_app_in_front();
            if now != self.bar_state.fullscreen {
                test_log(&format!("bar full-screen program {now}"));
            }
            self.bar_state.fullscreen = now;
            self.bar_state.fullscreen_checked = Some(Instant::now());
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        self.bar_state.fullscreen
    }

    /// A new capture: the bar shows it at its end.
    pub(super) fn bar_set_last(&mut self, img: Arc<RgbaImage>) {
        self.bar_state.last_img = Some(img);
        self.bar_state.last_tex = None;
        self.bar_state_reset_size();
    }

    /// Main window → compact bar.
    pub(super) fn enter_compact(&mut self, ctx: &egui::Context) {
        if !self.features.compact_bar {
            return;
        }
        self.floating_panel = true;
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        test_log("compact bar on");
    }

    /// Compact bar → main window.
    pub(super) fn leave_compact(&mut self, ctx: &egui::Context) {
        self.floating_panel = false;
        self.show_window(ctx);
        test_log("compact bar off");
    }

    pub(super) fn toggle_compact(&mut self, ctx: &egui::Context) {
        if self.bar_visible() && self.hidden_to_tray {
            self.leave_compact(ctx);
        } else {
            self.enter_compact(ctx);
        }
    }

    /// Runs a bar button / tray action.
    pub(super) fn bar_action(&mut self, ctx: &egui::Context, id: &str) {
        if !matches!(self.flow, Flow::Idle)
            || !available(id, &self.features, self.cap.last_region.is_some())
        {
            return;
        }
        test_log(&format!("bar action {id}"));
        match id {
            "region" => self.start_capture(ctx, CapMode::Region),
            "fullscreen" => self.start_capture(ctx, CapMode::Fullscreen),
            "window" => self.start_capture(ctx, CapMode::WindowUnderCursor),
            "repeat" if self.cap.last_region.is_some() => {
                self.start_capture(ctx, CapMode::RepeatLast)
            }
            "menu" => {
                self.cap.pending_delay = Some(self.cap.delay.max(3));
                self.start_capture(ctx, CapMode::Menu);
            }
            "scroll" => self.start_capture(ctx, CapMode::Scroll),
            "video" => {
                if self.rec.is_some() {
                    self.stop_recording(ctx);
                } else {
                    self.start_capture(ctx, CapMode::VideoRegion);
                }
            }
            "steps" => {
                if self.steps.rec.is_some() {
                    self.steps_stop(ctx);
                } else {
                    self.steps_start(ctx);
                }
            }
            "color" if self.features.color_picker => self.start_capture(ctx, CapMode::ColorPick),
            "clipboard" => {
                if self.open_clipboard(ctx) {
                    self.show_window(ctx);
                }
            }
            "editor" | "library" | "viewer" => {
                let page = match id {
                    "editor" => Page::Editor,
                    "library" => Page::Library,
                    _ => Page::Viewer,
                };
                self.floating_panel = false;
                self.show_window(ctx);
                self.go(ctx, page);
            }
            "bar" => self.toggle_compact(ctx),
            "open" => self.show_window(ctx),
            _ => {}
        }
    }

    /// The tray icon was clicked (0 left, 1 middle, 2 double): the action chosen in the settings.
    /// A left click waits for the double-click time when a double click has its own action.
    pub(super) fn tray_click(&mut self, ctx: &egui::Context, which: u8) {
        let action = match which {
            0 => self.bar_cfg.tray_left.clone(),
            1 => self.bar_cfg.tray_middle.clone(),
            _ => self.bar_cfg.tray_double.clone(),
        };
        if which == 0 && self.bar_cfg.tray_double != "none" {
            self.bar_state.tray_left_at = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_millis(320));
            return;
        }
        if which == 2 {
            self.bar_state.tray_left_at = None;
        }
        self.run_tray_action(ctx, &action);
    }

    fn run_tray_action(&mut self, ctx: &egui::Context, action: &str) {
        match action {
            "none" => {}
            "window" => self.show_window(ctx),
            other => self.bar_action(ctx, other),
        }
    }

    /// Every frame: a delayed left click on the tray icon, the tray icon's recording state.
    pub(super) fn tray_tick(&mut self, ctx: &egui::Context) {
        if ctx.cumulative_frame_nr() > 5
            && let Some(a) = self.bar_state.pending_action.take()
        {
            self.bar_action(ctx, &a);
        }
        if let Some(t) = self.bar_state.tray_left_at {
            // the Windows double-click time is 500 ms by default; 300 ms feels responsive
            if t.elapsed() >= Duration::from_millis(300) {
                self.bar_state.tray_left_at = None;
                let a = self.bar_cfg.tray_left.clone();
                self.run_tray_action(ctx, &a);
            } else {
                ctx.request_repaint_after(Duration::from_millis(40));
            }
        }
        let state = match (&self.rec, &self.steps.rec) {
            (Some(s), _) => {
                let paused = s.rec.as_ref().is_some_and(|r| r.shared.clock.is_paused());
                let t = s.rec.as_ref().map(|r| r.elapsed()).unwrap_or_default();
                Some((
                    paused,
                    format!("{:02}:{:02}", t.as_secs() / 60, t.as_secs() % 60),
                ))
            }
            (None, Some(_)) => Some((
                self.steps.rec_paused,
                self.i18n.ta(
                    "steps-count",
                    &[("count", FluentValue::from(self.steps.guide.steps.len()))],
                ),
            )),
            _ => None,
        };
        if let Some(t) = &mut self.tray {
            t.show_state(
                state.as_ref().map(|(p, s)| (*p, s.as_str())),
                &self.i18n.t("tray-tooltip"),
            );
        }
        if state.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// Default place of the bar: top centre of the primary monitor (points).
    fn bar_default_pos(&self, ppp: f32, size: Vec2) -> Pos2 {
        self.monitors
            .iter()
            .find(|m| m.primary)
            .or(self.monitors.first())
            .map(|m| {
                pos2(
                    (m.x as f32 + m.width as f32 / 2.0) / ppp - size.x / 2.0,
                    m.y as f32 / ppp + 12.0,
                )
            })
            .unwrap_or(pos2(200.0, 12.0))
    }

    /// Saved place on a monitor that still exists, else the default.
    fn bar_start_pos(&self, ppp: f32, size: Vec2) -> Pos2 {
        for (name, x, y) in &self.bar_cfg.positions {
            if let Some(m) = self.monitors.iter().find(|m| &m.name == name) {
                let r = Rect::from_min_size(
                    pos2(m.x as f32 / ppp, m.y as f32 / ppp),
                    vec2(m.width as f32 / ppp, m.height as f32 / ppp),
                );
                if r.contains(pos2(*x + 8.0, *y + 8.0)) {
                    return pos2(*x, *y);
                }
            }
        }
        self.bar_default_pos(ppp, size)
    }

    /// After a move: snap to a near screen edge and remember the place for that monitor.
    fn bar_moved(&mut self, ctx: &egui::Context, vid: egui::ViewportId, r: Rect, ppp: f32) {
        let Some(m) = self.monitors.iter().find(|m| {
            Rect::from_min_size(
                pos2(m.x as f32 / ppp, m.y as f32 / ppp),
                vec2(m.width as f32 / ppp, m.height as f32 / ppp),
            )
            .contains(r.center())
        }) else {
            return;
        };
        let screen = Rect::from_min_size(
            pos2(m.x as f32 / ppp, m.y as f32 / ppp),
            vec2(m.width as f32 / ppp, m.height as f32 / ppp),
        );
        let screen = popup::work_area(r.center(), ppp).unwrap_or(screen);
        let mut p = r.min;
        if (r.left() - screen.left()).abs() < SNAP {
            p.x = screen.left();
        }
        if (screen.right() - r.right()).abs() < SNAP {
            p.x = screen.right() - r.width();
        }
        if (r.top() - screen.top()).abs() < SNAP {
            p.y = screen.top();
        }
        if (screen.bottom() - r.bottom()).abs() < SNAP {
            p.y = screen.bottom() - r.height();
        }
        if p != r.min {
            ctx.send_viewport_cmd_to(vid, ViewportCommand::OuterPosition(p));
        }
        let name = m.name.clone();
        self.bar_cfg.positions.retain(|(n, _, _)| *n != name);
        self.bar_cfg.positions.push((name, p.x, p.y));
        self.bar_state.last_pos = Some(p);
        test_log(&format!("bar moved to {:.0},{:.0}", p.x, p.y));
    }

    /// Every frame while the bar is on: draw it, run what was clicked.
    pub(super) fn bar_ui(&mut self, ctx: &egui::Context) {
        let p = self.p;
        let anim = self.anim();
        let ppp = ctx.pixels_per_point();
        let vid = egui::ViewportId::from_hash_of(BAR_WINDOW);
        let vertical = self.bar_cfg.vertical;
        let size = self.bar_state.last_size.unwrap_or(if vertical {
            vec2(48.0, 300.0)
        } else {
            vec2(300.0, 46.0)
        });
        let start = self.bar_start_pos(ppp, size);
        let builder = egui::ViewportBuilder::default()
            .with_title(BAR_WINDOW)
            .with_visible(false)
            .with_inner_size(size)
            .with_position(start)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_transparent(self.bar_cfg.fade)
            .with_taskbar(false);

        // what the bar shows: recording state, or the chosen buttons
        enum Mode {
            Video {
                secs: u64,
                paused: bool,
                mic: Option<(bool, f32)>,
            },
            Steps {
                count: usize,
                paused: bool,
            },
            Idle,
        }
        let mode = if let Some(s) = &self.rec {
            let r = s.rec.as_ref();
            Mode::Video {
                secs: r.map(|r| r.elapsed().as_secs()).unwrap_or(0),
                paused: r.is_some_and(|r| r.shared.clock.is_paused()),
                mic: r.filter(|_| s.opts.microphone).map(|r| {
                    (
                        r.shared
                            .mic_muted
                            .load(std::sync::atomic::Ordering::Relaxed),
                        r.shared
                            .mic_level
                            .load(std::sync::atomic::Ordering::Relaxed)
                            as f32
                            / 1000.0,
                    )
                }),
            }
        } else if self.steps.rec.is_some() {
            Mode::Steps {
                count: self.steps.guide.steps.len(),
                paused: self.steps.rec_paused,
            }
        } else {
            Mode::Idle
        };
        let code = match mode {
            Mode::Idle => 0,
            Mode::Video { .. } => 1,
            Mode::Steps { .. } => 2,
        };
        if code != self.bar_state.last_mode {
            self.bar_state.last_mode = code;
            test_log(&format!(
                "bar mode {}",
                ["buttons", "video", "steps"][code as usize]
            ));
        }
        let buttons: Vec<String> = self
            .bar_cfg
            .buttons
            .iter()
            .filter(|b| BAR_BUTTONS.contains(&b.as_str()))
            .filter(|b| available(b, &self.features, true))
            .cloned()
            .collect();
        let (shown, more): (Vec<String>, Vec<String>) = {
            let shown: Vec<String> = buttons.iter().take(MAX_VISIBLE).cloned().collect();
            let more = BAR_BUTTONS
                .iter()
                .map(|s| s.to_string())
                .filter(|b| {
                    !shown.contains(b)
                        && available(b, &self.features, self.cap.last_region.is_some())
                })
                .collect();
            (shown, more)
        };
        let label = |k: &str| self.i18n.t(k);
        let texts: Vec<(String, String)> = shown
            .iter()
            .chain(more.iter())
            .map(|b| (b.clone(), label(label_of(b))))
            .collect();
        let (
            t_expand,
            t_more,
            t_pause,
            t_resume,
            t_stop,
            t_mute,
            t_unmute,
            t_now,
            t_discard,
            t_finish,
            t_close,
        ) = (
            label("bar-expand"),
            label("bar-more"),
            label("video-pause"),
            label("video-resume"),
            label("video-stop"),
            label("bar-mic-mute"),
            label("bar-mic-unmute"),
            label("steps-add-now"),
            label("steps-discard-last"),
            label("steps-finish"),
            label("bar-close"),
        );
        let steps_count = |n: usize| {
            self.i18n
                .ta("steps-count", &[("count", FluentValue::from(n))])
        };
        let steps_text = if let Mode::Steps { count, .. } = mode {
            steps_count(count)
        } else {
            String::new()
        };
        let typing = self.features.typed_text.then(|| label("steps-bar-typing"));
        let discard = self.features.discard_step;
        let has_last = self.cap.last_region.is_some();
        let mut clicked: Option<String> = None;
        let btn = [28.0, 32.0, 40.0][self.bar_cfg.size.min(2) as usize];
        let labels = self.bar_cfg.labels;
        let fade = self.bar_cfg.fade.then_some(self.bar_cfg.idle_opacity);
        let profile_names: Vec<String> = self
            .bar_cfg
            .profiles
            .iter()
            .map(|pr| {
                if pr.name.starts_with("bar-profile-") {
                    self.i18n.t(&pr.name)
                } else {
                    pr.name.clone()
                }
            })
            .collect();
        let active = self.bar_cfg.active;
        let mut switch_to: Option<usize> = None;
        let t_profile = self.i18n.t("bar-profile");
        let t_last = self.i18n.t("bar-last-shot");
        if self.bar_cfg.last_shot
            && self.bar_state.last_tex.is_none()
            && let Some(img) = &self.bar_state.last_img
        {
            let t = image::imageops::thumbnail(
                &**img,
                (img.width() * 30 / img.height().max(1)).clamp(16, 60),
                30,
            );
            self.bar_state.last_tex = Some(phosframe_editor::load_texture(
                ctx,
                "bar-last",
                &t,
                egui::TextureOptions::LINEAR,
            ));
        }
        let last_tex = self
            .bar_state
            .last_tex
            .as_ref()
            .filter(|_| self.bar_cfg.last_shot)
            .map(|t| (t.id(), t.resolution_vec2()));
        let mut last_act: Option<u8> = None;
        let mut rec_act: Option<&str> = None;
        let mut want: Option<Vec2> = None;
        let mut moved: Option<Rect> = None;
        let last_pos = self.bar_state.last_pos;
        let menu_open = self.bar_state.menu.as_ref().map(|m| m.kind);
        let mut open_menu: Option<(BarMenuKind, Rect)> = None;
        let mut more_rect: Option<Rect> = None;
        let mut bar_ppp = ppp;
        let mut origin = Pos2::ZERO;
        let mut bar_size = Vec2::ZERO;

        ctx.show_viewport_immediate(vid, builder, |vctx, _| {
            bar_ppp = vctx.pixels_per_point();
            origin = vctx
                .input(|i| i.viewport().inner_rect.map(|r| r.min))
                .unwrap_or(Pos2::ZERO);
            bar_size = vctx.content_rect().size();
            let hovered = vctx.input(|i| i.pointer.hover_pos().is_some());
            let frame = egui::Frame::new()
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
                .inner_margin(egui::Margin::same(5));
            // a vertical bar is laid out centred from the root on, so it is only as wide as its
            // widest button (a centred child of a left-aligned Ui would take the whole width)
            let layout = if vertical {
                egui::Layout::top_down(egui::Align::Center)
            } else {
                egui::Layout::top_down(egui::Align::Min)
            };
            let mut ui = egui::Ui::new(
                vctx.clone(),
                Id::unique("bar-root"),
                egui::UiBuilder::new()
                    .max_rect(vctx.content_rect())
                    .layout(layout),
            );
            // faded while the mouse is elsewhere (not while recording)
            if let Some(o) = fade
                && !hovered
                && matches!(mode, Mode::Idle)
            {
                ui.multiply_opacity(o);
            }
            let mut content = |ui: &mut Ui| {
                let mut body = |ui: &mut Ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    // drag handle: moving the bar
                    let (r, resp) = ui.allocate_exact_size(
                        if vertical {
                            vec2(34.0, 18.0)
                        } else {
                            vec2(18.0, 34.0)
                        },
                        Sense::click_and_drag(),
                    );
                    let bar_mark = if vertical {
                        Rect::from_center_size(r.center(), vec2(18.0, 4.0))
                    } else {
                        Rect::from_center_size(r.center(), vec2(4.0, 18.0))
                    };
                    ui.painter()
                        .rect_filled(bar_mark, CornerRadius::ZERO, p.accent);
                    if resp.drag_started() {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if resp.double_clicked() {
                        rec_act = Some("expand");
                    }
                    match mode {
                        Mode::Video { secs, paused, mic } => {
                            let col = if paused { p.warning } else { p.danger };
                            let blink = video_page::recording_dot(
                                anim.enabled,
                                paused,
                                vctx.input(|i| i.time),
                            );
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 30.0), Sense::hover());
                            if blink {
                                ui.painter().circle_filled(r.center(), 5.0, col);
                            }
                            ui.label(
                                egui::RichText::new(format!("{:02}:{:02}", secs / 60, secs % 60))
                                    .font(mono(14.0))
                                    .color(p.text),
                            );
                            if icon_button(
                                ui,
                                &p,
                                &anim,
                                if paused { Icon::Play } else { Icon::Timer },
                                paused,
                                true,
                                if paused { &t_resume } else { &t_pause },
                                30.0,
                            )
                            .clicked()
                            {
                                rec_act = Some("pause");
                            }
                            if icon_button(ui, &p, &anim, Icon::Rect, false, true, &t_stop, 30.0)
                                .clicked()
                            {
                                rec_act = Some("stop");
                            }
                            if let Some((muted, level)) = mic {
                                // microphone: level meter, click mutes / unmutes
                                let (r, resp) =
                                    ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                                let c = if muted { p.text3 } else { p.accent };
                                ui.painter().rect_stroke(
                                    Rect::from_center_size(
                                        r.center() - vec2(0.0, 3.0),
                                        vec2(8.0, 14.0),
                                    ),
                                    CornerRadius::same(4),
                                    Stroke::new(1.5, c),
                                    StrokeKind::Inside,
                                );
                                if !muted {
                                    let h = 12.0 * level.clamp(0.0, 1.0);
                                    ui.painter().rect_filled(
                                        Rect::from_min_max(
                                            pos2(r.center().x - 2.0, r.center().y + 3.0 - h),
                                            pos2(r.center().x + 2.0, r.center().y + 3.0),
                                        ),
                                        CornerRadius::ZERO,
                                        c,
                                    );
                                } else {
                                    ui.painter().line_segment(
                                        [
                                            r.left_top() + vec2(7.0, 7.0),
                                            r.right_bottom() - vec2(7.0, 7.0),
                                        ],
                                        Stroke::new(1.5, p.danger),
                                    );
                                }
                                let name = if muted { &t_unmute } else { &t_mute };
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                                });
                                widgets::focus_ring(ui, &resp, &p);
                                if resp.on_hover_text(name).clicked() {
                                    rec_act = Some("mic");
                                }
                            }
                        }
                        Mode::Steps { paused, .. } => {
                            let col = if paused { p.warning } else { p.accent };
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 30.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0, col);
                            ui.label(
                                egui::RichText::new(&steps_text)
                                    .font(theme::font::num())
                                    .color(p.text),
                            );
                            if let Some(t) = &typing {
                                ui.label(
                                    egui::RichText::new(t)
                                        .font(theme::font::label())
                                        .color(p.warning),
                                );
                            }
                            if icon_button(
                                ui,
                                &p,
                                &anim,
                                if paused { Icon::Play } else { Icon::Timer },
                                paused,
                                true,
                                if paused { &t_resume } else { &t_pause },
                                30.0,
                            )
                            .clicked()
                            {
                                rec_act = Some("s-pause");
                            }
                            if icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Capture,
                                false,
                                !paused,
                                &t_now,
                                30.0,
                            )
                            .clicked()
                            {
                                rec_act = Some("s-now");
                            }
                            if discard
                                && icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Undo,
                                    false,
                                    true,
                                    &t_discard,
                                    30.0,
                                )
                                .clicked()
                            {
                                rec_act = Some("s-discard");
                            }
                            if icon_button(ui, &p, &anim, Icon::Rect, false, true, &t_finish, 30.0)
                                .clicked()
                            {
                                rec_act = Some("s-finish");
                            }
                        }
                        Mode::Idle => {
                            // profile: a letter, click for the list
                            if profile_names.len() > 1 {
                                let letter: String = profile_names
                                    .get(active)
                                    .and_then(|n| n.chars().next())
                                    .map(|c| c.to_uppercase().collect())
                                    .unwrap_or_default();
                                let resp = ui.add(
                                    egui::Button::new(
                                        egui::RichText::new(letter)
                                            .font(theme::font::num())
                                            .color(p.accent),
                                    )
                                    .min_size(vec2(btn, btn))
                                    .selected(menu_open == Some(BarMenuKind::Profile)),
                                );
                                widgets::name(&resp, &t_profile);
                                let r = resp.rect;
                                if resp.on_hover_text(&t_profile).clicked() {
                                    open_menu = Some((BarMenuKind::Profile, r));
                                }
                            }
                            for (id, text) in texts.iter().take(shown.len()) {
                                let enabled = id != "repeat" || has_last;
                                let resp = if labels {
                                    button(
                                        ui,
                                        &p,
                                        &anim,
                                        BtnKind::Ghost,
                                        Some(icon_of(id)),
                                        text,
                                        enabled,
                                    )
                                } else {
                                    icon_button(
                                        ui,
                                        &p,
                                        &anim,
                                        icon_of(id),
                                        false,
                                        enabled,
                                        text,
                                        btn,
                                    )
                                };
                                if resp.clicked() {
                                    clicked = Some(id.clone());
                                }
                            }
                            // the last capture: click opens it in the editor, drag hands it on
                            if let Some((tid, size)) = last_tex {
                                let k = (btn - 2.0) / size.y.max(1.0);
                                let (r, resp) =
                                    ui.allocate_exact_size(size * k, Sense::click_and_drag());
                                ui.painter().image(
                                    tid,
                                    r,
                                    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                ui.painter().rect_stroke(
                                    r,
                                    CornerRadius::ZERO,
                                    Stroke::new(1.0, p.border_strong),
                                    StrokeKind::Inside,
                                );
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, &t_last)
                                });
                                widgets::focus_ring(ui, &resp, &p);
                                let resp = resp.on_hover_text(&t_last);
                                if resp.drag_started() {
                                    last_act = Some(2);
                                } else if resp.clicked() {
                                    last_act = Some(1);
                                }
                            }
                            // "…": every other action, and closing the bar
                            let resp = icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::More,
                                menu_open == Some(BarMenuKind::More),
                                true,
                                &t_more,
                                btn,
                            );
                            more_rect = Some(resp.rect);
                            if resp.clicked() {
                                open_menu = Some((BarMenuKind::More, resp.rect));
                            }
                        }
                    }
                    if icon_button(ui, &p, &anim, Icon::Maximize, false, true, &t_expand, btn)
                        .clicked()
                    {
                        rec_act = Some("expand");
                    }
                };
                if vertical {
                    body(ui);
                } else {
                    ui.horizontal(body);
                }
            };
            let bar_rect = if vertical {
                // the frame is painted behind a centred column afterwards. The column has no
                // width of its own: a centred egui layout counts its whole width as used, so a
                // zero-wide one at the middle makes it exactly as wide as its widest item.
                let bg = ui.painter().add(egui::Shape::Noop);
                let m = ui.max_rect().shrink(5.0);
                let c = m.center().x;
                let mut col = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_x_y_ranges(c..=c, m.y_range()))
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );
                col.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                content(&mut col);
                let r = col.min_rect().expand(5.0);
                ui.painter().set(
                    bg,
                    egui::epaint::RectShape::new(
                        r,
                        CornerRadius::ZERO,
                        p.bg,
                        Stroke::new(1.0, p.accent.gamma_multiply(0.6)),
                        StrokeKind::Inside,
                    ),
                );
                r
            } else {
                frame.show(&mut ui, content).response.rect
            };
            // the window is exactly as large as the bar: no invisible area that takes clicks
            let need = bar_rect.size() + vec2(2.0, 2.0);
            want = Some(need);
            if let Some(path) = std::env::var_os("PHOSFRAME_BAR_FRAME") {
                let key = Id::unique("bar-first-frame");
                if !vctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
                    vctx.data_mut(|d| d.insert_temp(key, true));
                    vctx.send_viewport_cmd(ViewportCommand::Screenshot(
                        egui::ScreenshotCallback::new(move |image| {
                            let bytes = image.pixels().iter().flat_map(|c| c.to_array()).collect();
                            if let Some(frame) = RgbaImage::from_raw(
                                image.width() as u32,
                                image.height() as u32,
                                bytes,
                            ) {
                                let _ = frame.save(&path);
                            }
                        }),
                    ));
                    vctx.request_repaint();
                }
            }
            if (vctx.content_rect().size() - need).length() < 1.5
                && let Some(hwnd) = video_page::own_window(BAR_WINDOW)
            {
                use windows::Win32::UI::WindowsAndMessaging::{
                    IsWindowVisible, SW_SHOWNOACTIVATE, ShowWindow,
                };
                // The ready bar must not take activation back from its own menu.
                // SAFETY: this is our own borderless bar on the UI thread.
                unsafe {
                    if !IsWindowVisible(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
            // the end of a move (the pointer is up again and the place changed)
            let (outer, down) = vctx.input(|i| (i.viewport().outer_rect, i.pointer.any_down()));
            if let Some(r) = outer
                && !down
                && last_pos.is_none_or(|lp| (lp - r.min).length() > 1.0)
            {
                moved = Some(r);
            }
        });

        if let Some(need) = want
            && self
                .bar_state
                .last_size
                .is_none_or(|s| (s - need).length() > 0.5)
        {
            self.bar_state.last_size = Some(need);
            ctx.send_viewport_cmd_to(vid, ViewportCommand::InnerSize(need));
        }
        // a menu opens beside the whole bar, not just beside its button
        let to_screen = |r: Rect| {
            let r = r.translate(origin.to_vec2());
            if vertical {
                Rect::from_x_y_ranges(origin.x..=origin.x + bar_size.x, r.y_range())
            } else {
                Rect::from_x_y_ranges(r.x_range(), origin.y..=origin.y + bar_size.y)
            }
        };
        self.bar_state.more_anchor = more_rect.map(to_screen);
        if let Some((kind, r)) = open_menu {
            let just_closed = self.bar_state.menu_closed.take() == Some(kind);
            if menu_open == Some(kind) || just_closed {
                self.bar_state.menu = None;
            } else {
                self.bar_state.menu = Some(BarMenu {
                    kind,
                    st: popup::PopupState::new(to_screen(r)),
                });
                test_log(&format!("bar menu {kind:?}"));
            }
        }
        if !ctx.input_for(vid, |i| i.pointer.any_down()) {
            self.bar_state.menu_closed = None;
        }
        if !matches!(mode, Mode::Idle) {
            self.bar_state.menu = None;
        }
        if let Some(mut menu) = self.bar_state.menu.take() {
            #[derive(Clone, Copy)]
            enum Choice<'a> {
                Profile(usize),
                Action(&'a str),
                Close,
            }
            let (title, entries): (&str, Vec<_>) = match menu.kind {
                BarMenuKind::Profile => (
                    &t_profile,
                    profile_names
                        .iter()
                        .enumerate()
                        .map(|(i, n)| (n.as_str(), i == active, Choice::Profile(i)))
                        .collect(),
                ),
                BarMenuKind::More => (
                    &t_more,
                    texts
                        .iter()
                        .skip(shown.len())
                        .map(|(id, t)| (t.as_str(), false, Choice::Action(id.as_str())))
                        .collect(),
                ),
            };
            let mut items: Vec<_> = entries
                .iter()
                .map(|(t, s, action)| popup::MenuItem::Button {
                    action: *action,
                    text: t,
                    selected: *s,
                })
                .collect();
            if menu.kind == BarMenuKind::More {
                if !items.is_empty() {
                    items.push(popup::MenuItem::Separator);
                }
                items.push(popup::MenuItem::Button {
                    action: Choice::Close,
                    text: &t_close,
                    selected: false,
                });
            }
            let screens: Vec<_> = popup::work_area(menu.st.anchor.center(), bar_ppp)
                .into_iter()
                .collect();
            let out = popup::menu_window(
                ctx,
                &p,
                BAR_MENU_WINDOW,
                &mut menu.st,
                title,
                &mut items,
                vertical,
                &screens,
                vid,
                bar_ppp,
            );
            let (picked, close) = (out.picked, out.close);
            match picked {
                Some(Choice::Profile(i)) => switch_to = Some(i),
                Some(Choice::Action(id)) => clicked = Some(id.to_owned()),
                Some(Choice::Close) => rec_act = Some("close"),
                None => {}
            }
            if picked.is_none() && close {
                if ctx.input_for(vid, |i| i.pointer.any_down()) {
                    self.bar_state.menu_closed = Some(menu.kind);
                }
            } else if picked.is_none() {
                self.bar_state.menu = Some(menu);
            }
        }
        if let Some(r) = moved {
            self.bar_state.menu = None;
            if self.bar_state.last_pos.is_none() {
                self.bar_state.last_pos = Some(r.min); // first frame: just where it was put
            } else {
                self.bar_moved(ctx, vid, r, bar_ppp);
            }
        }
        // PHOSFRAME_BAR_SHOW (test instance only): leave it capturable, for a visual check
        if !self.bar_state.excluded && std::env::var_os("PHOSFRAME_BAR_SHOW").is_none() {
            // never on a capture or in a recording of its own
            self.bar_state.excluded = video_page::exclude_from_capture(BAR_WINDOW);
            if self.bar_state.excluded {
                test_log("bar excluded from capture");
            }
        }
        match rec_act {
            Some("pause") => self.toggle_pause(),
            Some("stop") => self.stop_recording(ctx),
            Some("mic") => {
                if let Some(r) = self.rec.as_ref().and_then(|s| s.rec.as_ref()) {
                    let m = &r.shared.mic_muted;
                    let now = !m.load(std::sync::atomic::Ordering::Relaxed);
                    m.store(now, std::sync::atomic::Ordering::Relaxed);
                    test_log(&format!("bar mic muted {now}"));
                }
            }
            Some("s-pause") => self.steps_act(ctx, 1),
            Some("s-now") => self.steps_act(ctx, 2),
            Some("s-finish") => self.steps_act(ctx, 3),
            Some("s-discard") => self.steps_act(ctx, 4),
            Some("expand") => self.leave_compact(ctx),
            Some("close") => {
                self.floating_panel = false;
                if self.hidden_to_tray {
                    // the bar was the only window: the main window comes back
                    self.show_window(ctx);
                }
            }
            _ => {}
        }
        if let Some(id) = clicked {
            self.bar_action(ctx, &id);
        }
        if let Some(i) = switch_to {
            self.bar_cfg.active = i;
            self.bar_cfg.normalise();
            self.bar_state_reset_size();
            test_log(&format!("bar profile {i}"));
        }
        match (last_act, self.bar_state.last_img.clone()) {
            (Some(1), Some(img)) => {
                let title = format!("Phosframe_{}", local_stamp());
                self.doc = Some(Doc::new(ctx, title, img, self.i18n.t("history-initial")));
                self.floating_panel = false;
                self.show_window(ctx);
                self.go(ctx, Page::Editor);
            }
            (Some(2), Some(img)) => {
                let path = crate::shell::drag_path(&format!("Phosframe_{}", local_stamp()));
                if img.save(&path).is_ok()
                    && let Err(e) = crate::shell::drag_files(self.hwnd, &[path])
                {
                    tracing::warn!("drag: {e}");
                }
            }
            _ => {}
        }
        if !matches!(mode, Mode::Idle) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.bar_demo(ctx, vid, ppp);
    }

    fn bar_demo(&mut self, ctx: &egui::Context, vid: egui::ViewportId, ppp: f32) {
        let Some((stage, t0)) = self.bar_state.demo else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(50));
        if t0.elapsed() < Duration::from_millis(1200) {
            return;
        }
        let rect = ctx.input_for(vid, |i| i.viewport().outer_rect);
        match stage {
            0 => {
                test_log(&format!(
                    "bar demo: visible main_hidden={} excluded={} size={:?}",
                    self.hidden_to_tray,
                    self.bar_state.excluded,
                    self.bar_state.last_size.map(|s| (s.x.round(), s.y.round()))
                ));
                // 6 points away from the left edge of the primary monitor: must snap to it
                if let Some(m) = self
                    .monitors
                    .iter()
                    .find(|m| m.primary)
                    .or(self.monitors.first())
                {
                    let target = pos2(m.x as f32 / ppp + 6.0, m.y as f32 / ppp + 120.0);
                    ctx.send_viewport_cmd_to(vid, ViewportCommand::OuterPosition(target));
                }
                self.bar_state.demo = Some((1, Instant::now()));
            }
            1 => {
                let left = self
                    .monitors
                    .iter()
                    .find(|m| m.primary)
                    .or(self.monitors.first())
                    .map(|m| m.x as f32 / ppp)
                    .unwrap_or(0.0);
                test_log(&format!(
                    "bar demo: snapped={} saved={}",
                    rect.is_some_and(|r| (r.left() - left).abs() < 1.5),
                    self.bar_cfg.positions.len()
                ));
                // profiles: switching changes the buttons
                let before = self.bar_cfg.buttons.clone();
                self.bar_cfg.active = (self.bar_cfg.active + 1) % self.bar_cfg.profiles.len();
                self.bar_cfg.normalise();
                test_log(&format!(
                    "bar demo: profile {} buttons changed={} last_shot={}",
                    self.bar_cfg.active,
                    before != self.bar_cfg.buttons,
                    self.bar_state.last_tex.is_some()
                ));
                self.bar_state.demo = Some((2, Instant::now()));
            }
            2 => {
                // the "…" menu opens in its own window, whole and on the screen
                if let Some(a) = self.bar_state.more_anchor {
                    self.bar_state.menu = Some(BarMenu {
                        kind: BarMenuKind::More,
                        st: popup::PopupState::new(a),
                    });
                }
                self.bar_state.demo = Some((3, Instant::now()));
            }
            3 => {
                let mvid = egui::ViewportId::from_hash_of(BAR_MENU_WINDOW);
                let menu = ctx.input_for(mvid, |i| i.viewport().outer_rect);
                let screens: Vec<Rect> = self
                    .monitors
                    .iter()
                    .map(|m| {
                        Rect::from_min_size(
                            pos2(m.x as f32 / ppp, m.y as f32 / ppp),
                            vec2(m.width as f32 / ppp, m.height as f32 / ppp),
                        )
                    })
                    .collect();
                test_log(&format!(
                    "bar demo: menu open={} on_screen={} size={:?}",
                    self.bar_state.menu.is_some(),
                    menu.is_some_and(|r| screens.iter().any(|s| s.expand(1.0).contains_rect(r))),
                    menu.map(|r| (r.width().round(), r.height().round()))
                ));
                self.bar_state.menu = None;
                self.leave_compact(ctx);
                self.bar_state.demo = None;
                self.script.auto_exit_at = Some(Instant::now() + Duration::from_millis(500));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod feature_tests {
    use super::*;
    #[test]
    fn disabled_actions_cannot_be_offered_or_dispatched() {
        let f = phosframe_config::Features {
            image_viewer: false,
            color_picker: false,
            compact_bar: false,
            open_clipboard: false,
            ..Default::default()
        };
        for id in ["color", "viewer", "clipboard", "bar", "repeat"] {
            assert!(!available(id, &f, false));
        }
        assert!(available("repeat", &f, true));
        assert!(available("region", &f, false));
    }
}
