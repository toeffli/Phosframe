//! What the installer actually does to the system: files, registry, shortcuts, file types,
//! autostart, the virtual printer, closing running copies. Everything is undone by `uninstall`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW,
    RegDeleteValueW, RegGetValueW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

/// Names used on the system. Tests use a separate identity so they never collide with a real install.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Identity {
    /// ASCII id: registry keys, folders, events.
    pub id: String,
    /// Shown to the user (Start menu, Apps list).
    pub name: String,
    pub exe: String,
    pub project_ext: String,
    pub guide_ext: String,
}

impl Identity {
    pub fn real() -> Self {
        Self {
            id: "Phosframe".into(),
            name: "Phosframe".into(),
            exe: "Phosframe.exe".into(),
            project_ext: ".phosframe".into(),
            guide_ext: ".phosguide".into(),
        }
    }
    /// Separate identity for automated installer tests (`PHOSFRAME_SETUP_TEST=1`).
    pub fn test() -> Self {
        Self {
            id: "PhosframeSetupTest".into(),
            name: "Phosframe (setup test)".into(),
            exe: "Phosframe.exe".into(),
            project_ext: ".phosframetest".into(),
            guide_ext: ".phosguidetest".into(),
        }
    }
    /// The same program under its old name (SlipTöff, up to 1.9.8), which the installer replaces.
    /// None for the test identity: automated tests never touch a real installation.
    pub fn legacy(&self) -> Option<Self> {
        (self.id == "Phosframe").then(|| Self {
            id: "SlipToeff".into(),
            name: "SlipT\u{f6}ff".into(),
            exe: "SlipT\u{f6}ff.exe".into(),
            project_ext: ".sliptoff".into(),
            guide_ext: ".slipguide".into(),
        })
    }
    pub fn current() -> Self {
        if std::env::var("PHOSFRAME_SETUP_TEST").is_ok() {
            Self::test()
        } else {
            Self::real()
        }
    }
    fn uninstall_key(&self) -> String {
        format!(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
            self.id
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Options {
    /// Per-machine (Program Files, all users, admin) instead of per-user.
    pub machine: bool,
    pub dir: PathBuf,
    pub desktop: bool,
    pub autostart: bool,
    pub assoc: bool,
    /// Virtual printer (admin).
    pub printer: bool,
    /// Hungarian, German and English OCR packs from Windows Update (admin).
    pub ocr_hu: bool,
    pub lang: String,
}

/// Written next to the program (`install.json`): what the uninstaller has to undo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub identity: Identity,
    pub options: Options,
    pub version: String,
    /// Files the installer put into the folder (relative paths): only these are removed again.
    #[serde(default)]
    pub files: Vec<String>,
}

/// Why a folder cannot be the installation folder (an i18n key of setup.ftl), or None when it can.
/// The installer replaces the whole folder, so it must be new, empty or an earlier installation of
/// the same product; a machine-wide installation must be under Program Files, whose permissions
/// keep other users from replacing the program.
pub fn target_problem(dir: &Path, machine: bool, ident: &Identity) -> Option<&'static str> {
    let dotdot = dir.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    });
    if !dir.is_absolute() || dotdot || dir.parent().is_none() || dir.file_name().is_none() {
        return Some("dir-invalid");
    }
    if machine {
        let pf = default_dir(true, ident);
        let pf = pf.parent().unwrap_or(&pf);
        let lower = |p: &Path| p.to_string_lossy().to_lowercase();
        if !lower(dir).starts_with(&(lower(pf) + "\\")) {
            return Some("dir-machine-program-files");
        }
    }
    if dir.is_file() {
        return Some("dir-not-empty");
    }
    if dir.is_dir() {
        let empty = std::fs::read_dir(dir)
            .map(|mut r| r.next().is_none())
            .unwrap_or(false);
        let ours = std::fs::read_to_string(dir.join("install.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Record>(&t).ok())
            .is_some_and(|r| r.identity.id == ident.id);
        if !empty && !ours {
            return Some("dir-not-empty");
        }
    }
    None
}

pub fn log(msg: &str) {
    use std::io::Write;
    let p = std::env::temp_dir().join("Phosframe_Setup.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = writeln!(f, "{} {msg}", stamp());
    }
}

fn stamp() -> String {
    // SAFETY: no preconditions.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

pub fn default_dir(machine: bool, ident: &Identity) -> PathBuf {
    let base = if machine {
        std::env::var_os("ProgramW6432")
            .or_else(|| std::env::var_os("ProgramFiles"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
    } else {
        std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Programs"))
            .unwrap_or_else(std::env::temp_dir)
    };
    base.join(&ident.name)
}

pub fn is_admin() -> bool {
    // SAFETY: no preconditions.
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

// ------------------------------------------------------------------ registry

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by us.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn root(machine: bool) -> HKEY {
    if machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    }
}

fn create(root: HKEY, path: &str) -> Result<Key, String> {
    let mut k = HKEY::default();
    // SAFETY: out-pointer to a local HKEY.
    unsafe {
        RegCreateKeyExW(
            root,
            &HSTRING::from(path),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE | KEY_READ,
            None,
            &mut k,
            None,
        )
    }
    .ok()
    .map_err(|e| format!("{path}: {e}"))?;
    Ok(Key(k))
}

fn set_str(k: &Key, name: &str, v: &str) -> Result<(), String> {
    let w: Vec<u16> = v.encode_utf16().chain([0]).collect();
    // SAFETY: buffer is a NUL-terminated UTF-16 string for the call.
    let bytes = unsafe { std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2) };
    let name = HSTRING::from(name);
    // SAFETY: valid key and buffer.
    unsafe {
        RegSetValueExW(
            k.0,
            if name.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(name.as_ptr())
            },
            None,
            REG_SZ,
            Some(bytes),
        )
    }
    .ok()
    .map_err(|e| e.to_string())
}

fn set_dword(k: &Key, name: &str, v: u32) -> Result<(), String> {
    // SAFETY: valid key and 4-byte buffer.
    unsafe {
        RegSetValueExW(
            k.0,
            &HSTRING::from(name),
            None,
            REG_DWORD,
            Some(&v.to_le_bytes()),
        )
    }
    .ok()
    .map_err(|e| e.to_string())
}

fn get_str(root: HKEY, path: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let name = HSTRING::from(name);
    // SAFETY: buffer and length describe the same allocation.
    let r = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(path),
            if name.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(name.as_ptr())
            },
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        )
    };
    if r.is_err() {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n]))
}

