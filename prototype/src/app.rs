//! Prototype shell: custom title bar, navigation, pages, capture flow.

use crate::capture::{self, MonitorInfo, WindowInfo};
use crate::editor::{Doc, Tool};
use crate::i18n::{I18n, Lang};
use crate::theme::{self, Palette, ThemeMode, bold, mono, radius, sans, space};
use crate::widgets::{self, Anim, BtnKind, Icon, ascii_frame, button, chip, icon_button, lerp_color};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, ViewportCommand, pos2, vec2,
};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use fluent_bundle::FluentValue;
use image::RgbaImage;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Capture,
    Editor,
    Library,
    Video,
    Steps,
    Settings,
    Design,
}

impl Page {
    const MAIN: [Page; 5] = [Page::Capture, Page::Editor, Page::Library, Page::Video, Page::Steps];
    fn icon(self) -> Icon {
        match self {
            Page::Capture => Icon::Capture,
            Page::Editor => Icon::Editor,
            Page::Library => Icon::Library,
            Page::Video => Icon::Video,
            Page::Steps => Icon::Steps,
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
            Page::Settings => "nav-settings",
            Page::Design => "nav-design",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CapMode {
    Region,
    Fullscreen,
    Window(u32),
}

enum Flow {
    Idle,
    Countdown { mode: CapMode, until: Instant },
    Hiding { mode: CapMode, at: Instant },
    /// `target`: monitor rect in points the overlay window must cover before a selection is accepted.
    Selecting { img: Arc<RgbaImage>, tex: TextureHandle, start: Option<Pos2>, now: Option<Pos2>, target: Rect },
}

struct LibItem {
    title: String,
    kind: &'static str,
    image: Arc<RgbaImage>,
    thumb: TextureHandle,
    time: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdTab {
    Canvas,
    Props,
    Objects,
    History,
}

pub struct App {
    i18n: I18n,
    mode: ThemeMode,
    p: Palette,
    anim_on: bool,
    crt: bool,
    crt_intensity: f32,
    glow: bool,
    ui_scale: f32,
    page: Page,
    page_t0: f64,
    boot_t0: Option<f64>,
    flow: Flow,
    delay: u32,
    monitors: Vec<MonitorInfo>,
    windows: Vec<WindowInfo>,
    library: Vec<LibItem>,
    doc: Option<Doc>,
    dock: DockState<EdTab>,
    search: String,
    restore: Option<(Rect, bool)>,
    capture_seq: u32,
    error: Option<(String, f64)>,
    demo_toggle: bool,
    demo_text: String,
    demo_slider: f32,
    /// Dev hook (env SLIPTOFF_SHOT): render, save a PNG of the window, exit. Used for visual regression checks.
    shot: Option<(String, Arc<std::sync::atomic::AtomicBool>, bool)>,
    pending_auto: Option<CapMode>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let mode = ThemeMode::Dark;
        theme::apply(&cc.egui_ctx, mode);
        let mut dock = DockState::new(vec![EdTab::Canvas]);
        let [_, right] = dock.main_surface_mut().split_right(NodeIndex::root(), 0.77, vec![EdTab::Props, EdTab::Objects]);
        dock.main_surface_mut().split_below(right, 0.58, vec![EdTab::History]);
        Self {
            i18n: I18n::new(Lang::detect_system()),
            mode,
            p: Palette::for_mode(mode),
            anim_on: true,
            crt: true,
            crt_intensity: 0.5,
            glow: true,
            ui_scale: 1.0,
            page: Page::Capture,
            page_t0: 0.0,
            boot_t0: None,
            flow: Flow::Idle,
            delay: 0,
            monitors: capture::monitors(),
            windows: capture::windows(),
            library: vec![],
            doc: None,
            dock,
            search: String::new(),
            restore: None,
            capture_seq: 0,
            error: None,
            demo_toggle: true,
            demo_text: "SlipTöff".into(),
            demo_slider: 0.6,
            pending_auto: None,
            shot: std::env::var("SLIPTOFF_SHOT").ok().map(|p| (p, Arc::new(std::sync::atomic::AtomicBool::new(false)), false)),
        }
    }

    /// Applies the SLIPTOFF_* environment overrides used by the scripted screenshot checks.
    pub fn with_env(mut self, ctx: &egui::Context) -> Self {
        if let Ok(l) = std::env::var("SLIPTOFF_LANG") {
            if let Some(l) = Lang::ALL.into_iter().find(|x| x.code() == l) {
                self.i18n.lang = l;
            }
        }
        if std::env::var("SLIPTOFF_THEME").as_deref() == Ok("light") {
            self.set_theme(ctx, ThemeMode::Light);
        }
        if std::env::var("SLIPTOFF_DEMO").is_ok() || std::env::var("SLIPTOFF_SHOT").is_ok() {
            // scripted screenshots must not leak the real desktop: show sample window titles
            self.windows = [("Jelentés_2026_Q4.xlsx – Excel", "EXCEL.EXE"), ("Projektterv – Word", "WINWORD.EXE"), ("Beállítások", "SystemSettings.exe")]
                .into_iter()
                .enumerate()
                .map(|(i, (t, a))| WindowInfo { id: 0xDEAD_0000 + i as u32, title: t.into(), app: a.into(), width: 1920, height: 1040 })
                .collect();
        }
        if std::env::var("SLIPTOFF_DEMO").is_ok() {
            let img = Arc::new(demo_image());
            let mut d = Doc::new(ctx, "SlipTöff_demo".into(), img, self.i18n.t("history-initial"));
            d.demo_annotations(&self.i18n);
            self.doc = Some(d);
        }
        self.page = match std::env::var("SLIPTOFF_PAGE").as_deref() {
            Ok("editor") => Page::Editor,
            Ok("library") => Page::Library,
            Ok("settings") => Page::Settings,
            Ok("design") => Page::Design,
            Ok("video") => Page::Video,
            _ => Page::Capture,
        };
        if let Ok(a) = std::env::var("SLIPTOFF_AUTOCAPTURE") {
            self.boot_t0 = Some(-1000.0);
            let ctx2 = ctx.clone();
            let mode = if a == "fullscreen" { CapMode::Fullscreen } else { CapMode::Region };
            self.pending_auto = Some(mode);
            let _ = ctx2;
        }
        if self.shot.is_some() && std::env::var("SLIPTOFF_BOOT").is_err() {
            self.boot_t0 = Some(-1000.0);
        }
        self
    }

    fn anim(&self) -> Anim {
        Anim { enabled: self.anim_on }
    }

    fn go(&mut self, ctx: &egui::Context, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_t0 = ctx.input(|i| i.time);
            if page == Page::Capture {
                self.windows = capture::windows();
                self.monitors = capture::monitors();
            }
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.mode = mode;
        self.p = Palette::for_mode(mode);
        theme::apply(ctx, mode);
    }

    // ------------------------------------------------------------ capture flow

    fn start_capture(&mut self, ctx: &egui::Context, mode: CapMode) {
        let vp = ctx.input(|i| i.viewport().clone());
        if let Some(r) = vp.outer_rect {
            test_log(&format!("before outer={r:?}"));
            self.restore = Some((r, vp.maximized.unwrap_or(false)));
        }
        if self.delay > 0 {
            self.flow = Flow::Countdown { mode, until: Instant::now() + Duration::from_secs(self.delay as u64) };
        } else {
            self.hide_for_capture(ctx, mode);
        }
    }

    fn hide_for_capture(&mut self, ctx: &egui::Context, mode: CapMode) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        // give DWM time to remove our window from the composition before grabbing pixels
        self.flow = Flow::Hiding { mode, at: Instant::now() + Duration::from_millis(280) };
        ctx.request_repaint();
    }

    fn finish_capture(&mut self, ctx: &egui::Context, img: RgbaImage, kind: &'static str) {
        test_log(&format!("capture-ok kind={kind} size={}x{}", img.width(), img.height()));
        self.restore_window(ctx);
        self.capture_seq += 1;
        let title = format!("SlipTöff_{:03}", self.capture_seq);
        let img = Arc::new(img);
        let thumb = make_thumb(ctx, &title, &img);
        let now = chrono_like_now();
        self.library.push(LibItem { title: title.clone(), kind, image: img.clone(), thumb, time: now });
        self.doc = Some(Doc::new(ctx, title, img.clone(), self.i18n.t("history-initial")));
        if let Some(d) = &mut self.doc {
            d.toast = Some((
                self.i18n.ta("capture-done", &[("width", FluentValue::from(img.width())), ("height", FluentValue::from(img.height()))]),
                ctx.input(|i| i.time),
            ));
        }
        self.flow = Flow::Idle;
        self.go(ctx, Page::Editor);
    }

    fn restore_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        if let Some((r, maximized)) = self.restore.take() {
            if maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(r.min));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(r.size()));
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn fail_capture(&mut self, ctx: &egui::Context, err: String) {
        test_log(&format!("capture-error {err}"));
        self.restore_window(ctx);
        self.flow = Flow::Idle;
        self.error = Some((self.i18n.ta("capture-error", &[("error", FluentValue::from(err))]), ctx.input(|i| i.time)));
    }

    fn drive_flow(&mut self, ctx: &egui::Context) {
        match &self.flow {
            Flow::Countdown { mode, until } => {
                let (mode, until) = (*mode, *until);
                if Instant::now() >= until {
                    self.hide_for_capture(ctx, mode);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            Flow::Hiding { mode, at } => {
                let (mode, at) = (*mode, *at);
                if Instant::now() < at {
                    ctx.request_repaint_after(Duration::from_millis(30));
                    return;
                }
                match mode {
                    CapMode::Fullscreen => match capture::capture_monitor_under_cursor() {
                        Ok((img, _, _)) => self.finish_capture(ctx, img, "capture-fullscreen"),
                        Err(e) => self.fail_capture(ctx, e),
                    },
                    CapMode::Window(id) => match capture::capture_window(id) {
                        Ok(img) => self.finish_capture(ctx, img, "capture-window"),
                        Err(e) => self.fail_capture(ctx, e),
                    },
                    CapMode::Region => match capture::capture_monitor_under_cursor() {
                        Ok((img, mx, my)) => {
                            let tex = crate::editor::load_texture(ctx, "region-shot", &img, egui::TextureOptions::NEAREST);
                            // place the window on the captured monitor, then go borderless fullscreen there
                            let ppp = ctx.pixels_per_point();
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                            let target = Rect::from_min_size(pos2(mx as f32 / ppp, my as f32 / ppp), vec2(img.width() as f32 / ppp, img.height() as f32 / ppp));
                            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target.min));
                            ctx.send_viewport_cmd(ViewportCommand::InnerSize(target.size()));
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                            self.flow = Flow::Selecting { img: Arc::new(img), tex, start: None, now: None, target };
                        }
                        Err(e) => self.fail_capture(ctx, e),
                    },
                }
            }
            _ => {}
        }
    }

    fn region_ui(&mut self, ui: &mut Ui) {
        let p = self.p;
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        let Flow::Selecting { img, tex, start, now, target } = &mut self.flow else { return };
        // The window may still be settling (move/resize is asynchronous); keep asking until it covers the monitor.
        let ready = (rect.size() - target.size()).length() < 2.0;
        if !ready {
            let ctx = ui.ctx();
            let ppp = ctx.pixels_per_point();
            let _ = ppp;
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target.min));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(target.size()));
            ctx.request_repaint();
        }
        let painter = ui.painter();
        painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        let sx = img.width() as f32 / rect.width();
        let sy = img.height() as f32 / rect.height();
        let hover = resp.hover_pos().or(resp.interact_pointer_pos());
        if resp.drag_started() {
            *start = hover;
        }
        if resp.dragged() || resp.drag_started() {
            *now = hover;
        }
        let sel = match (*start, *now) {
            (Some(a), Some(b)) => Some(Rect::from_two_pos(a, b)),
            _ => None,
        };
        // dim everything outside the selection
        let dim = Color32::from_black_alpha(130);
        match sel {
            Some(s) => {
                painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.max.x, s.min.y)), CornerRadius::ZERO, dim);
                painter.rect_filled(Rect::from_min_max(pos2(rect.min.x, s.max.y), rect.max), CornerRadius::ZERO, dim);
                painter.rect_filled(Rect::from_min_max(pos2(rect.min.x, s.min.y), pos2(s.min.x, s.max.y)), CornerRadius::ZERO, dim);
                painter.rect_filled(Rect::from_min_max(pos2(s.max.x, s.min.y), pos2(rect.max.x, s.max.y)), CornerRadius::ZERO, dim);
                widgets::glow_rect(painter, s, 0, p.glow, 1.2);
                painter.rect_stroke(s, CornerRadius::ZERO, Stroke::new(1.5, p.accent), StrokeKind::Outside);
                let label = format!("{} × {}", (s.width() * sx).round(), (s.height() * sy).round());
                let g = painter.layout_no_wrap(label, mono(12.0), p.on_accent);
                let lr = Rect::from_min_size(s.left_top() - vec2(0.0, g.size().y + 8.0), g.size() + vec2(12.0, 6.0));
                painter.rect_filled(lr, CornerRadius::same(3), p.accent);
                painter.galley(lr.min + vec2(6.0, 3.0), g, p.on_accent);
            }
            None => {
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(70));
            }
        }
        // crosshair + magnifier
        if let Some(h) = hover {
            let cl = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
            painter.line_segment([pos2(rect.left(), h.y), pos2(rect.right(), h.y)], cl);
            painter.line_segment([pos2(h.x, rect.top()), pos2(h.x, rect.bottom())], cl);
            let mag = 132.0;
            let zoom = 8.0;
            let mut mpos = h + vec2(24.0, 24.0);
            if mpos.x + mag > rect.right() {
                mpos.x = h.x - 24.0 - mag;
            }
            if mpos.y + mag + 22.0 > rect.bottom() {
                mpos.y = h.y - 24.0 - mag - 22.0;
            }
            let mr = Rect::from_min_size(mpos, vec2(mag, mag));
            let half = mag / zoom / 2.0;
            let uv = Rect::from_min_max(
                pos2((h.x - rect.left() - half) / rect.width(), (h.y - rect.top() - half) / rect.height()),
                pos2((h.x - rect.left() + half) / rect.width(), (h.y - rect.top() + half) / rect.height()),
            );
            widgets::glow_rect(painter, mr, radius::M, p.glow, 1.0);
            painter.rect_filled(mr, CornerRadius::same(radius::M), p.bg);
            painter.image(tex.id(), mr.shrink(2.0), uv, Color32::WHITE);
            painter.rect_stroke(mr, CornerRadius::same(radius::M), Stroke::new(1.0, p.accent), StrokeKind::Inside);
            let c = mr.center();
            painter.rect_stroke(Rect::from_center_size(c, vec2(zoom, zoom)), CornerRadius::ZERO, Stroke::new(1.0, p.accent), StrokeKind::Middle);
            let px = ((h.x - rect.left()) * sx) as u32;
            let py = ((h.y - rect.top()) * sy) as u32;
            let pix = img.get_pixel(px.min(img.width() - 1), py.min(img.height() - 1));
            let info = format!("X {px}  Y {py}  #{:02X}{:02X}{:02X}", pix[0], pix[1], pix[2]);
            let ir = Rect::from_min_size(mr.left_bottom() + vec2(0.0, 4.0), vec2(mag, 20.0));
            painter.rect_filled(ir, CornerRadius::same(3), p.panel);
            painter.text(ir.center(), Align2::CENTER_CENTER, info, mono(10.5), p.accent);
        }
        // hint
        let hint = self.i18n.t("capture-region-hint");
        let g = painter.layout_no_wrap(hint, sans(13.0), p.text);
        let hr = Rect::from_center_size(pos2(rect.center().x, rect.top() + 36.0), g.size() + vec2(28.0, 14.0));
        painter.rect(hr, CornerRadius::same(radius::L), p.panel.gamma_multiply(0.95), Stroke::new(1.0, p.border_strong), StrokeKind::Inside);
        painter.galley(hr.min + vec2(14.0, 7.0), g, p.text);

        let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut done = resp.drag_stopped();
        let mut sel = sel;
        if let Ok(a) = std::env::var("SLIPTOFF_AUTOCAPTURE") {
            // self-test: after ~1 s of overlay, select a fixed rectangle (or cancel)
            let n = ui.ctx().cumulative_frame_nr();
            let start_n = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique("auto-n"), || n));
            ui.ctx().request_repaint();
            test_log(&format!("overlay rect={:.0}x{:.0} img={}x{}", rect.width(), rect.height(), img.width(), img.height()));
            if n > start_n + 60 && ready {
                if a == "region-cancel" {
                    cancel = true;
                } else {
                    sel = Some(Rect::from_min_size(rect.min + vec2(100.0, 100.0), vec2(400.0, 300.0)));
                    done = true;
                }
            }
        }
        if cancel {
            self.restore_window(ui.ctx());
            self.flow = Flow::Idle;
        } else if done && ready {
            if let Some(s) = sel {
                let x = ((s.min.x - rect.left()) * sx).max(0.0) as u32;
                let y = ((s.min.y - rect.top()) * sy).max(0.0) as u32;
                let w = ((s.width() * sx) as u32).min(img.width().saturating_sub(x));
                let h = ((s.height() * sy) as u32).min(img.height().saturating_sub(y));
                if w >= 4 && h >= 4 {
                    let cropped = image::imageops::crop_imm(img.as_ref(), x, y, w, h).to_image();
                    self.finish_capture(ui.ctx(), cropped, "capture-region");
                    return;
                }
            }
            *start = None;
            *now = None;
        }
    }

    // ------------------------------------------------------------ chrome

    fn resize_borders(&self, ctx: &egui::Context) {
        let (maximized, fullscreen) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
        if maximized || fullscreen {
            return;
        }
        let r = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let m = 6.0;
        let (l, rt, t, b) = (pos.x - r.left() < m, r.right() - pos.x < m, pos.y - r.top() < m, r.bottom() - pos.y < m);
        use egui::{CursorIcon as C, ResizeDirection as D};
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNwSe)),
            (_, true, true, _) => Some((D::NorthEast, C::ResizeNeSw)),
            (true, _, _, true) => Some((D::SouthWest, C::ResizeNeSw)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeNwSe)),
            (true, ..) => Some((D::West, C::ResizeHorizontal)),
            (_, true, ..) => Some((D::East, C::ResizeHorizontal)),
            (_, _, true, _) => Some((D::North, C::ResizeVertical)),
            (_, _, _, true) => Some((D::South, C::ResizeVertical)),
            _ => None,
        };
        if let Some((d, c)) = dir {
            ctx.set_cursor_icon(c);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let rect = ui.max_rect();
        let bar = ui.interact(rect, Id::unique("titlebar-drag"), Sense::click_and_drag());
        if bar.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if bar.double_clicked() {
            let m = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!m));
        }
        let painter = ui.painter();
        painter.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, p.border));
        // wordmark
        let x = rect.left() + 16.0;
        let cy = rect.center().y;
        let t = ui.input(|i| i.time);
        let blink = !self.anim_on || (t * 1.6).fract() < 0.6;
        painter.rect_filled(Rect::from_min_size(pos2(x, cy - 8.0), vec2(4.0, 16.0)), CornerRadius::ZERO, p.accent);
        widgets::glow_text(painter, pos2(x + 12.0, cy), Align2::LEFT_CENTER, "SlipTöff", mono(14.0), p.accent, if self.glow { 1.0 } else { 0.0 });
        let after = x + 12.0 + painter.layout_no_wrap("SlipTöff".into(), mono(14.0), p.accent).size().x + 3.0;
        if blink {
            painter.rect_filled(Rect::from_min_size(pos2(after, cy - 7.0), vec2(8.0, 14.0)), CornerRadius::ZERO, p.accent.gamma_multiply(0.8));
        }
        painter.text(pos2(after + 22.0, cy), Align2::LEFT_CENTER, self.i18n.t("app-tagline"), sans(12.0), p.text3);

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, &p, &anim, Icon::Close, false, true, &self.i18n.t("win-close"), 32.0).clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            if icon_button(ui, &p, &anim, Icon::Maximize, false, true, &self.i18n.t("win-maximize"), 32.0).clicked() {
                let m = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!m));
            }
            if icon_button(ui, &p, &anim, Icon::Minimize, false, true, &self.i18n.t("win-minimize"), 32.0).clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            ui.add_space(14.0);
            for l in Lang::ALL.iter().rev() {
                let on = self.i18n.lang == *l;
                let (r, resp) = ui.allocate_exact_size(vec2(34.0, 24.0), Sense::click());
                let h = anim.t(ui.ctx(), resp.id, resp.hovered() || on, 0.12);
                let painter = ui.painter();
                painter.rect(r, CornerRadius::same(radius::S), lerp_color(Color32::TRANSPARENT, p.accent.gamma_multiply(0.14), if on { 1.0 } else { h * 0.5 }), Stroke::new(1.0, if on { p.accent.gamma_multiply(0.6) } else { Color32::TRANSPARENT }), StrokeKind::Inside);
                painter.text(r.center(), Align2::CENTER_CENTER, l.code().to_uppercase(), mono(11.5), if on { p.accent } else { lerp_color(p.text3, p.text, h) });
                if resp.on_hover_text(l.native_name()).clicked() {
                    self.i18n.lang = *l;
                }
            }
            ui.add_space(10.0);
            chip(ui, &p, &self.i18n.t("prototype-badge"), p.warning);
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        ui.add_space(space::L);
        let mut item_rects: Vec<(Page, Rect)> = vec![];
        let section = |ui: &mut Ui, label: &str| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(format!("// {label}")).font(mono(10.5)).color(p.text3));
            ui.add_space(2.0);
        };
        section(ui, &self.i18n.t("nav-section-workspace"));
        for pg in Page::MAIN.into_iter().chain([Page::Settings, Page::Design]) {
            if pg == Page::Settings {
                ui.add_space(space::M);
                section(ui, &self.i18n.t("nav-section-system"));
            }
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            let on = self.page == pg;
            let h = anim.t(&ctx, resp.id, resp.hovered(), 0.12);
            let painter = ui.painter();
            painter.rect_filled(r, CornerRadius::same(radius::M), lerp_color(Color32::TRANSPARENT, p.bg2, if on { 1.0 } else { h }));
            let col = if on { p.accent } else { lerp_color(p.text2, p.text, h) };
            widgets::paint_icon(painter, Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(18.0, 18.0)), pg.icon(), col);
            let text = self.i18n.t(pg.key());
            if on && self.glow {
                widgets::glow_text(painter, pos2(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, &text, sans(13.5), col, 0.7);
            } else {
                painter.text(pos2(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, &text, sans(13.5), col);
            }
            if pg == Page::Editor {
                if let Some(d) = &self.doc {
                    painter.text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, format!("{}", d.objs.len()), mono(10.5), p.text3);
                }
            }
            if pg == Page::Library && !self.library.is_empty() {
                painter.text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, format!("{}", self.library.len()), mono(10.5), p.text3);
            }
            if resp.clicked() {
                self.go(&ctx, pg);
            }
            item_rects.push((pg, r));
        }
        // sliding active indicator
        if let Some((_, r)) = item_rects.iter().find(|(pg, _)| *pg == self.page) {
            let y = if self.anim_on { ctx.animate_value_with_time(Id::unique("nav-ind"), r.center().y, 0.2) } else { r.center().y };
            let ind = Rect::from_center_size(pos2(r.left() + 1.5, y), vec2(3.0, 20.0));
            let painter = ui.painter();
            if self.glow {
                widgets::glow_rect(painter, ind, 2, p.glow, 1.2);
            }
            painter.rect_filled(ind, CornerRadius::same(2), p.accent);
        }
        // footer: privacy line
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(space::M);
            ui.label(egui::RichText::new("v0.0.1-proto").font(mono(10.0)).color(p.text3));
            ui.label(egui::RichText::new(self.i18n.t("settings-privacy-text")).small().color(p.text3));
        });
    }

    fn status_bar(&self, ui: &mut Ui, cpu_ms: f32) {
        let p = self.p;
        let r = ui.max_rect();
        let painter = ui.painter();
        painter.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, p.border));
        let cy = r.center().y;
        let mut x = r.left() + 14.0;
        let mut seg = |text: String, col: Color32| {
            let g = painter.layout_no_wrap(text, mono(10.5), col);
            let w = g.size().x;
            painter.galley(pos2(x, cy - g.size().y / 2.0), g, col);
            x += w + 22.0;
        };
        let state = match &self.flow {
            Flow::Idle => self.i18n.t("status-ready"),
            _ => self.i18n.t("status-capturing"),
        };
        seg(format!("● {state}"), p.accent);
        if let Some(m) = self.monitors.iter().find(|m| m.primary).or(self.monitors.first()) {
            seg(format!("MON {} · {}×{} @{:.0}%", self.monitors.len(), m.width, m.height, m.scale * 100.0), p.text2);
        }
        if let Some(d) = &self.doc {
            seg(format!("{} · {}", d.title, self.i18n.ta("status-objects", &[("count", FluentValue::from(d.objs.len()))])), p.text2);
        }
        seg(format!("{} · UI {:.1} ms", self.i18n.lang.code().to_uppercase(), cpu_ms), p.text3);
        painter.text(pos2(r.right() - 14.0, cy), Align2::RIGHT_CENTER, self.i18n.t("status-offline"), mono(10.5), p.accent_dim);
    }

    fn boot_overlay(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let t0 = *self.boot_t0.get_or_insert(now);
        let t = (now - t0) as f32;
        let total = 2.1;
        if !self.anim_on || t > total || ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape)) {
            self.boot_t0 = Some(-1000.0);
            return;
        }
        let p = self.p;
        let fade = if t > total - 0.45 { (total - t) / 0.45 } else { 1.0 };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("boot")));
        let r = ctx.content_rect();
        painter.rect_filled(r, CornerRadius::ZERO, p.bg.gamma_multiply(fade));
        let cell = (r.width() / 90.0).clamp(6.0, 11.0);
        let size = widgets::logo_size(cell);
        let origin = r.center() - size * 0.5 - vec2(0.0, 30.0);
        let reveal = (t / 1.1).min(1.0);
        let pal = Palette { accent: p.accent.gamma_multiply(fade), accent_dim: p.accent_dim.gamma_multiply(fade), glow: p.glow.gamma_multiply(fade), ..p };
        widgets::paint_logo(&painter, origin, cell, &pal, reveal, self.glow);
        let y = origin.y + size.y + 28.0;
        if t > 0.9 {
            let a = ((t - 0.9) / 0.3).min(1.0) * fade;
            painter.text(pos2(r.center().x, y), Align2::CENTER_TOP, self.i18n.t("app-tagline"), sans(14.0), p.text2.gamma_multiply(a));
            // loading bar in block characters
            let bar_w = 280.0;
            let prog = ((t - 0.9) / 0.9).clamp(0.0, 1.0);
            let br = Rect::from_center_size(pos2(r.center().x, y + 44.0), vec2(bar_w, 6.0));
            painter.rect_filled(br, CornerRadius::same(1), p.bg2.gamma_multiply(fade));
            let fill = Rect::from_min_size(br.min, vec2(bar_w * prog, 6.0));
            widgets::glow_rect(&painter, fill, 1, p.glow.gamma_multiply(fade), 1.0);
            painter.rect_filled(fill, CornerRadius::same(1), p.accent.gamma_multiply(fade));
            painter.text(pos2(r.center().x, y + 62.0), Align2::CENTER_TOP, format!("INIT GPU · I18N {} · CAPTURE   {:>3.0}%", self.i18n.lang.code().to_uppercase(), prog * 100.0), mono(10.5), p.text3.gamma_multiply(a));
        }
        ctx.request_repaint();
    }

    // ------------------------------------------------------------ pages

    fn page_capture(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        // hero logo
        let cell = 5.0;
        let size = widgets::logo_size(cell);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y + 12.0), Sense::hover());
        widgets::paint_logo(ui.painter(), r.min + vec2(0.0, 4.0), cell, &p, 1.0, self.glow);
        ui.add_space(space::S);
        widgets::section_title(ui, &p, &self.i18n.t("capture-title"), Some(&self.i18n.t("capture-subtitle")));

        let cards: [(Icon, &str, &str, Option<&str>); 6] = [
            (Icon::Region, "capture-region", "capture-region-desc", None),
            (Icon::Fullscreen, "capture-fullscreen", "capture-fullscreen-desc", None),
            (Icon::Window, "capture-window", "capture-window-desc", None),
            (Icon::Scroll, "capture-scrolling", "capture-scrolling-desc", Some("M1")),
            (Icon::Video, "capture-video", "capture-video-desc", Some("M4")),
            (Icon::Steps, "capture-steps", "capture-steps-desc", Some("M6")),
        ];
        let cols = if ui.available_width() > 900.0 { 3 } else { 2 };
        let gap = space::M;
        let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let mut clicked = None;
        for row in cards.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (icon, title, desc, ms) in row {
                    let enabled = ms.is_none();
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 104.0), if enabled { Sense::click() } else { Sense::hover() });
                    let h = anim.t(&ctx, resp.id, resp.hovered() && enabled, 0.15);
                    let rr = r.translate(vec2(0.0, -2.0 * h));
                    let painter = ui.painter();
                    if h > 0.0 && self.glow {
                        widgets::glow_rect(painter, rr, radius::L, p.glow, h);
                    }
                    painter.rect(rr, CornerRadius::same(radius::L), lerp_color(p.panel, p.raised, h), Stroke::new(1.0, lerp_color(p.border, p.accent.gamma_multiply(0.7), h)), StrokeKind::Inside);
                    let ic = Rect::from_min_size(rr.min + vec2(18.0, 18.0), vec2(36.0, 36.0));
                    painter.rect(ic, CornerRadius::same(radius::M), p.bg2, Stroke::new(1.0, p.border), StrokeKind::Inside);
                    widgets::paint_icon(painter, ic.shrink(8.0), *icon, if enabled { lerp_color(p.accent_dim, p.accent, h.max(0.4)) } else { p.text3 });
                    painter.text(rr.min + vec2(68.0, 22.0), Align2::LEFT_TOP, self.i18n.t(title), bold(15.0), if enabled { p.text } else { p.text2 });
                    painter.text(rr.min + vec2(68.0, 46.0), Align2::LEFT_TOP, self.i18n.t(desc), sans(12.5), p.text2);
                    if let Some(m) = ms {
                        let g = painter.layout_no_wrap(m.to_string(), mono(10.0), p.warning);
                        let cr = Rect::from_min_size(rr.right_top() + vec2(-g.size().x - 26.0, 14.0), g.size() + vec2(12.0, 5.0));
                        painter.rect(cr, CornerRadius::same(3), p.warning.gamma_multiply(0.08), Stroke::new(1.0, p.warning.gamma_multiply(0.4)), StrokeKind::Inside);
                        painter.galley(cr.min + vec2(6.0, 2.5), g, p.warning);
                    } else {
                        painter.text(rr.right_bottom() - vec2(16.0, 14.0), Align2::RIGHT_BOTTOM, "▶", mono(11.0), lerp_color(p.text3, p.accent, h));
                    }
                    let resp = if let Some(m) = ms { resp.on_hover_text(self.i18n.ta("not-in-prototype", &[("milestone", FluentValue::from(*m))])) } else { resp };
                    if resp.clicked() {
                        clicked = Some(*title);
                    }
                }
            });
            ui.add_space(gap);
        }
        match clicked {
            Some("capture-region") => self.start_capture(&ctx, CapMode::Region),
            Some("capture-fullscreen") => self.start_capture(&ctx, CapMode::Fullscreen),
            Some("capture-window") => {
                self.windows = capture::windows();
            }
            _ => {}
        }

        ui.add_space(space::S);
        ui.columns(2, |cols| {
            ascii_frame(&mut cols[0], &p, &self.i18n.t("capture-delay"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    widgets::paint_icon(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(0.0, 7.0), vec2(16.0, 16.0)), Icon::Timer, p.text2);
                    ui.add_space(24.0);
                    for d in [0u32, 3, 5, 10] {
                        let label = if d == 0 { self.i18n.t("capture-delay-none") } else { format!("{d} s") };
                        if ui.add(egui::Button::selectable(self.delay == d, egui::RichText::new(label).font(mono(12.0)))).clicked() {
                            self.delay = d;
                        }
                    }
                });
                ui.add_space(space::S);
                ui.label(egui::RichText::new(self.i18n.t("capture-monitors")).color(p.text2).small());
                for m in &self.monitors {
                    ui.horizontal(|ui| {
                        widgets::paint_icon(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(0.0, 1.0), vec2(14.0, 14.0)), Icon::Monitor, if m.primary { p.accent } else { p.text2 });
                        ui.add_space(20.0);
                        ui.label(egui::RichText::new(format!("{}  {}×{}  @{:.0}%  [{},{}]", m.name, m.width, m.height, m.scale * 100.0, m.x, m.y)).font(mono(11.5)).color(p.text));
                    });
                }
            });
            ascii_frame(&mut cols[1], &p, &self.i18n.t("capture-windows-title"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if button(ui, &p, &anim, BtnKind::Ghost, None, &self.i18n.t("capture-windows-refresh"), true).clicked() {
                        self.windows = capture::windows();
                    }
                });
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                    let mut pick = None;
                    for w in &self.windows {
                        let text = format!("{}  ·  {}×{}", truncate(&w.title, 48), w.width, w.height);
                        let r = ui.add(egui::Button::new(egui::RichText::new(text).font(mono(11.5))).frame(false)).on_hover_text(&w.app);
                        if r.clicked() {
                            pick = Some(w.id);
                        }
                    }
                    if let Some(id) = pick {
                        self.start_capture(&ctx, CapMode::Window(id));
                    }
                });
            });
        });
    }

    fn page_editor(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let Some(doc) = self.doc.as_mut() else {
            ui.add_space(80.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                widgets::paint_icon(ui.painter(), r, Icon::Capture, p.text3);
                ui.add_space(space::M);
                ui.label(egui::RichText::new(self.i18n.t("editor-empty")).color(p.text2));
                ui.add_space(space::M);
                if button(ui, &p, &anim, BtnKind::Primary, Some(Icon::Region), &self.i18n.t("capture-region"), true).clicked() {
                    let ctx = ui.ctx().clone();
                    self.start_capture(&ctx, CapMode::Region);
                }
            });
            return;
        };
        doc.handle_shortcuts(ui.ctx(), &self.i18n);
        // toolbar
        egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(radius::L)).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for t in Tool::ALL {
                    if icon_button(ui, &p, &anim, t.icon(), doc.tool == t, true, &self.i18n.t(t.key()), 34.0).clicked() {
                        doc.tool = t;
                    }
                }
                ui.add_space(10.0);
                ui.separator();
                let (cu, cr) = (doc.can_undo(), doc.can_redo());
                if icon_button(ui, &p, &anim, Icon::Undo, false, cu, &self.i18n.t("editor-undo"), 34.0).clicked() {
                    doc.undo();
                }
                if icon_button(ui, &p, &anim, Icon::Redo, false, cr, &self.i18n.t("editor-redo"), 34.0).clicked() {
                    doc.redo();
                }
                if icon_button(ui, &p, &anim, Icon::Trash, false, doc.selected.is_some(), &self.i18n.t("editor-delete"), 34.0).clicked() {
                    doc.delete_selected(&self.i18n);
                }
                if icon_button(ui, &p, &anim, Icon::Fit, false, true, &self.i18n.t("editor-zoom-fit"), 34.0).clicked() {
                    doc.zoom_fit();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, &p, &anim, Icon::Save, false, true, &self.i18n.t("editor-save"), 34.0).clicked() {
                        if let Some(path) = rfd::FileDialog::new().set_file_name(format!("{}.png", doc.title)).add_filter("PNG", &["png"]).save_file() {
                            let msg = match doc.image.save(&path) {
                                Ok(()) => self.i18n.ta("editor-saved", &[("path", FluentValue::from(path.display().to_string()))]),
                                Err(e) => e.to_string(),
                            };
                            doc.toast = Some((msg, ui.input(|i| i.time)));
                        }
                    }
                    if icon_button(ui, &p, &anim, Icon::Copy, false, true, &self.i18n.t("editor-copy"), 34.0).clicked() {
                        let res = arboard::Clipboard::new().and_then(|mut c| {
                            c.set_image(arboard::ImageData { width: doc.image.width() as usize, height: doc.image.height() as usize, bytes: std::borrow::Cow::Borrowed(doc.image.as_raw()) })
                        });
                        let msg = match res {
                            Ok(()) => self.i18n.t("editor-copied"),
                            Err(e) => e.to_string(),
                        };
                        doc.toast = Some((msg, ui.input(|i| i.time)));
                    }
                    ui.label(egui::RichText::new(self.i18n.t("editor-export-note")).font(mono(10.5)).color(p.warning));
                });
            });
        });
        ui.add_space(space::S);
        let mut style = egui_dock::Style::from_egui(ui.style());
        style.tab_bar.bg_fill = p.panel;
        style.tab_bar.hline_color = p.border;
        style.tab_bar.corner_radius = CornerRadius::same(radius::M);
        style.tab.tab_body.bg_fill = p.panel;
        style.tab.tab_body.stroke = Stroke::new(1.0, p.border);
        style.tab.active.bg_fill = p.bg2;
        style.tab.active.text_color = p.accent;
        style.tab.focused.bg_fill = p.bg2;
        style.tab.focused.text_color = p.accent;
        style.tab.inactive.text_color = p.text2;
        style.tab.hovered.text_color = p.text;
        style.separator.color_idle = p.border;
        style.separator.color_hovered = p.accent_dim;
        style.separator.color_dragged = p.accent;
        style.overlay.selection_color = p.accent.gamma_multiply(0.25);
        style.main_surface_border_stroke = Stroke::NONE;
        let mut viewer = EdViewer { doc, p: &p, anim: &anim, i18n: &self.i18n };
        DockArea::new(&mut self.dock)
            .style(style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
    }

    fn page_library(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        widgets::section_title(ui, &p, &self.i18n.t("library-title"), Some(&self.i18n.t("library-session-note")));
        ui.horizontal(|ui| {
            widgets::paint_icon(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(0.0, 7.0), vec2(16.0, 16.0)), Icon::Search, p.text2);
            ui.add_space(24.0);
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(self.i18n.t("library-search")).desired_width(320.0));
        });
        ui.add_space(space::M);
        if self.library.is_empty() {
            ui.label(egui::RichText::new(self.i18n.t("library-empty")).color(p.text3));
            return;
        }
        let q = self.search.to_lowercase();
        let card = vec2(232.0, 196.0);
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(space::M, space::M);
                for (i, item) in self.library.iter().enumerate().rev() {
                    let kind = self.i18n.t(item.kind);
                    if !q.is_empty() && !item.title.to_lowercase().contains(&q) && !kind.to_lowercase().contains(&q) {
                        continue;
                    }
                    let (r, resp) = ui.allocate_exact_size(card, Sense::click());
                    let h = anim.t(ui.ctx(), resp.id, resp.hovered(), 0.14);
                    let painter = ui.painter();
                    if self.glow && h > 0.0 {
                        widgets::glow_rect(painter, r, radius::L, p.glow, h);
                    }
                    painter.rect(r, CornerRadius::same(radius::L), p.panel, Stroke::new(1.0, lerp_color(p.border, p.accent.gamma_multiply(0.7), h)), StrokeKind::Inside);
                    let ir = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(card.x - 16.0, 130.0));
                    painter.rect_filled(ir, CornerRadius::same(radius::M), p.canvas_bg);
                    let ts = item.thumb.resolution_vec2();
                    let s = (ir.width() / ts.x).min(ir.height() / ts.y);
                    painter.image(item.thumb.id(), Rect::from_center_size(ir.center(), ts * s), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                    painter.text(r.min + vec2(12.0, 146.0), Align2::LEFT_TOP, &item.title, mono(12.0), p.text);
                    painter.text(r.min + vec2(12.0, 166.0), Align2::LEFT_TOP, format!("{kind} · {}×{} · {}", item.image.width(), item.image.height(), item.time), sans(11.0), p.text2);
                    if resp.clicked() {
                        open = Some(i);
                    }
                }
            });
        });
        if let Some(i) = open {
            let ctx = ui.ctx().clone();
            let it = &self.library[i];
            self.doc = Some(Doc::new(&ctx, it.title.clone(), it.image.clone(), self.i18n.t("history-initial")));
            self.go(&ctx, Page::Editor);
        }
    }

    fn page_planned(&mut self, ui: &mut Ui, title_key: &str, milestone: &str, items: &[&str]) {
        let p = self.p;
        let anim = self.anim();
        widgets::section_title(ui, &p, &self.i18n.t(title_key), None);
        ui.horizontal(|ui| {
            chip(ui, &p, milestone, p.warning);
            ui.label(egui::RichText::new(self.i18n.ta("not-in-prototype", &[("milestone", FluentValue::from(milestone))])).color(p.text2));
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, milestone, |ui| {
            ui.set_width(ui.available_width());
            for it in items {
                ui.label(egui::RichText::new(format!("○  {}", self.i18n.t(it))).font(mono(12.0)).color(p.text2));
            }
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                button(ui, &p, &anim, BtnKind::Primary, Some(Icon::Video), &self.i18n.t(title_key), false);
            });
        });
    }

    fn page_settings(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        widgets::section_title(ui, &p, &self.i18n.t("settings-title"), None);
        let row = |ui: &mut Ui, label: &str, add: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(220.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(220.0);
                    ui.label(egui::RichText::new(label).color(p.text));
                });
                add(ui);
            });
        };
        ascii_frame(ui, &p, "UI", |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let mut lang = self.i18n.lang;
            row(ui, &self.i18n.t("settings-language"), &mut |ui| {
                egui::ComboBox::from_id_salt("lang").selected_text(lang.native_name()).show_ui(ui, |ui| {
                    for l in Lang::ALL {
                        ui.selectable_value(&mut lang, l, l.native_name());
                    }
                });
            });
            self.i18n.lang = lang;
            let mut mode = self.mode;
            let (dark, light) = (self.i18n.t("settings-theme-dark"), self.i18n.t("settings-theme-light"));
            row(ui, &self.i18n.t("settings-theme"), &mut |ui| {
                ui.selectable_value(&mut mode, ThemeMode::Dark, &dark);
                ui.selectable_value(&mut mode, ThemeMode::Light, &light);
            });
            if mode != self.mode {
                self.set_theme(&ctx, mode);
            }
            let mut anim_on = self.anim_on;
            row(ui, &self.i18n.t("settings-animations"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut anim_on);
            });
            self.anim_on = anim_on;
            let mut glow = self.glow;
            row(ui, &self.i18n.t("settings-glow"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut glow);
            });
            self.glow = glow;
            let mut crt = self.crt;
            row(ui, &self.i18n.t("settings-crt"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut crt);
            });
            self.crt = crt;
            let mut ci = self.crt_intensity;
            row(ui, &self.i18n.t("settings-crt-intensity"), &mut |ui| {
                ui.add_enabled(crt, egui::Slider::new(&mut ci, 0.1..=1.0).show_value(false));
            });
            self.crt_intensity = ci;
            let mut sc = self.ui_scale;
            let mut released = false;
            row(ui, &self.i18n.t("settings-scale"), &mut |ui| {
                let r = ui.add(egui::Slider::new(&mut sc, 0.8..=1.6).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                released = r.drag_stopped() || (r.changed() && !r.dragged());
            });
            self.ui_scale = sc;
            if released {
                ctx.set_zoom_factor(self.ui_scale);
            }
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-hotkeys"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            for (k, v) in [("capture-region", "Print"), ("capture-fullscreen", "Ctrl+Print"), ("capture-video", "Ctrl+Shift+R")] {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(220.0, 26.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(220.0);
                        ui.label(self.i18n.t(k));
                    });
                    chip(ui, &p, v, p.text3);
                    chip(ui, &p, "M1", p.warning).on_hover_text(self.i18n.ta("not-in-prototype", &[("milestone", FluentValue::from("M1"))]));
                });
            }
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-privacy"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            ui.label(egui::RichText::new(self.i18n.t("settings-privacy-text")).color(p.accent_dim).font(mono(12.0)));
        });
    }

    fn page_design(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        widgets::section_title(ui, &p, &self.i18n.t("design-title"), Some("docs/04-design-system.md"));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ascii_frame(ui, &p, &self.i18n.t("design-palette"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    for (name, c) in [
                        ("bg", p.bg), ("panel", p.panel), ("bg2", p.bg2), ("raised", p.raised), ("border", p.border),
                        ("accent", p.accent), ("accent2", p.accent2), ("accent-dim", p.accent_dim), ("text", p.text),
                        ("text2", p.text2), ("text3", p.text3), ("warning", p.warning), ("danger", p.danger),
                    ] {
                        let (r, _) = ui.allocate_exact_size(vec2(112.0, 84.0), Sense::hover());
                        let painter = ui.painter();
                        let sw = Rect::from_min_size(r.min, vec2(r.width(), 46.0));
                        if name == "accent" && self.glow {
                            widgets::glow_rect(painter, sw, radius::M, p.glow, 1.0);
                        }
                        painter.rect(sw, CornerRadius::same(radius::M), c, Stroke::new(1.0, p.border_strong), StrokeKind::Inside);
                        painter.text(r.min + vec2(2.0, 52.0), Align2::LEFT_TOP, name, mono(11.0), p.text);
                        painter.text(r.min + vec2(2.0, 68.0), Align2::LEFT_TOP, format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()), mono(10.5), p.text2);
                    }
                });
            });
            ui.add_space(space::L);
            ui.columns(2, |cols| {
                ascii_frame(&mut cols[0], &p, &self.i18n.t("design-type"), |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("Display 28 / Segoe UI Semibold").font(bold(28.0)));
                    ui.label(egui::RichText::new("Title 20 / Semibold").font(bold(20.0)));
                    ui.label(egui::RichText::new("Body 13.5 / Segoe UI – árvíztűrő tükörfúrógép").font(sans(13.5)));
                    ui.label(egui::RichText::new("Small 11.5 / Segoe UI").font(sans(11.5)).color(p.text2));
                    ui.label(egui::RichText::new("MONO 12.5 / CASCADIA MONO  ┌─┤ 0123456789 ├─┐").font(mono(12.5)).color(p.accent));
                    ui.label(egui::RichText::new("// LABEL 10.5 / MONO UPPERCASE").font(mono(10.5)).color(p.text3));
                });
                ascii_frame(&mut cols[1], &p, &self.i18n.t("design-buttons"), |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        button(ui, &p, &anim, BtnKind::Primary, Some(Icon::Capture), "Primary", true);
                        button(ui, &p, &anim, BtnKind::Secondary, Some(Icon::Save), "Secondary", true);
                        button(ui, &p, &anim, BtnKind::Ghost, None, "Ghost", true);
                        button(ui, &p, &anim, BtnKind::Primary, None, "Disabled", false);
                    });
                    ui.add_space(space::S);
                    ui.horizontal(|ui| {
                        widgets::toggle(ui, &p, &anim, &mut self.demo_toggle);
                        chip(ui, &p, "ONLINE: NO", p.accent);
                        chip(ui, &p, "M2", p.warning);
                        chip(ui, &p, "REC ●", p.danger);
                    });
                    ui.add_space(space::S);
                    ui.add(egui::TextEdit::singleline(&mut self.demo_text).desired_width(200.0));
                    ui.add(egui::Slider::new(&mut self.demo_slider, 0.0..=1.0));
                });
            });
            ui.add_space(space::L);
            ascii_frame(ui, &p, &self.i18n.t("design-icons"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for ic in Icon::SHOWCASE {
                        icon_button(ui, &p, &anim, ic, false, true, &format!("{ic:?}"), 40.0);
                    }
                });
            });
            ui.add_space(space::L);
            ascii_frame(ui, &p, &self.i18n.t("design-frames"), |ui| {
                ui.set_width(ui.available_width());
                let cell = 2.0;
                let (r, _) = ui.allocate_exact_size(widgets::logo_size(cell) + vec2(0.0, 8.0), Sense::hover());
                widgets::paint_logo(ui.painter(), r.min, cell, &p, 1.0, self.glow);
                ui.label(egui::RichText::new("┌──┤ DISPLAY GROUP ├────────────┐\n│ F3=Exit  F5=Refresh  F12=Back │\n└───────────────────────────────┘").font(mono(12.0)).color(p.accent_dim));
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.time) > 1.0 {
            if let Some(m) = self.pending_auto.take() {
                test_log("auto-start");
                self.start_capture(ctx, m);
            }
        } else if self.pending_auto.is_some() {
            ctx.request_repaint();
        }
        if std::env::var("SLIPTOFF_AUTOCAPTURE").is_ok() && matches!(self.flow, Flow::Idle) && self.pending_auto.is_none() && ctx.input(|i| i.time) > 1.0 {
            let vp = ctx.input(|i| i.viewport().clone());
            test_log(&format!("idle page={:?} outer={:?} fullscreen={:?} doc={}", self.page, vp.outer_rect, vp.fullscreen, self.doc.as_ref().map(|d| format!("{}x{}", d.image.width(), d.image.height())).unwrap_or_default()));
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.drive_flow(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.p;
        if matches!(self.flow, Flow::Selecting { .. }) {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| self.region_ui(ui));
            return;
        }
        if matches!(self.flow, Flow::Hiding { .. }) {
            return;
        }
        self.resize_borders(&ctx);
        let cpu_ms = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;

        egui::Panel::top("title").exact_size(44.0).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| self.title_bar(ui));
        egui::Panel::bottom("status").exact_size(26.0).frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| self.status_bar(ui, cpu_ms));
        egui::Panel::left("nav")
            .exact_size(212.0)
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 0 }))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin { left: 8, right: 20, top: 18, bottom: 12 }))
            .show(ui, |ui| {
                let now = ui.input(|i| i.time);
                let t = if self.anim_on { (((now - self.page_t0) / 0.22) as f32).clamp(0.0, 1.0) } else { 1.0 };
                let ease = 1.0 - (1.0 - t).powi(3);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                ui.multiply_opacity(0.15 + 0.85 * ease);
                ui.add_space((1.0 - ease) * 10.0);
                match self.page {
                    Page::Capture => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_capture(ui));
                    }
                    Page::Editor => self.page_editor(ui),
                    Page::Library => self.page_library(ui),
                    Page::Video => self.page_planned(ui, "video-title", "M4", &["video-plan-1", "video-plan-2", "video-plan-3", "video-plan-4"]),
                    Page::Steps => self.page_planned(ui, "steps-title", "M6", &["steps-plan-1", "steps-plan-2", "steps-plan-3", "steps-plan-4"]),
                    Page::Settings => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.page_settings(ui));
                    }
                    Page::Design => self.page_design(ui),
                }
            });

        // countdown + error toasts
        if let Flow::Countdown { until, .. } = &self.flow {
            let secs = until.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32;
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("countdown")));
            let r = ctx.content_rect();
            painter.rect_filled(r, CornerRadius::ZERO, p.bg.gamma_multiply(0.7));
            widgets::glow_text(&painter, r.center(), Align2::CENTER_CENTER, &secs.to_string(), mono(96.0), p.accent, 1.0);
            painter.text(r.center() + vec2(0.0, 70.0), Align2::CENTER_CENTER, self.i18n.ta("capture-countdown", &[("seconds", FluentValue::from(secs))]), sans(14.0), p.text2);
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some((msg, t0)) = &self.error {
            let now = ctx.input(|i| i.time);
            if now - t0 < 5.0 {
                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("err")));
                let r = ctx.content_rect();
                let g = painter.layout_no_wrap(msg.clone(), sans(13.0), p.text);
                let br = Rect::from_center_size(pos2(r.center().x, r.bottom() - 64.0), g.size() + vec2(28.0, 14.0));
                painter.rect(br, CornerRadius::same(radius::M), p.panel, Stroke::new(1.0, p.danger), StrokeKind::Inside);
                painter.galley(br.min + vec2(14.0, 7.0), g, p.text);
                ctx.request_repaint();
            } else {
                self.error = None;
            }
        }

        // window outline (frameless window needs its own edge)
        let r = ctx.content_rect();
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("edge"))).rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, p.border_strong), StrokeKind::Inside);

        if self.crt && self.mode == ThemeMode::Dark {
            widgets::crt_overlay(&ctx, &p, self.crt_intensity);
        }
        if self.boot_t0.map(|t| t > -1.0).unwrap_or(true) {
            self.boot_overlay(&ctx);
        }
        if let Some((path, done, requested)) = &mut self.shot {
            let t = ctx.input(|i| i.time);
            if done.load(std::sync::atomic::Ordering::SeqCst) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if !*requested && t > std::env::var("SLIPTOFF_SHOT_AT").ok().and_then(|s| s.parse().ok()).unwrap_or(1.5) {
                *requested = true;
                let (path, done) = (path.clone(), done.clone());
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    if let Some(buf) = RgbaImage::from_raw(img.width() as u32, img.height() as u32, raw) {
                        let _ = buf.save(&path);
                    }
                    done.store(true, std::sync::atomic::Ordering::SeqCst);
                })));
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.anim_on {
            // cursor blink only; everything else repaints on events
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

struct EdViewer<'a> {
    doc: &'a mut Doc,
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
        };
        egui::RichText::new(self.i18n.t(key).to_uppercase()).font(mono(11.0)).into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut EdTab) {
        match tab {
            EdTab::Canvas => self.doc.canvas_ui(ui, self.p, self.i18n),
            EdTab::Props => self.doc.props_ui(ui, self.p, self.anim, self.i18n),
            EdTab::Objects => self.doc.objects_ui(ui, self.p, self.i18n),
            EdTab::History => self.doc.history_ui(ui, self.p),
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

fn make_thumb(ctx: &egui::Context, name: &str, img: &RgbaImage) -> TextureHandle {
    let max = 360u32;
    let s = (max as f32 / img.width().max(img.height()) as f32).min(1.0);
    let t = image::imageops::thumbnail(img, ((img.width() as f32 * s) as u32).max(1), ((img.height() as f32 * s) as u32).max(1));
    crate::editor::load_texture(ctx, &format!("thumb-{name}"), &t, egui::TextureOptions::LINEAR)
}

fn chrono_like_now() -> String {
    // local wall clock without extra dependencies
    let st = windows::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: GetLocalTime has no preconditions.
    let t = unsafe { st() };
    format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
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
        fill(24, 80 + i * 44, 200, 100 + i * 44, if i == 2 { [70, 120, 220] } else { [190, 196, 206] });
    }
    fill(280, 90, 1220, 380, [255, 255, 255]);
    fill(280, 410, 740, 740, [255, 255, 255]);
    fill(770, 410, 1220, 740, [255, 255, 255]);
    for i in 0..6 {
        fill(310, 120 + i * 40, 700 + (i % 3) * 120, 136 + i * 40, [205, 210, 218]);
    }
    fill(310, 600, 520, 650, [40, 110, 230]);
    fill(800, 440, 1190, 470, [205, 210, 218]);
    fill(800, 490, 1100, 506, [120, 128, 140]);
    fill(800, 520, 1150, 536, [120, 128, 140]);
    fill(800, 560, 960, 600, [230, 80, 70]);
    img
}

/// Appends a line to the file named by SLIPTOFF_LOG (scripted self-tests only).
fn test_log(msg: &str) {
    if let Ok(path) = std::env::var("SLIPTOFF_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{msg}");
        }
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
