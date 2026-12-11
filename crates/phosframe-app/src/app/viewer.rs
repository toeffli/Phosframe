//! Image viewer: open a picture, go through the pictures of its folder, zoom, rotate, slideshow,
//! full screen, file details and EXIF, delete (Recycle Bin), rename, copy / move, open in the editor.
//! Decoding runs on worker threads (with the neighbours read ahead), so paging is instant.

use super::*;
use egui::Vec2;
use phosframe_doc::picture::{self, Picture};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

type Loaded = (PathBuf, Result<Arc<Picture>, String>);

pub(super) struct Viewer {
    pub list: Vec<PathBuf>,
    pub idx: usize,
    /// The picture on screen: path, decoded picture, texture of the current frame.
    shown: Option<(PathBuf, Arc<Picture>, TextureHandle)>,
    /// Decoded pictures around the current one (read ahead).
    cache: Vec<(PathBuf, Arc<Picture>)>,
    pending: HashSet<PathBuf>,
    /// Pictures that could not be decoded: not asked for again until the user pages or opens
    /// anew (else a missing file is retried every frame).
    failed: HashSet<PathBuf>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    error: Option<(PathBuf, String)>,
    /// None = fit into the window; Some(k) = k screen pixels per picture pixel.
    zoom: Option<f32>,
    pan: Vec2,
    /// Quarter turns clockwise, mirrored horizontally / vertically (view only until saved).
    rot: u8,
    flip_h: bool,
    flip_v: bool,
    /// The transform the texture was made with.
    tex_state: (u8, bool, bool, usize),
    /// Animation: current frame and when it started.
    frame: usize,
    frame_t: f64,
    /// Slideshow: when the next picture is due.
    slideshow: Option<f64>,
    pub fullscreen: bool,
    pub info: bool,
    strip: bool,
    thumbs: HashMap<PathBuf, (Option<TextureHandle>, u64)>,
    thumb_tx: Sender<Loaded>,
    thumb_rx: Receiver<Loaded>,
    thumb_busy: usize,
    rename: Option<String>,
    confirm_delete: bool,
    /// Whether the drive has a Recycle Bin, asked once when the delete dialog opens.
    delete_bin: Option<bool>,
    note: Option<(String, f64)>,
    /// Index the thumbnail strip last scrolled to.
    strip_follow: usize,
    /// The "?" key table is open.
    help: bool,
}

impl Default for Viewer {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (thumb_tx, thumb_rx) = channel();
        Self {
            list: vec![],
            idx: 0,
            shown: None,
            cache: vec![],
            pending: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
            error: None,
            zoom: None,
            pan: Vec2::ZERO,
            rot: 0,
            flip_h: false,
            flip_v: false,
            tex_state: (0, false, false, 0),
            frame: 0,
            frame_t: 0.0,
            slideshow: None,
            fullscreen: false,
            info: false,
            strip: true,
            thumbs: HashMap::new(),
            thumb_tx,
            thumb_rx,
            thumb_busy: 0,
            rename: None,
            confirm_delete: false,
            delete_bin: None,
            note: None,
            strip_follow: usize::MAX,
            help: false,
        }
    }
}

/// Picture after the view transform (quarter turns, mirroring).
fn transformed(img: &RgbaImage, rot: u8, fh: bool, fv: bool) -> RgbaImage {
    use image::imageops;
    let mut out = match rot % 4 {
        1 => imageops::rotate90(img),
        2 => imageops::rotate180(img),
        3 => imageops::rotate270(img),
        _ => img.clone(),
    };
    if fh {
        imageops::flip_horizontal_in_place(&mut out);
    }
    if fv {
        imageops::flip_vertical_in_place(&mut out);
    }
    out
}

fn human_size(b: u64) -> String {
    if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / 1048576.0)
    } else {
        format!("{:.0} KB", (b as f64 / 1024.0).max(1.0))
    }
}

impl Viewer {
    /// Drops decoded pictures and thumbnails (loaded again when the viewer is shown).
    pub fn free_caches(&mut self) {
        self.cache.clear();
        self.thumbs.clear();
        self.shown = None;
    }

    pub fn current(&self) -> Option<&PathBuf> {
        self.list.get(self.idx)
    }

    fn request(&mut self, ctx: &egui::Context, path: &Path) {
        if self.cache.iter().any(|(p, _)| p == path)
            || self.failed.contains(path)
            || !self.pending.insert(path.to_path_buf())
        {
            return;
        }
        let (tx, p, c) = (self.tx.clone(), path.to_path_buf(), ctx.clone());
        std::thread::spawn(move || {
            let r = picture::load(&p).map(Arc::new);
            let _ = tx.send((p, r));
            c.request_repaint();
        });
    }

    fn reset_view(&mut self) {
        self.zoom = None;
        self.pan = Vec2::ZERO;
        self.rot = 0;
        self.flip_h = false;
        self.flip_v = false;
        self.frame = 0;
    }

    /// Drops an unsaved turn or mirror; zoom and position stay.
    fn unturn(&mut self) {
        self.rot = 0;
        self.flip_h = false;
        self.flip_v = false;
    }

    /// Zoom (None = fit to the window), for the status bar.
    pub fn zoom(&self) -> Option<f32> {
        self.zoom
    }

    /// The current file is decoded and on screen.
    pub fn has_picture(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|(p, _, _)| Some(p) == self.current())
    }

    /// PHOSFRAME_DEMO (test instance only): a state for the screenshot sweep.
    pub fn demo(&mut self, what: &str) {
        match what {
            "viewer-info" => self.info = true,
            "viewer-turned" => {
                self.info = true;
                self.rot = 1;
            }
            "viewer-help" => self.help = true,
            _ => {}
        }
    }
}

impl App {
    /// Opens `path` in the viewer, with the other pictures of its folder.
    pub(super) fn viewer_open(&mut self, ctx: &egui::Context, path: &Path) {
        let v = &mut self.viewer;
        v.list = picture::siblings(path);
        v.idx = v.list.iter().position(|p| p == path).unwrap_or(0);
        v.reset_view();
        v.error = None;
        v.failed.clear();
        v.shown = None;
        test_log(&format!(
            "viewer open {} ({} in folder)",
            path.display(),
            v.list.len()
        ));
        self.go(ctx, Page::Viewer);
    }

    fn viewer_step(&mut self, delta: isize) {
        let n = self.viewer.list.len();
        if n == 0 {
            return;
        }
        let v = &mut self.viewer;
        v.idx = (v.idx as isize + delta).rem_euclid(n as isize) as usize;
        v.reset_view();
        v.error = None;
        // paging is the user's retry: a picture that failed may be there again
        v.failed.clear();
    }

