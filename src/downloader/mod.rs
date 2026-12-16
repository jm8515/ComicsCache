//! The downloader: searching indexers for wanted issues, sending releases to clients,
//! watching downloads finish, and handling failures with automatic replacements.

pub mod clients;
pub mod ddl;
pub mod indexers;
pub mod lists;
pub mod postprocess;
pub mod torrent;
pub mod watch;

use crate::ctx::Core;
use crate::db::{bump_version, now};
use crate::jobs::JobCtx;
use crate::models::{Issue, Series};
use crate::naming;
use indexers::Release;
use rusqlite::{params, OptionalExtension};

/// How well a release title fits an issue. None means "not this issue".
pub fn score_release(
    r: &Release,
    series: &Series,
    issue: &Issue,
    min_mb: u32,
    max_mb: u32,
    prefer_torrent: bool,
) -> Option<i64> {
    let issue_year: Option<i64> = issue
        .cover_date
        .get(..4)
        .and_then(|y| y.parse().ok())
        .or(series.year);
    score_for(
        r,
        &series.name,
        issue.number_sort,
        issue.is_annual,
        issue_year,
        min_mb,
        max_mb,
        prefer_torrent,
    )
}

/// [`score_release`] for an issue given by its parts (a reading-list entry has no `Issue` row).
#[allow(clippy::too_many_arguments)]
pub fn score_for(
    r: &Release,
    series_name: &str,
    number_sort: f64,
    is_annual: bool,
    issue_year: Option<i64>,
    min_mb: u32,
    max_mb: u32,
    prefer_torrent: bool,
) -> Option<i64> {
    let p = naming::parse_filename(&format!("{}.x", r.title));
    let want = naming::match_key(series_name);
    let got = naming::match_key(&p.series);
    if got != want {
        return None;
    }
    if (naming::number_sort(&p.number) - number_sort).abs() > 1e-6 || p.number.is_empty() {
        return None;
    }
    if p.is_annual != is_annual {
        return None;
    }
    if let (Some(a), Some(b)) = (p.year, issue_year) {
        if (a - b).abs() > 1 {
            return None;
        }
    }
    let mb = r.size / 1_000_000;
    if r.size > 0 && ((min_mb > 0 && mb < min_mb as i64) || (max_mb > 0 && mb > max_mb as i64)) {
        return None;
    }
    let mut score = 100 + r.priority * 10;
    if p.year.is_some() {
        score += 5;
    }
    let lower = r.title.to_lowercase();
    if lower.contains("digital") {
        score += 3;
    }
    if lower.contains(".cbz") || lower.contains("cbz") {
        score += 2;
    }
    if r.kind == "torrent" {
        score += if prefer_torrent { 20 } else { -1 };
        score += r.seeders.unwrap_or(0).min(20);
        if r.seeders == Some(0) {
            score -= 50;
        }
    }
    Some(score)
}

pub(crate) fn blocklisted(core: &Core, url: &str) -> bool {
    core.db
        .with(|c| {
            c.query_row("SELECT 1 FROM blocklist WHERE url=?1", [url], |_| Ok(()))
                .optional()
        })
        .ok()
        .flatten()
        .is_some()
}

pub fn issue_with_series(core: &Core, issue_id: i64) -> Option<(Issue, Series)> {
    let issue = core
        .db
        .with(|c| {
            c.query_row(
                &format!("SELECT {} FROM issues i WHERE i.id=?1", Issue::COLS),
                [issue_id],
                Issue::from_row,
            )
            .optional()
        })
        .ok()
        .flatten()?;
    let series = crate::repo::series(&core.db, issue.series_id)
        .ok()
        .flatten()?;
    Some((issue, series))
}

