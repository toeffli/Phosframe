//! Object-based, non-destructive annotation editor (prototype subset).
//! Objects live in image-pixel coordinates; the bitmap is never modified.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    Ui, pos2, vec2,
};
use fluent_bundle::FluentValue;
use image::RgbaImage;
use phosframe_i18n::I18n;
use phosframe_ui::theme::{Palette, font, radius, sans};
use phosframe_ui::widgets::{self, Anim, Icon};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    SmartMove,
    Pen,
    Eraser,
    Curve,
    Ruler,
    Arrow,
    Line,
    Rect,
    Ellipse,
    Text,
    Step,
    Highlight,
    Pixelate,
    Blur,
    Redact,
    Callout,
    Magnify,
    Stamp,
    Pipette,
    Crop,
}

impl Tool {
    pub const ALL: [Tool; 21] = [
        Tool::Select,
        Tool::SmartMove,
        Tool::Pen,
        Tool::Eraser,
        Tool::Curve,
        Tool::Ruler,
        Tool::Arrow,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Text,
        Tool::Callout,
        Tool::Step,
        Tool::Stamp,
        Tool::Highlight,
        Tool::Magnify,
        Tool::Pixelate,
        Tool::Blur,
        Tool::Redact,
        Tool::Pipette,
        Tool::Crop,
    ];
    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::SmartMove => Icon::Move,
            Tool::Pen => Icon::Pen,
            Tool::Eraser => Icon::Eraser,
            Tool::Curve => Icon::Curve,
            Tool::Ruler => Icon::Ruler,
            Tool::Arrow => Icon::Arrow,
            Tool::Line => Icon::Line,
            Tool::Rect => Icon::Rect,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Text => Icon::Text,
            Tool::Step => Icon::Step,
            Tool::Highlight => Icon::Highlight,
            Tool::Pixelate => Icon::Pixelate,
            Tool::Blur => Icon::Blur,
            Tool::Redact => Icon::Redact,
            Tool::Crop => Icon::Crop,
            Tool::Callout => Icon::Callout,
            Tool::Magnify => Icon::Search,
            Tool::Stamp => Icon::Stamp,
            Tool::Pipette => Icon::Pipette,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "tool-select",
            Tool::SmartMove => "tool-smartmove",
            Tool::Pen => "tool-pen",
            Tool::Eraser => "tool-eraser",
            Tool::Curve => "tool-curve",
            Tool::Ruler => "tool-ruler",
            Tool::Arrow => "tool-arrow",
            Tool::Line => "tool-line",
            Tool::Rect => "tool-rect",
            Tool::Ellipse => "tool-ellipse",
            Tool::Text => "tool-text",
            Tool::Step => "tool-step",
            Tool::Highlight => "tool-highlight",
            Tool::Pixelate => "tool-pixelate",
            Tool::Blur => "tool-blur",
            Tool::Redact => "tool-redact",
            Tool::Crop => "tool-crop",
            Tool::Callout => "tool-callout",
            Tool::Magnify => "tool-magnify",
            Tool::Stamp => "tool-stamp",
            Tool::Pipette => "tool-pipette",
        }
    }
    pub fn shortcut(self) -> Key {
        match self {
            Tool::Select => Key::V,
            Tool::SmartMove => Key::Q,
            Tool::Pen => Key::D,
            Tool::Eraser => Key::U,
            Tool::Curve => Key::J,
            Tool::Ruler => Key::Y,
            Tool::Arrow => Key::A,
            Tool::Line => Key::L,
            Tool::Rect => Key::R,
            Tool::Ellipse => Key::E,
            Tool::Text => Key::T,
            Tool::Step => Key::S,
            Tool::Highlight => Key::H,
            Tool::Pixelate => Key::P,
            Tool::Blur => Key::B,
            Tool::Redact => Key::X,
            Tool::Crop => Key::C,
            Tool::Callout => Key::K,
            Tool::Magnify => Key::M,
            Tool::Stamp => Key::G,
            Tool::Pipette => Key::I,
        }
    }
}

/// Objects that change pixels (shown through a pre-rendered texture in the editor).
fn is_raster(k: &Kind) -> bool {
    matches!(
        k,
        Kind::Pixelate(_) | Kind::Blur(_) | Kind::Redact(_) | Kind::Magnify(_)
    )
}
pub use phosframe_doc::{Kind, Obj};

pub const SWATCHES: [Color32; 8] = [
    phosframe_ui::theme::hex(0x33FF66),
    phosframe_ui::theme::hex(0xFF4D4D),
    phosframe_ui::theme::hex(0xFFB000),
    phosframe_ui::theme::hex(0x3DD6FF),
    phosframe_ui::theme::hex(0xB98CFF),
    phosframe_ui::theme::hex(0xFFFFFF),
    phosframe_ui::theme::hex(0x101812),
    phosframe_ui::theme::hex(0xFFE14D),
];

/// A new, never repeated revision number (all documents share the sequence).
fn next_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub struct Doc {
    pub title: String,
    /// Changes with every committed edit, undo and redo, and differs between documents: tells the
    /// crash-recovery autosave whether there is something new to write.
    pub revision: u64,
    pub image: Arc<RgbaImage>,
    pub texture: TextureHandle,
    pub objs: Vec<Obj>,
    /// Committed states: (history label key, label arg, objects). `cursor` points at the live one.
    pub states: Vec<(String, Vec<Obj>, Arc<RgbaImage>)>,
    pub cursor: usize,
    pub selected: Option<usize>,
    /// Further selected objects (Shift+click, rubber band, groups); `selected` is the primary one.
    pub extra: Vec<usize>,
    /// Rubber-band selection rectangle (image coordinates) while dragging on empty canvas.
    band: Option<(Pos2, Pos2)>,
    pending_cmd: Option<&'static str>,
    /// Textures of image objects, keyed by bitmap address.
    img_tex: std::collections::HashMap<usize, TextureHandle>,
    /// Colour-correction sliders (brightness, contrast, saturation, gamma).
    pub adj: [f32; 4],
    /// Capture information (date · application · OS) for the "capture info" object.
    pub meta: Option<String>,
    /// Last OCR result for this bitmap.
    pub ocr: Option<phosframe_vision::OcrText>,
    bg_tolerance: u8,
    /// OCR language choice ("auto", "hu", "de", "en"), set by the app from the settings.
    pub ocr_lang: String,
    /// QR reader switched on in the settings.
    pub qr_enabled: bool,
    /// One-click beautify presets switched on in the settings.
    pub beautify_enabled: bool,
    /// Ruler tool switched on in the settings.
    pub ruler_enabled: bool,
    /// Pen, eraser, curved arrow and letter / Roman step numbers switched on in the settings.
    pub drawing_enabled: bool,
    /// Codes found by the last QR scan.
    qr: Option<Vec<String>>,
    /// Detected objects of the current bitmap (keyed by its address) for smart move.
    layout: Option<(usize, Vec<phosframe_vision::layout::R>)>,
    pub tool: Tool,
    pub color: Color32,
    pub width: f32,
    zoom: Option<f32>,
    drag_start: Option<Pos2>,
    drag_now: Option<Pos2>,
    moving: bool,
    pub toast: Option<(String, f64)>,
    /// Base image with pixel effects (pixelate, blur, redaction) applied; rebuilt when objects change.
    raster: Option<TextureHandle>,
    raster_for: Option<Vec<Obj>>,
    /// Path of the `.phosframe` file this document was loaded from / saved to.
    pub path: Option<std::path::PathBuf>,
    /// The base bitmap changed (crop/resize/rotate, undo of those): texture must be re-uploaded.
    image_dirty: bool,
    /// Symbol used by the stamp tool.
    pub stamp: String,
    /// Step tool numbering: 0 = 1, 2, 3 · 1 = A, B, C · 2 = I, II, III.
    pub step_style: u8,
    /// Points of the freehand stroke being drawn.
    pen: Vec<Pos2>,
    erased: bool,
    /// Whole-image effects (border, shadow, torn edge, padding) applied on export.
    pub effects: phosframe_doc::Effects,
    /// Resize fields in the canvas panel.
    crop_size: [u32; 2],
}

/// A slider and its value box fit in what is left of the row (the side panel can be narrow).
fn fit_sliders(ui: &mut Ui) {
    let w = (ui.available_width() - 64.0).clamp(48.0, 180.0);
    ui.spacing_mut().slider_width = w;
}

impl Doc {
    pub fn new(
        ctx: &egui::Context,
        title: String,
        image: Arc<RgbaImage>,
        initial_label: String,
    ) -> Self {
        let texture = load_texture(ctx, &title, &image, egui::TextureOptions::LINEAR);
        let image2 = image.clone();
        Self {
            crop_size: [image2.width(), image2.height()],
            revision: next_revision(),
            title,
            image,
            texture,
            objs: vec![],
            states: vec![(initial_label, vec![], image2)],
            cursor: 0,
            selected: None,
            extra: vec![],
            band: None,
            pending_cmd: None,
            img_tex: Default::default(),
            adj: [0.0, 0.0, 1.0, 1.0],
            meta: None,
            ocr: None,
            bg_tolerance: 18,
            ocr_lang: "auto".into(),
            qr_enabled: true,
            beautify_enabled: true,
            ruler_enabled: true,
            drawing_enabled: true,
            qr: None,
            layout: None,
            tool: Tool::Arrow,
            color: SWATCHES[1],
            width: 3.0,
            zoom: None,
            drag_start: None,
            drag_now: None,
            moving: false,
            toast: None,
            raster: None,
            raster_for: None,
            path: None,
            image_dirty: false,
            stamp: "✔".into(),
            step_style: 0,
            pen: vec![],
            erased: false,
            effects: phosframe_doc::Effects::default(),
        }
    }

    /// The final picture: base bitmap with every object burnt in (export, clipboard).
    pub fn rendered(&self) -> RgbaImage {
        phosframe_doc::render::render_final(&self.image, &self.objs, &self.effects)
    }

    pub fn to_project(&self) -> phosframe_doc::project::Project {
        phosframe_doc::project::Project {
            title: self.title.clone(),
            base: (*self.image).clone(),
            objects: self.objs.clone(),
            effects: self.effects.clone(),
        }
    }

    pub fn from_project(
        ctx: &egui::Context,
        p: phosframe_doc::project::Project,
        path: std::path::PathBuf,
        initial_label: String,
    ) -> Self {
        let mut d = Self::new(ctx, p.title, Arc::new(p.base), initial_label);
        d.objs = p.objects;
        d.effects = p.effects;
        d.states[0].1 = d.objs.clone();
        d.states[0].2 = d.image.clone();
        d.path = Some(path);
        d
    }

    /// Smallest detected object under an image point (detection is cached per bitmap).
    fn object_under(&mut self, ip: Pos2) -> Option<Rect> {
        if ip.x < 0.0 || ip.y < 0.0 {
            return None;
        }
        let key = Arc::as_ptr(&self.image) as usize;
        if self.layout.as_ref().map(|(k, _)| *k) != Some(key) {
            self.layout = Some((key, phosframe_vision::layout::detect_objects(&self.image)));
        }
        let objs = &self.layout.as_ref()?.1;
        phosframe_vision::layout::object_at(objs, ip.x as u32, ip.y as u32).map(|r| {
            Rect::from_min_size(pos2(r.x as f32, r.y as f32), vec2(r.w as f32, r.h as f32))
        })
    }

