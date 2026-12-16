//! KOReader progress sync (the "kosync" protocol). Point KOReader's custom sync server at
//! `http://<host>:<port>/koreader/<your API key>`; any username/password is accepted because the key
//! in the address identifies you.

use super::{Handled, Reply, Req};
use crate::repo;
use rusqlite::OptionalExtension;
use serde_json::json;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// KOReader's "partial MD5": 1 KiB samples at 0 and at 1024·4^i for i = 0..10.
pub fn partial_md5(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut ctx = md5::Context::new();
    let mut buf = [0u8; 1024];
    for i in -1i32..=10 {
        // LuaJIT shifts use the low 5 bits of the count, so i = -1 samples offset 0.
        let offset: u64 = if i < 0 { 0 } else { 1024u64 << (2 * i as u64) };
        if f.seek(SeekFrom::Start(offset)).is_err() {
            break;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        ctx.consume(&buf[..n]);
    }
    Some(format!("{:x}", ctx.finalize()))
}

/// The book KOReader means by `document`, if the user may see it. A hidden book is treated as
/// not in the library, so KOReader can't read or change its progress.
fn find_book(
    req: &Req,
    access: &crate::auth::Access,
    document: &str,
) -> Option<crate::models::Book> {
    let db = &req.core.db;
    let visible = |id: i64| repo::book_card_by_id(db, access, id).map(|c| c.book);
    let id: Option<i64> = db
        .with(|c| {
            c.query_row(
                "SELECT id FROM books WHERE koreader_hash=?1 AND deleted_at IS NULL",
                [document],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten();
    if let Some(id) = id {
        return visible(id);
    }
    // Fall back to KOReader's "file name" matching method.
    let rows: Vec<(i64, String)> = db
        .with(|c| {
            let mut st = c.prepare("SELECT id,file_name FROM books WHERE deleted_at IS NULL")?;
            let v = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    rows.into_iter()
        .filter(|(_, n)| format!("{:x}", md5::compute(n.as_bytes())) == document)
        .find_map(|(id, _)| visible(id))
}

pub fn handle(req: &Req, key: &str, rest: &[&str]) -> Handled {
    let user = crate::auth::user_for_api_key(&req.core.db, key)
        .ok_or_else(|| Reply::error(401, "Unknown API key in the sync address"))?;
    let access = crate::auth::Access::for_user(&user);
    let db = &req.core.db;
    match (req.method.as_str(), rest) {
        ("GET", ["users", "auth"]) => Ok(Reply::json(&json!({"authorized": "OK"}))),
        ("POST", ["users", "create"]) => {
            Ok(Reply::json_with(201, &json!({"username": user.username})))
        }
        ("PUT", ["syncs", "progress"]) => {
            let b = req.json()?;
            let document = b["document"].as_str().unwrap_or("").to_string();
            let book = find_book(req, &access, &document)
                .ok_or_else(|| Reply::error(404, "This book isn't in the ComicsCache library"))?;
            let pct = b["percentage"].as_f64().unwrap_or(0.0);
            let page = ((book.page_count.max(1) as f64) * pct).floor() as i64;
            let locator =
                json!({"koreader": b["progress"], "percentage": pct, "device_id": b["device_id"]})
                    .to_string();
            repo::set_progress(
                db,
                user.id,
                book.id,
                page.min(book.page_count - 1).max(0),
                pct >= 0.995,
                &locator,
                b["device"].as_str().unwrap_or("KOReader"),
            )
            .map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::json(
                &json!({"document": document, "timestamp": chrono::Utc::now().timestamp()}),
            ))
        }
        ("GET", ["syncs", "progress", document]) => {
            let Some(book) = find_book(req, &access, document) else {
                return Ok(Reply::json(&json!({})));
            };
            let Some(p) = repo::progress(db, user.id, book.id) else {
                return Ok(Reply::json(&json!({})));
            };
            let loc: serde_json::Value = serde_json::from_str(&p.locator).unwrap_or_default();
            let pct = loc["percentage"].as_f64().unwrap_or(if p.completed {
                1.0
            } else {
                (p.page as f64 + 1.0) / book.page_count.max(1) as f64
            });
            let progress = loc
                .get("koreader")
                .cloned()
                .filter(|v| !v.is_null())
                .unwrap_or(json!((p.page + 1).to_string()));
            let ts = chrono::DateTime::parse_from_rfc3339(&p.updated_at)
                .map(|d| d.timestamp())
                .unwrap_or(0);
            Ok(Reply::json(
                &json!({"document": document, "percentage": pct, "progress": progress, "device": "ComicsCache", "device_id": loc["device_id"].as_str().unwrap_or("comicscache"), "timestamp": ts}),
            ))
        }
        _ => Err(Reply::not_found()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn partial_md5_is_stable() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.bin");
        std::fs::write(&p, vec![7u8; 5000]).unwrap();
        let a = super::partial_md5(&p).unwrap();
        assert_eq!(a.len(), 32);
        assert_eq!(a, super::partial_md5(&p).unwrap());
    }
}
