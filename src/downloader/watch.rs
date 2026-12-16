//! Watchlist, issue refresh from ComicVine, weekly pull list, story arcs, and matching an
//! existing library to ComicVine so missing issues can be wanted.

use crate::ctx::Core;
use crate::db::{bump_version, now};
use crate::jobs::JobCtx;
use crate::metadata::comicvine::{ComicVine, CvVolume};
use crate::naming;
use rusqlite::{params, OptionalExtension};

fn cv(core: &Core) -> Result<ComicVine, String> {
    ComicVine::from_settings(&core.db, &core.settings())
}

/// Adds a ComicVine volume to the watchlist (or links it to an existing library series).
pub fn watch_volume(
    core: &Core,
    vol: &CvVolume,
    series_type: &str,
    want: WantMode,
) -> Result<i64, String> {
    let db = &core.db;
    if let Some(main) = main_series_for_annual(core, vol) {
        attach_annual(core, main, &vol.id)?;
        refresh_series(core, &JobCtx::detached(), main, want)?;
        crate::repo::add_history(
            db,
            "Added",
            Some(main),
            None,
            &format!("Tracking {} with its main series", vol.name),
        );
        return Ok(main);
    }
    let existing: Option<i64> = db
        .with(|c| {
            c.query_row(
                "SELECT id FROM series WHERE comicvine_id=?1",
                [&vol.id],
                |r| r.get(0),
            )
            .optional()
        })
        .map_err(|e| e.to_string())?;
    // Prefer linking to a library series with the same name and year.
    let by_name: Option<i64> = existing.or_else(|| {
        let key = naming::match_key(&vol.name);
        db.with(|c| {
            let mut st = c.prepare("SELECT id,name,year FROM series WHERE comicvine_id IS NULL")?;
            let rows: Vec<(i64, String, Option<i64>)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            Ok(rows
                .into_iter()
                .find(|(_, n, y)| {
                    naming::match_key(n) == key && (y.is_none() || *y == vol.start_year)
                })
                .map(|r| r.0))
        })
        .ok()
        .flatten()
    });
    let id = match by_name {
        Some(id) => {
            db.with(|c| {
                c.execute(
                    "UPDATE series SET comicvine_id=?2, monitored=1, paused=0, total_issues=COALESCE(?3,total_issues), publisher=CASE WHEN publisher='' THEN ?4 ELSE publisher END, year=COALESCE(year,?5), summary=CASE WHEN summary='' THEN ?6 ELSE summary END, series_type=?7, updated_at=?8 WHERE id=?1",
                    params![id, vol.id, vol.count_of_issues, vol.publisher, vol.start_year, vol.description, series_type, now()],
                )
            })
            .map_err(|e| e.to_string())?;
            id
        }
        None => db
            .with(|c| {
                c.execute(
                    "INSERT INTO series(library_id,name,sort_name,year,publisher,summary,total_issues,comicvine_id,monitored,series_type,created_at,updated_at) VALUES(NULL,?1,?2,?3,?4,?5,?6,?7,1,?8,?9,?9)",
                    params![vol.name, naming::sort_name(&vol.name), vol.start_year, vol.publisher, vol.description, vol.count_of_issues, vol.id, series_type, now()],
                )?;
                Ok(c.last_insert_rowid())
            })
            .map_err(|e| e.to_string())?,
    };
    let _ = crate::repo::index_series(db, id);
    refresh_series(core, &JobCtx::detached(), id, want)?;
    crate::repo::add_history(
        db,
        "Added",
        Some(id),
        None,
        &format!(
            "Now watching {} ({})",
            vol.name,
            vol.start_year.map(|y| y.to_string()).unwrap_or_default()
        ),
    );
    Ok(id)
}

