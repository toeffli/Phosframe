//! Process-level integration: single instance, tray icon, logging, startup data.

use eframe::egui;
use phosframe_config::{Paths, Settings};
use phosframe_i18n::I18n;
use std::sync::mpsc::{Receiver, Sender, channel};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::core::HSTRING;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    /// Another launch asked this instance to come to the front.
    Activate,
    TrayOpen,
    TrayCaptureRegion,
    TrayCaptureFullscreen,
    TrayQuit,
    /// The tray icon was clicked: 0 left, 1 middle, 2 double click.
    TrayClick(u8),
    /// The taskbar button (re)appeared: the thumbnail toolbar can be added.
    TaskbarCreated,
    /// A thumbnail-toolbar button (index) was clicked.
    ThumbButton(u32),
    Hotkey(crate::hotkeys::HotAction),
    PresetHotkey(usize),
    TogglePanel,
    ScrollProgress(u32, u32),
    LibraryChanged,
    VideoDone(Result<std::path::PathBuf, String>),
    ExportDone(Result<std::path::PathBuf, String>),
    GuideExported(Result<std::path::PathBuf, String>),
    /// Quit requested from outside (installer update / uninstall): like Quit, but the recovery copy stays.
    QuitRequest,
    /// Text recognised right after a capture (after-capture action).
    OcrText(Result<String, String>),
    /// Codes found by the QR scan after a capture.
    QrCodes(Vec<String>),
    /// Office automation finished (application name).
    SendDone(Result<String, String>),
    PrintImported(Result<Vec<std::path::PathBuf>, String>),
    BatchDone {
        files: usize,
        findings: usize,
        dir: std::path::PathBuf,
    },
    ScrollDone(Result<std::sync::Arc<image::RgbaImage>, String>),
    /// Background auto-save finished.
    Saved(Result<std::path::PathBuf, String>),
}

pub struct Startup {
    pub settings: Settings,
    pub paths: Paths,
    pub events_tx: Sender<ShellEvent>,
    pub events_rx: Receiver<ShellEvent>,
    pub first_run: bool,
    /// File given on the command line (file association, "Open with").
    pub open_file: Option<std::path::PathBuf>,
    /// `--view` / `--edit` on the command line.
    pub open_mode: OpenMode,
    /// `--tray`: start in the notification area (autostart).
    pub start_hidden: bool,
}

impl Startup {
    pub fn new(settings: Settings, paths: Paths, first_run: bool) -> Self {
        let (events_tx, events_rx) = channel();
        Self {
            settings,
            paths,
            events_tx,
            events_rx,
            first_run,
            open_file: None,
            open_mode: OpenMode::Auto,
            start_hidden: false,
        }
    }
}

/// Folder where second instances leave the files they were asked to open for the running one:
/// one request file each, so several at once (Explorer, several pictures) do not overwrite each other.
pub fn open_request_dir() -> std::path::PathBuf {
    let suffix = std::env::var("PHOSFRAME_INSTANCE").unwrap_or_default();
    std::env::temp_dir()
        .join("Phosframe")
        .join(format!("open-requests{suffix}"))
}

/// How a file from the command line opens: `--view` in the image viewer, `--edit` in the editor
/// (Explorer's "Edit with Phosframe"), otherwise pictures go to the viewer when it is switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenMode {
    Auto,
    View,
    Edit,
    /// `--action <id>` (jump list task): run a capture mode / bar action; the "path" is the id.
    Action,
}

impl OpenMode {
    pub fn from_args(args: &[String]) -> Self {
        if args.iter().any(|a| a == "--action") {
            OpenMode::Action
        } else if args.iter().any(|a| a == "--edit") {
            OpenMode::Edit
        } else if args.iter().any(|a| a == "--view") {
            OpenMode::View
        } else {
            OpenMode::Auto
        }
    }
    fn word(self) -> &'static str {
        match self {
            OpenMode::Auto => "auto",
            OpenMode::View => "view",
            OpenMode::Edit => "edit",
            OpenMode::Action => "action",
        }
    }
}

