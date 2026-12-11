//! Cloud sync folders found on this computer. Phosframe only copies files into them; the provider's
//! own sync client does the upload (no account, no token, nothing sent by Phosframe).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct SyncFolder {
    pub name: String,
    pub path: PathBuf,
}

fn dropbox(base: &Path) -> Vec<SyncFolder> {
    let Ok(text) = std::fs::read_to_string(base.join("Dropbox").join("info.json")) else {
        return vec![];
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return vec![];
    };
    ["personal", "business"]
        .iter()
        .filter_map(|k| {
            v.get(k)?.get("path")?.as_str().map(|p| SyncFolder {
                name: format!("Dropbox ({k})"),
                path: PathBuf::from(p),
            })
        })
        .collect()
}

/// OneDrive (personal / work), Dropbox, Google Drive and iCloud Drive folders that exist.
pub fn sync_folders() -> Vec<SyncFolder> {
    let mut out = vec![];
    for (var, name) in [
        ("OneDrive", "OneDrive"),
        ("OneDriveCommercial", "OneDrive (work)"),
    ] {
        if let Ok(p) = std::env::var(var) {
            out.push(SyncFolder {
                name: name.into(),
                path: p.into(),
            });
        }
    }
    for var in ["LOCALAPPDATA", "APPDATA"] {
        if let Ok(p) = std::env::var(var) {
            out.extend(dropbox(Path::new(&p)));
        }
    }
    // Google Drive for desktop mounts a drive letter with "My Drive" (localised names too)
    for letter in b'D'..=b'Z' {
        for my in ["My Drive", "Meine Ablage", "Saját meghajtó"] {
            let p = PathBuf::from(format!("{}:\\{my}", letter as char));
            if p.is_dir() {
                out.push(SyncFolder {
                    name: "Google Drive".into(),
                    path: p,
                });
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        out.push(SyncFolder {
            name: "iCloud Drive".into(),
            path: Path::new(&home).join("iCloudDrive"),
        });
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| f.path.is_dir() && seen.insert(f.path.clone()));
    out
}

/// Copies `file` into `<folder>\Phosframe\` (never overwrites: adds a number) and returns the copy's path.
pub fn copy_into(folder: &Path, file: &Path) -> Result<PathBuf, String> {
    let dir = folder.join("Phosframe");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = file.file_name().ok_or("no file name")?;
    let mut target = dir.join(name);
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = file
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    std::fs::copy(file, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_without_overwriting() {
        let root = std::env::temp_dir().join(format!("sl-cloud-{}", std::process::id()));
        let src = root.join("a.png");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&src, b"x").unwrap();
        let a = copy_into(&root, &src).unwrap();
        let b = copy_into(&root, &src).unwrap();
        assert_eq!(a, root.join("Phosframe").join("a.png"));
        assert_eq!(b, root.join("Phosframe").join("a (2).png"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dropbox_info_is_read() {
        let root = std::env::temp_dir().join(format!("sl-dbx-{}", std::process::id()));
        let target = root.join("Dropbox Folder");
        std::fs::create_dir_all(root.join("Dropbox")).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        let json = serde_json::json!({ "personal": { "path": target.to_string_lossy() } });
        std::fs::write(root.join("Dropbox").join("info.json"), json.to_string()).unwrap();
        assert_eq!(
            dropbox(&root),
            vec![SyncFolder {
                name: "Dropbox (personal)".into(),
                path: target
            }]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn listed_folders_exist() {
        assert!(sync_folders().iter().all(|f| f.path.is_dir()));
    }
}
