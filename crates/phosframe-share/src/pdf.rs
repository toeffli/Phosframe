//! PDF pages to pictures with Windows.Data.Pdf (part of Windows) – used by printer capture: the
//! "Phosframe Printer" prints to a PDF in the inbox folder, each page becomes a capture.

use image::RgbaImage;
use std::path::{Path, PathBuf};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::core::HSTRING;

/// Renders up to `max_pages` pages, each `width` pixels wide.
pub fn render_pages(path: &Path, width: u32, max_pages: u32) -> Result<Vec<RgbaImage>, String> {
    let mut out = vec![];
    render_each(path, width, max_pages, &mut |_, img| {
        out.push(img);
        Ok(())
    })?;
    Ok(out)
}

/// Renders up to `max_pages` pages one at a time and hands each to `each` (page index, picture),
/// so only one page is in memory. Returns how many pages the document has.
pub fn render_each(
    path: &Path,
    width: u32,
    max_pages: u32,
    each: &mut dyn FnMut(u32, RgbaImage) -> Result<(), String>,
) -> Result<u32, String> {
    let e = |e: windows::core::Error| e.to_string();
    let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(abs.as_os_str()))
        .map_err(e)?
        .join()
        .map_err(e)?;
    let doc = PdfDocument::LoadFromFileAsync(&file)
        .map_err(e)?
        .join()
        .map_err(e)?;
    let total = doc.PageCount().map_err(e)?;
    for i in 0..total.min(max_pages) {
        let page = doc.GetPage(i).map_err(e)?;
        let opts = PdfPageRenderOptions::new().map_err(e)?;
        opts.SetDestinationWidth(width).map_err(e)?;
        let stream = InMemoryRandomAccessStream::new().map_err(e)?;
        page.RenderWithOptionsToStreamAsync(&stream, &opts)
            .map_err(e)?
            .join()
            .map_err(e)?;
        let size = stream.Size().map_err(e)? as u32;
        stream.Seek(0).map_err(e)?;
        let reader =
            DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(e)?).map_err(e)?;
        reader.LoadAsync(size).map_err(e)?.join().map_err(e)?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).map_err(e)?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        // the renderer leaves the page transparent where nothing is printed: paper is white
        let mut white =
            RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255, 255, 255, 255]));
        image::imageops::overlay(&mut white, &img, 0, 0);
        each(i, white)?;
    }
    Ok(total)
}

/// Folder the virtual printer writes into (`<data>\PrintInbox`).
pub fn inbox(data_dir: &Path) -> PathBuf {
    data_dir.join("PrintInbox")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page PDF with a filled red square (hand-written, no external tools).
    fn sample_pdf(path: &Path) {
        let content = b"1 0 0 rg 100 500 200 200 re f";
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string(),
            format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                content.len(),
                String::from_utf8_lossy(content)
            ),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offs = vec![];
        for (i, o) in objs.iter().enumerate() {
            offs.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offs {
            pdf.extend(format!("{o:010} 00000 n \n").as_bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        std::fs::write(path, pdf).unwrap();
    }

    #[test]
    fn renders_a_page() {
        let p = std::env::temp_dir().join(format!("sl-pdf-{}.pdf", std::process::id()));
        sample_pdf(&p);
        let pages = render_pages(&p, 595, 10).unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(pages.len(), 1);
        let img = &pages[0];
        assert_eq!(img.width(), 595);
        // red square: PDF y=500..700 from the bottom → image y≈142..342, x 100..300
        assert_eq!(img.get_pixel(200, 240).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(20, 20).0, [255, 255, 255, 255]);
    }
}
