//! Object-based, non-destructive annotation editor (prototype subset).
//! Objects live in image-pixel coordinates; the bitmap is never modified.

use crate::i18n::I18n;
use crate::theme::{Palette, mono, radius, sans};
use crate::widgets::{self, Anim, Icon};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    Ui, Vec2, pos2, vec2,
};
use fluent_bundle::FluentValue;
use image::RgbaImage;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Arrow,
    Rect,
    Ellipse,
    Text,
    Step,
    Highlight,
    Pixelate,
}

impl Tool {
    pub const ALL: [Tool; 8] = [Tool::Select, Tool::Arrow, Tool::Rect, Tool::Ellipse, Tool::Text, Tool::Step, Tool::Highlight, Tool::Pixelate];
    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Arrow => Icon::Arrow,
            Tool::Rect => Icon::Rect,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Text => Icon::Text,
            Tool::Step => Icon::Step,
            Tool::Highlight => Icon::Highlight,
            Tool::Pixelate => Icon::Pixelate,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "tool-select",
            Tool::Arrow => "tool-arrow",
            Tool::Rect => "tool-rect",
            Tool::Ellipse => "tool-ellipse",
            Tool::Text => "tool-text",
            Tool::Step => "tool-step",
            Tool::Highlight => "tool-highlight",
            Tool::Pixelate => "tool-pixelate",
        }
    }
    pub fn shortcut(self) -> Key {
        match self {
            Tool::Select => Key::V,
            Tool::Arrow => Key::A,
            Tool::Rect => Key::R,
            Tool::Ellipse => Key::E,
            Tool::Text => Key::T,
            Tool::Step => Key::S,
            Tool::Highlight => Key::H,
            Tool::Pixelate => Key::P,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Arrow(Pos2, Pos2),
    Rect(Rect),
    Ellipse(Rect),
    Text(Pos2, String),
    Step(Pos2),
    Highlight(Rect),
    Pixelate(Rect),
}

#[derive(Clone, Debug)]
pub struct Obj {
    pub kind: Kind,
    pub color: Color32,
    pub width: f32,
}

impl Obj {
    fn bounds(&self) -> Rect {
        match &self.kind {
            Kind::Arrow(a, b) => Rect::from_two_pos(*a, *b).expand(self.width * 2.0 + 6.0),
            Kind::Rect(r) | Kind::Ellipse(r) | Kind::Highlight(r) | Kind::Pixelate(r) => r.expand(self.width + 4.0),
            Kind::Text(p, s) => Rect::from_min_size(*p, vec2(s.chars().count().max(1) as f32 * self.text_size() * 0.6 + 20.0, self.text_size() * 1.4 + 12.0)),
            Kind::Step(p) => Rect::from_center_size(*p, Vec2::splat(self.step_radius() * 2.0 + 4.0)),
        }
    }
    fn text_size(&self) -> f32 {
        10.0 + self.width * 4.0
    }
    fn step_radius(&self) -> f32 {
        12.0 + self.width * 3.0
    }
    fn translate(&mut self, d: Vec2) {
        match &mut self.kind {
            Kind::Arrow(a, b) => {
                *a += d;
                *b += d;
            }
            Kind::Rect(r) | Kind::Ellipse(r) | Kind::Highlight(r) | Kind::Pixelate(r) => *r = r.translate(d),
            Kind::Text(p, _) | Kind::Step(p) => *p += d,
        }
    }
    pub fn label_key(&self) -> &'static str {
        match self.kind {
            Kind::Arrow(..) => "obj-arrow",
            Kind::Rect(_) => "obj-rect",
            Kind::Ellipse(_) => "obj-ellipse",
            Kind::Text(..) => "obj-text",
            Kind::Step(_) => "obj-step",
            Kind::Highlight(_) => "obj-highlight",
            Kind::Pixelate(_) => "obj-pixelate",
        }
    }
}

pub const SWATCHES: [Color32; 8] = [
    crate::theme::hex(0x33FF66),
    crate::theme::hex(0xFF4D4D),
    crate::theme::hex(0xFFB000),
    crate::theme::hex(0x3DD6FF),
    crate::theme::hex(0xB98CFF),
    crate::theme::hex(0xFFFFFF),
    crate::theme::hex(0x101812),
    crate::theme::hex(0xFFE14D),
];

