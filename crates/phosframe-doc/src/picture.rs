//! Reading pictures for the image viewer: every format of the `image` crate (with the EXIF
//! orientation applied and animated GIFs as frames), anything else through the Windows Imaging
//! Component (HEIC/HEIF, AVIF, JPEG XR, DDS, camera RAW … when Windows has the codec), EXIF details
//! and thumbnails. All decoding is limited in size (files come from anywhere).

use image::{AnimationDecoder, ImageDecoder, RgbaImage};
use std::path::{Path, PathBuf};

/// File extensions the viewer lists (lower case). The `image` crate reads the first group,
/// Windows codecs the rest (when installed).
pub const EXTENSIONS: [&str; 34] = [
    "png", "jpg", "jpeg", "jpe", "jfif", "gif", "bmp", "dib", "tif", "tiff", "webp", "ico", "tga",
    "pnm", "pbm", "pgm", "ppm", "qoi", "hdr", // image crate
    "avif", "heic", "heif", "hif", "jxr", "wdp", "dds", "jxl", // Windows codecs
    "dng", "cr2", "cr3", "nef", "arw", "orf", "rw2", // camera RAW (Raw Image Extension)
];

/// Largest file read (bytes) and picture decoded (pixels per side, bytes in memory).
const MAX_FILE: u64 = 512 * 1024 * 1024;
const MAX_SIDE: u32 = 32768;
const MAX_ALLOC: u64 = 2 * 1024 * 1024 * 1024;
/// Animated GIF: at most this many frames and this much memory for all frames.
const MAX_FRAMES: usize = 2000;
const MAX_ANIM_BYTES: u64 = 1024 * 1024 * 1024;

pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The pictures in the folder of `path`, sorted by name the way Explorer does ("2" before "10").
pub fn siblings(path: &Path) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else {
        return vec![path.to_path_buf()];
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_picture(p))
        .collect();
    v.sort_by(|a, b| natural_cmp(&name_of(a), &name_of(b)));
    if !v.iter().any(|p| p == path) {
        v.push(path.to_path_buf());
    }
    v
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Compares names with numbers by value: "img2" < "img10".
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut n1 = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    n1.push(c);
                    x.next();
                }
                let mut n2 = String::new();
                while let Some(d) = y.peek().copied().filter(char::is_ascii_digit) {
                    n2.push(d);
                    y.next();
                }
                let (t1, t2) = (n1.trim_start_matches('0'), n2.trim_start_matches('0'));
                let o = t1.len().cmp(&t2.len()).then_with(|| t1.cmp(t2));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// A decoded picture.
pub struct Picture {
    /// One frame, or the frames of an animation with their duration in milliseconds.
    pub frames: Vec<(RgbaImage, u32)>,
    /// Format name ("JPEG", "PNG", "HEIF (Windows)" …).
    pub format: String,
    /// Width and height as stored (before the EXIF orientation was applied).
    pub stored_size: (u32, u32),
    /// Camera / EXIF details: (tag, value), in a fixed order.
    pub exif: Vec<(String, String)>,
}

impl Picture {
    pub fn first(&self) -> &RgbaImage {
        &self.frames[0].0
    }
}

fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_image_width = Some(MAX_SIDE);
    l.max_image_height = Some(MAX_SIDE);
    l.max_alloc = Some(MAX_ALLOC);
    l
}

/// Decodes a picture file for viewing.
pub fn load(path: &Path) -> Result<Picture, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_FILE {
        return Err("file too large".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    match load_with_image(&bytes) {
        Ok(p) => Ok(p),
        Err(e1) => load_with_wic(path).map_err(|e2| format!("{e1}; Windows: {e2}")),
    }
}

fn load_with_image(bytes: &[u8]) -> Result<Picture, String> {
    let fmt = image::guess_format(bytes).map_err(|e| e.to_string())?;
    let format = format!("{fmt:?}").to_uppercase();
    if fmt == image::ImageFormat::Gif {
        let mut d = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
            .map_err(|e| e.to_string())?;
        d.set_limits(limits()).map_err(|e| e.to_string())?;
        let size = d.dimensions();
        let mut frames = vec![];
        let mut used = 0u64;
        for f in d.into_frames() {
            let f = f.map_err(|e| e.to_string())?;
            let ms = {
                let (n, den) = f.delay().numer_denom_ms();
                n.checked_div(den).map_or(100, |v| v.max(20))
            };
            let img = f.into_buffer();
            used += img.as_raw().len() as u64;
            if frames.len() >= MAX_FRAMES || used > MAX_ANIM_BYTES {
                break; // a very long animation: the first part is shown
            }
            frames.push((img, ms));
        }
        if frames.is_empty() {
            return Err("GIF without frames".into());
        }
        return Ok(Picture {
            frames,
            format,
            stored_size: size,
            exif: vec![],
        });
    }
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(bytes), fmt);
    r.limits(limits());
    let mut dec = r.into_decoder().map_err(|e| e.to_string())?;
    let stored_size = dec.dimensions();
    let orientation = dec.orientation().ok();
    let exif = dec
        .exif_metadata()
        .ok()
        .flatten()
        .map(|raw| exif_fields(&raw))
        .unwrap_or_default();
    let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    if let Some(o) = orientation {
        img.apply_orientation(o);
    }
    Ok(Picture {
        frames: vec![(img.to_rgba8(), 0)],
        format,
        stored_size,
        exif,
    })
}

