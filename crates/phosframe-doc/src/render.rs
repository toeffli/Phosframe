//! Raster renderer: burns the annotation objects into the bitmap (export, clipboard, flatten).
//! Objects are applied in z-order; pixel effects (pixelate, blur, redaction) see everything below them.

use crate::{Effects, Kind, Obj, TornEdge, counter_label, luminance, step_number};
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use ecolor::Color32;
use emath::{Pos2, Rect};
use image::RgbaImage;
use std::sync::OnceLock;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub struct Fonts {
    pub regular: FontArc,
    pub bold: FontArc,
    pub symbol: FontArc,
}

/// Segoe UI from Windows (the editor's UI font) so exports match the screen; bundled fallback otherwise.
pub fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| {
        let load = |file: &str| {
            std::fs::read(std::path::Path::new(r"C:\Windows\Fonts").join(file))
                .ok()
                .and_then(|b| FontArc::try_from_vec(b).ok())
        };
        let fallback =
            || FontArc::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).expect("bundled font");
        let regular = load("segoeui.ttf").unwrap_or_else(fallback);
        let bold = load("seguisb.ttf").unwrap_or_else(|| regular.clone());
        let symbol = load("seguisym.ttf").unwrap_or_else(|| regular.clone());
        Fonts {
            regular,
            bold,
            symbol,
        }
    })
}

fn to_pixmap(img: &RgbaImage) -> Pixmap {
    let mut pm = Pixmap::new(img.width().max(1), img.height().max(1)).expect("non-empty image");
    for (dst, src) in pm
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(img.as_raw().as_chunks::<4>().0)
    {
        let a = src[3] as u32;
        dst[0] = (src[0] as u32 * a / 255) as u8;
        dst[1] = (src[1] as u32 * a / 255) as u8;
        dst[2] = (src[2] as u32 * a / 255) as u8;
        dst[3] = src[3];
    }
    pm
}

fn to_image(pm: &Pixmap) -> RgbaImage {
    let mut out = RgbaImage::new(pm.width(), pm.height());
    for (dst, src) in out
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pm.data().as_chunks::<4>().0)
    {
        let a = src[3] as u32;
        let un = |c: u8| (c as u32 * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        *dst = [un(src[0]), un(src[1]), un(src[2]), src[3]];
    }
    out
}

fn paint(c: Color32, alpha: Option<u8>) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.r(), c.g(), c.b(), alpha.unwrap_or(c.a()));
    p.anti_alias = true;
    p
}

fn stroke(width: f32) -> Stroke {
    Stroke {
        width: width.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn sk_rect(r: Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y)
}

/// Integer pixel box covering `r` (outward rounding), clamped to the image.
fn pixel_box(r: Rect, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = r.min.x.floor().max(0.0) as u32;
    let y0 = r.min.y.floor().max(0.0) as u32;
    let x1 = (r.max.x.ceil().max(0.0) as u32).min(w);
    let y1 = (r.max.y.ceil().max(0.0) as u32).min(h);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

fn rounded_rect(r: Rect, rad: f32) -> Option<tiny_skia::Path> {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let (l, t, rr, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(rr - rad, t);
    pb.quad_to(rr, t, rr, t + rad);
    pb.line_to(rr, b - rad);
    pb.quad_to(rr, b, rr - rad, b);
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    pb.line_to(l, t + rad);
    pb.quad_to(l, t, l + rad, t);
    pb.close();
    pb.finish()
}

/// Premultiplied "source over" of a coverage mask pixel.
fn blend(pm: &mut Pixmap, x: i32, y: i32, c: Color32, coverage: f32) {
    if x < 0 || y < 0 || x >= pm.width() as i32 || y >= pm.height() as i32 || coverage <= 0.0 {
        return;
    }
    let i = (y as usize * pm.width() as usize + x as usize) * 4;
    let a = (coverage.min(1.0) * c.a() as f32 / 255.0).clamp(0.0, 1.0);
    let d = &mut pm.data_mut()[i..i + 4];
    for (k, s) in [c.r(), c.g(), c.b()].into_iter().enumerate() {
        d[k] = (s as f32 * a + d[k] as f32 * (1.0 - a)).round() as u8;
    }
    d[3] = (255.0 * a + d[3] as f32 * (1.0 - a)).round() as u8;
}

/// Width of a single line of text.
pub fn text_width(font: &FontArc, size: f32, text: &str) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let mut w = 0.0;
    let mut prev = None;
    for ch in text.chars() {
        let id = sf.glyph_id(ch);
        if let Some(p) = prev {
            w += sf.kern(p, id);
        }
        w += sf.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Draws one line of text with its top-left at `pos`.
fn draw_text(pm: &mut Pixmap, font: &FontArc, size: f32, pos: Pos2, text: &str, color: Color32) {
    let sf = font.as_scaled(PxScale::from(size));
    let mut x = pos.x;
    let baseline = pos.y + sf.ascent();
    let mut prev = None;
    for ch in text.chars() {
        let id = sf.glyph_id(ch);
        if let Some(p) = prev {
            x += sf.kern(p, id);
        }
        let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, baseline));
        if let Some(outlined) = font.outline_glyph(g) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                blend(
                    pm,
                    bb.min.x as i32 + gx as i32,
                    bb.min.y as i32 + gy as i32,
                    color,
                    cov,
                )
            });
        }
        x += sf.h_advance(id);
        prev = Some(id);
    }
}

