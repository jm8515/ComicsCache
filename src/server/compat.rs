//! A Komga-style `/api/v1` subset so existing reader apps and the Mihon (Tachiyomi) Komga
//! extension can browse and read a ComicCollect library. Ids are strings and page numbers start at 1.

use super::api::{page_reply, thumb_reply, visible_book, visible_series};
use super::{Handled, Reply, Req};
use crate::models::*;
use crate::repo::{self, BookFilter, SeriesFilter, SeriesSort};
use serde_json::{json, Value};

fn ts(s: &str) -> String {
    if s.is_empty() {
        "1970-01-01T00:00:00Z".into()
    } else {
        s.to_string()
    }
}

fn authors(writers: &str, artists: &str) -> Vec<Value> {
    let mut v: Vec<Value> = split_list(writers).into_iter().map(|n| json!({"name": n, "role": "writer"})).collect();
    v.extend(split_list(artists).into_iter().map(|n| json!({"name": n, "role": "penciller"})));
    v
}

pub fn series_dto(c: &SeriesCard) -> Value {
    let s = &c.series;
    let dir = match s.reading_direction.as_str() {
        "rtl" => "RIGHT_TO_LEFT",
        "webtoon" => "WEBTOON",
        "ltr" => "LEFT_TO_RIGHT",
        _ => "",
    };
    json!({
        "id": s.id.to_string(),
        "libraryId": s.library_id.unwrap_or(0).to_string(),
        "name": s.name,
        "url": s.folder_path,
        "created": ts(""),
        "lastModified": ts(""),
        "fileLastModified": ts(""),
        "booksCount": s.book_count,
        "booksReadCount": c.read_count,
        "booksUnreadCount": (s.book_count - c.read_count).max(0),
        "booksInProgressCount": 0,
        "metadata": {
            "status": if s.status.to_lowercase().contains("end") { "ENDED" } else { "ONGOING" }, "statusLock": false,
            "title": s.name, "titleLock": false, "titleSort": s.sort_name, "titleSortLock": false,
            "summary": s.summary, "summaryLock": false, "readingDirection": dir, "readingDirectionLock": false,
            "publisher": s.publisher, "publisherLock": false, "ageRating": s.age_rating, "ageRatingLock": false,
            "language": s.language, "languageLock": false, "genres": split_list(&s.genres), "genresLock": false,
            "tags": split_list(&s.tags), "tagsLock": false, "totalBookCount": s.total_issues, "totalBookCountLock": false,
            "sharingLabels": split_list(&s.labels), "sharingLabelsLock": false, "links": [], "linksLock": false,
            "alternateTitles": [], "alternateTitlesLock": false, "created": ts(""), "lastModified": ts("")
        },
        "booksMetadata": {"authors": [], "tags": [], "releaseDate": Value::Null, "summary": "", "summaryNumber": "", "created": ts(""), "lastModified": ts("")},
        "deleted": false,
        "oneshot": s.series_type == "oneshot"
    })
}

pub fn book_dto(c: &BookCard, index: usize) -> Value {
    let b = &c.book;
    let media_type = match b.format.as_str() {
        "cbr" => "application/x-rar-compressed; version=4",
        "pdf" => "application/pdf",
        "epub" => "application/epub+zip",
        _ => "application/zip",
    };
    let profile = match b.format.as_str() {
        "pdf" => "PDF",
        "epub" if b.is_text => "EPUB",
        _ => "DIVINA",
    };
    let name = if b.title.is_empty() { b.file_name.rsplit_once('.').map(|x| x.0).unwrap_or(&b.file_name).to_string() } else { b.title.clone() };
    json!({
        "id": b.id.to_string(),
        "seriesId": b.series_id.to_string(),
        "seriesTitle": c.series_name,
        "libraryId": b.library_id.to_string(),
        "name": name,
        "url": b.path,
        "number": index + 1,
        "created": ts(""),
        "lastModified": ts(""),
        "fileLastModified": ts(""),
        "sizeBytes": b.size,
        "size": repo::human_size(b.size),
        "media": {"status": "READY", "mediaType": media_type, "pagesCount": b.page_count, "comment": "", "epubDivinaCompatible": false, "epubIsKepub": false, "mediaProfile": profile},
        "metadata": {
            "title": name, "titleLock": false, "summary": b.summary, "summaryLock": false,
            "number": b.number, "numberLock": false, "numberSort": b.number_sort, "numberSortLock": false,
            "releaseDate": if b.release_date.is_empty() { Value::Null } else { json!(b.release_date) }, "releaseDateLock": false,
            "authors": authors(&b.writers, &b.artists), "authorsLock": false, "tags": split_list(&b.tags), "tagsLock": false,
            "isbn": b.isbn, "isbnLock": false, "links": [], "linksLock": false, "created": ts(""), "lastModified": ts("")
        },
        "readProgress": c.progress.as_ref().map(|p| json!({"page": p.page + 1, "completed": p.completed, "readDate": ts(&p.updated_at), "created": ts(&p.updated_at), "lastModified": ts(&p.updated_at), "deviceId": "", "deviceName": ""})),
        "deleted": false,
        "fileHash": b.file_hash,
        "oneshot": false
    })
}

