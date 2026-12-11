//! Webcam via Media Foundation (Source Reader, RGB32) and picture-in-picture compositing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect,
    Circle,
}

/// Latest camera frame (BGRA, top-down).
pub type Latest = Arc<Mutex<Option<(u32, u32, Vec<u8>)>>>;

fn mf_init() -> Result<(), String> {
    // SAFETY: COM/MF initialisation for the calling thread; repeated calls are allowed.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| e.to_string())
    }
}

/// Friendly names of the video capture devices (index = device id for `Camera::start`).
pub fn devices() -> Vec<String> {
    if mf_init().is_err() {
        return vec![];
    }
    // SAFETY: activation array is released with CoTaskMemFree after use.
    unsafe {
        let mut attrs = None;
        if MFCreateAttributes(&mut attrs, 1).is_err() {
            return vec![];
        }
        let Some(attrs) = attrs else { return vec![] };
        if attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .is_err()
        {
            return vec![];
        }
        let mut arr: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut n = 0u32;
        if MFEnumDeviceSources(&attrs, &mut arr, &mut n).is_err() || arr.is_null() {
            return vec![];
        }
        let list = std::slice::from_raw_parts(arr, n as usize);
        let mut names = vec![];
        for a in list.iter().flatten() {
            let mut s = windows::core::PWSTR::null();
            let mut len = 0;
            if a.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut len)
                .is_ok()
            {
                names.push(s.to_string().unwrap_or_default());
                CoTaskMemFree(Some(s.0 as *const _));
            }
        }
        free_activates(arr, n);
        names
    }
}

/// Releases what `MFEnumDeviceSources` handed over: every element (one reference each), then the array.
///
/// # Safety
/// `arr` is the array of `n` elements returned by `MFEnumDeviceSources` (or null), used only once.
unsafe fn free_activates(arr: *mut Option<IMFActivate>, n: u32) {
    if arr.is_null() {
        return;
    }
    // SAFETY: each element is read (moved out) exactly once and dropped, which calls Release.
    unsafe {
        for i in 0..n as usize {
            drop(std::ptr::read(arr.add(i)));
        }
        CoTaskMemFree(Some(arr as *const _));
    }
}

