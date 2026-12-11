//! Scrolling capture: grab a screen region repeatedly while it scrolls and stitch the frames.
//!
//! Matching works on per-row (or per-column) signatures. Rows that stay identical between two
//! frames at the top/bottom (sticky headers, footers) are detected and excluded from matching,
//! then kept only once in the result.

use crate::PxRect;
use image::{RgbaImage, imageops};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

/// Signature of every row (vertical) or column (horizontal), ignoring a right/bottom margin where scrollbars live.
fn signatures(img: &RgbaImage, dir: Direction) -> Vec<u64> {
    let (w, h) = img.dimensions();
    match dir {
        Direction::Vertical => {
            let usable = w.saturating_sub(24).max(1);
            (0..h)
                .map(|y| {
                    let mut s: u64 = 1469598103934665603;
                    for x in (0..usable).step_by(2) {
                        let p = img.get_pixel(x, y);
                        // quantise to tolerate subpixel/ClearType noise
                        let v = ((p[0] as u64 >> 3) << 10)
                            | ((p[1] as u64 >> 3) << 5)
                            | (p[2] as u64 >> 3);
                        s = (s ^ v).wrapping_mul(1099511628211);
                    }
                    s
                })
                .collect()
        }
        Direction::Horizontal => {
            let usable = h.saturating_sub(24).max(1);
            (0..w)
                .map(|x| {
                    let mut s: u64 = 1469598103934665603;
                    for y in (0..usable).step_by(2) {
                        let p = img.get_pixel(x, y);
                        let v = ((p[0] as u64 >> 3) << 10)
                            | ((p[1] as u64 >> 3) << 5)
                            | (p[2] as u64 >> 3);
                        s = (s ^ v).wrapping_mul(1099511628211);
                    }
                    s
                })
                .collect()
        }
    }
}

/// How the next frame relates to the previous one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap {
    /// Scrolled distance in rows/columns (new content height).
    pub shift: usize,
    /// Static band at the start (sticky header) and end (sticky footer).
    pub head: usize,
    pub tail: usize,
}

/// Finds the scroll shift between two equally sized frames. `None` = nothing new (end reached or no match).
pub fn find_overlap(prev: &RgbaImage, next: &RgbaImage, dir: Direction) -> Option<Overlap> {
    if prev.dimensions() != next.dimensions() {
        return None;
    }
    let a = signatures(prev, dir);
    let b = signatures(next, dir);
    let n = a.len();
    if a == b {
        return None;
    }
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (lo, hi) = (head, n - tail);
    if hi <= lo + 8 {
        return None;
    }
    let body_a = &a[lo..hi];
    let body_b = &b[lo..hi];
    let len = body_a.len();
    // distinctive rows only: uniform rows (blank space) would match anything
    let mut best: Option<(usize, f32)> = None;
    for shift in 1..len {
        let overlap = len - shift;
        if overlap < 8.max(len / 10) {
            break;
        }
        let mut same = 0usize;
        let mut informative = 0usize;
        for i in 0..overlap {
            let (x, y) = (body_a[shift + i], body_b[i]);
            let distinct = i == 0 || body_b[i] != body_b[i - 1];
            if distinct {
                informative += 1;
                if x == y {
                    same += 1;
                }
            }
        }
        if informative < 4 {
            continue;
        }
        let score = same as f32 / informative as f32;
        if score > 0.97 && best.map(|(_, s)| score > s).unwrap_or(true) {
            best = Some((shift, score));
            if score >= 0.999 {
                break;
            }
        }
    }
    best.map(|(shift, _)| Overlap { shift, head, tail })
}

/// Accumulates frames into one long image.
pub struct Stitcher {
    dir: Direction,
    /// Content without the sticky footer; the footer is appended at the end.
    body: RgbaImage,
    last: RgbaImage,
    footer: Option<RgbaImage>,
    pub frames: u32,
    pub max_len: u32,
}

impl Stitcher {
    pub fn new(first: RgbaImage, dir: Direction) -> Self {
        Self {
            dir,
            body: first.clone(),
            last: first,
            footer: None,
            frames: 1,
            max_len: 40_000,
        }
    }

