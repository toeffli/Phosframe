//! Canvas operations: crop, resize, rotate, flip. They change the bitmap and move the objects with it,
//! so the document stays editable.

use crate::{Kind, Obj};
use emath::{Pos2, Rect, Vec2, pos2};
use image::{RgbaImage, imageops};

fn map_obj(o: &Obj, f: &dyn Fn(Pos2) -> Pos2, width_scale: f32) -> Obj {
    let mr = |r: &Rect| Rect::from_two_pos(f(r.min), f(r.max));
    let kind = match &o.kind {
        Kind::Arrow(a, b) => Kind::Arrow(f(*a), f(*b)),
        Kind::Line(a, b) => Kind::Line(f(*a), f(*b)),
        Kind::Rect(r) => Kind::Rect(mr(r)),
        Kind::Ellipse(r) => Kind::Ellipse(mr(r)),
        Kind::Highlight(r) => Kind::Highlight(mr(r)),
        Kind::Pixelate(r) => Kind::Pixelate(mr(r)),
        Kind::Blur(r) => Kind::Blur(mr(r)),
        Kind::Redact(r) => Kind::Redact(mr(r)),
        Kind::Text(p, s) => Kind::Text(f(*p), s.clone()),
        Kind::Step(p) => Kind::Step(f(*p)),
        Kind::Stamp(p, s) => Kind::Stamp(f(*p), s.clone()),
        Kind::Callout(r, t, s) => Kind::Callout(mr(r), f(*t), s.clone()),
        Kind::Magnify(r) => Kind::Magnify(mr(r)),
        Kind::Image(r, b) => Kind::Image(mr(r), b.clone()),
        Kind::Fill(r) => Kind::Fill(mr(r)),
        Kind::Label(p, s, size) => Kind::Label(f(*p), s.clone(), size * width_scale),
        Kind::Pen(pts) => Kind::Pen(pts.iter().map(|p| f(*p)).collect()),
        Kind::Curve(a, c, b) => Kind::Curve(f(*a), f(*c), f(*b)),
        Kind::Counter(p, s) => Kind::Counter(f(*p), *s),
    };
    Obj {
        kind,
        color: o.color,
        width: (o.width * width_scale).max(0.5),
        group: o.group,
    }
}

/// Keeps the pixels inside `r` (image coordinates, clamped). Objects move with the picture.
pub fn crop(base: &RgbaImage, objs: &[Obj], r: Rect) -> Option<(RgbaImage, Vec<Obj>)> {
    let x0 = r.min.x.round().max(0.0) as u32;
    let y0 = r.min.y.round().max(0.0) as u32;
    let x1 = (r.max.x.round().max(0.0) as u32).min(base.width());
    let y1 = (r.max.y.round().max(0.0) as u32).min(base.height());
    if x1 <= x0 + 1 || y1 <= y0 + 1 {
        return None;
    }
    let img = imageops::crop_imm(base, x0, y0, x1 - x0, y1 - y0).to_image();
    let d = Vec2::new(x0 as f32, y0 as f32);
    let moved = objs.iter().map(|o| map_obj(o, &|p| p - d, 1.0)).collect();
    Some((img, moved))
}

/// Scales picture and objects to `w`×`h` (Lanczos3).
pub fn resize(base: &RgbaImage, objs: &[Obj], w: u32, h: u32) -> Option<(RgbaImage, Vec<Obj>)> {
    if w == 0 || h == 0 {
        return None;
    }
    let sx = w as f32 / base.width() as f32;
    let sy = h as f32 / base.height() as f32;
    let img = imageops::resize(base, w, h, imageops::FilterType::Lanczos3);
    let objs = objs
        .iter()
        .map(|o| map_obj(o, &|p| pos2(p.x * sx, p.y * sy), (sx + sy) / 2.0))
        .collect();
    Some((img, objs))
}

pub fn rotate90(base: &RgbaImage, objs: &[Obj], clockwise: bool) -> (RgbaImage, Vec<Obj>) {
    let (w, h) = (base.width() as f32, base.height() as f32);
    if clockwise {
        let img = imageops::rotate90(base);
        (
            img,
            objs.iter()
                .map(|o| map_obj(o, &|p| pos2(h - p.y, p.x), 1.0))
                .collect(),
        )
    } else {
        let img = imageops::rotate270(base);
        (
            img,
            objs.iter()
                .map(|o| map_obj(o, &|p| pos2(p.y, w - p.x), 1.0))
                .collect(),
        )
    }
}

