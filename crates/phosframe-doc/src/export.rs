//! Raster export by file extension.

use image::{ImageFormat, RgbaImage};
use std::path::Path;

/// Extensions offered in "Export" (lower-case, without dot), in menu order.
pub const IMAGE_FORMATS: &[(&str, &[&str])] = &[
    ("PNG", &["png"]),
    ("JPEG", &["jpg", "jpeg"]),
    ("WebP", &["webp"]),
    ("BMP", &["bmp"]),
    ("TIFF", &["tif", "tiff"]),
    ("GIF", &["gif"]),
    ("AVIF (HEIF)", &["avif"]),
    ("HEIC", &["heic"]),
    ("PDF", &["pdf"]),
];

/// One-page PDF with the picture at 96 dpi, lossless (Flate-compressed RGB); transparency becomes white.
pub fn save_pdf(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let (w, h) = img.dimensions();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in img.pixels() {
        let a = p[3] as u32;
        for k in 0..3 {
            rgb.push(((p[k] as u32 * a + 255 * (255 - a)) / 255) as u8);
        }
    }
    let data = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
    let (pw, ph) = (w as f32 * 0.75, h as f32 * 0.75);
    let content = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    let mut obj = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    obj(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").as_bytes());
    let mut img_obj = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", data.len()).into_bytes();
    img_obj.extend_from_slice(&data);
    img_obj.extend_from_slice(b"\nendstream");
    obj(&mut out, &img_obj);
    obj(
        &mut out,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .as_bytes(),
    );
    obj(
        &mut out,
        format!("<< /Producer (Phosframe {}) >>", env!("CARGO_PKG_VERSION")).as_bytes(),
    );
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for o in &offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1,
            offsets.len()
        )
        .as_bytes(),
    );
    std::fs::write(path, out).map_err(|e| e.to_string())
}

/// HEIC through Windows Imaging Component. Needs the "HEIF Image Extensions" and "HEVC Video Extensions"
/// from the Microsoft Store; without them this returns an error and AVIF should be used.
pub fn save_heic(img: &RgbaImage, path: &Path) -> Result<(), String> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::core::HSTRING;
    // WIC wants BGRA
    let mut bgra = img.as_raw().clone();
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    // SAFETY: COM initialised on this thread for the duration of the call; all interfaces are dropped before CoUninitialize.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = (|| -> windows::core::Result<()> {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromFilename(
                &HSTRING::from(path.as_os_str()),
                0x4000_0000, /* GENERIC_WRITE */
            )?;
            let encoder = factory.CreateEncoder(&GUID_ContainerFormatHeif, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(None)?;
            frame.SetSize(img.width(), img.height())?;
            let bitmap = factory.CreateBitmapFromMemory(
                img.width(),
                img.height(),
                &GUID_WICPixelFormat32bppBGRA,
                img.width() * 4,
                &bgra,
            )?;
            frame.WriteSource(&bitmap, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()?;
            Ok(())
        })();
        if init {
            CoUninitialize();
        }
        r.map_err(|e| {
            format!("HEIC: {e} (install \"HEIF Image Extensions\" + \"HEVC Video Extensions\", or export as AVIF)")
        })
    }
}
pub fn format_for(path: &Path) -> Option<ImageFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::WebP,
        "bmp" => ImageFormat::Bmp,
        "tif" | "tiff" => ImageFormat::Tiff,
        "gif" => ImageFormat::Gif,
        "avif" => ImageFormat::Avif,
        _ => return None,
    })
}

/// Runs `write` on a temporary file next to `path` (same extension) and puts the result in place
/// of `path` only when it succeeded. A failed or interrupted export leaves an existing file as it
/// was, and no temporary file behind.
pub fn write_replacing(
    path: &Path,
    write: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut name = format!("{stem}.writing-{}-{nonce:x}", std::process::id());
    if let Some(ext) = path.extension() {
        name.push('.');
        name.push_str(&ext.to_string_lossy());
    }
    let tmp = path.with_file_name(name);
    let res = write(&tmp)
        .and_then(|()| std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display())));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Writes `img` in the format given by the file extension. JPEG/BMP get a white background
/// (they have no alpha); JPEG uses quality 92. An existing file is replaced only by a complete one.
pub fn save_image(img: &RgbaImage, path: &Path) -> Result<(), String> {
    // checked first: an unknown type must not leave anything behind
    if format_for(path).is_none() && !matches!(ext_of(path).as_str(), "pdf" | "heic") {
        return Err(format!("unknown image type: {}", path.display()));
    }
    write_replacing(path, |tmp| write_image(img, tmp))
}