/// Takes the waiting open requests, oldest first.
pub fn take_open_requests() -> Vec<(OpenMode, std::path::PathBuf)> {
    let dir = open_request_dir();
    let mut reqs: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        // only finished requests: a start still writing one uses a temporary name
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    reqs.sort();
    reqs.into_iter()
        .filter_map(|(_, f)| {
            // removed only once read: the sending start takes the removal as "it arrived"
            let t = std::fs::read_to_string(&f).ok()?;
            let _ = std::fs::remove_file(&f);
            Some(parse_request(&t))
        })
        .collect()
}

/// One open request: "mode" + newline + "path" (a single line from older versions: just the path).
pub fn parse_request(t: &str) -> (OpenMode, std::path::PathBuf) {
    match t.trim().split_once('\n') {
        Some((m, p)) => (
            match m.trim() {
                "view" => OpenMode::View,
                "edit" => OpenMode::Edit,
                "action" => OpenMode::Action,
                _ => OpenMode::Auto,
            },
            std::path::PathBuf::from(p.trim()),
        ),
        None => (OpenMode::Auto, std::path::PathBuf::from(t.trim())),
    }
}

/// SID of the user running this process ("S-1-5-21-…"): the instance names include it.
fn user_sid() -> Option<String> {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: token handle closed below; buffer sized by the first call; the string is freed.
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).ok()?;
        let mut len = 0u32;
        let _ = GetTokenInformation(tok, TokenUser, None, 0, &mut len);
        let mut buf = vec![0u8; len as usize];
        let ok = GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len)
            .is_ok();
        let _ = CloseHandle(tok);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = windows::core::PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut s).ok()?;
        let out = s.to_string().ok();
        let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(
            s.0.cast(),
        )));
        out
    }
}

// ------------------------------------------------------------ single instance

pub struct InstanceGuard {
    _mutex: HANDLE,
    event: HANDLE,
}

pub enum Instance {
    First(InstanceGuard),
    /// Another Phosframe is running; it has been asked to show itself.
    Secondary,
}