/// EXIF details shown in the info panel (camera, exposure, date, GPS).
fn exif_fields(raw: &[u8]) -> Vec<(String, String)> {
    use exif::{In, Tag};
    let Ok(e) = exif::Reader::new().read_raw(raw.to_vec()) else {
        return vec![];
    };
    let tags = [
        Tag::Make,
        Tag::Model,
        Tag::LensModel,
        Tag::DateTimeOriginal,
        Tag::ExposureTime,
        Tag::FNumber,
        Tag::PhotographicSensitivity,
        Tag::FocalLength,
        Tag::Flash,
        Tag::WhiteBalance,
        Tag::Software,
        Tag::Artist,
        Tag::Copyright,
        Tag::GPSLatitude,
        Tag::GPSLongitude,
        Tag::GPSAltitude,
    ];
    let mut out = vec![];
    for t in tags {
        if let Some(f) = e.get_field(t, In::PRIMARY) {
            let mut v = f.display_value().with_unit(&e).to_string();
            if matches!(t, Tag::GPSLatitude | Tag::GPSLongitude) {
                let r = if t == Tag::GPSLatitude {
                    Tag::GPSLatitudeRef
                } else {
                    Tag::GPSLongitudeRef
                };
                if let Some(rf) = e.get_field(r, In::PRIMARY) {
                    v = format!("{v} {}", rf.display_value());
                }
            }
            let v = v.trim_matches('"').trim().to_owned();
            if !v.is_empty() {
                out.push((format!("{t}"), v));
            }
        }
    }
    out
}

/// Windows Imaging Component: HEIC, AVIF, JXR, DDS, RAW … (whatever codecs Windows has).
fn load_with_wic(path: &Path) -> Result<Picture, String> {
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::core::HSTRING;
    // SAFETY: COM on this thread; every interface is dropped at the end of the block.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| -> windows::core::Result<Picture> {
            let f: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let dec = f.CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let fmt = dec.GetContainerFormat().ok();
            let frame = dec.GetFrame(0)?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h)?;
            if w == 0
                || h == 0
                || w > MAX_SIDE
                || h > MAX_SIDE
                || w as u64 * h as u64 * 4 > MAX_ALLOC
            {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x8007_000Eu32 as i32, // E_OUTOFMEMORY: too large
                )));
            }
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut buf = vec![0u8; (w * h * 4) as usize];
            conv.CopyPixels(std::ptr::null(), w * 4, &mut buf)?;
            let img = RgbaImage::from_raw(w, h, buf).ok_or_else(windows::core::Error::empty)?;
            let name = match fmt {
                Some(g) if g == GUID_ContainerFormatHeif => "HEIF",
                Some(g) if g == GUID_ContainerFormatWmp => "JPEG XR",
                Some(g) if g == GUID_ContainerFormatDds => "DDS",
                Some(g) if g == GUID_ContainerFormatAdng => "DNG",
                _ => "Windows codec",
            };
            Ok(Picture {
                frames: vec![(img, 0)],
                format: name.into(),
                stored_size: (w, h),
                exif: vec![],
            })
        })();
        r.map_err(|e| e.message().to_string())
    }
}

/// A small picture (longest side `size`) for thumbnail strips.
pub fn thumbnail(path: &Path, size: u32) -> Result<RgbaImage, String> {
    // Windows decodes at reduced size where the format allows it (JPEG: scaled DCT), so a 50 MP
    // photo never needs its full resolution in memory; GIFs give only their first frame
    let img = match thumbnail_wic(path, size) {
        Ok(img) => {
            // WIC does not turn the picture: the EXIF orientation comes from the file header
            let mut d = image::DynamicImage::ImageRgba8(img);
            if let Some(o) = header_orientation(path) {
                d.apply_orientation(o);
            }
            d.to_rgba8()
        }
        Err(_) => {
            let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
            if len > MAX_FILE {
                return Err("file too large".into());
            }
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let mut r = image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()
                .map_err(|e| e.to_string())?;
            r.limits(limits());
            let mut dec = r.into_decoder().map_err(|e| e.to_string())?;
            let o = dec.orientation().ok();
            // first frame only (GIF, animated WebP)
            let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
            if let Some(o) = o {
                img.apply_orientation(o);
            }
            img.to_rgba8()
        }
    };
    let (w, h) = (img.width().max(1), img.height().max(1));
    let k = (size as f32 / w.max(h) as f32).min(1.0);
    let (tw, th) = (
        ((w as f32 * k) as u32).max(1),
        ((h as f32 * k) as u32).max(1),
    );
    Ok(image::imageops::thumbnail(&img, tw, th))
}

/// EXIF orientation of a picture, read from its header only.
fn header_orientation(path: &Path) -> Option<image::metadata::Orientation> {
    let f = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut r = image::ImageReader::new(f).with_guessed_format().ok()?;
    r.limits(limits());
    r.into_decoder().ok()?.orientation().ok()
}

