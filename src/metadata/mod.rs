//! Metadata: ComicInfo.xml, series.json, ComicRack reading lists, and online lookups.

pub mod cbl;
pub mod comicinfo;
pub mod comicvine;
pub mod gcd;
pub mod seriesjson;

use crate::db::{now, Db, DbResult};
use crate::models::{Book, Series};
use rusqlite::params;

/// Book fields that can be edited by hand or filled from metadata sources.
pub fn save_book_metadata(db: &Db, b: &Book) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE books SET number=?2,number_sort=?3,title=?4,summary=?5,release_date=?6,writers=?7,artists=?8,publisher=?9,genres=?10,tags=?11,age_rating=?12,isbn=?13,comicvine_id=?14,story_arc=?15,is_annual=?16,locked=?17,updated_at=?18,characters=?19 WHERE id=?1",
            params![b.id, b.number, crate::naming::number_sort(&b.number), b.title, b.summary, b.release_date, b.writers, b.artists, b.publisher, b.genres, b.tags, b.age_rating, b.isbn, b.comicvine_id, b.story_arc, b.is_annual, b.locked, now(), b.characters],
        )?;
        Ok(())
    })?;
    crate::repo::index_book(db, b.id)?;
    crate::db::bump_version();
    Ok(())
}

pub fn save_series_metadata(db: &Db, s: &Series) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE series SET name=?2,sort_name=?3,year=?4,volume=?5,publisher=?6,status=?7,summary=?8,age_rating=?9,language=?10,reading_direction=?11,genres=?12,tags=?13,labels=?14,total_issues=?15,cover_book_id=?16,comicvine_id=?17,gcd_id=?18,monitored=?19,paused=?20,series_type=?21,locked=?22,updated_at=?23 WHERE id=?1",
            params![s.id, s.name, if s.sort_name.is_empty() { crate::naming::sort_name(&s.name) } else { s.sort_name.clone() }, s.year, s.volume, s.publisher, s.status, s.summary, s.age_rating, s.language, s.reading_direction, s.genres, s.tags, s.labels, s.total_issues, s.cover_book_id, s.comicvine_id, s.gcd_id, s.monitored, s.paused, s.series_type, s.locked, now()],
        )?;
        Ok(())
    })?;
    crate::repo::index_series(db, s.id)?;
    crate::db::bump_version();
    Ok(())
}

/// Rolls book metadata up into the series: publisher, year, age rating, genres, tags and summary
/// come from the books when the series itself is empty (or always, when `overwrite`).
pub fn roll_up_series(db: &Db, series_id: i64, overwrite: bool) -> DbResult<()> {
    let Some(mut s) = crate::repo::series(db, series_id)? else {
        return Ok(());
    };
    if s.locked && !overwrite {
        return Ok(());
    }
    let books = crate::repo::books_in_series(db, series_id)?;
    if books.is_empty() {
        return Ok(());
    }
    let first = &books[0];
    let pick = |cur: &String, new: &str| {
        if cur.is_empty() || overwrite {
            new.to_string()
        } else {
            cur.clone()
        }
    };
    let most_common = |f: &dyn Fn(&Book) -> String| -> String {
        let mut counts: std::collections::HashMap<String, usize> = Default::default();
        for b in &books {
            let v = f(b);
            if !v.is_empty() {
                *counts.entry(v).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .max_by_key(|x| x.1)
            .map(|x| x.0)
            .unwrap_or_default()
    };
    s.publisher = pick(&s.publisher, &most_common(&|b| b.publisher.clone()));
    if s.year.is_none() || overwrite {
        s.year = books
            .iter()
            .filter_map(|b| b.release_date.get(..4).and_then(|y| y.parse().ok()))
            .min()
            .or(s.year);
    }
    if s.summary.is_empty() || overwrite {
        if !first.summary.is_empty() {
            s.summary = first.summary.clone();
        }
    }
    if s.age_rating.is_none() || overwrite {
        s.age_rating = books
            .iter()
            .filter_map(|b| b.age_rating)
            .max()
            .or(s.age_rating);
    }
    let union = |f: &dyn Fn(&Book) -> String| {
        let mut v: Vec<String> = Vec::new();
        for b in &books {
            for x in crate::models::split_list(&f(b)) {
                if !v.iter().any(|y| y.eq_ignore_ascii_case(&x)) {
                    v.push(x);
                }
            }
        }
        crate::models::join_list(&v)
    };
    s.genres = pick(&s.genres, &union(&|b| b.genres.clone()));
    s.tags = pick(&s.tags, &union(&|b| b.tags.clone()));
    save_series_metadata(db, &s)
}