fn pixelate(pm: &mut Pixmap, r: Rect, block: u32) {
    let (w, h) = (pm.width(), pm.height());
    let Some((x0, y0, x1, y1)) = pixel_box(r, w, h) else {
        return;
    };
    let stride = w as usize * 4;
    let mut by = y0;
    while by < y1 {
        let bh = block.min(y1 - by);
        let mut bx = x0;
        while bx < x1 {
            let bw = block.min(x1 - bx);
            let mut sum = [0u64; 4];
            for y in by..by + bh {
                for x in bx..bx + bw {
                    let i = y as usize * stride + x as usize * 4;
                    for (k, s) in sum.iter_mut().enumerate() {
                        *s += pm.data()[i + k] as u64;
                    }
                }
            }
            let n = (bw * bh) as u64;
            let avg = sum.map(|s| (s / n) as u8);
            for y in by..by + bh {
                for x in bx..bx + bw {
                    let i = y as usize * stride + x as usize * 4;
                    pm.data_mut()[i..i + 4].copy_from_slice(&avg);
                }
            }
            bx += block;
        }
        by += block;
    }
}

fn blur(pm: &mut Pixmap, r: Rect, sigma: f32) {
    let (w, h) = (pm.width(), pm.height());
    let Some((x0, y0, x1, y1)) = pixel_box(r, w, h) else {
        return;
    };
    let (rw, rh) = (x1 - x0, y1 - y0);
    let stride = w as usize * 4;
    let mut region = RgbaImage::new(rw, rh);
    for y in 0..rh {
        let s = (y0 + y) as usize * stride + x0 as usize * 4;
        let d = y as usize * rw as usize * 4;
        region.as_mut()[d..d + rw as usize * 4].copy_from_slice(&pm.data()[s..s + rw as usize * 4]);
    }
    let blurred = image::imageops::fast_blur(&region, sigma);
    for y in 0..rh {
        let d = (y0 + y) as usize * stride + x0 as usize * 4;
        let s = y as usize * rw as usize * 4;
        pm.data_mut()[d..d + rw as usize * 4]
            .copy_from_slice(&blurred.as_raw()[s..s + rw as usize * 4]);
    }
}

/// Solid, opaque fill of whole pixels: the original pixel values are gone from the result.
fn redact(pm: &mut Pixmap, r: Rect, c: Color32) {
    let (w, h) = (pm.width(), pm.height());
    let Some((x0, y0, x1, y1)) = pixel_box(r, w, h) else {
        return;
    };
    let stride = w as usize * 4;
    let px = [c.r(), c.g(), c.b(), 255];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y as usize * stride + x as usize * 4;
            pm.data_mut()[i..i + 4].copy_from_slice(&px);
        }
    }
}

