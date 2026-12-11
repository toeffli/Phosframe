//! Screen capture backend: monitors, virtual desktop, window geometry, mouse pointer.
//! Pixel capture uses `xcap` (DXGI/GDI). All coordinates are physical pixels in virtual-desktop space.

pub mod hdr;
pub mod objects;
pub mod scroll;

use image::{Rgba, RgbaImage};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorInfo,
    GetCursorPos, GetIconInfo, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, ICONINFO,
    IsIconic, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub primary: bool,
}

#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub id: u32,
    pub title: String,
    pub app: String,
    pub width: u32,
    pub height: u32,
}

/// Physical-pixel rectangle in virtual-desktop coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PxRect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn intersect(&self, o: &PxRect) -> Option<PxRect> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        (x1 > x0 && y1 > y0).then_some(PxRect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        })
    }
}

/// Title marker of pop-up menu windows (class `#32768`) in `DesktopShot::windows`.
pub const MENU_TAG: &str = "\u{1}menu";

/// A frozen picture of the whole virtual desktop plus what was on it.
pub struct DesktopShot {
    pub image: RgbaImage,
    /// Virtual-desktop origin of `image` (can be negative with monitors left of/above the primary).
    pub origin: (i32, i32),
    pub monitors: Vec<MonitorInfo>,
    /// Visible top-level windows, topmost first.
    pub windows: Vec<(PxRect, String)>,
    /// Window handles, same order as `windows`.
    pub hwnds: Vec<isize>,
    pub cursor: (i32, i32),
}

impl DesktopShot {
    pub fn bounds(&self) -> PxRect {
        PxRect {
            x: self.origin.0,
            y: self.origin.1,
            w: self.image.width() as i32,
            h: self.image.height() as i32,
        }
    }

    /// Crops a virtual-desktop rectangle out of the frozen image.
    pub fn crop(&self, r: PxRect) -> Option<RgbaImage> {
        let r = r.intersect(&self.bounds())?;
        let (x, y) = ((r.x - self.origin.0) as u32, (r.y - self.origin.1) as u32);
        Some(image::imageops::crop_imm(&self.image, x, y, r.w as u32, r.h as u32).to_image())
    }

    pub fn monitor_at(&self, x: i32, y: i32) -> Option<&MonitorInfo> {
        self.monitors.iter().find(|m| {
            PxRect {
                x: m.x,
                y: m.y,
                w: m.width as i32,
                h: m.height as i32,
            }
            .contains(x, y)
        })
    }

    /// Union of all open pop-up menus (cascading menus included).
    pub fn menus(&self) -> Option<PxRect> {
        let mut it = self
            .windows
            .iter()
            .filter(|(_, t)| t == MENU_TAG)
            .map(|(r, _)| *r);
        let first = it.next()?;
        Some(it.fold(first, |a, b| {
            let x0 = a.x.min(b.x);
            let y0 = a.y.min(b.y);
            let x1 = (a.x + a.w).max(b.x + b.w);
            let y1 = (a.y + a.h).max(b.y + b.h);
            PxRect {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            }
        }))
    }

    /// Handle of the topmost window under a point.
    pub fn hwnd_at(&self, x: i32, y: i32) -> Option<isize> {
        self.windows
            .iter()
            .position(|(r, t)| t != MENU_TAG && r.contains(x, y))
            .and_then(|i| self.hwnds.get(i).copied())
    }

    /// Topmost window under a point.
    pub fn window_at(&self, x: i32, y: i32) -> Option<PxRect> {
        self.windows
            .iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(r, _)| *r)
    }
}

