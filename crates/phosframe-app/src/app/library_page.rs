//! Library page: searchable, filterable catalogue of captures (SQLite + FTS5, OCR text included).

use super::*;
use phosframe_library::{Item, Query};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct LibUi {
    pub search: String,
    pub kind: Option<String>,
    pub app: Option<String>,
    /// 0 = all, 1 = 24 h, 2 = 7 days, 3 = 30 days
    pub range: u8,
    pub favorites: bool,
    pub collection: Option<i64>,
    pub selected: BTreeSet<i64>,
    pub tag_edit: Option<(i64, String)>,
    pub new_collection: String,
    pub results: Vec<Item>,
    pub apps: Vec<String>,
    pub collections: Vec<(i64, String, usize)>,
    pub dirty: bool,
    pub last_query: String,
    pub status: Option<String>,
}

pub(super) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Unix seconds → local "YYYY-MM-DD HH:MM".
pub(super) fn fmt_time(secs: i64) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let t = (secs as u64 + 11_644_473_600) * 10_000_000;
    let ft = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: plain conversions on owned structs.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err()
        {
            return String::new();
        }
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
    )
}

impl App {
    pub(super) fn lib_refresh(&mut self) {
        let Some(lib) = &self.library.lib else { return };
        let from = match self.library.lib_ui.range {
            1 => Some(now_secs() - 86_400),
            2 => Some(now_secs() - 7 * 86_400),
            3 => Some(now_secs() - 30 * 86_400),
            _ => None,
        };
        let q = Query {
            text: self.library.lib_ui.search.clone(),
            kind: self.library.lib_ui.kind.clone(),
            app: self.library.lib_ui.app.clone(),
            from,
            to: None,
            favorites_only: self.library.lib_ui.favorites,
            tag: None,
            collection: self.library.lib_ui.collection,
            limit: 2000,
        };
        match lib.search(&q) {
            Ok(v) => self.library.lib_ui.results = v,
            Err(e) => tracing::error!("library search: {e}"),
        }
        self.library.lib_ui.apps = lib.apps().unwrap_or_default();
        self.library.lib_ui.collections = lib.collections().unwrap_or_default();
        self.library.lib_ui.dirty = false;
    }

    fn lib_thumb(&mut self, ctx: &egui::Context, it: &Item) -> Option<TextureHandle> {
        let frame = ctx.cumulative_frame_nr();
        if let Some((t, used)) = self.library.lib_tex.get_mut(&it.id) {
            *used = frame;
            return Some(t.clone());
        }
        if self.library.lib_decode_budget == 0 {
            ctx.request_repaint(); // the rest in the next frames
            return None;
        }
        self.library.lib_decode_budget -= 1;
        let bytes = if it.thumb.is_empty() {
            self.library.lib.as_ref()?.thumb(it.id).ok()?
        } else {
            it.thumb.clone()
        };
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        let t = phosframe_editor::load_texture(
            ctx,
            &format!("lib-{}", it.id),
            &img,
            egui::TextureOptions::LINEAR,
        );
        self.library.lib_tex.insert(it.id, (t.clone(), frame));
        // at most ~300 thumbnails stay on the GPU (≈ 90 MB); the least recently used go first
        const KEEP: usize = 300;
        if self.library.lib_tex.len() > KEEP + 50 {
            let mut by_age: Vec<(u64, i64)> = self
                .library
                .lib_tex
                .iter()
                .map(|(id, (_, u))| (*u, *id))
                .collect();
            by_age.sort_unstable();
            for (_, id) in by_age.into_iter().take(self.library.lib_tex.len() - KEEP) {
                self.library.lib_tex.remove(&id);
            }
        }
        Some(t)
    }