fn page_of(content: Vec<Value>, total: i64, page: i64, size: i64) -> Value {
    let pages = if size > 0 { (total + size - 1) / size } else { 1 };
    let sort = json!({"empty": true, "sorted": false, "unsorted": true});
    json!({
        "content": content, "pageable": {"sort": sort, "offset": page * size, "pageNumber": page, "pageSize": size, "paged": true, "unpaged": false},
        "last": page + 1 >= pages, "totalElements": total, "totalPages": pages, "size": size, "number": page, "sort": sort,
        "first": page == 0, "numberOfElements": content.len(), "empty": content.is_empty()
    })
}

fn paging(req: &Req) -> (i64, i64) {
    if req.q("unpaged") == Some("true") {
        return (0, 100000);
    }
    (req.q_i64("page").unwrap_or(0).max(0), req.q_i64("size").unwrap_or(20).clamp(1, 1000))
}

fn sid(s: &str) -> Result<i64, Reply> {
    s.parse().map_err(|_| Reply::error(400, "Bad id"))
}

fn series_list(req: &Req, sort: SeriesSort) -> Handled {
    let access = req.access()?;
    let (page, size) = paging(req);
    let f = SeriesFilter {
        library_id: req.q_i64("library_id"),
        query: req.q("search").unwrap_or("").into(),
        collection_id: req.q_i64("collection_id"),
        publisher: req.q("publisher").unwrap_or("").into(),
        genre: req.q("genre").unwrap_or("").into(),
        tag: req.q("tag").unwrap_or("").into(),
        sort: match req.q("sort") {
            Some(s) if s.starts_with("createdDate") => SeriesSort::RecentlyAdded,
            Some(s) if s.starts_with("lastModified") => SeriesSort::RecentlyUpdated,
            _ => sort,
        },
        ..Default::default()
    };
    let (items, total) = repo::list_series(&req.core.db, &access, &f, page * size, size).map_err(|e| Reply::error(500, &e.to_string()))?;
    Ok(Reply::json(&page_of(items.iter().map(series_dto).collect(), total, page, size)))
}