pub fn monitors() -> Vec<MonitorInfo> {
    xcap::Monitor::all()
        .unwrap_or_default()
        .into_iter()
        .map(|m| MonitorInfo {
            name: m.friendly_name().or_else(|_| m.name()).unwrap_or_default(),
            x: m.x().unwrap_or(0),
            y: m.y().unwrap_or(0),
            width: m.width().unwrap_or(0),
            height: m.height().unwrap_or(0),
            scale: m.scale_factor().unwrap_or(1.0),
            primary: m.is_primary().unwrap_or(false),
        })
        .collect()
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    // SAFETY: GetCursorPos writes into a valid, owned POINT.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// "Windows 11 Pro 25H2 (26300)" from the registry (ProductName still says 10 on 11, so the build decides).
pub fn os_label() -> String {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::{HSTRING, PCWSTR};
    let read = |name: &str| -> Option<String> {
        let key = HSTRING::from(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let val = HSTRING::from(name);
        let mut buf = [0u16; 128];
        let mut len = (buf.len() * 2) as u32;
        // SAFETY: buffer and length describe valid writable memory.
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(val.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut len),
            )
        };
        ok.is_ok()
            .then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    };
    let build = read("CurrentBuild").unwrap_or_default();
    let mut product = read("ProductName").unwrap_or_else(|| "Windows".into());
    if build.parse::<u32>().unwrap_or(0) >= 22000 {
        product = product.replace("Windows 10", "Windows 11");
    }
    let disp = read("DisplayVersion").unwrap_or_default();
    format!("{product} {disp} ({build})").replace("  ", " ")
}

pub fn set_cursor_pos(x: i32, y: i32) {
    // SAFETY: plain Win32 call.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetCursorPos(x, y);
    }
}

/// HDR-correct capture on HDR monitors (Settings → Features); set by the app.
pub static HDR_CAPTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn tracing_log(msg: &str) {
    eprintln!("{msg}");
}

/// Captures every monitor and composes them into one virtual-desktop image.
pub fn capture_desktop(exclude_pid: u32) -> Result<DesktopShot, String> {
    let cursor = cursor_pos();
    let found = top_level_windows(exclude_pid);
    let hwnds = found.iter().map(|w| w.2).collect();
    let windows = found.into_iter().map(|w| (w.0, w.1)).collect();
    let mons = xcap::Monitor::all().map_err(|e| e.to_string())?;
    if mons.is_empty() {
        return Err("no monitor".into());
    }
    let mut parts = vec![];
    for m in &mons {
        let (mx, my) = (m.x().unwrap_or(0), m.y().unwrap_or(0));
        // HDR monitors: tone-mapped FP16 capture (falls back to the plain capture on any error)
        let hdr = if HDR_CAPTURE.load(std::sync::atomic::Ordering::Relaxed) {
            let (cx, cy) = (
                mx + m.width().unwrap_or(1) as i32 / 2,
                my + m.height().unwrap_or(1) as i32 / 2,
            );
            // SAFETY: plain Win32 query.
            let hmon = unsafe {
                windows::Win32::Graphics::Gdi::MonitorFromPoint(
                    POINT { x: cx, y: cy },
                    windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                )
                .0 as isize
            };
            hdr::capture_monitor(hmon).unwrap_or_else(|e| {
                tracing_log(&format!("HDR capture failed, using plain capture: {e}"));
                None
            })
        } else {
            None
        };
        let img = match hdr {
            Some(i) => i,
            None => m.capture_image().map_err(|e| e.to_string())?,
        };
        parts.push((mx, my, img));
    }
    let x0 = parts.iter().map(|p| p.0).min().unwrap_or(0);
    let y0 = parts.iter().map(|p| p.1).min().unwrap_or(0);
    let x1 = parts
        .iter()
        .map(|p| p.0 + p.2.width() as i32)
        .max()
        .unwrap_or(1);
    let y1 = parts
        .iter()
        .map(|p| p.1 + p.2.height() as i32)
        .max()
        .unwrap_or(1);
    let mut image = if parts.len() == 1 {
        parts.pop().map(|p| p.2).unwrap_or_default()
    } else {
        let mut canvas =
            RgbaImage::from_pixel((x1 - x0) as u32, (y1 - y0) as u32, Rgba([0, 0, 0, 255]));
        for (x, y, img) in &parts {
            image::imageops::replace(&mut canvas, img, (x - x0) as i64, (y - y0) as i64);
        }
        canvas
    };
    if image.width() == 0 {
        image = RgbaImage::new(1, 1);
    }
    Ok(DesktopShot {
        image,
        origin: (x0, y0),
        monitors: monitors(),
        windows,
        hwnds,
        cursor,
    })
}

