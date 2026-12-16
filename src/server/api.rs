//! The native REST API (`/api/v2`). Everything the desktop window can do is reachable here.
//! The OpenAPI document in `openapi.rs` describes these routes.

use super::{Handled, Reply, Req};
use crate::auth;
use crate::ctx::Core;
use crate::groups::{self, Owner, RuleEffect, RuleField};
use crate::models::*;
use crate::repo::{self, BookFilter, BookSort, ReadStatus, SeriesFilter, SeriesSort};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn id(s: &str) -> Result<i64, Reply> {
    s.parse()
        .map_err(|_| Reply::error(400, "Expected a numeric id"))
}

fn page_params(req: &Req) -> (i64, i64) {
    let size = req.q_i64("size").unwrap_or(50).clamp(1, 500);
    let page = req.q_i64("page").unwrap_or(0).max(0);
    (page, size)
}

fn paged(items: Value, total: i64, page: i64, size: i64) -> Reply {
    Reply::json(
        &json!({"items": items, "total": total, "page": page, "size": size, "pages": (total + size - 1) / size}),
    )
}

fn read_status(s: Option<&str>) -> ReadStatus {
    match s {
        Some("unread") => ReadStatus::Unread,
        Some("in_progress") => ReadStatus::InProgress,
        Some("read") => ReadStatus::Read,
        _ => ReadStatus::Any,
    }
}

