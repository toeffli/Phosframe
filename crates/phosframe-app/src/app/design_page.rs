//! Design system page.

use super::*;

fn icon_label(icon: Icon) -> &'static str {
    match icon {
        Icon::Capture => "nav-capture",
        Icon::Region => "capture-region",
        Icon::Fullscreen => "capture-fullscreen",
        Icon::Window => "capture-window",
        Icon::Scroll => "capture-scrolling",
        Icon::Video => "nav-video",
        Icon::Steps => "nav-steps",
        Icon::Editor => "nav-editor",
        Icon::Library => "nav-library",
        Icon::Settings => "nav-settings",
        Icon::Design => "nav-design",
        Icon::Select => "tool-select",
        Icon::Arrow => "obj-arrow",
        Icon::Rect => "obj-rect",
        Icon::Ellipse => "obj-ellipse",
        Icon::Text => "obj-text",
        Icon::Step => "tool-step",
        Icon::Highlight => "obj-highlight",
        Icon::Pixelate => "obj-pixelate",
        Icon::Line => "obj-line",
        Icon::Blur => "obj-blur",
        Icon::Redact => "obj-redact",
        Icon::Open => "editor-open",
        Icon::Export => "editor-export",
        Icon::Crop => "tool-crop-short",
        Icon::Callout => "obj-callout",
        Icon::Stamp => "obj-stamp",
        Icon::Pipette => "tool-pipette",
        Icon::Undo => "editor-undo",
        Icon::Redo => "editor-redo",
        Icon::Trash => "editor-delete",
        Icon::Copy => "pin-copy",
        Icon::Save => "pin-save",
        Icon::Minimize => "win-minimize",
        Icon::Maximize => "win-maximize",
        Icon::Close => "win-close",
        Icon::Timer => "capture-delay",
        Icon::Monitor => "capture-monitors",
        Icon::Search => "library-search",
        Icon::Fit => "editor-zoom-fit",
        Icon::Move => "tool-smartmove-short",
        Icon::Share => "send-share",
        Icon::Pen => "tool-pen",
        Icon::Eraser => "tool-eraser",
        Icon::Curve => "tool-curve",
        Icon::Pin => "editor-pin",
        Icon::Ruler => "tool-ruler",
        Icon::Viewer => "nav-viewer",
        Icon::Rotate => "viewer-rotate",
        Icon::Play => "video-play",
        Icon::Info => "viewer-info",
        Icon::Prev => "viewer-prev",
        Icon::Next => "viewer-next",
        Icon::Up => "steps-up",
        Icon::Down => "steps-down",
        Icon::More => "bar-more",
        Icon::Bar => "bar-toggle",
        Icon::ToFront => "arrange-front",
        Icon::Forward => "arrange-forward",
        Icon::Backward => "arrange-backward",
        Icon::ToBack => "arrange-back",
        Icon::Group => "edit-group",
        Icon::Ungroup => "edit-ungroup",
        Icon::AlignLeft => "align-left",
        Icon::AlignHCenter => "align-hcenter",
        Icon::AlignRight => "align-right",
        Icon::AlignTop => "align-top",
        Icon::AlignVCenter => "align-vcenter",
        Icon::AlignBottom => "align-bottom",
        Icon::Plus => "design-add",
        Icon::Star => "library-favorite",
        Icon::SkipBack => "vid-back-second",
        Icon::FrameBack => "vid-back-frame",
        Icon::FrameFwd => "vid-fwd-frame",
        Icon::SkipFwd => "vid-fwd-second",
        Icon::MarkIn => "vid-set-in",
        Icon::MarkOut => "vid-set-out",
        Icon::ZoomIn => "viewer-zoom-in",
        Icon::ZoomOut => "viewer-zoom-out",
        Icon::ActualSize => "viewer-100",
        Icon::RotateLeft => "viewer-rotate-left",
        Icon::Strip => "viewer-strip",
    }
}

