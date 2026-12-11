// Release builds are GUI-subsystem binaries (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assoc;
mod hotkeys;

mod libworker;
mod shell;

use eframe::egui;
use phosframe_config::{LoadOutcome, Paths, Renderer};

#[path = "../../windows_runtime.rs"]
mod windows_runtime;

fn main() {
    // SAFETY: no application threads have been started.
    unsafe { windows_runtime::isolate_test_hooks() };
    let paths = Paths::resolve();
    let _log_guard = shell::init_logging(&paths);
    tracing::info!(
        "Phosframe {} starting (portable={})",
        env!("CARGO_PKG_VERSION"),
        paths.portable
    );

    // command line: [--tray] [file]
    // `args_os`: a file name that is not valid Unicode must open, not end the program
    let raw: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let args: Vec<String> = raw
        .iter()
        .filter_map(|a| a.to_str().map(String::from))
        .collect();
    let start_hidden = args.iter().any(|a| a == "--tray");
    let open_mode = shell::OpenMode::from_args(&args);
    // `--action <id>` (jump list): the id travels where a file path would
    let open_file = if open_mode == shell::OpenMode::Action {
        args.iter()
            .skip_while(|a| *a != "--action")
            .nth(1)
            .filter(|id| phosframe_config::BAR_BUTTONS.contains(&id.as_str()))
            .map(std::path::PathBuf::from)
    } else {
        raw.iter()
            .find(|a| !a.to_string_lossy().starts_with("--"))
            .map(std::path::PathBuf::from)
            .filter(|p| p.exists())
    };
    let guard = match shell::acquire_instance(open_file.as_deref(), open_mode) {
        shell::Instance::First(g) => g,
        shell::Instance::Secondary => {
            tracing::info!("another instance is running; asked it to activate");
            return;
        }
    };

    let (settings, outcome) = phosframe_config::load(&paths);
    if let LoadOutcome::Recovered(e) = &outcome {
        tracing::warn!("settings recovered from defaults: {e}");
    }
    let first_run = matches!(outcome, LoadOutcome::FirstRun);
    let order: &[eframe::Renderer] = match settings.renderer {
        Renderer::Auto | Renderer::Gl => &[eframe::Renderer::Glow, eframe::Renderer::Wgpu],
        Renderer::Wgpu => &[eframe::Renderer::Wgpu, eframe::Renderer::Glow],
    };
    let order: Vec<eframe::Renderer> = match std::env::var("PHOSFRAME_RENDERER").as_deref() {
        Ok("glow") => vec![eframe::Renderer::Glow],
        Ok("wgpu") => vec![eframe::Renderer::Wgpu],
        _ => order.to_vec(),
    };

    // last size and place if that screen is still there, else fitted to the screen (1366×768 too)
    let geom = phosframe_config::WindowGeom::fit(
        settings.window,
        work_area(settings.window.map(|g| (g.x + g.w / 2.0, g.y + g.h / 2.0))),
    );
    // scripted screenshots of a small screen (test instances only): PHOSFRAME_WINDOW=1093x576
    let geom = match std::env::var("PHOSFRAME_WINDOW").ok().and_then(|v| {
        v.split_once('x')
            .map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>()))
    }) {
        Some((Ok(w), Ok(h))) => phosframe_config::WindowGeom {
            x: 40.0,
            y: 40.0,
            w,
            h,
            maximized: false,
        },
        _ => geom,
    };
    let guard = std::rc::Rc::new(guard);
    for renderer in order {
        let mut startup = shell::Startup::new(settings.clone(), paths.clone(), first_run);
        startup.open_file = open_file.clone();
        startup.open_mode = open_mode;
        startup.start_hidden = start_hidden;
        let guard = guard.clone();
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Phosframe")
                .with_position([geom.x, geom.y])
                .with_inner_size([geom.w, geom.h])
                .with_maximized(geom.maximized)
                .with_min_inner_size(phosframe_config::WindowGeom::MIN)
                .with_decorations(false)
                .with_resizable(true)
                .with_icon(egui::IconData {
                    rgba: phosframe_ui::icon::rgba(64),
                    width: 64,
                    height: 64,
                }),
            renderer,
            ..Default::default()
        };
        let result = eframe::run_native(
            "Phosframe",
            options,
            Box::new(move |cc| {
                tracing::info!("renderer: {renderer:?}");
                guard.listen(startup.events_tx.clone(), cc.egui_ctx.clone());
                Ok(Box::new(app::App::new(cc, startup).with_env(&cc.egui_ctx)))
            }),
        );
        match result {
            Ok(()) => {
                tracing::info!("exit ({renderer:?})");
                return;
            }
            Err(e) => tracing::error!("renderer {renderer:?} failed: {e}; trying the next one"),
        }
    }
    tracing::error!("no renderer could be initialised");
}

/// Work area (without the taskbar) of the monitor at a point (logical points), or of the primary
/// monitor: `[x, y, w, h]` in points.
fn work_area(at: Option<(f32, f32)>) -> [f32; 4] {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetDC, GetDeviceCaps, GetMonitorInfoW, LOGPIXELSX, MONITOR_DEFAULTTONULL,
        MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, ReleaseDC,
    };
    // SAFETY: plain Win32 queries with valid out-structures.
    unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSX).max(96) as f32;
        ReleaseDC(None, dc);
        let scale = dpi / 96.0;
        let mut mon = at
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| {
                MonitorFromPoint(
                    POINT {
                        x: (x * scale) as i32,
                        y: (y * scale) as i32,
                    },
                    MONITOR_DEFAULTTONULL,
                )
            })
            .unwrap_or_default();
        if mon.is_invalid() {
            mon = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return [0.0, 0.0, 1440.0, 900.0];
        }
        let r = mi.rcWork;
        [
            r.left as f32 / scale,
            r.top as f32 / scale,
            (r.right - r.left) as f32 / scale,
            (r.bottom - r.top) as f32 / scale,
        ]
    }
}
