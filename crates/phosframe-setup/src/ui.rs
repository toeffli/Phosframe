//! Installer / uninstaller window in the Phosframe "Phosphor" design (same design system as the app).

use crate::ops::{self, Failure, Identity, Options, Record};
use crate::{Args, VERSION};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Id, Sense, Stroke, Ui, ViewportCommand, pos2, vec2,
};
use fluent_bundle::FluentValue;
use phosframe_i18n::{I18n, Lang};
use phosframe_ui::theme::{self, Palette, ThemeMode, bold, mono, sans, space};
use phosframe_ui::widgets::{self, Anim, BtnKind, ascii_frame, button};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn setup_ftl(l: Lang) -> &'static str {
    match l {
        Lang::Hu => include_str!("../../../i18n/hu/setup.ftl"),
        Lang::En => include_str!("../../../i18n/en/setup.ftl"),
        Lang::De => include_str!("../../../i18n/de/setup.ftl"),
    }
}

/// Plain Windows message box (used before the window exists).
pub fn message(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    // SAFETY: owned strings for the call.
    unsafe {
        MessageBoxW(
            None,
            &windows::core::HSTRING::from(text),
            &windows::core::HSTRING::from("Phosframe"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Welcome,
    Location,
    Options,
    Working,
    Done,
    Failed,
    Uninstall,
}

#[derive(Default)]
struct Progress {
    fraction: f32,
    step: String,
    result: Option<Result<(), Failure>>,
}

struct Wizard {
    i18n: I18n,
    p: Palette,
    page: Page,
    t0: f64,
    ident: Identity,
    opts: Options,
    /// Path typed / picked for each mode, so switching modes does not lose a custom folder.
    custom_dir: [Option<PathBuf>; 2],
    previous: Option<Record>,
    zip: Arc<Vec<u8>>,
    setup_exe: Arc<Vec<u8>>,
    exe: PathBuf,
    size: (u64, usize),
    progress: Arc<Mutex<Progress>>,
    launch: bool,
    crt: bool,
    exit_code: Arc<Mutex<i32>>,
    // uninstall
    uninstall: Option<(Record, PathBuf)>,
    keep_data: bool,
    start_now: bool,
}

pub fn run_install(
    args: Args,
    ident: Identity,
    zip: Vec<u8>,
    setup_exe: Vec<u8>,
    exe: PathBuf,
) -> i32 {
    let previous = ops::existing(&ident);
    // first install after the rename: start from the choices made for SlipTöff
    let legacy = previous
        .is_none()
        .then(|| ops::legacy_options(&ident))
        .flatten();
    let lang = args
        .lang
        .as_deref()
        .and_then(Lang::from_code)
        .or_else(|| {
            previous
                .as_ref()
                .and_then(|r| Lang::from_code(&r.options.lang))
        })
        .or_else(|| legacy.as_ref().and_then(|o| Lang::from_code(&o.lang)))
        .unwrap_or_else(Lang::detect_system);
    let mut opts = previous
        .as_ref()
        .map(|r| r.options.clone())
        .or(legacy)
        .unwrap_or_else(|| {
            let mut o = args.options(&ident);
            o.assoc = true;
            o
        });
    if args.dir.is_some() || args.machine.is_some() || args.tasks.is_some() {
        opts = args.options(&ident);
    }
    opts.lang = lang.code().into();
    let size = crate::payload::size(&zip).unwrap_or((0, 0));
    let start_now = args.start_install;
    let w = Wizard {
        i18n: I18n::embedded(lang, setup_ftl),
        p: Palette::for_mode(ThemeMode::Dark),
        page: if start_now {
            Page::Working
        } else {
            Page::Welcome
        },
        t0: 0.0,
        ident,
        custom_dir: [None, None],
        opts,
        previous,
        zip: Arc::new(zip),
        setup_exe: Arc::new(setup_exe),
        exe,
        size,
        progress: Default::default(),
        launch: !args.no_launch,
        crt: true,
        exit_code: Arc::new(Mutex::new(2)),
        uninstall: None,
        keep_data: true,
        start_now,
    };
    show(w)
}

pub fn run_uninstall(rec: Record, ident: Identity, exe: PathBuf, dir: PathBuf) -> i32 {
    let lang = Lang::from_code(&rec.options.lang).unwrap_or_else(Lang::detect_system);
    let w = Wizard {
        i18n: I18n::embedded(lang, setup_ftl),
        p: Palette::for_mode(ThemeMode::Dark),
        page: Page::Uninstall,
        t0: 0.0,
        ident,
        custom_dir: [None, None],
        opts: rec.options.clone(),
        previous: Some(rec.clone()),
        zip: Arc::new(vec![]),
        setup_exe: Arc::new(vec![]),
        exe,
        size: (0, 0),
        progress: Default::default(),
        launch: false,
        crt: true,
        exit_code: Arc::new(Mutex::new(2)),
        uninstall: Some((rec, dir)),
        keep_data: true,
        start_now: false,
    };
    show(w)
}

fn show(w: Wizard) -> i32 {
    let code = w.exit_code.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(w.i18n.t("setup-title"))
            .with_inner_size([820.0, 560.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_icon(egui::IconData {
                rgba: phosframe_ui::icon::rgba(64),
                width: 64,
                height: 64,
            }),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let title = w.i18n.t("setup-title");
    let r = eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            theme::apply(&cc.egui_ctx, ThemeMode::Dark);
            Ok(Box::new(w))
        }),
    );
    if let Err(e) = r {
        ops::log(&format!("window: {e}"));
        message(&format!("Phosframe Setup: {e}"));
        return 1;
    }
    *code.lock().map(|c| *c).as_ref().unwrap_or(&1)
}

impl Wizard {
    fn anim(&self) -> Anim {
        Anim { enabled: true }
    }

    fn go(&mut self, ctx: &egui::Context, page: Page) {
        self.page = page;
        self.t0 = ctx.input(|i| i.time);
    }

    fn set_lang(&mut self, l: Lang) {
        self.i18n.lang = l;
        self.opts.lang = l.code().into();
    }

    fn mode_dir(&self, machine: bool) -> PathBuf {
        self.custom_dir[machine as usize]
            .clone()
            .unwrap_or_else(|| ops::default_dir(machine, &self.ident))
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        // a per-machine install needs administrator rights: restart elevated and hand over the choices
        if self.opts.machine && !ops::is_admin() {
            let mut a = vec!["--elevated".to_string(), "--start-install".to_string()];
            a.extend(crate::option_args(&self.opts));
            if !self.launch {
                a.push("--no-launch".into());
            }
            match crate::run(&self.exe, &a, true, false) {
                Ok(_) => {
                    *self.exit_code.lock().expect("lock") = 0;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Err(_) => {
                    self.progress.lock().expect("lock").result =
                        Some(Err(Failure::Other(self.i18n.t("fail-elevation"))));
                    self.go(ctx, Page::Failed);
                }
            }
            return;
        }
        self.go(ctx, Page::Working);
        let (zip, me, o, ident, prog, c2) = (
            self.zip.clone(),
            self.setup_exe.clone(),
            self.opts.clone(),
            self.ident.clone(),
            self.progress.clone(),
            ctx.clone(),
        );
        *prog.lock().expect("lock") = Progress::default();
        std::thread::spawn(move || {
            let r = ops::install(&zip, &me, &o, &ident, VERSION, &mut |f, s| {
                if let Ok(mut p) = prog.lock() {
                    p.fraction = f;
                    p.step = s.to_owned();
                }
                c2.request_repaint();
            });
            if let Ok(mut p) = prog.lock() {
                p.result = Some(r);
            }
            c2.request_repaint();
        });
    }

    fn start_uninstall(&mut self, ctx: &egui::Context) {
        let Some((rec, _)) = self.uninstall.clone() else {
            return;
        };
        self.go(ctx, Page::Working);
        let (prog, c2, purge) = (self.progress.clone(), ctx.clone(), !self.keep_data);
        std::thread::spawn(move || {
            let r = ops::uninstall(&rec, purge, &mut |f, s| {
                if let Ok(mut p) = prog.lock() {
                    p.fraction = f;
                    p.step = s.to_owned();
                }
                c2.request_repaint();
            });
            if let Ok(mut p) = prog.lock() {
                p.result = Some(r);
            }
            c2.request_repaint();
        });
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        let p = self.p;
        let rect = ui.max_rect();
        let bar = ui.interact(rect, Id::unique("setup-drag"), Sense::click_and_drag());
        if bar.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let painter = ui.painter();
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, p.border),
        );
        let (x, cy) = (rect.left() + 16.0, rect.center().y);
        painter.rect_filled(
            egui::Rect::from_min_size(pos2(x, cy - 8.0), vec2(4.0, 16.0)),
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
            1.0,
        );
        painter.text(
            pos2(x + 110.0, cy),
            Align2::LEFT_CENTER,
            self.i18n.t("setup-title"),
            sans(12.0),
            p.text3,
        );
        let busy = self.page == Page::Working;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(10.0, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                let anim = self.anim();
                if widgets::icon_button(
                    ui,
                    &p,
                    &anim,
                    widgets::Icon::Close,
                    false,
                    !busy,
                    &self.i18n.t("btn-cancel"),
                    28.0,
                )
                .clicked()
                {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
                ui.add_space(6.0);
                if ui
                    .selectable_label(self.crt, egui::RichText::new("CRT").font(mono(11.0)))
                    .on_hover_text(self.i18n.t("crt-toggle"))
                    .clicked()
                {
                    self.crt = !self.crt;
                }
                ui.add_space(10.0);
                if !busy {
                    for l in Lang::ALL.iter().rev() {
                        if ui
                            .selectable_label(
                                self.i18n.lang == *l,
                                egui::RichText::new(l.code().to_uppercase()).font(mono(11.0)),
                            )
                            .clicked()
                        {
                            self.set_lang(*l);
                        }
                    }
                }
            },
        );
    }

    /// Left column: logo and the list of steps.
    fn side(&self, ui: &mut Ui) {
        let p = self.p;
        let t = ui.input(|i| i.time);
        let cell = 2.2;
        let reveal = ((t - 0.1) / 1.2).clamp(0.0, 1.0) as f32;
        if reveal < 1.0 {
            ui.ctx().request_repaint();
        }
        let size = widgets::logo_size(cell);
        let (r, _) = ui.allocate_exact_size(size + vec2(0.0, 8.0), Sense::hover());
        widgets::paint_logo(ui.painter(), r.min, cell, &p, reveal, true);
        ui.label(
            egui::RichText::new(format!("v{VERSION}"))
                .font(mono(11.0))
                .color(p.text3),
        );
        ui.add_space(space::XL);
        let steps: &[(Page, &str)] = if self.uninstall.is_some() {
            &[
                (Page::Uninstall, "nav-uninstall"),
                (Page::Working, "nav-working"),
                (Page::Done, "nav-done"),
            ]
        } else {
            &[
                (Page::Welcome, "nav-welcome"),
                (Page::Location, "nav-location"),
                (Page::Options, "nav-options"),
                (Page::Working, "nav-working"),
                (Page::Done, "nav-done"),
            ]
        };
        let cur = steps
            .iter()
            .position(|(pg, _)| {
                *pg == self.page || (self.page == Page::Failed && *pg == Page::Working)
            })
            .unwrap_or(0);
        for (i, (_, key)) in steps.iter().enumerate() {
            let (mark, c) = if i < cur {
                ("■", p.accent_dim)
            } else if i == cur {
                ("▶", p.accent)
            } else {
                ("□", p.text3)
            };
            ui.label(
                egui::RichText::new(format!("{mark} {}", self.i18n.t(key)))
                    .font(mono(12.5))
                    .color(c),
            );
            ui.add_space(4.0);
        }
    }

    fn footer(&mut self, ui: &mut Ui, back: Option<Page>, next: Option<(&str, bool)>) -> bool {
        let p = self.p;
        let anim = self.anim();
        let mut clicked = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some((key, enabled)) = next
                && button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Primary,
                    None,
                    &self.i18n.t(key),
                    enabled,
                )
                .clicked()
            {
                clicked = true;
            }
            if let Some(b) = back
                && button(
                    ui,
                    &p,
                    &anim,
                    BtnKind::Ghost,
                    None,
                    &self.i18n.t("btn-back"),
                    true,
                )
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.go(&ctx, b);
            }
        });
        clicked
    }

    fn page_welcome(&mut self, ui: &mut Ui) {
        let p = self.p;
        widgets::section_title(ui, &p, &self.i18n.t("welcome-title"), None);
        ui.label(
            egui::RichText::new(
                self.i18n
                    .ta("welcome-text", &[("version", FluentValue::from(VERSION))]),
            )
            .color(p.text),
        );
        ui.add_space(space::M);
        if let Some(prev) = &self.previous {
            ascii_frame(ui, &p, "UPDATE", |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(self.i18n.ta(
                        "upgrade-text",
                        &[
                            ("old", FluentValue::from(prev.version.clone())),
                            ("new", FluentValue::from(VERSION)),
                        ],
                    ))
                    .color(p.text),
                );
            });
            ui.add_space(space::M);
        }
        ui.label(egui::RichText::new(self.i18n.t("lang-label")).color(p.text2));
        ui.horizontal(|ui| {
            for l in Lang::ALL {
                if ui
                    .selectable_label(self.i18n.lang == l, l.native_name())
                    .clicked()
                {
                    self.set_lang(l);
                }
            }
        });
        ui.add_space(space::M);
        ui.label(
            egui::RichText::new(self.i18n.t("welcome-license"))
                .small()
                .color(p.text3),
        );
    }

    fn page_location(&mut self, ui: &mut Ui) {
        let p = self.p;
        widgets::section_title(ui, &p, &self.i18n.t("loc-title"), None);
        for machine in [false, true] {
            let sel = self.opts.machine == machine;
            let key = if machine { "loc-machine" } else { "loc-user" };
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
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10));
            let r = fr
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}",
                            if sel { "◉" } else { "○" },
                            self.i18n.t(key)
                        ))
                        .font(bold(14.0))
                        .color(if sel { p.accent } else { p.text }),
                    );
                    ui.label(
                        egui::RichText::new(self.i18n.t(&format!("{key}-desc")))
                            .small()
                            .color(p.text2),
                    );
                })
                .response;
            if r.interact(Sense::click()).clicked() && !sel {
                self.custom_dir[self.opts.machine as usize] = Some(self.opts.dir.clone());
                self.opts.machine = machine;
                self.opts.dir = self.mode_dir(machine);
                if !machine {
                    self.opts.printer = false;
                    self.opts.ocr_hu = false;
                }
            }
            ui.add_space(6.0);
        }
        ui.add_space(space::S);
        ui.label(egui::RichText::new(self.i18n.t("loc-folder")).color(p.text2));
        ui.horizontal(|ui| {
            let mut s = self.opts.dir.display().to_string();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut s)
                        .desired_width(ui.available_width() - 120.0)
                        .font(mono(12.0)),
                )
                .changed()
            {
                self.opts.dir = PathBuf::from(s);
            }
            if ui.button(self.i18n.t("btn-browse")).clicked()
                && let Some(d) = rfd::FileDialog::new()
                    .set_directory(self.opts.dir.parent().unwrap_or(&self.opts.dir))
                    .pick_folder()
            {
                // installing straight into a chosen folder would mix files: always use a Phosframe subfolder
                self.opts.dir = if d.ends_with(&self.ident.name) {
                    d
                } else {
                    d.join(&self.ident.name)
                };
            }
        });
        let mb = self.size.0 as f64 / 1_048_576.0;
        ui.label(
            egui::RichText::new(self.i18n.ta(
                "loc-space",
                &[("size", FluentValue::from(format!("{mb:.0}")))],
            ))
            .small()
            .color(p.text3),
        );
        if let Some(k) = ops::target_problem(&self.opts.dir, self.opts.machine, &self.ident) {
            ui.label(egui::RichText::new(self.i18n.t(k)).color(p.danger));
        }
        if self.opts.machine && !ops::is_admin() {
            ui.label(
                egui::RichText::new(self.i18n.t("loc-admin-note"))
                    .small()
                    .color(p.warning),
            );
        }
    }

    fn page_options(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        widgets::section_title(ui, &p, &self.i18n.t("opt-title"), None);
        let row = |ui: &mut Ui,
                   label: String,
                   desc: Option<String>,
                   v: &mut bool,
                   enabled: bool| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    widgets::toggle_named(ui, &p, &anim, v, &label)
                });
                ui.vertical(|ui| {
                    let text =
                        egui::RichText::new(label).color(if enabled { p.text } else { p.text3 });
                    if enabled {
                        widgets::toggle_label(ui, v, text);
                    } else {
                        ui.label(text);
                    }
                    if let Some(d) = desc {
                        ui.label(egui::RichText::new(d).small().color(p.text3));
                    }
                });
            });
            ui.add_space(6.0);
        };
        let mut always = true;
        row(ui, self.i18n.t("opt-startmenu"), None, &mut always, false);
        row(
            ui,
            self.i18n.t("opt-desktop"),
            None,
            &mut self.opts.desktop,
            true,
        );
        row(
            ui,
            self.i18n.t("opt-autostart"),
            None,
            &mut self.opts.autostart,
            true,
        );
        row(
            ui,
            self.i18n.t("opt-assoc"),
            None,
            &mut self.opts.assoc,
            true,
        );
        let m = self.opts.machine;
        let only = |k: &str| {
            Some(if m {
                self.i18n.t(k)
            } else {
                format!("{} {}", self.i18n.t(k), self.i18n.t("opt-machine-only"))
            })
        };
        let (pd, od) = (only("opt-printer-desc"), only("opt-ocr-desc"));
        row(
            ui,
            self.i18n.t("opt-printer"),
            pd,
            &mut self.opts.printer,
            m,
        );
        row(ui, self.i18n.t("opt-ocr"), od, &mut self.opts.ocr_hu, m);
    }

    fn page_working(&mut self, ui: &mut Ui) {
        let p = self.p;
        let (frac, step, done) = {
            let g = self.progress.lock().expect("lock");
            (g.fraction, g.step.clone(), g.result.is_some())
        };
        widgets::section_title(
            ui,
            &p,
            &self.i18n.t(if self.uninstall.is_some() {
                "un-working"
            } else {
                "inst-title"
            }),
            None,
        );
        ui.add_space(space::L);
        // ASCII progress bar
        let cells = 40;
        let full = (frac * cells as f32).round() as usize;
        let bar = format!(
            "[{}{}] {:>3}%",
            "█".repeat(full),
            "·".repeat(cells - full),
            (frac * 100.0) as u32
        );
        let r = ui.label(egui::RichText::new(bar).font(mono(15.0)).color(p.accent));
        widgets::glow_rect(ui.painter(), r.rect, 4, p.accent, 0.25);
        ui.add_space(space::S);
        if !step.is_empty() {
            ui.label(
                egui::RichText::new(format!("> {}", self.i18n.t(&step)))
                    .font(mono(12.0))
                    .color(p.text2),
            );
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        if done {
            let r = self.progress.lock().expect("lock").result.take();
            let ctx = ui.ctx().clone();
            match r {
                Some(Ok(())) => {
                    *self.exit_code.lock().expect("lock") = 0;
                    if let Some((rec, dir)) = &self.uninstall {
                        ops::delete_later(dir, rec, std::slice::from_ref(&self.exe));
                    }
                    self.go(&ctx, Page::Done);
                }
                other => {
                    let code = if matches!(other, Some(Err(Failure::Running(_)))) {
                        4
                    } else {
                        1
                    };
                    *self.exit_code.lock().expect("lock") = code;
                    self.progress.lock().expect("lock").result = other;
                    self.go(&ctx, Page::Failed);
                }
            }
        }
    }

    fn page_done(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        if self.uninstall.is_some() {
            widgets::section_title(ui, &p, &self.i18n.t("un-done"), None);
            ui.label(
                egui::RichText::new(self.i18n.t(if self.keep_data {
                    "un-done-kept"
                } else {
                    "un-done-purged"
                }))
                .color(p.text),
            );
            return;
        }
        widgets::section_title(ui, &p, &self.i18n.t("done-title"), None);
        ui.label(
            egui::RichText::new(self.i18n.ta(
                "done-text",
                &[(
                    "dir",
                    FluentValue::from(self.opts.dir.display().to_string()),
                )],
            ))
            .color(p.text),
        );
        ui.add_space(space::M);
        ui.horizontal(|ui| {
            widgets::toggle_row(ui, &p, &anim, &mut self.launch, &self.i18n.t("done-launch"));
        });
    }

    fn page_failed(&mut self, ui: &mut Ui) {
        let p = self.p;
        widgets::section_title(ui, &p, &self.i18n.t("fail-title"), None);
        let msg = match &self.progress.lock().expect("lock").result {
            Some(Err(Failure::Running(_))) => self.i18n.t("fail-running"),
            Some(Err(Failure::Folder(k))) => self.i18n.t(k),
            Some(Err(Failure::Other(e))) => self
                .i18n
                .ta("fail-other", &[("error", FluentValue::from(e.clone()))]),
            _ => self.i18n.t("fail-elevation"),
        };
        ui.label(egui::RichText::new(msg).color(p.danger));
        ui.add_space(space::S);
        ui.label(
            egui::RichText::new(self.i18n.t("fail-log"))
                .small()
                .color(p.text3),
        );
    }

    fn page_uninstall(&mut self, ui: &mut Ui) {
        let p = self.p;
        let anim = self.anim();
        let Some((rec, dir)) = &self.uninstall else {
            return;
        };
        widgets::section_title(ui, &p, &self.i18n.t("un-title"), None);
        ui.label(
            egui::RichText::new(self.i18n.ta(
                "un-text",
                &[
                    ("version", FluentValue::from(rec.version.clone())),
                    ("dir", FluentValue::from(dir.display().to_string())),
                ],
            ))
            .color(p.text),
        );
        ui.add_space(space::M);
        ui.horizontal(|ui| {
            let name = self.i18n.t("un-keep");
            widgets::toggle_named(ui, &p, &anim, &mut self.keep_data, &name);
            ui.vertical(|ui| {
                widgets::toggle_label(
                    ui,
                    &mut self.keep_data,
                    egui::RichText::new(name).color(p.text),
                );
                ui.label(
                    egui::RichText::new(self.i18n.t("un-keep-desc"))
                        .small()
                        .color(p.text3),
                );
            });
        });
    }
}