    /// Loads results, keeps the current picture and its neighbours decoded, advances animations
    /// and the slideshow. Called every frame while the viewer page is shown.
    fn viewer_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let v = &mut self.viewer;
        while let Ok((p, r)) = v.rx.try_recv() {
            v.pending.remove(&p);
            match r {
                Ok(pic) => v.cache.push((p, pic)),
                Err(e) => {
                    test_log(&format!("viewer error {e}"));
                    v.failed.insert(p.clone());
                    v.error = Some((p, e));
                }
            }
        }
        let Some(cur) = v.current().cloned() else {
            return;
        };
        // keep the current picture, the one before and the one after
        let n = v.list.len();
        let near: Vec<PathBuf> = [v.idx, (v.idx + 1) % n, (v.idx + n - 1) % n]
            .iter()
            .map(|i| v.list[*i].clone())
            .collect();
        v.cache.retain(|(p, _)| near.contains(p));
        for p in &near {
            v.request(ctx, p);
        }
        let ready = v
            .cache
            .iter()
            .find(|(p, _)| *p == cur)
            .map(|(_, pic)| pic.clone());
        // never the previous picture under the new name: until the current one is decoded, the
        // canvas says it is loading (or why it cannot be opened), and copy / save / turn have
        // nothing to act on
        if ready.is_none() && v.shown.as_ref().is_some_and(|(p, _, _)| *p != cur) {
            v.shown = None;
        }
        if let Some(pic) = ready {
            let changed = v.shown.as_ref().is_none_or(|(p, _, _)| *p != cur);
            if changed {
                v.frame = 0;
                v.frame_t = now;
            }
            // animation
            if pic.frames.len() > 1 {
                let dur = pic.frames[v.frame.min(pic.frames.len() - 1)].1 as f64 / 1000.0;
                if now - v.frame_t >= dur {
                    v.frame = (v.frame + 1) % pic.frames.len();
                    v.frame_t = now;
                }
                ctx.request_repaint_after(Duration::from_millis(15));
            }
            let state = (v.rot, v.flip_h, v.flip_v, v.frame);
            if changed || v.tex_state != state {
                let img = transformed(&pic.frames[v.frame].0, v.rot, v.flip_h, v.flip_v);
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                match (&mut v.shown, changed) {
                    (Some((_, _, tex)), false) => tex.set(ci, egui::TextureOptions::LINEAR),
                    _ => {
                        let tex = ctx.load_texture("viewer", ci, egui::TextureOptions::LINEAR);
                        v.shown = Some((cur.clone(), pic.clone(), tex));
                        test_log(&format!(
                            "viewer shown {} {}x{} {} frames={}",
                            cur.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                            pic.first().width(),
                            pic.first().height(),
                            pic.format,
                            pic.frames.len()
                        ));
                    }
                }
                v.tex_state = state;
            }
        }
        // slideshow
        if let Some(due) = v.slideshow {
            if now >= due {
                let secs = self.features.viewer_slideshow_secs.clamp(1.0, 60.0) as f64;
                self.viewer.slideshow = Some(now + secs);
                self.viewer_step(1);
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // thumbnails
        let v = &mut self.viewer;
        while let Ok((p, r)) = v.thumb_rx.try_recv() {
            v.thumb_busy = v.thumb_busy.saturating_sub(1);
            let tex = r.ok().map(|pic| {
                phosframe_editor::load_texture(
                    ctx,
                    &format!("vthumb-{}", p.display()),
                    pic.first(),
                    egui::TextureOptions::LINEAR,
                )
            });
            v.thumbs.insert(p, (tex, ctx.cumulative_frame_nr()));
        }
        if v.thumbs.len() > 400 {
            let mut by_age: Vec<(u64, PathBuf)> =
                v.thumbs.iter().map(|(p, (_, u))| (*u, p.clone())).collect();
            by_age.sort();
            for (_, p) in by_age.into_iter().take(v.thumbs.len() - 300) {
                v.thumbs.remove(&p);
            }
        }
    }

    fn viewer_thumb(&mut self, ctx: &egui::Context, p: &Path) -> Option<TextureHandle> {
        let frame = ctx.cumulative_frame_nr();
        let v = &mut self.viewer;
        if let Some((t, used)) = v.thumbs.get_mut(p) {
            *used = frame;
            return t.clone();
        }
        if v.thumb_busy < 4 {
            v.thumb_busy += 1;
            v.thumbs.insert(p.to_path_buf(), (None, frame));
            let (tx, p, c) = (v.thumb_tx.clone(), p.to_path_buf(), ctx.clone());
            std::thread::spawn(move || {
                let r = picture::thumbnail(&p, 128).map(|img| {
                    Arc::new(Picture {
                        frames: vec![(img, 0)],
                        format: String::new(),
                        stored_size: (0, 0),
                        exif: vec![],
                    })
                });
                let _ = tx.send((p, r));
                c.request_repaint();
            });
        }
        None
    }

    fn viewer_note(&mut self, ctx: &egui::Context, msg: String) {
        self.viewer.note = Some((msg, ctx.input(|i| i.time)));
    }

    /// Keyboard shortcuts of the viewer.
    fn viewer_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input()
            || self.viewer.rename.is_some()
            || self.viewer.confirm_delete
        {
            return;
        }
        use egui::Key;
        let (cmd, k) = ctx.input(|i| {
            let mut k = None;
            for key in [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::PageUp,
                Key::PageDown,
                Key::Home,
                Key::End,
                Key::Space,
                Key::Plus,
                Key::Equals,
                Key::Minus,
                Key::Num0,
                Key::Num1,
                Key::F,
                Key::R,
                Key::L,
                Key::H,
                Key::V,
                Key::F11,
                Key::Enter,
                Key::Escape,
                Key::Delete,
                Key::F2,
                Key::I,
                Key::T,
                Key::S,
                Key::E,
                Key::C,
                Key::O,
                Key::Questionmark,
                Key::F1,
            ] {
                if i.key_pressed(key) {
                    k = Some(key);
                    break;
                }
            }
            (i.modifiers.command, k)
        });
        let Some(k) = k else { return };
        let n = self.viewer.list.len();
        match k {
            Key::ArrowLeft | Key::PageUp => self.viewer_step(-1),
            Key::ArrowRight | Key::PageDown | Key::Space => self.viewer_step(1),
            Key::Home => {
                self.viewer.idx = 0;
                self.viewer.reset_view();
            }
            Key::End if n > 0 => {
                self.viewer.idx = n - 1;
                self.viewer.reset_view();
            }
            Key::Plus | Key::Equals => self.viewer_zoom_by(1.25),
            Key::Minus => self.viewer_zoom_by(0.8),
            Key::Num0 | Key::F => {
                self.viewer.zoom = None;
                self.viewer.pan = Vec2::ZERO;
            }
            Key::Num1 => {
                self.viewer.zoom = Some(1.0);
                self.viewer.pan = Vec2::ZERO;
            }
            Key::R => self.viewer.rot = (self.viewer.rot + 1) % 4,
            Key::L => self.viewer.rot = (self.viewer.rot + 3) % 4,
            Key::H => self.viewer.flip_h = !self.viewer.flip_h,
            Key::V => self.viewer.flip_v = !self.viewer.flip_v,
            Key::F11 | Key::Enter => self.viewer_fullscreen(ctx, !self.viewer.fullscreen),
            Key::Questionmark | Key::F1 => self.viewer.help = !self.viewer.help,
            Key::Escape => {
                if self.viewer.help {
                    self.viewer.help = false;
                } else if self.viewer.slideshow.is_some() {
                    self.viewer.slideshow = None;
                } else if self.viewer.fullscreen {
                    self.viewer_fullscreen(ctx, false);
                }
            }
            Key::Delete => self.viewer.confirm_delete = self.viewer.current().is_some(),
            Key::F2 => {
                self.viewer.rename = self
                    .viewer
                    .current()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned());
            }
            Key::I => self.viewer.info = !self.viewer.info,
            Key::T => self.viewer.strip = !self.viewer.strip,
            Key::S => self.viewer_slideshow(ctx),
            Key::E => self.viewer_to_editor(ctx),
            Key::C if cmd => self.viewer_copy(ctx),
            Key::O if cmd => self.viewer_open_dialog(ctx),
            _ => {}
        }
    }

    fn viewer_zoom_by(&mut self, k: f32) {
        let cur = self.viewer.zoom.unwrap_or(self.viewer_fit_scale);
        self.viewer.zoom = Some((cur * k).clamp(0.02, 32.0));
    }

    fn viewer_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.viewer.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    fn viewer_slideshow(&mut self, ctx: &egui::Context) {
        if self.viewer.slideshow.is_some() {
            self.viewer.slideshow = None;
        } else {
            let secs = self.features.viewer_slideshow_secs.clamp(1.0, 60.0) as f64;
            self.viewer.slideshow = Some(ctx.input(|i| i.time) + secs);
            test_log("viewer slideshow on");
        }
    }

    fn viewer_open_dialog(&mut self, ctx: &egui::Context) {
        let exts: Vec<&str> = picture::EXTENSIONS.to_vec();
        let dir = self
            .viewer
            .current()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.folders.captures.clone());
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(self.i18n.t("viewer-pictures"), &exts)
            .set_directory(dir)
            .pick_file()
        {
            self.viewer_open(ctx, &p);
        }
    }

    fn viewer_to_editor(&mut self, ctx: &egui::Context) {
        let Some(p) = self.viewer.current().cloned() else {
            return;
        };
        // a file the viewer could not open: the editor cannot either, and the page must not
        // switch to whatever document the editor still holds
        if self.viewer.error.as_ref().is_some_and(|(ep, _)| *ep == p) {
            return;
        }
        let (rot, fh, fv) = (self.viewer.rot, self.viewer.flip_h, self.viewer.flip_v);
        let pic = self
            .viewer
            .shown
            .as_ref()
            .filter(|(sp, _, _)| *sp == p)
            .map(|(_, pic, _)| pic.clone());
        match pic {
            Some(pic) => {
                let img = transformed(pic.first(), rot, fh, fv);
                let title = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let initial = self.i18n.t("history-initial");
                self.steps.editing = None;
                self.doc = Some(Doc::new(ctx, title, Arc::new(img), initial));
                self.go(ctx, Page::Editor);
            }
            None => self.open_path(ctx, &p),
        }
        if self.doc.is_some() {
            self.go(ctx, Page::Editor);
        }
    }

    fn viewer_copy(&mut self, ctx: &egui::Context) {
        let cur = self.viewer.current();
        let Some((_, pic, _)) = self
            .viewer
            .shown
            .as_ref()
            .filter(|(p, _, _)| Some(p) == cur)
        else {
            return;
        };
        let img = transformed(
            &pic.frames[0].0,
            self.viewer.rot,
            self.viewer.flip_h,
            self.viewer.flip_v,
        );
        let ok = arboard::Clipboard::new()
            .and_then(|mut c| {
                c.set_image(arboard::ImageData {
                    width: img.width() as usize,
                    height: img.height() as usize,
                    bytes: std::borrow::Cow::Owned(img.into_raw()),
                })
            })
            .is_ok();
        let msg = self.i18n.t(if ok {
            "viewer-copied"
        } else {
            "viewer-copy-failed"
        });
        self.viewer_note(ctx, msg);
    }

    /// Removes the current file from the list after it was deleted or moved away.
    fn viewer_drop_current(&mut self) {
        let v = &mut self.viewer;
        if v.idx < v.list.len() {
            let p = v.list.remove(v.idx);
            v.cache.retain(|(c, _)| *c != p);
            v.thumbs.remove(&p);
        }
        if v.idx >= v.list.len() {
            v.idx = v.list.len().saturating_sub(1);
        }
        v.shown = None;
        v.reset_view();
    }

    /// To the Recycle Bin, or (`permanent`: the user confirmed it on a drive without one) for good.
    fn viewer_delete(&mut self, ctx: &egui::Context, permanent: bool) {
        let Some(p) = self.viewer.current().cloned() else {
            return;
        };
        let r = if permanent {
            std::fs::remove_file(&p).map_err(|e| e.to_string())
        } else {
            crate::shell::recycle(&p)
        };
        match r {
            Ok(()) => {
                test_log(&format!(
                    "viewer {} {}",
                    if permanent { "deleted" } else { "recycled" },
                    p.display()
                ));
                self.viewer_drop_current();
                let msg = self.i18n.t(if permanent {
                    "viewer-deleted-permanent"
                } else {
                    "viewer-deleted"
                });
                self.viewer_note(ctx, msg);
            }
            Err(e) => self.error = Some((e, ctx.input(|i| i.time))),
        }
    }

    fn viewer_rename(&mut self, ctx: &egui::Context, stem: &str) {
        let Some(p) = self.viewer.current().cloned() else {
            return;
        };
        let stem = stem.trim();
        let bad = stem.is_empty()
            || stem
                .chars()
                .any(|c| r#"\/:*?"<>|"#.contains(c) || c.is_control());
        if bad {
            let msg = self.i18n.t("viewer-rename-invalid");
            return self.viewer_note(ctx, msg);
        }
        let ext = p
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let to = p.with_file_name(format!("{stem}{ext}"));
        if to == p {
            return;
        }
        // "Foto" → "foto": the same file for Windows (exists() is true), a valid rename
        let case_only = to.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase();
        if to.exists() && !case_only {
            let msg = self.i18n.t("viewer-rename-exists");
            return self.viewer_note(ctx, msg);
        }
        match std::fs::rename(&p, &to) {
            Ok(()) => {
                test_log(&format!("viewer renamed {}", to.display()));
                let v = &mut self.viewer;
                v.list[v.idx] = to.clone();
                v.cache
                    .iter_mut()
                    .filter(|(c, _)| *c == p)
                    .for_each(|(c, _)| *c = to.clone());
                if let Some((sp, _, _)) = &mut v.shown {
                    *sp = to;
                }
            }
            Err(e) => self.error = Some((e.to_string(), ctx.input(|i| i.time))),
        }
    }

    fn viewer_copy_to(&mut self, ctx: &egui::Context, mv: bool) {
        let Some(p) = self.viewer.current().cloned() else {
            return;
        };
        let Some(dir) = rfd::FileDialog::new()
            .set_directory(p.parent().unwrap_or(Path::new(".")))
            .pick_folder()
        else {
            return;
        };
        let to = dir.join(p.file_name().unwrap_or_default());
        if to.exists() {
            let msg = self.i18n.t("viewer-rename-exists");
            return self.viewer_note(ctx, msg);
        }
        let r = if mv {
            std::fs::rename(&p, &to)
                .or_else(|_| std::fs::copy(&p, &to).and_then(|_| std::fs::remove_file(&p)))
        } else {
            std::fs::copy(&p, &to).map(|_| ())
        };
        match r {
            Ok(()) => {
                if mv {
                    self.viewer_drop_current();
                }
                let msg = self.i18n.ta(
                    if mv {
                        "viewer-moved"
                    } else {
                        "viewer-copied-to"
                    },
                    &[("path", FluentValue::from(dir.display().to_string()))],
                );
                self.viewer_note(ctx, msg);
            }
            Err(e) => self.error = Some((e.to_string(), ctx.input(|i| i.time))),
        }
    }

    /// Writes the turned / mirrored picture back into its file (formats Phosframe can write).
    fn viewer_save_transform(&mut self, ctx: &egui::Context) {
        use phosframe_doc::picture::{SaveRefused, Saved};
        let Some((p, _, _)) = self.viewer.shown.clone() else {
            return;
        };
        // without quality loss only: JPEG gets a new EXIF orientation, other formats the same
        // pixels again; written next to the file and then moved over it
        let r = phosframe_doc::picture::save_transformed(
            &p,
            self.viewer.rot,
            self.viewer.flip_h,
            self.viewer.flip_v,
        );
        match r {
            Ok(how) => {
                test_log(&format!("viewer saved transform {} {how:?}", p.display()));
                let v = &mut self.viewer;
                v.cache.retain(|(c, _)| *c != p);
                v.thumbs.remove(&p);
                v.shown = None;
                v.reset_view();
                let msg = self.i18n.t(match how {
                    Saved::Orientation => "viewer-saved-orientation",
                    Saved::Lossless => "viewer-saved",
                });
                self.viewer_note(ctx, msg);
            }
            Err(SaveRefused::Unsupported) => {
                let msg = self.i18n.t("viewer-save-unsupported");
                self.viewer_note(ctx, msg);
            }
            Err(SaveRefused::NoLosslessJpeg) => {
                let msg = self.i18n.t("viewer-save-no-lossless");
                self.viewer_note(ctx, msg);
            }
            Err(SaveRefused::Failed(e)) => self.error = Some((e, ctx.input(|i| i.time))),
        }
    }

    /// The picture itself: zoom with the wheel around the pointer, drag to pan, double-click
    /// switches between "fit" and 100 %.
    fn viewer_canvas(&mut self, ui: &mut Ui, area: Rect) {
        let p = self.p;
        let resp = ui.allocate_rect(area, Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(
            area,
            CornerRadius::ZERO,
            if self.viewer.fullscreen {
                Color32::BLACK
            } else {
                p.bg2
            },
        );
        let Some((_, _, tex)) = &self.viewer.shown else {
            let msg = match (&self.viewer.error, self.viewer.current()) {
                (Some((ep, e)), Some(c)) if ep == c => self.i18n.ta(
                    "viewer-cannot-open",
                    &[("error", FluentValue::from(e.clone()))],
                ),
                (_, Some(_)) => self.i18n.t("viewer-loading"),
                _ => {
                    // nothing open: a short guide and the open button
                    let anim = self.anim();
                    let open = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(area.shrink(24.0)), |ui| {
                            ui.add_space((area.height() * 0.5 - 110.0).max(0.0));
                            widgets::empty_state(
                                ui,
                                &p,
                                &anim,
                                Icon::Viewer,
                                &self.i18n.t("viewer-empty-title"),
                                &self.i18n.t("viewer-empty"),
                                Some((Icon::Open, &self.i18n.t("viewer-empty-action"))),
                            )
                        })
                        .inner;
                    if open {
                        let ctx = ui.ctx().clone();
                        self.viewer_open_dialog(&ctx);
                    }
                    return;
                }
            };
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                msg,
                sans(14.0),
                p.text3,
            );
            return;
        };
        // in points: at 100 % one picture pixel is one physical pixel, whatever the scaling
        let size = tex.resolution_vec2() / ui.ctx().pixels_per_point();
        let fit = (area.width() / size.x).min(area.height() / size.y).min(1.0);
        self.viewer_fit_scale = fit;
        let scale = self.viewer.zoom.unwrap_or(fit);
        // wheel zoom around the pointer
        if resp.hovered() {
            let (wheel, ptr) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y + i.zoom_delta().ln() * 300.0,
                    i.pointer.hover_pos(),
                )
            });
            if wheel.abs() > 0.1
                && let Some(ptr) = ptr
            {
                let k = (wheel / 300.0).exp();
                let new = (scale * k).clamp(0.02, 32.0);
                let center = area.center() + self.viewer.pan;
                self.viewer.pan += (ptr - center) * (1.0 - new / scale);
                self.viewer.zoom = Some(new);
            }
        }
        if resp.dragged() {
            self.viewer.pan += resp.drag_delta();
        }
        if resp.double_clicked() {
            if self.viewer.zoom.is_some() {
                self.viewer.zoom = None;
                self.viewer.pan = Vec2::ZERO;
            } else {
                self.viewer.zoom = Some(1.0);
            }
        }
        let scale = self.viewer.zoom.unwrap_or(fit);
        if self.viewer.zoom.is_none() {
            self.viewer.pan = Vec2::ZERO;
        }
        let r = Rect::from_center_size(area.center() + self.viewer.pan, size * scale);
        let Some((_, _, tex)) = &self.viewer.shown else {
            return;
        };
        painter.image(
            tex.id(),
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if self.viewer.zoom.is_some() || self.viewer.pan != Vec2::ZERO {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    pub(super) fn page_viewer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = self.p;
        self.viewer_tick(&ctx);
        if self.script.viewer_demo.is_some() {
            self.viewer_demo_step(&ctx);
        }
        self.viewer_keys(&ctx);
        if !self.viewer.fullscreen {
            if let Some(a) = self.viewer_toolbar(ui) {
                self.viewer_act(&ctx, a);
            }
            self.viewer_title_line(ui);
            ui.add_space(space::XS);
        }
        // body: picture (+ info panel on the right, thumbnail strip below)
        let full = ui.available_rect_before_wrap();
        let strip_h = if self.viewer.strip && !self.viewer.fullscreen && self.viewer.list.len() > 1
        {
            92.0
        } else {
            0.0
        };
        let info_w = if self.viewer.info { 280.0 } else { 0.0 };
        let canvas = Rect::from_min_max(full.min, pos2(full.max.x - info_w, full.max.y - strip_h));
        self.viewer_canvas(ui, canvas);
        if self.viewer.shown.is_some()
            && let Some(a) = self.viewer_overlays(ui, canvas)
        {
            self.viewer_act(&ctx, a);
        }
        if info_w > 0.0 {
            let r = Rect::from_min_max(
                pos2(canvas.max.x + 8.0, full.min.y),
                pos2(full.max.x, canvas.max.y),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            self.viewer_info(&mut child);
        }
        if strip_h > 0.0 {
            let r = Rect::from_min_max(pos2(full.min.x, canvas.max.y + 6.0), full.max);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            self.viewer_strip(&mut child);
        }
        ui.allocate_rect(full, Sense::hover());
        self.viewer_dialogs(&ctx);
        self.viewer_help(&ctx);
        if let Some((msg, t)) = &self.viewer.note
            && ctx.input(|i| i.time) - t < 4.0
        {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::unique("viewer-note"),
            ));
            let pos = pos2(canvas.center().x, canvas.max.y - 30.0);
            let galley = painter.layout_no_wrap(msg.clone(), theme::font::body(), p.text);
            let bg = Rect::from_center_size(pos, galley.size() + vec2(24.0, 12.0));
            painter.rect_filled(bg, CornerRadius::same(radius::M), p.panel);
            painter.galley(bg.center() - galley.size() / 2.0, galley, p.text);
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    /// The toolbar: groups with separators, the labelled main action and the two panel switches
    /// on the right. What does not fit the width goes into "⋯" (never a second row).
    fn viewer_toolbar(&mut self, ui: &mut Ui) -> Option<&'static str> {
        use ToolGroup as G;
        let p = self.p;
        let anim = self.anim();
        let n = self.viewer.list.len();
        let has = n > 0;
        // the current file is decoded and on screen: what acts on the picture needs it (a file
        // that cannot be opened can still be renamed, moved or deleted)
        let pic = self.viewer.has_picture();
        let transformed = self.viewer.rot != 0 || self.viewer.flip_h || self.viewer.flip_v;
        let zoom = self.viewer.zoom.unwrap_or(self.viewer_fit_scale);
        let t = |k: &str| self.i18n.t(k);
        let counter = if has {
            format!("{} / {}", self.viewer.idx + 1, n)
        } else {
            "0 / 0".to_owned()
        };
        let edit_label = t("viewer-edit-short");
        let info_label = t("viewer-panel-info");
        let strip_label = t("viewer-panel-strip");
        let text_w = |s: &str, f: egui::FontId| {
            ui.painter()
                .layout_no_wrap(s.to_owned(), f, p.text)
                .size()
                .x
        };
        // an icon button and the gap after it; a separator
        const B: f32 = 36.0;
        const SEP: f32 = 13.0;
        let counter_w = text_w(&counter, theme::font::num()) + 12.0;
        let edit_w = text_w(&edit_label, sans(13.5)) + 22.0 + 28.0 + 4.0;
        let chip_w = |s: &str| text_w(s, sans(13.0)) + PANEL_CHIP_PAD + 4.0;
        let widths = [
            (G::Open, B + SEP),
            (G::Nav, 2.0 * B + counter_w + 4.0 + SEP),
            (G::Zoom, 2.0 * B + ZOOM_W + 4.0),
            (G::FitSize, 2.0 * B + SEP),
            (G::Turn, 2.0 * B + SEP),
            (G::Show, 2.0 * B),
            (G::Edit, edit_w),
            (G::CopyDelete, 2.0 * B + SEP),
            (G::Panels, chip_w(&info_label) + chip_w(&strip_label) + SEP),
        ];
        // "⋯" always stays
        let avail = ui.available_width() - B - 8.0;
        let shown = fit_groups(avail, &widths);
        // no room for the labelled panel switches: icon-only ones, if those fit
        let (shown, compact) = if shown.contains(&G::Panels) {
            (shown, false)
        } else {
            let mut narrow = widths;
            for w in narrow.iter_mut().filter(|w| w.0 == G::Panels) {
                w.1 = 2.0 * B + SEP;
            }
            let shown = fit_groups(avail, &narrow);
            let compact = shown.contains(&G::Panels);
            (shown, compact)
        };
        let on = |g: G| shown.contains(&g);
        let b = |ui: &mut Ui, icon: Icon, key: &str, active: bool, en: bool| {
            // a disabled tool is never shown as active (empty viewer)
            icon_button(ui, &p, &anim, icon, active && en, en, &t(key), 32.0).clicked()
        };
        let mut act: Option<&'static str> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let mut started = false;
            for g in G::LEFT {
                if !on(g) {
                    continue;
                }
                // zoom and its presets are one group
                if started && !(g == G::FitSize && on(G::Zoom)) {
                    tool_sep(ui, &p);
                }
                started = true;
                match g {
                    G::Open => {
                        if b(ui, Icon::Open, "viewer-open", false, true) {
                            act = Some("open");
                        }
                    }
                    G::Nav => {
                        if b(ui, Icon::Prev, "viewer-prev", false, n > 1) {
                            act = Some("prev");
                        }
                        ui.add_sized(
                            vec2(counter_w, 32.0),
                            egui::Label::new(
                                egui::RichText::new(&counter)
                                    .font(theme::font::num())
                                    .color(if has { p.text } else { p.text3 }),
                            ),
                        );
                        if b(ui, Icon::Next, "viewer-next", false, n > 1) {
                            act = Some("next");
                        }
                    }
                    G::Zoom => {
                        if b(ui, Icon::ZoomOut, "viewer-zoom-out", false, pic) {
                            act = Some("zoomout");
                        }
                        if let Some(a) = zoom_menu(ui, &p, &anim, zoom, pic, &t) {
                            act = Some(a);
                        }
                        if b(ui, Icon::ZoomIn, "viewer-zoom-in", false, pic) {
                            act = Some("zoomin");
                        }
                    }
                    G::FitSize => {
                        if b(ui, Icon::Fit, "viewer-fit", self.viewer.zoom.is_none(), pic) {
                            act = Some("fit");
                        }
                        if b(
                            ui,
                            Icon::ActualSize,
                            "viewer-100",
                            self.viewer.zoom == Some(1.0),
                            pic,
                        ) {
                            act = Some("100");
                        }
                    }
                    G::Turn => {
                        if b(ui, Icon::RotateLeft, "viewer-rotate-left", false, pic) {
                            act = Some("rotl");
                        }
                        if b(ui, Icon::Rotate, "viewer-rotate", false, pic) {
                            act = Some("rot");
                        }
                    }
                    G::Show => {
                        let slides = self.viewer.slideshow.is_some();
                        if b(ui, Icon::Play, "viewer-slideshow", slides, n > 1) {
                            act = Some("slides");
                        }
                        if b(ui, Icon::Fullscreen, "viewer-fullscreen", false, pic) {
                            act = Some("full");
                        }
                    }
                    _ => {}
                }
            }
            // the right-hand side, pushed to the edge
            let right: f32 = widths
                .iter()
                .filter(|(g, _)| G::RIGHT.contains(g) && on(*g))
                .map(|(g, w)| {
                    if *g == G::Panels && compact {
                        2.0 * B + SEP
                    } else {
                        *w
                    }
                })
                .sum::<f32>()
                + B;
            ui.add_space((ui.available_width() - right).max(0.0));
            if on(G::Edit)
                && widgets::button(
                    ui,
                    &p,
                    &anim,
                    widgets::BtnKind::Primary,
                    Some(Icon::Editor),
                    &edit_label,
                    pic,
                )
                .on_hover_text(t("viewer-edit"))
                .clicked()
            {
                act = Some("edit");
            }
            if on(G::CopyDelete) {
                if b(ui, Icon::Copy, "viewer-copy", false, pic) {
                    act = Some("copy");
                }
                // set apart from copy; red under the pointer
                tool_sep(ui, &p);
                let r = icon_button(
                    ui,
                    &p,
                    &anim,
                    Icon::Trash,
                    false,
                    has,
                    &t("viewer-delete"),
                    32.0,
                );
                if r.hovered() && has {
                    widgets::paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.rect.center(), vec2(16.0, 16.0)),
                        Icon::Trash,
                        p.danger,
                    );
                }
                if r.clicked() {
                    act = Some("delete");
                }
            }
            let more = icon_button(
                ui,
                &p,
                &anim,
                Icon::More,
                false,
                true,
                &t("editor-more-tools"),
                32.0,
            );
            let picked = egui::Popup::menu(&more)
                .show(|ui| {
                    let mut pick = None;
                    let mut item = |ui: &mut Ui, key: &str, a: &'static str, en: bool| {
                        if ui.add_enabled(en, egui::Button::new(t(key))).clicked() {
                            pick = Some(a);
                            ui.close();
                        }
                    };
                    let mut hidden_any = false;
                    for g in G::LEFT.into_iter().chain(G::RIGHT) {
                        if on(g) || g == G::Nav {
                            continue;
                        }
                        hidden_any = true;
                        match g {
                            G::Open => item(ui, "viewer-open", "open", true),
                            G::Zoom => {
                                item(ui, "viewer-zoom-in", "zoomin", pic);
                                item(ui, "viewer-zoom-out", "zoomout", pic);
                            }
                            G::FitSize => {
                                item(ui, "viewer-fit", "fit", pic);
                                item(ui, "viewer-100", "100", pic);
                            }
                            G::Turn => {
                                item(ui, "viewer-rotate-left", "rotl", pic);
                                item(ui, "viewer-rotate", "rot", pic);
                            }
                            G::Show => {
                                item(ui, "viewer-slideshow", "slides", n > 1);
                                item(ui, "viewer-fullscreen", "full", pic);
                            }
                            G::Edit => item(ui, "viewer-edit", "edit", pic),
                            G::CopyDelete => {
                                item(ui, "viewer-copy", "copy", pic);
                                item(ui, "viewer-delete", "delete", has);
                            }
                            G::Panels => {
                                item(ui, "viewer-info", "info", has);
                                item(ui, "viewer-strip", "strip", n > 1);
                            }
                            G::Nav => {}
                        }
                    }
                    if hidden_any {
                        ui.separator();
                    }
                    item(ui, "viewer-flip-h", "fliph", pic);
                    item(ui, "viewer-flip-v", "flipv", pic);
                    item(ui, "viewer-save-transform", "savet", pic && transformed);
                    ui.separator();
                    item(ui, "viewer-rename", "rename", has);
                    item(ui, "viewer-copy-to", "copyto", has);
                    item(ui, "viewer-move-to", "moveto", has);
                    item(ui, "viewer-show-folder", "folder", has);
                    ui.separator();
                    item(ui, "viewer-help", "help", true);
                    pick
                })
                .and_then(|r| r.inner);
            if picked.is_some() {
                act = picked;
            }
            if on(G::Panels) {
                tool_sep(ui, &p);
                // a single picture has no strip: its switch is off and disabled (U-106)
                for (icon, label, key, a, sel, en) in [
                    (
                        Icon::Info,
                        &info_label,
                        "viewer-info",
                        "info",
                        self.viewer.info,
                        has,
                    ),
                    (
                        Icon::Strip,
                        &strip_label,
                        "viewer-strip",
                        "strip",
                        self.viewer.strip,
                        n > 1,
                    ),
                ] {
                    let label = if compact { "" } else { label.as_str() };
                    let name = t(key);
                    if panel_chip(ui, &p, &anim, icon, label, &name, en.then_some(sel))
                        .on_hover_text(name)
                        .clicked()
                    {
                        act = Some(a);
                    }
                }
            }
        });
        act
    }

    /// Under the toolbar: the file name, then size, file size and format in quieter type.
    fn viewer_title_line(&self, ui: &mut Ui) {
        let p = self.p;
        let Some(path) = self.viewer.current() else {
            return;
        };
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut meta = vec![];
        let shown = self.viewer.shown.as_ref().filter(|(sp, _, _)| sp == path);
        if let Some((_, pic, _)) = shown {
            let (w, h) = (pic.first().width(), pic.first().height());
            meta.push(format!("{w} × {h} px"));
        }
        if let Ok(m) = std::fs::metadata(path) {
            meta.push(human_size(m.len()));
        }
        if let Some((_, pic, _)) = shown {
            meta.push(pic.format.clone());
        }
        let meta = meta.join("  ·  ");
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let meta_w = ui
                .painter()
                .layout_no_wrap(meta.clone(), theme::font::num(), p.text2)
                .size()
                .x;
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - meta_w - space::M).max(80.0));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&name)
                            .font(theme::font::body())
                            .color(p.text),
                    )
                    .truncate(),
                )
                .on_hover_text(path.display().to_string());
            });
            ui.label(
                egui::RichText::new(meta)
                    .font(theme::font::num())
                    .color(p.text3),
            );
        });
    }

    /// Runs a toolbar, menu or on-picture command.
    fn viewer_act(&mut self, ctx: &egui::Context, a: &str) {
        let zoom_to = |v: &mut Viewer, z: Option<f32>| {
            v.zoom = z;
            v.pan = Vec2::ZERO;
        };
        match a {
            "open" => self.viewer_open_dialog(ctx),
            "prev" => self.viewer_step(-1),
            "next" => self.viewer_step(1),
            "fit" => zoom_to(&mut self.viewer, None),
            "100" => zoom_to(&mut self.viewer, Some(1.0)),
            "z50" => zoom_to(&mut self.viewer, Some(0.5)),
            "z200" => zoom_to(&mut self.viewer, Some(2.0)),
            "z400" => zoom_to(&mut self.viewer, Some(4.0)),
            "zoomin" => self.viewer_zoom_by(1.25),
            "zoomout" => self.viewer_zoom_by(0.8),
            "rot" => self.viewer.rot = (self.viewer.rot + 1) % 4,
            "rotl" => self.viewer.rot = (self.viewer.rot + 3) % 4,
            "fliph" => self.viewer.flip_h = !self.viewer.flip_h,
            "flipv" => self.viewer.flip_v = !self.viewer.flip_v,
            "unturn" => self.viewer.unturn(),
            "slides" => self.viewer_slideshow(ctx),
            "full" => self.viewer_fullscreen(ctx, true),
            "info" => self.viewer.info = !self.viewer.info,
            "strip" => self.viewer.strip = !self.viewer.strip,
            "help" => self.viewer.help = !self.viewer.help,
            "edit" => self.viewer_to_editor(ctx),
            "copy" => self.viewer_copy(ctx),
            "delete" => self.viewer.confirm_delete = true,
            "savet" => self.viewer_save_transform(ctx),
            "rename" => {
                self.viewer.rename = self
                    .viewer
                    .current()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned());
            }
            "copyto" => self.viewer_copy_to(ctx, false),
            "moveto" => self.viewer_copy_to(ctx, true),
            "folder" => {
                if let Some(p) = self.viewer.current() {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(format!("/select,{}", p.display()))
                        .spawn();
                }
            }
            _ => {}
        }
    }

    /// On the picture: paging arrows at the edges (under the pointer), the zoom badge, and the
    /// bar that says a turn or mirror is only on screen yet.
    fn viewer_overlays(&mut self, ui: &mut Ui, area: Rect) -> Option<&'static str> {
        let p = self.p;
        let anim = self.anim();
        let mut act = None;
        let n = self.viewer.list.len();
        if n > 1 && ui.rect_contains_pointer(area) {
            for (left, icon, a) in [(true, Icon::Prev, "prev"), (false, Icon::Next, "next")] {
                let x = if left {
                    area.left() + 32.0
                } else {
                    area.right() - 32.0
                };
                let r = Rect::from_center_size(pos2(x, area.center().y), vec2(44.0, 44.0));
                let resp = ui.interact(r, Id::unique(("viewer-arrow", left)), Sense::click());
                let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                let painter = ui.painter_at(area);
                painter.circle_filled(
                    r.center(),
                    20.0,
                    Color32::from_black_alpha((110.0 + 80.0 * h) as u8),
                );
                widgets::paint_icon(
                    &painter,
                    Rect::from_center_size(r.center(), vec2(18.0, 18.0)),
                    icon,
                    lerp_color(Color32::from_white_alpha(190), Color32::WHITE, h),
                );
                let tip = self
                    .i18n
                    .t(if left { "viewer-prev" } else { "viewer-next" });
                if resp.on_hover_text(tip).clicked() {
                    act = Some(a);
                }
            }
        }
        if self.viewer.fullscreen {
            return act;
        }
        // zoom badge, bottom right
        let zoom = self.viewer.zoom.unwrap_or(self.viewer_fit_scale);
        let painter = ui.painter_at(area);
        let g = painter.layout_no_wrap(
            format!("{:.0} %", zoom * 100.0),
            theme::font::label(),
            p.text2,
        );
        let badge = Rect::from_min_size(
            area.right_bottom() - g.size() - vec2(22.0, 18.0),
            g.size() + vec2(14.0, 8.0),
        );
        painter.rect(
            badge,
            CornerRadius::same(radius::S),
            p.panel.gamma_multiply(0.9),
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        painter.galley(badge.min + vec2(7.0, 4.0), g, p.text2);
        // turned or mirrored, but the file is unchanged
        let v = &self.viewer;
        if v.rot != 0 || v.flip_h || v.flip_v {
            let mut what = vec![];
            if v.rot != 0 {
                what.push(self.i18n.ta(
                    "viewer-unsaved-rot",
                    &[("deg", FluentValue::from(v.rot as u32 * 90))],
                ));
            }
            if v.flip_h || v.flip_v {
                what.push(self.i18n.t("viewer-unsaved-flip"));
            }
            let what = what.join(", ");
            let mut chars = what.chars();
            let what: String = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            let text = self
                .i18n
                .ta("viewer-unsaved", &[("what", FluentValue::from(what))]);
            let save = self.i18n.t("viewer-unsaved-save");
            let reset = self.i18n.t("viewer-unsaved-reset");
            let width =
                |s: &str, f: egui::FontId| painter.layout_no_wrap(s.to_owned(), f, p.text).size().x;
            // the two buttons: labels, padding, the save icon, the gap between them
            let buttons_w =
                width(&save, sans(13.5)) + width(&reset, sans(13.5)) + 2.0 * 28.0 + 22.0 + space::S;
            let text_w = width(&text, theme::font::body());
            let bar_w = area.width() - 2.0 * space::S;
            // one row where it fits, else the buttons go under the text
            let one_row = 16.0 + text_w + buttons_w + 2.0 * space::S + 3.0 * space::M <= bar_w;
            let bar = Rect::from_min_size(
                area.min + vec2(space::S, space::S),
                vec2(bar_w, if one_row { 46.0 } else { 84.0 }),
            );
            painter.rect(
                bar,
                CornerRadius::same(radius::M),
                p.panel,
                Stroke::new(1.0, p.warning.gamma_multiply(0.7)),
                StrokeKind::Inside,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(bar.shrink2(vec2(space::M, 6.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            let ui = &mut child;
            let row_h = if one_row { 34.0 } else { 30.0 };
            let message = |ui: &mut Ui, max_w: f32| {
                ui.spacing_mut().item_spacing.x = space::S;
                let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                widgets::paint_icon(ui.painter(), ir, Icon::Rotate, p.warning);
                ui.scope(|ui| {
                    ui.set_max_width(max_w.max(40.0));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&text)
                                .font(theme::font::body())
                                .color(p.text),
                        )
                        .truncate(),
                    );
                });
            };
            let mut buttons = |ui: &mut Ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                if widgets::button(ui, &p, &anim, widgets::BtnKind::Ghost, None, &reset, true)
                    .clicked()
                {
                    act = Some("unturn");
                }
                if widgets::button(
                    ui,
                    &p,
                    &anim,
                    widgets::BtnKind::Secondary,
                    Some(Icon::Save),
                    &save,
                    true,
                )
                .on_hover_text(self.i18n.t("viewer-save-transform"))
                .clicked()
                {
                    act = Some("savet");
                }
            };
            let full_w = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(full_w, row_h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if one_row {
                        message(ui, full_w - buttons_w - 16.0 - 2.0 * space::S);
                        ui.with_layout(Layout::right_to_left(Align::Center), &mut buttons);
                    } else {
                        message(ui, full_w - 16.0 - space::S);
                    }
                },
            );
            if !one_row {
                ui.allocate_ui_with_layout(
                    vec2(full_w, 36.0),
                    Layout::right_to_left(Align::Center),
                    &mut buttons,
                );
            }
        }
        act
    }

    /// "?": the viewer's keys in one table.
    fn viewer_help(&mut self, ctx: &egui::Context) {
        if !self.viewer.help {
            return;
        }
        let p = self.p;
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("viewer-help")).show(ctx, |ui| {
            ui.label(
                egui::RichText::new(self.i18n.t("viewer-help"))
                    .font(theme::font::title())
                    .color(p.text),
            );
            ui.add_space(space::S);
            egui::Grid::new("viewer-help-grid")
                .num_columns(2)
                .spacing(vec2(space::L, 6.0))
                .show(ui, |ui| {
                    for (keys, what) in VIEWER_KEYS {
                        ui.label(
                            egui::RichText::new(*keys)
                                .font(theme::font::num())
                                .color(p.accent),
                        );
                        ui.label(egui::RichText::new(self.i18n.t(what)).color(p.text2));
                        ui.end_row();
                    }
                });
            ui.add_space(space::S);
            if ui.button(self.i18n.t("viewer-help-close")).clicked() {
                close = true;
            }
        });
        if close || modal.should_close() {
            self.viewer.help = false;
        }
    }

    fn viewer_info(&mut self, ui: &mut Ui) {
        let p = self.p;
        let Some(path) = self.viewer.current().cloned() else {
            return;
        };
        let mut show_folder = false;
        ascii_frame(ui, &p, &self.i18n.t("viewer-info-title"), |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let row = |ui: &mut Ui, k: &str, v: String| {
                        ui.label(egui::RichText::new(k).small().color(p.text3));
                        ui.label(
                            egui::RichText::new(v)
                                .font(theme::font::num())
                                .color(p.text),
                        );
                        ui.add_space(3.0);
                    };
                    row(
                        ui,
                        &self.i18n.t("viewer-info-name"),
                        path.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    );
                    // the folder in one line, shortened in the middle; the whole path on hover
                    let folder = path
                        .parent()
                        .map(|d| d.display().to_string())
                        .unwrap_or_default();
                    ui.label(
                        egui::RichText::new(self.i18n.t("viewer-info-folder"))
                            .small()
                            .color(p.text3),
                    );
                    let max = (ui.available_width() / 7.4) as usize;
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(elide_middle(&folder, max))
                                .font(theme::font::num())
                                .color(p.text),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&folder);
                    if ui.link(self.i18n.t("viewer-show-folder")).clicked() {
                        show_folder = true;
                    }
                    ui.add_space(3.0);
                    if let Ok(m) = std::fs::metadata(&path) {
                        row(ui, &self.i18n.t("viewer-info-size"), human_size(m.len()));
                        if let Ok(t) = m.modified() {
                            let secs = t
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            row(
                                ui,
                                &self.i18n.t("viewer-info-modified"),
                                library_page::fmt_time(secs as i64),
                            );
                        }
                    }
                    if let Some((sp, pic, _)) = &self.viewer.shown
                        && *sp == path
                    {
                        let (w, h) = (pic.first().width(), pic.first().height());
                        row(
                            ui,
                            &self.i18n.t("viewer-info-dimensions"),
                            format!("{w} × {h} px ({:.1} MP)", (w as f64 * h as f64) / 1e6),
                        );
                        row(
                            ui,
                            &self.i18n.t("viewer-info-format"),
                            if pic.frames.len() > 1 {
                                format!(
                                    "{} · {} {}",
                                    pic.format,
                                    pic.frames.len(),
                                    self.i18n.t("viewer-info-frames")
                                )
                            } else {
                                pic.format.clone()
                            },
                        );
                        if !pic.exif.is_empty() {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.label(
                                egui::RichText::new("EXIF")
                                    .font(theme::font::label())
                                    .color(p.accent_dim),
                            );
                            for (k, v) in &pic.exif {
                                row(ui, k, v.clone());
                            }
                        }
                    }
                });
        });
        if show_folder {
            self.viewer_act(&ui.ctx().clone(), "folder");
        }
    }

    fn viewer_strip(&mut self, ui: &mut Ui) {
        let p = self.p;
        let ctx = ui.ctx().clone();
        let n = self.viewer.list.len();
        let cur = self.viewer.idx;
        // only the pictures around the current one get thumbnails (fast in large folders)
        let from = cur.saturating_sub(40);
        let to = (cur + 40).min(n);
        let mut go = None;
        let avail = ui.available_width();
        egui::ScrollArea::horizontal()
            .id_salt("viewer-strip")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let tiles = (to - from) as f32 * (84.0 + ui.spacing().item_spacing.x);
                    ui.add_space(((avail - tiles) / 2.0).max(0.0));
                    for i in from..to {
                        let path = self.viewer.list[i].clone();
                        let (r, resp) = ui.allocate_exact_size(vec2(84.0, 76.0), Sense::click());
                        let painter = ui.painter_at(r);
                        painter.rect_filled(r, CornerRadius::same(radius::S), p.panel);
                        if let Some(t) = self.viewer_thumb(&ctx, &path) {
                            let s = t.resolution_vec2();
                            let k = (80.0 / s.x).min(72.0 / s.y);
                            painter.image(
                                t.id(),
                                Rect::from_center_size(r.center(), s * k),
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        if i == cur {
                            painter.rect_stroke(
                                r,
                                CornerRadius::same(radius::S),
                                Stroke::new(2.0, p.accent),
                                egui::StrokeKind::Inside,
                            );
                            if self.viewer.strip_follow != cur {
                                resp.scroll_to_me(Some(Align::Center));
                            }
                        }
                        if resp.clicked() {
                            go = Some(i);
                        }
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        // screen readers: the file name, and which picture is on screen
                        resp.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::Button, true, i == cur, &name)
                        });
                        resp.on_hover_text(name);
                    }
                });
            });
        self.viewer.strip_follow = cur;
        if let Some(i) = go {
            self.viewer.idx = i;
            self.viewer.reset_view();
        }
    }

    fn viewer_dialogs(&mut self, ctx: &egui::Context) {
        let p = self.p;
        if self.viewer.confirm_delete {
            let name = self
                .viewer
                .current()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut close = false;
            let mut del = false;
            // no Recycle Bin on this drive: say that it is deleted for good, no Enter shortcut
            let current = self.viewer.current().cloned();
            let bin = *self
                .viewer
                .delete_bin
                .get_or_insert_with(|| current.is_some_and(|p| crate::shell::has_recycle_bin(&p)));
            egui::Modal::new(Id::unique("viewer-delete")).show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(self.i18n.ta(
                        if bin {
                            "viewer-delete-ask"
                        } else {
                            "viewer-delete-permanent-ask"
                        },
                        &[("name", FluentValue::from(name))],
                    ))
                    .color(if bin { p.text } else { p.danger }),
                );
                ui.horizontal(|ui| {
                    let yes = self.i18n.t(if bin {
                        "viewer-delete-yes"
                    } else {
                        "viewer-delete-permanent"
                    });
                    if ui.button(yes).clicked()
                        || (bin && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        del = true;
                    }
                    if ui.button(self.i18n.t("capture-cancel")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        close = true;
                    }
                });
            });
            if del {
                self.viewer.confirm_delete = false;
                self.viewer.delete_bin = None;
                self.viewer_delete(ctx, !bin);
            } else if close {
                self.viewer.confirm_delete = false;
                self.viewer.delete_bin = None;
            }
        }
        if let Some(mut name) = self.viewer.rename.take() {
            let mut done = None;
            egui::Modal::new(Id::unique("viewer-rename")).show(ctx, |ui| {
                ui.label(egui::RichText::new(self.i18n.t("viewer-rename")).color(p.text));
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(360.0));
                phosframe_ui::widgets::name(&r, &self.i18n.t("viewer-rename"));
                r.request_focus();
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("viewer-rename-ok")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        done = Some(true);
                    }
                    if ui.button(self.i18n.t("capture-cancel")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        done = Some(false);
                    }
                });
            });
            match done {
                Some(true) => self.viewer_rename(ctx, &name),
                Some(false) => {}
                None => self.viewer.rename = Some(name),
            }
        }
    }

    /// PHOSFRAME_AUTOCAPTURE=viewer-demo (test instance only): pages, turns and saves, renames,
    /// deletes to the Recycle Bin, runs the slideshow and full screen, logging each result.
    fn viewer_demo_step(&mut self, ctx: &egui::Context) {
        let Some((stage, t0)) = self.script.viewer_demo else {
            return;
        };
        let shown = |v: &Viewer| {
            v.shown
                .as_ref()
                .filter(|(p, _, _)| Some(p) == v.current())
                .map(|(_, pic, _)| (pic.first().width(), pic.first().height()))
        };
        let next = |s: u8| Some((s, Instant::now()));
        ctx.request_repaint_after(Duration::from_millis(50));
        let waited = t0.elapsed();
        match stage {
            0 if shown(&self.viewer).is_some() => {
                self.viewer_step(1);
                self.script.viewer_demo = next(1);
            }
            1 if shown(&self.viewer).is_some() => {
                let size = shown(&self.viewer).unwrap_or_default();
                test_log(&format!(
                    "demo paged to {} size {}x{}",
                    self.viewer.idx, size.0, size.1
                ));
                self.viewer.rot = 1;
                self.script.viewer_demo = next(2);
            }
            2 if waited > Duration::from_millis(300) => {
                self.viewer_save_transform(ctx);
                self.script.viewer_demo = next(3);
            }
            3 if shown(&self.viewer).is_some() => {
                let size = shown(&self.viewer).unwrap_or_default();
                test_log(&format!("demo after save {}x{}", size.0, size.1));
                self.viewer_rename(ctx, "renamed");
                test_log(&format!(
                    "demo renamed {}",
                    self.viewer.current().is_some_and(
                        |p| p.exists() && p.file_stem().is_some_and(|s| s == "renamed")
                    )
                ));
                // only the case changes: allowed, and the name on disk follows
                self.viewer_rename(ctx, "Renamed");
                let on_disk = self
                    .viewer
                    .current()
                    .and_then(|p| p.parent().map(|d| (d.to_path_buf(), p.clone())))
                    .and_then(|(d, p)| {
                        std::fs::read_dir(d)
                            .ok()?
                            .flatten()
                            .map(|e| e.file_name())
                            .find(|n| {
                                p.file_name().is_some_and(|f| {
                                    n.to_string_lossy()
                                        .eq_ignore_ascii_case(&f.to_string_lossy())
                                })
                            })
                    })
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                test_log(&format!("demo case rename {on_disk}"));
                self.script.viewer_demo = next(4);
            }
            4 => {
                let p = self.viewer.current().cloned();
                let before = self.viewer.list.len();
                self.viewer_delete(ctx, false);
                test_log(&format!(
                    "demo deleted {} list {}->{}",
                    p.is_some_and(|p| !p.exists()),
                    before,
                    self.viewer.list.len()
                ));
                // the slideshow starts in the next frame: its clock is the frame's input time,
                // and a slow Recycle Bin call in this frame would shorten the first interval (two
                // steps within the check below, back on the same picture)
                self.script.viewer_demo = next(5);
            }
            5 => {
                self.features.viewer_slideshow_secs = 1.0;
                let start = self.viewer.idx;
                self.viewer_slideshow(ctx);
                self.script.viewer_demo = next(6);
                self.script.viewer_demo_start_idx = start;
            }
            6 if waited > Duration::from_millis(1600) => {
                test_log(&format!(
                    "demo slideshow moved {}",
                    self.viewer.idx != self.script.viewer_demo_start_idx
                ));
                self.viewer.slideshow = None;
                self.viewer_fullscreen(ctx, true);
                self.script.viewer_demo = next(7);
            }
            7 if waited > Duration::from_millis(800) => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                test_log(&format!("demo fullscreen {full}"));
                self.viewer_fullscreen(ctx, false);
                self.script.viewer_demo = None;
                self.script.auto_exit_at = Some(Instant::now() + Duration::from_millis(500));
            }
            _ if waited > Duration::from_secs(15) => {
                test_log(&format!("demo timeout at stage {stage}"));
                self.script.viewer_demo = None;
                self.script.auto_exit_at = Some(Instant::now());
            }
            _ => {}
        }
    }

    /// Full screen: only the picture (black), keys and a hint that fades out.
    pub(super) fn viewer_fullscreen_ui(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::BLACK))
            .show(ui, |ui| self.page_viewer(ui));
    }
}

