//! HDR-correct screenshots. With Windows HDR on, plain 8-bit capture clips HDR content and can look
//! washed out. Here the monitor is captured in scRGB (FP16, Windows.Graphics.Capture) and tone-mapped
//! to SDR: the desktop's SDR white maps to white, brighter HDR highlights roll off softly.

use image::RgbaImage;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

/// HDR state of a monitor: (advanced colour / HDR on, SDR white level in scRGB units: 1.0 = 80 nits).
pub fn hdr_state(hmonitor: isize) -> Option<(bool, f32)> {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
        QueryDisplayConfig,
    };
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFOEXW};
    // SAFETY: buffers sized by the API; packet headers filled in before each call.
    unsafe {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(HMONITOR(hmonitor as *mut _), &mut mi as *mut _ as *mut _).as_bool() {
            return None;
        }
        let device = String::from_utf16_lossy(&mi.szDevice)
            .trim_end_matches('\0')
            .to_owned();
        let (mut np, mut nm) = (0u32, 0u32);
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm)
            .ok()
            .ok()?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        )
        .ok()
        .ok()?;
        for p in &paths[..np as usize] {
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                continue;
            }
            let name = String::from_utf16_lossy(&src.viewGdiDeviceName)
                .trim_end_matches('\0')
                .to_owned();
            if !name.eq_ignore_ascii_case(&device) {
                continue;
            }
            let mut ac = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
            ac.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
            ac.header.size = std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
            ac.header.adapterId = p.targetInfo.adapterId;
            ac.header.id = p.targetInfo.id;
            let enabled =
                DisplayConfigGetDeviceInfo(&mut ac.header) == 0 && (ac.Anonymous.value & 2) != 0;
            let mut wl = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
            wl.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
            wl.header.size = std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
            wl.header.adapterId = p.targetInfo.adapterId;
            wl.header.id = p.targetInfo.id;
            let white = if DisplayConfigGetDeviceInfo(&mut wl.header) == 0 && wl.SDRWhiteLevel > 0 {
                wl.SDRWhiteLevel as f32 / 1000.0
            } else {
                2.5
            };
            return Some((enabled, white));
        }
        None
    }
}

fn f16_to_f32(h: u16) -> f32 {
    let s = ((h >> 15) & 1) as u32;
    let e = ((h >> 10) & 0x1F) as u32;
    let m = (h & 0x3FF) as u32;
    let bits = match e {
        0 if m == 0 => s << 31,
        0 => {
            // subnormal
            let mut e2 = 127 - 15 + 1;
            let mut m2 = m;
            while m2 & 0x400 == 0 {
                m2 <<= 1;
                e2 -= 1;
            }
            (s << 31) | ((e2 as u32) << 23) | ((m2 & 0x3FF) << 13)
        }
        31 => (s << 31) | 0x7F80_0000 | (m << 13),
        _ => (s << 31) | ((e + 127 - 15) << 23) | (m << 13),
    };
    f32::from_bits(bits)
}

fn srgb_encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// scRGB linear (1.0 = 80 nits) → SDR sRGB. `white` = the desktop's SDR white in scRGB units.
/// Up to SDR white the mapping is linear (SDR content looks exactly as on screen); above it a
/// soft shoulder keeps highlight detail instead of clipping.
pub fn tonemap(rgba_f16: &[u8], w: u32, h: u32, white: f32) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    let knee = 0.8;
    let shoulder = |x: f32| {
        if x <= knee {
            x
        } else {
            // compress (knee, ∞) into (knee, 1)
            let t = x - knee;
            knee + (1.0 - knee) * t / (t + (1.0 - knee))
        }
    };
    for (i, px) in rgba_f16
        .as_chunks::<8>()
        .0
        .iter()
        .take((w * h) as usize)
        .enumerate()
    {
        let c = |k: usize| f16_to_f32(u16::from_le_bytes([px[k * 2], px[k * 2 + 1]]));
        let (r, g, b) = (c(0) / white, c(1) / white, c(2) / white);
        // shoulder on the brightest channel keeps hues
        let m = r.max(g).max(b);
        let k = if m > knee { shoulder(m) / m } else { 1.0 };
        out.put_pixel(
            i as u32 % w,
            i as u32 / w,
            image::Rgba([
                srgb_encode(r * k),
                srgb_encode(g * k),
                srgb_encode(b * k),
                255,
            ]),
        );
    }
    out
}

/// Width, height and the FP16 pixels of one frame.
type Shot = Result<(u32, u32, Vec<u8>), String>;

struct OneShot {
    tx: SyncSender<Shot>,
}

