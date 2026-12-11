// GUI-subsystem binary in release builds (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Phosframe_Setup.exe – installer, uninstaller (`uninstall.exe --uninstall`) and packer
//! (`--pack <dir> <out.exe>`, used by the build script).
//!
//! Exit codes: 0 ok · 1 error · 2 cancelled · 3 elevation refused · 4 Phosframe still running · 5 no payload

mod ops;
mod payload;
mod ui;

use ops::{Identity, Options};
use std::path::{Path, PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub silent: bool,
    pub uninstall: bool,
    pub purge: bool,
    pub from_temp: bool,
    pub elevated: bool,
    pub start_install: bool,
    pub no_launch: bool,
    pub machine: Option<bool>,
    pub dir: Option<PathBuf>,
    pub tasks: Option<Vec<String>>,
    pub lang: Option<String>,
    pub pack: Option<(PathBuf, PathBuf)>,
}

impl Args {
    fn parse(it: impl Iterator<Item = String>) -> Args {
        let v: Vec<String> = it.collect();
        let mut a = Args::default();
        let mut i = 0;
        let val = |i: &mut usize| -> Option<String> {
            *i += 1;
            v.get(*i).cloned()
        };
        while i < v.len() {
            match v[i].to_ascii_lowercase().as_str() {
                "--silent" | "/s" | "/silent" | "/verysilent" | "-s" => a.silent = true,
                "--uninstall" => a.uninstall = true,
                "--purge" | "/purge" => a.purge = true,
                "--from-temp" => a.from_temp = true,
                "--elevated" => a.elevated = true,
                "--start-install" => a.start_install = true,
                "--no-launch" => a.no_launch = true,
                "--per-user" => a.machine = Some(false),
                "--per-machine" => a.machine = Some(true),
                "--dir" => a.dir = val(&mut i).map(PathBuf::from),
                "--lang" => a.lang = val(&mut i),
                "--tasks" => {
                    a.tasks = val(&mut i).map(|t| {
                        t.split(',')
                            .map(|s| s.trim().to_ascii_lowercase())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                }
                "--pack" => {
                    if let (Some(d), Some(o)) = (val(&mut i), val(&mut i)) {
                        a.pack = Some((d.into(), o.into()));
                    }
                }
                _ => {}
            }
            i += 1;
        }
        a
    }

    /// Options from the command line (silent install / elevated restart). Default tasks: file types.
    pub fn options(&self, ident: &Identity) -> Options {
        let machine = self.machine.unwrap_or(false);
        let tasks = self.tasks.clone().unwrap_or_else(|| vec!["assoc".into()]);
        let has = |t: &str| tasks.iter().any(|x| x == t);
        Options {
            machine,
            dir: self
                .dir
                .clone()
                .unwrap_or_else(|| ops::default_dir(machine, ident)),
            desktop: has("desktop"),
            autostart: has("autostart"),
            assoc: has("assoc"),
            printer: machine && has("printer"),
            ocr_hu: machine && has("ocr"),
            lang: self.lang.clone().unwrap_or_default(),
        }
    }
}

/// Command line that reproduces `o` (for the elevated restart).
pub fn option_args(o: &Options) -> Vec<String> {
    let mut tasks = vec![];
    for (on, t) in [
        (o.desktop, "desktop"),
        (o.autostart, "autostart"),
        (o.assoc, "assoc"),
        (o.printer, "printer"),
        (o.ocr_hu, "ocr"),
    ] {
        if on {
            tasks.push(t);
        }
    }
    vec![
        if o.machine {
            "--per-machine".into()
        } else {
            "--per-user".into()
        },
        "--dir".into(),
        o.dir.display().to_string(),
        "--tasks".into(),
        if tasks.is_empty() {
            "none".into()
        } else {
            tasks.join(",")
        },
        "--lang".into(),
        if o.lang.is_empty() {
            "en".into()
        } else {
            o.lang.clone()
        },
    ]
}

fn quote(a: &str) -> String {
    if a.is_empty() || a.contains([' ', '\t', '"']) {
        format!("\"{}\"", a.replace('"', "\\\""))
    } else {
        a.to_owned()
    }
}

/// Starts `exe` with `args`; `elevate` asks for administrator rights (UAC). With `wait` returns its exit code.
pub fn run(exe: &Path, args: &[String], elevate: bool, wait: bool) -> Result<u32, u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR};
    let params = args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
    let (file, params, verb) = (
        HSTRING::from(exe.as_os_str()),
        HSTRING::from(params),
        HSTRING::from(if elevate { "runas" } else { "open" }),
    );
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: strings outlive the call; the process handle is closed below.
    unsafe {
        if ShellExecuteExW(&mut info).is_err() {
            ops::log("start refused (UAC cancelled?)");
            return Err(3);
        }
        let mut code = 0u32;
        if wait && !info.hProcess.is_invalid() {
            WaitForSingleObject(info.hProcess, INFINITE);
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
        }
        if !info.hProcess.is_invalid() {
            let _ = CloseHandle(info.hProcess);
        }
        Ok(code)
    }
}

#[path = "../../windows_runtime.rs"]
mod windows_runtime;

