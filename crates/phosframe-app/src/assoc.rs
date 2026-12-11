//! Phosframe as an image viewer in Windows: "Open with" for every picture type and an entry under
//! Settings → Apps → Default apps, where the user makes it the default (Windows does not let a
//! program take over file types itself). Everything is per user (HKCU) and removed again when the
//! viewer is switched off or Phosframe is uninstalled.

use windows::Win32::System::Registry::*;
use windows::core::HSTRING;

/// Names used in the registry: ProgID, capabilities key, RegisteredApplications value.
pub struct Names {
    pub prog_id: String,
    pub capabilities: String,
    pub app_value: String,
}

/// The real program uses "Phosframe"; a test instance (PHOSFRAME_INSTANCE) its own names.
pub fn names() -> Names {
    let id = match std::env::var("PHOSFRAME_INSTANCE") {
        Ok(s) if !s.is_empty() => format!("PhosframeTest{}", s.trim_start_matches('-')),
        _ => "Phosframe".to_owned(),
    };
    Names {
        prog_id: format!("{id}.Image"),
        capabilities: format!(r"Software\{id}\Capabilities"),
        app_value: id,
    }
}

fn hkcu_set(path: &str, name: &str, value: &str) -> Result<(), String> {
    let mut k = HKEY::default();
    // SAFETY: registry calls with owned strings; the key is closed again.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut k,
            None,
        )
        .ok()
        .map_err(|e| format!("{path}: {e}"))?;
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let r = RegSetValueExW(k, &HSTRING::from(name), None, REG_SZ, Some(bytes));
        let _ = RegCloseKey(k);
        r.ok().map_err(|e| format!("{path}\\{name}: {e}"))
    }
}

fn hkcu_delete_tree(path: &str) {
    // SAFETY: plain registry call.
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path));
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(path));
    }
}

fn hkcu_delete_value(path: &str, name: &str) {
    let mut k = HKEY::default();
    // SAFETY: registry calls; the key is closed again.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            KEY_WRITE,
            &mut k,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(k, &HSTRING::from(name));
            let _ = RegCloseKey(k);
        }
    }
}

pub fn hkcu_exists(path: &str) -> bool {
    let mut k = HKEY::default();
    // SAFETY: registry calls; the key is closed again.
    unsafe {
        let ok = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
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
}

fn changed() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    // SAFETY: plain notification without items.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// True when Phosframe is registered as an image viewer for this user.
pub fn registered() -> bool {
    hkcu_exists(&names().capabilities)
}

/// Registers `exe` as an image viewer for all picture types the viewer reads.
/// `type_name`: shown by Explorer as the file type; `description`: in Default apps.
pub fn register(exe: &std::path::Path, type_name: &str, description: &str) -> Result<(), String> {
    let n = names();
    let exe_s = exe.display().to_string();
    let exe_name = exe
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Phosframe.exe".into());
    let open = format!("\"{exe_s}\" --view \"%1\"");
    let classes = r"Software\Classes";
    let prog = format!(r"{classes}\{}", n.prog_id);
    hkcu_set(&prog, "", type_name)?;
    hkcu_set(&format!(r"{prog}\DefaultIcon"), "", &format!("{exe_s},0"))?;
    hkcu_set(&format!(r"{prog}\shell\open\command"), "", &open)?;
    let app = format!(r"{classes}\Applications\{exe_name}");
    hkcu_set(&app, "FriendlyAppName", "Phosframe")?;
    hkcu_set(&format!(r"{app}\shell\open\command"), "", &open)?;
    hkcu_set(&n.capabilities, "ApplicationName", "Phosframe")?;
    hkcu_set(&n.capabilities, "ApplicationDescription", description)?;
    hkcu_set(&n.capabilities, "ApplicationIcon", &format!("{exe_s},0"))?;
    for ext in phosframe_doc::picture::EXTENSIONS {
        hkcu_set(
            &format!(r"{classes}\.{ext}\OpenWithProgids"),
            &n.prog_id,
            "",
        )?;
        hkcu_set(&format!(r"{app}\SupportedTypes"), &format!(".{ext}"), "")?;
        hkcu_set(
            &format!(r"{}\FileAssociations", n.capabilities),
            &format!(".{ext}"),
            &n.prog_id,
        )?;
    }
    hkcu_set(
        r"Software\RegisteredApplications",
        &n.app_value,
        &n.capabilities,
    )?;
    changed();
    Ok(())
}

/// Removes everything `register` wrote (also run by the uninstaller's equivalent).
pub fn unregister(exe: &std::path::Path) {
    let n = names();
    let classes = r"Software\Classes";
    hkcu_delete_value(r"Software\RegisteredApplications", &n.app_value);
    hkcu_delete_tree(&n.capabilities);
    // the parent "Software\<id>" when it is empty now
    if let Some((parent, _)) = n.capabilities.rsplit_once('\\') {
        // SAFETY: RegDeleteKeyW only removes a key without subkeys.
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(parent));
        }
    }
    for ext in phosframe_doc::picture::EXTENSIONS {
        let key = format!(r"{classes}\.{ext}\OpenWithProgids");
        hkcu_delete_value(&key, &n.prog_id);
        // keys left empty (created for us) go too; anything with other entries stays
        hkcu_delete_if_empty(&key);
        hkcu_delete_if_empty(&format!(r"{classes}\.{ext}"));
    }
    hkcu_delete_tree(&format!(r"{classes}\{}", n.prog_id));
    // Applications\<exe name> is shared by every copy with that file name (installed, portable):
    // removed only while it still opens this copy
    if let Some(exe_name) = exe.file_name() {
        let app = format!(r"{classes}\Applications\{}", exe_name.to_string_lossy());
        if hkcu_get(&format!(r"{app}\shell\open\command"), "")
            .is_some_and(|c| command_program(&c).is_some_and(|p| same_path(&p, exe)))
        {
            hkcu_delete_tree(&app);
        }
    }
    changed();
}

