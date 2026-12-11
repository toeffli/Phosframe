//! Windows startup policy shared by the desktop program and its installer.

use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

/// # Safety
/// Call at process entry, before starting any other threads.
pub unsafe fn isolate_test_hooks() {
    if std::env::var_os("PHOSFRAME_INSTANCE").is_some_and(|id| !id.is_empty()) {
        return;
    }
    for (name, _) in std::env::vars_os() {
        let upper = name.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with("PHOSFRAME_")
            && !matches!(
                upper.as_str(),
                "PHOSFRAME_LOG_LEVEL" | "PHOSFRAME_RENDERER" | "PHOSFRAME_DEV"
            )
        {
            // SAFETY: single-threaded startup is the caller's precondition.
            unsafe { std::env::remove_var(name) };
        }
    }
}

pub fn powershell() -> Result<PathBuf, String> {
    let mut buffer = vec![0u16; 32768];
    // SAFETY: the slice owns the writable buffer throughout the call.
    let len = unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buffer))
    } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("GetSystemDirectoryW failed".into());
    }
    let path = PathBuf::from(OsString::from_wide(&buffer[..len]))
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    if path.is_absolute() && path.is_file() {
        Ok(path)
    } else {
        Err("Windows PowerShell unavailable".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_helper_exists() {
        assert!(
            powershell()
                .unwrap()
                .ends_with(r"WindowsPowerShell\v1.0\powershell.exe")
        );
    }
    #[test]
    fn both_modes_keep_their_own_environment() {
        if let Ok(mode) = std::env::var("AUDIT_HOOK_CHILD") {
            // SAFETY: Windows permits environment modification in a multithreaded process.
            unsafe { isolate_test_hooks() };
            for key in ["PHOSFRAME_SHOT", "PHOSFRAME_SETUP_TEST"] {
                assert_eq!(std::env::var_os(key).is_some(), mode == "isolated");
            }
            assert!(std::env::var_os("PHOSFRAME_DEV").is_some());
        } else {
            for mode in ["normal", "isolated"] {
                let mut child = std::process::Command::new(std::env::current_exe().unwrap());
                child
                    .args([
                        "--exact",
                        "windows_runtime::tests::both_modes_keep_their_own_environment",
                    ])
                    .env("AUDIT_HOOK_CHILD", mode)
                    .env("PHOSFRAME_SHOT", "unused")
                    .env("PHOSFRAME_SETUP_TEST", "1")
                    .env("PHOSFRAME_DEV", "1")
                    .env_remove("PHOSFRAME_INSTANCE");
                if mode == "isolated" {
                    child.env("PHOSFRAME_INSTANCE", "-audit");
                }
                assert!(child.status().unwrap().success());
            }
        }
    }
}
