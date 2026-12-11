//! Capture library: one SQLite file with the catalogue and an FTS5 index over
//! title, application, tags and OCR text. Files stay where they are; the library only references them.

use image::RgbaImage;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub path: PathBuf,
    pub kind: String,
    /// Unix seconds.
    pub created: i64,
    pub width: u32,
    pub height: u32,
    pub app: String,
    pub title: String,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub ocr: Option<String>,
    /// JPEG bytes, longest side 320 px.
    pub thumb: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    /// Free text: every word must match title, app, tags or recognised text (prefix match).
    pub text: String,
    pub kind: Option<String>,
    pub app: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub favorites_only: bool,
    pub tag: Option<String>,
    pub collection: Option<i64>,
    pub limit: usize,
}

pub struct NewItem<'a> {
    pub path: &'a Path,
    pub kind: &'a str,
    pub created: i64,
    pub width: u32,
    pub height: u32,
    pub app: &'a str,
    pub title: &'a str,
    pub thumb: Vec<u8>,
}

pub struct Library {
    conn: Connection,
}

type R<T> = Result<T, String>;

/// Whether `p` is known to be gone: "not found", and the deepest part of its path that exists
/// can be reached. A missing drive or share, a junction or link whose target is gone (an
/// unplugged disk behind it), or any error other than "not found" keeps the entry.
fn is_gone(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(_) => return false,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return false,
    }
    for a in p.ancestors() {
        match std::fs::symlink_metadata(a) {
            // a link or junction counts only if its target is there (`p` itself: a dangling link)
            Ok(m) if is_link(&m) => return a != p && std::fs::metadata(a).is_ok(),
            Ok(_) => return true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        }
    }
    false
}

fn is_link(m: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT: junctions and mount points too, not only symlinks
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.file_type().is_symlink()
    }
}

fn e(err: rusqlite::Error) -> String {
    err.to_string()
}

/// JPEG thumbnail, longest side 320 px.
pub fn make_thumb(img: &RgbaImage) -> Vec<u8> {
    let s = (320.0 / img.width().max(img.height()).max(1) as f32).min(1.0);
    let t = image::imageops::thumbnail(
        img,
        ((img.width() as f32 * s) as u32).max(1),
        ((img.height() as f32 * s) as u32).max(1),
    );
    let rgb = image::DynamicImage::ImageRgba8(t).to_rgb8();
    let mut out = vec![];
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
    let _ = rgb.write_with_encoder(enc);
    out
}

/// Turns user input into an FTS5 query: each word as a quoted prefix term (AND).
fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '@' || *c == '.' || *c == '-' || *c == '_')
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

