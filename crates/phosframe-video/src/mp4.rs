//! Minimal MP4 inspection (duration, track count) for verifying recordings.

fn boxes(data: &[u8]) -> Vec<(&[u8; 4], &[u8])> {
    // sizes come from the file: every bound is checked, nothing here may panic on a damaged MP4
    let mut out = vec![];
    let mut i = 0usize;
    while let Some(head) = data.get(i..).and_then(|d| d.get(..8)) {
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind: &[u8; 4] = head[4..8].try_into().unwrap_or(&[0; 4]);
        let (hdr, size) = match size {
            1 => match data.get(i + 8..i + 16) {
                Some(b) => (16u64, u64::from_be_bytes(b.try_into().unwrap_or([0; 8]))),
                None => break,
            },
            0 => (8, (data.len() - i) as u64),
            _ => (8, size),
        };
        let Some(end) = usize::try_from(size)
            .ok()
            .filter(|s| *s as u64 >= hdr)
            .and_then(|s| i.checked_add(s))
            .filter(|e| *e <= data.len())
        else {
            break;
        };
        out.push((kind, &data[i + hdr as usize..end]));
        i = end;
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub duration_s: f64,
    pub tracks: Vec<String>,
}

/// Duration from `moov/mvhd` and handler types (`vide`, `soun`) of all tracks.
pub fn inspect(data: &[u8]) -> Option<Info> {
    inspect_moov(boxes(data).into_iter().find(|(k, _)| *k == b"moov")?.1)
}

/// Largest `moov` box [`inspect_file`] reads (its sample tables; hours of video stay far below).
const MAX_MOOV: u64 = 256 * 1024 * 1024;

/// [`inspect`] straight from a file: walks the top-level box headers and reads only `moov`,
/// never the media data.
pub fn inspect_file(path: &std::path::Path) -> Option<Info> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut at = 0u64;
    while at.checked_add(8)? <= len {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut head = [0u8; 16];
        f.read_exact(&mut head[..8]).ok()?;
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let (hdr, size) = match size {
            1 => {
                f.read_exact(&mut head[8..16]).ok()?;
                (16, u64::from_be_bytes(head[8..16].try_into().ok()?))
            }
            0 => (8, len - at),
            _ => (8, size),
        };
        if size < hdr || at.checked_add(size)? > len {
            return None;
        }
        if &head[4..8] == b"moov" {
            let body = size - hdr;
            if body > MAX_MOOV {
                return None;
            }
            let mut moov = Vec::with_capacity(body as usize);
            f.take(body).read_to_end(&mut moov).ok()?;
            return inspect_moov(&moov);
        }
        at += size;
    }
    None
}

fn inspect_moov(moov: &[u8]) -> Option<Info> {
    let inner = boxes(moov);
    let mvhd = inner.iter().find(|(k, _)| *k == b"mvhd")?.1;
    let be32 = |at: usize| -> Option<u32> {
        Some(u32::from_be_bytes(mvhd.get(at..at + 4)?.try_into().ok()?))
    };
    let (ts, d) = if mvhd.first() == Some(&1) {
        (
            be32(20)?,
            u64::from_be_bytes(mvhd.get(24..32)?.try_into().ok()?),
        )
    } else {
        (be32(12)?, be32(16)? as u64)
    };
    if ts == 0 {
        return None;
    }
    let duration_s = d as f64 / ts as f64;
    let mut tracks = vec![];
    for (k, trak) in &inner {
        if *k != b"trak" {
            continue;
        }
        if let Some((_, mdia)) = boxes(trak).into_iter().find(|(k, _)| *k == b"mdia")
            && let Some((_, hdlr)) = boxes(mdia).into_iter().find(|(k, _)| *k == b"hdlr")
            && hdlr.len() >= 12
        {
            tracks.push(String::from_utf8_lossy(&hdlr[8..12]).into_owned());
        }
    }
    Some(Info { duration_s, tracks })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    /// The file reader gives what the in-memory one gives, also with `moov` after the media
    /// data and with a 64-bit box size, and reads nothing from a damaged file.
    #[test]
    fn file_inspection_matches_memory() {
        let mut body = vec![0u8; 20];
        body[12..16].copy_from_slice(&1000u32.to_be_bytes());
        body[16..20].copy_from_slice(&2500u32.to_be_bytes());
        let mut data = bx(b"ftyp", b"isom");
        let mut mdat = 1u32.to_be_bytes().to_vec();
        mdat.extend_from_slice(b"mdat");
        mdat.extend_from_slice(&(16u64 + 1000).to_be_bytes());
        mdat.extend_from_slice(&[7; 1000]);
        data.extend_from_slice(&mdat);
        data.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &body)));
        let path = std::env::temp_dir().join(format!("sl-mp4-{}.mp4", std::process::id()));
        std::fs::write(&path, &data).unwrap();
        let from_file = inspect_file(&path);
        std::fs::write(&path, &data[..data.len() - 3]).unwrap();
        let cut = inspect_file(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(from_file, inspect(&data));
        assert_eq!(from_file.map(|i| i.duration_s), Some(2.5));
        assert_eq!(cut, None);
    }

    #[test]
    fn damaged_headers_do_not_panic() {
        // version 0 mvhd: timescale 1000, duration 2500 -> 2.5 s
        let mut body = vec![0u8; 20];
        body[12..16].copy_from_slice(&1000u32.to_be_bytes());
        body[16..20].copy_from_slice(&2500u32.to_be_bytes());
        let good = bx(b"moov", &bx(b"mvhd", &body));
        assert_eq!(inspect(&good).map(|i| i.duration_s), Some(2.5));
        // every truncation of a valid file, and a v1 header that is too short
        for n in 0..good.len() {
            let _ = inspect(&good[..n]);
        }
        let mut short_v1 = vec![0u8; 12];
        short_v1[0] = 1;
        assert_eq!(inspect(&bx(b"moov", &bx(b"mvhd", &short_v1))), None);
        // zero timescale: no duration instead of infinity
        let mut zero = body.clone();
        zero[12..16].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(inspect(&bx(b"moov", &bx(b"mvhd", &zero))), None);
        // 64-bit box size near usize::MAX: no overflow
        let mut huge = 1u32.to_be_bytes().to_vec();
        huge.extend_from_slice(b"moov");
        huge.extend_from_slice(&u64::MAX.to_be_bytes());
        huge.extend_from_slice(&[0; 16]);
        assert_eq!(inspect(&huge), None);
        // ... and after another box, where the old end position wrapped around to 0
        let mut big = bx(b"free", &[]);
        big.extend_from_slice(&1u32.to_be_bytes());
        big.extend_from_slice(b"moov");
        big.extend_from_slice(&(u64::MAX - 7).to_be_bytes());
        big.extend_from_slice(&[0; 16]);
        assert_eq!(inspect(&big), None);
    }
}
