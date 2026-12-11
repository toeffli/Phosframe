//! Crash-safe recording support. In crash-safe mode a recording is written as a series of short
//! MP4 parts (`name.part001.mp4`, `name.part002.mp4` …); every finished part stays playable after a
//! crash or power loss, so at most the part being written is lost. When the recording stops the
//! parts are joined by stream copy (Media Foundation, no re-encoding, no quality loss); if that is
//! not possible they are re-encoded.

use std::path::{Path, PathBuf};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

fn e(x: windows::core::Error) -> String {
    x.to_string()
}

/// Path of part `n` (1-based) of the recording `mp4`.
pub fn segment_path(mp4: &Path, n: usize) -> PathBuf {
    mp4.with_extension(format!("part{n:03}.mp4"))
}

/// Unfinished recordings in `dir` left by a crash: (final MP4 path, its parts in order).
pub fn leftovers(dir: &Path) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut groups: std::collections::BTreeMap<PathBuf, Vec<(u64, PathBuf)>> = Default::default();
    for p in rd.flatten().map(|e| e.path()) {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // name.partNNN.mp4 (at least three digits: part 1000 comes after a recording of 8 h)
        if let Some(stem) = name.strip_suffix(".mp4")
            && let Some((base, part)) = stem.rsplit_once(".part")
            && part.len() >= 3
            && part.chars().all(|c| c.is_ascii_digit())
            && let Ok(n) = part.parse::<u64>()
        {
            groups
                .entry(p.with_file_name(format!("{base}.mp4")))
                .or_default()
                .push((n, p));
        }
    }
    groups
        .into_iter()
        .map(|(k, mut v)| {
            v.sort();
            (k, v.into_iter().map(|(_, p)| p).collect())
        })
        .collect()
}

/// Stream copy of several MP4 files (same format) into one, one after the other. Returns the
/// inputs that could not be copied completely (unreadable, or a read error before their end).
pub fn concat(inputs: &[PathBuf], output: &Path) -> Result<Vec<PathBuf>, String> {
    let first_in = inputs.first().ok_or("no input")?;
    // SAFETY: Media Foundation objects are reference counted; samples are passed through unchanged.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e)?;
        let _ = std::fs::remove_file(output);
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e)?;
        let attrs = attrs.ok_or("attributes")?;
        attrs
            .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)
            .map_err(e)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(output.as_os_str()), None, &attrs)
            .map_err(e)?;
        // writer streams from the first part: one video, optionally one audio
        let mut out_video = None;
        let mut out_audio = None;
        {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(first_in.as_os_str()), None)
                .map_err(e)?;
            let mut i = 0u32;
            while let Ok(t) = r.GetNativeMediaType(i, 0) {
                let major = t.GetGUID(&MF_MT_MAJOR_TYPE).map_err(e)?;
                if major == MFMediaType_Video && out_video.is_none() {
                    let w = writer.AddStream(&t).map_err(|x| format!("video: {x}"))?;
                    writer
                        .SetInputMediaType(w, &t, None)
                        .map_err(|x| format!("video input: {x}"))?;
                    out_video = Some(w);
                } else if major == MFMediaType_Audio && out_audio.is_none() {
                    let w = writer.AddStream(&t).map_err(|x| format!("audio: {x}"))?;
                    writer
                        .SetInputMediaType(w, &t, None)
                        .map_err(|x| format!("audio input: {x}"))?;
                    out_audio = Some(w);
                }
                i += 1;
            }
        }
        writer.BeginWriting().map_err(e)?;
        let mut offset = 0i64;
        let mut samples = 0u64;
        let mut incomplete = vec![];
        for input in inputs {
            let reader = match MFCreateSourceReaderFromURL(&HSTRING::from(input.as_os_str()), None)
            {
                Ok(r) => r,
                Err(err) => {
                    // an unfinished last part (crash) cannot be read: keep what we have
                    tracing::warn!("skipping {}: {err}", input.display());
                    incomplete.push(input.clone());
                    continue;
                }
            };
            let mut map: Vec<(u32, u32)> = vec![];
            // picture and sound streams of this part: each must go into the output completely
            let mut media = 0usize;
            let mut i = 0u32;
            while let Ok(t) = reader.GetNativeMediaType(i, 0) {
                let major = t.GetGUID(&MF_MT_MAJOR_TYPE).map_err(e)?;
                if major == MFMediaType_Video || major == MFMediaType_Audio {
                    media += 1;
                }
                let target = if major == MFMediaType_Video {
                    out_video
                } else if major == MFMediaType_Audio {
                    out_audio
                } else {
                    None
                };
                match target {
                    Some(w) if !map.iter().any(|(_, x)| *x == w) => {
                        reader.SetStreamSelection(i, true).map_err(e)?;
                        map.push((i, w));
                    }
                    _ => reader.SetStreamSelection(i, false).map_err(e)?,
                }
                i += 1;
            }
            let mut done = vec![false; map.len()];
            let mut end = 0i64;
            while done.iter().any(|d| !d) {
                let mut idx = 0u32;
                let mut flags = 0u32;
                let mut ts = 0i64;
                let mut sample = None;
                if reader
                    .ReadSample(
                        MF_SOURCE_READER_ANY_STREAM.0 as u32,
                        0,
                        Some(&mut idx),
                        Some(&mut flags),
                        Some(&mut ts),
                        Some(&mut sample),
                    )
                    .is_err()
                {
                    tracing::warn!("read error in {}", input.display());
                    break;
                }
                let Some(k) = map.iter().position(|(r, _)| *r == idx) else {
                    break;
                };
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    done[k] = true;
                    continue;
                }
                let Some(s) = sample else { continue };
                let dur = s.GetSampleDuration().unwrap_or(0);
                end = end.max(ts + dur);
                s.SetSampleTime(offset + ts).map_err(e)?;
                writer
                    .WriteSample(map[k].1, &s)
                    .map_err(|x| format!("write: {x}"))?;
                samples += 1;
            }
            // a stream the output has no place for (sound in a part after a silent first part),
            // nothing selected, or stopped before the end: the original part stays
            let complete = !map.is_empty() && map.len() == media && done.iter().all(|d| *d);
            if !complete && !incomplete.contains(input) {
                incomplete.push(input.clone());
            }
            offset += end;
        }
        writer.Finalize().map_err(e)?;
        if samples == 0 {
            return Err("no samples".into());
        }
        Ok(incomplete)
    }
}

