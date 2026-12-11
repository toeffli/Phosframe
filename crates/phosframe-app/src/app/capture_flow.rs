//! The capture flow: hiding the window, selecting a region, finishing, naming and saving.

use super::*;

impl App {
    pub(super) fn start_capture(&mut self, ctx: &egui::Context, mode: CapMode) {
        if !matches!(self.flow, Flow::Idle) {
            return;
        }
        if mode == CapMode::RepeatLast && self.cap.last_region.is_none() {
            return self.start_capture(ctx, CapMode::Region);
        }
        let vp = ctx.input(|i| i.viewport().clone());
        self.was_visible = !self.hidden_to_tray;
        if let Some(r) = vp.outer_rect {
            test_log(&format!("before outer={r:?}"));
            self.restore = Some((r, vp.maximized.unwrap_or(false)));
        }
        let delay = self.cap.pending_delay.take().unwrap_or(self.cap.delay);
        if delay > 0 {
            // the countdown is drawn in our own window (menus would close if we took focus, so not for menu captures)
            if mode != CapMode::Menu {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            }
            self.flow = Flow::Countdown {
                mode,
                until: Instant::now() + Duration::from_secs(delay as u64),
            };
        } else {
            self.hide_for_capture(ctx, mode);
        }
    }

    pub(super) fn hide_for_capture(&mut self, ctx: &egui::Context, mode: CapMode) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        if self.features.hide_desktop && mode != CapMode::ColorPick {
            self.icons_hidden = capture::set_desktop_icons_visible(false);
        }
        // give DWM time to remove our window from the composition before grabbing pixels
        self.flow = Flow::Hiding {
            mode,
            at: Instant::now() + Duration::from_millis(280),
        };
        ctx.request_repaint();
    }

    pub(super) fn name_parts(&self, kind: &str) -> (PathBuf, String) {
        // SAFETY: GetLocalTime has no preconditions.
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let tt = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let app = self.cap.capture_title.clone().unwrap_or_default();
        let kind_word = self.i18n.t(kind);
        let f = &self.features;
        let mut dir = PathBuf::new();
        if !f.folder_template.trim().is_empty() {
            dir.push(phosframe_config::render_name(
                &f.folder_template,
                tt,
                &app,
                &kind_word,
                self.cap.capture_seq,
            ));
        }
        let name = phosframe_config::render_name(
            &f.name_template,
            tt,
            &app,
            &kind_word,
            self.cap.capture_seq,
        );
        let mut parts: Vec<&str> = name.split('\\').collect();
        let file = parts.pop().unwrap_or("Phosframe").to_owned();
        for p in parts {
            dir.push(p);
        }
        (dir, file)
    }

    /// File name (without extension) of a new capture, from the name template.
    pub(super) fn capture_name(&self, kind: &str) -> String {
        self.name_parts(kind).1
    }

    /// Folder a new capture is saved into: the capture folder + the folder template.
    pub(super) fn capture_dir(&self, kind: &str) -> PathBuf {
        self.folders.captures.join(self.name_parts(kind).0)
    }

    /// Opens the picture on the clipboard in the editor; false when there is none.
    pub(super) fn open_clipboard(&mut self, ctx: &egui::Context) -> bool {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            return false;
        };
        let Ok(data) = cb.get_image() else {
            return false;
        };
        self.open_clipboard_image(ctx, data)
    }

    pub(super) fn open_clipboard_image(
        &mut self,
        ctx: &egui::Context,
        data: arboard::ImageData<'_>,
    ) -> bool {
        let Some(img) = RgbaImage::from_raw(
            data.width as u32,
            data.height as u32,
            data.bytes.into_owned(),
        ) else {
            return false;
        };
        let title = format!("{}_{}", self.i18n.t("clipboard-image"), local_stamp());
        self.steps.editing = None;
        self.doc = Some(Doc::new(
            ctx,
            title,
            Arc::new(img),
            self.i18n.t("history-initial"),
        ));
        self.go(ctx, Page::Editor);
        test_log("opened clipboard image");
        true
    }

    /// After the colour picker: copy the code, remember it, tell the user.
    pub(super) fn color_picked(&mut self, ctx: &egui::Context, hex: String) {
        // the history keeps HEX; the clipboard gets the chosen format (HEX, RGB or HSL)
        let text = phosframe_config::format_color(&hex, &self.features.color_format);
        if std::env::var_os("PHOSFRAME_AUTOCAPTURE").is_none()
            && let Ok(mut c) = arboard::Clipboard::new()
        {
            let _ = c.set_text(text.clone());
        }
        let h = &mut self.features.color_history;
        h.retain(|x| *x != hex);
        h.insert(0, hex.clone());
        h.truncate(16);
        test_log(&format!(
            "color picked {hex} (history {}) as {text}",
            self.features.color_history.len()
        ));
        self.note = Some((
            self.i18n
                .ta("color-copied", &[("color", FluentValue::from(text))]),
            ctx.input(|i| i.time),
        ));
    }

    /// Actions chosen for every capture (or per preset): pin, OCR text / QR code to the clipboard,
    /// and the quick panel when the main window stays in the background.
    pub(super) fn after_capture(
        &mut self,
        ctx: &egui::Context,
        output: &Arc<RgbaImage>,
        opts: &CaptureOptions,
        shown: bool,
    ) {
        // the compact bar shows the newest capture at its end
        self.bar_set_last(output.clone());
        // actions after a capture can be switched off as a whole (Settings → Features)
        let after = self.features.after_capture;
        if after && opts.pin_after && self.features.pin {
            self.pin_image(ctx, output.clone());
        }
        if !shown && self.features.quick_overlay && !(after && opts.pin_after && self.features.pin)
        {
            let title = self
                .doc
                .as_ref()
                .map(|d| d.title.clone())
                .unwrap_or_else(|| "Phosframe".into());
            self.quick = Some(pins::Quick::new(output.clone(), title));
            test_log("quick panel shown");
        }
        if after && opts.qr_after && self.features.qr {
            // scanning a 4K picture takes a while: not on the UI thread
            let img = output.clone();
            let tx = self.startup.events_tx.clone();
            let c2 = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(ShellEvent::QrCodes(phosframe_vision::qr::scan(&img)));
                c2.request_repaint();
            });
        }
        if after && opts.ocr_copy {
            let img = output.clone();
            let (choice, ui_lang) = (self.ocr_lang.clone(), self.i18n.lang.code().to_owned());
            let tx = self.startup.events_tx.clone();
            let c2 = ctx.clone();
            std::thread::spawn(move || {
                let r = phosframe_vision::ocr::recognize_best(&img, &choice, &ui_lang)
                    .map(|t| t.text());
                let _ = tx.send(ShellEvent::OcrText(r));
                c2.request_repaint();
            });
        }
    }

    pub(super) fn finish_capture(
        &mut self,
        ctx: &egui::Context,
        img: RgbaImage,
        kind: &'static str,
    ) {
        test_log(&format!(
            "capture-ok kind={kind} size={}x{}",
            img.width(),
            img.height()
        ));
        tracing::info!("capture {kind} {}x{}", img.width(), img.height());
        self.cap.capture_seq += 1;
        let stamp = local_stamp();
        let title = self.capture_name(kind);
        let _ = &stamp;
        // captured pointer: burnt into the saved/copied output, but a movable object in the editor
        let cursor = match (self.cap.cursor_snap.take(), self.cap.capture_origin.take()) {
            (Some(c), Some(o)) => Some((c, o)),
            _ => None,
        };
        let output = match &cursor {
            Some((c, o)) => {
                let mut w = img.clone();
                capture::draw_cursor(&mut w, *o, c);
                Arc::new(w)
            }
            None => Arc::new(img.clone()),
        };
        let img = Arc::new(img);
        let now = ctx.input(|i| i.time);
        let mut notes = vec![self.i18n.ta(
            "capture-done",
            &[
                ("width", FluentValue::from(img.width())),
                ("height", FluentValue::from(img.height())),
            ],
        )];

        let opts = self
            .cap
            .active_opts
            .take()
            .unwrap_or_else(|| self.cap.capture_opts.clone());
        let scripted = self.script.shot.is_some()
            || (std::env::var("PHOSFRAME_AUTOCAPTURE").is_ok() && !self.startup.paths.portable);
        if opts.auto_save && !scripted {
            let dir = self.capture_dir(kind);
            let path = dir.join(format!("{title}.png"));
            self.library.pending_index.insert(
                path.clone(),
                (kind, self.cap.capture_title.clone().unwrap_or_default()),
            );
            let data = output.clone();
            let tx = self.startup.events_tx.clone();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let res = std::fs::create_dir_all(&dir)
                    .map_err(|e| e.to_string())
                    .and_then(|_| data.save(&path).map_err(|e| e.to_string()));
                match &res {
                    Ok(()) => tracing::info!("saved {}", path.display()),
                    Err(e) => tracing::error!("auto-save failed: {e}"),
                }
                let _ = tx.send(ShellEvent::Saved(res.map(|_| path)));
                ctx2.request_repaint();
            });
        }
        if opts.copy_to_clipboard && std::env::var_os("PHOSFRAME_AUTOCAPTURE").is_none() {
            let res = arboard::Clipboard::new().and_then(|mut c| {
                c.set_image(arboard::ImageData {
                    width: output.width() as usize,
                    height: output.height() as usize,
                    bytes: std::borrow::Cow::Borrowed(output.as_raw()),
                })
            });
            match res {
                Ok(()) => notes.push(self.i18n.t("editor-copied")),
                Err(e) => tracing::error!("clipboard: {e}"),
            }
        }

        self.steps.editing = None;
        self.doc = Some(Doc::new(
            ctx,
            title,
            img.clone(),
            self.i18n.t("history-initial"),
        ));
        if let Some(d) = &mut self.doc {
            if let Some((c, (ox, oy))) = cursor {
                let r = Rect::from_min_size(
                    pos2((c.x - ox) as f32, (c.y - oy) as f32),
                    vec2(c.image.width() as f32, c.image.height() as f32),
                );
                if r.intersects(Rect::from_min_size(
                    Pos2::ZERO,
                    vec2(img.width() as f32, img.height() as f32),
                )) {
                    d.objs.push(phosframe_doc::Obj {
                        kind: phosframe_doc::Kind::Image(
                            r,
                            phosframe_doc::Bitmap(Arc::new(c.image)),
                        ),
                        color: Color32::WHITE,
                        width: 1.0,
                        group: None,
                    });
                    d.commit(format!("+ {}", self.i18n.t("obj-cursor")));
                    test_log("cursor object added");
                }
            }
            let s = local_stamp();
            let mut info = vec![format!("{} {}", &s[..10], s[11..].replace('-', ":"))];
            if let Some(t) = self
                .cap
                .capture_title
                .take()
                .filter(|t| !t.trim().is_empty())
            {
                info.push(t);
            }
            info.push(capture::os_label());
            d.meta = Some(info.join(" · "));
            d.toast = Some((notes.join(" · "), now));
        }
        self.flow = Flow::Idle;
        let show = opts.open_editor || self.was_visible;
        self.after_capture(ctx, &output, &opts, show);
        self.restore_window(ctx, show);
        if opts.open_editor {
            self.go(ctx, Page::Editor);
        }
    }

    pub(super) fn restore_window(&mut self, ctx: &egui::Context, show: bool) {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        if let Some((r, maximized)) = self.restore.take() {
            if maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(r.min));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(r.size()));
            }
        }
        if show {
            self.hidden_to_tray = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    pub(super) fn fail_capture(&mut self, ctx: &egui::Context, err: String) {
        test_log(&format!("capture-error {err}"));
        tracing::error!("capture failed: {err}");
        self.flow = Flow::Idle;
        self.cap.active_opts = None;
        self.restore_window(ctx, true);
        self.error = Some((
            self.i18n
                .ta("capture-error", &[("error", FluentValue::from(err))]),
            ctx.input(|i| i.time),
        ));
    }

    pub(super) fn cancel_capture(&mut self, ctx: &egui::Context) {
        if self.icons_hidden && self.rec.is_none() {
            capture::set_desktop_icons_visible(true);
            self.icons_hidden = false;
        }
        self.flow = Flow::Idle;
        self.cap.active_opts = None;
        let show = self.was_visible;
        self.restore_window(ctx, show);
    }

    pub(super) fn drive_flow(&mut self, ctx: &egui::Context) {
        match &self.flow {
            Flow::Countdown { mode, until } => {
                let (mode, until) = (*mode, *until);
                if Instant::now() >= until {
                    self.hide_for_capture(ctx, mode);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            Flow::Hiding { mode, at } => {
                let (mode, at) = (*mode, *at);
                if Instant::now() < at {
                    ctx.request_repaint_after(Duration::from_millis(30));
                    return;
                }
                if let CapMode::Window(id) = mode {
                    return match capture::capture_window(id) {
                        Ok(img) => self.finish_capture(ctx, img, "capture-window"),
                        Err(e) => self.fail_capture(ctx, e),
                    };
                }
                let shot = capture::capture_desktop(std::process::id());
                // the overlay works on the frozen picture: the icons can come back right away,
                // unless a recording follows
                if self.icons_hidden && mode != CapMode::VideoRegion {
                    capture::set_desktop_icons_visible(true);
                    self.icons_hidden = false;
                }
                let shot = match shot {
                    Ok(s) => s,
                    Err(e) => return self.fail_capture(ctx, e),
                };
                self.cap.cursor_snap = if self.opts().include_cursor {
                    capture::current_cursor()
                } else {
                    None
                };
                if let Some(c) = &self.cap.cursor_snap {
                    test_log(&format!(
                        "cursor drawn {}x{}",
                        c.image.width(),
                        c.image.height()
                    ));
                }
                let (cx, cy) = shot.cursor;
                // the application under the pointer, for "capture info"
                self.cap.capture_title = shot
                    .windows
                    .iter()
                    .find(|(r, t)| r.contains(cx, cy) && t != capture::MENU_TAG)
                    .map(|(_, t)| t.clone());
                let bounds = shot.bounds();
                let mut origin = None;
                let mut crop = |r: Option<PxRect>| {
                    let r = r.and_then(|r| r.intersect(&bounds))?;
                    origin = Some((r.x, r.y));
                    shot.crop(r)
                };
                match mode {
                    CapMode::Fullscreen => {
                        let mon =
                            shot.monitor_at(cx, cy)
                                .or(shot.monitors.first())
                                .map(|m| PxRect {
                                    x: m.x,
                                    y: m.y,
                                    w: m.width as i32,
                                    h: m.height as i32,
                                });
                        let res = crop(mon);
                        self.cap.capture_origin = origin;
                        match res {
                            Some(img) => self.finish_capture(ctx, img, "capture-fullscreen"),
                            None => self.fail_capture(ctx, "monitor".into()),
                        }
                    }
                    CapMode::WindowUnderCursor => {
                        let r = crop(shot.window_at(cx, cy));
                        self.cap.capture_origin = origin;
                        match r {
                            Some(img) => self.finish_capture(ctx, img, "capture-window"),
                            None => self.fail_capture(ctx, self.i18n.t("capture-no-window")),
                        }
                    }
                    CapMode::Menu => {
                        let r = crop(shot.menus());
                        self.cap.capture_origin = origin;
                        match r {
                            Some(img) => self.finish_capture(ctx, img, "capture-menu"),
                            None => self.fail_capture(ctx, self.i18n.t("capture-no-menu")),
                        }
                    }
                    CapMode::RepeatLast => {
                        let r = crop(self.cap.last_region);
                        self.cap.capture_origin = origin;
                        match r {
                            Some(img) => self.finish_capture(ctx, img, "capture-region"),
                            None => self.fail_capture(ctx, "region".into()),
                        }
                    }
                    CapMode::Region
                    | CapMode::Scroll
                    | CapMode::VideoRegion
                    | CapMode::ColorPick => {
                        if let Ok(mut m) = self.objects.lock() {
                            m.clear();
                        }
                        let tex = phosframe_editor::load_texture(
                            ctx,
                            "region-shot",
                            &shot.image,
                            egui::TextureOptions::NEAREST,
                        );
                        let b = shot.bounds();
                        let ppp = ctx.pixels_per_point();
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(
                            b.x as f32 / ppp,
                            b.y as f32 / ppp,
                        )));
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(
                            b.w as f32 / ppp,
                            b.h as f32 / ppp,
                        )));
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                            egui::WindowLevel::AlwaysOnTop,
                        ));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                        self.flow = Flow::Selecting {
                            shot: Arc::new(shot),
                            tex,
                            start: None,
                            now: None,
                            areas: vec![],
                            scroll: mode == CapMode::Scroll,
                            video: mode == CapMode::VideoRegion,
                            pick: mode == CapMode::ColorPick,
                        };
                    }
                    CapMode::Window(_) => {}
                }
            }
            _ => {}
        }
    }

    /// Full-desktop overlay: hover highlights windows (click = capture window), drag = region.
    /// Keyboard: arrows move the pointer 1 px (Shift: 10 px), Enter sets start / end, Esc cancels.
    pub(super) fn region_ui(&mut self, ui: &mut Ui) {
        let p = self.p;
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        let ctx = ui.ctx().clone();
        let fixed = self.opts().fixed_size;
        let Flow::Selecting {
            shot,
            tex,
            start,
            now,
            areas,
            scroll,
            video,
            pick,
        } = &mut self.flow
        else {
            return;
        };
        let scroll = *scroll;
        let video = *video;
        let pick = *pick;
        let b = shot.bounds();
        // The window move/resize is asynchronous (and DPI may change on the way); keep asking until it covers the desktop.
        let ppp = ctx.pixels_per_point();
        let want = vec2(b.w as f32 / ppp, b.h as f32 / ppp);
        let ready = (rect.size() - want).length() < 2.0;
        if !ready {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(
                b.x as f32 / ppp,
                b.y as f32 / ppp,
            )));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
            ctx.request_repaint();
        }
        let sx = b.w as f32 / rect.width();
        let sy = b.h as f32 / rect.height();
        let to_px = |q: Pos2| {
            (
                b.x + ((q.x - rect.left()) * sx).round() as i32,
                b.y + ((q.y - rect.top()) * sy).round() as i32,
            )
        };
        let to_pt = |r: PxRect| {
            Rect::from_min_size(
                pos2(
                    rect.left() + (r.x - b.x) as f32 / sx,
                    rect.top() + (r.y - b.y) as f32 / sy,
                ),
                vec2(r.w as f32 / sx, r.h as f32 / sy),
            )
        };

        // keyboard: pixel nudging moves the real pointer so hover/magnifier follow
        let (dx, dy, shift, enter) = ui.input(|i| {
            let step = if i.modifiers.shift { 10 } else { 1 };
            let mut d = (0, 0);
            if i.key_pressed(egui::Key::ArrowLeft) {
                d.0 -= step;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                d.0 += step;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                d.1 -= step;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                d.1 += step;
            }
            (d.0, d.1, i.modifiers.shift, i.key_pressed(egui::Key::Enter))
        });
        // Shift: UI-element (object) mode instead of whole windows. Arrow nudging with Shift moves 10 px.
        let object_mode = shift && dx == 0 && dy == 0;
        if dx != 0 || dy != 0 {
            let (cx, cy) = capture::cursor_pos();
            capture::set_cursor_pos(cx + dx, cy + dy);
        }

        let painter = ui.painter();
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let hover = resp.hover_pos().or(resp.interact_pointer_pos());
        // ruler on the overlay (M): measure on the frozen screen instead of selecting
        let ruler_on = self.features.ruler && self.features.overlay_ruler && !pick;
        if ruler_on && ui.input(|i| i.key_pressed(egui::Key::M)) {
            self.cap.measure = match self.cap.measure {
                Some(_) => None,
                None => Some((None, None)),
            };
            test_log(&format!("overlay ruler {}", self.cap.measure.is_some()));
        }
        // self-test (PHOSFRAME_AUTOCAPTURE=region-ruler): measure 300 × 400 points once, then cancel
        if std::env::var("PHOSFRAME_AUTOCAPTURE").as_deref() == Ok("region-ruler")
            && ruler_on
            && ready
        {
            let n = ctx.cumulative_frame_nr();
            let first =
                ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique("ruler-n"), || n));
            if n == first {
                self.cap.measure = Some((
                    Some(rect.min + vec2(50.0, 50.0)),
                    Some(rect.min + vec2(350.0, 450.0)),
                ));
                test_log(&format!(
                    "overlay ruler test expects {:.0} px dx {:.0} dy {:.0}",
                    ((300.0 * sx).powi(2) + (400.0 * sy).powi(2)).sqrt(),
                    300.0 * sx,
                    400.0 * sy
                ));
            } else if n == first + 30 {
                if let Some((Some(a), Some(z))) = self.cap.measure {
                    let (dx, dy) = ((z.x - a.x) * sx, (z.y - a.y) * sy);
                    test_log(&format!(
                        "overlay ruler measured {:.0} px dx {:.0} dy {:.0}",
                        (dx * dx + dy * dy).sqrt(),
                        dx.abs(),
                        dy.abs()
                    ));
                }
                self.cap.measure = None;
            }
        }
        if self.cap.measure.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cap.measure = None; // Esc leaves the ruler, a second Esc cancels the capture
            return;
        }
        if let Some((a, z)) = &mut self.cap.measure {
            if resp.drag_started() {
                *a = hover;
                *z = hover;
            }
            if resp.dragged() {
                *z = hover;
            }
            if let (Some(a), Some(z)) = (*a, *z) {
                let (dx, dy) = ((z.x - a.x) * sx, (z.y - a.y) * sy);
                let len = (dx * dx + dy * dy).sqrt();
                let ang = (-dy).atan2(dx).to_degrees();
                painter.line_segment([a, z], Stroke::new(2.0, p.warning));
                for q in [a, z] {
                    painter.circle_stroke(q, 4.0, Stroke::new(1.5, p.warning));
                }
                let text = format!(
                    "{len:.0} px   Δx {:.0}   Δy {:.0}   {ang:.1}°",
                    dx.abs(),
                    dy.abs()
                );
                let g = painter.layout_no_wrap(text, theme::font::num(), p.text);
                let at = pos2((a.x + z.x) / 2.0, (a.y + z.y) / 2.0) + vec2(12.0, 12.0);
                let bg = Rect::from_min_size(at, g.size() + vec2(12.0, 8.0));
                painter.rect_filled(bg, CornerRadius::same(4), p.bg.gamma_multiply(0.9));
                painter.galley(bg.min + vec2(6.0, 4.0), g, p.text);
                if resp.drag_stopped() {
                    test_log(&format!(
                        "overlay ruler measured {len:.0} px dx {:.0} dy {:.0}",
                        dx.abs(),
                        dy.abs()
                    ));
                }
            }
            let hint = self.i18n.t("overlay-ruler-hint");
            let g = painter.layout_no_wrap(hint, theme::font::body(), p.text);
            let bg = Rect::from_center_size(
                pos2(rect.center().x, rect.top() + 30.0),
                g.size() + vec2(24.0, 12.0),
            );
            painter.rect_filled(bg, CornerRadius::same(6), p.bg.gamma_multiply(0.9));
            painter.galley(bg.min + vec2(12.0, 6.0), g, p.text);
            ctx.request_repaint();
            return;
        }
        if resp.drag_started() {
            *start = hover;
        }
        if resp.dragged() || resp.drag_started() {
            *now = hover;
        }
        let mut keyboard_done = false;
        if enter {
            match *start {
                None if !areas.is_empty() => {} // Enter finishes a multi-area capture (handled below)
                None => {
                    *start = hover;
                    *now = hover;
                }
                Some(_) => {
                    *now = hover;
                    keyboard_done = true;
                }
            }
        } else if start.is_some() && hover.is_some() && !resp.is_pointer_button_down_on() {
            // keyboard-started selection follows the pointer until the second Enter
            *now = hover;
        }
        let fixed_rect = fixed.and_then(|[w, h]| {
            hover.map(|h0| Rect::from_min_size(h0, vec2(w as f32 / sx, h as f32 / sy)))
        });
        let sel = match (*start, *now) {
            _ if fixed_rect.is_some() => fixed_rect,
            (Some(a), Some(c)) if (a - c).length() >= 1.0 => Some(Rect::from_two_pos(a, c)),
            _ => None,
        };
        let hovered_object = if sel.is_none() && object_mode {
            hover.and_then(|h| {
                let (x, y) = to_px(h);
                let hwnd = shot.hwnd_at(x, y)?;
                let mut cache = self.objects.lock().ok()?;
                match cache.get(&hwnd) {
                    Some(Some(els)) => capture::objects::smallest_at(els, x, y),
                    Some(None) => None,
                    None => {
                        // enumerate in the background; the overlay repaints when done
                        cache.insert(hwnd, None);
                        let store = self.objects.clone();
                        let c2 = ctx.clone();
                        std::thread::spawn(move || {
                            let els = capture::objects::ui_elements(hwnd, 6000);
                            tracing::info!("ui elements for {hwnd:#x}: {}", els.len());
                            if let Ok(mut m) = store.lock() {
                                m.insert(hwnd, Some(els));
                            }
                            c2.request_repaint();
                        });
                        None
                    }
                }
            })
        } else {
            None
        };
        let hovered_window = if sel.is_none() {
            hovered_object
                .or_else(|| {
                    hover.and_then(|h| {
                        let (x, y) = to_px(h);
                        shot.window_at(x, y)
                    })
                })
                .and_then(|r| r.intersect(&b))
        } else {
            None
        };
        let focus = sel.or(hovered_window.map(to_pt));

        // dim everything, then re-draw the undimmed picture inside the focus and collected areas
        let uv_of = |r: Rect| {
            Rect::from_min_max(
                pos2(
                    (r.min.x - rect.left()) / rect.width(),
                    (r.min.y - rect.top()) / rect.height(),
                ),
                pos2(
                    (r.max.x - rect.left()) / rect.width(),
                    (r.max.y - rect.top()) / rect.height(),
                ),
            )
        };
        painter.rect_filled(
            rect,
            CornerRadius::ZERO,
            Color32::from_black_alpha(if focus.is_some() || !areas.is_empty() {
                130
            } else {
                70
            }),
        );
        for a in areas.iter() {
            let ar = to_pt(*a);
            painter.image(tex.id(), ar, uv_of(ar), Color32::WHITE);
            painter.rect_stroke(
                ar,
                CornerRadius::ZERO,
                Stroke::new(1.5, p.accent_dim),
                StrokeKind::Outside,
            );
        }
        if let Some(s) = focus {
            let s = s.intersect(rect);
            painter.image(tex.id(), s, uv_of(s), Color32::WHITE);
            widgets::glow_rect(painter, s, 0, p.glow, 1.2);
            let stroke = if sel.is_some() {
                Stroke::new(1.5, p.accent)
            } else {
                Stroke::new(2.0, p.accent2)
            };
            painter.rect_stroke(s, CornerRadius::ZERO, stroke, StrokeKind::Outside);
            let label = format!(
                "{} × {}",
                (s.width() * sx).round(),
                (s.height() * sy).round()
            );
            let g = painter.layout_no_wrap(label, theme::font::num(), p.on_accent);
            let mut lr = Rect::from_min_size(
                s.left_top() - vec2(0.0, g.size().y + 8.0),
                g.size() + vec2(12.0, 6.0),
            );
            if lr.top() < rect.top() {
                lr = lr.translate(vec2(0.0, g.size().y + 12.0));
            }
            painter.rect_filled(lr, CornerRadius::same(3), p.accent);
            painter.galley(lr.min + vec2(6.0, 3.0), g, p.on_accent);
        }
        // crosshair + magnifier
        if let Some(h) = hover {
            let cl = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
            painter.line_segment([pos2(rect.left(), h.y), pos2(rect.right(), h.y)], cl);
            painter.line_segment([pos2(h.x, rect.top()), pos2(h.x, rect.bottom())], cl);
            let mag = 132.0;
            let zoom = 8.0;
            let mut mpos = h + vec2(24.0, 24.0);
            if mpos.x + mag > rect.right() {
                mpos.x = h.x - 24.0 - mag;
            }
            if mpos.y + mag + 22.0 > rect.bottom() {
                mpos.y = h.y - 24.0 - mag - 22.0;
            }
            let mr = Rect::from_min_size(mpos, vec2(mag, mag));
            let half = mag / zoom / 2.0;
            let uv = Rect::from_min_max(
                pos2(
                    (h.x - rect.left() - half) / rect.width(),
                    (h.y - rect.top() - half) / rect.height(),
                ),
                pos2(
                    (h.x - rect.left() + half) / rect.width(),
                    (h.y - rect.top() + half) / rect.height(),
                ),
            );
            widgets::glow_rect(painter, mr, radius::M, p.glow, 1.0);
            painter.rect_filled(mr, CornerRadius::same(radius::M), p.bg);
            painter.image(tex.id(), mr.shrink(2.0), uv, Color32::WHITE);
            painter.rect_stroke(
                mr,
                CornerRadius::same(radius::M),
                Stroke::new(1.0, p.accent),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(mr.center(), vec2(zoom, zoom)),
                CornerRadius::ZERO,
                Stroke::new(1.0, p.accent),
                StrokeKind::Middle,
            );
            let (vx, vy) = to_px(h);
            let (ix, iy) = (
                (vx - b.x).clamp(0, b.w - 1) as u32,
                (vy - b.y).clamp(0, b.h - 1) as u32,
            );
            let pix = shot.image.get_pixel(ix, iy);
            let info = format!(
                "X {vx}  Y {vy}  #{:02X}{:02X}{:02X}",
                pix[0], pix[1], pix[2]
            );
            let ir = Rect::from_min_size(mr.left_bottom() + vec2(0.0, 4.0), vec2(mag, 20.0));
            painter.rect_filled(ir, CornerRadius::same(3), p.panel);
            painter.text(
                ir.center(),
                Align2::CENTER_CENTER,
                info,
                theme::font::label(),
                p.accent,
            );
        }
        // hint
        let mut hint = self.i18n.t(if pick {
            "color-pick-hint"
        } else if video {
            "video-hint"
        } else if scroll {
            "scroll-hint"
        } else {
            "capture-region-hint"
        });
        if self.features.ruler && self.features.overlay_ruler && !pick {
            hint = format!("{hint} · {}", self.i18n.t("overlay-ruler-key"));
        }
        let g = painter.layout_no_wrap(hint, theme::font::body(), p.text);
        let mon = shot
            .monitors
            .iter()
            .find(|m| m.primary)
            .or(shot.monitors.first())
            .map(|m| PxRect {
                x: m.x,
                y: m.y,
                w: m.width as i32,
                h: m.height as i32,
            })
            .unwrap_or(b);
        let mr = to_pt(mon);
        let hr = Rect::from_center_size(
            pos2(mr.center().x, mr.top() + 36.0),
            g.size() + vec2(28.0, 14.0),
        );
        painter.rect(
            hr,
            CornerRadius::same(radius::L),
            p.panel.gamma_multiply(0.95),
            Stroke::new(1.0, p.border_strong),
            StrokeKind::Inside,
        );
        painter.galley(hr.min + vec2(14.0, 7.0), g, p.text);

        let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape)) || resp.secondary_clicked();
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        let mut done =
            resp.drag_stopped() || keyboard_done || (fixed_rect.is_some() && resp.clicked());
        // Enter with nothing in progress finishes a multi-area capture
        let mut finish_areas = enter && start.is_none() && !areas.is_empty() && !keyboard_done;
        let mut sel = sel;
        let mut auto_pick: Option<Pos2> = None;
        let mut window_pick = if resp.clicked() && sel.is_none() && fixed_rect.is_none() {
            hovered_window
        } else {
            None
        };
        if let Ok(a) = std::env::var("PHOSFRAME_AUTOCAPTURE") {
            // self-test: after ~1 s of overlay, select a fixed rectangle, the window under (600,400), or cancel
            let n = ctx.cumulative_frame_nr();
            let start_n =
                ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique("auto-n"), || n));
            ctx.request_repaint();
            test_log(&format!(
                "overlay rect={:.0}x{:.0} desktop={}x{}@{},{} windows={}",
                rect.width(),
                rect.height(),
                b.w,
                b.h,
                b.x,
                b.y,
                shot.windows.len()
            ));
            if n > start_n + 60 && ready {
                match a.as_str() {
                    "region-cancel" | "region-ruler" => cancel = true,
                    "color-pick" => auto_pick = Some(rect.min + vec2(3.0, 3.0)),
                    "scroll" => {
                        let r: Vec<i32> = std::env::var("PHOSFRAME_SCROLL_RECT")
                            .unwrap_or_default()
                            .split(',')
                            .filter_map(|v| v.trim().parse().ok())
                            .collect();
                        if let [x, y, w, h] = r[..] {
                            window_pick = Some(PxRect { x, y, w, h });
                        }
                    }
                    "region-multi" => {
                        areas.push(PxRect {
                            x: b.x + 100,
                            y: b.y + 100,
                            w: 200,
                            h: 100,
                        });
                        areas.push(PxRect {
                            x: b.x + 500,
                            y: b.y + 300,
                            w: 100,
                            h: 100,
                        });
                        finish_areas = true;
                    }
                    "region-fixed" => {
                        if let Some([w, h]) = fixed {
                            sel = Some(Rect::from_min_size(
                                rect.min + vec2(50.0, 50.0),
                                vec2(w as f32 / sx, h as f32 / sy),
                            ));
                            done = true;
                        }
                    }
                    "region-object" => {
                        let (x, y) = (b.x + 600, b.y + 400);
                        if let Some(hwnd) = shot.hwnd_at(x, y) {
                            let els = capture::objects::ui_elements(hwnd, 6000);
                            test_log(&format!("objects {}", els.len()));
                            window_pick = capture::objects::smallest_at(&els, x, y)
                                .and_then(|r| r.intersect(&b));
                        }
                    }
                    "region-window" => {
                        window_pick = shot
                            .window_at(b.x + 600, b.y + 400)
                            .and_then(|r| r.intersect(&b))
                    }
                    _ => {
                        sel = Some(Rect::from_min_size(
                            rect.min + vec2(100.0, 100.0),
                            vec2(400.0, 300.0),
                        ));
                        done = true;
                    }
                }
            }
        }
        if cancel {
            self.cancel_capture(&ctx);
            return;
        }
        // colour picker: a click (or Enter) copies the colour under the pointer
        if pick {
            if let Some(h) = auto_pick.or(hover.filter(|_| resp.clicked() || enter)) {
                let (vx, vy) = to_px(h);
                let px = *shot.image.get_pixel(
                    (vx - b.x).clamp(0, b.w - 1) as u32,
                    (vy - b.y).clamp(0, b.h - 1) as u32,
                );
                let hex = format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]);
                self.cancel_capture(&ctx);
                self.color_picked(&ctx, hex);
            }
            return;
        }
        if !ready {
            return;
        }
        if scroll || video {
            let target = window_pick.or_else(|| {
                if done {
                    sel.map(|s| {
                        let (x0, y0) = to_px(s.min);
                        let (x1, y1) = to_px(s.max);
                        PxRect {
                            x: x0,
                            y: y0,
                            w: x1 - x0,
                            h: y1 - y0,
                        }
                    })
                } else {
                    None
                }
            });
            if let Some(r) = target.filter(|r| r.w >= 16 && r.h >= 16) {
                if video {
                    self.start_recording(&ctx, r);
                } else {
                    self.start_scroll(&ctx, r);
                }
            } else if done {
                *start = None;
                *now = None;
            }
            return;
        }
        if let Some(w) = window_pick {
            if let Some(img) = shot.crop(w) {
                self.cap.capture_origin = w.intersect(&shot.bounds()).map(|r| (r.x, r.y));
                self.finish_capture(&ctx, img, "capture-window");
            }
            return;
        }
        if finish_areas {
            let parts: Vec<PxRect> = areas.clone();
            if let Some(img) = compose_areas(shot, &parts) {
                self.finish_capture(&ctx, img, "capture-multi");
            }
            return;
        }
        if done {
            if let Some(s) = sel {
                let (x0, y0) = to_px(s.min);
                let (x1, y1) = to_px(s.max);
                let r = PxRect {
                    x: x0,
                    y: y0,
                    w: x1 - x0,
                    h: y1 - y0,
                };
                if r.w >= 2 && r.h >= 2 {
                    if ctrl {
                        // Ctrl held: collect this area and keep selecting
                        areas.push(r);
                    } else if !areas.is_empty() {
                        areas.push(r);
                        let parts: Vec<PxRect> = areas.clone();
                        if let Some(img) = compose_areas(shot, &parts) {
                            self.finish_capture(&ctx, img, "capture-multi");
                        }
                        return;
                    } else if let Some(img) = shot.crop(r) {
                        self.cap.capture_origin = r.intersect(&shot.bounds()).map(|r| (r.x, r.y));
                        self.cap.last_region = Some(r);
                        self.finish_capture(&ctx, img, "capture-region");
                        return;
                    }
                }
            }
            *start = None;
            *now = None;
        }
    }

    // ------------------------------------------------------------ chrome
}
