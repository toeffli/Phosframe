//! Events from the tray, the second instance, the installer and worker threads.

use super::*;

impl App {
    pub(super) fn handle_shell_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.startup.events_rx.try_recv() {
            tracing::info!("shell event {ev:?}");
            match ev {
                ShellEvent::QuitRequest => {
                    test_log("quit requested");
                    self.exit(ctx, false);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                ShellEvent::Activate | ShellEvent::TrayOpen => {
                    // second starts may have handed over files to open (several pictures at once from
                    // Explorer: the first opens, the others are added to it as movable pictures)
                    let reqs: Vec<_> = crate::shell::take_open_requests()
                        .into_iter()
                        .filter(|(m, p)| *m == crate::shell::OpenMode::Action || p.exists())
                        .collect();
                    let mut viewed = false;
                    for (i, (mode, p)) in reqs.iter().enumerate() {
                        if *mode == crate::shell::OpenMode::Action {
                            // jump list task while Phosframe runs
                            self.bar_action(ctx, &p.to_string_lossy());
                            continue;
                        }
                        let picture = !p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                            ["phosframe", "phosguide", "sliptoff", "slipguide", "snagx"]
                                .iter()
                                .any(|x| e.eq_ignore_ascii_case(x))
                        });
                        if self.wants_viewer(p, *mode) {
                            // several pictures at once: the first one opens, the rest are in its folder
                            if !viewed {
                                self.viewer_open(ctx, p);
                                viewed = true;
                            }
                        } else if i > 0
                            && picture
                            && self.doc.is_some()
                            && self.page == Page::Editor
                        {
                            match open_image(p) {
                                Ok(img) => {
                                    if let Some(d) = &mut self.doc {
                                        d.insert_image(img.to_rgba8(), &self.i18n);
                                    }
                                }
                                Err(e) => tracing::warn!("open {}: {e}", p.display()),
                            }
                        } else {
                            self.open_path(ctx, p);
                            if self.page != Page::Steps && self.doc.is_some() {
                                self.go(ctx, Page::Editor);
                            }
                        }
                        test_log(&format!("open request {}", p.display()));
                    }
                    if let Flow::Scrolling { stop, .. } = &self.flow {
                        // opening Phosframe during a scrolling capture finishes it
                        stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    if matches!(self.flow, Flow::Idle) {
                        self.show_window(ctx);
                    }
                }
                ShellEvent::TrayCaptureRegion if matches!(self.flow, Flow::Idle) => {
                    self.start_capture(ctx, CapMode::Region)
                }
                ShellEvent::TrayCaptureFullscreen if matches!(self.flow, Flow::Idle) => {
                    self.start_capture(ctx, CapMode::Fullscreen)
                }
                ShellEvent::Hotkey(a) if matches!(self.flow, Flow::Idle) => {
                    use crate::hotkeys::HotAction as H;
                    let mode = match a {
                        H::Region => CapMode::Region,
                        H::Fullscreen => CapMode::Fullscreen,
                        H::Window => CapMode::WindowUnderCursor,
                        H::RepeatLast => CapMode::RepeatLast,
                        H::ColorPick => {
                            if self.features.color_picker {
                                self.start_capture(ctx, CapMode::ColorPick);
                            }
                            continue;
                        }
                        H::Compact => {
                            self.toggle_compact(ctx);
                            continue;
                        }
                        H::Record => {
                            if self.rec.is_some() {
                                self.stop_recording(ctx);
                            } else {
                                self.start_capture(ctx, CapMode::VideoRegion);
                            }
                            continue;
                        }
                    };
                    self.start_capture(ctx, mode);
                }
                ShellEvent::PresetHotkey(i) => self.run_preset(ctx, i),
                ShellEvent::ScrollProgress(f, l) => {
                    if let Flow::Scrolling { frames, length, .. } = &mut self.flow {
                        (*frames, *length) = (f, l);
                    }
                    if let Some(t) = &self.tray {
                        t.set_status(&self.i18n.ta(
                            "scroll-progress",
                            &[
                                ("frames", FluentValue::from(f)),
                                ("length", FluentValue::from(l)),
                            ],
                        ));
                    }
                }
                ShellEvent::ScrollDone(res) => {
                    if let Some(t) = &self.tray {
                        t.relabel(&self.i18n);
                    }
                    if matches!(self.flow, Flow::Scrolling { .. }) {
                        match res {
                            Ok(img) => {
                                let img = Arc::try_unwrap(img).unwrap_or_else(|a| (*a).clone());
                                self.flow = Flow::Idle;
                                self.finish_capture(ctx, img, "capture-scrolling");
                            }
                            Err(e) => self.fail_capture(ctx, e),
                        }
                    }
                }
                ShellEvent::TogglePanel => {
                    if self.features.compact_bar {
                        self.toggle_compact(ctx);
                    } else {
                        self.floating_panel = !self.floating_panel;
                    }
                }
                ShellEvent::TrayClick(w) => self.tray_click(ctx, w),
                ShellEvent::TaskbarCreated => self.taskbar_created(),
                ShellEvent::ThumbButton(i) => self.thumb_button(ctx, i),
                ShellEvent::Saved(res) => {
                    let t = ctx.input(|i| i.time);
                    match res {
                        Ok(path) => {
                            if let (Some(lib), Some((kind, app))) =
                                (&self.library.lib, self.library.pending_index.remove(&path))
                            {
                                match crate::libworker::index_file(lib, &path, kind, &app) {
                                    Ok(_) => {
                                        self.library.lib_ui.dirty = true;
                                        if let Some(w) = &self.library.lib_wake {
                                            let _ = w.send(());
                                        }
                                    }
                                    Err(e) => tracing::error!("library add: {e}"),
                                }
                            }
                            let msg = self.i18n.ta(
                                "editor-saved",
                                &[("path", FluentValue::from(path.display().to_string()))],
                            );
                            if let Some(d) = &mut self.doc {
                                d.toast = Some((msg, t));
                            }
                        }
                        Err(e) => {
                            self.error = Some((
                                self.i18n
                                    .ta("capture-save-error", &[("error", FluentValue::from(e))]),
                                t,
                            ))
                        }
                    }
                }
                ShellEvent::LibraryChanged => self.library.lib_ui.dirty = true,
                ShellEvent::VideoDone(res) => {
                    self.script.auto_wait = false;
                    let t = ctx.input(|i| i.time);
                    match res {
                        Ok(path) => {
                            test_log(&format!("video done {}", path.display()));
                            if let Some((mut steps, start)) = self.video.video_log_done.take() {
                                let mut prev: Option<String> = None;
                                for s in &mut steps {
                                    s.description = self.steps_describe(s, prev.as_deref());
                                    prev = Some(s.window.clone());
                                }
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let g = phosframe_steps::Guide {
                                    title: format!(
                                        "{name} – {}",
                                        self.i18n.ta(
                                            "video-log-title",
                                            &[("start", FluentValue::from(start))]
                                        )
                                    ),
                                    steps,
                                    highlight_clicks: false,
                                    ..Default::default()
                                };
                                let log = path.with_extension("txt");
                                match self.write_click_log(&g, &log) {
                                    Ok(()) => test_log(&format!(
                                        "video click log {} ({} clicks)",
                                        log.display(),
                                        g.steps.len()
                                    )),
                                    Err(e) => tracing::warn!("video click log: {e}"),
                                }
                            }
                            self.video.last_video_path = Some(path.clone());
                            self.library.lib_ui.status = None;
                            self.video.video_note = Some((
                                self.i18n.ta(
                                    "editor-saved",
                                    &[("path", FluentValue::from(path.display().to_string()))],
                                ),
                                t,
                            ));
                        }
                        Err(e) => {
                            test_log(&format!("video error {e}"));
                            self.error = Some((
                                self.i18n
                                    .ta("capture-error", &[("error", FluentValue::from(e))]),
                                t,
                            ));
                        }
                    }
                    self.hidden_to_tray = false;
                    self.show_window(ctx);
                    self.go(ctx, Page::Video);
                    if let Some(path) = self.video.last_video_path.take() {
                        self.open_video_editor(ctx, path);
                    }
                }
                ShellEvent::ExportDone(res) => {
                    self.script.auto_wait = false;
                    let t = ctx.input(|i| i.time);
                    if let Some(ed) = &mut self.video.video_ed {
                        ed.export_progress = None;
                    }
                    match res {
                        Ok(path) => {
                            test_log(&format!("export done {}", path.display()));
                            self.video.video_note = Some((
                                self.i18n.ta(
                                    "editor-saved",
                                    &[("path", FluentValue::from(path.display().to_string()))],
                                ),
                                t,
                            ));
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
                ShellEvent::QrCodes(codes) => {
                    let t = ctx.input(|i| i.time);
                    if let Some(first) = codes.first() {
                        if let Ok(mut c) = arboard::Clipboard::new() {
                            let _ = c.set_text(first.clone());
                        }
                        self.note = Some((
                            self.i18n.ta(
                                "qr-copied",
                                &[(
                                    "text",
                                    FluentValue::from(first.chars().take(60).collect::<String>()),
                                )],
                            ),
                            t,
                        ));
                    }
                    test_log(&format!("qr after capture: {}", codes.len()));
                }
                ShellEvent::OcrText(r) => {
                    let t = ctx.input(|i| i.time);
                    match r {
                        Ok(text) if !text.trim().is_empty() => {
                            if let Ok(mut c) = arboard::Clipboard::new() {
                                let _ = c.set_text(text.clone());
                            }
                            self.note = Some((self.i18n.t("ocr-copied-after"), t));
                        }
                        Ok(_) => self.note = Some((self.i18n.t("ocr-nothing"), t)),
                        Err(e) => self.error = Some((e, t)),
                    }
                }
                ShellEvent::SendDone(res) => {
                    let t = ctx.input(|i| i.time);
                    let msg = match res {
                        Ok(app) => self
                            .i18n
                            .ta("send-done", &[("app", FluentValue::from(app))]),
                        Err(e) => self
                            .i18n
                            .ta("send-error", &[("error", FluentValue::from(e))]),
                    };
                    test_log(&format!("send done: {msg}"));
                    if let Some(d) = &mut self.doc {
                        d.toast = Some((msg, t));
                    }
                }
                ShellEvent::PrintImported(r) => {
                    self.script.auto_wait = false;
                    self.print_imported(ctx, r);
                }
                ShellEvent::GuideExported(res) => {
                    self.steps.exporting = false;
                    let t = ctx.input(|i| i.time);
                    match res {
                        Ok(path) => {
                            test_log(&format!("guide exported {}", path.display()));
                            self.steps.note = Some((
                                self.i18n.ta(
                                    "editor-saved",
                                    &[("path", FluentValue::from(path.display().to_string()))],
                                ),
                                t,
                            ));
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
                ShellEvent::BatchDone {
                    files,
                    findings,
                    dir,
                } => {
                    test_log(&format!("batch done files={files} findings={findings}"));
                    self.script.auto_wait = false;
                    self.library.lib_ui.status = Some(self.i18n.ta(
                        "batch-done",
                        &[
                            ("files", FluentValue::from(files)),
                            ("findings", FluentValue::from(findings)),
                            ("dir", FluentValue::from(dir.display().to_string())),
                        ],
                    ));
                    self.library.lib_ui.dirty = true;
                }
                ShellEvent::TrayQuit => {
                    self.exit(ctx, true);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                _ => {}
            }
        }
    }
}
