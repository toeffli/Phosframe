//! Window chrome: resize borders, title bar, sidebar, status bar, boot animation.

use super::*;

impl App {
    pub(super) fn resize_borders(&self, ctx: &egui::Context) {
        let (maximized, fullscreen) = ctx.input(|i| {
            (
                i.viewport().maximized.unwrap_or(false),
                i.viewport().fullscreen.unwrap_or(false),
            )
        });
        if maximized || fullscreen {
            return;
        }
        let r = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let m = 6.0;
        let (l, rt, t, b) = (
            pos.x - r.left() < m,
            r.right() - pos.x < m,
            pos.y - r.top() < m,
            r.bottom() - pos.y < m,
        );
        use egui::{CursorIcon as C, ResizeDirection as D};
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNwSe)),
            (_, true, true, _) => Some((D::NorthEast, C::ResizeNeSw)),
            (true, _, _, true) => Some((D::SouthWest, C::ResizeNeSw)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeNwSe)),
            (true, ..) => Some((D::West, C::ResizeHorizontal)),
            (_, true, ..) => Some((D::East, C::ResizeHorizontal)),
            (_, _, true, _) => Some((D::North, C::ResizeVertical)),
            (_, _, _, true) => Some((D::South, C::ResizeVertical)),
            _ => None,
        };
        if let Some((d, c)) = dir {
            ctx.set_cursor_icon(c);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
    }

    pub(super) fn title_bar(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let mut compact = false;
        let rect = ui.max_rect();
        // not focusable: Tab starts on the navigation, not on an invisible drag area
        let bar = ui.interact(
            rect,
            Id::unique("titlebar-drag"),
            Sense::CLICK | Sense::DRAG,
        );
        // the window buttons and the language switch stay out of the Tab order too
        // (Alt+F4, Win+Up/Down and the Settings page cover them)
        widgets::set_no_focus(ui, true);
        if bar.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if bar.double_clicked() {
            let m = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!m));
        }
        let painter = ui.painter();
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, p.border),
        );
        // wordmark
        let x = rect.left() + 16.0;
        let cy = rect.center().y;
        let blink = self.blink_on(ui.ctx());
        painter.rect_filled(
            Rect::from_min_size(pos2(x, cy - 8.0), vec2(4.0, 16.0)),
            CornerRadius::ZERO,
            p.accent,
        );
        widgets::glow_text(
            painter,
            pos2(x + 12.0, cy),
            Align2::LEFT_CENTER,
            "Phosframe",
            mono(14.0),
            p.accent,
            if self.glow { 1.0 } else { 0.0 },
        );
        let after = x
            + 12.0
            + painter
                .layout_no_wrap("Phosframe".into(), mono(14.0), p.accent)
                .size()
                .x
            + 3.0;
        if blink {
            painter.rect_filled(
                Rect::from_min_size(pos2(after, cy - 7.0), vec2(8.0, 14.0)),
                CornerRadius::ZERO,
                p.accent.gamma_multiply(0.8),
            );
        }
        painter.text(
            pos2(after + 22.0, cy),
            Align2::LEFT_CENTER,
            self.i18n.t("app-tagline"),
            theme::font::small(),
            p.text3,
        );

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(8.0, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(
                    ui,
                    &p,
                    &anim,
                    Icon::Close,
                    false,
                    true,
                    &self.i18n.t("win-close"),
                    32.0,
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.request_close(&ctx);
                }
                if icon_button(
                    ui,
                    &p,
                    &anim,
                    Icon::Maximize,
                    false,
                    true,
                    &self.i18n.t("win-maximize"),
                    32.0,
                )
                .clicked()
                {
                    let m = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!m));
                }
                if self.features.compact_bar
                    && icon_button(
                        ui,
                        &p,
                        &anim,
                        Icon::Bar,
                        false,
                        true,
                        &self.i18n.t("bar-toggle"),
                        32.0,
                    )
                    .clicked()
                {
                    compact = true;
                }
                if icon_button(
                    ui,
                    &p,
                    &anim,
                    Icon::Minimize,
                    false,
                    true,
                    &self.i18n.t("win-minimize"),
                    32.0,
                )
                .clicked()
                {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                ui.add_space(14.0);
                for l in Lang::ALL.iter().rev() {
                    let on = self.i18n.lang == *l;
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(34.0, 24.0), widgets::click_sense(ui));
                    resp.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, on, l.native_name())
                    });
                    widgets::focus_ring(ui, &resp, &p);
                    let h = anim.t(ui.ctx(), resp.id, resp.hovered() || on, 0.12);
                    let painter = ui.painter();
                    painter.rect(
                        r,
                        CornerRadius::same(radius::S),
                        lerp_color(
                            Color32::TRANSPARENT,
                            p.accent.gamma_multiply(0.14),
                            if on { 1.0 } else { h * 0.5 },
                        ),
                        Stroke::new(
                            1.0,
                            if on {
                                p.accent.gamma_multiply(0.6)
                            } else {
                                Color32::TRANSPARENT
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        l.code().to_uppercase(),
                        theme::font::num(),
                        if on {
                            p.accent
                        } else {
                            lerp_color(p.text3, p.text, h)
                        },
                    );
                    if resp.on_hover_text(l.native_name()).clicked() {
                        self.i18n.lang = *l;
                    }
                }
                if super::dev_mode() {
                    ui.add_space(10.0);
                    chip(ui, &p, &self.i18n.t("prototype-badge"), p.warning);
                }
            },
        );
        widgets::set_no_focus(ui, false);
        if compact {
            let ctx = ui.ctx().clone();
            self.enter_compact(&ctx);
        }
    }

    pub(super) fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        ui.add_space(space::L);
        let mut item_rects: Vec<(Page, Rect)> = vec![];
        let section = |ui: &mut Ui, label: &str| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("// {label}"))
                    .font(theme::font::label())
                    .color(p.text3),
            );
            ui.add_space(2.0);
        };
        section(ui, &self.i18n.t("nav-section-workspace"));
        let viewer_on = self.features.image_viewer;
        for pg in Page::MAIN
            .into_iter()
            .chain([Page::Settings, Page::Design])
            .filter(|pg| *pg != Page::Viewer || viewer_on)
            .filter(|pg| *pg != Page::Design || super::dev_mode())
        {
            if pg == Page::Settings {
                ui.add_space(space::M);
                section(ui, &self.i18n.t("nav-section-system"));
            }
            let (r, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            let on = self.page == pg;
            let name = self.i18n.t(pg.key());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &name));
            widgets::focus_ring(ui, &resp, &p);
            let h = anim.t(&ctx, resp.id, resp.hovered(), 0.12);
            let painter = ui.painter();
            painter.rect_filled(
                r,
                CornerRadius::same(radius::M),
                lerp_color(Color32::TRANSPARENT, p.bg2, if on { 1.0 } else { h }),
            );
            let col = if on {
                p.accent
            } else {
                lerp_color(p.text2, p.text, h)
            };
            widgets::paint_icon(
                painter,
                Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(18.0, 18.0)),
                pg.icon(),
                col,
            );
            let text = self.i18n.t(pg.key());
            if on && self.glow {
                widgets::glow_text(
                    painter,
                    pos2(r.left() + 44.0, r.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    theme::font::body(),
                    col,
                    0.7,
                );
            } else {
                painter.text(
                    pos2(r.left() + 44.0, r.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    theme::font::body(),
                    col,
                );
            }
            if pg == Page::Editor
                && let Some(d) = &self.doc
            {
                painter.text(
                    pos2(r.right() - 10.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{}", d.objs.len()),
                    theme::font::label(),
                    p.text3,
                );
            }
            if pg == Page::Library && !self.library.lib_ui.results.is_empty() {
                painter.text(
                    pos2(r.right() - 10.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{}", self.library.lib_ui.results.len()),
                    theme::font::label(),
                    p.text3,
                );
            }
            if resp.clicked() {
                self.go(&ctx, pg);
            }
            item_rects.push((pg, r));
        }
        // sliding active indicator
        if let Some((_, r)) = item_rects.iter().find(|(pg, _)| *pg == self.page) {
            let y = if self.anim_on {
                ctx.animate_value_with_time(Id::unique("nav-ind"), r.center().y, 0.2)
            } else {
                r.center().y
            };
            let ind = Rect::from_center_size(pos2(r.left() + 1.5, y), vec2(3.0, 20.0));
            let painter = ui.painter();
            if self.glow {
                widgets::glow_rect(painter, ind, 2, p.glow, 1.2);
            }
            painter.rect_filled(ind, CornerRadius::same(2), p.accent);
        }
        // footer: version
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(space::M);
            ui.label(
                egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .font(theme::font::label())
                    .color(p.text3),
            );
            // "offline · no telemetry" is in the status bar (and in Settings → Privacy)
        });
    }

    pub(super) fn status_bar(&self, ui: &mut Ui, cpu_ms: f32) {
        let p = self.p;
        let r = ui.max_rect();
        let painter = ui.painter();
        painter.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, p.border));
        let cy = r.center().y;
        let mut x = r.left() + 14.0;
        let mut seg = |text: String, col: Color32| {
            let g = painter.layout_no_wrap(text, theme::font::label(), col);
            let w = g.size().x;
            painter.galley(pos2(x, cy - g.size().y / 2.0), g, col);
            x += w + 22.0;
        };
        let state = match &self.flow {
            Flow::Idle => self.i18n.t("status-ready"),
            _ => self.i18n.t("status-capturing"),
        };
        seg(format!("● {state}"), p.accent);
        if let Some(m) = self
            .monitors
            .iter()
            .find(|m| m.primary)
            .or(self.monitors.first())
        {
            seg(
                format!(
                    "MON {} · {}×{} @{:.0}%",
                    self.monitors.len(),
                    m.width,
                    m.height,
                    m.scale * 100.0
                ),
                p.text2,
            );
        }
        if self.page == Page::Viewer {
            // the viewer's own state, not the editor's document
            let v = &self.viewer;
            let mut s = self.i18n.t("viewer-status");
            if !v.list.is_empty() {
                s += &format!(" · {} / {}", v.idx + 1, v.list.len());
            }
            if v.has_picture() {
                let zoom = v.zoom().unwrap_or(self.viewer_fit_scale);
                s += &format!(" · {:.0} %", zoom * 100.0);
            }
            seg(s, p.text2);
        } else if let Some(d) = &self.doc {
            seg(
                format!(
                    "{} · {}",
                    d.title,
                    self.i18n.ta(
                        "status-objects",
                        &[("count", FluentValue::from(d.objs.len()))]
                    )
                ),
                p.text2,
            );
        }
        seg(
            if super::dev_mode() {
                format!(
                    "{} · UI {:.1} ms",
                    self.i18n.lang.code().to_uppercase(),
                    cpu_ms
                )
            } else {
                self.i18n.lang.code().to_uppercase()
            },
            p.text3,
        );
        let off = painter.text(
            pos2(r.right() - 14.0, cy),
            Align2::RIGHT_CENTER,
            self.i18n.t("status-offline"),
            theme::font::label(),
            p.accent_dim,
        );
        if self.page == Page::Viewer {
            // the main keys, where there is room for them
            let g = painter.layout_no_wrap(
                self.i18n.t("viewer-status-hints"),
                theme::font::label(),
                p.text3,
            );
            let left = off.left() - 22.0 - g.size().x;
            if left > x {
                painter.galley(pos2(left, cy - g.size().y / 2.0), g, p.text3);
            }
        }
    }

    pub(super) fn boot_overlay(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let t0 = *self.boot_t0.get_or_insert(now);
        let t = (now - t0) as f32;
        let total = 2.1;
        if !self.anim_on
            || t > total
            || ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape))
        {
            self.boot_t0 = Some(-1000.0);
            return;
        }
        let p = self.p;
        let fade = if t > total - 0.45 {
            (total - t) / 0.45
        } else {
            1.0
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("boot"),
        ));
        let r = ctx.content_rect();
        painter.rect_filled(r, CornerRadius::ZERO, p.bg.gamma_multiply(fade));
        let cell = (r.width() / 90.0).clamp(6.0, 11.0);
        let size = widgets::logo_size(cell);
        let origin = r.center() - size * 0.5 - vec2(0.0, 30.0);
        let reveal = (t / 1.1).min(1.0);
        let pal = Palette {
            accent: p.accent.gamma_multiply(fade),
            accent_dim: p.accent_dim.gamma_multiply(fade),
            glow: p.glow.gamma_multiply(fade),
            ..p
        };
        widgets::paint_logo(&painter, origin, cell, &pal, reveal, self.glow);
        let y = origin.y + size.y + 28.0;
        if t > 0.9 {
            let a = ((t - 0.9) / 0.3).min(1.0) * fade;
            painter.text(
                pos2(r.center().x, y),
                Align2::CENTER_TOP,
                self.i18n.t("app-tagline"),
                sans(14.0),
                p.text2.gamma_multiply(a),
            );
            // loading bar in block characters
            let bar_w = 280.0;
            let prog = ((t - 0.9) / 0.9).clamp(0.0, 1.0);
            let br = Rect::from_center_size(pos2(r.center().x, y + 44.0), vec2(bar_w, 6.0));
            painter.rect_filled(br, CornerRadius::same(1), p.bg2.gamma_multiply(fade));
            let fill = Rect::from_min_size(br.min, vec2(bar_w * prog, 6.0));
            widgets::glow_rect(&painter, fill, 1, p.glow.gamma_multiply(fade), 1.0);
            painter.rect_filled(fill, CornerRadius::same(1), p.accent.gamma_multiply(fade));
            painter.text(
                pos2(r.center().x, y + 62.0),
                Align2::CENTER_TOP,
                format!(
                    "INIT GPU · I18N {} · CAPTURE   {:>3.0}%",
                    self.i18n.lang.code().to_uppercase(),
                    prog * 100.0
                ),
                theme::font::label(),
                p.text3.gamma_multiply(a),
            );
        }
        ctx.request_repaint();
    }

    // ------------------------------------------------------------ pages
}