impl eframe::App for Wizard {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = self.p;
        if self.start_now {
            self.start_now = false;
            self.start_install(&ctx);
        }
        egui::Panel::top("setup-title")
            .exact_size(44.0)
            .frame(egui::Frame::new().fill(p.bg))
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::left("setup-side")
            .exact_size(230.0)
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin {
                left: 18,
                right: 12,
                top: 18,
                bottom: 12,
            }))
            .show(ui, |ui| self.side(ui));
        let footer_page = self.page;
        egui::Panel::bottom("setup-footer")
            .exact_size(58.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| {
                let ctx = ui.ctx().clone();
                match footer_page {
                    Page::Welcome => {
                        if self.footer(ui, None, Some(("btn-next", true))) {
                            self.go(&ctx, Page::Location);
                        }
                    }
                    Page::Location => {
                        let ok =
                            ops::target_problem(&self.opts.dir, self.opts.machine, &self.ident)
                                .is_none();
                        if self.footer(ui, Some(Page::Welcome), Some(("btn-next", ok))) {
                            self.go(&ctx, Page::Options);
                        }
                    }
                    Page::Options => {
                        let key = if self.previous.is_some() {
                            "btn-update"
                        } else {
                            "btn-install"
                        };
                        if self.footer(ui, Some(Page::Location), Some((key, true))) {
                            self.start_install(&ctx);
                        }
                    }
                    Page::Working => {}
                    Page::Done => {
                        if self.footer(ui, None, Some(("btn-finish", true))) {
                            if self.launch && self.uninstall.is_none() {
                                let exe = self.opts.dir.join(&self.ident.exe);
                                let _ = std::process::Command::new(exe).spawn();
                            }
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                    Page::Failed => {
                        let back = if self.uninstall.is_some() {
                            Page::Uninstall
                        } else {
                            Page::Options
                        };
                        if self.footer(ui, None, Some(("btn-retry", true))) {
                            self.go(&ctx, back);
                        }
                    }
                    Page::Uninstall => {
                        if self.footer(ui, None, Some(("btn-uninstall", true))) {
                            self.start_uninstall(&ctx);
                        }
                    }
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin {
                left: 12,
                right: 24,
                top: 20,
                bottom: 8,
            }))
            .show(ui, |ui| {
                let now = ui.input(|i| i.time);
                let t = (((now - self.t0) / 0.22) as f32).clamp(0.0, 1.0);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                ui.multiply_opacity(0.15 + 0.85 * (1.0 - (1.0 - t).powi(3)));
                match self.page {
                    Page::Welcome => self.page_welcome(ui),
                    Page::Location => self.page_location(ui),
                    Page::Options => self.page_options(ui),
                    Page::Working => self.page_working(ui),
                    Page::Done => self.page_done(ui),
                    Page::Failed => self.page_failed(ui),
                    Page::Uninstall => self.page_uninstall(ui),
                }
            });
        if self.crt {
            widgets::crt_overlay(&ctx, &p, 0.5);
        }
        // a 1-px frame around the borderless window
        let r = ctx.content_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("setup-border"),
        ))
        .rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let _ = Color32::TRANSPARENT;
        // scripted screenshots of the installer (PHOSFRAME_SHOT=<png>, PHOSFRAME_SETUP_PAGE=<page>)
        shot(&ctx, self);
    }
}

