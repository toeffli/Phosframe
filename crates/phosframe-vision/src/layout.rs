//! Classic (non-AI) layout analysis of screenshots: automatic trimming, object detection from an edge
//! map, "smart move" (lift an object and fill the hole from its surroundings) and "simplify" (UI as
//! plain boxes and text bars).

use image::{Rgba, RgbaImage};

/// Integer rectangle in image pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct R {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl R {
    pub fn area(&self) -> u64 {
        self.w as u64 * self.h as u64
    }
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn right(&self) -> u32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> u32 {
        self.y + self.h
    }
    pub fn union(&self, o: &R) -> R {
        let (x0, y0) = (self.x.min(o.x), self.y.min(o.y));
        let (x1, y1) = (self.right().max(o.right()), self.bottom().max(o.bottom()));
        R {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }
    pub fn iou(&self, o: &R) -> f32 {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 <= x0 || y1 <= y0 {
            return 0.0;
        }
        let i = (x1 - x0) as f32 * (y1 - y0) as f32;
        i / (self.area() as f32 + o.area() as f32 - i)
    }
}

fn dist(a: &Rgba<u8>, b: &Rgba<u8>) -> u8 {
    (0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0)
}

/// Most frequent colour (quantised to 5 bits per channel, sampled on a grid).
pub fn dominant_color(img: &RgbaImage) -> Rgba<u8> {
    let mut hist = std::collections::HashMap::<u32, (u32, [u64; 4])>::new();
    let step = ((img.width() as u64 * img.height() as u64 / 250_000) as u32).max(1);
    for y in (0..img.height()).step_by(step as usize) {
        for x in (0..img.width()).step_by(step as usize) {
            let p = img.get_pixel(x, y);
            let k = ((p[0] as u32 >> 3) << 15)
                | ((p[1] as u32 >> 3) << 10)
                | ((p[2] as u32 >> 3) << 5)
                | (p[3] as u32 >> 3);
            let e = hist.entry(k).or_default();
            e.0 += 1;
            for i in 0..4 {
                e.1[i] += p[i] as u64;
            }
        }
    }
    hist.values()
        .max_by_key(|(n, _)| *n)
        .map(|(n, s)| Rgba(s.map(|v| (v / *n as u64) as u8)))
        .unwrap_or(Rgba([255, 255, 255, 255]))
}

/// Box without the uniform border (colour taken from the corners); `None` if there is nothing to trim.
pub fn autocrop(img: &RgbaImage, tolerance: u8) -> Option<R> {
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return None;
    }
    let corners = [
        img.get_pixel(0, 0),
        img.get_pixel(w - 1, 0),
        img.get_pixel(0, h - 1),
        img.get_pixel(w - 1, h - 1),
    ];
    // the corner colour shared by most corners is the border colour
    let bg = **corners
        .iter()
        .max_by_key(|c| corners.iter().filter(|d| dist(c, d) <= tolerance).count())?;
    let row_bg = |y: u32| (0..w).all(|x| dist(img.get_pixel(x, y), &bg) <= tolerance);
    let col_bg =
        |x: u32, y0: u32, y1: u32| (y0..y1).all(|y| dist(img.get_pixel(x, y), &bg) <= tolerance);
    let top = (0..h).find(|&y| !row_bg(y))?;
    let bottom = (0..h).rev().find(|&y| !row_bg(y))? + 1;
    let left = (0..w).find(|&x| !col_bg(x, top, bottom))?;
    let right = (0..w).rev().find(|&x| !col_bg(x, top, bottom))? + 1;
    let r = R {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    };
    (r.w < w || r.h < h).then_some(r)
}

