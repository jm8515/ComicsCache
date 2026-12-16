//! OPDS catalogs for reader apps: v1.2 (Atom XML, with OPDS-PSE page streaming) and v2 (JSON,
//! with DiViNa page manifests and a reading-progression endpoint).

use super::api::{visible_book, visible_series};
use super::{Handled, Reply, Req};
use crate::metadata::comicinfo::xml_escape as esc;
use crate::models::*;
use crate::repo::{self, BookFilter, SeriesFilter, SeriesSort};
use serde_json::{json, Value};

const PAGE: i64 = 50;
const ATOM: &str = "application/atom+xml;profile=opds-catalog;kind=navigation;charset=utf-8";
const ACQ: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition;charset=utf-8";

fn now() -> String {
    crate::db::now()
}

fn feed(
    id: &str,
    title: &str,
    self_href: &str,
    kind: &str,
    entries: &str,
    extra_links: &str,
) -> Reply {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:opds="http://opds-spec.org/2010/catalog" xmlns:pse="http://vaemendis.net/opds-pse/ns" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:opensearch="http://a9.com/-/spec/opensearch/1.1/">
<id>{id}</id><title>{t}</title><updated>{u}</updated>
<author><name>ComicsCache</name></author>
<link rel="self" href="{s}" type="{kind}"/>
<link rel="start" href="/opds/v1.2/catalog" type="{ATOM}"/>
<link rel="search" href="/opds/v1.2/search" type="application/opensearchdescription+xml"/>
{extra_links}
{entries}
</feed>"#,
        t = esc(title),
        u = now(),
        s = esc(self_href)
    );
    Reply::text(200, kind, xml)
}

fn nav_entry(id: &str, title: &str, href: &str, content: &str, kind: &str) -> String {
    format!(
        r#"<entry><id>{}</id><title>{}</title><updated>{}</updated><content type="text">{}</content><link rel="subsection" href="{}" type="{kind}"/></entry>"#,
        esc(id),
        esc(title),
        now(),
        esc(content),
        esc(href)
    )
}

fn series_entry(c: &SeriesCard) -> String {
    let s = &c.series;
    let year = s.year.map(|y| format!(" ({y})")).unwrap_or_default();
    format!(
        r#"<entry><id>urn:comicscache:series:{id}</id><title>{t}</title><updated>{u}</updated><content type="text">{sum}</content>
<link rel="subsection" href="/opds/v1.2/series/{id}" type="{ACQ}"/>
<link rel="http://opds-spec.org/image/thumbnail" href="/api/v2/series/{id}/thumbnail" type="image/jpeg"/>
<link rel="http://opds-spec.org/image" href="/api/v2/series/{id}/thumbnail" type="image/jpeg"/></entry>"#,
        id = s.id,
        t = esc(&format!("{}{year}", s.name)),
        u = now(),
        sum = esc(&format!("{} books. {}", s.book_count, s.summary))
    )
}

fn book_entry(c: &BookCard) -> String {
    let b = &c.book;
    let title = format!("{} {}", c.series_name, b.display_title());
    let authors: String = split_list(&b.writers)
        .iter()
        .map(|a| format!("<author><name>{}</name></author>", esc(a)))
        .collect();
    let last_read = c
        .progress
        .as_ref()
        .map(|p| {
            format!(
                r#" pse:lastRead="{}" pse:lastReadDate="{}""#,
                p.page,
                esc(&p.updated_at)
            )
        })
        .unwrap_or_default();
    let stream = if b.is_text {
        String::new()
    } else {
        format!(
            r#"<link rel="http://vaemendis.net/opds-pse/stream" type="image/jpeg" pse:count="{}"{last_read} href="/opds/v1.2/books/{}/pages/{{pageNumber}}?zero_based=true"/>"#,
            b.page_count, b.id
        )
    };
    format!(
        r#"<entry><id>urn:comicscache:book:{id}</id><title>{t}</title><updated>{u}</updated>{authors}<content type="text">{sum}</content>
{issued}<link rel="http://opds-spec.org/image" href="/api/v2/books/{id}/thumbnail" type="image/jpeg"/>
<link rel="http://opds-spec.org/image/thumbnail" href="/api/v2/books/{id}/thumbnail" type="image/jpeg"/>
<link rel="http://opds-spec.org/acquisition" href="/api/v2/books/{id}/file" type="{mime}" title="{fname}"/>
{stream}</entry>"#,
        id = b.id,
        t = esc(&title),
        u = now(),
        sum = esc(&b.summary),
        issued = if b.release_date.is_empty() {
            String::new()
        } else {
            format!("<dcterms:issued>{}</dcterms:issued>", esc(&b.release_date))
        },
        mime = super::mime_for_format(&b.format),
        fname = esc(&b.file_name),
    )
}

