//! Application icon: the pixel lens with a `>_` prompt in capture brackets (Andor's design),
//! pre-scaled to every icon size (`assets/phosframe-icon.rgba`, made from
//! `assets/phosframe-icon-1024.png`), so no image decoder is needed at run time.

/// Sizes stored in `phosframe-icon.rgba`, in order.
pub const SIZES: [usize; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
const DATA: &[u8] = include_bytes!("../../../assets/phosframe-icon.rgba");

/// RGBA pixels of an `n`×`n` icon (n ≥ 1). Stored sizes are returned as they are; any other size
/// is box-filtered down from the next larger stored size (or the largest one).
pub fn rgba(n: usize) -> Vec<u8> {
    let mut offset = 0;
    let mut src = None;
    for s in SIZES {
        if s >= n && src.is_none() {
            src = Some((s, offset));
        }
        offset += s * s * 4;
    }
    let last = SIZES[SIZES.len() - 1];
    let (s, off) = src.unwrap_or((last, offset - last * last * 4));
    let px = &DATA[off..off + s * s * 4];
    if s == n {
        return px.to_vec();
    }
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (x0, x1) = (x * s / n, ((x + 1) * s / n).max(x * s / n + 1));
            let (y0, y1) = (y * s / n, ((y + 1) * s / n).max(y * s / n + 1));
            let mut acc = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = (sy * s + sx) * 4;
                    for c in 0..4 {
                        acc[c] += px[i + c] as u32;
                    }
                }
            }
            let cnt = ((x1 - x0) * (y1 - y0)) as u32;
            let o = (y * n + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / cnt) as u8;
            }
        }
    }
    out
}

/// Windows .ico file (32-bit BMP entries with alpha) with the given sizes, largest last.
pub fn ico(sizes: &[usize]) -> Vec<u8> {
    let mut entries: Vec<Vec<u8>> = vec![];
    for &n in sizes {
        let px = rgba(n);
        let mask_row = n.div_ceil(32) * 4;
        let mut d = vec![];
        let le32 = |v: u32| v.to_le_bytes();
        d.extend(le32(40));
        d.extend(le32(n as u32));
        d.extend(le32(2 * n as u32)); // colour + mask
        d.extend(1u16.to_le_bytes());
        d.extend(32u16.to_le_bytes());
        d.extend(le32(0));
        d.extend(le32((n * n * 4 + mask_row * n) as u32));
        d.extend([0u8; 16]);
        for y in (0..n).rev() {
            for x in 0..n {
                let i = (y * n + x) * 4;
                d.extend([px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        d.extend(vec![0u8; mask_row * n]);
        entries.push(d);
    }
    let mut out = vec![0, 0, 1, 0];
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (n, e) in sizes.iter().zip(&entries) {
        let b = if *n >= 256 { 0 } else { *n as u8 };
        out.extend([b, b, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((e.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += e.len();
    }
    for e in entries {
        out.extend(e);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_header_and_directory() {
        let b = ico(&[16, 32, 256]);
        assert_eq!(&b[..6], &[0, 0, 1, 0, 3, 0]);
        assert_eq!(b[6], 16);
        assert_eq!(b[6 + 32], 0, "256 is stored as 0");
        let off = u32::from_le_bytes(b[18..22].try_into().unwrap()) as usize;
        assert_eq!(off, 6 + 48);
        assert_eq!(u32::from_le_bytes(b[off..off + 4].try_into().unwrap()), 40);
    }

    #[test]
    fn embedded_icon_has_every_size_and_scales() {
        let total: usize = SIZES.iter().map(|s| s * s * 4).sum();
        assert_eq!(DATA.len(), total);
        for n in [16, 32, 64, 256, 30, 300] {
            let px = rgba(n);
            assert_eq!(px.len(), n * n * 4);
            // rounded corners are transparent, the centre is opaque
            assert!(px[3] < 32, "corner alpha at {n}");
            assert_eq!(
                px[((n / 2) * n + n / 2) * 4 + 3],
                255,
                "centre alpha at {n}"
            );
        }
    }

    /// Regenerates assets/phosframe.ico (run after changing the icon design).
    #[test]
    #[ignore]
    fn write_ico_asset() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/phosframe.ico");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, ico(&[16, 20, 24, 32, 40, 48, 64, 96, 128, 256])).unwrap();
    }
}