#[cfg(test)]
fn key_exists(root: HKEY, path: &str) -> bool {
    let mut k = HKEY::default();
    // SAFETY: read-only open, closed by `Key`.
    let ok = unsafe {
        windows::Win32::System::Registry::RegOpenKeyExW(
            root,
            &HSTRING::from(path),
            None,
            KEY_READ,
            &mut k,
        )
    }
    .is_ok();
    if ok {
        drop(Key(k));
    }
    ok
}

fn delete_tree(root: HKEY, path: &str) {
    // SAFETY: deletes only the named key below `root`.
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
        let _ = windows::Win32::System::Registry::RegDeleteKeyW(root, &HSTRING::from(path));
    }
}

/// The program installed earlier (per-user first, then per-machine), from the Apps list entry.
pub fn existing(ident: &Identity) -> Option<Record> {
    for machine in [false, true] {
        if let Some(loc) = get_str(root(machine), &ident.uninstall_key(), "InstallLocation")
            && let Ok(text) = std::fs::read_to_string(Path::new(&loc).join("install.json"))
            && let Ok(r) = serde_json::from_str::<Record>(&text)
        {
            return Some(r);
        }
    }
    None
}

/// The choices of the program installed under its old name (scope, shortcuts, autostart, printer,
/// language), moved to this program's default folder: the starting point of the first install
/// after the rename. Not a previous installation of this program (its folder is not replaced).
pub fn legacy_options(ident: &Identity) -> Option<Options> {
    let old = existing(&ident.legacy()?)?;
    let mut o = old.options;
    o.dir = default_dir(o.machine, ident);
    Some(o)
}

// ------------------------------------------------------------------ processes

/// Process ids whose executable lives under `dir` (other than this process).
pub fn running_in(dir: &Path) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    let dir = dir.to_string_lossy().to_lowercase();
    let dir = dir.trim_end_matches('\\').to_owned() + "\\";
    let me = std::process::id();
    let mut out = vec![];
    // SAFETY: snapshot handle closed below; process handles closed after use.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            if e.th32ProcessID != me
                && let Ok(h) =
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID)
            {
                let mut buf = [0u16; 1024];
                let mut n = buf.len() as u32;
                if QueryFullProcessImageNameW(
                    h,
                    PROCESS_NAME_WIN32,
                    windows::core::PWSTR(buf.as_mut_ptr()),
                    &mut n,
                )
                .is_ok()
                    && let path = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase()
                    && path.starts_with(&dir)
                    // the uninstaller waiting for its temporary copy is not "Phosframe running"
                    && !path.ends_with("\\uninstall.exe")
                {
                    out.push(e.th32ProcessID);
                }
                let _ = CloseHandle(h);
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Asks Phosframe processes running from `dir` to quit (they keep their recovery copy) and waits.
/// Returns the ids that are still running after `timeout`.
pub fn close_running(dir: &Path, timeout: Duration) -> Vec<u32> {
    use windows::Win32::System::Threading::{
        EVENT_MODIFY_STATE, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent,
        WaitForSingleObject,
    };
    let pids = running_in(dir);
    let mut handles: Vec<(u32, HANDLE)> = vec![];
    for pid in pids {
        // SAFETY: handles closed below.
        unsafe {
            if let Ok(ev) = OpenEventW(
                EVENT_MODIFY_STATE,
                false,
                &HSTRING::from(format!("Local\\Phosframe.Quit.{pid}")),
            ) {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
                log(&format!("asked process {pid} to quit"));
            }
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                handles.push((pid, h));
            }
        }
    }
    let deadline = std::time::Instant::now() + timeout;
    let mut left = vec![];
    for (pid, h) in handles {
        let ms = deadline
            .saturating_duration_since(std::time::Instant::now())
            .as_millis() as u32;
        // SAFETY: valid process handle.
        unsafe {
            if WaitForSingleObject(h, ms).0 != 0 {
                left.push(pid);
            }
            let _ = CloseHandle(h);
        }
    }
    left
}

// ------------------------------------------------------------------ shortcuts

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the returned string is freed with CoTaskMemFree.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn start_menu(machine: bool) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Programs};
    known_folder(if machine {
        &FOLDERID_CommonPrograms
    } else {
        &FOLDERID_Programs
    })
}

fn desktop(machine: bool) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_PublicDesktop};
    known_folder(if machine {
        &FOLDERID_PublicDesktop
    } else {
        &FOLDERID_Desktop
    })
}

fn shortcut(lnk: &Path, target: &Path, description: &str) -> Result<(), String> {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        IPersistFile,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::Interface;
    // SAFETY: COM objects released when dropped; strings live for each call.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(&HSTRING::from(target.as_os_str()))
            .map_err(|e| e.to_string())?;
        if let Some(d) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))
                .map_err(|e| e.to_string())?;
        }
        link.SetDescription(&HSTRING::from(description))
            .map_err(|e| e.to_string())?;
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)
            .map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        if let Some(d) = lnk.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        file.Save(&HSTRING::from(lnk.as_os_str()), true)
            .map_err(|e| e.to_string())
    }
}

fn lnk_paths(r: &Record) -> Vec<PathBuf> {
    let name = format!("{}.lnk", r.identity.name);
    let mut v = vec![];
    if let Some(s) = start_menu(r.options.machine) {
        v.push(s.join(&name));
    }
    if r.options.desktop
        && let Some(d) = desktop(r.options.machine)
    {
        v.push(d.join(&name));
    }
    v
}

// ------------------------------------------------------------------ file types

/// File types the program registers: only its own. Files with the old name's extensions
/// (`.sliptoff`, `.slipguide`) still open from the program's Open dialog, but are not associated.
fn prog_ids(ident: &Identity) -> [(String, String, &'static str); 2] {
    [
        (
            ident.project_ext.clone(),
            format!("{}.Project", ident.id),
            "project",
        ),
        (
            ident.guide_ext.clone(),
            format!("{}.Guide", ident.id),
            "guide",
        ),
    ]
}
fn notify_assoc() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    // SAFETY: notification without item pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

// ------------------------------------------------------------------ powershell (printer, OCR)

fn powershell(script: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(crate::windows_runtime::powershell()?)
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .chars()
            .take(300)
            .collect())
    }
}

