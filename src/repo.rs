//! All library queries: lists with filters and pagination, shelves, search, progress,
//! collections and read lists. Everything goes through an `Access` filter for the viewing user.

use crate::auth::Access;
use crate::db::{bump_version, fts_query, now, Db, DbResult};
use crate::models::*;
use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

// ------------------------------------------------------------------ libraries

pub fn libraries(db: &Db) -> Vec<Library> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT {} FROM libraries ORDER BY name",
            Library::COLS
        ))?;
        let v = st
            .query_map([], Library::from_row)?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn library(db: &Db, id: i64) -> Option<Library> {
    db.with(|c| {
        c.query_row(
            &format!("SELECT {} FROM libraries WHERE id=?1", Library::COLS),
            [id],
            Library::from_row,
        )
        .optional()
    })
    .ok()
    .flatten()
}

pub fn create_library(
    db: &Db,
    name: &str,
    root: &str,
    settings: &LibrarySettings,
) -> Result<i64, String> {
    if name.trim().is_empty() {
        return Err("Give the library a name".into());
    }
    if !std::path::Path::new(root).is_dir() {
        return Err(format!("The folder \"{root}\" doesn't exist"));
    }
    let js = serde_json::to_string(settings).unwrap();
    let id = db
        .with(|c| {
            c.execute("INSERT INTO libraries(name,root_path,settings_json,created_at) VALUES(?1,?2,?3,?4)", params![name.trim(), root, js, now()])?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    bump_version();
    Ok(id)
}

pub fn update_library(db: &Db, lib: &Library) -> DbResult<()> {
    let js = serde_json::to_string(&lib.settings).unwrap();
    db.with(|c| {
        c.execute(
            "UPDATE libraries SET name=?2,root_path=?3,settings_json=?4 WHERE id=?1",
            params![lib.id, lib.name, lib.root_path, js],
        )
    })?;
    bump_version();
    Ok(())
}

/// Removes a library from the database only. Files on disk are never touched.
pub fn delete_library(db: &Db, id: i64) -> DbResult<()> {
    db.tx(|c| {
        c.execute("DELETE FROM search_fts WHERE entity='b' AND entity_id IN (SELECT id FROM books WHERE library_id=?1)", [id])?;
        c.execute("DELETE FROM search_fts WHERE entity='s' AND entity_id IN (SELECT id FROM series WHERE library_id=?1)", [id])?;
        c.execute("DELETE FROM books WHERE library_id=?1", [id])?;
        c.execute("DELETE FROM series WHERE library_id=?1 AND monitored=0", [id])?;
        c.execute("UPDATE series SET library_id=NULL, folder_path='' WHERE library_id=?1", [id])?;
        c.execute("DELETE FROM libraries WHERE id=?1", [id])?;
        Ok(())
    })?;
    bump_version();
    Ok(())
}

// ------------------------------------------------------------------ series and books

pub fn series(db: &Db, id: i64) -> DbResult<Option<Series>> {
    db.with(|c| {
        c.query_row(
            &format!("SELECT {} FROM series s WHERE s.id=?1", Series::COLS),
            [id],
            Series::from_row,
        )
        .optional()
    })
}

pub fn book(db: &Db, id: i64) -> Option<Book> {
    db.with(|c| {
        c.query_row(
            &format!("SELECT {} FROM books b WHERE b.id=?1", Book::COLS),
            [id],
            Book::from_row,
        )
        .optional()
    })
    .ok()
    .flatten()
}

pub fn books_in_series(db: &Db, series_id: i64) -> DbResult<Vec<Book>> {
    db.with(|c| {
        let mut st = c.prepare(&format!("SELECT {} FROM books b WHERE b.series_id=?1 AND b.deleted_at IS NULL ORDER BY b.is_annual, b.number_sort, b.file_name", Book::COLS))?;
        let v = st.query_map([series_id], Book::from_row)?.collect::<Result<_, _>>()?;
        Ok(v)
    })
}

/// The books of a series the user may see, in reading order. Admins get every book, as before.
pub fn visible_books_in_series(db: &Db, access: &Access, series_id: i64) -> DbResult<Vec<Book>> {
    let all = books_in_series(db, series_id)?;
    if access.is_admin {
        return Ok(all);
    }
    let ids: std::collections::HashSet<i64> = db.with(|c| {
        let mut st = c.prepare(&format!("SELECT b.id FROM books b JOIN series s ON s.id=b.series_id WHERE b.series_id=?1 AND {}", access.book_sql()))?;
        let v = st.query_map([series_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(v)
    })?;
    Ok(all.into_iter().filter(|b| ids.contains(&b.id)).collect())
}

/// True when the user may see the series (it passes their limits and rules).
pub fn series_visible(db: &Db, access: &Access, series_id: i64) -> bool {
    db.with(|c| {
        c.query_row(
            &format!(
                "SELECT COUNT(*) FROM series s WHERE s.id=?1 AND {}",
                access.series_sql()
            ),
            [series_id],
            |r| r.get::<_, i64>(0),
        )
    })
    .map(|n| n > 0)
    .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReadStatus {
    #[default]
    Any,
    Unread,
    InProgress,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SeriesSort {
    #[default]
    Name,
    RecentlyAdded,
    RecentlyUpdated,
    Year,
    BookCount,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeriesFilter {
    pub library_id: Option<i64>,
    pub query: String,
    pub publisher: String,
    pub genre: String,
    pub tag: String,
    pub author: String,
    pub language: String,
    pub age_rating_max: Option<i64>,
    pub read_status: ReadStatus,
    pub series_type: String,
    pub monitored_only: bool,
    pub collection_id: Option<i64>,
    pub include_missing: bool,
    pub sort: SeriesSort,
}

fn like(s: &str) -> String {
    format!("%{}%", s.trim())
}

pub fn list_series(
    db: &Db,
    access: &Access,
    f: &SeriesFilter,
    offset: i64,
    limit: i64,
) -> DbResult<(Vec<SeriesCard>, i64)> {
    let mut wh = vec![access.series_sql()];
    let mut p: Vec<SqlValue> = vec![SqlValue::Integer(access.user_id)];
    if !f.include_missing {
        wh.push("s.book_count > 0".into());
    }
    if let Some(l) = f.library_id {
        wh.push(format!("s.library_id = ?{}", p.len() + 1));
        p.push(l.into());
    }
    let q = fts_query(&f.query);
    if !q.is_empty() {
        let n = p.len() + 1;
        wh.push(format!(
            "(s.id IN (SELECT entity_id FROM search_fts WHERE search_fts MATCH ?{n} AND entity='s') OR s.id IN (SELECT b.series_id FROM books b WHERE b.id IN (SELECT entity_id FROM search_fts WHERE search_fts MATCH ?{n} AND entity='b')))"
        ));
        p.push(q.into());
    }
    if !f.publisher.is_empty() {
        wh.push(format!("s.publisher = ?{} COLLATE NOCASE", p.len() + 1));
        p.push(f.publisher.clone().into());
    }
    for (field, val) in [("s.genres", &f.genre), ("s.tags", &f.tag)] {
        if !val.is_empty() {
            wh.push(format!(
                "(', ' || {field} || ',') LIKE ?{} COLLATE NOCASE",
                p.len() + 1
            ));
            p.push(format!("%, {},%", val.trim()).into());
        }
    }
    if !f.author.is_empty() {
        let n = p.len() + 1;
        wh.push(format!("EXISTS (SELECT 1 FROM books ab WHERE ab.series_id=s.id AND (ab.writers LIKE ?{n} OR ab.artists LIKE ?{n}))"));
        p.push(like(&f.author).into());
    }
    if !f.language.is_empty() {
        wh.push(format!("s.language = ?{}", p.len() + 1));
        p.push(f.language.clone().into());
    }
    if let Some(a) = f.age_rating_max {
        wh.push(format!(
            "(s.age_rating IS NULL OR s.age_rating <= ?{})",
            p.len() + 1
        ));
        p.push(a.into());
    }
    if !f.series_type.is_empty() {
        wh.push(format!("s.series_type = ?{}", p.len() + 1));
        p.push(f.series_type.clone().into());
    }
    if f.monitored_only {
        wh.push("s.monitored = 1".into());
    }
    if let Some(cid) = f.collection_id {
        wh.push(format!(
            "s.id IN (SELECT series_id FROM collection_series WHERE collection_id = ?{})",
            p.len() + 1
        ));
        p.push(cid.into());
    }
    let read_expr = "(SELECT COUNT(*) FROM read_progress rp JOIN books rb ON rb.id=rp.book_id WHERE rb.series_id=s.id AND rb.deleted_at IS NULL AND rp.user_id=?1 AND rp.completed=1)";
    let started_expr = "(SELECT COUNT(*) FROM read_progress rp JOIN books rb ON rb.id=rp.book_id WHERE rb.series_id=s.id AND rp.user_id=?1 AND (rp.completed=1 OR rp.page>0))";
    match f.read_status {
        ReadStatus::Any => {}
        ReadStatus::Unread => wh.push(format!("{started_expr} = 0")),
        ReadStatus::Read => wh.push(format!("s.book_count > 0 AND {read_expr} >= s.book_count")),
        ReadStatus::InProgress => {
            wh.push(format!("{started_expr} > 0 AND {read_expr} < s.book_count"))
        }
    }
    let order = match f.sort {
        SeriesSort::Name => "s.sort_name COLLATE NOCASE, s.year",
        SeriesSort::RecentlyAdded => "s.created_at DESC, s.id DESC",
        SeriesSort::RecentlyUpdated => "s.updated_at DESC, s.id DESC",
        SeriesSort::Year => "s.year DESC NULLS LAST, s.sort_name COLLATE NOCASE",
        SeriesSort::BookCount => "s.book_count DESC, s.sort_name COLLATE NOCASE",
    };
    let where_sql = wh.join(" AND ");
    db.with(|c| {
        // ?1 (the user) is only referenced by read-status filters; keep numbering stable.
        let total: i64 = c.query_row(&format!("SELECT COUNT(*) FROM series s WHERE (?1 IS NOT NULL) AND {where_sql}"), params_from_iter(p.iter()), |r| r.get(0))?;
        let usual_cover = "COALESCE(s.cover_book_id, (SELECT b.id FROM books b WHERE b.series_id=s.id AND b.deleted_at IS NULL ORDER BY b.is_annual, b.number_sort, b.file_name LIMIT 1))";
        // With hide/allow rules the usual cover may be a hidden book: use the first book the
        // viewer can see instead (the usual cover when it is visible).
        let cover = if access.has_rules() {
            let rules = access.book_rules_sql("b", "s");
            format!(
                "COALESCE((SELECT b.id FROM books b WHERE b.id=s.cover_book_id AND b.deleted_at IS NULL AND {rules}), (SELECT b.id FROM books b WHERE b.series_id=s.id AND b.deleted_at IS NULL AND {rules} ORDER BY b.is_annual, b.number_sort, b.file_name LIMIT 1), {usual_cover})"
            )
        } else {
            usual_cover.to_string()
        };
        let sql = format!("SELECT {}, {read_expr} AS rc, {cover}, {usual_cover} FROM series s WHERE (?1 IS NOT NULL) AND {where_sql} ORDER BY {order} LIMIT {limit} OFFSET {offset}", Series::COLS);
        let mut st = c.prepare(&sql)?;
        let rows = st
            .query_map(params_from_iter(p.iter()), |r| {
                let cover_book: Option<i64> = r.get(28)?;
                let usual: Option<i64> = r.get(29)?;
                Ok(SeriesCard { series: Series::from_row(r)?, read_count: r.get(27)?, cover_book, cover_hidden: cover_book != usual })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((rows, total))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BookSort {
    #[default]
    Number,
    RecentlyAdded,
    Title,
    ReleaseDate,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BookFilter {
    pub series_id: Option<i64>,
    pub library_id: Option<i64>,
    pub readlist_id: Option<i64>,
    pub query: String,
    pub read_status: ReadStatus,
    pub format: String,
    pub sort: BookSort,
}

fn book_card(r: &rusqlite::Row) -> rusqlite::Result<BookCard> {
    let n = 30;
    let page: Option<i64> = r.get(n + 1)?;
    Ok(BookCard {
        book: Book::from_row(r)?,
        series_name: r.get(n)?,
        progress: page.map(|page| Progress {
            page,
            completed: r
                .get::<_, Option<bool>>(n + 2)
                .ok()
                .flatten()
                .unwrap_or(false),
            locator: r
                .get::<_, Option<String>>(n + 3)
                .ok()
                .flatten()
                .unwrap_or_default(),
            updated_at: r
                .get::<_, Option<String>>(n + 4)
                .ok()
                .flatten()
                .unwrap_or_default(),
        }),
    })
}

fn book_select() -> String {
    format!("SELECT {}, s.name, p.page, p.completed, p.locator, p.updated_at FROM books b JOIN series s ON s.id=b.series_id LEFT JOIN read_progress p ON p.book_id=b.id AND p.user_id=?1", Book::COLS)
}

pub fn list_books(
    db: &Db,
    access: &Access,
    f: &BookFilter,
    offset: i64,
    limit: i64,
) -> DbResult<(Vec<BookCard>, i64)> {
    let mut wh = vec![access.book_sql()];
    let mut p: Vec<SqlValue> = vec![SqlValue::Integer(access.user_id)];
    if let Some(s) = f.series_id {
        wh.push(format!("b.series_id = ?{}", p.len() + 1));
        p.push(s.into());
    }
    if let Some(l) = f.library_id {
        wh.push(format!("b.library_id = ?{}", p.len() + 1));
        p.push(l.into());
    }
    let mut join = String::new();
    if let Some(rl) = f.readlist_id {
        join = format!(
            " JOIN readlist_books rlb ON rlb.book_id=b.id AND rlb.readlist_id = ?{}",
            p.len() + 1
        );
        p.push(rl.into());
    }
    let q = fts_query(&f.query);
    if !q.is_empty() {
        wh.push(format!(
            "b.id IN (SELECT entity_id FROM search_fts WHERE search_fts MATCH ?{} AND entity='b')",
            p.len() + 1
        ));
        p.push(q.into());
    }
    if !f.format.is_empty() {
        wh.push(format!("b.format = ?{}", p.len() + 1));
        p.push(f.format.clone().into());
    }
    match f.read_status {
        ReadStatus::Any => {}
        ReadStatus::Unread => wh.push("(p.page IS NULL OR (p.page=0 AND p.completed=0))".into()),
        ReadStatus::InProgress => wh.push("(p.completed=0 AND p.page>0)".into()),
        ReadStatus::Read => wh.push("p.completed=1".into()),
    }
    let order = if f.readlist_id.is_some() {
        "rlb.position, b.id"
    } else {
        match f.sort {
            BookSort::Number => {
                "s.sort_name COLLATE NOCASE, b.is_annual, b.number_sort, b.file_name"
            }
            BookSort::RecentlyAdded => "b.created_at DESC, b.id DESC",
            BookSort::Title => "b.title COLLATE NOCASE, b.file_name",
            BookSort::ReleaseDate => "b.release_date DESC",
        }
    };
    let where_sql = wh.join(" AND ");
    let base = book_select().replace(
        "FROM books b JOIN series s ON s.id=b.series_id",
        &format!("FROM books b JOIN series s ON s.id=b.series_id{join}"),
    );
    db.with(|c| {
        let total: i64 = c.query_row(
            &format!("SELECT COUNT(*) FROM books b JOIN series s ON s.id=b.series_id{join} LEFT JOIN read_progress p ON p.book_id=b.id AND p.user_id=?1 WHERE {where_sql}"),
            params_from_iter(p.iter()),
            |r| r.get(0),
        )?;
        let mut st = c.prepare(&format!("{base} WHERE {where_sql} ORDER BY {order} LIMIT {limit} OFFSET {offset}"))?;
        let rows = st.query_map(params_from_iter(p.iter()), book_card)?.collect::<Result<Vec<_>, _>>()?;
        Ok((rows, total))
    })
}

pub fn book_card_by_id(db: &Db, access: &Access, id: i64) -> Option<BookCard> {
    db.with(|c| {
        c.query_row(
            &format!("{} WHERE b.id=?2 AND {}", book_select(), access.book_sql()),
            params![access.user_id, id],
            book_card,
        )
        .optional()
    })
    .ok()
    .flatten()
}

/// Books started but not finished, most recent first.
pub fn keep_reading(db: &Db, access: &Access, limit: i64) -> Vec<BookCard> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "{} WHERE {} AND p.completed=0 AND p.page>0 ORDER BY p.updated_at DESC LIMIT {limit}",
            book_select(),
            access.book_sql()
        ))?;
        let v = st
            .query_map([access.user_id], book_card)?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

/// The next unread book of each series the user has been reading (and isn't mid-way through).
pub fn on_deck(db: &Db, access: &Access, limit: i64) -> Vec<BookCard> {
    let sql = format!(
        "{} JOIN (SELECT b2.series_id AS sid, MAX(p2.updated_at) AS last FROM read_progress p2 JOIN books b2 ON b2.id=p2.book_id WHERE p2.user_id=?1 AND p2.completed=1 GROUP BY b2.series_id) r ON r.sid=b.series_id
         WHERE {} AND b.id = (SELECT b3.id FROM books b3 LEFT JOIN read_progress p3 ON p3.book_id=b3.id AND p3.user_id=?1 WHERE b3.series_id=b.series_id AND b3.deleted_at IS NULL AND COALESCE(p3.completed,0)=0 ORDER BY b3.is_annual, b3.number_sort, b3.file_name LIMIT 1)
         AND NOT EXISTS (SELECT 1 FROM read_progress p4 JOIN books b4 ON b4.id=p4.book_id WHERE b4.series_id=b.series_id AND p4.user_id=?1 AND p4.completed=0 AND p4.page>0)
         ORDER BY r.last DESC LIMIT {limit}",
        book_select(),
        access.book_sql()
    );
    db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let v = st
            .query_map([access.user_id], book_card)?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn recently_added_books(db: &Db, access: &Access, limit: i64) -> Vec<BookCard> {
    list_books(
        db,
        access,
        &BookFilter {
            sort: BookSort::RecentlyAdded,
            ..Default::default()
        },
        0,
        limit,
    )
    .map(|x| x.0)
    .unwrap_or_default()
}

pub fn recently_added_series(db: &Db, access: &Access, limit: i64) -> Vec<SeriesCard> {
    list_series(
        db,
        access,
        &SeriesFilter {
            sort: SeriesSort::RecentlyAdded,
            ..Default::default()
        },
        0,
        limit,
    )
    .map(|x| x.0)
    .unwrap_or_default()
}

/// The book to open next in a series: in-progress first, then the first unread.
pub fn next_book_in_series(db: &Db, access: &Access, series_id: i64) -> Option<BookCard> {
    let (books, _) = list_books(
        db,
        access,
        &BookFilter {
            series_id: Some(series_id),
            ..Default::default()
        },
        0,
        100000,
    )
    .ok()?;
    books
        .iter()
        .find(|b| {
            b.progress
                .as_ref()
                .map(|p| !p.completed && p.page > 0)
                .unwrap_or(false)
        })
        .or_else(|| {
            books
                .iter()
                .find(|b| !b.progress.as_ref().map(|p| p.completed).unwrap_or(false))
        })
        .or(books.first())
        .cloned()
}

/// Neighbouring books in the same series (for "next book" in the reader).
pub fn adjacent_book(db: &Db, access: &Access, book: &Book, forward: bool) -> Option<Book> {
    let (books, _) = list_books(
        db,
        access,
        &BookFilter {
            series_id: Some(book.series_id),
            ..Default::default()
        },
        0,
        100000,
    )
    .ok()?;
    let i = books.iter().position(|b| b.book.id == book.id)?;
    let j = if forward { i + 1 } else { i.checked_sub(1)? };
    books.get(j).map(|b| b.book.clone())
}

// ------------------------------------------------------------------ progress

pub fn progress(db: &Db, user_id: i64, book_id: i64) -> Option<Progress> {
    db.with(|c| {
        c.query_row("SELECT page,completed,locator,updated_at FROM read_progress WHERE user_id=?1 AND book_id=?2", [user_id, book_id], |r| {
            Ok(Progress { page: r.get(0)?, completed: r.get(1)?, locator: r.get(2)?, updated_at: r.get(3)? })
        })
        .optional()
    })
    .ok()
    .flatten()
}

pub fn set_progress(
    db: &Db,
    user_id: i64,
    book_id: i64,
    page: i64,
    completed: bool,
    locator: &str,
    device: &str,
) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO read_progress(user_id,book_id,page,completed,locator,device,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(user_id,book_id) DO UPDATE SET page=excluded.page, completed=excluded.completed, locator=excluded.locator, device=excluded.device, updated_at=excluded.updated_at",
            params![user_id, book_id, page.max(0), completed, locator, device, now()],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn clear_progress(db: &Db, user_id: i64, book_id: i64) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "DELETE FROM read_progress WHERE user_id=?1 AND book_id=?2",
            [user_id, book_id],
        )
    })?;
    bump_version();
    Ok(())
}

/// Marks every book of a series that the user may see as read or unread.
pub fn mark_series(db: &Db, access: &Access, series_id: i64, read: bool) -> DbResult<()> {
    let user_id = access.user_id;
    let books = visible_books_in_series(db, access, series_id)?;
    db.tx(|c| {
        for b in &books {
            if read {
                c.execute(
                    "INSERT INTO read_progress(user_id,book_id,page,completed,updated_at) VALUES(?1,?2,?3,1,?4) ON CONFLICT(user_id,book_id) DO UPDATE SET completed=1, page=excluded.page, updated_at=excluded.updated_at",
                    params![user_id, b.id, (b.page_count - 1).max(0), now()],
                )?;
            } else {
                c.execute("DELETE FROM read_progress WHERE user_id=?1 AND book_id=?2", [user_id, b.id])?;
            }
        }
        Ok(())
    })?;
    bump_version();
    Ok(())
}

// ------------------------------------------------------------------ facets for filter menus

#[derive(Clone, Debug, Default)]
pub struct Facets {
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub languages: Vec<String>,
    pub authors: Vec<String>,
}

pub fn facets(db: &Db, access: &Access) -> Facets {
    let acc = access.series_sql();
    let collect = |sql: &str| -> Vec<String> {
        db.with(|c| {
            let mut st = c.prepare(sql)?;
            let v: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
    };
    let split_unique = |rows: Vec<String>| {
        let mut set = std::collections::BTreeSet::new();
        for r in rows {
            for x in split_list(&r) {
                set.insert(x);
            }
        }
        set.into_iter().collect::<Vec<_>>()
    };
    Facets {
        publishers: collect(&format!("SELECT DISTINCT s.publisher FROM series s WHERE {acc} AND s.publisher<>'' ORDER BY 1 COLLATE NOCASE")),
        genres: split_unique(collect(&format!("SELECT DISTINCT s.genres FROM series s WHERE {acc} AND s.genres<>''"))),
        tags: split_unique(collect(&format!("SELECT DISTINCT s.tags FROM series s WHERE {acc} AND s.tags<>''"))),
        languages: collect(&format!("SELECT DISTINCT s.language FROM series s WHERE {acc} AND s.language<>'' ORDER BY 1")),
        authors: split_unique(collect(&format!("SELECT DISTINCT b.writers FROM books b JOIN series s ON s.id=b.series_id WHERE {} AND b.writers<>'' LIMIT 5000", access.book_sql()))),
    }
}

// ------------------------------------------------------------------ full-text index

fn index_series_c(c: &Connection, id: i64) -> DbResult<()> {
    c.execute(
        "DELETE FROM search_fts WHERE entity='s' AND entity_id=?1",
        [id],
    )?;
    c.execute(
        "INSERT INTO search_fts(entity,entity_id,title,body) SELECT 's', id, name, publisher || ' ' || COALESCE(year,'') || ' ' || genres || ' ' || tags || ' ' || summary || ' ' || labels FROM series WHERE id=?1",
        [id],
    )?;
    Ok(())
}

fn index_book_c(c: &Connection, id: i64) -> DbResult<()> {
    c.execute(
        "DELETE FROM search_fts WHERE entity='b' AND entity_id=?1",
        [id],
    )?;
    c.execute(
        "INSERT INTO search_fts(entity,entity_id,title,body) SELECT 'b', b.id, s.name || ' ' || b.number || ' ' || b.title, b.writers || ' ' || b.artists || ' ' || b.summary || ' ' || b.tags || ' ' || b.genres || ' ' || b.isbn || ' ' || b.story_arc || ' ' || b.characters || ' ' || b.file_name FROM books b JOIN series s ON s.id=b.series_id WHERE b.id=?1 AND b.deleted_at IS NULL",
        [id],
    )?;
    Ok(())
}

pub fn index_series(db: &Db, id: i64) -> DbResult<()> {
    db.with(|c| index_series_c(c, id))
}

pub fn index_book(db: &Db, id: i64) -> DbResult<()> {
    db.with(|c| index_book_c(c, id))
}

pub fn index_book_conn(c: &Connection, id: i64) -> DbResult<()> {
    index_book_c(c, id)
}

pub fn index_series_conn(c: &Connection, id: i64) -> DbResult<()> {
    index_series_c(c, id)
}

pub fn rebuild_index(db: &Db) -> DbResult<()> {
    db.tx(|c| {
        c.execute("DELETE FROM search_fts", [])?;
        c.execute("INSERT INTO search_fts(entity,entity_id,title,body) SELECT 's', id, name, publisher || ' ' || COALESCE(year,'') || ' ' || genres || ' ' || tags || ' ' || summary || ' ' || labels FROM series", [])?;
        c.execute("INSERT INTO search_fts(entity,entity_id,title,body) SELECT 'b', b.id, s.name || ' ' || b.number || ' ' || b.title, b.writers || ' ' || b.artists || ' ' || b.summary || ' ' || b.tags || ' ' || b.genres || ' ' || b.isbn || ' ' || b.story_arc || ' ' || b.characters || ' ' || b.file_name FROM books b JOIN series s ON s.id=b.series_id WHERE b.deleted_at IS NULL", [])?;
        Ok(())
    })
}

// ------------------------------------------------------------------ collections

pub fn collections(db: &Db) -> Vec<Collection> {
    db.with(|c| {
        let mut st = c.prepare("SELECT c.id,c.name,c.ordered,(SELECT COUNT(*) FROM collection_series cs WHERE cs.collection_id=c.id) FROM collections c ORDER BY c.name COLLATE NOCASE")?;
        let v = st.query_map([], |r| Ok(Collection { id: r.get(0)?, name: r.get(1)?, ordered: r.get(2)?, series_count: r.get(3)? }))?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

/// Collections the user can see, each counting only the series they can see.
/// A collection with nothing visible in it is left out.
pub fn collections_for(db: &Db, access: &Access) -> Vec<Collection> {
    if access.is_admin {
        return collections(db);
    }
    let sql = format!(
        "SELECT col.id,col.name,col.ordered,(SELECT COUNT(*) FROM collection_series cs JOIN series s ON s.id=cs.series_id WHERE cs.collection_id=col.id AND {}) FROM collections col WHERE {} ORDER BY col.name COLLATE NOCASE",
        access.series_sql(),
        access.collection_sql()
    );
    db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let v = st
            .query_map([], |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    ordered: r.get(2)?,
                    series_count: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn create_collection(db: &Db, name: &str) -> Result<i64, String> {
    if name.trim().is_empty() {
        return Err("Give the collection a name".into());
    }
    let id = db
        .with(|c| {
            c.execute(
                "INSERT INTO collections(name,created_at) VALUES(?1,?2)",
                params![name.trim(), now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "A collection with that name already exists".to_string()
            } else {
                e.to_string()
            }
        })?;
    bump_version();
    Ok(id)
}

pub fn add_to_collection(db: &Db, collection_id: i64, series_id: i64) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT OR IGNORE INTO collection_series(collection_id,series_id,position) VALUES(?1,?2,(SELECT COALESCE(MAX(position),0)+1 FROM collection_series WHERE collection_id=?1))",
            [collection_id, series_id],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn remove_from_collection(db: &Db, collection_id: i64, series_id: i64) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "DELETE FROM collection_series WHERE collection_id=?1 AND series_id=?2",
            [collection_id, series_id],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn delete_collection(db: &Db, id: i64) -> DbResult<()> {
    db.with(|c| c.execute("DELETE FROM collections WHERE id=?1", [id]))?;
    bump_version();
    Ok(())
}

pub fn rename_collection(db: &Db, id: i64, name: &str) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE collections SET name=?2 WHERE id=?1",
            params![id, name.trim()],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn collections_of_series(db: &Db, series_id: i64) -> Vec<i64> {
    db.with(|c| {
        let mut st = c.prepare("SELECT collection_id FROM collection_series WHERE series_id=?1")?;
        let v = st
            .query_map([series_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

// ------------------------------------------------------------------ read lists

pub fn readlists(db: &Db) -> Vec<ReadList> {
    db.with(|c| {
        let mut st = c.prepare("SELECT r.id,r.name,r.summary,(SELECT COUNT(*) FROM readlist_books rb WHERE rb.readlist_id=r.id),(SELECT COUNT(*) FROM readlist_entries re WHERE re.readlist_id=r.id) FROM readlists r ORDER BY r.name COLLATE NOCASE")?;
        let v = st.query_map([], |r| Ok(ReadList { id: r.get(0)?, name: r.get(1)?, summary: r.get(2)?, book_count: r.get(3)?, entry_count: r.get(4)? }))?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

/// Read lists the user can see, each counting only the books they can see.
/// A read list with nothing visible in it is left out.
pub fn readlists_for(db: &Db, access: &Access) -> Vec<ReadList> {
    if access.is_admin {
        return readlists(db);
    }
    let hidden: Vec<String> = access
        .hide
        .iter()
        .filter(|r| r.field == crate::groups::RuleField::ReadList)
        .map(|r| r.value.parse::<i64>().unwrap_or(-1).to_string())
        .collect();
    let not_hidden = if hidden.is_empty() {
        String::new()
    } else {
        format!(" AND rl.id NOT IN ({})", hidden.join(","))
    };
    let sql = format!(
        "SELECT rl.id,rl.name,rl.summary,(SELECT COUNT(*) FROM readlist_books rb JOIN books b ON b.id=rb.book_id JOIN series s ON s.id=b.series_id WHERE rb.readlist_id=rl.id AND {}),(SELECT COUNT(*) FROM readlist_entries re WHERE re.readlist_id=rl.id) FROM readlists rl WHERE {}{not_hidden} ORDER BY rl.name COLLATE NOCASE",
        access.book_sql(),
        access.readlist_sql()
    );
    db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let v = st
            .query_map([], |r| {
                Ok(ReadList {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    summary: r.get(2)?,
                    book_count: r.get(3)?,
                    entry_count: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn create_readlist(db: &Db, name: &str, summary: &str) -> Result<i64, String> {
    if name.trim().is_empty() {
        return Err("Give the read list a name".into());
    }
    let id = db
        .with(|c| {
            c.execute(
                "INSERT INTO readlists(name,summary,created_at) VALUES(?1,?2,?3)",
                params![name.trim(), summary, now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "A read list with that name already exists".to_string()
            } else {
                e.to_string()
            }
        })?;
    bump_version();
    Ok(id)
}

pub fn add_to_readlist(db: &Db, readlist_id: i64, book_id: i64) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT OR IGNORE INTO readlist_books(readlist_id,book_id,position) VALUES(?1,?2,(SELECT COALESCE(MAX(position),0)+1 FROM readlist_books WHERE readlist_id=?1))",
            [readlist_id, book_id],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn remove_from_readlist(db: &Db, readlist_id: i64, book_id: i64) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "DELETE FROM readlist_books WHERE readlist_id=?1 AND book_id=?2",
            [readlist_id, book_id],
        )?;
        // An imported list drops the entry too, so the book doesn't link straight back in.
        c.execute(
            "DELETE FROM readlist_entries WHERE readlist_id=?1 AND book_id=?2",
            [readlist_id, book_id],
        )
    })?;
    bump_version();
    Ok(())
}

/// Moves a book one place up or down in a read list.
pub fn move_in_readlist(db: &Db, readlist_id: i64, book_id: i64, up: bool) -> DbResult<()> {
    db.tx(|c| {
        let ids: Vec<i64> = {
            let mut st = c.prepare("SELECT book_id FROM readlist_books WHERE readlist_id=?1 ORDER BY position, book_id")?;
            let v = st.query_map([readlist_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            v
        };
        let mut ids = ids;
        if let Some(i) = ids.iter().position(|x| *x == book_id) {
            let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < ids.len()) };
            if let Some(j) = j {
                ids.swap(i, j);
            }
        }
        for (pos, id) in ids.iter().enumerate() {
            c.execute("UPDATE readlist_books SET position=?3 WHERE readlist_id=?1 AND book_id=?2", params![readlist_id, id, pos as i64])?;
        }
        Ok(())
    })?;
    bump_version();
    Ok(())
}

pub fn delete_readlist(db: &Db, id: i64) -> DbResult<()> {
    db.with(|c| c.execute("DELETE FROM readlists WHERE id=?1", [id]))?;
    bump_version();
    Ok(())
}

pub fn readlist_book_ids(db: &Db, id: i64) -> Vec<i64> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT book_id FROM readlist_books WHERE readlist_id=?1 ORDER BY position, book_id",
        )?;
        let v = st
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

// ------------------------------------------------------------------ downloader-side reads

pub fn issues_for_series(db: &Db, series_id: i64) -> Vec<Issue> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT {} FROM issues i WHERE i.series_id=?1 ORDER BY i.is_annual, i.number_sort",
            Issue::COLS
        ))?;
        let v = st
            .query_map([series_id], Issue::from_row)?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn issues_with_status(db: &Db, status: &str, limit: i64) -> Vec<(Issue, String)> {
    db.with(|c| {
        let mut st = c.prepare(&format!("SELECT {}, s.name FROM issues i JOIN series s ON s.id=i.series_id WHERE i.status=?1 ORDER BY i.store_date DESC, s.sort_name LIMIT {limit}", Issue::COLS))?;
        let v = st.query_map([status], |r| Ok((Issue::from_row(r)?, r.get(11)?)))?.collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn set_issue_status(db: &Db, issue_id: i64, status: &str) -> DbResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE issues SET status=?2, updated_at=?3 WHERE id=?1",
            params![issue_id, status, now()],
        )
    })?;
    bump_version();
    Ok(())
}

pub fn add_history(
    db: &Db,
    event: &str,
    series_id: Option<i64>,
    issue_id: Option<i64>,
    message: &str,
) {
    let _ = db.with(|c| {
        c.execute(
            "INSERT INTO history(at,event,series_id,issue_id,message) VALUES(?1,?2,?3,?4,?5)",
            params![now(), event, series_id, issue_id, message],
        )
    });
    bump_version();
}

#[derive(Clone, Debug)]
pub struct HistoryRow {
    pub at: String,
    pub event: String,
    pub message: String,
}

pub fn history(db: &Db, limit: i64) -> Vec<HistoryRow> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT at,event,message FROM history ORDER BY id DESC LIMIT {limit}"
        ))?;
        let v = st
            .query_map([], |r| {
                Ok(HistoryRow {
                    at: r.get(0)?,
                    event: r.get(1)?,
                    message: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub libraries: i64,
    pub series: i64,
    pub books: i64,
    pub pages: i64,
    pub bytes: i64,
    pub watched: i64,
    pub wanted: i64,
}

pub fn stats(db: &Db) -> Stats {
    db.with(|c| {
        Ok(Stats {
            libraries: c.query_row("SELECT COUNT(*) FROM libraries", [], |r| r.get(0))?,
            series: c.query_row("SELECT COUNT(*) FROM series WHERE book_count>0", [], |r| {
                r.get(0)
            })?,
            books: c.query_row(
                "SELECT COUNT(*) FROM books WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?,
            pages: c.query_row(
                "SELECT COALESCE(SUM(page_count),0) FROM books WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?,
            bytes: c.query_row(
                "SELECT COALESCE(SUM(size),0) FROM books WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?,
            watched: c.query_row("SELECT COUNT(*) FROM series WHERE monitored=1", [], |r| {
                r.get(0)
            })?,
            wanted: c.query_row(
                "SELECT COUNT(*) FROM issues WHERE status='Wanted'",
                [],
                |r| r.get(0),
            )?,
        })
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod perf_tests {
    use super::*;

    /// 50,000 books in 2,500 series: list, filter, search and shelf queries must stay fast.
    #[test]
    fn large_library_queries_stay_fast() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let uid = crate::auth::create_user(&db, "u", "secret123", true).unwrap();
        db.tx(|c| {
            c.execute("INSERT INTO libraries(id,name,root_path,created_at) VALUES(1,'L','/x',?1)", [now()])?;
            for s in 0..2500i64 {
                c.execute(
                    "INSERT INTO series(id,library_id,folder_path,name,sort_name,publisher,genres,book_count,created_at,updated_at) VALUES(?1,1,?2,?3,?3,?4,?5,20,?6,?6)",
                    params![s + 1, format!("/x/{s}"), format!("Series {s}"), format!("Pub {}", s % 40), if s % 3 == 0 { "Action, Drama" } else { "Comedy" }, now()],
                )?;
                for b in 0..20i64 {
                    let id = s * 20 + b + 1;
                    c.execute(
                        "INSERT INTO books(id,series_id,library_id,path,file_name,format,number,number_sort,writers,created_at,updated_at) VALUES(?1,?2,1,?3,?4,'cbz',?5,?6,?7,?8,?8)",
                        params![id, s + 1, format!("/x/{s}/{b}.cbz"), format!("{b}.cbz"), b.to_string(), b as f64, format!("Writer {}", s % 300), now()],
                    )?;
                    // Every 10th series: two books finished; every 20th also has the third half-read.
                    if s % 10 == 0 && (b < 2 || (b == 2 && s % 20 == 0)) {
                        c.execute("INSERT INTO read_progress(user_id,book_id,page,completed,updated_at) VALUES(?1,?2,?3,?4,?5)", params![uid, id, 5, b < 2, now()])?;
                    }
                }
            }
            Ok(())
        })
        .unwrap();
        rebuild_index(&db).unwrap();
        let access = crate::auth::Access {
            user_id: uid,
            is_admin: true,
            ..Default::default()
        };
        let time = |label: &str, f: &dyn Fn()| {
            let t = std::time::Instant::now();
            f();
            let ms = t.elapsed().as_millis();
            println!("{label}: {ms} ms");
            assert!(ms < 2500, "{label} took {ms} ms");
        };
        time("series page", &|| {
            assert_eq!(
                list_series(&db, &access, &SeriesFilter::default(), 1200, 120)
                    .unwrap()
                    .1,
                2500
            )
        });
        time("filtered series", &|| {
            assert!(
                list_series(
                    &db,
                    &access,
                    &SeriesFilter {
                        genre: "Drama".into(),
                        publisher: "Pub 3".into(),
                        read_status: ReadStatus::Unread,
                        ..Default::default()
                    },
                    0,
                    120
                )
                .unwrap()
                .1 > 0
            )
        });
        time("full-text search", &|| {
            assert!(
                list_series(
                    &db,
                    &access,
                    &SeriesFilter {
                        query: "writer 42".into(),
                        ..Default::default()
                    },
                    0,
                    120
                )
                .unwrap()
                .1 > 0
            )
        });
        time("books page", &|| {
            assert_eq!(
                list_books(
                    &db,
                    &access,
                    &BookFilter {
                        sort: BookSort::RecentlyAdded,
                        ..Default::default()
                    },
                    25000,
                    120
                )
                .unwrap()
                .1,
                50000
            )
        });
        time("keep reading", &|| {
            assert_eq!(keep_reading(&db, &access, 20).len(), 20)
        });
        time("on deck", &|| {
            assert_eq!(on_deck(&db, &access, 20).len(), 20)
        });
        time("facets", &|| {
            assert_eq!(facets(&db, &access).publishers.len(), 40)
        });

        // The same pages for a user with hide and allow rules (the slowest kind: book-level checks).
        use crate::groups::{Rule, RuleEffect, RuleField};
        let kid = crate::auth::Access {
            user_id: uid,
            hide: vec![
                Rule::new(RuleEffect::Hide, RuleField::Genre, "drama"),
                Rule::new(RuleEffect::Hide, RuleField::Author, "Writer 7"),
                Rule::new(RuleEffect::Hide, RuleField::Format, "pdf"),
            ],
            allow: (0..20)
                .map(|p| Rule::new(RuleEffect::Allow, RuleField::Publisher, &format!("Pub {p}")))
                .collect(),
            ..Default::default()
        };
        time("series page with rules", &|| {
            assert!(
                list_series(&db, &kid, &SeriesFilter::default(), 600, 120)
                    .unwrap()
                    .1
                    > 600
            )
        });
        time("filtered series with rules", &|| {
            assert!(
                list_series(
                    &db,
                    &kid,
                    &SeriesFilter {
                        genre: "Comedy".into(),
                        read_status: ReadStatus::Unread,
                        ..Default::default()
                    },
                    0,
                    120
                )
                .unwrap()
                .1 > 0
            )
        });
        time("books page with rules", &|| {
            assert!(
                list_books(
                    &db,
                    &kid,
                    &BookFilter {
                        sort: BookSort::RecentlyAdded,
                        ..Default::default()
                    },
                    10000,
                    120
                )
                .unwrap()
                .1 > 10000
            )
        });
        time("keep reading with rules", &|| {
            assert!(keep_reading(&db, &kid, 20).len() <= 20)
        });
        time("on deck with rules", &|| {
            assert!(on_deck(&db, &kid, 20).len() <= 20)
        });
        time("facets with rules", &|| {
            assert_eq!(facets(&db, &kid).publishers.len(), 20)
        });
    }
}

pub fn human_size(bytes: i64) -> String {
    let b = bytes as f64;
    if b >= 1e12 {
        format!("{:.1} TB", b / 1e12)
    } else if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} B")
    }
}
