//! Phosframe document model (egui-free): annotation objects in image-pixel coordinates,
//! the raster renderer used for export, and the `.phosframe` project format.

pub mod export;
pub mod ops;
pub mod picture;
pub mod project;
pub mod render;

use ecolor::Color32;
use emath::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Arrow(Pos2, Pos2),
    Line(Pos2, Pos2),
    Rect(Rect),
    Ellipse(Rect),
    Text(Pos2, String),
    Step(Pos2),
    Highlight(Rect),
    Pixelate(Rect),
    Blur(Rect),
    /// Final redaction: solid fill that replaces the pixels on export (never reversible in the output).
    Redact(Rect),
    /// Speech bubble: body rectangle, tail tip, text.
    Callout(Rect, Pos2, String),
    /// Enlarges the content of `Rect` 2× in a circle centred on it.
    Magnify(Rect),
    /// Symbol stamp (✔ ✖ ★ …) centred at a point.
    Stamp(Pos2, String),
    /// A picture placed on the canvas (pasted image, combined capture, captured mouse pointer).
    Image(Rect, Bitmap),
    /// Solid fill in the object colour (covers recognised text before it is retyped).
    Fill(Rect),
    /// Text without background box; height in pixels.
    Label(Pos2, String, f32),
    /// Freehand stroke.
    Pen(Vec<Pos2>),
    /// Curved arrow: start, control point (quadratic Bézier), end (with the head).
    Curve(Pos2, Pos2, Pos2),
    /// Counter badge with letters (style 1: A, B, C …) or Roman numerals (style 2: I, II, III …).
    Counter(Pos2, u8),
}

/// Embedded bitmap; stored in project files as base64 PNG.
#[derive(Clone, Debug)]
pub struct Bitmap(pub std::sync::Arc<image::RgbaImage>);

impl PartialEq for Bitmap {
    fn eq(&self, o: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &o.0) || *self.0 == *o.0
    }
}

impl Serialize for Bitmap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use base64::Engine;
        let mut png = vec![];
        image::DynamicImage::ImageRgba8((*self.0).clone())
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(serde::ser::Error::custom)?;
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(png))
    }
}

thread_local! {
    /// Decoded bytes the pictures of the project being loaded may still use (`None`: no project
    /// is being loaded; each picture then only has the limits of [`project::decode_image`]).
    pub(crate) static OBJECT_BUDGET: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

impl<'de> Deserialize<'de> for Bitmap {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use base64::Engine;
        let s = String::deserialize(d)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(s)
            .map_err(serde::de::Error::custom)?;
        // While a project is loaded, all its pictures share one budget of decoded bytes.
        if let Some(left) = OBJECT_BUDGET.get() {
            let (w, h) = image::ImageReader::with_format(
                std::io::Cursor::new(&bytes),
                image::ImageFormat::Png,
            )
            .into_dimensions()
            .map_err(serde::de::Error::custom)?;
            let need = u64::from(w) * u64::from(h) * 4;
            if need > left {
                return Err(serde::de::Error::custom(
                    "the project's pictures are too large",
                ));
            }
            OBJECT_BUDGET.set(Some(left - need));
        }
        // same limits as every other picture read from a file
        let img = crate::project::decode_image(&bytes, Some(image::ImageFormat::Png))
            .map_err(serde::de::Error::custom)?;
        Ok(Bitmap(std::sync::Arc::new(img.to_rgba8())))
    }
}

/// Whole-image effects applied after the objects (export only).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub border_width: f32,
    pub border_color: Color32,
    pub shadow: bool,
    pub torn_edge: TornEdge,
    /// Extra padding around the picture, filled with `background` (transparent if alpha = 0).
    pub padding: u32,
    pub background: Color32,
    /// Rounded corners of the picture (pixels).
    pub corner_radius: f32,
    /// Output aspect ratio: 0 = as is, 1 = 16:9, 2 = 1:1 (extra background is added).
    pub aspect: u8,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            border_width: 0.0,
            border_color: Color32::from_rgb(0x33, 0xFF, 0x66),
            shadow: false,
            torn_edge: TornEdge::None,
            padding: 0,
            background: Color32::TRANSPARENT,
            corner_radius: 0.0,
            aspect: 0,
        }
    }
}

