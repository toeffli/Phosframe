//! Settings page and the switchable features.

use super::*;

impl App {
    /// Settings → Features: every optional function can be switched off; naming templates.
    pub(super) fn features_ui(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let mut f = self.features.clone();
        ascii_frame(ui, &p, &self.i18n.t("features-title"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            ui.label(
                egui::RichText::new(self.i18n.t("features-intro"))
                    .small()
                    .color(p.text3),
            );
            ui.add_space(space::S);
            let items: [(&str, &mut bool); 27] = [
                ("feat-compact-bar", &mut f.compact_bar),
                ("feat-image-viewer", &mut f.image_viewer),
                ("feat-open-clipboard", &mut f.open_clipboard),
                ("feat-color-picker", &mut f.color_picker),
                ("feat-qr", &mut f.qr),
                ("feat-pin", &mut f.pin),
                ("feat-pin-click-through", &mut f.pin_click_through),
                ("feat-quick-overlay", &mut f.quick_overlay),
                ("feat-hdr", &mut f.hdr),
                ("feat-hide-desktop", &mut f.hide_desktop),
                ("feat-mute-notifications", &mut f.mute_notifications),
                ("feat-ruler", &mut f.ruler),
                ("feat-overlay-ruler", &mut f.overlay_ruler),
                ("feat-keystrokes", &mut f.keystrokes_video),
                ("feat-crash-safe", &mut f.crash_safe_video),
                ("feat-step-zoom", &mut f.step_zoom),
                ("feat-beautify", &mut f.beautify),
                ("feat-guide-tips", &mut f.guide_tips),
                ("feat-guide-manual", &mut f.guide_manual),
                ("feat-guide-animation", &mut f.guide_animation),
                ("feat-drawing-tools", &mut f.drawing_tools),
                ("feat-discard-step", &mut f.discard_step),
                ("feat-typed-text", &mut f.typed_text),
                ("feat-click-log", &mut f.click_log),
                ("feat-after-capture", &mut f.after_capture),
                ("feat-editor-more-menu", &mut f.editor_more_menu),
                ("feat-steps-export-menu", &mut f.steps_export_menu),
            ];
            egui::Grid::new("features")
                .num_columns(2)
                .spacing(vec2(14.0, 6.0))
                .show(ui, |ui| {
                    for (key, v) in items {
                        let name = self.i18n.t(key);
                        widgets::toggle_named(ui, &p, &anim, v, &name);
                        ui.vertical(|ui| {
                            widgets::toggle_label(ui, v, egui::RichText::new(name).color(p.text));
                            ui.label(
                                egui::RichText::new(self.i18n.t(&format!("{key}-desc")))
                                    .small()
                                    .color(p.text3),
                            );
                        });
                        ui.end_row();
                    }
                });
            if f.compact_bar {
                // compact bar: its buttons (order), layout and the tray icon's clicks
                ui.add_space(space::M);
                ui.label(egui::RichText::new(self.i18n.t("bar-settings")).color(p.text));
                // profiles: named button sets, the list below edits the active one
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(self.i18n.t("bar-profile")).color(p.text2));
                    let name_of = |n: &str| {
                        if n.starts_with("bar-profile-") {
                            self.i18n.t(n)
                        } else {
                            n.to_owned()
                        }
                    };
                    let names: Vec<String> = self
                        .bar_cfg
                        .profiles
                        .iter()
                        .map(|pr| name_of(&pr.name))
                        .collect();
                    let mut active = self.bar_cfg.active;
                    let r = egui::ComboBox::from_id_salt("bar-profile")
                        .selected_text(names.get(active).cloned().unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut active, i, n);
                            }
                        });
                    widgets::name(&r.response, &self.i18n.t("bar-profile"));
                    if active != self.bar_cfg.active {
                        self.bar_cfg.active = active;
                        self.bar_cfg.normalise();
                        self.bar_state_reset_size();
                    }
                    if ui.button(self.i18n.t("bar-profile-new")).clicked() {
                        let n = self.bar_cfg.profiles.len() + 1;
                        let buttons = self.bar_cfg.buttons.clone();
                        self.bar_cfg.profiles.push(phosframe_config::BarProfile {
                            name: format!("{} {n}", self.i18n.t("bar-profile")),
                            buttons,
                        });
                        self.bar_cfg.active = self.bar_cfg.profiles.len() - 1;
                        self.bar_cfg.normalise();
                    }
                    if self.bar_cfg.profiles.len() > 1
                        && ui.button(self.i18n.t("bar-profile-delete")).clicked()
                    {
                        let a = self.bar_cfg.active;
                        self.bar_cfg.profiles.remove(a);
                        self.bar_cfg.active = a.saturating_sub(1);
                        self.bar_cfg.normalise();
                        self.bar_state_reset_size();
                    }
                });
                if let Some(pr) = self.bar_cfg.profiles.get_mut(self.bar_cfg.active)
                    && !pr.name.starts_with("bar-profile-")
                {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(self.i18n.t("bar-profile-name")).color(p.text2),
                        );
                        let r =
                            ui.add(egui::TextEdit::singleline(&mut pr.name).desired_width(200.0));
                        widgets::name(&r, &self.i18n.t("bar-profile-name"));
                    });
                }
                ui.label(
                    egui::RichText::new(self.i18n.t("bar-settings-help"))
                        .small()
                        .color(p.text3),
                );
                let mut order: Vec<String> = self.bar_cfg.buttons.clone();
                for b in phosframe_config::BAR_BUTTONS {
                    if !order.iter().any(|x| x == b) {
                        order.push(b.to_owned());
                    }
                }
                let mut chosen = self.bar_cfg.buttons.clone();
                let mut swap: Option<(usize, usize)> = None;
                egui::Grid::new("bar-buttons")
                    .num_columns(3)
                    .spacing(vec2(8.0, 2.0))
                    .show(ui, |ui| {
                        for b in &order {
                            let mut on = chosen.contains(b);
                            if ui
                                .checkbox(&mut on, self.i18n.t(bar::label_of(b)))
                                .changed()
                            {
                                if on {
                                    chosen.push(b.clone());
                                } else {
                                    chosen.retain(|x| x != b);
                                }
                            }
                            let index = chosen.iter().position(|v| v == b);
                            let label = self.i18n.t(bar::label_of(b));
                            ui.horizontal(|ui| {
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Up,
                                    false,
                                    index.is_some_and(|i| i > 0),
                                    &format!("{} · {label}", self.i18n.t("steps-up")),
                                    22.0,
                                )
                                .clicked()
                                {
                                    swap = index.and_then(|i| i.checked_sub(1).map(|j| (j, i)));
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Down,
                                    false,
                                    index.is_some_and(|i| i + 1 < chosen.len()),
                                    &format!("{} · {label}", self.i18n.t("steps-down")),
                                    22.0,
                                )
                                .clicked()
                                {
                                    swap = index.map(|i| (i, i + 1));
                                }
                            });
                            ui.end_row();
                        }
                    });
                if let Some((a, b)) = swap {
                    chosen.swap(a, b);
                }
                let buttons = chosen;
                if buttons != self.bar_cfg.buttons {
                    let a = self.bar_cfg.active;
                    if let Some(pr) = self.bar_cfg.profiles.get_mut(a) {
                        pr.buttons = buttons.clone();
                    }
                    self.bar_cfg.buttons = buttons;
                    self.bar_state_reset_size();
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(self.i18n.t("bar-layout")).color(p.text2));
                    let mut v = self.bar_cfg.vertical;
                    if ui
                        .selectable_label(!v, self.i18n.t("bar-horizontal"))
                        .clicked()
                    {
                        v = false;
                    }
                    if ui
                        .selectable_label(v, self.i18n.t("bar-vertical"))
                        .clicked()
                    {
                        v = true;
                    }
                    if v != self.bar_cfg.vertical {
                        self.bar_cfg.vertical = v;
                        self.bar_state_reset_size();
                    }
                });
                // look: size, labels, fading, full-screen programs, last capture
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(self.i18n.t("bar-size")).color(p.text2));
                    for (v, k) in [(0u8, "bar-size-s"), (1, "bar-size-m"), (2, "bar-size-l")] {
                        if ui
                            .selectable_label(self.bar_cfg.size == v, self.i18n.t(k))
                            .clicked()
                            && self.bar_cfg.size != v
                        {
                            self.bar_cfg.size = v;
                            self.bar_state_reset_size();
                        }
                    }
                });
                let mut changed = false;
                for (key, val) in [
                    ("bar-labels", &mut self.bar_cfg.labels),
                    ("bar-fade", &mut self.bar_cfg.fade),
                    ("bar-hide-fullscreen", &mut self.bar_cfg.hide_fullscreen),
                    ("bar-last-shot-opt", &mut self.bar_cfg.last_shot),
                ] {
                    if widgets::toggle_row(ui, &p, &anim, val, &self.i18n.t(key)).changed() {
                        changed = true;
                    }
                }
                if changed {
                    self.bar_state_reset_size();
                }
                if self.bar_cfg.fade {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(self.i18n.t("bar-idle-opacity")).color(p.text2),
                        );
                        let mut pct = (self.bar_cfg.idle_opacity * 100.0).round();
                        let r = ui.add(egui::Slider::new(&mut pct, 20.0..=100.0).suffix(" %"));
                        widgets::name(&r, &self.i18n.t("bar-idle-opacity"));
                        if r.changed() {
                            self.bar_cfg.idle_opacity = pct / 100.0;
                        }
                    });
                }
                // Windows taskbar: buttons under the preview, jump list, button state
                ui.add_space(space::S);
                ui.label(egui::RichText::new(self.i18n.t("bar-taskbar")).color(p.text));
                for (key, val) in [
                    ("bar-taskbar-buttons", &mut self.bar_cfg.taskbar_buttons),
                    ("bar-jump-list", &mut self.bar_cfg.jump_list),
                    ("bar-taskbar-state", &mut self.bar_cfg.taskbar_state),
                ] {
                    widgets::toggle_row(ui, &p, &anim, val, &self.i18n.t(key));
                }
                if self.bar_cfg.taskbar_buttons {
                    ui.label(
                        egui::RichText::new(self.i18n.t("bar-thumb-help"))
                            .small()
                            .color(p.text3),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for b in phosframe_config::BAR_BUTTONS {
                            let mut on = self.bar_cfg.thumb_buttons.iter().any(|x| x == b);
                            let full = self.bar_cfg.thumb_buttons.len() >= 7;
                            if ui
                                .add_enabled(
                                    on || !full,
                                    egui::Checkbox::new(&mut on, self.i18n.t(bar::label_of(b))),
                                )
                                .changed()
                            {
                                if on {
                                    self.bar_cfg.thumb_buttons.push(b.to_owned());
                                } else {
                                    self.bar_cfg.thumb_buttons.retain(|x| x != b);
                                }
                            }
                        }
                    });
                }
                ui.add_space(space::S);
                ui.label(egui::RichText::new(self.i18n.t("bar-tray")).color(p.text));
                let actions = phosframe_config::TRAY_ACTIONS;
                for (key, which) in [
                    ("bar-tray-left", 0u8),
                    ("bar-tray-middle", 1),
                    ("bar-tray-double", 2),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(self.i18n.t(key)).color(p.text2));
                        let cur = match which {
                            0 => &mut self.bar_cfg.tray_left,
                            1 => &mut self.bar_cfg.tray_middle,
                            _ => &mut self.bar_cfg.tray_double,
                        };
                        let shown = if cur.as_str() == "window" {
                            self.i18n.t("tray-open")
                        } else {
                            self.i18n.t(bar::label_of(cur))
                        };
                        let tray_name = self.i18n.t(key);
                        let r = egui::ComboBox::from_id_salt(("tray-click", which))
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for a in actions {
                                    let l = if a == "window" {
                                        self.i18n.t("tray-open")
                                    } else {
                                        self.i18n.t(bar::label_of(a))
                                    };
                                    if ui.selectable_label(cur.as_str() == a, l).clicked() {
                                        *cur = a.to_owned();
                                    }
                                }
                            });
                        widgets::name(&r.response, &tray_name);
                    });
                }
                ui.label(
                    egui::RichText::new(self.i18n.t("bar-tray-tip"))
                        .small()
                        .color(p.text3),
                );
            }
            if f.color_picker {
                // how the colour picker copies a colour
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(self.i18n.t("feat-color-format")).color(p.text));
                    for (v, l) in [
                        ("hex", "HEX  #1E3A5F"),
                        ("rgb", "RGB  rgb(30, 58, 95)"),
                        ("hsl", "HSL  hsl(214, 52%, 25%)"),
                    ] {
                        if ui.selectable_label(f.color_format == v, l).clicked() {
                            f.color_format = v.to_owned();
                        }
                    }
                });
            }
            if f.image_viewer {
                // the viewer as a Windows image viewer ("Open with", Default apps)
                ui.add_space(space::M);
                ui.label(egui::RichText::new(self.i18n.t("viewer-settings")).color(p.text));
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.i18n.t("viewer-slideshow-secs")).color(p.text2),
                    );
                    let r = ui.add(
                        egui::DragValue::new(&mut f.viewer_slideshow_secs)
                            .range(1.0..=60.0)
                            .speed(0.2)
                            .suffix(" s"),
                    );
                    widgets::name(&r, &self.i18n.t("viewer-slideshow-secs"));
                });
                let registered = crate::assoc::registered();
                ui.label(
                    egui::RichText::new(self.i18n.t(if registered {
                        "viewer-registered"
                    } else {
                        "viewer-not-registered"
                    }))
                    .small()
                    .color(if registered { p.accent_dim } else { p.text3 }),
                );
                ui.horizontal(|ui| {
                    let exe = std::env::current_exe().unwrap_or_default();
                    if !registered {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            Some(Icon::Viewer),
                            &self.i18n.t("viewer-register"),
                            true,
                        )
                        .clicked()
                        {
                            let r = crate::assoc::register(
                                &exe,
                                &self.i18n.t("viewer-type-name"),
                                &self.i18n.t("viewer-app-description"),
                            );
                            test_log(&format!("viewer register {r:?}"));
                            if let Err(e) = r {
                                self.error = Some((e, ui.input(|i| i.time)));
                            }
                        }
                    } else {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Primary,
                            Some(Icon::Settings),
                            &self.i18n.t("viewer-default-apps"),
                            true,
                        )
                        .clicked()
                        {
                            crate::assoc::open_default_apps();
                        }
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Ghost,
                            None,
                            &self.i18n.t("viewer-unregister"),
                            true,
                        )
                        .clicked()
                        {
                            crate::assoc::unregister(&exe);
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(self.i18n.t("viewer-register-help"))
                        .small()
                        .color(p.text3),
                );
            }
            ui.add_space(space::M);
            ui.label(egui::RichText::new(self.i18n.t("feat-name-template")).color(p.text));
            let r = ui.add(
                egui::TextEdit::singleline(&mut f.name_template)
                    .desired_width(420.0)
                    .font(theme::font::num()),
            );
            widgets::name(&r, &self.i18n.t("feat-name-template"));
            ui.label(egui::RichText::new(self.i18n.t("feat-folder-template")).color(p.text));
            let r = ui.add(
                egui::TextEdit::singleline(&mut f.folder_template)
                    .desired_width(420.0)
                    .font(theme::font::num()),
            );
            widgets::name(&r, &self.i18n.t("feat-folder-template"));
            ui.label(
                egui::RichText::new(self.i18n.t("feat-template-help"))
                    .small()
                    .color(p.text3),
            );
            // live example
            let (dir, file) = {
                let saved = std::mem::replace(&mut self.features, f.clone());
                let r = self.name_parts("capture-region");
                self.features = saved;
                r
            };
            let example = self.folders.captures.join(dir).join(format!("{file}.png"));
            ui.label(
                egui::RichText::new(format!("→ {}", example.display()))
                    .font(theme::font::label())
                    .color(p.accent_dim),
            );
        });
        if !f.image_viewer && self.features.image_viewer && crate::assoc::registered() {
            // viewer switched off: Windows no longer offers it for pictures
            crate::assoc::unregister(&std::env::current_exe().unwrap_or_default());
            if self.page == Page::Viewer {
                self.page = Page::Capture;
            }
        }
        if f.open_clipboard != self.features.open_clipboard
            && std::env::var("PHOSFRAME_INSTANCE").is_err()
        {
            // the Explorer "Edit with Phosframe" verb follows the switch (current user)
            crate::shell::set_edit_verb_visible(f.open_clipboard);
        }
        self.features = f;
    }

    pub(super) fn page_settings(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        widgets::section_title(ui, &p, &self.i18n.t("settings-title"), None);
        let row = |ui: &mut Ui, label: &str, add: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(300.0, 30.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(300.0);
                        ui.set_max_width(300.0);
                        ui.add(egui::Label::new(egui::RichText::new(label).color(p.text)).wrap());
                    },
                );
                // a switch in the row is named after the row's label (screen readers)
                widgets::set_row_label(ui, Some(label));
                add(ui);
                widgets::set_row_label(ui, None);
            });
        };
        ascii_frame(ui, &p, "UI", |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let mut lang = self.i18n.lang;
            row(ui, &self.i18n.t("settings-language"), &mut |ui| {
                let r = egui::ComboBox::from_id_salt("lang")
                    .selected_text(lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut lang, l, l.native_name());
                        }
                    });
                widgets::name(&r.response, &widgets::row_label(ui));
            });
            self.i18n.lang = lang;
            let mut mode = self.mode;
            let (dark, light) = (
                self.i18n.t("settings-theme-dark"),
                self.i18n.t("settings-theme-light"),
            );
            row(ui, &self.i18n.t("settings-theme"), &mut |ui| {
                ui.selectable_value(&mut mode, ThemeMode::Dark, &dark);
                ui.selectable_value(&mut mode, ThemeMode::Light, &light);
            });
            if mode != self.mode {
                self.set_theme(&ctx, mode);
            }
            let mut anim_on = self.anim_on;
            row(ui, &self.i18n.t("settings-animations"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut anim_on);
            });
            self.anim_on = anim_on;
            let mut glow = self.glow;
            row(ui, &self.i18n.t("settings-glow"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut glow);
            });
            if glow != self.glow {
                self.glow = glow;
                self.p = super::glow_palette(self.mode, glow);
            }
            let mut px = self.pixel_icons;
            row(ui, &self.i18n.t("settings-pixel-icons"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut px);
            });
            if px != self.pixel_icons {
                self.pixel_icons = px;
                widgets::set_pixel_icons(px);
            }
            let mut crt = self.crt;
            row(ui, &self.i18n.t("settings-crt"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut crt);
            });
            self.crt = crt;
            let mut ci = self.crt_intensity;
            row(ui, &self.i18n.t("settings-crt-intensity"), &mut |ui| {
                let r =
                    ui.add_enabled(crt, egui::Slider::new(&mut ci, 0.1..=1.0).show_value(false));
                widgets::name(&r, &widgets::row_label(ui));
            });
            self.crt_intensity = ci;
            let mut sc = self.ui_scale;
            let mut released = false;
            row(ui, &self.i18n.t("settings-scale"), &mut |ui| {
                let r = ui.add(
                    egui::Slider::new(&mut sc, 0.8..=1.6)
                        .step_by(0.05)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                );
                widgets::name(&r, &widgets::row_label(ui));
                released = r.drag_stopped() || (r.changed() && !r.dragged());
            });
            self.ui_scale = sc;
            if released {
                ctx.set_zoom_factor(self.ui_scale);
            }
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-folders"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let defaults = self.startup.paths.default_folders();
            type FolderField = fn(&mut Folders) -> &mut std::path::PathBuf;
            let entries: [(&str, FolderField); 3] = [
                ("folder-captures", |f| &mut f.captures),
                ("folder-videos", |f| &mut f.videos),
                ("folder-exports", |f| &mut f.exports),
            ];
            for (key, get) in entries {
                let label = self.i18n.t(key);
                let current = get(&mut self.folders).clone();
                let mut pick = false;
                let mut open = false;
                let mut reset = false;
                row(ui, &label, &mut |ui| {
                    // buttons on the right, the path takes what is left: the panel is as wide
                    // as the others
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        open = button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            None,
                            &self.i18n.t("folder-open"),
                            true,
                        )
                        .clicked();
                        pick = button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            None,
                            &self.i18n.t("folder-browse"),
                            true,
                        )
                        .clicked();
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            super::path_label(
                                ui,
                                &current.display().to_string(),
                                theme::font::num(),
                                p.text2,
                            );
                        });
                    });
                });
                let mut d = defaults.clone();
                if *get(&mut d) != current {
                    ui.horizontal(|ui| {
                        ui.add_space(308.0);
                        reset = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.i18n.t("folder-reset"))
                                        .small()
                                        .color(p.text3),
                                )
                                .frame(false),
                            )
                            .clicked();
                    });
                }
                if pick
                    && let Some(dir) = rfd::FileDialog::new().set_directory(&current).pick_folder()
                {
                    *get(&mut self.folders) = dir;
                }
                if reset {
                    *get(&mut self.folders) = get(&mut d).clone();
                }
                if open {
                    let _ = std::fs::create_dir_all(&current);
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(&current)
                        .spawn();
                }
            }
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-system"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let mut fp = self.floating_panel;
            row(ui, &self.i18n.t("settings-floating-panel"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut fp);
            });
            self.floating_panel = fp;
            let mut ct = self.close_to_tray;
            row(ui, &self.i18n.t("settings-close-to-tray"), &mut |ui| {
                widgets::toggle(ui, &p, &anim, &mut ct);
            });
            self.close_to_tray = ct;
            let mut r = self.renderer;
            let names = [
                (Renderer::Auto, self.i18n.t("renderer-auto")),
                (Renderer::Gl, "OpenGL".to_owned()),
                (Renderer::Wgpu, "DirectX 12 (wgpu)".to_owned()),
            ];
            row(ui, &self.i18n.t("settings-renderer"), &mut |ui| {
                for (v, n) in &names {
                    ui.selectable_value(&mut r, *v, n);
                }
            });
            if r != self.renderer {
                self.renderer = r;
            }
            if self.renderer != self.startup.settings.renderer {
                ui.label(
                    egui::RichText::new(self.i18n.t("settings-restart-needed"))
                        .small()
                        .color(p.warning),
                );
            }
            let loc = self
                .startup
                .paths
                .settings_file
                .parent()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            let mode = if self.startup.paths.portable {
                self.i18n.t("settings-portable")
            } else {
                String::new()
            };
            let mut ocr = self.ocr_lang.clone();
            let installed = phosframe_vision::ocr::languages();
            row(ui, &self.i18n.t("settings-ocr"), &mut |ui| {
                for (code, key) in [
                    ("auto", "ocr-lang-auto"),
                    ("hu", "ocr-lang-hu"),
                    ("de", "ocr-lang-de"),
                    ("en", "ocr-lang-en"),
                ] {
                    let ok = code == "auto"
                        || installed.iter().any(|t| t.to_lowercase().starts_with(code));
                    let r =
                        ui.add_enabled(ok, egui::Button::selectable(ocr == code, self.i18n.t(key)));
                    let r = if ok {
                        r
                    } else {
                        r.on_disabled_hover_text(self.i18n.t("ocr-lang-missing"))
                    };
                    if r.clicked() {
                        ocr = code.to_owned();
                    }
                }
            });
            self.ocr_lang = ocr;
            if ["hu", "de", "en"]
                .iter()
                .any(|c| !installed.iter().any(|t| t.to_lowercase().starts_with(c)))
            {
                row(ui, "", &mut |ui| {
                    if ui
                        .button(self.i18n.t("ocr-install"))
                        .on_hover_text(self.i18n.t("ocr-install-hint"))
                        .clicked()
                        && let Err(e) = send::ocr_packs_install()
                    {
                        tracing::warn!("ocr packs: {e}");
                    }
                });
            }
            let inbox = self.print_inbox();
            let installed = *self
                .share
                .printer_ok
                .get_or_insert_with(send::printer_installed);
            let mut printer_act: Option<bool> = None;
            row(ui, &self.i18n.t("settings-printer"), &mut |ui| {
                chip(
                    ui,
                    &p,
                    &self.i18n.t(if installed {
                        "printer-installed"
                    } else {
                        "printer-missing"
                    }),
                    if installed { p.accent } else { p.text2 },
                );
                if ui
                    .button(self.i18n.t(if installed {
                        "printer-remove"
                    } else {
                        "printer-install"
                    }))
                    .on_hover_text(self.i18n.t("printer-hint"))
                    .clicked()
                {
                    printer_act = Some(!installed);
                }
                if ui.button(self.i18n.t("folder-open")).clicked() {
                    let _ = std::fs::create_dir_all(&inbox);
                    let _ = std::process::Command::new("explorer").arg(&inbox).spawn();
                }
            });
            if let Some(install) = printer_act {
                match send::printer_setup(&inbox, install) {
                    Ok(()) => self.share.printer_ok = None, // re-check on the next frame
                    Err(e) => {
                        self.error = Some((
                            self.i18n
                                .ta("send-error", &[("error", FluentValue::from(e))]),
                            ui.input(|i| i.time),
                        ))
                    }
                }
            }
            row(ui, &self.i18n.t("settings-data-location"), &mut |ui| {
                if !mode.is_empty() {
                    ui.label(
                        egui::RichText::new(&mode)
                            .font(theme::font::num())
                            .color(p.text2),
                    );
                }
                super::path_label(ui, &loc, theme::font::num(), p.text2);
            });
        });
        ui.add_space(space::L);
        self.features_ui(ui);
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-capture"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let mut o = self.cap.capture_opts.clone();
            let after = self.features.after_capture;
            for (key, val) in [
                ("opt-auto-save", &mut o.auto_save),
                ("opt-clipboard", &mut o.copy_to_clipboard),
                ("opt-cursor", &mut o.include_cursor),
                ("opt-open-editor", &mut o.open_editor),
                ("opt-pin-after", &mut o.pin_after),
                ("opt-ocr-copy", &mut o.ocr_copy),
                ("opt-qr-after", &mut o.qr_after),
            ] {
                if !after && matches!(key, "opt-pin-after" | "opt-ocr-copy" | "opt-qr-after") {
                    continue;
                }
                row(ui, &self.i18n.t(key), &mut |ui| {
                    widgets::toggle(ui, &p, &anim, val);
                });
            }
            ui.label(
                egui::RichText::new(self.i18n.t("opt-after-note"))
                    .small()
                    .color(p.text3),
            );
            self.cap.capture_opts = o;
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-hotkeys"), |ui| {
            use crate::hotkeys::HotAction;
            ui.set_width(ui.available_width().min(760.0));
            for a in HotAction::ALL {
                if (a == HotAction::Compact && !self.features.compact_bar)
                    || (a == HotAction::ColorPick && !self.features.color_picker)
                {
                    continue;
                }
                let current = a.get(&self.hotkey_cfg).clone();
                let status = self.hotkeys.as_ref().and_then(|h| h.status_of(a));
                let mut edit = false;
                row(ui, &self.i18n.t(a.label_key()), &mut |ui| {
                    match &current {
                        Some(k) => {
                            chip(ui, &p, &k.label(), p.text);
                        }
                        None => {
                            chip(ui, &p, &self.i18n.t("hotkey-off"), p.text3);
                        }
                    }
                    match status {
                        Some(true) => {
                            chip(ui, &p, "OK", p.accent);
                        }
                        Some(false) => {
                            chip(ui, &p, &self.i18n.t("hotkey-taken"), p.danger)
                                .on_hover_text(self.i18n.t("hotkey-taken-tip"));
                        }
                        None => {}
                    }
                    edit = button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Ghost,
                        None,
                        &self.i18n.t("hotkey-change"),
                        true,
                    )
                    .clicked();
                });
                if edit {
                    self.hk_edit = Some((
                        a,
                        current.clone().unwrap_or_else(|| {
                            phosframe_config::Hotkey::new(true, false, true, "Print")
                        }),
                    ));
                }
                let hk_name = self.i18n.t(a.label_key());
                let mut close = None;
                if let Some((ea, k)) = &mut self.hk_edit
                    && *ea == a
                {
                    ui.horizontal(|ui| {
                        ui.add_space(308.0);
                        ui.checkbox(&mut k.ctrl, "Ctrl");
                        ui.checkbox(&mut k.alt, "Alt");
                        ui.checkbox(&mut k.shift, "Shift");
                        ui.checkbox(&mut k.win, "Win");
                        let r = egui::ComboBox::from_id_salt(("hk-key", a as u8))
                            .selected_text(k.key.clone())
                            .width(90.0)
                            .show_ui(ui, |ui| {
                                for name in phosframe_config::KEY_NAMES {
                                    ui.selectable_value(&mut k.key, (*name).to_owned(), *name);
                                }
                            });
                        widgets::name(&r.response, &hk_name);
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(308.0);
                        let valid = k.is_valid();
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Primary,
                            None,
                            &self.i18n.t("hotkey-apply"),
                            valid,
                        )
                        .clicked()
                        {
                            close = Some(Some(k.clone()));
                        }
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            None,
                            &self.i18n.t("hotkey-disable"),
                            true,
                        )
                        .clicked()
                        {
                            close = Some(None);
                        }
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Ghost,
                            None,
                            &self.i18n.t("capture-cancel"),
                            true,
                        )
                        .clicked()
                        {
                            self.hk_edit_cancel = true;
                        }
                        if !valid {
                            ui.label(
                                egui::RichText::new(self.i18n.t("hotkey-invalid"))
                                    .small()
                                    .color(p.warning),
                            );
                        }
                    });
                }
                if let Some(v) = close {
                    *a.get_mut(&mut self.hotkey_cfg) = v;
                    self.hk_edit = None;
                }
                if self.hk_edit_cancel {
                    self.hk_edit = None;
                    self.hk_edit_cancel = false;
                }
            }
        });
        ui.add_space(space::L);
        ascii_frame(ui, &p, &self.i18n.t("settings-privacy"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            ui.label(
                egui::RichText::new(self.i18n.t("settings-privacy-text"))
                    .color(p.accent_dim)
                    .font(theme::font::num()),
            );
        });
    }
}