/// The keys in the "?" table, and what they do.
const VIEWER_KEYS: &[(&str, &str)] = &[
    ("←  →  PgUp  PgDn  Space  Home  End", "viewer-help-nav"),
    ("+  −  0  F  1", "viewer-help-zoom"),
    ("R  L  H  V", "viewer-help-turn"),
    ("F11  Enter  Esc  S", "viewer-help-show"),
    ("I  T", "viewer-help-panels"),
    ("E  Ctrl+C  Del  F2  Ctrl+O", "viewer-help-file"),
    ("?  F1", "viewer-help"),
];

/// Toolbar groups in the order they stand. A narrow window hides the low-priority ones first;
/// their commands are then in the "⋯" menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ToolGroup {
    Open,
    Nav,
    Zoom,
    FitSize,
    Turn,
    Show,
    Edit,
    CopyDelete,
    Panels,
}

impl ToolGroup {
    const LEFT: [ToolGroup; 6] = [
        ToolGroup::Open,
        ToolGroup::Nav,
        ToolGroup::Zoom,
        ToolGroup::FitSize,
        ToolGroup::Turn,
        ToolGroup::Show,
    ];
    const RIGHT: [ToolGroup; 3] = [ToolGroup::Edit, ToolGroup::CopyDelete, ToolGroup::Panels];

