//! Image editor page.

use super::*;

/// Editor tools in their toolbar groups: select · draw · text · effects.
const TOOL_GROUPS: [&[Tool]; 4] = [
    &[Tool::Select, Tool::SmartMove, Tool::Crop, Tool::Pipette],
    &[
        Tool::Arrow,
        Tool::Line,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Pen,
        Tool::Curve,
        Tool::Eraser,
        Tool::Ruler,
    ],
    &[Tool::Text, Tool::Callout, Tool::Step, Tool::Stamp],
    &[
        Tool::Highlight,
        Tool::Magnify,
        Tool::Pixelate,
        Tool::Blur,
        Tool::Redact,
    ],
];

/// Tools in the "…" menu when `Features::editor_more_menu` is on.
const RARE_TOOLS: [Tool; 7] = [
    Tool::SmartMove,
    Tool::Pipette,
    Tool::Curve,
    Tool::Eraser,
    Tool::Ruler,
    Tool::Stamp,
    Tool::Magnify,
];

impl App {
    pub(super) fn page_editor(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        if let Some(d) = &mut self.doc {
            if d.ocr_lang != self.ocr_lang {
                d.ocr_lang = self.ocr_lang.clone();
            }
            d.qr_enabled = self.features.qr;
            d.beautify_enabled = self.features.beautify;
            d.ruler_enabled = self.features.ruler;
            d.drawing_enabled = self.features.drawing_tools;
            if !d.drawing_enabled {
                d.step_style = 0;
                if matches!(d.tool, Tool::Pen | Tool::Eraser | Tool::Curve) {
                    d.tool = Tool::Select;
                }
            }
            if !d.ruler_enabled && d.tool == Tool::Ruler {
                d.tool = Tool::Select;
            }
        }
        if let Some(i) = self.steps.editing
            && self.doc.is_some()
        {
            let mut apply = false;
            ui.horizontal(|ui| {
                chip(
                    ui,
                    &p,
                    &format!("{} {}", self.i18n.t("steps-step"), i + 1),
                    p.warning,
                );
                ui.label(egui::RichText::new(self.i18n.t("steps-editing")).color(p.text2));
                apply = button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Primary,
                    Some(Icon::Steps),
                    &self.i18n.t("steps-apply-edit"),
                    true,
                )
                .clicked();
            });
            ui.add_space(space::S);
            if apply {
                let ctx = ui.ctx().clone();
                self.steps_apply_edit(&ctx);
                return;
            }
        }
        let Some(doc) = self.doc.as_mut() else {
            // the same empty state as the Library, Viewer and Video pages
            ui.add_space((ui.available_height() * 0.5 - 150.0).max(space::L));
            let act = widgets::empty_state_actions(
                ui,
                &p,
                &anim,
                Icon::Editor,
                &self.i18n.t("editor-empty-title"),
                &self.i18n.t("editor-empty-hint"),
                &[
                    (
                        BtnKind::Primary,
                        Icon::Region,
                        &self.i18n.t("capture-region"),
                    ),
                    (BtnKind::Secondary, Icon::Open, &self.i18n.t("editor-open")),
                ],
            );
            let ctx = ui.ctx().clone();
            match act {
                Some(0) => self.start_capture(&ctx, CapMode::Region),
                Some(_) => self.open_file_dialog(&ctx),
                None => {}
            }
            return;
        };
        doc.handle_shortcuts(ui.ctx(), &self.i18n);
        let mut open_clicked = false;
        let mut send_act: Option<send::SendAct> = None;
        let mut pin_req: Option<Arc<RgbaImage>> = None;
        if self.share.send_targets.office.get().is_none() && !self.share.send_lookup_started {
            self.share.send_lookup_started = true;
            send::start_lookup(self.share.send_targets.clone());
        }
        let targets = self.share.send_targets.clone();
        let hwnd = self.hwnd;
        // toolbar
        egui::Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(radius::L))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // narrow window (1366×768 at 125 %): the file / share actions get their own row
                    let two_rows = ui.available_width() < 1100.0;
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // tools in groups (select · draw · text · effects); the rarely used ones in "…"
                    let more_menu = self.features.editor_more_menu;
                    let mut more: Vec<Tool> = vec![];
                    for (gi, group) in TOOL_GROUPS.iter().enumerate() {
                        if gi > 0 {
                            ui.add_space(2.0);
                            ui.separator();
                            ui.add_space(2.0);
                        }
                        for &t in *group {
                            if !doc.tool_enabled(t) {
                                continue;
                            }
                            if more_menu && RARE_TOOLS.contains(&t) {
                                more.push(t);
                                continue;
                            }
                            if icon_button(
                                ui,
                                &p,
                                &anim,
                                t.icon(),
                                doc.tool == t,
                                true,
                                &self.i18n.t(t.key()),
                                34.0,
                            )
                            .clicked()
                            {
                                doc.tool = t;
                            }
                        }
                    }
                    if !more.is_empty() {
                        // the "…" button shows the chosen rare tool while it is active
                        let active = more.iter().find(|t| **t == doc.tool).copied();
                        let r = icon_button(
                            ui,
                            &p,
                            &anim,
                            active.map(|t| t.icon()).unwrap_or(Icon::More),
                            active.is_some(),
                            true,
                            &self.i18n.t("editor-more-tools"),
                            34.0,
                        );
                        egui::Popup::menu(&r).show(|ui| {
                            for t in &more {
                                let (ir, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width().max(190.0), 28.0),
                                    Sense::click(),
                                );
                                let name = self.i18n.t(t.key());
                                resp.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::Role::MenuItem,
                                        true,
                                        doc.tool == *t,
                                        &name,
                                    )
                                });
                                if resp.hovered() || doc.tool == *t {
                                    ui.painter().rect_filled(
                                        ir,
                                        CornerRadius::same(radius::S),
                                        p.raised,
                                    );
                                }
                                let col = if doc.tool == *t { p.accent } else { p.text };
                                widgets::paint_icon(
                                    ui.painter(),
                                    Rect::from_min_size(ir.min + vec2(6.0, 6.0), vec2(16.0, 16.0)),
                                    t.icon(),
                                    col,
                                );
                                ui.painter().text(
                                    ir.min + vec2(30.0, 14.0),
                                    Align2::LEFT_CENTER,
                                    name,
                                    theme::font::body(),
                                    col,
                                );
                                if resp.clicked() {
                                    doc.tool = *t;
                                    ui.close();
                                }
                            }
                        });
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    let (cu, cr) = (doc.can_undo(), doc.can_redo());
                    if icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Undo,
                        false,
                        cu,
                        &self.i18n.t("editor-undo"),
                        34.0,
                    )
                    .clicked()
                    {
                        doc.undo();
                    }
                    if icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Redo,
                        false,
                        cr,
                        &self.i18n.t("editor-redo"),
                        34.0,
                    )
                    .clicked()
                    {
                        doc.redo();
                    }
                    if icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Trash,
                        false,
                        doc.selected.is_some(),
                        &self.i18n.t("editor-delete"),
                        34.0,
                    )
                    .clicked()
                    {
                        doc.delete_selected(&self.i18n);
                    }
                    if icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Fit,
                        false,
                        true,
                        &self.i18n.t("editor-zoom-fit"),
                        34.0,
                    )
                    .clicked()
                    {
                        doc.zoom_fit();
                    }
                    if two_rows {
                        ui.end_row();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let now = ui.input(|i| i.time);
                        // drag handle: drops the rendered picture as a PNG file into other applications
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click_and_drag());
                        let h = resp.hovered() || resp.dragged();
                        ui.painter().rect(
                            r.shrink(1.0),
                            CornerRadius::same(radius::M),
                            if h { p.raised } else { Color32::TRANSPARENT },
                            Stroke::new(
                                1.0,
                                if h {
                                    p.accent_dim
                                } else {
                                    Color32::TRANSPARENT
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        widgets::paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), vec2(17.0, 17.0)),
                            Icon::Library,
                            if h { p.text } else { p.text2 },
                        );
                        let resp = resp.on_hover_text(self.i18n.t("editor-drag"));
                        if resp.drag_started() && hwnd != 0 {
                            let path = crate::shell::drag_path(&doc.title);
                            match phosframe_doc::export::save_image(&doc.rendered(), &path)
                                .and_then(|_| crate::shell::drag_files(hwnd, &[path]))
                            {
                                Ok(()) => {}
                                Err(e) => tracing::warn!("drag: {e}"),
                            }
                        }
                        if self.features.pin
                            && icon_button(
                                ui,
                                &p,
                                &anim,
                                Icon::Pin,
                                false,
                                true,
                                &self.i18n.t("editor-pin"),
                                34.0,
                            )
                            .clicked()
                        {
                            pin_req = Some(Arc::new(doc.rendered()));
                        }
                        if icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Copy,
                            false,
                            true,
                            &self.i18n.t("editor-copy"),
                            34.0,
                        )
                        .clicked()
                        {
                            let img = doc.rendered();
                            let res = arboard::Clipboard::new().and_then(|mut c| {
                                c.set_image(arboard::ImageData {
                                    width: img.width() as usize,
                                    height: img.height() as usize,
                                    bytes: std::borrow::Cow::Borrowed(img.as_raw()),
                                })
                            });
                            let msg = match res {
                                Ok(()) => self.i18n.t("editor-copied"),
                                Err(e) => e.to_string(),
                            };
                            doc.toast = Some((msg, now));
                        }
                        if icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Export,
                            false,
                            true,
                            &self.i18n.t("editor-export"),
                            34.0,
                        )
                        .clicked()
                        {
                            let _ = std::fs::create_dir_all(&self.folders.exports);
                            let mut dlg = rfd::FileDialog::new()
                                .set_directory(&self.folders.exports)
                                .set_file_name(format!("{}.png", doc.title));
                            for (name, exts) in phosframe_doc::export::IMAGE_FORMATS {
                                dlg = dlg.add_filter(*name, exts);
                            }
                            if let Some(path) = dlg.save_file() {
                                let msg =
                                    match phosframe_doc::export::save_image(&doc.rendered(), &path)
                                    {
                                        Ok(()) => self.i18n.ta(
                                            "editor-saved",
                                            &[(
                                                "path",
                                                FluentValue::from(path.display().to_string()),
                                            )],
                                        ),
                                        Err(e) => self.i18n.ta(
                                            "editor-save-error",
                                            &[("error", FluentValue::from(e))],
                                        ),
                                    };
                                doc.toast = Some((msg, now));
                            }
                        }
                        if icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Save,
                            false,
                            true,
                            &self.i18n.t("editor-save-project"),
                            34.0,
                        )
                        .clicked()
                        {
                            let target = doc.path.clone().or_else(|| {
                                rfd::FileDialog::new()
                                    .set_directory(&self.folders.captures)
                                    .set_file_name(format!("{}.phosframe", doc.title))
                                    .add_filter("Phosframe", &["phosframe"])
                                    .save_file()
                            });
                            if let Some(path) = target {
                                let msg =
                                    match phosframe_doc::project::save(&path, &doc.to_project()) {
                                        Ok(()) => {
                                            doc.path = Some(path.clone());
                                            self.i18n.ta(
                                                "editor-saved",
                                                &[(
                                                    "path",
                                                    FluentValue::from(path.display().to_string()),
                                                )],
                                            )
                                        }
                                        Err(e) => self.i18n.ta(
                                            "editor-save-error",
                                            &[("error", FluentValue::from(e))],
                                        ),
                                    };
                                doc.toast = Some((msg, now));
                            }
                        }
                        if icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Open,
                            false,
                            true,
                            &self.i18n.t("editor-open"),
                            34.0,
                        )
                        .clicked()
                        {
                            open_clicked = true;
                        }
                        let sr = icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Share,
                            false,
                            true,
                            &self.i18n.t("send-title"),
                            34.0,
                        );
                        egui::Popup::menu(&sr).show(|ui| {
                            if let Some(a) = App::send_menu(ui, &self.i18n, &targets) {
                                send_act = Some(a);
                                ui.close();
                            }
                        });
                    });
                });
            });
        ui.add_space(space::S);
        let mut style = egui_dock::Style::from_egui(ui.style());
        style.tab_bar.bg_fill = p.panel;
        style.tab_bar.hline_color = p.border;
        style.tab_bar.corner_radius = CornerRadius::same(radius::M);
        style.tab.tab_body.bg_fill = p.panel;
        style.tab.tab_body.stroke = Stroke::new(1.0, p.border);
        style.tab.active.bg_fill = p.bg2;
        style.tab.active.text_color = p.accent;
        style.tab.focused.bg_fill = p.bg2;
        style.tab.focused.text_color = p.accent;
        style.tab.inactive.text_color = p.text2;
        style.tab.hovered.text_color = p.text;
        style.separator.color_idle = p.border;
        style.separator.color_hovered = p.accent_dim;
        style.separator.color_dragged = p.accent;
        style.overlay.selection_color = p.accent.gamma_multiply(0.25);
        style.main_surface_border_stroke = Stroke::NONE;
        let mut viewer = EdViewer {
            doc,
            styles: &mut self.styles,
            p: &p,
            anim: &anim,
            i18n: &self.i18n,
        };
        // the side panel keeps room for its three tab titles (a narrow window gives the canvas less)
        let w = ui.available_width();
        if w > 0.0
            && let Some(egui_dock::Node::Horizontal(split)) =
                self.dock.main_surface_mut().root_node_mut()
        {
            let max_frac = (1.0 - 330.0 / w).clamp(0.4, 0.85);
            if split.fraction > max_frac {
                split.fraction = max_frac;
            }
        }
        DockArea::new(&mut self.dock)
            .style(style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        if open_clicked {
            let ctx = ui.ctx().clone();
            self.open_file_dialog(&ctx);
        }
        if let Some(a) = send_act {
            let ctx = ui.ctx().clone();
            self.do_send(&ctx, a);
        }
        if let Some(img) = pin_req {
            let ctx = ui.ctx().clone();
            self.pin_image(&ctx, img);
        }
    }
}
