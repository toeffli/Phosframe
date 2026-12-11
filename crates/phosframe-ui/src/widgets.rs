//! Phosframe custom widgets: logo, icons, glow, ASCII frames, buttons, CRT overlay.

use crate::theme::{self, Palette, mono, radius, sans};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Id, LayerId, Order, Pos2, Rect, Response, Sense, Shadow,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

// ---------------------------------------------------------------- logo

const LOGO: [&str; 6] = [
    "██████╗ ██╗  ██╗ ██████╗ ███████╗███████╗██████╗  █████╗ ███╗   ███╗███████╗",
    "██╔══██╗██║  ██║██╔═══██╗██╔════╝██╔════╝██╔══██╗██╔══██╗████╗ ████║██╔════╝",
    "██████╔╝███████║██║   ██║███████╗█████╗  ██████╔╝███████║██╔████╔██║█████╗  ",
    "██╔═══╝ ██╔══██║██║   ██║╚════██║██╔══╝  ██╔══██╗██╔══██║██║╚██╔╝██║██╔══╝  ",
    "██║     ██║  ██║╚██████╔╝███████║██║     ██║  ██║██║  ██║██║ ╚═╝ ██║███████╗",
    "╚═╝     ╚═╝  ╚═╝ ╚═════╝ ╚══════╝╚═╝     ╚═╝  ╚═╝╚═╝  ╚═╝╚═╝     ╚═╝╚══════╝",
];

pub fn logo_size(cell: f32) -> Vec2 {
    let cols = LOGO.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    vec2(cols * cell, LOGO.len() as f32 * cell * 2.0)
}

