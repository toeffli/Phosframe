// Release builds are GUI-subsystem binaries (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod capture;
mod editor;
mod i18n;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SlipTöff")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_icon(app_icon()),
        renderer: if std::env::var("SLIPTOFF_RENDERER").as_deref() == Ok("glow") { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu },
        ..Default::default()
    };
    eframe::run_native("SlipTöff", options, Box::new(|cc| Ok(Box::new(app::App::new(cc).with_env(&cc.egui_ctx)))))
}

/// 64×64 icon drawn in code: phosphor-green block "S" with cursor bar on the brand background.
fn app_icon() -> egui::IconData {
    const N: usize = 64;
    let bg = [0x08, 0x0C, 0x09, 0xFF];
    let fg = [0x33, 0xFF, 0x66, 0xFF];
    let dim = [0x10, 0x4A, 0x22, 0xFF];
    let mut rgba = vec![0u8; N * N * 4];
    // 5×7 block glyph for "S", scaled ×6, plus a cursor bar
    const S: [&str; 7] = ["#####", "#....", "#....", "#####", "....#", "....#", "#####"];
    for y in 0..N {
        for x in 0..N {
            let i = (y * N + x) * 4;
            let rounded = {
                let (dx, dy) = ((x as i32 - 31).abs(), (y as i32 - 31).abs());
                dx > 26 && dy > 26 && (dx - 26).pow(2) + (dy - 26).pow(2) > 36
            };
            let mut c = if rounded { [0, 0, 0, 0] } else { bg };
            let (gx, gy) = (x as i32 - 10, y as i32 - 11);
            if (0..30).contains(&gx) && (0..42).contains(&gy) {
                let (cx, cy) = ((gx / 6) as usize, (gy / 6) as usize);
                if S[cy].as_bytes()[cx] == b'#' {
                    c = fg;
                } else if S[cy].as_bytes()[cx] == b'.' && (gx % 6 == 0 || gy % 6 == 0) {
                    c = dim;
                }
            }
            if (44..51).contains(&x) && (41..53).contains(&y) {
                c = fg;
            }
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    egui::IconData { rgba, width: N as u32, height: N as u32 }
}
