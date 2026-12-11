//! SlipTöff custom widgets: logo, icons, glow, ASCII frames, buttons, CRT overlay.

use crate::theme::{self, Palette, mono, radius, sans};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Id, LayerId, Order, Pos2, Rect, Response, Sense, Shadow,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

// ---------------------------------------------------------------- logo

const LOGO: [&str; 7] = [
    "                                     ▄▄  ▄▄                 ",
    "███████╗██╗     ██╗██████╗ ████████╗ ██████╗ ███████╗███████╗",
    "██╔════╝██║     ██║██╔══██╗╚══██╔══╝██╔═══██╗██╔════╝██╔════╝",
    "███████╗██║     ██║██████╔╝   ██║   ██║   ██║█████╗  █████╗  ",
    "╚════██║██║     ██║██╔═══╝    ██║   ██║   ██║██╔══╝  ██╔══╝  ",
    "███████║███████╗██║██║        ██║   ╚██████╔╝██║     ██║     ",
    "╚══════╝╚══════╝╚═╝╚═╝        ╚═╝    ╚═════╝ ╚═╝     ╚═╝     ",
];

pub fn logo_size(cell: f32) -> Vec2 {
    let cols = LOGO.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    vec2(cols * cell, LOGO.len() as f32 * cell * 2.0)
}

/// Paints the ASCII-art logo cell by cell (crisp at every DPI, no glyph gaps).
/// `reveal` in 0..=1 sweeps the logo in from the left like a terminal redraw.
pub fn paint_logo(painter: &egui::Painter, origin: Pos2, cell: f32, p: &Palette, reveal: f32, glow: bool) {
    let cw = cell;
    let ch = cell * 2.0;
    let cols = LOGO[1].chars().count() as f32;
    let visible_cols = (reveal * (cols + 4.0)).floor();
    let line = Stroke::new((cell * 0.22).max(1.0), p.accent_dim.gamma_multiply(0.85));

    // glow pass first so blocks sit on top of it: one soft shadow per horizontal run of blocks
    if glow {
        let blur = (cell * 3.0).clamp(6.0, 40.0) as u8;
        for (row, text) in LOGO.iter().enumerate() {
            let mut run: Option<(usize, usize)> = None;
            let chars: Vec<char> = text.chars().collect();
            for col in 0..=chars.len() {
                let on = col < chars.len() && (col as f32) < visible_cols && (chars[col] == '█' || chars[col] == '▄');
                match (on, run) {
                    (true, None) => run = Some((col, col)),
                    (true, Some((s, _))) => run = Some((s, col)),
                    (false, Some((s, e))) => {
                        let r = cell_rect(origin, s, row, cw, ch, chars[s]).union(cell_rect(origin, e, row, cw, ch, chars[e]));
                        let sh = Shadow { offset: [0, 0], blur, spread: 0, color: p.glow.gamma_multiply(0.55) };
                        painter.add(sh.as_shape(r, CornerRadius::ZERO));
                        run = None;
                    }
                    (false, None) => {}
                }
            }
        }
    }
    for (row, text) in LOGO.iter().enumerate() {
        for (col, c) in text.chars().enumerate() {
            if col as f32 >= visible_cols {
                continue;
            }
            let x0 = origin.x + col as f32 * cw;
            let y0 = origin.y + row as f32 * ch;
            let cx = x0 + cw * 0.5;
            let cy = y0 + ch * 0.5;
            let (l, r, t, b) = (x0, x0 + cw, y0, y0 + ch);
            match c {
                '█' | '▄' => {
                    painter.rect_filled(cell_rect(origin, col, row, cw, ch, c), CornerRadius::ZERO, p.accent);
                }
                '═' => {
                    painter.line_segment([pos2(l, cy), pos2(r, cy)], line);
                }
                '║' => {
                    painter.line_segment([pos2(cx, t), pos2(cx, b)], line);
                }
                '╗' => {
                    painter.line_segment([pos2(l, cy), pos2(cx, cy)], line);
                    painter.line_segment([pos2(cx, cy), pos2(cx, b)], line);
                }
                '╔' => {
                    painter.line_segment([pos2(cx, cy), pos2(r, cy)], line);
                    painter.line_segment([pos2(cx, cy), pos2(cx, b)], line);
                }
                '╝' => {
                    painter.line_segment([pos2(l, cy), pos2(cx, cy)], line);
                    painter.line_segment([pos2(cx, t), pos2(cx, cy)], line);
                }
                '╚' => {
                    painter.line_segment([pos2(cx, cy), pos2(r, cy)], line);
                    painter.line_segment([pos2(cx, t), pos2(cx, cy)], line);
                }
                _ => {}
            }
        }
    }
    // terminal cursor riding the reveal edge
    if reveal < 1.0 {
        let x = origin.x + visible_cols.min(cols) * cw;
        let r = Rect::from_min_size(pos2(x, origin.y + ch), vec2(cw, ch * 6.0));
        painter.rect_filled(r, CornerRadius::ZERO, p.accent.gamma_multiply(0.55));
    }
}