impl Library {
    pub fn open(path: &Path) -> R<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|x| x.to_string())?;
        }
        Self::init(Connection::open(path).map_err(e)?)
    }

    pub fn open_in_memory() -> R<Self> {
        Self::init(Connection::open_in_memory().map_err(e)?)
    }

    fn init(conn: Connection) -> R<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS items(
                id INTEGER PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                created INTEGER NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                app TEXT NOT NULL DEFAULT '',
                title TEXT NOT NULL DEFAULT '',
                favorite INTEGER NOT NULL DEFAULT 0,
                tags TEXT NOT NULL DEFAULT '',
                ocr TEXT,
                thumb BLOB NOT NULL);
             CREATE INDEX IF NOT EXISTS items_created ON items(created);
             CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(title, app, tags, ocr, tokenize='unicode61 remove_diacritics 2');
             CREATE TABLE IF NOT EXISTS collections(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
             CREATE TABLE IF NOT EXISTS collection_items(
                collection INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                item INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                PRIMARY KEY(collection, item));",
        )
        .map_err(e)?;
        Ok(Self { conn })
    }

    /// Runs `f` as one transaction: a catalogue change and its search-index update land together
    /// or not at all.
    fn atomic<T>(&self, f: impl FnOnce() -> R<T>) -> R<T> {
        let tx = self.conn.unchecked_transaction().map_err(e)?;
        let v = f()?;
        tx.commit().map_err(e)?;
        Ok(v)
    }

    fn reindex(&self, id: i64) -> R<()> {
        self.conn
            .execute("DELETE FROM items_fts WHERE rowid=?1", params![id])
            .map_err(e)?;
        self.conn
            .execute("INSERT INTO items_fts(rowid, title, app, tags, ocr) SELECT id, title, app, tags, coalesce(ocr,'') FROM items WHERE id=?1", params![id])
            .map_err(e)?;
        Ok(())
    }

    /// Adds or updates (by path) an item; returns its id.
    pub fn add(&self, n: &NewItem<'_>) -> R<i64> {
        self.atomic(|| self.add_inner(n))
    }

    fn add_inner(&self, n: &NewItem<'_>) -> R<i64> {
        let path = n.path.to_string_lossy();
        self.conn
            .execute(
                "INSERT INTO items(path, kind, created, width, height, app, title, thumb) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                 ON CONFLICT(path) DO UPDATE SET kind=excluded.kind, width=excluded.width, height=excluded.height, thumb=excluded.thumb,
                    app=CASE WHEN excluded.app<>'' THEN excluded.app ELSE items.app END,
                    title=CASE WHEN excluded.title<>'' THEN excluded.title ELSE items.title END",
                params![path, n.kind, n.created, n.width, n.height, n.app, n.title, n.thumb],
            )
            .map_err(e)?;
        let id: i64 = self
            .conn
            .query_row("SELECT id FROM items WHERE path=?1", params![path], |r| {
                r.get(0)
            })
            .map_err(e)?;
        self.reindex(id)?;
        Ok(id)
    }

    pub fn contains_path(&self, p: &Path) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM items WHERE path=?1",
                params![p.to_string_lossy()],
                |_| Ok(()),
            )
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    /// Stores the text read from `path`. The row must still be that file: the worker read the
    /// id earlier, and SQLite may give a removed item's id to a new one in the meantime.
    pub fn set_ocr(&self, id: i64, path: &Path, text: &str) -> R<()> {
        self.atomic(|| {
            let n = self
                .conn
                .execute(
                    "UPDATE items SET ocr=?2 WHERE id=?1 AND path=?3",
                    params![id, text, path.to_string_lossy()],
                )
                .map_err(e)?;
            if n == 0 {
                return Ok(());
            }
            self.reindex(id)
        })
    }

    pub fn set_favorite(&self, id: i64, fav: bool) -> R<()> {
        self.conn
            .execute("UPDATE items SET favorite=?2 WHERE id=?1", params![id, fav])
            .map_err(e)?;
        Ok(())
    }

    pub fn set_tags(&self, id: i64, tags: &[String]) -> R<()> {
        let clean: Vec<String> = tags
            .iter()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty() && !t.contains(','))
            .collect();
        self.atomic(|| {
            self.conn
                .execute(
                    "UPDATE items SET tags=?2 WHERE id=?1",
                    params![id, clean.join(",")],
                )
                .map_err(e)?;
            self.reindex(id)
        })
    }

    pub fn set_title(&self, id: i64, title: &str) -> R<()> {
        self.atomic(|| {
            self.conn
                .execute("UPDATE items SET title=?2 WHERE id=?1", params![id, title])
                .map_err(e)?;
            self.reindex(id)
        })
    }

    /// Removes the catalogue entry only (the file is handled by the caller).
    pub fn remove(&self, id: i64) -> R<()> {
        self.atomic(|| {
            self.conn
                .execute("DELETE FROM items WHERE id=?1", params![id])
                .map_err(e)?;
            self.conn
                .execute("DELETE FROM items_fts WHERE rowid=?1", params![id])
                .map_err(e)?;
            Ok(())
        })
    }

    /// Drops entries whose file is gone; returns how many. A file that only cannot be reached
    /// now (drive not connected, share offline, no access) keeps its entry with its tags,
    /// favourite mark and collections.
    pub fn prune_missing(&self) -> R<usize> {
        let ids: Vec<(i64, String)> = {
            let mut st = self.conn.prepare("SELECT id, path FROM items").map_err(e)?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(e)?
                .filter_map(Result::ok)
                .collect()
        };
        let mut n = 0;
        for (id, p) in ids {
            if is_gone(Path::new(&p)) {
                // only if the row is still that file (see `set_ocr`)
                n += self.atomic(|| {
                    let k = self
                        .conn
                        .execute("DELETE FROM items WHERE id=?1 AND path=?2", params![id, p])
                        .map_err(e)?;
                    if k > 0 {
                        self.conn
                            .execute("DELETE FROM items_fts WHERE rowid=?1", params![id])
                            .map_err(e)?;
                    }
                    Ok(k)
                })?;
            }
        }
        Ok(n)
    }

    pub fn needs_ocr(&self, limit: usize) -> R<Vec<(i64, PathBuf)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, path FROM items WHERE ocr IS NULL ORDER BY created DESC LIMIT ?1")
            .map_err(e)?;
        let v = st
            .query_map(params![limit as i64], |r| {
                Ok((r.get::<_, i64>(0)?, PathBuf::from(r.get::<_, String>(1)?)))
            })
            .map_err(e)?;
        Ok(v.filter_map(Result::ok).collect())
    }

    /// The thumbnail of one item (search results come without it, to keep them small).
    pub fn thumb(&self, id: i64) -> R<Vec<u8>> {
        self.conn
            .query_row("SELECT thumb FROM items WHERE id=?1", params![id], |r| {
                r.get(0)
            })
            .map_err(e)
    }

    pub fn get(&self, id: i64) -> R<Option<Item>> {
        let mut st = self.conn.prepare("SELECT id,path,kind,created,width,height,app,title,favorite,tags,ocr,thumb FROM items WHERE id=?1").map_err(e)?;
        st.query_row(params![id], row_to_item).optional().map_err(e)
    }

    pub fn search(&self, q: &Query) -> R<Vec<Item>> {
        let mut sql = String::from(
            // no thumbnails here (up to 2000 rows): `thumb(id)` loads them for the visible items
            "SELECT i.id,i.path,i.kind,i.created,i.width,i.height,i.app,i.title,i.favorite,i.tags,i.ocr,x'' FROM items i",
        );
        let mut conds: Vec<String> = vec![];
        let mut args: Vec<rusqlite::types::Value> = vec![];
        if let Some(f) = fts_query(&q.text) {
            sql.push_str(" JOIN items_fts f ON f.rowid = i.id");
            conds.push("items_fts MATCH ?".into());
            args.push(f.into());
        }
        if let Some(c) = q.collection {
            sql.push_str(" JOIN collection_items ci ON ci.item = i.id");
            conds.push("ci.collection = ?".into());
            args.push(c.into());
        }
        if let Some(k) = &q.kind {
            conds.push("i.kind = ?".into());
            args.push(k.clone().into());
        }
        if let Some(a) = &q.app {
            conds.push("i.app = ?".into());
            args.push(a.clone().into());
        }
        if let Some(t) = q.from {
            conds.push("i.created >= ?".into());
            args.push(t.into());
        }
        if let Some(t) = q.to {
            conds.push("i.created < ?".into());
            args.push(t.into());
        }
        if q.favorites_only {
            conds.push("i.favorite = 1".into());
        }
        if let Some(t) = &q.tag {
            // % and _ in a tag are literal characters, not wildcards
            conds.push(r"(',' || i.tags || ',') LIKE ? ESCAPE '\'".into());
            let t = t
                .replace('\\', r"\\")
                .replace('%', r"\%")
                .replace('_', r"\_");
            args.push(format!("%,{t},%").into());
        }
        if !conds.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conds.join(" AND "));
        }
        sql.push_str(" ORDER BY i.created DESC, i.id DESC LIMIT ?");
        args.push((if q.limit == 0 { 5000 } else { q.limit } as i64).into());
        let mut st = self.conn.prepare(&sql).map_err(e)?;
        let rows = st
            .query_map(rusqlite::params_from_iter(args), row_to_item)
            .map_err(e)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn apps(&self) -> R<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT DISTINCT app FROM items WHERE app<>'' ORDER BY app")
            .map_err(e)?;
        let v = st.query_map([], |r| r.get(0)).map_err(e)?;
        Ok(v.filter_map(Result::ok).collect())
    }

    pub fn tags(&self) -> R<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT tags FROM items WHERE tags<>''")
            .map_err(e)?;
        let mut all: Vec<String> = st
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(e)?
            .filter_map(Result::ok)
            .flat_map(|t| t.split(',').map(str::to_owned).collect::<Vec<_>>())
            .collect();
        all.sort();
        all.dedup();
        Ok(all)
    }

    pub fn create_collection(&self, name: &str) -> R<i64> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO collections(name) VALUES(?1)",
                params![name.trim()],
            )
            .map_err(e)?;
        self.conn
            .query_row(
                "SELECT id FROM collections WHERE name=?1",
                params![name.trim()],
                |r| r.get(0),
            )
            .map_err(e)
    }

    pub fn delete_collection(&self, id: i64) -> R<()> {
        self.conn
            .execute("DELETE FROM collections WHERE id=?1", params![id])
            .map_err(e)?;
        Ok(())
    }

    pub fn collections(&self) -> R<Vec<(i64, String, usize)>> {
        let mut st = self
            .conn
            .prepare("SELECT c.id, c.name, count(ci.item) FROM collections c LEFT JOIN collection_items ci ON ci.collection=c.id GROUP BY c.id ORDER BY c.name")
            .map_err(e)?;
        let v = st
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? as usize))
            })
            .map_err(e)?;
        Ok(v.filter_map(Result::ok).collect())
    }

    pub fn add_to_collection(&self, item: i64, collection: i64) -> R<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO collection_items(collection, item) VALUES(?1,?2)",
                params![collection, item],
            )
            .map_err(e)?;
        Ok(())
    }

    pub fn remove_from_collection(&self, item: i64, collection: i64) -> R<()> {
        self.conn
            .execute(
                "DELETE FROM collection_items WHERE collection=?1 AND item=?2",
                params![collection, item],
            )
            .map_err(e)?;
        Ok(())
    }
}

