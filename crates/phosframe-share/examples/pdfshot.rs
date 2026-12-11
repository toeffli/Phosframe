//! Renders the pages of a PDF to PNG files (developer check): `pdfshot in.pdf out_prefix [width]`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let w = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(700);
    let pages =
        phosframe_share::pdf::render_pages(std::path::Path::new(&a[1]), w, 20).expect("render");
    for (i, p) in pages.iter().enumerate() {
        p.save(format!("{}{:02}.png", a[2], i + 1)).expect("save");
    }
    println!("{} pages", pages.len());
}