/// Thumbnail through WIC's scaler (reduced-size decoding for JPEG), first frame.
fn thumbnail_wic(path: &Path, size: u32) -> Result<RgbaImage, String> {
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::core::HSTRING;
    // SAFETY: COM on this thread; every interface is dropped at the end of the block.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| -> windows::core::Result<RgbaImage> {
            let f: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let dec = f.CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = dec.GetFrame(0)?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h)?;
            if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
                return Err(windows::core::Error::empty());
            }
            let k = (size as f64 / w.max(h) as f64).min(1.0);
            let (tw, th) = (
                ((w as f64 * k).round() as u32).max(1),
                ((h as f64 * k).round() as u32).max(1),
            );
            let scaler = f.CreateBitmapScaler()?;
            scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant)?;
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut buf = vec![0u8; (tw * th * 4) as usize];
            conv.CopyPixels(std::ptr::null(), tw * 4, &mut buf)?;
            RgbaImage::from_raw(tw, th, buf).ok_or_else(windows::core::Error::empty)
        })();
        r.map_err(|e| e.message().to_string())
    }
}

/// How a turned / mirrored picture was saved.
#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    /// JPEG: only the EXIF orientation changed; pixels and all metadata are untouched.
    Orientation,
    /// PNG written again: same pixels and bit depth, colour profile, text, resolution, colour chunks.
    Lossless,
}

/// Why a turn / mirror cannot be saved into the file.
#[derive(Debug, PartialEq, Eq)]
pub enum SaveRefused {
    /// Anything but JPEG and still PNG without EXIF (see `save_transformed`).
    Unsupported,
    /// JPEG whose EXIF block has no orientation entry to change (would need re-encoding).
    NoLosslessJpeg,
    Failed(String),
}

/// Turns (quarter turns clockwise) and mirrors the picture file `path` the way the viewer shows
/// it, without losing anything. An allow-list of exactly two cases:
/// - JPEG: only its EXIF orientation is rewritten (pixels and all metadata untouched);
/// - still PNG without an eXIf chunk: the same pixels again (same bit depth, colour profile) with
///   its text, resolution and colour chunks copied back.
///
/// Everything else is refused (animated PNG, PNG with EXIF, TIFF, ICO, BMP, GIF, TGA, QOI, PNM,
/// WebP, Windows-codec formats): rewriting them would change or drop something. Written to a
/// temporary file next to it and then moved over the original, so a failure never damages it.
pub fn save_transformed(
    path: &Path,
    rot: u8,
    flip_h: bool,
    flip_v: bool,
) -> Result<Saved, SaveRefused> {
    use image::ImageFormat as F;
    let fail = |e: String| SaveRefused::Failed(e);
    let bytes = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
    let fmt = image::guess_format(&bytes).map_err(|_| SaveRefused::Unsupported)?;
    let temp = path.with_file_name(format!(
        ".{}.slipsave",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    let commit = |data: &[u8]| -> Result<(), SaveRefused> {
        std::fs::write(&temp, data).map_err(|e| fail(e.to_string()))?;
        std::fs::rename(&temp, path).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            fail(e.to_string())
        })
    };
    match fmt {
        F::Jpeg => {
            let current = jpeg_orientation(&bytes).unwrap_or(1);
            let new = compose_orientation(current, rot, flip_h, flip_v);
            let out = set_jpeg_orientation(&bytes, new).ok_or(SaveRefused::NoLosslessJpeg)?;
            commit(&out)?;
            Ok(Saved::Orientation)
        }
        // a still PNG whose chunks Phosframe can all write back: animations (acTL) would lose
        // frames, an eXIf orientation would no longer match the turned pixels
        F::Png if !png_has_chunk(&bytes, b"acTL") && !png_has_chunk(&bytes, b"eXIf") => {
            // palette and 1/2/4-bit grey PNGs keep their colour type and bit depth
            if let Some(out) = png_turn_packed(&bytes, rot, flip_h, flip_v).map_err(fail)? {
                commit(&out)?;
                return Ok(Saved::Lossless);
            }
            let mut r = image::ImageReader::with_format(std::io::Cursor::new(&bytes), fmt);
            r.limits(limits());
            let mut dec = r.into_decoder().map_err(|e| fail(e.to_string()))?;
            let icc = dec.icc_profile().ok().flatten();
            let mut img =
                image::DynamicImage::from_decoder(dec).map_err(|e| fail(e.to_string()))?;
            img = match rot % 4 {
                1 => img.rotate90(),
                2 => img.rotate180(),
                3 => img.rotate270(),
                _ => img,
            };
            if flip_h {
                img = img.fliph();
            }
            if flip_v {
                img = img.flipv();
            }
            let mut out = Vec::new();
            {
                use image::ImageEncoder;
                let mut enc = image::codecs::png::PngEncoder::new(&mut out);
                if let Some(icc) = icc {
                    let _ = enc.set_icc_profile(icc);
                }
                img.write_with_encoder(enc)
                    .map_err(|e| fail(e.to_string()))?;
                // text, resolution, gamma, time … from the original (resolution turned with it)
                out = png_copy_chunks(&bytes, &out, rot % 2 == 1);
            }
            commit(&out)?;
            Ok(Saved::Lossless)
        }
        _ => Err(SaveRefused::Unsupported),
    }
}