fn row_to_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let tags: String = r.get(9)?;
    Ok(Item {
        id: r.get(0)?,
        path: PathBuf::from(r.get::<_, String>(1)?),
        kind: r.get(2)?,
        created: r.get(3)?,
        width: r.get::<_, i64>(4)? as u32,
        height: r.get::<_, i64>(5)? as u32,
        app: r.get(6)?,
        title: r.get(7)?,
        favorite: r.get::<_, i64>(8)? != 0,
        tags: if tags.is_empty() {
            vec![]
        } else {
            tags.split(',').map(str::to_owned).collect()
        },
        ocr: r.get(10)?,
        thumb: r.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(lib: &Library, name: &str, app: &str, created: i64) -> i64 {
        lib.add(&NewItem {
            path: Path::new(&format!(r"C:\x\{name}.png")),
            kind: "capture-region",
            created,
            width: 10,
            height: 10,
            app,
            title: name,
            thumb: make_thumb(&RgbaImage::new(10, 10)),
        })
        .unwrap()
    }

    /// A failed search-index update leaves the catalogue as it was (one transaction).
    #[test]
    fn title_and_search_index_change_together() {
        let lib = Library::open_in_memory().unwrap();
        let a = add(&lib, "alpha", "", 100);
        lib.conn.execute_batch("DROP TABLE items_fts").unwrap();
        assert!(lib.set_title(a, "beta").is_err());
        let title: String = lib
            .conn
            .query_row("SELECT title FROM items WHERE id=?1", params![a], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(title, "alpha");
    }

    /// Only entries whose file is really gone are dropped: one on a drive that is not there now
    /// stays.
    #[test]
    fn prune_keeps_files_on_a_missing_drive() {
        let dir = std::env::temp_dir().join(format!("sl-prune-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let here = dir.join("here.png");
        std::fs::write(&here, b"x").unwrap();
        let free = ('D'..='Z')
            .rev()
            .find(|c| std::fs::metadata(format!("{c}:\\")).is_err())
            .expect("a free drive letter");
        let offline = PathBuf::from(format!(r"{free}:\Captures\shot.png"));
        let lib = Library::open_in_memory().unwrap();
        fn item(p: &Path) -> NewItem<'_> {
            NewItem {
                path: p,
                kind: "capture-region",
                created: 1,
                width: 1,
                height: 1,
                app: "",
                title: "",
                thumb: vec![],
            }
        }
        lib.add(&item(&here)).unwrap();
        lib.add(&item(&dir.join("deleted.png"))).unwrap();
        let off = lib.add(&item(&offline)).unwrap();
        lib.set_favorite(off, true).unwrap();
        let pruned = lib.prune_missing().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(pruned, 1);
        assert!(lib.contains_path(&here) && lib.contains_path(&offline));
    }

    /// A file behind a junction whose target is gone (a disk that is not plugged in) keeps its
    /// entry; a file that is really deleted next to it does not.
    #[test]
    fn prune_keeps_files_behind_a_broken_junction() {
        let dir = std::env::temp_dir().join(format!("sl-prune-j-{}", std::process::id()));
        let target = dir.join("disk");
        let link = dir.join("link");
        std::fs::create_dir_all(&target).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(ok, "mklink /J");
        std::fs::write(target.join("away.png"), b"x").unwrap();
        let lib = Library::open_in_memory().unwrap();
        let item = |p: &Path| {
            lib.add(&NewItem {
                path: p,
                kind: "capture-region",
                created: 1,
                width: 1,
                height: 1,
                app: "",
                title: "",
                thumb: vec![],
            })
            .unwrap()
        };
        let away = link.join("away.png");
        item(&away);
        item(&dir.join("deleted.png"));
        std::fs::remove_dir_all(&target).unwrap();
        let pruned = lib.prune_missing().unwrap();
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(pruned, 1);
        assert!(lib.contains_path(&away));
    }

    /// OCR text goes to the file it was read from, also when its id was given to a new item.
    #[test]
    fn late_ocr_does_not_land_on_a_new_item_with_the_same_id() {
        let lib = Library::open_in_memory().unwrap();
        let old = add(&lib, "old", "", 1);
        lib.remove(old).unwrap();
        let new = add(&lib, "new", "", 2);
        lib.set_ocr(old, Path::new(r"C:\x\old.png"), "régi szöveg")
            .unwrap();
        let hits = lib
            .search(&Query {
                text: "régi".into(),
                ..Query::default()
            })
            .unwrap();
        assert_eq!(old, new, "SQLite gave the removed id to the new item");
        assert!(hits.is_empty());
        assert_eq!(lib.needs_ocr(10).unwrap().len(), 1);
    }

    #[test]
    fn full_text_search_over_title_app_tags_and_ocr() {
        let lib = Library::open_in_memory().unwrap();
        let a = add(&lib, "Számla", "Excel", 100);
        let b = add(&lib, "Beállítások", "Settings", 200);
        lib.set_ocr(
            b,
            Path::new(r"C:\x\Beállítások.png"),
            "Hálózat és internet – Wi-Fi jelszó",
        )
        .unwrap();
        lib.set_tags(a, &["pénzügy".into(), "Q4".into()]).unwrap();
        let ids = |q: &str| {
            lib.search(&Query {
                text: q.into(),
                ..Query::default()
            })
            .unwrap()
            .iter()
            .map(|i| i.id)
            .collect::<Vec<_>>()
        };
        assert_eq!(ids("halozat"), vec![b], "diacritics-insensitive OCR match");
        assert_eq!(ids("exc"), vec![a], "prefix on app");
        assert_eq!(ids("pénzügy"), vec![a], "tags");
        assert_eq!(ids(""), vec![b, a], "newest first");
        assert!(ids("nincsilyen").is_empty());
    }

    #[test]
    fn tag_filter_takes_wildcards_literally_and_search_has_no_thumbnails() {
        let lib = Library::open_in_memory().unwrap();
        let a = add(&lib, "a", "", 100);
        let b = add(&lib, "b", "", 200);
        lib.set_tags(a, &["50%_off".into()]).unwrap();
        lib.set_tags(b, &["50x-off".into(), "5099off".into()])
            .unwrap();
        let r = lib
            .search(&Query {
                tag: Some("50%_off".into()),
                ..Query::default()
            })
            .unwrap();
        assert_eq!(r.iter().map(|i| i.id).collect::<Vec<_>>(), vec![a]);
        assert!(r[0].thumb.is_empty());
        assert!(!lib.thumb(a).unwrap().is_empty());
    }

    #[test]
    fn filters_favorites_collections_and_upsert() {
        let lib = Library::open_in_memory().unwrap();
        let a = add(&lib, "a", "Excel", 100);
        let b = add(&lib, "b", "Word", 200);
        let _c = add(&lib, "c", "Word", 300);
        assert_eq!(
            add(&lib, "a", "", 999),
            a,
            "same path updates instead of duplicating"
        );
        lib.set_favorite(a, true).unwrap();
        let q = |q: Query| lib.search(&q).unwrap().len();
        assert_eq!(
            q(Query {
                favorites_only: true,
                ..Query::default()
            }),
            1
        );
        assert_eq!(
            q(Query {
                app: Some("Word".into()),
                ..Query::default()
            }),
            2
        );
        assert_eq!(
            q(Query {
                from: Some(150),
                to: Some(250),
                ..Query::default()
            }),
            1
        );
        let col = lib.create_collection("Doksi").unwrap();
        lib.add_to_collection(b, col).unwrap();
        lib.add_to_collection(b, col).unwrap();
        assert_eq!(
            q(Query {
                collection: Some(col),
                ..Query::default()
            }),
            1
        );
        assert_eq!(lib.collections().unwrap(), vec![(col, "Doksi".into(), 1)]);
        assert_eq!(
            lib.apps().unwrap(),
            vec!["Excel".to_string(), "Word".to_string()]
        );
        lib.remove(b).unwrap();
        assert_eq!(lib.collections().unwrap()[0].2, 0, "membership cascades");
        assert_eq!(
            lib.get(a).unwrap().unwrap().app,
            "Excel",
            "empty app on update keeps the old one"
        );
    }

    #[test]
    fn prune_and_ocr_queue() {
        let dir = std::env::temp_dir().join(format!("phosframe-lib-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lib = Library::open(&dir.join("library.db")).unwrap();
        let real = dir.join("real.png");
        RgbaImage::new(4, 4).save(&real).unwrap();
        let id = lib
            .add(&NewItem {
                path: &real,
                kind: "k",
                created: 1,
                width: 4,
                height: 4,
                app: "",
                title: "",
                thumb: vec![],
            })
            .unwrap();
        add(&lib, "gone", "", 2);
        assert_eq!(lib.needs_ocr(10).unwrap().len(), 2);
        assert_eq!(lib.prune_missing().unwrap(), 1);
        lib.set_ocr(id, &real, "").unwrap();
        assert!(lib.needs_ocr(10).unwrap().is_empty());
        drop(lib);
        let _ = std::fs::remove_dir_all(dir);
    }
}
