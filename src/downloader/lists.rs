//! Finding and downloading the issues of a reading list that the library doesn't have yet.
//!
//! A search asks every enabled indexer for the entry and keeps the results, best first, so a person can
//! pick one to download. The results stay on the server (their links can carry indexer API keys); a
//! download names a result by its place in the last search for that entry.

use super::indexers::{self, Release};
use crate::ctx::Core;
use crate::metadata::cbl::{self, Entry};
use crate::models::{Issue, Series};
use crate::naming;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// One search result, as the reading list's table shows it.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Found {
    /// Its place in the results; pass it back to [`download`].
    pub index: usize,
    pub title: String,
    pub size: i64,
    pub indexer: String,
    pub kind: String,
    pub seeders: Option<i64>,
    pub pub_date: String,
    /// The title names this series and issue number. Results that don't are listed after, in case the
    /// indexer titles things differently.
    pub matched: bool,
}

/// The last results per entry id.
fn results() -> &'static Mutex<HashMap<i64, Vec<Release>>> {
    static R: OnceLock<Mutex<HashMap<i64, Vec<Release>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// The series name, whether it's an annual, the issue's year and its sort number, for scoring.
pub fn wanted_parts(e: &Entry) -> (String, bool, Option<i64>, f64) {
    let series = e.series.trim();
    let lower = series.to_lowercase();
    let (name, annual) = match lower.strip_suffix(" annual") {
        Some(_) => (
            series[..series.len() - " annual".len()].trim().to_string(),
            true,
        ),
        None => (series.to_string(), false),
    };
    let year = e.year.parse().ok().or_else(|| e.volume.parse().ok());
    (name, annual, year, naming::number_sort(&e.number))
}

/// What to ask indexers for.
pub fn queries(e: &Entry) -> Vec<String> {
    let num = if e.number.is_empty() {
        String::new()
    } else {
        format!(" {}", e.number)
    };
    let mut q = vec![format!("{}{num}", e.series)];
    for y in [&e.year, &e.volume] {
        if !y.is_empty() {
            let with_year = format!("{}{num} {y}", e.series);
            if !q.contains(&with_year) {
                q.push(with_year);
            }
        }
    }
    q
}

/// Puts results in order: those that name the issue first (best score first), then the rest.
pub fn rank(
    st: &crate::settings::AppSettings,
    e: &Entry,
    releases: Vec<Release>,
) -> Vec<(Option<i64>, Release)> {
    let (name, annual, year, ns) = wanted_parts(e);
    let order = super::ddl::parse_order(&st.ddl_host_order);
    let mut v: Vec<(Option<i64>, Release)> = releases
        .into_iter()
        .map(|r| {
            let s = super::score_for(
                &r,
                &name,
                ns,
                annual,
                year,
                st.min_release_size_mb,
                st.max_release_size_mb,
                st.prefer_torrent,
            )
            .map(|s| {
                if r.kind == "ddl" {
                    s + super::ddl::host_bonus(&r.link, &order)
                } else {
                    s
                }
            });
            (s, r)
        })
        .collect();
    v.sort_by(|a, b| {
        b.0.is_some()
            .cmp(&a.0.is_some())
            .then(b.0.unwrap_or(0).cmp(&a.0.unwrap_or(0)))
    });
    v
}

/// Asks every enabled indexer for one entry. Takes a while (network); run it off the UI thread.
pub fn search(core: &Core, entry_id: i64) -> Result<Vec<Found>, String> {
    let (_, e) =
        cbl::entry(&core.db, entry_id).ok_or("That reading-list entry no longer exists")?;
    let ixs: Vec<_> = indexers::list(&core.db)
        .into_iter()
        .filter(|i| i.enabled)
        .collect();
    if ixs.is_empty() {
        return Err("Add an indexer in Settings → Indexers first".into());
    }
    let mut all: Vec<Release> = Vec::new();
    let mut errors = Vec::new();
    for ix in &ixs {
        for q in queries(&e) {
            match indexers::search(ix, &q) {
                Ok(rs) => {
                    for r in rs {
                        if !super::blocklisted(core, &r.link)
                            && !all.iter().any(|x| x.link == r.link)
                        {
                            all.push(r);
                        }
                    }
                }
                Err(err) => errors.push(format!("{}: {err}", ix.name)),
            }
        }
    }
    if all.is_empty() && !errors.is_empty() {
        return Err(format!("The indexers didn't answer: {}", errors.join("; ")));
    }
    let ranked: Vec<(Option<i64>, Release)> = rank(&core.settings(), &e, all)
        .into_iter()
        .take(50)
        .collect();
    let found = ranked
        .iter()
        .enumerate()
        .map(|(index, (s, r))| Found {
            index,
            title: r.title.clone(),
            size: r.size,
            indexer: r.indexer.clone(),
            kind: r.kind.clone(),
            seeders: r.seeders,
            pub_date: r.pub_date.clone(),
            matched: s.is_some(),
        })
        .collect();
    results()
        .lock()
        .unwrap()
        .insert(entry_id, ranked.into_iter().map(|x| x.1).collect());
    Ok(found)
}