    /// Adds a frame; returns `false` when it brought nothing new.
    pub fn push(&mut self, frame: RgbaImage) -> bool {
        let Some(ov) = find_overlap(&self.last, &frame, self.dir) else {
            return false;
        };
        let (w, h) = frame.dimensions();
        match self.dir {
            Direction::Vertical => {
                let tail = ov.tail as u32;
                if self.footer.is_none() && tail > 0 {
                    self.footer = Some(imageops::crop_imm(&frame, 0, h - tail, w, tail).to_image());
                    // body so far must not contain the footer
                    let bh = self.body.height() - tail;
                    self.body = imageops::crop_imm(&self.body, 0, 0, w, bh).to_image();
                }
                let tail = self.footer.as_ref().map(|f| f.height()).unwrap_or(0);
                let new_rows = ov.shift as u32;
                let src_y = h - tail - new_rows;
                let add = imageops::crop_imm(&frame, 0, src_y, w, new_rows).to_image();
                let mut grown = RgbaImage::new(w, self.body.height() + new_rows);
                imageops::replace(&mut grown, &self.body, 0, 0);
                imageops::replace(&mut grown, &add, 0, self.body.height() as i64);
                self.body = grown;
            }
            Direction::Horizontal => {
                let tail = ov.tail as u32;
                if self.footer.is_none() && tail > 0 {
                    self.footer = Some(imageops::crop_imm(&frame, w - tail, 0, tail, h).to_image());
                    let bw = self.body.width() - tail;
                    self.body = imageops::crop_imm(&self.body, 0, 0, bw, h).to_image();
                }
                let tail = self.footer.as_ref().map(|f| f.width()).unwrap_or(0);
                let new_cols = ov.shift as u32;
                let src_x = w - tail - new_cols;
                let add = imageops::crop_imm(&frame, src_x, 0, new_cols, h).to_image();
                let mut grown = RgbaImage::new(self.body.width() + new_cols, h);
                imageops::replace(&mut grown, &self.body, 0, 0);
                imageops::replace(&mut grown, &add, self.body.width() as i64, 0);
                self.body = grown;
            }
        }
        self.last = frame;
        self.frames += 1;
        true
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> u32 {
        match self.dir {
            Direction::Vertical => self.body.height(),
            Direction::Horizontal => self.body.width(),
        }
    }

    pub fn is_full(&self) -> bool {
        self.len() >= self.max_len
    }

    pub fn finish(self) -> RgbaImage {
        let Some(f) = self.footer else {
            return self.body;
        };
        let (w, h) = self.body.dimensions();
        match self.dir {
            Direction::Vertical => {
                let mut out = RgbaImage::new(w, h + f.height());
                imageops::replace(&mut out, &self.body, 0, 0);
                imageops::replace(&mut out, &f, 0, h as i64);
                out
            }
            Direction::Horizontal => {
                let mut out = RgbaImage::new(w + f.width(), h);
                imageops::replace(&mut out, &self.body, 0, 0);
                imageops::replace(&mut out, &f, w as i64, 0);
                out
            }
        }
    }
}

// ------------------------------------------------------------ live capture loop

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Phosframe scrolls with synthetic mouse-wheel input.
    Auto,
    /// The user scrolls; frames are sampled continuously.
    Manual,
}

fn grab(region: PxRect) -> Result<RgbaImage, String> {
    let mon = xcap::Monitor::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| {
            let (x, y, w, h) = (
                m.x().unwrap_or(0),
                m.y().unwrap_or(0),
                m.width().unwrap_or(0) as i32,
                m.height().unwrap_or(0) as i32,
            );
            region.x >= x && region.y >= y && region.x < x + w && region.y < y + h
        })
        .ok_or("region is not on a monitor")?;
    let (mx, my) = (mon.x().unwrap_or(0), mon.y().unwrap_or(0));
    let (mw, mh) = (
        mon.width().unwrap_or(0) as i32,
        mon.height().unwrap_or(0) as i32,
    );
    let w = region.w.min(mx + mw - region.x).max(1) as u32;
    let h = region.h.min(my + mh - region.y).max(1) as u32;
    mon.capture_region((region.x - mx) as u32, (region.y - my) as u32, w, h)
        .map_err(|e| e.to_string())
}

fn wheel(dir: Direction, notches: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
    };
    let flags = match dir {
        Direction::Vertical => MOUSEEVENTF_WHEEL,
        Direction::Horizontal => MOUSEEVENTF_HWHEEL,
    };
    // vertical: negative = down; horizontal: positive = right
    let delta = match dir {
        Direction::Vertical => -120 * notches,
        Direction::Horizontal => 120 * notches,
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                mouseData: delta as u32,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: one well-formed INPUT structure.
    unsafe {
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_down(vk: i32) -> bool {
    // SAFETY: plain Win32 query.
    unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk) as u16 & 0x8000 != 0
    }
}

