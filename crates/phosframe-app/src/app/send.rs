//! "Send to": Office applications, Windows share sheet, cloud sync folders, HTML share page;
//! printer capture inbox (PDF pages → captures).

use super::*;
use phosframe_share::cloud::SyncFolder;
use phosframe_share::office;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub(super) enum SendAct {
    Office(office::App),
    Share,
    Cloud(PathBuf),
    Html,
}

/// Installed Office apps and sync folders, looked up once in the background.
#[derive(Default)]
pub(super) struct Targets {
    pub office: OnceLock<Vec<office::App>>,
    pub folders: OnceLock<Vec<SyncFolder>>,
}

pub(super) fn start_lookup(t: Arc<Targets>) {
    std::thread::spawn(move || {
        let _ = t.office.set(
            office::App::ALL
                .into_iter()
                .filter(|a| office::available(*a))
                .collect(),
        );
        let _ = t.folders.set(phosframe_share::cloud::sync_folders());
    });
}

const PRINTER: &str = "Phosframe Printer";

/// Is the virtual printer installed (registry of the print spooler)?
pub(super) fn printer_installed() -> bool {
    use windows::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW,
    };
    let path = format!(r"SYSTEM\CurrentControlSet\Control\Print\Printers\{PRINTER}");
    let mut key = Default::default();
    // SAFETY: read-only open of a registry key, closed right away.
    unsafe {
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &windows::core::HSTRING::from(path),
            None,
            KEY_READ,
            &mut key,
        )
        .is_ok()
        {
            let _ = RegCloseKey(key);
            return true;
        }
    }
    false
}

/// Security descriptor of the virtual printer: Administrators and SYSTEM manage it, only the user
/// `sid` may print (same as the installer's `printer_sddl`).
fn printer_sddl(sid: &str) -> String {
    format!(
        "O:BAG:SYD:(A;;LCSWSDRCWDWO;;;BA)(A;OIIO;RPWPSDRCWDWO;;;BA)(A;;LCSWSDRCWDWO;;;SY)(A;OIIO;RPWPSDRCWDWO;;;SY)(A;;SWRC;;;{sid})(A;CIIO;RC;;;CO)(A;OIIO;RPWPSDRCWDWO;;;CO)"
    )
}

