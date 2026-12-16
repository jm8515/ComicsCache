//! Indexers: Newznab (Usenet), Torznab (torrents), raw RSS feeds, direct-download (DDL) providers,
//! and syncing indexers from Prowlarr.

use crate::db::Db;
use crate::secrets;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Indexer {
    pub id: i64,
    pub name: String,
    /// "newznab", "torznab", "rss" (raw/custom feed) or "ddl"
    pub kind: String,
    pub url: String,
    #[serde(skip_serializing)]
    pub api_key: String,
    pub categories: String,
    pub enabled: bool,
    pub priority: i64,
    pub source: String,
}

pub const KINDS: [(&str, &str); 4] = [
    ("newznab", "Newznab (Usenet)"),
    ("torznab", "Torznab (torrents)"),
    ("rss", "Raw RSS feed"),
    ("ddl", "Direct download"),
];

pub fn list(db: &Db) -> Vec<Indexer> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id,name,kind,url,api_key,categories,enabled,priority,source FROM indexers ORDER BY priority DESC, name")?;
        let v = st
            .query_map([], |r| {
                Ok(Indexer {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    url: r.get(3)?,
                    api_key: secrets::decrypt(&r.get::<_, String>(4)?),
                    categories: r.get(5)?,
                    enabled: r.get(6)?,
                    priority: r.get(7)?,
                    source: r.get(8)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn save(db: &Db, ix: &Indexer) -> Result<i64, String> {
    if ix.name.trim().is_empty() || ix.url.trim().is_empty() {
        return Err("An indexer needs a name and an address".into());
    }
    let key = secrets::encrypt(&ix.api_key);
    db.with(|c| {
        if ix.id == 0 {
            c.execute(
                "INSERT INTO indexers(name,kind,url,api_key,categories,enabled,priority,source) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![ix.name.trim(), ix.kind, ix.url.trim(), key, ix.categories, ix.enabled, ix.priority, if ix.source.is_empty() { "manual" } else { &ix.source }],
            )?;
            Ok(c.last_insert_rowid())
        } else {
            c.execute(
                "UPDATE indexers SET name=?2,kind=?3,url=?4,api_key=?5,categories=?6,enabled=?7,priority=?8 WHERE id=?1",
                params![ix.id, ix.name.trim(), ix.kind, ix.url.trim(), key, ix.categories, ix.enabled, ix.priority],
            )?;
            Ok(ix.id)
        }
    })
    .map_err(|e| e.to_string())
}

pub fn delete(db: &Db, id: i64) {
    let _ = db.with(|c| c.execute("DELETE FROM indexers WHERE id=?1", [id]));
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Release {
    pub title: String,
    pub link: String,
    pub size: i64,
    pub pub_date: String,
    pub indexer: String,
    /// "nzb", "torrent" or "ddl"
    pub kind: String,
    pub seeders: Option<i64>,
    pub priority: i64,
}

fn api_url(ix: &Indexer, params_q: &str) -> String {
    let base = ix.url.trim_end_matches('/');
    let base = if base.ends_with("/api") {
        base.to_string()
    } else {
        format!("{base}/api")
    };
    let mut u = format!("{base}?{params_q}");
    if !ix.categories.trim().is_empty() {
        u.push_str(&format!(
            "&cat={}",
            urlencoding::encode(ix.categories.trim())
        ));
    }
    if !ix.api_key.is_empty() {
        u.push_str(&format!("&apikey={}", urlencoding::encode(&ix.api_key)));
    }
    u
}

/// Parses an RSS/Newznab/Torznab feed into releases.
pub fn parse_feed(xml: &str, ix: &Indexer) -> Result<Vec<Release>, String> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{} sent a feed that isn't valid XML ({e})", ix.name))?;
    if let Some(err) = doc.descendants().find(|n| n.has_tag_name("error")) {
        return Err(format!(
            "{}: {}",
            ix.name,
            err.attribute("description").unwrap_or("error")
        ));
    }
    let default_kind = match ix.kind.as_str() {
        "torznab" => "torrent",
        "ddl" => "ddl",
        _ => "nzb",
    };
    let mut out = Vec::new();
    for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let text = |tag: &str| {
            item.children()
                .find(|c| c.tag_name().name() == tag)
                .and_then(|c| c.text())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let attr = |name: &str| {
            item.children()
                .find(|c| c.tag_name().name() == "attr" && c.attribute("name") == Some(name))
                .and_then(|c| c.attribute("value"))
                .map(|s| s.to_string())
        };
        let enclosure = item.children().find(|c| c.has_tag_name("enclosure"));
        let mut link = enclosure
            .and_then(|e| e.attribute("url"))
            .map(|s| s.to_string())
            .unwrap_or_else(|| text("link"));
        if let Some(magnet) = attr("magneturl") {
            if link.is_empty() {
                link = magnet;
            }
        }
        let size = attr("size")
            .and_then(|s| s.parse().ok())
            .or_else(|| {
                enclosure
                    .and_then(|e| e.attribute("length"))
                    .and_then(|s| s.parse().ok())
            })
            .or_else(|| text("size").parse().ok())
            .unwrap_or(0);
        let enc_type = enclosure.and_then(|e| e.attribute("type")).unwrap_or("");
        let kind = if link.starts_with("magnet:") || enc_type.contains("bittorrent") {
            "torrent"
        } else if enc_type.contains("nzb") {
            "nzb"
        } else {
            default_kind
        };
        let title = text("title");
        if title.is_empty() || link.is_empty() {
            continue;
        }
        out.push(Release {
            title,
            link,
            size,
            pub_date: text("pubDate"),
            indexer: ix.name.clone(),
            kind: kind.into(),
            seeders: attr("seeders").and_then(|s| s.parse().ok()),
            priority: ix.priority,
        });
    }
    Ok(out)
}

/// Searches one indexer for a free-text query.
pub fn search(ix: &Indexer, query: &str) -> Result<Vec<Release>, String> {
    let url = match ix.kind.as_str() {
        "newznab" | "torznab" => api_url(
            ix,
            &format!("t=search&extended=1&q={}", urlencoding::encode(query)),
        ),
        // Raw feeds and DDL providers use a URL template with {query}.
        _ => ix
            .url
            .replace("{query}", &urlencoding::encode(query))
            .replace("{apikey}", &urlencoding::encode(&ix.api_key)),
    };
    let body = crate::http::get_text(&url, Duration::from_millis(1000))?;
    let mut releases = parse_feed(&body, ix)?;
    if !matches!(ix.kind.as_str(), "newznab" | "torznab") {
        let key = crate::naming::match_key(query);
        releases.retain(|r| crate::naming::match_key(&r.title).contains(&key));
    }
    Ok(releases)
}

/// Latest releases (RSS) from one indexer.
pub fn latest(ix: &Indexer) -> Result<Vec<Release>, String> {
    let url = match ix.kind.as_str() {
        "newznab" | "torznab" => api_url(ix, "t=search&extended=1"),
        _ => ix
            .url
            .replace("{query}", "")
            .replace("{apikey}", &urlencoding::encode(&ix.api_key)),
    };
    let body = crate::http::get_text(&url, Duration::from_millis(1000))?;
    parse_feed(&body, ix)
}

/// Checks that an indexer answers (capabilities call for Newznab/Torznab).
pub fn test(ix: &Indexer) -> Result<String, String> {
    match ix.kind.as_str() {
        "newznab" | "torznab" => {
            let body = crate::http::get_text(&api_url(ix, "t=caps"), Duration::from_millis(500))?;
            if body.contains("<caps") {
                Ok(format!("{} answered correctly", ix.name))
            } else if body.contains("<error") {
                Err(format!("{} refused: check the API key", ix.name))
            } else {
                Err(format!(
                    "{} answered, but not like a {} indexer",
                    ix.name, ix.kind
                ))
            }
        }
        _ => latest(ix).map(|r| format!("{} works ({} items in the feed)", ix.name, r.len())),
    }
}

/// Copies Prowlarr's indexers in as Newznab/Torznab proxies. Existing synced entries are replaced.
pub fn sync_from_prowlarr(db: &Db, prowlarr_url: &str, api_key: &str) -> Result<usize, String> {
    if prowlarr_url.trim().is_empty() || api_key.trim().is_empty() {
        return Err("Fill in the Prowlarr address and API key first".into());
    }
    let base = prowlarr_url.trim().trim_end_matches('/');
    let r = crate::http::agent()
        .get(&format!("{base}/api/v1/indexer"))
        .set("X-Api-Key", api_key.trim())
        .call()
        .map_err(|e| {
            format!(
                "Couldn't reach Prowlarr: {}",
                crate::logging::redact(&e.to_string())
            )
        })?;
    let list: serde_json::Value = r
        .into_json()
        .map_err(|e| format!("Prowlarr sent something unexpected: {e}"))?;
    let arr = list.as_array().cloned().unwrap_or_default();
    db.with(|c| c.execute("DELETE FROM indexers WHERE source='prowlarr'", []))
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for it in arr {
        if !it["enable"].as_bool().unwrap_or(true) {
            continue;
        }
        let id = it["id"].as_i64().unwrap_or(0);
        let kind = if it["protocol"].as_str() == Some("torrent") {
            "torznab"
        } else {
            "newznab"
        };
        let ix = Indexer {
            id: 0,
            name: format!("{} (Prowlarr)", it["name"].as_str().unwrap_or("Indexer")),
            kind: kind.into(),
            url: format!("{base}/{id}/"),
            api_key: api_key.trim().to_string(),
            categories: "7030".into(),
            enabled: true,
            priority: it["priority"].as_i64().map(|p| 50 - p).unwrap_or(0),
            source: "prowlarr".into(),
        };
        save(db, &ix)?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_newznab_and_torznab() {
        let xml = r#"<?xml version="1.0"?><rss xmlns:newznab="http://www.newznab.com/DTD/2010/feeds/attributes/" xmlns:torznab="http://torznab.com/schemas/2015/feed"><channel>
          <item><title>Saga 054 (2018) (Digital)</title><link>http://x/getnzb/1</link><enclosure url="http://x/getnzb/1.nzb" length="1000" type="application/x-nzb"/><newznab:attr name="size" value="52428800"/></item>
          <item><title>Saga 055 (2018)</title><link>http://t/1</link><torznab:attr name="seeders" value="12"/><torznab:attr name="magneturl" value="magnet:?xt=urn:btih:abc"/></item>
        </channel></rss>"#;
        let ix = Indexer {
            name: "Test".into(),
            kind: "torznab".into(),
            ..Default::default()
        };
        let r = parse_feed(xml, &ix).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].kind, "nzb");
        assert_eq!(r[0].size, 52428800);
        assert_eq!(r[0].link, "http://x/getnzb/1.nzb");
        assert_eq!(r[1].seeders, Some(12));
        assert_eq!(r[1].kind, "torrent");
    }

    #[test]
    fn builds_api_urls_and_reports_errors() {
        let ix = Indexer {
            name: "N".into(),
            kind: "newznab".into(),
            url: "https://idx.example/".into(),
            api_key: "k1".into(),
            categories: "7030".into(),
            ..Default::default()
        };
        assert_eq!(
            api_url(&ix, "t=caps"),
            "https://idx.example/api?t=caps&cat=7030&apikey=k1"
        );
        assert!(parse_feed(
            r#"<error code="100" description="Incorrect user credentials"/>"#,
            &ix
        )
        .unwrap_err()
        .contains("Incorrect"));
    }

    #[test]
    fn keys_are_encrypted() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let id = save(
            &db,
            &Indexer {
                name: "A".into(),
                kind: "newznab".into(),
                url: "http://a".into(),
                api_key: "topsecret".into(),
                enabled: true,
                ..Default::default()
            },
        )
        .unwrap();
        let raw: String = db
            .with(|c| {
                c.query_row("SELECT api_key FROM indexers WHERE id=?1", [id], |r| {
                    r.get(0)
                })
            })
            .unwrap();
        assert!(!raw.contains("topsecret"));
        assert_eq!(list(&db)[0].api_key, "topsecret");
    }
}