    /// Higher stays longer.
    fn priority(self) -> u8 {
        match self {
            ToolGroup::Nav => 9,
            ToolGroup::Zoom => 8,
            ToolGroup::Edit => 7,
            ToolGroup::Open => 6,
            ToolGroup::Panels => 5,
            ToolGroup::FitSize => 4,
            ToolGroup::Turn => 3,
            ToolGroup::CopyDelete => 2,
            ToolGroup::Show => 1,
        }
    }
}

/// The groups that fit into `avail` points, each given with its width; the lowest priority
/// gives way first, paging always stays.
fn fit_groups(avail: f32, groups: &[(ToolGroup, f32)]) -> Vec<ToolGroup> {
    // highest priority first; a group that does not fit is skipped, a smaller one may still fit
    let mut order = groups.to_vec();
    order.sort_by_key(|g| std::cmp::Reverse(g.0.priority()));
    let mut used = 0.0;
    let mut keep = vec![];
    for (g, w) in order {
        if g == ToolGroup::Nav || used + w <= avail {
            keep.push(g);
            used += w;
        }
    }
    groups
        .iter()
        .map(|g| g.0)
        .filter(|g| keep.contains(g))
        .collect()
}

/// A thin vertical line between toolbar groups.
fn tool_sep(ui: &mut Ui, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 32.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(r.center().x, r.top() + 7.0),
            pos2(r.center().x, r.bottom() - 7.0),
        ],
        Stroke::new(1.0, p.border),
    );
}

