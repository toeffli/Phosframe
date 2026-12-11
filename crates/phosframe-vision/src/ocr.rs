//! Offline OCR with Windows.Media.Ocr. Works for every language whose OCR pack is installed
//! (Settings → Time & language → Language → language options → Optical character recognition).

use crate::{BBox, Line, OcrText, Word};
use image::RgbaImage;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::HSTRING;

/// BCP-47 tags of the installed OCR languages.
pub fn languages() -> Vec<String> {
    OcrEngine::AvailableRecognizerLanguages()
        .map(|v| {
            v.into_iter()
                .filter_map(|l| l.LanguageTag().ok().map(|t| t.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn engine(preferred: &str) -> Result<(OcrEngine, String), String> {
    // 1) the UI language (hu/en/de), 2) any installed language with that prefix, 3) the user profile languages
    let installed = languages();
    let tag = installed.iter().find(|t| {
        t.eq_ignore_ascii_case(preferred)
            || t.to_lowercase()
                .starts_with(&format!("{}-", preferred.to_lowercase()))
    });
    if let Some(t) = tag {
        let lang =
            Language::CreateLanguage(&HSTRING::from(t.as_str())).map_err(|e| e.to_string())?;
        if let Ok(e) = OcrEngine::TryCreateFromLanguage(&lang) {
            return Ok((e, t.clone()));
        }
    }
    let e = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("no OCR language installed ({e})"))?;
    let l = e
        .RecognizerLanguage()
        .and_then(|l| l.LanguageTag())
        .map(|t| t.to_string())
        .unwrap_or_default();
    Ok((e, l))
}

/// Languages Phosframe offers for OCR (their Windows OCR packs can be installed by the setup).
pub const OFFERED: [&str; 3] = ["hu", "de", "en"];

/// How plausible a recognition result is: letters in real-looking words (2+ letters, no digits mixed in).
fn score(t: &OcrText) -> usize {
    t.lines
        .iter()
        .flat_map(|l| &l.words)
        .filter(|w| {
            w.text.chars().count() >= 2
                && w.text
                    .chars()
                    .all(|c| c.is_alphabetic() || "-'’.,;:!?()„“\"".contains(c))
        })
        .map(|w| w.text.chars().filter(|c| c.is_alphabetic()).count())
        .sum()
}

/// `choice`: "auto" or a language code (hu/de/en). Auto runs every installed language of
/// hu/de/en (the UI language first) and keeps the most plausible result.
pub fn recognize_best(img: &RgbaImage, choice: &str, ui_lang: &str) -> Result<OcrText, String> {
    if choice != "auto" {
        return recognize(img, choice);
    }
    let installed = languages();
    let mut order: Vec<&str> = vec![ui_lang];
    order.extend(OFFERED.iter().copied().filter(|l| *l != ui_lang));
    let candidates: Vec<&str> = order
        .into_iter()
        .filter(|l| {
            installed
                .iter()
                .any(|t| t.to_lowercase() == *l || t.to_lowercase().starts_with(&format!("{l}-")))
        })
        .collect();
    if candidates.len() <= 1 {
        return recognize(img, candidates.first().copied().unwrap_or(ui_lang));
    }
    let mut best: Option<(usize, OcrText)> = None;
    let mut last_err = String::new();
    for l in candidates {
        match recognize(img, l) {
            // strictly better only: ties keep the earlier (UI) language
            Ok(t) => {
                let s = score(&t);
                if best.as_ref().is_none_or(|(b, _)| s > *b) {
                    best = Some((s, t));
                }
            }
            Err(e) => last_err = e,
        }
    }
    best.map(|(_, t)| t).ok_or(last_err)
}

/// Recognises text; large images are scaled down to the engine limit and boxes scaled back.
pub fn recognize(img: &RgbaImage, preferred_lang: &str) -> Result<OcrText, String> {
    let (engine, language) = engine(preferred_lang)?;
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600).max(100);
    let (w, h) = img.dimensions();
    // small text is read much better at 2x; large images are scaled down to the engine limit
    let scale = (max as f32 / w.max(h) as f32).min(2.0);
    let src = if (scale - 1.0).abs() > 0.01 {
        image::imageops::resize(
            img,
            ((w as f32 * scale) as u32).max(1),
            ((h as f32 * scale) as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img.clone()
    };
    let mut bgra = src.as_raw().clone();
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let writer = DataWriter::new().map_err(|e| e.to_string())?;
    writer.WriteBytes(&bgra).map_err(|e| e.to_string())?;
    let buffer = writer.DetachBuffer().map_err(|e| e.to_string())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        src.width() as i32,
        src.height() as i32,
    )
    .map_err(|e| e.to_string())?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let inv = 1.0 / scale;
    let mut lines = vec![];
    for line in result.Lines().map_err(|e| e.to_string())? {
        let mut words = vec![];
        for word in line.Words().map_err(|e| e.to_string())? {
            let r = word.BoundingRect().map_err(|e| e.to_string())?;
            words.push(Word {
                text: word.Text().map(|t| t.to_string()).unwrap_or_default(),
                bbox: BBox {
                    x: r.X * inv,
                    y: r.Y * inv,
                    w: r.Width * inv,
                    h: r.Height * inv,
                },
            });
        }
        if !words.is_empty() {
            lines.push(Line { words });
        }
    }
    Ok(OcrText { lines, language })
}

#[cfg(test)]
mod tests {
    use super::*;
    use phosframe_doc::{Kind, Obj};

    #[test]
    fn recognises_rendered_text_with_positions() {
        let langs = languages();
        eprintln!("OCR languages: {langs:?}");
        if langs.is_empty() {
            eprintln!("no OCR language pack installed - skipping");
            return;
        }
        let base = RgbaImage::from_pixel(900, 200, image::Rgba([255, 255, 255, 255]));
        let text = Obj {
            kind: Kind::Text(emath::pos2(20.0, 40.0), "Invoice 2026 total 4711".into()),
            color: ecolor::Color32::BLACK,
            width: 6.0,
            group: None,
        };
        let img = phosframe_doc::render::render(
            &base,
            &[Obj {
                color: ecolor::Color32::WHITE,
                ..text
            }],
        );
        let r = recognize(&img, "en").unwrap();
        let all = r.text();
        eprintln!("recognised: {all:?} ({})", r.language);
        assert!(all.contains("2026") && all.contains("4711"), "{all}");
        let w = r
            .lines
            .iter()
            .flat_map(|l| &l.words)
            .find(|w| w.text.contains("4711"))
            .unwrap();
        assert!(
            w.bbox.x > 150.0 && w.bbox.y > 30.0 && w.bbox.y < 120.0,
            "{:?}",
            w.bbox
        );
    }
}

#[cfg(test)]
mod score_tests {
    use super::*;

    fn text(words: &[&str]) -> OcrText {
        OcrText {
            lines: vec![Line {
                words: words
                    .iter()
                    .map(|w| Word {
                        text: (*w).into(),
                        bbox: BBox {
                            x: 0.0,
                            y: 0.0,
                            w: 1.0,
                            h: 1.0,
                        },
                    })
                    .collect(),
            }],
            language: String::new(),
        }
    }

    #[test]
    fn plausible_words_score_higher() {
        assert!(
            score(&text(&["Kattintson", "a", "Mentés", "gombra."]))
                > score(&text(&["Ka77in", "a", "Men1és", "g0mbra"]))
        );
        assert_eq!(score(&text(&["x", "12", "a1"])), 0);
    }
}
