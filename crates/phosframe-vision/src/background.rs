//! Background removal without AI: flood fill from the image border over pixels whose colour is
//! within `tolerance` of the border colour they started from. Works well on screenshots and
//! product shots with plain or slightly graded backgrounds.

use image::RgbaImage;
use std::collections::VecDeque;

fn dist(a: [u8; 4], b: [u8; 4]) -> u32 {
    let d = |i: usize| (a[i] as i32 - b[i] as i32).unsigned_abs();
    d(0).max(d(1)).max(d(2))
}

/// Returns a copy where the border-connected background is transparent; edges get a 1-px soft alpha.
pub fn remove_background(img: &RgbaImage, tolerance: u8) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img.clone();
    }
    let idx = |x: u32, y: u32| (y * w + x) as usize;
    let mut bg = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
    let seed = |x: u32, y: u32, q: &mut VecDeque<(u32, u32, [u8; 4])>| {
        q.push_back((x, y, img.get_pixel(x, y).0))
    };
    for x in 0..w {
        seed(x, 0, &mut queue);
        seed(x, h - 1, &mut queue);
    }
    for y in 0..h {
        seed(0, y, &mut queue);
        seed(w - 1, y, &mut queue);
    }
    let tol = tolerance as u32;
    while let Some((x, y, reference)) = queue.pop_front() {
        let i = idx(x, y);
        if bg[i] || dist(img.get_pixel(x, y).0, reference) > tol {
            continue;
        }
        bg[i] = true;
        let px = img.get_pixel(x, y).0;
        if x > 0 {
            queue.push_back((x - 1, y, px));
        }
        if y > 0 {
            queue.push_back((x, y - 1, px));
        }
        if x + 1 < w {
            queue.push_back((x + 1, y, px));
        }
        if y + 1 < h {
            queue.push_back((x, y + 1, px));
        }
    }
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            if bg[idx(x, y)] {
                out.get_pixel_mut(x, y)[3] = 0;
            } else {
                // foreground pixel touching background: soften
                let edge = [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ]
                .iter()
                .any(|&(nx, ny)| nx < w && ny < h && bg[idx(nx, ny)]);
                if edge {
                    let p = out.get_pixel_mut(x, y);
                    p[3] = (p[3] as u32 * 3 / 4) as u8;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn removes_border_connected_background_only() {
        // white background with a slight gradient, a blue box, and a white hole inside the box
        let img = RgbaImage::from_fn(60, 40, |x, y| {
            let inside = (15..45).contains(&x) && (10..30).contains(&y);
            let hole = (28..32).contains(&x) && (18..22).contains(&y);
            if inside && !hole {
                Rgba([20, 60, 200, 255])
            } else {
                Rgba([255 - (x / 10) as u8, 255, 255, 255])
            }
        });
        let out = remove_background(&img, 12);
        assert_eq!(out.get_pixel(0, 0)[3], 0);
        assert_eq!(out.get_pixel(59, 39)[3], 0);
        assert_eq!(out.get_pixel(20, 20)[3], 255, "object kept");
        assert_eq!(
            out.get_pixel(30, 20)[3],
            255,
            "enclosed hole is not background"
        );
    }
}