/// The watched series and issue an entry belongs to, when the downloader already tracks it, so the
/// download is filed and named like any other issue of that series.
pub fn watched_issue(core: &Core, e: &Entry) -> Option<(Issue, Series)> {
    if let Some(cv) = &e.comicvine_issue_id {
        let id: Option<i64> = core
            .db
            .with(|c| {
                c.query_row("SELECT id FROM issues WHERE comicvine_id=?1", [cv], |r| {
                    r.get(0)
                })
                .optional()
            })
            .ok()
            .flatten();
        if let Some(found) = id.and_then(|id| super::issue_with_series(core, id)) {
            return Some(found);
        }
    }
    let (name, annual, _, ns) = wanted_parts(e);
    let key = naming::match_key(&name);
    let rows: Vec<(i64, String, Option<i64>)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT i.id, s.name, s.year FROM issues i JOIN series s ON s.id=i.series_id WHERE ABS(i.number_sort-?1)<0.0001 AND i.is_annual=?2")?;
            let v = st.query_map(params![ns, annual], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .ok()?;
    let mut fits: Vec<(i64, Option<i64>)> = rows
        .into_iter()
        .filter(|r| naming::match_key(&r.1) == key)
        .map(|r| (r.0, r.2))
        .collect();
    // The series that started in the entry's Volume year wins.
    fits.sort_by_key(|(_, y)| {
        if y.map(|y| y.to_string()).as_deref() == Some(e.volume.as_str()) {
            0
        } else {
            1
        }
    });
    fits.first()
        .and_then(|(id, _)| super::issue_with_series(core, *id))
}

/// Downloads one result of the last search for an entry.
pub fn download(core: &Core, entry_id: i64, index: usize) -> Result<String, String> {
    let (_, e) =
        cbl::entry(&core.db, entry_id).ok_or("That reading-list entry no longer exists")?;
    let r = results()
        .lock()
        .unwrap()
        .get(&entry_id)
        .and_then(|v| v.get(index).cloned())
        .ok_or("Search again: those results have expired")?;
    let target = watched_issue(core, &e);
    let (did, msg) = super::send_release(core, target.as_ref().map(|(i, s)| (i, s)), &r)?;
    cbl::set_entry_download(&core.db, entry_id, did);
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(series: &str, number: &str) -> Entry {
        Entry {
            id: 1,
            position: 1,
            series: series.into(),
            number: number.into(),
            volume: "2016".into(),
            year: "2017".into(),
            comicvine_issue_id: None,
            book_id: None,
            status: String::new(),
        }
    }

    fn rel(title: &str) -> Release {
        Release {
            title: title.into(),
            link: title.into(),
            size: 40_000_000,
            kind: "nzb".into(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_queries_and_reads_annuals() {
        let e = entry("Batman", "12");
        assert_eq!(
            queries(&e),
            vec!["Batman 12", "Batman 12 2017", "Batman 12 2016"]
        );
        let (name, annual, year, ns) = wanted_parts(&entry("Batman Annual", "2"));
        assert_eq!(
            (name.as_str(), annual, year, ns),
            ("Batman", true, Some(2017), 2.0)
        );
    }

    #[test]
    fn ranks_matching_releases_first() {
        let st = crate::settings::AppSettings::default();
        let e = entry("Batman", "12");
        let ranked = rank(
            &st,
            &e,
            vec![
                rel("Superman 012 (2017)"),
                rel("Batman 012 (2017) (Digital)"),
                rel("Batman 013 (2017)"),
            ],
        );
        assert_eq!(ranked[0].1.title, "Batman 012 (2017) (Digital)");
        assert!(ranked[0].0.is_some());
        assert!(ranked[1].0.is_none() && ranked[2].0.is_none());
    }
}