    /// Smart move: the area becomes a movable picture object, the hole is filled from its surroundings.
    pub fn smart_lift(&mut self, r: Rect, i18n: &I18n) {
        let (w, h) = (self.image.width() as f32, self.image.height() as f32);
        let r = r.intersect(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        let (x0, y0) = (
            r.min.x.floor().max(0.0) as u32,
            r.min.y.floor().max(0.0) as u32,
        );
        let (x1, y1) = (r.max.x.ceil().min(w) as u32, r.max.y.ceil().min(h) as u32);
        if x1 <= x0 + 1 || y1 <= y0 + 1 {
            return;
        }
        let ir = phosframe_vision::layout::R {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        };
        let (patch, rest) = phosframe_vision::layout::lift(&self.image, ir);
        let mut objs = self.objs.clone();
        objs.push(Obj {
            kind: Kind::Image(
                Rect::from_min_size(pos2(x0 as f32, y0 as f32), vec2(ir.w as f32, ir.h as f32)),
                phosframe_doc::Bitmap(Arc::new(patch)),
            ),
            color: self.color,
            width: 1.0,
            group: None,
        });
        self.apply_canvas(rest, objs, format!("✥ {}", i18n.t("tool-smartmove-short")));
        self.select(Some(self.objs.len() - 1));
        self.tool = Tool::Select;
    }

    /// Simplify (SUI): the screenshot redrawn as plain boxes and text bars, as one group of objects on top.
    pub fn simplify(&mut self, i18n: &I18n) {
        use phosframe_vision::layout::Shape;
        let s = phosframe_vision::layout::simplify(&self.image);
        let c = |p: image::Rgba<u8>| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], 255);
        let g = Some(self.objs.iter().filter_map(|o| o.group).max().unwrap_or(0) + 1);
        let full = Rect::from_min_size(
            Pos2::ZERO,
            vec2(self.image.width() as f32, self.image.height() as f32),
        );
        let mut add = |kind: Kind, color: Color32, width: f32| {
            self.objs.push(Obj {
                kind,
                color,
                width,
                group: g,
            })
        };
        add(Kind::Fill(full), c(s.background), 1.0);
        for sh in &s.shapes {
            match *sh {
                Shape::Box { r, fill, border } => {
                    let rr = Rect::from_min_size(
                        pos2(r.x as f32, r.y as f32),
                        vec2(r.w as f32, r.h as f32),
                    );
                    add(Kind::Fill(rr), c(fill), 1.0);
                    if let Some(b) = border {
                        add(Kind::Rect(rr.shrink(0.5)), c(b), 1.0);
                    }
                }
                Shape::Bar { r, color } => {
                    let rr = Rect::from_min_size(
                        pos2(r.x as f32, r.y as f32),
                        vec2(r.w as f32, r.h as f32),
                    );
                    add(Kind::Fill(rr), c(color), 1.0);
                }
            }
        }
        let first = self.objs.len() - 1;
        self.select(Some(first));
        self.commit(format!("▦ {}", i18n.t("simplify-title")));
    }

    /// Trims a uniform border around the picture.
    pub fn auto_crop(&mut self, i18n: &I18n, now: f64) {
        match phosframe_vision::layout::autocrop(&self.image, self.bg_tolerance) {
            Some(r) => {
                let rect =
                    Rect::from_min_size(pos2(r.x as f32, r.y as f32), vec2(r.w as f32, r.h as f32));
                if let Some((img, objs)) = phosframe_doc::ops::crop(&self.image, &self.objs, rect) {
                    self.apply_canvas(img, objs, format!("✂ {}", i18n.t("autocrop-title")));
                }
            }
            None => self.toast = Some((i18n.t("autocrop-none"), now)),
        }
    }

    /// Joins another picture at its overlapping strip (above/below or left/right).
    pub fn stitch_with(&mut self, other: &RgbaImage, i18n: &I18n, now: f64) {
        match phosframe_vision::layout::stitch(&self.image, other) {
            Some((img, (ox, oy))) => {
                let mut objs = self.objs.clone();
                for o in &mut objs {
                    o.translate(vec2(ox as f32, oy as f32));
                }
                self.apply_canvas(img, objs, format!("⧉ {}", i18n.t("stitch-title")));
            }
            None => self.toast = Some((i18n.t("stitch-none"), now)),
        }
    }

    /// Places a picture as an object, centred and scaled to at most 60 % of the canvas.
    pub fn insert_image(&mut self, img: RgbaImage, i18n: &I18n) {
        let (cw, ch) = (self.image.width() as f32, self.image.height() as f32);
        let (w, h) = (img.width() as f32, img.height() as f32);
        let s = (cw * 0.6 / w).min(ch * 0.6 / h).min(1.0);
        let r = Rect::from_center_size(pos2(cw / 2.0, ch / 2.0), vec2(w * s, h * s));
        self.objs.push(Obj {
            kind: Kind::Image(r, phosframe_doc::Bitmap(Arc::new(img))),
            color: self.color,
            width: 1.0,
            group: None,
        });
        self.select(Some(self.objs.len() - 1));
        self.tool = Tool::Select;
        self.commit(format!("+ {}", i18n.t("obj-image")));
    }

    /// Pastes an image from the clipboard; returns false when the clipboard holds none.
    pub fn paste_image(&mut self, i18n: &I18n) -> bool {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            return false;
        };
        let Ok(data) = cb.get_image() else {
            return false;
        };
        match RgbaImage::from_raw(
            data.width as u32,
            data.height as u32,
            data.bytes.into_owned(),
        ) {
            Some(img) => {
                self.insert_image(img, i18n);
                true
            }
            None => false,
        }
    }

    /// Replaces bitmap and objects in one undoable step.
    pub fn apply_canvas(&mut self, img: RgbaImage, objs: Vec<Obj>, label: String) {
        self.ocr = None;
        self.image = Arc::new(img);
        self.objs = objs;
        self.selected = None;
        self.image_dirty = true;
        self.zoom = None;
        self.crop_size = [self.image.width(), self.image.height()];
        self.commit(label);
    }

    fn refresh_raster(&mut self, ctx: &egui::Context) {
        if self.image_dirty {
            self.texture =
                load_texture(ctx, &self.title, &self.image, egui::TextureOptions::LINEAR);
            self.raster_for = None;
            self.image_dirty = false;
            self.crop_size = [self.image.width(), self.image.height()];
        }
        let raster_objs: Vec<Obj> = self
            .objs
            .iter()
            .filter(|o| is_raster(&o.kind))
            .cloned()
            .collect();
        if self.raster_for.as_ref() == Some(&raster_objs) {
            return;
        }
        self.raster = if raster_objs.is_empty() {
            None
        } else {
            let img = phosframe_doc::render::render(&self.image, &raster_objs);
            Some(load_texture(
                ctx,
                &format!("{}-raster", self.title),
                &img,
                egui::TextureOptions::LINEAR,
            ))
        };
        self.raster_for = Some(raster_objs);
    }

    /// Fixed sample annotations for scripted screenshots.
    pub fn demo_annotations(&mut self, i18n: &I18n) {
        let red = SWATCHES[1];
        let samples = [
            Obj {
                kind: Kind::Rect(Rect::from_min_max(pos2(296.0, 588.0), pos2(534.0, 662.0))),
                color: SWATCHES[0],
                width: 4.0,
                group: None,
            },
            Obj {
                kind: Kind::Arrow(pos2(640.0, 520.0), pos2(540.0, 600.0)),
                color: red,
                width: 5.0,
                group: None,
            },
            Obj {
                kind: Kind::Step(pos2(300.0, 110.0)),
                color: red,
                width: 3.0,
                group: None,
            },
            Obj {
                kind: Kind::Step(pos2(790.0, 430.0)),
                color: red,
                width: 3.0,
                group: None,
            },
            Obj {
                kind: Kind::Text(pos2(660.0, 480.0), "Mentés gomb – kattints ide".into()),
                color: SWATCHES[5],
                width: 3.0,
                group: None,
            },
            Obj {
                kind: Kind::Highlight(Rect::from_min_max(pos2(800.0, 486.0), pos2(1104.0, 510.0))),
                color: SWATCHES[7],
                width: 3.0,
                group: None,
            },
            Obj {
                kind: Kind::Pixelate(Rect::from_min_max(pos2(796.0, 516.0), pos2(1156.0, 540.0))),
                color: red,
                width: 3.0,
                group: None,
            },
            Obj {
                kind: Kind::Ellipse(Rect::from_min_max(pos2(14.0, 160.0), pos2(212.0, 214.0))),
                color: SWATCHES[3],
                width: 3.0,
                group: None,
            },
        ];
        for o in samples {
            self.objs.push(o);
            let label = format!("+ {}", self.obj_label(i18n, self.objs.len() - 1));
            self.commit(label);
        }
        self.selected = Some(0);
    }

    pub fn commit(&mut self, label: String) {
        self.states.truncate(self.cursor + 1);
        self.states
            .push((label, self.objs.clone(), self.image.clone()));
        self.cursor = self.states.len() - 1;
        self.revision = next_revision();
    }
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.states.len()
    }
    pub fn goto(&mut self, i: usize) {
        if i < self.states.len() {
            self.cursor = i;
            self.revision = next_revision();
            self.objs = self.states[i].1.clone();
            if !Arc::ptr_eq(&self.image, &self.states[i].2) {
                self.image = self.states[i].2.clone();
                self.image_dirty = true;
                self.zoom = None;
            }
            self.selected = self.selected.filter(|s| *s < self.objs.len());
            self.extra.retain(|s| *s < self.objs.len());
        }
    }
    pub fn undo(&mut self) {
        if self.can_undo() {
            self.goto(self.cursor - 1);
        }
    }
    pub fn redo(&mut self) {
        if self.can_redo() {
            self.goto(self.cursor + 1);
        }
    }
    /// All selected object indices (primary first), valid and unique.
    pub fn selection(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .selected
            .into_iter()
            .chain(self.extra.iter().copied())
            .filter(|i| *i < self.objs.len())
            .collect();
        let mut seen = std::collections::HashSet::new();
        v.retain(|i| seen.insert(*i));
        v
    }

    /// Moves object `from` to the z-order position `to`; every selected index (not only the
    /// primary one) follows its object, so the selection stays on the same objects.
    fn move_obj(&mut self, from: usize, to: usize) {
        if from >= self.objs.len() || to >= self.objs.len() || from == to {
            return;
        }
        let o = self.objs.remove(from);
        self.objs.insert(to, o);
        let map = |j: usize| {
            if j == from {
                to
            } else if from < to && j > from && j <= to {
                j - 1
            } else if from > to && j >= to && j < from {
                j + 1
            } else {
                j
            }
        };
        self.selected = self.selected.map(map);
        for j in &mut self.extra {
            *j = map(*j);
        }
    }

    /// Selects one object and the rest of its group.
    pub fn select(&mut self, i: Option<usize>) {
        self.selected = i;
        self.extra = match i.and_then(|i| self.objs.get(i)).and_then(|o| o.group) {
            Some(g) => (0..self.objs.len())
                .filter(|j| Some(*j) != i && self.objs[*j].group == Some(g))
                .collect(),
            None => vec![],
        };
    }

    fn toggle_select(&mut self, i: usize) {
        let members: Vec<usize> = match self.objs[i].group {
            Some(g) => (0..self.objs.len())
                .filter(|j| self.objs[*j].group == Some(g))
                .collect(),
            None => vec![i],
        };
        if self.selection().contains(&i) {
            self.extra.retain(|j| !members.contains(j));
            if self.selected.is_some_and(|s| members.contains(&s)) {
                self.selected = self.extra.first().copied();
                if !self.extra.is_empty() {
                    self.extra.remove(0);
                }
            }
        } else if self.selected.is_none() {
            self.select(Some(i));
        } else {
            self.extra.extend(members);
        }
    }

    pub fn group_selection(&mut self, i18n: &I18n) {
        let sel = self.selection();
        if sel.len() < 2 {
            return;
        }
        let g = self.objs.iter().filter_map(|o| o.group).max().unwrap_or(0) + 1;
        for i in &sel {
            self.objs[*i].group = Some(g);
        }
        self.commit(format!("⧉ {}", i18n.t("edit-group")));
    }

    pub fn ungroup_selection(&mut self, i18n: &I18n) {
        let sel = self.selection();
        if sel.iter().all(|i| self.objs[*i].group.is_none()) {
            return;
        }
        for i in &sel {
            self.objs[*i].group = None;
        }
        self.commit(format!("⧉ {}", i18n.t("edit-ungroup")));
    }

    pub fn delete_selected(&mut self, i18n: &I18n) {
        let mut sel = self.selection();
        if sel.is_empty() {
            return;
        }
        let label = if sel.len() == 1 {
            format!("− {}", self.obj_label(i18n, sel[0]))
        } else {
            format!("− {} ×{}", i18n.t("edit-objects"), sel.len())
        };
        sel.sort_unstable_by(|a, b| b.cmp(a));
        for i in sel {
            self.objs.remove(i);
        }
        self.selected = None;
        self.extra.clear();
        self.commit(label);
    }
    /// Eraser: removes the object under the point (a freehand stroke only where it is actually hit).
    /// `commit` adds the history entry (once per drag).
    fn erase_at(&mut self, ip: Pos2, i18n: &I18n, commit: bool) {
        let hit = (0..self.objs.len()).rev().find(|&i| {
            let o = &self.objs[i];
            match &o.kind {
                Kind::Pen(pts) => pts.windows(2).any(|w| {
                    let (a, b) = (w[0], w[1]);
                    let ab = b - a;
                    let t = ((ip - a).dot(ab) / ab.length_sq().max(0.01)).clamp(0.0, 1.0);
                    (a + ab * t - ip).length() <= o.width + 6.0
                }),
                _ => o.bounds().contains(ip),
            }
        });
        if let Some(i) = hit {
            self.objs.remove(i);
            self.selected = None;
            self.extra.clear();
            self.erased = true;
        }
        if commit && self.erased {
            self.erased = false;
            self.commit(format!("⌫ {}", i18n.t("tool-eraser")));
        }
    }

    pub fn step_number(&self, idx: usize) -> usize {
        phosframe_doc::step_number(&self.objs, idx)
    }
    pub fn obj_label(&self, i18n: &I18n, idx: usize) -> String {
        let o = &self.objs[idx];
        if matches!(o.kind, Kind::Step(_)) {
            i18n.ta(
                "obj-step",
                &[("n", FluentValue::from(self.step_number(idx)))],
            )
        } else {
            i18n.t(o.label_key())
        }
    }

    /// False for tools switched off in the settings.
    pub fn tool_enabled(&self, t: Tool) -> bool {
        match t {
            Tool::Ruler => self.ruler_enabled,
            Tool::Pen | Tool::Eraser | Tool::Curve => self.drawing_enabled,
            _ => true,
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context, i18n: &I18n) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::COMMAND, Key::Z) {
                self.undo();
            }
            if i.consume_key(egui::Modifiers::COMMAND, Key::Y) {
                self.redo();
            }
            if i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::G) {
                self.pending_cmd = Some("ungroup");
            } else if i.consume_key(egui::Modifiers::COMMAND, Key::G) {
                self.pending_cmd = Some("group");
            }
            if i.consume_key(egui::Modifiers::COMMAND, Key::A) {
                self.pending_cmd = Some("all");
            }
            // egui turns Ctrl+V into a text paste event; an image on the clipboard is handled by us
            if i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
                || i.consume_key(egui::Modifiers::COMMAND, Key::V)
            {
                self.pending_cmd = Some("paste");
            }
        });
        match self.pending_cmd.take() {
            Some("group") => self.group_selection(i18n),
            Some("paste") => {
                self.paste_image(i18n);
            }
            Some("ungroup") => self.ungroup_selection(i18n),
            Some("all") if !self.objs.is_empty() => {
                self.selected = Some(0);
                self.extra = (1..self.objs.len()).collect();
            }
            _ => {}
        }
        let del = ctx.input(|i| i.key_pressed(Key::Delete));
        if del {
            self.delete_selected(i18n);
        }
        for t in Tool::ALL {
            if !self.tool_enabled(t) {
                continue;
            }
            if ctx.input(|i| i.key_pressed(t.shortcut()) && i.modifiers.is_none()) {
                self.tool = t;
            }
        }
    }

    pub fn zoom_fit(&mut self) {
        self.zoom = None;
    }

    // ------------------------------------------------------------ canvas

    pub fn canvas_ui(&mut self, ui: &mut Ui, p: &Palette, i18n: &I18n) {
        let avail = ui.available_rect_before_wrap();
        let (resp, painter) = ui.allocate_painter(avail.size(), Sense::click_and_drag());
        let area = resp.rect;
        // the picture is edited as it is: no CRT scanlines over the canvas
        widgets::crt_hole(ui.ctx(), area.intersect(ui.clip_rect()));
        // checker-free dark matte with a faint dot grid
        painter.rect_filled(area, CornerRadius::ZERO, p.canvas_bg);
        let grid = 24.0;
        let dot = p.border.gamma_multiply(0.7);
        let mut y = area.top() + 12.0;
        while y < area.bottom() {
            let mut x = area.left() + 12.0;
            while x < area.right() {
                painter.rect_filled(
                    Rect::from_center_size(pos2(x, y), vec2(1.5, 1.5)),
                    CornerRadius::ZERO,
                    dot,
                );
                x += grid;
            }
            y += grid;
        }

        let img = vec2(self.image.width() as f32, self.image.height() as f32);
        let fit = ((area.width() - 64.0) / img.x)
            .min((area.height() - 64.0) / img.y)
            .clamp(0.05, 1.0);
        // wheel zoom (Ctrl + wheel)
        if resp.hovered() {
            let zd = ui.input(|i| i.zoom_delta());
            if zd != 1.0 {
                let z = self.zoom.unwrap_or(fit);
                self.zoom = Some((z * zd).clamp(0.05, 8.0));
            }
        }
        let scale = self.zoom.unwrap_or(fit);
        let size = img * scale;
        let img_rect = Rect::from_center_size(area.center(), size);
        let to_screen = |q: Pos2| img_rect.min + q.to_vec2() * scale;
        let to_img = |s: Pos2| ((s - img_rect.min) / scale).to_pos2();

        let painter = painter.with_clip_rect(area);
        // drop shadow + image
        painter.add(
            egui::Shadow {
                offset: [0, 10],
                blur: 30,
                spread: 0,
                color: Color32::from_black_alpha(160),
            }
            .as_shape(img_rect, CornerRadius::same(2)),
        );
        if !(resp.dragged() && self.moving) {
            self.refresh_raster(ui.ctx());
        }
        let tex = self
            .raster
            .as_ref()
            .map(|t| t.id())
            .unwrap_or(self.texture.id());
        painter.image(
            tex,
            img_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        // ---- interaction
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        if resp.drag_started()
            && let Some(pp) = pointer
        {
            let ip = to_img(pp);
            self.drag_start = Some(ip);
            self.drag_now = Some(ip);
            if self.tool == Tool::Pen {
                self.pen = vec![ip];
            }
            if self.tool == Tool::Select {
                let shift = ui.input(|i| i.modifiers.shift);
                match self.hit(ip) {
                    Some(h) if self.selection().contains(&h) => self.moving = true,
                    Some(h) if shift => {
                        self.toggle_select(h);
                        self.moving = true;
                    }
                    Some(h) => {
                        self.select(Some(h));
                        self.moving = true;
                    }
                    None => {
                        if !shift {
                            self.select(None);
                        }
                        self.band = Some((ip, ip));
                    }
                }
            }
        }
        if resp.dragged()
            && let (Some(pp), Some(prev)) = (pointer, self.drag_now)
        {
            let ip = to_img(pp);
            if self.moving {
                for i in self.selection() {
                    self.objs[i].translate(ip - prev);
                }
            }
            if let Some((a, _)) = self.band {
                self.band = Some((a, ip));
            }
            if self.tool == Tool::Pen && self.pen.last().is_none_or(|l| (*l - ip).length() >= 1.5) {
                self.pen.push(ip);
            }
            if self.tool == Tool::Eraser {
                self.erase_at(ip, i18n, false);
            }
            self.drag_now = Some(ip);
        }
        if resp.drag_stopped() {
            if let (Some(a), Some(b)) = (self.drag_start, self.drag_now) {
                if self.moving {
                    let label = format!("↔ {}", self.obj_label(i18n, self.selected.unwrap_or(0)));
                    self.commit(label);
                } else if let Some((ba, bb)) = self.band.take() {
                    let r = Rect::from_two_pos(ba, bb);
                    for i in 0..self.objs.len() {
                        if r.intersects(self.objs[i].bounds()) && !self.selection().contains(&i) {
                            if self.selected.is_none() {
                                self.select(Some(i));
                            } else {
                                self.extra.push(i);
                            }
                        }
                    }
                } else if self.tool == Tool::Pen {
                    let pts = std::mem::take(&mut self.pen);
                    if pts.len() >= 2 {
                        self.objs.push(Obj {
                            kind: Kind::Pen(pts),
                            color: self.color,
                            width: self.width,
                            group: None,
                        });
                        self.selected = None;
                        self.commit(format!("+ {}", i18n.t("obj-pen")));
                    }
                } else if self.tool == Tool::Eraser {
                    self.erase_at(b, i18n, true);
                } else if self.tool == Tool::Ruler {
                    let d = b - a;
                    if d.length() >= 2.0 {
                        // keep the measurement as a dimension line with its length
                        let g =
                            Some(self.objs.iter().filter_map(|o| o.group).max().unwrap_or(0) + 1);
                        let size = 12.0 + self.width * 2.0;
                        let mid = a + d * 0.5;
                        self.objs.push(Obj {
                            kind: Kind::Line(a, b),
                            color: self.color,
                            width: self.width.min(3.0),
                            group: g,
                        });
                        self.objs.push(Obj {
                            kind: Kind::Label(
                                mid + vec2(6.0, -size - 4.0),
                                format!("{:.0} px", d.length()),
                                size,
                            ),
                            color: self.color,
                            width: 1.0,
                            group: g,
                        });
                        self.selected = None;
                        self.commit(format!("📏 {:.0} px", d.length()));
                    }
                } else if self.tool == Tool::SmartMove {
                    let r = Rect::from_two_pos(a, b);
                    if r.width() >= 4.0 && r.height() >= 4.0 {
                        self.smart_lift(r, i18n);
                    }
                } else if self.tool == Tool::Crop {
                    if let Some((img, objs)) =
                        phosframe_doc::ops::crop(&self.image, &self.objs, Rect::from_two_pos(a, b))
                    {
                        self.apply_canvas(img, objs, format!("✂ {}", i18n.t("tool-crop-short")));
                    }
                } else if let Some(kind) = self.shape_from_drag(a, b) {
                    self.objs.push(Obj {
                        kind,
                        color: self.color,
                        width: self.width,
                        group: None,
                    });
                    self.selected = Some(self.objs.len() - 1);
                    let label = format!("+ {}", self.obj_label(i18n, self.objs.len() - 1));
                    self.commit(label);
                }
            }
            self.drag_start = None;
            self.drag_now = None;
            self.moving = false;
        }
        if resp.clicked()
            && let Some(pp) = pointer
        {
            let ip = to_img(pp);
            match self.tool {
                Tool::Select => self.selected = self.hit(ip),
                Tool::SmartMove => {
                    if let Some(r) = self.object_under(ip) {
                        self.smart_lift(r, i18n);
                    } else {
                        self.toast = Some((i18n.t("smart-none"), ui.input(|i| i.time)));
                    }
                }
                Tool::Eraser => self.erase_at(ip, i18n, true),
                Tool::Step => {
                    self.objs.push(Obj {
                        kind: if self.step_style == 0 {
                            Kind::Step(ip)
                        } else {
                            Kind::Counter(ip, self.step_style)
                        },
                        color: self.color,
                        width: self.width,
                        group: None,
                    });
                    self.selected = Some(self.objs.len() - 1);
                    let label = format!("+ {}", self.obj_label(i18n, self.objs.len() - 1));
                    self.commit(label);
                }
                Tool::Pipette => {
                    let (x, y) = (ip.x.floor() as i64, ip.y.floor() as i64);
                    if x >= 0
                        && y >= 0
                        && (x as u32) < self.image.width()
                        && (y as u32) < self.image.height()
                    {
                        let px = *self.image.get_pixel(x as u32, y as u32);
                        let c = Color32::from_rgb(px[0], px[1], px[2]);
                        self.color = c;
                        let sel = self.selection();
                        for i in &sel {
                            self.objs[*i].color = c;
                        }
                        if !sel.is_empty() {
                            self.commit(format!("◐ {}", i18n.t("tool-pipette")));
                        }
                        self.toast = Some((
                            format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]),
                            ui.input(|i| i.time),
                        ));
                    }
                }
                Tool::Stamp => {
                    self.objs.push(Obj {
                        kind: Kind::Stamp(ip, self.stamp.clone()),
                        color: self.color,
                        width: self.width,
                        group: None,
                    });
                    self.selected = Some(self.objs.len() - 1);
                    let label = format!("+ {}", i18n.t("obj-stamp"));
                    self.commit(label);
                }
                Tool::Text => {
                    self.objs.push(Obj {
                        kind: Kind::Text(ip, i18n.t("default-text")),
                        color: self.color,
                        width: self.width,
                        group: None,
                    });
                    self.selected = Some(self.objs.len() - 1);
                    let label = format!("+ {}", i18n.t("obj-text"));
                    self.commit(label);
                }
                _ => {}
            }
        }
        if self.tool != Tool::Select && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        // ---- textures of image objects
        for o in &self.objs {
            if let Kind::Image(_, b) = &o.kind {
                let key = Arc::as_ptr(&b.0) as usize;
                self.img_tex.entry(key).or_insert_with(|| {
                    load_texture(
                        ui.ctx(),
                        &format!("obj-{key}"),
                        &b.0,
                        egui::TextureOptions::LINEAR,
                    )
                });
            }
        }
        // ---- paint objects
        for idx in 0..self.objs.len() {
            self.paint_obj(&painter, idx, scale, &to_screen);
        }
        // smart move: show what would be lifted
        if self.tool == Tool::SmartMove {
            let r = match (self.drag_start, self.drag_now) {
                (Some(a), Some(b)) if resp.dragged() => Some(Rect::from_two_pos(a, b)),
                _ => pointer
                    .filter(|_| resp.hovered())
                    .and_then(|pp| self.object_under(to_img(pp))),
            };
            if let Some(r) = r {
                let sr = Rect::from_min_max(to_screen(r.min), to_screen(r.max));
                painter.rect_filled(sr, CornerRadius::ZERO, p.accent.gamma_multiply(0.12));
                painter.rect_stroke(
                    sr,
                    CornerRadius::ZERO,
                    Stroke::new(1.5, p.accent),
                    StrokeKind::Outside,
                );
            }
        }
        // crop preview: dim what will be cut away
        if self.tool == Tool::Crop
            && let (Some(a), Some(b)) = (self.drag_start, self.drag_now)
        {
            let keep = Rect::from_two_pos(to_screen(a), to_screen(b)).intersect(img_rect);
            let dim = Color32::from_black_alpha(150);
            painter.rect_filled(
                Rect::from_min_max(img_rect.min, pos2(img_rect.max.x, keep.min.y)),
                CornerRadius::ZERO,
                dim,
            );
            painter.rect_filled(
                Rect::from_min_max(pos2(img_rect.min.x, keep.max.y), img_rect.max),
                CornerRadius::ZERO,
                dim,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(img_rect.min.x, keep.min.y),
                    pos2(keep.min.x, keep.max.y),
                ),
                CornerRadius::ZERO,
                dim,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(keep.max.x, keep.min.y),
                    pos2(img_rect.max.x, keep.max.y),
                ),
                CornerRadius::ZERO,
                dim,
            );
            painter.rect_stroke(
                keep,
                CornerRadius::ZERO,
                Stroke::new(1.5, p.accent),
                StrokeKind::Outside,
            );
            let label = format!("{:.0} × {:.0}", keep.width() / scale, keep.height() / scale);
            painter.text(
                keep.left_top() + vec2(4.0, 4.0),
                Align2::LEFT_TOP,
                label,
                font::label(),
                p.accent,
            );
        }
        // live preview
        if !self.moving
            && let (Some(a), Some(b)) = (self.drag_start, self.drag_now)
            && let Some(kind) = self.shape_from_drag(a, b)
        {
            let tmp = Obj {
                kind,
                color: self.color,
                width: self.width,
                group: None,
            };
            self.objs.push(tmp);
            let i = self.objs.len() - 1;
            self.paint_obj(&painter, i, scale, &to_screen);
            self.objs.pop();
        }
        // ruler: live length, Δx, Δy, angle
        if self.tool == Tool::Ruler
            && let (Some(a), Some(b)) = (self.drag_start, self.drag_now)
        {
            let (sa, sb) = (to_screen(a), to_screen(b));
            let st = Stroke::new(1.5, p.accent);
            painter.line_segment([sa, sb], st);
            for e in [sa, sb] {
                painter.circle_stroke(e, 4.0, st);
            }
            let d = b - a;
            let ang = (-d.y).atan2(d.x).to_degrees();
            let txt = format!(
                "{:.0} px   Δx {:.0}  Δy {:.0}   {:.1}°",
                d.length(),
                d.x.abs(),
                d.y.abs(),
                ang
            );
            let g = painter.layout_no_wrap(txt, font::num(), p.on_accent);
            let r = Rect::from_min_size(sb + vec2(12.0, 12.0), g.size() + vec2(10.0, 6.0));
            painter.rect_filled(r, CornerRadius::same(3), p.accent);
            painter.galley(r.min + vec2(5.0, 3.0), g, p.on_accent);
        }
        // freehand stroke being drawn
        if self.tool == Tool::Pen && self.pen.len() >= 2 {
            let pts: Vec<Pos2> = self.pen.iter().map(|p| to_screen(*p)).collect();
            painter.add(egui::Shape::line(
                pts,
                Stroke::new((self.width * scale).max(1.0), self.color),
            ));
        }
        // rubber band
        if let Some((a, b)) = self.band {
            let r = Rect::from_two_pos(to_screen(a), to_screen(b));
            painter.rect(
                r,
                CornerRadius::ZERO,
                p.accent.gamma_multiply(0.08),
                Stroke::new(1.0, p.accent),
                StrokeKind::Inside,
            );
        }
        // selection outline
        for i in self.selection() {
            let b = self.objs[i].bounds();
            let r = Rect::from_two_pos(to_screen(b.min), to_screen(b.max));
            painter.rect_stroke(
                r,
                CornerRadius::same(2),
                Stroke::new(1.0, p.accent),
                StrokeKind::Outside,
            );
            for c in [
                r.left_top(),
                r.right_top(),
                r.left_bottom(),
                r.right_bottom(),
            ] {
                painter.rect_filled(
                    Rect::from_center_size(c, vec2(6.0, 6.0)),
                    CornerRadius::ZERO,
                    p.accent,
                );
            }
        }

        // HUD: zoom + size
        let hud = format!(
            "{} × {} px   {:.0}%",
            self.image.width(),
            self.image.height(),
            scale * 100.0
        );
        let hp = area.right_bottom() - vec2(12.0, 12.0);
        let g = painter.layout_no_wrap(hud, font::label(), p.text2);
        let hr = Rect::from_min_size(hp - g.size() - vec2(10.0, 6.0), g.size() + vec2(10.0, 6.0));
        painter.rect(
            hr,
            CornerRadius::same(radius::S),
            p.panel.gamma_multiply(0.92),
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        painter.galley(hr.min + vec2(5.0, 3.0), g, p.text2);

        if let Some((msg, t0)) = &self.toast {
            let now = ui.input(|i| i.time);
            if now - t0 < 2.5 {
                let g = painter.layout_no_wrap(msg.clone(), sans(13.0), p.text);
                let r = Rect::from_center_size(
                    pos2(area.center().x, area.top() + 28.0),
                    g.size() + vec2(24.0, 12.0),
                );
                widgets::glow_rect(&painter, r, radius::M, p.glow, 0.8);
                painter.rect(
                    r,
                    CornerRadius::same(radius::M),
                    p.panel,
                    Stroke::new(1.0, p.accent),
                    StrokeKind::Inside,
                );
                painter.galley(r.min + vec2(12.0, 6.0), g, p.text);
                ui.ctx().request_repaint();
            } else {
                self.toast = None;
            }
        }
    }

    fn shape_from_drag(&self, a: Pos2, b: Pos2) -> Option<Kind> {
        if (b - a).length() < 3.0 {
            return None;
        }
        let r = Rect::from_two_pos(a, b);
        Some(match self.tool {
            Tool::Arrow => Kind::Arrow(a, b),
            Tool::Line => Kind::Line(a, b),
            Tool::Curve => {
                // bend to the left of the drag direction by a quarter of its length
                let d = b - a;
                Kind::Curve(a, a + d * 0.5 + vec2(d.y, -d.x) * 0.35, b)
            }
            Tool::Rect => Kind::Rect(r),
            Tool::Ellipse => Kind::Ellipse(r),
            Tool::Highlight => Kind::Highlight(r),
            Tool::Pixelate => Kind::Pixelate(r),
            Tool::Blur => Kind::Blur(r),
            Tool::Redact => Kind::Redact(r),
            Tool::Magnify => Kind::Magnify(r),
            Tool::Callout => Kind::Callout(
                r,
                pos2(r.min.x + r.width() * 0.3, r.max.y + 40.0),
                String::new(),
            ),
            _ => return None,
        })
    }

    fn hit(&self, ip: Pos2) -> Option<usize> {
        (0..self.objs.len())
            .rev()
            .find(|&i| self.objs[i].bounds().contains(ip))
    }

    fn paint_obj(
        &self,
        painter: &egui::Painter,
        idx: usize,
        scale: f32,
        to_screen: &dyn Fn(Pos2) -> Pos2,
    ) {
        let o = &self.objs[idx];
        let w = (o.width * scale).max(1.0);
        let st = Stroke::new(w, o.color);
        let sr = |r: &Rect| Rect::from_two_pos(to_screen(r.min), to_screen(r.max));
        match &o.kind {
            Kind::Arrow(a, b) => {
                let (a, b) = (to_screen(*a), to_screen(*b));
                let dir = (b - a).normalized();
                let head = (w * 4.0).max(10.0);
                let base = b - dir * head;
                let n = vec2(-dir.y, dir.x) * head * 0.55;
                painter.line_segment([a, base], st);
                painter.add(egui::Shape::convex_polygon(
                    vec![b, base + n, base - n],
                    o.color,
                    Stroke::NONE,
                ));
            }
            Kind::Rect(r) => {
                painter.rect_stroke(sr(r), CornerRadius::same(2), st, StrokeKind::Middle);
            }
            Kind::Ellipse(r) => {
                let r = sr(r);
                painter.add(egui::Shape::ellipse_stroke(r.center(), r.size() * 0.5, st));
            }
            Kind::Highlight(r) => {
                let c = Color32::from_rgba_unmultiplied(o.color.r(), o.color.g(), o.color.b(), 80);
                painter.rect_filled(sr(r), CornerRadius::ZERO, c);
            }
            Kind::Line(a, b) => {
                painter.line_segment([to_screen(*a), to_screen(*b)], st);
            }
            // pixel effects come from the raster texture; while being drawn/moved show their outline
            Kind::Callout(r, tail, s) => {
                let rr = sr(r);
                let t = to_screen(*tail);
                let c = rr.center();
                let d = t - c;
                let bw = (rr.width().min(rr.height()) * 0.35).clamp(8.0 * scale, 40.0 * scale);
                let (b1, b2) = if d.x.abs() * rr.height() > d.y.abs() * rr.width() {
                    let x = if d.x > 0.0 {
                        rr.max.x - 1.0
                    } else {
                        rr.min.x + 1.0
                    };
                    (pos2(x, c.y - bw / 2.0), pos2(x, c.y + bw / 2.0))
                } else {
                    let y = if d.y > 0.0 {
                        rr.max.y - 1.0
                    } else {
                        rr.min.y + 1.0
                    };
                    (pos2(c.x - bw / 2.0, y), pos2(c.x + bw / 2.0, y))
                };
                painter.add(egui::Shape::convex_polygon(
                    vec![b1, t, b2],
                    o.color,
                    Stroke::NONE,
                ));
                painter.rect_filled(
                    rr,
                    CornerRadius::same((10.0 * scale).min(40.0) as u8),
                    o.color,
                );
                let fg = if luminance(o.color) > 0.55 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                let size = o.text_size() * scale;
                for (i, l) in s.split('\n').enumerate() {
                    painter.text(
                        rr.min + vec2(10.0, 8.0) * scale + vec2(0.0, size * 1.25 * i as f32),
                        Align2::LEFT_TOP,
                        l,
                        sans(size.max(4.0)),
                        fg,
                    );
                }
            }
            Kind::Fill(r) => {
                painter.rect_filled(sr(r), CornerRadius::ZERO, o.color);
            }
            Kind::Label(pt, s, size) => {
                let sz = size * scale;
                for (i, l) in s.split('\n').enumerate() {
                    painter.text(
                        to_screen(*pt) + vec2(0.0, sz * 1.25 * i as f32),
                        Align2::LEFT_TOP,
                        l,
                        sans(sz.max(4.0)),
                        o.color,
                    );
                }
            }
            Kind::Image(r, b) => {
                if let Some(t) = self.img_tex.get(&(Arc::as_ptr(&b.0) as usize)) {
                    painter.image(
                        t.id(),
                        sr(r),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
            Kind::Stamp(c, sym) => {
                let s = o.stamp_size() * scale;
                let r = Rect::from_center_size(to_screen(*c), vec2(s, s));
                let rad = CornerRadius::same((s * 0.22).min(120.0) as u8);
                painter.rect_filled(
                    r.translate(vec2(0.0, 2.0 * scale)),
                    rad,
                    Color32::from_black_alpha(80),
                );
                painter.rect_filled(r, rad, o.color);
                let fg = if luminance(o.color) > 0.55 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                painter.text(r.center(), Align2::CENTER_CENTER, sym, sans(s * 0.62), fg);
            }
            Kind::Pixelate(r) | Kind::Blur(r) | Kind::Redact(r) | Kind::Magnify(r) => {
                let in_raster = self.raster_for.as_ref().is_some_and(|v| v.contains(o));
                if !in_raster {
                    let fill = if matches!(o.kind, Kind::Redact(_)) {
                        Color32::BLACK
                    } else {
                        Color32::from_black_alpha(60)
                    };
                    painter.rect_filled(sr(r), CornerRadius::ZERO, fill);
                }
                painter.rect_stroke(
                    sr(r),
                    CornerRadius::ZERO,
                    Stroke::new(1.0, Color32::from_white_alpha(70)),
                    StrokeKind::Inside,
                );
            }
            Kind::Text(pt, s) => {
                let size = o.text_size() * scale;
                let g = painter.layout_no_wrap(s.clone(), sans(size.max(4.0)), o.color);
                let pad = vec2(8.0, 4.0) * scale;
                let r = Rect::from_min_size(to_screen(*pt), g.size() + pad * 2.0);
                painter.rect(
                    r,
                    CornerRadius::same(4),
                    Color32::from_black_alpha(170),
                    Stroke::new(1.0, o.color.gamma_multiply(0.6)),
                    StrokeKind::Inside,
                );
                painter.galley(r.min + pad, g, o.color);
            }
            Kind::Pen(pts) => {
                let pts: Vec<Pos2> = pts.iter().map(|p| to_screen(*p)).collect();
                painter.add(egui::Shape::line(pts, st));
            }
            Kind::Curve(a, c, b) => {
                let (a, c, b) = (to_screen(*a), to_screen(*c), to_screen(*b));
                let head = (w * 4.0).max(10.0);
                let dir = (b - c).normalized();
                let base = b - dir * head;
                let n = vec2(-dir.y, dir.x) * head * 0.55;
                let pts: Vec<Pos2> = (0..=24)
                    .map(|i| phosframe_doc::bezier(a, c, base, i as f32 / 24.0))
                    .collect();
                painter.add(egui::Shape::line(pts, st));
                painter.add(egui::Shape::convex_polygon(
                    vec![b, base + n, base - n],
                    o.color,
                    Stroke::NONE,
                ));
            }
            Kind::Step(pt) | Kind::Counter(pt, _) => {
                let c = to_screen(*pt);
                let rr = o.step_radius() * scale;
                painter.circle_filled(
                    c + vec2(0.0, 2.0 * scale),
                    rr,
                    Color32::from_black_alpha(90),
                );
                painter.circle_filled(c, rr, o.color);
                painter.circle_stroke(
                    c,
                    rr,
                    Stroke::new((2.0 * scale).max(1.0), Color32::WHITE.gamma_multiply(0.85)),
                );
                let fg = if luminance(o.color) > 0.55 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };
                let label = if matches!(o.kind, Kind::Step(_)) {
                    self.step_number(idx).to_string()
                } else {
                    phosframe_doc::counter_label(&self.objs, idx)
                };
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    label,
                    phosframe_ui::theme::bold(rr * 1.1),
                    fg,
                );
            }
        }
    }

    // ------------------------------------------------------------ side panels

    /// Quick styles: click applies colour + width to the tool and the selection; "+" saves the current one; right-click removes.
    pub fn styles_ui(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        anim: &Anim,
        i18n: &I18n,
        styles: &mut Vec<(Color32, f32)>,
    ) {
        ui.label(
            egui::RichText::new(i18n.t("styles-title"))
                .color(p.text2)
                .small(),
        );
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for (k, (c, w)) in styles.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(4),
                    p.bg2,
                    Stroke::new(1.0, p.border_strong),
                    StrokeKind::Inside,
                );
                ui.painter().line_segment(
                    [
                        r.left_center() + vec2(6.0, 0.0),
                        r.right_center() - vec2(6.0, 0.0),
                    ],
                    Stroke::new(w.min(10.0), *c),
                );
                let name = format!(
                    "{} {}: #{:02X}{:02X}{:02X} · {w:.1} px",
                    i18n.t("styles-title"),
                    k + 1,
                    c.r(),
                    c.g(),
                    c.b()
                );
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                widgets::focus_ring(ui, &resp, p);
                let resp = resp.on_hover_text(&name);
                if resp.clicked() {
                    self.color = *c;
                    self.width = *w;
                    let sel = self.selection();
                    for i in &sel {
                        self.objs[*i].color = *c;
                        self.objs[*i].width = *w;
                    }
                    if !sel.is_empty() {
                        self.commit(format!("◐ {}", i18n.t("styles-title")));
                    }
                }
                if resp.secondary_clicked() {
                    remove = Some(k);
                }
            }
            // drawn icon, as everywhere else (a "+" glyph sat lower than the swatches)
            if widgets::icon_button(
                ui,
                p,
                anim,
                Icon::Plus,
                false,
                true,
                &i18n.t("styles-save"),
                24.0,
            )
            .clicked()
            {
                styles.push((self.color, self.width));
            }
        });
        if let Some(k) = remove {
            styles.remove(k);
        }
    }

    pub fn props_ui(&mut self, ui: &mut Ui, p: &Palette, anim: &Anim, i18n: &I18n) {
        fit_sliders(ui);
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(i18n.t("props-color"))
                .color(p.text2)
                .small(),
        );
        // fixed 4 × 2 grid: no single swatch wrapping onto its own row
        egui::Grid::new("swatches")
            .spacing(vec2(4.0, 4.0))
            .show(ui, |ui| {
                for (ci, c) in SWATCHES.into_iter().enumerate() {
                    if ci > 0 && ci % 4 == 0 {
                        ui.end_row();
                    }
                    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    let hex = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hex));
                    widgets::focus_ring(ui, &resp, p);
                    let cur = self
                        .selected
                        .and_then(|i| self.objs.get(i))
                        .map(|o| o.color)
                        .unwrap_or(self.color);
                    let on = cur == c;
                    let h = anim.t(ui.ctx(), resp.id, resp.hovered() || on, 0.12);
                    ui.painter().rect(
                        r.shrink(3.0 - h * 1.5),
                        CornerRadius::same(4),
                        c,
                        Stroke::new(
                            if on { 2.0 } else { 1.0 },
                            if on { p.accent } else { p.border_strong },
                        ),
                        StrokeKind::Outside,
                    );
                    if resp.clicked() {
                        self.color = c;
                        if let Some(i) = self.selected.filter(|i| *i < self.objs.len()) {
                            self.objs[i].color = c;
                            let label = format!("◐ {}", self.obj_label(i18n, i));
                            self.commit(label);
                        }
                    }
                }
            });
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(i18n.t("props-width"))
                .color(p.text2)
                .small(),
        );
        let mut w = self
            .selected
            .and_then(|i| self.objs.get(i))
            .map(|o| o.width)
            .unwrap_or(self.width);
        let resp = ui.add(
            egui::Slider::new(&mut w, 1.0..=12.0)
                .step_by(0.5)
                .fixed_decimals(1),
        );
        widgets::name(&resp, &i18n.t("props-width"));
        if resp.changed() {
            self.width = w;
            if let Some(i) = self.selected.filter(|i| *i < self.objs.len()) {
                self.objs[i].width = w;
            }
        }
        if (resp.drag_stopped() || (resp.changed() && !resp.dragged()))
            && let Some(i) = self.selected.filter(|i| *i < self.objs.len())
        {
            let label = format!("≡ {}", self.obj_label(i18n, i));
            self.commit(label);
        }
        if self.tool == Tool::Step && self.drawing_enabled {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(i18n.t("props-step-style"))
                    .color(p.text2)
                    .small(),
            );
            ui.horizontal(|ui| {
                for (v, l) in [(0u8, "1 2 3"), (1, "A B C"), (2, "I II III")] {
                    if ui
                        .add(egui::Button::selectable(self.step_style == v, l))
                        .clicked()
                    {
                        self.step_style = v;
                    }
                }
            });
        }
        // curved arrow: how strongly it bends (moves the control point)
        if let Some(i) = self.selected.filter(|i| *i < self.objs.len())
            && let Kind::Curve(a, c, b) = self.objs[i].kind
        {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(i18n.t("props-bend"))
                    .color(p.text2)
                    .small(),
            );
            let mid = a + (b - a) * 0.5;
            let d = b - a;
            let n = vec2(d.y, -d.x) / d.length().max(1.0);
            let mut bend = (c - mid).dot(n) / d.length().max(1.0);
            let r = ui.add(egui::Slider::new(&mut bend, -1.0..=1.0).fixed_decimals(2));
            widgets::name(&r, &i18n.t("props-bend"));
            if r.changed() {
                self.objs[i].kind = Kind::Curve(a, mid + n * bend * d.length(), b);
            }
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                let label = format!("≡ {}", self.obj_label(i18n, i));
                self.commit(label);
            }
        }
        let sel_stamp = self
            .selected
            .filter(|i| *i < self.objs.len())
            .filter(|i| matches!(self.objs[*i].kind, Kind::Stamp(..)));
        if self.tool == Tool::Stamp || sel_stamp.is_some() {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(i18n.t("props-stamp"))
                    .color(p.text2)
                    .small(),
            );
            ui.horizontal_wrapped(|ui| {
                for s in phosframe_doc::STAMPS {
                    if ui
                        .add(egui::Button::selectable(
                            self.stamp == *s,
                            egui::RichText::new(*s).size(18.0),
                        ))
                        .clicked()
                    {
                        self.stamp = (*s).to_owned();
                        if let Some(i) = sel_stamp {
                            self.objs[i].kind = match &self.objs[i].kind {
                                Kind::Stamp(pt, _) => Kind::Stamp(*pt, (*s).to_owned()),
                                k => k.clone(),
                            };
                            self.commit(format!("◐ {}", i18n.t("obj-stamp")));
                        }
                    }
                }
            });
        }
        ui.add_space(10.0);
        let sel = self.selected.filter(|i| *i < self.objs.len());
        match sel {
            Some(i) => {
                ui.label(
                    egui::RichText::new(self.obj_label(i18n, i))
                        .font(font::num())
                        .color(p.accent),
                );
                let mut edited = false;
                if let Kind::Text(_, s) | Kind::Callout(_, _, s) | Kind::Label(_, s, _) =
                    &mut self.objs[i].kind
                {
                    ui.label(
                        egui::RichText::new(i18n.t("props-text"))
                            .color(p.text2)
                            .small(),
                    );
                    let r = ui.add(
                        egui::TextEdit::multiline(s)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    widgets::name(&r, &i18n.t("props-text"));
                    edited = r.lost_focus();
                }
                if edited {
                    let label = format!("✎ {}", i18n.t("obj-text"));
                    self.commit(label);
                }
            }
            None => {
                ui.label(egui::RichText::new(i18n.t("props-none")).color(p.text3));
            }
        }
    }

    /// Canvas operations: rotate, flip, resize (all undoable).
    pub fn canvas_ops_ui(&mut self, ui: &mut Ui, p: &Palette, i18n: &I18n) {
        fit_sliders(ui);
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!(
                "{} × {} px",
                self.image.width(),
                self.image.height()
            ))
            .font(font::num())
            .color(p.accent),
        );
        ui.add_space(6.0);
        let mut op: Option<(RgbaImage, Vec<Obj>, String)> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n.t("canvas-rotate-left")).clicked() {
                let (i, o) = phosframe_doc::ops::rotate90(&self.image, &self.objs, false);
                op = Some((i, o, i18n.t("canvas-rotate-left")));
            }
            if ui.button(i18n.t("canvas-rotate-right")).clicked() {
                let (i, o) = phosframe_doc::ops::rotate90(&self.image, &self.objs, true);
                op = Some((i, o, i18n.t("canvas-rotate-right")));
            }
            if ui.button(i18n.t("canvas-flip-h")).clicked() {
                let (i, o) = phosframe_doc::ops::flip(&self.image, &self.objs, true);
                op = Some((i, o, i18n.t("canvas-flip-h")));
            }
            if ui.button(i18n.t("canvas-flip-v")).clicked() {
                let (i, o) = phosframe_doc::ops::flip(&self.image, &self.objs, false);
                op = Some((i, o, i18n.t("canvas-flip-v")));
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(i18n.t("canvas-resize"))
                .color(p.text2)
                .small(),
        );
        ui.horizontal(|ui| {
            let (w0, h0) = (self.image.width() as f32, self.image.height() as f32);
            let mut w = self.crop_size[0];
            let mut h = self.crop_size[1];
            let rw = ui.add(egui::DragValue::new(&mut w).range(1..=32768).suffix(" px"));
            ui.label("×");
            let rh = ui.add(egui::DragValue::new(&mut h).range(1..=32768).suffix(" px"));
            // keep the aspect ratio
            if rw.changed() {
                h = ((w as f32) * h0 / w0).round().max(1.0) as u32;
            } else if rh.changed() {
                w = ((h as f32) * w0 / h0).round().max(1.0) as u32;
            }
            self.crop_size = [w, h];
            if ui.button(i18n.t("canvas-apply")).clicked()
                && [w, h] != [self.image.width(), self.image.height()]
                && let Some((i, o)) = phosframe_doc::ops::resize(&self.image, &self.objs, w, h)
            {
                op = Some((i, o, format!("{} {w}×{h}", i18n.t("canvas-resize"))));
            }
        });
        if let Some((i, o, label)) = op {
            self.apply_canvas(i, o, label);
        }
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("fx-title"))
                .color(p.text2)
                .small(),
        );
        let beautify = self.beautify_enabled;
        let fx = &mut self.effects;
        if beautify {
            // one-click presets: background, margin, shadow, rounded corners (+ aspect ratio)
            ui.horizontal_wrapped(|ui| {
                for (key, bg, aspect) in [
                    ("fx-beautify", Color32::from_rgb(0x1E, 0x3A, 0x5F), 0u8),
                    ("fx-beautify-light", Color32::from_rgb(0xEC, 0xEF, 0xF3), 0),
                    ("fx-beautify-16x9", Color32::from_rgb(0x12, 0x2A, 0x1A), 1),
                    ("fx-beautify-square", Color32::from_rgb(0x2B, 0x2B, 0x33), 2),
                ] {
                    if ui.button(i18n.t(key)).clicked() {
                        fx.padding = 48;
                        fx.shadow = true;
                        fx.corner_radius = 12.0;
                        fx.background = bg;
                        fx.aspect = aspect;
                        fx.border_width = 0.0;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(i18n.t("fx-corners"));
                ui.add(
                    egui::DragValue::new(&mut fx.corner_radius)
                        .range(0.0..=80.0)
                        .suffix(" px"),
                );
                ui.label(i18n.t("fx-aspect"));
                for (v, l) in [(0u8, "—"), (1, "16:9"), (2, "1:1")] {
                    if ui
                        .add(egui::Button::selectable(fx.aspect == v, l))
                        .clicked()
                    {
                        fx.aspect = v;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label(i18n.t("fx-border"));
            ui.add(
                egui::DragValue::new(&mut fx.border_width)
                    .range(0.0..=40.0)
                    .suffix(" px"),
            );
            for c in [SWATCHES[0], SWATCHES[5], SWATCHES[6], SWATCHES[1]] {
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(3),
                    c,
                    Stroke::new(
                        if fx.border_color == c { 2.0 } else { 1.0 },
                        p.border_strong,
                    ),
                    StrokeKind::Inside,
                );
                if resp.clicked() {
                    fx.border_color = c;
                }
            }
        });
        ui.checkbox(&mut fx.shadow, i18n.t("fx-shadow"));
        ui.horizontal(|ui| {
            ui.label(i18n.t("fx-torn"));
            use phosframe_doc::TornEdge as T;
            let r = egui::ComboBox::from_id_salt("torn")
                .selected_text(i18n.t(torn_key(fx.torn_edge)))
                .show_ui(ui, |ui| {
                    for t in [T::None, T::Bottom, T::Right, T::BottomRight, T::All] {
                        ui.selectable_value(&mut fx.torn_edge, t, i18n.t(torn_key(t)));
                    }
                });
            widgets::name(&r.response, &i18n.t("fx-torn"));
        });
        ui.horizontal(|ui| {
            ui.label(i18n.t("fx-padding"));
            let r = ui.add(
                egui::DragValue::new(&mut fx.padding)
                    .range(0..=400)
                    .suffix(" px"),
            );
            widgets::name(&r, &i18n.t("fx-padding"));
            let mut white = fx.background.a() > 0;
            if ui.checkbox(&mut white, i18n.t("fx-white-bg")).changed() {
                fx.background = if white {
                    Color32::WHITE
                } else {
                    Color32::TRANSPARENT
                };
            }
        });
        ui.label(
            egui::RichText::new(i18n.t("fx-note"))
                .small()
                .color(p.text3),
        );

        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("adj-title"))
                .color(p.text2)
                .small(),
        );
        for (k, key, range) in [
            (0usize, "adj-brightness", -1.0..=1.0),
            (1, "adj-contrast", -1.0..=1.0),
            (2, "adj-saturation", 0.0..=2.0),
            (3, "adj-gamma", 0.2..=3.0),
        ] {
            ui.horizontal(|ui| {
                ui.label(i18n.t(key));
                fit_sliders(ui);
                let r = ui.add(egui::Slider::new(&mut self.adj[k], range).fixed_decimals(2));
                widgets::name(&r, &i18n.t(key));
            });
        }
        ui.horizontal(|ui| {
            let changed = self.adj != [0.0, 0.0, 1.0, 1.0];
            if ui
                .add_enabled(changed, egui::Button::new(i18n.t("canvas-apply")))
                .clicked()
            {
                let [b, c, s, g] = self.adj;
                let img = phosframe_doc::ops::adjust(&self.image, b, c, s, g);
                let objs = self.objs.clone();
                self.apply_canvas(img, objs, i18n.t("adj-title"));
                self.adj = [0.0, 0.0, 1.0, 1.0];
            }
            if ui
                .add_enabled(changed, egui::Button::new(i18n.t("adj-reset")))
                .clicked()
            {
                self.adj = [0.0, 0.0, 1.0, 1.0];
            }
        });

        if let Some(meta) = self.meta.clone() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(i18n.t("info-title"))
                    .color(p.text2)
                    .small(),
            );
            ui.label(egui::RichText::new(&meta).small().color(p.text));
            if ui.button(i18n.t("info-add")).clicked() {
                let pos = pos2(12.0, (self.image.height() as f32 - 52.0).max(0.0));
                self.objs.push(Obj {
                    kind: Kind::Text(pos, meta),
                    color: Color32::WHITE,
                    width: 1.5,
                    group: None,
                });
                self.select(Some(self.objs.len() - 1));
                self.commit(format!("+ {}", i18n.t("info-title")));
            }
        }
        self.ocr_ui(ui, p, i18n);
        self.qr_ui(ui, p, i18n);
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("bg-title"))
                .color(p.text2)
                .small(),
        );
        ui.horizontal(|ui| {
            ui.label(i18n.t("bg-tolerance"));
            fit_sliders(ui);
            let r = ui.add(egui::Slider::new(&mut self.bg_tolerance, 1..=80));
            widgets::name(&r, &i18n.t("bg-tolerance"));
            if ui.button(i18n.t("canvas-apply")).clicked() {
                let img =
                    phosframe_vision::background::remove_background(&self.image, self.bg_tolerance);
                let objs = self.objs.clone();
                self.apply_canvas(img, objs, i18n.t("bg-title"));
            }
        });
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("process-title"))
                .color(p.text2)
                .small(),
        );
        ui.horizontal_wrapped(|ui| {
            let now = ui.input(|i| i.time);
            if ui
                .button(i18n.t("autocrop-title"))
                .on_hover_text(i18n.t("autocrop-hint"))
                .clicked()
            {
                self.auto_crop(i18n, now);
            }
            if ui
                .button(i18n.t("simplify-title"))
                .on_hover_text(i18n.t("simplify-hint"))
                .clicked()
            {
                self.simplify(i18n);
            }
            if ui
                .button(i18n.t("tool-smartmove"))
                .on_hover_text(i18n.t("smart-hint"))
                .clicked()
            {
                self.tool = Tool::SmartMove;
            }
        });
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("combine-title"))
                .color(p.text2)
                .small(),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n.t("combine-file")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Images",
                        &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"],
                    )
                    .pick_file()
                && let Ok(img) = image::open(&path)
            {
                self.insert_image(img.to_rgba8(), i18n);
            }
            if ui
                .button(i18n.t("stitch-file"))
                .on_hover_text(i18n.t("stitch-hint"))
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Images",
                        &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"],
                    )
                    .pick_file()
                && let Ok(img) = image::open(&path)
            {
                let now = ui.input(|i| i.time);
                self.stitch_with(&img.to_rgba8(), i18n, now);
            }
            if ui.button(i18n.t("combine-paste")).clicked() && !self.paste_image(i18n) {
                self.toast = Some((i18n.t("combine-no-image"), ui.input(|i| i.time)));
            }
        });
    }

    /// Z-order and alignment of the selected object.
    fn arrange_ui(&mut self, ui: &mut Ui, p: &Palette, anim: &Anim, i18n: &I18n) {
        let Some(i) = self.selected.filter(|i| *i < self.objs.len()) else {
            return;
        };
        let n = self.objs.len();
        let mut to: Option<usize> = None;
        let mut align: Option<(f32, f32)> = None; // (x, y) fraction, NaN = keep
        const S: f32 = 26.0;
        // two rows: order and grouping, then alignment (never wrapped in the middle of a group)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, key, t) in [
                (Icon::ToFront, "arrange-front", n - 1),
                (Icon::Forward, "arrange-forward", (i + 1).min(n - 1)),
                (Icon::Backward, "arrange-backward", i.saturating_sub(1)),
                (Icon::ToBack, "arrange-back", 0),
            ] {
                if widgets::icon_button(ui, p, anim, icon, false, t != i, &i18n.t(key), S).clicked()
                {
                    to = Some(t);
                }
            }
            ui.separator();
            for (icon, key, cmd) in [
                (Icon::Group, "edit-group", "group"),
                (Icon::Ungroup, "edit-ungroup", "ungroup"),
            ] {
                if widgets::icon_button(ui, p, anim, icon, false, true, &i18n.t(key), S).clicked() {
                    self.pending_cmd = Some(cmd);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, key, a) in [
                (Icon::AlignLeft, "align-left", (0.0, f32::NAN)),
                (Icon::AlignHCenter, "align-hcenter", (0.5, f32::NAN)),
                (Icon::AlignRight, "align-right", (1.0, f32::NAN)),
                (Icon::AlignTop, "align-top", (f32::NAN, 0.0)),
                (Icon::AlignVCenter, "align-vcenter", (f32::NAN, 0.5)),
                (Icon::AlignBottom, "align-bottom", (f32::NAN, 1.0)),
            ] {
                if widgets::icon_button(ui, p, anim, icon, false, true, &i18n.t(key), S).clicked() {
                    align = Some(a);
                }
            }
        });
        if let Some(t) = to.filter(|t| *t != i) {
            self.move_obj(i, t);
            self.commit(format!("⇅ {}", self.obj_label(i18n, t)));
        }
        if let Some((fx, fy)) = align {
            // align the object's own bounds (without the hit margin) to the canvas
            let b = self.objs[i].bounds();
            let (w, h) = (self.image.width() as f32, self.image.height() as f32);
            let dx = if fx.is_nan() {
                0.0
            } else {
                (w - b.width()) * fx - b.min.x
            };
            let dy = if fy.is_nan() {
                0.0
            } else {
                (h - b.height()) * fy - b.min.y
            };
            self.objs[i].translate(vec2(dx, dy));
            self.commit(format!("⊞ {}", self.obj_label(i18n, i)));
        }
    }

    /// Text recognition: copy text, make it editable, redact sensitive data.
    /// QR codes in the picture: copy the text, open links in the browser.
    fn qr_ui(&mut self, ui: &mut Ui, p: &Palette, i18n: &I18n) {
        if !self.qr_enabled {
            return;
        }
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("qr-title"))
                .color(p.text2)
                .small(),
        );
        if ui.button(i18n.t("qr-run")).clicked() {
            let img = self.rendered();
            let found = phosframe_vision::qr::scan(&img);
            let now = ui.input(|i| i.time);
            self.toast = Some((
                i18n.ta("qr-found", &[("count", FluentValue::from(found.len()))]),
                now,
            ));
            self.qr = Some(found);
        }
        if let Some(codes) = self.qr.clone() {
            for c in codes {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&c).monospace().small().color(p.text));
                    if ui.small_button(i18n.t("qr-copy")).clicked()
                        && let Ok(mut cb) = arboard::Clipboard::new()
                    {
                        let _ = cb.set_text(c.clone());
                    }
                    if phosframe_vision::qr::is_link(&c)
                        && ui.small_button(i18n.t("qr-open")).clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(c.clone()));
                    }
                });
            }
        }
    }

    fn ocr_ui(&mut self, ui: &mut Ui, p: &Palette, i18n: &I18n) {
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(i18n.t("ocr-title"))
                .color(p.text2)
                .small(),
        );
        let now = ui.input(|i| i.time);
        let mut run = false;
        ui.horizontal_wrapped(|ui| {
            run = ui.button(i18n.t("ocr-run")).clicked();
            if ui
                .button(i18n.t("ocr-redact"))
                .on_hover_text(i18n.t("batch-redact-tip"))
                .clicked()
            {
                if self.ocr.is_none() {
                    self.run_ocr(i18n, now);
                }
                if let Some(ocr) = &self.ocr {
                    let hits = phosframe_vision::sensitive::find(
                        ocr,
                        &phosframe_vision::sensitive::Rule::BUILTIN,
                        &[],
                    );
                    let n = hits.len();
                    for h in hits {
                        let b = h.bbox;
                        let r = Rect::from_min_size(
                            pos2(b.x - 2.0, b.y - 2.0),
                            vec2(b.w + 4.0, b.h + 4.0),
                        );
                        self.objs.push(Obj {
                            kind: Kind::Redact(r),
                            color: Color32::BLACK,
                            width: 1.0,
                            group: None,
                        });
                    }
                    if n > 0 {
                        self.commit(format!("+ {} ×{n}", i18n.t("obj-redact")));
                    }
                    self.toast = Some((i18n.ta("ocr-redacted", &[("count", n.into())]), now));
                }
            }
        });
        if run {
            self.run_ocr(i18n, now);
        }
        let Some(ocr) = &self.ocr else { return };
        let mut text = ocr.text();
        let r = ui.add(
            egui::TextEdit::multiline(&mut text)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
        widgets::name(&r, &i18n.t("ocr-title"));
        let mut editable = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n.t("ocr-copy")).clicked()
                && let Ok(mut cb) = arboard::Clipboard::new()
            {
                let _ = cb.set_text(ocr.text());
                self.toast = Some((i18n.t("editor-copied"), now));
            }
            editable = ui
                .button(i18n.t("ocr-editable"))
                .on_hover_text(i18n.t("ocr-editable-tip"))
                .clicked();
        });
        if editable {
            let lines = ocr.lines.clone();
            let g0 = self.objs.iter().filter_map(|o| o.group).max().unwrap_or(0);
            for (k, line) in lines.iter().enumerate() {
                let Some(b) = line.bbox() else { continue };
                let (bg, fg) = self.line_colors(b);
                let r = Rect::from_min_size(pos2(b.x - 3.0, b.y - 3.0), vec2(b.w + 6.0, b.h + 6.0));
                let g = Some(g0 + 1 + k as u32);
                self.objs.push(Obj {
                    kind: Kind::Fill(r),
                    color: bg,
                    width: 1.0,
                    group: g,
                });
                self.objs.push(Obj {
                    kind: Kind::Label(pos2(b.x, b.y - b.h * 0.18), line.text(), b.h * 1.05),
                    color: fg,
                    width: 1.0,
                    group: g,
                });
            }
            self.commit(format!("✎ {}", i18n.t("ocr-editable")));
        }
    }

    fn run_ocr(&mut self, i18n: &I18n, now: f64) {
        match phosframe_vision::ocr::recognize_best(&self.image, &self.ocr_lang, i18n.lang.code()) {
            Ok(t) => {
                self.toast = Some((
                    i18n.ta(
                        "ocr-done",
                        &[
                            ("lines", t.lines.len().into()),
                            ("lang", t.language.clone().into()),
                        ],
                    ),
                    now,
                ));
                self.ocr = Some(t);
            }
            Err(e) => self.toast = Some((i18n.ta("ocr-error", &[("error", e.into())]), now)),
        }
    }

    /// Background = most common border colour of the box; text = the pixel most different from it.
    fn line_colors(&self, b: phosframe_vision::BBox) -> (Color32, Color32) {
        let (w, h) = (self.image.width() as i64, self.image.height() as i64);
        let px = |x: f32, y: f32| {
            let p = self.image.get_pixel(
                (x as i64).clamp(0, w - 1) as u32,
                (y as i64).clamp(0, h - 1) as u32,
            );
            [p[0], p[1], p[2]]
        };
        let bg = px(b.x - 2.0, b.y - 2.0);
        let mut fg = bg;
        let mut best = 0i32;
        let mut y = b.y;
        while y < b.y + b.h {
            let mut x = b.x;
            while x < b.x + b.w {
                let c = px(x, y);
                let d = (0..3)
                    .map(|i| (c[i] as i32 - bg[i] as i32).abs())
                    .sum::<i32>();
                if d > best {
                    best = d;
                    fg = c;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        (
            Color32::from_rgb(bg[0], bg[1], bg[2]),
            Color32::from_rgb(fg[0], fg[1], fg[2]),
        )
    }

    pub fn objects_ui(&mut self, ui: &mut Ui, p: &Palette, anim: &Anim, i18n: &I18n) {
        self.arrange_ui(ui, p, anim, i18n);
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.spacing_mut().button_padding.y = 2.0;
                for i in (0..self.objs.len()).rev() {
                    let on = self.selected == Some(i);
                    let label = format!("{:02}  {}", i + 1, self.obj_label(i18n, i));
                    let r = ui.add(
                        egui::Button::selectable(
                            on,
                            egui::RichText::new(label).font(font::num()).color(if on {
                                p.accent
                            } else {
                                p.text
                            }),
                        )
                        .min_size(vec2(ui.available_width(), 24.0)),
                    );
                    if r.clicked() {
                        self.selected = Some(i);
                        self.tool = Tool::Select;
                    }
                }
            });
    }

    pub fn history_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let mut jump = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.spacing_mut().button_padding.y = 2.0;
                for (i, (label, _, _)) in self.states.iter().enumerate() {
                    let cur = i == self.cursor;
                    let future = i > self.cursor;
                    let col = if cur {
                        p.accent
                    } else if future {
                        p.text3
                    } else {
                        p.text2
                    };
                    let prefix = if cur { "▶" } else { " " };
                    let r = ui.add(
                        egui::Button::selectable(
                            cur,
                            egui::RichText::new(format!("{prefix} {label}"))
                                .font(font::num())
                                .color(col),
                        )
                        .min_size(vec2(ui.available_width(), 22.0)),
                    );
                    if r.clicked() {
                        jump = Some(i);
                    }
                }
            });
        if let Some(i) = jump {
            self.goto(i);
        }
    }
}