/// Where a part that could not be joined completely is kept (`name.part003.kept.mp4`): the
/// original stays for the user, and is no longer offered for recovery.
pub fn kept_path(part: &Path) -> PathBuf {
    part.with_extension("kept.mp4")
}

/// What [`finish_parts`] made.
#[derive(Debug)]
pub struct Finished {
    /// The recording: `mp4`, or a new name next to it when `mp4` already exists (a recovery run
    /// again after an earlier one never replaces the earlier result).
    pub path: PathBuf,
    /// Parts that did not go into it completely, kept (see [`kept_path`]).
    pub kept: Vec<PathBuf>,
}

/// `mp4` if there is no file of that name, otherwise `name (2).mp4`, `name (3).mp4` …
fn free_name(mp4: &Path) -> PathBuf {
    if std::fs::symlink_metadata(mp4).is_err() {
        return mp4.to_path_buf();
    }
    let stem = mp4
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (2u32..)
        .map(|n| mp4.with_file_name(format!("{stem} ({n}).mp4")))
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .unwrap_or_else(|| mp4.to_path_buf())
}

/// Joins the parts of a crash-safe recording (stream copy; re-encoding as a fallback) into a new
/// file: `mp4`, or a free name next to it. One part is simply renamed. The result appears only
/// when it is complete. Parts that went into it completely are deleted; the others are kept (see
/// [`kept_path`]), so nothing recorded is lost by a partial join.
pub fn finish_parts(
    parts: &[PathBuf],
    mp4: &Path,
    fps: u32,
    bitrate: u32,
) -> Result<Finished, String> {
    let parts: Vec<PathBuf> = parts.iter().filter(|p| p.exists()).cloned().collect();
    let target = free_name(mp4);
    match parts.len() {
        0 => return Err("no recorded part".into()),
        1 => {
            std::fs::rename(&parts[0], &target).map_err(|e| e.to_string())?;
            return Ok(Finished {
                path: target,
                kept: vec![],
            });
        }
        _ => {}
    }
    // written under a temporary name, moved to `target` once finalised
    let tmp = target.with_extension(format!("joining-{}.mp4", std::process::id()));
    let incomplete = match concat(&parts, &tmp).and_then(|v| {
        std::fs::rename(&tmp, &target)
            .map(|_| v)
            .map_err(|e| e.to_string())
    }) {
        Ok(v) => v,
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            tracing::warn!("joining parts by stream copy failed ({err}); re-encoding");
            reencode(&parts, &target, fps, bitrate)?
        }
    };
    let mut kept = vec![];
    for p in &parts {
        if incomplete.contains(p) {
            let k = kept_path(p);
            if std::fs::rename(p, &k).is_ok() {
                tracing::warn!("part not joined completely, kept as {}", k.display());
                kept.push(k);
            } else {
                kept.push(p.clone());
            }
        } else if let Err(e) = std::fs::remove_file(p) {
            tracing::warn!("joined part not removed: {}: {e}", p.display());
        }
    }
    Ok(Finished { path: target, kept })
}