impl App {
    pub(super) fn page_design(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t("design-title"),
            Some("docs/04-design-system.md"),
        );
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ascii_frame(ui, &p, &self.i18n.t("design-palette"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    for (name, c) in [
                        ("bg", p.bg), ("panel", p.panel), ("bg2", p.bg2), ("raised", p.raised), ("border", p.border),
                        ("accent", p.accent), ("accent2", p.accent2), ("accent-dim", p.accent_dim), ("text", p.text),
                        ("text2", p.text2), ("text3", p.text3), ("warning", p.warning), ("danger", p.danger),
                    ] {
                        let (r, _) = ui.allocate_exact_size(vec2(112.0, 84.0), Sense::hover());
                        let painter = ui.painter();
                        let sw = Rect::from_min_size(r.min, vec2(r.width(), 46.0));
                        if name == "accent" && self.glow {
                            widgets::glow_rect(painter, sw, radius::M, p.glow, 1.0);
                        }
                        painter.rect(sw, CornerRadius::same(radius::M), c, Stroke::new(1.0, p.border_strong), StrokeKind::Inside);
                        painter.text(r.min + vec2(2.0, 52.0), Align2::LEFT_TOP, name, theme::font::label(), p.text);
                        painter.text(r.min + vec2(2.0, 68.0), Align2::LEFT_TOP, format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()), theme::font::label(), p.text2);
                    }
                });
            });
            ui.add_space(space::L);
            ui.columns(2, |cols| {
                ascii_frame(&mut cols[0], &p, &self.i18n.t("design-type"), |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("Display 28 / Segoe UI Semibold").font(bold(28.0)));
                    ui.label(egui::RichText::new("Title 20 / Semibold").font(bold(20.0)));
                    ui.label(egui::RichText::new("Body 13.5 / Segoe UI – árvíztűrő tükörfúrógép").font(theme::font::body()));
                    ui.label(egui::RichText::new("Small 11.5 / Segoe UI").font(theme::font::small()).color(p.text2));
                    ui.label(egui::RichText::new("MONO 12.5 / CASCADIA MONO  ┌─┤ 0123456789 ├─┐").font(theme::font::num()).color(p.accent));
                    ui.label(egui::RichText::new("// LABEL 10.5 / MONO UPPERCASE").font(theme::font::label()).color(p.text3));
                });
                ascii_frame(&mut cols[1], &p, &self.i18n.t("design-buttons"), |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        button(ui, &p, &anim, BtnKind::Primary, Some(Icon::Capture), &self.i18n.t("nav-capture"), true);
                        button(ui, &p, &anim, BtnKind::Secondary, Some(Icon::Save), &self.i18n.t("pin-save"), true);
                        button(ui, &p, &anim, BtnKind::Ghost, None, &self.i18n.t("capture-cancel"), true);
                        button(ui, &p, &anim, BtnKind::Primary, None, &self.i18n.t("design-disabled"), false);
                    });
                    ui.add_space(space::S);
                    ui.horizontal(|ui| {
                        widgets::toggle(ui, &p, &anim, &mut self.script.demo_toggle);
                        chip(ui, &p, &self.i18n.t("status-offline"), p.accent);
                        chip(ui, &p, "M2", p.warning);
                        chip(ui, &p, "REC ●", p.danger);
                    });
                    ui.add_space(space::S);
                    ui.add(egui::TextEdit::singleline(&mut self.script.demo_text).desired_width(200.0));
                    ui.add(egui::Slider::new(&mut self.script.demo_slider, 0.0..=1.0));
                });
            });
            ui.add_space(space::L);
            ascii_frame(ui, &p, &self.i18n.t("design-icons"), |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for ic in Icon::ALL {
                        icon_button(ui, &p, &anim, ic, false, true, &self.i18n.t(icon_label(ic)), 40.0);
                    }
                });
            });
            ui.add_space(space::L);
            ascii_frame(ui, &p, &self.i18n.t("design-frames"), |ui| {
                ui.set_width(ui.available_width());
                let cell = 2.0;
                let (r, _) = ui.allocate_exact_size(widgets::logo_size(cell) + vec2(0.0, 8.0), Sense::hover());
                widgets::paint_logo(ui.painter(), r.min, cell, &p, 1.0, self.glow);
                ui.label(egui::RichText::new("┌──┤ DISPLAY GROUP ├────────────┐\n│ F3=Exit  F5=Refresh  F12=Back │\n└───────────────────────────────┘").font(theme::font::num()).color(p.accent_dim));
            });
        });
    }
}
