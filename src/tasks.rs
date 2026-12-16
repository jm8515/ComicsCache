//! Named background jobs (what the UI and API queue) and the scheduler that queues timed jobs.

use crate::ctx::{Core, CoreRef};
use crate::jobs::Priority;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Jobs need an owned core; every public function here takes `&Core` living inside an Arc.
fn arc(core: &Core) -> CoreRef {
    core.arc()
}

pub fn scan_library(core: &Core, library_id: i64) -> Option<u64> {
    let c = arc(core);
    let name = crate::repo::library(&core.db, library_id)
        .map(|l| l.name)
        .unwrap_or_default();
    core.jobs.submit(
        format!("scan:{library_id}"),
        "Library scan",
        format!("Scan {name}"),
        Priority::Normal,
        move |job| {
            let r = crate::scanner::scan_library(&c, job, library_id, None)?;
            if c.settings().page_hash_on_scan {
                hash_pages(&c);
            }
            let lib = crate::repo::library(&c.db, library_id);
            if let Some(l) = lib {
                if l.settings.convert_cbr_to_cbz && c.settings().allow_file_changes {
                    convert_cbr(&c, Some(library_id));
                }
            }
            Ok(r.summary())
        },
    )
}

pub fn scan_all(core: &Core) {
    for l in crate::repo::libraries(&core.db) {
        scan_library(core, l.id);
    }
}

pub fn regenerate_thumbnails(core: &Core, series_id: Option<i64>) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(format!("thumbs:{series_id:?}"), "Thumbnails", "Regenerate thumbnails", Priority::Low, move |job| {
        let ids: Vec<(i64, String, i64)> = c
            .db
            .with(|db| {
                let mut st = db.prepare("SELECT id,path,library_id FROM books WHERE deleted_at IS NULL AND missing=0 AND (?1 IS NULL OR series_id=?1)")?;
                let v = st.query_map([series_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
                Ok(v)
            })
            .map_err(|e| e.to_string())?;
        for (n, (id, path, lib)) in ids.iter().enumerate() {
            job.check()?;
            job.progress(n, ids.len());
            let Some(l) = crate::repo::library(&c.db, *lib) else { continue };
            if let Ok(mut src) = crate::formats::open(std::path::Path::new(path)) {
                crate::scanner::make_book_thumbnail(&c, &l, *id, std::path::Path::new(path), src.as_mut(), true);
            }
        }
        crate::db::bump_version();
        Ok(format!("Made {} thumbnails", ids.len()))
    })
}

pub fn refresh_series(core: &Core, series_id: i64) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("refresh:{series_id}"),
        "Refresh series",
        "Refresh series from ComicVine",
        Priority::Normal,
        move |job| {
            crate::downloader::watch::refresh_series(
                &c,
                job,
                series_id,
                crate::downloader::watch::WantMode::Keep,
            )
        },
    )
}

pub fn refresh_watchlist(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "watchlist",
        "Watchlist",
        "Refresh watched series",
        Priority::Low,
        move |job| crate::downloader::watch::refresh_watchlist(&c, job),
    )
}

pub fn search_issue(core: &Core, issue_id: i64) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("search:{issue_id}"),
        "Search",
        "Search for an issue",
        Priority::High,
        move |job| crate::downloader::search_issue(&c, job, issue_id),
    )
}

pub fn search_wanted(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "search-wanted",
        "Search",
        "Search all wanted issues",
        Priority::Low,
        move |job| crate::downloader::search_wanted(&c, job),
    )
}

pub fn rss_check(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "rss",
        "RSS",
        "Check indexer feeds",
        Priority::Low,
        move |job| crate::downloader::rss_check(&c, job),
    )
}

pub fn poll_downloads(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "poll",
        "Downloads",
        "Check download clients",
        Priority::Normal,
        move |job| crate::downloader::poll_downloads(&c, job),
    )
}

/// Adds a torrent to the built-in client: records it in the queue now, then fetches it in a job (a
/// magnet link can take a while to deliver the torrent's details). Returns the download's id.
pub fn add_torrent(
    core: &Core,
    src: crate::downloader::torrent::Source,
    label: &str,
) -> Result<(i64, Option<u64>), String> {
    let did = crate::downloader::torrent::start_manual(core, &src, label)?;
    let c = arc(core);
    let job = core.jobs.submit(
        format!("torrent-add:{did}"),
        "Downloads",
        "Add a torrent",
        Priority::High,
        move |job| crate::downloader::torrent::finish_manual(&c, job, did, src),
    );
    Ok((did, job))
}

