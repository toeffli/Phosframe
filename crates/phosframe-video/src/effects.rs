//! Cursor highlight and click rings drawn into BGRA frames.

use std::time::Instant;

/// A freehand or arrow stroke drawn on screen while recording (frame pixel coordinates).
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<(f32, f32)>,
    pub bgr: [u8; 3],
    pub width: f32,
    pub arrow: bool,
}

/// Draws a stroke as round-capped segments (+ arrow head).
pub fn draw_stroke(buf: &mut [u8], w: u32, h: u32, s: &Stroke) {
    let r = s.width / 2.0;
    for pair in s.points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(1.0);
        let steps = (len / (r * 0.5).max(0.5)).ceil() as i32;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            disc(
                buf,
                w,
                h,
                (x0 + (x1 - x0) * t) as i32,
                (y0 + (y1 - y0) * t) as i32,
                r,
                s.bgr,
                1.0,
            );
        }
    }
    if s.arrow && s.points.len() >= 2 {
        let (x1, y1) = s.points[s.points.len() - 1];
        let (x0, y0) = s.points[s.points.len().saturating_sub(4)];
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = (dx * dx + dy * dy).sqrt().max(1.0);
        let (ux, uy) = (dx / l, dy / l);
        let head = (s.width * 4.0).max(14.0);
        for side in [-1.0f32, 1.0] {
            let (hx, hy) = (
                x1 - ux * head + side * -uy * head * 0.5,
                y1 - uy * head + side * ux * head * 0.5,
            );
            draw_stroke(
                buf,
                w,
                h,
                &Stroke {
                    points: vec![(x1, y1), (hx, hy)],
                    bgr: s.bgr,
                    width: s.width,
                    arrow: false,
                },
            );
        }
    }
}

#[derive(Default)]
pub struct CursorFx {
    /// New left clicks since the last call (virtual-desktop pixels), for the click log.
    pub new_clicks: Vec<(i32, i32)>,
    rings: Vec<(i32, i32, Instant, bool)>,
    left_down: bool,
    right_down: bool,
}

fn key(vk: i32) -> bool {
    // SAFETY: plain Win32 query.
    unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk) as u16 & 0x8000 != 0
    }
}

fn cursor() -> (i32, i32) {
    let mut p = windows::Win32::Foundation::POINT::default();
    // SAFETY: writes into an owned POINT.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Alpha blend of one BGRA pixel.
fn blend(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, bgr: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || a <= 0.0 {
        return;
    }
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    for k in 0..3 {
        buf[i + k] = (bgr[k] as f32 * a + buf[i + k] as f32 * (1.0 - a)).round() as u8;
    }
}

/// Filled soft disc.
#[allow(clippy::too_many_arguments)]
pub fn disc(buf: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, r: f32, bgr: [u8; 3], alpha: f32) {
    let ri = r.ceil() as i32 + 1;
    for y in cy - ri..=cy + ri {
        for x in cx - ri..=cx + ri {
            let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32).sqrt();
            let a = (r + 0.5 - d).clamp(0.0, 1.0) * alpha;
            blend(buf, w, h, x, y, bgr, a);
        }
    }
}

/// Anti-aliased ring.
#[allow(clippy::too_many_arguments)]
pub fn ring(
    buf: &mut [u8],
    w: u32,
    h: u32,
    cx: i32,
    cy: i32,
    r: f32,
    thickness: f32,
    bgr: [u8; 3],
    alpha: f32,
) {
    let ri = (r + thickness).ceil() as i32 + 1;
    for y in cy - ri..=cy + ri {
        for x in cx - ri..=cx + ri {
            let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32).sqrt();
            let a = (thickness / 2.0 + 0.5 - (d - r).abs()).clamp(0.0, 1.0) * alpha;
            blend(buf, w, h, x, y, bgr, a);
        }
    }
}

impl CursorFx {
    /// `origin`: virtual-desktop position of the frame's top-left pixel.
    pub fn draw(
        &mut self,
        buf: &mut [u8],
        w: u32,
        h: u32,
        origin: (i32, i32),
        highlight: bool,
        clicks: bool,
    ) {
        let (gx, gy) = cursor();
        let (x, y) = (gx - origin.0, gy - origin.1);
        if clicks {
            let (l, r) = (key(0x01), key(0x02));
            if l && !self.left_down {
                self.rings.push((gx, gy, Instant::now(), false));
                self.new_clicks.push((gx, gy));
            }
            if r && !self.right_down {
                self.rings.push((gx, gy, Instant::now(), true));
            }
            self.left_down = l;
            self.right_down = r;
            self.rings
                .retain(|(_, _, t, _)| t.elapsed().as_secs_f32() < 0.6);
            for (rx, ry, t, right) in &self.rings {
                let p = t.elapsed().as_secs_f32() / 0.6;
                let colour = if *right {
                    [0x40, 0x90, 0xFF]
                } else {
                    [0x66, 0xFF, 0x33]
                }; // BGR: amber / phosphor green
                ring(
                    buf,
                    w,
                    h,
                    rx - origin.0,
                    ry - origin.1,
                    8.0 + 28.0 * p,
                    3.0,
                    colour,
                    1.0 - p,
                );
            }
        }
        if highlight {
            disc(buf, w, h, x, y, 22.0, [0x00, 0xE1, 0xFF], 0.28); // yellow halo
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_and_disc_stay_in_bounds_and_blend() {
        let (w, h) = (40u32, 30u32);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        disc(&mut buf, w, h, 2, 2, 10.0, [0, 0, 255], 1.0);
        ring(&mut buf, w, h, 38, 28, 6.0, 2.0, [255, 0, 0], 1.0);
        let px = |x: u32, y: u32| &buf[((y * w + x) * 4) as usize..((y * w + x) * 4) as usize + 3];
        assert_eq!(px(2, 2), &[0, 0, 255], "disc centre");
        assert_eq!(px(20, 15), &[0, 0, 0], "untouched");
        assert!(px(38, 22)[0] > 100, "ring drawn");
    }
}