fn ext_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn write_image(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = ext_of(path);
    if ext == "pdf" {
        return save_pdf(img, path);
    }
    if ext == "heic" {
        return save_heic(img, path);
    }
    let fmt = format_for(path).ok_or_else(|| format!("unknown image type: {}", path.display()))?;
    let flatten = || {
        image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
            let p = img.get_pixel(x, y);
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])])
        })
    };
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut w = std::io::BufWriter::new(file);
    match fmt {
        ImageFormat::Jpeg => {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, 92);
            flatten().write_with_encoder(enc).map_err(|e| e.to_string())
        }
        ImageFormat::Bmp => flatten().write_to(&mut w, fmt).map_err(|e| e.to_string()),
        _ => img.write_to(&mut w, fmt).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_save_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(format!("phosframe-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shot.jpg");
        std::fs::write(&path, b"old picture").unwrap();
        // JPEG cannot be wider than 65535 px: the encoder fails
        let wide = RgbaImage::new(70_000, 1);
        assert!(save_image(&wide, &path).is_err());
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        let old = std::fs::read(&path).unwrap();
        save_image(&RgbaImage::new(2, 2), &path).unwrap();
        let new = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(old, b"old picture");
        assert_eq!(names.len(), 1, "no temporary file left: {names:?}");
        assert_eq!(&new[..2], &[0xFF, 0xD8], "replaced by a JPEG");
    }

    #[test]
    fn heic_writes_or_explains() {
        let img = RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]));
        let path = std::env::temp_dir().join(format!("phosframe-exp-{}.heic", std::process::id()));
        match save_image(&img, &path) {
            Ok(()) => {
                let b = std::fs::read(&path).unwrap();
                assert_eq!(&b[4..8], b"ftyp", "ISO-BMFF container");
                eprintln!("HEIC written: {} bytes", b.len());
                let _ = std::fs::remove_file(&path);
            }
            Err(e) => {
                eprintln!("HEIC unavailable: {e}");
                assert!(e.contains("AVIF"), "error explains the fallback: {e}");
            }
        }
    }

    #[test]
    fn pdf_is_well_formed_and_holds_the_pixels() {
        let img = RgbaImage::from_fn(30, 20, |x, y| {
            image::Rgba([x as u8 * 8, y as u8 * 12, 50, 255])
        });
        let path = std::env::temp_dir().join(format!("phosframe-exp-{}.pdf", std::process::id()));
        save_image(&img, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(bytes.starts_with(b"%PDF-1.4") && bytes.ends_with(b"%%EOF\n"));
        // xref offsets (byte positions) point at "N 0 obj"
        let sx = bytes.windows(9).rposition(|w| w == b"startxref").unwrap();
        let tail = std::str::from_utf8(&bytes[sx..]).unwrap();
        let xref_at: usize = tail.lines().nth(1).unwrap().trim().parse().unwrap();
        let table = std::str::from_utf8(&bytes[xref_at..]).unwrap();
        for (n, line) in table.lines().skip(3).take(6).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(
                bytes[off..].starts_with(format!("{} 0 obj", n + 1).as_bytes()),
                "object {}",
                n + 1
            );
        }
        // the image stream inflates back to the RGB pixels
        let start = bytes.windows(7).position(|w| w == b"stream\n").unwrap() + 7;
        let end = start
            + bytes[start..]
                .windows(10)
                .position(|w| w == b"\nendstream")
                .unwrap();
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&bytes[start..end]).unwrap();
        assert_eq!(raw.len(), 30 * 20 * 3);
        assert_eq!(&raw[..3], &[0, 0, 50]);
    }

    #[test]
    fn every_offered_format_writes_a_readable_file() {
        let img = RgbaImage::from_fn(40, 30, |x, y| {
            image::Rgba([x as u8 * 6, y as u8 * 8, 120, if x < 5 { 0 } else { 255 }])
        });
        for (_, exts) in IMAGE_FORMATS
            .iter()
            .filter(|(n, _)| *n != "PDF" && *n != "HEIC")
        {
            let path = std::env::temp_dir().join(format!(
                "phosframe-exp-{}.{}",
                std::process::id(),
                exts[0]
            ));
            save_image(&img, &path).unwrap();
            if exts[0] == "avif" {
                // no AVIF decoder is bundled: check the ISO-BMFF signature instead
                let b = std::fs::read(&path).unwrap();
                assert_eq!(&b[4..12], b"ftypavif");
                let _ = std::fs::remove_file(path);
                continue;
            }
            let back = image::open(&path).unwrap();
            assert_eq!((back.width(), back.height()), (40, 30), "{}", exts[0]);
            if exts[0] == "png" || exts[0] == "webp" || exts[0] == "tif" {
                assert_eq!(back.to_rgba8(), img, "{} is lossless", exts[0]);
            }
            let _ = std::fs::remove_file(path);
        }
    }
}