/// Paints the ASCII-art logo cell by cell (crisp at every DPI, no glyph gaps).
/// `reveal` in 0..=1 sweeps the logo in from the left like a terminal redraw.
pub fn paint_logo(
    painter: &egui::Painter,
    origin: Pos2,
    cell: f32,
    p: &Palette,
    reveal: f32,
    glow: bool,
) {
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
                let on = col < chars.len()
                    && (col as f32) < visible_cols
                    && (chars[col] == '█' || chars[col] == '▄');
                match (on, run) {
                    (true, None) => run = Some((col, col)),
                    (true, Some((s, _))) => run = Some((s, col)),
                    (false, Some((s, e))) => {
                        let r = cell_rect(origin, s, row, cw, ch, chars[s])
                            .union(cell_rect(origin, e, row, cw, ch, chars[e]));
                        let sh = Shadow {
                            offset: [0, 0],
                            blur,
                            spread: 0,
                            color: p.glow.gamma_multiply(0.55),
                        };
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
                    painter.rect_filled(
                        cell_rect(origin, col, row, cw, ch, c),
                        CornerRadius::ZERO,
                        p.accent,
                    );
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
        let r = Rect::from_min_size(pos2(x, origin.y), vec2(cw, ch * LOGO.len() as f32));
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
    Line,
    Blur,
    Redact,
    Open,
    Export,
    Crop,
    Callout,
    Stamp,
    Pipette,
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
    Move,
    Share,
    Pen,
    Eraser,
    Curve,
    Pin,
    Ruler,
    Viewer,
    Rotate,
    Play,
    Info,
    Prev,
    Next,
    /// Move up / down in a list (not undo/redo).
    Up,
    Down,
    /// "…": more actions.
    More,
    /// Compact bar (a small floating bar under a window).
    Bar,
    /// Z-order of an object: to the front, one forward, one backward, to the back.
    ToFront,
    Forward,
    Backward,
    ToBack,
    Group,
    Ungroup,
    /// Align an object to the canvas: a guide line and two bars.
    AlignLeft,
    AlignHCenter,
    AlignRight,
    AlignTop,
    AlignVCenter,
    AlignBottom,
    Plus,
    Star,
    /// Video: one second / one frame back and forward, set in / out point.
    SkipBack,
    FrameBack,
    FrameFwd,
    SkipFwd,
    MarkIn,
    MarkOut,
    /// Image viewer: zoom in / out, actual size (1:1), rotate left, thumbnail strip.
    ZoomIn,
    ZoomOut,
    ActualSize,
    RotateLeft,
    Strip,
}

impl Icon {
    /// Every icon, for the design page.
    pub const ALL: [Icon; 82] = [
        Icon::Capture,
        Icon::Region,
        Icon::Fullscreen,
        Icon::Window,
        Icon::Scroll,
        Icon::Video,
        Icon::Steps,
        Icon::Editor,
        Icon::Library,
        Icon::Settings,
        Icon::Design,
        Icon::Select,
        Icon::Arrow,
        Icon::Rect,
        Icon::Ellipse,
        Icon::Text,
        Icon::Step,
        Icon::Highlight,
        Icon::Pixelate,
        Icon::Line,
        Icon::Blur,
        Icon::Redact,
        Icon::Open,
        Icon::Export,
        Icon::Crop,
        Icon::Callout,
        Icon::Stamp,
        Icon::Pipette,
        Icon::Undo,
        Icon::Redo,
        Icon::Trash,
        Icon::Copy,
        Icon::Save,
        Icon::Minimize,
        Icon::Maximize,
        Icon::Close,
        Icon::Timer,
        Icon::Monitor,
        Icon::Search,
        Icon::Fit,
        Icon::Move,
        Icon::Share,
        Icon::Pen,
        Icon::Eraser,
        Icon::Curve,
        Icon::Pin,
        Icon::Ruler,
        Icon::Viewer,
        Icon::Rotate,
        Icon::Play,
        Icon::Info,
        Icon::Prev,
        Icon::Next,
        Icon::Up,
        Icon::Down,
        Icon::More,
        Icon::Bar,
        Icon::ToFront,
        Icon::Forward,
        Icon::Backward,
        Icon::ToBack,
        Icon::Group,
        Icon::Ungroup,
        Icon::AlignLeft,
        Icon::AlignHCenter,
        Icon::AlignRight,
        Icon::AlignTop,
        Icon::AlignVCenter,
        Icon::AlignBottom,
        Icon::Plus,
        Icon::Star,
        Icon::SkipBack,
        Icon::FrameBack,
        Icon::FrameFwd,
        Icon::SkipFwd,
        Icon::MarkIn,
        Icon::MarkOut,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::ActualSize,
        Icon::RotateLeft,
        Icon::Strip,
    ];
}

static PIXEL_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Draws every icon as AS/400-terminal pixel art from now on (Settings → Appearance).
pub fn set_pixel_icons(on: bool) {
    PIXEL_ICONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether icons are drawn as pixel art.
pub fn pixel_icons() -> bool {
    PIXEL_ICONS.load(std::sync::atomic::Ordering::Relaxed)
}

/// An icon as a 12 × 12 pixel bitmap (AS/400 style), whole pixels where the size allows.
pub fn paint_pixel_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let rows = crate::pixel_icons::bitmap(icon);
    let side = rect.width().min(rect.height());
    // whole physical pixels per cell, so the cells stay sharp
    let ppp = painter.ctx().pixels_per_point();
    // Snap the twelve cell boundaries individually so adjacent sizes scale smoothly.
    let extent = (side * ppp).round().max(12.0);
    let origin = rect.center() * ppp - vec2(extent, extent) * 0.5;
    let corner = |x: usize, y: usize| {
        pos2(
            (origin.x + x as f32 * extent / 12.0).round() / ppp,
            (origin.y + y as f32 * extent / 12.0).round() / ppp,
        )
    };
    // one plain mesh, no anti-aliasing feather: a rect_filled of a single physical pixel (small
    // icon buttons at 100-125 %) is feathered away and the icon disappeared
    let mut mesh = egui::Mesh::default();
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                mesh.add_colored_rect(
                    Rect::from_min_max(corner(x, y), corner(x + 1, y + 1)),
                    color,
                );
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Line icons on a 16-unit grid with square terminals – the "phosphor wireframe" icon language.
/// With pixel icons switched on, the AS/400 bitmap instead.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    if pixel_icons() {
        return paint_pixel_icon(painter, rect, icon, color);
    }
    let s = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - vec2(8.0 * s, 8.0 * s);
    let p = |x: f32, y: f32| o + vec2(x * s, y * s);
    let st = Stroke::new((1.4 * s).max(1.0), color);
    let line = |a: Pos2, b: Pos2| {
        painter.line_segment([a, b], st);
    };
    let rect_s = |a: Pos2, b: Pos2| {
        painter.rect_stroke(
            Rect::from_two_pos(a, b),
            CornerRadius::same(1),
            st,
            StrokeKind::Middle,
        );
    };
    let corners = |x0: f32, y0: f32, x1: f32, y1: f32, len: f32| {
        for (cx, cy, dx, dy) in [
            (x0, y0, 1.0, 1.0),
            (x1, y0, -1.0, 1.0),
            (x0, y1, 1.0, -1.0),
            (x1, y1, -1.0, -1.0),
        ] {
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
            painter.rect_filled(
                Rect::from_two_pos(p(5.5, 6.5), p(10.5, 9.5)),
                CornerRadius::ZERO,
                color.gamma_multiply(0.35),
            );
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
                painter.rect_filled(
                    Rect::from_center_size(p(k, y), vec2(3.0 * s, 3.0 * s)),
                    CornerRadius::same(1),
                    color,
                );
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
            let pts = vec![
                p(3.0, 2.0),
                p(12.5, 9.0),
                p(8.5, 9.5),
                p(10.5, 14.0),
                p(8.8, 14.8),
                p(6.8, 10.5),
                p(3.5, 13.0),
                p(3.0, 2.0),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Arrow => {
            line(p(2.5, 13.5), p(13.5, 2.5));
            line(p(13.5, 2.5), p(7.5, 2.5));
            line(p(13.5, 2.5), p(13.5, 8.5));
        }
        Icon::Rect => rect_s(p(2.0, 3.5), p(14.0, 12.5)),
        Icon::Ellipse => {
            painter.add(egui::Shape::ellipse_stroke(
                p(8.0, 8.0),
                vec2(6.0 * s, 4.5 * s),
                st,
            ));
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
            painter.rect_filled(
                Rect::from_two_pos(p(1.5, 9.0), p(14.5, 13.0)),
                CornerRadius::ZERO,
                color.gamma_multiply(0.4),
            );
            line(p(4.0, 9.0), p(10.0, 3.0));
            line(p(10.0, 3.0), p(12.5, 5.5));
            line(p(12.5, 5.5), p(6.5, 11.5));
        }
        Icon::Pixelate => {
            for (i, j, a) in [
                (0, 0, 1.0),
                (1, 0, 0.4),
                (2, 0, 0.8),
                (0, 1, 0.5),
                (1, 1, 1.0),
                (2, 1, 0.3),
                (0, 2, 0.9),
                (1, 2, 0.35),
                (2, 2, 0.7),
            ] {
                let x = 2.5 + i as f32 * 4.0;
                let y = 2.5 + j as f32 * 4.0;
                painter.rect_filled(
                    Rect::from_two_pos(p(x, y), p(x + 3.3, y + 3.3)),
                    CornerRadius::ZERO,
                    color.gamma_multiply(a),
                );
            }
        }
        Icon::Line => line(p(2.5, 13.5), p(13.5, 2.5)),
        Icon::Pipette => {
            line(p(2.5, 13.5), p(9.5, 6.5));
            line(p(2.5, 13.5), p(3.0, 11.0));
            painter.circle_filled(p(11.5, 4.5), 2.6 * s, color);
            line(p(8.0, 5.0), p(11.0, 8.0));
        }
        Icon::Callout => {
            rect_s(p(1.5, 2.0), p(14.5, 10.5));
            line(p(4.5, 10.5), p(3.5, 14.5));
            line(p(3.5, 14.5), p(8.0, 10.5));
        }
        Icon::Stamp => {
            rect_s(p(2.0, 2.0), p(14.0, 14.0));
            line(p(5.0, 8.5), p(7.0, 10.5));
            line(p(7.0, 10.5), p(11.5, 5.5));
        }
        Icon::Crop => {
            line(p(4.0, 1.5), p(4.0, 12.0));
            line(p(4.0, 12.0), p(14.5, 12.0));
            line(p(1.5, 4.0), p(12.0, 4.0));
            line(p(12.0, 4.0), p(12.0, 14.5));
        }
        Icon::Blur => {
            for (r, a) in [(6.0, 0.25), (4.2, 0.5), (2.4, 1.0)] {
                painter.circle_filled(p(8.0, 8.0), r * s, color.gamma_multiply(a));
            }
        }
        Icon::Redact => {
            rect_s(p(1.5, 4.0), p(14.5, 12.0));
            painter.rect_filled(
                Rect::from_two_pos(p(4.0, 6.5), p(12.0, 9.5)),
                CornerRadius::ZERO,
                color,
            );
        }
        Icon::Open => {
            line(p(1.5, 3.0), p(6.0, 3.0));
            line(p(6.0, 3.0), p(7.5, 5.0));
            line(p(7.5, 5.0), p(14.5, 5.0));
            rect_s(p(1.5, 5.0), p(14.5, 13.5));
        }
        Icon::Export => {
            rect_s(p(2.0, 6.0), p(12.0, 14.0));
            line(p(8.0, 9.0), p(14.5, 2.5));
            line(p(14.5, 2.5), p(10.0, 2.5));
            line(p(14.5, 2.5), p(14.5, 7.0));
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let q = |x: f32, y: f32| p(8.0 + (x - 8.0) * flip, y);
            line(q(3.0, 6.0), q(10.0, 6.0));
            painter.add(egui::Shape::line(
                vec![
                    q(10.0, 6.0),
                    q(12.5, 7.0),
                    q(13.5, 9.5),
                    q(12.5, 12.0),
                    q(10.0, 13.0),
                    q(6.0, 13.0),
                ],
                st,
            ));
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
            painter.rect_filled(
                Rect::from_two_pos(p(5.0, 9.0), p(11.0, 14.0)),
                CornerRadius::ZERO,
                color.gamma_multiply(0.4),
            );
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
        Icon::Ruler => {
            line(p(1.5, 11.0), p(11.0, 1.5));
            line(p(11.0, 1.5), p(14.5, 5.0));
            line(p(14.5, 5.0), p(5.0, 14.5));
            line(p(5.0, 14.5), p(1.5, 11.0));
            for k in 0..4 {
                let t = 3.5 + k as f32 * 2.2;
                line(p(t, 12.5 - (t - 3.5)), p(t + 1.4, 13.9 - (t - 3.5)));
            }
        }
        Icon::Viewer => {
            // a photo: frame, mountain, sun
            rect_s(p(1.5, 3.0), p(14.5, 13.0));
            line(p(3.0, 11.5), p(6.5, 7.5));
            line(p(6.5, 7.5), p(9.0, 10.0));
            line(p(9.0, 10.0), p(10.5, 8.5));
            line(p(10.5, 8.5), p(13.0, 11.5));
            painter.circle_stroke(p(11.0, 5.8), 1.2 * s, st);
        }
        Icon::Rotate | Icon::RotateLeft => {
            // an open circle, the gap at the top on the turning side, a solid arrow head at the
            // top pointing into the gap; to the left it is the mirror image
            let m = if icon == Icon::Rotate { 1.0 } else { -1.0 };
            let (a0, a1) = (-0.9f32, 4.38f32);
            let q = |x: f32, y: f32| p(8.0 + m * (x - 8.0), y);
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = a0 + i as f32 / 16.0 * (a1 - a0);
                    q(8.0 + 5.0 * a.cos(), 8.5 + 5.0 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            let (ex, ey) = (8.0 + 5.0 * a1.cos(), 8.5 + 5.0 * a1.sin());
            let (dx, dy) = (-a1.sin(), a1.cos());
            let (nx, ny) = (-dy, dx);
            let mut head = vec![
                q(ex + dx * 2.8, ey + dy * 2.8),
                q(ex + nx * 2.4 - dx * 0.8, ey + ny * 2.4 - dy * 0.8),
                q(ex - nx * 2.4 - dx * 0.8, ey - ny * 2.4 - dy * 0.8),
            ];
            // clockwise on the screen, as the tessellator wants it
            let (u, v) = (head[1] - head[0], head[2] - head[0]);
            if u.x * v.y - u.y * v.x < 0.0 {
                head.swap(1, 2);
            }
            painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            // the magnifier with a plus or a minus in the lens
            painter.circle_stroke(p(7.0, 7.0), 5.0 * s, st);
            line(p(10.7, 10.7), p(14.5, 14.5));
            line(p(4.6, 7.0), p(9.4, 7.0));
            if icon == Icon::ZoomIn {
                line(p(7.0, 4.6), p(7.0, 9.4));
            }
        }
        Icon::ActualSize => {
            // "1:1"
            for x in [4.0, 12.0] {
                line(p(x, 3.5), p(x, 12.5));
                line(p(x, 3.5), p(x - 1.8, 5.3));
                line(p(x - 1.8, 12.5), p(x + 1.8, 12.5));
            }
            painter.circle_filled(p(8.0, 6.0), 0.9 * s, color);
            painter.circle_filled(p(8.0, 10.5), 0.9 * s, color);
        }
        Icon::Strip => {
            // a picture above a row of three thumbnails
            rect_s(p(1.5, 1.5), p(14.5, 9.0));
            for x in [1.5, 6.25, 11.0] {
                painter.rect_filled(
                    Rect::from_two_pos(p(x, 11.0), p(x + 3.5, 14.5)),
                    CornerRadius::ZERO,
                    color,
                );
            }
        }
        Icon::Play => {
            line(p(4.0, 2.5), p(13.0, 8.0));
            line(p(13.0, 8.0), p(4.0, 13.5));
            line(p(4.0, 13.5), p(4.0, 2.5));
        }
        Icon::Info => {
            painter.circle_stroke(p(8.0, 8.0), 6.5 * s, st);
            line(p(8.0, 7.0), p(8.0, 11.5));
            painter.circle_filled(p(8.0, 4.8), 0.9 * s, color);
        }
        Icon::Prev => {
            line(p(10.5, 3.0), p(5.5, 8.0));
            line(p(5.5, 8.0), p(10.5, 13.0));
        }
        Icon::Next => {
            line(p(5.5, 3.0), p(10.5, 8.0));
            line(p(10.5, 8.0), p(5.5, 13.0));
        }
        Icon::Up => {
            line(p(3.0, 10.5), p(8.0, 5.5));
            line(p(8.0, 5.5), p(13.0, 10.5));
        }
        Icon::Down => {
            line(p(3.0, 5.5), p(8.0, 10.5));
            line(p(8.0, 10.5), p(13.0, 5.5));
        }
        Icon::More => {
            for x in [3.5, 8.0, 12.5] {
                painter.circle_filled(p(x, 8.0), 1.3 * s, color);
            }
        }
        Icon::Bar => {
            // a narrow, rounded bar with three dots (no window outline: not to be mistaken
            // for "restore")
            painter.rect_stroke(
                Rect::from_min_max(p(1.5, 5.0), p(14.5, 11.0)),
                CornerRadius::same((3.0 * s).round() as u8),
                st,
                StrokeKind::Middle,
            );
            for x in [5.0, 8.0, 11.0] {
                painter.circle_filled(p(x, 8.0), 1.0 * s, color);
            }
        }
        Icon::ToFront | Icon::Forward | Icon::Backward | Icon::ToBack => {
            // an arrow with a shaft; the "all the way" ones stop at a bar
            let up = matches!(icon, Icon::ToFront | Icon::Forward);
            let (tip, tail, bar) = if up {
                (3.5, 13.5, 1.5)
            } else {
                (12.5, 2.5, 14.5)
            };
            let head = if up { tip + 4.0 } else { tip - 4.0 };
            line(p(8.0, tip), p(8.0, tail));
            line(p(4.0, head), p(8.0, tip));
            line(p(8.0, tip), p(12.0, head));
            if matches!(icon, Icon::ToFront | Icon::ToBack) {
                line(p(3.0, bar), p(13.0, bar));
            }
        }
        Icon::Group => {
            corners(1.5, 1.5, 14.5, 14.5, 3.0);
            rect_s(p(4.5, 4.5), p(9.0, 9.0));
            rect_s(p(7.0, 7.0), p(11.5, 11.5));
        }
        Icon::Ungroup => {
            rect_s(p(2.0, 2.0), p(7.0, 7.0));
            rect_s(p(9.0, 9.0), p(14.0, 14.0));
            line(p(10.0, 3.0), p(13.0, 6.0));
            line(p(13.0, 3.0), p(10.0, 6.0));
        }
        Icon::AlignLeft
        | Icon::AlignHCenter
        | Icon::AlignRight
        | Icon::AlignTop
        | Icon::AlignVCenter
        | Icon::AlignBottom => {
            // a guide line and a long and a short bar placed against it (drawn for the
            // horizontal case, then turned for the vertical one)
            let (guide, long, short) = match icon {
                Icon::AlignLeft | Icon::AlignTop => (2.0, (3.5, 13.5), (3.5, 9.5)),
                Icon::AlignRight | Icon::AlignBottom => (14.0, (2.5, 12.5), (6.5, 12.5)),
                _ => (8.0, (3.0, 13.0), (5.0, 11.0)),
            };
            let vertical = matches!(
                icon,
                Icon::AlignTop | Icon::AlignVCenter | Icon::AlignBottom
            );
            let q = |a: f32, b: f32| if vertical { p(b, a) } else { p(a, b) };
            line(q(guide, 1.5), q(guide, 14.5));
            let bar = |(a0, a1): (f32, f32), b0: f32, b1: f32| {
                let r = Rect::from_two_pos(q(a0, b0), q(a1, b1));
                painter.rect_filled(r, CornerRadius::ZERO, color.gamma_multiply(0.3));
                painter.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Middle);
            };
            bar(long, 2.5, 6.5);
            bar(short, 9.5, 13.5);
        }
        Icon::Plus => {
            line(p(8.0, 3.0), p(8.0, 13.0));
            line(p(3.0, 8.0), p(13.0, 8.0));
        }
        Icon::Star => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 6.5 } else { 2.8 };
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    p(8.0 + r * a.cos(), 8.6 + r * a.sin())
                })
                .collect();
            painter.add(egui::Shape::closed_line(pts, st));
        }
        Icon::SkipBack | Icon::FrameBack | Icon::FrameFwd | Icon::SkipFwd => {
            // play triangles: two for a second, one and a stop line for a frame
            let back = matches!(icon, Icon::SkipBack | Icon::FrameBack);
            let tri = |x0: f32, x1: f32| {
                // clockwise on the screen, as the tessellator wants it
                let pts = if back {
                    vec![p(x1, 12.0), p(x0, 8.0), p(x1, 4.0)]
                } else {
                    vec![p(x0, 4.0), p(x1, 8.0), p(x0, 12.0)]
                };
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            };
            match icon {
                Icon::SkipBack | Icon::SkipFwd => {
                    tri(2.5, 8.0);
                    tri(8.0, 13.5);
                }
                _ => {
                    tri(if back { 6.5 } else { 4.0 }, if back { 12.0 } else { 9.5 });
                    let x = if back { 4.0 } else { 12.0 };
                    line(p(x, 4.0), p(x, 12.0));
                }
            }
        }
        Icon::MarkIn | Icon::MarkOut => {
            // a bracket and a small playhead triangle inside it
            let (x0, x1) = if icon == Icon::MarkIn {
                (3.5, 7.0)
            } else {
                (12.5, 9.0)
            };
            line(p(x0, 2.5), p(x0, 13.5));
            line(p(x0, 2.5), p(x1, 2.5));
            line(p(x0, 13.5), p(x1, 13.5));
            let pts = if icon == Icon::MarkIn {
                vec![p(x0 + 4.0, 4.5), p(x0 + 8.5, 8.0), p(x0 + 4.0, 11.5)]
            } else {
                vec![p(x0 - 4.0, 11.5), p(x0 - 8.5, 8.0), p(x0 - 4.0, 4.5)]
            };
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pin => {
            painter.circle_stroke(p(9.5, 5.5), 3.5 * s, st);
            line(p(6.0, 9.0), p(12.0, 9.0));
            line(p(7.5, 9.0), p(9.0, 6.5));
            line(p(9.0, 11.5), p(3.0, 14.5));
        }
        Icon::Pen => {
            line(p(2.5, 13.5), p(11.5, 4.5));
            line(p(11.5, 4.5), p(13.5, 6.5));
            line(p(13.5, 6.5), p(4.5, 15.0));
            line(p(2.5, 13.5), p(2.0, 15.5));
        }
        Icon::Eraser => {
            line(p(2.0, 11.0), p(8.0, 5.0));
            line(p(8.0, 5.0), p(13.0, 10.0));
            line(p(13.0, 10.0), p(9.0, 14.0));
            line(p(9.0, 14.0), p(5.0, 14.0));
            line(p(5.0, 14.0), p(2.0, 11.0));
            line(p(5.5, 7.5), p(10.5, 12.5));
        }
        Icon::Curve => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    p(
                        u * u * 2.0 + 2.0 * u * t * 3.0 + t * t * 13.0,
                        u * u * 13.0 + 2.0 * u * t * 2.0 + t * t * 4.0,
                    )
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            line(p(13.0, 4.0), p(9.5, 3.5));
            line(p(13.0, 4.0), p(12.0, 7.5));
        }
        Icon::Share => {
            line(p(4.0, 8.0), p(12.0, 3.5));
            line(p(4.0, 8.0), p(12.0, 12.5));
            for c in [p(4.0, 8.0), p(12.0, 3.5), p(12.0, 12.5)] {
                painter.circle_filled(c, 2.2 * s, color);
            }
        }
        Icon::Move => {
            line(p(8.0, 1.5), p(8.0, 14.5));
            line(p(1.5, 8.0), p(14.5, 8.0));
            for (a, b, c) in [
                (p(5.8, 3.7), p(8.0, 1.5), p(10.2, 3.7)),
                (p(5.8, 12.3), p(8.0, 14.5), p(10.2, 12.3)),
                (p(3.7, 5.8), p(1.5, 8.0), p(3.7, 10.2)),
                (p(12.3, 5.8), p(14.5, 8.0), p(12.3, 10.2)),
            ] {
                line(a, b);
                line(b, c);
            }
        }
    }
}

