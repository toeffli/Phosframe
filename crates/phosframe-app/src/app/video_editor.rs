//! Video editor on the Video page: clips (trim/split/join), zoom keys (manual + from clicks),
//! captions, chapters, noise reduction; export to MP4 / GIF / frame; video from images with narration.

use super::*;
use phosframe_video::edit::{Caption, Clip, EditProject, Zoom};
use std::sync::atomic::{AtomicU32, Ordering};

pub(super) struct VideoEditor {
    pub source: PathBuf,
    pub project: EditProject,
    /// Output time of the playhead.
    pub playhead: f64,
    pub chapters: Vec<(f64, String)>,
    preview: Option<(f64, TextureHandle)>,
    requested: f64,
    frame_slot: Arc<Mutex<Option<(f64, RgbaImage)>>>,
    req_tx: std::sync::mpsc::Sender<(PathBuf, f64)>,
    /// Zoom rectangle being dragged on the preview (normalised).
    zoom_drag: Option<(Pos2, Pos2)>,
    pick_zoom: bool,
    pub export_progress: Option<Arc<AtomicU32>>,
    gif_fps: u32,
    gif_width: u32,
}

use std::sync::Mutex;

fn preview_height(width: f32, viewport_height: f32) -> f32 {
    (width * 9.0 / 16.0).min((viewport_height * 0.45).clamp(48.0, 420.0))
}