pub fn handle(req: &Req, rest: &[&str]) -> Handled {
    let db = &req.core.db;
    match (req.method.as_str(), rest) {
        ("GET", ["libraries"]) => {
            let access = req.access()?;
            let v: Vec<Value> = repo::libraries(db).into_iter().filter(|l| access.can_see_library(l.id)).map(|l| json!({"id": l.id.to_string(), "name": l.name, "root": "", "unavailable": false})).collect();
            Ok(Reply::json(&json!(v)))
        }
        ("GET", ["series"]) => series_list(req, SeriesSort::Name),
        ("GET", ["series", "new"]) | ("GET", ["series", "latest"]) => series_list(req, SeriesSort::RecentlyAdded),
        ("GET", ["series", "updated"]) => series_list(req, SeriesSort::RecentlyUpdated),
        ("GET", ["series", id]) => {
            let s = visible_series(req, sid(id)?)?;
            let read = req.user.as_ref().map(|u| {
                db.with(|c| c.query_row("SELECT COUNT(*) FROM read_progress p JOIN books b ON b.id=p.book_id WHERE b.series_id=?1 AND p.user_id=?2 AND p.completed=1", [s.id, u.id], |r| r.get(0))).unwrap_or(0)
            });
            Ok(Reply::json(&series_dto(&SeriesCard { series: s, read_count: read.unwrap_or(0), cover_book: None })))
        }
        ("GET", ["series", id, "thumbnail"]) => {
            let s = visible_series(req, sid(id)?)?;
            let cover = s.cover_book_id.or_else(|| repo::books_in_series(db, s.id).ok().and_then(|b| b.first().map(|b| b.id)));
            thumb_reply(req.core, cover, Some(s.id))
        }
        ("GET", ["series", id, "books"]) => {
            let access = req.access()?;
            let s = visible_series(req, sid(id)?)?;
            let (page, size) = paging(req);
            let (items, total) = repo::list_books(db, &access, &BookFilter { series_id: Some(s.id), ..Default::default() }, page * size, size).map_err(|e| Reply::error(500, &e.to_string()))?;
            let content = items.iter().enumerate().map(|(i, c)| book_dto(c, (page * size) as usize + i)).collect();
            Ok(Reply::json(&page_of(content, total, page, size)))
        }
        ("POST", ["series", id, "read-progress"]) => {
            let u = req.user()?;
            repo::mark_series(db, u.id, sid(id)?, true).map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::no_content())
        }
        ("DELETE", ["series", id, "read-progress"]) => {
            let u = req.user()?;
            repo::mark_series(db, u.id, sid(id)?, false).map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::no_content())
        }
        ("GET", ["books"]) => {
            let access = req.access()?;
            let (page, size) = paging(req);
            let (items, total) = repo::list_books(db, &access, &BookFilter { query: req.q("search").unwrap_or("").into(), library_id: req.q_i64("library_id"), ..Default::default() }, page * size, size).map_err(|e| Reply::error(500, &e.to_string()))?;
            let content = items.iter().enumerate().map(|(i, c)| book_dto(c, i)).collect();
            Ok(Reply::json(&page_of(content, total, page, size)))
        }
        ("GET", ["books", id]) => {
            let c = visible_book(req, sid(id)?)?;
            Ok(Reply::json(&book_dto(&c, c.book.number_sort.max(0.0) as usize)))
        }
        ("GET", ["books", id, "thumbnail"]) => {
            let c = visible_book(req, sid(id)?)?;
            thumb_reply(req.core, Some(c.book.id), None)
        }
        ("GET", ["books", id, "file"]) => {
            let c = visible_book(req, sid(id)?)?;
            Ok(Reply::file(std::path::Path::new(&c.book.path), super::mime_for_format(&c.book.format), Some(&c.book.file_name)))
        }
        ("GET", ["books", id, "pages"]) => {
            let c = visible_book(req, sid(id)?)?;
            let pages = super::with_book_source(c.book.id, &c.book.path, |src| {
                src.pages()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let lower = p.name.to_ascii_lowercase();
                        let mt = if lower.ends_with(".png") { "image/png" } else if lower.ends_with(".webp") { "image/webp" } else if lower.ends_with(".gif") { "image/gif" } else { "image/jpeg" };
                        json!({"number": i + 1, "fileName": p.name, "mediaType": mt, "width": Value::Null, "height": Value::Null, "sizeBytes": p.size, "size": repo::human_size(p.size as i64)})
                    })
                    .collect::<Vec<_>>()
            })
            .map_err(|e| Reply::error(404, &e))?;
            Ok(Reply::json(&json!(pages)))
        }
        ("GET", ["books", id, "pages", n]) => {
            let c = visible_book(req, sid(id)?)?;
            let n: usize = n.parse().map_err(|_| Reply::error(400, "Bad page number"))?;
            page_reply(req, &c.book, n.saturating_sub(1), req.q("convert"))
        }
        ("PATCH", ["books", id, "read-progress"]) => {
            let u = req.user()?;
            let c = visible_book(req, sid(id)?)?;
            let b = req.json()?;
            let completed = b["completed"].as_bool().unwrap_or(false);
            let page = b["page"].as_i64().map(|p| p - 1).unwrap_or(if completed { c.book.page_count - 1 } else { 0 });
            repo::set_progress(db, u.id, c.book.id, page, completed || page >= c.book.page_count - 1, "", "komga-api").map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::no_content())
        }
        ("DELETE", ["books", id, "read-progress"]) => {
            let u = req.user()?;
            repo::clear_progress(db, u.id, sid(id)?).map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::no_content())
        }
        ("GET", ["collections"]) => {
            req.user()?;
            let v: Vec<Value> = repo::collections(db).into_iter().map(|c| json!({"id": c.id.to_string(), "name": c.name, "ordered": c.ordered, "seriesIds": [], "createdDate": ts(""), "lastModifiedDate": ts(""), "filtered": false})).collect();
            let n = v.len() as i64;
            Ok(Reply::json(&page_of(v, n, 0, n.max(1))))
        }
        ("GET", ["collections", id, "series"]) => {
            let access = req.access()?;
            let (items, total) = repo::list_series(db, &access, &SeriesFilter { collection_id: Some(sid(id)?), ..Default::default() }, 0, 10000).map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::json(&page_of(items.iter().map(series_dto).collect(), total, 0, total.max(1))))
        }
        ("GET", ["readlists"]) => {
            req.user()?;
            let v: Vec<Value> = repo::readlists(db).into_iter().map(|r| json!({"id": r.id.to_string(), "name": r.name, "summary": r.summary, "ordered": true, "bookIds": [], "createdDate": ts(""), "lastModifiedDate": ts(""), "filtered": false})).collect();
            let n = v.len() as i64;
            Ok(Reply::json(&page_of(v, n, 0, n.max(1))))
        }
        ("GET", ["readlists", id, "books"]) => {
            let access = req.access()?;
            let (items, total) = repo::list_books(db, &access, &BookFilter { readlist_id: Some(sid(id)?), ..Default::default() }, 0, 10000).map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::json(&page_of(items.iter().enumerate().map(|(i, c)| book_dto(c, i)).collect(), total, 0, total.max(1))))
        }
        ("GET", [kind @ ("genres" | "tags" | "publishers" | "languages")]) => {
            let f = repo::facets(db, &req.access()?);
            Ok(Reply::json(&json!(match *kind {
                "genres" => f.genres,
                "tags" => f.tags,
                "publishers" => f.publishers,
                _ => f.languages,
            })))
        }
        ("GET", ["authors"]) => {
            let f = repo::facets(db, &req.access()?);
            Ok(Reply::json(&json!(f.authors.into_iter().map(|a| json!({"name": a, "role": "writer"})).collect::<Vec<_>>())))
        }
        _ => Err(Reply::not_found()),
    }
}