pub struct Doc {
    pub title: String,
    pub image: Arc<RgbaImage>,
    pub texture: TextureHandle,
    pub objs: Vec<Obj>,
    /// Committed states: (history label key, label arg, objects). `cursor` points at the live one.
    pub states: Vec<(String, Vec<Obj>)>,
    pub cursor: usize,
    pub selected: Option<usize>,
    pub tool: Tool,
    pub color: Color32,
    pub width: f32,
    zoom: Option<f32>,
    drag_start: Option<Pos2>,
    drag_now: Option<Pos2>,
    moving: bool,
    pub toast: Option<(String, f64)>,
}

impl Doc {
    pub fn new(ctx: &egui::Context, title: String, image: Arc<RgbaImage>, initial_label: String) -> Self {
        let texture = load_texture(ctx, &title, &image, egui::TextureOptions::LINEAR);
        Self {
            title,
            image,
            texture,
            objs: vec![],
            states: vec![(initial_label, vec![])],
            cursor: 0,
            selected: None,
            tool: Tool::Arrow,
            color: SWATCHES[1],
            width: 3.0,
            zoom: None,
            drag_start: None,
            drag_now: None,
            moving: false,
            toast: None,
        }
    }

    /// Fixed sample annotations for scripted screenshots.
    pub fn demo_annotations(&mut self, i18n: &I18n) {
        let red = SWATCHES[1];
        let samples = [
            Obj { kind: Kind::Rect(Rect::from_min_max(pos2(296.0, 588.0), pos2(534.0, 662.0))), color: SWATCHES[0], width: 4.0 },
            Obj { kind: Kind::Arrow(pos2(640.0, 520.0), pos2(540.0, 600.0)), color: red, width: 5.0 },
            Obj { kind: Kind::Step(pos2(300.0, 110.0)), color: red, width: 3.0 },
            Obj { kind: Kind::Step(pos2(790.0, 430.0)), color: red, width: 3.0 },
            Obj { kind: Kind::Text(pos2(660.0, 480.0), "Mentés gomb – kattints ide".into()), color: SWATCHES[5], width: 3.0 },
            Obj { kind: Kind::Highlight(Rect::from_min_max(pos2(800.0, 486.0), pos2(1104.0, 510.0))), color: SWATCHES[7], width: 3.0 },
            Obj { kind: Kind::Pixelate(Rect::from_min_max(pos2(796.0, 516.0), pos2(1156.0, 540.0))), color: red, width: 3.0 },
            Obj { kind: Kind::Ellipse(Rect::from_min_max(pos2(14.0, 160.0), pos2(212.0, 214.0))), color: SWATCHES[3], width: 3.0 },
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
        self.states.push((label, self.objs.clone()));
        self.cursor = self.states.len() - 1;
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
            self.objs = self.states[i].1.clone();
            self.selected = self.selected.filter(|s| *s < self.objs.len());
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
    pub fn delete_selected(&mut self, i18n: &I18n) {
        if let Some(i) = self.selected.take() {
            if i < self.objs.len() {
                let label = format!("− {}", self.obj_label(i18n, i));
                self.objs.remove(i);
                self.commit(label);
            }
        }
    }
    pub fn step_number(&self, idx: usize) -> usize {
        self.objs[..=idx].iter().filter(|o| matches!(o.kind, Kind::Step(_))).count()
    }
    pub fn obj_label(&self, i18n: &I18n, idx: usize) -> String {
        let o = &self.objs[idx];
        if matches!(o.kind, Kind::Step(_)) {
            i18n.ta("obj-step", &[("n", FluentValue::from(self.step_number(idx)))])
        } else {
            i18n.t(o.label_key())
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
        });
        let del = ctx.input(|i| i.key_pressed(Key::Delete));
        if del {
            self.delete_selected(i18n);
        }
        for t in Tool::ALL {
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
        // checker-free dark matte with a faint dot grid
        painter.rect_filled(area, CornerRadius::ZERO, p.canvas_bg);
        let grid = 24.0;
        let dot = p.border.gamma_multiply(0.7);
        let mut y = area.top() + 12.0;
        while y < area.bottom() {
            let mut x = area.left() + 12.0;
            while x < area.right() {
                painter.rect_filled(Rect::from_center_size(pos2(x, y), vec2(1.5, 1.5)), CornerRadius::ZERO, dot);
                x += grid;
            }
            y += grid;
        }

        let img = vec2(self.image.width() as f32, self.image.height() as f32);
        let fit = ((area.width() - 64.0) / img.x).min((area.height() - 64.0) / img.y).min(1.0).max(0.05);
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
        painter.add(egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(160) }.as_shape(img_rect, CornerRadius::same(2)));
        painter.image(self.texture.id(), img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        // ---- interaction
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        if resp.drag_started() {
            if let Some(pp) = pointer {
                let ip = to_img(pp);
                self.drag_start = Some(ip);
                self.drag_now = Some(ip);
                if self.tool == Tool::Select {
                    self.selected = self.hit(ip);
                    self.moving = self.selected.is_some();
                }
            }
        }
        if resp.dragged() {
            if let (Some(pp), Some(prev)) = (pointer, self.drag_now) {
                let ip = to_img(pp);
                if self.moving {
                    if let Some(i) = self.selected {
                        self.objs[i].translate(ip - prev);
                    }
                }
                self.drag_now = Some(ip);
            }
        }
        if resp.drag_stopped() {
            if let (Some(a), Some(b)) = (self.drag_start, self.drag_now) {
                if self.moving {
                    let label = format!("↔ {}", self.obj_label(i18n, self.selected.unwrap_or(0)));
                    self.commit(label);
                } else if let Some(kind) = self.shape_from_drag(a, b) {
                    self.objs.push(Obj { kind, color: self.color, width: self.width });
                    self.selected = Some(self.objs.len() - 1);
                    let label = format!("+ {}", self.obj_label(i18n, self.objs.len() - 1));
                    self.commit(label);
                }
            }
            self.drag_start = None;
            self.drag_now = None;
            self.moving = false;
        }
        if resp.clicked() {
            if let Some(pp) = pointer {
                let ip = to_img(pp);
                match self.tool {
                    Tool::Select => self.selected = self.hit(ip),
                    Tool::Step => {
                        self.objs.push(Obj { kind: Kind::Step(ip), color: self.color, width: self.width });
                        self.selected = Some(self.objs.len() - 1);
                        let label = format!("+ {}", self.obj_label(i18n, self.objs.len() - 1));
                        self.commit(label);
                    }
                    Tool::Text => {
                        self.objs.push(Obj { kind: Kind::Text(ip, i18n.t("default-text")), color: self.color, width: self.width });
                        self.selected = Some(self.objs.len() - 1);
                        let label = format!("+ {}", i18n.t("obj-text"));
                        self.commit(label);
                    }
                    _ => {}
                }
            }
        }
        if self.tool != Tool::Select && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        // ---- paint objects
        for idx in 0..self.objs.len() {
            self.paint_obj(&painter, idx, scale, &to_screen);
        }
        // live preview
        if !self.moving {
            if let (Some(a), Some(b)) = (self.drag_start, self.drag_now) {
                if let Some(kind) = self.shape_from_drag(a, b) {
                    let tmp = Obj { kind, color: self.color, width: self.width };
                    self.objs.push(tmp);
                    let i = self.objs.len() - 1;
                    self.paint_obj(&painter, i, scale, &to_screen);
                    self.objs.pop();
                }
            }
        }
        // selection outline
        if let Some(i) = self.selected.filter(|i| *i < self.objs.len()) {
            let b = self.objs[i].bounds();
            let r = Rect::from_two_pos(to_screen(b.min), to_screen(b.max));
            painter.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, p.accent), StrokeKind::Outside);
            for c in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                painter.rect_filled(Rect::from_center_size(c, vec2(6.0, 6.0)), CornerRadius::ZERO, p.accent);
            }
        }