/// The PNG `encoded` with the ancillary chunks of `original` that do not depend on how the pixels
/// are stored: tEXt, zTXt, iTXt, pHYs (x and y swapped for a quarter turn), gAMA, cHRM, sRGB,
/// tIME, eXIf. They go in before the first IDAT. iCCP is written by the encoder already.
pub fn png_copy_chunks(original: &[u8], encoded: &[u8], swap_xy: bool) -> Vec<u8> {
    png_copy_chunks_with(original, encoded, swap_xy, &[])
}

/// `png_copy_chunks`, also copying the chunk types in `extra` (for a re-encoded picture of the
/// same colour type: iCCP, bKGD, sBIT, hIST, sPLT stay valid).
fn png_copy_chunks_with(
    original: &[u8],
    encoded: &[u8],
    swap_xy: bool,
    extra_types: &[&[u8; 4]],
) -> Vec<u8> {
    const BASE: [&[u8; 4]; 9] = [
        b"tEXt", b"zTXt", b"iTXt", b"pHYs", b"gAMA", b"cHRM", b"sRGB", b"tIME", b"eXIf",
    ];
    let keep: Vec<&[u8; 4]> = BASE
        .iter()
        .copied()
        .chain(extra_types.iter().copied())
        .collect();
    let chunks = |b: &[u8]| -> Vec<(usize, usize, [u8; 4])> {
        // (start, end, type) of every chunk after the 8-byte signature
        let mut v = vec![];
        let mut i = 8;
        while i + 12 <= b.len() {
            let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
            let end = i + 12 + len;
            if end > b.len() {
                break;
            }
            v.push((i, end, [b[i + 4], b[i + 5], b[i + 6], b[i + 7]]));
            i = end;
        }
        v
    };
    let mut extra: Vec<u8> = vec![];
    for (a, e, t) in chunks(original) {
        if !keep.iter().any(|k| **k == t) {
            continue;
        }
        if &t == b"pHYs" && swap_xy && e - a == 12 + 9 {
            let d = &original[a + 8..a + 17];
            let mut data = vec![];
            data.extend(&d[4..8]);
            data.extend(&d[0..4]);
            data.push(d[8]);
            extra.extend((data.len() as u32).to_be_bytes());
            let mut td = t.to_vec();
            td.extend(&data);
            extra.extend(b"pHYs");
            extra.extend(&data);
            extra.extend(crc32(&td).to_be_bytes());
        } else {
            extra.extend(&original[a..e]);
        }
    }
    let Some(&(idat, _, _)) = chunks(encoded).iter().find(|c| &c.2 == b"IDAT") else {
        return encoded.to_vec();
    };
    let mut out = encoded[..idat].to_vec();
    out.extend(extra);
    out.extend(&encoded[idat..]);
    out
}

/// Turns a palette PNG, or a grey PNG with fewer than 8 bits, keeping its colour type, bit depth,
/// palette and transparency. Ok(None): another colour type (the generic path handles it).
fn png_turn_packed(
    bytes: &[u8],
    rot: u8,
    flip_h: bool,
    flip_v: bool,
) -> Result<Option<Vec<u8>>, String> {
    use png::{BitDepth, ColorType, Transformations};
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(Transformations::IDENTITY);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let (w, h, ct, depth) = {
        let i = r.info();
        (i.width, i.height, i.color_type, i.bit_depth)
    };
    let packed = ct == ColorType::Indexed || (ct == ColorType::Grayscale && (depth as u8) < 8);
    if !packed || w > MAX_SIDE || h > MAX_SIDE {
        return Ok(None);
    }
    let (palette, trns) = {
        let i = r.info();
        (
            i.palette.as_ref().map(|p| p.to_vec()),
            i.trns.as_ref().map(|t| t.to_vec()),
        )
    };
    let size = r.output_buffer_size().ok_or("size")?;
    let mut buf = vec![0u8; size];
    let frame = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let bits = depth as u8 as usize;
    let line = frame.line_size;
    // one byte per pixel (palette index or grey level), turned like any grey picture
    let mut vals = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        let row = &buf[y * line..(y + 1) * line];
        for x in 0..w as usize {
            let bit = x * bits;
            let v = (row[bit / 8] >> (8 - bits - bit % 8)) & ((1u16 << bits) - 1) as u8;
            vals.push(v);
        }
    }
    let mut g = image::GrayImage::from_raw(w, h, vals).ok_or("buffer")?;
    g = match rot % 4 {
        1 => image::imageops::rotate90(&g),
        2 => image::imageops::rotate180(&g),
        3 => image::imageops::rotate270(&g),
        _ => g,
    };
    if flip_h {
        image::imageops::flip_horizontal_in_place(&mut g);
    }
    if flip_v {
        image::imageops::flip_vertical_in_place(&mut g);
    }
    let (nw, nh) = g.dimensions();
    let nline = (nw as usize * bits).div_ceil(8);
    let mut data = vec![0u8; nline * nh as usize];
    for (y, row) in data.chunks_mut(nline).enumerate() {
        for x in 0..nw as usize {
            let v = g.get_pixel(x as u32, y as u32).0[0];
            let bit = x * bits;
            row[bit / 8] |= v << (8 - bits - bit % 8);
        }
    }
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, nw, nh);
        e.set_color(ct);
        e.set_depth(match bits {
            1 => BitDepth::One,
            2 => BitDepth::Two,
            4 => BitDepth::Four,
            _ => BitDepth::Eight,
        });
        if let Some(p) = palette {
            e.set_palette(p);
        }
        if let Some(mut t) = trns {
            // the decoder keeps a grey key as one byte (below 16 bits), but the file needs the
            // two-byte form: written as read, the chunk is truncated and the PNG invalid
            if ct == ColorType::Grayscale && t.len() == 1 {
                t = vec![0, t[0]];
            }
            e.set_trns(t);
        }
        let mut wr = e.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(&data).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    Ok(Some(png_copy_chunks_with(
        bytes,
        &out,
        rot % 2 == 1,
        &[b"iCCP", b"bKGD", b"sBIT", b"hIST", b"sPLT"],
    )))
}