fn main() {
    // SAFETY: no application threads have been started.
    unsafe { windows_runtime::isolate_test_hooks() };
    // first thing: DLLs only from System32 (see build.rs; the setup may run elevated)
    // SAFETY: no preconditions.
    unsafe {
        let _ = windows::Win32::System::LibraryLoader::SetDefaultDllDirectories(
            windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
    }
    // `args_os`: an argument that is not valid Unicode ends the setup with an error code
    // instead of a panic (no switch or folder of the setup needs one)
    let Ok(raw) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<String>, _>>()
    else {
        ops::log("command line: an argument is not valid Unicode");
        std::process::exit(87); // ERROR_INVALID_PARAMETER
    };
    let args = Args::parse(raw.into_iter());
    let ident = Identity::current();
    let exe = std::env::current_exe().unwrap_or_default();
    let me = std::fs::read(&exe).unwrap_or_default();

    if let Some((dir, out)) = &args.pack {
        let code = match payload::pack(&me, dir)
            .and_then(|b| std::fs::write(out, b).map_err(|e| e.to_string()))
        {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("pack: {e}");
                1
            }
        };
        std::process::exit(code);
    }

    if args.uninstall {
        std::process::exit(uninstall_entry(&args, &ident, &exe, &me));
    }

    let zip = match payload::split(&me) {
        Ok((_, z)) => z.to_vec(),
        Err(e) => {
            ops::log(&format!("payload: {e}"));
            if args.silent {
                std::process::exit(5);
            }
            ui::message(&format!("Phosframe Setup: {e}"));
            std::process::exit(5);
        }
    };
    if args.silent {
        let o = args.options(&ident);
        if o.machine && !ops::is_admin() {
            let mut a = vec!["--silent".to_string()];
            a.extend(option_args(&o));
            std::process::exit(run(&exe, &a, true, true).unwrap_or_else(|c| c) as i32);
        }
        let r = ops::install(&zip, &me, &o, &ident, VERSION, &mut |_, _| {});
        std::process::exit(match r {
            Ok(()) => 0,
            Err(ops::Failure::Running(_)) => 4,
            Err(ops::Failure::Folder(k)) => {
                ops::log(&format!("folder refused: {k}"));
                6
            }
            Err(ops::Failure::Other(e)) => {
                ops::log(&format!("error: {e}"));
                1
            }
        });
    }
    std::process::exit(ui::run_install(args, ident, zip, me, exe));
}

/// Uninstall: elevate when needed, move out of the program folder, then remove.
fn uninstall_entry(args: &Args, ident: &Identity, exe: &Path, me: &[u8]) -> i32 {
    let dir = args
        .dir
        .clone()
        .or_else(|| exe.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let rec: ops::Record = match std::fs::read_to_string(dir.join("install.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        Some(r) => r,
        None => {
            ops::log(&format!("uninstall: no install.json in {}", dir.display()));
            if !args.silent {
                ui::message("Phosframe: install.json not found");
            }
            return 1;
        }
    };
    let mut pass: Vec<String> = vec!["--uninstall".into()];
    if args.silent {
        pass.push("--silent".into());
    }
    if args.purge {
        pass.push("--purge".into());
    }
    if rec.options.machine && !ops::is_admin() {
        return run(exe, &pass, true, true).unwrap_or_else(|c| c) as i32;
    }
    // the uninstaller cannot delete the folder it runs from: continue from a temporary copy
    if !args.from_temp {
        // a new folder with an unpredictable name: no other process can plant or swap the copy
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
            ^ ((std::process::id() as u128) << 64);
        let tdir = std::env::temp_dir().join(format!("Phosframe_uninstall_{nonce:x}"));
        if std::fs::create_dir(&tdir).is_err() {
            return 1;
        }
        let tmp = tdir.join("uninstall.exe");
        if std::fs::write(&tmp, me).is_err() {
            return 1;
        }
        pass.extend([
            "--from-temp".into(),
            "--dir".into(),
            dir.display().to_string(),
        ]);
        return run(&tmp, &pass, false, true).unwrap_or_else(|c| c) as i32;
    }
    if args.silent {
        let code = match ops::uninstall(&rec, args.purge, &mut |_, _| {}) {
            Ok(()) => 0,
            Err(ops::Failure::Running(_)) => 4,
            Err(_) => 1,
        };
        if code == 0 {
            ops::delete_later(&dir, &rec, &[exe.to_path_buf()]);
        }
        return code;
    }
    ui::run_uninstall(rec, ident.clone(), exe.to_path_buf(), dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_and_options() {
        let a = Args::parse(
            [
                "/VERYSILENT",
                "--per-machine",
                "--dir",
                r"D:\Apps\S",
                "--tasks",
                "Desktop,printer",
                "--lang",
                "de",
            ]
            .map(String::from)
            .into_iter(),
        );
        assert!(a.silent);
        let o = a.options(&Identity::test());
        assert!(o.machine && o.desktop && o.printer && !o.assoc && !o.autostart);
        assert_eq!(o.dir, PathBuf::from(r"D:\Apps\S"));
        // the elevated restart gets exactly the same options
        let again = Args::parse(option_args(&o).into_iter()).options(&Identity::test());
        assert_eq!(again, o);
        // per-user cannot install the printer (needs admin)
        let u = Args::parse(["--tasks", "printer,ocr"].map(String::from).into_iter())
            .options(&Identity::test());
        assert!(!u.printer && !u.ocr_hu && !u.machine);
        assert_eq!(quote(r"C:\Program Files\x"), r#""C:\Program Files\x""#);
    }
}