// ---------------------------------------------------------------- glow helpers

pub fn glow_rect(painter: &egui::Painter, rect: Rect, rounding: u8, color: Color32, strength: f32) {
    // a transparent colour is "glow off" (Settings → Neon glow)
    if strength <= 0.01 || color.a() == 0 {
        return;
    }
    let a = (color.a() as f32 * strength).clamp(0.0, 255.0) as u8;
    let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
    let shadow = Shadow {
        offset: [0, 0],
        blur: 18,
        spread: 1,
        color: c,
    };
    painter.add(shadow.as_shape(rect, CornerRadius::same(rounding)));
}

/// Text with a soft phosphor halo (a few low-alpha offset passes under the crisp text).
pub fn glow_text(
    painter: &egui::Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: egui::FontId,
    color: Color32,
    glow: f32,
) {
    if glow > 0.01 {
        let halo = color.gamma_multiply(0.10 * glow);
        for (dx, dy) in [
            (-1.2, 0.0),
            (1.2, 0.0),
            (0.0, -1.2),
            (0.0, 1.2),
            (-0.8, -0.8),
            (0.8, 0.8),
            (-0.8, 0.8),
            (0.8, -0.8),
        ] {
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
    // the panel never grows past the space it is given (margins + stroke included)
    let max_inner = (ui.available_width() - 34.0).max(0.0);
    let inner = egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius::M))
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 20,
            bottom: 14,
        })
        .show(ui, |ui| {
            ui.set_max_width(max_inner);
            add(ui)
        });
    let r = inner.response.rect;
    let painter = ui.painter();
    let font = crate::theme::font::label();
    let galley = painter.layout_no_wrap(format!(" {label} "), font.clone(), p.accent);
    let x = r.left() + 14.0;
    let bg = Rect::from_min_size(pos2(x, r.top() - galley.size().y * 0.5), galley.size());
    painter.rect_filled(bg.expand2(vec2(2.0, 0.0)), CornerRadius::ZERO, p.panel);
    painter.text(
        pos2(x - 4.0, r.top()),
        Align2::LEFT_CENTER,
        "┤",
        font.clone(),
        p.border_strong,
    );
    painter.galley(bg.min, galley, p.accent);
    painter.text(
        pos2(bg.right() + 1.0, r.top()),
        Align2::LEFT_CENTER,
        "├",
        font,
        p.border_strong,
    );
    // corner ticks
    let t = 6.0;
    let st = Stroke::new(1.0, p.accent_dim);
    for (c, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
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
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Keyboard focus: a 1 px accent frame with the usual glow (Tab moves it, Enter/Space clicks).
pub fn focus_ring(ui: &Ui, resp: &Response, p: &Palette) {
    if resp.has_focus() {
        let r = resp.rect.expand(2.0);
        glow_rect(ui.painter(), r, 4, p.glow, 0.8);
        ui.painter().rect_stroke(
            r,
            CornerRadius::same(4),
            Stroke::new(1.0, p.accent),
            StrokeKind::Outside,
        );
    }
}

/// Square icon button with hover glow and active state.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    icon: Icon,
    active: bool,
    enabled: bool,
    tooltip: &str,
    size: f32,
) -> Response {
    let sense = if enabled {
        click_sense(ui)
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), sense);
    // screen readers: the tooltip is the button's name
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, active, tooltip));
    focus_ring(ui, &resp, p);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let a = anim.t(ui.ctx(), resp.id.with("a"), active, 0.18);
    let painter = ui.painter();
    if a > 0.0 {
        glow_rect(painter, rect.shrink(3.0), radius::M, p.glow, a * 0.9);
    }
    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.raised, h),
        p.accent.gamma_multiply(0.16),
        a,
    );
    painter.rect(
        rect.shrink(1.0),
        CornerRadius::same(radius::M),
        fill,
        Stroke::new(
            1.0,
            lerp_color(Color32::TRANSPARENT, p.accent.gamma_multiply(0.8), a),
        ),
        StrokeKind::Inside,
    );
    let col = if !enabled {
        p.text3
    } else {
        lerp_color(lerp_color(p.text2, p.text, h), p.accent, a)
    };
    paint_icon(
        painter,
        Rect::from_center_size(rect.center(), vec2(size * 0.5, size * 0.5)),
        icon,
        col,
    );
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

