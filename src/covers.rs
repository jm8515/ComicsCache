//! Cover art beyond the thumbnail cache: saving each book's cover as a picture beside the book, picking
//! the covers a collection's or read list's mosaic shows, and fetching covers from ComicVine for the
//! issues of an imported read list that aren't in the library yet.

use crate::auth::Access;
use crate::ctx::Core;
use crate::db::{bump_version, Db};
use crate::metadata::cbl::Entry;
use crate::models::{Library, SeriesCard};
use crate::sql::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many covers a mosaic is made of (two rows of two).
pub const MOSAIC: i64 = 4;

/// The books whose covers stand for a read list: the first ones, in reading order, that the user can see.
pub fn readlist_mosaic(db: &Db, access: &Access, readlist_id: i64) -> Vec<i64> {
    let f = crate::repo::BookFilter { readlist_id: Some(readlist_id), ..Default::default() };
    crate::repo::list_books(db, access, &f, 0, MOSAIC).map(|(v, _)| v.into_iter().map(|b| b.book.id).collect()).unwrap_or_default()
}

/// The series whose covers stand for a collection: the first ones that the user can see.
pub fn collection_mosaic(db: &Db, access: &Access, collection_id: i64) -> Vec<SeriesCard> {
    let f = crate::repo::SeriesFilter { collection_id: Some(collection_id), ..Default::default() };
    crate::repo::list_series(db, access, &f, 0, MOSAIC).map(|(v, _)| v).unwrap_or_default()
}

// ------------------------------------------------------------------ covers saved beside the books

/// Size and modified time of a file, to recognise a picture ComicsCache wrote and nobody has touched since.
fn stamp(path: &Path) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{}:{}", m.len(), t.as_millis()))
}

/// Where a book's cover is saved: `<book name>.jpg`, in the book's own folder.
fn beside(book: &Path) -> PathBuf {
    let mut name = book.file_stem().unwrap_or_default().to_os_string();
    name.push(".jpg");
    book.with_file_name(name)
}

/// True when `picture` is a cover ComicsCache saved for this book, unchanged. Anything else is the
/// user's own artwork, which is used for the thumbnail and never written over.
pub fn is_ours(db: &Db, book_id: i64, picture: &Path) -> bool {
    let saved: Option<String> = db.with(|c| c.query_row("SELECT saved_cover FROM books WHERE id=?1", [book_id], |r| r.get(0)).optional()).ok().flatten();
    saved.is_some_and(|s| !s.is_empty() && Some(s) == stamp(picture))
}

/// Whether covers should be saved in this library: its own setting, plus the global "may change files" switch.
pub fn wanted(core: &Core, lib: &Library) -> bool {
    lib.settings.save_covers && core.settings().allow_file_changes
}

/// Saves the first page beside the book, full size. Leaves the user's own artwork alone. A cover saved
/// earlier is only written again with `refresh` (the book changed). Returns whether a file was written.
pub fn save_beside(core: &Core, book_id: i64, book: &Path, src: &mut dyn crate::formats::BookSource, refresh: bool) -> Result<bool, String> {
    if let Some(p) = crate::scanner::local_book_artwork(book) {
        if !refresh || !is_ours(&core.db, book_id, &p) {
            return Ok(false);
        }
    }
    if src.pages().is_empty() {
        return Ok(false);
    }
    let page = src.page(0)?;
    let jpeg = match crate::imaging::mime_of(&page) {
        "image/jpeg" => page,
        _ => crate::imaging::encode_jpeg(&crate::imaging::decode(&page)?, 90)?,
    };
    let dest = beside(book);
    let tmp = dest.with_extension("jpg.cc-new");
    let written = std::fs::write(&tmp, jpeg).and_then(|_| std::fs::rename(&tmp, &dest));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Couldn't save the cover {}: {e}", dest.display()));
    }
    core.db.with(|c| c.execute("UPDATE books SET saved_cover=?2 WHERE id=?1", params![book_id, stamp(&dest).unwrap_or_default()])).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Removes the cover ComicsCache saved for a book that is being deleted or replaced. The user's own
/// artwork stays.
pub fn forget_beside(core: &Core, book_id: i64, book: &Path) {
    let p = beside(book);
    if is_ours(&core.db, book_id, &p) {
        let _ = std::fs::remove_file(p);
    }
}