fn cell_rect(origin: Pos2, col: usize, row: usize, cw: f32, ch: f32, c: char) -> Rect {
    let x0 = origin.x + col as f32 * cw;
    let y0 = origin.y + row as f32 * ch;
    if c == '▄' {
        // umlaut dot: floats above the letter with a clear gap
        Rect::from_min_max(pos2(x0, y0 + ch * 0.15), pos2(x0 + cw, y0 + ch * 0.62))
    } else {
        // tiny overlap avoids hairline seams from sub-pixel positions
        Rect::from_min_max(pos2(x0, y0), pos2(x0 + cw + 0.3, y0 + ch + 0.3))
    }
}

// ---------------------------------------------------------------- icons

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Capture,
    Region,
    Fullscreen,
    Window,
    Scroll,
    Video,
    Steps,
    Editor,
    Library,
    Settings,
    Design,
    Select,
    Arrow,
    Rect,
    Ellipse,
    Text,
    Step,
    Highlight,
    Pixelate,
    Undo,
    Redo,
    Trash,
    Copy,
    Save,
    Minimize,
    Maximize,
    Close,
    Timer,
    Monitor,
    Search,
    Fit,
}

impl Icon {
    pub const SHOWCASE: [Icon; 31] = [
        Icon::Capture, Icon::Region, Icon::Fullscreen, Icon::Window, Icon::Scroll, Icon::Video,
        Icon::Steps, Icon::Editor, Icon::Library, Icon::Settings, Icon::Design, Icon::Select,
        Icon::Arrow, Icon::Rect, Icon::Ellipse, Icon::Text, Icon::Step, Icon::Highlight,
        Icon::Pixelate, Icon::Undo, Icon::Redo, Icon::Trash, Icon::Copy, Icon::Save,
        Icon::Minimize, Icon::Maximize, Icon::Close, Icon::Timer, Icon::Monitor, Icon::Search,
        Icon::Fit,
    ];
}