pub fn button(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    kind: BtnKind,
    icon: Option<Icon>,
    text: &str,
    enabled: bool,
) -> Response {
    let font = sans(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, p.text);
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 28.0, 34.0);
    let sense = if enabled {
        click_sense(ui)
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    focus_ring(ui, &resp, p);
    let h = anim.t(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let press = resp.is_pointer_button_down_on() && enabled;
    let painter = ui.painter();
    let r = if press { rect.shrink(1.0) } else { rect };
    let (fill, stroke, fg) = match kind {
        BtnKind::Primary => (
            if enabled {
                lerp_color(p.accent2, p.accent, h)
            } else {
                p.bg2
            },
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
            if enabled {
                lerp_color(p.text2, p.accent, h)
            } else {
                p.text3
            },
        ),
    };
    if kind == BtnKind::Primary && enabled {
        glow_rect(painter, r, radius::M, p.glow, 0.5 + h * 0.8);
    }
    painter.rect(
        r,
        CornerRadius::same(radius::M),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    let mut x = r.left() + 14.0;
    if let Some(i) = icon {
        paint_icon(
            painter,
            Rect::from_center_size(pos2(x + 8.0, r.center().y), vec2(16.0, 16.0)),
            i,
            fg,
        );
        x += icon_w;
    }
    // the galley was laid out in p.text: the label must take the state colour like the icon
    painter.galley_with_override_text_color(
        pos2(x, r.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp
}

pub fn chip(ui: &mut Ui, p: &Palette, text: &str, color: Color32) -> Response {
    let font = mono(10.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(radius::S),
        color.gamma_multiply(0.10),
        Stroke::new(1.0, color.gamma_multiply(0.45)),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.min + vec2(7.0, 3.0), galley, color);
    let _ = p;
    resp
}

/// Toggle switch (animated knob) without a name; prefer `toggle_named` / `toggle_row`.
pub fn toggle(ui: &mut Ui, p: &Palette, anim: &Anim, on: &mut bool) -> Response {
    toggle_named(ui, p, anim, on, "")
}

/// Toggle switch plus a clickable label next to it (one row, the label is the switch's name).
pub fn toggle_row(ui: &mut Ui, p: &Palette, anim: &Anim, on: &mut bool, text: &str) -> Response {
    ui.horizontal(|ui| {
        let mut r = toggle_named(ui, p, anim, on, text);
        let l = ui.add(
            egui::Label::new(egui::RichText::new(text).color(p.text))
                .sense(Sense::click())
                .selectable(false),
        );
        if l.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        r
    })
    .inner
}

/// A label that flips `on` when clicked (the text next to a `toggle_named`).
pub fn toggle_label(ui: &mut Ui, on: &mut bool, text: egui::RichText) -> bool {
    let l = ui.add(
        egui::Label::new(text)
            .sense(Sense::click())
            .selectable(false),
    );
    if l.clicked() {
        *on = !*on;
    }
    l.clicked()
}

/// Screen-reader name for a built-in egui control (combo box, slider, text field) whose visible
/// label is a separate text next to it.
pub fn name(resp: &Response, name: &str) {
    if name.is_empty() {
        return;
    }
    resp.ctx
        .accesskit_node_builder(resp.id, |n| n.set_label(name.to_owned()));
}

/// Name of the settings row being drawn (`set_row_label`), for `name`.
pub fn row_label(ui: &Ui) -> String {
    ui.ctx()
        .data(|d| d.get_temp::<String>(Id::unique("phosframe-row-label")))
        .unwrap_or_default()
}

/// Widgets drawn while this is on are clickable but not in the Tab order (the title bar).
pub fn set_no_focus(ui: &Ui, on: bool) {
    let id = Id::unique("phosframe-no-focus");
    ui.ctx().data_mut(|d| {
        if on {
            d.insert_temp(id, true);
        } else {
            d.remove::<bool>(id);
        }
    });
}

/// Click sense of a button: focusable, unless `set_no_focus` is on.
pub fn click_sense(ui: &Ui) -> Sense {
    let off = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(Id::unique("phosframe-no-focus")))
        .unwrap_or(false);
    if off { Sense::CLICK } else { Sense::click() }
}

/// Name for the next unnamed switch: set by a settings row whose label is drawn separately.
pub fn set_row_label(ui: &Ui, label: Option<&str>) {
    let id = Id::unique("phosframe-row-label");
    ui.ctx().data_mut(|d| match label {
        Some(l) => {
            d.insert_temp(id, l.to_owned());
        }
        None => {
            d.remove::<String>(id);
        }
    });
}

/// Toggle switch with a name for screen readers (the label shown next to it).
pub fn toggle_named(ui: &mut Ui, p: &Palette, anim: &Anim, on: &mut bool, name: &str) -> Response {
    let row_label = if name.is_empty() {
        ui.ctx()
            .data(|d| d.get_temp::<String>(Id::unique("phosframe-row-label")))
    } else {
        None
    };
    let name = row_label.as_deref().unwrap_or(name);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, state, name));
    focus_ring(ui, &resp, p);
    let t = anim.t(ui.ctx(), resp.id, *on, 0.15);
    let painter = ui.painter();
    let track = lerp_color(p.bg2, p.accent.gamma_multiply(0.35), t);
    painter.rect(
        rect,
        CornerRadius::same(10),
        track,
        Stroke::new(1.0, lerp_color(p.border_strong, p.accent, t)),
        StrokeKind::Inside,
    );
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    let knob = lerp_color(p.text2, p.accent, t);
    if t > 0.5 {
        glow_rect(
            painter,
            Rect::from_center_size(pos2(x, rect.center().y), vec2(12.0, 12.0)),
            6,
            p.glow,
            t,
        );
    }
    painter.circle_filled(pos2(x, rect.center().y), 6.5, knob);
    resp
}

// ---------------------------------------------------------------- CRT overlay

/// Marks a picture area (editor canvas, step pictures) that the CRT scanlines must leave alone
/// this frame: the picture is shown as it is.
pub fn crt_hole(ctx: &egui::Context, rect: Rect) {
    if rect.is_positive() {
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<Rect>>(Id::unique("phosframe-crt-holes"))
                .push(rect)
        });
    }
}