const ZOOM_W: f32 = 72.0;
/// Room of a panel switch besides its label: icon, gaps, border.
const PANEL_CHIP_PAD: f32 = 42.0;

/// The zoom percentage; a click opens the presets.
fn zoom_menu(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    zoom: f32,
    enabled: bool,
    t: &dyn Fn(&str) -> String,
) -> Option<&'static str> {
    let sense = if enabled {
        widgets::click_sense(ui)
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ZOOM_W, 32.0), sense);
    let label = if enabled {
        format!("{:.0} %", zoom * 100.0)
    } else {
        "– %".to_owned()
    };
    let tip = t("viewer-zoom-menu");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &tip));
    widgets::focus_ring(ui, &resp, p);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let painter = ui.painter();
    painter.rect(
        rect.shrink(1.0),
        CornerRadius::same(radius::M),
        lerp_color(Color32::TRANSPARENT, p.raised, h),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let col = if enabled { p.text } else { p.text3 };
    painter.text(
        pos2(rect.left() + 9.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font::num(),
        col,
    );
    let c = pos2(rect.right() - 11.0, rect.center().y + 1.0);
    painter.add(egui::Shape::convex_polygon(
        vec![
            c + vec2(-3.5, -2.0),
            c + vec2(3.5, -2.0),
            c + vec2(0.0, 2.5),
        ],
        col,
        Stroke::NONE,
    ));
    let resp = resp.on_hover_text(tip);
    egui::Popup::menu(&resp)
        .show(|ui| {
            let mut pick = None;
            for (label, a) in [
                (t("viewer-fit-short"), "fit"),
                ("50 %".to_owned(), "z50"),
                ("100 %".to_owned(), "100"),
                ("200 %".to_owned(), "z200"),
                ("400 %".to_owned(), "z400"),
            ] {
                if ui.button(label).clicked() {
                    pick = Some(a);
                    ui.close();
                }
            }
            pick
        })
        .and_then(|r| r.inner)
}

/// A panel switch with its label (icon only when `text` is empty; `name` is for screen
/// readers; `state` None when disabled): bordered, and lit while the panel is open (unlike the
/// borderless command buttons).
fn panel_chip(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    icon: Icon,
    text: &str,
    name: &str,
    state: Option<bool>,
) -> egui::Response {
    // None: disabled (and never shown as on)
    let enabled = state.is_some();
    let on = state == Some(true);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(13.0), p.text);
    let size = if text.is_empty() {
        vec2(32.0, 32.0)
    } else {
        vec2(galley.size().x + PANEL_CHIP_PAD, 32.0)
    };
    let sense = if enabled {
        widgets::click_sense(ui)
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    widgets::focus_ring(ui, &resp, p);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let a = anim.t(ui.ctx(), resp.id.with("a"), on, 0.18);
    let painter = ui.painter();
    painter.rect(
        rect.shrink(1.0),
        CornerRadius::same(radius::M),
        lerp_color(
            lerp_color(Color32::TRANSPARENT, p.raised, h),
            p.accent.gamma_multiply(0.16),
            a,
        ),
        Stroke::new(
            1.0,
            lerp_color(p.border_strong, p.accent.gamma_multiply(0.8), a),
        ),
        StrokeKind::Inside,
    );
    let col = if !enabled {
        p.text3
    } else {
        lerp_color(lerp_color(p.text2, p.text, h), p.accent, a)
    };
    let icon_x = if text.is_empty() {
        rect.center().x
    } else {
        rect.left() + 18.0
    };
    widgets::paint_icon(
        painter,
        Rect::from_center_size(pos2(icon_x, rect.center().y), vec2(15.0, 15.0)),
        icon,
        col,
    );
    painter.galley_with_override_text_color(
        pos2(rect.left() + 32.0, rect.center().y - galley.size().y * 0.5),
        galley,
        col,
    );
    resp
}

/// `s` shortened in the middle to at most `max` characters ("C:\Users\…\Pictures").
fn elide_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max || max < 5 {
        return s.to_owned();
    }
    let keep = max - 1;
    let head = keep / 2;
    let tail = keep - head;
    s.chars()
        .take(head)
        .chain(std::iter::once('…'))
        .chain(s.chars().skip(n - tail))
        .collect()
}