/// Line icons on a 16-unit grid with square terminals – the "phosphor wireframe" icon language.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - vec2(8.0 * s, 8.0 * s);
    let p = |x: f32, y: f32| o + vec2(x * s, y * s);
    let st = Stroke::new((1.4 * s).max(1.0), color);
    let line = |a: Pos2, b: Pos2| {
        painter.line_segment([a, b], st);
    };
    let rect_s = |a: Pos2, b: Pos2| {
        painter.rect_stroke(Rect::from_two_pos(a, b), CornerRadius::same(1), st, StrokeKind::Middle);
    };
    let corners = |x0: f32, y0: f32, x1: f32, y1: f32, len: f32| {
        for (cx, cy, dx, dy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x0, y1, 1.0, -1.0), (x1, y1, -1.0, -1.0)] {
            line(p(cx, cy), p(cx + dx * len, cy));
            line(p(cx, cy), p(cx, cy + dy * len));
        }
    };
    match icon {
        Icon::Capture => {
            corners(2.0, 2.0, 14.0, 14.0, 4.0);
            painter.circle_filled(p(8.0, 8.0), 2.0 * s, color);
        }
        Icon::Region => {
            corners(2.0, 3.0, 14.0, 13.0, 3.5);
            painter.rect_filled(Rect::from_two_pos(p(5.5, 6.5), p(10.5, 9.5)), CornerRadius::ZERO, color.gamma_multiply(0.35));
        }
        Icon::Fullscreen => {
            rect_s(p(2.0, 3.0), p(14.0, 12.0));
            line(p(6.0, 14.5), p(10.0, 14.5));
            corners(4.5, 5.0, 11.5, 10.0, 2.0);
        }
        Icon::Window => {
            rect_s(p(2.0, 3.0), p(14.0, 13.0));
            line(p(2.0, 6.0), p(14.0, 6.0));
            painter.circle_filled(p(4.0, 4.5), 0.7 * s, color);
            painter.circle_filled(p(6.0, 4.5), 0.7 * s, color);
        }
        Icon::Scroll => {
            rect_s(p(4.0, 1.5), p(12.0, 14.5));
            line(p(6.0, 5.0), p(10.0, 5.0));
            line(p(6.0, 8.0), p(10.0, 8.0));
            line(p(6.0, 11.0), p(9.0, 11.0));
            line(p(14.5, 4.0), p(14.5, 12.0));
            line(p(14.5, 12.0), p(13.2, 10.6));
            line(p(14.5, 12.0), p(15.8, 10.6));
        }
        Icon::Video => {
            rect_s(p(1.5, 4.0), p(11.0, 12.0));
            line(p(11.0, 7.0), p(14.5, 5.0));
            line(p(14.5, 5.0), p(14.5, 11.0));
            line(p(14.5, 11.0), p(11.0, 9.0));
            painter.circle_filled(p(4.0, 6.5), 0.9 * s, color);
        }
        Icon::Steps => {
            painter.circle_stroke(p(4.0, 4.0), 2.2 * s, st);
            line(p(8.0, 4.0), p(14.5, 4.0));
            painter.circle_stroke(p(4.0, 12.0), 2.2 * s, st);
            line(p(8.0, 12.0), p(14.5, 12.0));
            line(p(4.0, 6.2), p(4.0, 9.8));
        }
        Icon::Editor => {
            line(p(3.0, 13.0), p(11.5, 4.5));
            line(p(11.5, 4.5), p(13.5, 6.5));
            line(p(13.5, 6.5), p(5.0, 15.0));
            line(p(3.0, 13.0), p(2.5, 15.5));
            line(p(2.5, 15.5), p(5.0, 15.0));
            line(p(9.0, 1.5), p(15.0, 1.5));
        }
        Icon::Library => {
            rect_s(p(2.0, 2.0), p(7.0, 7.0));
            rect_s(p(9.0, 2.0), p(14.0, 7.0));
            rect_s(p(2.0, 9.0), p(7.0, 14.0));
            rect_s(p(9.0, 9.0), p(14.0, 14.0));
        }
        Icon::Settings => {
            for (y, k) in [(4.0, 10.0), (8.0, 5.0), (12.0, 8.0)] {
                line(p(2.0, y), p(14.0, y));
                painter.rect_filled(Rect::from_center_size(p(k, y), vec2(3.0 * s, 3.0 * s)), CornerRadius::same(1), color);
            }
        }
        Icon::Design => {
            painter.circle_stroke(p(8.0, 8.0), 6.0 * s, st);
            painter.circle_filled(p(5.5, 6.0), 1.1 * s, color);
            painter.circle_filled(p(9.0, 4.8), 1.1 * s, color);
            painter.circle_filled(p(11.3, 8.0), 1.1 * s, color);
            painter.circle_filled(p(7.0, 11.0), 1.6 * s, color.gamma_multiply(0.5));
        }
        Icon::Select => {
            let pts = vec![p(3.0, 2.0), p(12.5, 9.0), p(8.5, 9.5), p(10.5, 14.0), p(8.8, 14.8), p(6.8, 10.5), p(3.5, 13.0), p(3.0, 2.0)];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Arrow => {
            line(p(2.5, 13.5), p(13.5, 2.5));
            line(p(13.5, 2.5), p(7.5, 2.5));
            line(p(13.5, 2.5), p(13.5, 8.5));
        }
        Icon::Rect => rect_s(p(2.0, 3.5), p(14.0, 12.5)),
        Icon::Ellipse => {
            painter.add(egui::Shape::ellipse_stroke(p(8.0, 8.0), vec2(6.0 * s, 4.5 * s), st));
        }
        Icon::Text => {
            line(p(3.0, 3.0), p(13.0, 3.0));
            line(p(8.0, 3.0), p(8.0, 13.5));
            line(p(6.0, 13.5), p(10.0, 13.5));
        }
        Icon::Step => {
            painter.circle_stroke(p(8.0, 8.0), 6.0 * s, st);
            line(p(7.0, 5.5), p(8.5, 4.5));
            line(p(8.5, 4.5), p(8.5, 11.5));
            line(p(6.8, 11.5), p(10.2, 11.5));
        }
        Icon::Highlight => {
            painter.rect_filled(Rect::from_two_pos(p(1.5, 9.0), p(14.5, 13.0)), CornerRadius::ZERO, color.gamma_multiply(0.4));
            line(p(4.0, 9.0), p(10.0, 3.0));
            line(p(10.0, 3.0), p(12.5, 5.5));
            line(p(12.5, 5.5), p(6.5, 11.5));
        }
        Icon::Pixelate => {
            for (i, j, a) in [(0, 0, 1.0), (1, 0, 0.4), (2, 0, 0.8), (0, 1, 0.5), (1, 1, 1.0), (2, 1, 0.3), (0, 2, 0.9), (1, 2, 0.35), (2, 2, 0.7)] {
                let x = 2.5 + i as f32 * 4.0;
                let y = 2.5 + j as f32 * 4.0;
                painter.rect_filled(Rect::from_two_pos(p(x, y), p(x + 3.3, y + 3.3)), CornerRadius::ZERO, color.gamma_multiply(a));
            }
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let q = |x: f32, y: f32| p(8.0 + (x - 8.0) * flip, y);
            line(q(3.0, 6.0), q(10.0, 6.0));
            painter.add(egui::Shape::line(vec![q(10.0, 6.0), q(12.5, 7.0), q(13.5, 9.5), q(12.5, 12.0), q(10.0, 13.0), q(6.0, 13.0)], st));
            line(q(3.0, 6.0), q(6.0, 3.0));
            line(q(3.0, 6.0), q(6.0, 9.0));
        }
        Icon::Trash => {
            line(p(2.5, 4.0), p(13.5, 4.0));
            line(p(6.0, 4.0), p(6.0, 2.0));
            line(p(6.0, 2.0), p(10.0, 2.0));
            line(p(10.0, 2.0), p(10.0, 4.0));
            rect_s(p(4.0, 4.0), p(12.0, 14.5));
            line(p(8.0, 7.0), p(8.0, 12.0));
        }
        Icon::Copy => {
            rect_s(p(5.0, 5.0), p(14.0, 14.0));
            line(p(2.0, 11.0), p(2.0, 2.0));
            line(p(2.0, 2.0), p(11.0, 2.0));
        }
        Icon::Save => {
            rect_s(p(2.0, 2.0), p(14.0, 14.0));
            rect_s(p(5.0, 2.0), p(11.0, 6.0));
            painter.rect_filled(Rect::from_two_pos(p(5.0, 9.0), p(11.0, 14.0)), CornerRadius::ZERO, color.gamma_multiply(0.4));
        }
        Icon::Minimize => line(p(3.5, 8.5), p(12.5, 8.5)),
        Icon::Maximize => rect_s(p(3.5, 3.5), p(12.5, 12.5)),
        Icon::Close => {
            line(p(3.5, 3.5), p(12.5, 12.5));
            line(p(12.5, 3.5), p(3.5, 12.5));
        }
        Icon::Timer => {
            painter.circle_stroke(p(8.0, 9.0), 5.8 * s, st);
            line(p(8.0, 9.0), p(8.0, 5.5));
            line(p(8.0, 9.0), p(10.5, 10.5));
            line(p(6.5, 1.5), p(9.5, 1.5));
        }
        Icon::Monitor => {
            rect_s(p(1.5, 2.5), p(14.5, 11.5));
            line(p(8.0, 11.5), p(8.0, 14.0));
            line(p(5.0, 14.0), p(11.0, 14.0));
        }
        Icon::Search => {
            painter.circle_stroke(p(7.0, 7.0), 4.5 * s, st);
            line(p(10.3, 10.3), p(14.0, 14.0));
        }
        Icon::Fit => corners(2.0, 2.0, 14.0, 14.0, 4.0),
    }
}