/// Forgets this frame's `crt_hole` marks (when no CRT overlay is drawn).
pub fn crt_clear_holes(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<Vec<Rect>>(Id::unique("phosframe-crt-holes")));
}

/// The x ranges of a scanline at `y` that lie outside every hole.
fn scan_spans(left: f32, right: f32, y: f32, holes: &[Rect]) -> Vec<(f32, f32)> {
    let mut spans = vec![(left, right)];
    for h in holes.iter().filter(|h| h.top() <= y && y <= h.bottom()) {
        spans = spans
            .into_iter()
            .flat_map(|(a, b)| {
                let mut out = Vec::with_capacity(2);
                if h.left() > a {
                    out.push((a, b.min(h.left())));
                }
                if h.right() < b {
                    out.push((a.max(h.right()), b));
                }
                out.into_iter().filter(|(a, b)| b > a)
            })
            .collect();
    }
    spans
}

/// Static CRT look: scanlines + vignette. (The rolling refresh band was removed on user request.)
/// Areas marked with `crt_hole` this frame get no scanlines.
pub fn crt_overlay(ctx: &egui::Context, _p: &Palette, intensity: f32) {
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("crt")));
    let rect = ctx.content_rect();
    let holes: Vec<Rect> = ctx.data_mut(|d| {
        std::mem::take(d.get_temp_mut_or_default::<Vec<Rect>>(Id::unique("phosframe-crt-holes")))
    });
    let a = (intensity * 48.0) as u8;
    let line_col = Color32::from_black_alpha(a);
    let mut y = rect.top();
    while y < rect.bottom() {
        for (x0, x1) in scan_spans(rect.left(), rect.right(), y, &holes) {
            painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, line_col));
        }
        y += 3.0;
    }
    // vignette edges
    let v = Color32::from_black_alpha((intensity * 40.0) as u8);
    for i in 0..6 {
        let w = 6.0 + i as f32 * 6.0;
        painter.rect_stroke(
            rect.shrink(i as f32 * 3.0),
            CornerRadius::ZERO,
            Stroke::new(w * 0.15, v.gamma_multiply(1.0 - i as f32 / 6.0)),
            StrokeKind::Inside,
        );
    }
}

