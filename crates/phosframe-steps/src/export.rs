//! Guide exports. PDF is written with krilla (selectable, embedded Segoe UI); DOCX and PPTX are
//! minimal hand-written Office Open XML packages; HTML is one self-contained file; Markdown gets an
//! images folder next to it.

use crate::{Guide, Template, annotated};
use ab_glyph::{Font as _, FontRef, ScaleFont as _};
use base64::Engine as _;
use image::RgbaImage;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

/// Localised words the exports need.
#[derive(Clone, Debug)]
pub struct Labels {
    /// "Step" / "Lépés" / "Schritt".
    pub step: String,
    /// Footer, e.g. "Created with Phosframe".
    pub made_with: String,
    /// Words of the click-by-click text log.
    pub log: LogLabels,
    /// "Tip", "Warning", "Note", "Contents".
    pub blocks: BlockLabels,
}

#[derive(Clone, Debug)]
pub struct BlockLabels {
    pub tip: String,
    pub warning: String,
    pub note: String,
    pub contents: String,
}

impl Default for BlockLabels {
    fn default() -> Self {
        Self {
            tip: "Tip".into(),
            warning: "Warning".into(),
            note: "Note".into(),
            contents: "Contents".into(),
        }
    }
}

fn tip_word(labels: &Labels, k: crate::TipKind) -> &str {
    match k {
        crate::TipKind::Tip => &labels.blocks.tip,
        crate::TipKind::Warning => &labels.blocks.warning,
        crate::TipKind::Note => &labels.blocks.note,
    }
}

/// (background, border) colours of a tip block, hex.
fn tip_colors(k: crate::TipKind) -> (&'static str, &'static str) {
    match k {
        crate::TipKind::Tip => ("E8F5EC", "0A8F3C"),
        crate::TipKind::Warning => ("FFF4E0", "D98200"),
        crate::TipKind::Note => ("EAF1FB", "2F6FD6"),
    }
}

/// Localised words of the text log (`Default` = English).
#[derive(Clone, Debug)]
pub struct LogLabels {
    pub steps: String,
    pub left_click: String,
    pub right_click: String,
    pub manual: String,
    pub app: String,
    pub element: String,
    pub position: String,
    pub description: String,
    pub double_click: String,
    pub keys: String,
    pub typed: String,
    pub secret: String,
    /// "characters, not recorded" (typed text recording switched off).
    pub hidden: String,
    /// UIA control kind slug (button, edit …) → localised name.
    pub kinds: std::collections::HashMap<String, String>,
}