#[cfg(test)]
mod toolbar_tests {
    use super::*;

    fn widths() -> Vec<(ToolGroup, f32)> {
        ToolGroup::LEFT
            .into_iter()
            .chain(ToolGroup::RIGHT)
            .map(|g| (g, 100.0))
            .collect()
    }

    #[test]
    fn a_wide_toolbar_shows_every_group() {
        assert_eq!(fit_groups(2000.0, &widths()).len(), 9);
    }

    #[test]
    fn a_narrow_toolbar_drops_the_lowest_priority_first() {
        // room for six of nine
        let shown = fit_groups(600.0, &widths());
        assert_eq!(shown.len(), 6);
        for gone in [ToolGroup::Show, ToolGroup::CopyDelete, ToolGroup::Turn] {
            assert!(!shown.contains(&gone), "{gone:?}");
        }
        // what stays keeps its order
        assert_eq!(shown[0], ToolGroup::Open);
        assert_eq!(shown[1], ToolGroup::Nav);
    }

    #[test]
    fn a_smaller_group_fills_the_room_a_bigger_one_left() {
        let mut w = widths();
        // the panel switches are wide: they give way, the smaller turn buttons still fit
        w.iter_mut()
            .filter(|g| g.0 == ToolGroup::Panels)
            .for_each(|g| g.1 = 300.0);
        let shown = fit_groups(500.0, &w);
        assert!(!shown.contains(&ToolGroup::Panels));
        assert!(shown.contains(&ToolGroup::FitSize));
    }