pub fn section_title(ui: &mut Ui, p: &Palette, title: &str, sub: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .font(theme::bold(22.0))
            .color(p.text),
    );
    if let Some(s) = sub {
        ui.label(egui::RichText::new(s).color(p.text2));
    }
    ui.add_space(theme::space::M);
}

/// Empty page or list: the page's icon, a title, one sentence and at most one main button.
/// Returns true when the button was clicked.
#[allow(clippy::too_many_arguments)]
pub fn empty_state(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    icon: Icon,
    title: &str,
    text: &str,
    action: Option<(Icon, &str)>,
) -> bool {
    let actions: Vec<(BtnKind, Icon, &str)> = action
        .map(|(i, l)| (BtnKind::Primary, i, l))
        .into_iter()
        .collect();
    empty_state_actions(ui, p, anim, icon, title, text, &actions).is_some()
}

/// `empty_state` with several next steps (one under the other); returns the clicked one.
pub fn empty_state_actions(
    ui: &mut Ui,
    p: &Palette,
    anim: &Anim,
    icon: Icon,
    title: &str,
    text: &str,
    actions: &[(BtnKind, Icon, &str)],
) -> Option<usize> {
    let mut clicked = None;
    ui.vertical_centered(|ui| {
        ui.add_space(theme::space::L);
        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
        paint_icon(ui.painter(), r, icon, p.accent_dim);
        ui.add_space(theme::space::S);
        ui.label(egui::RichText::new(title).font(sans(16.0)).color(p.text));
        ui.label(egui::RichText::new(text).color(p.text2));
        ui.add_space(theme::space::M);
        for (n, (kind, i, label)) in actions.iter().enumerate() {
            if n > 0 {
                ui.add_space(theme::space::S);
            }
            if button(ui, p, anim, *kind, Some(*i), label, true).clicked() {
                clicked = Some(n);
            }
        }
        ui.add_space(theme::space::L);
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_pixel_icons_emit_one_solid_quad_per_lit_cell() {
        for ppp in [1.0, 1.25, 1.5] {
            let ctx = egui::Context::default();
            let mut input = egui::RawInput::default();
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(ppp);
            let mut out = ctx.run_ui(input, |ui| {
                for size in [22.0, 24.0, 26.0, 32.0] {
                    let rect =
                        Rect::from_center_size(pos2(40.0, 40.0), egui::Vec2::splat(size / 2.0));
                    for icon in Icon::ALL {
                        paint_pixel_icon(ui.painter(), rect, icon, Color32::GREEN);
                    }
                }
            });
            out.textures_delta.clear();
            let meshes: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh),
                    _ => None,
                })
                .collect();
            assert_eq!(meshes.len(), Icon::ALL.len() * 4);
            for (mesh, icon) in meshes.iter().zip(Icon::ALL.into_iter().cycle()) {
                let lit = crate::pixel_icons::bitmap(icon)
                    .iter()
                    .flat_map(|row| row.bytes())
                    .filter(|b| *b == b'#')
                    .count();
                assert!(lit > 0);
                assert_eq!(mesh.vertices.len(), 4 * lit);
                for q in mesh.vertices.as_chunks::<4>().0 {
                    let bounds = Rect::from_points(&q.map(|v| v.pos));
                    assert!(bounds.width() * ppp >= 0.99 && bounds.height() * ppp >= 0.99);
                }
            }
        }
    }

    #[test]
    fn scanlines_skip_picture_areas() {
        let hole = Rect::from_min_max(pos2(100.0, 50.0), pos2(300.0, 200.0));
        // a line through the hole is split around it
        assert_eq!(
            scan_spans(0.0, 400.0, 100.0, &[hole]),
            vec![(0.0, 100.0), (300.0, 400.0)]
        );
        // a line above it is whole
        assert_eq!(scan_spans(0.0, 400.0, 10.0, &[hole]), vec![(0.0, 400.0)]);
        // a hole covering the whole width leaves nothing
        let wide = Rect::from_min_max(pos2(-10.0, 0.0), pos2(500.0, 300.0));
        assert!(scan_spans(0.0, 400.0, 100.0, &[wide]).is_empty());
    }
}