/// True when the PNG `b` contains a chunk of type `t`.
fn png_has_chunk(b: &[u8], t: &[u8; 4]) -> bool {
    let mut i = 8;
    while i + 12 <= b.len() {
        let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        if &b[i + 4..i + 8] == t {
            return true;
        }
        if &b[i + 4..i + 8] == b"IEND" {
            break;
        }
        i += 12 + len;
    }
    false
}

/// CRC-32 as PNG uses it.
fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// The EXIF orientation that shows the stored pixels the way orientation `current` followed by
/// the viewer's turn / mirror does (found by trying all eight on a small asymmetric picture).
pub fn compose_orientation(current: u8, rot: u8, flip_h: bool, flip_v: bool) -> u8 {
    use image::metadata::Orientation;
    let probe = image::DynamicImage::ImageRgba8(RgbaImage::from_fn(3, 2, |x, y| {
        image::Rgba([(x * 40 + y * 120) as u8, 0, 0, 255])
    }));
    let show = |o: u8| {
        let mut d = probe.clone();
        if let Some(o) = Orientation::from_exif(o) {
            d.apply_orientation(o);
        }
        d
    };
    let mut want = show(current);
    want = match rot % 4 {
        1 => want.rotate90(),
        2 => want.rotate180(),
        3 => want.rotate270(),
        _ => want,
    };
    if flip_h {
        want = want.fliph();
    }
    if flip_v {
        want = want.flipv();
    }
    (1..=8u8)
        .find(|o| show(*o).as_bytes() == want.as_bytes() && show(*o).width() == want.width())
        .unwrap_or(1)
}

/// Position of the EXIF orientation value in a JPEG (file offset, little endian?), if present;
/// or where the EXIF block is missing entirely: None.
fn jpeg_exif(bytes: &[u8]) -> Option<(usize, Option<(usize, bool)>)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 4 <= bytes.len() && bytes[i] == 0xFF {
        let marker = bytes[i + 1];
        if marker == 0xDA || marker == 0xD9 {
            break; // image data: no EXIF before it
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        let seg = i + 4;
        if marker == 0xE1 && bytes.get(seg..seg + 6) == Some(b"Exif\0\0") {
            let t = seg + 6;
            let le = match bytes.get(t..t + 2)? {
                b"II" => true,
                b"MM" => false,
                _ => return Some((i, None)),
            };
            let u16_at = |o: usize| -> Option<u16> {
                let b = bytes.get(o..o + 2)?;
                Some(if le {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                })
            };
            let u32_at = |o: usize| -> Option<u32> {
                let b = bytes.get(o..o + 4)?;
                let a = [b[0], b[1], b[2], b[3]];
                Some(if le {
                    u32::from_le_bytes(a)
                } else {
                    u32::from_be_bytes(a)
                })
            };
            let ifd = t + u32_at(t + 4)? as usize;
            let n = u16_at(ifd)? as usize;
            for e in 0..n {
                let ent = ifd + 2 + e * 12;
                if ent + 12 > seg - 2 + len {
                    break;
                }
                if u16_at(ent)? == 0x0112 && u16_at(ent + 2)? == 3 {
                    return Some((i, Some((ent + 8, le))));
                }
            }
            return Some((i, None));
        }
        i += 2 + len;
    }
    Some((usize::MAX, None))
}

fn jpeg_orientation(bytes: &[u8]) -> Option<u8> {
    let (_, Some((at, le))) = jpeg_exif(bytes)? else {
        return None;
    };
    let v = if le {
        u16::from_le_bytes([bytes[at], bytes[at + 1]])
    } else {
        u16::from_be_bytes([bytes[at], bytes[at + 1]])
    };
    (1..=8).contains(&v).then_some(v as u8)
}

