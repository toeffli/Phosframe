//! Pin to screen (borderless, always-on-top picture windows) and the quick panel after a capture
//! (floating thumbnail: copy · save · edit · pin · drag out into another program).

use super::*;

/// Window title of a pinned picture's menu (also kept out of captures).
const PIN_MENU_WINDOW: &str = "Phosframe pin menu";

pub(super) struct Pin {
    pub id: u64,
    pub img: Arc<RgbaImage>,
    tex: Option<TextureHandle>,
    pub scale: f32,
    pub opacity: f32,
    pos: Option<Pos2>,
    close: bool,
    /// Click-through: mouse clicks go to the window below (while Ctrl+Shift is not held).
    pub through: bool,
    /// The pass-through state last sent to the window.
    through_sent: Option<bool>,
}

/// Ctrl+Shift held anywhere: click-through pins can be grabbed again meanwhile.
fn grab_keys_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    // SAFETY: no preconditions.
    unsafe {
        (GetAsyncKeyState(0x11) as u16 & 0x8000 != 0)
            && (GetAsyncKeyState(0x10) as u16 & 0x8000 != 0)
    }
}

pub(super) struct Quick {
    pub img: Arc<RgbaImage>,
    tex: Option<TextureHandle>,
    pub since: Instant,
    pub title: String,
}

impl Quick {
    pub fn new(img: Arc<RgbaImage>, title: String) -> Self {
        Self {
            img,
            tex: None,
            since: Instant::now(),
            title,
        }
    }
}

fn tex(ctx: &egui::Context, name: &str, img: &RgbaImage) -> TextureHandle {
    phosframe_editor::load_texture(ctx, name, img, egui::TextureOptions::LINEAR)
}