/// Edge map: a pixel is an edge when it differs from its right or lower neighbour by more than `thr`.
fn edges(img: &RgbaImage, thr: u8) -> Vec<bool> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let px = |x: usize, y: usize| -> &[u8] { &raw[(y * w + x) * 4..(y * w + x) * 4 + 4] };
    let d = |a: &[u8], b: &[u8]| {
        a.iter()
            .zip(b)
            .map(|(p, q)| p.abs_diff(*q))
            .max()
            .unwrap_or(0)
    };
    let mut e = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = px(x, y);
            let right = x + 1 < w && d(p, px(x + 1, y)) > thr;
            let down = y + 1 < h && d(p, px(x, y + 1)) > thr;
            if right || down {
                e[y * w + x] = true;
                // mark both sides so thin lines stay closed
                if right {
                    e[y * w + x + 1] = true;
                }
                if down {
                    e[(y + 1) * w + x] = true;
                }
            }
        }
    }
    e
}

/// Box dilation by `rx`, `ry` (separable, via prefix sums).
fn dilate(m: &[bool], w: usize, h: usize, rx: usize, ry: usize) -> Vec<bool> {
    let mut tmp = vec![false; w * h];
    for y in 0..h {
        let row = &m[y * w..(y + 1) * w];
        let mut pre = vec![0u32; w + 1];
        for x in 0..w {
            pre[x + 1] = pre[x] + row[x] as u32;
        }
        for x in 0..w {
            let (a, b) = (x.saturating_sub(rx), (x + rx + 1).min(w));
            tmp[y * w + x] = pre[b] > pre[a];
        }
    }
    let mut out = vec![false; w * h];
    for x in 0..w {
        let mut pre = vec![0u32; h + 1];
        for y in 0..h {
            pre[y + 1] = pre[y] + tmp[y * w + x] as u32;
        }
        for y in 0..h {
            let (a, b) = (y.saturating_sub(ry), (y + ry + 1).min(h));
            out[y * w + x] = pre[b] > pre[a];
        }
    }
    out
}

/// Bounding boxes of 8-connected components of `m`.
fn components(m: &[bool], w: usize, h: usize) -> Vec<R> {
    let mut seen = vec![false; w * h];
    let mut out = vec![];
    let mut stack = vec![];
    for start in 0..w * h {
        if !m[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            for dy in [-1i64, 0, 1] {
                for dx in [-1i64, 0, 1] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if m[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        out.push(R {
            x: x0 as u32,
            y: y0 as u32,
            w: (x1 - x0 + 1) as u32,
            h: (y1 - y0 + 1) as u32,
        });
    }
    out
}

/// Visual objects of a screenshot (buttons, panels, icons, words): outlines found in the edge map.
/// Nested objects are kept (a button inside a panel), largest first.
pub fn detect_objects(img: &RgbaImage) -> Vec<R> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 8 || h < 8 {
        return vec![];
    }
    // a frame in the dominant colour closes shapes that touch the picture edge (title bars, side panels)
    const P: u32 = 3;
    let mut padded = RgbaImage::from_pixel(w as u32 + 2 * P, h as u32 + 2 * P, dominant_color(img));
    image::imageops::replace(&mut padded, img, P as i64, P as i64);
    let (pw, ph) = (padded.width() as usize, padded.height() as usize);
    let e = edges(&padded, 28);
    // closed shapes: the outline component; filled shapes: the fill boundary. Both give the box.
    let d = dilate(&e, pw, ph, 1, 1);
    // undo the growth from edge marking (1 px) and dilation, then the frame offset
    let back = |r: R, gx: u32, gy: u32| -> R {
        let x0 = (r.x + gx).saturating_sub(P).min(w as u32);
        let y0 = (r.y + gy).saturating_sub(P).min(h as u32);
        let x1 = r.right().saturating_sub(gx).saturating_sub(P).min(w as u32);
        let y1 = r
            .bottom()
            .saturating_sub(gy)
            .saturating_sub(P)
            .min(h as u32);
        R {
            x: x0,
            y: y0,
            w: x1.saturating_sub(x0),
            h: y1.saturating_sub(y0),
        }
    };
    let mut boxes: Vec<R> = components(&d, pw, ph)
        .into_iter()
        .map(|r| back(r, 2, 2))
        .filter(|r| r.w >= 6 && r.h >= 6 && (r.area() as f64) < 0.9 * (w * h) as f64)
        .collect();
    // words: letters joined horizontally
    let words = dilate(&e, pw, ph, 4, 1);
    for r in components(&words, pw, ph)
        .into_iter()
        .map(|r| back(r, 5, 2))
    {
        if r.h >= 6 && r.h <= 48 && r.w >= r.h && boxes.iter().all(|b| b.iou(&r) < 0.85) {
            boxes.push(r);
        }
    }
    boxes.sort_by_key(|r| std::cmp::Reverse(r.area()));
    boxes
}

/// Flat areas (title bars, side panels, cards): 4-connected regions of near-uniform colour that cover
/// at least `min_frac` of the picture and fill most of their bounding box. Returns box and colour.
pub fn flat_regions(img: &RgbaImage, min_frac: f32) -> Vec<(R, Rgba<u8>)> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let at = |i: usize| -> [u8; 4] { [raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]] };
    let close = |a: [u8; 4], b: [u8; 4]| (0..4).all(|k| a[k].abs_diff(b[k]) <= 6);
    let mut seen = vec![false; w * h];
    let mut out = vec![];
    let mut stack = vec![];
    let min_area = (w * h) as f32 * min_frac;
    for start in 0..w * h {
        if seen[start] {
            continue;
        }
        let seed = at(start);
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1, mut n) = (usize::MAX, usize::MAX, 0, 0, 0usize);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            let mut push = |j: usize| {
                if !seen[j] && close(at(j), seed) {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < w {
                push(i + 1);
            }
            if y > 0 {
                push(i - w);
            }
            if y + 1 < h {
                push(i + w);
            }
        }
        let r = R {
            x: x0 as u32,
            y: y0 as u32,
            w: (x1 - x0 + 1) as u32,
            h: (y1 - y0 + 1) as u32,
        };
        // frame-shaped areas (a gutter around cards) count too: smaller areas are painted over them
        if n as f32 >= min_area && n as f32 >= 0.15 * r.area() as f32 {
            out.push((r, Rgba(seed)));
        }
    }
    out.sort_by_key(|(r, _)| std::cmp::Reverse(r.area()));
    out
}