/// Fallback of [`finish_parts`]: re-encodes the readable parts; returns the parts left out.
fn reencode(parts: &[PathBuf], mp4: &Path, fps: u32, bitrate: u32) -> Result<Vec<PathBuf>, String> {
    let mut left_out = vec![];
    let clips = parts
        .iter()
        .filter_map(|p| {
            let d = crate::decode::Decoder::open(p)
                .ok()
                .map(|d| d.duration)
                .filter(|d| *d > 0.0);
            if d.is_none() {
                left_out.push(p.clone());
            }
            Some(crate::edit::Clip {
                path: p.clone(),
                start: 0.0,
                end: d?,
            })
        })
        .collect();
    let p = crate::edit::EditProject {
        clips,
        zooms: vec![],
        captions: vec![],
        burn_captions: false,
        denoise: 0.0,
        fps,
        bitrate,
    };
    crate::edit::export(&p, mp4, &|_| {})?;
    Ok(left_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftover_parts_are_grouped() {
        let d = std::env::temp_dir().join(format!("sl-parts-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in [
            "rec.part002.mp4",
            "rec.part001.mp4",
            "other.mp4",
            "x.partAB1.mp4",
        ] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let l = leftovers(&d);
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].0, d.join("rec.mp4"));
        assert_eq!(
            l[0].1,
            vec![d.join("rec.part001.mp4"), d.join("rec.part002.mp4")]
        );
        assert_eq!(
            segment_path(Path::new("a/b.mp4"), 3),
            Path::new("a/b.part003.mp4")
        );
    }

    #[test]
    fn parts_after_999_are_found_in_order() {
        let d = std::env::temp_dir().join(format!("sl-parts1000-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mp4 = d.join("long.mp4");
        for n in [1001, 999, 1000, 998] {
            std::fs::write(segment_path(&mp4, n), b"x").unwrap();
        }
        // a part kept after a partial join is not offered again
        std::fs::write(kept_path(&segment_path(&mp4, 5)), b"x").unwrap();
        let l = leftovers(&d);
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(l.len(), 1);
        assert_eq!(
            l[0].1,
            [998, 999, 1000, 1001]
                .map(|n| segment_path(&mp4, n))
                .to_vec()
        );
    }

    /// Two good parts and a damaged one: the recording is joined from the good ones, the damaged
    /// original is kept (renamed) instead of being deleted.
    #[test]
    fn partial_join_keeps_the_part_it_could_not_read() {
        let d = std::env::temp_dir().join(format!("sl-partial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mp4 = d.join("rec.mp4");
        let parts: Vec<PathBuf> = (1..=3).map(|n| segment_path(&mp4, n)).collect();
        for p in &parts[..2] {
            let mut w = crate::encode::Mp4Writer::create(p, 64, 48, 10, 500_000, false).unwrap();
            for _ in 0..10 {
                w.frame(&vec![128u8; 64 * 48 * 4]).unwrap();
            }
            w.finish().unwrap();
        }
        // the part being written when the power went off: a header and nothing playable
        std::fs::write(&parts[2], b"\0\0\0\x18ftypisom\0\0\0\0isommp42 broken").unwrap();
        let f = finish_parts(&parts, &mp4, 10, 500_000).unwrap();
        let info = crate::mp4::inspect(&std::fs::read(&mp4).unwrap()).unwrap();
        let left: Vec<bool> = parts.iter().map(|p| p.exists()).collect();
        let kept_ok = f.kept == vec![kept_path(&parts[2])] && f.kept[0].exists();
        // a part left over (its deletion failed) and recovered again: the earlier, complete
        // result stays, the new one gets a free name
        let first = std::fs::read(&mp4).unwrap();
        std::fs::copy(&f.kept[0], &parts[0]).unwrap();
        let again = finish_parts(&parts[..1], &mp4, 10, 500_000);
        let first_kept = std::fs::read(&mp4).unwrap() == first;
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(f.path, mp4);
        assert!((info.duration_s - 2.0).abs() < 0.3, "{}", info.duration_s);
        assert_eq!(left, [false, false, false]);
        assert!(kept_ok, "{:?}", f.kept);
        assert_eq!(again.unwrap().path, d.join("rec (2).mp4"));
        assert!(first_kept);
    }

    fn part(path: &Path, audio: bool) {
        let mut w = crate::encode::Mp4Writer::create(path, 64, 48, 10, 500_000, audio).unwrap();
        for _ in 0..10 {
            w.frame(&vec![90u8; 64 * 48 * 4]).unwrap();
        }
        if audio {
            w.audio(&vec![1000i16; 48_000 * 2]).unwrap();
        }
        w.finish().unwrap();
    }

    /// The output gets its streams from the first part: a later part with sound the output has
    /// no track for is kept, not deleted after its picture was copied.
    #[test]
    fn part_with_a_stream_the_output_lacks_is_kept() {
        let d = std::env::temp_dir().join(format!("sl-streams-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mp4 = d.join("rec.mp4");
        let parts: Vec<PathBuf> = (1..=2).map(|n| segment_path(&mp4, n)).collect();
        part(&parts[0], false);
        part(&parts[1], true);
        let f = finish_parts(&parts, &mp4, 10, 500_000).unwrap();
        let kept = f.kept.iter().all(|k| k.exists());
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(f.kept, vec![kept_path(&parts[1])]);
        assert!(kept);
    }
}