/// SID of the user running Phosframe ("S-1-5-21-…").
fn user_sid() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let whoami = std::path::PathBuf::from(std::env::var_os("SystemRoot")?)
        .join("System32")
        .join("whoami.exe");
    let out = std::process::Command::new(whoami)
        .args(["/user", "/fo", "csv", "/nh"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let sid = text.trim().rsplit(',').next()?.trim_matches('"').to_owned();
    (sid.starts_with("S-1-") && sid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then_some(sid)
}

/// Installs or removes the virtual printer: "Microsoft Print to PDF" driver on a local port that is a
/// file in the inbox. Needs administrator rights, so Windows asks (UAC) – Phosframe never elevates itself.
pub(super) fn printer_setup(inbox: &std::path::Path, install: bool) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let _ = std::fs::create_dir_all(inbox);
    let port = inbox
        .join("print.pdf")
        .display()
        .to_string()
        .replace('\'', "''");
    let script = if install {
        // only this user may print to it: the port is a file in this user's profile. The elevated
        // PowerShell may run as another administrator, so the SID is taken here, not there.
        let sid = user_sid().ok_or("user SID")?;
        let sddl = printer_sddl(&sid);
        format!(
            "$ErrorActionPreference='Stop'; if (-not (Get-PrinterPort -Name '{port}' -ErrorAction SilentlyContinue)) {{ Add-PrinterPort -Name '{port}' }}; \
             if (-not (Get-Printer -Name '{PRINTER}' -ErrorAction SilentlyContinue)) {{ Add-Printer -Name '{PRINTER}' -DriverName 'Microsoft Print To PDF' -PortName '{port}' }}; \
             Set-Printer -Name '{PRINTER}' -PermissionSDDL '{sddl}'"
        )
    } else {
        format!(
            "Remove-Printer -Name '{PRINTER}' -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-PrinterPort -Name '{port}' -ErrorAction SilentlyContinue"
        )
    };
    let args = format!(
        "-NoProfile -ExecutionPolicy Bypass -Command \"{}\"",
        script.replace('"', "\\\"")
    );
    // SAFETY: plain ShellExecute with the "runas" verb (UAC prompt); strings live for the call.
    let r = unsafe {
        ShellExecuteW(
            None,
            &windows::core::HSTRING::from("runas"),
            &windows::core::HSTRING::from(crate::windows_runtime::powershell()?.as_os_str()),
            &windows::core::HSTRING::from(args),
            None,
            SW_HIDE,
        )
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute {}", r.0 as isize))
    }
}

/// Installs the missing hu/de/en OCR packs from Windows Update (administrator: Windows asks).
pub(super) fn ocr_packs_install() -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let script = "foreach ($c in 'hu-HU','de-DE','en-US') { $n = \\\"Language.OCR~~~$c~0.0.1.0\\\"; if ((Get-WindowsCapability -Online -Name $n).State -ne 'Installed') { Write-Host \\\"$c ...\\\"; Add-WindowsCapability -Online -Name $n | Out-Null } }";
    let args = format!("-NoProfile -ExecutionPolicy Bypass -Command \"{script}\"");
    // SAFETY: ShellExecute with the "runas" verb (UAC prompt); strings live for the call.
    let r = unsafe {
        ShellExecuteW(
            None,
            &windows::core::HSTRING::from("runas"),
            &windows::core::HSTRING::from(crate::windows_runtime::powershell()?.as_os_str()),
            &windows::core::HSTRING::from(args),
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute {}", r.0 as isize))
    }
}

/// Each hand-off owns its directory until the consumer has copied the PNG.
struct SendImage {
    path: PathBuf,
    lock: Option<std::fs::File>,
}

impl SendImage {
    fn new(base: &std::path::Path, title: &str, img: &RgbaImage) -> Result<Self, String> {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
        let guid = windows::core::GUID::new().map_err(|e| e.to_string())?;
        let dir = base.join(format!("item-{guid:?}"));
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let lock = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(dir.join(".active"))
            .map_err(|e| e.to_string())?;
        let name = crate::shell::safe_file_name(title);
        let image = Self {
            path: dir.join(format!("{name}.png")),
            lock: Some(lock),
        };
        img.save(&image.path).map_err(|e| e.to_string())?;
        Ok(image)
    }

    /// A killed process leaves an unlocked marker. Only remove regular PNGs in our own GUID directories.
    fn reclaim(base: &std::path::Path) {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
            let name = e.file_name();
            if !name
                .to_str()
                .and_then(|n| n.strip_prefix("item-"))
                .is_some_and(|s| windows::core::GUID::try_from(s).is_ok())
            {
                continue;
            }
            if !e
                .metadata()
                .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
            {
                continue;
            }
            let dir = e.path();
            let marker = dir.join(".active");
            let Ok(lock) = std::fs::OpenOptions::new()
                .write(true)
                .share_mode(0)
                .open(&marker)
            else {
                continue;
            };
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_file())
                    && entry.path().extension().is_some_and(|ext| ext == "png")
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            drop(lock);
            let _ = std::fs::remove_file(marker);
            let _ = std::fs::remove_dir(dir);
        }
    }
}

impl Drop for SendImage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        self.lock.take();
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::remove_file(dir.join(".active"));
            let _ = std::fs::remove_dir(dir);
        }
    }
}

impl App {
    pub(super) fn print_inbox(&self) -> PathBuf {
        let base = self
            .startup
            .paths
            .recovery
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        phosframe_share::pdf::inbox(&base)
    }

    /// The "Send" menu entries (inside a popup); returns the chosen action.
    pub(super) fn send_menu(ui: &mut Ui, i18n: &I18n, targets: &Targets) -> Option<SendAct> {
        let mut act = None;
        ui.set_min_width(230.0);
        match targets.office.get() {
            Some(apps) => {
                for a in apps {
                    if ui
                        .button(i18n.ta("send-office", &[("app", FluentValue::from(a.name()))]))
                        .clicked()
                    {
                        act = Some(SendAct::Office(*a));
                    }
                }
                if apps.is_empty() {
                    ui.label(egui::RichText::new(i18n.t("send-no-office")).small());
                }
            }
            None => {
                ui.spinner();
            }
        }
        ui.separator();
        if ui
            .button(i18n.t("send-share"))
            .on_hover_text(i18n.t("send-share-hint"))
            .clicked()
        {
            act = Some(SendAct::Share);
        }
        if ui
            .button(i18n.t("send-html"))
            .on_hover_text(i18n.t("send-html-hint"))
            .clicked()
        {
            act = Some(SendAct::Html);
        }
        if let Some(folders) = targets.folders.get()
            && !folders.is_empty()
        {
            ui.separator();
            ui.label(egui::RichText::new(i18n.t("send-cloud")).small());
            for f in folders {
                if ui
                    .button(format!("→ {}", f.name))
                    .on_hover_text(f.path.display().to_string())
                    .clicked()
                {
                    act = Some(SendAct::Cloud(f.path.clone()));
                }
            }
        }
        act
    }

