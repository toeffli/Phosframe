//! Screen recording: start/stop, recording frame + control bar (excluded from the capture), Video page.

use super::*;
use phosframe_video::{Codec, RecordOptions, Recording};

pub(super) struct RecSession {
    pub rec: Option<Recording>,
    /// Recorded rectangle in virtual-desktop pixels.
    pub region: PxRect,
    /// Recording starts when the countdown ends.
    pub start_at: Instant,
    pub opts: RecordOptions,
    pub affinity_done: bool,
    /// Drawing on screen during the recording.
    pub drawing: bool,
    pub ink_affinity_done: bool,
}

const FRAME_TITLE: &str = "Phosframe REC frame";
const BAR_TITLE: &str = "Phosframe REC bar";
const INK_TITLE: &str = "Phosframe REC ink";

/// Keeps a window out of screen captures (Windows 10 2004+), so the recording HUD is not recorded.
pub(super) fn exclude_from_capture(title: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY,
    };
    own_window(title).is_some_and(|h| {
        // SAFETY: the handle belongs to this process.
        unsafe { SetWindowDisplayAffinity(h, WINDOW_DISPLAY_AFFINITY(0x11)) }.is_ok()
    })
}

pub(super) fn own_window(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    // SAFETY: query top-level windows and return only one owned by this process.
    unsafe {
        let title = windows::core::HSTRING::from(title);
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, None, &title) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == std::process::id() {
                return Some(h);
            }
            after = Some(h);
        }
        None
    }
}

pub(super) fn recording_dot(animations: bool, paused: bool, time: f64) -> bool {
    !animations || paused || (time * 2.0).fract() < 0.5
}

