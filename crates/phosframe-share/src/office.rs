//! Sending a picture to Word, PowerPoint or Outlook through COM automation (classic desktop Office).

use crate::dispatch::Disp;
use std::path::Path;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::VARIANT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Word,
    PowerPoint,
    Outlook,
}

impl App {
    pub const ALL: [App; 3] = [App::Word, App::PowerPoint, App::Outlook];
    pub fn prog_id(self) -> &'static str {
        match self {
            App::Word => "Word.Application",
            App::PowerPoint => "PowerPoint.Application",
            App::Outlook => "Outlook.Application",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            App::Word => "Word",
            App::PowerPoint => "PowerPoint",
            App::Outlook => "Outlook",
        }
    }
}

/// Is the application installed (registered for automation)?
pub fn available(app: App) -> bool {
    with_com(|| Ok(Disp::is_registered(app.prog_id()))).unwrap_or(false)
}

/// Runs `f` on this thread with COM in a single-threaded apartment (what Office expects).
fn with_com<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    // SAFETY: balanced initialise/uninitialise on the calling thread.
    let ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    let r = f();
    if ok {
        // SAFETY: matches the successful CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
    r
}

fn s(p: &Path) -> VARIANT {
    VARIANT::from(p.to_string_lossy().as_ref())
}

/// Word: the picture goes to the cursor of the active document (a new document if none is open).
pub fn word_insert(app: &Disp, image: &Path) -> Result<(), String> {
    let docs = app.get_obj("Documents")?;
    if docs.get_i32("Count")? == 0 {
        docs.call("Add", &[])?;
    }
    let sel = app.get_obj("Selection")?;
    sel.get_obj("InlineShapes")?
        .call("AddPicture", &[s(image)])?;
    Ok(())
}

/// PowerPoint: the picture goes onto the current slide (a new presentation / blank slide if needed),
/// scaled down to fit and centred.
pub fn powerpoint_insert(app: &Disp, image: &Path) -> Result<(), String> {
    let pres_list = app.get_obj("Presentations")?;
    let pres = if pres_list.get_i32("Count")? == 0 {
        pres_list.call_obj("Add", &[VARIANT::from(-1i32)])?
    } else {
        app.get_obj("ActivePresentation")?
    };
    let slides = pres.get_obj("Slides")?;
    let slide = if slides.get_i32("Count")? == 0 {
        slides.call_obj("Add", &[VARIANT::from(1i32), VARIANT::from(12i32)])? // ppLayoutBlank
    } else {
        app.get_obj("ActiveWindow")
            .and_then(|w| w.get_obj("View"))
            .and_then(|v| v.get_obj("Slide"))
            .or_else(|_| {
                let n = slides.get_i32("Count")?;
                slides.call_obj("Item", &[VARIANT::from(n)])
            })?
    };
    let setup = pres.get_obj("PageSetup")?;
    let (sw, sh) = (setup.get_f64("SlideWidth")?, setup.get_f64("SlideHeight")?);
    // msoFalse = 0 (no link), msoTrue = -1 (save with document)
    let pic = slide.get_obj("Shapes")?.call_obj(
        "AddPicture",
        &[
            s(image),
            VARIANT::from(0i32),
            VARIANT::from(-1i32),
            VARIANT::from(0.0f64),
            VARIANT::from(0.0f64),
        ],
    )?;
    let (w, h) = (pic.get_f64("Width")?, pic.get_f64("Height")?);
    let k = (sw * 0.9 / w).min(sh * 0.9 / h).min(1.0);
    pic.put("LockAspectRatio", VARIANT::from(-1i32))?;
    pic.put("Width", VARIANT::from(w * k))?;
    let h2 = pic.get_f64("Height")?;
    pic.put("Left", VARIANT::from((sw - w * k) / 2.0))?;
    pic.put("Top", VARIANT::from((sh - h2) / 2.0))?;
    Ok(())
}

