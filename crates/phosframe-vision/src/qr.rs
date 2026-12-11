//! QR codes in a picture (offline, `rqrr`): Wi-Fi, links, invoices, parcel tracking …

use image::RgbaImage;

/// Texts of every readable QR code, top to bottom.
pub fn scan(img: &RgbaImage) -> Vec<String> {
    let gray = image::DynamicImage::ImageRgba8(img.clone()).to_luma8();
    let mut prep = rqrr::PreparedImage::prepare(gray);
    let mut found: Vec<(i32, String)> = prep
        .detect_grids()
        .into_iter()
        .filter_map(|g| {
            let y = g.bounds[0].y;
            g.decode().ok().map(|(_, text)| (y, text))
        })
        .collect();
    found.sort_by_key(|(y, _)| *y);
    found.into_iter().map(|(_, t)| t).collect()
}

/// A link that can be opened in the browser (only http/https).
pub fn is_link(s: &str) -> bool {
    let l = s.trim().to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://")) && !l.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qr_image(text: &str, scale: u32) -> RgbaImage {
        let code = qrcode::QrCode::new(text.as_bytes()).unwrap();
        let w = code.width() as u32;
        let colors = code.to_colors();
        let size = (w + 8) * scale;
        RgbaImage::from_fn(size + 200, size + 100, |x, y| {
            let (qx, qy) = (
                (x as i64 - 100) / scale as i64 - 4,
                (y as i64 - 50) / scale as i64 - 4,
            );
            let dark = qx >= 0
                && qy >= 0
                && (qx as u32) < w
                && (qy as u32) < w
                && colors[(qy as u32 * w + qx as u32) as usize] == qrcode::Color::Dark;
            if dark {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn reads_a_qr_code_on_a_screenshot() {
        assert_eq!(
            scan(&qr_image("https://example.org/a?b=1", 4)),
            vec!["https://example.org/a?b=1".to_string()]
        );
        assert_eq!(
            scan(&qr_image("WIFI:S:Iroda;T:WPA;P:titok;;", 3)),
            vec!["WIFI:S:Iroda;T:WPA;P:titok;;".to_string()]
        );
        assert!(
            scan(&RgbaImage::from_pixel(
                200,
                200,
                image::Rgba([255, 255, 255, 255])
            ))
            .is_empty()
        );
        assert!(
            is_link("https://x.y/z") && !is_link("javascript:alert(1)") && !is_link("WIFI:S:x;;")
        );
    }
}
