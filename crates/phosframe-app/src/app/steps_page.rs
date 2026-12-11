//! Step recorder page: record clicks into a guide, edit steps, brand and export the documentation.

use super::*;
use phosframe_steps::export::{Format, Labels};
use phosframe_steps::recorder::{self, Recorder};
use phosframe_steps::{Guide, Step, Template, Tip, TipKind};

const BAR_TITLE: &str = "Phosframe STEPS bar";

#[derive(Default)]
pub(super) struct StepsUi {
    pub guide: Guide,
    pub path: Option<PathBuf>,
    pub rec: Option<Recorder>,
    pub rec_paused: bool,
    bar_excluded: bool,
    pub sel: usize,
    /// Thumbnails, parallel to `guide.steps` (`None` = not uploaded yet).
    pub thumbs: Vec<Option<TextureHandle>>,
    pub preview: Option<(usize, bool, TextureHandle)>,
    logo_tex: Option<TextureHandle>,
    /// Step whose picture is open in the image editor.
    pub editing: Option<usize>,
    pub note: Option<(String, f64)>,
    pub exporting: bool,
    pub dirty: bool,
    /// Scripted test: clicks still to do (x, y, when).
    pub auto_clicks: Vec<(AutoAct, Instant)>,
}

impl StepsUi {
    fn invalidate(&mut self, i: usize) {
        if let Some(t) = self.thumbs.get_mut(i) {
            *t = None;
        }
        self.preview = None;
    }
    fn sync_thumbs(&mut self) {
        self.thumbs.resize(self.guide.steps.len(), None);
    }
}

fn template_from(s: &str) -> Template {
    match s {
        "compact" => Template::Compact,
        "branded" => Template::Branded,
        _ => Template::Classic,
    }
}

fn template_key(t: Template) -> &'static str {
    match t {
        Template::Classic => "classic",
        Template::Compact => "compact",
        Template::Branded => "branded",
    }
}