// ---------------------------------------------------------------- glow helpers

pub fn glow_rect(painter: &egui::Painter, rect: Rect, rounding: u8, color: Color32, strength: f32) {
    if strength <= 0.01 {
        return;
    }
    let a = (color.a() as f32 * strength).clamp(0.0, 255.0) as u8;
    let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
    let shadow = Shadow { offset: [0, 0], blur: 18, spread: 1, color: c };
    painter.add(shadow.as_shape(rect, CornerRadius::same(rounding)));
}

/// Text with a soft phosphor halo (a few low-alpha offset passes under the crisp text).
pub fn glow_text(painter: &egui::Painter, pos: Pos2, anchor: Align2, text: &str, font: egui::FontId, color: Color32, glow: f32) {
    if glow > 0.01 {
        let halo = color.gamma_multiply(0.10 * glow);
        for (dx, dy) in [(-1.2, 0.0), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2), (-0.8, -0.8), (0.8, 0.8), (-0.8, 0.8), (0.8, -0.8)] {
            painter.text(pos + vec2(dx, dy), anchor, text, font.clone(), halo);
        }
    }
    painter.text(pos, anchor, text, font, color);
}

// ---------------------------------------------------------------- frames

/// A panel framed like an AS/400 display group: thin rule with an inset mono label `┤ LABEL ├`.
pub fn ascii_frame<R>(ui: &mut Ui, p: &Palette, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let label = label.to_uppercase();
    ui.add_space(8.0); // room for the label riding on the top rule
    let inner = egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius::M))
        .inner_margin(egui::Margin { left: 16, right: 16, top: 20, bottom: 14 })
        .show(ui, add);
    let r = inner.response.rect;
    let painter = ui.painter();
    let font = mono(11.0);
    let galley = painter.layout_no_wrap(format!(" {label} "), font.clone(), p.accent);
    let x = r.left() + 14.0;
    let bg = Rect::from_min_size(pos2(x, r.top() - galley.size().y * 0.5), galley.size());
    painter.rect_filled(bg.expand2(vec2(2.0, 0.0)), CornerRadius::ZERO, p.panel);
    painter.text(pos2(x - 4.0, r.top()), Align2::LEFT_CENTER, "┤", font.clone(), p.border_strong);
    painter.galley(bg.min, galley, p.accent);
    painter.text(pos2(bg.right() + 1.0, r.top()), Align2::LEFT_CENTER, "├", font, p.border_strong);
    // corner ticks
    let t = 6.0;
    let st = Stroke::new(1.0, p.accent_dim);
    for (c, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
        painter.line_segment([c, c + vec2(dx * t, 0.0)], st);
        painter.line_segment([c, c + vec2(0.0, dy * t)], st);
    }
    inner.inner
}

