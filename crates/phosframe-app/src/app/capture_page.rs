//! Capture page, floating panel, scrolling capture and capture series.

use super::*;

impl App {
    /// Always-on-top quick capture bar (separate native window, same process).
    pub(super) fn floating_panel_ui(&mut self, ctx: &egui::Context) {
        let p = self.p;
        let anim = self.anim();
        let id = egui::ViewportId::from_hash_of("phosframe-panel");
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Phosframe")
            .with_inner_size([318.0, 52.0])
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false);
        if let Some(m) = self
            .monitors
            .iter()
            .find(|m| m.primary)
            .or(self.monitors.first())
        {
            let ppp = ctx.pixels_per_point();
            builder = builder.with_position([
                (m.x as f32 + m.width as f32 / 2.0) / ppp - 159.0,
                m.y as f32 / ppp + 12.0,
            ]);
        }
        let mut action: Option<&str> = None;
        let labels = [
            (Icon::Region, "capture-region", "region"),
            (Icon::Fullscreen, "capture-fullscreen", "full"),
            (Icon::Fit, "capture-repeat-last", "repeat"),
            (Icon::Window, "capture-menu", "menu"),
            (Icon::Editor, "tray-open", "open"),
            (Icon::Close, "panel-close", "close"),
        ];
        let texts: Vec<String> = labels.iter().map(|(_, k, _)| self.i18n.t(k)).collect();
        let has_last = self.cap.last_region.is_some();
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
                        .inner_margin(egui::Margin::symmetric(8, 8)),
                )
                .show(
                    &mut egui::Ui::new(
                        ctx.clone(),
                        Id::unique("panel-root"),
                        egui::UiBuilder::new().max_rect(ctx.content_rect()),
                    ),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            // drag handle
                            let (r, resp) =
                                ui.allocate_exact_size(vec2(22.0, 34.0), Sense::click_and_drag());
                            ui.painter().rect_filled(
                                Rect::from_min_size(r.min + vec2(6.0, 8.0), vec2(4.0, 18.0)),
                                CornerRadius::ZERO,
                                p.accent,
                            );
                            ui.painter().text(
                                r.center() + vec2(5.0, 0.0),
                                Align2::LEFT_CENTER,
                                "S",
                                theme::font::num(),
                                p.accent,
                            );
                            if resp.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            ui.add_space(8.0);
                            for (i, (icon, _, act)) in labels.iter().enumerate() {
                                let enabled = *act != "repeat" || has_last;
                                if icon_button(
                                    ui, &p, &anim, *icon, false, enabled, &texts[i], 34.0,
                                )
                                .clicked()
                                {
                                    action = Some(act);
                                }
                            }
                        });
                    },
                );
        });
        match action {
            Some("region") => self.start_capture(ctx, CapMode::Region),
            Some("full") => self.start_capture(ctx, CapMode::Fullscreen),
            Some("repeat") => self.start_capture(ctx, CapMode::RepeatLast),
            Some("menu") => {
                self.cap.pending_delay = Some(self.cap.delay.max(3));
                self.start_capture(ctx, CapMode::Menu);
            }
            Some("open") => self.show_window(ctx),
            Some("close") => self.floating_panel = false,
            _ => {}
        }
    }

    pub(super) fn start_scroll(&mut self, ctx: &egui::Context, region: PxRect) {
        use phosframe_capture::scroll::{self, Direction, Mode};
        // hide the overlay; the worker grabs the live screen from now on
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.flow = Flow::Scrolling {
            stop: stop.clone(),
            frames: 0,
            length: 0,
        };
        let mode = if self.opts().scroll_auto {
            Mode::Auto
        } else {
            Mode::Manual
        };
        let dir = if self.opts().scroll_horizontal {
            Direction::Horizontal
        } else {
            Direction::Vertical
        };
        tracing::info!("scrolling capture {mode:?} {dir:?} in {region:?}");
        let tx = self.startup.events_tx.clone();
        let ctx2 = ctx.clone();
        std::thread::Builder::new()
            .name("scroll-capture".into())
            .spawn(move || {
                // let the overlay disappear before the first frame
                std::thread::sleep(Duration::from_millis(250));
                let ptx = tx.clone();
                let pctx = ctx2.clone();
                let res = scroll::run(region, mode, dir, stop, move |frames, length| {
                    let _ = ptx.send(ShellEvent::ScrollProgress(frames, length));
                    pctx.request_repaint();
                });
                let _ = tx.send(ShellEvent::ScrollDone(res.map(Arc::new)));
                ctx2.request_repaint();
            })
            .ok();
    }

    pub(super) fn start_series(&mut self, ctx: &egui::Context) {
        let (full, interval, count) = self.cap.series_cfg;
        let mode = if full || self.cap.last_region.is_none() {
            CapMode::Fullscreen
        } else {
            CapMode::RepeatLast
        };
        self.cap.series = Some(Series {
            mode,
            interval: Duration::from_secs(interval.max(1) as u64),
            remaining: (count > 0).then_some(count),
            next: Instant::now() + Duration::from_millis(600),
            taken: 0,
        });
        // keep out of the pictures for the whole series
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        tracing::info!("series started: {mode:?} every {interval}s, count {count}");
    }

    pub(super) fn tick_series(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.cap.series else {
            return;
        };
        let now = Instant::now();
        if now < s.next {
            ctx.request_repaint_after(s.next - now);
            return;
        }
        if !matches!(self.flow, Flow::Idle) {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let mode = s.mode;
        s.taken += 1;
        s.next = now + s.interval;
        let finished = match &mut s.remaining {
            Some(r) => {
                *r = r.saturating_sub(1);
                *r == 0
            }
            None => false,
        };
        let mut o = self.cap.capture_opts.clone();
        o.auto_save = true;
        o.open_editor = false;
        o.copy_to_clipboard = false;
        self.cap.active_opts = Some(o);
        self.start_capture(ctx, mode);
        if finished {
            tracing::info!("series finished");
            self.cap.series = None;
        } else {
            ctx.request_repaint_after(
                self.cap
                    .series
                    .as_ref()
                    .map(|s| s.interval)
                    .unwrap_or_default(),
            );
        }
    }

    pub(super) fn page_capture(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        if self.recovery_offer {
            let mut act = 0;
            ascii_frame(ui, &p, &self.i18n.t("recovery-title"), |ui| {
                ui.set_width(ui.available_width());
                ui.label(self.i18n.t("recovery-text"));
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Primary,
                        Some(Icon::Open),
                        &self.i18n.t("recovery-open"),
                        true,
                    )
                    .clicked()
                    {
                        act = 1;
                    }
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Ghost,
                        None,
                        &self.i18n.t("recovery-discard"),
                        true,
                    )
                    .clicked()
                    {
                        act = 2;
                    }
                });
            });
            if act > 0 {
                self.recovery_offer = false;
                let f = self.recovery_file();
                if act == 1 {
                    let keep = f.with_extension("restored.phosframe");
                    let _ = std::fs::rename(&f, &keep);
                    self.open_path(&ctx, &keep);
                    if let Some(d) = &mut self.doc {
                        d.path = None; // "save project" asks for a real location
                    }
                } else {
                    self.clear_recovery();
                }
            }
            ui.add_space(space::M);
        }
        // hero logo
        let cell = 5.0;
        let size = widgets::logo_size(cell);
        let (r, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), size.y + 12.0), Sense::hover());
        widgets::paint_logo(
            ui.painter(),
            r.min + vec2(0.0, 4.0),
            cell,
            &p,
            1.0,
            self.glow,
        );
        ui.add_space(space::S);
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t("capture-title"),
            Some(&self.i18n.t("capture-subtitle")),
        );

        let cards: [(Icon, &str, &str, Option<&str>); 6] = [
            (Icon::Region, "capture-region", "capture-region-desc", None),
            (
                Icon::Fullscreen,
                "capture-fullscreen",
                "capture-fullscreen-desc",
                None,
            ),
            (Icon::Window, "capture-window", "capture-window-desc", None),
            (
                Icon::Scroll,
                "capture-scrolling",
                "capture-scrolling-desc",
                None,
            ),
            (Icon::Video, "capture-video", "capture-video-desc", None),
            (Icon::Steps, "capture-steps", "capture-steps-desc", None),
        ];
        let cols = if ui.available_width() > 900.0 { 3 } else { 2 };
        let gap = space::M;
        let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let mut clicked = None;
        for row in cards.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (icon, title, desc, ms) in row {
                    let enabled = ms.is_none();
                    let (r, resp) = ui.allocate_exact_size(
                        vec2(w, 104.0),
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let name = self.i18n.t(title);
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name)
                    });
                    widgets::focus_ring(ui, &resp, &p);
                    let h = anim.t(&ctx, resp.id, resp.hovered() && enabled, 0.15);
                    let rr = r.translate(vec2(0.0, -2.0 * h));
                    let painter = ui.painter();
                    if h > 0.0 && self.glow {
                        widgets::glow_rect(painter, rr, radius::L, p.glow, h);
                    }
                    painter.rect(
                        rr,
                        CornerRadius::same(radius::L),
                        lerp_color(p.panel, p.raised, h),
                        Stroke::new(1.0, lerp_color(p.border, p.accent.gamma_multiply(0.7), h)),
                        StrokeKind::Inside,
                    );
                    let ic = Rect::from_min_size(rr.min + vec2(18.0, 18.0), vec2(36.0, 36.0));
                    painter.rect(
                        ic,
                        CornerRadius::same(radius::M),
                        p.bg2,
                        Stroke::new(1.0, p.border),
                        StrokeKind::Inside,
                    );
                    widgets::paint_icon(
                        painter,
                        ic.shrink(8.0),
                        *icon,
                        if enabled {
                            lerp_color(p.accent_dim, p.accent, h.max(0.4))
                        } else {
                            p.text3
                        },
                    );
                    painter.text(
                        rr.min + vec2(68.0, 22.0),
                        Align2::LEFT_TOP,
                        self.i18n.t(title),
                        bold(15.0),
                        if enabled { p.text } else { p.text2 },
                    );
                    painter.text(
                        rr.min + vec2(68.0, 46.0),
                        Align2::LEFT_TOP,
                        self.i18n.t(desc),
                        theme::font::small(),
                        p.text2,
                    );
                    if let Some(m) = ms {
                        let g =
                            painter.layout_no_wrap(m.to_string(), theme::font::label(), p.warning);
                        let cr = Rect::from_min_size(
                            rr.right_top() + vec2(-g.size().x - 26.0, 14.0),
                            g.size() + vec2(12.0, 5.0),
                        );
                        painter.rect(
                            cr,
                            CornerRadius::same(3),
                            p.warning.gamma_multiply(0.08),
                            Stroke::new(1.0, p.warning.gamma_multiply(0.4)),
                            StrokeKind::Inside,
                        );
                        painter.galley(cr.min + vec2(6.0, 2.5), g, p.warning);
                    } else {
                        painter.text(
                            rr.right_bottom() - vec2(16.0, 14.0),
                            Align2::RIGHT_BOTTOM,
                            "▶",
                            theme::font::label(),
                            lerp_color(p.text3, p.accent, h),
                        );
                    }
                    let resp = if let Some(m) = ms {
                        resp.on_hover_text(
                            self.i18n
                                .ta("not-in-prototype", &[("milestone", FluentValue::from(*m))]),
                        )
                    } else {
                        resp
                    };
                    if resp.clicked() {
                        clicked = Some(*title);
                    }
                }
            });
            ui.add_space(gap);
        }
        match clicked {
            Some("capture-region") => self.start_capture(&ctx, CapMode::Region),
            Some("capture-scrolling") => self.start_capture(&ctx, CapMode::Scroll),
            Some("capture-fullscreen") => self.start_capture(&ctx, CapMode::Fullscreen),
            Some("capture-window") => {
                self.windows = capture::windows();
            }
            Some("capture-video") => self.go(&ctx, Page::Video),
            Some("capture-steps") => self.steps_start(&ctx),
            _ => {}
        }

        // quick tools: clipboard, colour picker (+ history)
        ui.add_space(space::S);
        let anim = self.anim();
        let mut quick: Option<&str> = None;
        let mut copy_color: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            if self.features.open_clipboard
                && button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Secondary,
                    Some(Icon::Copy),
                    &self.i18n.t("open-clipboard"),
                    true,
                )
                .on_hover_text("Ctrl+V")
                .clicked()
            {
                quick = Some("clip");
            }
            if self.features.color_picker {
                let hk = self
                    .hotkey_cfg
                    .color_pick
                    .as_ref()
                    .map(|k| format!(" ({})", k.label()))
                    .unwrap_or_default();
                if button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Secondary,
                    Some(Icon::Pipette),
                    &format!("{}{hk}", self.i18n.t("color-pick")),
                    true,
                )
                .clicked()
                {
                    quick = Some("pick");
                }
                for c in self.features.color_history.iter().take(10) {
                    let col = u32::from_str_radix(c.trim_start_matches('#'), 16)
                        .map(phosframe_ui::theme::hex)
                        .unwrap_or(Color32::GRAY);
                    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                    ui.painter().rect(
                        r.shrink(2.0),
                        CornerRadius::same(3),
                        col,
                        Stroke::new(1.0, p.border_strong),
                        StrokeKind::Inside,
                    );
                    if resp
                        .on_hover_text(format!(
                            "{c} · {} · {} – {}",
                            phosframe_config::format_color(c, "rgb"),
                            phosframe_config::format_color(c, "hsl"),
                            self.i18n.t("color-copy")
                        ))
                        .clicked()
                    {
                        copy_color = Some(c.clone());
                    }
                }
            }
        });
        match quick {
            Some("clip") => {
                if !self.open_clipboard(&ctx) {
                    self.note = Some((self.i18n.t("combine-no-image"), ctx.input(|i| i.time)));
                }
            }
            Some("pick") => self.start_capture(&ctx, CapMode::ColorPick),
            _ => {}
        }
        if let Some(c) = copy_color {
            self.color_picked(&ctx, c);
        }

        ui.add_space(space::S);
        let mut menu_clicked = false;
        ui.columns(2, |cols| {
            ascii_frame(
                &mut cols[0],
                &p,
                &self.i18n.t("capture-options-title"),
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(self.i18n.t("capture-group-timing"))
                            .font(theme::font::label())
                            .color(p.text3),
                    );
                    ui.horizontal(|ui| {
                        widgets::paint_icon(
                            ui.painter(),
                            Rect::from_min_size(ui.cursor().min + vec2(0.0, 7.0), vec2(16.0, 16.0)),
                            Icon::Timer,
                            p.text2,
                        );
                        ui.add_space(24.0);
                        for d in [0u32, 3, 5, 10] {
                            let label = if d == 0 {
                                self.i18n.t("capture-delay-none")
                            } else {
                                format!("{d} s")
                            };
                            if ui
                                .add(egui::Button::selectable(
                                    self.cap.delay == d,
                                    egui::RichText::new(label).font(theme::font::body()),
                                ))
                                .clicked()
                            {
                                self.cap.delay = d;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Ghost,
                            Some(Icon::Window),
                            &self.i18n.t("capture-menu"),
                            true,
                        )
                        .on_hover_text(self.i18n.t("capture-menu-tip"))
                        .clicked()
                        {
                            self.cap.pending_delay = Some(self.cap.delay.max(3));
                            menu_clicked = true;
                        }
                    });
                    ui.add_space(space::M);
                    ui.label(
                        egui::RichText::new(self.i18n.t("capture-group-area"))
                            .font(theme::font::label())
                            .color(p.text3),
                    );
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(self.i18n.t("capture-size")).color(p.text2));
                        let mut fixed = self.cap.capture_opts.fixed_size.is_some();
                        if ui
                            .add(egui::Button::selectable(
                                !fixed,
                                egui::RichText::new(self.i18n.t("capture-size-free"))
                                    .font(theme::font::body()),
                            ))
                            .clicked()
                        {
                            fixed = false;
                        }
                        if ui
                            .add(egui::Button::selectable(
                                fixed,
                                egui::RichText::new(self.i18n.t("capture-size-fixed"))
                                    .font(theme::font::body()),
                            ))
                            .clicked()
                        {
                            fixed = true;
                        }
                        let mut wh = self.cap.capture_opts.fixed_size.unwrap_or([1280, 720]);
                        if fixed {
                            let r = ui.add(
                                egui::DragValue::new(&mut wh[0])
                                    .range(8..=16384)
                                    .suffix(" px"),
                            );
                            phosframe_ui::widgets::name(&r, &self.i18n.t("a11y-width"));
                            ui.label("×");
                            let r = ui.add(
                                egui::DragValue::new(&mut wh[1])
                                    .range(8..=16384)
                                    .suffix(" px"),
                            );
                            phosframe_ui::widgets::name(&r, &self.i18n.t("a11y-height"));
                        }
                        self.cap.capture_opts.fixed_size = fixed.then_some(wh);
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(self.i18n.t("capture-scrolling")).color(p.text2),
                        );
                        let o = &mut self.cap.capture_opts;
                        ui.selectable_value(&mut o.scroll_auto, true, self.i18n.t("scroll-auto"));
                        ui.selectable_value(
                            &mut o.scroll_auto,
                            false,
                            self.i18n.t("scroll-manual"),
                        );
                        ui.separator();
                        ui.selectable_value(
                            &mut o.scroll_horizontal,
                            false,
                            self.i18n.t("scroll-vertical"),
                        );
                        ui.selectable_value(
                            &mut o.scroll_horizontal,
                            true,
                            self.i18n.t("scroll-horizontal"),
                        );
                    });
                },
            );
            ascii_frame(
                &mut cols[1],
                &p,
                &self.i18n.t("capture-windows-title"),
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Ghost,
                            None,
                            &self.i18n.t("capture-windows-refresh"),
                            true,
                        )
                        .clicked()
                        {
                            self.windows = capture::windows();
                        }
                    });
                    egui::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| {
                            let mut pick = None;
                            for w in &self.windows {
                                let text = format!(
                                    "{}  ·  {}×{}",
                                    truncate(&w.title, 48),
                                    w.width,
                                    w.height
                                );
                                let r = ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(text).font(theme::font::body()),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(&w.app);
                                if r.clicked() {
                                    pick = Some(w.id);
                                }
                            }
                            if let Some(id) = pick {
                                self.start_capture(&ctx, CapMode::Window(id));
                            }
                        });
                    ui.add_space(space::S);
                    ui.label(
                        egui::RichText::new(self.i18n.t("capture-monitors"))
                            .color(p.text2)
                            .small(),
                    );
                    for m in &self.monitors {
                        ui.horizontal(|ui| {
                            widgets::paint_icon(
                                ui.painter(),
                                Rect::from_min_size(
                                    ui.cursor().min + vec2(0.0, 1.0),
                                    vec2(14.0, 14.0),
                                ),
                                Icon::Monitor,
                                if m.primary { p.accent } else { p.text2 },
                            );
                            ui.add_space(20.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  {}×{}  @{:.0}%  [{},{}]",
                                    m.name,
                                    m.width,
                                    m.height,
                                    m.scale * 100.0,
                                    m.x,
                                    m.y
                                ))
                                .font(theme::font::num())
                                .color(p.text),
                            );
                        });
                    }
                },
            );
        });
        if menu_clicked {
            self.start_capture(&ctx, CapMode::Menu);
        }
        ui.add_space(space::L);
        ui.columns(2, |cols| {
            ascii_frame(&mut cols[0], &p, &self.i18n.t("presets-title"), |ui| {
                ui.set_width(ui.available_width());
                let mut run = None;
                let mut del = None;
                for (i, pr) in self.cap.presets.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            Some(Icon::Capture),
                            &pr.name,
                            true,
                        )
                        .clicked()
                        {
                            run = Some(i);
                        }
                        chip(ui, &p, &self.i18n.t(preset_mode_key(pr.mode)), p.text2);
                        if pr.delay_s > 0 {
                            chip(ui, &p, &format!("{} s", pr.delay_s), p.text2);
                        }
                        if let Some(k) = &pr.hotkey {
                            let taken = self.hotkeys.as_ref().and_then(|h| h.status_of_preset(i))
                                == Some(false);
                            chip(
                                ui,
                                &p,
                                &k.label(),
                                if taken { p.danger } else { p.accent_dim },
                            );
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.i18n.t("hotkey-change")).small(),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.cap.preset_edit = if self.cap.preset_edit == Some(i) {
                                None
                            } else {
                                Some(i)
                            };
                        }
                        if widgets::icon_button(
                            ui,
                            &p,
                            &anim,
                            Icon::Trash,
                            false,
                            true,
                            &self.i18n.t("preset-delete"),
                            22.0,
                        )
                        .clicked()
                        {
                            del = Some(i);
                        }
                    });
                    if self.cap.preset_edit == Some(i) {
                        ui.add_space(4.0);
                    }
                }
                if let Some(i) = self.cap.preset_edit.filter(|i| *i < self.cap.presets.len()) {
                    let pr = &mut self.cap.presets[i];
                    egui::Frame::new()
                        .fill(p.bg2)
                        .corner_radius(CornerRadius::same(radius::M))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(self.i18n.t("preset-name"));
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut pr.name).desired_width(180.0),
                                );
                                phosframe_ui::widgets::name(&r, &self.i18n.t("preset-name"));
                            });
                            ui.horizontal(|ui| {
                                for m in [
                                    PresetMode::Region,
                                    PresetMode::Fullscreen,
                                    PresetMode::Window,
                                    PresetMode::RepeatLast,
                                    PresetMode::Menu,
                                ] {
                                    ui.selectable_value(
                                        &mut pr.mode,
                                        m,
                                        self.i18n.t(preset_mode_key(m)),
                                    );
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(self.i18n.t("capture-delay"));
                                let r = ui.add(
                                    egui::DragValue::new(&mut pr.delay_s)
                                        .range(0..=60)
                                        .suffix(" s"),
                                );
                                phosframe_ui::widgets::name(&r, &self.i18n.t("capture-delay"));
                            });
                            ui.checkbox(&mut pr.options.auto_save, self.i18n.t("opt-auto-save"));
                            ui.checkbox(
                                &mut pr.options.copy_to_clipboard,
                                self.i18n.t("opt-clipboard"),
                            );
                            ui.checkbox(&mut pr.options.include_cursor, self.i18n.t("opt-cursor"));
                            ui.checkbox(
                                &mut pr.options.open_editor,
                                self.i18n.t("opt-open-editor"),
                            );
                            ui.horizontal(|ui| {
                                let mut has = pr.hotkey.is_some();
                                ui.checkbox(&mut has, self.i18n.t("settings-hotkeys"));
                                if has {
                                    let k = pr.hotkey.get_or_insert_with(|| {
                                        phosframe_config::Hotkey::new(true, true, false, "F9")
                                    });
                                    ui.checkbox(&mut k.ctrl, "Ctrl");
                                    ui.checkbox(&mut k.alt, "Alt");
                                    ui.checkbox(&mut k.shift, "Shift");
                                    let r = egui::ComboBox::from_id_salt(("preset-key", i))
                                        .selected_text(k.key.clone())
                                        .width(80.0)
                                        .show_ui(ui, |ui| {
                                            for name in phosframe_config::KEY_NAMES {
                                                ui.selectable_value(
                                                    &mut k.key,
                                                    (*name).to_owned(),
                                                    *name,
                                                );
                                            }
                                        });
                                    phosframe_ui::widgets::name(
                                        &r.response,
                                        &self.i18n.t("a11y-hotkey-key"),
                                    );
                                    if !k.is_valid() {
                                        ui.label(
                                            egui::RichText::new(self.i18n.t("hotkey-invalid"))
                                                .small()
                                                .color(p.warning),
                                        );
                                    }
                                } else {
                                    pr.hotkey = None;
                                }
                            });
                        });
                }
                if let Some(i) = del {
                    self.cap.presets.remove(i);
                    self.cap.preset_edit = None;
                }
                ui.add_space(6.0);
                if button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Ghost,
                    None,
                    &self.i18n.t("preset-new"),
                    true,
                )
                .clicked()
                {
                    let n = self.cap.presets.len() + 1;
                    self.cap.presets.push(Preset {
                        name: format!("{} {n}", self.i18n.t("preset-default-name")),
                        options: self.cap.capture_opts.clone(),
                        delay_s: self.cap.delay,
                        ..Preset::default()
                    });
                    self.cap.preset_edit = Some(self.cap.presets.len() - 1);
                }
                if let Some(i) = run {
                    self.run_preset(&ctx, i);
                }
            });
            ascii_frame(&mut cols[1], &p, &self.i18n.t("series-title"), |ui| {
                ui.set_width(ui.available_width());
                let (full, interval, count) = &mut self.cap.series_cfg;
                ui.horizontal(|ui| {
                    ui.selectable_value(full, true, self.i18n.t("capture-fullscreen"));
                    ui.add_enabled_ui(self.cap.last_region.is_some(), |ui| {
                        ui.selectable_value(full, false, self.i18n.t("capture-repeat-last"));
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(self.i18n.t("series-interval"));
                    let r = ui.add(egui::DragValue::new(interval).range(1..=3600).suffix(" s"));
                    phosframe_ui::widgets::name(&r, &self.i18n.t("series-interval"));
                    ui.label(self.i18n.t("series-count"));
                    let r = ui.add(egui::DragValue::new(count).range(0..=10000));
                    phosframe_ui::widgets::name(&r, &self.i18n.t("series-count"));
                    ui.label(
                        egui::RichText::new(self.i18n.t("series-count-hint"))
                            .small()
                            .color(p.text3),
                    );
                });
                ui.label(
                    egui::RichText::new(self.i18n.t("series-note"))
                        .small()
                        .color(p.text2),
                );
                ui.add_space(6.0);
                match self.cap.series.as_ref().map(|s| (s.taken, s.remaining)) {
                    Some((taken, remaining)) => {
                        let left = remaining
                            .map(|r| r.to_string())
                            .unwrap_or_else(|| "∞".into());
                        ui.horizontal(|ui| {
                            chip(ui, &p, &format!("REC ● {taken} / {left}"), p.danger);
                            if button(
                                ui,
                                &p,
                                &anim,
                                BtnKind::Secondary,
                                None,
                                &self.i18n.t("series-stop"),
                                true,
                            )
                            .clicked()
                            {
                                self.cap.series = None;
                            }
                        });
                    }
                    None => {
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Primary,
                            Some(Icon::Timer),
                            &self.i18n.t("series-start"),
                            true,
                        )
                        .clicked()
                        {
                            self.start_series(&ctx);
                        }
                    }
                }
            });
        });
    }
}