fn paging_links(base: &str, page: i64, total: i64, sep: char) -> String {
    let mut l = String::new();
    if page > 0 {
        l.push_str(&format!(
            r#"<link rel="previous" href="{}{sep}page={}" type="{ACQ}"/>"#,
            esc(base),
            page - 1
        ));
    }
    if (page + 1) * PAGE < total {
        l.push_str(&format!(
            r#"<link rel="next" href="{}{sep}page={}" type="{ACQ}"/>"#,
            esc(base),
            page + 1
        ));
    }
    l
}

fn v1(req: &Req, rest: &[&str]) -> Handled {
    let access = req.access()?;
    let db = &req.core.db;
    let page = req.q_i64("page").unwrap_or(0).max(0);
    let err = |e: rusqlite::Error| Reply::error(500, &e.to_string());
    match rest {
        ["catalog"] | [] => {
            let mut e = String::new();
            e.push_str(&nav_entry("keep-reading", "Keep Reading", "/opds/v1.2/keep-reading", "Books you've started", ACQ));
            e.push_str(&nav_entry("on-deck", "On Deck", "/opds/v1.2/on-deck", "Next books in series you're reading", ACQ));
            e.push_str(&nav_entry("recent", "Recently Added", "/opds/v1.2/recent", "Newest books", ACQ));
            e.push_str(&nav_entry("all-series", "All Series", "/opds/v1.2/series", "Every series", ATOM));
            e.push_str(&nav_entry("libraries", "Libraries", "/opds/v1.2/libraries", "Browse by library", ATOM));
            e.push_str(&nav_entry("collections", "Collections", "/opds/v1.2/collections", "Groups of series", ATOM));
            e.push_str(&nav_entry("readlists", "Read Lists", "/opds/v1.2/readlists", "Ordered lists of books", ATOM));
            Ok(feed("urn:comicscache:catalog", "ComicsCache", "/opds/v1.2/catalog", ATOM, &e, ""))
        }
        ["search"] => Ok(Reply::text(
            200,
            "application/opensearchdescription+xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>ComicsCache</ShortName><Description>Search series and books</Description><InputEncoding>UTF-8</InputEncoding><OutputEncoding>UTF-8</OutputEncoding><Url type="application/atom+xml;profile=opds-catalog;kind=navigation" template="/opds/v1.2/series?search={searchTerms}"/></OpenSearchDescription>"#.into(),
        )),
        ["series"] => {
            let q = req.q("search").unwrap_or("").to_string();
            let f = SeriesFilter { query: q.clone(), library_id: req.q_i64("library_id"), ..Default::default() };
            let (items, total) = repo::list_series(db, &access, &f, page * PAGE, PAGE).map_err(err)?;
            let entries: String = items.iter().map(series_entry).collect();
            let base = format!("/opds/v1.2/series?search={}{}", urlencoding::encode(&q), req.q_i64("library_id").map(|l| format!("&library_id={l}")).unwrap_or_default());
            Ok(feed("urn:comicscache:series", if q.is_empty() { "All Series" } else { "Search results" }, &base, ATOM, &entries, &paging_links(&base, page, total, '&')))
        }
        ["series", id] => {
            let s = visible_series(req, id.parse().map_err(|_| Reply::not_found())?)?;
            let (items, total) = repo::list_books(db, &access, &BookFilter { series_id: Some(s.id), ..Default::default() }, page * PAGE, PAGE).map_err(err)?;
            let entries: String = items.iter().map(book_entry).collect();
            let base = format!("/opds/v1.2/series/{}", s.id);
            Ok(feed(&format!("urn:comicscache:series:{}", s.id), &s.name, &base, ACQ, &entries, &paging_links(&base, page, total, '?')))
        }
        ["libraries"] => {
            let entries: String = repo::libraries(db).into_iter().filter(|l| access.can_see_library(l.id)).map(|l| nav_entry(&format!("lib-{}", l.id), &l.name, &format!("/opds/v1.2/series?library_id={}", l.id), "Library", ATOM)).collect();
            Ok(feed("urn:comicscache:libraries", "Libraries", "/opds/v1.2/libraries", ATOM, &entries, ""))
        }
        ["collections"] => {
            let entries: String = repo::collections_for(db, &access).into_iter().map(|c| nav_entry(&format!("col-{}", c.id), &c.name, &format!("/opds/v1.2/collections/{}", c.id), &format!("{} series", c.series_count), ATOM)).collect();
            Ok(feed("urn:comicscache:collections", "Collections", "/opds/v1.2/collections", ATOM, &entries, ""))
        }
        ["collections", id] => {
            let cid: i64 = id.parse().map_err(|_| Reply::not_found())?;
            let (items, _) = repo::list_series(db, &access, &SeriesFilter { collection_id: Some(cid), ..Default::default() }, 0, 10000).map_err(err)?;
            let entries: String = items.iter().map(series_entry).collect();
            Ok(feed(&format!("urn:comicscache:collection:{cid}"), "Collection", &format!("/opds/v1.2/collections/{cid}"), ATOM, &entries, ""))
        }
        ["readlists"] => {
            let entries: String = repo::readlists_for(db, &access).into_iter().map(|r| nav_entry(&format!("rl-{}", r.id), &r.name, &format!("/opds/v1.2/readlists/{}", r.id), &format!("{} books", r.book_count), ACQ)).collect();
            Ok(feed("urn:comicscache:readlists", "Read Lists", "/opds/v1.2/readlists", ATOM, &entries, ""))
        }
        ["readlists", id] => {
            let rid: i64 = id.parse().map_err(|_| Reply::not_found())?;
            let (items, _) = repo::list_books(db, &access, &BookFilter { readlist_id: Some(rid), ..Default::default() }, 0, 10000).map_err(err)?;
            let entries: String = items.iter().map(book_entry).collect();
            Ok(feed(&format!("urn:comicscache:readlist:{rid}"), "Read list", &format!("/opds/v1.2/readlists/{rid}"), ACQ, &entries, ""))
        }
        ["keep-reading"] => {
            let entries: String = repo::keep_reading(db, &access, 50).iter().map(book_entry).collect();
            Ok(feed("urn:comicscache:keep-reading", "Keep Reading", "/opds/v1.2/keep-reading", ACQ, &entries, ""))
        }
        ["on-deck"] => {
            let entries: String = repo::on_deck(db, &access, 50).iter().map(book_entry).collect();
            Ok(feed("urn:comicscache:on-deck", "On Deck", "/opds/v1.2/on-deck", ACQ, &entries, ""))
        }
        ["recent"] => {
            let entries: String = repo::recently_added_books(db, &access, 50).iter().map(book_entry).collect();
            Ok(feed("urn:comicscache:recent", "Recently Added", "/opds/v1.2/recent", ACQ, &entries, ""))
        }
        ["books", id, "pages", n] => {
            let c = visible_book(req, id.parse().map_err(|_| Reply::not_found())?)?;
            let mut n: i64 = n.parse().map_err(|_| Reply::error(400, "Bad page number"))?;
            if req.q("zero_based") != Some("true") {
                n -= 1;
            }
            let n = n.max(0);
            // Streaming a page also records reading progress for the user (OPDS-PSE has no other channel).
            if let Some(u) = &req.user {
                let completed = n >= c.book.page_count - 1;
                let _ = repo::set_progress(db, u.id, c.book.id, n, completed, "", "opds");
            }
            // PSE readers often can't show WebP; convert unless the client says it can.
            super::api::page_reply(req, &c.book, n as usize, None)
        }
        _ => Err(Reply::not_found()),
    }
}

