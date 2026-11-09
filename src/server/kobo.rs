//! Kobo eReader sync. On the Kobo, set `api_endpoint=http://<host>:<port>/kobo/<API key>` in
//! `.kobo/Kobo/Kobo eReader.conf`. EPUB books the user can see are offered as a library; reading
//! position syncs both ways. Requests ComicCollect doesn't handle get an empty answer.

use super::{Handled, Reply, Req};
use crate::models::Book;
use crate::repo;
use serde_json::{json, Value};

/// Stable per-book UUID used as the Kobo entitlement id.
pub fn uuid_for(book_id: i64) -> String {
    format!("00000000-0000-4000-8000-{book_id:012x}")
}

pub fn book_id_from(uuid: &str) -> Option<i64> {
    let tail = uuid.rsplit('-').next()?;
    i64::from_str_radix(tail, 16).ok()
}

fn base(req: &Req, key: &str) -> String {
    format!("{}/kobo/{key}", req.base_url)
}

fn metadata(req: &Req, key: &str, b: &Book, series: &str) -> Value {
    let id = uuid_for(b.id);
    let authors: Vec<Value> = crate::models::split_list(&b.writers).into_iter().map(|a| json!({"Name": a})).collect();
    json!({
        "Categories": ["00000000-0000-0000-0000-000000000001"],
        "Contributors": crate::models::split_list(&b.writers),
        "ContributorRoles": authors,
        "CoverImageId": id,
        "CrossRevisionId": id,
        "CurrentDisplayPrice": {"CurrencyCode": "USD", "TotalAmount": 0},
        "CurrentLoveDisplayPrice": {"TotalAmount": 0},
        "Description": b.summary,
        "DownloadUrls": [{"Format": "EPUB3", "Size": b.size, "Url": format!("{}/v1/books/{id}/file/epub", base(req, key)), "Platform": "Generic"}, {"Format": "EPUB", "Size": b.size, "Url": format!("{}/v1/books/{id}/file/epub", base(req, key)), "Platform": "Generic"}],
        "EntitlementId": id,
        "ExternalIds": [],
        "Genre": "00000000-0000-0000-0000-000000000001",
        "IsEligibleForKoboLove": false,
        "IsInternetArchive": false,
        "IsPreOrder": false,
        "IsSocialEnabled": true,
        "Language": "en",
        "PhoneticPronunciations": {},
        "PublicationDate": if b.release_date.is_empty() { "2000-01-01T00:00:00Z".to_string() } else { format!("{}T00:00:00Z", &b.release_date[..b.release_date.len().min(10)]) },
        "Publisher": {"Imprint": "", "Name": b.publisher},
        "RevisionId": id,
        "Series": {"Name": series, "Number": b.number, "NumberFloat": b.number_sort, "Id": format!("series-{}", b.series_id)},
        "Title": if b.title.is_empty() { b.file_name.rsplit_once('.').map(|x| x.0).unwrap_or(&b.file_name).to_string() } else { b.title.clone() },
        "WorkId": id,
        "Isbn": b.isbn,
    })
}

fn reading_state(req: &Req, b: &Book) -> Value {
    let user = req.user.as_ref().map(|u| u.id).unwrap_or(0);
    let p = repo::progress(&req.core.db, user, b.id);
    let now = crate::db::now();
    let (status, pct) = match &p {
        Some(p) if p.completed => ("Finished", 100.0),
        Some(p) => ("Reading", (p.page as f64 + 1.0) * 100.0 / b.page_count.max(1) as f64),
        None => ("ReadyToRead", 0.0),
    };
    let modified = p.as_ref().map(|p| p.updated_at.clone()).unwrap_or(now.clone());
    json!({
        "EntitlementId": uuid_for(b.id),
        "Created": now,
        "LastModified": modified,
        "PriorityTimestamp": modified,
        "StatusInfo": {"LastModified": modified, "Status": status, "TimesStartedReading": if p.is_some() { 1 } else { 0 }},
        "Statistics": {"LastModified": modified, "SpentReadingMinutes": 0, "RemainingTimeMinutes": 0},
        "CurrentBookmark": {"LastModified": modified, "ProgressPercent": pct, "ContentSourceProgressPercent": pct}
    })
}

fn epub_books(req: &Req) -> Result<Vec<(Book, String)>, Reply> {
    let access = req.access()?;
    let (cards, _) = repo::list_books(&req.core.db, &access, &repo::BookFilter { format: "epub".into(), ..Default::default() }, 0, 100000).map_err(|e| Reply::error(500, &e.to_string()))?;
    Ok(cards.into_iter().map(|c| (c.book, c.series_name)).collect())
}

