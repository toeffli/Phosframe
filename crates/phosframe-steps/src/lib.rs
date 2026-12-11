//! Step recorder ("Step Capture"): one screenshot per click with the UI element that was clicked,
//! an editable guide model and exports to PDF, DOCX, HTML, Markdown and PowerPoint.

pub mod export;
pub mod recorder;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

/// What was clicked, from UI Automation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub name: String,
    /// UIA control type id (50000 = button …).
    pub control_type: i32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Step {
    pub image: RgbaImage,
    /// Click position in image pixels.
    pub click: Option<(f32, f32)>,
    pub element: Element,
    pub app: String,
    pub description: String,
    /// Right-click instead of left-click.
    pub right: bool,
    /// Local time of the click (HH:MM:SS) and screen position (physical pixels).
    pub time: String,
    pub screen: Option<(i32, i32)>,
    /// Title of the window that was used.
    pub window: String,
    /// Text typed into the element (empty for password fields: see `secret`).
    pub typed: String,
    pub secret: bool,
    /// Characters typed but not recorded (recording of typed text switched off).
    pub typed_hidden: u32,
    /// Enter was pressed after typing.
    pub enter: bool,
    /// Shortcut or special key ("Ctrl+S", "Down×3"); a key step when not empty.
    pub keys: String,
    pub double: bool,
    /// Tip / warning / note shown under the step.
    pub tip: Option<Tip>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TipKind {
    #[default]
    Tip,
    Warning,
    Note,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Tip {
    pub kind: TipKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brand {
    pub company: String,
    pub color: [u8; 3],
    /// PNG bytes of the company logo.
    #[serde(default)]
    pub logo_png: Option<Vec<u8>>,
}

impl Default for Brand {
    fn default() -> Self {
        Self {
            company: String::new(),
            color: [0x0A, 0x8F, 0x3C],
            logo_png: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Template {
    /// Title, then each step: number + text, picture below.
    #[default]
    Classic,
    /// Number and text beside a smaller picture.
    Compact,
    /// Classic with a coloured header band and the logo.
    Branded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub title: String,
    pub intro: String,
    pub steps: Vec<Step>,
    pub brand: Brand,
    pub template: Template,
    /// Draw the click marker (ring + step number) on the pictures.
    pub highlight_clicks: bool,
    /// Chapters of a manual made of several guides: (index of the first step, title).
    pub chapters: Vec<(usize, String)>,
}

impl Default for Guide {
    fn default() -> Self {
        Self {
            title: String::new(),
            intro: String::new(),
            steps: vec![],
            brand: Brand::default(),
            template: Template::Classic,
            highlight_clicks: true,
            chapters: vec![],
        }
    }
}

/// Several guides as one manual: steps one after the other, each guide a chapter (its title).
/// Branding, template and intro come from the first guide.
pub fn merge(guides: Vec<Guide>, title: &str) -> Guide {
    let mut out = Guide {
        title: title.to_owned(),
        ..Default::default()
    };
    for (i, g) in guides.into_iter().enumerate() {
        if i == 0 {
            out.brand = g.brand.clone();
            out.template = g.template;
            out.highlight_clicks = g.highlight_clicks;
        }
        out.chapters.push((out.steps.len(), g.title.clone()));
        out.steps.extend(g.steps);
    }
    out
}

/// Removes step `i`; chapters after it move up, a chapter left without steps is dropped.
pub fn remove_step(g: &mut Guide, i: usize) {
    if i >= g.steps.len() {
        return;
    }
    g.steps.remove(i);
    for c in &mut g.chapters {
        if c.0 > i {
            c.0 -= 1;
        }
    }
    let n = g.steps.len();
    let mut seen = std::collections::HashSet::new();
    // of two chapters starting at the same step, the later one keeps it
    let mut kept: Vec<(usize, String)> = vec![];
    for c in g.chapters.drain(..).rev() {
        if c.0 < n && seen.insert(c.0) {
            kept.push(c);
        }
    }
    kept.reverse();
    g.chapters = kept;
}

/// Chapter starting at step `i`, if any.
pub fn chapter_at(g: &Guide, i: usize) -> Option<(usize, &str)> {
    g.chapters
        .iter()
        .enumerate()
        .find(|(_, (s, _))| *s == i)
        .map(|(n, (_, t))| (n + 1, t.as_str()))
}

/// Step picture with the click marked: a ring around the click and the step number next to it.
pub fn annotated(step: &Step, number: usize, color: [u8; 3]) -> RgbaImage {
    use phosframe_doc::{Kind, Obj};
    let Some((x, y)) = step.click else {
        return step.image.clone();
    };
    let c = ecolor::Color32::from_rgb(color[0], color[1], color[2]);
    let (w, h) = (step.image.width() as f32, step.image.height() as f32);
    // marker grows with the screenshot so it stays visible when the page shrinks the picture
    let k = (w.max(h) / 1200.0).clamp(1.0, 3.0);
    let r = 22.0 * k;
    let sw = 2.0 * k; // step disc radius = 12 + 3·width
    let mut objs: Vec<Obj> = (0..number - 1)
        .map(|_| Obj {
            kind: Kind::Step(emath::pos2(-1000.0, -1000.0)),
            color: c,
            width: sw,
            group: None,
        })
        .collect(); // earlier steps keep the numbering right
    objs.push(Obj {
        kind: Kind::Ellipse(emath::Rect::from_center_size(
            emath::pos2(x, y),
            emath::vec2(r * 2.0, r * 2.0),
        )),
        color: c,
        width: 4.0 * k,
        group: None,
    });
    let d = 2.0 * r;
    let sx = if x + d + 16.0 * k < w { x + d } else { x - d };
    let sy = if y - d > 0.0 {
        y - 1.6 * r
    } else {
        (y + 1.6 * r).min(h - 20.0 * k)
    };
    objs.push(Obj {
        kind: Kind::Step(emath::pos2(sx, sy)),
        color: c,
        width: sw,
        group: None,
    });
    phosframe_doc::render::render(&step.image, &objs)
}

// ------------------------------------------------------------ persistence (.phosguide = ZIP)

#[derive(Serialize, Deserialize)]
struct StepMeta {
    click: Option<(f32, f32)>,
    element: Element,
    app: String,
    description: String,
    right: bool,
    #[serde(default)]
    time: String,
    #[serde(default)]
    screen: Option<(i32, i32)>,
    #[serde(default)]
    window: String,
    #[serde(default)]
    typed: String,
    #[serde(default)]
    secret: bool,
    #[serde(default)]
    typed_hidden: u32,
    #[serde(default)]
    enter: bool,
    #[serde(default)]
    keys: String,
    #[serde(default)]
    double: bool,
    #[serde(default)]
    tip: Option<Tip>,
}

#[derive(Serialize, Deserialize)]
struct GuideMeta {
    format: String,
    version: u32,
    title: String,
    intro: String,
    brand: Brand,
    template: Template,
    highlight_clicks: bool,
    steps: Vec<StepMeta>,
    #[serde(default)]
    chapters: Vec<(usize, String)>,
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut v = vec![];
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(v)
}

pub fn save(g: &Guide, path: &Path) -> Result<(), String> {
    let meta = GuideMeta {
        format: "phosguide".into(),
        version: 1,
        title: g.title.clone(),
        intro: g.intro.clone(),
        brand: g.brand.clone(),
        template: g.template,
        highlight_clicks: g.highlight_clicks,
        chapters: g.chapters.clone(),
        steps: g
            .steps
            .iter()
            .map(|s| StepMeta {
                click: s.click,
                element: s.element.clone(),
                app: s.app.clone(),
                description: s.description.clone(),
                right: s.right,
                time: s.time.clone(),
                screen: s.screen,
                window: s.window.clone(),
                typed: s.typed.clone(),
                secret: s.secret,
                typed_hidden: s.typed_hidden,
                enter: s.enter,
                keys: s.keys.clone(),
                double: s.double,
                tip: s.tip.clone(),
            })
            .collect(),
    };
    let tmp = path.with_extension("phosguide.tmp");
    let written = (|| -> Result<(), String> {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("guide.json", o).map_err(|e| e.to_string())?;
        z.write_all(
            serde_json::to_string_pretty(&meta)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        for (i, s) in g.steps.iter().enumerate() {
            z.start_file(
                format!("step-{:03}.png", i + 1),
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .map_err(|e| e.to_string())?;
            z.write_all(&png(&s.image)?).map_err(|e| e.to_string())?;
        }
        z.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    // a failed save leaves no half-written ".phosguide.tmp" next to the guide
    if let Err(e) = written.and_then(|()| std::fs::rename(&tmp, path).map_err(|e| e.to_string())) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Guide, String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    // the whole file is limited too (sum of all entries, and of all decoded pictures)
    let mut budget = phosframe_doc::project::MAX_TOTAL;
    let mut pixels_left: u64 = 4 * 1024 * 1024 * 1024;
    let mut read = |n: &str| -> Result<Vec<u8>, String> {
        let mut f = z.by_name(n).map_err(|e| format!("{n}: {e}"))?;
        phosframe_doc::project::read_entry(&mut f, &mut budget)
    };
    let meta: GuideMeta =
        serde_json::from_slice(&read("guide.json")?).map_err(|e| e.to_string())?;
    // "slipguide": guides saved before the program was renamed
    if !matches!(meta.format.as_str(), "phosguide" | "slipguide") {
        return Err("not a Phosframe guide".into());
    }
    let mut steps = vec![];
    for (i, m) in meta.steps.into_iter().enumerate() {
        let img = phosframe_doc::project::decode_image(
            &read(&format!("step-{:03}.png", i + 1))?,
            Some(image::ImageFormat::Png),
        )?
        .to_rgba8();
        let size = img.as_raw().len() as u64;
        if size > pixels_left {
            return Err("guide too large".into());
        }
        pixels_left -= size;
        steps.push(Step {
            image: img,
            click: m.click,
            element: m.element,
            app: m.app,
            description: m.description,
            right: m.right,
            time: m.time,
            screen: m.screen,
            window: m.window,
            typed: m.typed,
            secret: m.secret,
            typed_hidden: m.typed_hidden,
            enter: m.enter,
            keys: m.keys,
            double: m.double,
            tip: m.tip,
        });
    }
    Ok(Guide {
        title: meta.title,
        intro: meta.intro,
        steps,
        brand: meta.brand,
        template: meta.template,
        highlight_clicks: meta.highlight_clicks,
        chapters: meta.chapters,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample_guide() -> Guide {
        let step = |n: u8, d: &str| Step {
            image: RgbaImage::from_fn(400, 240, |x, y| {
                image::Rgba([(x / 2) as u8, (y / 2) as u8, 30 * n, 255])
            }),
            click: Some((120.0 + n as f32 * 40.0, 100.0)),
            element: Element {
                name: format!("Gomb {n}"),
                control_type: 50000,
            },
            app: "Teszt.exe".into(),
            description: d.into(),
            right: false,
            time: format!("10:00:0{n}"),
            screen: Some((100 * n as i32, 200)),
            ..Step::default()
        };
        Guide {
            title: "Számla rögzítése – útmutató".into(),
            intro: "Rövid bevezető ékezetekkel: árvíztűrő tükörfúrógép.".into(),
            steps: vec![
                step(1, "Kattintson az „Új” gombra."),
                step(2, "Töltse ki a mezőket."),
                step(3, "Kattintson a „Mentés” gombra."),
            ],
            brand: Brand {
                company: "Példa Kft.".into(),
                color: [200, 40, 40],
                logo_png: Some(
                    png(&RgbaImage::from_pixel(
                        60,
                        20,
                        image::Rgba([200, 40, 40, 255]),
                    ))
                    .unwrap(),
                ),
            },
            template: Template::Branded,
            highlight_clicks: true,
            chapters: vec![],
        }
    }

    #[test]
    fn save_load_round_trip() {
        let g = sample_guide();
        let p = std::env::temp_dir().join(format!("sl-{}.phosguide", std::process::id()));
        save(&g, &p).unwrap();
        let back = load(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(back, g);
    }

    #[test]
    fn click_marker_is_drawn_near_the_click() {
        let g = sample_guide();
        let a = annotated(&g.steps[1], 2, [200, 40, 40]);
        let (x, y) = g.steps[1].click.unwrap();
        // the ring passes 22 px right of the click
        let px = a.get_pixel((x + 22.0) as u32, y as u32);
        assert!(px[0] > 150 && px[1] < 90, "{px:?}");
        assert_eq!(
            a.get_pixel(5, 230),
            g.steps[1].image.get_pixel(5, 230),
            "rest untouched"
        );
    }

    #[test]
    fn removing_steps_keeps_chapters_in_place() {
        let mut a = sample_guide();
        a.title = "A".into();
        let mut b = sample_guide();
        b.steps.truncate(1);
        b.title = "B".into();
        let mut c = sample_guide();
        c.title = "C".into();
        let mut g = merge(vec![a, b, c], "M");
        assert_eq!(
            g.chapters,
            vec![(0, "A".into()), (3, "B".into()), (4, "C".into())]
        );
        remove_step(&mut g, 1);
        assert_eq!(
            g.chapters,
            vec![(0, "A".into()), (2, "B".into()), (3, "C".into())]
        );
        remove_step(&mut g, 2); // the only step of B: chapter B disappears
        assert_eq!(g.chapters, vec![(0, "A".into()), (2, "C".into())]);
        while !g.steps.is_empty() {
            let last = g.steps.len() - 1;
            remove_step(&mut g, last);
        }
        assert!(g.chapters.is_empty());
    }
}