/// Hungarian, German and English OCR packs from Windows Update (only the missing ones).
pub const OCR_SCRIPT: &str = "foreach ($c in 'hu-HU','de-DE','en-US') { $n = \"Language.OCR~~~$c~0.0.1.0\"; if ((Get-WindowsCapability -Online -Name $n).State -ne 'Installed') { Add-WindowsCapability -Online -Name $n | Out-Null } }";

pub const PRINTER: &str = "Phosframe Printer";

fn printer_port() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Phosframe")
        .join("PrintInbox")
        .join("print.pdf")
}

fn install_printer() -> Result<(), String> {
    let port = printer_port();
    if let Some(d) = port.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let port = port.display().to_string().replace('\'', "''");
    // The port is a file in this user's profile: only this user may print to it (else other users'
    // printouts would land in this user's inbox). Administrators keep managing the printer.
    let sddl = printer_sddl("' + $sid + '");
    powershell(&format!(
        "$ErrorActionPreference='Stop'; if (-not (Get-PrinterPort -Name '{port}' -ErrorAction SilentlyContinue)) {{ Add-PrinterPort -Name '{port}' }}; \
         if (-not (Get-Printer -Name '{PRINTER}' -ErrorAction SilentlyContinue)) {{ Add-Printer -Name '{PRINTER}' -DriverName 'Microsoft Print To PDF' -PortName '{port}' }}; \
         $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value; \
         Set-Printer -Name '{PRINTER}' -PermissionSDDL ('{sddl}')"
    ))
}

/// Security descriptor of the virtual printer: Administrators and SYSTEM manage it, only the user
/// `sid` may print (the app's printer setup uses the same one).
pub fn printer_sddl(sid: &str) -> String {
    format!(
        "O:BAG:SYD:(A;;LCSWSDRCWDWO;;;BA)(A;OIIO;RPWPSDRCWDWO;;;BA)(A;;LCSWSDRCWDWO;;;SY)(A;OIIO;RPWPSDRCWDWO;;;SY)(A;;SWRC;;;{sid})(A;CIIO;RC;;;CO)(A;OIIO;RPWPSDRCWDWO;;;CO)"
    )
}

fn remove_printer() -> Result<(), String> {
    let port = printer_port().display().to_string().replace('\'', "''");
    powershell(&format!(
        "Remove-Printer -Name '{PRINTER}' -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-PrinterPort -Name '{port}' -ErrorAction SilentlyContinue"
    ))
}

// ------------------------------------------------------------------ install / uninstall

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Phosframe is still running from the target folder.
    Running(Vec<u32>),
    /// The folder cannot be used (setup.ftl key, see `target_problem`).
    Folder(&'static str),
    Other(String),
}

impl From<String> for Failure {
    fn from(s: String) -> Self {
        Failure::Other(s)
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Running(p) => write!(f, "still running (pid {p:?})"),
            Failure::Folder(k) => write!(f, "folder refused: {k}"),
            Failure::Other(s) => f.write_str(s),
        }
    }
}

/// FILE_ATTRIBUTE_REPARSE_POINT: a junction or link (`FileType::is_symlink` is false for junctions).
fn is_reparse_point(m: &std::fs::Metadata) -> bool {
    std::os::windows::fs::MetadataExt::file_attributes(m) & 0x400 != 0
}

