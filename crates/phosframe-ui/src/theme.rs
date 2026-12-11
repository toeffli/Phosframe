//! Phosframe design tokens and egui style mapping.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Visuals,
};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Color tokens. Names describe roles, not hues, so the light theme can remap them.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub bg2: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub accent_dim: Color32,
    pub on_accent: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub canvas_bg: Color32,
    pub glow: Color32,
}

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: hex(0x080C09),
            panel: hex(0x101812),
            bg2: hex(0x17231A),
            raised: hex(0x1C2B20),
            border: hex(0x1F3325),
            border_strong: hex(0x2E4A35),
            accent: hex(0x33FF66),
            accent2: hex(0x00CC44),
            accent_dim: hex(0x639B70),
            on_accent: hex(0x04140A),
            text: hex(0xE0EDE3),
            text2: hex(0x84998A),
            text3: hex(0x728A78), // ≥ 4.5:1 on bg and panel (1.9.0, was 0x56685B)
            danger: hex(0xFF5A4F),
            warning: hex(0xFFB000),
            canvas_bg: hex(0x050806),
            glow: Color32::from_rgba_unmultiplied(0x33, 0xFF, 0x66, 70),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: hex(0xEEF3EF),
            panel: hex(0xF8FBF8),
            bg2: hex(0xE2EAE3),
            raised: hex(0xFFFFFF),
            border: hex(0xCCD9CF),
            border_strong: hex(0xA9BEAE),
            accent: hex(0x077A33),
            accent2: hex(0x088535), // ≥ 4.5:1 under white button text (1.9.3, was 0x0A8F3C)
            accent_dim: hex(0x4A7553), // ≥ 4.5:1 as text (1.9.0, was 0x5C8A66)
            on_accent: hex(0xFFFFFF),
            text: hex(0x0D1A10),
            text2: hex(0x4E6354),
            text3: hex(0x5F7265), // ≥ 4.5:1 on bg and panel (1.9.0, was 0x7D9083)
            danger: hex(0xC9302C),
            warning: hex(0x9A5C00), // ≥ 4.5:1 as text (1.9.3, was 0xB26B00)
            canvas_bg: hex(0xD5DED7),
            glow: Color32::from_rgba_unmultiplied(0x07, 0x7A, 0x33, 40),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }
}

/// Spacing scale (4 px grid).
#[allow(dead_code)]
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

pub mod radius {
    pub const S: u8 = 4;
    pub const M: u8 = 6;
    pub const L: u8 = 10;
}

/// Type scale (design system): mono only for labels, numbers, keys and paths, sans for text and
/// for every control.
pub mod font {
    use super::{FontId, mono, sans};
    /// Mono caption above a group / chip text (10.5).
    pub fn label() -> FontId {
        mono(10.5)
    }
    /// Mono numbers, sizes, keys, paths (12.5).
    pub fn num() -> FontId {
        mono(12.5)
    }
    /// Sans small print (12).
    pub fn small() -> FontId {
        sans(12.0)
    }
    /// Sans body text and controls (13.5).
    pub fn body() -> FontId {
        sans(13.5)
    }
    /// Sans sub-heading (16).
    pub fn title() -> FontId {
        sans(16.0)
    }
}

pub const MONO: &str = "mono";
pub const BOLD: &str = "bold";

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO.into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}
pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Uses the Windows system fonts (Segoe UI, Cascadia Mono) at runtime – nothing is redistributed.
/// Falls back to egui's bundled fonts when a file is missing.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::Path::new("C:\\Windows\\Fonts");
    let mut load = |name: &str, file: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let ui = load("segoe", "segoeui.ttf");
    let ui_bold = load("segoe-sb", "seguisb.ttf");
    let mono_ok = load("cascadia", "CascadiaMono.ttf") || load("cascadia", "consola.ttf");
    let sym = load("symbols", "seguisym.ttf");

    let default_prop = fonts.families[&FontFamily::Proportional].clone();
    let default_mono = fonts.families[&FontFamily::Monospace].clone();

    let mut prop = vec![];
    if ui {
        prop.push("segoe".to_owned());
    }
    prop.extend(default_prop.iter().cloned());
    if sym {
        prop.push("symbols".to_owned());
    }

    let mut bold_f = vec![];
    if ui_bold {
        bold_f.push("segoe-sb".to_owned());
    }
    bold_f.extend(prop.iter().cloned());

    let mut mono_f = vec![];
    if mono_ok {
        mono_f.push("cascadia".to_owned());
    }
    mono_f.extend(default_mono.iter().cloned());
    if sym {
        mono_f.push("symbols".to_owned());
    }

    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Monospace, mono_f.clone());
    fonts.families.insert(FontFamily::Name(MONO.into()), mono_f);
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold_f);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut v = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.bg2;
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.window_stroke = Stroke::new(1.0, p.border_strong);
    v.window_corner_radius = CornerRadius::same(radius::L);
    v.menu_corner_radius = CornerRadius::same(radius::M);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    v.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text2);
    w.noninteractive.corner_radius = CornerRadius::same(radius::M);

    w.inactive.bg_fill = p.bg2;
    w.inactive.weak_bg_fill = p.bg2;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = CornerRadius::same(radius::M);

    w.hovered.bg_fill = p.raised;
    w.hovered.weak_bg_fill = p.raised;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent_dim);
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.corner_radius = CornerRadius::same(radius::M);
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.accent.gamma_multiply(0.22);
    w.active.weak_bg_fill = p.accent.gamma_multiply(0.22);
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.accent);
    w.active.corner_radius = CornerRadius::same(radius::M);
    w.active.expansion = 0.0;

    w.open = w.hovered;

    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(space::S, space::S);
    // plain egui buttons as tall as `widgets::button` (34 pt), so a row of mixed buttons lines up
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.window_margin = Margin::same(space::L as i8);
    style.spacing.slider_width = 180.0;
    style.text_styles = [
        (TextStyle::Small, sans(11.5)),
        (TextStyle::Body, sans(13.5)),
        (TextStyle::Button, sans(13.5)),
        (TextStyle::Heading, bold(20.0)),
        (TextStyle::Monospace, mono(12.5)),
    ]
    .into();
    // We own both palettes, so the same style is installed for egui's dark and light slots.
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn ratio(a: Color32, b: Color32) -> f32 {
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// WCAG AA for normal text: hints, empty states and the status bar must stay readable.
    #[test]
    fn text_contrast_is_at_least_4_5() {
        for p in [Palette::dark(), Palette::light()] {
            for bg in [p.bg, p.panel] {
                for (name, fg) in [
                    ("text", p.text),
                    ("text2", p.text2),
                    ("text3", p.text3),
                    ("accent_dim", p.accent_dim),
                    ("warning", p.warning),
                ] {
                    let r = ratio(fg, bg);
                    assert!(r >= 4.5, "{name} on {bg:?}: {r:.2}");
                }
            }
        }
    }

    /// The primary button's label (`on_accent`) on its resting and hover fills.
    #[test]
    fn primary_button_contrast_is_at_least_4_5() {
        for p in [Palette::dark(), Palette::light()] {
            for fill in [p.accent2, p.accent] {
                let r = ratio(p.on_accent, fill);
                assert!(r >= 4.5, "on_accent on {fill:?}: {r:.2}");
            }
        }
    }
}