impl App {
    /// Pins a picture to the screen (near the pointer).
    pub(super) fn pin_image(&mut self, ctx: &egui::Context, img: Arc<RgbaImage>) {
        if !self.features.pin {
            return;
        }
        self.pin_seq += 1;
        let ppp = ctx.pixels_per_point();
        // The isolated placement probe can exercise corners without moving the user's mouse.
        let (cx, cy) = std::env::var("PHOSFRAME_PIN_AT")
            .ok()
            .and_then(|s| {
                let (x, y) = s.split_once(',')?;
                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .unwrap_or_else(capture::cursor_pos);
        // fit large pictures into ~60 % of the screen
        let at = pos2(cx as f32, cy as f32) / ppp;
        let area = popup::work_area(at, ppp)
            .unwrap_or_else(|| Rect::from_min_size(at, vec2(900.0, 900.0)));
        let image_size = vec2(img.width() as f32, img.height() as f32) / ppp;
        let scale = (0.6 * area.width() / image_size.x)
            .min(0.6 * area.height() / image_size.y)
            .min(1.0);
        let pos = popup::menu_pos(
            Rect::from_min_size(at, egui::Vec2::ZERO),
            image_size * scale,
            area,
            false,
        );
        self.pins.push(Pin {
            id: self.pin_seq,
            img,
            tex: None,
            scale,
            opacity: 1.0,
            pos: Some(pos),
            close: false,
            through: false,
            through_sent: None,
        });
        test_log(&format!("pinned {}", self.pins.len()));
    }

    /// Every frame: one window per pinned picture.
    pub(super) fn pins_ui(&mut self, ctx: &egui::Context) {
        if self.pins.is_empty() {
            return;
        }
        let p = self.p;
        let ppp = ctx.pixels_per_point();
        let labels = (
            self.i18n.t("pin-copy"),
            self.i18n.t("pin-save"),
            self.i18n.t("pin-edit"),
            self.i18n.t("pin-close"),
            self.i18n.t("pin-close-all"),
            self.i18n.t("pin-opacity"),
            self.i18n.t("pin-hint"),
            self.i18n.t("pin-click-through"),
            self.i18n.t("pin-menu-title"),
        );
        let can_through = self.features.pin_click_through;
        let grab = grab_keys_down();
        if can_through && self.pins.iter().any(|p| p.through) {
            // watch Ctrl+Shift while a pin lets clicks through
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut edit: Option<Arc<RgbaImage>> = None;
        let mut close_all = false;
        let mut open_menu: Option<(u64, Rect)> = None;
        for pin in &mut self.pins {
            if pin.tex.is_none() {
                pin.tex = Some(tex(ctx, &format!("pin-{}", pin.id), &pin.img));
            }
            let size = vec2(pin.img.width() as f32, pin.img.height() as f32) / ppp * pin.scale;
            if let Some(p0) = pin.pos {
                test_log(&format!(
                    "pin rect {:.0},{:.0},{:.0},{:.0}",
                    p0.x * ppp,
                    p0.y * ppp,
                    size.x * ppp,
                    size.y * ppp
                ));
            }
            let mut builder = egui::ViewportBuilder::default()
                .with_title(format!("Phosframe pin {}", pin.id))
                .with_inner_size(size)
                .with_decorations(false)
                .with_resizable(false)
                .with_transparent(true)
                .with_always_on_top()
                .with_taskbar(false);
            if let Some(pos) = pin.pos {
                builder = builder.with_visible(false);
                builder = builder.with_position(pos);
            }
            let tid = pin.tex.as_ref().map(|t| t.id());
            let want_through = can_through && pin.through && !grab;
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of(("pin", pin.id)),
                builder,
                |vctx, _| {
                    if let Some(pos) = pin.pos
                        && popup::place_hidden(&format!("Phosframe pin {}", pin.id), pos, size, ppp)
                    {
                        pin.pos = None;
                        vctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    }
                    if pin.through_sent != Some(want_through) {
                        vctx.send_viewport_cmd(ViewportCommand::MousePassthrough(want_through));
                        pin.through_sent = Some(want_through);
                        test_log(&format!("pin {} click-through {want_through}", pin.id));
                    }
                    let full = vctx.content_rect();
                    let ui = egui::Ui::new(
                        vctx.clone(),
                        Id::unique(("pin-ui", pin.id)),
                        egui::UiBuilder::new().max_rect(full),
                    );
                    let resp = ui.interact(
                        full,
                        Id::unique(("pin-area", pin.id)),
                        Sense::click_and_drag(),
                    );
                    if let Some(t) = tid {
                        ui.painter().image(
                            t,
                            full,
                            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                            Color32::WHITE.gamma_multiply(pin.opacity),
                        );
                    }
                    // click-through pins get a warning-coloured frame
                    ui.painter().rect_stroke(
                        full,
                        CornerRadius::ZERO,
                        if pin.through && can_through {
                            Stroke::new(2.0, p.warning)
                        } else {
                            Stroke::new(1.0, p.accent.gamma_multiply(0.7))
                        },
                        StrokeKind::Inside,
                    );
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    // wheel: zoom · Ctrl+wheel: opacity · double click / Esc: close
                    let (wheel, ctrl) = vctx.input(|i| (i.smooth_scroll_delta.y, i.modifiers.ctrl));
                    if resp.hovered() && wheel != 0.0 {
                        if ctrl {
                            pin.opacity = (pin.opacity + wheel.signum() * 0.1).clamp(0.2, 1.0);
                        } else {
                            let f = if wheel > 0.0 { 1.1 } else { 1.0 / 1.1 };
                            pin.scale = (pin.scale * f).clamp(0.1, 8.0);
                            let new = vec2(pin.img.width() as f32, pin.img.height() as f32) / ppp
                                * pin.scale;
                            vctx.send_viewport_cmd(ViewportCommand::InnerSize(new));
                        }
                    }
                    if resp.double_clicked() || vctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        pin.close = true;
                    }
                    // right click: the menu opens at the pointer in a window of its own (a small
                    // pin would cut an egui popup off)
                    let resp = resp.on_hover_text(&labels.6);
                    if resp.secondary_clicked()
                        && let Some(q) = resp.interact_pointer_pos()
                    {
                        let o = vctx
                            .input(|i| i.viewport().inner_rect.map(|r| r.min))
                            .unwrap_or(Pos2::ZERO);
                        open_menu = Some((
                            pin.id,
                            Rect::from_min_size(o + q.to_vec2(), egui::Vec2::ZERO),
                        ));
                    }
                    if vctx.input(|i| i.viewport().close_requested()) {
                        pin.close = true;
                    }
                },
            );
        }
        // scripted check (PHOSFRAME_AUTOCAPTURE=pin-through): which window gets a click at the pin's centre
        if self
            .script
            .pin_probe_at
            .is_some_and(|t| Instant::now() >= t)
            && let Some(pin) = self.pins.last()
        {
            self.script.pin_probe_at = None;
            let vid = egui::ViewportId::from_hash_of(("pin", pin.id));
            let rect = ctx.input_for(vid, |i| i.viewport().outer_rect);
            let title = rect.map(|r| {
                use windows::Win32::Foundation::POINT;
                use windows::Win32::UI::WindowsAndMessaging::{
                    GA_ROOT, GetAncestor, GetWindowTextW, WindowFromPoint,
                };
                let c = r.center();
                let pt = POINT {
                    x: (c.x * ppp) as i32,
                    y: (c.y * ppp) as i32,
                };
                let mut buf = [0u16; 256];
                // SAFETY: plain Win32 queries into a local buffer.
                let n =
                    unsafe { GetWindowTextW(GetAncestor(WindowFromPoint(pt), GA_ROOT), &mut buf) };
                String::from_utf16_lossy(&buf[..n.max(0) as usize])
            });
            test_log(&format!(
                "pin probe: window under the pin = {:?}",
                title.unwrap_or_default()
            ));
            self.script.auto_exit_at = Some(Instant::now() + Duration::from_millis(300));
        }
        // scripted check (PHOSFRAME_AUTOCAPTURE=pin-menu)
        if let Some((stage, t)) = self.script.pin_menu_at
            && Instant::now() >= t
            && let Some(pin) = self.pins.last()
        {
            ctx.request_repaint();
            let vid = egui::ViewportId::from_hash_of(("pin", pin.id));
            let pin_rect = ctx.input_for(vid, |i| i.viewport().outer_rect);
            if stage == 0 {
                if let Some(r) = pin_rect {
                    open_menu = Some((pin.id, Rect::from_min_size(r.center(), egui::Vec2::ZERO)));
                }
                self.script.pin_menu_at = Some((1, Instant::now() + Duration::from_millis(1200)));
            } else {
                let mvid = egui::ViewportId::from_hash_of(PIN_MENU_WINDOW);
                let menu = ctx.input_for(mvid, |i| i.viewport().outer_rect);
                let screens = popup::screens(&self.monitors, ppp);
                test_log(&format!(
                    "pin menu demo: pin={:?} open={} on_screen={} size={:?}",
                    pin_rect.map(|r| (r.width().round(), r.height().round())),
                    self.pin_menu.is_some(),
                    menu.is_some_and(|r| screens.iter().any(|s| s.expand(1.0).contains_rect(r))),
                    menu.map(|r| (r.width().round(), r.height().round()))
                ));
                self.script.pin_menu_at = None;
                self.pin_menu = None;
                self.script.auto_exit_at = Some(Instant::now() + Duration::from_millis(300));
            }
        } else if self.script.pin_menu_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some((id, anchor)) = open_menu {
            self.pin_menu = Some((id, popup::PopupState::new(anchor)));
            test_log(&format!("pin menu {id}"));
        }
        if let Some((id, mut st)) = self.pin_menu.take()
            && let Some(pin) = self.pins.iter_mut().find(|p| p.id == id)
        {
            let mut items = vec![
                popup::MenuItem::Button {
                    action: "copy",
                    text: &labels.0,
                    selected: false,
                },
                popup::MenuItem::Button {
                    action: "save",
                    text: &labels.1,
                    selected: false,
                },
                popup::MenuItem::Button {
                    action: "edit",
                    text: &labels.2,
                    selected: false,
                },
            ];
            if can_through {
                items.push(popup::MenuItem::Toggle {
                    text: &labels.7,
                    on: &mut pin.through,
                });
            }
            items.push(popup::MenuItem::Separator);
            items.push(popup::MenuItem::Slider {
                text: &labels.5,
                value: &mut pin.opacity,
                range: 0.2..=1.0,
            });
            items.push(popup::MenuItem::Separator);
            items.push(popup::MenuItem::Button {
                action: "close",
                text: &labels.3,
                selected: false,
            });
            items.push(popup::MenuItem::Button {
                action: "close-all",
                text: &labels.4,
                selected: false,
            });
            let owner = egui::ViewportId::from_hash_of(("pin", id));
            let owner_ppp = ctx.input_for(owner, |i| i.pixels_per_point());
            let screens: Vec<_> = popup::work_area(st.anchor.center(), owner_ppp)
                .into_iter()
                .collect();
            let out = popup::menu_window(
                ctx,
                &p,
                PIN_MENU_WINDOW,
                &mut st,
                &labels.8,
                &mut items,
                false,
                &screens,
                owner,
                owner_ppp,
            );
            drop(items);
            match out.picked {
                Some("copy") => {
                    let img = &pin.img;
                    if let Ok(mut c) = arboard::Clipboard::new() {
                        let _ = c.set_image(arboard::ImageData {
                            width: img.width() as usize,
                            height: img.height() as usize,
                            bytes: std::borrow::Cow::Borrowed(img.as_raw()),
                        });
                    }
                }
                Some("save") => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PNG", &["png"])
                        .set_file_name("Phosframe_pin.png")
                        .save_file()
                    {
                        let _ = pin.img.save(path);
                    }
                }
                Some("edit") => {
                    edit = Some(pin.img.clone());
                    pin.close = true;
                }
                Some("close") => pin.close = true,
                Some("close-all") => close_all = true,
                _ => {}
            }
            if out.picked.is_none() && !out.close && !pin.close {
                self.pin_menu = Some((id, st));
            }
        }
        if close_all {
            self.pins.clear();
        }
        self.pins.retain(|p| !p.close);
        if let Some(img) = edit {
            let title = format!("Phosframe_pin_{}", local_stamp());
            self.doc = Some(Doc::new(ctx, title, img, self.i18n.t("history-initial")));
            self.show_window(ctx);
            self.go(ctx, Page::Editor);
        }
    }

