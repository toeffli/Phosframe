// Shared build-script helper (included by the app's and the setup's build.rs):
// icon + version information (+ optional manifest) as a Windows resource.
pub fn embed(description: &str, original_name: &str, manifest: Option<&str>) {
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = dir.join("../../assets").canonicalize().unwrap();
    let ico = assets.join("phosframe.ico");
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
    let v: Vec<u16> = ver.split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let esc = |p: &std::path::Path| p.display().to_string().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let mut rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Phosframe"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "{original_name}"
      VALUE "LegalCopyright", "MIT OR Apache-2.0"
      VALUE "OriginalFilename", "{original_name}"
      VALUE "ProductName", "Phosframe"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        ico = esc(&ico),
        a = v[0],
        b = v[1],
        c = v[2],
    );
    if let Some(m) = manifest {
        rc.push_str(&format!("1 24 \"{}\"\n", esc(&dir.join(m).canonicalize().unwrap())));
        println!("cargo:rerun-if-changed={m}");
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("res.rc");
    std::fs::write(&out, rc).unwrap();
    println!("cargo:rerun-if-changed={}", ico.display());
    println!("cargo:rerun-if-changed=../../assets/winres.rs");
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