pub fn post_process(core: &Core, path: PathBuf) -> Option<u64> {
    let c = arc(core);
    let title = format!(
        "Post-process {}",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    core.jobs.submit(
        format!("pp:{}", path.display()),
        "Post-processing",
        title,
        Priority::Normal,
        move |job| crate::downloader::postprocess::process_path(&c, job, &path, None, None),
    )
}

/// Post-processes everything sitting in the watch folder.
pub fn monitor_folder(core: &Core) -> Option<u64> {
    let st = core.settings();
    if !st.watch_folder_enabled || st.watch_folder.is_empty() {
        return None;
    }
    let c = arc(core);
    core.jobs.submit(
        "watch-folder",
        "Post-processing",
        "Check the watch folder",
        Priority::Normal,
        move |job| {
            let dir = PathBuf::from(&c.settings().watch_folder);
            let entries: Vec<PathBuf> = std::fs::read_dir(&dir)
                .map_err(|e| format!("Can't read the watch folder: {e}"))?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .collect();
            let mut msgs = Vec::new();
            for p in entries {
                job.check()?;
                // Skip files that are still being written (modified in the last 30 seconds).
                let fresh = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .map(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(30))
                    .unwrap_or(true);
                if fresh {
                    continue;
                }
                if let Ok(m) = crate::downloader::postprocess::process_path(&c, job, &p, None, None)
                {
                    msgs.push(m);
                }
            }
            Ok(if msgs.is_empty() {
                "Nothing new in the watch folder".into()
            } else {
                msgs.join("; ")
            })
        },
    )
}

pub fn pull_list(core: &Core, week: chrono::NaiveDate) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("pull:{week}"),
        "Pull list",
        format!("Fetch releases for {week}"),
        Priority::High,
        move |job| crate::downloader::watch::refresh_pull_list(&c, job, week),
    )
}

pub fn refresh_arc(core: &Core, arc_id: i64) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("arc:{arc_id}"),
        "Story arc",
        "Refresh story arc",
        Priority::Normal,
        move |job| crate::downloader::watch::refresh_arc(&c, job, arc_id),
    )
}

pub fn match_library(core: &Core, library_id: i64, want_missing: bool) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("match:{library_id}"),
        "Library match",
        "Match library to ComicVine",
        Priority::Low,
        move |job| crate::downloader::watch::match_library(&c, job, library_id, want_missing),
    )
}

pub fn convert_cbr(core: &Core, library_id: Option<i64>) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("cbr:{library_id:?}"),
        "Conversion",
        "Convert CBR to CBZ",
        Priority::Low,
        move |job| crate::maintenance::convert_library_to_cbz(&c, job, library_id),
    )
}

pub fn fix_extensions(core: &Core, library_id: Option<i64>) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("ext:{library_id:?}"),
        "Maintenance",
        "Fix wrong file extensions",
        Priority::Low,
        move |job| crate::maintenance::fix_extensions(&c, job, library_id),
    )
}

pub fn hash_pages(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "hash-pages",
        "Duplicates",
        "Hash pages for duplicate detection",
        Priority::Low,
        move |job| crate::maintenance::hash_pages(&c, job, true),
    )
}

pub fn remove_duplicate_page(core: &Core, hash: String) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("rmpage:{hash}"),
        "Duplicates",
        "Remove a duplicate page",
        Priority::Normal,
        move |job| crate::maintenance::remove_duplicate_page(&c, job, &hash),
    )
}

pub fn meta_tag(core: &Core, book_ids: Vec<i64>) -> Option<u64> {
    let c = arc(core);
    let key = format!(
        "tag:{}",
        book_ids
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    core.jobs.submit(
        key,
        "Meta-tagging",
        format!("Write ComicInfo.xml into {} book(s)", book_ids.len()),
        Priority::Normal,
        move |job| {
            let mut ok = 0;
            let mut errs = Vec::new();
            for (n, id) in book_ids.iter().enumerate() {
                job.check()?;
                job.progress(n, book_ids.len());
                match crate::maintenance::meta_tag_book(&c, *id) {
                    Ok(_) => ok += 1,
                    Err(e) => errs.push(e),
                }
            }
            if ok == 0 && !errs.is_empty() {
                return Err(errs.join("; "));
            }
            Ok(format!("Tagged {ok} book(s)"))
        },
    )
}

pub fn read_characters(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "characters".to_string(),
        "Metadata",
        "Read characters from ComicInfo.xml",
        Priority::Low,
        move |job| crate::maintenance::read_characters(&c, job),
    )
}

pub fn isbn_scan(core: &Core, library_id: i64) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("isbn:{library_id}"),
        "Metadata",
        "Read ISBN barcodes",
        Priority::Low,
        move |job| crate::maintenance::scan_isbn_barcodes(&c, job, library_id),
    )
}

pub fn prowlarr_sync(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "prowlarr",
        "Indexers",
        "Sync indexers from Prowlarr",
        Priority::High,
        move |_| {
            let st = c.settings();
            crate::downloader::indexers::sync_from_prowlarr(
                &c.db,
                &st.prowlarr_url,
                &st.prowlarr_api_key,
            )
            .map(|n| format!("Synced {n} indexers from Prowlarr"))
        },
    )
}

pub fn update_check(core: &Core) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        "update",
        "Updates",
        "Check for updates",
        Priority::Low,
        move |_| crate::maintenance::check_for_update(&c),
    )
}

pub fn import_cbl(core: &Core, path: PathBuf) -> Option<u64> {
    let c = arc(core);
    core.jobs.submit(
        format!("cbl:{}", path.display()),
        "Read lists",
        "Import a ComicRack reading list",
        Priority::High,
        move |_| {
            let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
            import_cbl_text(&c, &crate::metadata::cbl::decode(&raw))
        },
    )
}

