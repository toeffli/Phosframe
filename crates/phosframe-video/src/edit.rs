//! Video editing: trim, join clips, zoom-and-pan keys, captions (burned in + .srt), noise reduction,
//! frame export, GIF export and "video from images".

use crate::decode::Decoder;
use crate::encode::Mp4Writer;
use image::RgbaImage;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub path: PathBuf,
    pub start: f64,
    pub end: f64,
}

/// Zoom to a normalised rectangle (x, y, w, h in 0..1) from `at` for `dur` seconds, with 0.4 s ease in/out.
#[derive(Clone, Debug, PartialEq)]
pub struct Zoom {
    pub at: f64,
    pub dur: f64,
    pub rect: (f32, f32, f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct EditProject {
    pub clips: Vec<Clip>,
    pub zooms: Vec<Zoom>,
    pub captions: Vec<Caption>,
    pub burn_captions: bool,
    /// 0 = off, otherwise strength 0..1.
    pub denoise: f32,
    pub fps: u32,
    pub bitrate: u32,
}

impl EditProject {
    pub fn duration(&self) -> f64 {
        self.clips.iter().map(|c| (c.end - c.start).max(0.0)).sum()
    }
}

const EASE: f64 = 0.4;

/// Visible normalised rectangle at output time `t`.
pub fn zoom_rect(zooms: &[Zoom], t: f64) -> (f32, f32, f32, f32) {
    for z in zooms {
        let (a, b) = (z.at, z.at + z.dur);
        if t < a - EASE || t > b + EASE {
            continue;
        }
        let k = if t < a {
            1.0 - (a - t) / EASE
        } else if t > b {
            1.0 - (t - b) / EASE
        } else {
            1.0
        };
        let k = (k * k * (3.0 - 2.0 * k)) as f32; // smoothstep
        let lerp = |full: f32, zoomed: f32| full + (zoomed - full) * k;
        return (
            lerp(0.0, z.rect.0),
            lerp(0.0, z.rect.1),
            lerp(1.0, z.rect.2),
            lerp(1.0, z.rect.3),
        );
    }
    (0.0, 0.0, 1.0, 1.0)
}

/// Automatic zoom from a click log: 2x zoom centred on each click (clicks closer than 1.5 s are merged).
pub fn zooms_from_clicks(clicks: &[(f64, f32, f32)], factor: f32) -> Vec<Zoom> {
    let mut out: Vec<Zoom> = vec![];
    let s = 1.0 / factor.max(1.0);
    for &(t, x, y) in clicks {
        let rect = (
            (x - s / 2.0).clamp(0.0, 1.0 - s),
            (y - s / 2.0).clamp(0.0, 1.0 - s),
            s,
            s,
        );
        if let Some(last) = out.last_mut()
            && t - (last.at + last.dur) < 1.5
        {
            last.dur = (t + 1.2 - last.at).max(last.dur);
            last.rect = rect;
            continue;
        }
        out.push(Zoom {
            at: (t - 0.2).max(0.0),
            dur: 1.4,
            rect,
        });
    }
    out
}

/// Bilinear crop+scale of a BGRA frame to `(ow, oh)`.
pub fn crop_scale(
    src: &[u8],
    sw: u32,
    sh: u32,
    rect: (f32, f32, f32, f32),
    ow: u32,
    oh: u32,
) -> Vec<u8> {
    let (rx, ry, rw, rh) = (
        rect.0 * sw as f32,
        rect.1 * sh as f32,
        rect.2 * sw as f32,
        rect.3 * sh as f32,
    );
    if rect == (0.0, 0.0, 1.0, 1.0) && sw == ow && sh == oh {
        return src.to_vec();
    }
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    let px = |x: u32, y: u32, k: usize| {
        src[((y.min(sh - 1) * sw + x.min(sw - 1)) * 4) as usize + k] as f32
    };
    for y in 0..oh {
        let fy = ry + (y as f32 + 0.5) * rh / oh as f32 - 0.5;
        let (y0, ty) = (fy.max(0.0).floor() as u32, fy.max(0.0).fract());
        for x in 0..ow {
            let fx = rx + (x as f32 + 0.5) * rw / ow as f32 - 0.5;
            let (x0, tx) = (fx.max(0.0).floor() as u32, fx.max(0.0).fract());
            let o = ((y * ow + x) * 4) as usize;
            for k in 0..4 {
                let a = px(x0, y0, k) * (1.0 - tx) + px(x0 + 1, y0, k) * tx;
                let b = px(x0, y0 + 1, k) * (1.0 - tx) + px(x0 + 1, y0 + 1, k) * tx;
                out[o + k] = (a * (1.0 - ty) + b * ty).round() as u8;
            }
        }
    }
    out
}

fn bgra_to_rgba(mut v: Vec<u8>, w: u32, h: u32) -> RgbaImage {
    for p in v.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    RgbaImage::from_raw(w, h, v).unwrap_or_else(|| RgbaImage::new(w, h))
}

fn rgba_to_bgra(img: RgbaImage) -> Vec<u8> {
    let mut v = img.into_raw();
    for p in v.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    v
}

/// Caption burned in at the bottom centre: white text on a translucent dark bar.
/// Keystroke label at the bottom centre, drawn into a BGRA frame in place (only the label area is touched).
pub fn burn_label(bgra: &mut [u8], w: u32, h: u32, text: &str) {
    use phosframe_doc::{Kind, Obj};
    let size = (h as f32 * 0.04).clamp(14.0, 48.0);
    let f = phosframe_doc::render::fonts();
    let tw = phosframe_doc::render::text_width(&f.bold, size, text);
    let (bw, bh) = ((tw + size * 1.4).min(w as f32) as u32, (size * 1.8) as u32);
    if bw < 4 || bh < 4 || bh >= h {
        return;
    }
    let x0 = (w - bw) / 2;
    let y0 = h - bh - (h as f32 * 0.05) as u32;
    // patch → RGBA, render, back
    let mut patch = image::RgbaImage::new(bw, bh);
    for y in 0..bh {
        for x in 0..bw {
            let i = (((y0 + y) * w + x0 + x) * 4) as usize;
            patch.put_pixel(x, y, image::Rgba([bgra[i + 2], bgra[i + 1], bgra[i], 255]));
        }
    }
    let objs = [
        Obj {
            kind: Kind::Fill(emath::Rect::from_min_size(
                emath::pos2(0.0, 0.0),
                emath::vec2(bw as f32, bh as f32),
            )),
            color: ecolor::Color32::from_black_alpha(180),
            width: 1.0,
            group: None,
        },
        Obj {
            kind: Kind::Label(
                emath::pos2(size * 0.7, (bh as f32 - size * 1.3) / 2.0),
                text.to_owned(),
                size,
            ),
            color: ecolor::Color32::WHITE,
            width: 1.0,
            group: None,
        },
    ];
    let out = phosframe_doc::render::render(&patch, &objs);
    for y in 0..bh {
        for x in 0..bw {
            let p = out.get_pixel(x, y);
            let i = (((y0 + y) * w + x0 + x) * 4) as usize;
            bgra[i] = p[2];
            bgra[i + 1] = p[1];
            bgra[i + 2] = p[0];
        }
    }
}

fn burn_caption(bgra: Vec<u8>, w: u32, h: u32, text: &str) -> Vec<u8> {
    use phosframe_doc::{Kind, Obj};
    let img = bgra_to_rgba(bgra, w, h);
    let size = (h as f32 * 0.045).clamp(16.0, 64.0);
    let f = phosframe_doc::render::fonts();
    let lines: Vec<&str> = text.lines().collect();
    let tw = lines
        .iter()
        .map(|l| phosframe_doc::render::text_width(&f.regular, size, l))
        .fold(0.0, f32::max);
    let th = size * 1.25 * lines.len() as f32;
    let x = (w as f32 - tw) / 2.0;
    let y = h as f32 - th - h as f32 * 0.06;
    let bg = Obj {
        kind: Kind::Fill(emath::Rect::from_min_size(
            emath::pos2(x - 14.0, y - 8.0),
            emath::vec2(tw + 28.0, th + 16.0),
        )),
        color: ecolor::Color32::from_black_alpha(170),
        width: 1.0,
        group: None,
    };
    let label = Obj {
        kind: Kind::Label(emath::pos2(x, y), text.to_owned(), size),
        color: ecolor::Color32::WHITE,
        width: 1.0,
        group: None,
    };
    rgba_to_bgra(phosframe_doc::render::render(&img, &[bg, label]))
}

/// Renders the project to an MP4. `progress(0..1)`.
pub fn export(p: &EditProject, out: &Path, progress: &dyn Fn(f32)) -> Result<(), String> {
    let first = p.clips.first().ok_or("no clip")?;
    let probe = Decoder::open(&first.path)?;
    let (w, h) = (probe.width & !1, probe.height & !1);
    let with_audio = p
        .clips
        .iter()
        .any(|c| Decoder::open(&c.path).map(|d| d.has_audio).unwrap_or(false));
    drop(probe);
    let fps = p.fps.max(1);
    let mut writer = Mp4Writer::create(out, w, h, fps, p.bitrate.max(1_000_000), with_audio)?;
    let total = p.duration().max(0.001);
    let mut offset = 0.0;
    let mut audio_all: Vec<i16> = vec![];
    for clip in &p.clips {
        let mut dec = Decoder::open(&clip.path)?;
        dec.seek(clip.start)?;
        let len = (clip.end - clip.start).max(0.0);
        // constant output frame rate: hold the latest decoded frame for each output slot
        let mut cur: Option<Vec<u8>> = None;
        let mut next = dec.next_frame()?;
        let slots = (len * fps as f64).round() as u64;
        for i in 0..slots {
            let t_src = clip.start + i as f64 / fps as f64;
            while let Some((t, _)) = &next {
                if *t <= t_src + 0.5 / fps as f64 {
                    cur = next.take().map(|(_, f)| f);
                    next = dec.next_frame()?;
                } else {
                    break;
                }
            }
            let Some(frame) = cur.as_ref() else { continue };
            let t_out = offset + i as f64 / fps as f64;
            let rect = zoom_rect(&p.zooms, t_out);
            let mut f = crop_scale(frame, dec.width, dec.height, rect, w, h);
            if p.burn_captions
                && let Some(c) = p
                    .captions
                    .iter()
                    .find(|c| t_out >= c.start && t_out < c.end)
            {
                f = burn_caption(f, w, h, &c.text);
            }
            writer.frame(&f)?;
            if i % 15 == 0 {
                progress(((offset + i as f64 / fps as f64) / total) as f32);
            }
        }
        if with_audio {
            let mut ad = Decoder::open(&clip.path)?;
            let want = (len * 48_000.0) as usize * 2;
            let mut pcm: Vec<i16> = vec![];
            if ad.has_audio {
                ad.seek(clip.start)?;
                while let Some((t, chunk)) = ad.next_audio()? {
                    if t >= clip.end {
                        break;
                    }
                    // drop samples before the in-point (seek lands on a packet boundary)
                    let skip = if t < clip.start {
                        (((clip.start - t) * 48_000.0) as usize * 2).min(chunk.len())
                    } else {
                        0
                    };
                    pcm.extend_from_slice(&chunk[skip..]);
                    if pcm.len() >= want {
                        break;
                    }
                }
            }
            pcm.resize(want, 0);
            audio_all.extend(pcm);
        }
        offset += len;
    }
    if with_audio {
        if p.denoise > 0.0 {
            audio_all = crate::denoise::denoise_stereo(&audio_all, p.denoise);
        }
        for chunk in audio_all.chunks(48_000 * 2 / 10) {
            writer.audio(chunk)?;
        }
    }
    writer.finish()?;
    progress(1.0);
    Ok(())
}

/// SubRip (.srt) captions file.
pub fn write_srt(captions: &[Caption], path: &Path) -> Result<(), String> {
    let ts = |s: f64| {
        let ms = (s * 1000.0).round() as u64;
        format!(
            "{:02}:{:02}:{:02},{:03}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60,
            ms % 1000
        )
    };
    let mut out = String::new();
    for (i, c) in captions.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            ts(c.start),
            ts(c.end),
            c.text
        ));
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

/// Saves the frame at `secs` as an image (format by extension).
pub fn export_frame(video: &Path, secs: f64, out: &Path) -> Result<(), String> {
    let img = Decoder::open(video)?.frame_at(secs)?;
    phosframe_doc::export::write_replacing(out, |tmp| {
        // the format comes from the real name, not the temporary one
        let fmt = image::ImageFormat::from_path(out).map_err(|e| e.to_string())?;
        img.save_with_format(tmp, fmt).map_err(|e| e.to_string())
    })
}

/// Animated GIF of a time range, scaled to `max_width`, at `fps` (palette per frame, looping).
pub fn export_gif(
    video: &Path,
    start: f64,
    end: f64,
    fps: u32,
    max_width: u32,
    out: &Path,
    progress: &dyn Fn(f32),
) -> Result<(), String> {
    let mut dec = Decoder::open(video)?;
    let s = (max_width as f32 / dec.width as f32).min(1.0);
    let (ow, oh) = (
        ((dec.width as f32 * s) as u32).max(1),
        ((dec.height as f32 * s) as u32).max(1),
    );
    dec.seek(start)?;
    phosframe_doc::export::write_replacing(out, |tmp| {
        gif_frames(&mut dec, start, end, fps, (ow, oh), tmp, progress)
    })
}

fn gif_frames(
    dec: &mut Decoder,
    start: f64,
    end: f64,
    fps: u32,
    (ow, oh): (u32, u32),
    out: &Path,
    progress: &dyn Fn(f32),
) -> Result<(), String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use std::io::Write;
    let file = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut buf = std::io::BufWriter::new(file);
    let mut enc = GifEncoder::new_with_speed(&mut buf, 10);
    enc.set_repeat(Repeat::Infinite)
        .map_err(|e| e.to_string())?;
    let step = 1.0 / fps.max(1) as f64;
    let mut next_t = start;
    let delay = image::Delay::from_numer_denom_ms(1000, fps.max(1));
    let mut n = 0;
    while let Some((t, f)) = dec.next_frame()? {
        if t > end {
            break;
        }
        if t + 1e-6 < next_t {
            continue;
        }
        next_t += step;
        let small = crop_scale(&f, dec.width, dec.height, (0.0, 0.0, 1.0, 1.0), ow, oh);
        let img = bgra_to_rgba(small, ow, oh);
        enc.encode_frame(image::Frame::from_parts(img, 0, 0, delay))
            .map_err(|e| e.to_string())?;
        n += 1;
        progress(((t - start) / (end - start).max(0.001)) as f32);
    }
    if n == 0 {
        return Err("no frames in range".into());
    }
    // the encoder writes the GIF trailer when dropped; a write error must show here, not be lost
    drop(enc);
    buf.flush().map_err(|e| e.to_string())?;
    buf.into_inner()
        .map_err(|e| e.to_string())?
        .sync_all()
        .map_err(|e| e.to_string())
}