/// Visible, non-cloaked, non-minimised top-level windows (topmost first), excluding one process.
pub fn top_level_windows(exclude_pid: u32) -> Vec<(PxRect, String, isize)> {
    struct Ctx {
        exclude: u32,
        out: Vec<(PxRect, String, isize)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: lp is the &mut Ctx passed below, alive for the duration of EnumWindows.
        let ctx = unsafe { &mut *(lp.0 as *mut Ctx) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return true.into();
            }
            let mut cls = [0u16; 32];
            let n = GetClassNameW(hwnd, &mut cls);
            let is_menu = String::from_utf16_lossy(&cls[..n.max(0) as usize]) == "#32768";
            if !is_menu && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
                return true.into();
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == ctx.exclude {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ =
                DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
            if cloaked != 0 {
                return true.into();
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_err()
            {
                return true.into();
            }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if !is_menu && (w < 40 || h < 30) {
                return true.into();
            }
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            let title = if is_menu { MENU_TAG.to_owned() } else { title };
            ctx.out.push((
                PxRect {
                    x: r.left,
                    y: r.top,
                    w,
                    h,
                },
                title,
                hwnd.0 as isize,
            ));
        }
        true.into()
    }
    let mut ctx = Ctx {
        exclude: exclude_pid,
        out: vec![],
    };
    // SAFETY: callback only touches ctx through the pointer we pass.
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// Window list for the picker (titled windows only).
pub fn windows() -> Vec<WindowInfo> {
    let me = std::process::id();
    xcap::Window::all()
        .unwrap_or_default()
        .into_iter()
        .filter(|w| !w.is_minimized().unwrap_or(true))
        .filter(|w| w.pid().map(|p| p != me).unwrap_or(false))
        .filter_map(|w| {
            let title = w.title().unwrap_or_default();
            let (width, height) = (w.width().unwrap_or(0), w.height().unwrap_or(0));
            if title.trim().is_empty() || width < 80 || height < 60 {
                return None;
            }
            Some(WindowInfo {
                id: w.id().ok()?,
                title,
                app: w.app_name().unwrap_or_default(),
                width,
                height,
            })
        })
        .collect()
}

pub fn capture_window(id: u32) -> Result<RgbaImage, String> {
    let w = xcap::Window::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|w| w.id().ok() == Some(id))
        .ok_or_else(|| "window closed".to_owned())?;
    w.capture_image().map_err(|e| e.to_string())
}

// ------------------------------------------------------------ mouse pointer

/// The current mouse pointer as an RGBA bitmap plus its hotspot, in virtual-desktop pixels.
pub struct CursorImage {
    pub image: RgbaImage,
    /// Top-left of the bitmap on the desktop (pointer position minus hotspot).
    pub x: i32,
    pub y: i32,
}

pub fn current_cursor() -> Option<CursorImage> {
    // SAFETY: standard GDI sequence; every created object is released before returning.
    unsafe {
        let mut ci = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        GetCursorInfo(&mut ci).ok()?;
        if ci.flags.0 & CURSOR_SHOWING.0 == 0 {
            return None;
        }
        let mut ii = ICONINFO::default();
        GetIconInfo(ci.hCursor.into(), &mut ii).ok()?;
        let result = (|| {
            if !ii.hbmColor.is_invalid() {
                let color = read_bitmap(ii.hbmColor)?;
                let has_alpha = color.pixels().any(|p| p[3] != 0);
                let mut img = color;
                if !has_alpha {
                    // old-style cursor: alpha from the AND mask
                    let mask = read_bitmap(ii.hbmMask)?;
                    for (p, m) in img.pixels_mut().zip(mask.pixels()) {
                        p[3] = if m[0] == 0 { 255 } else { 0 };
                    }
                }
                Some(img)
            } else {
                // monochrome cursor: mask bitmap is AND (top half) + XOR (bottom half)
                let mask = read_bitmap(ii.hbmMask)?;
                let (w, h) = (mask.width(), mask.height() / 2);
                let mut img = RgbaImage::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let and = mask.get_pixel(x, y)[0] != 0;
                        let xor = mask.get_pixel(x, y + h)[0] != 0;
                        let px = match (and, xor) {
                            (false, false) => Rgba([0, 0, 0, 255]),
                            (false, true) => Rgba([255, 255, 255, 255]),
                            (true, true) => Rgba([0, 0, 0, 255]), // inverted pixels: dark outline approximation
                            (true, false) => Rgba([0, 0, 0, 0]),
                        };
                        img.put_pixel(x, y, px);
                    }
                }
                Some(img)
            }
        })();
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
        }
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        }
        let image = result?;
        Some(CursorImage {
            image,
            x: ci.ptScreenPos.x - ii.xHotspot as i32,
            y: ci.ptScreenPos.y - ii.yHotspot as i32,
        })
    }
}

