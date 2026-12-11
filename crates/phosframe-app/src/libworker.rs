//! Background library jobs: index files already in the capture folder, prune missing ones,
//! and run OCR on items that have no text yet. Uses its own SQLite connection (WAL mode).

use crate::shell::ShellEvent;
use eframe::egui;
use phosframe_library::{Library, NewItem};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"];

pub fn file_time(p: &Path) -> i64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Thumbnail + catalogue entry for an image or `.phosframe` file.
pub fn index_file(lib: &Library, path: &Path, kind: &str, app: &str) -> Result<i64, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let img = if ext == "phosframe" || ext == "sliptoff" {
        let p = phosframe_doc::project::load(path)?;
        phosframe_doc::render::render(&p.base, &p.objects)
    } else {
        image::open(path).map_err(|e| e.to_string())?.to_rgba8()
    };
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    lib.add(&NewItem {
        path,
        kind,
        created: file_time(path),
        width: img.width(),
        height: img.height(),
        app,
        title: &title,
        thumb: phosframe_library::make_thumb(&img),
    })
}

fn scan(lib: &Library, dir: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let p = e.path();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let kind = if ext == "phosframe" || ext == "sliptoff" {
            "project"
        } else if IMAGE_EXTS.contains(&ext.as_str()) {
            "file"
        } else {
            continue;
        };
        if !lib.contains_path(&p) && index_file(lib, &p, kind, "").is_ok() {
            n += 1;
        }
    }
    n
}

/// Worker loop. Any message on `wake` makes it look for new work immediately.
pub fn spawn(
    db: PathBuf,
    folders: Vec<PathBuf>,
    ocr_lang: String,
    ocr_choice: String,
    wake: Receiver<()>,
    tx: Sender<ShellEvent>,
    ctx: egui::Context,
) {
    std::thread::Builder::new()
        .name("library".into())
        .spawn(move || {
            let lib = match Library::open(&db) {
                Ok(l) => l,
                Err(e) => {
                    tracing::error!("library worker: {e}");
                    return;
                }
            };
            let notify = |tx: &Sender<ShellEvent>| {
                let _ = tx.send(ShellEvent::LibraryChanged);
                ctx.request_repaint();
            };
            let pruned = lib.prune_missing().unwrap_or(0);
            let added: usize = folders.iter().map(|d| scan(&lib, d)).sum();
            tracing::info!("library: {added} files indexed, {pruned} missing removed");
            if added + pruned > 0 {
                notify(&tx);
            }
            loop {
                let todo = lib.needs_ocr(8).unwrap_or_default();
                if todo.is_empty() {
                    match wake.recv_timeout(Duration::from_secs(60)) {
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                        _ => continue,
                    }
                }
                for (id, path) in todo {
                    let text = load_for_ocr(&path)
                        .and_then(|img| {
                            phosframe_vision::ocr::recognize_best(&img, &ocr_choice, &ocr_lang)
                        })
                        .map(|t| t.text());
                    match text {
                        Ok(t) => {
                            let _ = lib.set_ocr(id, &path, &t);
                        }
                        Err(e) => {
                            // store an empty text so the item is not retried forever
                            tracing::warn!("ocr {}: {e}", path.display());
                            let _ = lib.set_ocr(id, &path, "");
                        }
                    }
                }
                notify(&tx);
            }
        })
        .ok();
}

pub fn load_for_ocr(path: &Path) -> Result<image::RgbaImage, String> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("phosframe") || e.eq_ignore_ascii_case("sliptoff"))
    {
        let p = phosframe_doc::project::load(path)?;
        Ok(phosframe_doc::render::render(&p.base, &p.objects))
    } else {
        image::open(path)
            .map(|i| i.to_rgba8())
            .map_err(|e| e.to_string())
    }
}