/// Smallest object under the point.
pub fn object_at(objects: &[R], x: u32, y: u32) -> Option<R> {
    objects
        .iter()
        .filter(|r| r.contains(x, y))
        .min_by_key(|r| r.area())
        .copied()
}

/// Fills `r` from the pixels around it (bilinear blend of the left/right and top/bottom borders).
/// Good for flat or gradient backgrounds, which is what screenshots mostly have.
pub fn fill_hole(img: &mut RgbaImage, r: R) {
    let (w, h) = img.dimensions();
    let (x0, y0) = (r.x.min(w), r.y.min(h));
    let (x1, y1) = (r.right().min(w), r.bottom().min(h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let src = img.clone();
    let get = |x: i64, y: i64| -> Option<[f32; 4]> {
        (x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h)
            .then(|| src.get_pixel(x as u32, y as u32).0.map(|v| v as f32))
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let l = get(x0 as i64 - 1, y as i64);
            let rr = get(x1 as i64, y as i64);
            let t = get(x as i64, y0 as i64 - 1);
            let b = get(x as i64, y1 as i64);
            let fx = (x - x0) as f32 + 0.5;
            let fy = (y - y0) as f32 + 0.5;
            let mix = |a: Option<[f32; 4]>, b: Option<[f32; 4]>, f: f32, n: f32| match (a, b) {
                (Some(a), Some(b)) => Some([0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * f / n)),
                (a, b) => a.or(b),
            };
            let hz = mix(l, rr, fx, (x1 - x0) as f32);
            let vt = mix(t, b, fy, (y1 - y0) as f32);
            let v = match (hz, vt) {
                (Some(a), Some(b)) => [0, 1, 2, 3].map(|i| (a[i] + b[i]) / 2.0),
                (a, b) => a.or(b).unwrap_or([255.0; 4]),
            };
            img.put_pixel(x, y, Rgba(v.map(|c| c.round().clamp(0.0, 255.0) as u8)));
        }
    }
}

/// Smart move: cuts the object out (as its own picture) and fills the hole it leaves.
pub fn lift(img: &RgbaImage, r: R) -> (RgbaImage, RgbaImage) {
    let patch = image::imageops::crop_imm(img, r.x, r.y, r.w, r.h).to_image();
    let mut rest = img.clone();
    fill_hole(&mut rest, r);
    (patch, rest)
}

/// Row (vertical) or column (horizontal) signatures, quantised to tolerate ClearType noise.
fn sigs(img: &RgbaImage, vertical: bool) -> Vec<u64> {
    let (w, h) = img.dimensions();
    let (n, m) = if vertical { (h, w) } else { (w, h) };
    (0..n)
        .map(|i| {
            let mut s: u64 = 1469598103934665603;
            for j in 0..m {
                let p = if vertical {
                    img.get_pixel(j, i)
                } else {
                    img.get_pixel(i, j)
                };
                let v = ((p[0] as u64 >> 3) << 10) | ((p[1] as u64 >> 3) << 5) | (p[2] as u64 >> 3);
                s = (s ^ v).wrapping_mul(1099511628211);
            }
            s
        })
        .collect()
}

/// Largest overlap k: the last k entries of `a` equal the first k of `b` (≥ 97 % of the distinct rows).
fn overlap(a: &[u64], b: &[u64]) -> Option<usize> {
    let max = a.len().min(b.len());
    for k in (8..max).rev() {
        let (ta, hb) = (&a[a.len() - k..], &b[..k]);
        let (mut same, mut informative) = (0, 0);
        for i in 0..k {
            if i == 0 || hb[i] != hb[i - 1] {
                informative += 1;
                same += (ta[i] == hb[i]) as usize;
            }
        }
        if informative >= 4 && same as f32 >= informative as f32 * 0.97 {
            return Some(k);
        }
    }
    None
}

/// Free stitching of two pictures that share an overlapping strip (top/bottom with equal width or
/// left/right with equal height, in either order). Returns the picture and where `a` landed in it;
/// `None` when no overlap is found.
pub fn stitch(a: &RgbaImage, b: &RgbaImage) -> Option<(RgbaImage, (u32, u32))> {
    let join = |first: &RgbaImage, second: &RgbaImage, k: usize, vertical: bool| {
        let (w1, h1) = first.dimensions();
        let (w2, h2) = second.dimensions();
        let (w, h) = if vertical {
            (w1, h1 + h2 - k as u32)
        } else {
            (w1 + w2 - k as u32, h1)
        };
        let mut out = RgbaImage::new(w, h);
        image::imageops::replace(&mut out, first, 0, 0);
        let (ox, oy) = if vertical {
            (0, h1 as i64 - k as i64)
        } else {
            (w1 as i64 - k as i64, 0)
        };
        image::imageops::replace(&mut out, second, ox, oy);
        (out, (ox as u32, oy as u32))
    };
    type Joined = (RgbaImage, (u32, u32));
    let mut best: Option<(usize, Joined)> = None;
    for vertical in [true, false] {
        let same = if vertical {
            a.width() == b.width()
        } else {
            a.height() == b.height()
        };
        if !same {
            continue;
        }
        let (sa, sb) = (sigs(a, vertical), sigs(b, vertical));
        for (a_first, fa, fb) in [(true, &sa, &sb), (false, &sb, &sa)] {
            let (first, second) = if a_first { (a, b) } else { (b, a) };
            if let Some(k) = overlap(fa, fb)
                && best.as_ref().is_none_or(|(bk, _)| k > *bk)
            {
                let (img, off) = join(first, second, k, vertical);
                best = Some((k, (img, if a_first { (0, 0) } else { off })));
            }
        }
    }
    best.map(|(_, r)| r)
}

/// Element of a simplified screenshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Panel / button: fill colour and an outline colour if it has a visible border.
    Box {
        r: R,
        fill: Rgba<u8>,
        border: Option<Rgba<u8>>,
    },
    /// A line of text drawn as a rounded bar.
    Bar { r: R, color: Rgba<u8> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Simplified {
    pub background: Rgba<u8>,
    pub shapes: Vec<Shape>,
}

fn median(mut v: Vec<Rgba<u8>>) -> Option<Rgba<u8>> {
    if v.is_empty() {
        return None;
    }
    let lum = |p: &Rgba<u8>| p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32;
    v.sort_by_key(lum);
    Some(v[v.len() / 2])
}

/// Simplify: the screenshot as plain boxes (panels, buttons) and bars (text lines), largest first.
pub fn simplify(img: &RgbaImage) -> Simplified {
    let (w, h) = img.dimensions();
    let background = dominant_color(img);
    // flat areas other than the background itself: panels, bars, cards (painted largest first)
    let flats: Vec<(R, Rgba<u8>)> = flat_regions(img, 0.004)
        .into_iter()
        .filter(|(r, c)| {
            !(r.area() as f64 >= 0.95 * (w as f64 * h as f64) && dist(c, &background) <= 6)
        })
        .collect();
    let objs = detect_objects(img);
    // text runs are short and wide; compact 18–34 px high elements (toggles, small buttons) are boxes
    let is_text = |r: &R| {
        r.h <= 34
            && r.w as f32 >= r.h as f32 * 1.2
            && !(r.h >= 18 && (r.w as f32) < r.h as f32 * 3.0)
    };
    let mut shapes = vec![];
    for (r, c) in &flats {
        shapes.push(Shape::Box {
            r: *r,
            fill: *c,
            border: None,
        });
    }
    let flat_boxes: Vec<R> = flats.iter().map(|(r, _)| *r).collect();
    // boxes: anything large enough that is not a text run
    for r in objs
        .iter()
        .filter(|r| !is_text(r) && r.w >= 20 && r.h >= 16)
    {
        let inset = 3.min(r.w / 4).min(r.h / 4);
        let mut inner = vec![];
        let (sx, sy) = ((r.w / 12).max(1), (r.h / 12).max(1));
        for y in (r.y + inset..r.bottom() - inset).step_by(sy as usize) {
            for x in (r.x + inset..r.right() - inset).step_by(sx as usize) {
                inner.push(*img.get_pixel(x, y));
            }
        }
        let Some(fill) = median(inner) else { continue };
        let edge = *img.get_pixel(r.x + r.w / 2, r.y);
        let border = (dist(&edge, &fill) > 24).then_some(edge);
        // the same area found as a flat region: only its outline is new
        if let Some(k) = flat_boxes.iter().position(|f| f.iou(r) >= 0.85) {
            if let (
                Some(b),
                Shape::Box {
                    r: fr, border: fb, ..
                },
            ) = (border, &mut shapes[k])
            {
                *fr = *r;
                *fb = Some(b);
            }
            continue;
        }
        // boxes that look like the background with no border add nothing
        if border.is_none() && dist(&fill, &background) <= 12 {
            continue;
        }
        shapes.push(Shape::Box {
            r: *r,
            fill,
            border,
        });
    }
    // text lines: words on the same baseline merged
    let mut words: Vec<R> = objs.iter().copied().filter(is_text).collect();
    words.sort_by_key(|r| (r.y, r.x));
    let mut lines: Vec<R> = vec![];
    for wd in words {
        if let Some(l) = lines.iter_mut().find(|l| {
            let ov = l.bottom().min(wd.bottom()) as i64 - l.y.max(wd.y) as i64;
            let gap = wd.x as i64 - l.right() as i64;
            ov as f32 >= 0.5 * l.h.min(wd.h) as f32
                && gap < (l.h.max(wd.h) as i64 * 2)
                && gap > -(l.w as i64)
        }) {
            *l = l.union(&wd);
        } else {
            lines.push(wd);
        }
    }
    // a word box nested in a longer line is the same text
    // paint order: larger boxes first so nested ones stay visible
    shapes.sort_by_key(|s| match s {
        Shape::Box { r, .. } => std::cmp::Reverse(r.area()),
        Shape::Bar { .. } => std::cmp::Reverse(0),
    });
    let all = lines.clone();
    lines.retain(|l| {
        !all.iter()
            .any(|o| o != l && o.area() > l.area() && o.union(l) == *o)
    });
    for l in lines {
        // text colour: the pixel that differs most from the local background
        let local = median(
            (l.x..l.right())
                .step_by(3)
                .map(|x| *img.get_pixel(x, l.y))
                .collect(),
        )
        .unwrap_or(background);
        let mut best = (0u8, local);
        for y in (l.y..l.bottom()).step_by(2) {
            for x in (l.x..l.right()).step_by(2) {
                let p = img.get_pixel(x, y);
                let d = dist(p, &local);
                if d > best.0 {
                    best = (d, *p);
                }
            }
        }
        let bh = ((l.h as f32 * 0.5).round() as u32).max(3);
        let r = R {
            x: l.x,
            y: l.y + (l.h - bh) / 2,
            w: l.w,
            h: bh,
        };
        shapes.push(Shape::Bar { r, color: best.1 });
    }
    Simplified { background, shapes }
}

/// Renders a `Simplified` result (used by tests and as a raster fallback).
pub fn render_simplified(s: &Simplified, w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(w, h, s.background);
    let mut fill = |r: &R, c: Rgba<u8>| {
        for y in r.y..r.bottom().min(h) {
            for x in r.x..r.right().min(w) {
                img.put_pixel(x, y, c);
            }
        }
    };
    for sh in &s.shapes {
        match sh {
            Shape::Box { r, fill: f, border } => {
                if let Some(b) = border {
                    fill(r, *b);
                    if r.w > 2 && r.h > 2 {
                        fill(
                            &R {
                                x: r.x + 1,
                                y: r.y + 1,
                                w: r.w - 2,
                                h: r.h - 2,
                            },
                            *f,
                        );
                    }
                } else {
                    fill(r, *f);
                }
            }
            Shape::Bar { r, color } => fill(r, *color),
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

    fn rect(img: &mut RgbaImage, r: R, c: Rgba<u8>) {
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                img.put_pixel(x, y, c);
            }
        }
    }

    fn outline(img: &mut RgbaImage, r: R, c: Rgba<u8>) {
        for x in r.x..r.right() {
            img.put_pixel(x, r.y, c);
            img.put_pixel(x, r.bottom() - 1, c);
        }
        for y in r.y..r.bottom() {
            img.put_pixel(r.x, y, c);
            img.put_pixel(r.right() - 1, y, c);
        }
    }

    /// Fake text: letter-sized strokes with small gaps.
    fn text(img: &mut RgbaImage, x: u32, y: u32, chars: u32, c: Rgba<u8>) {
        for i in 0..chars {
            if i % 6 == 5 {
                continue; // word gap
            }
            rect(
                img,
                R {
                    x: x + i * 8,
                    y,
                    w: 5,
                    h: 11,
                },
                c,
            );
        }
    }

    /// Small deterministic generator for the sample set.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) % n as u64) as u32
        }
    }

    /// A synthetic dialog: panel, buttons (filled and outlined), text lines. Returns the image,
    /// the buttons and the number of text lines.
    fn sample_ui(seed: u64) -> (RgbaImage, Vec<R>, usize) {
        let mut g = Lcg(seed);
        let (w, h) = (900, 600);
        let mut img = RgbaImage::from_pixel(w, h, Rgba([240, 242, 245, 255]));
        let panel = R {
            x: 40,
            y: 40,
            w: 820,
            h: 520,
        };
        rect(&mut img, panel, WHITE);
        outline(&mut img, panel, Rgba([200, 204, 210, 255]));
        let lines = 3 + g.next(4) as usize;
        for i in 0..lines {
            text(
                &mut img,
                80,
                80 + i as u32 * 30,
                20 + g.next(40),
                Rgba([30, 30, 30, 255]),
            );
        }
        let mut buttons = vec![];
        let n = 2 + g.next(3);
        for i in 0..n {
            let r = R {
                x: 80 + i * 190,
                y: 420 + g.next(60),
                w: 120 + g.next(50),
                h: 34 + g.next(14),
            };
            if g.next(2) == 0 {
                rect(&mut img, r, Rgba([30, 110, 220, 255]));
                text(&mut img, r.x + 16, r.y + r.h / 2 - 5, 6, WHITE);
            } else {
                outline(&mut img, r, Rgba([120, 124, 130, 255]));
                text(
                    &mut img,
                    r.x + 16,
                    r.y + r.h / 2 - 5,
                    6,
                    Rgba([30, 30, 30, 255]),
                );
            }
            buttons.push(r);
        }
        (img, buttons, lines)
    }

    #[test]
    fn autocrop_finds_content() {
        let mut img = RgbaImage::from_pixel(200, 120, WHITE);
        rect(
            &mut img,
            R {
                x: 30,
                y: 20,
                w: 50,
                h: 40,
            },
            Rgba([10, 10, 10, 255]),
        );
        rect(
            &mut img,
            R {
                x: 150,
                y: 90,
                w: 5,
                h: 5,
            },
            Rgba([200, 0, 0, 255]),
        );
        assert_eq!(
            autocrop(&img, 8),
            Some(R {
                x: 30,
                y: 20,
                w: 125,
                h: 75
            })
        );
        assert_eq!(
            autocrop(&RgbaImage::from_pixel(50, 50, WHITE), 8),
            None,
            "all background"
        );
        let mut band = RgbaImage::from_pixel(50, 50, WHITE);
        rect(
            &mut band,
            R {
                x: 0,
                y: 20,
                w: 50,
                h: 10,
            },
            Rgba([0, 0, 0, 255]),
        );
        assert_eq!(
            autocrop(&band, 8),
            Some(R {
                x: 0,
                y: 20,
                w: 50,
                h: 10
            }),
            "only rows trimmed"
        );
    }

    #[test]
    fn hole_is_filled_from_a_gradient() {
        let mut img = RgbaImage::from_fn(100, 60, |x, _| Rgba([(x * 2) as u8, 100, 50, 255]));
        let orig = img.clone();
        rect(
            &mut img,
            R {
                x: 30,
                y: 10,
                w: 40,
                h: 30,
            },
            Rgba([0, 0, 0, 255]),
        );
        fill_hole(
            &mut img,
            R {
                x: 30,
                y: 10,
                w: 40,
                h: 30,
            },
        );
        for (x, y) in [(31, 11), (50, 25), (68, 38)] {
            let (a, b) = (img.get_pixel(x, y), orig.get_pixel(x, y));
            assert!(dist(a, b) <= 3, "{x},{y}: {a:?} vs {b:?}");
        }
    }

    #[test]
    fn lift_returns_object_and_clean_background() {
        let (img, buttons, _) = sample_ui(7);
        let b = buttons[0];
        let objs = detect_objects(&img);
        let found = object_at(&objs, b.x + 3, b.y + 3).expect("button under the point");
        assert!(found.iou(&b) > 0.85, "{found:?} vs {b:?}");
        let (patch, rest) = lift(&img, found);
        assert_eq!((patch.width(), patch.height()), (found.w, found.h));
        // where the button was is now panel white
        let c = rest.get_pixel(b.x + b.w / 2, b.y + b.h / 2);
        assert!(dist(c, &WHITE) <= 6, "{c:?}");
    }

    /// Sample set: 40 generated dialogs. Recall of buttons (IoU ≥ 0.85) and text lines found by simplify.
    #[test]
    fn sample_set_detection_rates() {
        let (mut hit, mut total, mut lines_ok, mut lines_total) = (0, 0, 0, 0);
        for seed in 0..40 {
            let (img, buttons, lines) = sample_ui(seed);
            let objs = detect_objects(&img);
            for b in &buttons {
                total += 1;
                if objs.iter().any(|o| o.iou(b) >= 0.85) {
                    hit += 1;
                }
            }
            let s = simplify(&img);
            let bars = s
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Bar { r, .. } if r.x < 100 && r.y < 400))
                .count();
            lines_total += lines;
            if bars == lines {
                lines_ok += lines;
            }
        }
        let recall = hit as f32 / total as f32;
        let line_rate = lines_ok as f32 / lines_total as f32;
        println!(
            "buttons {hit}/{total} ({recall:.2}), text lines {lines_ok}/{lines_total} ({line_rate:.2})"
        );
        assert!(recall >= 0.95, "button recall {recall}");
        assert!(line_rate >= 0.9, "text line rate {line_rate}");
    }

    #[test]
    fn simplify_keeps_the_layout() {
        let (img, buttons, _) = sample_ui(3);
        let s = simplify(&img);
        let out = render_simplified(&s, img.width(), img.height());
        // filled buttons keep their colour, text is gone (bar instead of letters)
        for b in &buttons {
            let p = img.get_pixel(b.x + 4, b.y + 4);
            assert!(dist(out.get_pixel(b.x + 4, b.y + 4), p) <= 30, "{b:?}");
        }
        let big: Vec<_> = detect_objects(&img).into_iter().take(3).collect();
        assert!(
            s.shapes
                .iter()
                .any(|s| matches!(s, Shape::Box { r, .. } if r.w > 700)),
            "panel; largest objects {big:?}"
        );
    }

    #[test]
    fn stitches_overlapping_parts_in_any_order() {
        let (full, _, _) = sample_ui(11);
        let top = image::imageops::crop_imm(&full, 0, 0, 900, 470).to_image();
        let bottom = image::imageops::crop_imm(&full, 0, 380, 900, 220).to_image();
        assert_eq!(stitch(&top, &bottom), Some((full.clone(), (0, 0))));
        assert_eq!(
            stitch(&bottom, &top),
            Some((full.clone(), (0, 380))),
            "order does not matter"
        );
        let left = image::imageops::crop_imm(&full, 0, 0, 500, 600).to_image();
        let right = image::imageops::crop_imm(&full, 380, 0, 520, 600).to_image();
        assert_eq!(stitch(&right, &left), Some((full.clone(), (380, 0))));
        let other = RgbaImage::from_pixel(900, 200, Rgba([1, 2, 3, 255]));
        assert_eq!(stitch(&top, &other), None);
    }

    /// Real screenshots from docs/screenshots: timing and an overlay picture for a visual check.
    #[test]
    #[ignore]
    fn real_screens() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots");
        let extra = std::env::var("LAYOUT_IMG").ok();
        for name in [
            "01-capture-hu.png",
            "02-editor-hu.png",
            "04-settings-en.png",
        ]
        .into_iter()
        .map(String::from)
        .chain(extra)
        {
            let name = name.as_str();
            let path = if std::path::Path::new(name).is_absolute() {
                std::path::PathBuf::from(name)
            } else {
                dir.join(name)
            };
            let img = image::open(&path).unwrap().to_rgba8();
            let name = path.file_name().unwrap().to_str().unwrap();
            let t = std::time::Instant::now();
            let objs = detect_objects(&img);
            let t1 = t.elapsed();
            let s = simplify(&img);
            let t2 = t.elapsed() - t1;
            println!(
                "{name} {}x{}: {} objects in {:?}, simplify {} shapes in {:?}",
                img.width(),
                img.height(),
                objs.len(),
                t1,
                s.shapes.len(),
                t2
            );
            let mut ov = img.clone();
            for r in &objs {
                outline(&mut ov, *r, Rgba([255, 0, 255, 255]));
            }
            ov.save(std::env::temp_dir().join(format!("objs-{name}")))
                .unwrap();
            render_simplified(&s, img.width(), img.height())
                .save(std::env::temp_dir().join(format!("simple-{name}")))
                .unwrap();
        }
    }
}