/// `dir` joined with an entry of an installation's file list, if that stays inside `dir`: only
/// plain names (no root, drive, `..`), and no junction or link on the way (the file itself may
/// be a link: deleting it removes only the link).
fn inside(dir: &Path, rel: &str) -> Option<PathBuf> {
    use std::path::Component;
    let rel = Path::new(rel);
    if rel.as_os_str().is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    let mut p = dir.to_path_buf();
    let n = rel.components().count();
    for (i, c) in rel.components().enumerate() {
        p.push(c);
        if i + 1 < n && std::fs::symlink_metadata(&p).is_ok_and(|m| is_reparse_point(&m)) {
            return None;
        }
    }
    Some(p)
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .map(|p| match std::fs::symlink_metadata(&p) {
                    // a junction or link the user put there is not part of the installation
                    Ok(m) if is_reparse_point(&m) => 0,
                    Ok(m) if m.is_dir() => dir_size(&p),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

/// Installs or upgrades. `progress(fraction, step text key)`.
pub fn install(
    zip: &[u8],
    setup_exe: &[u8],
    o: &Options,
    ident: &Identity,
    version: &str,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<(), Failure> {
    log(&format!(
        "install {version} → {} (machine={}, {:?})",
        o.dir.display(),
        o.machine,
        ident.id
    ));
    if let Some(p) = target_problem(&o.dir, o.machine, ident) {
        log(&format!("refused folder {}: {p}", o.dir.display()));
        return Err(Failure::Folder(p));
    }
    progress(0.02, "step-close");
    let left = close_running(&o.dir, Duration::from_secs(12));
    if !left.is_empty() {
        return Err(Failure::Running(left));
    }
    let name = o
        .dir
        .file_name()
        .ok_or_else(|| Failure::Other("bad folder".into()))?
        .to_string_lossy()
        .into_owned();
    // staging and backup folders get new, unique names: a folder of the user that happens to be
    // called "<name>.new" / "<name>.old" is never touched
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        ^ ((std::process::id() as u128) << 64);
    let staging = o.dir.with_file_name(format!("{name}.new-{nonce:x}"));
    let old = o.dir.with_file_name(format!("{name}.old-{nonce:x}"));
    if let Some(parent) = o.dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    // create_dir (not _all): fails instead of reusing a folder that already exists
    std::fs::create_dir(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    progress(0.05, "step-files");
    let mut files = vec![];
    let r = (|| -> Result<(), String> {
        files = crate::payload::extract(zip, &staging, &mut |i, n| {
            progress(0.05 + 0.6 * i as f32 / n.max(1) as f32, "step-files")
        })?;
        // the release build puts a separately signed uninstall.exe into the payload; otherwise
        // (development builds) it is this setup without its payload
        if !files
            .iter()
            .any(|f| f.eq_ignore_ascii_case("uninstall.exe"))
        {
            std::fs::write(
                staging.join("uninstall.exe"),
                crate::payload::exe_part(setup_exe),
            )
            .map_err(|e| e.to_string())?;
            files.push("uninstall.exe".to_owned());
        }
        files.push("install.json".to_owned());
        let rec = Record {
            identity: ident.clone(),
            options: o.clone(),
            version: version.into(),
            files: files.clone(),
        };
        std::fs::write(
            staging.join("install.json"),
            serde_json::to_string_pretty(&rec).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    })();
    if let Err(e) = r {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e.into());
    }
    // swap: the previous version is kept until the new one is in place (rollback on failure)
    let had_old = o.dir.exists();
    if had_old && let Err(e) = std::fs::rename(&o.dir, &old) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{}: {e}", o.dir.display()).into());
    }
    if let Err(e) = std::fs::rename(&staging, &o.dir) {
        if had_old {
            let _ = std::fs::rename(&old, &o.dir);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{}: {e}", o.dir.display()).into());
    }
    progress(0.7, "step-register");
    let rec = Record {
        identity: ident.clone(),
        options: o.clone(),
        version: version.into(),
        files,
    };
    if let Err(e) = register(&rec) {
        if had_old {
            // the previous version stays next to the new one until a registration succeeded
            log(&format!(
                "registration failed; previous installation kept at {}",
                old.display()
            ));
        }
        return Err(e.into());
    }
    if had_old {
        if keep_user_files(&old, &o.dir, ident) {
            let _ = std::fs::remove_dir_all(&old);
        } else {
            // a file of the user could not be moved: the previous folder stays, nothing is lost
            log(&format!(
                "previous installation kept at {} (user files could not all be moved)",
                old.display()
            ));
        }
    }
    if o.printer {
        progress(0.8, "step-printer");
        if let Err(e) = install_printer() {
            log(&format!("printer: {e}")); // not fatal: can be added later from the settings
        }
    }
    if o.ocr_hu {
        progress(0.85, "step-ocr");
        if let Err(e) = powershell(OCR_SCRIPT) {
            log(&format!("ocr: {e}"));
        }
    }
    if let Some(old) = ident.legacy() {
        progress(0.9, "step-legacy");
        remove_legacy(&old);
    }
    progress(1.0, "step-done");
    log("install finished");
    Ok(())
}

/// Removes the program installed under its old name with its own uninstaller (quiet, keeping the
/// user's settings, library and captures, which the new program takes over on its first start).
/// Best effort: if it cannot run or the user declines its UAC prompt, the old program stays.
fn remove_legacy(old: &Identity) {
    for machine in [false, true] {
        let Some(cmd) = get_str(root(machine), &old.uninstall_key(), "QuietUninstallString") else {
            continue;
        };
        // "C:\...\uninstall.exe" --uninstall --silent
        let Some((exe, args)) = cmd
            .strip_prefix('"')
            .and_then(|r| r.split_once('"'))
            .map(|(e, a)| (PathBuf::from(e), a.split_whitespace().map(str::to_owned)))
        else {
            log(&format!("legacy: unexpected uninstall command {cmd}"));
            continue;
        };
        if !exe.is_file() {
            log(&format!("legacy: {} missing", exe.display()));
            continue;
        }
        log(&format!(
            "legacy: removing {} (machine={machine})",
            exe.display()
        ));
        match std::process::Command::new(&exe).args(args).status() {
            Ok(s) => log(&format!("legacy: uninstaller exit {:?}", s.code())),
            Err(e) => log(&format!("legacy: {e}")),
        }
    }
}

/// Apps list entry, shortcuts, file types, autostart.
fn register(r: &Record) -> Result<(), String> {
    let o = &r.options;
    let ident = &r.identity;
    let exe = o.dir.join(&ident.exe);
    let rt = root(o.machine);
    remove_extras(r);
    let k = create(rt, &ident.uninstall_key())?;
    let un = o.dir.join("uninstall.exe");
    set_str(&k, "DisplayName", &ident.name)?;
    set_str(&k, "DisplayVersion", &r.version)?;
    set_str(&k, "Publisher", "Phosframe")?;
    set_str(&k, "DisplayIcon", &format!("{},0", exe.display()))?;
    set_str(&k, "InstallLocation", &o.dir.display().to_string())?;
    set_str(
        &k,
        "UninstallString",
        &format!("\"{}\" --uninstall", un.display()),
    )?;
    set_str(
        &k,
        "QuietUninstallString",
        &format!("\"{}\" --uninstall --silent", un.display()),
    )?;
    set_str(&k, "InstallDate", &stamp()[..10].replace('-', ""))?;
    set_dword(&k, "EstimatedSize", (dir_size(&o.dir) / 1024) as u32)?;
    set_dword(&k, "NoModify", 1)?;
    set_dword(&k, "NoRepair", 1)?;
    drop(k);
    for lnk in lnk_paths(r) {
        shortcut(&lnk, &exe, "Phosframe")?;
    }
    if o.assoc {
        let classes = r"Software\Classes";
        for (ext, prog, kind) in prog_ids(ident) {
            let e = create(rt, &format!(r"{classes}\{ext}"))?;
            set_str(&e, "", &prog)?;
            let p = create(rt, &format!(r"{classes}\{prog}"))?;
            set_str(&p, "", &format!("{} {kind}", ident.name))?;
            set_str(
                &create(rt, &format!(r"{classes}\{prog}\DefaultIcon"))?,
                "",
                &format!("{},0", exe.display()),
            )?;
            set_str(
                &create(rt, &format!(r"{classes}\{prog}\shell\open\command"))?,
                "",
                &format!("\"{}\" \"%1\"", exe.display()),
            )?;
        }
        // "Edit with Phosframe" in Explorer's context menu of every picture
        let verb = image_verb(ident);
        let label = match o.lang.as_str() {
            "hu" => format!("Szerkesztés {}-mel", ident.name),
            "de" => format!("Mit {} bearbeiten", ident.name),
            _ => format!("Edit with {}", ident.name),
        };
        let k = create(rt, &verb)?;
        set_str(&k, "", &label)?;
        set_str(&k, "Icon", &format!("{},0", exe.display()))?;
        set_str(
            &create(rt, &format!(r"{verb}\command"))?,
            "",
            // --edit: the editor, also when pictures normally open in Phosframe's image viewer
            &format!("\"{}\" --edit \"%1\"", exe.display()),
        )?;
        notify_assoc();
    }
    if o.autostart {
        let k = create(
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
        )?;
        set_str(&k, &ident.id, &format!("\"{}\" --tray", exe.display()))?;
    }
    Ok(())
}

/// Optional parts (desktop shortcut, file types, autostart): removed on uninstall, and before an
/// upgrade re-applies the newly chosen ones.
/// Registry key of the "Edit with Phosframe" verb for pictures.
fn image_verb(ident: &Identity) -> String {
    format!(
        r"Software\Classes\SystemFileAssociations\image\shell\{}.Edit",
        ident.id
    )
}

/// Picture types the app's image viewer registers for (same list as phosframe_doc::picture::EXTENSIONS,
/// checked by a test).
pub const VIEWER_EXTENSIONS: [&str; 34] = [
    "png", "jpg", "jpeg", "jpe", "jfif", "gif", "bmp", "dib", "tif", "tiff", "webp", "ico", "tga",
    "pnm", "pbm", "pgm", "ppm", "qoi", "hdr", "avif", "heic", "heif", "hif", "jxr", "wdp", "dds",
    "jxl", "dng", "cr2", "cr3", "nef", "arw", "orf", "rw2",
];

/// Removes what the app wrote when the user registered its image viewer (per user, HKCU).
fn remove_viewer_registration(r: &Record) {
    let ident = &r.identity;
    let hkcu = windows::Win32::System::Registry::HKEY_CURRENT_USER;
    let classes = r"Software\Classes";
    let prog = format!("{}.Image", ident.id);
    delete_value(hkcu, r"Software\RegisteredApplications", &ident.id);
    delete_tree(hkcu, &format!(r"Software\{}\Capabilities", ident.id));
    delete_if_empty(hkcu, &format!(r"Software\{}", ident.id));
    for ext in VIEWER_EXTENSIONS {
        let key = format!(r"{classes}\.{ext}\OpenWithProgids");
        delete_value(hkcu, &key, &prog);
        delete_if_empty(hkcu, &key);
        delete_if_empty(hkcu, &format!(r"{classes}\.{ext}"));
    }
    delete_tree(hkcu, &format!(r"{classes}\{prog}"));
    // shared by every copy with this file name: only when it opens the uninstalled one
    let app = format!(r"{classes}\Applications\{}", ident.exe);
    // exactly this installation's program (not a folder that merely starts the same)
    let exe = r
        .options
        .dir
        .join(&ident.exe)
        .display()
        .to_string()
        .to_lowercase();
    if get_str(hkcu, &format!(r"{app}\shell\open\command"), "").is_some_and(|c| {
        let c = c.trim();
        let prog = match c.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or(""),
            None => c.split_whitespace().next().unwrap_or(""),
        };
        prog.to_lowercase() == exe
    }) {
        delete_tree(hkcu, &app);
    }
}

/// Deletes `path` when it has neither values nor subkeys.
fn delete_if_empty(root: HKEY, path: &str) {
    use windows::Win32::System::Registry::{
        KEY_READ, RegCloseKey, RegDeleteKeyW, RegOpenKeyExW, RegQueryInfoKeyW,
    };
    let mut k = HKEY::default();
    // SAFETY: registry calls; the key is closed before it is deleted.
    unsafe {
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() {
            return;
        }
        let (mut subkeys, mut values) = (0u32, 0u32);
        let ok = RegQueryInfoKeyW(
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
        )
        .is_ok();
        let _ = RegCloseKey(k);
        if ok && subkeys == 0 && values == 0 {
            let _ = RegDeleteKeyW(root, &HSTRING::from(path));
        }
    }
}

fn delete_value(root: HKEY, path: &str, name: &str) {
    use windows::Win32::System::Registry::{
        KEY_WRITE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };
    let mut k = HKEY::default();
    // SAFETY: registry calls with owned strings; the key is closed again.
    unsafe {
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_WRITE, &mut k).is_ok() {
            let _ = RegDeleteValueW(k, &HSTRING::from(name));
            let _ = RegCloseKey(k);
        }
    }
}

fn remove_extras(r: &Record) {
    let ident = &r.identity;
    let rt = root(r.options.machine);
    delete_tree(rt, &image_verb(ident));
    // desktop shortcut may exist even if the option changed since
    if let Some(d) = desktop(r.options.machine) {
        let _ = std::fs::remove_file(d.join(format!("{}.lnk", ident.name)));
    }
    let classes = r"Software\Classes";
    for (ext, prog, _) in prog_ids(ident) {
        // only our default value, and the key only if nothing else is left in it (another
        // program's OpenWithProgids entry stays)
        let key = format!(r"{classes}\{ext}");
        if get_str(rt, &key, "").as_deref() == Some(prog.as_str()) {
            delete_value(rt, &key, "");
            delete_if_empty(rt, &key);
        }
        delete_tree(rt, &format!(r"{classes}\{prog}"));
    }
    notify_assoc();
    if let Ok(k) = create(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
    ) {
        // SAFETY: deletes one value of our own key handle.
        unsafe {
            let _ = RegDeleteValueW(k.0, &HSTRING::from(ident.id.as_str()));
        }
    }
}

/// Folders with settings, logs, recovery copy and the library database (not the user's pictures).
pub fn data_dirs(ident: &Identity) -> Vec<PathBuf> {
    ["APPDATA", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|b| PathBuf::from(b).join(&ident.id))
        .collect()
}

/// Removes everything `install` created. The program folder itself is deleted by the caller
/// (the uninstaller may be running from it). `purge` also deletes settings and the library database.
pub fn uninstall(
    r: &Record,
    purge: bool,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<(), Failure> {
    log(&format!(
        "uninstall {} from {} (purge={purge})",
        r.version,
        r.options.dir.display()
    ));
    progress(0.05, "step-close");
    let left = close_running(&r.options.dir, Duration::from_secs(12));
    if !left.is_empty() {
        return Err(Failure::Running(left));
    }
    progress(0.3, "step-unregister");
    let ident = &r.identity;
    let rt = root(r.options.machine);
    for lnk in lnk_paths(r) {
        let _ = std::fs::remove_file(lnk);
    }
    remove_extras(r);
    remove_viewer_registration(r);
    if r.options.printer {
        progress(0.5, "step-printer");
        if let Err(e) = remove_printer() {
            log(&format!("printer removal: {e}"));
        }
    }
    delete_tree(rt, &ident.uninstall_key());
    if purge {
        progress(0.7, "step-purge");
        for d in data_dirs(ident) {
            let _ = std::fs::remove_dir_all(d);
        }
    }
    progress(1.0, "step-done");
    log("uninstall finished");
    Ok(())
}

/// Moves files the user added to the previous installation (not in its file list) into the new one.
/// `portable.flag` is not carried over: an installed program is never portable. For installations
/// older than 1.2.1 (no file list) the files every version installed count as the program's.
/// Junctions and links are moved as they are, never followed. Returns whether the previous folder
/// holds nothing of the user any more: `false` when a folder could not be read, a file could not
/// be moved, or the new version ships a file of the same name (the caller then keeps the folder).
fn keep_user_files(old: &Path, new: &Path, ident: &Identity) -> bool {
    let ours: std::collections::HashSet<String> = std::fs::read_to_string(old.join("install.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Record>(&t).ok())
        .map(|r| r.files)
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| {
            // no file list (before 1.2.1): a file under docs\ or i18n\ counts as the program's
            // only if the new version ships it too; anything else there may be the user's and moves
            legacy_files(old, ident)
                .into_iter()
                .filter(|f| !f.contains('\\') || new.join(f).exists())
                .collect()
        })
        .iter()
        .map(|f| f.to_lowercase())
        .collect();
    let mut complete = true;
    fn walk(base: &Path, d: &Path, out: &mut Vec<PathBuf>, complete: &mut bool) {
        let Ok(rd) = std::fs::read_dir(d) else {
            *complete = false;
            return;
        };
        for e in rd {
            let Ok(e) = e else {
                *complete = false;
                continue;
            };
            let p = e.path();
            // the entry itself, never what it points to: a junction or link must not lead the
            // installer into another folder (FILE_ATTRIBUTE_REPARSE_POINT; `FileType::is_symlink`
            // is false for junctions)
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                *complete = false;
                continue;
            };
            let link = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0;
            if m.file_type().is_dir() && !link {
                walk(base, &p, out, complete);
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_path_buf());
            }
        }
    }
    let mut files = vec![];
    walk(old, old, &mut files, &mut complete);
    for rel in files {
        let key = rel.to_string_lossy().to_lowercase();
        if ours.contains(&key) || key == "portable.flag" {
            continue;
        }
        let to = new.join(&rel);
        if std::fs::symlink_metadata(&to).is_ok() {
            log(&format!(
                "user file {} not moved: the new version has one of the same name",
                rel.display()
            ));
            complete = false;
            continue;
        }
        if let Some(parent) = to.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::rename(old.join(&rel), &to) {
            Ok(()) => log(&format!("kept user file {}", rel.display())),
            Err(e) => {
                log(&format!("user file {} not moved: {e}", rel.display()));
                complete = false;
            }
        }
    }
    complete
}

/// What installations before 1.2.1 (no file list in install.json) put into their folder: the
/// program, uninstaller, record, licences, and everything in `i18n\` and `docs\`.
fn legacy_files(dir: &Path, ident: &Identity) -> Vec<String> {
    let mut v: Vec<String> = [
        ident.exe.as_str(),
        "uninstall.exe",
        "install.json",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "THIRD-PARTY-LICENSES.txt",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            // the entry itself, never what it points to: a junction or link inside `docs\`
            // must not lead the uninstaller into another folder (FILE_ATTRIBUTE_REPARSE_POINT;
            // `FileType::is_symlink` is false for junctions)
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 {
                continue;
            }
            if m.is_dir() {
                walk(base, &p, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.display().to_string());
            }
        }
    }
    for sub in ["i18n", "docs"] {
        // the folder itself may be a junction too: then nothing under it is ours
        let d = dir.join(sub);
        if std::fs::symlink_metadata(&d).is_ok_and(|m| !is_reparse_point(&m)) {
            walk(dir, &d, &mut v);
        }
    }
    v
}

/// Removes the installed files of `r` from `dir`, then (after this process and its parent
/// uninstaller have exited) the folders left empty and `also`. Files the user added to the folder
/// stay. Installations older than 1.2.1 have no file list: the files every version installed are
/// removed instead (never the whole folder).
pub fn delete_later(dir: &Path, r: &Record, also: &[PathBuf]) {
    use std::os::windows::process::CommandExt;
    let mut cmd = "ping -n 3 127.0.0.1 >nul".to_owned();
    let files = if r.files.is_empty() {
        legacy_files(dir, &r.identity)
    } else {
        r.files.clone()
    };
    {
        let mut dirs: Vec<PathBuf> = vec![];
        for f in &files {
            // a damaged or foreign file list must not reach outside the installation folder
            let Some(p) = inside(dir, f) else {
                log(&format!("not deleted (outside the folder): {f}"));
                continue;
            };
            // the app was closed: a few tries for virus scanners. What is still in use (the
            // uninstall.exe that started this copy) is deleted by the command below, after it exited.
            let mut gone = false;
            for _ in 0..3 {
                if std::fs::remove_file(&p).is_ok() || !p.exists() {
                    gone = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            if !gone {
                cmd.push_str(&format!(" & del /f /q \"{}\"", p.display()));
            }
            let mut d = p.parent();
            while let Some(x) = d.filter(|x| x.starts_with(dir) && *x != dir) {
                if !dirs.iter().any(|y| y == x) {
                    dirs.push(x.to_path_buf());
                }
                d = x.parent();
            }
        }
        // deepest first; rmdir without /s only removes empty folders
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        for d in dirs {
            if std::fs::remove_dir(&d).is_err() && d.exists() {
                cmd.push_str(&format!(" & rmdir /q \"{}\"", d.display()));
            }
        }
        cmd.push_str(&format!(" & rmdir /q \"{}\"", dir.display()));
    }
    for f in also {
        cmd.push_str(&format!(" & del /f /q \"{}\"", f.display()));
        // the uninstaller's own temporary folder (random name, see main.rs)
        if let Some(parent) = f.parent().filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("Phosframe_uninstall_"))
        }) {
            cmd.push_str(&format!(" & rmdir /q \"{}\"", parent.display()));
        }
    }
    let _ = std::process::Command::new("cmd.exe")
        .raw_arg(format!("/c {cmd}"))
        .creation_flags(0x0800_0000)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_real_program_replaces_the_old_name() {
        let old = Identity::real()
            .legacy()
            .expect("real identity has a legacy name");
        assert_eq!(old.id, "SlipToeff");
        assert_eq!(old.exe, "SlipT\u{f6}ff.exe");
        assert!(old.uninstall_key().ends_with(r"\Uninstall\SlipToeff"));
        assert!(
            Identity::test().legacy().is_none(),
            "tests never touch a real installation"
        );
    }

    #[test]
    fn only_the_own_file_types_are_associated() {
        let exts: Vec<_> = prog_ids(&Identity::real())
            .into_iter()
            .map(|(e, _, _)| e)
            .collect();
        assert_eq!(exts, [".phosframe", ".phosguide"]);
    }

    #[test]
    fn only_new_empty_or_own_folders_are_accepted() {
        let id = Identity::test();
        let root = std::env::temp_dir().join(format!("sl-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("full")).unwrap();
        std::fs::write(root.join("full").join("notes.txt"), "mine").unwrap();
        std::fs::create_dir_all(root.join("empty")).unwrap();
        std::fs::create_dir_all(root.join("ours")).unwrap();
        let rec = Record {
            identity: id.clone(),
            options: Options::default(),
            version: "1".into(),
            files: vec![],
        };
        std::fs::write(
            root.join("ours").join("install.json"),
            serde_json::to_string(&rec).unwrap(),
        )
        .unwrap();
        assert_eq!(target_problem(&root.join("new"), false, &id), None);
        assert_eq!(target_problem(&root.join("empty"), false, &id), None);
        assert_eq!(target_problem(&root.join("ours"), false, &id), None);
        assert_eq!(
            target_problem(&root.join("full"), false, &id),
            Some("dir-not-empty")
        );
        assert_eq!(
            target_problem(Path::new(r"relative\x"), false, &id),
            Some("dir-invalid")
        );
        assert_eq!(
            target_problem(Path::new("C:\\"), false, &id),
            Some("dir-invalid")
        );
        assert_eq!(
            target_problem(&root.join("..").join("x"), false, &id),
            Some("dir-invalid")
        );
        // machine-wide: only under Program Files
        assert_eq!(
            target_problem(&root.join("new"), true, &id),
            Some("dir-machine-program-files")
        );
        assert_eq!(target_problem(&default_dir(true, &id), true, &id), None);
        // uninstall keeps files the user added
        let d = root.join("inst");
        std::fs::create_dir_all(d.join("i18n").join("hu")).unwrap();
        for f in ["Phosframe.exe", r"i18n\hu\app.ftl", "install.json"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        std::fs::write(d.join("my-notes.txt"), "keep").unwrap();
        let rec = Record {
            files: vec![
                "Phosframe.exe".into(),
                r"i18n\hu\app.ftl".into(),
                "install.json".into(),
            ],
            ..rec
        };
        delete_later(&d, &rec, &[]);
        assert!(d.join("my-notes.txt").exists());
        assert!(!d.join("Phosframe.exe").exists() && !d.join("i18n").exists());
        // an installation from before 1.2.1 (no file list): its known files go, the user's stay
        let old = root.join("old");
        std::fs::create_dir_all(old.join("docs")).unwrap();
        std::fs::create_dir_all(old.join("i18n").join("de")).unwrap();
        let exe = rec.identity.exe.clone();
        for f in [
            exe.as_str(),
            "uninstall.exe",
            "install.json",
            "LICENSE-MIT",
            r"docs\user-guide-hu.md",
            r"i18n\de\app.ftl",
        ] {
            std::fs::write(old.join(f), "x").unwrap();
        }
        std::fs::write(old.join("photos.txt"), "keep").unwrap();
        delete_later(
            &old,
            &Record {
                files: vec![],
                ..rec.clone()
            },
            &[],
        );
        assert!(old.join("photos.txt").exists(), "never the whole folder");
        assert!(
            !old.join(&exe).exists() && !old.join("docs").exists() && !old.join("i18n").exists()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn identities_differ() {
        let (a, b) = (Identity::real(), Identity::test());
        assert_ne!(a.id, b.id);
        assert_ne!(a.project_ext, b.project_ext);
        assert!(default_dir(false, &a).ends_with("Programs\\Phosframe"));
    }

    #[test]
    fn registry_round_trip_in_a_scratch_key() {
        let path = format!(r"Software\PhosframeUnitTest{}", std::process::id());
        {
            let k = create(HKEY_CURRENT_USER, &path).unwrap();
            set_str(&k, "Name", "árvíztűrő").unwrap();
            set_str(&k, "", "default").unwrap();
        }
        assert_eq!(
            get_str(HKEY_CURRENT_USER, &path, "Name").as_deref(),
            Some("árvíztűrő")
        );
        assert_eq!(
            get_str(HKEY_CURRENT_USER, &path, "").as_deref(),
            Some("default")
        );
        delete_tree(HKEY_CURRENT_USER, &path);
        assert!(!key_exists(HKEY_CURRENT_USER, &path));
    }

    #[test]
    fn no_process_runs_from_an_empty_folder() {
        let d = std::env::temp_dir().join(format!("sl-none-{}", std::process::id()));
        assert!(running_in(&d).is_empty());
        assert!(close_running(&d, Duration::from_millis(10)).is_empty());
    }

    #[test]
    fn setup_strings_exist_in_every_language() {
        let keys = |src: &str| -> std::collections::BTreeSet<String> {
            src.lines()
                .filter(|l| !l.starts_with('#') && l.contains(" = "))
                .map(|l| l.split(" = ").next().unwrap().trim().to_owned())
                .collect()
        };
        let en = keys(include_str!("../../../i18n/en/setup.ftl"));
        assert_eq!(keys(include_str!("../../../i18n/hu/setup.ftl")), en);
        assert_eq!(keys(include_str!("../../../i18n/de/setup.ftl")), en);
        // every key the code asks for is defined
        for src in [include_str!("ui.rs"), include_str!("ops.rs")] {
            for cap in src
                .split("i18n.t(\"")
                .skip(1)
                .chain(src.split("i18n.ta(\"").skip(1))
            {
                let key = cap.split('"').next().unwrap();
                if !key.contains('{') {
                    assert!(en.contains(key), "missing setup string {key}");
                }
            }
        }
        for step in [
            "step-close",
            "step-files",
            "step-register",
            "step-printer",
            "step-ocr",
            "step-done",
            "step-unregister",
            "step-purge",
        ] {
            assert!(en.contains(step), "{step}");
        }
    }
}

#[cfg(test)]
mod viewer_list_tests {
    #[test]
    fn viewer_extensions_match_the_app() {
        assert_eq!(super::VIEWER_EXTENSIONS, phosframe_doc::picture::EXTENSIONS);
    }

    #[test]
    fn legacy_list_does_not_follow_junctions() {
        let root = std::env::temp_dir().join(format!("sl-legacy-junction-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let inst = root.join("inst");
        let outside = root.join("outside");
        std::fs::create_dir_all(inst.join("docs")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(inst.join("docs").join("guide.md"), "x").unwrap();
        std::fs::write(outside.join("precious.txt"), "mine").unwrap();
        // a directory junction needs no special rights (unlike a symbolic link)
        let ok = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(inst.join("docs").join("link"))
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(ok, "mklink /J");
        let list = crate::ops::legacy_files(&inst, &crate::ops::Identity::test());
        assert!(list.iter().any(|f| f.ends_with("guide.md")));
        assert!(!list.iter().any(|f| f.contains("precious")), "{list:?}");
        let _ = std::fs::remove_dir(inst.join("docs").join("link"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Update: a file the user added moves to the new version; when the new version ships a file
    /// of the same name, the user's copy is not dropped: the previous folder is reported as not
    /// empty, so the installer keeps it.
    #[test]
    fn user_files_survive_a_name_clash_on_update() {
        use crate::ops::{Identity, Options, Record, keep_user_files};
        let root = std::env::temp_dir().join(format!("sl-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        for d in [&old, &new] {
            std::fs::create_dir_all(d.join("docs")).unwrap();
            std::fs::write(d.join("Phosframe.exe"), "exe").unwrap();
        }
        let rec = Record {
            identity: Identity::test(),
            options: Options::default(),
            version: "1".into(),
            files: vec!["Phosframe.exe".into(), "install.json".into()],
        };
        std::fs::write(
            old.join("install.json"),
            serde_json::to_string(&rec).unwrap(),
        )
        .unwrap();
        std::fs::write(old.join("notes.txt"), "mine").unwrap();
        std::fs::write(old.join("docs").join("tips.md"), "my tips").unwrap();
        std::fs::write(new.join("docs").join("tips.md"), "shipped tips").unwrap();
        let all_moved = keep_user_files(&old, &new, &Identity::test());
        let moved = std::fs::read_to_string(new.join("notes.txt")).ok();
        let mine = std::fs::read_to_string(old.join("docs").join("tips.md")).ok();
        let shipped = std::fs::read_to_string(new.join("docs").join("tips.md")).ok();
        // without a clash everything moves
        std::fs::remove_file(new.join("docs").join("tips.md")).unwrap();
        let second = keep_user_files(&old, &new, &Identity::test());
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(moved.as_deref(), Some("mine"));
        assert!(!all_moved, "clash must keep the previous folder");
        assert_eq!(mine.as_deref(), Some("my tips"));
        assert_eq!(shipped.as_deref(), Some("shipped tips"));
        assert!(second);
    }
    fn junction(link: &std::path::Path, target: &std::path::Path) {
        let ok = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(ok, "mklink /J");
    }

    /// The uninstaller deletes only inside the installation folder: no absolute paths, no `..`,
    /// nothing through a junction (also when `docs` itself is one).
    #[test]
    fn uninstall_list_stays_inside_the_folder() {
        use crate::ops::{Identity, inside, legacy_files};
        let root = std::env::temp_dir().join(format!("sl-inside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (inst, outside) = (root.join("inst"), root.join("outside"));
        std::fs::create_dir_all(&inst).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("precious.txt"), "mine").unwrap();
        junction(&inst.join("docs"), &outside);
        let rejected = [
            r"C:\Windows\win.ini",
            r"..\outside\precious.txt",
            r"docs\precious.txt",
            "",
        ]
        .map(|f| inside(&inst, f).is_none());
        let plain = inside(&inst, r"i18n\hu\app.ftl");
        let legacy = legacy_files(&inst, &Identity::test());
        let _ = std::fs::remove_dir(inst.join("docs"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(rejected, [true; 4]);
        assert_eq!(plain, Some(inst.join("i18n").join("hu").join("app.ftl")));
        assert!(!legacy.iter().any(|f| f.contains("precious")), "{legacy:?}");
    }

    /// An installation before 1.2.1 (no file list): a file the user put under docs\ is not taken
    /// for the program's and moves to the new version.
    #[test]
    fn legacy_update_keeps_the_users_docs_file() {
        use crate::ops::{Identity, keep_user_files};
        let root = std::env::temp_dir().join(format!("sl-keep-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        for d in [&old, &new] {
            std::fs::create_dir_all(d.join("docs")).unwrap();
            std::fs::write(d.join("Phosframe.exe"), "exe").unwrap();
            std::fs::write(d.join("docs").join("user-guide-en.md"), "guide").unwrap();
        }
        std::fs::write(old.join("docs").join("my-notes.md"), "mine").unwrap();
        let all = keep_user_files(&old, &new, &Identity::test());
        let moved = std::fs::read_to_string(new.join("docs").join("my-notes.md")).ok();
        let _ = std::fs::remove_dir_all(&root);
        assert!(all);
        assert_eq!(moved.as_deref(), Some("mine"));
    }
}