    /// The floating thumbnail after a capture (bottom right of the primary monitor).
    pub(super) fn quick_ui(&mut self, ctx: &egui::Context) {
        let p = self.p;
        let anim = self.anim();
        let t_close = self.i18n.t("win-close");
        let Some(q) = &mut self.quick else { return };
        if q.tex.is_none() {
            q.tex = Some(tex(ctx, "quick-thumb", &q.img));
        }
        let ppp = ctx.pixels_per_point();
        let (w, h) = (280.0f32, 236.0f32);
        let mon = self
            .monitors
            .iter()
            .find(|m| m.primary)
            .or(self.monitors.first());
        let pos = mon
            .map(|m| {
                pos2(
                    (m.x + m.width as i32) as f32 / ppp - w - 18.0,
                    (m.y + m.height as i32) as f32 / ppp - h - 64.0,
                )
            })
            .unwrap_or(pos2(40.0, 40.0));
        let tid = q.tex.as_ref().map(|t| t.id());
        let size = vec2(q.img.width() as f32, q.img.height() as f32);
        test_log(&format!(
            "quick rect {:.0},{:.0},{:.0},{:.0}",
            pos.x * ppp,
            pos.y * ppp,
            w * ppp,
            h * ppp
        ));
        let labels = [
            self.i18n.t("pin-copy"),
            self.i18n.t("pin-save"),
            self.i18n.t("pin-edit"),
            self.i18n.t("quick-pin"),
            self.i18n.t("quick-drag"),
        ];
        let pin_on = self.features.pin;
        let mut act: Option<u8> = None;
        let mut hovered = false;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("phosframe-quick"),
            egui::ViewportBuilder::default()
                .with_title("Phosframe quick")
                .with_position(pos)
                .with_inner_size([w, h])
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false),
            |vctx, _| {
                let full = vctx.content_rect();
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
                            .inner_margin(egui::Margin::same(8)),
                    )
                    .show(
                        &mut egui::Ui::new(
                            vctx.clone(),
                            Id::unique("quick-ui"),
                            egui::UiBuilder::new().max_rect(full),
                        ),
                        |ui| {
                            // thumbnail: drag it out into Outlook, Teams, Word, Explorer …
                            let avail = vec2(ui.available_width(), 150.0);
                            let s = (avail.x / size.x).min(avail.y / size.y).min(1.0);
                            let (r, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                            let ir = Rect::from_center_size(r.center(), size * s);
                            if let Some(t) = tid {
                                ui.painter().image(
                                    t,
                                    ir,
                                    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.painter().rect_stroke(
                                ir,
                                CornerRadius::ZERO,
                                Stroke::new(1.0, p.border_strong),
                                StrokeKind::Outside,
                            );
                            let resp = resp.on_hover_text(&labels[4]);
                            if resp.drag_started() {
                                act = Some(4);
                            }
                            if resp.double_clicked() {
                                act = Some(2);
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                for (i, icon) in
                                    [(0u8, Icon::Copy), (1, Icon::Save), (2, Icon::Editor)]
                                {
                                    if icon_button(
                                        ui,
                                        &p,
                                        &anim,
                                        icon,
                                        false,
                                        true,
                                        &labels[i as usize],
                                        30.0,
                                    )
                                    .clicked()
                                    {
                                        act = Some(i);
                                    }
                                }
                                if pin_on
                                    && button(
                                        ui,
                                        &p,
                                        &anim,
                                        BtnKind::Secondary,
                                        None,
                                        &labels[3],
                                        true,
                                    )
                                    .clicked()
                                {
                                    act = Some(3);
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            &p,
                                            &anim,
                                            Icon::Close,
                                            false,
                                            true,
                                            &t_close,
                                            26.0,
                                        )
                                        .clicked()
                                        {
                                            act = Some(9);
                                        }
                                    },
                                );
                            });
                        },
                    );
                hovered = vctx.input(|i| i.pointer.hover_pos().is_some());
            },
        );
        let Some(q) = &mut self.quick else { return };
        if hovered {
            q.since = Instant::now(); // stays while the pointer is over it
        }
        let img = q.img.clone();
        let title = q.title.clone();
        match act {
            Some(0) => {
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.set_image(arboard::ImageData {
                        width: img.width() as usize,
                        height: img.height() as usize,
                        bytes: std::borrow::Cow::Borrowed(img.as_raw()),
                    });
                }
                self.quick = None;
            }
            Some(1) => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.folders.captures)
                    .add_filter("PNG", &["png"])
                    .set_file_name(format!("{title}.png"))
                    .save_file()
                {
                    let _ = img.save(path);
                }
                self.quick = None;
            }
            Some(2) => {
                self.quick = None;
                self.show_window(ctx);
                self.go(ctx, Page::Editor);
            }
            Some(3) => {
                self.quick = None;
                self.pin_image(ctx, img);
            }
            Some(4) => {
                let path = crate::shell::drag_path(&title);
                if img.save(&path).is_ok()
                    && let Err(e) = crate::shell::drag_files(self.hwnd, &[path])
                {
                    tracing::warn!("drag: {e}");
                }
            }
            Some(9) => self.quick = None,
            _ => {
                if self
                    .quick
                    .as_ref()
                    .is_some_and(|q| q.since.elapsed() > Duration::from_secs(10))
                {
                    self.quick = None;
                }
            }
        }
        if self.quick.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}