/// Searches every enabled indexer for one issue and snatches the best match.
pub fn search_issue(core: &Core, job: &JobCtx, issue_id: i64) -> Result<String, String> {
    let st = core.settings();
    let (issue, series) = issue_with_series(core, issue_id).ok_or("That issue no longer exists")?;
    let ixs: Vec<_> = indexers::list(&core.db)
        .into_iter()
        .filter(|i| i.enabled)
        .collect();
    if ixs.is_empty() {
        return Err("Add an indexer in Settings → Indexers first".into());
    }
    let mut queries = vec![format!("{} {}", series.name, issue.number)];
    if issue.is_annual {
        queries = vec![format!("{} Annual {}", series.name, issue.number)];
    }
    if let Some(y) = series.year {
        queries.push(format!("{} {} {}", series.name, issue.number, y));
    }
    let mut candidates: Vec<(i64, Release)> = Vec::new();
    let mut errors = Vec::new();
    let host_order = ddl::parse_order(&st.ddl_host_order);
    for ix in &ixs {
        for q in &queries {
            job.check()?;
            job.message(format!("Asking {} for \"{q}\"", ix.name));
            match indexers::search(ix, q) {
                Ok(rs) => {
                    for r in rs {
                        if blocklisted(core, &r.link) {
                            continue;
                        }
                        if let Some(mut s) = score_release(
                            &r,
                            &series,
                            &issue,
                            st.min_release_size_mb,
                            st.max_release_size_mb,
                            st.prefer_torrent,
                        ) {
                            if r.kind == "ddl" {
                                // Settings › Downloader › Direct-download host order.
                                s += ddl::host_bonus(&r.link, &host_order);
                            }
                            if !candidates.iter().any(|(_, c)| c.link == r.link) {
                                candidates.push((s, r));
                            }
                        }
                    }
                }
                Err(e) => errors.push(e),
            }
            if !candidates.is_empty() {
                break;
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, best)) = candidates.into_iter().next() else {
        let mut msg = format!("No match found for {} #{}", series.name, issue.number);
        if !errors.is_empty() {
            msg.push_str(&format!(
                " ({} indexer errors: {})",
                errors.len(),
                errors.join("; ")
            ));
        }
        return Ok(msg);
    };
    snatch(core, &issue, &series, &best)
}

/// Sends a release to the right client and records it.
pub fn snatch(core: &Core, issue: &Issue, series: &Series, r: &Release) -> Result<String, String> {
    send_release(core, Some((issue, series)), r).map(|(_, msg)| msg)
}

/// Sends a release to the right client and records it, for a watched issue or (None) for a book that
/// belongs to no watched series, such as a reading-list entry. Those are filed into the library by
/// their file name when they finish. Returns the download's id and a message.
pub fn send_release(
    core: &Core,
    target: Option<(&Issue, &Series)>,
    r: &Release,
) -> Result<(i64, String), String> {
    let db = &core.db;
    let issue_id = target.map(|t| t.0.id);
    let series_id = target.map(|t| t.1.id);
    let did = db
        .with(|c| {
            c.execute(
                "INSERT INTO downloads(issue_id,series_id,title,indexer,kind,url,status,size,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,'Snatched',?7,?8,?8)",
                params![issue_id, series_id, r.title, r.indexer, r.kind, r.link, r.size, now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    let tag = format!("comicscache-{did}");
    let clients: Vec<_> = clients::list(db)
        .into_iter()
        .filter(|c| c.enabled && clients::handles(&c.kind, &r.kind))
        .collect();
    // Direct downloads go to a download manager (JDownloader) when one is set up; otherwise ComicsCache
    // fetches the file itself and post-processes it straight away.
    let fetch_here = r.kind == "ddl" && clients.is_empty();
    // Torrents go to the built-in client when no other torrent client is set up (or it comes first).
    let builtin = r.kind == "torrent" && torrent::takes_release(core, clients.len());
    let result: Result<(Option<i64>, String), String> = if fetch_here {
        fetch_direct(core, r).map(|p| (None, p))
    } else if builtin {
        torrent::add_release(core, &r.link).map(|reference| (None, reference))
    } else {
        match clients.first() {
            None => Err(format!(
                "No enabled download client can take {} releases",
                r.kind
            )),
            Some(cl) => {
                clients::add(cl, &r.title, &r.link, &tag).map(|reference| (Some(cl.id), reference))
            }
        }
    };
    match result {
        Ok((client_id, reference)) => {
            let _ = db.with(|c| {
                c.execute(
                    "UPDATE downloads SET client_id=?2, client_ref=?3, updated_at=?4 WHERE id=?1",
                    params![did, client_id, reference, now()],
                )
            });
            if let Some(iid) = issue_id {
                let _ = crate::repo::set_issue_status(db, iid, "Snatched");
            }
            let msg = format!("Snatched {} from {}", r.title, r.indexer);
            crate::repo::add_history(db, "Snatched", series_id, issue_id, &msg);
            crate::notify::send(core, crate::notify::Event::Snatch, &msg);
            if fetch_here {
                let _ = postprocess::process_path_with(
                    core,
                    &JobCtx::detached(),
                    std::path::Path::new(&reference),
                    issue_id,
                    Some(did),
                    issue_id.is_none(),
                );
            }
            bump_version();
            Ok((did, msg))
        }
        Err(e) => {
            let _ = db.with(|c| {
                c.execute(
                    "UPDATE downloads SET status='Failed', message=?2, updated_at=?3 WHERE id=?1",
                    params![did, e, now()],
                )
            });
            bump_version();
            Err(e)
        }
    }
}

/// Downloads a direct link into the data folder's `downloads` folder. MediaFire and Pixeldrain share pages
/// are turned into the file's own address first, and a web page (a removed file, a login wall) is refused.
fn fetch_direct(core: &Core, r: &Release) -> Result<String, String> {
    let dir = core.data_dir.join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let url = ddl::resolve(&r.link)?;
    let bytes = crate::http::get_bytes(&url)?;
    if ddl::looks_like_web_page(&bytes) {
        return Err(format!(
            "{} sent a web page instead of a comic (the file may have been removed)",
            ddl::host_of(&r.link)
        ));
    }
    let ext = if bytes.starts_with(b"Rar!") {
        "cbr"
    } else if bytes.starts_with(b"%PDF") {
        "pdf"
    } else {
        "cbz"
    };
    let p = dir.join(format!(
        "{}.{ext}",
        naming::sanitize_path_component(&r.title)
    ));
    std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

/// Searches for every wanted issue (of watched series that aren't paused).
pub fn search_wanted(core: &Core, job: &JobCtx) -> Result<String, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let ids: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT i.id FROM issues i JOIN series s ON s.id=i.series_id WHERE i.status='Wanted' AND s.paused=0 AND (i.store_date='' OR i.store_date <= ?1) ORDER BY i.store_date DESC LIMIT 500")?;
            let v = st.query_map([&today], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut snatched = 0;
    for (n, id) in ids.iter().enumerate() {
        job.check()?;
        job.progress(n, ids.len());
        match search_issue(core, job, *id) {
            Ok(m) if m.starts_with("Snatched") => snatched += 1,
            Ok(_) => {}
            Err(e) => log::warn!(target: "comicscache::downloader", "{e}"),
        }
    }
    Ok(format!(
        "Searched {} wanted issues, snatched {snatched}",
        ids.len()
    ))
}

/// Reads every indexer's newest releases and grabs any that match wanted issues.
pub fn rss_check(core: &Core, job: &JobCtx) -> Result<String, String> {
    let st = core.settings();
    let wanted: Vec<i64> = core
        .db
        .with(|c| {
            let mut s = c.prepare("SELECT i.id FROM issues i JOIN series s ON s.id=i.series_id WHERE i.status='Wanted' AND s.paused=0")?;
            let v = s.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    if wanted.is_empty() {
        return Ok("Nothing is wanted right now".into());
    }
    let wanted: Vec<(Issue, Series)> = wanted
        .into_iter()
        .filter_map(|id| issue_with_series(core, id))
        .collect();
    let mut snatched = 0;
    let mut seen = 0;
    for ix in indexers::list(&core.db).into_iter().filter(|i| i.enabled) {
        job.check()?;
        job.message(format!("Reading the feed from {}", ix.name));
        let releases = match indexers::latest(&ix) {
            Ok(r) => r,
            Err(e) => {
                log::warn!(target: "comicscache::downloader", "{e}");
                continue;
            }
        };
        seen += releases.len();
        for r in releases {
            if blocklisted(core, &r.link) {
                continue;
            }
            for (issue, series) in &wanted {
                let still_wanted = core
                    .db
                    .with(|c| {
                        c.query_row("SELECT status FROM issues WHERE id=?1", [issue.id], |r| {
                            r.get::<_, String>(0)
                        })
                    })
                    .map(|s| s == "Wanted")
                    .unwrap_or(false);
                if still_wanted
                    && score_release(
                        &r,
                        series,
                        issue,
                        st.min_release_size_mb,
                        st.max_release_size_mb,
                        st.prefer_torrent,
                    )
                    .is_some()
                {
                    if snatch(core, issue, series, &r).is_ok() {
                        snatched += 1;
                    }
                }
            }
        }
    }
    Ok(format!("Checked {seen} new releases, snatched {snatched}"))
}

/// Asks clients about active downloads; completed ones are post-processed, failed ones replaced.
pub fn poll_downloads(core: &Core, job: &JobCtx) -> Result<String, String> {
    let active: Vec<(i64, i64, String, Option<i64>)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id, COALESCE(client_id,0), client_ref, issue_id FROM downloads WHERE status IN ('Snatched','Downloading') AND client_ref<>'' AND client_ref NOT LIKE 'rqbit:%'")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let clients = clients::list(&core.db);
    let mut done = 0;
    for (did, cid, reference, issue_id) in active {
        job.check()?;
        let Some(cl) = clients.iter().find(|c| c.id == cid) else {
            continue;
        };
        match clients::status(cl, &reference) {
            Ok(clients::RemoteStatus::Completed(path)) => {
                let _ = core.db.with(|c| c.execute("UPDATE downloads SET status='Completed', path=?2, updated_at=?3 WHERE id=?1", params![did, path.to_string_lossy(), now()]));
                // A download with no issue (a reading-list entry) is filed by its file name.
                match postprocess::process_path_with(
                    core,
                    job,
                    &path,
                    issue_id,
                    Some(did),
                    issue_id.is_none(),
                ) {
                    Ok(m) => log::info!(target: "comicscache::downloader", "{m}"),
                    Err(e) => {
                        log::warn!(target: "comicscache::downloader", "Post-processing failed: {e}")
                    }
                }
                done += 1;
            }
            Ok(clients::RemoteStatus::Failed(msg)) => {
                handle_failure(core, did, &msg);
            }
            Ok(clients::RemoteStatus::Downloading(_)) => {
                let _ = core.db.with(|c| c.execute("UPDATE downloads SET status='Downloading', updated_at=?2 WHERE id=?1 AND status='Snatched'", params![did, now()]));
            }
            Ok(_) => {}
            Err(e) => log::warn!(target: "comicscache::downloader", "{e}"),
        }
    }
    // The built-in torrent client is checked on its own (progress, imports, seeding).
    match torrent::check(core, job) {
        Ok(n) => done += n,
        Err(e) => log::warn!(target: "comicscache::torrent", "{e}"),
    }
    bump_version();
    Ok(format!("{done} downloads finished"))
}

/// Marks a download failed, blocks that release, and searches for a replacement.
pub fn handle_failure(core: &Core, download_id: i64, reason: &str) {
    let db = &core.db;
    let row: Option<(String, String, Option<i64>, Option<i64>)> = db
        .with(|c| {
            c.query_row(
                "SELECT url,title,issue_id,series_id FROM downloads WHERE id=?1",
                [download_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
        })
        .ok()
        .flatten();
    let Some((url, title, issue_id, series_id)) = row else {
        return;
    };
    let _ = db.with(|c| {
        c.execute(
            "UPDATE downloads SET status='Failed', message=?2, updated_at=?3 WHERE id=?1",
            params![download_id, reason, now()],
        )?;
        c.execute(
            "INSERT OR IGNORE INTO blocklist(url,title,reason,created_at) VALUES(?1,?2,?3,?4)",
            params![url, title, reason, now()],
        )
    });
    let msg = format!("Download failed: {title} ({reason})");
    crate::repo::add_history(db, "Failed", series_id, issue_id, &msg);
    crate::notify::send(core, crate::notify::Event::Fail, &msg);
    if let Some(iid) = issue_id {
        if core.settings().retry_failed_downloads {
            let _ = crate::repo::set_issue_status(db, iid, "Wanted");
            crate::tasks::search_issue(core, iid);
        } else {
            let _ = crate::repo::set_issue_status(db, iid, "Failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(title: &str) -> Release {
        Release {
            title: title.into(),
            link: "x".into(),
            size: 40_000_000,
            kind: "nzb".into(),
            ..Default::default()
        }
    }

    #[test]
    fn scoring_matches_only_the_right_issue() {
        let s = Series {
            name: "Saga".into(),
            year: Some(2012),
            ..Default::default()
        };
        let i = Issue {
            id: 1,
            series_id: 1,
            comicvine_id: None,
            number: "54".into(),
            number_sort: 54.0,
            title: String::new(),
            store_date: String::new(),
            cover_date: "2018-07-01".into(),
            status: "Wanted".into(),
            book_id: None,
            is_annual: false,
        };
        assert!(score_release(&rel("Saga 054 (2018) (Digital)"), &s, &i, 0, 0, false).is_some());
        assert!(score_release(&rel("Saga 055 (2018)"), &s, &i, 0, 0, false).is_none());
        assert!(score_release(&rel("Saga Annual 054 (2018)"), &s, &i, 0, 0, false).is_none());
        assert!(score_release(&rel("Saga 054 (1999)"), &s, &i, 0, 0, false).is_none());
        assert!(score_release(&rel("Sagas 054 (2018)"), &s, &i, 0, 0, false).is_none());
        assert!(
            score_release(&rel("Saga 054 (2018)"), &s, &i, 100, 0, false).is_none(),
            "too small"
        );
        let digital =
            score_release(&rel("Saga 054 (2018) (Digital)"), &s, &i, 0, 0, false).unwrap();
        let plain = score_release(&rel("Saga 054"), &s, &i, 0, 0, false).unwrap();
        assert!(digital > plain);
    }
}
