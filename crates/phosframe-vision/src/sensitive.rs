//! Rule-based detection of sensitive data in OCR text (no AI). Matches map back to word boxes
//! so they can become redaction objects.

use crate::{BBox, OcrText};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    Email,
    Phone,
    Iban,
    CardNumber,
    IpAddress,
    Url,
    Custom,
}

impl Rule {
    pub const BUILTIN: [Rule; 6] = [
        Rule::Email,
        Rule::Phone,
        Rule::Iban,
        Rule::CardNumber,
        Rule::IpAddress,
        Rule::Url,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Rule::Email => "rule-email",
            Rule::Phone => "rule-phone",
            Rule::Iban => "rule-iban",
            Rule::CardNumber => "rule-card",
            Rule::IpAddress => "rule-ip",
            Rule::Url => "rule-url",
            Rule::Custom => "rule-custom",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    pub text: String,
    pub bbox: BBox,
}

fn re(rule: Rule) -> &'static Regex {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    let all = RES.get_or_init(|| {
        [
            r"(?i)[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}",
            r"(?:\+|00)\d{1,3}[\s\-/]?(?:\(?\d{1,4}\)?[\s\-/]?){2,5}\d{2,4}|\(?0\d{1,3}\)?[\s\-/]?\d{3,4}[\s\-/]?\d{3,4}",
            r"(?i)\b[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]{4}){2,7}(?:[ ]?[A-Z0-9]{1,4})?\b",
            r"\b(?:\d[ \-]?){12,18}\d\b",
            r"\b(?:25[0-5]|2[0-4]\d|1?\d?\d)(?:\.(?:25[0-5]|2[0-4]\d|1?\d?\d)){3}\b",
            r"(?i)\b(?:https?://|www\.)[^\s]+",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("valid builtin regex"))
        .collect()
    });
    &all[Rule::BUILTIN.iter().position(|r| *r == rule).unwrap_or(0)]
}