fn texture(ctx: &egui::Context, name: &str, img: &RgbaImage, max: u32) -> TextureHandle {
    let img = if img.width() > max || img.height() > max {
        let s = max as f32 / img.width().max(img.height()) as f32;
        image::imageops::thumbnail(
            img,
            ((img.width() as f32 * s) as u32).max(1),
            ((img.height() as f32 * s) as u32).max(1),
        )
    } else {
        img.clone()
    };
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

/// Left click at a screen point (physical pixels) via SendInput — used only by the scripted self-test.
/// Scripted self-test input (only ever sent into the smoke test's own window).
#[derive(Clone, Copy, Debug)]
pub(super) enum AutoAct {
    Click(i32, i32),
    /// Virtual-key codes, each pressed and released; `true` = with Shift.
    Keys(&'static [(u16, bool)]),
}

fn synth_keys(keys: &[(u16, bool)]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VIRTUAL_KEY,
    };
    let mk = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    };
    for &(vk, shift) in keys {
        let mut seq = vec![];
        if shift {
            seq.push(mk(0x10, false));
        }
        seq.push(mk(vk, false));
        seq.push(mk(vk, true));
        if shift {
            seq.push(mk(0x10, true));
        }
        // SAFETY: well-formed keyboard inputs.
        unsafe {
            SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn synth_click(x: i32, y: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
        SendInput,
    };
    capture::set_cursor_pos(x, y);
    let mk = |f| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: f,
                ..Default::default()
            },
        },
    };
    // SAFETY: two well-formed mouse inputs.
    unsafe {
        SendInput(
            &[mk(MOUSEEVENTF_LEFTDOWN), mk(MOUSEEVENTF_LEFTUP)],
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

impl App {
    pub(super) fn steps_new_guide(&self) -> Guide {
        let o = &self.steps_opts;
        Guide {
            title: self.i18n.t("steps-default-title"),
            intro: String::new(),
            steps: vec![],
            brand: phosframe_steps::Brand {
                company: o.company.clone(),
                color: o.color,
                logo_png: o.logo.as_ref().and_then(|p| load_logo(p)),
            },
            template: template_from(&o.template),
            highlight_clicks: o.highlight_clicks,
            chapters: vec![],
        }
    }

    pub(super) fn steps_labels(&self) -> Labels {
        let t = |k: &str| self.i18n.t(k);
        let kinds = [
            "button", "checkbox", "combobox", "edit", "link", "listitem", "menuitem", "menu",
            "radio", "tab", "treeitem", "pane", "window", "text", "element",
        ]
        .into_iter()
        .map(|k| (k.to_owned(), t(&format!("steps-kind-{k}"))))
        .collect();
        Labels {
            step: t("steps-step"),
            made_with: t("steps-made-with"),
            log: phosframe_steps::export::LogLabels {
                steps: t("steps-log-steps"),
                left_click: t("steps-log-left"),
                right_click: t("steps-log-right"),
                manual: t("steps-log-manual"),
                app: t("steps-log-app"),
                element: t("steps-log-element"),
                position: t("steps-log-position"),
                description: t("steps-description"),
                double_click: t("steps-log-double"),
                keys: t("steps-log-keys"),
                typed: t("steps-log-typed"),
                secret: t("steps-log-secret"),
                hidden: t("steps-log-hidden"),
                kinds,
            },
            blocks: phosframe_steps::export::BlockLabels {
                tip: t("steps-tip-tip"),
                warning: t("steps-tip-warning"),
                note: t("steps-tip-note"),
                contents: t("steps-contents"),
            },
        }
    }

    /// Writes the click-by-click text protocol of `g` to `path`.
    pub(super) fn write_click_log(&self, g: &Guide, path: &std::path::Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(
            path,
            phosframe_steps::export::text_log(g, &self.steps_labels()),
        )
        .map_err(|e| e.to_string())
    }

    /// Suggested description for a recorded click, from the UI Automation element.
    /// Hungarian article before a word: "az" before a vowel sound, "a" otherwise.
    fn article(word: &str) -> &'static str {
        let c = word
            .trim_start_matches(['„', '"', '“'])
            .chars()
            .next()
            .unwrap_or('x')
            .to_lowercase()
            .next()
            .unwrap_or('x');
        if "aáeéiíoóöőuúüű".contains(c) {
            "az"
        } else {
            "a"
        }
    }

    /// Key combination in the UI language ("Strg+Umschalt+S", "Pfeil nach unten 3×").
    pub(super) fn keys_text(&self, keys: &str) -> String {
        let (combo, times) = match keys.split_once('×') {
            Some((c, n)) => (c, Some(n)),
            None => (keys, None),
        };
        let t: Vec<String> = combo
            .split('+')
            .map(|k| {
                let key = format!("key-{k}");
                let tr = self.i18n.t(&key);
                if tr == key { k.to_owned() } else { tr }
            })
            .collect();
        let t = t.join("+");
        match times {
            Some(n) => format!("{t} ({n}×)"),
            None => t,
        }
    }

    /// The instruction for a step, written from templates (no AI): what was clicked or typed, in
    /// which window (named when it changed since the previous step).
    pub(super) fn steps_describe(&self, s: &Step, prev_window: Option<&str>) -> String {
        let name = s.element.name.trim().to_owned();
        let kind = recorder::control_kind(s.element.control_type);
        let arg = |k: &'static str, v: String| (k, FluentValue::from(v));
        let mut parts: Vec<String> = vec![];
        let window = s.window.trim();
        if !window.is_empty() && prev_window.is_none_or(|p| p != window) {
            parts.push(self.i18n.ta(
                "steps-auto-window",
                &[
                    arg("window", window.into()),
                    arg("waz", Self::article(window).into()),
                ],
            ));
        }
        if !s.keys.is_empty() {
            parts.push(
                self.i18n
                    .ta("steps-auto-keys", &[arg("keys", self.keys_text(&s.keys))]),
            );
        } else if s.screen.is_some() {
            let base = arg("name", name.clone());
            let az = arg("az", Self::article(&name).into());
            let key = match (name.is_empty(), s.right, s.double) {
                (false, true, _) => "steps-auto-right",
                (false, _, true) => "steps-auto-double",
                (false, _, _) => "steps-auto-click",
                (true, true, _) => "steps-auto-noname-right",
                (true, _, true) => "steps-auto-noname-double",
                (true, _, _) => "steps-auto-noname",
            };
            parts.push(self.i18n.ta(key, &[base, az, arg("kind", kind.into())]));
        }
        if s.secret {
            parts.push(self.i18n.t("steps-auto-type-secret"));
        } else if s.typed_hidden > 0 {
            parts.push(self.i18n.t("steps-auto-type-hidden"));
        } else if !s.typed.is_empty() {
            // typing without a click before it: name the field it went into
            let key = if s.screen.is_none() && !name.is_empty() {
                "steps-auto-type-in"
            } else {
                "steps-auto-type"
            };
            parts.push(self.i18n.ta(
                key,
                &[
                    arg("text", s.typed.clone()),
                    arg("name", name.clone()),
                    arg("az", Self::article(&name).into()),
                ],
            ));
        }
        if s.enter {
            parts.push(self.i18n.t("steps-auto-enter"));
        }
        if parts.is_empty() {
            parts.push(self.i18n.t("steps-desc-manual"));
        }
        parts.join(" ")
    }

    pub(super) fn steps_start(&mut self, ctx: &egui::Context) {
        match Recorder::start_opts(recorder::Options {
            screenshots: true,
            crop: if self.features.step_zoom {
                recorder::Crop::AroundClick
            } else if self.steps_opts.crop_window {
                recorder::Crop::Window
            } else {
                recorder::Crop::Screen
            },
            keyboard: true,
            typed_text: self.features.typed_text,
        }) {
            Ok(r) => {
                test_log("steps recording started");
                self.steps.rec = Some(r);
                self.steps.rec_paused = false;
                self.steps.bar_excluded = false;
                if self.steps.guide.steps.is_empty() && self.steps.path.is_none() {
                    self.steps.guide = self.steps_new_guide();
                }
                // the main window steps aside; only the small recorder bar stays on screen
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
            Err(e) => {
                self.error = Some((
                    self.i18n
                        .ta("steps-error", &[("error", FluentValue::from(e))]),
                    ctx.input(|i| i.time),
                ))
            }
        }
    }

    fn steps_take(&mut self, new: Vec<Step>) {
        for mut s in new {
            let prev = self.steps.guide.steps.last().map(|p| p.window.clone());
            // a new guide is named after the window the work starts in
            if prev.is_none()
                && self.steps.guide.title == self.i18n.t("steps-default-title")
                && !s.window.trim().is_empty()
            {
                self.steps.guide.title = self.i18n.ta(
                    "steps-auto-title",
                    &[("window", FluentValue::from(s.window.trim().to_owned()))],
                );
            }
            s.description = self.steps_describe(&s, prev.as_deref());
            test_log(&format!("step recorded: {} | {}", s.description, s.app));
            self.steps.guide.steps.push(s);
            self.steps.dirty = true;
        }
        self.steps.sync_thumbs();
    }

    pub(super) fn steps_stop(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.steps.rec.take() {
            let rest = r.stop();
            self.steps_take(rest);
            test_log(&format!(
                "steps recording stopped: {} steps",
                self.steps.guide.steps.len()
            ));
        }
        self.steps.sel = self.steps.guide.steps.len().saturating_sub(1);
        // every recording leaves a click-by-click text protocol next to the exports (switchable)
        if self.features.click_log && !self.steps.guide.steps.is_empty() {
            let path = self
                .folders
                .exports
                .join(format!("Phosframe_steps_{}.txt", local_stamp()));
            let t = ctx.input(|i| i.time);
            match self.write_click_log(&self.steps.guide.clone(), &path) {
                Ok(()) => {
                    test_log(&format!("click log {}", path.display()));
                    self.steps.note = Some((
                        self.i18n.ta(
                            "steps-log-saved",
                            &[("path", FluentValue::from(path.display().to_string()))],
                        ),
                        t,
                    ));
                }
                Err(e) => tracing::warn!("click log: {e}"),
            }
        }
        self.show_window(ctx);
        self.go(ctx, Page::Steps);
    }

    /// Every frame: collect recorded steps, drive the scripted test.
    pub(super) fn tick_steps(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.steps.rec else { return };
        let new = r.poll();
        if !new.is_empty() {
            self.steps_take(new);
        }
        if let Some(&(act, at)) = self.steps.auto_clicks.first()
            && Instant::now() >= at
        {
            self.steps.auto_clicks.remove(0);
            // safety: only ever click or type into the smoke test's own window
            let title = match act {
                AutoAct::Click(x, y) => recorder::probe(x, y).2,
                AutoAct::Keys(_) => {
                    use windows::Win32::UI::WindowsAndMessaging::{
                        GetForegroundWindow, GetWindowTextW,
                    };
                    let mut buf = [0u16; 256];
                    // SAFETY: plain query into a local buffer.
                    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buf) };
                    String::from_utf16_lossy(&buf[..n.max(0) as usize])
                }
            };
            if title != "SlipTest window" {
                test_log(&format!(
                    "steps: target is not the test window ({title}), aborting"
                ));
                self.steps.auto_clicks.clear();
                self.steps_auto_finish = Some(Instant::now());
                return;
            }
            match act {
                AutoAct::Click(x, y) => synth_click(x, y),
                AutoAct::Keys(k) => synth_keys(k),
            }
            if self.steps.auto_clicks.is_empty() {
                self.video.auto_stop_at = None;
                self.steps_auto_finish = Some(Instant::now() + Duration::from_millis(1500));
            }
        }
        if self.steps_auto_finish.is_some_and(|t| Instant::now() >= t) {
            self.steps_auto_finish = None;
            self.steps_stop(ctx);
            self.steps_auto_export(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(150));
    }

    /// Scripted self-test: export the recorded guide in every format.
    fn steps_auto_export(&mut self, _ctx: &egui::Context) {
        let labels = self.steps_labels();
        let dir = self.folders.exports.clone();
        let _ = std::fs::create_dir_all(&dir);
        let g = &self.steps.guide;
        let r = phosframe_steps::save(g, &dir.join("steps-test.phosguide"));
        test_log(&format!("guide saved {:?}", r.err()));
        for f in Format::ALL {
            let p = dir.join(format!("steps-test.{}", f.ext()));
            match phosframe_steps::export::export(g, &labels, &p) {
                Ok(()) => test_log(&format!(
                    "guide export {} {}",
                    f.ext(),
                    std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0)
                )),
                Err(e) => test_log(&format!("guide export {} error {e}", f.ext())),
            }
        }
        self.script.auto_wait = false;
    }

    /// Small always-on-top bar while recording (kept out of the step screenshots).
    pub(super) fn steps_bar(&mut self, ctx: &egui::Context) {
        if self.steps.rec.is_none() || self.bar_visible() {
            return;
        }
        let p = self.p;
        let anim = self.anim();
        let ppp = ctx.pixels_per_point();
        let mons = capture::monitors();
        let m = mons.iter().find(|m| m.primary).or(mons.first());
        let bar = vec2(
            if self.features.typed_text {
                520.0
            } else {
                420.0
            },
            44.0,
        );
        let pos = m
            .map(|m| {
                pos2(
                    (m.x as f32 + m.width as f32 / 2.0) / ppp - bar.x / 2.0,
                    m.y as f32 / ppp + 8.0,
                )
            })
            .unwrap_or(pos2(200.0, 8.0));
        let paused = self.steps.rec_paused;
        let n = self.steps.guide.steps.len();
        let l_count = self
            .i18n
            .ta("steps-count", &[("count", FluentValue::from(n))]);
        let l_pause = self.i18n.t(if paused {
            "video-resume"
        } else {
            "video-pause"
        });
        let l_now = self.i18n.t("steps-add-now");
        let l_done = self.i18n.t("steps-finish");
        let l_undo = self.i18n.t("steps-discard-last");
        let discard = self.features.discard_step;
        let typing = self.features.typed_text.then(|| {
            (
                self.i18n.t("steps-bar-typing"),
                self.i18n.t("steps-bar-typing-tip"),
            )
        });
        let mut act: u8 = 0;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(BAR_TITLE),
            egui::ViewportBuilder::default()
                .with_title(BAR_TITLE)
                .with_position(pos)
                .with_inner_size(bar)
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false),
            |ctx, _| {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
                            .inner_margin(egui::Margin::symmetric(10, 6)),
                    )
                    .show(
                        &mut egui::Ui::new(
                            ctx.clone(),
                            Id::unique("steps-bar"),
                            egui::UiBuilder::new().max_rect(ctx.content_rect()),
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                let blink = video_page::recording_dot(
                                    anim.enabled,
                                    paused,
                                    ctx.input(|i| i.time),
                                );
                                let (dot, _) =
                                    ui.allocate_exact_size(vec2(14.0, 30.0), Sense::hover());
                                if blink {
                                    ui.painter().circle_filled(
                                        dot.center(),
                                        6.0,
                                        if paused { p.warning } else { p.accent },
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(&l_count).font(mono(14.0)).color(p.text),
                                );
                                ui.add_space(8.0);
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    if paused { Icon::Steps } else { Icon::Timer },
                                    paused,
                                    true,
                                    &l_pause,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 1;
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Capture,
                                    false,
                                    !paused,
                                    &l_now,
                                    30.0,
                                )
                                .clicked()
                                {
                                    act = 2;
                                }
                                if discard
                                    && icon_button(
                                        ui,
                                        &p,
                                        &anim,
                                        Icon::Undo,
                                        false,
                                        n > 0,
                                        &l_undo,
                                        30.0,
                                    )
                                    .clicked()
                                {
                                    act = 4;
                                }
                                if let Some((t, tip)) = &typing {
                                    // typed text is recorded: always visible while recording
                                    ui.label(
                                        egui::RichText::new(t)
                                            .font(theme::font::num())
                                            .color(p.warning),
                                    )
                                    .on_hover_text(tip);
                                }
                                if button(
                                    ui,
                                    &p,
                                    &anim,
                                    BtnKind::Primary,
                                    Some(Icon::Rect),
                                    &l_done,
                                    true,
                                )
                                .clicked()
                                {
                                    act = 3;
                                }
                            });
                        },
                    );
            },
        );
        if !self.steps.bar_excluded {
            self.steps.bar_excluded = video_page::exclude_from_capture(BAR_TITLE);
        }
        self.steps_act(ctx, act);
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    /// A button of the step recorder bar (also used by the compact bar): 1 pause / resume,
    /// 2 step now, 3 finish, 4 discard the last step.
    pub(super) fn steps_act(&mut self, ctx: &egui::Context, act: u8) {
        let paused = self.steps.rec_paused;
        match act {
            1 => {
                self.steps.rec_paused = !paused;
                if let Some(r) = &self.steps.rec {
                    r.paused
                        .store(!paused, std::sync::atomic::Ordering::Relaxed);
                }
            }
            2 => {
                // whole screen under the pointer, without a click marker
                let (x, y) = capture::cursor_pos();
                match recorder::step_at(x, y) {
                    Ok(mut s) => {
                        s.description = self.i18n.t("steps-desc-manual");
                        self.steps.guide.steps.push(s);
                        self.steps.sync_thumbs();
                        self.steps.dirty = true;
                    }
                    Err(e) => tracing::warn!("manual step: {e}"),
                }
            }
            3 => self.steps_stop(ctx),
            // a mis-click: drop the last recorded step right away
            4 if self.features.discard_step && !self.steps.guide.steps.is_empty() => {
                let last = self.steps.guide.steps.len() - 1;
                phosframe_steps::remove_step(&mut self.steps.guide, last);
                self.steps.thumbs.pop();
                self.steps.preview = None;
                test_log("last step discarded");
            }
            _ => {}
        }
    }

    fn steps_open(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Phosframe guide", &["phosguide", "slipguide"])
            .set_directory(&self.folders.exports)
            .pick_file()
        else {
            return;
        };
        self.steps_load(ctx, &path);
    }

    pub(super) fn steps_load(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let path = path.to_path_buf();
        match phosframe_steps::load(&path) {
            Ok(g) => {
                self.steps.guide = g;
                self.steps.path = Some(path);
                self.steps.thumbs.clear();
                self.steps.sync_thumbs();
                self.steps.preview = None;
                self.steps.logo_tex = None;
                self.steps.sel = 0;
                self.steps.dirty = false;
                self.go(ctx, Page::Steps);
            }
            Err(e) => {
                self.error = Some((
                    self.i18n
                        .ta("editor-open-error", &[("error", FluentValue::from(e))]),
                    ctx.input(|i| i.time),
                ))
            }
        }
    }

    fn steps_save(&mut self, ctx: &egui::Context, ask: bool) {
        let path = match (&self.steps.path, ask) {
            (Some(p), false) => p.clone(),
            _ => {
                let name = format!("{}.phosguide", sanitize_name(&self.steps.guide.title));
                let Some(p) = rfd::FileDialog::new()
                    .add_filter("Phosframe guide", &["phosguide"])
                    .set_directory(&self.folders.exports)
                    .set_file_name(name)
                    .save_file()
                else {
                    return;
                };
                p
            }
        };
        let t = ctx.input(|i| i.time);
        match phosframe_steps::save(&self.steps.guide, &path) {
            Ok(()) => {
                self.steps.note = Some((
                    self.i18n.ta(
                        "editor-saved",
                        &[("path", FluentValue::from(path.display().to_string()))],
                    ),
                    t,
                ));
                self.steps.path = Some(path);
                self.steps.dirty = false;
            }
            Err(e) => {
                self.error = Some((
                    self.i18n
                        .ta("editor-save-error", &[("error", FluentValue::from(e))]),
                    t,
                ))
            }
        }
    }

    fn steps_export(&mut self, ctx: &egui::Context, f: Format) {
        let name = format!("{}.{}", sanitize_name(&self.steps.guide.title), f.ext());
        let Some(path) = rfd::FileDialog::new()
            .add_filter(f.name(), &[f.ext()])
            .set_directory(&self.folders.exports)
            .set_file_name(name)
            .save_file()
        else {
            return;
        };
        let g = self.steps.guide.clone();
        let labels = self.steps_labels();
        let tx = self.startup.events_tx.clone();
        let c2 = ctx.clone();
        self.steps.exporting = true;
        std::thread::spawn(move || {
            let r = phosframe_steps::export::export(&g, &labels, &path).map(|_| path);
            let _ = tx.send(ShellEvent::GuideExported(r));
            c2.request_repaint();
        });
    }

    /// The step pictures as a short MP4 (3 s a step), written on a worker thread.
    fn steps_export_mp4(&mut self, ctx: &egui::Context) {
        let name = format!("{}.mp4", sanitize_name(&self.steps.guide.title));
        let Some(path) = rfd::FileDialog::new()
            .add_filter("MP4", &["mp4"])
            .set_directory(&self.folders.exports)
            .set_file_name(name)
            .save_file()
        else {
            return;
        };
        let g = self.steps.guide.clone();
        let labels = self.steps_labels();
        let tx = self.startup.events_tx.clone();
        let c2 = ctx.clone();
        self.steps.exporting = true;
        std::thread::spawn(move || {
            let r = guide_mp4(&g, &labels, &path).map(|_| path);
            let _ = tx.send(ShellEvent::GuideExported(r));
            c2.request_repaint();
        });
    }

    /// Joins several saved guides (picked by the user, in the order picked / by name) into one manual.
    fn steps_manual(&mut self, ctx: &egui::Context) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Phosframe guide", &["phosguide", "slipguide"])
            .set_directory(&self.folders.exports)
            .pick_files()
        else {
            return;
        };
        let t = ctx.input(|i| i.time);
        let mut guides = vec![];
        for p in &paths {
            match phosframe_steps::load(p) {
                Ok(g) => guides.push(g),
                Err(e) => {
                    self.error = Some((
                        self.i18n
                            .ta("editor-open-error", &[("error", FluentValue::from(e))]),
                        t,
                    ));
                    return;
                }
            }
        }
        if guides.is_empty() {
            return;
        }
        self.steps_set_guide(
            ctx,
            phosframe_steps::merge(guides, &self.i18n.t("steps-manual-title")),
        );
    }

    /// Shows `g` as a new, unsaved guide.
    pub(super) fn steps_set_guide(&mut self, ctx: &egui::Context, g: Guide) {
        self.steps.guide = g;
        self.steps.path = None;
        self.steps.thumbs.clear();
        self.steps.sync_thumbs();
        self.steps.preview = None;
        self.steps.logo_tex = None;
        self.steps.sel = 0;
        self.steps.dirty = true;
        self.go(ctx, Page::Steps);
    }

    /// Opens the step picture (with its click marker burnt in) in the image editor.
    fn steps_edit_image(&mut self, ctx: &egui::Context, i: usize) {
        let Some(s) = self.steps.guide.steps.get(i) else {
            return;
        };
        let img = if self.steps.guide.highlight_clicks {
            phosframe_steps::annotated(s, i + 1, self.steps.guide.brand.color)
        } else {
            s.image.clone()
        };
        let title = format!("{} {}", self.i18n.t("steps-step"), i + 1);
        self.doc = Some(Doc::new(
            ctx,
            title,
            Arc::new(img),
            self.i18n.t("history-initial"),
        ));
        self.steps.editing = Some(i);
        self.go(ctx, Page::Editor);
    }

    /// Takes the edited picture back from the image editor into the step.
    pub(super) fn steps_apply_edit(&mut self, ctx: &egui::Context) {
        let (Some(i), Some(d)) = (self.steps.editing.take(), &self.doc) else {
            return;
        };
        let img = d.rendered();
        if let Some(s) = self.steps.guide.steps.get_mut(i) {
            s.image = img;
            s.click = None; // the marker is part of the picture now
            self.steps.invalidate(i);
            self.steps.dirty = true;
        }
        self.steps.sel = i;
        self.go(ctx, Page::Steps);
    }

    /// Windows shows notification banners right now: a reminder (with a button to Windows'
    /// "Do not disturb" settings) before a recording, so no banner ends up in the video or steps.
    /// Windows offers programs no supported way to switch "Do not disturb" on themselves.
    pub(super) fn dnd_reminder(&mut self, ui: &mut Ui) {
        if !self.features.mute_notifications || !crate::shell::notifications_shown() {
            return;
        }
        let p = self.p;
        let anim = self.anim();
        // in a narrow window the button goes to the next line instead of off the edge
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(self.i18n.t("dnd-reminder")).color(p.warning));
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Ghost,
                Some(Icon::Settings),
                &self.i18n.t("dnd-open"),
                true,
            )
            .clicked()
            {
                crate::shell::open_notification_settings();
            }
        });
        ui.add_space(space::S);
    }

    pub(super) fn page_steps(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        self.steps.sync_thumbs();
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t("steps-title"),
            Some(&self.i18n.t("steps-subtitle")),
        );
        self.dnd_reminder(ui);

        // toolbar
        let mut act: Option<&str> = None;
        let has = !self.steps.guide.steps.is_empty();
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Primary,
                Some(Icon::Steps),
                &self.i18n.t(if has {
                    "steps-record-more"
                } else {
                    "steps-record"
                }),
                self.steps.rec.is_none(),
            )
            .clicked()
            {
                act = Some("rec");
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                Some(Icon::Trash),
                &self.i18n.t("steps-new"),
                has,
            )
            .clicked()
            {
                act = Some("new");
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                Some(Icon::Open),
                &self.i18n.t("editor-open"),
                true,
            )
            .clicked()
            {
                act = Some("open");
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                Some(Icon::Save),
                &self.i18n.t("steps-save"),
                has,
            )
            .clicked()
            {
                act = Some("save");
            }
            if button(
                ui,
                &p,
                &anim,
                BtnKind::Secondary,
                None,
                &self.i18n.t("steps-save-as"),
                has,
            )
            .clicked()
            {
                act = Some("saveas");
            }
            ui.add_space(12.0);
            // formats: (action id, button / menu text, tooltip)
            let mut formats: Vec<(&'static str, String, String)> = Format::ALL
                .into_iter()
                .filter(|f| *f != Format::Gif || self.features.guide_animation)
                .map(|f| (f.ext(), f.ext().to_uppercase(), f.name().to_owned()))
                .collect();
            if self.features.guide_animation {
                formats.push(("mp4", "MP4".into(), self.i18n.t("steps-export-mp4")));
            }
            let can_export = has && !self.steps.exporting;
            if self.features.steps_export_menu {
                let r = button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Secondary,
                    Some(Icon::Export),
                    &format!("{} ▾", self.i18n.t("steps-export-menu")),
                    can_export,
                );
                egui::Popup::menu(&r).show(|ui| {
                    ui.set_min_width(220.0);
                    for (id, ext, name) in &formats {
                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new(format!("{ext}  ·  {name}"))
                                    .font(theme::font::body()),
                            ))
                            .clicked()
                        {
                            act = Some(id);
                            ui.close();
                        }
                    }
                });
            } else {
                ui.label(egui::RichText::new(self.i18n.t("steps-export")).color(p.text2));
                for (id, ext, name) in &formats {
                    if button(
                        ui,
                        &p,
                        &anim,
                        BtnKind::Secondary,
                        Some(Icon::Export),
                        ext,
                        can_export,
                    )
                    .on_hover_text(name)
                    .clicked()
                    {
                        act = Some(id);
                    }
                }
            }
            if self.features.guide_manual {
                ui.add_space(12.0);
                if button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Ghost,
                    Some(Icon::Open),
                    &self.i18n.t("steps-manual"),
                    !self.steps.exporting,
                )
                .on_hover_text(self.i18n.t("steps-manual-tip"))
                .clicked()
                {
                    act = Some("manual");
                }
            }
            if self.steps.exporting {
                ui.spinner();
            }
        });
        if let Some((msg, t)) = &self.steps.note
            && now - t < 8.0
        {
            ui.label(egui::RichText::new(msg).color(p.accent_dim));
        }
        match act {
            Some("rec") => return self.steps_start(&ctx),
            Some("new") => {
                self.steps.guide = self.steps_new_guide();
                self.steps.path = None;
                self.steps.thumbs.clear();
                self.steps.preview = None;
                self.steps.sel = 0;
                self.steps.dirty = false;
            }
            Some("open") => self.steps_open(&ctx),
            Some("save") => self.steps_save(&ctx, false),
            Some("saveas") => self.steps_save(&ctx, true),
            Some("mp4") => self.steps_export_mp4(&ctx),
            Some("manual") => self.steps_manual(&ctx),
            Some(ext) => {
                if let Some(f) = Format::ALL.into_iter().find(|f| f.ext() == ext) {
                    self.steps_export(&ctx, f);
                }
            }
            None => {}
        }
        if let Some(i) = self.steps.editing
            && self.doc.is_some()
        {
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                chip(
                    ui,
                    &p,
                    &format!("{} {}", self.i18n.t("steps-step"), i + 1),
                    p.warning,
                );
                ui.label(egui::RichText::new(self.i18n.t("steps-editing")).color(p.text2));
                if button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Primary,
                    Some(Icon::Undo),
                    &self.i18n.t("steps-apply-edit"),
                    true,
                )
                .clicked()
                {
                    self.steps_apply_edit(&ctx);
                }
            });
        }
        ui.add_space(space::M);

        if self.steps.guide.steps.is_empty() {
            // help + document settings are taller than a small window: they scroll
            egui::ScrollArea::vertical()
                .id_salt("steps-empty")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ascii_frame(ui, &p, &self.i18n.t("steps-help-title"), |ui| {
                        ui.set_width(ui.available_width().min(760.0));
                        for k in ["steps-help-1", "steps-help-2", "steps-help-3"] {
                            ui.label(
                                egui::RichText::new(format!("›  {}", self.i18n.t(k)))
                                    .color(p.text2),
                            );
                        }
                    });
                    ui.add_space(space::M);
                    self.steps_doc_settings(ui);
                });
            return;
        }

        let avail = ui.available_size();
        ui.horizontal_top(|ui| {
            // ---- step list
            let list_w = 300.0f32.min(avail.x * 0.32);
            ui.allocate_ui_with_layout(vec2(list_w, avail.y), Layout::top_down(Align::Min), |ui| {
                ui.set_width(list_w);
                egui::ScrollArea::vertical()
                    .id_salt("steps-list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.steps_list(ui, list_w));
            });
            ui.add_space(space::M);
            // ---- detail + document settings
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), avail.y),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("steps-detail")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            self.steps_detail(ui);
                            ui.add_space(space::L);
                            self.steps_doc_settings(ui);
                        });
                },
            );
        });
    }

    fn steps_list(&mut self, ui: &mut Ui, w: f32) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        let n = self.steps.guide.steps.len();
        let mut swap: Option<(usize, usize)> = None;
        let mut del: Option<usize> = None;
        for i in 0..n {
            if self.steps.thumbs[i].is_none() {
                let s = &self.steps.guide.steps[i];
                let img = if self.steps.guide.highlight_clicks {
                    phosframe_steps::annotated(s, i + 1, self.steps.guide.brand.color)
                } else {
                    s.image.clone()
                };
                self.steps.thumbs[i] = Some(texture(&ctx, &format!("step-thumb-{i}"), &img, 240));
            }
            if let Some((c, title)) = phosframe_steps::chapter_at(&self.steps.guide, i) {
                ui.add_space(if i == 0 { 0.0 } else { 6.0 });
                ui.label(
                    egui::RichText::new(format!("// {c}. {title}"))
                        .font(theme::font::num())
                        .color(p.accent_dim),
                );
                ui.add_space(2.0);
            }
            let sel = self.steps.sel == i;
            let fr = egui::Frame::new()
                .fill(if sel { p.raised } else { p.panel })
                .stroke(Stroke::new(
                    1.0,
                    if sel {
                        p.accent.gamma_multiply(0.7)
                    } else {
                        p.border
                    },
                ))
                .corner_radius(radius::M)
                .inner_margin(egui::Margin::same(6));
            let resp = fr
                .show(ui, |ui| {
                    ui.set_width(w - 14.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{:>2}", i + 1))
                                .font(mono(15.0))
                                .color(p.accent),
                        );
                        if let Some(t) = &self.steps.thumbs[i] {
                            let sz = t.resolution_vec2();
                            let s = (84.0 / sz.x).min(52.0 / sz.y);
                            let r = ui.add(egui::Image::new(t).fit_to_exact_size(sz * s));
                            widgets::crt_hole(ui.ctx(), r.rect.intersect(ui.clip_rect()));
                        }
                        ui.vertical(|ui| {
                            let d = &self.steps.guide.steps[i].description;
                            let short: String = d.chars().take(70).collect();
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(if d.chars().count() > 70 {
                                        format!("{short}…")
                                    } else {
                                        short
                                    })
                                    .color(p.text)
                                    .size(12.0),
                                )
                                .wrap(),
                            );
                            ui.horizontal(|ui| {
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Up,
                                    false,
                                    i > 0,
                                    &self.i18n.t("steps-up"),
                                    20.0,
                                )
                                .clicked()
                                {
                                    swap = Some((i, i - 1));
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Down,
                                    false,
                                    i + 1 < n,
                                    &self.i18n.t("steps-down"),
                                    20.0,
                                )
                                .clicked()
                                {
                                    swap = Some((i, i + 1));
                                }
                                if icon_button(
                                    ui,
                                    &p,
                                    &anim,
                                    Icon::Trash,
                                    false,
                                    true,
                                    &self.i18n.t("steps-delete"),
                                    20.0,
                                )
                                .clicked()
                                {
                                    del = Some(i);
                                }
                            });
                        });
                    });
                })
                .response;
            if resp.interact(Sense::click()).clicked() {
                self.steps.sel = i;
            }
            ui.add_space(4.0);
        }
        if let Some((a, b)) = swap {
            self.steps.guide.steps.swap(a, b);
            self.steps.thumbs = vec![None; n]; // numbers on the pictures change
            self.steps.preview = None;
            if self.steps.sel == a {
                self.steps.sel = b;
            }
            self.steps.dirty = true;
        }
        if let Some(i) = del {
            phosframe_steps::remove_step(&mut self.steps.guide, i);
            self.steps.thumbs = vec![None; n - 1];
            self.steps.preview = None;
            self.steps.sel = self.steps.sel.min(n.saturating_sub(2));
            if self.steps.editing == Some(i) {
                self.steps.editing = None;
            }
            self.steps.dirty = true;
        }
    }

    fn steps_detail(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        let i = self.steps.sel.min(self.steps.guide.steps.len() - 1);
        let hl = self.steps.guide.highlight_clicks;
        if !matches!(&self.steps.preview, Some((j, h, _)) if *j == i && *h == hl) {
            let s = &self.steps.guide.steps[i];
            let img = if hl {
                phosframe_steps::annotated(s, i + 1, self.steps.guide.brand.color)
            } else {
                s.image.clone()
            };
            self.steps.preview = Some((i, hl, texture(&ctx, "step-preview", &img, 1600)));
        }
        ascii_frame(
            ui,
            &p,
            &format!("{} {}", self.i18n.t("steps-step").to_uppercase(), i + 1),
            |ui| {
                ui.set_width(ui.available_width());
                let s = &mut self.steps.guide.steps[i];
                ui.label(
                    egui::RichText::new(self.i18n.t("steps-description"))
                        .color(p.text2)
                        .size(12.0),
                );
                let r = ui.add(
                    egui::TextEdit::multiline(&mut s.description)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                phosframe_ui::widgets::name(&r, &self.i18n.t("steps-description"));
                if r.changed() {
                    self.steps.dirty = true;
                }
                let info = [s.app.as_str(), s.element.name.as_str()]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" · ");
                if !info.is_empty() {
                    ui.label(
                        egui::RichText::new(info)
                            .font(theme::font::label())
                            .color(p.text3),
                    );
                }
                if self.features.guide_tips {
                    ui.add_space(space::S);
                    let kinds = [
                        (None, "steps-tip-none"),
                        (Some(TipKind::Tip), "steps-tip-tip"),
                        (Some(TipKind::Warning), "steps-tip-warning"),
                        (Some(TipKind::Note), "steps-tip-note"),
                    ];
                    let mut kind = s.tip.as_ref().map(|t| t.kind);
                    let before = kind;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(self.i18n.t("steps-tip-block"))
                                .color(p.text2)
                                .size(12.0),
                        );
                        let cur = kinds
                            .iter()
                            .find(|(k, _)| *k == kind)
                            .map(|(_, l)| *l)
                            .unwrap_or("steps-tip-none");
                        let r = egui::ComboBox::from_id_salt("tip-kind")
                            .selected_text(self.i18n.t(cur))
                            .show_ui(ui, |ui| {
                                for (k, l) in kinds {
                                    ui.selectable_value(&mut kind, k, self.i18n.t(l));
                                }
                            });
                        phosframe_ui::widgets::name(&r.response, &self.i18n.t("steps-tip-block"));
                    });
                    if kind != before {
                        self.steps.dirty = true;
                        s.tip = kind.map(|k| Tip {
                            kind: k,
                            text: s.tip.take().map(|t| t.text).unwrap_or_default(),
                        });
                    }
                    let tip_name = self.i18n.t("steps-tip-block");
                    if let Some(tip) = s.tip.as_mut()
                        && {
                            let r = ui.add(
                                egui::TextEdit::multiline(&mut tip.text)
                                    .hint_text(self.i18n.t("steps-tip-hint"))
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            phosframe_ui::widgets::name(&r, &tip_name);
                            r.changed()
                        }
                    {
                        self.steps.dirty = true;
                    }
                }
                ui.add_space(space::S);
                if let Some((_, _, t)) = &self.steps.preview {
                    let sz = t.resolution_vec2();
                    let s = (ui.available_width() / sz.x).min(520.0 / sz.y).min(1.0);
                    let r = ui.add(egui::Image::new(t).fit_to_exact_size(sz * s));
                    widgets::crt_hole(ui.ctx(), r.rect.intersect(ui.clip_rect()));
                }
                ui.add_space(space::S);
                if button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Secondary,
                    Some(Icon::Editor),
                    &self.i18n.t("steps-edit-image"),
                    true,
                )
                .clicked()
                {
                    self.steps_edit_image(&ctx, i);
                }
            },
        );
    }

    fn steps_doc_settings(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let ctx = ui.ctx().clone();
        let mut changed_brand = false;
        ascii_frame(ui, &p, &self.i18n.t("steps-document"), |ui| {
            ui.set_width(ui.available_width().min(760.0));
            let g = &mut self.steps.guide;
            // the value column starts where it does in Settings (300 pt label + spacing)
            egui::Grid::new("steps-doc")
                .num_columns(2)
                .spacing(vec2(14.0, 8.0))
                .show(ui, |ui| {
                    grid_label(ui, &self.i18n.t("steps-doc-title"), p.text);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut g.title)
                            .desired_width(ui.available_width().min(420.0)),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("steps-doc-title"));
                    if r.changed() {
                        self.steps.dirty = true;
                    }
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-intro"), p.text);
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut g.intro)
                            .desired_rows(2)
                            .desired_width(ui.available_width().min(420.0)),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("steps-intro"));
                    if r.changed() {
                        self.steps.dirty = true;
                    }
                    ui.end_row();
                    for (n, (start, title)) in g.chapters.iter_mut().enumerate() {
                        let chapter = format!(
                            "{} {} ({} {})",
                            self.i18n.t("steps-chapter"),
                            n + 1,
                            self.i18n.t("steps-step"),
                            *start + 1
                        );
                        grid_label(ui, &chapter, p.text);
                        let r = ui.add(
                            egui::TextEdit::singleline(title)
                                .desired_width(ui.available_width().min(420.0)),
                        );
                        phosframe_ui::widgets::name(&r, &chapter);
                        if r.changed() {
                            self.steps.dirty = true;
                        }
                        ui.end_row();
                    }
                    grid_label(ui, &self.i18n.t("steps-template"), p.text);
                    ui.horizontal(|ui| {
                        for t in [Template::Classic, Template::Compact, Template::Branded] {
                            if ui
                                .selectable_label(
                                    g.template == t,
                                    self.i18n.t(&format!("steps-tpl-{}", template_key(t))),
                                )
                                .clicked()
                            {
                                g.template = t;
                                changed_brand = true;
                            }
                        }
                    });
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-highlight"), p.text);
                    let mut hl = g.highlight_clicks;
                    if widgets::toggle_named(
                        ui,
                        &p,
                        &anim,
                        &mut hl,
                        &self.i18n.t("steps-highlight"),
                    )
                    .changed()
                    {
                        g.highlight_clicks = hl;
                        self.steps.thumbs = vec![None; g.steps.len()];
                        changed_brand = true;
                    }
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-crop-window"), p.text);
                    widgets::toggle_named(
                        ui,
                        &p,
                        &anim,
                        &mut self.steps_opts.crop_window,
                        &self.i18n.t("steps-crop-window"),
                    );
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-company"), p.text);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut g.brand.company)
                            .desired_width(ui.available_width().min(300.0)),
                    );
                    phosframe_ui::widgets::name(&r, &self.i18n.t("steps-company"));
                    if r.changed() {
                        changed_brand = true;
                    }
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-color"), p.text);
                    let mut c = g.brand.color;
                    if ui.color_edit_button_srgb(&mut c).changed() {
                        g.brand.color = c;
                        self.steps.thumbs = vec![None; g.steps.len()];
                        self.steps.preview = None;
                        changed_brand = true;
                    }
                    ui.end_row();
                    grid_label(ui, &self.i18n.t("steps-logo"), p.text);
                    ui.horizontal(|ui| {
                        if let Some(l) = &g.brand.logo_png {
                            if self.steps.logo_tex.is_none()
                                && let Ok(img) = image::load_from_memory(l)
                            {
                                self.steps.logo_tex =
                                    Some(texture(&ctx, "steps-logo", &img.to_rgba8(), 160));
                            }
                            if let Some(t) = &self.steps.logo_tex {
                                let sz = t.resolution_vec2();
                                ui.add(
                                    egui::Image::new(t)
                                        .fit_to_exact_size(sz * (32.0 / sz.y).min(1.0)),
                                );
                            }
                        }
                        if button(
                            ui,
                            &p,
                            &anim,
                            BtnKind::Secondary,
                            Some(Icon::Open),
                            &self.i18n.t("steps-logo-choose"),
                            true,
                        )
                        .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("PNG / JPEG", &["png", "jpg", "jpeg", "bmp"])
                                .pick_file()
                            && let Some(bytes) = load_logo(&path)
                        {
                            g.brand.logo_png = Some(bytes);
                            self.steps_opts.logo = Some(path);
                            self.steps.logo_tex = None;
                            changed_brand = true;
                        }
                        if g.brand.logo_png.is_some()
                            && button(
                                ui,
                                &p,
                                &anim,
                                BtnKind::Ghost,
                                None,
                                &self.i18n.t("steps-logo-clear"),
                                true,
                            )
                            .clicked()
                        {
                            g.brand.logo_png = None;
                            self.steps_opts.logo = None;
                            self.steps.logo_tex = None;
                            changed_brand = true;
                        }
                    });
                    ui.end_row();
                });
            ui.label(
                egui::RichText::new(self.i18n.t("steps-brand-note"))
                    .color(p.text3)
                    .size(11.0),
            );
        });
        if changed_brand {
            // remembered as defaults for the next guide
            let g = &self.steps.guide;
            self.steps_opts.company = g.brand.company.clone();
            self.steps_opts.color = g.brand.color;
            self.steps_opts.template = template_key(g.template).into();
            self.steps_opts.highlight_clicks = g.highlight_clicks;
            self.steps.dirty = true;
        }
    }
}

/// Logo file → PNG bytes (any readable image, limited to 600 px).
/// The step pictures of `g` as a short MP4, 3 s a step.
pub(super) fn guide_mp4(g: &Guide, labels: &Labels, path: &std::path::Path) -> Result<(), String> {
    let slides = phosframe_steps::export::slides(g, labels, 1920);
    phosframe_video::edit::images_to_video(&slides, 3.0, 30, None, path)
}

fn load_logo(path: &std::path::Path) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let img = if img.width() > 600 || img.height() > 600 {
        img.thumbnail(600, 600)
    } else {
        img
    };
    let mut v = vec![];
    img.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
        .ok()?;
    Some(v)
}

fn sanitize_name(s: &str) -> String {
    let n: String = s
        .chars()
        .map(|c| {
            if r#"\/:*?"<>|"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_end_matches('.').to_owned();
    if n.is_empty() {
        "Phosframe_guide".into()
    } else {
        n
    }
}

/// A label cell of the Document grid: a fixed 294 pt column that wraps, so the value column
/// starts where it does in Settings and a long (German) label never pushes it off the panel.
fn grid_label(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.allocate_ui_with_layout(
        vec2(294.0, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(294.0);
            ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
        },
    );
}