/// Uses a named mutex for ownership and a named auto-reset event as the "show yourself" signal.
/// `PHOSFRAME_INSTANCE` (tests only) selects a separate namespace so automated runs never touch the user's instance.
pub fn acquire_instance(open: Option<&std::path::Path>, mode: OpenMode) -> Instance {
    let suffix = std::env::var("PHOSFRAME_INSTANCE").unwrap_or_default();
    // the user's SID in the names: another user's process in the session cannot take them first
    let sid = user_sid().unwrap_or_default();
    let mutex_name = HSTRING::from(format!("Local\\Phosframe.Instance.{sid}{suffix}"));
    let event_name = HSTRING::from(format!("Local\\Phosframe.Activate.{sid}{suffix}"));
    // SAFETY: plain Win32 calls with owned wide-string names; handles are owned by the guard.
    unsafe {
        let mutex = CreateMutexW(None, true, &mutex_name);
        let already = GetLastError() == ERROR_ALREADY_EXISTS;
        if already {
            // a request file for every start (an empty path = "show yourself"): the running
            // instance deletes it when it takes it, which tells this start that it arrived
            let dir = open_request_dir();
            let _ = std::fs::create_dir_all(&dir);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let name = format!("{nanos}-{}", std::process::id());
            let f = dir.join(format!("{name}.txt"));
            let path = open
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            // written under another name and renamed when complete: the running instance only
            // takes finished requests
            let part = dir.join(format!("{name}.part"));
            let sent = std::fs::write(&part, format!("{}\n{path}", mode.word()))
                .and_then(|()| std::fs::rename(&part, &f))
                .is_ok();
            if !sent {
                let _ = std::fs::remove_file(&part);
            }
            // The running instance creates its event just after its mutex: if this start comes
            // in between, the event is not there yet, so signalling is retried below.
            let signal = || {
                OpenEventW(EVENT_MODIFY_STATE, false, &event_name).is_ok_and(|ev| {
                    let ok = SetEvent(ev).is_ok();
                    let _ = CloseHandle(ev);
                    ok
                })
            };
            let mut signaled = signal();
            // The other instance may be just quitting: then nobody takes the request, and this
            // start would be lost. Wait a little; if the mutex is released (or abandoned by a
            // process that ended), this start becomes the running instance itself.
            if let Ok(m) = mutex {
                use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
                use windows::Win32::System::Threading::WaitForSingleObject;
                for _ in 0..60 {
                    if !signaled {
                        signaled = signal();
                    }
                    if sent && !f.exists() {
                        break; // taken by the running instance
                    }
                    if !sent && signaled {
                        break; // nothing to hand over: "show yourself" is on its way
                    }
                    let w = WaitForSingleObject(m, 0);
                    if w == WAIT_OBJECT_0 || w == WAIT_ABANDONED {
                        let _ = std::fs::remove_file(&f);
                        let event =
                            CreateEventW(None, false, false, &event_name).unwrap_or_default();
                        tracing::info!("the previous instance was quitting: this start takes over");
                        return Instance::First(InstanceGuard { _mutex: m, event });
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                let _ = CloseHandle(m);
            }
            return Instance::Secondary;
        }
        let event = CreateEventW(None, false, false, &event_name).unwrap_or_default();
        Instance::First(InstanceGuard {
            _mutex: mutex.unwrap_or_default(),
            event,
        })
    }
}

impl InstanceGuard {
    /// Background thread that turns activation signals into `ShellEvent::Activate`.
    pub fn listen(&self, tx: Sender<ShellEvent>, ctx: egui::Context) {
        // the installer / uninstaller asks this process to quit through `Local\Phosframe.Quit.<pid>`
        let (qtx, qctx) = (tx.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("instance-quit".into())
            .spawn(move || {
                let name = HSTRING::from(format!("Local\\Phosframe.Quit.{}", std::process::id()));
                // SAFETY: event owned by this thread for the life of the process.
                unsafe {
                    if let Ok(ev) = CreateEventW(None, true, false, &name)
                        && WaitForSingleObject(ev, INFINITE).0 == 0
                    {
                        let _ = qtx.send(ShellEvent::QuitRequest);
                        qctx.request_repaint();
                    }
                }
            })
            .ok();
        let raw = self.event.0 as isize;
        std::thread::Builder::new()
            .name("instance-activate".into())
            .spawn(move || {
                let ev = HANDLE(raw as *mut core::ffi::c_void);
                loop {
                    // SAFETY: the event handle lives as long as the process (guard is held by main).
                    let r = unsafe { WaitForSingleObject(ev, INFINITE) };
                    if r.0 != 0 || tx.send(ShellEvent::Activate).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .ok();
    }
}

// ------------------------------------------------------------ tray

pub struct Tray {
    _icon: TrayIcon,
    /// Recording state last shown on the icon: (paused, text).
    state: Option<(bool, String)>,
    open: MenuItem,
    region: MenuItem,
    fullscreen: MenuItem,
    panel: MenuItem,
    quit: MenuItem,
}

impl Tray {
    pub fn create(i18n: &I18n, tx: Sender<ShellEvent>, ctx: egui::Context) -> Option<Self> {
        let open = MenuItem::new(i18n.t("tray-open"), true, None);
        let region = MenuItem::new(i18n.t("capture-region"), true, None);
        let fullscreen = MenuItem::new(i18n.t("capture-fullscreen"), true, None);
        let panel = MenuItem::new(i18n.t("settings-floating-panel"), true, None);
        let quit = MenuItem::new(i18n.t("tray-quit"), true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &open,
            &PredefinedMenuItem::separator(),
            &region,
            &fullscreen,
            &PredefinedMenuItem::separator(),
            &panel,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .ok()?;
        let icon = tray_icon::Icon::from_rgba(phosframe_ui::icon::rgba(32), 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_tooltip(i18n.t("tray-tooltip"))
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| tracing::error!("tray icon: {e}"))
            .ok()?;

        let ids = [
            (open.id().clone(), ShellEvent::TrayOpen),
            (region.id().clone(), ShellEvent::TrayCaptureRegion),
            (fullscreen.id().clone(), ShellEvent::TrayCaptureFullscreen),
            (panel.id().clone(), ShellEvent::TogglePanel),
            (quit.id().clone(), ShellEvent::TrayQuit),
        ];
        let (mtx, mctx) = (tx.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, ev)) = ids.iter().find(|(id, _)| *id == e.id) {
                let _ = mtx.send(ev.clone());
                mctx.request_repaint();
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            // what each click does is chosen in the settings (TrayClick → App::tray_click)
            let which = match e {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } => Some(0),
                TrayIconEvent::Click {
                    button: MouseButton::Middle,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } => Some(1),
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => Some(2),
                _ => None,
            };
            if let Some(w) = which {
                let _ = tx.send(ShellEvent::TrayClick(w));
                ctx.request_repaint();
            }
        }));
        Some(Self {
            _icon: tray,
            state: None,
            open,
            region,
            fullscreen,
            panel,
            quit,
        })
    }

    /// Recording state on the icon (a red dot, amber while paused) and in the tooltip; `None`:
    /// the normal icon again. Only changes are sent to Windows.
    pub fn show_state(&mut self, state: Option<(bool, &str)>, idle_tooltip: &str) {
        let want = state.map(|(p, s)| (p, s.to_owned()));
        if want == self.state {
            return;
        }
        let dot = |paused: Option<bool>| -> Vec<u8> {
            let mut rgba = phosframe_ui::icon::rgba(32);
            if let Some(paused) = paused {
                let (cr, cg, cb) = if paused {
                    (240u8, 170u8, 40u8)
                } else {
                    (230u8, 50u8, 50u8)
                };
                for y in 0..32i32 {
                    for x in 0..32i32 {
                        let d = (((x - 24) * (x - 24) + (y - 24) * (y - 24)) as f32).sqrt();
                        let i = ((y * 32 + x) * 4) as usize;
                        if d <= 6.5 {
                            rgba[i..i + 4].copy_from_slice(&[cr, cg, cb, 255]);
                        } else if d <= 8.0 {
                            rgba[i..i + 4].copy_from_slice(&[10, 14, 11, 255]);
                        }
                    }
                }
            }
            rgba
        };
        let paused = want.as_ref().map(|(p, _)| *p);
        let changed_dot = self.state.as_ref().map(|(p, _)| *p) != paused;
        if changed_dot && let Ok(icon) = tray_icon::Icon::from_rgba(dot(paused), 32, 32) {
            let _ = self._icon.set_icon(Some(icon));
        }
        let tip = match &want {
            Some((_, s)) => format!("Phosframe – ● {s}"),
            None => idle_tooltip.to_owned(),
        };
        let _ = self._icon.set_tooltip(Some(tip));
        self.state = want;
    }

    /// Shows progress of a background job in the tray tooltip.
    pub fn set_status(&self, text: &str) {
        let _ = self._icon.set_tooltip(Some(text));
    }

    pub fn relabel(&self, i18n: &I18n) {
        self.open.set_text(i18n.t("tray-open"));
        self.region.set_text(i18n.t("capture-region"));
        self.fullscreen.set_text(i18n.t("capture-fullscreen"));
        self.panel.set_text(i18n.t("settings-floating-panel"));
        self.quit.set_text(i18n.t("tray-quit"));
        let _ = self._icon.set_tooltip(Some(i18n.t("tray-tooltip")));
    }
}

// ------------------------------------------------------------ logging

pub fn init_logging(paths: &Paths) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    std::fs::create_dir_all(&paths.logs).ok()?;
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("phosframe")
        .filename_suffix("log")
        .max_log_files(7)
        .build(&paths.logs)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::EnvFilter::try_from_env("PHOSFRAME_LOG_LEVEL")
        .unwrap_or_else(|_| "info,wgpu=warn,naga=warn,eframe=warn".into());
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(filter)
        .init();
    // release builds abort on panic: the background log writer may never write the last line, so
    // the panic also goes straight (synchronously) into crash.log
    let crash = paths.logs.join("crash.log");
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        tracing::error!("panic: {info}");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&crash)
        {
            let bt = std::backtrace::Backtrace::force_capture();
            let _ = writeln!(
                f,
                "[{:?}] v{} panic: {info}\n{bt}\n",
                std::time::SystemTime::now(),
                env!("CARGO_PKG_VERSION")
            );
            let _ = f.flush();
        }
    }));
    Some(guard)
}

