//! Maintenance: trash bin, backups, export/import, diagnostic bundles, update checks, duplicate
//! files and pages, CBR→CBZ conversion, extension repair and on-demand meta-tagging.
//! Anything that changes a user's files checks the "allow file changes" switch first.

use crate::ctx::Core;
use crate::db::{bump_version, now};
use crate::formats::{self, Format};
use crate::jobs::JobCtx;
use crate::metadata::comicinfo::ComicInfo;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn require_file_changes(core: &Core) -> Result<(), String> {
    if core.settings().allow_file_changes {
        Ok(())
    } else {
        Err("Changing files in your libraries is switched off. Turn on \"Allow ComicsCache to change my files\" in Settings → Safety first.".into())
    }
}

// ------------------------------------------------------------------ trash

fn trash_dir_for(core: &Core, path: &Path) -> PathBuf {
    // Prefer a trash folder inside the library so moves are instant (same drive).
    for lib in crate::repo::libraries(&core.db) {
        if path.starts_with(&lib.root_path) {
            return PathBuf::from(&lib.root_path).join(crate::legacy::TRASH_DIR);
        }
    }
    core.data_dir.join("trash")
}

/// Moves a file to the trash bin and records where it came from.
pub fn trash_file(core: &Core, path: &Path, library_id: Option<i64>) -> Result<i64, String> {
    let dir = trash_dir_for(core, path);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = dir.join(format!(
        "{stamp}-{}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
    if std::fs::rename(path, &dest).is_err() {
        std::fs::copy(path, &dest)
            .map_err(|e| format!("Couldn't move {} to the trash: {e}", path.display()))?;
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    core.db
        .with(|c| {
            c.execute("INSERT INTO trash(original_path,trash_path,library_id,size,deleted_at) VALUES(?1,?2,?3,?4,?5)", params![path.to_string_lossy(), dest.to_string_lossy(), library_id, size, now()])?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())
}

/// Deletes a book the user chose to delete (after confirming). Goes to the trash when enabled.
pub fn delete_book(core: &Core, book_id: i64) -> Result<String, String> {
    let b = crate::repo::book(&core.db, book_id).ok_or("That book no longer exists")?;
    let p = PathBuf::from(&b.path);
    if p.exists() {
        if core.settings().use_trash {
            trash_file(core, &p, Some(b.library_id))?;
        } else {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    core.db
        .tx(|c| {
            c.execute("UPDATE books SET deleted_at=?2 WHERE id=?1", params![book_id, now()])?;
            c.execute("DELETE FROM search_fts WHERE entity='b' AND entity_id=?1", [book_id])?;
            c.execute("UPDATE series SET book_count=(SELECT COUNT(*) FROM books b WHERE b.series_id=?1 AND b.deleted_at IS NULL AND b.missing=0) WHERE id=?1", [b.series_id])?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    let _ = crate::scanner::link_issues(core);
    bump_version();
    Ok(format!("Moved {} to the trash", b.file_name))
}

#[derive(Clone, Debug)]
pub struct TrashItem {
    pub id: i64,
    pub original_path: String,
    pub trash_path: String,
    pub size: i64,
    pub deleted_at: String,
}

pub fn trash_items(core: &Core) -> Vec<TrashItem> {
    core.db
        .with(|c| {
            let mut st = c.prepare(
                "SELECT id,original_path,trash_path,size,deleted_at FROM trash ORDER BY id DESC",
            )?;
            let v = st
                .query_map([], |r| {
                    Ok(TrashItem {
                        id: r.get(0)?,
                        original_path: r.get(1)?,
                        trash_path: r.get(2)?,
                        size: r.get(3)?,
                        deleted_at: r.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

pub fn missing_books(core: &Core) -> Vec<(i64, String)> {
    core.db
        .with(|c| {
            let mut st = c.prepare("SELECT id,path FROM books WHERE missing=1 ORDER BY path")?;
            let v = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

/// Puts a trashed file back where it was and rescans its folder.
pub fn restore(core: &Core, trash_id: i64) -> Result<String, String> {
    let item = trash_items(core)
        .into_iter()
        .find(|t| t.id == trash_id)
        .ok_or("That item is no longer in the trash")?;
    let orig = PathBuf::from(&item.original_path);
    if orig.exists() {
        return Err(format!(
            "{} already exists; move it away first",
            orig.display()
        ));
    }
    if let Some(parent) = orig.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if std::fs::rename(&item.trash_path, &orig).is_err() {
        std::fs::copy(&item.trash_path, &orig).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&item.trash_path);
    }
    core.db
        .tx(|c| {
            c.execute("DELETE FROM trash WHERE id=?1", [trash_id])?;
            // Un-delete the book record when it still exists so progress is kept.
            c.execute(
                "UPDATE books SET deleted_at=NULL, missing=0 WHERE path=?1",
                [&item.original_path],
            )?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    let lib: Option<i64> = core
        .db
        .with(|c| {
            c.query_row(
                "SELECT library_id FROM books WHERE path=?1",
                [&item.original_path],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten();
    if let (Some(lib), Some(folder)) = (lib, orig.parent()) {
        let _ = crate::scanner::scan_library(core, &JobCtx::detached(), lib, Some(folder));
    }
    bump_version();
    Ok(format!("Restored {}", orig.display()))
}

/// Permanently deletes trashed files and forgets missing books.
pub fn empty_trash(core: &Core) -> Result<String, String> {
    let items = trash_items(core);
    let mut n = 0;
    for t in &items {
        if std::fs::remove_file(&t.trash_path).is_ok() || !Path::new(&t.trash_path).exists() {
            let _ = core
                .db
                .with(|c| c.execute("DELETE FROM trash WHERE id=?1", [t.id]));
            n += 1;
        }
    }
    let _ = core
        .db
        .with(|c| c.execute("DELETE FROM books WHERE deleted_at IS NOT NULL", []));
    let forgotten = crate::scanner::forget_missing(core, None).map_err(|e| e.to_string())?;
    Ok(format!(
        "Deleted {n} trashed files and forgot {forgotten} missing books"
    ))
}

// ------------------------------------------------------------------ backup, export, import

pub fn backup_database(core: &Core, dest: &Path) -> Result<String, String> {
    if dest.exists() {
        std::fs::remove_file(dest).map_err(|e| e.to_string())?;
    }
    core.db
        .with(|c| c.execute("VACUUM INTO ?1", [dest.to_string_lossy()]))
        .map_err(|e| format!("Backup failed: {e}"))?;
    Ok(format!("Saved a backup to {}", dest.display()))
}

pub fn default_backup_path(core: &Core) -> PathBuf {
    core.data_dir.join("backups").join(format!(
        "comicscache-{}.db",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ))
}

/// Stages a backup to replace the current database on the next start.
pub fn stage_restore(core: &Core, backup: &Path) -> Result<String, String> {
    let c = rusqlite::Connection::open(backup)
        .map_err(|e| format!("That file isn't a ComicsCache backup: {e}"))?;
    let ok: Result<i64, _> = c.query_row("SELECT COUNT(*) FROM libraries", [], |r| r.get(0));
    if ok.is_err() {
        return Err("That file isn't a ComicsCache backup".into());
    }
    drop(c);
    std::fs::copy(backup, core.data_dir.join("restore-pending.db")).map_err(|e| e.to_string())?;
    Ok("The backup will be restored the next time ComicsCache starts".into())
}

/// Applies a staged restore (called at start-up, before the database opens).
pub fn apply_pending_restore(data_dir: &Path) -> Option<String> {
    let pending = data_dir.join("restore-pending.db");
    if !pending.exists() {
        return None;
    }
    let db = data_dir.join(crate::legacy::DB_FILE);
    let _ = std::fs::rename(
        &db,
        data_dir.join(format!(
            "comicscache-before-restore-{}.db",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        )),
    );
    let _ = std::fs::remove_file(data_dir.join("comicscache.db-wal"));
    let _ = std::fs::remove_file(data_dir.join("comicscache.db-shm"));
    std::fs::rename(&pending, &db).ok()?;
    Some("Restored the database from a backup".into())
}

/// Runs a read-only query and returns the rows as JSON objects.
pub fn table_rows(core: &Core, sql: &str) -> serde_json::Value {
    table_json(core, sql)
}

fn table_json(core: &Core, sql: &str) -> serde_json::Value {
    core.db
        .with(|c| {
            let mut st = c.prepare(sql)?;
            let names: Vec<String> = st.column_names().map(|s| s.to_string()).collect();
            let rows = st
                .query_map([], |r| {
                    let mut m = serde_json::Map::new();
                    for (i, n) in names.iter().enumerate() {
                        let v: rusqlite::types::Value = r.get(i)?;
                        m.insert(
                            n.clone(),
                            match v {
                                rusqlite::types::Value::Null => serde_json::Value::Null,
                                rusqlite::types::Value::Integer(x) => x.into(),
                                rusqlite::types::Value::Real(x) => x.into(),
                                rusqlite::types::Value::Text(x) => x.into(),
                                rusqlite::types::Value::Blob(_) => serde_json::Value::Null,
                            },
                        );
                    }
                    Ok(serde_json::Value::Object(m))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(serde_json::Value::Array(rows))
        })
        .unwrap_or(serde_json::Value::Null)
}

/// Exports metadata, reading progress, collections, read lists and the watchlist as JSON
/// (no passwords or keys).
pub fn export_json(core: &Core, dest: &Path) -> Result<String, String> {
    let v = serde_json::json!({
        "exported_at": now(),
        "version": env!("CARGO_PKG_VERSION"),
        "users": table_json(core, "SELECT id,username,email,is_admin,age_rating_max,labels_allow,labels_exclude FROM users"),
        "libraries": table_json(core, "SELECT id,name,root_path,settings_json FROM libraries"),
        "series": table_json(core, "SELECT * FROM series"),
        "books": table_json(core, "SELECT id,series_id,path,number,title,summary,release_date,writers,artists,publisher,genres,tags,age_rating,isbn,comicvine_id,story_arc,is_annual,locked,characters FROM books WHERE deleted_at IS NULL"),
        "read_progress": table_json(core, "SELECT p.user_id, b.path, p.page, p.completed, p.locator, p.updated_at FROM read_progress p JOIN books b ON b.id=p.book_id"),
        "collections": table_json(core, "SELECT c.name, s.name AS series, cs.position FROM collection_series cs JOIN collections c ON c.id=cs.collection_id JOIN series s ON s.id=cs.series_id"),
        "readlists": table_json(core, "SELECT r.name, b.path, rb.position FROM readlist_books rb JOIN readlists r ON r.id=rb.readlist_id JOIN books b ON b.id=rb.book_id"),
        "issues": table_json(core, "SELECT * FROM issues"),
        "story_arcs": table_json(core, "SELECT * FROM story_arcs"),
    });
    std::fs::write(dest, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    Ok(format!("Exported to {}", dest.display()))
}

/// Imports reading progress, collections and read lists from an export, matching books by path.
pub fn import_json(core: &Core, src: &Path) -> Result<String, String> {
    let raw = std::fs::read_to_string(src).map_err(|e| e.to_string())?;
    let v: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("That isn't a ComicsCache export: {e}"))?;
    let book_by_path: HashMap<String, i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT path,id FROM books")?;
            let m = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(m)
        })
        .map_err(|e| e.to_string())?;
    let mut progress = 0;
    for p in v["read_progress"].as_array().cloned().unwrap_or_default() {
        if let (Some(uid), Some(bid)) = (
            p["user_id"].as_i64(),
            p["path"].as_str().and_then(|x| book_by_path.get(x)),
        ) {
            if crate::auth::get_user(&core.db, uid).is_some() {
                let _ = crate::repo::set_progress(
                    &core.db,
                    uid,
                    *bid,
                    p["page"].as_i64().unwrap_or(0),
                    p["completed"].as_i64().unwrap_or(0) == 1,
                    p["locator"].as_str().unwrap_or(""),
                    "import",
                );
                progress += 1;
            }
        }
    }
    let mut lists = 0;
    for r in v["readlists"].as_array().cloned().unwrap_or_default() {
        let name = r["name"].as_str().unwrap_or("Imported");
        let Some(bid) = r["path"].as_str().and_then(|x| book_by_path.get(x)) else {
            continue;
        };
        let rl = crate::repo::create_readlist(&core.db, name, "").or_else(|_| {
            core.db
                .with(|c| {
                    c.query_row("SELECT id FROM readlists WHERE name=?1", [name], |r| {
                        r.get(0)
                    })
                })
                .map_err(|e| e.to_string())
        })?;
        let _ = crate::repo::add_to_readlist(&core.db, rl, *bid);
        lists += 1;
    }
    Ok(format!(
        "Imported {progress} reading positions and {lists} read-list entries"
    ))
}

// ------------------------------------------------------------------ diagnostics and updates

pub fn system_info(core: &Core) -> serde_json::Value {
    let st = crate::repo::stats(&core.db);
    let db_size = std::fs::metadata(&core.db.path)
        .map(|m| m.len())
        .unwrap_or(0);
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "cpus": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        "database_bytes": db_size,
        "libraries": st.libraries,
        "series": st.series,
        "books": st.books,
        "watched_series": st.watched,
        "wanted_issues": st.wanted,
        "libraries_reachable": crate::repo::libraries(&core.db).iter().map(|l| Path::new(&l.root_path).is_dir()).collect::<Vec<_>>(),
        "indexers": crate::downloader::indexers::list(&core.db).len(),
        "download_clients": crate::downloader::clients::list(&core.db).iter().map(|c| c.kind.clone()).collect::<Vec<_>>(),
        "server": core.server_status.lock().unwrap().clone(),
    })
}

/// Zips sanitized settings, system info, the job log and redacted logs for a support request.
pub fn diagnostic_bundle(core: &Core, dest: &Path) -> Result<String, String> {
    let f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, data: &str| -> Result<(), String> {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(data.as_bytes()).map_err(|e| e.to_string())
    };
    put(
        "settings.json",
        &serde_json::to_string_pretty(&core.settings().sanitized()).unwrap(),
    )?;
    put(
        "system.json",
        &serde_json::to_string_pretty(&system_info(core)).unwrap(),
    )?;
    let libs: Vec<serde_json::Value> = crate::repo::libraries(&core.db)
        .iter()
        .map(|l| serde_json::json!({"id": l.id, "settings": l.settings}))
        .collect();
    put(
        "libraries.json",
        &serde_json::to_string_pretty(&libs).unwrap(),
    )?;
    put("jobs.json", &serde_json::to_string_pretty(&table_json(core, "SELECT kind,title,status,started_at,finished_at,message FROM job_log ORDER BY id DESC LIMIT 300")).unwrap())?;
    if let Some(dir) = crate::logging::log_dir() {
        for i in ["", ".1"] {
            let p = dir.join(format!("comicscache{i}.log"));
            if let Ok(text) = std::fs::read_to_string(&p) {
                // Logs are redacted when written; run them through again in case of older lines.
                let red: String = text
                    .lines()
                    .map(crate::logging::redact)
                    .collect::<Vec<_>>()
                    .join("\n");
                put(&format!("logs/comicscache{i}.log"), &red)?;
            }
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(format!("Saved the diagnostic bundle to {}", dest.display()))
}

fn version_tuple(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(['.', '-'])
        .take(3)
        .map(|x| x.parse().unwrap_or(0))
        .collect()
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    version_tuple(remote) > version_tuple(local)
}

/// The store a sandboxed copy came from, read from the variables Flatpak and snapd set. Such copies are updated by
/// the store, so they don't point people at the GitHub release.
pub fn store_package(flatpak_id: Option<&str>, snap: Option<&str>) -> Option<&'static str> {
    if flatpak_id.is_some_and(|v| !v.is_empty()) {
        Some("Flatpak")
    } else if snap.is_some_and(|v| !v.is_empty()) {
        Some("Snap")
    } else {
        None
    }
}

pub fn check_for_update(core: &Core) -> Result<String, String> {
    let (flatpak, snap) = (
        std::env::var("FLATPAK_ID").ok(),
        std::env::var("SNAP_NAME").ok(),
    );
    if let Some(store) = store_package(flatpak.as_deref(), snap.as_deref()) {
        *core.update_available.lock().unwrap() = None;
        return Ok(format!("Updates come from {store}"));
    }
    let url = core.settings().update_url;
    if url.is_empty() {
        return Ok("Update checks are off".into());
    }
    let body = crate::http::get_text(&url, std::time::Duration::from_secs(1))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    if !tag.is_empty() && is_newer(&tag, env!("CARGO_PKG_VERSION")) {
        *core.update_available.lock().unwrap() = Some(tag.clone());
        Ok(format!("Version {tag} is available"))
    } else {
        *core.update_available.lock().unwrap() = None;
        Ok("You're on the latest version".into())
    }
}

// ------------------------------------------------------------------ duplicates

#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub hash: String,
    pub book_ids: Vec<i64>,
    pub paths: Vec<String>,
    pub size: i64,
}

/// Finds identical files: groups by size first, then hashes only the candidates.
pub fn find_duplicate_files(core: &Core, job: &JobCtx) -> Result<Vec<DuplicateGroup>, String> {
    let rows: Vec<(i64, String, i64)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id,path,size FROM books WHERE deleted_at IS NULL AND missing=0 AND size IN (SELECT size FROM books WHERE deleted_at IS NULL AND missing=0 GROUP BY size HAVING COUNT(*)>1) ORDER BY size")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut by_hash: HashMap<String, DuplicateGroup> = HashMap::new();
    for (n, (id, path, size)) in rows.iter().enumerate() {
        job.check()?;
        job.progress(n, rows.len());
        let Ok(h) = crate::scanner::full_hash(Path::new(path)) else {
            continue;
        };
        let g = by_hash.entry(h.clone()).or_insert(DuplicateGroup {
            hash: h,
            book_ids: vec![],
            paths: vec![],
            size: *size,
        });
        g.book_ids.push(*id);
        g.paths.push(path.clone());
    }
    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_values()
        .filter(|g| g.book_ids.len() > 1)
        .collect();
    groups.sort_by(|a, b| b.size.cmp(&a.size));
    Ok(groups)
}

/// Hashes every page of archive books into the pages table (needed for duplicate-page detection).
pub fn hash_pages(core: &Core, job: &JobCtx, only_missing: bool) -> Result<String, String> {
    let sql = if only_missing {
        "SELECT id,path,format FROM books WHERE deleted_at IS NULL AND missing=0 AND format IN ('cbz','cbr') AND id NOT IN (SELECT DISTINCT book_id FROM pages)"
    } else {
        "SELECT id,path,format FROM books WHERE deleted_at IS NULL AND missing=0 AND format IN ('cbz','cbr')"
    };
    let books: Vec<(i64, String, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare(sql)?;
            let v = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    for (n, (id, path, fmt)) in books.iter().enumerate() {
        job.check()?;
        job.progress(n, books.len());
        let Ok(mut src) = formats::open_as(
            Path::new(path),
            Format::from_str(fmt).unwrap_or(Format::Cbz),
        ) else {
            continue;
        };
        let names: Vec<String> = src.pages().iter().map(|p| p.name.clone()).collect();
        let mut rows = Vec::new();
        for (i, name) in names.iter().enumerate() {
            if let Ok(bytes) = src.page(i) {
                rows.push((
                    i as i64,
                    name.clone(),
                    crate::auth::sha256_hex(&bytes),
                    bytes.len() as i64,
                ));
            }
        }
        core.db
            .tx(|c| {
                c.execute("DELETE FROM pages WHERE book_id=?1", [id])?;
                for (i, name, h, size) in &rows {
                    c.execute("INSERT INTO pages(book_id,page_index,name,hash,size) VALUES(?1,?2,?3,?4,?5)", params![id, i, name, h, size])?;
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(format!("Hashed pages of {} books", books.len()))
}

#[derive(Clone, Debug)]
pub struct DuplicatePage {
    pub hash: String,
    pub count: i64,
    pub size: i64,
    pub example_book: i64,
    pub example_index: i64,
}

/// Pages that appear in several books (scanner credits, ads, recap pages).
pub fn duplicate_pages(core: &Core, min_books: i64) -> Vec<DuplicatePage> {
    core.db
        .with(|c| {
            let mut st = c.prepare("SELECT hash, COUNT(DISTINCT book_id) AS n, MAX(size), MIN(book_id), MIN(page_index) FROM pages GROUP BY hash HAVING n >= ?1 ORDER BY n DESC LIMIT 200")?;
            let v = st
                .query_map([min_books], |r| Ok(DuplicatePage { hash: r.get(0)?, count: r.get(1)?, size: r.get(2)?, example_book: r.get(3)?, example_index: r.get(4)? }))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

/// Removes every page with this hash from every book that has it (books are rewritten as CBZ;
/// the originals go to the trash).
pub fn remove_duplicate_page(core: &Core, job: &JobCtx, hash: &str) -> Result<String, String> {
    require_file_changes(core)?;
    let books: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT DISTINCT book_id FROM pages WHERE hash=?1")?;
            let v = st
                .query_map([hash], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for (i, bid) in books.iter().enumerate() {
        job.check()?;
        job.progress(i, books.len());
        let Some(b) = crate::repo::book(&core.db, *bid) else {
            continue;
        };
        let path = PathBuf::from(&b.path);
        let mut src = formats::open(&path)?;
        let ci = src
            .entry("ComicInfo.xml")
            .map(|x| String::from_utf8_lossy(&x).to_string());
        let pages = formats::all_pages(src.as_mut())?;
        drop(src);
        let kept: Vec<(String, Vec<u8>)> = pages
            .into_iter()
            .filter(|(_, d)| crate::auth::sha256_hex(d) != hash)
            .collect();
        if kept.is_empty() {
            continue;
        }
        let tmp = path.with_extension("cc-new.cbz");
        formats::write_cbz(&tmp, &kept, ci.as_deref())?;
        trash_file(core, &path, Some(b.library_id))?;
        let dest = path.with_extension("cbz");
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        let _ = core.db.with(|c| {
            c.execute("UPDATE books SET path=?2, file_name=?3, format='cbz', page_count=?4, size=0 WHERE id=?1", params![bid, dest.to_string_lossy(), dest.file_name().unwrap_or_default().to_string_lossy(), kept.len() as i64])?;
            c.execute("DELETE FROM pages WHERE book_id=?1", [bid])
        });
        n += 1;
    }
    bump_version();
    Ok(format!(
        "Removed the page from {n} books (originals are in the trash)"
    ))
}

// ------------------------------------------------------------------ conversions and tagging

/// Converts one CBR book to CBZ. The original goes to the trash.
pub fn convert_book_to_cbz(core: &Core, book_id: i64) -> Result<String, String> {
    require_file_changes(core)?;
    let b = crate::repo::book(&core.db, book_id).ok_or("That book no longer exists")?;
    let path = PathBuf::from(&b.path);
    if formats::sniff(&path) != Some(Format::Cbr) {
        return Ok(format!("{} isn't a RAR archive", b.file_name));
    }
    let mut src = formats::open_as(&path, Format::Cbr)?;
    let ci = src
        .entry("ComicInfo.xml")
        .map(|x| String::from_utf8_lossy(&x).to_string());
    let pages = formats::all_pages(src.as_mut())?;
    drop(src);
    let dest = path.with_extension("cbz");
    if dest.exists() {
        return Err(format!("{} already exists", dest.display()));
    }
    let tmp = path.with_extension("cc-new.cbz");
    formats::write_cbz(&tmp, &pages, ci.as_deref())?;
    trash_file(core, &path, Some(b.library_id))?;
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&dest)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    core.db
        .with(|c| c.execute("UPDATE books SET path=?2, file_name=?3, format='cbz', size=?4, mtime=0, updated_at=?5 WHERE id=?1", params![book_id, dest.to_string_lossy(), dest.file_name().unwrap_or_default().to_string_lossy(), size, now()]))
        .map_err(|e| e.to_string())?;
    bump_version();
    Ok(format!("Converted {} to CBZ", b.file_name))
}

pub fn convert_library_to_cbz(
    core: &Core,
    job: &JobCtx,
    library_id: Option<i64>,
) -> Result<String, String> {
    require_file_changes(core)?;
    let ids: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id FROM books WHERE format='cbr' AND deleted_at IS NULL AND missing=0 AND (?1 IS NULL OR library_id=?1)")?;
            let v = st.query_map([library_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut ok = 0;
    for (n, id) in ids.iter().enumerate() {
        job.check()?;
        job.progress(n, ids.len());
        match convert_book_to_cbz(core, *id) {
            Ok(_) => ok += 1,
            Err(e) => log::warn!(target: "comicscache::maintenance", "{e}"),
        }
    }
    Ok(format!("Converted {ok} of {} CBR books", ids.len()))
}

/// Renames files whose extension doesn't match their real format (e.g. a ZIP named .cbr).
pub fn fix_extensions(
    core: &Core,
    job: &JobCtx,
    library_id: Option<i64>,
) -> Result<String, String> {
    require_file_changes(core)?;
    let rows: Vec<(i64, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id,path FROM books WHERE deleted_at IS NULL AND missing=0 AND (?1 IS NULL OR library_id=?1)")?;
            let v = st.query_map([library_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut fixed = 0;
    for (n, (id, path)) in rows.iter().enumerate() {
        job.check()?;
        job.progress(n, rows.len());
        let p = PathBuf::from(path);
        let (Some(real), by_ext) = (formats::sniff(&p), Format::from_extension(&p)) else {
            continue;
        };
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        // .zip and .rar are fine as they are; only fix comic extensions that lie.
        if by_ext == Some(real)
            || (ext == "zip" && real == Format::Cbz)
            || (ext == "rar" && real == Format::Cbr)
        {
            continue;
        }
        let new_path = p.with_extension(real.proper_extension());
        if new_path.exists() {
            continue;
        }
        if std::fs::rename(&p, &new_path).is_ok() {
            let _ = core.db.with(|c| {
                c.execute(
                    "UPDATE books SET path=?2, file_name=?3, format=?4 WHERE id=?1",
                    params![
                        id,
                        new_path.to_string_lossy(),
                        new_path.file_name().unwrap_or_default().to_string_lossy(),
                        real.as_str()
                    ],
                )
            });
            fixed += 1;
        }
    }
    bump_version();
    Ok(format!("Fixed {fixed} file extensions"))
}

/// Builds ComicInfo.xml from a book's current metadata.
pub fn comicinfo_for_book(core: &Core, book_id: i64) -> Option<ComicInfo> {
    let b = crate::repo::book(&core.db, book_id)?;
    let s = crate::repo::series(&core.db, b.series_id).ok()??;
    let mut ci = ComicInfo::default();
    ci.set("Series", &s.name);
    ci.set("Number", &b.number);
    ci.set("Title", &b.title);
    ci.set("Summary", &b.summary);
    ci.set("Writer", &b.writers);
    ci.set("Penciller", &b.artists);
    ci.set(
        "Publisher",
        if b.publisher.is_empty() {
            &s.publisher
        } else {
            &b.publisher
        },
    );
    ci.set(
        "Genre",
        if b.genres.is_empty() {
            &s.genres
        } else {
            &b.genres
        },
    );
    ci.set("Tags", &b.tags);
    ci.set("StoryArc", &b.story_arc);
    ci.set("Characters", &b.characters);
    ci.set("GTIN", &b.isbn);
    ci.set("PageCount", b.page_count.to_string());
    ci.set("LanguageISO", &s.language);
    if let Some(y) = s.year {
        ci.set("Volume", y.to_string());
    }
    if b.release_date.len() >= 10 {
        ci.set("Year", &b.release_date[..4]);
        ci.set("Month", b.release_date[5..7].trim_start_matches('0'));
        ci.set("Day", b.release_date[8..10].trim_start_matches('0'));
    }
    if b.is_annual {
        ci.set("Format", "Annual");
    }
    if s.reading_direction == "rtl" {
        ci.set("Manga", "YesAndRightToLeft");
    }
    if let Some(a) = b.age_rating.or(s.age_rating) {
        ci.set(
            "AgeRating",
            match a {
                0..=9 => "Everyone",
                10..=12 => "Everyone 10+",
                13..=16 => "Teen",
                17 => "Mature 17+",
                _ => "Adults Only 18+",
            },
        );
    }
    if let Some(cv) = &b.comicvine_id {
        ci.set("Notes", format!("Tagged with ComicsCache [Issue ID {cv}]"));
    }
    Some(ci)
}

/// Writes ComicInfo.xml into a book on demand ("manual post-processing"). CBR books become CBZ.
pub fn meta_tag_book(core: &Core, book_id: i64) -> Result<String, String> {
    require_file_changes(core)?;
    let b = crate::repo::book(&core.db, book_id).ok_or("That book no longer exists")?;
    if !matches!(b.format.as_str(), "cbz" | "cbr") {
        return Err(format!(
            "{} is a {} file; only CBZ/CBR can carry ComicInfo.xml",
            b.file_name,
            b.format.to_uppercase()
        ));
    }
    let mut ci = comicinfo_for_book(core, book_id).ok_or("Missing metadata")?;
    // Enrich from ComicVine when the book is linked and a key is set.
    if let (Some(cvid), Ok(cv)) = (
        b.comicvine_id.clone(),
        crate::metadata::comicvine::ComicVine::from_settings(&core.db, &core.settings()),
    ) {
        if let (Ok((_, raw)), Ok(Some(s))) =
            (cv.issue(&cvid), crate::repo::series(&core.db, b.series_id))
        {
            crate::metadata::comicvine::issue_to_comicinfo(
                &mut ci,
                &s.name,
                s.year,
                &s.publisher,
                &raw,
            );
        }
    }
    let path = PathBuf::from(&b.path);
    let backup = core.data_dir.join("tmp").join(format!("tag-{book_id}.bak"));
    std::fs::create_dir_all(backup.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::copy(&path, &backup).map_err(|e| e.to_string())?;
    let result = crate::downloader::postprocess::rewrite_with_comicinfo(&path, Some(&ci), true);
    match result {
        Ok(dest) => {
            let _ = std::fs::remove_file(&backup);
            let size = std::fs::metadata(&dest)
                .map(|m| m.len() as i64)
                .unwrap_or(0);
            let _ = core.db.with(|c| c.execute("UPDATE books SET path=?2, file_name=?3, format='cbz', size=?4, mtime=0 WHERE id=?1", params![book_id, dest.to_string_lossy(), dest.file_name().unwrap_or_default().to_string_lossy(), size]));
            bump_version();
            Ok(format!(
                "Wrote ComicInfo.xml into {}",
                dest.file_name().unwrap_or_default().to_string_lossy()
            ))
        }
        Err(e) => {
            // Put the original back untouched.
            let _ = std::fs::copy(&backup, &path);
            let _ = std::fs::remove_file(&backup);
            Err(e)
        }
    }
}

/// Fills in the characters of books scanned before ComicsCache read them, from each CBZ/CBR's
/// ComicInfo.xml. Reads only that one entry; the file is not changed. Runs once after upgrading.
pub fn read_characters(core: &Core, job: &JobCtx) -> Result<String, String> {
    let rows: Vec<(i64, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id,path FROM books WHERE characters='' AND format IN ('cbz','cbr') AND locked=0 AND deleted_at IS NULL AND missing=0")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut found = 0;
    for (n, (id, path)) in rows.iter().enumerate() {
        job.check()?;
        job.progress(n, rows.len());
        let Ok(mut src) = formats::open(Path::new(path)) else {
            continue;
        };
        let Some(raw) = src.entry("ComicInfo.xml") else {
            continue;
        };
        let Ok(ci) = ComicInfo::parse(&String::from_utf8_lossy(&raw)) else {
            continue;
        };
        let chars = ci.get("Characters").trim().to_string();
        if !chars.is_empty() {
            let _ = core.db.with(|c| {
                c.execute(
                    "UPDATE books SET characters=?2 WHERE id=?1",
                    params![id, chars],
                )
            });
            let _ = crate::repo::index_book(&core.db, *id);
            found += 1;
        }
    }
    core.db
        .set_setting("characters_backfilled", "1")
        .map_err(|e| e.to_string())?;
    if found > 0 {
        bump_version();
    }
    Ok(format!(
        "Read characters for {found} of {} books",
        rows.len()
    ))
}

/// Re-reads ISBN barcodes for every book in a library that has none yet.
pub fn scan_isbn_barcodes(core: &Core, job: &JobCtx, library_id: i64) -> Result<String, String> {
    let rows: Vec<(i64, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id,path FROM books WHERE library_id=?1 AND isbn='' AND is_text=0 AND deleted_at IS NULL AND missing=0")?;
            let v = st.query_map([library_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut found = 0;
    for (n, (id, path)) in rows.iter().enumerate() {
        job.check()?;
        job.progress(n, rows.len());
        let Ok(mut src) = formats::open(Path::new(path)) else {
            continue;
        };
        if let Some(code) = crate::barcode::find_isbn_in_book(src.as_mut()) {
            let _ = core.db.with(|c| {
                c.execute(
                    "UPDATE books SET isbn=?2 WHERE id=?1 AND locked=0",
                    params![id, code],
                )
            });
            let _ = crate::repo::index_book(&core.db, *id);
            found += 1;
        }
    }
    bump_version();
    Ok(format!(
        "Found {found} ISBN barcodes in {} books",
        rows.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(is_newer("1.0", "0.9.9"));
    }

    #[test]
    fn store_copies_skip_the_github_update_check() {
        assert_eq!(
            store_package(Some("app.comicscache.ComicsCache"), None),
            Some("Flatpak")
        );
        assert_eq!(store_package(None, Some("comicscache")), Some("Snap"));
        assert_eq!(store_package(Some(""), Some("")), None);
        assert_eq!(store_package(None, None), None);
    }

    #[test]
    fn trash_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let f = dir.path().join("lib").join("S").join("a.cbz");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, b"data").unwrap();
        let id = trash_file(&core, &f, None).unwrap();
        assert!(!f.exists());
        assert_eq!(trash_items(&core).len(), 1);
        restore(&core, id).unwrap();
        assert!(f.exists());
        assert!(trash_items(&core).is_empty());
    }

    #[test]
    fn file_changes_need_permission() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        assert!(convert_book_to_cbz(&core, 1)
            .unwrap_err()
            .contains("switched off"));
    }

    #[test]
    fn backup_and_diagnostics() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let mut s = core.settings();
        s.comicvine_api_key = "very-secret-key".into();
        core.save_settings(s).unwrap();
        let b = dir.path().join("b.db");
        backup_database(&core, &b).unwrap();
        assert!(b.exists());
        let d = dir.path().join("diag.zip");
        diagnostic_bundle(&core, &d).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&d).unwrap()).unwrap();
        let mut text = String::new();
        use std::io::Read;
        z.by_name("settings.json")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert!(!text.contains("very-secret-key"));
        assert!(text.contains("[set]"));
    }
}