impl Effects {
    /// Brings values read from a file into the ranges the editor offers (padding 0–400, corner
    /// radius 0–80, border 0–40, aspect 0–2). A damaged or hand-made project could otherwise ask
    /// the export for a canvas far larger than the picture.
    pub fn sanitized(mut self) -> Self {
        let fit = |v: f32, max: f32| {
            if v.is_finite() {
                v.clamp(0.0, max)
            } else {
                0.0
            }
        };
        self.border_width = fit(self.border_width, 40.0);
        self.corner_radius = fit(self.corner_radius, 80.0);
        self.padding = self.padding.min(400);
        if self.aspect > 2 {
            self.aspect = 0;
        }
        self
    }

    pub fn is_none(&self) -> bool {
        *self == Effects::default()
            || (self.border_width <= 0.0
                && !self.shadow
                && self.torn_edge == TornEdge::None
                && self.padding == 0
                && self.corner_radius <= 0.0
                && self.aspect == 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TornEdge {
    #[default]
    None,
    Bottom,
    Right,
    BottomRight,
    All,
}

pub const STAMPS: &[&str] = &["✔", "✖", "★", "!", "?", "➜", "♥", "⚠", "ℹ", "☺"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Obj {
    pub kind: Kind,
    pub color: Color32,
    pub width: f32,
    /// Objects with the same group id are selected and moved together.
    #[serde(default)]
    pub group: Option<u32>,
}

impl Obj {
    pub fn bounds(&self) -> Rect {
        match &self.kind {
            Kind::Arrow(a, b) | Kind::Line(a, b) => {
                Rect::from_two_pos(*a, *b).expand(self.width * 2.0 + 6.0)
            }
            Kind::Rect(r)
            | Kind::Ellipse(r)
            | Kind::Highlight(r)
            | Kind::Pixelate(r)
            | Kind::Blur(r)
            | Kind::Redact(r) => r.expand(self.width + 4.0),
            Kind::Text(p, s) => Rect::from_min_size(
                *p,
                vec2(
                    s.chars().count().max(1) as f32 * self.text_size() * 0.6 + 20.0,
                    self.text_size() * 1.4 + 12.0,
                ),
            ),
            Kind::Step(p) => {
                Rect::from_center_size(*p, Vec2::splat(self.step_radius() * 2.0 + 4.0))
            }
            Kind::Callout(r, tail, _) => r
                .union(Rect::from_min_max(*tail, *tail))
                .expand(self.width + 4.0),
            Kind::Magnify(r) => Rect::from_center_size(
                r.center(),
                Vec2::splat(r.width().max(r.height()) * 2.0 + 8.0),
            ),
            Kind::Stamp(p, _) => Rect::from_center_size(*p, Vec2::splat(self.stamp_size() + 4.0)),
            Kind::Image(r, _) | Kind::Fill(r) => *r,
            Kind::Label(p, s, size) => Rect::from_min_size(
                *p,
                vec2(s.chars().count().max(1) as f32 * size * 0.55, size * 1.3),
            ),
            Kind::Pen(pts) => pts
                .iter()
                .fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_max(*p, *p)))
                .expand(self.width + 4.0),
            Kind::Curve(a, c, b) => Rect::from_two_pos(*a, *b)
                .union(Rect::from_min_max(*c, *c))
                .expand(self.width * 2.0 + 8.0),
            Kind::Counter(p, _) => {
                Rect::from_center_size(*p, Vec2::splat(self.step_radius() * 2.0 + 4.0))
            }
        }
    }

    pub fn stamp_size(&self) -> f32 {
        28.0 + self.width * 6.0
    }

    pub fn text_size(&self) -> f32 {
        10.0 + self.width * 4.0
    }

    pub fn step_radius(&self) -> f32 {
        12.0 + self.width * 3.0
    }

    pub fn translate(&mut self, d: Vec2) {
        match &mut self.kind {
            Kind::Arrow(a, b) | Kind::Line(a, b) => {
                *a += d;
                *b += d;
            }
            Kind::Rect(r)
            | Kind::Ellipse(r)
            | Kind::Highlight(r)
            | Kind::Pixelate(r)
            | Kind::Blur(r)
            | Kind::Redact(r) => *r = r.translate(d),
            Kind::Text(p, _) | Kind::Step(p) | Kind::Stamp(p, _) => *p += d,
            Kind::Callout(r, tail, _) => {
                *r = r.translate(d);
                *tail += d;
            }
            Kind::Magnify(r) | Kind::Image(r, _) | Kind::Fill(r) => *r = r.translate(d),
            Kind::Label(p, _, _) | Kind::Counter(p, _) => *p += d,
            Kind::Pen(pts) => pts.iter_mut().for_each(|p| *p += d),
            Kind::Curve(a, c, b) => {
                *a += d;
                *c += d;
                *b += d;
            }
        }
    }

    pub fn label_key(&self) -> &'static str {
        match self.kind {
            Kind::Arrow(..) => "obj-arrow",
            Kind::Line(..) => "obj-line",
            Kind::Rect(_) => "obj-rect",
            Kind::Ellipse(_) => "obj-ellipse",
            Kind::Text(..) => "obj-text",
            Kind::Step(_) => "obj-step",
            Kind::Highlight(_) => "obj-highlight",
            Kind::Pixelate(_) => "obj-pixelate",
            Kind::Blur(_) => "obj-blur",
            Kind::Redact(_) => "obj-redact",
            Kind::Callout(..) => "obj-callout",
            Kind::Magnify(_) => "obj-magnify",
            Kind::Stamp(..) => "obj-stamp",
            Kind::Image(..) => "obj-image",
            Kind::Fill(_) => "obj-fill",
            Kind::Label(..) => "obj-text",
            Kind::Pen(_) => "obj-pen",
            Kind::Curve(..) => "obj-curve",
            Kind::Counter(..) => "obj-counter",
        }
    }
}

/// 1-based number of the step marker at `idx` (steps renumber automatically when one is deleted).
pub fn step_number(objs: &[Obj], idx: usize) -> usize {
    objs[..=idx]
        .iter()
        .filter(|o| matches!(o.kind, Kind::Step(_)))
        .count()
}

/// Label of the counter at `idx`: letters (style 1) or Roman numerals (style 2), counted per style.
pub fn counter_label(objs: &[Obj], idx: usize) -> String {
    let Kind::Counter(_, style) = objs[idx].kind else {
        return String::new();
    };
    let n = objs[..=idx]
        .iter()
        .filter(|o| matches!(o.kind, Kind::Counter(_, s) if s == style))
        .count();
    if style == 2 { roman(n) } else { letters(n) }
}

/// 1 → A, 26 → Z, 27 → AA …
pub fn letters(mut n: usize) -> String {
    let mut s = vec![];
    while n > 0 {
        n -= 1;
        s.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

pub fn roman(mut n: usize) -> String {
    let mut s = String::new();
    for (v, r) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// Point of the quadratic Bézier a–c–b at t.
pub fn bezier(a: Pos2, c: Pos2, b: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    pos2(
        u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
        u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
    )
}

pub fn luminance(c: Color32) -> f32 {
    (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
}

#[cfg(test)]
mod counter_tests {
    use super::*;

    #[test]
    fn letters_and_roman_numerals() {
        assert_eq!([1, 2, 26, 27, 28].map(letters), ["A", "B", "Z", "AA", "AB"]);
        assert_eq!(
            [1, 4, 9, 14, 40, 1994].map(roman),
            ["I", "IV", "IX", "XIV", "XL", "MCMXCIV"]
        );
        let o = |k| Obj {
            kind: k,
            color: Color32::RED,
            width: 2.0,
            group: None,
        };
        let objs = vec![
            o(Kind::Counter(Pos2::ZERO, 1)),
            o(Kind::Counter(Pos2::ZERO, 2)),
            o(Kind::Step(Pos2::ZERO)),
            o(Kind::Counter(Pos2::ZERO, 1)),
        ];
        assert_eq!(counter_label(&objs, 3), "B");
        assert_eq!(counter_label(&objs, 1), "I");
        assert_eq!(
            bezier(pos2(0.0, 0.0), pos2(5.0, 10.0), pos2(10.0, 0.0), 0.5),
            pos2(5.0, 5.0)
        );
    }
}