        // HUD: zoom + size
        let hud = format!("{} × {} px   {:.0}%", self.image.width(), self.image.height(), scale * 100.0);
        let hp = area.right_bottom() - vec2(12.0, 12.0);
        let g = painter.layout_no_wrap(hud, mono(11.0), p.text2);
        let hr = Rect::from_min_size(hp - g.size() - vec2(10.0, 6.0), g.size() + vec2(10.0, 6.0));
        painter.rect(hr, CornerRadius::same(radius::S), p.panel.gamma_multiply(0.92), Stroke::new(1.0, p.border), StrokeKind::Inside);
        painter.galley(hr.min + vec2(5.0, 3.0), g, p.text2);

        if let Some((msg, t0)) = &self.toast {
            let now = ui.input(|i| i.time);
            if now - t0 < 2.5 {
                let g = painter.layout_no_wrap(msg.clone(), sans(13.0), p.text);
                let r = Rect::from_center_size(pos2(area.center().x, area.top() + 28.0), g.size() + vec2(24.0, 12.0));
                widgets::glow_rect(&painter, r, radius::M, p.glow, 0.8);
                painter.rect(r, CornerRadius::same(radius::M), p.panel, Stroke::new(1.0, p.accent), StrokeKind::Inside);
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
            Tool::Rect => Kind::Rect(r),
            Tool::Ellipse => Kind::Ellipse(r),
            Tool::Highlight => Kind::Highlight(r),
            Tool::Pixelate => Kind::Pixelate(r),
            _ => return None,
        })
    }

    fn hit(&self, ip: Pos2) -> Option<usize> {
        (0..self.objs.len()).rev().find(|&i| self.objs[i].bounds().contains(ip))
    }

    fn paint_obj(&self, painter: &egui::Painter, idx: usize, scale: f32, to_screen: &dyn Fn(Pos2) -> Pos2) {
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
                painter.add(egui::Shape::convex_polygon(vec![b, base + n, base - n], o.color, Stroke::NONE));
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
            Kind::Pixelate(r) => self.paint_pixelate(painter, *r, scale, to_screen),
            Kind::Text(pt, s) => {
                let size = o.text_size() * scale;
                let g = painter.layout_no_wrap(s.clone(), sans(size.max(4.0)), o.color);
                let pad = vec2(8.0, 4.0) * scale;
                let r = Rect::from_min_size(to_screen(*pt), g.size() + pad * 2.0);
                painter.rect(r, CornerRadius::same(4), Color32::from_black_alpha(170), Stroke::new(1.0, o.color.gamma_multiply(0.6)), StrokeKind::Inside);
                painter.galley(r.min + pad, g, o.color);
            }
            Kind::Step(pt) => {
                let c = to_screen(*pt);
                let rr = o.step_radius() * scale;
                painter.circle_filled(c + vec2(0.0, 2.0 * scale), rr, Color32::from_black_alpha(90));
                painter.circle_filled(c, rr, o.color);
                painter.circle_stroke(c, rr, Stroke::new((2.0 * scale).max(1.0), Color32::WHITE.gamma_multiply(0.85)));
                let fg = if luminance(o.color) > 0.55 { Color32::BLACK } else { Color32::WHITE };
                painter.text(c, Align2::CENTER_CENTER, self.step_number(idx).to_string(), crate::theme::bold(rr * 1.1), fg);
            }
        }
    }

    /// Preview of the pixelate effect computed from the source bitmap (block averages).
    fn paint_pixelate(&self, painter: &egui::Painter, r: Rect, scale: f32, to_screen: &dyn Fn(Pos2) -> Pos2) {
        let block = 12.0_f32;
        let (iw, ih) = (self.image.width() as f32, self.image.height() as f32);
        let r = r.intersect(Rect::from_min_size(Pos2::ZERO, vec2(iw, ih)));
        if r.width() < 1.0 || r.height() < 1.0 {
            return;
        }
        let mut y = r.top();
        while y < r.bottom() {
            let mut x = r.left();
            let bh = block.min(r.bottom() - y);
            while x < r.right() {
                let bw = block.min(r.right() - x);
                let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
                let mut yy = y as u32;
                while (yy as f32) < y + bh && yy < ih as u32 {
                    let mut xx = x as u32;
                    while (xx as f32) < x + bw && xx < iw as u32 {
                        let px = self.image.get_pixel(xx, yy);
                        sr += px[0] as u32;
                        sg += px[1] as u32;
                        sb += px[2] as u32;
                        n += 1;
                        xx += 3;
                    }
                    yy += 3;
                }
                if n > 0 {
                    let c = Color32::from_rgb((sr / n) as u8, (sg / n) as u8, (sb / n) as u8);
                    let cell = Rect::from_min_size(pos2(x, y), vec2(bw, bh));
                    painter.rect_filled(Rect::from_two_pos(to_screen(cell.min), to_screen(cell.max)).expand(0.3 * scale.min(1.0)), CornerRadius::ZERO, c);
                }
                x += block;
            }
            y += block;
        }
    }

    // ------------------------------------------------------------ side panels

    pub fn props_ui(&mut self, ui: &mut Ui, p: &Palette, anim: &Anim, i18n: &I18n) {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(i18n.t("props-color")).color(p.text2).small());
        ui.horizontal_wrapped(|ui| {
            for c in SWATCHES {
                let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                let cur = self.selected.and_then(|i| self.objs.get(i)).map(|o| o.color).unwrap_or(self.color);
                let on = cur == c;
                let h = anim.t(ui.ctx(), resp.id, resp.hovered() || on, 0.12);
                ui.painter().rect(r.shrink(3.0 - h * 1.5), CornerRadius::same(4), c, Stroke::new(if on { 2.0 } else { 1.0 }, if on { p.accent } else { p.border_strong }), StrokeKind::Outside);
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
        ui.label(egui::RichText::new(i18n.t("props-width")).color(p.text2).small());
        let mut w = self.selected.and_then(|i| self.objs.get(i)).map(|o| o.width).unwrap_or(self.width);
        let resp = ui.add(egui::Slider::new(&mut w, 1.0..=12.0).step_by(0.5).fixed_decimals(1));
        if resp.changed() {
            self.width = w;
            if let Some(i) = self.selected.filter(|i| *i < self.objs.len()) {
                self.objs[i].width = w;
            }
        }
        if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
            if let Some(i) = self.selected.filter(|i| *i < self.objs.len()) {
                let label = format!("≡ {}", self.obj_label(i18n, i));
                self.commit(label);
            }
        }
        ui.add_space(10.0);
        let sel = self.selected.filter(|i| *i < self.objs.len());
        match sel {
            Some(i) => {
                ui.label(egui::RichText::new(self.obj_label(i18n, i)).font(mono(12.0)).color(p.accent));
                let mut edited = false;
                if let Kind::Text(_, s) = &mut self.objs[i].kind {
                    ui.label(egui::RichText::new(i18n.t("props-text")).color(p.text2).small());
                    let r = ui.add(egui::TextEdit::multiline(s).desired_rows(2).desired_width(f32::INFINITY));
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

    pub fn objects_ui(&mut self, ui: &mut Ui, p: &Palette, i18n: &I18n) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().button_padding.y = 2.0;
            for i in (0..self.objs.len()).rev() {
                let on = self.selected == Some(i);
                let label = format!("{:02}  {}", i + 1, self.obj_label(i18n, i));
                let r = ui.add(egui::Button::selectable(on, egui::RichText::new(label).font(mono(12.0)).color(if on { p.accent } else { p.text })).min_size(vec2(ui.available_width(), 24.0)));
                if r.clicked() {
                    self.selected = Some(i);
                    self.tool = Tool::Select;
                }
            }
        });
    }

    pub fn history_ui(&mut self, ui: &mut Ui, p: &Palette) {
        let mut jump = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().button_padding.y = 2.0;
            for (i, (label, _)) in self.states.iter().enumerate() {
                let cur = i == self.cursor;
                let future = i > self.cursor;
                let col = if cur { p.accent } else if future { p.text3 } else { p.text2 };
                let prefix = if cur { "▶" } else { " " };
                let r = ui.add(egui::Button::selectable(cur, egui::RichText::new(format!("{prefix} {label}")).font(mono(12.0)).color(col)).min_size(vec2(ui.available_width(), 22.0)));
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

fn luminance(c: Color32) -> f32 {
    (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
}

pub fn load_texture(ctx: &egui::Context, name: &str, img: &RgbaImage, opts: egui::TextureOptions) -> TextureHandle {
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture(name, ci, opts)
}