pub fn flip(base: &RgbaImage, objs: &[Obj], horizontal: bool) -> (RgbaImage, Vec<Obj>) {
    let (w, h) = (base.width() as f32, base.height() as f32);
    if horizontal {
        (
            imageops::flip_horizontal(base),
            objs.iter()
                .map(|o| map_obj(o, &|p| pos2(w - p.x, p.y), 1.0))
                .collect(),
        )
    } else {
        (
            imageops::flip_vertical(base),
            objs.iter()
                .map(|o| map_obj(o, &|p| pos2(p.x, h - p.y), 1.0))
                .collect(),
        )
    }
}

/// Colour correction of the bitmap: brightness and contrast in -1..1, saturation 0..2 (1 = unchanged), gamma > 0.
pub fn adjust(
    base: &RgbaImage,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    gamma: f32,
) -> RgbaImage {
    let mut lut = [0u8; 256];
    let c = (1.0 + contrast).max(0.0);
    for (i, v) in lut.iter_mut().enumerate() {
        let mut x = i as f32 / 255.0;
        x = x.powf(1.0 / gamma.max(0.05));
        x = (x - 0.5) * c + 0.5 + brightness;
        *v = (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let mut out = base.clone();
    for p in out.pixels_mut() {
        let (r, g, b) = (
            lut[p[0] as usize] as f32,
            lut[p[1] as usize] as f32,
            lut[p[2] as usize] as f32,
        );
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let s = |v: f32| (l + (v - l) * saturation).clamp(0.0, 255.0).round() as u8;
        p[0] = s(r);
        p[1] = s(g);
        p[2] = s(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecolor::Color32;

    #[test]
    fn adjust_identity_and_extremes() {
        let img = RgbaImage::from_fn(16, 4, |x, y| {
            image::Rgba([x as u8 * 16, y as u8 * 60, 128, 255])
        });
        assert_eq!(adjust(&img, 0.0, 0.0, 1.0, 1.0), img);
        let grey = adjust(&img, 0.0, 0.0, 0.0, 1.0);
        assert!(grey.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
        let bright = adjust(&img, 0.3, 0.0, 1.0, 1.0);
        assert!(bright.get_pixel(5, 1)[0] > img.get_pixel(5, 1)[0]);
    }

    fn sample() -> (RgbaImage, Vec<Obj>) {
        let img = RgbaImage::from_fn(80, 50, |x, y| image::Rgba([x as u8, y as u8, 7, 255]));
        let objs = vec![
            Obj {
                kind: Kind::Arrow(pos2(10.0, 10.0), pos2(60.0, 40.0)),
                color: Color32::RED,
                width: 4.0,
                group: None,
            },
            Obj {
                kind: Kind::Rect(Rect::from_min_max(pos2(5.0, 6.0), pos2(30.0, 20.0))),
                color: Color32::RED,
                width: 2.0,
                group: None,
            },
        ];
        (img, objs)
    }

    #[test]
    fn crop_moves_objects_with_the_picture() {
        let (img, objs) = sample();
        let (c, o) = crop(
            &img,
            &objs,
            Rect::from_min_max(pos2(10.0, 5.0), pos2(70.0, 45.0)),
        )
        .unwrap();
        assert_eq!((c.width(), c.height()), (60, 40));
        assert_eq!(c.get_pixel(0, 0), img.get_pixel(10, 5));
        assert_eq!(o[0].kind, Kind::Arrow(pos2(0.0, 5.0), pos2(50.0, 35.0)));
    }

    #[test]
    fn four_rotations_and_double_flip_are_identity() {
        let (img, objs) = sample();
        let (mut i, mut o) = (img.clone(), objs.clone());
        for _ in 0..4 {
            (i, o) = rotate90(&i, &o, true);
        }
        assert_eq!(i, img);
        assert_eq!(o, objs);
        let (i2, o2) = rotate90(&img, &objs, true);
        let (i3, o3) = rotate90(&i2, &o2, false);
        assert_eq!((i3, o3), (img.clone(), objs.clone()));
        let (f1, g1) = flip(&img, &objs, true);
        let (f2, g2) = flip(&f1, &g1, true);
        assert_eq!((f2, g2), (img, objs));
    }

    #[test]
    fn resize_scales_coordinates_and_strokes() {
        let (img, objs) = sample();
        let (r, o) = resize(&img, &objs, 160, 100).unwrap();
        assert_eq!((r.width(), r.height()), (160, 100));
        assert_eq!(o[0].kind, Kind::Arrow(pos2(20.0, 20.0), pos2(120.0, 80.0)));
        assert_eq!(o[0].width, 8.0);
    }
}