/// "Video from images": each picture shown for `secs`, letterboxed to the first image's size,
/// optional narration (48 kHz stereo i16) as the sound track.
pub fn images_to_video(
    images: &[RgbaImage],
    secs: f64,
    fps: u32,
    narration: Option<&[i16]>,
    out: &Path,
) -> Result<(), String> {
    let first = images.first().ok_or("no images")?;
    let (w, h) = (first.width() & !1, first.height() & !1);
    let mut writer = Mp4Writer::create(out, w, h, fps, 8_000_000, narration.is_some())?;
    for img in images {
        let s = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
        let (iw, ih) = (
            ((img.width() as f32 * s) as u32).max(1),
            ((img.height() as f32 * s) as u32).max(1),
        );
        let scaled = image::imageops::resize(img, iw, ih, image::imageops::FilterType::Triangle);
        let mut canvas = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255]));
        image::imageops::overlay(
            &mut canvas,
            &scaled,
            ((w - iw) / 2) as i64,
            ((h - ih) / 2) as i64,
        );
        let frame = rgba_to_bgra(canvas);
        for _ in 0..(secs * fps as f64).round() as u64 {
            writer.frame(&frame)?;
        }
    }
    if let Some(pcm) = narration {
        let want = (images.len() as f64 * secs * 48_000.0) as usize * 2;
        let mut v = pcm.to_vec();
        v.resize(want, 0);
        for c in v.chunks(9600) {
            writer.audio(c)?;
        }
    }
    writer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keys_ease_in_and_out() {
        let z = [Zoom {
            at: 2.0,
            dur: 1.0,
            rect: (0.5, 0.5, 0.5, 0.5),
        }];
        assert_eq!(zoom_rect(&z, 0.0), (0.0, 0.0, 1.0, 1.0));
        assert_eq!(zoom_rect(&z, 2.5), (0.5, 0.5, 0.5, 0.5));
        let mid = zoom_rect(&z, 1.8);
        assert!(mid.2 < 1.0 && mid.2 > 0.5, "easing in: {mid:?}");
        assert_eq!(zoom_rect(&z, 4.0), (0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn crop_scale_doubles_a_quadrant() {
        // 4x4: top-left 2x2 white, rest black → zoom to top-left quarter = all white
        let mut src = vec![0u8; 4 * 4 * 4];
        for y in 0..2 {
            for x in 0..2 {
                let i = (y * 4 + x) * 4;
                src[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let out = crop_scale(&src, 4, 4, (0.0, 0.0, 0.5, 0.5), 4, 4);
        // bilinear: the last column blends with the black neighbour, the rest is white
        assert!(
            out.chunks(4).take(3).all(|p| p[0] > 200),
            "{:?}",
            &out[..16]
        );
        assert!(out[(3 * 4 + 3) * 4] < 255);
    }

    #[test]
    fn click_zooms_merge_and_stay_inside() {
        let z = zooms_from_clicks(&[(1.0, 0.95, 0.5), (1.8, 0.9, 0.5), (6.0, 0.1, 0.1)], 2.0);
        assert_eq!(z.len(), 2);
        assert!(z[0].dur > 1.4, "merged");
        assert!(z[0].rect.0 + z[0].rect.2 <= 1.0 && z[1].rect.0 >= 0.0);
    }

    #[test]
    fn srt_format() {
        let path = std::env::temp_dir().join(format!("sl-{}.srt", std::process::id()));
        write_srt(
            &[Caption {
                start: 1.5,
                end: 3.25,
                text: "Helló".into(),
            }],
            &path,
        )
        .unwrap();
        let s = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(s, "1\n00:00:01,500 --> 00:00:03,250\nHelló\n\n");
    }
}

/// End-to-end editing on files written by our own encoder (no desktop needed).
#[cfg(test)]
mod pipeline_tests {

    #[test]
    fn keystroke_label_is_drawn_at_the_bottom_only() {
        let (w, h) = (640u32, 360u32);
        let mut f = vec![200u8; (w * h * 4) as usize];
        super::burn_label(&mut f, w, h, "Ctrl+C");
        let px = |x: u32, y: u32| f[((y * w + x) * 4) as usize];
        assert_eq!(px(10, 10), 200, "top untouched");
        let dark = (h - 60..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| px(x, y) < 120)
            .count();
        assert!(dark > 500, "label background drawn ({dark})");
    }

    use super::*;

    fn synthetic(path: &Path, secs: u32) {
        // each second a different colour, 440 Hz tone
        let (w, h, fps) = (320u32, 180u32, 30u32);
        let mut wr = Mp4Writer::create(path, w, h, fps, 2_000_000, true).unwrap();
        for i in 0..secs * fps {
            let c = [((i / fps) * 80 % 256) as u8, 40, 200, 255];
            // bottom quarter is white so orientation is testable
            let f: Vec<u8> = (0..w * h)
                .flat_map(|k| {
                    if k / w >= h * 3 / 4 {
                        [255, 255, 255, 255]
                    } else {
                        c
                    }
                })
                .collect();
            wr.frame(&f).unwrap();
        }
        let pcm: Vec<i16> = (0..secs * 48_000)
            .flat_map(|i| {
                let s =
                    ((i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
                [s, s]
            })
            .collect();
        wr.audio(&pcm).unwrap();
        wr.finish().unwrap();
    }

    fn info(p: &Path) -> crate::mp4::Info {
        let i = crate::mp4::inspect(&std::fs::read(p).unwrap()).unwrap();
        // real Media Foundation output: the header-only reader agrees
        assert_eq!(crate::mp4::inspect_file(p).as_ref(), Some(&i));
        i
    }

    /// An export that fails half-way leaves an existing file at the target as it was, and an
    /// export onto one of its own source clips reads the clip before replacing it.
    #[test]
    fn failed_export_keeps_the_old_file_and_source_can_be_the_target() {
        let dir = std::env::temp_dir().join(format!("phosframe-overwrite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp4");
        synthetic(&a, 2);
        // the length comes from Media Foundation, without reading the file
        let dur = Decoder::open(&a).unwrap().duration;
        assert!((dur - info(&a).duration_s).abs() < 0.05, "{dur}");
        let old = dir.join("old.mp4");
        std::fs::write(&old, b"an earlier export").unwrap();
        let clip = |path: &Path, end: f64| Clip {
            path: path.to_path_buf(),
            start: 0.0,
            end,
        };
        let project = |clips| EditProject {
            clips,
            zooms: vec![],
            captions: vec![],
            burn_captions: false,
            denoise: 0.0,
            fps: 30,
            bitrate: 2_000_000,
        };
        // the second clip is gone: the export fails after the writer was created
        let r = export(
            &project(vec![clip(&a, 1.0), clip(&dir.join("missing.mp4"), 1.0)]),
            &old,
            &|_| {},
        );
        let old_bytes = std::fs::read(&old).unwrap();
        // the clip itself as the target
        let r2 = export(&project(vec![clip(&a, 1.0)]), &a, &|_| {});
        let replaced = crate::mp4::inspect(&std::fs::read(&a).unwrap());
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".writing-"))
            .collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(r.is_err());
        assert_eq!(old_bytes, b"an earlier export");
        r2.unwrap();
        let d = replaced.unwrap().duration_s;
        assert!((d - 1.0).abs() < 0.2, "{d}");
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn trim_join_zoom_caption_gif_frame_and_slideshow() {
        let t0 = std::time::Instant::now();
        let lap = |what: &str| eprintln!("{what}: {:?}", t0.elapsed());
        let dir = std::env::temp_dir().join(format!("phosframe-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp4");
        synthetic(&a, 4);
        lap("synthetic");
        let i = info(&a);
        assert!(
            (i.duration_s - 4.0).abs() < 0.2 && i.tracks.len() == 2,
            "{i:?}"
        );

        // decode: frame at 2.5 s has the colour of second 2 (B channel of BGRA = our R value 160)
        let img = Decoder::open(&a).unwrap().frame_at(2.5).unwrap();
        lap("frame_at");
        let px = img.get_pixel(10, 10);
        assert!((px[2] as i32 - 160).abs() < 12, "decoded colour {px:?}");
        assert!(
            img.get_pixel(10, 175)[0] > 240 && img.get_pixel(10, 175)[1] > 240,
            "white strip stays at the bottom (orientation)"
        );

        // trim 1..3 + join 0..1 again, zoom + burned caption + denoise → 3 s
        let out = dir.join("edited.mp4");
        let p = EditProject {
            clips: vec![
                Clip {
                    path: a.clone(),
                    start: 1.0,
                    end: 3.0,
                },
                Clip {
                    path: a.clone(),
                    start: 0.0,
                    end: 1.0,
                },
            ],
            zooms: vec![Zoom {
                at: 0.5,
                dur: 0.5,
                rect: (0.25, 0.25, 0.5, 0.5),
            }],
            captions: vec![Caption {
                start: 0.0,
                end: 1.0,
                text: "Felirat".into(),
            }],
            burn_captions: true,
            denoise: 0.5,
            fps: 30,
            bitrate: 2_000_000,
        };
        export(&p, &out, &|_| {}).unwrap();
        lap("export");
        let e = info(&out);
        assert!((e.duration_s - 3.0).abs() < 0.2, "edited duration {e:?}");
        assert!(e.tracks.contains(&"soun".to_string()));
        // first frame of the edit comes from second 1 of the source
        let f0 = Decoder::open(&out).unwrap().frame_at(0.1).unwrap();
        assert!(
            (f0.get_pixel(5, 5)[2] as i32 - 80).abs() < 14,
            "{:?}",
            f0.get_pixel(5, 5)
        );

        let gif = dir.join("clip.gif");
        export_gif(&a, 0.0, 2.0, 10, 160, &gif, &|_| {}).unwrap();
        lap("gif");
        let frames = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(
            std::fs::File::open(&gif).unwrap(),
        ))
        .map(|d| image::AnimationDecoder::into_frames(d).count())
        .unwrap();
        assert!((18..=21).contains(&frames), "gif frames {frames}");
        // a failed export (no frames in the range) leaves the earlier GIF as it was
        let before = std::fs::read(&gif).unwrap();
        assert!(export_gif(&a, 50.0, 60.0, 10, 160, &gif, &|_| {}).is_err());
        assert_eq!(std::fs::read(&gif).unwrap(), before);

        let png = dir.join("frame.png");
        export_frame(&a, 3.2, &png).unwrap();
        assert_eq!(image::open(&png).unwrap().width(), 320);

        let slides = dir.join("slides.mp4");
        let imgs = vec![
            RgbaImage::from_pixel(200, 100, image::Rgba([255, 0, 0, 255])),
            RgbaImage::from_pixel(100, 100, image::Rgba([0, 255, 0, 255])),
        ];
        images_to_video(&imgs, 1.5, 24, Some(&vec![0i16; 48_000 * 2]), &slides).unwrap();
        lap("slides");
        assert!((info(&slides).duration_s - 3.0).abs() < 0.2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
