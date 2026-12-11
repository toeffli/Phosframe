//! Screen capture backend for the prototype (xcap = GDI/DXGI on Windows).
//! The production build moves to Windows.Graphics.Capture (see docs/02-architektura.md).

use image::RgbaImage;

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
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    // SAFETY: GetCursorPos writes into a valid, owned POINT.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Captures the monitor currently under the mouse pointer; returns the image and the monitor origin.
pub fn capture_monitor_under_cursor() -> Result<(RgbaImage, i32, i32), String> {
    let (x, y) = cursor_pos();
    let m = match xcap::Monitor::from_point(x, y) {
        Ok(m) => m,
        Err(_) => xcap::Monitor::all()
            .map_err(|e| e.to_string())?
            .into_iter()
            .next()
            .ok_or_else(|| "no monitor".to_owned())?,
    };
    let img = m.capture_image().map_err(|e| e.to_string())?;
    Ok((img, m.x().unwrap_or(0), m.y().unwrap_or(0)))
}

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
            Some(WindowInfo { id: w.id().ok()?, title, app: w.app_name().unwrap_or_default(), width, height })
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