/// The program of a shell command line: `"C:\x\a.exe" --view "%1"` → `C:\x\a.exe`.
pub fn command_program(cmd: &str) -> Option<std::path::PathBuf> {
    let c = cmd.trim();
    let p = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => c.split_whitespace().next()?,
    };
    (!p.is_empty()).then(|| std::path::PathBuf::from(p))
}

/// Same file path, ignoring case (Windows), not just a matching prefix.
pub fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

/// A string value of an HKCU key ("" = the default value).
fn hkcu_get(path: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes are passed together.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if r.is_err() {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// Deletes the key when it has neither values nor subkeys.
fn hkcu_delete_if_empty(path: &str) {
    let mut k = HKEY::default();
    // SAFETY: registry calls; the key is closed before it is deleted.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            KEY_READ,
            &mut k,
        )
        .is_err()
        {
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
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(path));
        }
    }
}

/// Opens Windows Settings → Default apps at Phosframe's page (Windows 11), or the general page.
pub fn open_default_apps() {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let uri = format!(
        "ms-settings:defaultapps?registeredAppUser={}",
        names().app_value
    );
    // SAFETY: plain ShellExecute; strings live for the call.
    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(uri),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes to HKCU under test names only (PHOSFRAME_INSTANCE): run with `--ignored`.
    #[test]
    #[ignore]
    fn register_and_unregister_leave_no_trace() {
        // SAFETY: test process, no other threads read the environment here.
        unsafe { std::env::set_var("PHOSFRAME_INSTANCE", "-assoctest") };
        let n = names();
        assert_eq!(n.app_value, "PhosframeTestassoctest");
        let exe = std::path::PathBuf::from(r"C:\Temp\PhosframeAssocTest.exe");
        // a picture type nobody else has registered here: its keys must be gone again afterwards
        let fresh = !hkcu_exists(r"Software\Classes\.cr3");
        // another copy with the same file name in another folder: its entry is not ours
        let other = std::path::PathBuf::from(r"D:\Other\PhosframeAssocTest.exe");
        register(&other, "Phosframe picture", "test").unwrap();
        unregister(&exe);
        assert!(
            hkcu_exists(r"Software\Classes\Applications\PhosframeAssocTest.exe"),
            "another copy's entry is kept"
        );
        unregister(&other);
        register(&exe, "Phosframe picture", "test").unwrap();
        assert!(registered());
        assert!(hkcu_exists(&format!(
            r"Software\Classes\{}\shell\open\command",
            n.prog_id
        )));
        assert!(hkcu_exists(
            r"Software\Classes\Applications\PhosframeAssocTest.exe\SupportedTypes"
        ));
        unregister(&exe);
        assert!(!registered());
        assert!(!hkcu_exists(&format!(r"Software\Classes\{}", n.prog_id)));
        assert!(!hkcu_exists(
            r"Software\Classes\Applications\PhosframeAssocTest.exe"
        ));
        assert!(!hkcu_exists(r"Software\PhosframeTestassoctest"));
        if fresh {
            assert!(!hkcu_exists(r"Software\Classes\.cr3"), "no empty keys left");
        }
    }

    #[test]
    fn command_program_is_compared_exactly() {
        let c = r#""C:\Apps\Phosframe\Phosframe.exe" --view "%1""#;
        let p = command_program(c).unwrap();
        assert!(same_path(
            &p,
            std::path::Path::new(r"c:\apps\phosframe\phosframe.exe")
        ));
        assert!(!same_path(
            &p,
            std::path::Path::new(r"C:\Apps\Phosframe2\Phosframe.exe")
        ));
        assert!(!same_path(
            &command_program(r#""C:\Apps\Phosframe2\Phosframe.exe" "%1""#).unwrap(),
            std::path::Path::new(r"C:\Apps\Phosframe\Phosframe.exe")
        ));
        assert_eq!(
            command_program(r"C:\a.exe %1").unwrap(),
            std::path::PathBuf::from(r"C:\a.exe")
        );
    }
}