// ------------------------------------------------------------ drag and drop out

/// Where a picture dragged out of Phosframe is written for the drop target: `%TEMP%\Phosframe\drag`
/// plus `name` made safe as a file name (a title read from a project file must not lead out of
/// the folder or over another file). Copies older than an hour are removed first: the drop
/// target has long taken its copy.
pub fn drag_path(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("Phosframe").join("drag");
    let _ = std::fs::create_dir_all(&dir);
    let hour = std::time::Duration::from_secs(3600);
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if e.metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > hour)
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
    dir.join(format!("{}.png", safe_file_name(name)))
}

/// `name` as one file name: no folder separators, reserved characters or control characters,
/// no leading or trailing dots and spaces, at most 120 characters.
pub fn safe_file_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let s = s.trim_matches(|c: char| c == '.' || c == ' ');
    if s.is_empty() {
        "Phosframe".into()
    } else {
        s.into()
    }
}

/// Starts an OLE drag of files (to Explorer, Word, Outlook, Teams, browsers…). Blocks until dropped.
/// The shell builds the data object, so every drop target that accepts files works.
pub fn drag_files(hwnd: isize, paths: &[std::path::PathBuf]) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, IDropSource};
    use windows::Win32::UI::Shell::{
        BHID_DataObject, ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop,
    };
    // SAFETY: PIDLs are freed after use; COM/OLE is initialised on the UI thread by winit.
    unsafe {
        let pidls: Vec<_> = paths
            .iter()
            .map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str())))
            .filter(|p| !p.is_null())
            .collect();
        if pidls.is_empty() {
            return Err("no file".into());
        }
        let r = (|| -> windows::core::Result<()> {
            let consts: Vec<*const _> = pidls.iter().map(|p| *p as *const _).collect();
            let arr = SHCreateShellItemArrayFromIDLists(&consts)?;
            let data: IDataObject = arr.BindToHandler(None, &BHID_DataObject)?;
            SHDoDragDrop(
                Some(HWND(hwnd as *mut core::ffi::c_void)),
                &data,
                None::<&IDropSource>,
                DROPEFFECT_COPY,
            )?;
            Ok(())
        })();
        for p in pidls {
            ILFree(Some(p));
        }
        r.map_err(|e| e.to_string())
    }
}