    #[test]
    fn paging_always_stays() {
        assert_eq!(fit_groups(10.0, &widths()), vec![ToolGroup::Nav]);
    }

    #[test]
    fn long_paths_are_shortened_in_the_middle() {
        let s = elide_middle(r"C:\Users\someone\Pictures\Screenshots\2026", 20);
        assert_eq!(s.chars().count(), 20);
        assert!(s.starts_with(r"C:\Users\"));
        assert!(s.ends_with("2026"));
        assert!(s.contains('…'));
        assert_eq!(elide_middle("short", 20), "short");
    }

    #[test]
    fn a_picture_that_failed_is_not_asked_for_again_until_the_user_pages() {
        let ctx = egui::Context::default();
        let mut v = Viewer::default();
        let p = PathBuf::from("no-such-folder/gone.png");
        v.failed.insert(p.clone());
        v.request(&ctx, &p);
        assert!(v.pending.is_empty(), "a failed picture was decoded again");
        v.failed.clear();
        v.request(&ctx, &p);
        assert!(v.pending.contains(&p));
    }

    #[test]
    fn an_unsaved_turn_is_reset_without_moving_the_picture() {
        let mut v = Viewer {
            rot: 1,
            flip_h: true,
            zoom: Some(2.0),
            ..Viewer::default()
        };
        v.unturn();
        assert_eq!((v.rot, v.flip_h, v.flip_v), (0, false, false));
        assert_eq!(v.zoom, Some(2.0));
    }
}