/// Outlook: a new e-mail with the file attached is opened for the user to complete and send.
pub fn outlook_compose(app: &Disp, file: &Path, subject: &str) -> Result<(), String> {
    let mail = app.call_obj("CreateItem", &[VARIANT::from(0i32)])?; // olMailItem
    mail.put("Subject", VARIANT::from(subject))?;
    mail.get_obj("Attachments")?.call("Add", &[s(file)])?;
    mail.call("Display", &[])?;
    Ok(())
}

/// Sends a file to the application (running instance, or starts it) and brings it forward.
pub fn send(app: App, file: &Path, subject: &str) -> Result<(), String> {
    let file = std::path::absolute(file).map_err(|e| e.to_string())?;
    with_com(|| {
        let (d, _new) = Disp::active_or_new(app.prog_id())?;
        match app {
            App::Word => {
                d.put("Visible", VARIANT::from(true))?;
                word_insert(&d, &file)?;
                let _ = d.call("Activate", &[]);
            }
            App::PowerPoint => {
                d.put("Visible", VARIANT::from(-1i32))?;
                powerpoint_insert(&d, &file)?;
                let _ = d.call("Activate", &[]);
            }
            App::Outlook => outlook_compose(&d, &file, subject)?,
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("sl-office-{}.png", std::process::id()));
        image::RgbaImage::from_fn(640, 360, |x, y| {
            image::Rgba([(x / 3) as u8, (y / 2) as u8, 120, 255])
        })
        .save(&p)
        .unwrap();
        p
    }

    /// Needs Word; uses a new hidden instance and closes it without saving.
    #[test]
    #[ignore]
    fn word_receives_the_picture() {
        let png = sample_png();
        with_com(|| {
            let w = Disp::new_instance(App::Word.prog_id())?;
            w.put("Visible", VARIANT::from(false))?;
            let r = word_insert(&w, &png);
            let n = w
                .get_obj("ActiveDocument")
                .and_then(|d| d.get_obj("InlineShapes"))
                .and_then(|s| s.get_i32("Count"));
            let _ = w
                .get_obj("ActiveDocument")
                .and_then(|d| d.call("Close", &[VARIANT::from(0i32)]));
            let _ = w.call("Quit", &[VARIANT::from(0i32)]);
            r?;
            assert_eq!(n?, 1);
            Ok(())
        })
        .unwrap();
        let _ = std::fs::remove_file(png);
    }

    /// Needs PowerPoint; new instance, presentation closed without saving.
    #[test]
    #[ignore]
    fn powerpoint_receives_the_picture() {
        let png = sample_png();
        with_com(|| {
            let p = Disp::new_instance(App::PowerPoint.prog_id())?;
            let r = powerpoint_insert(&p, &png);
            let pres = p.get_obj("ActivePresentation").or_else(|_| {
                p.get_obj("Presentations")?
                    .call_obj("Item", &[VARIANT::from(1i32)])
            });
            let shapes = pres.as_ref().map_err(Clone::clone).and_then(|pr| {
                pr.get_obj("Slides")?
                    .call_obj("Item", &[VARIANT::from(1i32)])?
                    .get_obj("Shapes")?
                    .get_i32("Count")
            });
            if let Ok(pr) = &pres {
                let _ = pr.put("Saved", VARIANT::from(-1i32));
                let _ = pr.call("Close", &[]);
            }
            let _ = p.call("Quit", &[]);
            r?;
            assert_eq!(shapes?, 1);
            Ok(())
        })
        .unwrap();
        let _ = std::fs::remove_file(png);
    }

    #[test]
    fn detects_installed_apps_without_starting_them() {
        // only reads the registry; must not fail whether or not Office is installed
        for a in App::ALL {
            let _ = available(a);
        }
        assert!(
            !with_com(|| Ok(Disp::is_registered("Phosframe.Nonexistent.Application"))).unwrap()
        );
    }
}