pub struct Camera {
    stop: Arc<AtomicBool>,
    pub latest: Latest,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Camera {
    pub fn start(index: usize) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let latest: Latest = Arc::new(Mutex::new(None));
        let (tx, rx) = std::sync::mpsc::channel();
        let (s2, l2) = (stop.clone(), latest.clone());
        let thread = std::thread::Builder::new()
            .name("webcam".into())
            .spawn(move || {
                let r = (|| -> Result<(IMFSourceReader, u32, u32), String> {
                    mf_init()?;
                    // SAFETY: standard Source Reader setup; COM objects are reference counted.
                    unsafe {
                        let mut attrs = None;
                        MFCreateAttributes(&mut attrs, 1).map_err(|e| e.to_string())?;
                        let attrs = attrs.ok_or("attributes")?;
                        attrs
                            .SetGUID(
                                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
                            )
                            .map_err(|e| e.to_string())?;
                        let mut arr: *mut Option<IMFActivate> = std::ptr::null_mut();
                        let mut n = 0u32;
                        MFEnumDeviceSources(&attrs, &mut arr, &mut n).map_err(|e| e.to_string())?;
                        if index >= n as usize {
                            free_activates(arr, n);
                            return Err("no camera".into());
                        }
                        if arr.is_null() {
                            return Err("no camera".into());
                        }
                        let act = (*arr.add(index)).clone();
                        free_activates(arr, n);
                        let act = act.ok_or("no camera")?;
                        let source: IMFMediaSource =
                            act.ActivateObject().map_err(|e| e.to_string())?;
                        let mut rattrs = None;
                        MFCreateAttributes(&mut rattrs, 1).map_err(|e| e.to_string())?;
                        let rattrs = rattrs.ok_or("attributes")?;
                        rattrs
                            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
                            .map_err(|e| e.to_string())?;
                        let reader = MFCreateSourceReaderFromMediaSource(&source, &rattrs)
                            .map_err(|e| e.to_string())?;
                        let mt = MFCreateMediaType().map_err(|e| e.to_string())?;
                        mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                            .map_err(|e| e.to_string())?;
                        mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                            .map_err(|e| e.to_string())?;
                        reader
                            .SetCurrentMediaType(
                                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                                None,
                                &mt,
                            )
                            .map_err(|e| e.to_string())?;
                        let cur = reader
                            .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
                            .map_err(|e| e.to_string())?;
                        let size = cur
                            .GetUINT64(&MF_MT_FRAME_SIZE)
                            .map_err(|e| e.to_string())?;
                        Ok((reader, (size >> 32) as u32, size as u32))
                    }
                })();
                let (reader, w, h) = match r {
                    Ok(v) => {
                        let _ = tx.send(Ok(()));
                        v
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                while !s2.load(Ordering::Relaxed) {
                    // SAFETY: buffers are locked/unlocked in pairs.
                    unsafe {
                        let mut flags = 0u32;
                        let mut sample = None;
                        if reader
                            .ReadSample(
                                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                                0,
                                None,
                                Some(&mut flags),
                                None,
                                Some(&mut sample),
                            )
                            .is_err()
                        {
                            break;
                        }
                        let Some(sample) = sample else { continue };
                        let Ok(buf) = sample.ConvertToContiguousBuffer() else {
                            continue;
                        };
                        let mut ptr = std::ptr::null_mut();
                        let mut len = 0u32;
                        if buf.Lock(&mut ptr, None, Some(&mut len)).is_ok() {
                            let data = std::slice::from_raw_parts(ptr, len as usize);
                            let need = (w * h * 4) as usize;
                            if data.len() >= need {
                                let mut px = data[..need].to_vec();
                                for p in px.as_chunks_mut::<4>().0 {
                                    p[3] = 255;
                                }
                                if let Ok(mut l) = l2.lock() {
                                    *l = Some((w, h, px));
                                }
                            }
                            let _ = buf.Unlock();
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop,
                latest,
                thread: Some(thread),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("camera thread ended".into()),
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Draws the camera picture into a BGRA frame: `size` = overlay width as a fraction of the frame width.
/// Green-screen key: how much of a BGRA pixel is background (1 = fully keyed out). No AI involved.
pub fn green_key(b: u8, g: u8, r: u8) -> f32 {
    let (b, g, r) = (b as f32, g as f32, r as f32);
    let excess = g - r.max(b);
    ((excess - 25.0) / 40.0).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
pub fn composite(
    frame: &mut [u8],
    fw: u32,
    fh: u32,
    cam: &[u8],
    cw: u32,
    ch: u32,
    corner: Corner,
    shape: Shape,
    size: f32,
    chroma: bool,
) {
    if cw == 0 || ch == 0 {
        return;
    }
    // at least 32 px, but never wider than the frame (a narrow region: clamp would panic)
    let ow = ((fw as f32 * size) as u32).clamp(32.min(fw), fw);
    let oh = (ow as f32 * ch as f32 / cw as f32) as u32;
    let (ow, oh) = if shape == Shape::Circle {
        (ow.min(oh), ow.min(oh))
    } else {
        (ow, oh.min(fh))
    };
    let margin = (fw.min(fh) as f32 * 0.03) as u32;
    let x0 = match corner {
        Corner::TopLeft | Corner::BottomLeft => margin,
        _ => fw.saturating_sub(ow + margin),
    };
    let y0 = match corner {
        Corner::TopLeft | Corner::TopRight => margin,
        _ => fh.saturating_sub(oh + margin),
    };
    // centre-crop the camera image to the overlay aspect
    let (sx0, sy0, sw, sh) = {
        let ca = cw as f32 / ch as f32;
        let oa = ow as f32 / oh.max(1) as f32;
        if ca > oa {
            let sw = (ch as f32 * oa) as u32;
            ((cw - sw) / 2, 0, sw, ch)
        } else {
            let sh = (cw as f32 / oa) as u32;
            (0, (ch - sh) / 2, cw, sh)
        }
    };
    let r = ow as f32 / 2.0;
    for y in 0..oh {
        for x in 0..ow {
            let (px, py) = (x0 + x, y0 + y);
            if px >= fw || py >= fh {
                continue;
            }
            let mut a = 1.0f32;
            if shape == Shape::Circle {
                let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
                a = (r - d + 0.5).clamp(0.0, 1.0);
                if a <= 0.0 {
                    continue;
                }
            }
            let sx = sx0 + x * sw / ow;
            let sy = sy0 + y * sh / oh.max(1);
            let si = ((sy * cw + sx) * 4) as usize;
            let di = ((py * fw + px) * 4) as usize;
            if si + 3 >= cam.len() || di + 3 >= frame.len() {
                continue;
            }
            if chroma {
                a *= 1.0 - green_key(cam[si], cam[si + 1], cam[si + 2]);
                if a <= 0.0 {
                    continue;
                }
            }
            for k in 0..3 {
                frame[di + k] =
                    (cam[si + k] as f32 * a + frame[di + k] as f32 * (1.0 - a)).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_over_a_narrow_region_does_not_panic() {
        for (fw, fh) in [(16u32, 16u32), (20, 40), (31, 8), (1, 1), (0, 0)] {
            let mut frame = vec![0u8; (fw * fh * 4) as usize];
            let cam = vec![200u8; 64 * 48 * 4];
            for shape in [Shape::Rect, Shape::Circle] {
                composite(
                    &mut frame,
                    fw,
                    fh,
                    &cam,
                    64,
                    48,
                    Corner::TopLeft,
                    shape,
                    0.25,
                    false,
                );
            }
        }
    }

    #[test]
    fn pip_lands_in_the_chosen_corner() {
        let (fw, fh) = (200u32, 100u32);
        let mut frame = vec![0u8; (fw * fh * 4) as usize];
        let cam = vec![200u8; 64 * 48 * 4];
        composite(
            &mut frame,
            fw,
            fh,
            &cam,
            64,
            48,
            Corner::BottomRight,
            Shape::Rect,
            0.25,
            false,
        );
        let px = |x: u32, y: u32| frame[((y * fw + x) * 4) as usize];
        assert_eq!(px(fw - 10, fh - 10), 200, "bottom-right covered");
        assert_eq!(px(5, 5), 0, "top-left untouched");
        let mut f2 = vec![0u8; (fw * fh * 4) as usize];
        composite(
            &mut f2,
            fw,
            fh,
            &cam,
            64,
            48,
            Corner::TopLeft,
            Shape::Circle,
            0.25,
            false,
        );
        // green camera pixels disappear with chroma key
        let green: Vec<u8> = (0..64 * 48).flat_map(|_| [20u8, 230, 30, 255]).collect();
        let mut f3 = vec![7u8; (fw * fh * 4) as usize];
        composite(
            &mut f3,
            fw,
            fh,
            &green,
            64,
            48,
            Corner::BottomRight,
            Shape::Rect,
            0.25,
            true,
        );
        assert_eq!(
            f3[(((fh - 10) * fw + fw - 10) * 4) as usize + 1],
            7,
            "keyed out"
        );
        assert_eq!(green_key(200, 180, 190), 0.0, "skin/grey kept");
        let m = (fw.min(fh) as f32 * 0.03) as u32;
        assert_eq!(
            f2[((m * fw + m) * 4) as usize],
            0,
            "circle corner stays transparent"
        );
    }

    #[test]
    fn device_enumeration_does_not_fail() {
        eprintln!("cameras: {:?}", devices());
    }
}