    pub(super) fn page_library(&mut self, ui: &mut Ui) {
        self.library.lib_decode_budget = 24;
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        if self.library.lib.is_none() {
            widgets::section_title(
                ui,
                &p,
                &self.i18n.t("library-title"),
                Some(&self.i18n.t("library-unavailable")),
            );
            return;
        }
        let key = format!(
            "{:?}{:?}{:?}{}{}{:?}{}",
            self.library.lib_ui.kind,
            self.library.lib_ui.app,
            self.library.lib_ui.collection,
            self.library.lib_ui.range,
            self.library.lib_ui.favorites,
            self.library.lib_ui.search,
            self.library.lib_ui.results.len()
        );
        if self.library.lib_ui.dirty || self.library.lib_ui.last_query.is_empty() {
            self.lib_refresh();
            self.library.lib_ui.last_query = key;
        }
        let count = self.library.lib_ui.results.len();
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t("library-title"),
            Some(
                &self
                    .i18n
                    .ta("library-count", &[("count", FluentValue::from(count))]),
            ),
        );

        // ---- filter bar
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            widgets::paint_icon(
                ui.painter(),
                Rect::from_min_size(ui.cursor().min + vec2(0.0, 7.0), vec2(16.0, 16.0)),
                Icon::Search,
                p.text2,
            );
            ui.add_space(24.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.library.lib_ui.search)
                    .hint_text(self.i18n.t("library-search"))
                    .desired_width((ui.available_width() - 620.0).clamp(160.0, 300.0)),
            );
            ui.painter().rect_stroke(
                r.rect,
                radius::S,
                Stroke::new(1.0, if r.has_focus() { p.accent } else { p.text2 }),
                StrokeKind::Inside,
            );
            phosframe_ui::widgets::name(&r, &self.i18n.t("library-search"));
            changed |= r.changed();
            let kinds = [
                (None, "library-all"),
                (Some("capture-region"), "capture-region"),
                (Some("capture-fullscreen"), "capture-fullscreen"),
                (Some("capture-window"), "capture-window"),
                (Some("capture-scrolling"), "capture-scrolling"),
                (Some("project"), "library-projects"),
                (Some("file"), "library-files"),
            ];
            let cur = self.library.lib_ui.kind.clone();
            let r = egui::ComboBox::from_id_salt("lib-kind")
                .selected_text(
                    self.i18n.t(kinds
                        .iter()
                        .find(|(k, _)| k.map(str::to_owned) == cur)
                        .map(|(_, l)| *l)
                        .unwrap_or("library-all")),
                )
                .show_ui(ui, |ui| {
                    for (k, l) in kinds {
                        if ui
                            .selectable_label(cur.as_deref() == k, self.i18n.t(l))
                            .clicked()
                        {
                            self.library.lib_ui.kind = k.map(str::to_owned);
                            changed = true;
                        }
                    }
                });
            phosframe_ui::widgets::name(&r.response, &self.i18n.t("a11y-library-kind"));
            let apps = self.library.lib_ui.apps.clone();
            let r = egui::ComboBox::from_id_salt("lib-app")
                .selected_text(
                    self.library
                        .lib_ui
                        .app
                        .clone()
                        .map(|a| truncate(&a, 24))
                        .unwrap_or_else(|| self.i18n.t("library-all-apps")),
                )
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.library.lib_ui.app.is_none(),
                            self.i18n.t("library-all-apps"),
                        )
                        .clicked()
                    {
                        self.library.lib_ui.app = None;
                        changed = true;
                    }
                    for a in apps {
                        if ui
                            .selectable_label(
                                self.library.lib_ui.app.as_ref() == Some(&a),
                                truncate(&a, 40),
                            )
                            .clicked()
                        {
                            self.library.lib_ui.app = Some(a);
                            changed = true;
                        }
                    }
                });
            phosframe_ui::widgets::name(&r.response, &self.i18n.t("a11y-library-app"));
            for (v, k) in [
                (0u8, "library-any-time"),
                (1, "library-24h"),
                (2, "library-7d"),
                (3, "library-30d"),
            ] {
                if ui
                    .add(egui::Button::selectable(
                        self.library.lib_ui.range == v,
                        egui::RichText::new(self.i18n.t(k)).font(theme::font::body()),
                    ))
                    .clicked()
                {
                    self.library.lib_ui.range = v;
                    changed = true;
                }
            }
            if widgets::icon_button(
                ui,
                &p,
                &anim,
                Icon::Star,
                self.library.lib_ui.favorites,
                true,
                &self.i18n.t("library-favorites"),
                28.0,
            )
            .clicked()
            {
                self.library.lib_ui.favorites = !self.library.lib_ui.favorites;
                changed = true;
            }
        });
        if changed {
            self.library.lib_ui.dirty = true;
        }
        ui.add_space(space::S);

        // ---- collections column + grid
        let mut open: Option<PathBuf> = None;
        let mut actions: Vec<LibAction> = vec![];
        egui::Panel::left("lib-collections")
            .resizable(false)
            .exact_size(190.0)
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("// {}", self.i18n.t("library-collections")))
                        .font(theme::font::label())
                        .color(p.text3),
                );
                if ui
                    .add(egui::Button::selectable(
                        self.library.lib_ui.collection.is_none(),
                        self.i18n.t("library-all"),
                    ))
                    .clicked()
                {
                    self.library.lib_ui.collection = None;
                    self.library.lib_ui.dirty = true;
                }
                for (id, name, n) in self.library.lib_ui.collections.clone() {
                    let r = ui.add(egui::Button::selectable(
                        self.library.lib_ui.collection == Some(id),
                        format!("{name}  ({n})"),
                    ));
                    if r.clicked() {
                        self.library.lib_ui.collection = Some(id);
                        self.library.lib_ui.dirty = true;
                    }
                    r.context_menu(|ui| {
                        if ui
                            .button(self.i18n.t("library-delete-collection"))
                            .clicked()
                        {
                            actions.push(LibAction::DeleteCollection(id));
                            ui.close();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.library.lib_ui.new_collection)
                            .hint_text(self.i18n.t("library-new-collection"))
                            .desired_width(130.0),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("library-new-collection"));
                    let has_name = !self.library.lib_ui.new_collection.trim().is_empty();
                    if widgets::icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Plus,
                        false,
                        has_name,
                        &self.i18n.t("library-create-collection"),
                        24.0,
                    )
                    .clicked()
                        && has_name
                    {
                        actions.push(LibAction::NewCollection(std::mem::take(
                            &mut self.library.lib_ui.new_collection,
                        )));
                    }
                });
                ui.add_space(space::L);
                if !self.library.lib_ui.selected.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "// {} ({})",
                            self.i18n.t("library-selection"),
                            self.library.lib_ui.selected.len()
                        ))
                        .font(theme::font::label())
                        .color(p.text3),
                    );
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Secondary,
                        Some(Icon::Redact),
                        &self.i18n.t("batch-redact"),
                        true,
                    )
                    .on_hover_text(self.i18n.t("batch-redact-tip"))
                    .clicked()
                    {
                        actions.push(LibAction::BatchRedact);
                    }
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Secondary,
                        Some(Icon::Export),
                        &self.i18n.t("batch-export"),
                        true,
                    )
                    .clicked()
                    {
                        actions.push(LibAction::BatchExport);
                    }
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Ghost,
                        None,
                        &self.i18n.t("library-clear-selection"),
                        true,
                    )
                    .clicked()
                    {
                        self.library.lib_ui.selected.clear();
                    }
                }
                if let Some(s) = &self.library.lib_ui.status {
                    ui.add_space(space::S);
                    ui.label(egui::RichText::new(s).small().color(p.accent_dim));
                }
            });

        if self.library.lib_ui.results.is_empty() {
            let l = &self.library.lib_ui;
            let filtered = !l.search.trim().is_empty()
                || l.kind.is_some()
                || l.app.is_some()
                || l.range != 0
                || l.favorites
                || l.collection.is_some();
            let anim = self.anim();
            if filtered {
                widgets::empty_state(
                    ui,
                    &p,
                    &anim,
                    Icon::Library,
                    &self.i18n.t("library-empty-filtered-title"),
                    &self.i18n.t("library-empty-filtered"),
                    None,
                );
            } else if widgets::empty_state(
                ui,
                &p,
                &anim,
                Icon::Library,
                &self.i18n.t("library-empty-title"),
                &self.i18n.t("library-empty"),
                Some((Icon::Capture, &self.i18n.t("library-empty-action"))),
            ) {
                let ctx = ui.ctx().clone();
                self.go(&ctx, Page::Capture);
            }
        }
        let card = vec2(232.0, 206.0);
        let results = self.library.lib_ui.results.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::M, space::M);
                    for it in &results {
                        let (r, resp) = ui.allocate_exact_size(card, Sense::click_and_drag());
                        if resp.drag_started() && self.hwnd != 0 {
                            // drag the file out to Explorer, Word, Outlook, Teams…
                            let paths = if self.library.lib_ui.selected.contains(&it.id) {
                                self.selected_paths()
                            } else {
                                vec![it.path.clone()]
                            };
                            if let Err(e) = crate::shell::drag_files(self.hwnd, &paths) {
                                tracing::warn!("drag: {e}");
                            }
                        }
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let sel = self.library.lib_ui.selected.contains(&it.id);
                        let h = anim.t(&ctx, resp.id, resp.hovered() || sel, 0.14);
                        let tex = self.lib_thumb(&ctx, it);
                        let painter = ui.painter();
                        if self.glow && h > 0.0 {
                            widgets::glow_rect(painter, r, radius::L, p.glow, h);
                        }
                        painter.rect(
                            r,
                            CornerRadius::same(radius::L),
                            p.panel,
                            Stroke::new(
                                if sel { 2.0 } else { 1.0 },
                                lerp_color(p.border, p.accent, h),
                            ),
                            StrokeKind::Inside,
                        );
                        let ir =
                            Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(card.x - 16.0, 130.0));
                        painter.rect_filled(ir, CornerRadius::same(radius::M), p.canvas_bg);
                        if let Some(t) = tex {
                            let ts = t.resolution_vec2();
                            let s = (ir.width() / ts.x).min(ir.height() / ts.y);
                            painter.image(
                                t.id(),
                                Rect::from_center_size(ir.center(), ts * s),
                                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        if it.favorite {
                            // the drawn star (follows the AS/400 icon set), like the filter button
                            widgets::paint_icon(
                                painter,
                                Rect::from_min_size(
                                    ir.right_top() + vec2(-22.0, 6.0),
                                    vec2(16.0, 16.0),
                                ),
                                Icon::Star,
                                p.warning,
                            );
                        }
                        if it.ocr.as_deref().is_some_and(|t| !t.is_empty()) {
                            painter.text(
                                ir.left_top() + vec2(8.0, 6.0),
                                Align2::LEFT_TOP,
                                "OCR",
                                theme::font::label(),
                                p.accent,
                            );
                        }
                        painter.text(
                            r.min + vec2(12.0, 146.0),
                            Align2::LEFT_TOP,
                            truncate(&it.title, 28),
                            theme::font::num(),
                            p.text,
                        );
                        let sub = if it.app.is_empty() {
                            format!("{}×{}", it.width, it.height)
                        } else {
                            format!("{} · {}×{}", truncate(&it.app, 18), it.width, it.height)
                        };
                        painter.text(
                            r.min + vec2(12.0, 166.0),
                            Align2::LEFT_TOP,
                            sub,
                            sans(11.0),
                            p.text2,
                        );
                        let tags = if it.tags.is_empty() {
                            fmt_time(it.created)
                        } else {
                            format!("{} · #{}", fmt_time(it.created), it.tags.join(" #"))
                        };
                        painter.text(
                            r.min + vec2(12.0, 184.0),
                            Align2::LEFT_TOP,
                            truncate(&tags, 36),
                            sans(10.5),
                            p.text3,
                        );
                        let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                        if resp.clicked() {
                            if ctrl {
                                if !self.library.lib_ui.selected.remove(&it.id) {
                                    self.library.lib_ui.selected.insert(it.id);
                                }
                            } else {
                                open = Some(it.path.clone());
                            }
                        }
                        let resp = resp.on_hover_text(it.path.display().to_string());
                        resp.context_menu(|ui| {
                            if ui.button(self.i18n.t("editor-open")).clicked() {
                                open = Some(it.path.clone());
                                ui.close();
                            }
                            let fav = if it.favorite {
                                "library-unfavorite"
                            } else {
                                "library-favorite"
                            };
                            if ui.button(self.i18n.t(fav)).clicked() {
                                actions.push(LibAction::Favorite(it.id, !it.favorite));
                                ui.close();
                            }
                            if ui.button(self.i18n.t("library-tags")).clicked() {
                                self.library.lib_ui.tag_edit = Some((it.id, it.tags.join(", ")));
                                ui.close();
                            }
                            if !self.library.lib_ui.collections.is_empty() {
                                ui.menu_button(self.i18n.t("library-add-to-collection"), |ui| {
                                    for (cid, name, _) in &self.library.lib_ui.collections {
                                        if ui.button(name).clicked() {
                                            actions.push(LibAction::AddToCollection(it.id, *cid));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if let Some(c) = self.library.lib_ui.collection
                                && ui
                                    .button(self.i18n.t("library-remove-from-collection"))
                                    .clicked()
                            {
                                actions.push(LibAction::RemoveFromCollection(it.id, c));
                                ui.close();
                            }
                            if let Some(t) = it.ocr.as_ref().filter(|t| !t.is_empty())
                                && ui.button(self.i18n.t("library-copy-text")).clicked()
                            {
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    let _ = cb.set_text(t.clone());
                                }
                                ui.close();
                            }
                            if ui.button(self.i18n.t("library-show-in-folder")).clicked() {
                                let _ = std::process::Command::new("explorer.exe")
                                    .arg(format!("/select,{}", it.path.display()))
                                    .spawn();
                                ui.close();
                            }
                            if ui
                                .button(self.i18n.t("library-remove"))
                                .on_hover_text(self.i18n.t("library-remove-tip"))
                                .clicked()
                            {
                                actions.push(LibAction::Remove(it.id));
                                ui.close();
                            }
                        });
                    }
                });
            });

        // tag editor popup
        let mut close_tags = false;
        if let Some((id, text)) = &mut self.library.lib_ui.tag_edit {
            egui::Window::new(self.i18n.t("library-tags"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(&ctx, |ui| {
                    ui.label(
                        egui::RichText::new(self.i18n.t("library-tags-hint"))
                            .small()
                            .color(p.text2),
                    );
                    let r = ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
                    phosframe_ui::widgets::name(&r, &self.i18n.t("library-tags-hint"));
                    ui.horizontal(|ui| {
                        if ui.button(self.i18n.t("hotkey-apply")).clicked() {
                            actions.push(LibAction::Tags(
                                *id,
                                text.split(',').map(|s| s.trim().to_owned()).collect(),
                            ));
                            close_tags = true;
                        }
                        if ui.button(self.i18n.t("capture-cancel")).clicked() {
                            close_tags = true;
                        }
                    });
                });
        }
        if close_tags {
            self.library.lib_ui.tag_edit = None;
        }

        for a in actions {
            self.lib_action(&ctx, a);
        }
        if let Some(path) = open {
            self.open_path(&ctx, &path);
        }
    }

    fn lib_action(&mut self, ctx: &egui::Context, a: LibAction) {
        let Some(lib) = &self.library.lib else { return };
        let res = match a {
            LibAction::Favorite(id, f) => lib.set_favorite(id, f),
            LibAction::Tags(id, t) => lib.set_tags(id, &t),
            LibAction::AddToCollection(id, c) => lib.add_to_collection(id, c),
            LibAction::RemoveFromCollection(id, c) => lib.remove_from_collection(id, c),
            LibAction::NewCollection(name) => lib.create_collection(&name).map(|_| ()),
            LibAction::DeleteCollection(id) => {
                if self.library.lib_ui.collection == Some(id) {
                    self.library.lib_ui.collection = None;
                }
                lib.delete_collection(id)
            }
            LibAction::Remove(id) => {
                self.library.lib_tex.remove(&id);
                self.library.lib_ui.selected.remove(&id);
                lib.remove(id)
            }
            LibAction::BatchRedact => {
                self.batch_redact(ctx);
                Ok(())
            }
            LibAction::BatchExport => {
                self.batch_export(ctx);
                Ok(())
            }
        };
        if let Err(e) = res {
            tracing::error!("library action: {e}");
        }
        self.library.lib_ui.dirty = true;
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        self.library
            .lib_ui
            .results
            .iter()
            .filter(|i| self.library.lib_ui.selected.contains(&i.id))
            .map(|i| i.path.clone())
            .collect()
    }

    /// OCR + rules on every selected picture; writes `<name>_redacted.png` into the export folder (originals untouched).
    pub(super) fn batch_redact(&mut self, ctx: &egui::Context) {
        let paths = self.selected_paths();
        let out_dir = self.folders.exports.clone();
        let lang = self.i18n.lang.code().to_owned();
        let choice = self.ocr_lang.clone();
        let tx = self.startup.events_tx.clone();
        let ctx = ctx.clone();
        self.library.lib_ui.status = Some(self.i18n.t("batch-running"));
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&out_dir);
            let mut done = 0;
            let mut found = 0;
            for p in &paths {
                let r = (|| -> Result<usize, String> {
                    let img = crate::libworker::load_for_ocr(p)?;
                    let ocr = phosframe_vision::ocr::recognize_best(&img, &choice, &lang)?;
                    let hits = phosframe_vision::sensitive::find(
                        &ocr,
                        &phosframe_vision::sensitive::Rule::BUILTIN,
                        &[],
                    );
                    tracing::info!(
                        "redact {}: ocr {:?} → {:?}",
                        p.display(),
                        ocr.text(),
                        hits.iter()
                            .map(|h| (h.rule, h.text.as_str()))
                            .collect::<Vec<_>>()
                    );
                    let objs: Vec<phosframe_doc::Obj> =
                        hits.iter().map(|h| redact_obj(h.bbox)).collect();
                    let out = phosframe_doc::render::render(&img, &objs);
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    phosframe_doc::export::save_image(
                        &out,
                        &out_dir.join(format!("{stem}_redacted.png")),
                    )?;
                    Ok(hits.len())
                })();
                match r {
                    Ok(n) => {
                        done += 1;
                        found += n;
                    }
                    Err(e) => tracing::error!("batch redact {}: {e}", p.display()),
                }
            }
            let _ = tx.send(ShellEvent::BatchDone {
                files: done,
                findings: found,
                dir: out_dir,
            });
            ctx.request_repaint();
        });
    }

    /// Renders the selected items (annotations included) to PNG in the export folder.
    fn batch_export(&mut self, ctx: &egui::Context) {
        let paths = self.selected_paths();
        let Some(out_dir) = rfd::FileDialog::new()
            .set_directory(&self.folders.exports)
            .pick_folder()
        else {
            return;
        };
        let tx = self.startup.events_tx.clone();
        let ctx = ctx.clone();
        self.library.lib_ui.status = Some(self.i18n.t("batch-running"));
        std::thread::spawn(move || {
            let mut done = 0;
            for p in &paths {
                let stem = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let r = crate::libworker::load_for_ocr(p).and_then(|img| {
                    phosframe_doc::export::save_image(&img, &out_dir.join(format!("{stem}.png")))
                });
                match r {
                    Ok(()) => done += 1,
                    Err(e) => tracing::error!("batch export {}: {e}", p.display()),
                }
            }
            let _ = tx.send(ShellEvent::BatchDone {
                files: done,
                findings: 0,
                dir: out_dir,
            });
            ctx.request_repaint();
        });
    }
}

pub(super) fn redact_obj(b: phosframe_vision::BBox) -> phosframe_doc::Obj {
    // 2 px margin so anti-aliased glyph edges are covered too
    let r = Rect::from_min_size(pos2(b.x - 2.0, b.y - 2.0), vec2(b.w + 4.0, b.h + 4.0));
    phosframe_doc::Obj {
        kind: phosframe_doc::Kind::Redact(r),
        color: Color32::BLACK,
        width: 1.0,
        group: None,
    }
}

pub(super) enum LibAction {
    Favorite(i64, bool),
    Tags(i64, Vec<String>),
    AddToCollection(i64, i64),
    RemoveFromCollection(i64, i64),
    NewCollection(String),
    DeleteCollection(i64),
    Remove(i64),
    BatchRedact,
    BatchExport,
}
