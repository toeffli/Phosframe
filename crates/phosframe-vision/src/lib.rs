//! Image analysis with classic methods only (no generative AI):
//! - `ocr`: Windows.Media.Ocr (offline, part of Windows),
//! - `sensitive`: rule-based detection of personal data in recognised text,
//! - `background`: border flood-fill background removal.

pub mod background;
pub mod layout;
pub mod ocr;
pub mod qr;
pub mod sensitive;

/// Axis-aligned box in image pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl BBox {
    pub fn union(self, o: BBox) -> BBox {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = (self.x + self.w).max(o.x + o.w);
        let y1 = (self.y + self.h).max(o.y + o.h);
        BBox {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub bbox: BBox,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub words: Vec<Word>,
}

impl Line {
    /// Words joined by single spaces (the text rules run on).
    pub fn text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn bbox(&self) -> Option<BBox> {
        self.words.iter().map(|w| w.bbox).reduce(BBox::union)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrText {
    pub lines: Vec<Line>,
    pub language: String,
}

impl OcrText {
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(Line::text)
            .collect::<Vec<_>>()
            .join("\n")
    }
}