/// The JPEG with orientation `o`: the existing value changed in place, or a small EXIF block
/// added when there is none. None when an EXIF block exists without an orientation entry.
fn set_jpeg_orientation(bytes: &[u8], o: u8) -> Option<Vec<u8>> {
    match jpeg_exif(bytes)? {
        (_, Some((at, le))) => {
            let mut out = bytes.to_vec();
            let v = o as u16;
            out[at..at + 2].copy_from_slice(&if le { v.to_le_bytes() } else { v.to_be_bytes() });
            Some(out)
        }
        (usize::MAX, None) => {
            // no EXIF at all: insert one with just the orientation right after SOI
            let mut tiff: Vec<u8> = b"II*\0".to_vec();
            tiff.extend(8u32.to_le_bytes());
            tiff.extend(1u16.to_le_bytes());
            tiff.extend(0x0112u16.to_le_bytes());
            tiff.extend(3u16.to_le_bytes());
            tiff.extend(1u32.to_le_bytes());
            tiff.extend((o as u16).to_le_bytes());
            tiff.extend(0u16.to_le_bytes());
            tiff.extend(0u32.to_le_bytes());
            let mut app1 = b"Exif\0\0".to_vec();
            app1.extend(tiff);
            let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
            out.extend(((app1.len() + 2) as u16).to_be_bytes());
            out.extend(app1);
            out.extend(&bytes[2..]);
            Some(out)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_and_folder_listing() {
        let mut v = vec!["img10.png", "img2.png", "Img1.jpg", "a.png"];
        v.sort_by(|a, b| natural_cmp(&a.to_lowercase(), &b.to_lowercase()));
        assert_eq!(v, vec!["a.png", "Img1.jpg", "img2.png", "img10.png"]);
        let d = std::env::temp_dir().join(format!("sl-viewer-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["b10.png", "b2.png", "notes.txt"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let s = siblings(&d.join("b2.png"));
        let names: Vec<_> = s
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(names, vec!["b2.png", "b10.png"]);
    }

    #[test]
    fn decodes_with_orientation_frames_and_thumbnail() {
        let d = std::env::temp_dir().join(format!("sl-viewer2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // PNG
        let p = d.join("a.png");
        RgbaImage::from_pixel(300, 200, image::Rgba([10, 20, 30, 255]))
            .save(&p)
            .unwrap();
        let pic = load(&p).unwrap();
        assert_eq!((pic.first().width(), pic.format.as_str()), (300, "PNG"));
        let t = thumbnail(&p, 96).unwrap();
        assert_eq!((t.width(), t.height()), (96, 64));
        // animated GIF: 3 frames
        let g = d.join("anim.gif");
        {
            let f = std::fs::File::create(&g).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(f);
            for c in [0u8, 120, 240] {
                let fr = image::Frame::from_parts(
                    RgbaImage::from_pixel(8, 8, image::Rgba([c, 0, 0, 255])),
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(150, 1),
                );
                enc.encode_frame(fr).unwrap();
            }
        }
        let pic = load(&g).unwrap();
        assert_eq!(pic.frames.len(), 3);
        assert_eq!(pic.frames[1].1, 150);
        // JPEG with EXIF: orientation 6 (turned 90° clockwise) and the camera make
        let j = d.join("photo.jpg");
        {
            let mut jpg = vec![];
            image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                300,
                200,
                image::Rgba([200, 10, 10, 255]),
            ))
            .to_rgb8()
            .write_to(
                &mut std::io::Cursor::new(&mut jpg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
            let mut tiff: Vec<u8> = b"II*\0".to_vec();
            tiff.extend(8u32.to_le_bytes()); // first IFD at 8
            tiff.extend(2u16.to_le_bytes()); // 2 entries
            // Make: ASCII, 8 bytes, stored after the IFD (8 + 2 + 2*12 + 4 = 38)
            tiff.extend(0x010Fu16.to_le_bytes());
            tiff.extend(2u16.to_le_bytes());
            tiff.extend(8u32.to_le_bytes());
            tiff.extend(38u32.to_le_bytes());
            // Orientation: SHORT 6
            tiff.extend(0x0112u16.to_le_bytes());
            tiff.extend(3u16.to_le_bytes());
            tiff.extend(1u32.to_le_bytes());
            tiff.extend(6u16.to_le_bytes());
            tiff.extend(0u16.to_le_bytes());
            tiff.extend(0u32.to_le_bytes()); // no next IFD
            tiff.extend(b"TestCam\0");
            let mut app1 = b"Exif\0\0".to_vec();
            app1.extend(&tiff);
            let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
            out.extend(((app1.len() + 2) as u16).to_be_bytes());
            out.extend(&app1);
            out.extend(&jpg[2..]);
            std::fs::write(&j, out).unwrap();
        }
        let pic = load(&j).unwrap();
        assert_eq!(
            (pic.first().width(), pic.first().height()),
            (200, 300),
            "EXIF orientation applied"
        );
        assert_eq!(pic.stored_size, (300, 200));
        assert!(
            pic.exif
                .iter()
                .any(|(k, v)| k == "Make" && v.contains("TestCam")),
            "{:?}",
            pic.exif
        );
        // saving a turn: JPEG only changes its EXIF orientation (6 + right turn = 3), pixels and the
        // camera make stay; the file is replaced in one step
        let before = std::fs::read(&j).unwrap();
        assert_eq!(
            save_transformed(&j, 1, false, false),
            Ok(Saved::Orientation)
        );
        let after = std::fs::read(&j).unwrap();
        assert_eq!(before.len(), after.len(), "only two bytes change");
        assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(jpeg_orientation(&after), Some(3));
        let pic = load(&j).unwrap();
        assert_eq!((pic.first().width(), pic.first().height()), (300, 200));
        assert!(
            pic.exif
                .iter()
                .any(|(k, v)| k == "Make" && v.contains("TestCam"))
        );
        // JPEG without EXIF: a small EXIF block is added, the image data is untouched
        let plain = d.join("plain.jpg");
        image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(40, 20, image::Rgba([1, 2, 3, 255])))
            .to_rgb8()
            .save(&plain)
            .unwrap();
        let before = std::fs::read(&plain).unwrap();
        assert_eq!(
            save_transformed(&plain, 1, false, false),
            Ok(Saved::Orientation)
        );
        let after = std::fs::read(&plain).unwrap();
        assert!(after.ends_with(&before[2..]));
        assert_eq!(load(&plain).unwrap().first().width(), 20);
        // 16-bit PNG keeps its bit depth
        let p16 = d.join("deep.png");
        image::DynamicImage::ImageRgba16(image::ImageBuffer::from_pixel(
            30,
            10,
            image::Rgba([60000u16, 1, 2, 65535]),
        ))
        .save(&p16)
        .unwrap();
        assert_eq!(save_transformed(&p16, 1, true, false), Ok(Saved::Lossless));
        let back = image::open(&p16).unwrap();
        assert_eq!(
            (back.width(), back.height(), back.color()),
            (10, 30, image::ColorType::Rgba16)
        );
        assert!(!d.join(".deep.png.slipsave").exists());
        // PNG text and resolution survive a turn (resolution x/y swapped), CRCs valid
        let meta = d.join("meta.png");
        {
            let mut png = vec![];
            RgbaImage::from_pixel(40, 10, image::Rgba([5, 6, 7, 255]))
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
            let chunk = |t: &[u8; 4], data: &[u8]| {
                let mut c = (data.len() as u32).to_be_bytes().to_vec();
                let mut td = t.to_vec();
                td.extend(data);
                c.extend(&td);
                c.extend(crc32(&td).to_be_bytes());
                c
            };
            let mut phys = 11811u32.to_be_bytes().to_vec(); // x: 300 dpi
            phys.extend(3937u32.to_be_bytes()); // y: 100 dpi
            phys.push(1);
            let mut extra = chunk(b"tEXt", b"Author\0Andor");
            extra.extend(chunk(b"pHYs", &phys));
            let src = png_copy_chunks(&[&png[..8], &extra[..], &png[8..]].concat(), &png, false);
            std::fs::write(&meta, src).unwrap();
        }
        assert_eq!(
            save_transformed(&meta, 1, false, false),
            Ok(Saved::Lossless)
        );
        let b = std::fs::read(&meta).unwrap();
        let find = |t: &[u8]| b.windows(t.len()).position(|w| w == t);
        assert!(
            find(b"Author\0Andor").is_some(),
            "tEXt kept: {:?}",
            String::from_utf8_lossy(&b)
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .take(80)
                .collect::<String>()
        );
        let ph = find(b"pHYs").expect("pHYs kept") + 4;
        assert_eq!(
            u32::from_be_bytes([b[ph], b[ph + 1], b[ph + 2], b[ph + 3]]),
            3937,
            "x/y swapped"
        );
        let crc_at = ph + 9;
        let mut td = b"pHYs".to_vec();
        td.extend(&b[ph..ph + 9]);
        assert_eq!(&b[crc_at..crc_at + 4], &crc32(&td).to_be_bytes());
        assert_eq!(image::open(&meta).unwrap().width(), 10);
        // formats that would lose pages, sizes or resolution are refused
        for (name, fmt) in [
            ("t.tiff", image::ImageFormat::Tiff),
            ("i.ico", image::ImageFormat::Ico),
            ("b.bmp", image::ImageFormat::Bmp),
            ("q.qoi", image::ImageFormat::Qoi),
            ("t.tga", image::ImageFormat::Tga),
            ("p.pbm", image::ImageFormat::Pnm),
        ] {
            let f = d.join(name);
            if fmt == image::ImageFormat::Pnm {
                std::fs::write(&f, b"P1\n2 2\n0 1\n1 0\n").unwrap(); // a plain PBM
            } else {
                image::DynamicImage::ImageRgba8(RgbaImage::new(16, 16))
                    .save_with_format(&f, fmt)
                    .unwrap();
            }
            let before = std::fs::read(&f).unwrap();
            assert_eq!(
                save_transformed(&f, 1, false, false),
                Err(SaveRefused::Unsupported),
                "{name}"
            );
            assert_eq!(std::fs::read(&f).unwrap(), before, "{name} untouched");
        }
        // animated PNG (acTL) and PNG with EXIF (eXIf) are refused too
        for (t, data) in [
            (b"acTL", vec![0u8, 0, 0, 3, 0, 0, 0, 0]),
            (b"eXIf", b"MM\0*\0\0\0\x08\0\0".to_vec()),
        ] {
            let f = d.join(format!("{}.png", String::from_utf8_lossy(t)));
            let mut png = vec![];
            RgbaImage::new(4, 4)
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
            let mut td = t.to_vec();
            td.extend(&data);
            let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
            chunk.extend(&td);
            chunk.extend(crc32(&td).to_be_bytes());
            // right after IHDR (8 + 25 bytes)
            let src = [&png[..33], &chunk[..], &png[33..]].concat();
            std::fs::write(&f, &src).unwrap();
            assert_eq!(
                save_transformed(&f, 1, false, false),
                Err(SaveRefused::Unsupported)
            );
            assert_eq!(std::fs::read(&f).unwrap(), src);
        }
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        // palette (4 bit, with transparency) and 1-bit grey PNGs keep colour type and depth
        for (name, ct, depth, bits) in [
            (
                "pal4.png",
                png::ColorType::Indexed,
                png::BitDepth::Four,
                4usize,
            ),
            (
                "grey1.png",
                png::ColorType::Grayscale,
                png::BitDepth::One,
                1usize,
            ),
        ] {
            let f = d.join(name);
            let (w, h) = (5u32, 3u32);
            let val = |x: u32, y: u32| ((x + 2 * y) % (1 << bits)) as u8;
            let line = (w as usize * bits).div_ceil(8);
            let mut data = vec![0u8; line * h as usize];
            for y in 0..h {
                for x in 0..w {
                    let bit = x as usize * bits;
                    data[y as usize * line + bit / 8] |= val(x, y) << (8 - bits - bit % 8);
                }
            }
            let mut out = Vec::new();
            {
                let mut e = png::Encoder::new(&mut out, w, h);
                e.set_color(ct);
                e.set_depth(depth);
                if ct == png::ColorType::Indexed {
                    e.set_palette(
                        (0..16u8)
                            .flat_map(|i| [i * 16, 255 - i * 16, i])
                            .collect::<Vec<u8>>(),
                    );
                    e.set_trns(vec![0u8, 128]);
                }
                let mut wr = e.write_header().unwrap();
                wr.write_image_data(&data).unwrap();
                wr.finish().unwrap();
            }
            std::fs::write(&f, &out).unwrap();
            let before = load(&f).unwrap().first().clone();
            assert_eq!(
                save_transformed(&f, 1, false, false),
                Ok(Saved::Lossless),
                "{name}"
            );
            let b = std::fs::read(&f).unwrap();
            let mut dd = png::Decoder::new(std::io::Cursor::new(&b));
            dd.set_transformations(png::Transformations::IDENTITY);
            let r = dd.read_info().unwrap();
            let i = r.info();
            assert_eq!(
                (i.width, i.height, i.color_type, i.bit_depth),
                (h, w, ct, depth),
                "{name}"
            );
            if ct == png::ColorType::Indexed {
                assert_eq!(i.trns.as_deref(), Some(&[0u8, 128][..]));
                assert_eq!(i.palette.as_ref().map(|p| p.len()), Some(48));
            }
            // the same colours, turned right
            let after = load(&f).unwrap().first().clone();
            assert_eq!(after, image::imageops::rotate90(&before), "{name}");
        }
        // an animation is not flattened
        assert_eq!(
            save_transformed(&g, 1, false, false),
            Err(SaveRefused::Unsupported)
        );
        assert_eq!(load(&g).unwrap().frames.len(), 3);
        // orientation arithmetic
        assert_eq!(compose_orientation(1, 1, false, false), 6);
        assert_eq!(compose_orientation(1, 3, false, false), 8);
        assert_eq!(compose_orientation(6, 3, false, false), 1);
        assert_eq!(compose_orientation(1, 0, true, false), 2);
        // not a picture
        let x = d.join("x.png");
        std::fs::write(&x, b"not a picture").unwrap();
        assert!(load(&x).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn grey_key_of_packed_png_stays_two_bytes() {
        let dir = std::env::temp_dir().join(format!("sl-trns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("key.png");
        let mut bytes = Vec::new();
        {
            let mut e = png::Encoder::new(&mut bytes, 5, 3);
            e.set_color(png::ColorType::Grayscale);
            e.set_depth(png::BitDepth::Two);
            e.set_trns(vec![0u8, 1]);
            let mut w = e.write_header().unwrap();
            w.write_image_data(&[0b0001_1011, 0b0100_0000, 0, 0, 0xFF, 0xC0])
                .unwrap();
        }
        std::fs::write(&p, &bytes).unwrap();
        save_transformed(&p, 1, false, false).unwrap();
        let out = std::fs::read(&p).unwrap();
        let i = out
            .windows(4)
            .position(|w| w == b"tRNS")
            .expect("tRNS kept");
        let len = u32::from_be_bytes([out[i - 4], out[i - 3], out[i - 2], out[i - 1]]);
        assert_eq!(len, 2, "grey tRNS must be two bytes");
        assert_eq!(&out[i + 4..i + 6], &[0, 1]);
        let d = png::Decoder::new(std::io::Cursor::new(out))
            .read_info()
            .unwrap();
        assert_eq!((d.info().width, d.info().height), (3, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