fn s_str(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn db_err(e: impl std::fmt::Display) -> Reply {
    Reply::error(500, &e.to_string())
}

fn bad(e: impl std::fmt::Display) -> Reply {
    Reply::error(400, &e.to_string())
}

/// A book the user may see, or 404.
pub fn visible_book(req: &Req, book_id: i64) -> Result<BookCard, Reply> {
    let access = req.access()?;
    repo::book_card_by_id(&req.core.db, &access, book_id).ok_or_else(Reply::not_found)
}

pub fn visible_series(req: &Req, series_id: i64) -> Result<Series, Reply> {
    let access = req.access()?;
    let s = repo::series(&req.core.db, series_id)
        .map_err(db_err)?
        .ok_or_else(Reply::not_found)?;
    if repo::series_visible(&req.core.db, &access, series_id) {
        Ok(s)
    } else {
        Err(Reply::not_found())
    }
}

pub fn page_reply(req: &Req, book: &Book, index: usize, force: Option<&str>) -> Handled {
    let bytes = super::with_book_source(book.id, &book.path, |src| src.page(index))
        .map_err(|e| Reply::error(404, &e))?
        .map_err(|e| Reply::error(404, &e))?;
    let (out, mime) = match force {
        Some("png") => {
            let img = crate::imaging::decode(&bytes).map_err(|e| Reply::error(415, &e))?;
            (
                crate::imaging::encode_png(&img.to_rgba8()).map_err(db_err)?,
                "image/png",
            )
        }
        Some("jpeg") => {
            let img = crate::imaging::decode(&bytes).map_err(|e| Reply::error(415, &e))?;
            (
                crate::imaging::encode_jpeg(&img, 90).map_err(db_err)?,
                "image/jpeg",
            )
        }
        _ => crate::imaging::browser_safe(bytes, req.accepts_webp())
            .map_err(|e| Reply::error(415, &e))?,
    };
    Ok(Reply::bytes(200, mime, out).with_header("Cache-Control", "private, max-age=86400"))
}

pub fn thumb_reply(core: &Core, book_id: Option<i64>, series_id: Option<i64>) -> Handled {
    if let Some(sid) = series_id {
        let p = crate::imaging::series_thumb_path(&core.data_dir, sid);
        if p.exists() {
            return Ok(Reply::file(&p, "image/jpeg", None)
                .with_header("Cache-Control", "private, max-age=3600"));
        }
    }
    let bid = book_id.ok_or_else(Reply::not_found)?;
    let p = crate::imaging::book_thumb_path(&core.data_dir, bid);
    if !p.exists() {
        let b = repo::book(&core.db, bid).ok_or_else(Reply::not_found)?;
        if let (Some(lib), Ok(mut src)) = (
            repo::library(&core.db, b.library_id),
            crate::formats::open(Path::new(&b.path)),
        ) {
            crate::scanner::make_book_thumbnail(
                core,
                &lib,
                bid,
                Path::new(&b.path),
                src.as_mut(),
                false,
            );
        }
    }
    if p.exists() {
        Ok(Reply::file(&p, "image/jpeg", None)
            .with_header("Cache-Control", "private, max-age=3600"))
    } else {
        Err(Reply::not_found())
    }
}

/// Builds a zip of several books in the data folder's tmp area and serves it.
pub fn zip_download(core: &Core, name: &str, books: &[Book]) -> Handled {
    use std::io::Write;
    let tmp = core.data_dir.join("tmp");
    std::fs::create_dir_all(&tmp).map_err(db_err)?;
    // Clean downloads older than an hour.
    if let Ok(rd) = std::fs::read_dir(&tmp) {
        for e in rd.flatten() {
            if e.metadata()
                .and_then(|m| m.modified())
                .map(|t| t.elapsed().unwrap_or_default().as_secs() > 3600)
                .unwrap_or(false)
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let safe = crate::naming::sanitize_path_component(name);
    let path = tmp.join(format!(
        "{}-{}.zip",
        safe,
        chrono::Utc::now().timestamp_millis()
    ));
    {
        let f = std::fs::File::create(&path).map_err(db_err)?;
        let mut z = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(true);
        for b in books {
            let Ok(mut src) = std::fs::File::open(&b.path) else {
                continue;
            };
            z.start_file(&b.file_name, opt).map_err(db_err)?;
            std::io::copy(&mut src, &mut z).map_err(db_err)?;
        }
        z.flush().map_err(db_err)?;
        z.finish().map_err(db_err)?;
    }
    Ok(Reply::file(
        &path,
        "application/zip",
        Some(&format!("{safe}.zip")),
    ))
}

fn user_json(u: &User) -> Value {
    json!({"id": u.id, "username": u.username, "email": u.email, "is_admin": u.is_admin, "all_libraries": u.all_libraries, "library_ids": u.library_ids, "age_rating_max": u.age_rating_max, "labels_allow": u.labels_allow, "labels_exclude": u.labels_exclude, "locale": u.locale, "group_ids": u.group_ids})
}

/// One hide/allow rule for the admin screens, with a readable label and where it comes from.
fn rule_json(
    db: &crate::db::Db,
    r: &groups::Rule,
    group_names: &std::collections::HashMap<i64, String>,
) -> Value {
    json!({
        "id": r.id,
        "effect": r.effect.key(),
        "field": r.field.key(),
        "value": r.value,
        "label": groups::describe(db, r),
        "user_id": r.user_id,
        "group_id": r.group_id,
        "group_name": r.group_id.and_then(|g| group_names.get(&g).cloned()),
    })
}

fn group_names(db: &crate::db::Db) -> std::collections::HashMap<i64, String> {
    groups::list_groups(db)
        .into_iter()
        .map(|g| (g.id, g.name))
        .collect()
}

/// A user as the admin screens see them: their details plus every rule that applies to them.
/// Only admins get this, since a rule's label names the hidden content.
fn admin_user_json(
    db: &crate::db::Db,
    u: &User,
    names: &std::collections::HashMap<i64, String>,
) -> Value {
    let mut v = user_json(u);
    v["rules"] = json!(u
        .rules
        .iter()
        .map(|r| rule_json(db, r, names))
        .collect::<Vec<_>>());
    v
}

fn group_json(
    db: &crate::db::Db,
    g: &groups::Group,
    names: &std::collections::HashMap<i64, String>,
) -> Value {
    json!({"id": g.id, "name": g.name, "description": g.description, "member_ids": g.member_ids, "rules": g.rules.iter().map(|r| rule_json(db, r, names)).collect::<Vec<_>>()})
}

/// Reads `{effect, field, value}` from a request body.
fn rule_body(b: &Value) -> Result<(RuleEffect, RuleField, String), Reply> {
    let effect = RuleEffect::parse(b["effect"].as_str().unwrap_or(""))
        .ok_or_else(|| bad("effect must be \"hide\" or \"allow\""))?;
    let field = RuleField::parse(b["field"].as_str().unwrap_or(""))
        .ok_or_else(|| bad("Unknown field; see GET /api/v2/access/options"))?;
    let value = match &b["value"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    Ok((effect, field, value))
}

fn ids(v: &Value) -> Option<Vec<i64>> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
}

fn jobs_json(core: &Core) -> Value {
    let snap = core.jobs.snapshot();
    let j = |v: &Vec<crate::jobs::JobInfo>| -> Vec<Value> {
        v.iter().map(|j| json!({"id": j.id, "kind": j.kind, "title": j.title, "status": j.status.label(), "progress": j.progress, "message": j.message, "seconds": j.elapsed.as_secs()})).collect()
    };
    json!({"running": j(&snap.running), "queued": j(&snap.queued), "finished": j(&snap.finished)})
}

pub fn handle(req: &Req, rest: &[&str]) -> Handled {
    let core = req.core;
    let db = &core.db;
    let m = req.method.as_str();
    match (m, rest) {
        // ------------------------------------------------ auth
        ("POST", ["login"]) => {
            let b = req.json()?;
            let (u, p) = (
                s_str(&b, "username").unwrap_or_default(),
                s_str(&b, "password").unwrap_or_default(),
            );
            let remember = b["remember"].as_bool().unwrap_or(false);
            let user = auth::login(db, &u, &p)
                .ok_or_else(|| Reply::error(401, "Wrong username or password"))?;
            let st = core.settings();
            let token =
                auth::create_session(db, user.id, remember, st.session_days, st.remember_me_days);
            let max_age = if remember {
                format!("; Max-Age={}", st.remember_me_days as u64 * 86400)
            } else {
                String::new()
            };
            Ok(
                Reply::json(&json!({"token": token, "user": user_json(&user)})).with_header(
                    "Set-Cookie",
                    &format!("cc_session={token}; Path=/; HttpOnly; SameSite=Lax{max_age}"),
                ),
            )
        }
        ("POST", ["logout"]) => {
            // Browsers sign out with the session cookie; apps send the same token as a Bearer header.
            let bearer = req
                .headers
                .get("authorization")
                .and_then(|a| a.strip_prefix("Bearer "))
                .map(|t| t.trim().to_string());
            if let Some(t) = super::cookie(&req.headers, "cc_session").or(bearer) {
                auth::end_session(db, &t);
            }
            Ok(Reply::ok().with_header("Set-Cookie", "cc_session=; Path=/; Max-Age=0"))
        }
        ("GET", ["me"]) => Ok(Reply::json(&user_json(req.user()?))),
        ("GET", ["me", "api-keys"]) => {
            let u = req.user()?;
            let keys: Vec<Value> = auth::list_api_keys(db, u.id).iter().map(|k| json!({"id": k.id, "name": k.name, "prefix": k.prefix, "created_at": k.created_at, "last_used": k.last_used})).collect();
            Ok(Reply::json(&json!(keys)))
        }
        ("POST", ["me", "api-keys"]) => {
            let u = req.user()?;
            let b = req.json()?;
            let key = auth::create_api_key(
                db,
                u.id,
                &s_str(&b, "name").unwrap_or_else(|| "API key".into()),
            )
            .map_err(bad)?;
            Ok(Reply::json(
                &json!({"key": key, "note": "Copy this key now; it can't be shown again"}),
            ))
        }
        ("DELETE", ["me", "api-keys", kid]) => {
            let u = req.user()?;
            let kid = id(kid)?;
            if auth::list_api_keys(db, u.id).iter().any(|k| k.id == kid) {
                auth::delete_api_key(db, kid);
            }
            Ok(Reply::ok())
        }

        // ------------------------------------------------ libraries
        ("GET", ["libraries"]) => {
            let access = req.access()?;
            let libs: Vec<Value> = repo::libraries(db).into_iter().filter(|l| access.can_see_library(l.id)).map(|l| json!({"id": l.id, "name": l.name, "root_path": if access.is_admin { l.root_path.clone() } else { String::new() }, "last_scan": l.last_scan, "settings": if access.is_admin { serde_json::to_value(&l.settings).unwrap() } else { Value::Null }})).collect();
            Ok(Reply::json(&json!(libs)))
        }
        ("POST", ["libraries"]) => {
            req.admin()?;
            let b = req.json()?;
            let settings: LibrarySettings = b
                .get("settings")
                .and_then(|s| serde_json::from_value(s.clone()).ok())
                .unwrap_or_default();
            let lid = repo::create_library(
                db,
                &s_str(&b, "name").unwrap_or_default(),
                &s_str(&b, "root_path").unwrap_or_default(),
                &settings,
            )
            .map_err(bad)?;
            crate::tasks::scan_library(core, lid);
            Ok(Reply::json_with(201, &json!({"id": lid})))
        }
        ("PATCH", ["libraries", lid]) => {
            req.admin()?;
            let mut lib = repo::library(db, id(lid)?).ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            if let Some(n) = s_str(&b, "name") {
                lib.name = n;
            }
            if let Some(p) = s_str(&b, "root_path") {
                lib.root_path = p;
            }
            if let Some(s) = b.get("settings") {
                lib.settings = serde_json::from_value(s.clone()).map_err(bad)?;
            }
            repo::update_library(db, &lib).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("DELETE", ["libraries", lid]) => {
            req.admin()?;
            repo::delete_library(db, id(lid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("POST", ["libraries", lid, "scan"]) => {
            req.admin()?;
            let job = crate::tasks::scan_library(core, id(lid)?);
            Ok(Reply::json_with(202, &json!({"job_id": job})))
        }
        ("POST", ["libraries", lid, "isbn"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::isbn_scan(core, id(lid)?)}),
            ))
        }
        ("POST", ["libraries", lid, "match"]) => {
            req.admin()?;
            let want = req.q("want_missing") == Some("true");
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::match_library(core, id(lid)?, want)}),
            ))
        }

        // ------------------------------------------------ series
        ("GET", ["series"]) => {
            let access = req.access()?;
            let (page, size) = page_params(req);
            let f = SeriesFilter {
                library_id: req.q_i64("library_id"),
                query: req.q("q").unwrap_or("").into(),
                publisher: req.q("publisher").unwrap_or("").into(),
                genre: req.q("genre").unwrap_or("").into(),
                tag: req.q("tag").unwrap_or("").into(),
                author: req.q("author").unwrap_or("").into(),
                language: req.q("language").unwrap_or("").into(),
                age_rating_max: req.q_i64("age_rating_max"),
                read_status: read_status(req.q("read_status")),
                series_type: req.q("type").unwrap_or("").into(),
                monitored_only: req.q("watched") == Some("true"),
                collection_id: req.q_i64("collection_id"),
                include_missing: false,
                sort: match req.q("sort") {
                    Some("added") => SeriesSort::RecentlyAdded,
                    Some("updated") => SeriesSort::RecentlyUpdated,
                    Some("year") => SeriesSort::Year,
                    Some("books") => SeriesSort::BookCount,
                    _ => SeriesSort::Name,
                },
            };
            let (items, total) =
                repo::list_series(db, &access, &f, page * size, size).map_err(db_err)?;
            Ok(paged(
                serde_json::to_value(items).unwrap(),
                total,
                page,
                size,
            ))
        }
        ("GET", ["series", sid]) => {
            let s = visible_series(req, id(sid)?)?;
            Ok(Reply::json(&serde_json::to_value(s).unwrap()))
        }
        ("PATCH", ["series", sid]) => {
            req.admin()?;
            let mut s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            let mut v = serde_json::to_value(&s).unwrap();
            if let (Some(obj), Some(patch)) = (v.as_object_mut(), b.as_object()) {
                for (k, val) in patch {
                    if k != "id" && k != "library_id" && k != "folder_path" {
                        obj.insert(k.clone(), val.clone());
                    }
                }
            }
            let old_cover = s.cover_book_id;
            s = serde_json::from_value(v).map_err(bad)?;
            if let Some(b) = s.cover_book_id.filter(|_| s.cover_book_id != old_cover) {
                // The cover must be one of the series' own books.
                if repo::book(db, b).map(|b| b.series_id) != Some(s.id) {
                    return Err(bad("cover_book_id must be a book in this series"));
                }
            }
            crate::metadata::save_series_metadata(db, &s).map_err(db_err)?;
            if s.cover_book_id != old_cover {
                let _ =
                    std::fs::remove_file(crate::imaging::series_thumb_path(&core.data_dir, s.id));
                crate::db::bump_version();
            }
            Ok(Reply::json(&serde_json::to_value(s).unwrap()))
        }
        ("GET", ["series", sid, "books"]) => {
            let access = req.access()?;
            let sid = id(sid)?;
            visible_series(req, sid)?;
            let (items, total) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    series_id: Some(sid),
                    read_status: read_status(req.q("read_status")),
                    ..Default::default()
                },
                0,
                100000,
            )
            .map_err(db_err)?;
            Ok(paged(
                serde_json::to_value(items).unwrap(),
                total,
                0,
                total.max(1),
            ))
        }
        ("GET", ["series", sid, "thumbnail"]) => {
            let s = visible_series(req, id(sid)?)?;
            let access = req.access()?;
            if access.has_rules() {
                // The series picture is made from its cover book. When rules hide that book,
                // show the first book the user can see instead.
                let visible = repo::visible_books_in_series(db, &access, s.id).map_err(db_err)?;
                let cover = s.cover_book_id.or_else(|| {
                    repo::books_in_series(db, s.id)
                        .ok()
                        .and_then(|b| b.first().map(|b| b.id))
                });
                if cover.is_some_and(|c| !visible.iter().any(|b| b.id == c)) {
                    return thumb_reply(core, visible.first().map(|b| b.id), None);
                }
            }
            let cover = s.cover_book_id.or_else(|| {
                repo::books_in_series(db, s.id)
                    .ok()
                    .and_then(|b| b.first().map(|b| b.id))
            });
            thumb_reply(core, cover, Some(s.id))
        }
        ("GET", ["series", sid, "download"]) => {
            let s = visible_series(req, id(sid)?)?;
            let books = repo::visible_books_in_series(db, &req.access()?, s.id).map_err(db_err)?;
            zip_download(core, &s.name, &books)
        }
        ("POST", ["series", sid, action @ ("read" | "unread")]) => {
            let s = visible_series(req, id(sid)?)?;
            repo::mark_series(db, &req.access()?, s.id, *action == "read").map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["series", sid, "issues"]) => {
            let s = visible_series(req, id(sid)?)?;
            Ok(Reply::json(
                &serde_json::to_value(repo::issues_for_series(db, s.id)).unwrap(),
            ))
        }
        (
            "POST",
            ["series", sid, action @ ("watch" | "unwatch" | "pause" | "resume" | "refresh")],
        ) => {
            req.admin()?;
            let sid = id(sid)?;
            let sql = match *action {
                "watch" => "UPDATE series SET monitored=1, paused=0 WHERE id=?1",
                "unwatch" => "UPDATE series SET monitored=0 WHERE id=?1",
                "pause" => "UPDATE series SET paused=1 WHERE id=?1",
                "resume" => "UPDATE series SET paused=0 WHERE id=?1",
                _ => "",
            };
            if !sql.is_empty() {
                db.with(|c| c.execute(sql, [sid])).map_err(db_err)?;
                crate::db::bump_version();
            }
            if *action == "refresh" || *action == "watch" {
                crate::tasks::refresh_series(core, sid);
            }
            Ok(Reply::ok())
        }
        ("POST", ["series", sid, "series-json"]) => {
            req.admin()?;
            crate::maintenance::require_file_changes(core).map_err(bad)?;
            let s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            crate::metadata::seriesjson::write(Path::new(&s.folder_path), &s).map_err(bad)?;
            Ok(Reply::ok())
        }

        ("GET", ["series", sid, "collections"]) => {
            let s = visible_series(req, id(sid)?)?;
            let ids = repo::collections_of_series(db, s.id);
            // Counted like GET /collections: only the series this person can see.
            let rows: Vec<Collection> = repo::collections_for(db, &req.access()?)
                .into_iter()
                .filter(|c| ids.contains(&c.id))
                .collect();
            Ok(Reply::json(&serde_json::to_value(rows).unwrap()))
        }
        ("POST", ["series", sid, "gcd"]) => {
            req.admin()?;
            if !core.settings().gcd_enabled {
                return Err(bad("Turn on comics.org lookups in Settings first"));
            }
            let sid = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?
                .id;
            let c = crate::tasks::core_arc(core);
            let job = core.jobs.submit(
                format!("gcd:{sid}"),
                "Metadata",
                "Look up comics.org",
                crate::jobs::Priority::High,
                move |_| crate::metadata::gcd::fill_series(&c, sid),
            );
            Ok(Reply::json_with(202, &json!({"job_id": job})))
        }
        ("POST", ["series", sid, "rollup"]) => {
            req.admin()?;
            let s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            crate::metadata::roll_up_series(db, s.id, true).map_err(db_err)?;
            Ok(Reply::json(
                &json!({"message": "Copied book details up to the series"}),
            ))
        }
        ("POST", ["series", sid, "tag"]) => {
            req.admin()?;
            if req.q("confirm") != Some("true") {
                return Err(bad("Add ?confirm=true: this writes ComicInfo.xml into every CBZ/CBR file of the series"));
            }
            crate::maintenance::require_file_changes(core).map_err(bad)?;
            let s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            let ids: Vec<i64> = repo::books_in_series(db, s.id)
                .map_err(db_err)?
                .into_iter()
                .filter(|b| matches!(b.format.as_str(), "cbz" | "cbr"))
                .map(|b| b.id)
                .collect();
            if ids.is_empty() {
                return Err(bad("This series has no CBZ or CBR files to tag"));
            }
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::meta_tag(core, ids)}),
            ))
        }
        ("POST", ["series", sid, "thumbnails"]) => {
            req.admin()?;
            let s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::regenerate_thumbnails(core, Some(s.id))}),
            ))
        }
        ("POST", ["series", sid, "files"]) => {
            req.admin()?;
            let s = repo::series(db, id(sid)?)
                .map_err(db_err)?
                .ok_or_else(Reply::not_found)?;
            Ok(Reply::json(
                &json!({"message": upload_into_series(req, s.id)?}),
            ))
        }

        // ------------------------------------------------ books
        ("GET", ["books"]) => {
            let access = req.access()?;
            let (page, size) = page_params(req);
            let f = BookFilter {
                series_id: req.q_i64("series_id"),
                library_id: req.q_i64("library_id"),
                readlist_id: req.q_i64("readlist_id"),
                query: req.q("q").unwrap_or("").into(),
                read_status: read_status(req.q("read_status")),
                format: req.q("format").unwrap_or("").into(),
                sort: match req.q("sort") {
                    Some("added") => BookSort::RecentlyAdded,
                    Some("title") => BookSort::Title,
                    Some("release") => BookSort::ReleaseDate,
                    _ => BookSort::Number,
                },
            };
            let (items, total) =
                repo::list_books(db, &access, &f, page * size, size).map_err(db_err)?;
            Ok(paged(
                serde_json::to_value(items).unwrap(),
                total,
                page,
                size,
            ))
        }
        ("GET", ["books", bid]) => Ok(Reply::json(
            &serde_json::to_value(visible_book(req, id(bid)?)?).unwrap(),
        )),
        ("PATCH", ["books", bid]) => {
            req.admin()?;
            let b = repo::book(db, id(bid)?).ok_or_else(Reply::not_found)?;
            let patch = req.json()?;
            let mut v = serde_json::to_value(&b).unwrap();
            if let (Some(obj), Some(p)) = (v.as_object_mut(), patch.as_object()) {
                for (k, val) in p {
                    if !matches!(
                        k.as_str(),
                        "id" | "series_id"
                            | "library_id"
                            | "path"
                            | "file_name"
                            | "format"
                            | "size"
                            | "mtime"
                            | "file_hash"
                            | "page_count"
                    ) {
                        obj.insert(k.clone(), val.clone());
                    }
                }
            }
            let nb: Book = serde_json::from_value(v).map_err(bad)?;
            crate::metadata::save_book_metadata(db, &nb).map_err(db_err)?;
            Ok(Reply::json(&serde_json::to_value(nb).unwrap()))
        }
        ("DELETE", ["books", bid]) => {
            req.admin()?;
            if req.q("confirm") != Some("true") {
                return Err(Reply::error(
                    400,
                    "Add ?confirm=true to delete the file (it goes to the trash bin)",
                ));
            }
            Ok(Reply::json(
                &json!({"message": crate::maintenance::delete_book(core, id(bid)?).map_err(bad)?}),
            ))
        }
        ("GET", ["books", bid, "pages"]) => {
            let card = visible_book(req, id(bid)?)?;
            let pages = super::with_book_source(card.book.id, &card.book.path, |src| {
                src.pages()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| json!({"number": i, "name": p.name, "size": p.size}))
                    .collect::<Vec<_>>()
            })
            .map_err(|e| Reply::error(404, &e))?;
            Ok(Reply::json(&json!(pages)))
        }
        ("GET", ["books", bid, "pages", n]) => {
            let card = visible_book(req, id(bid)?)?;
            page_reply(req, &card.book, n.parse().map_err(bad)?, req.q("convert"))
        }
        ("GET", ["books", bid, "thumbnail"]) => {
            let card = visible_book(req, id(bid)?)?;
            thumb_reply(core, Some(card.book.id), None)
        }
        ("GET", ["books", bid, "file"]) => {
            let card = visible_book(req, id(bid)?)?;
            Ok(Reply::file(
                Path::new(&card.book.path),
                super::mime_for_format(&card.book.format),
                Some(&card.book.file_name),
            ))
        }
        ("GET", ["books", bid, "progress"]) => {
            let u = req.user()?;
            let card = visible_book(req, id(bid)?)?;
            Ok(Reply::json(
                &serde_json::to_value(repo::progress(db, u.id, card.book.id)).unwrap(),
            ))
        }
        ("PUT", ["books", bid, "progress"]) => {
            let u = req.user()?;
            let card = visible_book(req, id(bid)?)?;
            let b = req.json()?;
            let page = b["page"].as_i64().unwrap_or(0);
            let completed = b["completed"]
                .as_bool()
                .unwrap_or(card.book.page_count > 0 && page >= card.book.page_count - 1);
            repo::set_progress(
                db,
                u.id,
                card.book.id,
                page,
                completed,
                b["locator"].as_str().unwrap_or(""),
                b["device"].as_str().unwrap_or("api"),
            )
            .map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("DELETE", ["books", bid, "progress"]) => {
            let u = req.user()?;
            repo::clear_progress(db, u.id, id(bid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["books", bid, "epub", "chapters"]) => {
            let card = visible_book(req, id(bid)?)?;
            let n = super::with_book_source(card.book.id, &card.book.path, |src| {
                src.as_epub().map(|e| e.chapter_count()).unwrap_or(0)
            })
            .map_err(bad)?;
            Ok(Reply::json(&json!({"chapters": n})))
        }
        ("GET", ["books", bid, "epub", "chapters", n]) => {
            let card = visible_book(req, id(bid)?)?;
            let n: usize = n.parse().map_err(bad)?;
            let blocks = super::with_book_source(card.book.id, &card.book.path, |src| {
                src.as_epub().map(|e| e.chapter(n)).unwrap_or_default()
            })
            .map_err(bad)?;
            let out: Vec<Value> = blocks
                .into_iter()
                .map(|b| match b {
                    crate::formats::epub::Block::Heading(l, t) => json!({"type": "heading", "level": l, "text": t}),
                    crate::formats::epub::Block::Para(t) => json!({"type": "paragraph", "text": t}),
                    crate::formats::epub::Block::Image(p) => json!({"type": "image", "src": format!("/api/v2/books/{}/epub/resource?path={}", card.book.id, urlencoding::encode(&p))}),
                    crate::formats::epub::Block::Rule => json!({"type": "rule"}),
                })
                .collect();
            Ok(Reply::json(&json!(out)))
        }
        ("GET", ["books", bid, "epub", "resource"]) => {
            let card = visible_book(req, id(bid)?)?;
            let p = req.q("path").unwrap_or("").to_string();
            let bytes = super::with_book_source(card.book.id, &card.book.path, |src| {
                src.as_epub().and_then(|e| e.read(&p))
            })
            .map_err(bad)?
            .ok_or_else(Reply::not_found)?;
            let (b, mime) = crate::imaging::browser_safe(bytes, req.accepts_webp()).map_err(bad)?;
            Ok(Reply::bytes(200, mime, b))
        }
        ("GET", ["books", bid, "adjacent"]) => {
            let access = req.access()?;
            let card = visible_book(req, id(bid)?)?;
            let prev = repo::adjacent_book(db, &access, &card.book, false);
            let next = repo::adjacent_book(db, &access, &card.book, true);
            Ok(Reply::json(&json!({"previous": prev, "next": next})))
        }
        ("POST", ["books", bid, "tag"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::meta_tag(core, vec![id(bid)?])}),
            ))
        }
        ("POST", ["books", bid, "convert"]) => {
            req.admin()?;
            Ok(Reply::json(
                &json!({"message": crate::maintenance::convert_book_to_cbz(core, id(bid)?).map_err(bad)?}),
            ))
        }

        // ------------------------------------------------ search, shelves, facets
        ("GET", ["search"]) => {
            let access = req.access()?;
            let q = req.q("q").unwrap_or("").to_string();
            let (series, st) = repo::list_series(
                db,
                &access,
                &SeriesFilter {
                    query: q.clone(),
                    ..Default::default()
                },
                0,
                20,
            )
            .map_err(db_err)?;
            let (books, bt) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    query: q,
                    ..Default::default()
                },
                0,
                40,
            )
            .map_err(db_err)?;
            Ok(Reply::json(
                &json!({"series": series, "series_total": st, "books": books, "books_total": bt}),
            ))
        }
        ("GET", ["shelves"]) => {
            let access = req.access()?;
            Ok(Reply::json(&json!({
                "keep_reading": repo::keep_reading(db, &access, 20),
                "on_deck": repo::on_deck(db, &access, 20),
                "recently_added_books": repo::recently_added_books(db, &access, 20),
                "recently_added_series": repo::recently_added_series(db, &access, 20),
            })))
        }
        // ------------------------------------------------ customizable Home page
        ("GET", ["home"]) => {
            let u = req.user()?;
            Ok(Reply::json(
                &json!({"layout": crate::home::load(db, u.id), "catalog": crate::home::catalog(u.is_admin)}),
            ))
        }
        ("PUT", ["home"]) => {
            let u = req.user()?;
            let layout: crate::home::Layout = serde_json::from_value(req.json()?).map_err(bad)?;
            layout.validate_for(u.is_admin).map_err(bad)?;
            crate::home::save(db, u.id, &layout).map_err(bad)?;
            Ok(Reply::json(&json!({"layout": layout})))
        }
        ("DELETE", ["home"]) => {
            let u = req.user()?;
            crate::home::reset(db, u.id).map_err(bad)?;
            Ok(Reply::json(
                &json!({"layout": crate::home::Layout::default()}),
            ))
        }
        ("GET", ["home", "widgets", kind]) => {
            let access = req.access()?;
            let kind = crate::home::Kind::from_id(kind).ok_or_else(Reply::not_found)?;
            let target = req.q("target").and_then(|t| t.parse().ok());
            Ok(Reply::json(&crate::home::widget_json(
                core, &access, kind, target,
            )))
        }
        ("GET", ["home", "widgets", kind, "targets"]) => {
            let access = req.access()?;
            let kind = crate::home::Kind::from_id(kind).ok_or_else(Reply::not_found)?;
            let v: Vec<Value> = crate::home::targets(db, &access, kind)
                .into_iter()
                .map(|(id, name, count)| json!({"id": id, "name": name, "count": count}))
                .collect();
            Ok(Reply::json(&json!(v)))
        }
        ("GET", ["facets"]) => {
            let f = repo::facets(db, &req.access()?);
            Ok(Reply::json(
                &json!({"publishers": f.publishers, "genres": f.genres, "tags": f.tags, "languages": f.languages, "authors": f.authors}),
            ))
        }

        // ------------------------------------------------ collections and read lists
        ("GET", ["collections"]) => Ok(Reply::json(
            &serde_json::to_value(repo::collections_for(db, &req.access()?)).unwrap(),
        )),
        ("POST", ["collections"]) => {
            req.admin()?;
            let b = req.json()?;
            Ok(Reply::json_with(
                201,
                &json!({"id": repo::create_collection(db, &s_str(&b, "name").unwrap_or_default()).map_err(bad)?}),
            ))
        }
        ("DELETE", ["collections", cid]) => {
            req.admin()?;
            repo::delete_collection(db, id(cid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["collections", cid, "series"]) => {
            let access = req.access()?;
            let (items, total) = repo::list_series(
                db,
                &access,
                &SeriesFilter {
                    collection_id: Some(id(cid)?),
                    ..Default::default()
                },
                0,
                10000,
            )
            .map_err(db_err)?;
            Ok(paged(
                serde_json::to_value(items).unwrap(),
                total,
                0,
                total.max(1),
            ))
        }
        ("POST", ["collections", cid, "series"]) => {
            req.admin()?;
            let b = req.json()?;
            repo::add_to_collection(
                db,
                id(cid)?,
                b["series_id"]
                    .as_i64()
                    .ok_or_else(|| bad("series_id is required"))?,
            )
            .map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("DELETE", ["collections", cid, "series", sid]) => {
            req.admin()?;
            repo::remove_from_collection(db, id(cid)?, id(sid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["readlists"]) => Ok(Reply::json(
            &serde_json::to_value(repo::readlists_for(db, &req.access()?)).unwrap(),
        )),
        ("POST", ["readlists"]) => {
            req.admin()?;
            let b = req.json()?;
            Ok(Reply::json_with(
                201,
                &json!({"id": repo::create_readlist(db, &s_str(&b, "name").unwrap_or_default(), &s_str(&b, "summary").unwrap_or_default()).map_err(bad)?}),
            ))
        }
        ("POST", ["readlists", "import-cbl"]) => {
            req.admin()?;
            let text = crate::metadata::cbl::decode(&req.body);
            let (id, message) = crate::tasks::import_cbl_list(core, &text).map_err(bad)?;
            Ok(Reply::json(&json!({"id": id, "message": message})))
        }
        ("DELETE", ["readlists", rid]) => {
            req.admin()?;
            repo::delete_readlist(db, id(rid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["readlists", rid, "books"]) => {
            let access = req.access()?;
            let (items, total) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    readlist_id: Some(id(rid)?),
                    ..Default::default()
                },
                0,
                10000,
            )
            .map_err(db_err)?;
            Ok(paged(
                serde_json::to_value(items).unwrap(),
                total,
                0,
                total.max(1),
            ))
        }
        ("GET", ["readlists", rid, "entries"]) => {
            // Every issue of an imported .cbl list in order, owned or not. Books the user can't see count as missing.
            let access = req.access()?;
            let rid = id(rid)?;
            if !repo::readlists_for(db, &access).iter().any(|r| r.id == rid) {
                return Err(Reply::not_found());
            }
            let mut items = crate::metadata::cbl::entries(db, rid);
            if !access.is_admin {
                let (visible, _) = repo::list_books(
                    db,
                    &access,
                    &BookFilter {
                        readlist_id: Some(rid),
                        ..Default::default()
                    },
                    0,
                    10000,
                )
                .map_err(db_err)?;
                let visible: std::collections::HashSet<i64> =
                    visible.iter().map(|b| b.book.id).collect();
                for e in &mut items {
                    e.book_id = e.book_id.filter(|b| visible.contains(b));
                }
            }
            let owned = items.iter().filter(|e| e.owned()).count();
            let rows: Vec<Value> = items
                .iter()
                .map(|e| json!({"entry": e, "label": e.label(), "owned": e.owned()}))
                .collect();
            Ok(Reply::json(
                &json!({"items": rows, "total": items.len(), "owned": owned}),
            ))
        }
        ("POST", ["readlists", rid, "entries", eid, "search"]) => {
            req.admin()?;
            let eid = id(eid)?;
            if crate::metadata::cbl::entry(db, eid).map(|(r, _)| r) != Some(id(rid)?) {
                return Err(Reply::not_found());
            }
            Ok(Reply::json(
                &json!({"results": crate::downloader::lists::search(core, eid).map_err(bad)?}),
            ))
        }
        ("POST", ["readlists", rid, "entries", eid, "download"]) => {
            req.admin()?;
            let eid = id(eid)?;
            if crate::metadata::cbl::entry(db, eid).map(|(r, _)| r) != Some(id(rid)?) {
                return Err(Reply::not_found());
            }
            let b = req.json()?;
            let index = b["index"]
                .as_u64()
                .ok_or_else(|| bad("index is required"))? as usize;
            Ok(Reply::json(
                &json!({"message": crate::downloader::lists::download(core, eid, index).map_err(bad)?}),
            ))
        }
        ("POST", ["readlists", rid, "books"]) => {
            req.admin()?;
            let b = req.json()?;
            repo::add_to_readlist(
                db,
                id(rid)?,
                b["book_id"]
                    .as_i64()
                    .ok_or_else(|| bad("book_id is required"))?,
            )
            .map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("DELETE", ["readlists", rid, "books", bid]) => {
            req.admin()?;
            repo::remove_from_readlist(db, id(rid)?, id(bid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("POST", ["readlists", rid, "books", bid, "move"]) => {
            req.admin()?;
            let b = req.json()?;
            let up = match b["direction"].as_str() {
                Some("up") => true,
                Some("down") => false,
                _ => return Err(bad("direction must be up or down")),
            };
            repo::move_in_readlist(db, id(rid)?, id(bid)?, up).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("GET", ["readlists", rid, "download"]) => {
            let access = req.access()?;
            let rid = id(rid)?;
            let name = repo::readlists_for(db, &access)
                .into_iter()
                .find(|r| r.id == rid)
                .map(|r| r.name)
                .ok_or_else(Reply::not_found)?;
            let (items, _) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    readlist_id: Some(rid),
                    ..Default::default()
                },
                0,
                10000,
            )
            .map_err(db_err)?;
            let books: Vec<Book> = items.into_iter().map(|c| c.book).collect();
            zip_download(core, &name, &books)
        }

        // ------------------------------------------------ downloader (admins only)
        ("GET", ["wanted"]) => {
            req.admin()?;
            let rows: Vec<Value> =
                repo::issues_with_status(db, req.q("status").unwrap_or("Wanted"), 1000)
                    .into_iter()
                    .map(|(i, s)| json!({"issue": i, "series_name": s}))
                    .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("PATCH", ["issues", iid]) => {
            req.admin()?;
            let b = req.json()?;
            let st = s_str(&b, "status").ok_or_else(|| bad("status is required"))?;
            if !ISSUE_STATUSES.contains(&st.as_str()) {
                return Err(bad(format!(
                    "status must be one of {}",
                    ISSUE_STATUSES.join(", ")
                )));
            }
            repo::set_issue_status(db, id(iid)?, &st).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("POST", ["issues", iid, "search"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::search_issue(core, id(iid)?)}),
            ))
        }
        ("GET", ["history"]) => {
            req.admin()?;
            let rows: Vec<Value> = repo::history(db, 500)
                .into_iter()
                .map(|h| json!({"at": h.at, "event": h.event, "message": h.message}))
                .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("GET", ["downloads"]) => {
            req.admin()?;
            let mut rows = crate::maintenance::table_rows(core, "SELECT id,title,indexer,kind,status,size,message,created_at,updated_at,client_ref FROM downloads ORDER BY id DESC LIMIT 500");
            // Downloads in the built-in torrent client carry their live progress.
            if let Some(list) = rows.as_array_mut() {
                for r in list.iter_mut() {
                    let reference = r
                        .get("client_ref")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if let Some(o) = r.as_object_mut() {
                        o.remove("client_ref");
                        let builtin = crate::downloader::torrent::hash_of(&reference).is_some();
                        o.insert("builtin_torrent".into(), json!(builtin));
                        if let Some(t) = crate::downloader::torrent::info_for_reference(&reference)
                        {
                            o.insert("progress".into(), json!(t.progress));
                            o.insert(
                                "progress_text".into(),
                                json!(crate::downloader::torrent::summary(&t)),
                            );
                            o.insert("torrent".into(), json!(t));
                        }
                    }
                }
            }
            Ok(Reply::json(&rows))
        }
        ("GET", ["torrents"]) => {
            req.admin()?;
            let rows: Vec<(i64, String, String, String, String)> = db
                .with(|c| {
                    let mut st = c.prepare("SELECT id,title,status,message,client_ref FROM downloads WHERE (client_ref LIKE 'rqbit:%' AND status IN ('Snatched','Downloading','Seeding','Completed')) OR (client_ref='' AND indexer=?1 AND status='Snatched') ORDER BY id DESC LIMIT 200")?;
                    let v = st.query_map([crate::downloader::torrent::MANUAL], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?.unwrap_or_default(), r.get(4)?)))?.collect::<Result<_, _>>()?;
                    Ok(v)
                })
                .map_err(db_err)?;
            let engine = crate::downloader::torrent::running();
            let list: Vec<Value> = rows
                .into_iter()
                .map(|(did, title, status, message, reference)| {
                    let t = engine.as_ref().and_then(|e| e.info(crate::downloader::torrent::hash_of(&reference)?));
                    json!({"id": did, "title": title, "status": status, "message": message,
                        "progress_text": t.as_ref().map(crate::downloader::torrent::summary), "torrent": t})
                })
                .collect();
            let st = core.settings();
            Ok(Reply::json(&json!({
                "enabled": st.torrent_enabled,
                "running": engine.is_some(),
                "port": engine.as_ref().and_then(|e| e.port),
                "folder": crate::downloader::torrent::download_dir(core).to_string_lossy(),
                "torrents": list,
            })))
        }
        ("POST", ["torrents"]) => {
            req.admin()?;
            use crate::downloader::torrent::Source;
            let is_file = req
                .header("content-type")
                .map(|c| {
                    c.starts_with("application/x-bittorrent")
                        || c.starts_with("application/octet-stream")
                })
                .unwrap_or(false);
            let (src, label) = if is_file {
                if req.body.is_empty() {
                    return Err(bad("Send the .torrent file as the body"));
                }
                (
                    Source::File(req.body.clone()),
                    req.q("name")
                        .unwrap_or("")
                        .trim_end_matches(".torrent")
                        .to_string(),
                )
            } else {
                let b = req.json()?;
                let link = s_str(&b, "link")
                    .or_else(|| s_str(&b, "magnet"))
                    .or_else(|| s_str(&b, "url"))
                    .ok_or_else(|| bad("Send {\"link\": \"magnet:?xt=…\"} or a .torrent file"))?;
                (Source::Link(link), String::new())
            };
            let (did, job) = crate::tasks::add_torrent(core, src, &label).map_err(bad)?;
            Ok(Reply::json_with(202, &json!({"id": did, "job_id": job})))
        }
        ("POST", ["torrents", did, action]) => {
            req.admin()?;
            let did = id(did)?;
            let msg = match *action {
                "pause" => crate::downloader::torrent::set_paused(core, did, true),
                "resume" => crate::downloader::torrent::set_paused(core, did, false),
                "remove" => {
                    let b = req.json()?;
                    let delete_files = b
                        .get("delete_files")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    crate::downloader::torrent::remove_download(core, did, delete_files)
                }
                _ => return Err(Reply::not_found()),
            }
            .map_err(bad)?;
            Ok(Reply::json(&json!({"message": msg})))
        }
        ("GET", ["indexers"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::downloader::indexers::list(db)
                .into_iter()
                .map(|ix| {
                    let has = !ix.api_key.is_empty();
                    let mut v = serde_json::to_value(ix).unwrap();
                    v["has_api_key"] = json!(has);
                    v
                })
                .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("PATCH", ["indexers", xid]) => {
            req.admin()?;
            let xid = id(xid)?;
            let mut ix = crate::downloader::indexers::list(db)
                .into_iter()
                .find(|i| i.id == xid)
                .ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            let (old_url, old_kind) = (ix.url.clone(), ix.kind.clone());
            if let Some(v) = s_str(&b, "name") {
                ix.name = v;
            }
            if let Some(v) = s_str(&b, "kind") {
                ix.kind = v;
            }
            if let Some(v) = s_str(&b, "url") {
                ix.url = v;
            }
            if let Some(v) = s_str(&b, "categories") {
                ix.categories = v;
            }
            // A saved key is never sent to a new address: changing the address or type needs the key again.
            if ix.url != old_url || ix.kind != old_kind {
                ix.api_key.clear();
            }
            if let Some(v) = s_str(&b, "api_key").filter(|v| !v.is_empty()) {
                ix.api_key = v;
            }
            if let Some(v) = b["priority"].as_i64() {
                ix.priority = v;
            }
            if let Some(v) = b["enabled"].as_bool() {
                ix.enabled = v;
            }
            crate::downloader::indexers::save(db, &ix).map_err(bad)?;
            Ok(Reply::ok())
        }
        ("POST", ["indexers"]) => {
            req.admin()?;
            let ix: crate::downloader::indexers::Indexer = serde_json::from_value(with_defaults(req.json()?, json!({"id": 0, "enabled": true, "priority": 0, "source": "manual", "categories": "7030"}))).map_err(bad)?;
            let mut ix = ix;
            ix.id = 0;
            ix.api_key = s_str(&req.json()?, "api_key").unwrap_or_default();
            Ok(Reply::json_with(
                201,
                &json!({"id": crate::downloader::indexers::save(db, &ix).map_err(bad)?}),
            ))
        }
        ("DELETE", ["indexers", xid]) => {
            req.admin()?;
            crate::downloader::indexers::delete(db, id(xid)?);
            Ok(Reply::ok())
        }
        ("POST", ["indexers", xid, "test"]) => {
            req.admin()?;
            let xid = id(xid)?;
            let ix = crate::downloader::indexers::list(db)
                .into_iter()
                .find(|i| i.id == xid)
                .ok_or_else(Reply::not_found)?;
            Ok(Reply::json(
                &json!({"message": crate::downloader::indexers::test(&ix).map_err(bad)?}),
            ))
        }
        ("POST", ["indexers", "sync-prowlarr"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::prowlarr_sync(core)}),
            ))
        }
        ("GET", ["clients"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::downloader::clients::list(db)
                .into_iter()
                .map(|cl| {
                    let (hp, hk) = (!cl.password.is_empty(), !cl.api_key.is_empty());
                    let mut v = serde_json::to_value(cl).unwrap();
                    v["has_password"] = json!(hp);
                    v["has_api_key"] = json!(hk);
                    v
                })
                .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("PATCH", ["clients", cid]) => {
            req.admin()?;
            let cid = id(cid)?;
            let mut cl = crate::downloader::clients::list(db)
                .into_iter()
                .find(|c| c.id == cid)
                .ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            let (old_url, old_kind) = (cl.url.clone(), cl.kind.clone());
            for (k, slot) in [
                ("name", &mut cl.name),
                ("kind", &mut cl.kind),
                ("url", &mut cl.url),
                ("username", &mut cl.username),
                ("category", &mut cl.category),
                ("directory", &mut cl.directory),
            ] {
                if let Some(v) = s_str(&b, k) {
                    *slot = v;
                }
            }
            // A saved password or key is never sent to a new address: changing the address or type needs them again.
            if cl.url != old_url || cl.kind != old_kind {
                cl.password.clear();
                cl.api_key.clear();
            }
            // Secrets change only when a new value is sent; "clear" removes them.
            for (k, slot) in [("password", &mut cl.password), ("api_key", &mut cl.api_key)] {
                match s_str(&b, k).as_deref() {
                    Some("clear") => slot.clear(),
                    Some(v) if !v.is_empty() => *slot = v.to_string(),
                    _ => {}
                }
            }
            if let Some(v) = b["priority"].as_i64() {
                cl.priority = v;
            }
            if let Some(v) = b["enabled"].as_bool() {
                cl.enabled = v;
            }
            crate::downloader::clients::save(db, &cl).map_err(bad)?;
            Ok(Reply::ok())
        }
        ("POST", ["clients"]) => {
            req.admin()?;
            let body = req.json()?;
            let mut cl: crate::downloader::clients::Client = serde_json::from_value(with_defaults(body.clone(), json!({"id": 0, "enabled": true, "priority": 0, "url": "", "username": "", "category": "comics", "directory": ""}))).map_err(bad)?;
            cl.id = 0;
            cl.password = s_str(&body, "password").unwrap_or_default();
            cl.api_key = s_str(&body, "api_key").unwrap_or_default();
            Ok(Reply::json_with(
                201,
                &json!({"id": crate::downloader::clients::save(db, &cl).map_err(bad)?}),
            ))
        }
        ("DELETE", ["clients", cid]) => {
            req.admin()?;
            crate::downloader::clients::delete(db, id(cid)?);
            Ok(Reply::ok())
        }
        ("POST", ["clients", cid, "test"]) => {
            req.admin()?;
            let cid = id(cid)?;
            let cl = crate::downloader::clients::list(db)
                .into_iter()
                .find(|c| c.id == cid)
                .ok_or_else(Reply::not_found)?;
            Ok(Reply::json(
                &json!({"message": crate::downloader::clients::test(&cl).map_err(bad)?}),
            ))
        }
        ("GET", ["pull-list"]) => {
            req.admin()?;
            let week = req
                .q("week")
                .and_then(|w| chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").ok())
                .unwrap_or_else(|| chrono::Local::now().date_naive());
            let rows: Vec<Value> = crate::downloader::watch::pull_list(core, week)
                .into_iter()
                .map(|r| json!({"id": r.id, "series_name": r.series_name, "number": r.number, "store_date": r.store_date, "comicvine_issue_id": r.cv_issue, "comicvine_volume_id": r.cv_volume, "series_id": r.series_id, "issue_status": r.issue_status, "issue_id": r.issue_id}))
                .collect();
            Ok(Reply::json(
                &json!({"week": crate::downloader::watch::week_start(week).to_string(), "releases": rows}),
            ))
        }
        ("POST", ["pull-list", "refresh"]) => {
            req.admin()?;
            let week = req
                .q("week")
                .and_then(|w| chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").ok())
                .unwrap_or_else(|| chrono::Local::now().date_naive());
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::pull_list(core, week)}),
            ))
        }
        ("GET", ["comicvine", "search"]) => {
            req.admin()?;
            let cv = crate::metadata::comicvine::ComicVine::from_settings(db, &core.settings())
                .map_err(bad)?;
            let vols = cv.search_volumes(req.q("q").unwrap_or("")).map_err(bad)?;
            let rows: Vec<Value> = vols.iter().map(|v| json!({"id": v.id, "name": v.name, "start_year": v.start_year, "publisher": v.publisher, "count_of_issues": v.count_of_issues, "image": v.image_url})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["watchlist"]) => {
            req.admin()?;
            let b = req.json()?;
            let cvid = s_str(&b, "comicvine_id").ok_or_else(|| bad("comicvine_id is required"))?;
            let cv = crate::metadata::comicvine::ComicVine::from_settings(db, &core.settings())
                .map_err(bad)?;
            let vol = cv.volume(&cvid).map_err(bad)?;
            let want = match b["want"].as_str() {
                Some("all") => crate::downloader::watch::WantMode::AllMissing,
                Some("future") => crate::downloader::watch::WantMode::FutureOnly,
                _ => crate::downloader::watch::WantMode::Keep,
            };
            let sid = crate::downloader::watch::watch_volume(
                core,
                &vol,
                b["type"].as_str().unwrap_or("ongoing"),
                want,
            )
            .map_err(bad)?;
            Ok(Reply::json_with(201, &json!({"series_id": sid})))
        }
        ("GET", ["arcs"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::downloader::watch::arcs(core).into_iter().map(|a| json!({"id": a.id, "name": a.name, "publisher": a.publisher, "comicvine_id": a.comicvine_id, "total": a.total, "owned": a.owned, "use_arc_folder": a.use_arc_folder, "want_missing": a.want_missing})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["arcs"]) => {
            req.admin()?;
            let b = req.json()?;
            let aid = crate::downloader::watch::create_arc(
                core,
                &s_str(&b, "name").unwrap_or_else(|| "New arc".into()),
                &s_str(&b, "publisher").unwrap_or_default(),
                s_str(&b, "comicvine_id").as_deref(),
            )
            .map_err(bad)?;
            if b.get("comicvine_id").is_some() {
                crate::tasks::refresh_arc(core, aid);
            }
            Ok(Reply::json_with(201, &json!({"id": aid})))
        }
        ("GET", ["arcs", aid]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::downloader::watch::arc_issues(core, id(aid)?).into_iter().map(|i| json!({"position": i.position, "series_name": i.series_name, "number": i.number, "book_id": i.book_id, "status": i.status})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["arcs", aid, "refresh"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::refresh_arc(core, id(aid)?)}),
            ))
        }
        ("PATCH", ["arcs", aid]) => {
            req.admin()?;
            let aid = id(aid)?;
            let exists: bool = db
                .with(|c| {
                    c.query_row("SELECT COUNT(*) FROM story_arcs WHERE id=?1", [aid], |r| {
                        r.get::<_, i64>(0)
                    })
                })
                .map(|n| n > 0)
                .map_err(db_err)?;
            if !exists {
                return Err(Reply::not_found());
            }
            let b = req.json()?;
            if let Some(v) = s_str(&b, "name").filter(|v| !v.trim().is_empty()) {
                db.with(|c| {
                    c.execute(
                        "UPDATE story_arcs SET name=?2 WHERE id=?1",
                        rusqlite::params![aid, v.trim()],
                    )
                })
                .map_err(db_err)?;
            }
            if let Some(v) = b["use_arc_folder"].as_bool() {
                db.with(|c| {
                    c.execute(
                        "UPDATE story_arcs SET use_arc_folder=?2 WHERE id=?1",
                        rusqlite::params![aid, v],
                    )
                })
                .map_err(db_err)?;
            }
            if let Some(v) = b["want_missing"].as_bool() {
                db.with(|c| {
                    c.execute(
                        "UPDATE story_arcs SET want_missing=?2 WHERE id=?1",
                        rusqlite::params![aid, v],
                    )
                })
                .map_err(db_err)?;
                crate::downloader::watch::link_arc(core, aid).map_err(db_err)?;
            }
            crate::db::bump_version();
            Ok(Reply::ok())
        }
        ("DELETE", ["arcs", aid]) => {
            req.admin()?;
            let aid = id(aid)?;
            db.with(|c| c.execute("DELETE FROM story_arcs WHERE id=?1", [aid]))
                .map_err(db_err)?;
            crate::db::bump_version();
            Ok(Reply::ok())
        }
        ("POST", ["arcs", aid, "readlist"]) => {
            req.admin()?;
            let rl = crate::downloader::watch::arc_to_readlist(core, id(aid)?).map_err(bad)?;
            Ok(Reply::json_with(
                201,
                &json!({"id": rl, "message": "Created a read list in arc order"}),
            ))
        }
        ("POST", ["watchlist", "refresh"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::refresh_watchlist(core)}),
            ))
        }
        ("POST", ["rss-check"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::rss_check(core)}),
            ))
        }
        ("POST", ["downloads", "poll"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::poll_downloads(core)}),
            ))
        }
        ("POST", ["downloads", did, "fail"]) => {
            req.admin()?;
            let did = id(did)?;
            let exists: bool = db
                .with(|c| {
                    c.query_row("SELECT COUNT(*) FROM downloads WHERE id=?1", [did], |r| {
                        r.get::<_, i64>(0)
                    })
                })
                .map(|n| n > 0)
                .map_err(db_err)?;
            if !exists {
                return Err(Reply::not_found());
            }
            crate::downloader::handle_failure(core, did, "Marked as failed by you");
            Ok(Reply::ok())
        }
        ("POST", ["postprocess"]) => {
            req.admin()?;
            let b = req.json()?;
            let p = s_str(&b, "path").ok_or_else(|| bad("path is required"))?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::post_process(core, PathBuf::from(p))}),
            ))
        }
        ("POST", ["search-wanted"]) => {
            req.admin()?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::search_wanted(core)}),
            ))
        }

        // ------------------------------------------------ stats
        ("GET", ["stats"]) => {
            let access = req.access()?;
            if access.is_admin {
                let s = repo::stats(db);
                return Ok(Reply::json(
                    &json!({"libraries": s.libraries, "series": s.series, "books": s.books, "pages": s.pages, "bytes": s.bytes, "watched": s.watched, "wanted": s.wanted}),
                ));
            }
            // Other users see counts of what they can open, nothing about the rest.
            let (_, series) =
                repo::list_series(db, &access, &SeriesFilter::default(), 0, 1).map_err(db_err)?;
            let (_, books) =
                repo::list_books(db, &access, &BookFilter::default(), 0, 1).map_err(db_err)?;
            Ok(Reply::json(&json!({"series": series, "books": books})))
        }

        // ------------------------------------------------ jobs
        ("GET", ["jobs"]) => {
            req.user()?;
            Ok(Reply::json(&jobs_json(core)))
        }
        ("POST", ["jobs", jid, "cancel"]) => {
            req.admin()?;
            core.jobs.cancel(jid.parse().map_err(bad)?);
            Ok(Reply::ok())
        }

        // ------------------------------------------------ users
        ("GET", ["users"]) => {
            req.admin()?;
            let names = group_names(db);
            Ok(Reply::json(&json!(auth::list_users(db)
                .iter()
                .map(|u| admin_user_json(db, u, &names))
                .collect::<Vec<_>>())))
        }
        ("POST", ["users"]) => {
            req.admin()?;
            let b = req.json()?;
            let uid = auth::create_user(
                db,
                &s_str(&b, "username").unwrap_or_default(),
                &s_str(&b, "password").unwrap_or_default(),
                b["is_admin"].as_bool().unwrap_or(false),
            )
            .map_err(bad)?;
            Ok(Reply::json_with(201, &json!({"id": uid})))
        }
        ("PATCH", ["users", uid]) => {
            req.admin()?;
            let mut u = auth::get_user(db, id(uid)?).ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            if let Some(v) = b["is_admin"].as_bool() {
                u.is_admin = v;
            }
            if let Some(v) = b["all_libraries"].as_bool() {
                u.all_libraries = v;
            }
            if let Some(v) = b["library_ids"].as_array() {
                u.library_ids = v.iter().filter_map(|x| x.as_i64()).collect();
            }
            if b.get("age_rating_max").is_some() {
                u.age_rating_max = b["age_rating_max"].as_i64();
            }
            if let Some(v) = s_str(&b, "labels_allow") {
                u.labels_allow = v;
            }
            if let Some(v) = s_str(&b, "labels_exclude") {
                u.labels_exclude = v;
            }
            if let Some(v) = s_str(&b, "email") {
                u.email = v;
            }
            auth::update_user(db, &u).map_err(db_err)?;
            if let Some(g) = ids(&b["group_ids"]) {
                groups::set_user_groups(db, u.id, &g).map_err(db_err)?;
            }
            if let Some(pw) = s_str(&b, "password") {
                auth::set_password(db, u.id, &pw).map_err(bad)?;
            }
            Ok(Reply::ok())
        }
        ("GET", ["users", uid, "api-keys"]) => {
            req.admin()?;
            let keys: Vec<Value> = auth::list_api_keys(db, id(uid)?).iter().map(|k| json!({"id": k.id, "name": k.name, "prefix": k.prefix, "created_at": k.created_at, "last_used": k.last_used})).collect();
            Ok(Reply::json(&json!(keys)))
        }
        ("POST", ["users", uid, "api-keys"]) => {
            req.admin()?;
            let b = req.json()?;
            let key = auth::create_api_key(
                db,
                id(uid)?,
                &s_str(&b, "name").unwrap_or_else(|| "API key".into()),
            )
            .map_err(bad)?;
            Ok(Reply::json(
                &json!({"key": key, "note": "Copy this key now; it can't be shown again"}),
            ))
        }
        ("DELETE", ["users", uid, "api-keys", kid]) => {
            req.admin()?;
            let (uid, kid) = (id(uid)?, id(kid)?);
            if auth::list_api_keys(db, uid).iter().any(|k| k.id == kid) {
                auth::delete_api_key(db, kid);
            }
            Ok(Reply::ok())
        }
        ("DELETE", ["users", uid]) => {
            req.admin()?;
            auth::delete_user(db, id(uid)?).map_err(bad)?;
            Ok(Reply::ok())
        }
        ("POST", ["users", uid, "rules"]) => {
            req.admin()?;
            let (effect, field, value) = rule_body(&req.json()?)?;
            let rid =
                groups::add_rule(db, Owner::User(id(uid)?), effect, field, &value).map_err(bad)?;
            Ok(Reply::json_with(201, &json!({"id": rid})))
        }
        ("DELETE", ["users", uid, "rules", rid]) => {
            req.admin()?;
            if groups::delete_rule(db, Owner::User(id(uid)?), id(rid)?).map_err(db_err)? {
                Ok(Reply::ok())
            } else {
                Err(Reply::not_found())
            }
        }
        ("GET", ["users", uid, "visible"]) => {
            // How much a user can see once their limits and rules apply, so admins can check a setup.
            req.admin()?;
            let u = auth::get_user(db, id(uid)?).ok_or_else(Reply::not_found)?;
            let access = auth::Access::for_user(&u);
            let (_, series) =
                repo::list_series(db, &access, &SeriesFilter::default(), 0, 1).map_err(db_err)?;
            let (_, books) =
                repo::list_books(db, &access, &BookFilter::default(), 0, 1).map_err(db_err)?;
            Ok(Reply::json(
                &json!({"series": series, "books": books, "is_admin": u.is_admin}),
            ))
        }

        // ------------------------------------------------ groups and hide/allow rules (admins only)
        ("GET", ["groups"]) => {
            req.admin()?;
            let names = group_names(db);
            Ok(Reply::json(&json!(groups::list_groups(db)
                .iter()
                .map(|g| group_json(db, g, &names))
                .collect::<Vec<_>>())))
        }
        ("POST", ["groups"]) => {
            req.admin()?;
            let b = req.json()?;
            let gid = groups::create_group(
                db,
                &s_str(&b, "name").unwrap_or_default(),
                &s_str(&b, "description").unwrap_or_default(),
            )
            .map_err(bad)?;
            if let Some(m) = ids(&b["member_ids"]) {
                groups::set_members(db, gid, &m).map_err(db_err)?;
            }
            Ok(Reply::json_with(201, &json!({"id": gid})))
        }
        ("GET", ["groups", gid]) => {
            req.admin()?;
            let g = groups::get_group(db, id(gid)?).ok_or_else(Reply::not_found)?;
            Ok(Reply::json(&group_json(db, &g, &group_names(db))))
        }
        ("PATCH", ["groups", gid]) => {
            req.admin()?;
            let g = groups::get_group(db, id(gid)?).ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            if b.get("name").is_some() || b.get("description").is_some() {
                groups::update_group(
                    db,
                    g.id,
                    &s_str(&b, "name").unwrap_or(g.name.clone()),
                    &s_str(&b, "description").unwrap_or(g.description.clone()),
                )
                .map_err(bad)?;
            }
            if let Some(m) = ids(&b["member_ids"]) {
                groups::set_members(db, g.id, &m).map_err(db_err)?;
            }
            Ok(Reply::ok())
        }
        ("DELETE", ["groups", gid]) => {
            req.admin()?;
            groups::delete_group(db, id(gid)?).map_err(db_err)?;
            Ok(Reply::ok())
        }
        ("POST", ["groups", gid, "rules"]) => {
            req.admin()?;
            let (effect, field, value) = rule_body(&req.json()?)?;
            let rid =
                groups::add_rule(db, Owner::Group(id(gid)?), effect, field, &value).map_err(bad)?;
            Ok(Reply::json_with(201, &json!({"id": rid})))
        }
        ("DELETE", ["groups", gid, "rules", rid]) => {
            req.admin()?;
            if groups::delete_rule(db, Owner::Group(id(gid)?), id(rid)?).map_err(db_err)? {
                Ok(Reply::ok())
            } else {
                Err(Reply::not_found())
            }
        }
        ("GET", ["access", "options"]) => {
            // What a rule can be about, and the values to pick from (series and books are searched).
            req.admin()?;
            let fields: Vec<Value> = RuleField::ALL
                .iter()
                .map(|f| json!({"key": f.key(), "label": f.label(), "kind": f.value_kind(), "can_allow": f.can(RuleEffect::Allow), "whole_series": f.is_series_level()}))
                .collect();
            Ok(Reply::json(
                &json!({"fields": fields, "choices": groups::choices(db)}),
            ))
        }

        // ------------------------------------------------ settings
        ("GET", ["settings", "schema"]) => {
            req.admin()?;
            Ok(Reply::json(&super::schema::schema(core)))
        }
        ("GET", ["settings"]) => {
            req.admin()?;
            Ok(Reply::json(&core.settings().sanitized()))
        }
        ("PATCH", ["settings"]) => {
            req.admin()?;
            let patch = req.json()?;
            let mut v = serde_json::to_value(core.settings()).unwrap();
            if let (Some(obj), Some(p)) = (v.as_object_mut(), patch.as_object()) {
                for (k, val) in p {
                    if val.as_str() == Some("[set]") {
                        continue;
                    }
                    obj.insert(k.clone(), val.clone());
                }
            }
            let st: crate::settings::AppSettings = serde_json::from_value(v).map_err(bad)?;
            let old = core.settings();
            let startup_changed =
                (old.start_at_login, old.start_in_tray) != (st.start_at_login, st.start_in_tray);
            core.save_settings(st).map_err(db_err)?;
            if startup_changed {
                if let Err(e) = crate::sync_autostart(core) {
                    log::warn!(target: "comicscache", "{e}");
                }
            }
            Ok(Reply::json(&core.settings().sanitized()))
        }

        // ------------------------------------------------ notifications
        ("GET", ["notifications"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::notify::list(core)
                .into_iter()
                .map(|n| {
                    // Only fields known to be public are shown; everything else is reported as "[set]".
                    let config: serde_json::Map<String, Value> = n
                        .config
                        .iter()
                        .map(|(k, v)| (k.clone(), if crate::notify::is_public_field(&n.kind, k) || v.as_str().map(|s| s.is_empty()).unwrap_or(true) { v.clone() } else { json!("[set]") }))
                        .collect();
                    json!({"id": n.id, "kind": n.kind, "name": n.name, "config": config, "on_snatch": n.on_snatch, "on_download": n.on_download, "on_fail": n.on_fail, "enabled": n.enabled})
                })
                .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("PATCH", ["notifications", nid]) => {
            req.admin()?;
            let nid = id(nid)?;
            let mut n = crate::notify::list(core)
                .into_iter()
                .find(|n| n.id == nid)
                .ok_or_else(Reply::not_found)?;
            let b = req.json()?;
            if let Some(v) = s_str(&b, "name") {
                n.name = v;
            }
            if let Some(v) = s_str(&b, "kind") {
                if !crate::notify::KINDS.iter().any(|k| k.0 == v) {
                    return Err(bad("Unknown notification type"));
                }
                if v != n.kind {
                    // A new type starts clean: no settings (or secrets) carry over.
                    n.config.clear();
                }
                n.kind = v;
            }
            for k in ["on_snatch", "on_download", "on_fail", "enabled"] {
                if let Some(v) = b[k].as_bool() {
                    match k {
                        "on_snatch" => n.on_snatch = v,
                        "on_download" => n.on_download = v,
                        "on_fail" => n.on_fail = v,
                        _ => n.enabled = v,
                    }
                }
            }
            if let Some(cfg) = b["config"].as_object() {
                // If a public destination (server address, host, chat...) changes, saved secrets must be sent again.
                let destination_changed = cfg.iter().any(|(k, v)| {
                    crate::notify::is_public_field(&n.kind, k) && n.config.get(k) != Some(v)
                });
                if destination_changed {
                    n.config
                        .retain(|k, _| crate::notify::is_public_field(&n.kind, k));
                }
                for (k, v) in cfg {
                    if !crate::notify::is_known_field(&n.kind, k)
                        || v.as_str()
                            .map(|s| s.is_empty() || s == "[set]")
                            .unwrap_or(false)
                    {
                        continue;
                    }
                    n.config.insert(k.clone(), v.clone());
                }
            }
            crate::notify::save(core, &n).map_err(bad)?;
            Ok(Reply::ok())
        }
        ("POST", ["notifications"]) => {
            req.admin()?;
            let mut n: crate::notify::Notifier = serde_json::from_value(with_defaults(req.json()?, json!({"id": 0, "on_snatch": true, "on_download": true, "on_fail": true, "enabled": true, "config": {}}))).map_err(bad)?;
            if !crate::notify::KINDS.iter().any(|k| k.0 == n.kind) {
                return Err(bad("Unknown notification type"));
            }
            n.id = 0;
            let kind = n.kind.clone();
            n.config
                .retain(|k, _| crate::notify::is_known_field(&kind, k));
            Ok(Reply::json_with(
                201,
                &json!({"id": crate::notify::save(core, &n).map_err(bad)?}),
            ))
        }
        ("DELETE", ["notifications", nid]) => {
            req.admin()?;
            crate::notify::delete(core, id(nid)?);
            Ok(Reply::ok())
        }
        ("POST", ["notifications", nid, "test"]) => {
            req.admin()?;
            let nid = id(nid)?;
            let n = crate::notify::list(core)
                .into_iter()
                .find(|n| n.id == nid)
                .ok_or_else(Reply::not_found)?;
            crate::notify::deliver(
                &n,
                crate::notify::Event::Test,
                "This is a test notification from ComicsCache",
            )
            .map_err(bad)?;
            Ok(Reply::ok())
        }

        // ------------------------------------------------ maintenance
        ("POST", ["maintenance", "backup"]) => {
            req.admin()?;
            let p = crate::maintenance::default_backup_path(core);
            std::fs::create_dir_all(p.parent().unwrap()).map_err(db_err)?;
            Ok(Reply::json(
                &json!({"message": crate::maintenance::backup_database(core, &p).map_err(db_err)?}),
            ))
        }
        ("GET", ["maintenance", "backup"]) => {
            req.admin()?;
            let p = core.data_dir.join("tmp").join("download-backup.db");
            std::fs::create_dir_all(p.parent().unwrap()).map_err(db_err)?;
            crate::maintenance::backup_database(core, &p).map_err(db_err)?;
            Ok(Reply::file(
                &p,
                "application/vnd.sqlite3",
                Some("comicscache-backup.db"),
            ))
        }
        ("GET", ["maintenance", "export"]) => {
            req.admin()?;
            let p = core.data_dir.join("tmp").join("export.json");
            std::fs::create_dir_all(p.parent().unwrap()).map_err(db_err)?;
            crate::maintenance::export_json(core, &p).map_err(db_err)?;
            Ok(Reply::file(
                &p,
                "application/json",
                Some("comicscache-export.json"),
            ))
        }
        ("GET", ["maintenance", "diagnostics"]) => {
            req.admin()?;
            let p = core.data_dir.join("tmp").join("diagnostics.zip");
            std::fs::create_dir_all(p.parent().unwrap()).map_err(db_err)?;
            crate::maintenance::diagnostic_bundle(core, &p).map_err(db_err)?;
            Ok(Reply::file(
                &p,
                "application/zip",
                Some("comicscache-diagnostics.zip"),
            ))
        }
        ("GET", ["maintenance", "system"]) => {
            req.admin()?;
            Ok(Reply::json(&crate::maintenance::system_info(core)))
        }
        ("POST", ["maintenance", "mode"]) => {
            req.admin()?;
            let b = req.json()?;
            let mut st = core.settings();
            st.maintenance_mode = b["on"].as_bool().unwrap_or(!st.maintenance_mode);
            if st.maintenance_mode {
                core.jobs.cancel_all();
            }
            let on = st.maintenance_mode;
            core.save_settings(st).map_err(db_err)?;
            Ok(Reply::json(&json!({"maintenance_mode": on})))
        }
        ("POST", ["maintenance", "action", what]) => {
            req.admin()?;
            let job = match *what {
                "update-check" => crate::tasks::update_check(core),
                "thumbnails" => crate::tasks::regenerate_thumbnails(core, None),
                "hash-pages" => crate::tasks::hash_pages(core),
                "convert-cbr" | "fix-extensions" => {
                    if req.q("confirm") != Some("true") {
                        return Err(bad(
                            "Add ?confirm=true: this changes files in your libraries",
                        ));
                    }
                    crate::maintenance::require_file_changes(core).map_err(bad)?;
                    if *what == "convert-cbr" {
                        crate::tasks::convert_cbr(core, None)
                    } else {
                        crate::tasks::fix_extensions(core, None)
                    }
                }
                "reindex" => {
                    crate::repo::rebuild_index(db).map_err(db_err)?;
                    return Ok(Reply::json(&json!({"message": "Search index rebuilt"})));
                }
                _ => return Err(Reply::not_found()),
            };
            Ok(Reply::json_with(
                202,
                &json!({"job_id": job, "message": if job.is_some() { "Started; follow it under Jobs" } else { "Already running" }}),
            ))
        }
        ("GET", ["maintenance", "trash"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::maintenance::trash_items(core).into_iter().map(|t| json!({"id": t.id, "original_path": t.original_path, "size": t.size, "deleted_at": t.deleted_at})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["maintenance", "trash", tid, "restore"]) => {
            req.admin()?;
            Ok(Reply::json(
                &json!({"message": crate::maintenance::restore(core, id(tid)?).map_err(bad)?}),
            ))
        }
        ("POST", ["maintenance", "trash", "empty"]) => {
            req.admin()?;
            if req.q("confirm") != Some("true") {
                return Err(bad("Add ?confirm=true to permanently delete trashed files"));
            }
            Ok(Reply::json(
                &json!({"message": crate::maintenance::empty_trash(core).map_err(bad)?}),
            ))
        }
        ("GET", ["maintenance", "logs"]) => {
            req.admin()?;
            let limit = req.q_i64("limit").unwrap_or(200).clamp(1, 2000) as usize;
            let rows: Vec<Value> = crate::logging::tail().into_iter().rev().take(limit).map(|l| json!({"time": l.time, "level": l.level, "target": l.target, "message": l.message})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("GET", ["maintenance", "missing"]) => {
            req.admin()?;
            let rows: Vec<Value> = crate::maintenance::missing_books(core)
                .into_iter()
                .map(|(id, path)| json!({"id": id, "path": path}))
                .collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["maintenance", "import"]) => {
            req.admin()?;
            serde_json::from_slice::<Value>(&req.body)
                .map_err(|_| bad("Send a ComicsCache JSON export as the body"))?;
            let tmp = core.data_dir.join("tmp");
            std::fs::create_dir_all(&tmp).map_err(db_err)?;
            let p = tmp.join(format!(
                "import-{}.json",
                chrono::Utc::now().timestamp_millis()
            ));
            std::fs::write(&p, &req.body).map_err(db_err)?;
            let r = crate::maintenance::import_json(core, &p);
            let _ = std::fs::remove_file(&p);
            Ok(Reply::json(&json!({"message": r.map_err(bad)?})))
        }
        ("GET", ["maintenance", "backups"]) => {
            req.admin()?;
            Ok(Reply::json(&json!(list_backups(core))))
        }
        ("POST", ["maintenance", "backups", name, "restore"]) => {
            req.admin()?;
            if req.q("confirm") != Some("true") {
                return Err(bad("Add ?confirm=true: the whole database is replaced the next time ComicsCache starts"));
            }
            let dir = core.data_dir.join("backups");
            // Only plain file names from the backups folder (no folders, drive letters or hidden files).
            let ok_name = name.ends_with(".db")
                && !name.starts_with('.')
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
            let p = dir.join(name);
            if !ok_name || !p.is_file() {
                return Err(Reply::not_found());
            }
            Ok(Reply::json(
                &json!({"message": crate::maintenance::stage_restore(core, &p).map_err(bad)?}),
            ))
        }
        ("POST", ["maintenance", "duplicates", "files"]) => {
            req.admin()?;
            let c = crate::tasks::core_arc(core);
            let job = core.jobs.submit("dupes:files", "Duplicates", "Find duplicate files", crate::jobs::Priority::Low, move |job| {
                let groups = crate::maintenance::find_duplicate_files(&c, job)?;
                let rows: Vec<Value> = groups.iter().map(|g| json!({"hash": g.hash, "size": g.size, "book_ids": g.book_ids, "paths": g.paths})).collect();
                let out = json!({"finished_at": chrono::Utc::now().to_rfc3339(), "groups": rows});
                std::fs::write(c.data_dir.join("duplicate-files.json"), out.to_string()).map_err(|e| e.to_string())?;
                Ok(format!("Found {} group(s) of identical files", groups.len()))
            });
            Ok(Reply::json_with(202, &json!({"job_id": job})))
        }
        ("GET", ["maintenance", "duplicates", "files"]) => {
            req.admin()?;
            let v = std::fs::read(core.data_dir.join("duplicate-files.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .unwrap_or_else(|| json!({"finished_at": null, "groups": []}));
            Ok(Reply::json(&v))
        }
        ("GET", ["maintenance", "duplicates", "pages"]) => {
            req.admin()?;
            let min = req.q_i64("min_books").unwrap_or(3).clamp(2, 1000);
            let rows: Vec<Value> = crate::maintenance::duplicate_pages(core, min).into_iter().map(|d| json!({"hash": d.hash, "books": d.count, "size": d.size, "example_book_id": d.example_book, "example_page": d.example_index})).collect();
            Ok(Reply::json(&json!(rows)))
        }
        ("POST", ["maintenance", "duplicates", "pages", hash, "remove"]) => {
            req.admin()?;
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(bad("Expected a page hash"));
            }
            if req.q("confirm") != Some("true") {
                return Err(bad(
                    "Add ?confirm=true: this removes the page from every book that has it",
                ));
            }
            crate::maintenance::require_file_changes(core).map_err(bad)?;
            Ok(Reply::json_with(
                202,
                &json!({"job_id": crate::tasks::remove_duplicate_page(core, hash.to_ascii_lowercase())}),
            ))
        }
        _ => Err(Reply::not_found()),
    }
}

/// Fills missing keys of a JSON object with defaults (so partial request bodies deserialize).
fn with_defaults(mut v: Value, defaults: Value) -> Value {
    if let (Some(o), Some(d)) = (v.as_object_mut(), defaults.as_object()) {
        for (k, val) in d {
            o.entry(k.clone()).or_insert(val.clone());
        }
    }
    v
}

/// Database backups saved in the data folder, newest first.
fn list_backups(core: &Core) -> Vec<Value> {
    let mut rows: Vec<(std::time::SystemTime, Value)> = std::fs::read_dir(core.data_dir.join("backups"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().map(|x| x == "db").unwrap_or(false))
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let at = m.modified().ok()?;
                    let when: chrono::DateTime<chrono::Utc> = at.into();
                    Some((at, json!({"name": e.file_name().to_string_lossy(), "size": m.len(), "modified": when.to_rfc3339()})))
                })
                .collect()
        })
        .unwrap_or_default();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    rows.into_iter().map(|r| r.1).collect()
}

/// Kinds of file that can be added to a series from a client.
const UPLOAD_TYPES: &[&str] = &["cbz", "cbr", "zip", "rar", "pdf", "epub", "mobi"];

/// Saves an uploaded comic (the request body, named by ?name=) and files it into the series folder,
/// renamed by the file-name template unless ?rename=false. Nothing in the library is overwritten.
fn upload_into_series(req: &Req, series_id: i64) -> Result<String, Reply> {
    let core = req.core;
    let name = req
        .q("name")
        .map(|n| n.rsplit(['/', '\\']).next().unwrap_or("").to_string())
        .unwrap_or_default();
    let ext = Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if name.is_empty() || name.starts_with('.') || !UPLOAD_TYPES.contains(&ext.as_str()) {
        return Err(bad(format!(
            "?name= must be a file name ending in .{}",
            UPLOAD_TYPES.join(", .")
        )));
    }
    if req.body.is_empty() {
        return Err(bad("Send the file as the request body"));
    }
    // The server reads at most 64 MB of a body; a larger upload would arrive cut short.
    let declared = req
        .header("content-length")
        .and_then(|v| v.trim().parse::<usize>().ok());
    if declared.map(|n| n != req.body.len()).unwrap_or(false) || req.body.len() >= 64 * 1024 * 1024
    {
        return Err(Reply::error(413, "That file is larger than the 64 MB upload limit; copy it into the series folder instead"));
    }
    let dir = core.data_dir.join("tmp").join(format!(
        "upload-{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).map_err(db_err)?;
    let tmp = dir.join(crate::naming::sanitize_path_component(&name));
    let result = (|| {
        std::fs::write(&tmp, &req.body).map_err(|e| e.to_string())?;
        if crate::formats::sniff(&tmp).is_none() {
            return Err("That file isn't a comic or book ComicsCache can read".to_string());
        }
        crate::downloader::postprocess::import_into_series(
            core,
            &[tmp.clone()],
            series_id,
            req.q("rename") != Some("false"),
            true,
        )
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result.map_err(bad)
}