impl Default for LogLabels {
    fn default() -> Self {
        Self {
            steps: "Steps".into(),
            left_click: "Left click".into(),
            right_click: "Right click".into(),
            manual: "Screen captured".into(),
            app: "Application".into(),
            element: "Element".into(),
            position: "Position".into(),
            description: "Description".into(),
            double_click: "Double click".into(),
            keys: "Keys".into(),
            typed: "Typed".into(),
            secret: "(password, not recorded)".into(),
            hidden: "characters, not recorded".into(),
            kinds: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Docx,
    Html,
    Markdown,
    Pptx,
    Txt,
    /// Animated GIF: one frame per step with its text.
    Gif,
}

impl Format {
    pub const ALL: [Format; 7] = [
        Format::Pdf,
        Format::Docx,
        Format::Html,
        Format::Markdown,
        Format::Pptx,
        Format::Txt,
        Format::Gif,
    ];
    pub fn ext(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Html => "html",
            Format::Markdown => "md",
            Format::Pptx => "pptx",
            Format::Txt => "txt",
            Format::Gif => "gif",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Format::Pdf => "PDF",
            Format::Docx => "Word (DOCX)",
            Format::Html => "HTML",
            Format::Markdown => "Markdown",
            Format::Pptx => "PowerPoint (PPTX)",
            Format::Txt => "Text (TXT)",
            Format::Gif => "GIF",
        }
    }
    pub fn from_path(p: &Path) -> Option<Self> {
        let e = p.extension()?.to_str()?.to_ascii_lowercase();
        Self::ALL.into_iter().find(|f| {
            f.ext() == e
                || (e == "htm" && *f == Format::Html)
                || (e == "markdown" && *f == Format::Markdown)
        })
    }
}

pub fn export(g: &Guide, labels: &Labels, path: &Path) -> Result<(), String> {
    let f = Format::from_path(path).ok_or("unknown export format")?;
    let bytes = match f {
        Format::Pdf => pdf(g, labels)?,
        Format::Docx => docx(g, labels)?,
        Format::Pptx => pptx(g, labels)?,
        Format::Txt => text_log(g, labels).into_bytes(),
        Format::Gif => gif(g, labels)?,
        Format::Html => html(g, labels)?.into_bytes(),
        Format::Markdown => markdown(g, labels, path)?.into_bytes(),
    };
    let tmp = path.with_extension(format!("{}.tmp", f.ext()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Longest edge kept in documents (keeps files small; still sharp in print).
const MAX_W: u32 = 1920;

/// Final step pictures: click marker (if enabled) and limited width.
pub fn pictures(g: &Guide) -> Vec<RgbaImage> {
    g.steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let img = if g.highlight_clicks {
                annotated(s, i + 1, g.brand.color)
            } else {
                s.image.clone()
            };
            if img.width() > MAX_W {
                let h = (img.height() as f64 * MAX_W as f64 / img.width() as f64)
                    .round()
                    .max(1.0) as u32;
                image::imageops::resize(&img, MAX_W, h, image::imageops::FilterType::CatmullRom)
            } else {
                img
            }
        })
        .collect()
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut v = vec![];
    image::DynamicImage::ImageRgba8(img.clone())
        .to_rgb8()
        .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(v)
}

fn hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn esc(s: &str) -> String {
    // XML 1.0 (DOCX, PPTX) allows no control characters other than tab and line breaks, and no
    // U+FFFE / U+FFFF: Word refuses a document that contains one. A vertical tab (Word's line
    // break when its text is copied) becomes a line break, the rest a space.
    s.chars()
        .map(|c| match c {
            '\u{B}' | '\u{C}' => '\n',
            '\t' | '\n' | '\r' => c,
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => ' ',
            c => c,
        })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn step_text(labels: &Labels, i: usize, d: &str) -> String {
    if d.trim().is_empty() {
        format!("{} {}", labels.step, i + 1)
    } else {
        d.trim().to_owned()
    }
}

fn logo_size(png: &[u8]) -> Option<(u32, u32)> {
    image::load_from_memory(png)
        .ok()
        .map(|i| (i.width(), i.height()))
}

// ------------------------------------------------------------------ text log

/// Click-by-click protocol: time, mouse button, application and window, clicked element, position
/// and the step text. UTF-8 with BOM and CRLF so Notepad and older tools show the accents.
pub fn text_log(g: &Guide, labels: &Labels) -> String {
    let l = &labels.log;
    let mut s = String::from("\u{feff}");
    let mut line = |t: &str| {
        s.push_str(t);
        s.push_str("\r\n");
    };
    line(g.title.trim());
    if !g.brand.company.is_empty() {
        line(&g.brand.company);
    }
    if !g.intro.trim().is_empty() {
        line("");
        for p in g.intro.trim().lines() {
            line(p);
        }
    }
    line("");
    line(&format!("{}: {}", l.steps, g.steps.len()));
    line(&"=".repeat(60));
    for (i, st) in g.steps.iter().enumerate() {
        if let Some((n, t)) = crate::chapter_at(g, i) {
            line("");
            line(&format!("{n}. {t}"));
            line(&"-".repeat(60));
        }
        let action = if !st.keys.is_empty() {
            format!("{}: {}", l.keys, st.keys)
        } else if st.screen.is_none() {
            l.typed.clone()
        } else if st.click.is_none() && st.element.name.is_empty() && st.description.is_empty() {
            l.manual.clone()
        } else if st.right {
            l.right_click.clone()
        } else if st.double {
            l.double_click.clone()
        } else {
            l.left_click.clone()
        };
        let time = if st.time.is_empty() {
            String::new()
        } else {
            format!("[{}] ", st.time)
        };
        line("");
        line(&format!("{}. {time}{action}", i + 1));
        if !st.app.is_empty() {
            line(&format!("   {}: {}", l.app, st.app));
        }
        let kind = crate::recorder::control_kind(st.element.control_type);
        let kind = l
            .kinds
            .get(kind)
            .cloned()
            .unwrap_or_else(|| kind.to_owned());
        if !st.element.name.is_empty() {
            line(&format!("   {}: „{}” ({kind})", l.element, st.element.name));
        } else if st.element.control_type != 0 {
            line(&format!("   {}: ({kind})", l.element));
        }
        if let Some((x, y)) = st.screen {
            line(&format!("   {}: {x}, {y}", l.position));
        }
        if st.secret {
            line(&format!("   {}: {}", l.typed, l.secret));
        } else if st.typed_hidden > 0 {
            line(&format!(
                "   {}: ({} {})",
                l.typed, st.typed_hidden, l.hidden
            ));
        } else if !st.typed.is_empty() {
            line(&format!(
                "   {}: „{}”{}",
                l.typed,
                st.typed,
                if st.enter { " + Enter" } else { "" }
            ));
        }
        let d = step_text(labels, i, &st.description);
        let mut first = true;
        for dl in d.lines() {
            line(&if first {
                format!("   {}: {dl}", l.description)
            } else {
                format!("      {dl}")
            });
            first = false;
        }
        if let Some(tip) = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()) {
            line(&format!(
                "   [{}] {}",
                tip_word(labels, tip.kind),
                tip.text.trim()
            ));
        }
    }
    line("");
    line(&"-".repeat(60));
    line(&labels.made_with);
    s
}

// ------------------------------------------------------------------ slides (GIF / video)

/// One picture per step with its number and text in a band at the bottom (for GIF and MP4).
pub fn slides(g: &Guide, labels: &Labels, max_w: u32) -> Vec<RgbaImage> {
    use phosframe_doc::{Kind, Obj};
    pictures(g)
        .into_iter()
        .enumerate()
        .map(|(i, img)| {
            let img = if img.width() > max_w {
                let h = (img.height() as f64 * max_w as f64 / img.width() as f64)
                    .round()
                    .max(1.0) as u32;
                image::imageops::resize(&img, max_w, h, image::imageops::FilterType::CatmullRom)
            } else {
                img
            };
            let (w, h) = (img.width() as f32, img.height() as f32);
            let size = (w / 48.0).clamp(14.0, 30.0);
            let mut text = format!(
                "{}. {}",
                i + 1,
                step_text(labels, i, &g.steps[i].description).replace('\n', " ")
            );
            if let Some((n, t)) = crate::chapter_at(g, i) {
                text = format!("{n}. {t} · {text}");
            }
            let band = size * 2.2;
            let objs = [
                Obj {
                    kind: Kind::Fill(emath::Rect::from_min_size(
                        emath::pos2(0.0, h - band),
                        emath::vec2(w, band),
                    )),
                    color: ecolor::Color32::from_black_alpha(190),
                    width: 1.0,
                    group: None,
                },
                Obj {
                    kind: Kind::Label(emath::pos2(size * 0.8, h - band + size * 0.5), text, size),
                    color: ecolor::Color32::WHITE,
                    width: 1.0,
                    group: None,
                },
            ];
            phosframe_doc::render::render(&img, &objs)
        })
        .collect()
}

/// Animated GIF of the steps (3 s per step, looping).
pub fn gif(g: &Guide, labels: &Labels) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    let mut out = vec![];
    {
        let mut enc = GifEncoder::new_with_speed(&mut out, 10);
        enc.set_repeat(Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        for f in slides(g, labels, 1200) {
            let frame =
                image::Frame::from_parts(f, 0, 0, image::Delay::from_numer_denom_ms(3000, 1));
            enc.encode_frame(frame).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ HTML

pub fn html(g: &Guide, labels: &Labels) -> Result<String, String> {
    let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
    let c = hex(g.brand.color);
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<!DOCTYPE html>
<html lang="hu"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{t}</title>
<style>
body{{font-family:"Segoe UI",system-ui,sans-serif;max-width:980px;margin:0 auto;padding:24px;color:#1b1f1c;line-height:1.5}}
header{{display:flex;align-items:center;gap:16px;border-bottom:3px solid #{c};padding-bottom:12px;margin-bottom:20px}}
header.branded{{background:#{c};color:#fff;padding:16px 20px;border:0;border-radius:6px}}
header img{{max-height:48px;margin-left:auto}}
h1{{margin:0;font-size:1.8em}} .company{{opacity:.8}}
.step{{margin:28px 0;break-inside:avoid}}
.step h2{{font-size:1.15em;margin:0 0 8px;display:flex;gap:10px;align-items:baseline}}
.num{{background:#{c};color:#fff;border-radius:50%;min-width:1.8em;height:1.8em;display:inline-flex;align-items:center;justify-content:center;font-size:.9em}}
.step img{{max-width:100%;border:1px solid #d5dbd6;border-radius:4px}}
.compact .step{{display:grid;grid-template-columns:1fr 1.2fr;gap:20px;align-items:start}}
footer{{margin-top:40px;font-size:.8em;color:#6b756d}}
.tip{{margin:10px 0 0;padding:10px 14px;border-left:4px solid;border-radius:4px}}
nav.toc ol{{margin:.4em 0 1.4em}} h2.chapter{{font-size:1.45em;border-bottom:2px solid #{c};padding-bottom:4px;margin-top:36px}}
@media print{{body{{max-width:none}}}}
</style></head><body class="{tpl}">
"#,
        t = esc(&g.title),
        tpl = if g.template == Template::Compact {
            "compact"
        } else {
            "classic"
        }
    );
    let _ = write!(
        s,
        "<header{}><div><h1>{}</h1>",
        if g.template == Template::Branded {
            " class=\"branded\""
        } else {
            ""
        },
        esc(&g.title)
    );
    if !g.brand.company.is_empty() {
        let _ = write!(s, "<div class=\"company\">{}</div>", esc(&g.brand.company));
    }
    s.push_str("</div>");
    if let Some(l) = &g.brand.logo_png {
        let _ = write!(
            s,
            "<img alt=\"logo\" src=\"data:image/png;base64,{}\">",
            b64(l)
        );
    }
    s.push_str("</header>\n");
    if !g.intro.trim().is_empty() {
        for para in g.intro.split("\n\n") {
            let _ = writeln!(s, "<p>{}</p>", esc(para).replace('\n', "<br>"));
        }
    }
    if !g.chapters.is_empty() {
        let _ = write!(
            s,
            "<nav class=\"toc\"><strong>{}</strong><ol>",
            esc(&labels.blocks.contents)
        );
        for (n, (_, t)) in g.chapters.iter().enumerate() {
            let _ = write!(s, "<li><a href=\"#ch{}\">{}</a></li>", n + 1, esc(t));
        }
        s.push_str("</ol></nav>\n");
    }
    for (i, (st, img)) in g.steps.iter().zip(pictures(g)).enumerate() {
        if let Some((n, t)) = crate::chapter_at(g, i) {
            let _ = writeln!(s, "<h2 class=\"chapter\" id=\"ch{n}\">{n}. {}</h2>", esc(t));
        }
        let tip = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()).map(|t| {
            let (bg, bd) = tip_colors(t.kind);
            format!("<div class=\"tip\" style=\"background:#{bg};border-color:#{bd}\"><b>{}:</b> {}</div>", esc(tip_word(labels, t.kind)), esc(t.text.trim()).replace('\n', "<br>"))
        }).unwrap_or_default();
        let _ = writeln!(
            s,
            "<section class=\"step\"><h2><span class=\"num\">{n}</span><span>{d}</span></h2><img alt=\"{l} {n}\" src=\"data:image/png;base64,{p}\">{tip}</section>",
            n = i + 1,
            d = esc(&step_text(labels, i, &st.description)).replace('\n', "<br>"),
            l = esc(&labels.step),
            p = b64(&png(&img)?)
        );
    }
    let _ = write!(
        s,
        "<footer>{}</footer>\n</body></html>\n",
        esc(&labels.made_with)
    );
    Ok(s)
}

// ------------------------------------------------------------------ Markdown

/// Writes the pictures to `<name>_files/` next to `path` and returns the Markdown text.
/// Text from the guide (UI element names, window titles, descriptions) as plain Markdown text:
/// no HTML gets through, and Markdown control characters lose their meaning.
fn md_esc(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '#' | '|' | '!' => {
                o.push('\\');
                o.push(c);
            }
            _ => o.push(c),
        }
    }
    o
}

pub fn markdown(g: &Guide, labels: &Labels, path: &Path) -> Result<String, String> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("guide")
        .to_owned();
    let dir_name = format!("{stem}_files");
    let dir = path.with_file_name(&dir_name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut s = format!("# {}\n\n", md_esc(g.title.trim()));
    if !g.brand.company.is_empty() {
        let _ = write!(s, "*{}*\n\n", md_esc(&g.brand.company));
    }
    if !g.intro.trim().is_empty() {
        let _ = write!(s, "{}\n\n", md_esc(g.intro.trim()));
    }
    if !g.chapters.is_empty() {
        let _ = write!(s, "**{}**\n\n", labels.blocks.contents);
        for (n, (_, t)) in g.chapters.iter().enumerate() {
            let _ = writeln!(s, "{}. {}", n + 1, md_esc(t));
        }
        s.push('\n');
    }
    for (i, (st, img)) in g.steps.iter().zip(pictures(g)).enumerate() {
        if let Some((n, t)) = crate::chapter_at(g, i) {
            let _ = write!(s, "## {n}. {}\n\n", md_esc(t));
        }
        let file = format!("step-{:02}.png", i + 1);
        std::fs::write(dir.join(&file), png(&img)?).map_err(|e| e.to_string())?;
        let text = step_text(labels, i, &st.description);
        let mut lines = text.lines();
        let h = if g.chapters.is_empty() { "##" } else { "###" };
        let _ = write!(
            s,
            "{h} {}. {}\n\n",
            i + 1,
            md_esc(lines.next().unwrap_or_default())
        );
        for l in lines {
            let _ = writeln!(s, "{}  ", md_esc(l));
        }
        // spaces in the folder name are written as %20 so every renderer finds the file
        let _ = write!(
            s,
            "![{} {}]({}/{})\n\n",
            labels.step,
            i + 1,
            dir_name.replace(' ', "%20"),
            file
        );
        if let Some(tip) = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()) {
            let _ = write!(
                s,
                "> **{}:** {}\n\n",
                tip_word(labels, tip.kind),
                md_esc(tip.text.trim()).replace('\n', "  \n> ")
            );
        }
    }
    let _ = writeln!(s, "---\n\n*{}*", labels.made_with);
    Ok(s)
}

// ------------------------------------------------------------------ PDF

struct PdfFonts {
    regular: Vec<u8>,
    bold: Vec<u8>,
}

fn pdf_fonts() -> PdfFonts {
    let read = |f: &str| std::fs::read(Path::new(r"C:\Windows\Fonts").join(f)).ok();
    let regular =
        read("segoeui.ttf").unwrap_or_else(|| epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let bold = read("seguisb.ttf").unwrap_or_else(|| regular.clone());
    PdfFonts { regular, bold }
}

/// Greedy word wrap measured with the real font.
fn wrap(font: &FontRef, size: f32, text: &str, width: f32) -> Vec<String> {
    let sf = font.as_scaled(size);
    let w = |s: &str| {
        s.chars()
            .map(|c| sf.h_advance(font.glyph_id(c)))
            .sum::<f32>()
    };
    let mut out = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let cand = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if w(&cand) <= width || line.is_empty() {
                line = cand;
            } else {
                out.push(std::mem::take(&mut line));
                line = word.to_owned();
            }
        }
        out.push(line);
    }
    out
}

pub fn pdf(g: &Guide, labels: &Labels) -> Result<Vec<u8>, String> {
    use krilla::Document;
    use krilla::color::rgb;
    use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
    use krilla::image::Image;
    use krilla::page::PageSettings;
    use krilla::paint::Fill;
    use krilla::text::{Font, TextDirection};

    let fb = pdf_fonts();
    let reg_m = FontRef::try_from_slice(&fb.regular).map_err(|e| e.to_string())?;
    let bold_m = FontRef::try_from_slice(&fb.bold).map_err(|e| e.to_string())?;
    let reg = Font::new(fb.regular.clone().into(), 0).ok_or("font")?;
    let bold = Font::new(fb.bold.clone().into(), 0).ok_or("font")?;
    let (pw, ph, m) = (595.0f32, 842.0f32, 48.0f32);
    let cw = pw - 2.0 * m;
    let brand = rgb::Color::new(g.brand.color[0], g.brand.color[1], g.brand.color[2]);
    let fill = |c: rgb::Color| {
        Some(Fill {
            paint: c.into(),
            ..Fill::default()
        })
    };
    let dark = rgb::Color::new(0x1B, 0x1F, 0x1C);
    let grey = rgb::Color::new(0x6B, 0x75, 0x6D);
    let white = rgb::Color::new(255, 255, 255);
    let pics = pictures(g);

    let mut doc = Document::new();
    doc.set_metadata(
        krilla::metadata::Metadata::new()
            .title(g.title.clone())
            .creator("Phosframe".into())
            .producer("Phosframe".into()),
    );

    // Content is laid out as a list of page items first, then drawn page by page.
    enum Item {
        Rect(f32, f32, f32, f32, rgb::Color),
        Text(f32, f32, bool, f32, String, rgb::Color),
        Image(usize, f32, f32, f32, f32),
        Logo(f32, f32, f32, f32),
        Disc(f32, f32, f32),
        /// Table-of-contents line: chapter index, y (page number filled in when drawing).
        Toc(usize, f32),
    }
    let hexc = |h: &str| {
        let v = u32::from_str_radix(h, 16).unwrap_or(0);
        rgb::Color::new((v >> 16) as u8, (v >> 8) as u8, v as u8)
    };
    let mut chapter_pages: Vec<usize> = vec![];
    let mut pages: Vec<Vec<Item>> = vec![vec![]];
    let mut y = m;
    let bottom = ph - m - 20.0;

    // header
    let title_lines = wrap(
        &bold_m,
        22.0,
        &g.title,
        cw - if g.brand.logo_png.is_some() {
            130.0
        } else {
            0.0
        },
    );
    let logo = g
        .brand
        .logo_png
        .as_ref()
        .and_then(|l| logo_size(l).map(|s| (l, s)));
    let head_h = title_lines.len() as f32 * 28.0
        + if g.brand.company.is_empty() {
            0.0
        } else {
            18.0
        }
        + 8.0;
    let page = pages.last_mut().expect("page");
    if g.template == Template::Branded {
        page.push(Item::Rect(0.0, 0.0, pw, m + head_h + 12.0, brand));
    }
    let tc = if g.template == Template::Branded {
        white
    } else {
        dark
    };
    for l in &title_lines {
        y += 24.0;
        page.push(Item::Text(m, y, true, 22.0, l.clone(), tc));
        y += 4.0;
    }
    if !g.brand.company.is_empty() {
        y += 16.0;
        page.push(Item::Text(
            m,
            y,
            false,
            11.0,
            g.brand.company.clone(),
            if g.template == Template::Branded {
                white
            } else {
                grey
            },
        ));
    }
    if let Some((_, (lw, lh))) = logo {
        let h = 40.0f32.min(head_h);
        let w = (lw as f32 / lh as f32 * h).min(120.0);
        let h = w * lh as f32 / lw as f32;
        page.push(Item::Logo(pw - m - w, m + 2.0, w, h));
    }
    y = m
        + head_h
        + if g.template == Template::Branded {
            30.0
        } else {
            6.0
        };
    if g.template != Template::Branded {
        page.push(Item::Rect(m, y - 4.0, cw, 2.0, brand));
        y += 14.0;
    }
    for l in wrap(&reg_m, 11.0, g.intro.trim(), cw) {
        if g.intro.trim().is_empty() {
            break;
        }
        y += 15.0;
        pages
            .last_mut()
            .expect("page")
            .push(Item::Text(m, y, false, 11.0, l, dark));
    }
    y += 12.0;

    // contents (manual made of several guides)
    if !g.chapters.is_empty() {
        y += 18.0;
        pages.last_mut().expect("page").push(Item::Text(
            m,
            y,
            true,
            13.0,
            labels.blocks.contents.clone(),
            dark,
        ));
        y += 6.0;
        for n in 0..g.chapters.len() {
            y += 16.0;
            pages.last_mut().expect("page").push(Item::Toc(n, y));
        }
        y += 14.0;
    }
    for (i, (st, img)) in g.steps.iter().zip(&pics).enumerate() {
        if let Some((n, t)) = crate::chapter_at(g, i) {
            // every chapter starts on a new page (unless the page is still empty)
            if y > m + 1.0 && !(pages.len() == 1 && g.chapters.is_empty()) {
                pages.push(vec![]);
                y = m;
            }
            chapter_pages.push(pages.len());
            let page = pages.last_mut().expect("page");
            for l in wrap(&bold_m, 17.0, &format!("{n}. {t}"), cw) {
                y += 20.0;
                page.push(Item::Text(m, y, true, 17.0, l, brand));
            }
            y += 6.0;
            page.push(Item::Rect(m, y, cw, 1.5, brand));
            y += 16.0;
        }
        let compact = g.template == Template::Compact;
        let text_w = if compact { cw * 0.38 } else { cw - 30.0 };
        let lines = wrap(
            &bold_m,
            12.0,
            &step_text(labels, i, &st.description),
            text_w,
        );
        let img_w = if compact { cw * 0.58 } else { cw };
        let mut img_h = img_w * img.height() as f32 / img.width() as f32;
        let mut iw = img_w;
        let max_h = bottom - m - 40.0;
        if img_h > max_h {
            iw = img_w * max_h / img_h;
            img_h = max_h;
        }
        let text_h = lines.len() as f32 * 16.0 + 6.0;
        let need = if compact {
            text_h.max(img_h)
        } else {
            text_h + img_h + 8.0
        };
        // keep the tip block on the same page as its step when both fit on one page
        let tip_h = st
            .tip
            .as_ref()
            .filter(|t| !t.text.trim().is_empty())
            .map(|t| {
                wrap(
                    &reg_m,
                    10.5,
                    &format!("{}: {}", tip_word(labels, t.kind), t.text.trim()),
                    cw - 28.0,
                )
                .len() as f32
                    * 14.0
                    + 34.0
            })
            .unwrap_or(0.0);
        let need = if need + tip_h <= bottom - m {
            need + tip_h
        } else {
            need
        };
        if y + need > bottom {
            pages.push(vec![]);
            y = m;
        }
        let page = pages.last_mut().expect("page");
        page.push(Item::Disc(m + 10.0, y + 10.0, 10.0));
        page.push(Item::Text(
            m + 10.0 - if i + 1 >= 10 { 6.0 } else { 3.2 },
            y + 14.0,
            true,
            10.0,
            format!("{}", i + 1),
            white,
        ));
        let mut ty = y;
        for l in &lines {
            ty += 14.5;
            page.push(Item::Text(m + 28.0, ty, true, 12.0, l.clone(), dark));
            ty += 1.5;
        }
        if compact {
            page.push(Item::Image(i, m + cw - iw, y, iw, img_h));
            y += need + 18.0;
        } else {
            let iy = y + text_h + 4.0;
            page.push(Item::Image(i, m, iy, iw, img_h));
            y = iy + img_h + 22.0;
        }
        // tip / warning / note block under the step
        if let Some(tip) = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()) {
            let (bg, bd) = tip_colors(tip.kind);
            let text = format!("{}: {}", tip_word(labels, tip.kind), tip.text.trim());
            let lines = wrap(&reg_m, 10.5, &text, cw - 28.0);
            let bh = lines.len() as f32 * 14.0 + 12.0;
            if y - 12.0 + bh > bottom {
                pages.push(vec![]);
                y = m + 12.0;
            }
            let page = pages.last_mut().expect("page");
            let top = y - 14.0;
            page.push(Item::Rect(m, top, cw, bh, hexc(bg)));
            page.push(Item::Rect(m, top, 3.5, bh, hexc(bd)));
            let mut ty = top + 4.0;
            for l in lines {
                ty += 14.0;
                page.push(Item::Text(m + 14.0, ty, false, 10.5, l, dark));
            }
            y = top + bh + 22.0;
        }
    }

    let n_pages = pages.len();
    let images: Vec<Image> = pics
        .iter()
        .map(|p| Image::from_rgba8(p.as_raw().clone(), p.width(), p.height()))
        .collect();
    let logo_img = logo
        .and_then(|(l, _)| image::load_from_memory(l).ok())
        .map(|i| {
            let i = i.to_rgba8();
            Image::from_rgba8(i.as_raw().clone(), i.width(), i.height())
        });
    for (pi, items) in pages.into_iter().enumerate() {
        let mut page = doc.start_page_with(PageSettings::from_wh(pw, ph).ok_or("page size")?);
        let mut s = page.surface();
        for it in items {
            match it {
                Item::Rect(x, y, w, h, c) => {
                    let mut pb = PathBuilder::new();
                    pb.push_rect(Rect::from_xywh(x, y, w, h).ok_or("rect")?);
                    if let Some(p) = pb.finish() {
                        s.set_fill(fill(c));
                        s.draw_path(&p);
                    }
                }
                Item::Disc(cx, cy, r) => {
                    let mut pb = PathBuilder::new();
                    let k = 0.5523 * r;
                    pb.move_to(cx + r, cy);
                    pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
                    pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
                    pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
                    pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
                    pb.close();
                    if let Some(p) = pb.finish() {
                        s.set_fill(fill(brand));
                        s.draw_path(&p);
                    }
                }
                Item::Text(x, y, b, size, t, c) => {
                    s.set_fill(fill(c));
                    s.draw_text(
                        Point::from_xy(x, y),
                        if b { bold.clone() } else { reg.clone() },
                        size,
                        &t,
                        false,
                        TextDirection::Auto,
                    );
                }
                Item::Image(i, x, y, w, h) => {
                    // size first: an early return between push and pop makes krilla panic
                    let size = Size::from_wh(w, h).ok_or("size")?;
                    s.push_transform(&Transform::from_translate(x, y));
                    s.draw_image(images[i].clone(), size);
                    s.pop();
                    let mut pb = PathBuilder::new();
                    pb.push_rect(Rect::from_xywh(x, y, w, h).ok_or("rect")?);
                    if let Some(p) = pb.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(krilla::paint::Stroke {
                            paint: rgb::Color::new(0xD5, 0xDB, 0xD6).into(),
                            width: 0.6,
                            ..Default::default()
                        }));
                        s.draw_path(&p);
                        s.set_stroke(None);
                    }
                }
                Item::Toc(n, y) => {
                    let title = format!("{}. {}", n + 1, g.chapters[n].1);
                    let pg = chapter_pages
                        .get(n)
                        .map(|p| p.to_string())
                        .unwrap_or_default();
                    s.set_fill(fill(dark));
                    s.draw_text(
                        Point::from_xy(m + 8.0, y),
                        reg.clone(),
                        11.0,
                        &title,
                        false,
                        TextDirection::Auto,
                    );
                    let sf = reg_m.as_scaled(11.0);
                    let nw: f32 = pg.chars().map(|c| sf.h_advance(reg_m.glyph_id(c))).sum();
                    s.draw_text(
                        Point::from_xy(pw - m - nw, y),
                        reg.clone(),
                        11.0,
                        &pg,
                        false,
                        TextDirection::Auto,
                    );
                }
                Item::Logo(x, y, w, h) => {
                    if let (Some(l), Some(size)) = (&logo_img, Size::from_wh(w, h)) {
                        s.push_transform(&Transform::from_translate(x, y));
                        s.draw_image(l.clone(), size);
                        s.pop();
                    }
                }
            }
        }
        // footer
        s.set_fill(fill(grey));
        let foot = if g.brand.company.is_empty() {
            labels.made_with.clone()
        } else {
            format!("{} · {}", g.brand.company, labels.made_with)
        };
        s.draw_text(
            Point::from_xy(m, ph - m + 18.0),
            reg.clone(),
            8.0,
            &foot,
            false,
            TextDirection::Auto,
        );
        let num = format!("{} / {}", pi + 1, n_pages);
        let sf = reg_m.as_scaled(8.0);
        let nw: f32 = num.chars().map(|c| sf.h_advance(reg_m.glyph_id(c))).sum();
        s.draw_text(
            Point::from_xy(pw - m - nw, ph - m + 18.0),
            reg.clone(),
            8.0,
            &num,
            false,
            TextDirection::Auto,
        );
        s.finish();
        page.finish();
    }
    doc.finish().map_err(|e| format!("{e:?}"))
}

// ------------------------------------------------------------------ OOXML helpers

const EMU_PER_PX: u64 = 9525; // 96 dpi

fn zip_package(files: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (name, data) in files {
            let o = zip::write::SimpleFileOptions::default().compression_method(
                if name.ends_with(".png") {
                    zip::CompressionMethod::Stored
                } else {
                    zip::CompressionMethod::Deflated
                },
            );
            z.start_file(name, o).map_err(|e| e.to_string())?;
            z.write_all(&data).map_err(|e| e.to_string())?;
        }
        z.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf.into_inner())
}

fn fit(w: u32, h: u32, max_w: u64, max_h: u64) -> (u64, u64) {
    fit_up(w, h, max_w, max_h, 1.0)
}

/// Fits the picture into the box, enlarging it at most `up` times.
fn fit_up(w: u32, h: u32, max_w: u64, max_h: u64, up: f64) -> (u64, u64) {
    let (w, h) = (w as u64 * EMU_PER_PX, h as u64 * EMU_PER_PX);
    let s = (max_w as f64 / w as f64)
        .min(max_h as f64 / h as f64)
        .min(up);
    ((w as f64 * s) as u64, (h as f64 * s) as u64)
}

fn core_xml(title: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title><dc:creator>Phosframe</dc:creator></cp:coreProperties>"#,
        esc(title)
    )
}

// ------------------------------------------------------------------ DOCX

fn docx_pic(rid: &str, id: usize, cx: u64, cy: u64) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{id}" name="Picture {id}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{id}" name="image{id}.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln w="6350"><a:solidFill><a:srgbClr val="D5DBD6"/></a:solidFill></a:ln></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

fn docx_runs(text: &str) -> String {
    text.lines()
        .map(|l| format!("<w:t xml:space=\"preserve\">{}</w:t>", esc(l)))
        .collect::<Vec<_>>()
        .join("<w:br/>")
}

pub fn docx(g: &Guide, labels: &Labels) -> Result<Vec<u8>, String> {
    let c = hex(g.brand.color);
    let pics = pictures(g);
    let mut media: Vec<(String, Vec<u8>)> = vec![];
    let mut rels = String::new();
    let mut body = String::new();
    let full_w: u64 = 6_000_000; // ~16.5 cm text width (A4, 2 cm margins)
    let mut pid = 1;
    // header block
    if let Some(l) = &g.brand.logo_png
        && let Some((w, h)) = logo_size(l)
    {
        media.push(("word/media/logo.png".into(), l.clone()));
        let _ = write!(
            rels,
            r#"<Relationship Id="rLogo" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/logo.png"/>"#
        );
        let (cx, cy) = fit(w, h, 1_800_000, 540_000);
        let _ = write!(
            body,
            r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr>{}</w:p>"#,
            docx_pic("rLogo", pid, cx, cy)
        );
        pid += 1;
    }
    let shading = if g.template == Template::Branded {
        format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{c}"/>"#)
    } else {
        String::new()
    };
    let title_color = if g.template == Template::Branded {
        "FFFFFF".to_owned()
    } else {
        c.clone()
    };
    let _ = write!(
        body,
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/>{shading}</w:pPr><w:r><w:rPr><w:color w:val="{title_color}"/></w:rPr>{}</w:r></w:p>"#,
        docx_runs(&g.title)
    );
    if !g.brand.company.is_empty() {
        let _ = write!(
            body,
            r#"<w:p><w:r><w:rPr><w:color w:val="6B756D"/></w:rPr>{}</w:r></w:p>"#,
            docx_runs(&g.brand.company)
        );
    }
    for para in g
        .intro
        .trim()
        .split("\n\n")
        .filter(|p| !p.trim().is_empty())
    {
        let _ = write!(body, "<w:p><w:r>{}</w:r></w:p>", docx_runs(para));
    }
    if !g.chapters.is_empty() {
        let _ = write!(
            body,
            r#"<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r>{}</w:r></w:p>"#,
            docx_runs(&labels.blocks.contents)
        );
        for (n, (_, t)) in g.chapters.iter().enumerate() {
            let _ = write!(
                body,
                "<w:p><w:pPr><w:ind w:left=\"284\"/></w:pPr><w:r>{}</w:r></w:p>",
                docx_runs(&format!("{}. {t}", n + 1))
            );
        }
    }
    for (i, (st, img)) in g.steps.iter().zip(&pics).enumerate() {
        if let Some((n, t)) = crate::chapter_at(g, i) {
            let _ = write!(
                body,
                r#"<w:p><w:pPr><w:pStyle w:val="Heading2"/><w:pageBreakBefore/><w:pBdr><w:bottom w:val="single" w:sz="12" w:space="4" w:color="{c}"/></w:pBdr></w:pPr><w:r><w:rPr><w:color w:val="{c}"/></w:rPr>{}</w:r></w:p>"#,
                docx_runs(&format!("{n}. {t}"))
            );
        }
        let name = format!("word/media/step{:02}.png", i + 1);
        media.push((name, png(img)?));
        let rid = format!("rStep{}", i + 1);
        let _ = write!(
            rels,
            r#"<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/step{:02}.png"/>"#,
            i + 1
        );
        let heading = format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:keepNext/></w:pPr><w:r><w:rPr><w:color w:val="{c}"/></w:rPr><w:t xml:space="preserve">{}.  </w:t></w:r><w:r>{}</w:r></w:p>"#,
            i + 1,
            docx_runs(&step_text(labels, i, &st.description))
        );
        if g.template == Template::Compact {
            let (cx, cy) = fit(img.width(), img.height(), 3_500_000, 4_000_000);
            let _ = write!(
                body,
                r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblLook w:val="0000"/></w:tblPr><w:tblGrid><w:gridCol w:w="3600"/><w:gridCol w:w="6038"/></w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="3600" w:type="dxa"/></w:tcPr>{heading}</w:tc><w:tc><w:tcPr><w:tcW w:w="6038" w:type="dxa"/></w:tcPr><w:p>{}</w:p></w:tc></w:tr></w:tbl><w:p/>"#,
                docx_pic(&rid, pid, cx, cy)
            );
        } else {
            let (cx, cy) = fit(img.width(), img.height(), full_w, 7_500_000);
            let _ = write!(body, "{heading}<w:p>{}</w:p>", docx_pic(&rid, pid, cx, cy));
        }
        if let Some(tip) = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()) {
            let (bg, bd) = tip_colors(tip.kind);
            let _ = write!(
                body,
                r#"<w:p><w:pPr><w:pBdr><w:left w:val="single" w:sz="24" w:space="8" w:color="{bd}"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="{bg}"/><w:ind w:left="170" w:right="113"/></w:pPr><w:r><w:rPr><w:b/></w:rPr>{}</w:r><w:r>{}</w:r></w:p>"#,
                docx_runs(&format!("{}: ", tip_word(labels, tip.kind))),
                docx_runs(tip.text.trim())
            );
        }
        pid += 1;
    }
    let _ = write!(
        body,
        r#"<w:p><w:r><w:rPr><w:color w:val="6B756D"/><w:sz w:val="16"/></w:rPr>{}</w:r></w:p>"#,
        docx_runs(&labels.made_with)
    );

    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="567" w:footer="567" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let styles = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Segoe UI" w:hAnsi="Segoe UI" w:cs="Segoe UI" w:eastAsia="Segoe UI"/><w:sz w:val="21"/><w:szCs w:val="21"/><w:lang w:val="hu-HU"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="160"/></w:pPr><w:rPr><w:rFonts w:ascii="Segoe UI Semibold" w:hAnsi="Segoe UI Semibold"/><w:sz w:val="44"/><w:szCs w:val="44"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:ascii="Segoe UI Semibold" w:hAnsi="Segoe UI Semibold"/><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="160"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:ascii="Segoe UI Semibold" w:hAnsi="Segoe UI Semibold"/><w:sz w:val="34"/><w:szCs w:val="34"/></w:rPr></w:style></w:styles>"#,
    );
    let doc_rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>{rels}</Relationships>"#
    );
    let mut files = vec![
        (
            "[Content_Types].xml".to_owned(),
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
                .as_bytes()
                .to_vec(),
        ),
        (
            "_rels/.rels".to_owned(),
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
                .as_bytes()
                .to_vec(),
        ),
        ("docProps/core.xml".to_owned(), core_xml(&g.title).into_bytes()),
        ("word/document.xml".to_owned(), document.into_bytes()),
        ("word/styles.xml".to_owned(), styles.into_bytes()),
        ("word/_rels/document.xml.rels".to_owned(), doc_rels.into_bytes()),
    ];
    files.extend(media);
    zip_package(files)
}

// ------------------------------------------------------------------ PPTX

const PPTX_THEME: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Phosframe"><a:themeElements><a:clrScheme name="Phosframe"><a:dk1><a:srgbClr val="1B1F1C"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="17231A"/></a:dk2><a:lt2><a:srgbClr val="E0EDE3"/></a:lt2><a:accent1><a:srgbClr val="0A8F3C"/></a:accent1><a:accent2><a:srgbClr val="639B70"/></a:accent2><a:accent3><a:srgbClr val="33FF66"/></a:accent3><a:accent4><a:srgbClr val="84998A"/></a:accent4><a:accent5><a:srgbClr val="00CC44"/></a:accent5><a:accent6><a:srgbClr val="101812"/></a:accent6><a:hlink><a:srgbClr val="0A8F3C"/></a:hlink><a:folHlink><a:srgbClr val="639B70"/></a:folHlink></a:clrScheme><a:fontScheme name="Phosframe"><a:majorFont><a:latin typeface="Segoe UI Semibold"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Segoe UI"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Phosframe"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#;

const NS_P: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const EMPTY_TREE: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;

#[allow(clippy::too_many_arguments)]
fn p_text(
    id: usize,
    x: u64,
    y: u64,
    cx: u64,
    cy: u64,
    size_pt: u32,
    bold: bool,
    color: &str,
    text: &str,
) -> String {
    let paras: String = text
        .lines()
        .map(|l| format!(r#"<a:p><a:r><a:rPr lang="hu-HU" sz="{}" b="{}" dirty="0"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#, size_pt * 100, bold as u8, esc(l)))
        .collect();
    let paras = if paras.is_empty() {
        "<a:p><a:endParaRPr lang=\"hu-HU\"/></a:p>".to_owned()
    } else {
        paras
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Text {id}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"#
    )
}

fn p_rect(id: usize, x: u64, y: u64, cx: u64, cy: u64, color: &str, ellipse: bool) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Shape {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="{}"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
        if ellipse { "ellipse" } else { "rect" }
    )
}

fn p_pic(id: usize, rid: &str, x: u64, y: u64, cx: u64, cy: u64) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="Picture {id}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln w="6350"><a:solidFill><a:srgbClr val="D5DBD6"/></a:solidFill></a:ln></p:spPr></p:pic>"#
    )
}

pub fn pptx(g: &Guide, labels: &Labels) -> Result<Vec<u8>, String> {
    let (sw, sh) = (12_192_000u64, 6_858_000u64);
    let mg = 457_200u64; // 0.5"
    let c = hex(g.brand.color);
    let pics = pictures(g);
    let logo = g
        .brand
        .logo_png
        .as_ref()
        .and_then(|l| logo_size(l).map(|s| (l.clone(), s)));
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut slides: Vec<(String, String)> = vec![]; // (xml, rels)
    let branded = g.template == Template::Branded;
    let logo_rel = r#"<Relationship Id="rLogo" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/logo.png"/>"#;
    let layout_rel = r#"<Relationship Id="rLayout" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#;
    let logo_shape = |id: usize| -> String {
        match &logo {
            Some((_, (w, h))) => {
                let (cx, cy) = fit(*w, *h, 1_800_000, 500_000);
                p_pic(id, "rLogo", sw - mg - cx, 230_000, cx, cy)
            }
            None => String::new(),
        }
    };

    // title slide
    {
        let mut t = String::new();
        if branded {
            t += &p_rect(2, 0, 0, sw, sh, &c, false);
        } else {
            t += &p_rect(2, mg, 3_300_000, 1_500_000, 50_000, &c, false);
        }
        let fg = if branded { "FFFFFF" } else { "1B1F1C" };
        t += &p_text(
            3,
            mg,
            1_700_000,
            sw - 2 * mg,
            1_500_000,
            40,
            true,
            fg,
            &g.title,
        );
        let sub = [g.brand.company.as_str(), g.intro.trim()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join("\n");
        t += &p_text(
            4,
            mg,
            3_500_000,
            sw - 2 * mg,
            2_600_000,
            18,
            false,
            if branded { "FFFFFF" } else { "4A544C" },
            &sub,
        );
        t += &logo_shape(5);
        slides.push((
            t,
            format!("{layout_rel}{}", if logo.is_some() { logo_rel } else { "" }),
        ));
    }
    if !g.chapters.is_empty() {
        let mut t = p_text(
            2,
            mg,
            400_000,
            sw - 2 * mg,
            800_000,
            30,
            true,
            "1B1F1C",
            &labels.blocks.contents,
        );
        t += &p_rect(3, mg, 1_200_000, 1_500_000, 40_000, &c, false);
        let list: Vec<String> = g
            .chapters
            .iter()
            .enumerate()
            .map(|(n, (_, ch))| format!("{}. {ch}", n + 1))
            .collect();
        t += &p_text(
            4,
            mg,
            1_450_000,
            sw - 2 * mg,
            sh - 1_900_000,
            20,
            false,
            "4A544C",
            &list.join(
                "
",
            ),
        );
        slides.push((t, layout_rel.to_owned()));
    }
    for (i, (st, img)) in g.steps.iter().zip(&pics).enumerate() {
        if let Some((n, ch)) = crate::chapter_at(g, i) {
            let mut t = p_rect(2, 0, 0, sw, sh, &c, false);
            t += &p_text(
                3,
                mg,
                2_300_000,
                sw - 2 * mg,
                1_800_000,
                36,
                true,
                "FFFFFF",
                &format!("{n}. {ch}"),
            );
            slides.push((t, layout_rel.to_owned()));
        }
        files.push((format!("ppt/media/step{:02}.png", i + 1), png(img)?));
        let mut t = String::new();
        let top = 1_250_000u64;
        if branded {
            t += &p_rect(2, 0, 0, sw, 1_000_000, &c, false);
        }
        t += &p_rect(
            3,
            mg,
            300_000,
            480_000,
            480_000,
            if branded { "FFFFFF" } else { &c },
            true,
        );
        t += &p_text(
            4,
            mg - 40_000,
            330_000,
            560_000,
            440_000,
            18,
            true,
            if branded { &c } else { "FFFFFF" },
            &format!("{}", i + 1),
        )
        .replace("<a:p>", "<a:p><a:pPr algn=\"ctr\"/>");
        let mut text = step_text(labels, i, &st.description);
        if let Some(tip) = st.tip.as_ref().filter(|t| !t.text.trim().is_empty()) {
            text = format!(
                "{text}
{}: {}",
                tip_word(labels, tip.kind),
                tip.text.trim()
            );
        }
        let fg = if branded { "FFFFFF" } else { "1B1F1C" };
        if g.template == Template::Compact {
            t += &p_text(
                5,
                mg + 620_000,
                300_000,
                4_000_000,
                sh - 600_000,
                20,
                true,
                fg,
                &text,
            );
            let (cx, cy) = fit_up(
                img.width(),
                img.height(),
                sw - 5_200_000 - mg,
                sh - top - mg,
                3.0,
            );
            t += &p_pic(6, "rImg", sw - mg - cx, top, cx, cy);
        } else {
            t += &p_text(
                5,
                mg + 620_000,
                260_000,
                sw - 2 * mg - 620_000 - if logo.is_some() { 2_000_000 } else { 0 },
                900_000,
                20,
                true,
                fg,
                &text,
            );
            let (cx, cy) = fit_up(
                img.width(),
                img.height(),
                sw - 2 * mg,
                sh - top - 300_000,
                3.0,
            );
            t += &p_pic(6, "rImg", (sw - cx) / 2, top, cx, cy);
        }
        t += &logo_shape(7);
        slides.push((
            t,
            format!(
                r#"{layout_rel}<Relationship Id="rImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/step{:02}.png"/>{}"#,
                i + 1,
                if logo.is_some() { logo_rel } else { "" }
            ),
        ));
    }
    if let Some((l, _)) = &logo {
        files.push(("ppt/media/logo.png".into(), l.clone()));
    }
    let rels_hdr = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
    let mut ct_slides = String::new();
    let mut pres_rels = String::new();
    let mut sld_ids = String::new();
    for (i, (tree, rels)) in slides.iter().enumerate() {
        let n = i + 1;
        files.push((
            format!("ppt/slides/slide{n}.xml"),
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld {NS_P}><p:cSld><p:spTree>{EMPTY_TREE}{tree}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#)
            .into_bytes(),
        ));
        files.push((
            format!("ppt/slides/_rels/slide{n}.xml.rels"),
            format!("{rels_hdr}{rels}</Relationships>").into_bytes(),
        ));
        let _ = write!(
            ct_slides,
            r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#
        );
        let _ = write!(
            pres_rels,
            r#"<Relationship Id="rS{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{n}.xml"/>"#
        );
        let _ = write!(sld_ids, r#"<p:sldId id="{}" r:id="rS{n}"/>"#, 255 + n);
    }
    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>{ct_slides}</Types>"#
    );
    let presentation = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation {NS_P}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rM1"/></p:sldMasterIdLst><p:sldIdLst>{sld_ids}</p:sldIdLst><p:sldSz cx="{sw}" cy="{sh}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
    );
    let master = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster {NS_P}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{EMPTY_TREE}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rL1"/></p:sldLayoutIdLst></p:sldMaster>"#
    );
    let layout = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout {NS_P} type="blank" preserve="1"><p:cSld name="Blank"><p:spTree>{EMPTY_TREE}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#
    );
    files.splice(
        0..0,
        [
            ("[Content_Types].xml".to_owned(), content_types.into_bytes()),
            (
                "_rels/.rels".to_owned(),
                format!(r#"{rels_hdr}<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#).into_bytes(),
            ),
            ("docProps/core.xml".to_owned(), core_xml(&g.title).into_bytes()),
            ("ppt/presentation.xml".to_owned(), presentation.into_bytes()),
            (
                "ppt/_rels/presentation.xml.rels".to_owned(),
                format!(r#"{rels_hdr}<Relationship Id="rM1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rT1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>{pres_rels}</Relationships>"#).into_bytes(),
            ),
            ("ppt/slideMasters/slideMaster1.xml".to_owned(), master.into_bytes()),
            (
                "ppt/slideMasters/_rels/slideMaster1.xml.rels".to_owned(),
                format!(r#"{rels_hdr}<Relationship Id="rL1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rT1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#).into_bytes(),
            ),
            ("ppt/slideLayouts/slideLayout1.xml".to_owned(), layout.into_bytes()),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_owned(),
                format!(r#"{rels_hdr}<Relationship Id="rM1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#).into_bytes(),
            ),
            ("ppt/theme/theme1.xml".to_owned(), PPTX_THEME.as_bytes().to_vec()),
        ],
    );
    zip_package(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::sample_guide;

    fn labels() -> Labels {
        Labels {
            step: "Lépés".into(),
            made_with: "Készült a Phosframe programmal".into(),
            log: LogLabels::default(),
            blocks: BlockLabels {
                tip: "Tipp".into(),
                warning: "Figyelem".into(),
                note: "Megjegyzés".into(),
                contents: "Tartalom".into(),
            },
        }
    }

    fn out_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("phosframe-steps-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn wrap_breaks_long_text() {
        let f = pdf_fonts();
        let font = FontRef::try_from_slice(&f.regular).unwrap();
        let lines = wrap(
            &font,
            12.0,
            "egy kettő három négy öt hat hét nyolc kilenc tíz",
            80.0,
        );
        assert!(lines.len() > 2, "{lines:?}");
        assert_eq!(
            lines.join(" "),
            "egy kettő három négy öt hat hét nyolc kilenc tíz"
        );
    }

    #[test]
    fn pdf_is_valid_and_has_a_page_per_overflow() {
        let mut g = sample_guide();
        for t in [Template::Classic, Template::Compact, Template::Branded] {
            g.template = t;
            let b = pdf(&g, &labels()).unwrap();
            assert!(b.starts_with(b"%PDF-"), "{t:?}");
            assert!(b.trim_ascii_end().ends_with(b"%%EOF"), "{t:?}");
            std::fs::write(out_dir().join(format!("guide-{t:?}.pdf")), &b).unwrap();
        }
        // many tall steps → several pages
        g.template = Template::Classic;
        let s = g.steps[0].clone();
        g.steps = vec![s; 8];
        let b = pdf(&g, &labels()).unwrap();
        std::fs::write(out_dir().join("guide.pdf"), &b).unwrap();
        assert!(b.len() > 2000);
    }

    #[test]
    fn html_is_self_contained() {
        let h = html(&sample_guide(), &labels()).unwrap();
        assert!(h.contains("Számla rögzítése"));
        assert_eq!(
            h.matches("data:image/png;base64,").count(),
            4,
            "3 steps + logo"
        );
        assert!(h.contains("„Mentés”"));
        assert!(!h.contains("<script"));
    }

    #[test]
    fn markdown_writes_images() {
        let d = out_dir();
        let p = d.join("my guide.md");
        export(&sample_guide(), &labels(), &p).unwrap();
        let md = std::fs::read_to_string(&p).unwrap();
        assert!(md.starts_with("# Számla rögzítése"));
        assert!(md.contains("](my%20guide_files/step-03.png)"));
        assert!(d.join("my guide_files").join("step-03.png").exists());
        // UI element names are text, never HTML or Markdown
        assert_eq!(
            md_esc("<img src=x onerror=alert(1)> **[x](javascript:1)**"),
            r"&lt;img src=x onerror=alert(1)&gt; \*\*\[x\](javascript:1)\*\*"
        );
    }

    fn zip_names(b: &[u8]) -> Vec<String> {
        let z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        z.file_names()
            .filter_map(|n| n.ok().map(|s| s.into_owned()))
            .collect()
    }

    fn zip_part(b: &[u8], name: &str) -> String {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut s = String::new();
        z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn docx_package_parts() {
        let b = docx(&sample_guide(), &labels()).unwrap();
        let n = zip_names(&b);
        for part in [
            "[Content_Types].xml",
            "word/document.xml",
            "word/styles.xml",
            "word/_rels/document.xml.rels",
            "word/media/step03.png",
            "word/media/logo.png",
        ] {
            assert!(n.iter().any(|x| x == part), "{part} in {n:?}");
        }
        std::fs::write(out_dir().join("guide.docx"), &b).unwrap();
    }

    #[test]
    fn pptx_package_parts() {
        let b = pptx(&sample_guide(), &labels()).unwrap();
        let n = zip_names(&b);
        assert!(
            n.iter().any(|x| x == "ppt/slides/slide4.xml"),
            "title + 3 steps"
        );
        assert!(!n.iter().any(|x| x == "ppt/slides/slide5.xml"));
        std::fs::write(out_dir().join("guide.pptx"), &b).unwrap();
    }

    #[test]
    fn text_log_lists_every_click() {
        let mut l = labels();
        l.log.kinds.insert("button".into(), "gomb".into());
        let t = text_log(&sample_guide(), &l);
        assert!(t.starts_with('\u{feff}'));
        assert!(t.contains("1. [10:00:01] Left click\r\n"));
        assert!(t.contains("Element: „Gomb 2” (gomb)"));
        assert!(t.contains("Position: 300, 200"));
        assert!(t.contains("Description: Kattintson a „Mentés” gombra."));
        assert_eq!(t.matches("Application: Teszt.exe").count(), 3);
    }

    fn manual() -> Guide {
        let mut a = sample_guide();
        a.steps[1].tip = Some(crate::Tip {
            kind: crate::TipKind::Warning,
            text: "Ne zárja be az ablakot!".into(),
        });
        let mut b = sample_guide();
        b.title = "Második fejezet".into();
        crate::merge(vec![a, b], "Kézikönyv")
    }

    #[test]
    fn manual_has_chapters_contents_and_tips_in_every_format() {
        let g = manual();
        assert_eq!(g.steps.len(), 6);
        assert_eq!(crate::chapter_at(&g, 3), Some((2, "Második fejezet")));
        let l = labels();
        let html = html(&g, &l).unwrap();
        assert!(
            html.contains("Tartalom")
                && html.contains("Második fejezet")
                && html.contains("Ne zárja be az ablakot!")
        );
        let t = text_log(&g, &l);
        assert!(t.contains("Második fejezet") && t.contains("Ne zárja be az ablakot!"));
        let pdf_b = pdf(&g, &l).unwrap();
        assert!(pdf_b.starts_with(b"%PDF"));
        let docx_b = docx(&g, &l).unwrap();
        let doc = zip_part(&docx_b, "word/document.xml");
        assert!(
            doc.contains("pageBreakBefore")
                && doc.contains("Figyelem: ")
                && doc.contains("Második fejezet")
        );
        let pptx_b = pptx(&g, &l).unwrap();
        // title + contents + 2 chapter slides + 6 steps
        let n = zip_names(&pptx_b);
        assert!(
            n.iter().any(|x| x == "ppt/slides/slide10.xml")
                && !n.iter().any(|x| x == "ppt/slides/slide11.xml"),
            "{n:?}"
        );
        let d = out_dir();
        std::fs::write(d.join("manual.pdf"), &pdf_b).unwrap();
        std::fs::write(d.join("manual.docx"), &docx_b).unwrap();
        std::fs::write(d.join("manual.pptx"), &pptx_b).unwrap();
        export(&g, &l, &d.join("manual.gif")).unwrap();
        let gif_b = std::fs::read(d.join("manual.gif")).unwrap();
        assert!(gif_b.starts_with(b"GIF89a"));
    }

    #[test]
    fn format_from_path() {
        assert_eq!(Format::from_path(Path::new("a.PDF")), Some(Format::Pdf));
        assert_eq!(Format::from_path(Path::new("a.htm")), Some(Format::Html));
        assert_eq!(Format::from_path(Path::new("a.doc")), None);
    }

    #[test]
    fn control_characters_keep_office_xml_valid() {
        let g = crate::Guide {
            title: "a\u{B}b\u{1}c\u{FFFE}".into(),
            steps: vec![crate::Step {
                image: image::RgbaImage::new(40, 30),
                description: "first\u{B}second".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let labels = Labels {
            step: "Step".into(),
            made_with: "x".into(),
            log: Default::default(),
            blocks: Default::default(),
        };
        for bytes in [docx(&g, &labels).unwrap(), pptx(&g, &labels).unwrap()] {
            let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
            for i in 0..z.len() {
                let mut f = z.by_index(i).unwrap();
                let mut text = String::new();
                if std::io::Read::read_to_string(&mut f, &mut text).is_ok() {
                    let bad = text
                        .chars()
                        .any(|c| ((c as u32) < 0x20 && !"\t\n\r".contains(c)) || c == '\u{FFFE}');
                    assert!(!bad, "{i}. part has a character XML does not allow");
                }
            }
        }
    }
}