pub fn handle(req: &Req, key: &str, rest: &[&str]) -> Handled {
    if req.user.is_none() {
        return Err(Reply::error(401, "Unknown API key in the Kobo address"));
    }
    let b = base(req, key);
    match (req.method.as_str(), rest) {
        ("GET", ["v1", "initialization"]) => {
            let img = format!("{b}/v1/books/{{ImageId}}/thumbnail/{{Width}}/{{Height}}/false/image.jpg");
            let imgq = format!("{b}/v1/books/{{ImageId}}/thumbnail/{{Width}}/{{Height}}/{{Quality}}/{{IsGreyscale}}/image.jpg");
            Ok(Reply::json(&json!({"Resources": {
                "library_sync": format!("{b}/v1/library/sync"),
                "library_items": format!("{b}/v1/user/library"),
                "image_host": req.base_url,
                "image_url_template": img,
                "image_url_quality_template": imgq,
                "reading_state": format!("{b}/v1/library/{{Ids}}/state"),
                "book": format!("{b}/v1/products/books/{{ProductId}}"),
                "user_profile": format!("{b}/v1/user/profile"),
                "kobo_subscriptions_enabled": "False",
                "store_host": "",
                "affiliaterequest": format!("{b}/v1/affiliate")
            }})).with_header("x-kobo-apitoken", "e30="))
        }
        ("GET", ["v1", "library", "sync"]) => {
            // Offer every visible EPUB; unchanged ones are re-sent as "changed" entitlements, which Kobo treats idempotently.
            let synced_key = format!("kobo_synced_{}", req.user.as_ref().unwrap().id);
            let before: Vec<i64> = req.core.db.setting(&synced_key).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            let books = epub_books(req)?;
            let mut out = Vec::new();
            for (bk, series) in &books {
                let ent = json!({
                    "BookEntitlement": {"Accessibility": "Full", "ActivePeriod": {"From": crate::db::now()}, "Created": crate::db::now(), "CrossRevisionId": uuid_for(bk.id), "Id": uuid_for(bk.id), "IsHiddenFromArchive": false, "IsLocked": false, "IsRemoved": false, "LastModified": crate::db::now(), "OriginCategory": "Imported", "RevisionId": uuid_for(bk.id), "Status": "Active"},
                    "BookMetadata": metadata(req, key, bk, series),
                    "ReadingState": reading_state(req, bk)
                });
                out.push(if before.contains(&bk.id) { json!({"ChangedEntitlement": ent}) } else { json!({"NewEntitlement": ent}) });
            }
            let ids: Vec<i64> = books.iter().map(|(b, _)| b.id).collect();
            let _ = req.core.db.set_setting(&synced_key, &serde_json::to_string(&ids).unwrap());
            Ok(Reply::json(&json!(out)).with_header("x-kobo-synctoken", "comiccollect"))
        }
        ("GET", ["v1", "library", id, "metadata"]) => {
            let bid = book_id_from(id).ok_or_else(Reply::not_found)?;
            let c = super::api::visible_book(req, bid)?;
            Ok(Reply::json(&json!([metadata(req, key, &c.book, &c.series_name)])))
        }
        ("GET", ["v1", "library", id, "state"]) => {
            let bid = book_id_from(id).ok_or_else(Reply::not_found)?;
            let c = super::api::visible_book(req, bid)?;
            Ok(Reply::json(&json!([reading_state(req, &c.book)])))
        }
        ("PUT", ["v1", "library", id, "state"]) => {
            let bid = book_id_from(id).ok_or_else(Reply::not_found)?;
            let c = super::api::visible_book(req, bid)?;
            let body = req.json()?;
            let st = &body["ReadingStates"][0];
            let pct = st["CurrentBookmark"]["ProgressPercent"].as_f64().unwrap_or(0.0);
            let finished = st["StatusInfo"]["Status"].as_str() == Some("Finished") || pct >= 99.5;
            let page = ((c.book.page_count.max(1) as f64) * pct / 100.0).floor() as i64;
            let uid = req.user.as_ref().unwrap().id;
            repo::set_progress(&req.core.db, uid, bid, page.min(c.book.page_count - 1).max(0), finished, &json!({"kobo": st["CurrentBookmark"]}).to_string(), "Kobo").map_err(|e| Reply::error(500, &e.to_string()))?;
            Ok(Reply::json(&json!({"RequestResult": "Success", "UpdateResults": [{"EntitlementId": id, "CurrentBookmarkResult": {"Result": "Success"}, "StatisticsResult": {"Result": "Success"}, "StatusInfoResult": {"Result": "Success"}}]})))
        }
        ("GET", ["v1", "books", id, "file", _]) => {
            let bid = book_id_from(id).ok_or_else(Reply::not_found)?;
            let c = super::api::visible_book(req, bid)?;
            Ok(Reply::file(std::path::Path::new(&c.book.path), "application/epub+zip", Some(&c.book.file_name)))
        }
        ("GET", ["v1", "books", id, "thumbnail", ..]) => {
            let bid = book_id_from(id).ok_or_else(Reply::not_found)?;
            super::api::visible_book(req, bid)?;
            super::api::thumb_reply(req.core, Some(bid), None)
        }
        ("DELETE", ["v1", "library", _id]) => Ok(Reply::no_content()),
        // Analytics, store pages, deals and the rest: answer politely with nothing.
        ("GET", _) => Ok(Reply::json(&json!({}))),
        _ => Ok(Reply::json(&json!({"RequestResult": "Success"}))),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uuids_round_trip() {
        let u = super::uuid_for(12345);
        assert_eq!(u.len(), 36);
        assert_eq!(super::book_id_from(&u), Some(12345));
    }
}