/// Runs a scrolling capture. Esc or Enter (or `stop`) finishes it; the result is what was gathered so far.
/// `progress(frames, length_px)` is called after each accepted frame.
pub fn run(
    region: PxRect,
    mode: Mode,
    dir: Direction,
    stop: Arc<AtomicBool>,
    progress: impl Fn(u32, u32),
) -> Result<RgbaImage, String> {
    let (cx, cy) = (region.x + region.w / 2, region.y + region.h / 2);
    crate::set_cursor_pos(cx, cy);
    std::thread::sleep(Duration::from_millis(150));
    let mut st = Stitcher::new(grab(region)?, dir);
    progress(st.frames, st.len());
    let mut idle_rounds = 0;
    let stop_keys = || key_down(0x1B) || key_down(0x0D);
    loop {
        if stop.load(Ordering::Relaxed) || stop_keys() || st.is_full() {
            break;
        }
        match mode {
            Mode::Auto => {
                // keep the pointer over the content so the wheel goes to the right window
                crate::set_cursor_pos(cx, cy);
                wheel(dir, 3);
                std::thread::sleep(Duration::from_millis(260));
            }
            Mode::Manual => std::thread::sleep(Duration::from_millis(120)),
        }
        let frame = grab(region)?;
        if st.push(frame) {
            idle_rounds = 0;
            progress(st.frames, st.len());
        } else {
            idle_rounds += 1;
            // auto: 3 wheel turns without new content = end of the page; manual: wait for the user
            if mode == Mode::Auto && idle_rounds >= 3 {
                break;
            }
            if mode == Mode::Manual && idle_rounds > 600 {
                break;
            }
        }
    }
    Ok(st.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// A tall synthetic "document": every row has its own pattern, plus a sticky header and footer.
    fn document(h: u32) -> RgbaImage {
        RgbaImage::from_fn(300, h, |x, y| {
            let v = ((x * 7 + y * 13) ^ (y * 31)) as u8;
            Rgba([v, (y % 251) as u8, ((x + y) % 199) as u8, 255])
        })
    }

    fn viewport(doc: &RgbaImage, top: u32, vh: u32, header: u32, footer: u32) -> RgbaImage {
        let w = doc.width();
        let mut v = imageops::crop_imm(doc, 0, top, w, vh).to_image();
        for y in 0..header {
            for x in 0..w {
                v.put_pixel(x, y, Rgba([10, 200, 10, 255]));
            }
        }
        for y in vh - footer..vh {
            for x in 0..w {
                v.put_pixel(x, y, Rgba([200, 10, (y % 3) as u8, 255]));
            }
        }
        v
    }

    #[test]
    fn stitches_plain_scrolling_exactly() {
        let doc = document(1500);
        let mut st = Stitcher::new(viewport(&doc, 0, 400, 0, 0), Direction::Vertical);
        for top in [130, 260, 390, 520, 650, 780, 910, 1040, 1100] {
            assert!(st.push(viewport(&doc, top, 400, 0, 0)), "frame at {top}");
        }
        assert!(
            !st.push(viewport(&doc, 1100, 400, 0, 0)),
            "same frame adds nothing"
        );
        let out = st.finish();
        assert_eq!(out.height(), 1500);
        assert_eq!(out, doc);
    }

    #[test]
    fn sticky_header_and_footer_are_kept_once() {
        let doc = document(1200);
        let (header, footer) = (40, 30);
        let mut st = Stitcher::new(viewport(&doc, 0, 400, header, footer), Direction::Vertical);
        for top in [100, 200, 300, 400, 500, 600, 700, 800] {
            assert!(
                st.push(viewport(&doc, top, 400, header, footer)),
                "frame at {top}"
            );
        }
        let out = st.finish();
        // header once + document body visible between bars + footer once
        assert_eq!(out.height(), 800 + 400);
        assert_eq!(out.get_pixel(5, 5), &Rgba([10, 200, 10, 255]));
        let body_row = 400 - footer + 100; // a row that only scrolled into view later
        assert_eq!(out.get_pixel(17, body_row), doc.get_pixel(17, body_row));
    }

    #[test]
    fn horizontal_scrolling() {
        let doc = image::imageops::rotate90(&document(1000));
        let w = 300;
        let view = |left: u32| imageops::crop_imm(&doc, left, 0, w, doc.height()).to_image();
        let mut st = Stitcher::new(view(0), Direction::Horizontal);
        for left in [90, 180, 270, 360, 450, 540, 630, 700] {
            assert!(st.push(view(left)));
        }
        assert_eq!(st.finish(), doc);
    }
}