impl GraphicsCaptureApiHandler for OneShot {
    type Flags = SyncSender<Shot>;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self { tx: ctx.flags })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let (w, h) = (frame.width(), frame.height());
        let fb = frame.buffer().map_err(|e| e.to_string())?;
        let mut scratch = vec![];
        let data = fb.as_nopadding_buffer(&mut scratch).to_vec();
        let _ = self.tx.try_send(Ok((w, h, data)));
        control.stop();
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// One tone-mapped frame of the monitor (`hmonitor`), or `None` when it is not in HDR mode.
pub fn capture_monitor(hmonitor: isize) -> Result<Option<RgbaImage>, String> {
    let Some((true, white)) = hdr_state(hmonitor) else {
        return Ok(None);
    };
    let (tx, rx) = sync_channel(1);
    let settings = Settings::new(
        Monitor::from_raw_hmonitor(hmonitor as *mut std::ffi::c_void),
        CursorCaptureSettings::WithoutCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba16F,
        tx,
    );
    let ctl = OneShot::start_free_threaded(settings).map_err(|e| e.to_string())?;
    let r = rx
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| "HDR capture timed out".to_string())?;
    let _ = ctl.stop();
    let (w, h, data) = r?;
    Ok(Some(tonemap(&data, w, h, white)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f32_to_f16(v: f32) -> u16 {
        // enough for test values (normal numbers)
        let b = v.to_bits();
        let s = ((b >> 16) & 0x8000) as u16;
        let e = (((b >> 23) & 0xFF) as i32 - 127 + 15).clamp(0, 31) as u16;
        let m = ((b >> 13) & 0x3FF) as u16;
        if v == 0.0 { s } else { s | (e << 10) | m }
    }

    #[test]
    fn half_floats() {
        for v in [0.0f32, 1.0, 0.5, 2.5, 12.5, 0.001] {
            let back = f16_to_f32(f32_to_f16(v));
            assert!((back - v).abs() <= v * 0.002 + 1e-4, "{v} → {back}");
        }
    }

    #[test]
    fn sdr_white_maps_to_white_and_highlights_roll_off() {
        let white = 2.5; // 200 nits
        let px = |r: f32, g: f32, b: f32| {
            [r, g, b, 1.0]
                .iter()
                .flat_map(|v| f32_to_f16(*v).to_le_bytes())
                .collect::<Vec<u8>>()
        };
        let mut data = vec![];
        for p in [
            px(2.5, 2.5, 2.5),
            px(0.0, 0.0, 0.0),
            px(10.0, 10.0, 10.0),
            px(1.25, 0.0, 0.0),
            px(2.5 * 0.214, 2.5 * 0.214, 2.5 * 0.214),
        ] {
            data.extend(p);
        }
        let img = tonemap(&data, 5, 1, white);
        assert_eq!(img.get_pixel(1, 0).0, [0, 0, 0, 255]);
        assert!(
            img.get_pixel(0, 0)[0] >= 240,
            "SDR white ~ white: {:?}",
            img.get_pixel(0, 0)
        );
        assert!(img.get_pixel(2, 0)[0] >= 250, "4× brighter: no overflow");
        assert!(
            img.get_pixel(3, 0)[1] == 0 && img.get_pixel(3, 0)[0] > 150,
            "half-bright red stays red"
        );
        // linear 0.214 of white ≈ sRGB 50 % grey (mid-grey stays mid-grey)
        let g = img.get_pixel(4, 0)[0];
        assert!((110..=145).contains(&g), "{g}");
    }

    /// Live: HDR capture vs. plain capture of the primary monitor (statistics only, nothing saved).
    #[test]
    #[ignore]
    fn live_compare() {
        let m = xcap::Monitor::all()
            .unwrap()
            .into_iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .unwrap();
        let (x, y) = (m.x().unwrap() + 10, m.y().unwrap() + 10);
        let hmon = {
            use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
            unsafe {
                MonitorFromPoint(
                    windows::Win32::Foundation::POINT { x, y },
                    MONITOR_DEFAULTTONEAREST,
                )
                .0 as isize
            }
        };
        println!("hdr state {:?}", hdr_state(hmon));
        let t = std::time::Instant::now();
        let hdr = capture_monitor(hmon).unwrap();
        println!("hdr capture {:?}", t.elapsed());
        let plain = m.capture_image().unwrap();
        let stats = |img: &RgbaImage| {
            let n = (img.width() * img.height()) as f64;
            let mean = img
                .pixels()
                .map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0)
                .sum::<f64>()
                / n;
            let dark = img
                .pixels()
                .filter(|p| p[0].max(p[1]).max(p[2]) < 20)
                .count() as f64
                / n;
            (img.width(), img.height(), mean, dark)
        };
        println!("plain {:?}", stats(&plain));
        if let Some(h) = &hdr {
            println!("hdr   {:?}", stats(h));
            let diff: f64 = h
                .pixels()
                .zip(plain.pixels())
                .map(|(a, b)| {
                    (0..3)
                        .map(|k| (a[k] as f64 - b[k] as f64).abs())
                        .sum::<f64>()
                        / 3.0
                })
                .sum::<f64>()
                / (h.width() * h.height()) as f64;
            println!("mean abs diff {diff:.1}");
        }
    }
}
