//! `.phosframe` project file: a ZIP with `manifest.json`, the untouched `base.png` and `objects.json`.
//! Lossless and re-editable; the format is documented in docs/formats.md.

use crate::{Effects, Obj};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub title: String,
    pub base: RgbaImage,
    pub objects: Vec<Obj>,
    pub effects: Effects,
}

pub fn save(path: &Path, p: &Project) -> Result<(), String> {
    let manifest = Manifest {
        format: "phosframe".into(),
        version: FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        title: p.title.clone(),
        width: p.base.width(),
        height: p.base.height(),
    };
    let mut png = vec![];
    image::DynamicImage::ImageRgba8(p.base.clone())
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    // write next to the target, then rename: a crash never leaves a half-written project
    let tmp = path.with_extension("phosframe.tmp");
    {
        let file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let deflate = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("manifest.json", deflate)
            .map_err(|e| e.to_string())?;
        zip.write_all(
            serde_json::to_string_pretty(&manifest)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        zip.start_file("objects.json", deflate)
            .map_err(|e| e.to_string())?;
        zip.write_all(
            serde_json::to_string_pretty(&p.objects)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        zip.start_file("effects.json", deflate)
            .map_err(|e| e.to_string())?;
        zip.write_all(
            serde_json::to_string_pretty(&p.effects)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        zip.start_file("base.png", stored)
            .map_err(|e| e.to_string())?;
        zip.write_all(&png).map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Largest entry read from a project / guide / .snagx file (files open by double click: a ZIP bomb
/// must not exhaust the memory).
pub const MAX_ENTRY: u64 = 512 * 1024 * 1024;

/// Most bytes read from all entries of one file together.
pub const MAX_TOTAL: u64 = 1024 * 1024 * 1024;

/// Decoded pixels (bytes) one project may hold in total: base picture and picture objects.
pub const MAX_DECODED: u64 = 3 * 1024 * 1024 * 1024;

/// Reads one ZIP entry, at most `MAX_ENTRY` bytes (the declared size is not trusted) and at most
/// what is left of `budget` (the whole file's limit, `MAX_TOTAL` at the start).
pub fn read_entry<R: Read>(
    f: &mut zip::read::ZipFile<'_, R>,
    budget: &mut u64,
) -> Result<Vec<u8>, String> {
    let limit = MAX_ENTRY.min(*budget);
    if f.size() > limit {
        return Err(format!("{}: entry too large", f.name().unwrap_or_default()));
    }
    let mut v = Vec::with_capacity(f.size() as usize);
    f.take(limit + 1)
        .read_to_end(&mut v)
        .map_err(|e| e.to_string())?;
    if v.len() as u64 > limit {
        return Err("entry too large".into());
    }
    *budget -= v.len() as u64;
    Ok(v)
}

/// Decodes a picture from an untrusted file with limits (at most 32768 × 32768 px, 2 GiB).
pub fn decode_image(
    bytes: &[u8],
    format: Option<image::ImageFormat>,
) -> Result<image::DynamicImage, String> {
    decode_from(std::io::Cursor::new(bytes), format)
}

/// [`decode_image`] straight from a file: the limits apply before anything large is read (the
/// file is not loaded into memory first).
pub fn decode_image_file(
    path: &Path,
    format: Option<image::ImageFormat>,
) -> Result<image::DynamicImage, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    decode_from(std::io::BufReader::new(f), format)
}

fn decode_from<R: std::io::BufRead + std::io::Seek>(
    src: R,
    format: Option<image::ImageFormat>,
) -> Result<image::DynamicImage, String> {
    let mut r = image::ImageReader::new(src);
    match format {
        Some(f) => r.set_format(f),
        None => r = r.with_guessed_format().map_err(|e| e.to_string())?,
    }
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(32768);
    lim.max_image_height = Some(32768);
    lim.max_alloc = Some(2 * 1024 * 1024 * 1024);
    r.limits(lim);
    r.decode().map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> Result<Project, String> {
    load_within(path, MAX_DECODED)
}

fn load_within(path: &Path, max_decoded: u64) -> Result<Project, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut budget = MAX_TOTAL;
    let mut read = |name: &str| -> Result<Vec<u8>, String> {
        let mut f = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
        read_entry(&mut f, &mut budget)
    };
    let manifest: Manifest =
        serde_json::from_slice(&read("manifest.json")?).map_err(|e| e.to_string())?;
    // "sliptoff": projects saved before the program was renamed
    if !matches!(manifest.format.as_str(), "phosframe" | "sliptoff")
        || manifest.version > FORMAT_VERSION
    {
        return Err(format!(
            "unsupported project (format {} v{})",
            manifest.format, manifest.version
        ));
    }
    let base = decode_image(&read("base.png")?, Some(image::ImageFormat::Png))?.to_rgba8();
    let objects_json = read("objects.json")?;
    let objects: Vec<Obj> = {
        // the base picture and every picture object together stay within MAX_DECODED
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                crate::OBJECT_BUDGET.set(None);
            }
        }
        let _reset = Reset;
        crate::OBJECT_BUDGET.set(Some(max_decoded.saturating_sub(base.as_raw().len() as u64)));
        serde_json::from_slice(&objects_json).map_err(|e| e.to_string())?
    };
    // optional since format v1 files written before effects existed
    let effects: Effects = read("effects.json")
        .ok()
        .and_then(|b| serde_json::from_slice::<Effects>(&b).ok())
        .unwrap_or_default()
        .sanitized();
    Ok(Project {
        title: manifest.title,
        base,
        objects,
        effects,
    })
}

/// Best-effort import of a Snagit `.snagx` file: the format is closed; if the file is a ZIP container,
/// the largest embedded PNG/JPEG is used as a flat image (annotations are not recovered).
/// Not verified against real Snagit files (no sample was available).
pub fn import_snagx(path: &Path) -> Result<RgbaImage, String> {
    if let Ok(img) = decode_image_file(path, None) {
        return Ok(img.to_rgba8());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|_| "not a supported .snagx container".to_string())?;
    let mut best: Option<(u64, String)> = None;
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Ok(raw) = f.name() else { continue };
        let name = raw.to_lowercase();
        if (name.ends_with(".png") || name.ends_with(".jpg") || name.ends_with(".jpeg"))
            && best.as_ref().is_none_or(|(s, _)| f.size() > *s)
        {
            best = Some((f.size(), raw.into_owned()));
        }
    }
    let (_, name) = best.ok_or("no image inside the .snagx file")?;
    let mut f = zip.by_name(&name).map_err(|e| e.to_string())?;
    let v = read_entry(&mut f, &mut MAX_TOTAL.clone())?;
    decode_image(&v, None).map(|i| i.to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;
    use ecolor::Color32;
    use emath::{Pos2, Rect};

    #[test]
    fn snagx_zip_container_yields_largest_image() {
        let small = RgbaImage::new(4, 4);
        let big = RgbaImage::from_pixel(40, 30, image::Rgba([1, 2, 3, 255]));
        let png = |i: &RgbaImage| {
            let mut v = vec![];
            image::DynamicImage::ImageRgba8(i.clone())
                .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
                .unwrap();
            v
        };
        let path = std::env::temp_dir().join(format!("phosframe-{}.snagx", std::process::id()));
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (n, i) in [("thumb.png", &small), ("content/image.png", &big)] {
                z.start_file(n, zip::write::SimpleFileOptions::default())
                    .unwrap();
                z.write_all(&png(i)).unwrap();
            }
            z.finish().unwrap();
        }
        let got = import_snagx(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(got, big);
    }

    #[test]
    fn round_trip_is_lossless() {
        let base = RgbaImage::from_fn(64, 32, |x, y| {
            image::Rgba([x as u8 * 3, y as u8 * 7, 99, 255])
        });
        let p = Project {
            title: "Teszt – ő ű".into(),
            base,
            objects: vec![
                Obj {
                    kind: Kind::Arrow(Pos2::new(1.5, 2.0), Pos2::new(40.0, 20.0)),
                    color: Color32::RED,
                    width: 4.0,
                    group: None,
                },
                Obj {
                    kind: Kind::Text(Pos2::new(3.0, 3.0), "Szöveg\nmásodik sor".into()),
                    color: Color32::WHITE,
                    width: 3.0,
                    group: None,
                },
                Obj {
                    kind: Kind::Redact(Rect::from_min_max(
                        Pos2::new(0.0, 0.0),
                        Pos2::new(8.0, 8.0),
                    )),
                    color: Color32::BLACK,
                    width: 1.0,
                    group: None,
                },
            ],
            effects: Effects {
                shadow: true,
                border_width: 2.0,
                ..Effects::default()
            },
        };
        let path =
            std::env::temp_dir().join(format!("phosframe-rt-{}.phosframe", std::process::id()));
        save(&path, &p).unwrap();
        let back = load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back, p);
    }

    #[test]
    fn effects_from_a_file_stay_in_the_editors_ranges() {
        let p = Project {
            title: String::new(),
            base: RgbaImage::new(4, 4),
            objects: vec![],
            effects: Effects {
                padding: u32::MAX,
                border_width: -5.0,
                corner_radius: 1e30,
                aspect: 9,
                ..Effects::default()
            },
        };
        let path =
            std::env::temp_dir().join(format!("phosframe-fx-{}.phosframe", std::process::id()));
        save(&path, &p).unwrap();
        let back = load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.effects.padding, 400);
        assert_eq!(back.effects.border_width, 0.0);
        assert_eq!(back.effects.corner_radius, 80.0);
        assert_eq!(back.effects.aspect, 0);
    }

    #[test]
    fn pictures_of_a_project_share_one_limit() {
        let pic = |n| Obj {
            kind: Kind::Image(
                Rect::from_min_max(Pos2::ZERO, Pos2::new(8.0, 8.0)),
                crate::Bitmap(std::sync::Arc::new(RgbaImage::new(n, n))),
            ),
            color: Color32::WHITE,
            width: 1.0,
            group: None,
        };
        let p = Project {
            title: String::new(),
            base: RgbaImage::new(10, 10),
            objects: vec![pic(10), pic(10)],
            effects: Effects::default(),
        };
        let path =
            std::env::temp_dir().join(format!("phosframe-lim-{}.phosframe", std::process::id()));
        save(&path, &p).unwrap();
        // base + two pictures: 3 × 400 bytes
        let fits = load_within(&path, 1200);
        let over = load_within(&path, 1199);
        let _ = std::fs::remove_file(&path);
        assert_eq!(fits.unwrap(), p);
        assert!(over.is_err());
        assert_eq!(
            crate::OBJECT_BUDGET.get(),
            None,
            "the limit ends with the load"
        );
    }

    #[test]
    fn rejects_foreign_zip() {
        let path = std::env::temp_dir().join(format!("phosframe-bad-{}.zip", std::process::id()));
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            z.start_file("x.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"hi").unwrap();
            z.finish().unwrap();
        }
        assert!(load(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn oversized_entries_and_pictures_are_refused() {
        use std::io::Write;
        // a 600 MB entry of zeros compresses to ~600 KB: a small ZIP bomb
        let p = std::env::temp_dir().join(format!("sl-bomb-{}.phosframe", std::process::id()));
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            let o = zip::write::SimpleFileOptions::default().large_file(true);
            z.start_file("manifest.json", o).unwrap();
            let chunk = vec![b' '; 1 << 20];
            for _ in 0..600 {
                z.write_all(&chunk).unwrap();
            }
            z.finish().unwrap();
        }
        let r = load(&p);
        let _ = std::fs::remove_file(&p);
        assert!(r.is_err_and(|e| e.contains("too large")));
        // the whole file is limited too: entries under the per-entry limit add up
        let mut budget = 3u64;
        let p = std::env::temp_dir().join(format!("sl-total-{}.zip", std::process::id()));
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for n in ["a", "b"] {
                z.start_file(n, zip::write::SimpleFileOptions::default())
                    .unwrap();
                z.write_all(b"xx").unwrap();
            }
            z.finish().unwrap();
        }
        let mut z = zip::ZipArchive::new(std::fs::File::open(&p).unwrap()).unwrap();
        assert!(read_entry(&mut z.by_name("a").unwrap(), &mut budget).is_ok());
        assert!(read_entry(&mut z.by_name("b").unwrap(), &mut budget).is_err());
        drop(z);
        let _ = std::fs::remove_file(&p);
        // a PNG header claiming 100000 × 100000 px
        let mut png = vec![];
        image::RgbaImage::new(2, 2)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert!(decode_image(&png, Some(image::ImageFormat::Png)).is_err());
    }
}