/// Creates a read list from a .cbl file's text. Every entry is kept, in order, owned or not; the
/// returned message names the new list and how much of it the library has.
pub fn import_cbl_text(core: &Core, raw: &str) -> Result<String, String> {
    import_cbl_list(core, raw).map(|(_, msg)| msg)
}

/// Like [`import_cbl_text`], also returning the new read list's id.
pub fn import_cbl_list(core: &Core, raw: &str) -> Result<(i64, String), String> {
    let cbl = crate::metadata::cbl::parse(raw)?;
    if cbl.entries.is_empty() {
        return Err("That reading list has no books in it".into());
    }
    let mut name = cbl.name.clone();
    let mut n = 1;
    let rl = loop {
        match crate::repo::create_readlist(
            &core.db,
            &name,
            "Imported from a ComicRack reading list",
        ) {
            Ok(id) => break id,
            Err(_) if n < 20 => {
                n += 1;
                name = format!("{} ({n})", cbl.name);
            }
            Err(e) => return Err(e),
        }
    };
    let owned =
        crate::metadata::cbl::store_entries(&core.db, rl, &cbl).map_err(|e| e.to_string())?;
    let total = cbl.entries.len();
    Ok((
        rl,
        format!(
            "Created \"{name}\" with {total} issues: {owned} in your library, {} missing",
            total - owned
        ),
    ))
}

/// Times timed jobs. Runs on its own thread for the life of the program.
pub fn start_scheduler(core: CoreRef) {
    std::thread::Builder::new()
        .name("scheduler".into())
        .spawn(move || {
            let mut last: std::collections::HashMap<String, Instant> = Default::default();
            let started = Instant::now();
            let mut startup_done = false;
            loop {
                std::thread::sleep(Duration::from_secs(5));
                let st = core.settings();
                if st.maintenance_mode {
                    continue;
                }
                let mut due = |key: &str, every: Duration| -> bool {
                    if every.is_zero() {
                        return false;
                    }
                    let now = Instant::now();
                    match last.get(key) {
                        Some(t) if now.duration_since(*t) < every => false,
                        None if now.duration_since(started) < Duration::from_secs(20)
                            && !key.starts_with("scan-") =>
                        {
                            last.insert(key.to_string(), now);
                            false
                        }
                        _ => {
                            last.insert(key.to_string(), now);
                            true
                        }
                    }
                };
                if !startup_done {
                    startup_done = true;
                    for l in crate::repo::libraries(&core.db) {
                        if l.settings.scan_on_startup {
                            scan_library(&core, l.id);
                        }
                        due(
                            &format!("scan-{}", l.id),
                            Duration::from_secs(l.settings.scan_interval_minutes as u64 * 60),
                        );
                    }
                    if st.update_check {
                        update_check(&core);
                    }
                    // Books scanned before characters were read get them once, from ComicInfo.xml.
                    if core.db.setting("characters_backfilled").is_none() {
                        read_characters(&core);
                    }
                    // Torrents left unfinished (or seeding) last time carry on.
                    crate::downloader::torrent::resume_if_needed(&core);
                    continue;
                }
                for l in crate::repo::libraries(&core.db) {
                    if due(
                        &format!("scan-{}", l.id),
                        Duration::from_secs(l.settings.scan_interval_minutes as u64 * 60),
                    ) {
                        scan_library(&core, l.id);
                    }
                }
                // Built-in torrents need checking (progress, import, seeding) even with the downloader off.
                let torrents_only =
                    !st.downloader_enabled && crate::downloader::torrent::running().is_some();
                if torrents_only
                    && due(
                        "poll",
                        Duration::from_secs(st.download_poll_seconds.max(15) as u64),
                    )
                {
                    poll_downloads(&core);
                }
                if st.downloader_enabled {
                    if st.rss_enabled
                        && due(
                            "rss",
                            Duration::from_secs(st.rss_interval_minutes.max(10) as u64 * 60),
                        )
                    {
                        rss_check(&core);
                    }
                    if due(
                        "search",
                        Duration::from_secs(st.search_interval_minutes.max(60) as u64 * 60),
                    ) {
                        search_wanted(&core);
                    }
                    if due(
                        "poll",
                        Duration::from_secs(st.download_poll_seconds.max(15) as u64),
                    ) {
                        poll_downloads(&core);
                    }
                    if due(
                        "watchlist",
                        Duration::from_secs(st.watchlist_refresh_hours.max(1) as u64 * 3600),
                    ) {
                        refresh_watchlist(&core);
                    }
                    if st.watch_folder_enabled
                        && due(
                            "watch-folder",
                            Duration::from_secs(st.watch_folder_interval_seconds.max(30) as u64),
                        )
                    {
                        monitor_folder(&core);
                    }
                }
                if st.update_check && due("update", Duration::from_secs(24 * 3600)) {
                    update_check(&core);
                }
            }
        })
        .expect("scheduler thread");
}

pub fn core_arc(core: &Core) -> Arc<Core> {
    arc(core)
}