use phosframe_doc::luminance;

fn torn_key(t: phosframe_doc::TornEdge) -> &'static str {
    use phosframe_doc::TornEdge as T;
    match t {
        T::None => "fx-torn-none",
        T::Bottom => "fx-torn-bottom",
        T::Right => "fx-torn-right",
        T::BottomRight => "fx-torn-bottom-right",
        T::All => "fx-torn-all",
    }
}

pub fn load_texture(
    ctx: &egui::Context,
    name: &str,
    img: &RgbaImage,
    opts: egui::TextureOptions,
) -> TextureHandle {
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    ctx.load_texture(name, ci, opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(n: usize) -> (Doc, I18n) {
        let ctx = egui::Context::default();
        let i18n = I18n::new(phosframe_i18n::Lang::En);
        let mut d = Doc::new(
            &ctx,
            "t".into(),
            Arc::new(RgbaImage::new(200, 100)),
            "init".into(),
        );
        for k in 0..n {
            d.objs.push(Obj {
                kind: Kind::Step(pos2(10.0 + 30.0 * k as f32, 20.0)),
                color: SWATCHES[1],
                width: 3.0,
                group: None,
            });
        }
        d.commit("+".into());
        (d, i18n)
    }

    /// The autosave used (history length, cursor) as its mark: a second fresh document, or a new
    /// edit after an undo, looked unchanged and was not written.
    #[test]
    fn revision_tells_documents_and_edits_apart() {
        let (mut a, _) = doc(1);
        let (b, _) = doc(1);
        assert_ne!(a.revision, b.revision, "two documents");
        let before = a.revision;
        a.undo();
        a.objs.push(a.objs.first().cloned().unwrap_or(Obj {
            kind: Kind::Step(pos2(1.0, 1.0)),
            color: SWATCHES[0],
            width: 3.0,
            group: None,
        }));
        a.commit("other".into());
        assert_eq!(a.states.len(), 2, "same history length as before the undo");
        assert_ne!(a.revision, before, "different edit");
    }

    /// Reordering moved only the primary index: an extra selected object then pointed at its
    /// neighbour, and a following delete removed the wrong object.
    #[test]
    fn reorder_keeps_the_whole_selection_on_its_objects() {
        for (from, to) in [(0, 3), (3, 0), (1, 2), (2, 1)] {
            let (mut d, i18n) = doc(4);
            let extra = (from + 1) % 4;
            let ids = [d.objs[from].bounds().min.x, d.objs[extra].bounds().min.x];
            d.select(Some(from));
            d.toggle_select(extra);
            d.move_obj(from, to);
            d.commit("move".into());
            let picked: Vec<_> = d
                .selection()
                .iter()
                .map(|&i| d.objs[i].bounds().min.x)
                .collect();
            assert_eq!(picked, ids);
            d.group_selection(&i18n);
            d.delete_selected(&i18n);
            assert!(d.objs.iter().all(|o| !ids.contains(&o.bounds().min.x)));
            d.undo();
            assert_eq!(d.objs.len(), 4);
            assert_eq!(d.objs.iter().filter(|o| o.group.is_some()).count(), 2);
            d.redo();
            assert_eq!(d.objs.len(), 2);
            assert!(d.objs.iter().all(|o| !ids.contains(&o.bounds().min.x)));
        }
    }

    #[test]
    fn group_selects_together_and_undo_restores() {
        let (mut d, i18n) = doc(4);
        d.select(Some(0));
        d.toggle_select(2);
        d.group_selection(&i18n);
        d.select(Some(2));
        assert_eq!(
            d.selection(),
            vec![2, 0],
            "clicking a member selects the whole group"
        );
        d.ungroup_selection(&i18n);
        d.select(Some(2));
        assert_eq!(d.selection(), vec![2]);
        d.undo();
        assert!(d.objs[0].group.is_some() && d.objs[0].group == d.objs[2].group);
    }

    #[test]
    fn ocr_makes_text_editable_in_matching_colours() {
        if phosframe_vision::ocr::languages().is_empty() {
            return;
        }
        let ctx = egui::Context::default();
        let i18n = I18n::new(phosframe_i18n::Lang::En);
        let base = RgbaImage::from_pixel(700, 120, image::Rgba([240, 240, 250, 255]));
        let label = Obj {
            kind: Kind::Label(pos2(20.0, 30.0), "Order 7341 shipped".into(), 40.0),
            color: Color32::from_rgb(10, 10, 120),
            width: 1.0,
            group: None,
        };
        let img = phosframe_doc::render::render(&base, &[label]);
        let mut d = Doc::new(&ctx, "ocr".into(), Arc::new(img), "init".into());
        d.run_ocr(&i18n, 0.0);
        let ocr = d.ocr.clone().expect("ocr result");
        assert!(ocr.text().contains("7341"), "{}", ocr.text());
        let b = ocr.lines[0].bbox().unwrap();
        let (bg, fg) = d.line_colors(b);
        assert_eq!(bg, Color32::from_rgb(240, 240, 250));
        assert!(fg.b() > fg.r() + 40, "text colour is the dark blue: {fg:?}");
    }

    #[test]
    fn delete_removes_every_selected_object() {
        let (mut d, i18n) = doc(5);
        d.select(Some(1));
        d.toggle_select(3);
        d.toggle_select(4);
        d.delete_selected(&i18n);
        assert_eq!(d.objs.len(), 2);
        assert!(d.selection().is_empty());
        d.undo();
        assert_eq!(d.objs.len(), 5);
    }

    /// White canvas with a blue "button" and a black box near the edge.
    fn ui_doc() -> (Doc, I18n) {
        let ctx = egui::Context::default();
        let i18n = I18n::new(phosframe_i18n::Lang::En);
        let mut img = RgbaImage::from_pixel(300, 200, image::Rgba([255, 255, 255, 255]));
        for y in 60..100 {
            for x in 50..170 {
                img.put_pixel(x, y, image::Rgba([30, 110, 220, 255]));
            }
        }
        (
            Doc::new(&ctx, "ui".into(), Arc::new(img), "init".into()),
            i18n,
        )
    }

    #[test]
    fn smart_move_lifts_the_button_and_heals_the_background() {
        let (mut d, i18n) = ui_doc();
        let r = d.object_under(pos2(100.0, 80.0)).expect("button found");
        assert!(
            (r.min.x - 50.0).abs() <= 1.0 && (r.max.y - 100.0).abs() <= 1.0,
            "{r:?}"
        );
        d.smart_lift(r, &i18n);
        assert_eq!(d.objs.len(), 1);
        assert!(matches!(&d.objs[0].kind, Kind::Image(_, b) if b.0.get_pixel(10, 10)[2] == 220));
        assert_eq!(d.image.get_pixel(100, 80)[0], 255, "hole filled with white");
        assert_eq!(d.tool, Tool::Select);
        // undo brings the original back
        d.undo();
        assert!(d.objs.is_empty());
        assert_eq!(d.image.get_pixel(100, 80)[2], 220);
    }

    #[test]
    fn auto_crop_and_simplify() {
        let (mut d, i18n) = ui_doc();
        d.auto_crop(&i18n, 0.0);
        assert_eq!((d.image.width(), d.image.height()), (120, 40));
        let (mut d, i18n) = ui_doc();
        d.simplify(&i18n);
        assert!(d.objs.len() >= 2 && d.objs.iter().all(|o| o.group == Some(1)));
        assert!(matches!(d.objs[0].kind, Kind::Fill(_)));
    }

    #[test]
    fn stitch_keeps_objects_on_their_pixels() {
        let (mut d, i18n) = ui_doc();
        // some distinct rows (text-like) so the overlap is recognisable
        let mut full = (*d.image).clone();
        for (i, y) in (66..96).step_by(3).enumerate() {
            for x in 60..(80 + i as u32 * 7) {
                full.put_pixel(x, y, image::Rgba([250, 250, 250, 255]));
            }
        }
        let top = image::imageops::crop_imm(&full, 0, 0, 300, 90).to_image();
        let bottom = image::imageops::crop_imm(&full, 0, 70, 300, 130).to_image();
        d.apply_canvas(bottom, vec![], "b".into());
        d.objs.push(Obj {
            kind: Kind::Step(pos2(10.0, 5.0)),
            color: SWATCHES[1],
            width: 3.0,
            group: None,
        });
        d.stitch_with(&top, &i18n, 0.0);
        assert_eq!(*d.image, full);
        assert_eq!(d.objs[0].kind, Kind::Step(pos2(10.0, 75.0)));
    }
}