// ---------------------------------------------------------------- buttons

pub struct Anim {
    pub enabled: bool,
}

impl Anim {
    pub fn t(&self, ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
        if self.enabled {
            ctx.animate_bool_with_time(id, on, secs)
        } else if on {
            1.0
        } else {
            0.0
        }
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Square icon button with hover glow and active state.
pub fn icon_button(ui: &mut Ui, p: &Palette, anim: &Anim, icon: Icon, active: bool, enabled: bool, tooltip: &str, size: f32) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), sense);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let a = anim.t(ui.ctx(), resp.id.with("a"), active, 0.18);
    let painter = ui.painter();
    if a > 0.0 {
        glow_rect(painter, rect.shrink(3.0), radius::M, p.glow, a * 0.9);
    }
    let fill = lerp_color(lerp_color(Color32::TRANSPARENT, p.raised, h), p.accent.gamma_multiply(0.16), a);
    painter.rect(rect.shrink(1.0), CornerRadius::same(radius::M), fill, Stroke::new(1.0, lerp_color(Color32::TRANSPARENT, p.accent.gamma_multiply(0.8), a)), StrokeKind::Inside);
    let col = if !enabled {
        p.text3
    } else {
        lerp_color(lerp_color(p.text2, p.text, h), p.accent, a)
    };
    paint_icon(painter, Rect::from_center_size(rect.center(), vec2(size * 0.5, size * 0.5)), icon, col);
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Ghost,
}