/// Shows or hides the Explorer verb "Edit with Phosframe" for the current user (Settings → Features,
/// "open from clipboard / file"). Hiding adds `LegacyDisable` under HKCU, which also covers a
/// machine-wide installation; showing removes it again (and the key, when it was created only for that).
pub fn set_edit_verb_visible(visible: bool) {
    use windows::Win32::System::Registry::*;
    let path = HSTRING::from(r"Software\Classes\SystemFileAssociations\image\shell\Phosframe.Edit");
    let name = HSTRING::from("LegacyDisable");
    // SAFETY: registry calls with owned strings; the key handle is closed before returning.
    unsafe {
        if visible {
            let mut k = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ | KEY_WRITE, &mut k).is_err()
            {
                return;
            }
            let _ = RegDeleteValueW(k, &name);
            let (mut subkeys, mut values) = (0u32, 0u32);
            let _ = RegQueryInfoKeyW(
                k,
                None,
                None,
                None,
                Some(&mut subkeys),
                None,
                None,
                Some(&mut values),
                None,
                None,
                None,
                None,
            );
            let _ = RegCloseKey(k);
            if subkeys == 0 && values == 0 {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &path);
            }
        } else {
            let mut k = HKEY::default();
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &path,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut k,
                None,
            )
            .is_ok()
            {
                let _ = RegSetValueExW(k, &name, None, REG_SZ, Some(&[0u8, 0u8]));
                let _ = RegCloseKey(k);
            }
        }
    }
}

/// True when the drive of `path` has a Recycle Bin (not on network shares, subst drives, many
/// removable drives).
pub fn has_recycle_bin(path: &std::path::Path) -> bool {
    use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let mut q = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain query with an owned path and an initialised struct.
    unsafe { SHQueryRecycleBinW(&windows::core::HSTRING::from(path.as_os_str()), &mut q).is_ok() }
}

/// Moves a file to the Recycle Bin (the user can restore it), without Windows' own dialog.
pub fn recycle(path: &std::path::Path) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    // where there is no Recycle Bin (network share, subst drive, many USB drives) Windows would
    // delete for good: the caller asks "delete permanently?" first instead
    if !has_recycle_bin(path) {
        return Err("no Recycle Bin on this drive".into());
    }
    // double-NUL-terminated list with one path
    use std::os::windows::ffi::OsStrExt;
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        // FOF_WANTNUKEWARNING: should Windows still decide to delete for good (file larger than
        // the Recycle Bin), it asks the user instead of doing it silently
        fFlags: (FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_SILENT
            | FOF_NOERRORUI
            | FOF_WANTNUKEWARNING)
            .0 as u16,
        ..Default::default()
    };
    // SAFETY: `from` outlives the call; the struct is fully initialised.
    let r = unsafe { SHFileOperationW(&mut op) };
    if r == 0 && !op.fAnyOperationsAborted.as_bool() && !path.exists() {
        Ok(())
    } else {
        Err(format!("Recycle Bin: {r:#x}"))
    }
}