fn draw_obj(pm: &mut Pixmap, objs: &[Obj], idx: usize, f: &Fonts) {
    let o = &objs[idx];
    let id = Transform::identity();
    match &o.kind {
        Kind::Arrow(a, b) => {
            let dir = (*b - *a).normalized();
            let head = (o.width * 4.0).max(10.0);
            let base = *b - dir * head;
            let n = emath::vec2(-dir.y, dir.x) * head * 0.55;
            let mut pb = PathBuilder::new();
            pb.move_to(a.x, a.y);
            pb.line_to(base.x, base.y);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint(o.color, None), &stroke(o.width), id, None);
            }
            let mut tri = PathBuilder::new();
            tri.move_to(b.x, b.y);
            tri.line_to(base.x + n.x, base.y + n.y);
            tri.line_to(base.x - n.x, base.y - n.y);
            tri.close();
            if let Some(path) = tri.finish() {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
            }
        }
        Kind::Pen(pts) => {
            let mut pb = PathBuilder::new();
            if let Some(p0) = pts.first() {
                pb.move_to(p0.x, p0.y);
                for p in &pts[1..] {
                    pb.line_to(p.x, p.y);
                }
            }
            if let Some(path) = pb.finish() {
                let st = Stroke {
                    width: o.width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &paint(o.color, None), &st, id, None);
            }
        }
        Kind::Curve(a, c, b) => {
            let head = (o.width * 4.0).max(10.0);
            let dir = (*b - *c).normalized();
            let base = *b - dir * head;
            let n = emath::vec2(-dir.y, dir.x) * head * 0.55;
            let mut pb = PathBuilder::new();
            pb.move_to(a.x, a.y);
            pb.quad_to(c.x, c.y, base.x, base.y);
            if let Some(path) = pb.finish() {
                let st = Stroke {
                    width: o.width,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &paint(o.color, None), &st, id, None);
            }
            let mut tri = PathBuilder::new();
            tri.move_to(b.x, b.y);
            tri.line_to(base.x + n.x, base.y + n.y);
            tri.line_to(base.x - n.x, base.y - n.y);
            tri.close();
            if let Some(path) = tri.finish() {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
            }
        }
        Kind::Line(a, b) => {
            let mut pb = PathBuilder::new();
            pb.move_to(a.x, a.y);
            pb.line_to(b.x, b.y);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint(o.color, None), &stroke(o.width), id, None);
            }
        }
        Kind::Rect(r) => {
            if let Some(path) = rounded_rect(*r, 2.0) {
                pm.stroke_path(&path, &paint(o.color, None), &stroke(o.width), id, None);
            }
        }
        Kind::Ellipse(r) => {
            if let Some(path) = sk_rect(*r).and_then(PathBuilder::from_oval) {
                pm.stroke_path(&path, &paint(o.color, None), &stroke(o.width), id, None);
            }
        }
        Kind::Highlight(r) => {
            if let Some(rr) = sk_rect(*r) {
                pm.fill_rect(rr, &paint(o.color, Some(80)), id, None);
            }
        }
        Kind::Pixelate(r) => pixelate(pm, *r, 12),
        Kind::Blur(r) => blur(pm, *r, 8.0 + o.width),
        Kind::Redact(r) => redact(pm, *r, Color32::BLACK),
        Kind::Text(p, s) => {
            let size = o.text_size();
            let pad = emath::vec2(8.0, 4.0);
            let line_h = size * 1.25;
            let lines: Vec<&str> = s.split('\n').collect();
            let w = lines
                .iter()
                .map(|l| text_width(&f.regular, size, l))
                .fold(0.0, f32::max);
            let bg =
                Rect::from_min_size(*p, emath::vec2(w, line_h * lines.len() as f32) + pad * 2.0);
            if let Some(path) = rounded_rect(bg, 4.0) {
                pm.fill_path(
                    &path,
                    &paint(Color32::BLACK, Some(170)),
                    FillRule::Winding,
                    id,
                    None,
                );
                let border =
                    Color32::from_rgba_unmultiplied(o.color.r(), o.color.g(), o.color.b(), 153);
                pm.stroke_path(&path, &paint(border, None), &stroke(1.0), id, None);
            }
            for (i, l) in lines.iter().enumerate() {
                draw_text(
                    pm,
                    &f.regular,
                    size,
                    *p + pad + emath::vec2(0.0, line_h * i as f32),
                    l,
                    o.color,
                );
            }
        }
        Kind::Callout(r, tail, s) => {
            // tail: a triangle from the side facing the tip
            let c = r.center();
            let d = *tail - c;
            let base_w = (r.width().min(r.height()) * 0.35).clamp(8.0, 40.0);
            let (b1, b2) = if d.x.abs() * r.height() > d.y.abs() * r.width() {
                let x = if d.x > 0.0 {
                    r.max.x - 1.0
                } else {
                    r.min.x + 1.0
                };
                (
                    Pos2::new(x, c.y - base_w / 2.0),
                    Pos2::new(x, c.y + base_w / 2.0),
                )
            } else {
                let y = if d.y > 0.0 {
                    r.max.y - 1.0
                } else {
                    r.min.y + 1.0
                };
                (
                    Pos2::new(c.x - base_w / 2.0, y),
                    Pos2::new(c.x + base_w / 2.0, y),
                )
            };
            let mut pb = PathBuilder::new();
            pb.move_to(b1.x, b1.y);
            pb.line_to(tail.x, tail.y);
            pb.line_to(b2.x, b2.y);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
            }
            if let Some(path) = rounded_rect(*r, 10.0) {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
            }
            let fg = if luminance(o.color) > 0.55 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let size = o.text_size();
            let line_h = size * 1.25;
            for (i, l) in s.split('\n').enumerate() {
                draw_text(
                    pm,
                    &f.regular,
                    size,
                    r.min + emath::vec2(10.0, 8.0 + line_h * i as f32),
                    l,
                    fg,
                );
            }
        }
        Kind::Magnify(r) => {
            let c = r.center();
            let rad = r.width().max(r.height());
            let src = pm.clone();
            let (w, h) = (pm.width() as i32, pm.height() as i32);
            let x0 = (c.x - rad).floor() as i32;
            let y0 = (c.y - rad).floor() as i32;
            for y in y0.max(0)..((c.y + rad).ceil() as i32).min(h) {
                for x in x0.max(0)..((c.x + rad).ceil() as i32).min(w) {
                    let (dx, dy) = (x as f32 + 0.5 - c.x, y as f32 + 0.5 - c.y);
                    if dx * dx + dy * dy > rad * rad {
                        continue;
                    }
                    let sx = (c.x + dx / 2.0).floor().clamp(0.0, (w - 1) as f32) as usize;
                    let sy = (c.y + dy / 2.0).floor().clamp(0.0, (h - 1) as f32) as usize;
                    let si = (sy * w as usize + sx) * 4;
                    let di = (y as usize * w as usize + x as usize) * 4;
                    let px: [u8; 4] = src.data()[si..si + 4].try_into().unwrap_or([0; 4]);
                    pm.data_mut()[di..di + 4].copy_from_slice(&px);
                }
            }
            if let Some(path) = PathBuilder::from_circle(c.x, c.y, rad) {
                pm.stroke_path(&path, &paint(o.color, None), &stroke(o.width), id, None);
            }
        }
        Kind::Stamp(c, sym) => {
            let s = o.stamp_size();
            let r = Rect::from_center_size(*c, emath::vec2(s, s));
            if let Some(path) = rounded_rect(r.translate(emath::vec2(0.0, 2.0)), s * 0.22) {
                pm.fill_path(
                    &path,
                    &paint(Color32::BLACK, Some(80)),
                    FillRule::Winding,
                    id,
                    None,
                );
            }
            if let Some(path) = rounded_rect(r, s * 0.22) {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
            }
            let fg = if luminance(o.color) > 0.55 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let size = s * 0.62;
            let tw = text_width(&f.symbol, size, sym);
            let sf = f.symbol.as_scaled(PxScale::from(size));
            let th = sf.ascent() - sf.descent();
            draw_text(
                pm,
                &f.symbol,
                size,
                Pos2::new(c.x - tw / 2.0, c.y - th / 2.0),
                sym,
                fg,
            );
        }
        Kind::Fill(r) => {
            if let Some((x0, y0, x1, y1)) = pixel_box(*r, pm.width(), pm.height()) {
                let w = pm.width() as usize;
                let px = {
                    let c = o.color.to_array();
                    let a = c[3] as u32;
                    [
                        (c[0] as u32 * a / 255) as u8,
                        (c[1] as u32 * a / 255) as u8,
                        (c[2] as u32 * a / 255) as u8,
                        c[3],
                    ]
                };
                for y in y0..y1 {
                    for x in x0..x1 {
                        let i = (y as usize * w + x as usize) * 4;
                        pm.data_mut()[i..i + 4].copy_from_slice(&px);
                    }
                }
            }
        }
        Kind::Label(pt, s, size) => {
            for (i, l) in s.split('\n').enumerate() {
                draw_text(
                    pm,
                    &f.regular,
                    *size,
                    *pt + emath::vec2(0.0, size * 1.25 * i as f32),
                    l,
                    o.color,
                );
            }
        }
        Kind::Image(r, bmp) => {
            let src = to_pixmap(&bmp.0);
            let (sw, sh) = (src.width() as f32, src.height() as f32);
            if r.width() > 0.5 && r.height() > 0.5 {
                let t = Transform::from_row(
                    r.width() / sw,
                    0.0,
                    0.0,
                    r.height() / sh,
                    r.min.x,
                    r.min.y,
                );
                let pp = tiny_skia::PixmapPaint {
                    quality: tiny_skia::FilterQuality::Bicubic,
                    ..Default::default()
                };
                pm.draw_pixmap(0, 0, src.as_ref(), &pp, t, None);
            }
        }
        Kind::Step(c) | Kind::Counter(c, _) => {
            let r = o.step_radius();
            let circle = |cx: f32, cy: f32, rad: f32| PathBuilder::from_circle(cx, cy, rad);
            if let Some(path) = circle(c.x, c.y + 2.0, r) {
                pm.fill_path(
                    &path,
                    &paint(Color32::BLACK, Some(90)),
                    FillRule::Winding,
                    id,
                    None,
                );
            }
            if let Some(path) = circle(c.x, c.y, r) {
                pm.fill_path(&path, &paint(o.color, None), FillRule::Winding, id, None);
                pm.stroke_path(
                    &path,
                    &paint(Color32::WHITE, Some(217)),
                    &stroke(2.0),
                    id,
                    None,
                );
            }
            let fg = if luminance(o.color) > 0.55 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let label = if matches!(o.kind, Kind::Step(_)) {
                step_number(objs, idx).to_string()
            } else {
                counter_label(objs, idx)
            };
            let size = r * 1.1;
            let tw = text_width(&f.bold, size, &label);
            let sf = f.bold.as_scaled(PxScale::from(size));
            let th = sf.ascent() - sf.descent();
            draw_text(
                pm,
                &f.bold,
                size,
                Pos2::new(c.x - tw / 2.0, c.y - th / 2.0),
                &label,
                fg,
            );
        }
    }
}