unsafe fn read_bitmap(hbm: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<RgbaImage> {
    // SAFETY: caller passes a valid bitmap handle; buffers are sized from GetObjectW.
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(
            HGDIOBJ(hbm.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut BITMAP as *mut _),
        ) == 0
        {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(
            dc,
            hbm,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        if lines == 0 {
            return None;
        }
        for px in buf.as_chunks_mut::<4>().0 {
            px.swap(0, 2); // BGRA → RGBA
        }
        RgbaImage::from_raw(w as u32, h as u32, buf)
    }
}

/// Alpha-blends the pointer onto an image whose top-left is at `origin` on the desktop.
pub fn draw_cursor(img: &mut RgbaImage, origin: (i32, i32), cursor: &CursorImage) {
    let (ox, oy) = (cursor.x - origin.0, cursor.y - origin.1);
    for (cx, cy, p) in cursor.image.enumerate_pixels() {
        let (x, y) = (ox + cx as i32, oy + cy as i32);
        if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 || p[3] == 0 {
            continue;
        }
        let dst = img.get_pixel_mut(x as u32, y as u32);
        let a = p[3] as u32;
        for i in 0..3 {
            dst[i] = ((p[i] as u32 * a + dst[i] as u32 * (255 - a)) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_intersection_and_crop_bounds() {
        let a = PxRect {
            x: -100,
            y: 0,
            w: 200,
            h: 100,
        };
        let b = PxRect {
            x: 50,
            y: 50,
            w: 200,
            h: 200,
        };
        assert_eq!(
            a.intersect(&b),
            Some(PxRect {
                x: 50,
                y: 50,
                w: 50,
                h: 50
            })
        );
        assert_eq!(
            a.intersect(&PxRect {
                x: 500,
                y: 0,
                w: 10,
                h: 10
            }),
            None
        );
        let shot = DesktopShot {
            image: RgbaImage::new(300, 200),
            origin: (-100, 0),
            monitors: vec![],
            windows: vec![],
            hwnds: vec![],
            cursor: (0, 0),
        };
        let c = shot
            .crop(PxRect {
                x: -150,
                y: -10,
                w: 100,
                h: 50,
            })
            .unwrap();
        assert_eq!((c.width(), c.height()), (50, 40));
    }

    #[test]
    fn os_label_names_windows() {
        let s = os_label();
        assert!(s.starts_with("Windows") && s.contains('('), "{s}");
    }

    #[test]
    fn cursor_blend_respects_alpha_and_edges() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 255]));
        let cur = CursorImage {
            image: RgbaImage::from_pixel(3, 3, Rgba([255, 255, 255, 255])),
            x: 2,
            y: 2,
        };
        draw_cursor(&mut img, (0, 0), &cur);
        assert_eq!(img.get_pixel(3, 3)[0], 255);
        assert_eq!(img.get_pixel(1, 1)[0], 0);
    }
}

/// Shows or hides the desktop icons (the shell's "FolderView" list). Returns false when not found.
pub fn set_desktop_icons_visible(visible: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, SW_HIDE, SW_SHOW, ShowWindow,
    };
    use windows::core::w;
    unsafe extern "system" fn find(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        // SAFETY: lp points to the Option<HWND> below for the duration of EnumWindows.
        unsafe {
            if let Ok(view) = FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None)
                && let Ok(list) = FindWindowExW(Some(view), None, w!("SysListView32"), None)
            {
                *(lp.0 as *mut Option<HWND>) = Some(list);
                return false.into();
            }
        }
        true.into()
    }
    let mut list: Option<HWND> = None;
    // SAFETY: the callback only writes into `list`.
    unsafe {
        let _ = EnumWindows(Some(find), LPARAM(&mut list as *mut _ as isize));
        match list {
            Some(h) => {
                let _ = ShowWindow(h, if visible { SW_SHOW } else { SW_HIDE });
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod desktop_icon_tests {
    /// Live: hides the desktop icons for a moment and shows them again.
    #[test]
    #[ignore]
    fn hide_and_show_desktop_icons() {
        assert!(
            super::set_desktop_icons_visible(false),
            "desktop icon list found"
        );
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(super::set_desktop_icons_visible(true));
    }
}