fn publication(c: &BookCard) -> Value {
    let b = &c.book;
    json!({
        "metadata": {
            "@type": "http://schema.org/Book",
            "identifier": format!("urn:comicscache:book:{}", b.id),
            "title": format!("{} {}", c.series_name, b.display_title()),
            "modified": now(),
            "author": split_list(&b.writers),
            "description": b.summary,
            "numberOfPages": b.page_count,
            "belongsTo": {"series": [{"name": c.series_name, "position": b.number_sort}]},
        },
        "links": [
            {"rel": "http://opds-spec.org/acquisition", "href": format!("/api/v2/books/{}/file", b.id), "type": super::mime_for_format(&b.format)},
            {"rel": "self", "href": format!("/opds/v2/books/{}/manifest", b.id), "type": "application/webpub+json"},
            {"rel": "http://www.cantook.com/api/progression", "href": format!("/opds/v2/books/{}/progression", b.id), "type": "application/vnd.readium.progression+json"}
        ],
        "images": [{"href": format!("/api/v2/books/{}/thumbnail", b.id), "type": "image/jpeg"}]
    })
}

fn v2_feed(
    title: &str,
    self_href: &str,
    navigation: Vec<Value>,
    publications: Vec<Value>,
    groups: Vec<Value>,
) -> Reply {
    let mut v = json!({
        "metadata": {"title": title, "modified": now()},
        "links": [
            {"rel": "self", "href": self_href, "type": "application/opds+json"},
            {"rel": "start", "href": "/opds/v2/catalog", "type": "application/opds+json"},
            {"rel": "search", "href": "/opds/v2/series{?query}", "type": "application/opds+json", "templated": true}
        ]
    });
    if !navigation.is_empty() {
        v["navigation"] = json!(navigation);
    }
    if !publications.is_empty() {
        v["publications"] = json!(publications);
    }
    if !groups.is_empty() {
        v["groups"] = json!(groups);
    }
    Reply::bytes(
        200,
        "application/opds+json",
        serde_json::to_vec(&v).unwrap(),
    )
}