/// Final image = base bitmap with every object applied in order.
pub fn render(base: &RgbaImage, objs: &[Obj]) -> RgbaImage {
    let f = fonts();
    let mut pm = to_pixmap(base);
    for i in 0..objs.len() {
        draw_obj(&mut pm, objs, i, f);
    }
    to_image(&pm)
}

/// Depth (px) of a torn edge at position `t` along the edge: irregular but deterministic.
fn tear(t: u32) -> f32 {
    let x = t as f32;
    5.0 + 3.0 * (x * 0.21).sin()
        + 2.0 * (x * 0.57 + 1.3).sin().abs()
        + 1.5 * ((t.wrapping_mul(2654435761) >> 27) as f32 / 31.0)
}

/// Export image: objects, then border, torn edges, padding/background and drop shadow.
pub fn render_final(base: &RgbaImage, objs: &[Obj], fx: &Effects) -> RgbaImage {
    let mut img = render(base, objs);
    if fx.is_none() {
        return img;
    }
    let (w, h) = img.dimensions();
    if fx.border_width > 0.0 {
        let bw = fx.border_width.round() as u32;
        let c = fx.border_color;
        for y in 0..h {
            for x in 0..w {
                if x < bw || y < bw || x + bw >= w || y + bw >= h {
                    img.put_pixel(x, y, image::Rgba([c.r(), c.g(), c.b(), 255]));
                }
            }
        }
    }
    let (bottom, right, top_left) = match fx.torn_edge {
        TornEdge::None => (false, false, false),
        TornEdge::Bottom => (true, false, false),
        TornEdge::Right => (false, true, false),
        TornEdge::BottomRight => (true, true, false),
        TornEdge::All => (true, true, true),
    };
    if bottom || right || top_left {
        for y in 0..h {
            for x in 0..w {
                let cut = (bottom && (h - y) as f32 <= tear(x))
                    || (right && (w - x) as f32 <= tear(y + 7))
                    || (top_left && ((y as f32) < tear(x + 13) || (x as f32) < tear(y + 29)));
                if cut {
                    img.get_pixel_mut(x, y)[3] = 0;
                }
            }
        }
    }
    if fx.corner_radius > 0.0 {
        let r = fx.corner_radius.min(w.min(h) as f32 / 2.0);
        for y in 0..h {
            for x in 0..w {
                // distance outside the rounded rectangle → alpha (anti-aliased edge)
                let cx = if (x as f32) < r {
                    r
                } else if (x as f32) > w as f32 - r {
                    w as f32 - r
                } else {
                    x as f32 + 0.5
                };
                let cy = if (y as f32) < r {
                    r
                } else if (y as f32) > h as f32 - r {
                    h as f32 - r
                } else {
                    y as f32 + 0.5
                };
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d > r - 1.0 {
                    let cover = (r - d + 0.5).clamp(0.0, 1.0);
                    let p = img.get_pixel_mut(x, y);
                    p[3] = (p[3] as f32 * cover) as u8;
                }
            }
        }
    }
    let pad = fx.padding;
    let (sh_off, sh_blur) = if fx.shadow { (8u32, 10.0f32) } else { (0, 0.0) };
    let extra = if fx.shadow {
        sh_off + (sh_blur * 2.0) as u32
    } else {
        0
    };
    let (cw, ch) = (w + pad * 2 + extra, h + pad * 2 + extra);
    let bg = fx.background;
    let mut canvas = RgbaImage::from_pixel(cw, ch, image::Rgba([bg.r(), bg.g(), bg.b(), bg.a()]));
    let (ox, oy) = (pad as i64, pad as i64);
    if fx.shadow {
        let mut shadow = RgbaImage::new(cw, ch);
        for (x, y, p) in img.enumerate_pixels() {
            let a = (p[3] as f32 * 0.45) as u8;
            shadow.put_pixel(
                x + pad + sh_off,
                y + pad + sh_off,
                image::Rgba([0, 0, 0, a]),
            );
        }
        let shadow = image::imageops::blur(&shadow, sh_blur / 2.0);
        image::imageops::overlay(&mut canvas, &shadow, 0, 0);
    }
    image::imageops::overlay(&mut canvas, &img, ox, oy);
    // fixed aspect ratio: centre on a larger background
    let target = match fx.aspect {
        1 => Some(16.0 / 9.0),
        2 => Some(1.0),
        _ => None,
    };
    if let Some(a) = target {
        let (cw, ch) = canvas.dimensions();
        let (nw, nh) = if (cw as f32 / ch as f32) < a {
            ((ch as f32 * a).round() as u32, ch)
        } else {
            (cw, (cw as f32 / a).round() as u32)
        };
        if (nw, nh) != (cw, ch) {
            let mut big =
                RgbaImage::from_pixel(nw, nh, image::Rgba([bg.r(), bg.g(), bg.b(), bg.a()]));
            image::imageops::overlay(
                &mut big,
                &canvas,
                ((nw - cw) / 2) as i64,
                ((nh - ch) / 2) as i64,
            );
            return big;
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn effects_border_torn_edge_and_shadow() {
        let b = RgbaImage::from_pixel(120, 80, Rgba([255, 255, 255, 255]));
        let fx = Effects {
            border_width: 3.0,
            border_color: Color32::RED,
            shadow: true,
            torn_edge: TornEdge::Bottom,
            padding: 10,
            background: Color32::TRANSPARENT,
            ..Effects::default()
        };
        let out = render_final(&b, &[], &fx);
        assert!(
            out.width() > 120 + 20 && out.height() > 80 + 20,
            "canvas grew for padding + shadow"
        );
        assert_eq!(
            out.get_pixel(10 + 60, 10),
            &Rgba([255, 0, 0, 255]),
            "top border"
        );
        assert_eq!(
            out.get_pixel(10 + 60, 10 + 40),
            &Rgba([255, 255, 255, 255]),
            "inside untouched"
        );
        assert!(
            out.get_pixel(10 + 60, 10 + 79)[3] < 255,
            "bottom edge torn away"
        );
        assert!(
            out.get_pixel(10 + 110 + 8, 10 + 40)[3] > 0,
            "shadow to the right"
        );
        assert_eq!(
            render_final(&b, &[], &Effects::default()),
            b,
            "no effects = plain render"
        );
    }

    #[test]
    fn callout_magnify_and_stamp_draw() {
        let b = RgbaImage::from_fn(300, 200, |x, _| {
            if x < 150 {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([0, 0, 255, 255])
            }
        });
        let objs = [
            Obj {
                kind: Kind::Callout(
                    Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(110.0, 50.0)),
                    Pos2::new(60.0, 90.0),
                    "Hi".into(),
                ),
                color: Color32::YELLOW,
                width: 2.0,
                group: None,
            },
            Obj {
                kind: Kind::Stamp(Pos2::new(250.0, 40.0), "✔".into()),
                color: Color32::GREEN,
                width: 2.0,
                group: None,
            },
            Obj {
                kind: Kind::Magnify(Rect::from_center_size(
                    Pos2::new(150.0, 150.0),
                    emath::vec2(20.0, 20.0),
                )),
                color: Color32::RED,
                width: 2.0,
                group: None,
            },
        ];
        let out = render(&b, &objs);
        assert_eq!(out.get_pixel(100, 15)[2], 0, "bubble filled yellow");
        assert!(out.get_pixel(60, 75)[2] < 100, "tail drawn towards the tip");
        assert_eq!(out.get_pixel(232, 40)[1], 255, "stamp body green");
        // inside the lens the white/blue boundary stays at the centre, 2x magnified neighbourhood
        assert_eq!(out.get_pixel(140, 150), &Rgba([255, 255, 255, 255]));
        assert_eq!(out.get_pixel(160, 150), &Rgba([0, 0, 255, 255]));
    }

    fn base() -> RgbaImage {
        RgbaImage::from_fn(200, 120, |x, y| {
            Rgba([
                (x % 256) as u8,
                (y * 2 % 256) as u8,
                ((x * y) % 256) as u8,
                255,
            ])
        })
    }

    fn obj(kind: Kind) -> Obj {
        Obj {
            kind,
            color: Color32::from_rgb(255, 0, 0),
            width: 3.0,
            group: None,
        }
    }

    #[test]
    fn redaction_replaces_every_pixel_and_leaves_the_rest() {
        let b = base();
        let out = render(
            &b,
            &[obj(Kind::Redact(Rect::from_min_max(
                Pos2::new(10.2, 10.7),
                Pos2::new(50.5, 30.1),
            )))],
        );
        for y in 10..31 {
            for x in 10..51 {
                assert_eq!(out.get_pixel(x, y), &Rgba([0, 0, 0, 255]), "({x},{y})");
            }
        }
        assert_eq!(out.get_pixel(100, 100), b.get_pixel(100, 100));
        assert_eq!(out.get_pixel(9, 10), b.get_pixel(9, 10));
    }

    #[test]
    fn pixelate_makes_uniform_blocks() {
        let out = render(
            &base(),
            &[obj(Kind::Pixelate(Rect::from_min_max(
                Pos2::new(0.0, 0.0),
                Pos2::new(24.0, 24.0),
            )))],
        );
        let p = *out.get_pixel(0, 0);
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(out.get_pixel(x, y), &p);
            }
        }
        assert_ne!(out.get_pixel(0, 0), out.get_pixel(12, 0));
    }

    #[test]
    fn vector_objects_and_text_change_pixels_only_nearby() {
        let b = RgbaImage::from_pixel(300, 200, Rgba([255, 255, 255, 255]));
        let objs = [
            obj(Kind::Arrow(Pos2::new(20.0, 20.0), Pos2::new(120.0, 80.0))),
            obj(Kind::Step(Pos2::new(250.0, 40.0))),
            obj(Kind::Text(Pos2::new(20.0, 120.0), "Árvíztűrő 123".into())),
        ];
        let out = render(&b, &objs);
        assert_ne!(
            out.get_pixel(70, 50),
            &Rgba([255, 255, 255, 255]),
            "arrow shaft"
        );
        // a point inside the disc but away from the digit
        assert_eq!(out.get_pixel(263, 40)[0], 255, "step fill is red");
        assert_eq!(out.get_pixel(263, 40)[1], 0);
        let dark = (125..150)
            .flat_map(|y| (25..140).map(move |x| (x, y)))
            .filter(|&(x, y)| out.get_pixel(x, y)[0] < 100)
            .count();
        assert!(dark > 200, "text background drawn ({dark})");
        assert_eq!(
            out.get_pixel(290, 190),
            &Rgba([255, 255, 255, 255]),
            "far corner untouched"
        );
    }

    #[test]
    fn image_objects_are_drawn_scaled() {
        let b = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        let pic = crate::Bitmap(std::sync::Arc::new(RgbaImage::from_pixel(
            10,
            10,
            Rgba([0, 255, 0, 255]),
        )));
        let o = Obj {
            kind: Kind::Image(
                Rect::from_min_max(Pos2::new(20.0, 20.0), Pos2::new(60.0, 40.0)),
                pic,
            ),
            color: Color32::RED,
            width: 1.0,
            group: None,
        };
        let out = render(&b, std::slice::from_ref(&o));
        assert_eq!(out.get_pixel(40, 30), &Rgba([0, 255, 0, 255]));
        assert_eq!(out.get_pixel(70, 30), &Rgba([0, 0, 0, 255]));
        let json = serde_json::to_string(&o).unwrap();
        let back: Obj = serde_json::from_str(&json).unwrap();
        assert_eq!(back, o);
    }

    #[test]
    fn blur_softens_edges() {
        let b = RgbaImage::from_fn(100, 100, |x, _| {
            if x < 50 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let out = render(
            &b,
            &[obj(Kind::Blur(Rect::from_min_max(
                Pos2::new(20.0, 20.0),
                Pos2::new(80.0, 80.0),
            )))],
        );
        let v = out.get_pixel(50, 50)[0];
        assert!(v > 30 && v < 225, "edge blurred: {v}");
        assert_eq!(out.get_pixel(50, 5)[0], 255, "outside untouched");
    }

    #[test]
    fn rounded_corners_and_aspect() {
        let b = RgbaImage::from_pixel(100, 60, Rgba([200, 0, 0, 255]));
        let fx = Effects {
            corner_radius: 12.0,
            aspect: 1,
            padding: 10,
            background: Color32::from_rgb(0, 0, 255),
            ..Effects::default()
        };
        let out = render_final(&b, &[], &fx);
        let (w, h) = out.dimensions();
        assert!((w as f32 / h as f32 - 16.0 / 9.0).abs() < 0.02, "{w}x{h}");
        // the picture's corner is background now, its middle is still red
        let (ox, oy) = ((w - 120) / 2, (h - 80) / 2);
        assert_eq!(out.get_pixel(ox + 10, oy + 10).0, [0, 0, 255, 255]);
        assert_eq!(out.get_pixel(ox + 60, oy + 40).0, [200, 0, 0, 255]);
    }
}