/// For a volume named "<Series> Annual", the watched main series it belongs to.
pub fn main_series_for_annual(core: &Core, vol: &CvVolume) -> Option<i64> {
    let lower = vol.name.to_lowercase();
    let base = lower
        .strip_suffix(" annual")
        .or_else(|| lower.strip_suffix(" annuals"))?;
    let key = naming::match_key(base);
    core.db
        .with(|c| {
            let mut st = c.prepare("SELECT id,name FROM series WHERE comicvine_id IS NOT NULL")?;
            let rows: Vec<(i64, String)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(rows
                .into_iter()
                .find(|(_, n)| naming::match_key(n) == key)
                .map(|r| r.0))
        })
        .ok()
        .flatten()
}

/// Records an annual volume on a main series so its issues are tracked as annuals.
pub fn attach_annual(core: &Core, series_id: i64, annual_volume_id: &str) -> Result<(), String> {
    core.db
        .with(|c| {
            c.execute(
                "UPDATE series SET annual_comicvine_ids = CASE WHEN annual_comicvine_ids='' THEN ?2 WHEN (','||annual_comicvine_ids||',') LIKE '%,'||?2||',%' THEN annual_comicvine_ids ELSE annual_comicvine_ids||','||?2 END WHERE id=?1",
                params![series_id, annual_volume_id],
            )
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WantMode {
    /// Want every issue the library doesn't have.
    AllMissing,
    /// Only want issues released from now on.
    FutureOnly,
    /// Keep existing statuses; new issues follow the "auto-want" setting.
    Keep,
}

/// Pulls the issue list for a watched series from ComicVine and updates statuses.
pub fn refresh_series(
    core: &Core,
    job: &JobCtx,
    series_id: i64,
    want: WantMode,
) -> Result<String, String> {
    let db = &core.db;
    let series = crate::repo::series(db, series_id)
        .map_err(|e| e.to_string())?
        .ok_or("That series no longer exists")?;
    let cvid = series
        .comicvine_id
        .clone()
        .ok_or("This series isn't linked to ComicVine yet")?;
    let cv = cv(core)?;
    job.message(format!("Refreshing {}", series.name));
    let vol = cv.volume(&cvid)?;
    let mut issues: Vec<(crate::metadata::comicvine::CvIssue, bool)> = cv
        .volume_issues(&cvid)?
        .into_iter()
        .map(|i| (i, false))
        .collect();
    let annual_ids: String = core
        .db
        .with(|c| {
            c.query_row(
                "SELECT annual_comicvine_ids FROM series WHERE id=?1",
                [series_id],
                |r| r.get(0),
            )
        })
        .unwrap_or_default();
    for aid in crate::models::split_list(&annual_ids) {
        job.check()?;
        issues.extend(cv.volume_issues(&aid)?.into_iter().map(|i| (i, true)));
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let auto_want = core.settings().auto_want_new_issues;
    let mut added = 0;
    db.tx(|c| {
        c.execute(
            "UPDATE series SET total_issues=?2, publisher=CASE WHEN publisher='' OR locked=0 THEN ?3 ELSE publisher END, last_refreshed=?4 WHERE id=?1",
            params![series_id, vol.count_of_issues, vol.publisher, now()],
        )?;
        for (i, annual) in &issues {
            let exists: Option<(i64, String)> = c.query_row("SELECT id,status FROM issues WHERE comicvine_id=?1", [&i.id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let ns = naming::number_sort(&i.number);
            match exists {
                Some((iid, status)) => {
                    let new_status = match want {
                        WantMode::AllMissing if status == "Skipped" => "Wanted".to_string(),
                        _ => status,
                    };
                    c.execute(
                        "UPDATE issues SET number=?2, number_sort=?3, title=?4, store_date=?5, cover_date=?6, status=?7, updated_at=?8 WHERE id=?1",
                        params![iid, i.number, ns, i.name, i.store_date, i.cover_date, new_status, now()],
                    )?;
                }
                None => {
                    let upcoming = i.store_date.is_empty() || i.store_date >= today;
                    let status = match want {
                        WantMode::AllMissing => "Wanted",
                        WantMode::FutureOnly => if upcoming { "Wanted" } else { "Skipped" },
                        WantMode::Keep => if upcoming && auto_want { "Wanted" } else { "Skipped" },
                    };
                    c.execute(
                        "INSERT INTO issues(series_id,comicvine_id,number,number_sort,title,store_date,cover_date,status,is_annual,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                        params![series_id, i.id, i.number, ns, i.name, i.store_date, i.cover_date, status, annual, now()],
                    )?;
                    added += 1;
                }
            }
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    crate::scanner::link_issues(core).map_err(|e| e.to_string())?;
    bump_version();
    Ok(format!(
        "{}: {} issues ({} new)",
        series.name,
        issues.len(),
        added
    ))
}

/// Refreshes every watched series that isn't paused.
pub fn refresh_watchlist(core: &Core, job: &JobCtx) -> Result<String, String> {
    let ids: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare(
                "SELECT id FROM series WHERE monitored=1 AND paused=0 AND comicvine_id IS NOT NULL",
            )?;
            let v = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut ok = 0;
    for (n, id) in ids.iter().enumerate() {
        job.check()?;
        job.progress(n, ids.len());
        match refresh_series(core, job, *id, WantMode::Keep) {
            Ok(_) => ok += 1,
            Err(e) => log::warn!(target: "comicscache::watch", "{e}"),
        }
    }
    Ok(format!("Refreshed {ok} of {} watched series", ids.len()))
}

/// Monday of the week containing `date`.
pub fn week_start(date: chrono::NaiveDate) -> chrono::NaiveDate {
    use chrono::Datelike;
    date - chrono::Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// Downloads one week's releases from ComicVine into the pull list.
pub fn refresh_pull_list(
    core: &Core,
    job: &JobCtx,
    week: chrono::NaiveDate,
) -> Result<String, String> {
    let start = week_start(week);
    let end = start + chrono::Duration::days(6);
    let cv = cv(core)?;
    job.message(format!("Fetching releases for the week of {start}"));
    let releases = cv.releases_between(&start.to_string(), &end.to_string())?;
    let wk = start.to_string();
    let n = releases.len();
    core.db
        .tx(|c| {
            c.execute("DELETE FROM pull_list WHERE week=?1", [&wk])?;
            for (i, _) in &releases {
                c.execute(
                    "INSERT OR IGNORE INTO pull_list(week,publisher,series_name,number,store_date,comicvine_issue_id,comicvine_volume_id) VALUES(?1,'',?2,?3,?4,?5,?6)",
                    params![wk, i.volume_name, i.number, i.store_date, i.id, i.volume_id],
                )?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    // Watched series get their new issues straight away.
    let watched: Vec<i64> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT DISTINCT s.id FROM series s JOIN pull_list p ON p.comicvine_volume_id=s.comicvine_id WHERE p.week=?1 AND s.monitored=1 AND s.paused=0")?;
            let v = st.query_map([&wk], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    for sid in watched {
        job.check()?;
        let _ = refresh_series(core, job, sid, WantMode::Keep);
    }
    bump_version();
    Ok(format!("{n} releases for the week of {start}"))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct PullRow {
    pub id: i64,
    pub series_name: String,
    pub number: String,
    pub store_date: String,
    pub cv_issue: Option<String>,
    pub cv_volume: Option<String>,
    pub series_id: Option<i64>,
    pub issue_status: Option<String>,
    pub issue_id: Option<i64>,
}

pub fn pull_list(core: &Core, week: chrono::NaiveDate) -> Vec<PullRow> {
    let wk = week_start(week).to_string();
    core.db
        .with(|c| {
            let mut st = c.prepare(
                "SELECT p.id, p.series_name, p.number, p.store_date, p.comicvine_issue_id, p.comicvine_volume_id, s.id, i.status, i.id
                 FROM pull_list p LEFT JOIN series s ON s.comicvine_id=p.comicvine_volume_id LEFT JOIN issues i ON i.comicvine_id=p.comicvine_issue_id
                 WHERE p.week=?1 ORDER BY (s.id IS NULL), p.series_name COLLATE NOCASE, p.number",
            )?;
            let v = st
                .query_map([&wk], |r| {
                    Ok(PullRow { id: r.get(0)?, series_name: r.get(1)?, number: r.get(2)?, store_date: r.get(3)?, cv_issue: r.get(4)?, cv_volume: r.get(5)?, series_id: r.get(6)?, issue_status: r.get(7)?, issue_id: r.get(8)? })
                })?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

/// Wants a single pull-list issue, creating an (unwatched) series entry for it when needed.
pub fn want_pull_issue(core: &Core, row: &PullRow) -> Result<i64, String> {
    if let Some(iid) = row.issue_id {
        crate::repo::set_issue_status(&core.db, iid, "Wanted").map_err(|e| e.to_string())?;
        return Ok(iid);
    }
    let db = &core.db;
    let sid = match row.series_id {
        Some(s) => s,
        None => {
            let vol = row
                .cv_volume
                .clone()
                .ok_or("This release has no ComicVine volume")?;
            db.with(|c| {
                c.execute(
                    "INSERT INTO series(library_id,name,sort_name,comicvine_id,monitored,created_at,updated_at) VALUES(NULL,?1,?2,?3,0,?4,?4)",
                    params![row.series_name, naming::sort_name(&row.series_name), vol, now()],
                )?;
                Ok(c.last_insert_rowid())
            })
            .map_err(|e| e.to_string())?
        }
    };
    let iid = db
        .with(|c| {
            c.execute(
                "INSERT INTO issues(series_id,comicvine_id,number,number_sort,store_date,status,updated_at) VALUES(?1,?2,?3,?4,?5,'Wanted',?6)",
                params![sid, row.cv_issue, row.number, naming::number_sort(&row.number), row.store_date, now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    bump_version();
    Ok(iid)
}

// ------------------------------------------------------------------ story arcs

#[derive(Clone, Debug)]
pub struct Arc {
    pub id: i64,
    pub name: String,
    pub publisher: String,
    pub comicvine_id: Option<String>,
    pub folder_path: String,
    pub use_arc_folder: bool,
    pub want_missing: bool,
    pub total: i64,
    pub owned: i64,
}

pub fn arcs(core: &Core) -> Vec<Arc> {
    core.db
        .with(|c| {
            let mut st = c.prepare(
                "SELECT a.id,a.name,a.publisher,a.comicvine_id,a.folder_path,a.use_arc_folder,a.want_missing,(SELECT COUNT(*) FROM arc_issues x WHERE x.arc_id=a.id),(SELECT COUNT(*) FROM arc_issues x WHERE x.arc_id=a.id AND x.book_id IS NOT NULL) FROM story_arcs a ORDER BY a.name COLLATE NOCASE",
            )?;
            let v = st
                .query_map([], |r| Ok(Arc { id: r.get(0)?, name: r.get(1)?, publisher: r.get(2)?, comicvine_id: r.get(3)?, folder_path: r.get(4)?, use_arc_folder: r.get(5)?, want_missing: r.get(6)?, total: r.get(7)?, owned: r.get(8)? }))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct ArcIssue {
    pub id: i64,
    pub position: i64,
    pub series_name: String,
    pub number: String,
    pub book_id: Option<i64>,
    pub status: String,
}

pub fn arc_issues(core: &Core, arc_id: i64) -> Vec<ArcIssue> {
    core.db
        .with(|c| {
            let mut st = c.prepare("SELECT id,position,series_name,number,book_id,status FROM arc_issues WHERE arc_id=?1 ORDER BY position")?;
            let v = st
                .query_map([arc_id], |r| Ok(ArcIssue { id: r.get(0)?, position: r.get(1)?, series_name: r.get(2)?, number: r.get(3)?, book_id: r.get(4)?, status: r.get(5)? }))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

/// Creates a story arc by hand (entries added later) or from ComicVine.
pub fn create_arc(
    core: &Core,
    name: &str,
    publisher: &str,
    cv_id: Option<&str>,
) -> Result<i64, String> {
    let st = core.settings();
    let folder = if st.arc_folder_root.is_empty() {
        String::new()
    } else {
        std::path::Path::new(&st.arc_folder_root)
            .join(naming::apply_template(
                &st.arc_folder_format,
                &naming::TokenValues {
                    series: "",
                    issue: "",
                    year: None,
                    volume: None,
                    publisher,
                    title: "",
                    month: "",
                    kind: "",
                    arc: name,
                    zero_pad: 0,
                },
            ))
            .to_string_lossy()
            .to_string()
    };
    let id = core
        .db
        .with(|c| {
            c.execute("INSERT INTO story_arcs(name,publisher,comicvine_id,folder_path,created_at) VALUES(?1,?2,?3,?4,?5)", params![name, publisher, cv_id, folder, now()])?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    bump_version();
    Ok(id)
}

/// Loads an arc's reading order from ComicVine and links what the library already has.
pub fn refresh_arc(core: &Core, job: &JobCtx, arc_id: i64) -> Result<String, String> {
    let cvid: Option<String> = core
        .db
        .with(|c| {
            c.query_row(
                "SELECT comicvine_id FROM story_arcs WHERE id=?1",
                [arc_id],
                |r| r.get(0),
            )
        })
        .map_err(|e| e.to_string())?;
    let cvid = cvid.ok_or("This arc isn't linked to ComicVine")?;
    let cv = cv(core)?;
    let (name, publisher, issues) = cv.story_arc(&cvid)?;
    let mut rows = Vec::new();
    for (pos, i) in issues.iter().enumerate() {
        job.check()?;
        job.progress(pos, issues.len());
        match cv.issue(&i.id) {
            Ok((full, _)) => rows.push((pos as i64 + 1, full)),
            Err(e) => log::warn!(target: "comicscache::arcs", "{e}"),
        }
    }
    // ComicVine lists arc issues in reading order already; keep that, falling back to cover date.
    core.db
        .tx(|c| {
            c.execute("UPDATE story_arcs SET name=?2, publisher=?3 WHERE id=?1", params![arc_id, name, publisher])?;
            c.execute("DELETE FROM arc_issues WHERE arc_id=?1", [arc_id])?;
            for (pos, i) in &rows {
                c.execute(
                    "INSERT INTO arc_issues(arc_id,position,series_name,number,comicvine_issue_id,issue_id) VALUES(?1,?2,?3,?4,?5,(SELECT id FROM issues WHERE comicvine_id=?5))",
                    params![arc_id, pos, i.volume_name, i.number, i.id],
                )?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    link_arc(core, arc_id).map_err(|e| e.to_string())?;
    Ok(format!("{name}: {} issues", rows.len()))
}

/// Matches arc entries to owned books (by ComicVine id or series name + number) and wants missing ones.
pub fn link_arc(core: &Core, arc_id: i64) -> rusqlite::Result<()> {
    let want_missing: bool = core.db.with(|c| {
        c.query_row(
            "SELECT want_missing FROM story_arcs WHERE id=?1",
            [arc_id],
            |r| r.get(0),
        )
    })?;
    let items = arc_issues(core, arc_id);
    let books: Vec<(i64, String, f64, Option<String>)> = core.db.with(|c| {
        let mut st = c.prepare("SELECT b.id, s.name, b.number_sort, b.comicvine_id FROM books b JOIN series s ON s.id=b.series_id WHERE b.deleted_at IS NULL AND b.missing=0")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        Ok(v)
    })?;
    core.db.tx(|c| {
        for it in &items {
            let cvi: Option<String> = c.query_row("SELECT comicvine_issue_id FROM arc_issues WHERE id=?1", [it.id], |r| r.get(0))?;
            let key = naming::match_key(&it.series_name);
            let ns = naming::number_sort(&it.number);
            let found = books
                .iter()
                .find(|b| cvi.is_some() && b.3 == cvi)
                .or_else(|| books.iter().find(|b| naming::match_key(&b.1) == key && (b.2 - ns).abs() < 1e-6))
                .map(|b| b.0);
            let status = if found.is_some() { "Downloaded" } else if want_missing { "Wanted" } else { "Skipped" };
            c.execute("UPDATE arc_issues SET book_id=?2, status=?3 WHERE id=?1", params![it.id, found, status])?;
            if found.is_none() && want_missing {
                c.execute("UPDATE issues SET status='Wanted' WHERE id=(SELECT issue_id FROM arc_issues WHERE id=?1) AND status IN ('Skipped','Failed')", [it.id])?;
            }
        }
        Ok(())
    })?;
    bump_version();
    Ok(())
}

/// Turns an arc into a read list of the books the library owns, in arc order.
pub fn arc_to_readlist(core: &Core, arc_id: i64) -> Result<i64, String> {
    let name: String = core
        .db
        .with(|c| {
            c.query_row("SELECT name FROM story_arcs WHERE id=?1", [arc_id], |r| {
                r.get(0)
            })
        })
        .map_err(|e| e.to_string())?;
    let rl = match crate::repo::create_readlist(
        &core.db,
        &format!("{name} (arc)"),
        "Story arc reading order",
    ) {
        Ok(id) => id,
        Err(_) => core
            .db
            .with(|c| {
                c.query_row(
                    "SELECT id FROM readlists WHERE name=?1",
                    [format!("{name} (arc)")],
                    |r| r.get(0),
                )
            })
            .map_err(|e| e.to_string())?,
    };
    for it in arc_issues(core, arc_id) {
        if let Some(b) = it.book_id {
            crate::repo::add_to_readlist(&core.db, rl, b).map_err(|e| e.to_string())?;
        }
    }
    Ok(rl)
}

/// Matches library series that have no ComicVine link, watches them and wants their missing issues.
pub fn match_library(
    core: &Core,
    job: &JobCtx,
    library_id: i64,
    want_missing: bool,
) -> Result<String, String> {
    let cv = cv(core)?;
    let rows: Vec<(i64, String, Option<i64>, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id,name,year,series_type FROM series WHERE library_id=?1 AND comicvine_id IS NULL AND series_type<>'oneshot' AND book_count>0")?;
            let v = st.query_map([library_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    let mut matched = 0;
    for (n, (sid, name, year, kind)) in rows.iter().enumerate() {
        job.check()?;
        job.progress(n, rows.len());
        job.message(format!("Matching {name}"));
        let results = match cv.search_volumes(name) {
            Ok(r) => r,
            Err(e) => {
                log::warn!(target: "comicscache::watch", "{e}");
                continue;
            }
        };
        let key = naming::match_key(name);
        let best = results
            .iter()
            .filter(|v| naming::match_key(&v.name) == key)
            .min_by_key(|v| match (v.start_year, year) {
                (Some(a), Some(b)) => (a - b).abs(),
                _ => 100,
            });
        let Some(vol) = best else { continue };
        if let (Some(a), Some(b)) = (vol.start_year, year) {
            if (a - b).abs() > 1 {
                continue;
            }
        }
        core.db
            .with(|c| {
                c.execute(
                    "UPDATE series SET comicvine_id=?2, monitored=1, updated_at=?3 WHERE id=?1",
                    params![sid, vol.id, now()],
                )
            })
            .map_err(|e| e.to_string())?;
        let _ = kind;
        let _ = refresh_series(
            core,
            job,
            *sid,
            if want_missing {
                WantMode::AllMissing
            } else {
                WantMode::Keep
            },
        );
        matched += 1;
    }
    Ok(format!(
        "Matched {matched} of {} series to ComicVine",
        rows.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_start_on_monday() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 11, 12).unwrap(); // Thursday
        assert_eq!(week_start(d).to_string(), "2026-11-09");
    }
}