/// Luhn checksum for card numbers.
pub fn luhn(digits: &str) -> bool {
    let d: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() < 13 {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 { y - 9 } else { y }
            } else {
                x
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// ISO 13616 mod-97 check.
pub fn iban_valid(s: &str) -> bool {
    let s: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    if s.len() < 15 || s.len() > 34 {
        return false;
    }
    let rearranged = format!("{}{}", &s[4..], &s[..4]);
    let mut rem: u32 = 0;
    for c in rearranged.chars() {
        let v = match c {
            '0'..='9' => c as u32 - '0' as u32,
            'A'..='Z' => c as u32 - 'A' as u32 + 10,
            _ => return false,
        };
        for digit in v.to_string().chars() {
            rem = (rem * 10 + digit.to_digit(10).unwrap_or(0)) % 97;
        }
    }
    rem == 1
}

fn validate(rule: Rule, m: &str) -> bool {
    match rule {
        Rule::CardNumber => luhn(m),
        Rule::Iban => iban_valid(m),
        Rule::Phone => m.chars().filter(|c| c.is_ascii_digit()).count() >= 8,
        _ => true,
    }
}

/// Hides payment data (card numbers with a valid check digit, valid IBANs) in typed text:
/// every character of a match becomes "•". Returns the text and whether anything was hidden.
pub fn mask_payment_data(text: &str) -> (String, bool) {
    let mut out = text.to_owned();
    let mut hidden = false;
    for rule in [Rule::Iban, Rule::CardNumber] {
        let ranges: Vec<(usize, usize)> = re(rule)
            .find_iter(&out)
            .filter(|m| validate(rule, m.as_str()))
            .map(|m| (m.start(), m.end()))
            .collect();
        for (a, b) in ranges.into_iter().rev() {
            let dots = "•".repeat(out[a..b].chars().count());
            out.replace_range(a..b, &dots);
            hidden = true;
        }
    }
    (out, hidden)
}

/// Typical OCR confusions inside number-like words (O→0, I/l/|→1), same length so spans stay valid.
fn normalize_digits(text: &str) -> String {
    let confusable = |c: char| matches!(c, 'O' | 'o' | 'I' | 'l' | '|');
    let words: Vec<&str> = text.split(' ').collect();
    let mut prev_numeric = false;
    let mut out = Vec::with_capacity(words.len());
    for w in words {
        let digits = w.chars().filter(|c| c.is_ascii_digit()).count();
        let only_num_like = !w.is_empty() && w.chars().all(|c| c.is_ascii_digit() || confusable(c));
        // a word of digits/look-alikes that has a digit itself or follows a number group (e.g. "0130 OO")
        let numeric = only_num_like && (digits > 0 || prev_numeric);
        out.push(if numeric {
            w.chars()
                .map(|c| match c {
                    'O' | 'o' => '0',
                    'I' | 'l' | '|' => '1',
                    _ => c,
                })
                .collect()
        } else {
            w.to_owned()
        });
        prev_numeric = numeric || (digits > 0 && digits * 2 >= w.chars().count());
    }
    out.join(" ")
}
/// Finds matches of the enabled rules (and custom regexes) in every OCR line.
pub fn find(ocr: &OcrText, rules: &[Rule], custom: &[String]) -> Vec<Finding> {
    let customs: Vec<Regex> = custom.iter().filter_map(|p| Regex::new(p).ok()).collect();
    let mut out = vec![];
    for line in &ocr.lines {
        let raw = line.text();
        let text = normalize_digits(&raw);
        // char span of every word inside `text`
        let mut spans = vec![];
        let mut pos = 0;
        for w in &line.words {
            spans.push((pos, pos + w.text.len()));
            pos += w.text.len() + 1;
        }
        // (rule, start, end, text); the most specific rule wins where matches overlap
        let mut hits: Vec<(Rule, usize, usize, String)> = vec![];
        for rule in rules.iter().copied().filter(|r| *r != Rule::Custom) {
            for m in re(rule).find_iter(&text) {
                if validate(rule, m.as_str()) {
                    hits.push((rule, m.start(), m.end(), m.as_str().to_owned()));
                }
            }
        }
        let specific = |r: Rule| {
            matches!(
                r,
                Rule::Iban | Rule::CardNumber | Rule::Email | Rule::IpAddress | Rule::Url
            )
        };
        let strong: Vec<(usize, usize)> = hits
            .iter()
            .filter(|h| specific(h.0))
            .map(|h| (h.1, h.2))
            .collect();
        hits.retain(|h| specific(h.0) || !strong.iter().any(|(a, b)| *a < h.2 && *b > h.1));
        for r in &customs {
            for m in r.find_iter(&raw) {
                if !m.as_str().is_empty() {
                    hits.push((Rule::Custom, m.start(), m.end(), m.as_str().to_owned()));
                }
            }
        }
        for (rule, start, end, s) in hits {
            let boxes: Vec<BBox> = line
                .words
                .iter()
                .zip(&spans)
                .filter(|(_, (a, b))| *a < end && *b > start)
                .map(|(w, _)| w.bbox)
                .collect();
            if let Some(bbox) = boxes.into_iter().reduce(BBox::union) {
                out.push(Finding {
                    rule,
                    text: s,
                    bbox,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, Word};

    fn line(words: &[&str], y: f32) -> Line {
        let mut x = 0.0;
        Line {
            words: words
                .iter()
                .map(|w| {
                    let b = BBox {
                        x,
                        y,
                        w: w.len() as f32 * 8.0,
                        h: 14.0,
                    };
                    x += b.w + 8.0;
                    Word {
                        text: (*w).to_owned(),
                        bbox: b,
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn finds_and_validates_personal_data() {
        let ocr = OcrText {
            lines: vec![
                line(
                    &[
                        "Kapcsolat:",
                        "kiss.anna@pelda.hu",
                        "tel.",
                        "+36",
                        "30",
                        "123",
                        "4567",
                    ],
                    0.0,
                ),
                line(
                    &["IBAN:", "DE89", "3704", "0044", "0532", "0130", "OO"],
                    20.0,
                ),
                line(
                    &[
                        "Kártya", "4111", "1111", "1111", "1111", "és", "hibás", "4111", "1111",
                        "1111", "1112",
                    ],
                    40.0,
                ),
                line(
                    &["szerver", "192.168.1.20", "https://belso.pelda.hu/x"],
                    60.0,
                ),
            ],
            language: "hu".into(),
        };
        let f = find(&ocr, &Rule::BUILTIN, &["Kapcsolat".into()]);
        let has = |r: Rule, t: &str| f.iter().any(|x| x.rule == r && x.text.contains(t));
        assert!(has(Rule::Email, "kiss.anna@pelda.hu"));
        assert!(has(Rule::Phone, "+36 30 123 4567"));
        assert!(has(Rule::Iban, "DE89"), "IBAN found even with OCR O-for-0");
        assert!(
            !f.iter()
                .any(|x| x.rule == Rule::Phone && x.text.contains("0044")),
            "no phone false positive inside the IBAN"
        );
        assert!(has(Rule::CardNumber, "4111 1111 1111 1111"));
        assert_eq!(
            f.iter().filter(|x| x.rule == Rule::CardNumber).count(),
            1,
            "Luhn rejects the wrong number"
        );
        assert!(has(Rule::IpAddress, "192.168.1.20"));
        assert!(has(Rule::Url, "https://belso"));
        assert!(has(Rule::Custom, "Kapcsolat"));
        // the box covers exactly the matched words
        let email = f.iter().find(|x| x.rule == Rule::Email).unwrap();
        assert_eq!(email.bbox, ocr.lines[0].words[1].bbox);
    }

    #[test]
    fn checksums() {
        assert!(luhn("4111111111111111"));
        assert!(!luhn("4111111111111112"));
        assert!(iban_valid("HU42 1177 3016 1111 1018 0000 0000"));
        assert!(!iban_valid("HU42 1177 3016 1111 1018 0000 0001"));
    }

    #[test]
    fn payment_data_in_typed_text_is_hidden() {
        let (t, h) = mask_payment_data("Karte 4111 1111 1111 1111 bitte");
        assert!(h);
        assert_eq!(t, format!("Karte {} bitte", "•".repeat(19)));
        let (t, h) = mask_payment_data("IBAN DE89 3704 0044 0532 0130 00.");
        assert!(h && !t.contains("3704"), "{t}");
        let (t, h) = mask_payment_data("Rechnung 2026-114, Tel 1234");
        assert!(!h);
        assert_eq!(t, "Rechnung 2026-114, Tel 1234");
    }
}