impl VideoEditor {
    pub fn open(path: PathBuf, ctx: &egui::Context) -> Result<Self, String> {
        let dec = phosframe_video::decode::Decoder::open(&path)?;
        let dur = dec.duration;
        drop(dec);
        let clicks = phosframe_video::read_clicks(&path);
        let project = EditProject {
            clips: vec![Clip {
                path: path.clone(),
                start: 0.0,
                end: dur,
            }],
            zooms: phosframe_video::edit::zooms_from_clicks(&clicks, 2.0)
                .into_iter()
                .take(0)
                .collect(),
            fps: 30,
            bitrate: 8_000_000,
            ..EditProject::default()
        };
        // frame decoder thread: the latest request wins
        let (req_tx, req_rx) = std::sync::mpsc::channel::<(PathBuf, f64)>();
        let slot: Arc<Mutex<Option<(f64, RgbaImage)>>> = Arc::new(Mutex::new(None));
        let (s2, c2) = (slot.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("video-preview".into())
            .spawn(move || {
                let mut open: Option<(PathBuf, phosframe_video::decode::Decoder)> = None;
                while let Ok(mut req) = req_rx.recv() {
                    while let Ok(newer) = req_rx.try_recv() {
                        req = newer;
                    }
                    let (path, t) = req;
                    if open.as_ref().map(|(p, _)| p != &path).unwrap_or(true) {
                        open = phosframe_video::decode::Decoder::open(&path)
                            .ok()
                            .map(|d| (path.clone(), d));
                    }
                    if let Some((_, d)) = open.as_mut()
                        && let Ok(img) = d.frame_at(t)
                    {
                        if let Ok(mut s) = s2.lock() {
                            *s = Some((t, img));
                        }
                        c2.request_repaint();
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let mut ed = Self {
            source: path,
            project,
            playhead: 0.0,
            chapters: vec![],
            preview: None,
            requested: -1.0,
            frame_slot: slot,
            req_tx,
            zoom_drag: None,
            pick_zoom: false,
            export_progress: None,
            gif_fps: 12,
            gif_width: 800,
        };
        ed.request_frame();
        Ok(ed)
    }

    /// Source clip and source time for an output time.
    fn locate(&self, t: f64) -> Option<(usize, f64)> {
        let mut acc = 0.0;
        for (i, c) in self.project.clips.iter().enumerate() {
            let len = c.end - c.start;
            if t < acc + len || i + 1 == self.project.clips.len() {
                return Some((i, (c.start + (t - acc)).clamp(c.start, c.end)));
            }
            acc += len;
        }
        None
    }

    fn request_frame(&mut self) {
        if (self.requested - self.playhead).abs() < 1e-6 {
            return;
        }
        if let Some((i, st)) = self.locate(self.playhead) {
            let _ = self.req_tx.send((self.project.clips[i].path.clone(), st));
            self.requested = self.playhead;
        }
    }
}

fn fmt_t(t: f64) -> String {
    format!("{:02}:{:05.2}", (t / 60.0) as u32, t % 60.0)
}

impl App {
    pub(super) fn open_video_editor(&mut self, ctx: &egui::Context, path: PathBuf) {
        match VideoEditor::open(path, ctx) {
            Ok(ed) => {
                self.video.video_ed = Some(ed);
                self.go(ctx, Page::Video);
            }
            Err(e) => {
                self.error = Some((
                    self.i18n
                        .ta("editor-open-error", &[("error", FluentValue::from(e))]),
                    ctx.input(|i| i.time),
                ))
            }
        }
    }

    pub(super) fn video_editor_ui(&mut self, ui: &mut Ui, viewport_height: f32) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        let Some(ed) = self.video.video_ed.as_mut() else {
            return;
        };
        let total = ed.project.duration();
        // pick up decoded preview frame
        if let Ok(mut s) = ed.frame_slot.lock()
            && let Some((t, img)) = s.take()
        {
            ed.preview = Some((
                t,
                phosframe_editor::load_texture(
                    &ctx,
                    "video-preview",
                    &img,
                    egui::TextureOptions::LINEAR,
                ),
            ));
        }
        let mut close = false;
        let mut export = None;
        ui.horizontal_wrapped(|ui| {
            let mp4 = button(
                ui,
                &p,
                &anim,
                BtnKind::Primary,
                Some(Icon::Export),
                &self.i18n.t("vid-export-mp4"),
                ed.export_progress.is_none(),
            );
            if mp4.gained_focus() {
                mp4.scroll_to_me(None);
            }
            if mp4.clicked() {
                export = Some(1);
            }
            ui.label(
                egui::RichText::new(
                    ed.source
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .font(theme::font::num())
                .color(p.accent),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{} · {} {}",
                    fmt_t(total),
                    ed.project.clips.len(),
                    self.i18n.t("vid-clips")
                ))
                .small()
                .color(p.text2),
            );
            if widgets::icon_button(
                ui,
                &p,
                &anim,
                Icon::Close,
                false,
                true,
                &self.i18n.t("win-close"),
                24.0,
            )
            .clicked()
            {
                close = true;
            }
        });
        // ---- preview with zoom/caption overlay
        let avail = ui.available_width();
        let ph = preview_height(avail, viewport_height);
        // centred in the row (a maximized window is wider than the 16:9 preview)
        let (row, _) = ui.allocate_exact_size(vec2(avail, ph), Sense::hover());
        let rect = Rect::from_center_size(row.center(), vec2(ph * 16.0 / 9.0, ph));
        let resp = ui.interact(
            rect,
            ui.scope_id().with("video-preview"),
            Sense::click_and_drag(),
        );
        // the video is shown as it is: no CRT scanlines over it
        widgets::crt_hole(ui.ctx(), rect.intersect(ui.clip_rect()));
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(radius::M), p.canvas_bg);
        let mut img_rect = rect;
        if let Some((_, tex)) = &ed.preview {
            let ts = tex.resolution_vec2();
            let s = (rect.width() / ts.x).min(rect.height() / ts.y);
            img_rect = Rect::from_center_size(rect.center(), ts * s);
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let zr = phosframe_video::edit::zoom_rect(&ed.project.zooms, ed.playhead);
        if zr != (0.0, 0.0, 1.0, 1.0) {
            let r = Rect::from_min_size(
                img_rect.min + vec2(zr.0 * img_rect.width(), zr.1 * img_rect.height()),
                vec2(zr.2 * img_rect.width(), zr.3 * img_rect.height()),
            );
            painter.rect_stroke(
                r,
                CornerRadius::ZERO,
                Stroke::new(2.0, p.warning),
                StrokeKind::Outside,
            );
        }
        if let Some(c) = ed
            .project
            .captions
            .iter()
            .find(|c| ed.playhead >= c.start && ed.playhead < c.end)
        {
            painter.text(
                pos2(img_rect.center().x, img_rect.max.y - 24.0),
                Align2::CENTER_BOTTOM,
                &c.text,
                sans(16.0),
                Color32::WHITE,
            );
        }
        if ed.pick_zoom {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if resp.drag_started() {
                ed.zoom_drag = resp.interact_pointer_pos().map(|q| (q, q));
            }
            if let (Some((a, _)), Some(q)) = (ed.zoom_drag, resp.interact_pointer_pos()) {
                ed.zoom_drag = Some((a, q));
            }
            if let Some((a, b)) = ed.zoom_drag {
                painter.rect_stroke(
                    Rect::from_two_pos(a, b),
                    CornerRadius::ZERO,
                    Stroke::new(2.0, p.accent),
                    StrokeKind::Outside,
                );
            }
            if resp.drag_stopped()
                && let Some((a, b)) = ed.zoom_drag.take()
            {
                let r = Rect::from_two_pos(a, b).intersect(img_rect);
                if r.width() > 10.0 && r.height() > 10.0 {
                    // keep the output aspect ratio
                    let nw = r.width() / img_rect.width();
                    let nh = nw; // same zoom factor in both directions
                    let nx = ((r.min.x - img_rect.min.x) / img_rect.width()).clamp(0.0, 1.0 - nw);
                    let ny = ((r.center().y - img_rect.min.y) / img_rect.height() - nh / 2.0)
                        .clamp(0.0, (1.0 - nh).max(0.0));
                    ed.project.zooms.push(Zoom {
                        at: ed.playhead,
                        dur: 2.0,
                        rect: (nx, ny, nw, nh.min(1.0)),
                    });
                    ed.project.zooms.sort_by(|a, b| a.at.total_cmp(&b.at));
                }
                ed.pick_zoom = false;
            }
        }
        // ---- timeline
        let (tl, tresp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click_and_drag());
        let painter = ui.painter();
        painter.rect_filled(tl, CornerRadius::same(radius::S), p.bg2);
        let to_x = |t: f64| tl.min.x + (t / total.max(0.001)) as f32 * tl.width();
        let mut acc = 0.0;
        for (i, c) in ed.project.clips.iter().enumerate() {
            let len = c.end - c.start;
            let r = Rect::from_min_max(
                pos2(to_x(acc), tl.min.y + 6.0),
                pos2(to_x(acc + len), tl.max.y - 16.0),
            );
            painter.rect(
                r.shrink2(vec2(1.0, 0.0)),
                CornerRadius::same(3),
                if i % 2 == 0 {
                    p.accent2.gamma_multiply(0.45)
                } else {
                    p.accent_dim.gamma_multiply(0.45)
                },
                Stroke::new(1.0, p.border_strong),
                StrokeKind::Inside,
            );
            acc += len;
        }
        for z in &ed.project.zooms {
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(to_x(z.at), tl.max.y - 14.0),
                    pos2(to_x(z.at + z.dur), tl.max.y - 9.0),
                ),
                CornerRadius::ZERO,
                p.warning,
            );
        }
        for c in &ed.project.captions {
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(to_x(c.start), tl.max.y - 7.0),
                    pos2(to_x(c.end), tl.max.y - 2.0),
                ),
                CornerRadius::ZERO,
                p.text, // captions: a palette colour, apart from zooms (warning) and clips (green)
            );
        }
        for (t, _) in &ed.chapters {
            painter.line_segment(
                [pos2(to_x(*t), tl.min.y), pos2(to_x(*t), tl.max.y)],
                Stroke::new(1.0, p.text2),
            );
        }
        let x = to_x(ed.playhead);
        painter.line_segment(
            [pos2(x, tl.min.y - 2.0), pos2(x, tl.max.y + 2.0)],
            Stroke::new(2.0, p.accent),
        );
        tresp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Slider, true, self.i18n.t("vid-timeline"))
        });
        if tresp.gained_focus() {
            tresp.scroll_to_me(None);
        }
        widgets::focus_ring(ui, &tresp, &p);
        if tresp.has_focus() {
            let frame = 1.0 / ed.project.fps.max(1) as f64;
            ui.input_mut(|i| {
                for (key, step) in [
                    (egui::Key::ArrowLeft, -frame),
                    (egui::Key::ArrowRight, frame),
                ] {
                    if i.consume_key(egui::Modifiers::NONE, key) {
                        ed.playhead = (ed.playhead + step).clamp(0.0, total);
                    }
                }
            });
        }
        if (tresp.clicked() || tresp.dragged())
            && let Some(q) = tresp.interact_pointer_pos()
        {
            ed.playhead = (((q.x - tl.min.x) / tl.width()) as f64 * total).clamp(0.0, total);
        }
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} / {}", fmt_t(ed.playhead), fmt_t(total)))
                    .font(theme::font::num()),
            );
            let step = 1.0 / ed.project.fps.max(1) as f64;
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, key, d) in [
                (Icon::SkipBack, "vid-back-second", -1.0),
                (Icon::FrameBack, "vid-back-frame", -step),
                (Icon::FrameFwd, "vid-fwd-frame", step),
                (Icon::SkipFwd, "vid-fwd-second", 1.0),
            ] {
                if widgets::icon_button(ui, &p, &anim, icon, false, true, &self.i18n.t(key), 26.0)
                    .clicked()
                {
                    ed.playhead = (ed.playhead + d).clamp(0.0, total);
                }
            }
        });
        ed.request_frame();

        ui.add_space(space::S);
        // Each narrow section occupies a full row; wide windows keep the three columns.
        let columns = if ui.available_width() >= 900.0 { 3 } else { 1 };
        ui.columns(columns, |cols| {
            // clips
            ascii_frame(&mut cols[0], &p, &self.i18n.t("vid-clips-title"), |ui| {
                ui.set_width(ui.available_width());
                let mut remove = None;
                let n = ed.project.clips.len();
                let located = ed.locate(ed.playhead);
                for (i, c) in ed.project.clips.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}.", i + 1))
                                .font(theme::font::label())
                                .color(p.text2),
                        );
                        let r = ui.add(
                            egui::DragValue::new(&mut c.start)
                                .range(0.0..=c.end - 0.05)
                                .speed(0.02)
                                .suffix(" s")
                                .fixed_decimals(2),
                        );
                        phosframe_ui::widgets::name(
                            &r,
                            &format!("{}. {}", i + 1, self.i18n.t("a11y-start")),
                        );
                        ui.label("–");
                        let (lo, hi) = (c.start + 0.05, c.end.max(c.start + 0.05) + 3600.0);
                        let r = ui.add(
                            egui::DragValue::new(&mut c.end)
                                .range(lo..=hi)
                                .speed(0.02)
                                .suffix(" s")
                                .fixed_decimals(2),
                        );
                        phosframe_ui::widgets::name(
                            &r,
                            &format!("{}. {}", i + 1, self.i18n.t("a11y-end")),
                        );
                        if let Some((ci, st)) = located
                            && ci == i
                        {
                            if widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::MarkIn,
                                false,
                                true,
                                &self.i18n.t("vid-set-in"),
                                22.0,
                            )
                            .clicked()
                            {
                                c.start = st.min(c.end - 0.05);
                            }
                            if widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::MarkOut,
                                false,
                                true,
                                &self.i18n.t("vid-set-out"),
                                22.0,
                            )
                            .clicked()
                            {
                                c.end = st.max(c.start + 0.05);
                            }
                        }
                        if n > 1
                            && widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Trash,
                                false,
                                true,
                                &format!("{}. {}", i + 1, self.i18n.t("vid-remove-clip")),
                                22.0,
                            )
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    ed.project.clips.remove(i);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(self.i18n.t("vid-split")).clicked()
                        && let Some((i, st)) = ed.locate(ed.playhead)
                    {
                        let c = ed.project.clips[i].clone();
                        if st - c.start > 0.1 && c.end - st > 0.1 {
                            ed.project.clips[i].end = st;
                            ed.project.clips.insert(
                                i + 1,
                                Clip {
                                    path: c.path,
                                    start: st,
                                    end: c.end,
                                },
                            );
                        }
                    }
                    if ui.button(self.i18n.t("vid-add-clip")).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("MP4", &["mp4"])
                            .pick_file()
                        && let Ok(d) = phosframe_video::decode::Decoder::open(&path)
                    {
                        ed.project.clips.push(Clip {
                            path,
                            start: 0.0,
                            end: d.duration,
                        });
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(self.i18n.t("vid-denoise"));
                    let r = ui.add(
                        egui::Slider::new(&mut ed.project.denoise, 0.0..=1.0).show_value(false),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("vid-denoise"));
                });
            });
            // zoom + chapters
            ascii_frame(
                &mut cols[1 % columns],
                &p,
                &self.i18n.t("vid-zoom-title"),
                |ui| {
                    ui.set_width(ui.available_width());
                    let mut remove = None;
                    for (i, z) in ed.project.zooms.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            let r = ui.add(
                                egui::DragValue::new(&mut z.at)
                                    .range(0.0..=total)
                                    .speed(0.05)
                                    .suffix(" s")
                                    .fixed_decimals(1),
                            );
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-zoom-at")),
                            );
                            let r = ui.add(
                                egui::DragValue::new(&mut z.dur)
                                    .range(0.2..=30.0)
                                    .speed(0.05)
                                    .suffix(" s")
                                    .fixed_decimals(1),
                            );
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-zoom-duration")),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:.1}×", 1.0 / z.rect.2.max(0.05)))
                                    .small()
                                    .color(p.warning),
                            );
                            if widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Trash,
                                false,
                                true,
                                &format!("{}. {}", i + 1, self.i18n.t("vid-remove-zoom")),
                                22.0,
                            )
                            .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        ed.project.zooms.remove(i);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(egui::Button::selectable(
                                ed.pick_zoom,
                                self.i18n.t("vid-add-zoom"),
                            ))
                            .on_hover_text(self.i18n.t("vid-add-zoom-tip"))
                            .clicked()
                        {
                            ed.pick_zoom = !ed.pick_zoom;
                        }
                        let clicks = phosframe_video::read_clicks(&ed.source);
                        if ui
                            .add_enabled(
                                !clicks.is_empty(),
                                egui::Button::new(self.i18n.ta(
                                    "vid-auto-zoom",
                                    &[("count", FluentValue::from(clicks.len()))],
                                )),
                            )
                            .clicked()
                        {
                            ed.project.zooms =
                                phosframe_video::edit::zooms_from_clicks(&clicks, 2.0);
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(self.i18n.t("vid-chapters"))
                            .color(p.text2)
                            .small(),
                    );
                    let mut remove = None;
                    for (i, (t, title)) in ed.chapters.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(fmt_t(*t)).font(theme::font::label()));
                            let r = ui.add(egui::TextEdit::singleline(title).desired_width(140.0));
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-chapter-title")),
                            );
                            if widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Trash,
                                false,
                                true,
                                &format!("{}. {}", i + 1, self.i18n.t("vid-remove-chapter")),
                                22.0,
                            )
                            .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        ed.chapters.remove(i);
                    }
                    if ui.button(self.i18n.t("vid-add-chapter")).clicked() {
                        ed.chapters.push((
                            ed.playhead,
                            format!("{} {}", self.i18n.t("vid-chapter"), ed.chapters.len() + 1),
                        ));
                        ed.chapters.sort_by(|a, b| a.0.total_cmp(&b.0));
                    }
                },
            );
            // captions + export
            ascii_frame(
                &mut cols[2 % columns],
                &p,
                &self.i18n.t("vid-captions"),
                |ui| {
                    ui.set_width(ui.available_width());
                    let mut remove = None;
                    for (i, c) in ed.project.captions.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            let r = ui.add(
                                egui::DragValue::new(&mut c.start)
                                    .range(0.0..=total)
                                    .speed(0.05)
                                    .fixed_decimals(1),
                            );
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-start")),
                            );
                            let r = ui.add(
                                egui::DragValue::new(&mut c.end)
                                    .range(c.start..=total)
                                    .speed(0.05)
                                    .fixed_decimals(1),
                            );
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-end")),
                            );
                            let r = ui
                                .add(egui::TextEdit::singleline(&mut c.text).desired_width(150.0));
                            phosframe_ui::widgets::name(
                                &r,
                                &format!("{}. {}", i + 1, self.i18n.t("a11y-caption-text")),
                            );
                            if widgets::icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Trash,
                                false,
                                true,
                                &format!("{}. {}", i + 1, self.i18n.t("vid-remove-caption")),
                                22.0,
                            )
                            .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        ed.project.captions.remove(i);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(self.i18n.t("vid-add-caption")).clicked() {
                            ed.project.captions.push(Caption {
                                start: ed.playhead,
                                end: (ed.playhead + 3.0).min(total),
                                text: self.i18n.t("default-text"),
                            });
                            ed.project
                                .captions
                                .sort_by(|a, b| a.start.total_cmp(&b.start));
                        }
                        ui.checkbox(&mut ed.project.burn_captions, self.i18n.t("vid-burn"));
                    });
                    ui.add_space(10.0);
                    let busy = ed.export_progress.is_some();
                    ui.horizontal_wrapped(|ui| {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            None,
                            &self.i18n.t("vid-export-gif"),
                            !busy,
                        )
                        .clicked()
                        {
                            export = Some(2);
                        }
                        let r = ui.add(
                            egui::DragValue::new(&mut ed.gif_fps)
                                .range(5..=30)
                                .suffix(" fps"),
                        );
                        phosframe_ui::widgets::name(&r, &self.i18n.t("a11y-gif-fps"));
                        let r = ui.add(
                            egui::DragValue::new(&mut ed.gif_width)
                                .range(160..=1920)
                                .suffix(" px"),
                        );
                        phosframe_ui::widgets::name(&r, &self.i18n.t("a11y-gif-width"));
                    });
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Ghost,
                        None,
                        &self.i18n.t("vid-export-frame"),
                        !busy,
                    )
                    .clicked()
                    {
                        export = Some(3);
                    }
                    if let Some(pr) = &ed.export_progress {
                        ui.add(
                            egui::ProgressBar::new(pr.load(Ordering::Relaxed) as f32 / 1000.0)
                                .show_percentage(),
                        );
                        ctx.request_repaint_after(Duration::from_millis(200));
                    }
                },
            );
        });
        if close {
            self.video.video_ed = None;
            return;
        }
        if let Some(kind) = export {
            self.video_export(&ctx, kind);
        }
    }

    fn video_export(&mut self, ctx: &egui::Context, kind: u8) {
        let Some(ed) = self.video.video_ed.as_mut() else {
            return;
        };
        let stem = format!(
            "{}_edit",
            ed.source
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
        let (ext, name) = match kind {
            1 => ("mp4", "MP4"),
            2 => ("gif", "GIF"),
            _ => ("png", "PNG"),
        };
        let Some(out) = rfd::FileDialog::new()
            .set_directory(&self.folders.videos)
            .set_file_name(format!("{stem}.{ext}"))
            .add_filter(name, &[ext])
            .save_file()
        else {
            return;
        };
        let progress = Arc::new(AtomicU32::new(0));
        ed.export_progress = Some(progress.clone());
        let project = ed.project.clone();
        let chapters = ed.chapters.clone();
        let located = ed
            .locate(ed.playhead)
            .map(|(i, t)| (project.clips[i].path.clone(), t));
        let range = ed
            .locate(ed.playhead)
            .map(|(i, _)| project.clips[i].clone());
        let (gif_fps, gif_w) = (ed.gif_fps, ed.gif_width);
        let tx = self.startup.events_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let pr = |f: f32| progress.store((f * 1000.0) as u32, Ordering::Relaxed);
            let res = match kind {
                1 => phosframe_video::edit::export(&project, &out, &pr).and_then(|_| {
                    if !project.captions.is_empty() {
                        phosframe_video::edit::write_srt(
                            &project.captions,
                            &out.with_extension("srt"),
                        )?;
                    }
                    if !chapters.is_empty() {
                        let s: Vec<String> = chapters
                            .iter()
                            .map(|(t, n)| {
                                format!("{:02}:{:02} {n}", (*t as u32) / 60, (*t as u32) % 60)
                            })
                            .collect();
                        std::fs::write(out.with_extension("chapters.txt"), s.join("\n"))
                            .map_err(|e| e.to_string())?;
                    }
                    Ok(())
                }),
                2 => match range {
                    Some(c) => phosframe_video::edit::export_gif(
                        &c.path, c.start, c.end, gif_fps, gif_w, &out, &pr,
                    ),
                    None => Err("no clip".into()),
                },
                _ => match located {
                    Some((path, t)) => phosframe_video::edit::export_frame(&path, t, &out),
                    None => Err("no clip".into()),
                },
            };
            let _ = tx.send(ShellEvent::ExportDone(res.map(|_| out)));
            ctx.request_repaint();
        });
    }

    /// "Video from images": pick pictures, optional narration recorded from the microphone.
    pub(super) fn slideshow_ui(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        ascii_frame(ui, &p, &self.i18n.t("slides-title"), |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if ui.button(self.i18n.t("slides-pick")).clicked()
                    && let Some(files) = rfd::FileDialog::new()
                        .set_directory(&self.folders.captures)
                        .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "webp"])
                        .pick_files()
                {
                    self.video.slides = files;
                }
                ui.label(self.i18n.ta(
                    "slides-count",
                    &[("count", FluentValue::from(self.video.slides.len()))],
                ));
                ui.add_space(space::S);
                ui.label(egui::RichText::new(self.i18n.t("slides-per-picture")).color(p.text2));
                let r = ui.add(
                    egui::DragValue::new(&mut self.video.slide_secs)
                        .range(0.5..=30.0)
                        .speed(0.1)
                        .suffix(" s"),
                );
                phosframe_ui::widgets::name(&r, &self.i18n.t("slides-per-picture"));
            });
            ui.horizontal(|ui| match &self.video.narration_rec {
                Some(r) => {
                    let lvl = r.level.load(Ordering::Relaxed) as f32 / 1000.0;
                    chip(ui, &p, "REC ●", p.danger);
                    ui.add(egui::ProgressBar::new(lvl).desired_width(80.0));
                    if ui.button(self.i18n.t("video-stop")).clicked()
                        && let Some(r) = self.video.narration_rec.take()
                    {
                        self.video.narration = Some(r.stop());
                    }
                }
                None => {
                    let has_pictures = !self.video.slides.is_empty();
                    let r = ui.add_enabled(
                        has_pictures,
                        egui::Button::new(self.i18n.t("slides-narrate")),
                    );
                    let r = if has_pictures {
                        r.on_hover_text(self.i18n.t("slides-narrate-tip"))
                    } else {
                        r.on_disabled_hover_text(self.i18n.t("slides-narrate-first"))
                    };
                    if r.clicked() {
                        match phosframe_video::audio::MicRecorder::start() {
                            Ok(r) => self.video.narration_rec = Some(r),
                            Err(e) => self.error = Some((e, ctx.input(|i| i.time))),
                        }
                    }
                    if let Some(n) = &self.video.narration {
                        ui.label(
                            egui::RichText::new(format!("{:.1} s", n.len() as f64 / 96_000.0))
                                .small()
                                .color(p.accent_dim),
                        );
                        if widgets::icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Trash,
                            false,
                            true,
                            &self.i18n.t("slides-remove-narration"),
                            22.0,
                        )
                        .clicked()
                        {
                            self.video.narration = None;
                        }
                    }
                }
            });
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                Some(Icon::Video),
                &self.i18n.t("slides-make"),
                !self.video.slides.is_empty(),
            )
            .clicked()
                && let Some(out) = rfd::FileDialog::new()
                    .set_directory(&self.folders.videos)
                    .set_file_name("Phosframe_slides.mp4")
                    .add_filter("MP4", &["mp4"])
                    .save_file()
            {
                let files = self.video.slides.clone();
                let secs = self.video.slide_secs as f64;
                let narr = self.video.narration.clone();
                let tx = self.startup.events_tx.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let imgs: Vec<RgbaImage> = files
                        .iter()
                        .filter_map(|f| image::open(f).ok().map(|i| i.to_rgba8()))
                        .collect();
                    let res = phosframe_video::edit::images_to_video(
                        &imgs,
                        secs,
                        30,
                        narr.as_deref(),
                        &out,
                    )
                    .map(|_| out);
                    let _ = tx.send(ShellEvent::ExportDone(res));
                    ctx.request_repaint();
                });
            }
        });
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn short_window_reserves_space_for_timeline_and_transport() {
        for scale in [1.0, 1.25, 1.5] {
            let height = 300.0 / scale;
            assert!(preview_height(650.0 / scale, height) + 92.0 <= height);
        }
    }
}
