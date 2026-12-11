include!("../../assets/winres.rs");

fn main() {
    embed(
        "Phosframe setup",
        "Phosframe_Setup.exe",
        Some("setup.manifest"),
    );
    // The setup may run elevated from the Downloads folder. DLLs that are not KnownDLLs must not
    // be picked up from the program's folder (DLL planting, CWE-427): static imports resolve from
    // System32 only, and the GUI libraries load late, after `SetDefaultDllDirectories` in `main`.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        for dll in [
            "dwmapi.dll",
            "uxtheme.dll",
            "opengl32.dll",
            "dxgi.dll",
            "uiautomationcore.dll",
        ] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        // the test harness of this binary has no GUI imports: no "/DELAYLOAD ignored" warnings
        println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
    }
}