pub fn button(ui: &mut Ui, p: &Palette, anim: &Anim, kind: BtnKind, icon: Option<Icon>, text: &str, enabled: bool) -> Response {
    let font = sans(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, p.text);
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 28.0, 34.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let press = resp.is_pointer_button_down_on() && enabled;
    let painter = ui.painter();
    let r = if press { rect.shrink(1.0) } else { rect };
    let (fill, stroke, fg) = match kind {
        BtnKind::Primary => (
            if enabled { lerp_color(p.accent2, p.accent, h) } else { p.bg2 },
            Stroke::NONE,
            if enabled { p.on_accent } else { p.text3 },
        ),
        BtnKind::Secondary => (
            lerp_color(p.bg2, p.raised, h),
            Stroke::new(1.0, lerp_color(p.border_strong, p.accent_dim, h)),
            if enabled { p.text } else { p.text3 },
        ),
        BtnKind::Ghost => (
            lerp_color(Color32::TRANSPARENT, p.bg2, h),
            Stroke::NONE,
            if enabled { lerp_color(p.text2, p.accent, h) } else { p.text3 },
        ),
    };
    if kind == BtnKind::Primary && enabled {
        glow_rect(painter, r, radius::M, p.glow, 0.5 + h * 0.8);
    }
    painter.rect(r, CornerRadius::same(radius::M), fill, stroke, StrokeKind::Inside);
    let mut x = r.left() + 14.0;
    if let Some(i) = icon {
        paint_icon(painter, Rect::from_center_size(pos2(x + 8.0, r.center().y), vec2(16.0, 16.0)), i, fg);
        x += icon_w;
    }
    painter.galley(pos2(x, r.center().y - galley.size().y * 0.5), galley, fg);
    resp
}

pub fn chip(ui: &mut Ui, p: &Palette, text: &str, color: Color32) -> Response {
    let font = mono(10.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(radius::S), color.gamma_multiply(0.10), Stroke::new(1.0, color.gamma_multiply(0.45)), StrokeKind::Inside);
    ui.painter().galley(rect.min + vec2(7.0, 3.0), galley, color);
    let _ = p;
    resp
}

/// Toggle switch (animated knob).
pub fn toggle(ui: &mut Ui, p: &Palette, anim: &Anim, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = anim.t(ui.ctx(), resp.id, *on, 0.15);
    let painter = ui.painter();
    let track = lerp_color(p.bg2, p.accent.gamma_multiply(0.35), t);
    painter.rect(rect, CornerRadius::same(10), track, Stroke::new(1.0, lerp_color(p.border_strong, p.accent, t)), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    let knob = lerp_color(p.text2, p.accent, t);
    if t > 0.5 {
        glow_rect(painter, Rect::from_center_size(pos2(x, rect.center().y), vec2(12.0, 12.0)), 6, p.glow, t);
    }
    painter.circle_filled(pos2(x, rect.center().y), 6.5, knob);
    resp
}

// ---------------------------------------------------------------- CRT overlay

/// Static CRT look: scanlines + vignette. (The rolling refresh band was removed on user request.)
pub fn crt_overlay(ctx: &egui::Context, _p: &Palette, intensity: f32) {
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("crt")));
    let rect = ctx.content_rect();
    let a = (intensity * 48.0) as u8;
    let line_col = Color32::from_black_alpha(a);
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, line_col));
        y += 3.0;
    }
    // vignette edges
    let v = Color32::from_black_alpha((intensity * 40.0) as u8);
    for i in 0..6 {
        let w = 6.0 + i as f32 * 6.0;
        painter.rect_stroke(rect.shrink(i as f32 * 3.0), CornerRadius::ZERO, Stroke::new(w * 0.15, v.gamma_multiply(1.0 - i as f32 / 6.0)), StrokeKind::Inside);
    }
}

pub fn section_title(ui: &mut Ui, p: &Palette, title: &str, sub: Option<&str>) {
    ui.label(egui::RichText::new(title).font(theme::bold(22.0)).color(p.text));
    if let Some(s) = sub {
        ui.label(egui::RichText::new(s).color(p.text2));
    }
    ui.add_space(theme::space::M);
}
