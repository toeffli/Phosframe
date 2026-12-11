//! Self-contained HTML share page: the picture (or several), a title and notes in one file that can
//! be put on a shared drive, mailed or opened anywhere – the offline alternative of a share link.

use base64::Engine as _;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `images`: PNG bytes. `notes`: free text (paragraphs separated by blank lines). `footer`: e.g. capture info.
pub fn share_page(title: &str, images: &[Vec<u8>], notes: &str, footer: &str) -> String {
    let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
    let mut s = format!(
        r#"<!DOCTYPE html>
<html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{t}</title>
<style>
body{{margin:0;background:#f3f5f4;color:#1b1f1c;font-family:"Segoe UI",system-ui,sans-serif;line-height:1.5}}
main{{max-width:1200px;margin:0 auto;padding:28px 20px}}
h1{{font-size:1.6em;margin:0 0 12px}}
figure{{margin:18px 0;background:#fff;border:1px solid #d5dbd6;border-radius:6px;padding:10px}}
figure img{{display:block;max-width:100%;height:auto;margin:0 auto;cursor:zoom-in}}
figure img.full{{max-width:none;cursor:zoom-out}}
.notes{{white-space:normal}} footer{{font-size:.8em;color:#6b756d;margin-top:28px}}
</style></head><body><main>
<h1>{t}</h1>
"#,
        t = esc(title)
    );
    for para in notes.split("\n\n").filter(|p| !p.trim().is_empty()) {
        s.push_str(&format!(
            "<p class=\"notes\">{}</p>\n",
            esc(para.trim()).replace('\n', "<br>")
        ));
    }
    for (i, img) in images.iter().enumerate() {
        // click toggles 100 % size (inline handler only, no scripts loaded from anywhere)
        s.push_str(&format!(
            "<figure><img alt=\"{} {}\" src=\"data:image/png;base64,{}\" onclick=\"this.classList.toggle('full')\"></figure>\n",
            esc(title),
            i + 1,
            b64(img)
        ));
    }
    s.push_str(&format!(
        "<footer>{}</footer>\n</main></body></html>\n",
        esc(footer)
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_is_self_contained() {
        let h = share_page(
            "Hiba <jelentés>",
            &[vec![1, 2, 3], vec![4]],
            "Első bekezdés\n\nMásodik",
            "Phosframe",
        );
        assert!(h.contains("Hiba &lt;jelentés&gt;"));
        assert_eq!(h.matches("data:image/png;base64,").count(), 2);
        assert_eq!(h.matches("<p class").count(), 2);
        assert!(!h.contains("http://") && !h.contains("https://") && !h.contains("<script"));
    }
}