// ------------------------------------------------------------------ covers of issues not owned yet

/// Where the ComicVine cover of an issue is kept, in the data folder. None for an id that isn't a number.
pub fn issue_cover_path(data_dir: &Path, comicvine_id: &str) -> Option<PathBuf> {
    let n: u64 = comicvine_id.trim().parse().ok()?;
    Some(crate::imaging::thumb_dir(data_dir).join("issues").join(format!("{:03}", n % 1000)).join(format!("i{n}.jpg")))
}

/// The downloaded ComicVine cover for an entry that isn't in the library, if there is one.
pub fn entry_cover(data_dir: &Path, e: &Entry) -> Option<PathBuf> {
    if e.owned() {
        return None;
    }
    issue_cover_path(data_dir, e.comicvine_issue_id.as_deref()?).filter(|p| p.is_file())
}

fn lacking(core: &Core, entries: &[Entry]) -> Vec<String> {
    let mut ids: Vec<String> = entries
        .iter()
        .filter(|e| !e.owned())
        .filter_map(|e| e.comicvine_issue_id.as_deref())
        .filter(|id| issue_cover_path(&core.data_dir, id).is_some_and(|p| !p.exists()))
        .map(|id| id.trim().to_string())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Queues a download of the covers a read list is missing. Called whenever an admin opens the list, so it
/// does nothing without a ComicVine key, when every cover is here, or within 10 minutes of the last try.
pub fn queue_for_list(core: &Core, readlist_id: i64, entries: &[Entry]) -> Option<u64> {
    static TRIED: Mutex<Vec<(PathBuf, i64, Instant)>> = Mutex::new(Vec::new());
    if core.settings().comicvine_api_key.trim().is_empty() || lacking(core, entries).is_empty() {
        return None;
    }
    {
        let mut tried = TRIED.lock().unwrap();
        tried.retain(|t| t.2.elapsed() < Duration::from_secs(600));
        if tried.iter().any(|t| t.0 == core.data_dir && t.1 == readlist_id) {
            return None;
        }
        tried.push((core.data_dir.clone(), readlist_id, Instant::now()));
    }
    let c = crate::tasks::core_arc(core);
    core.jobs.submit(format!("rl-covers:{readlist_id}"), "Covers", "Get covers for missing issues", crate::jobs::Priority::Low, move |job| fetch_for_list(&c, job, readlist_id))
}

/// Asks ComicVine where the covers are (100 issues per request) and downloads them one by one, within
/// ComicVine's rate limit.
pub fn fetch_for_list(core: &Core, job: &crate::jobs::JobCtx, readlist_id: i64) -> Result<String, String> {
    let st = core.settings();
    let cv = crate::metadata::comicvine::ComicVine::from_settings(&core.db, &st)?;
    let ids = lacking(core, &crate::metadata::cbl::entries(&core.db, readlist_id));
    let (mut got, mut seen) = (0, 0);
    for chunk in ids.chunks(100) {
        for (id, url) in cv.issue_images(chunk)? {
            job.check()?;
            job.progress(seen, ids.len());
            seen += 1;
            let Some(dest) = issue_cover_path(&core.data_dir, &id) else { continue };
            crate::http::throttle(&url, cv.min_interval);
            match crate::http::get_bytes(&url).and_then(|b| crate::imaging::thumbnail(&b, st.thumbnail_size.clamp(120, 600))) {
                Ok(t) => {
                    std::fs::create_dir_all(dest.parent().unwrap()).and_then(|_| std::fs::write(&dest, t)).map_err(|e| e.to_string())?;
                    got += 1;
                    // Let open pages show covers as they come in, without redrawing for each one.
                    if got % 10 == 0 {
                        bump_version();
                    }
                }
                Err(e) => log::warn!(target: "comicscache::covers", "No cover for ComicVine issue {id}: {e}"),
            }
        }
    }
    bump_version();
    Ok(format!("Got {got} of {} covers", ids.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::JobCtx;
    use crate::scanner::scan_library;

    fn png(seed: u32) -> Vec<u8> {
        crate::imaging::encode_png(&crate::imaging::generated_page(60, 90, seed as f32 / 10.0, seed, true)).unwrap()
    }

    fn book_id(core: &Core, name: &str) -> i64 {
        core.db.with(|c| c.query_row("SELECT id FROM books WHERE file_name=?1", [name], |r| r.get(0))).unwrap()
    }

    #[test]
    fn saves_covers_beside_books_and_respects_own_artwork() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let folder = dir.path().join("lib").join("Saga (2012)");
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=2 {
            crate::formats::write_cbz(&folder.join(format!("Saga 00{n}.cbz")), &[("1.png".into(), png(n))], None).unwrap();
        }
        let own = folder.join("Saga 002.jpg");
        std::fs::write(&own, b"my own scan").unwrap();
        let lib = crate::repo::create_library(&core.db, "Comics", dir.path().join("lib").to_str().unwrap(), &Default::default()).unwrap();
        let scan = || scan_library(&core, &JobCtx::detached(), lib, None).unwrap();
        let cover = folder.join("Saga 001.jpg");

        scan();
        assert!(!cover.exists(), "off by default");
        let mut l = crate::repo::library(&core.db, lib).unwrap();
        l.settings.save_covers = true;
        crate::repo::update_library(&core.db, &l).unwrap();
        scan();
        assert!(!cover.exists(), "needs the switch that allows changing files");

        let mut st = core.settings();
        st.allow_file_changes = true;
        core.save_settings(st).unwrap();
        let r = scan();
        assert_eq!((r.added, r.updated), (0, 0), "books already in the library get covers too");
        assert_eq!(crate::imaging::mime_of(&std::fs::read(&cover).unwrap()), "image/jpeg");
        assert_eq!(std::fs::read(&own).unwrap(), b"my own scan", "own artwork is never written over");
        let id = book_id(&core, "Saga 001.cbz");
        assert!(is_ours(&core.db, id, &cover));
        assert!(!is_ours(&core.db, book_id(&core, "Saga 002.cbz"), &own));

        // The book changes: its saved cover follows, rather than hiding the new first page.
        let before = std::fs::read(&cover).unwrap();
        crate::formats::write_cbz(&folder.join("Saga 001.cbz"), &[("1.png".into(), png(7)), ("2.png".into(), png(8))], None).unwrap();
        assert_eq!(scan().updated, 1);
        assert_ne!(std::fs::read(&cover).unwrap(), before);
        assert!(is_ours(&core.db, id, &cover));

        // Deleting the book takes its saved cover along, but never the user's own picture.
        crate::maintenance::delete_book(&core, id).unwrap();
        assert!(!cover.exists());
        crate::maintenance::delete_book(&core, book_id(&core, "Saga 002.cbz")).unwrap();
        assert!(own.exists());
    }

    #[test]
    fn missing_issues_get_comicvine_covers() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let mut st = core.settings();
        st.comicvine_api_key = "k".into();
        core.save_settings(st).unwrap();
        let xml = r#"<ReadingList><Name>Event</Name><Books><Book Series="Saga" Number="1"><Database Name="cv" Series="1" Issue="333"/></Book><Book Series="Saga" Number="2"/><Book Series="Saga" Number="3"><Database Name="cv" Issue="../../x"/></Book></Books></ReadingList>"#;
        let (rl, _) = crate::tasks::import_cbl_list(&core, xml).unwrap();
        let entries = crate::metadata::cbl::entries(&core.db, rl);
        assert_eq!(lacking(&core, &entries), ["333"], "only real ComicVine ids are looked up");

        // A picture server on this computer, and ComicVine's answer already in the cache.
        let web = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = web.server_addr().to_ip().unwrap();
        let t = std::thread::spawn(move || web.recv().unwrap().respond(tiny_http::Response::from_data(png(3))).unwrap());
        let body = serde_json::json!({"status_code": 1, "results": [{"id": 333, "image": {"medium_url": format!("http://{addr}/a.png")}}]});
        core.db.with(|c| c.execute("INSERT INTO cv_cache(key,body,fetched_at) VALUES('issues?&filter=id%3A333&field_list=id%2Cimage',?1,?2)", params![body.to_string(), chrono::Utc::now().timestamp()])).unwrap();
        assert_eq!(fetch_for_list(&core, &JobCtx::detached(), rl).unwrap(), "Got 1 of 1 covers");
        t.join().unwrap();
        assert!(entry_cover(&core.data_dir, &entries[0]).is_some());
        assert!(entry_cover(&core.data_dir, &entries[1]).is_none());
        assert!(queue_for_list(&core, rl, &entries).is_none(), "nothing left to fetch");
    }
}