fn fmt_dur(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

impl App {
    /// `region`: virtual-desktop rectangle to record (clipped to the monitor that holds its centre).
    pub(super) fn start_recording(&mut self, ctx: &egui::Context, region: PxRect) {
        let (cx, cy) = (region.x + region.w / 2, region.y + region.h / 2);
        let mons = capture::monitors();
        let Some(m) = mons
            .iter()
            .find(|m| {
                PxRect {
                    x: m.x,
                    y: m.y,
                    w: m.width as i32,
                    h: m.height as i32,
                }
                .contains(cx, cy)
            })
            .or(mons.first())
        else {
            return self.fail_capture(ctx, "monitor".into());
        };
        let mrect = PxRect {
            x: m.x,
            y: m.y,
            w: m.width as i32,
            h: m.height as i32,
        };
        let Some(r) = region.intersect(&mrect) else {
            return self.fail_capture(ctx, "region".into());
        };
        let v = self.video.video_opts.clone();
        let (w, h) = ((r.w as u32) & !1, (r.h as u32) & !1);
        let opts = RecordOptions {
            monitor: phosframe_video::monitor_at(cx, cy),
            monitor_origin: (m.x, m.y),
            crop: if r == mrect {
                None
            } else {
                Some(((r.x - m.x) as u32, (r.y - m.y) as u32, w, h))
            },
            fps: v.fps,
            bitrate: v.quality.bitrate(w, h, v.fps),
            codec: if v.hevc { Codec::Hevc } else { Codec::H264 },
            system_audio: v.system_audio,
            microphone: v.microphone,
            show_cursor: v.show_cursor,
            highlight_cursor: v.highlight_cursor,
            click_rings: v.click_rings,
            webcam: v.webcam.then(|| {
                use phosframe_video::webcam::{Corner, Shape};
                let corner = [
                    Corner::TopLeft,
                    Corner::TopRight,
                    Corner::BottomLeft,
                    Corner::BottomRight,
                ][(v.pip_corner as usize).min(3)];
                (
                    v.webcam_device,
                    corner,
                    if v.pip_circle {
                        Shape::Circle
                    } else {
                        Shape::Rect
                    },
                    v.pip_size.clamp(0.08, 0.5),
                )
            }),
            chroma_key: v.chroma_key,
            crash_safe: self.features.crash_safe_video,
            keystrokes: self.features.keystrokes_video,
            output: self
                .folders
                .videos
                .join(format!("Phosframe_{}.mp4", local_stamp())),
        };
        self.flow = Flow::Idle;
        self.restore_window(ctx, false);
        self.hidden_to_tray = true;
        let start_at = Instant::now() + Duration::from_secs(v.countdown_s as u64);
        self.rec = Some(RecSession {
            rec: None,
            region: r,
            start_at,
            opts,
            affinity_done: false,
            drawing: false,
            ink_affinity_done: false,
        });
        ctx.request_repaint();
    }

    /// Called every frame: starts the recorder after the countdown, keeps the HUD alive.
    pub(super) fn tick_recording(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.rec else { return };
        if s.rec.is_none() && Instant::now() >= s.start_at {
            match Recording::start(s.opts.clone()) {
                Ok(r) => {
                    test_log("recording started");
                    s.rec = Some(r);
                    // mouse clicks during the recording go into a text file next to the video
                    // (switchable; the keyboard is never watched for this log)
                    if self.features.click_log
                        && let Ok(log) = phosframe_steps::recorder::Recorder::start_opts(
                            phosframe_steps::recorder::Options {
                                screenshots: false,
                                crop: phosframe_steps::recorder::Crop::Screen,
                                keyboard: false,
                                typed_text: false,
                            },
                        )
                    {
                        self.video.video_log =
                            Some((log, vec![], phosframe_steps::recorder::now()));
                    }
                }
                Err(e) => {
                    self.rec = None;
                    return self.fail_capture(ctx, e);
                }
            }
        }
        if let Some(r) = s.rec.as_ref()
            && let Some(e) = r.failed()
        {
            tracing::error!("recording failed: {e}");
            self.stop_recording(ctx);
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    pub(super) fn stop_recording(&mut self, ctx: &egui::Context) {
        if self.icons_hidden {
            capture::set_desktop_icons_visible(true);
            self.icons_hidden = false;
        }
        if let Some((r, mut steps, start)) = self.video.video_log.take() {
            steps.extend(r.stop());
            self.video.video_log_done = Some((steps, start));
        }
        let Some(s) = self.rec.take() else { return };
        let tx = self.startup.events_tx.clone();
        let ctx2 = ctx.clone();
        match s.rec {
            Some(rec) => {
                // kept: a real exit waits until the file is finished
                self.video.stopping.retain(|h| !h.is_finished());
                self.video.stopping.push(std::thread::spawn(move || {
                    let res = rec.stop();
                    let _ = tx.send(ShellEvent::VideoDone(res));
                    ctx2.request_repaint();
                }));
            }
            None => {
                // stopped during the countdown
                self.hidden_to_tray = false;
                self.show_window(ctx);
            }
        }
    }

    pub(super) fn toggle_pause(&mut self) {
        if let Some(r) = self.rec.as_ref().and_then(|s| s.rec.as_ref()) {
            r.set_paused(!r.shared.clock.is_paused());
            if let Some((log, ..)) = &self.video.video_log {
                log.paused.store(
                    r.shared.clock.is_paused(),
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
        }
    }

    /// Red frame around the recorded area (click-through) + control bar; both excluded from the capture.
    pub(super) fn recording_hud(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.rec else { return };
        let p = self.p;
        let ppp = ctx.pixels_per_point();
        let r = s.region;
        let pad = 6.0;
        let frame_rect = Rect::from_min_size(
            pos2(r.x as f32 / ppp - pad, r.y as f32 / ppp - pad),
            vec2(r.w as f32 / ppp + 2.0 * pad, r.h as f32 / ppp + 2.0 * pad),
        );
        let countdown = s.start_at.saturating_duration_since(Instant::now());
        let elapsed = s.rec.as_ref().map(|r| r.elapsed()).unwrap_or_default();
        let paused = s.rec.as_ref().is_some_and(|r| r.shared.clock.is_paused());
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(FRAME_TITLE),
            egui::ViewportBuilder::default()
                .with_title(FRAME_TITLE)
                .with_position(frame_rect.min)
                .with_inner_size(frame_rect.size())
                .with_decorations(false)
                .with_transparent(true)
                .with_mouse_passthrough(true)
                .with_always_on_top()
                .with_taskbar(false),
            |ctx, _| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                let full = ctx.content_rect();
                let col = if paused { p.warning } else { p.danger };
                painter.rect_stroke(
                    full.shrink(2.0),
                    CornerRadius::ZERO,
                    Stroke::new(3.0, col),
                    StrokeKind::Inside,
                );
                if !countdown.is_zero() {
                    let n = countdown.as_secs_f32().ceil() as u32;
                    painter.circle_filled(full.center(), 60.0, Color32::from_black_alpha(170));
                    painter.text(
                        full.center(),
                        Align2::CENTER_CENTER,
                        n.to_string(),
                        mono(64.0),
                        p.accent,
                    );
                }
            },
        );
        // control bar below the frame (above it if there is no room)
        let bar = vec2(380.0, 44.0);
        let screen_h = capture::monitors()
            .iter()
            .map(|m| (m.y + m.height as i32) as f32 / ppp)
            .fold(0.0, f32::max);
        let mut pos = pos2(frame_rect.center().x - bar.x / 2.0, frame_rect.max.y + 6.0);
        if pos.y + bar.y > screen_h {
            pos.y = (frame_rect.min.y - bar.y - 6.0).max(0.0);
        }
        let drawing = s.drawing;
        // ink layer: catches the mouse while drawing; strokes are composited into the video by the recorder
        if drawing && let Some(shared) = s.rec.as_ref().map(|r| r.shared.clone()) {
            let inner = Rect::from_min_size(
                pos2(r.x as f32 / ppp, r.y as f32 / ppp),
                vec2(r.w as f32 / ppp, r.h as f32 / ppp),
            );
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of(INK_TITLE),
                egui::ViewportBuilder::default()
                    .with_title(INK_TITLE)
                    .with_position(inner.min)
                    .with_inner_size(inner.size())
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top()
                    .with_taskbar(false),
                |ctx, _| {
                    let full = ctx.content_rect();
                    let resp = egui::Area::new(Id::unique("ink-area"))
                        .fixed_pos(full.min)
                        .show(ctx, |ui| ui.allocate_rect(full, Sense::drag()))
                        .inner;
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                    let px = |q: Pos2| ((q.x - full.min.x) * ppp, (q.y - full.min.y) * ppp);
                    if let Ok(mut ink) = shared.ink.lock() {
                        if resp.drag_started()
                            && let Some(q) = resp.interact_pointer_pos()
                        {
                            let arrow = ctx.input(|i| i.modifiers.shift);
                            ink.push(phosframe_video::effects::Stroke {
                                points: vec![px(q)],
                                bgr: [0x4D, 0x4D, 0xFF],
                                width: 6.0,
                                arrow,
                            });
                        }
                        if resp.dragged()
                            && let (Some(q), Some(last)) =
                                (resp.interact_pointer_pos(), ink.last_mut())
                        {
                            last.points.push(px(q));
                        }
                        // on-screen feedback (this window itself is excluded from the capture)
                        let painter = ctx.layer_painter(egui::LayerId::background());
                        for st in ink.iter() {
                            let pts: Vec<Pos2> = st
                                .points
                                .iter()
                                .map(|(x, y)| full.min + vec2(x / ppp, y / ppp))
                                .collect();
                            painter.add(egui::Shape::line(
                                pts,
                                Stroke::new(st.width / ppp, Color32::from_rgb(0xFF, 0x4D, 0x4D)),
                            ));
                        }
                    }
                },
            );
        }
        let mut act = 0;
        let label_draw = self.i18n.t(if drawing {
            "video-draw-stop"
        } else {
            "video-draw"
        });
        let label_clear = self.i18n.t("video-draw-clear");
        let label_pause = self.i18n.t(if paused {
            "video-resume"
        } else {
            "video-pause"
        });
        let label_stop = self.i18n.t("video-stop");
        let anim = self.anim();
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(BAR_TITLE),
            egui::ViewportBuilder::default()
                .with_title(BAR_TITLE)
                .with_position(pos)
                .with_inner_size(bar)
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false),
            |ctx, _| {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0, p.danger.gamma_multiply(0.7)))
                            .inner_margin(egui::Margin::symmetric(10, 6)),
                    )
                    .show(
                        &mut egui::Ui::new(
                            ctx.clone(),
                            Id::unique("rec-bar"),
                            egui::UiBuilder::new().max_rect(ctx.content_rect()),
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                let blink =
                                    recording_dot(anim.enabled, paused, ctx.input(|i| i.time));
                                let (dot, _) =
                                    ui.allocate_exact_size(vec2(14.0, 30.0), Sense::hover());
                                if blink {
                                    ui.painter().circle_filled(
                                        dot.center(),
                                        6.0,
                                        if paused { p.warning } else { p.danger },
                                    );
                                }
                                let t = if countdown.is_zero() {
                                    fmt_dur(elapsed)
                                } else {
                                    format!("-{}", countdown.as_secs_f32().ceil())
                                };
                                ui.label(egui::RichText::new(t).font(mono(16.0)).color(p.text));
                                ui.add_space(8.0);
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    if paused { Icon::Video } else { Icon::Timer },
                                    paused,
                                    true,
                                    &label_pause,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 1;
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Rect,
                                    false,
                                    true,
                                    &label_stop,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 2;
                                }
                                ui.add_space(6.0);
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Editor,
                                    drawing,
                                    true,
                                    &label_draw,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 3;
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Trash,
                                    false,
                                    true,
                                    &label_clear,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 4;
                                }
                            });
                        },
                    );
            },
        );
        if let Some(s) = &mut self.rec
            && !s.affinity_done
        {
            s.affinity_done = exclude_from_capture(FRAME_TITLE) & exclude_from_capture(BAR_TITLE);
        }
        if let Some(s) = &mut self.rec
            && s.drawing
            && !s.ink_affinity_done
        {
            s.ink_affinity_done = exclude_from_capture(INK_TITLE);
        }
        match act {
            1 => self.toggle_pause(),
            2 => self.stop_recording(ctx),
            3 => {
                if let Some(s) = &mut self.rec {
                    s.drawing = !s.drawing;
                    s.ink_affinity_done = false;
                }
            }
            4 => {
                if let Some(r) = self.rec.as_ref().and_then(|s| s.rec.as_ref())
                    && let Ok(mut ink) = r.shared.ink.lock()
                {
                    ink.clear();
                }
            }
            _ => {}
        }
    }

    pub(super) fn page_video(&mut self, ui: &mut Ui) {
        if !self.video.cameras_loaded {
            self.video.cameras = phosframe_video::webcam::devices();
            self.video.cameras_loaded = true;
        }
        let p = self.p;
        if self.video.video_ed.is_some() {
            widgets::section_title(ui, &p, &self.i18n.t("vid-editor-title"), None);
            if let Some((msg, t)) = &self.video.video_note
                && ui.input(|i| i.time) - t < 8.0
            {
                ui.label(egui::RichText::new(msg).color(p.accent_dim));
            }
            let height = ui.available_height();
            egui::ScrollArea::vertical()
                .id_salt("clip-editor")
                .auto_shrink([false, false])
                .show(ui, |ui| self.video_editor_ui(ui, height));
            return;
        }
        // the recording page is taller than a small window: it scrolls like the Capture page
        egui::ScrollArea::vertical()
            .id_salt("video-page")
            .auto_shrink([false, false])
            .show(ui, |ui| self.page_video_record(ui));
    }

    fn page_video_record(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t("video-title"),
            Some(&self.i18n.t("video-subtitle")),
        );
        self.dnd_reminder(ui);
        // recordings interrupted by a crash: their finished parts can be joined
        let left = phosframe_video::remux::leftovers(&self.folders.videos);
        if !left.is_empty() {
            ascii_frame(ui, &p, &self.i18n.t("video-recover-title"), |ui| {
                ui.set_width(ui.available_width().min(760.0));
                for (mp4, parts) in &left {
                    ui.horizontal(|ui| {
                        let name = mp4
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        ui.label(
                            egui::RichText::new(self.i18n.ta(
                                "video-recover",
                                &[
                                    ("name", FluentValue::from(name)),
                                    ("parts", FluentValue::from(parts.len())),
                                ],
                            ))
                            .color(p.warning),
                        );
                        if ui.button(self.i18n.t("video-recover-join")).clicked() {
                            let r = phosframe_video::remux::finish_parts(
                                parts,
                                mp4,
                                self.video.video_opts.fps,
                                8_000_000,
                            );
                            let t = ui.input(|i| i.time);
                            match r {
                                Ok(f) if !f.kept.is_empty() => {
                                    // joined, but some parts only partly: their originals stay
                                    self.error = Some((
                                        self.i18n.ta(
                                            "video-recover-kept",
                                            &[
                                                ("count", FluentValue::from(f.kept.len())),
                                                (
                                                    "path",
                                                    FluentValue::from(f.path.display().to_string()),
                                                ),
                                            ],
                                        ),
                                        t,
                                    ))
                                }
                                Ok(f) => {
                                    self.video.video_note = Some((
                                        self.i18n.ta(
                                            "editor-saved",
                                            &[(
                                                "path",
                                                FluentValue::from(f.path.display().to_string()),
                                            )],
                                        ),
                                        t,
                                    ))
                                }
                                Err(e) => self.error = Some((e, t)),
                            }
                        }
                    });
                }
            });
            ui.add_space(space::M);
        }
        let mut start: Option<bool> = None;
        let mut open_ed: Option<PathBuf> = None;
        ui.horizontal(|ui| {
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Primary,
                Some(Icon::Region),
                &self.i18n.t("video-record-region"),
                self.rec.is_none(),
            )
            .clicked()
            {
                start = Some(false);
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                Some(Icon::Fullscreen),
                &self.i18n.t("video-record-screen"),
                self.rec.is_none(),
            )
            .clicked()
            {
                start = Some(true);
            }
            if let Some(k) = &self.hotkey_cfg.record {
                chip(ui, &p, &k.label(), p.text2);
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Ghost,
                Some(Icon::Open),
                &self.i18n.t("vid-open"),
                true,
            )
            .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.folders.videos)
                    .add_filter("MP4", &["mp4"])
                    .pick_file()
            {
                open_ed = Some(path);
            }
        });
        if let Some((msg, t)) = &self.video.video_note
            && ui.input(|i| i.time) - t < 8.0
        {
            ui.label(egui::RichText::new(msg).color(p.accent_dim));
        }
        ui.add_space(space::L);
        ui.columns(2, |cols| {
            ascii_frame(&mut cols[0], &p, &self.i18n.t("video-options"), |ui| {
                ui.set_width(ui.available_width());
                let v = &mut self.video.video_opts;
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("video-fps"));
                    for f in [15u32, 30, 60] {
                        ui.selectable_value(&mut v.fps, f, format!("{f}"));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("video-quality"));
                    use phosframe_config::VideoQuality as Q;
                    for (q, k) in [
                        (Q::Low, "video-q-low"),
                        (Q::Medium, "video-q-medium"),
                        (Q::High, "video-q-high"),
                    ] {
                        ui.selectable_value(&mut v.quality, q, self.i18n.t(k));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("video-codec"));
                    ui.selectable_value(&mut v.hevc, false, "H.264");
                    ui.selectable_value(&mut v.hevc, true, "HEVC (H.265)");
                });
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("video-countdown"));
                    let r = ui.add(
                        egui::DragValue::new(&mut v.countdown_s)
                            .range(0..=10)
                            .suffix(" s"),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("video-countdown"));
                });
                widgets::toggle_row(
                    ui,
                    &p,
                    &anim,
                    &mut v.system_audio,
                    &self.i18n.t("video-system-audio"),
                );
                widgets::toggle_row(
                    ui,
                    &p,
                    &anim,
                    &mut v.microphone,
                    &self.i18n.t("video-microphone"),
                );
                widgets::toggle_row(
                    ui,
                    &p,
                    &anim,
                    &mut v.show_cursor,
                    &self.i18n.t("opt-cursor"),
                );
                widgets::toggle_row(
                    ui,
                    &p,
                    &anim,
                    &mut v.highlight_cursor,
                    &self.i18n.t("video-highlight"),
                );
                widgets::toggle_row(
                    ui,
                    &p,
                    &anim,
                    &mut v.click_rings,
                    &self.i18n.t("video-clicks"),
                );
                ui.separator();
                widgets::toggle_row(ui, &p, &anim, &mut v.webcam, &self.i18n.t("video-webcam"));
                if v.webcam {
                    let cams = &self.video.cameras;
                    let r = egui::ComboBox::from_id_salt("cam")
                        .selected_text(
                            cams.get(v.webcam_device)
                                .cloned()
                                .unwrap_or_else(|| self.i18n.t("video-no-camera")),
                        )
                        .show_ui(ui, |ui| {
                            for (i, n) in cams.iter().enumerate() {
                                ui.selectable_value(&mut v.webcam_device, i, n);
                            }
                        });
                    phosframe_ui::widgets::name(&r.response, &self.i18n.t("a11y-camera"));
                    ui.horizontal(|ui| {
                        for (i, k) in ["↖", "↗", "↙", "↘"].iter().enumerate() {
                            ui.selectable_value(&mut v.pip_corner, i as u8, *k);
                        }
                        ui.selectable_value(&mut v.pip_circle, true, "●");
                        ui.selectable_value(&mut v.pip_circle, false, "■");
                        let r = ui
                            .add(egui::Slider::new(&mut v.pip_size, 0.08..=0.5).show_value(false));
                        phosframe_ui::widgets::name(&r, &self.i18n.t("a11y-pip-size"));
                    });
                    widgets::toggle_row(
                        ui,
                        &p,
                        &anim,
                        &mut v.chroma_key,
                        &self.i18n.t("video-chroma"),
                    );
                }
            });
            ascii_frame(&mut cols[1], &p, &self.i18n.t("video-recent"), |ui| {
                ui.set_width(ui.available_width());
                let mut vids: Vec<(PathBuf, i64)> = std::fs::read_dir(&self.folders.videos)
                    .map(|rd| {
                        rd.flatten()
                            .map(|e| e.path())
                            .filter(|p| {
                                p.extension()
                                    .and_then(|e| e.to_str())
                                    .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
                            })
                            .map(|p| {
                                let t = crate::libworker::file_time(&p);
                                (p, t)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                vids.sort_by_key(|v| std::cmp::Reverse(v.1));
                if vids.is_empty() {
                    widgets::empty_state(
                        ui,
                        &p,
                        &self.anim(),
                        Icon::Video,
                        &self.i18n.t("video-none"),
                        &self.i18n.t("video-none-hint"),
                        None,
                    );
                }
                for (path, t) in vids.into_iter().take(15) {
                    ui.horizontal(|ui| {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(truncate(&name, 36))
                                        .font(theme::font::num()),
                                )
                                .frame(false),
                            )
                            .on_hover_text(self.i18n.t("video-play"))
                            .clicked()
                        {
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(&path)
                                .spawn();
                        }
                        ui.label(
                            egui::RichText::new(library_page::fmt_time(t))
                                .small()
                                .color(p.text3),
                        );
                        if widgets::icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Pen,
                            false,
                            true,
                            &self.i18n.t("vid-edit"),
                            22.0,
                        )
                        .clicked()
                        {
                            open_ed = Some(path.clone());
                        }
                        if widgets::icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Open,
                            false,
                            true,
                            &self.i18n.t("library-show-in-folder"),
                            22.0,
                        )
                        .clicked()
                        {
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(format!("/select,{}", path.display()))
                                .spawn();
                        }
                    });
                }
            });
        });
        ui.add_space(space::L);
        self.slideshow_ui(ui);
        if let Some(path) = open_ed {
            self.open_video_editor(&ctx, path);
        }
        match start {
            Some(true) => {
                let (cx, cy) = capture::cursor_pos();
                if let Some(m) = capture::monitors().into_iter().find(|m| {
                    PxRect {
                        x: m.x,
                        y: m.y,
                        w: m.width as i32,
                        h: m.height as i32,
                    }
                    .contains(cx, cy)
                }) {
                    self.start_recording(
                        &ctx,
                        PxRect {
                            x: m.x,
                            y: m.y,
                            w: m.width as i32,
                            h: m.height as i32,
                        },
                    );
                }
            }
            Some(false) => self.start_capture(&ctx, CapMode::VideoRegion),
            None => {}
        }
    }
}

#[cfg(test)]
mod recording_tests {
    use super::*;
    #[test]
    fn reduced_motion_and_pause_preserve_the_indicator() {
        for tick in 0..100 {
            let time = f64::from(tick) / 20.0;
            assert!(recording_dot(false, false, time));
            assert!(recording_dot(true, true, time));
        }
        assert!(recording_dot(true, false, 0.0));
        assert!(!recording_dot(true, false, 0.3));
    }
}