fn nav(title: &str, href: &str) -> Value {
    json!({"title": title, "href": href, "type": "application/opds+json"})
}

fn v2(req: &Req, rest: &[&str]) -> Handled {
    let access = req.access()?;
    let db = &req.core.db;
    let err = |e: rusqlite::Error| Reply::error(500, &e.to_string());
    match rest {
        ["catalog"] | [] => {
            let navigation = vec![
                nav("All Series", "/opds/v2/series"),
                nav("Libraries", "/opds/v2/libraries"),
                nav("Collections", "/opds/v2/collections"),
                nav("Read Lists", "/opds/v2/readlists"),
            ];
            let groups = vec![
                json!({"metadata": {"title": "Keep Reading"}, "publications": repo::keep_reading(db, &access, 20).iter().map(publication).collect::<Vec<_>>()}),
                json!({"metadata": {"title": "On Deck"}, "publications": repo::on_deck(db, &access, 20).iter().map(publication).collect::<Vec<_>>()}),
                json!({"metadata": {"title": "Recently Added"}, "publications": repo::recently_added_books(db, &access, 20).iter().map(publication).collect::<Vec<_>>()}),
            ];
            Ok(v2_feed(
                "ComicsCache",
                "/opds/v2/catalog",
                navigation,
                vec![],
                groups,
            ))
        }
        ["series"] => {
            let f = SeriesFilter {
                query: req.q("query").unwrap_or("").into(),
                library_id: req.q_i64("library_id"),
                collection_id: req.q_i64("collection_id"),
                sort: SeriesSort::Name,
                ..Default::default()
            };
            let page = req.q_i64("page").unwrap_or(0).max(0);
            let (items, _) = repo::list_series(db, &access, &f, page * PAGE, PAGE).map_err(err)?;
            let navigation = items.iter().map(|c| json!({"title": c.series.name, "href": format!("/opds/v2/series/{}", c.series.id), "type": "application/opds+json", "properties": {"numberOfItems": c.series.book_count}})).collect();
            Ok(v2_feed(
                "Series",
                "/opds/v2/series",
                navigation,
                vec![],
                vec![],
            ))
        }
        ["series", id] => {
            let s = visible_series(req, id.parse().map_err(|_| Reply::not_found())?)?;
            let (items, _) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    series_id: Some(s.id),
                    ..Default::default()
                },
                0,
                10000,
            )
            .map_err(err)?;
            Ok(v2_feed(
                &s.name,
                &format!("/opds/v2/series/{}", s.id),
                vec![],
                items.iter().map(publication).collect(),
                vec![],
            ))
        }
        ["libraries"] => {
            let navigation = repo::libraries(db)
                .into_iter()
                .filter(|l| access.can_see_library(l.id))
                .map(|l| nav(&l.name, &format!("/opds/v2/series?library_id={}", l.id)))
                .collect();
            Ok(v2_feed(
                "Libraries",
                "/opds/v2/libraries",
                navigation,
                vec![],
                vec![],
            ))
        }
        ["collections"] => {
            let navigation = repo::collections_for(db, &access)
                .into_iter()
                .map(|c| nav(&c.name, &format!("/opds/v2/series?collection_id={}", c.id)))
                .collect();
            Ok(v2_feed(
                "Collections",
                "/opds/v2/collections",
                navigation,
                vec![],
                vec![],
            ))
        }
        ["readlists"] => {
            let navigation = repo::readlists_for(db, &access)
                .into_iter()
                .map(|r| nav(&r.name, &format!("/opds/v2/readlists/{}", r.id)))
                .collect();
            Ok(v2_feed(
                "Read Lists",
                "/opds/v2/readlists",
                navigation,
                vec![],
                vec![],
            ))
        }
        ["readlists", id] => {
            let (items, _) = repo::list_books(
                db,
                &access,
                &BookFilter {
                    readlist_id: Some(id.parse().map_err(|_| Reply::not_found())?),
                    ..Default::default()
                },
                0,
                10000,
            )
            .map_err(err)?;
            Ok(v2_feed(
                "Read list",
                &req.path,
                vec![],
                items.iter().map(publication).collect(),
                vec![],
            ))
        }
        ["books", id, "manifest"] => {
            let c = visible_book(req, id.parse().map_err(|_| Reply::not_found())?)?;
            let reading_order: Vec<Value> = (0..c.book.page_count).map(|i| json!({"href": format!("/api/v2/books/{}/pages/{i}", c.book.id), "type": "image/jpeg"})).collect();
            let v = json!({
                "@context": "https://readium.org/webpub-manifest/context.jsonld",
                "metadata": {"title": format!("{} {}", c.series_name, c.book.display_title()), "identifier": format!("urn:comicscache:book:{}", c.book.id), "conformsTo": "https://readium.org/webpub-manifest/profiles/divina", "numberOfPages": c.book.page_count},
                "links": [{"rel": "self", "href": format!("/opds/v2/books/{}/manifest", c.book.id), "type": "application/webpub+json"}],
                "readingOrder": reading_order
            });
            Ok(Reply::bytes(
                200,
                "application/webpub+json",
                serde_json::to_vec(&v).unwrap(),
            ))
        }
        ["books", id, "progression"] => {
            let u = req.user()?.clone();
            let c = visible_book(req, id.parse().map_err(|_| Reply::not_found())?)?;
            let total = c.book.page_count.max(1) as f64;
            if req.method == "PUT" {
                let b = req.json()?;
                let loc = &b["locator"]["locations"];
                let page = loc["position"]
                    .as_i64()
                    .map(|p| p - 1)
                    .or_else(|| {
                        loc["totalProgression"]
                            .as_f64()
                            .map(|t| (t * total).floor() as i64)
                    })
                    .unwrap_or(0);
                let completed = loc["totalProgression"]
                    .as_f64()
                    .map(|t| t >= 0.999)
                    .unwrap_or(page >= c.book.page_count - 1);
                repo::set_progress(
                    db,
                    u.id,
                    c.book.id,
                    page,
                    completed,
                    &b["locator"].to_string(),
                    b["device"]["name"].as_str().unwrap_or("opds"),
                )
                .map_err(err)?;
                return Ok(Reply::no_content());
            }
            let Some(p) = repo::progress(db, u.id, c.book.id) else {
                return Ok(Reply::no_content());
            };
            let v = json!({
                "modified": p.updated_at,
                "device": {"id": "comicscache", "name": "ComicsCache"},
                "locator": {"href": format!("/api/v2/books/{}/pages/{}", c.book.id, p.page), "type": "image/jpeg", "locations": {"position": p.page + 1, "progression": 0.0, "totalProgression": if p.completed { 1.0 } else { (p.page as f64 + 1.0) / total }}}
            });
            Ok(Reply::bytes(
                200,
                "application/vnd.readium.progression+json",
                serde_json::to_vec(&v).unwrap(),
            ))
        }
        _ => Err(Reply::not_found()),
    }
}

pub fn handle(req: &Req, rest: &[&str]) -> Handled {
    if req.user.is_none() {
        // OPDS clients expect a Basic-auth challenge.
        return Err(Reply::error(
            401,
            "Sign in with your ComicsCache username and password (or an API key as the password)",
        )
        .with_header("WWW-Authenticate", "Basic realm=\"ComicsCache\""));
    }
    match rest {
        ["v1.2", r @ ..] => v1(req, r),
        ["v2", r @ ..] => v2(req, r),
        _ => Err(Reply::not_found()),
    }
}