/// Gives the pages of this process that are not in use back to Windows (lower "Memory" in Task
/// Manager while Phosframe waits in the tray); they come back on demand.
pub fn trim_working_set() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    // SAFETY: (usize::MAX, usize::MAX) is the documented "trim" request for the current process.
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// True when Windows would show a notification banner now (not in "Do not disturb", not in a
/// full-screen app or presentation).
pub fn notifications_shown() -> bool {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState};
    // SAFETY: plain query.
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_ACCEPTS_NOTIFICATIONS) }
}

/// A full-screen program (game, full-screen video, presentation) is in front.
pub fn fullscreen_app_in_front() -> bool {
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };
    // SAFETY: plain query.
    unsafe {
        SHQueryUserNotificationState().is_ok_and(|s| {
            s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE
        })
    }
}

/// Opens Windows Settings → System → Notifications (with the "Do not disturb" switch).
pub fn open_notification_settings() {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // SAFETY: plain ShellExecute; strings live for the call.
    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from("ms-settings:notifications"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod verb_tests {
    /// Changes HKCU: run by hand (`--ignored`) on a machine where the key does not exist yet.
    #[test]
    #[ignore]
    fn edit_verb_hide_and_show_leaves_no_trace() {
        let key = r"Software\Classes\SystemFileAssociations\image\shell\Phosframe.Edit";
        let exists = || {
            use windows::Win32::System::Registry::*;
            let mut k = HKEY::default();
            // SAFETY: plain registry query; the handle is closed again.
            unsafe {
                let ok = RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    &windows::core::HSTRING::from(key),
                    None,
                    KEY_READ,
                    &mut k,
                )
                .is_ok();
                if ok {
                    let _ = RegCloseKey(k);
                }
                ok
            }
        };
        assert!(
            !exists(),
            "run only without an installed per-user Phosframe"
        );
        super::set_edit_verb_visible(false);
        assert!(exists());
        super::set_edit_verb_visible(true);
        assert!(!exists());
    }
}

#[cfg(test)]
mod recycle_tests {
    /// Maps a temporary folder as a drive letter with `subst` (removed again): such drives have
    /// no Recycle Bin, so nothing may be deleted there without asking. Run with `--ignored`.
    #[test]
    #[ignore]
    fn no_silent_permanent_delete_without_recycle_bin() {
        let dir = std::env::temp_dir().join(format!("sl-subst-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let local = dir.join("local.txt");
        std::fs::write(&local, "x").unwrap();
        assert!(super::has_recycle_bin(&local), "a local NTFS drive has one");
        let letter = ('E'..='Z')
            .rev()
            .find(|c| !std::path::Path::new(&format!("{c}:\\")).exists())
            .unwrap();
        let drive = format!("{letter}:");
        let ok = std::process::Command::new("subst")
            .args([drive.as_str(), &dir.display().to_string()])
            .status()
            .unwrap();
        assert!(ok.success());
        let on_subst = std::path::PathBuf::from(format!("{drive}\\local.txt"));
        let has = super::has_recycle_bin(&on_subst);
        let r = super::recycle(&on_subst);
        let still = on_subst.exists();
        let _ = std::process::Command::new("subst")
            .args([drive.as_str(), "/D"])
            .status();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!has, "subst drive: no Recycle Bin");
        assert!(r.is_err(), "recycle refuses instead of deleting for good");
        assert!(still, "the file is still there");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dragged_names_stay_in_the_drag_folder() {
        use super::safe_file_name as f;
        assert_eq!(f("Számla 2026"), "Számla 2026");
        assert_eq!(f(r"..\..\Users\x\Desktop\evil"), "_.._Users_x_Desktop_evil");
        assert_eq!(f("a/b:c*?"), "a_b_c__");
        assert_eq!(f(" .. "), "Phosframe");
        assert_eq!(f(&"x".repeat(500)).len(), 120);
    }
}