/// Test hook: render a page and save the window as PNG, then quit.
fn shot(ctx: &egui::Context, w: &mut Wizard) {
    let Ok(path) = std::env::var("PHOSFRAME_SHOT") else {
        return;
    };
    let want = match std::env::var("PHOSFRAME_SETUP_PAGE").as_deref() {
        Ok("location") => Page::Location,
        Ok("options") => Page::Options,
        Ok("done") => Page::Done,
        Ok("uninstall") => Page::Uninstall,
        _ => Page::Welcome,
    };
    if w.page != want && w.page != Page::Working {
        w.page = want;
        w.t0 = -10.0;
    }
    let t = ctx.input(|i| i.time);
    if t > 1.6 && !ctx.data(|d| d.get_temp::<bool>(Id::unique("shot-req")).unwrap_or(false)) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("shot-req"), true));
        let c2 = ctx.clone();
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
            move |img| {
                let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image_png(img.width() as u32, img.height() as u32, &raw) {
                    let _ = std::fs::write(&path, buf);
                }
                c2.send_viewport_cmd(ViewportCommand::Close);
            },
        )));
    }
    ctx.request_repaint();
}

/// Minimal PNG writer (stored deflate blocks) so the setup needs no image codec.
fn image_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend(data);
        out.extend(&c);
        out.extend(crc(&c).to_be_bytes());
    }
    let mut raw = vec![];
    for row in rgba.chunks_exact(w as usize * 4) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = vec![];
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    Some(out)
}