    /// Runs a send action for the open document.
    pub(super) fn do_send(&mut self, ctx: &egui::Context, act: SendAct) {
        let Some(doc) = &self.doc else { return };
        let now = ctx.input(|i| i.time);
        let img = doc.rendered();
        let title = doc.title.clone();
        let dir = std::env::temp_dir().join("Phosframe").join("send");
        SendImage::reclaim(&dir);
        let file = match SendImage::new(&dir, &title, &img) {
            Ok(f) => f,
            Err(e) => {
                self.error = Some((e, now));
                return;
            }
        };
        test_log(&format!("send {act:?}"));
        match act {
            SendAct::Office(app) => {
                let tx = self.startup.events_tx.clone();
                let c2 = ctx.clone();
                let name = app.name().to_owned();
                std::thread::spawn(move || {
                    let r = office::send(app, &file.path, &title).map(|_| name);
                    drop(file);
                    let _ = tx.send(ShellEvent::SendDone(r));
                    c2.request_repaint();
                });
            }
            SendAct::Share => {
                match phosframe_share::share::share_snapshot(self.hwnd, &file.path, &title) {
                    Ok(()) => test_log("share sheet opened"),
                    Err(e) => {
                        test_log(&format!("share error {e}"));
                        self.error = Some((
                            self.i18n
                                .ta("send-error", &[("error", FluentValue::from(e))]),
                            now,
                        ));
                    }
                }
            }
            SendAct::Cloud(folder) => {
                let msg = match phosframe_share::cloud::copy_into(&folder, &file.path) {
                    Ok(p) => self.i18n.ta(
                        "editor-saved",
                        &[("path", FluentValue::from(p.display().to_string()))],
                    ),
                    Err(e) => self
                        .i18n
                        .ta("send-error", &[("error", FluentValue::from(e))]),
                };
                if let Some(d) = &mut self.doc {
                    d.toast = Some((msg, now));
                }
            }
            SendAct::Html => {
                let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.folders.exports)
                    .set_file_name(format!("{}.html", crate::shell::safe_file_name(&title)))
                    .add_filter("HTML", &["html"])
                    .save_file()
                else {
                    return;
                };
                let png = match std::fs::read(&file.path) {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        self.error = Some((e.to_string(), now));
                        return;
                    }
                };
                let footer = [
                    doc.meta.clone().unwrap_or_default(),
                    self.i18n.t("steps-made-with"),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                let html = phosframe_share::html::share_page(&title, &[png], "", &footer);
                let msg = match std::fs::write(&path, html) {
                    Ok(()) => self.i18n.ta(
                        "editor-saved",
                        &[("path", FluentValue::from(path.display().to_string()))],
                    ),
                    Err(e) => self.i18n.ta(
                        "editor-save-error",
                        &[("error", FluentValue::from(e.to_string()))],
                    ),
                };
                if let Some(d) = &mut self.doc {
                    d.toast = Some((msg, now));
                }
            }
        }
    }

    /// Every ~2 s: a finished print job in the inbox becomes captures (one per page).
    pub(super) fn tick_print_inbox(&mut self, ctx: &egui::Context) {
        if self.share.print_busy || self.share.last_print_check.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.share.last_print_check = Instant::now();
        // an idle window does not repaint by itself: while there is an inbox (the virtual
        // printer is set up), look again in 2 s
        if self.print_inbox().is_dir() {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        if !self.share.print_resumed {
            self.share.print_resumed = true;
            if let Some((job, stamp)) = unfinished_print_job(&self.print_inbox()) {
                tracing::info!("print: finishing {}", job.display());
                self.start_print_import(ctx, job, stamp);
                return;
            }
        }
        let file = self.print_inbox().join("print.pdf");
        let Ok(meta) = std::fs::metadata(&file) else {
            self.share.print_seen = None;
            return;
        };
        let sig = (meta.len(), meta.modified().ok());
        // wait until the spooler has finished writing (same size and time twice in a row)
        if self.share.print_seen != Some(sig) {
            self.share.print_seen = Some(sig);
            return;
        }
        self.share.print_seen = None;
        // the job keeps its time stamp in its name: the pictures get it too, also when the
        // import is finished only at the next start
        let stamp = local_stamp();
        let job = self.print_inbox().join(format!("job_{stamp}.pdf"));
        if std::fs::rename(&file, &job).is_err() {
            return;
        }
        self.start_print_import(ctx, job, stamp);
    }

    fn start_print_import(&mut self, ctx: &egui::Context, job: PathBuf, stamp: String) {
        self.share.print_busy = true;
        let out_dir = self.folders.captures.clone();
        let tx = self.startup.events_tx.clone();
        let c2 = ctx.clone();
        std::thread::spawn(move || {
            let r = import_print_job(&job, &out_dir, &stamp, PRINT_MAX_PAGES);
            let _ = tx.send(ShellEvent::PrintImported(r));
            c2.request_repaint();
        });
    }

    pub(super) fn print_imported(&mut self, ctx: &egui::Context, r: Result<Vec<PathBuf>, String>) {
        self.share.print_busy = false;
        let t = ctx.input(|i| i.time);
        // a print job longer than the limit is kept whole as a PDF next to the pictures
        let r = r.map(|v| {
            let (pdf, files): (Vec<PathBuf>, Vec<PathBuf>) = v
                .into_iter()
                .partition(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")));
            if let Some(pdf) = pdf.first() {
                test_log(&format!(
                    "print longer than the limit, kept {}",
                    pdf.display()
                ));
                self.error = Some((
                    self.i18n.ta(
                        "print-truncated",
                        &[
                            ("count", FluentValue::from(PRINT_MAX_PAGES)),
                            ("path", FluentValue::from(pdf.display().to_string())),
                        ],
                    ),
                    t,
                ));
            }
            files
        });
        match r {
            Ok(files) if !files.is_empty() => {
                test_log(&format!("print imported {} pages", files.len()));
                if let Some(lib) = &self.library.lib {
                    for f in &files {
                        let _ = crate::libworker::index_file(lib, f, "capture-print", "");
                    }
                    self.library.lib_ui.dirty = true;
                    if let Some(w) = &self.library.lib_wake {
                        let _ = w.send(());
                    }
                }
                self.open_path(ctx, &files[0]);
                if let Some(d) = &mut self.doc {
                    d.toast = Some((
                        self.i18n.ta(
                            "print-imported",
                            &[("count", FluentValue::from(files.len()))],
                        ),
                        t,
                    ));
                }
                self.show_window(ctx);
                self.go(ctx, Page::Editor);
            }
            Ok(_) => {}
            Err(e) => {
                test_log(&format!("print import error {e}"));
                self.error = Some((
                    self.i18n
                        .ta("send-error", &[("error", FluentValue::from(e))]),
                    t,
                ));
            }
        }
    }
}

/// Pages of one print job that become captures.
const PRINT_MAX_PAGES: u32 = 50;

/// The oldest print job taken over from the inbox (`job_<stamp>.pdf`) but not finished, with its
/// stamp. Pages it already turned into pictures are written again under the same names.
fn unfinished_print_job(inbox: &std::path::Path) -> Option<(PathBuf, String)> {
    let mut jobs: Vec<(String, PathBuf)> = std::fs::read_dir(inbox)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?;
            let stamp = name.strip_prefix("job_")?.strip_suffix(".pdf")?.to_owned();
            Some((stamp, p))
        })
        .collect();
    jobs.sort();
    jobs.into_iter().next().map(|(s, p)| (p, s))
}

/// Turns a finished print job into pictures in `out_dir`, one page at a time (one page in memory).
/// The PDF is removed only when every page became a picture; a longer job is moved next to the
/// pictures as `Phosframe_print_<stamp>.pdf` and returned last in the list.
fn import_print_job(
    job: &std::path::Path,
    out_dir: &std::path::Path,
    stamp: &str,
    max_pages: u32,
) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut files = vec![];
    let total = phosframe_share::pdf::render_each(job, 1600, max_pages, &mut |i, img| {
        let p = out_dir.join(format!("Phosframe_print_{stamp}_{:02}.png", i + 1));
        phosframe_doc::export::save_image(&img, &p)?;
        files.push(p);
        Ok(())
    })?;
    if total as usize > files.len() {
        let keep = out_dir.join(format!("Phosframe_print_{stamp}.pdf"));
        std::fs::rename(job, &keep)
            .or_else(|_| std::fs::copy(job, &keep).map(|_| ()))
            .map_err(|e| format!("{}: {e}", keep.display()))?;
        let _ = std::fs::remove_file(job);
        files.push(keep);
    } else {
        let _ = std::fs::remove_file(job);
    }
    Ok(files)
}

#[cfg(test)]
mod print_import_tests {
    /// A PDF of `n` empty A4 pages (hand-written, no external tools).
    fn pdf(path: &std::path::Path, n: usize) {
        let mut objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {n} >>",
                (0..n)
                    .map(|i| format!("{} 0 R", i + 3))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ];
        for _ in 0..n {
            objs.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 280] >>".into());
        }
        let mut b = b"%PDF-1.4\n".to_vec();
        let mut offs = vec![];
        for (i, o) in objs.iter().enumerate() {
            offs.push(b.len());
            b.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = b.len();
        b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offs {
            b.extend(format!("{o:010} 00000 n \n").as_bytes());
        }
        b.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        std::fs::write(path, b).unwrap();
    }

    /// One page over the limit: the pages up to the limit become pictures and the whole print
    /// job is kept (before, the last page was dropped and the PDF deleted).
    #[test]
    fn unfinished_job_is_found_with_its_stamp() {
        let dir = std::env::temp_dir().join(format!("sl-print-inbox-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "print.pdf",
            "job_2026-12-05_10-00-02.pdf",
            "job_2026-12-05_09-59-00.pdf",
        ] {
            std::fs::write(dir.join(f), b"%PDF").unwrap();
        }
        let got = super::unfinished_print_job(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let (path, stamp) = got.unwrap();
        assert_eq!(stamp, "2026-12-05_09-59-00");
        assert!(path.ends_with("job_2026-12-05_09-59-00.pdf"));
    }

    #[test]
    fn print_job_over_the_limit_is_kept_whole() {
        let dir = std::env::temp_dir().join(format!("sl-print-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (long, short) = (dir.join("long.pdf"), dir.join("short.pdf"));
        pdf(&long, 4);
        pdf(&short, 3);
        let out = dir.join("out");
        let a = super::import_print_job(&long, &out, "a", 3).unwrap();
        let b = super::import_print_job(&short, &out, "b", 3).unwrap();
        let kept = out.join("Phosframe_print_a.pdf");
        let kept_ok = std::fs::read(&kept).map(|v| v.len()).unwrap_or(0) > 100;
        let gone = (long.exists(), short.exists());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(a.len(), 4, "{a:?}");
        assert_eq!(a.last(), Some(&kept));
        assert!(kept_ok);
        assert_eq!(b.len(), 3, "{b:?}");
        assert!(b.iter().all(|p| p.extension().is_some_and(|x| x == "png")));
        assert_eq!(gone, (false, false));
    }
}

#[cfg(test)]
mod printer_tests {
    #[test]
    fn own_sid_goes_into_the_printer_permissions() {
        let sid = super::user_sid().expect("whoami");
        assert!(sid.starts_with("S-1-5-"));
        let sddl = super::printer_sddl(&sid);
        assert!(sddl.contains(&format!("(A;;SWRC;;;{sid})")) && !sddl.contains(";;;WD)"));
    }
}

#[cfg(test)]
mod send_tests {
    use super::*;
    #[test]
    fn delayed_readers_keep_their_own_picture() {
        let base = std::env::temp_dir().join(format!(
            "send-test-{:?}",
            windows::core::GUID::new().unwrap()
        ));
        let pixels = |n| RgbaImage::from_pixel(2, 2, image::Rgba([n, 0, 0, 255]));
        let first = SendImage::new(&base, "sample", &pixels(10)).unwrap();
        let second = SendImage::new(&base, "sample", &pixels(90)).unwrap();
        assert_ne!(first.path, second.path);
        SendImage::reclaim(&base);
        for (f, n) in [(second, 90), (first, 10)] {
            let path = f.path.clone();
            assert_eq!(image::open(&path).unwrap().to_rgba8(), pixels(n));
            drop(f);
            assert!(!path.exists());
        }
        std::fs::remove_dir(base).unwrap();
    }
}
