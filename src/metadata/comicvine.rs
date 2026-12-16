//! ComicVine client: volumes, issues, story arcs and weekly releases.
//! Requests are throttled (default ≥ 1.1 s apart), retried with back-off and cached in the database.

use crate::db::Db;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::time::Duration;

const BASE: &str = "https://comicvine.gamespot.com/api";

#[derive(Clone)]
pub struct ComicVine {
    pub db: Db,
    pub api_key: String,
    pub min_interval: Duration,
    pub cache_hours: u32,
}

#[derive(Clone, Debug, Default)]
pub struct CvVolume {
    pub id: String,
    pub name: String,
    pub start_year: Option<i64>,
    pub publisher: String,
    pub count_of_issues: Option<i64>,
    pub description: String,
    pub image_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct CvIssue {
    pub id: String,
    pub volume_id: String,
    pub volume_name: String,
    pub number: String,
    pub name: String,
    pub store_date: String,
    pub cover_date: String,
    pub description: String,
}

pub fn strip_html(s: &str) -> String {
    let re = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
    re.replace_all(s, " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn parse_volume(v: &Value) -> CvVolume {
    CvVolume {
        id: s(v, "id"),
        name: s(v, "name"),
        start_year: s(v, "start_year").parse().ok(),
        publisher: v.get("publisher").map(|p| s(p, "name")).unwrap_or_default(),
        count_of_issues: v.get("count_of_issues").and_then(|x| x.as_i64()),
        description: strip_html(&s(v, "description")),
        image_url: v
            .get("image")
            .map(|i| s(i, "medium_url"))
            .unwrap_or_default(),
    }
}

pub fn parse_issue(v: &Value) -> CvIssue {
    CvIssue {
        id: s(v, "id"),
        volume_id: v.get("volume").map(|x| s(x, "id")).unwrap_or_default(),
        volume_name: v.get("volume").map(|x| s(x, "name")).unwrap_or_default(),
        number: s(v, "issue_number"),
        name: s(v, "name"),
        store_date: s(v, "store_date"),
        cover_date: s(v, "cover_date"),
        description: strip_html(&s(v, "description")),
    }
}

impl ComicVine {
    pub fn from_settings(db: &Db, st: &crate::settings::AppSettings) -> Result<ComicVine, String> {
        if st.comicvine_api_key.trim().is_empty() {
            return Err("Add your ComicVine API key in Settings → Metadata first".into());
        }
        Ok(ComicVine {
            db: db.clone(),
            api_key: st.comicvine_api_key.trim().to_string(),
            min_interval: Duration::from_millis(st.comicvine_min_interval_ms.max(1000)),
            cache_hours: st.metadata_cache_hours,
        })
    }

    /// Fetches `path` with `query` (without the key), using the cache when fresh.
    pub fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        let qs: String = query
            .iter()
            .map(|(k, v)| format!("&{k}={}", urlencoding::encode(v)))
            .collect();
        let cache_key = format!("{path}?{qs}");
        let now = chrono::Utc::now().timestamp();
        let max_age = self.cache_hours as i64 * 3600;
        let cached: Option<(String, i64)> = self
            .db
            .with(|c| {
                c.query_row(
                    "SELECT body,fetched_at FROM cv_cache WHERE key=?1",
                    [&cache_key],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
            })
            .ok()
            .flatten();
        if let Some((body, at)) = &cached {
            if now - at < max_age {
                return serde_json::from_str(body).map_err(|e| e.to_string());
            }
        }
        let url = format!("{BASE}/{path}/?api_key={}&format=json{qs}", self.api_key);
        let body = match crate::http::get_text(&url, self.min_interval) {
            Ok(b) => b,
            // Fall back to stale cache rather than failing when ComicVine is down or rate-limiting.
            Err(e) => match cached {
                Some((b, _)) => b,
                None => return Err(e),
            },
        };
        let v: Value = serde_json::from_str(&body)
            .map_err(|e| format!("ComicVine sent something unexpected: {e}"))?;
        let code = v.get("status_code").and_then(|x| x.as_i64()).unwrap_or(1);
        if code != 1 {
            return Err(format!("ComicVine error: {}", s(&v, "error")));
        }
        let _ = self.db.with(|c| {
            c.execute(
                "INSERT OR REPLACE INTO cv_cache(key,body,fetched_at) VALUES(?1,?2,?3)",
                params![cache_key, body, now],
            )
        });
        Ok(v)
    }

    pub fn search_volumes(&self, query: &str) -> Result<Vec<CvVolume>, String> {
        let v = self.get(
            "search",
            &[
                ("resources", "volume"),
                ("query", query),
                ("limit", "20"),
                (
                    "field_list",
                    "id,name,start_year,publisher,count_of_issues,image,description",
                ),
            ],
        )?;
        Ok(v["results"]
            .as_array()
            .map(|a| a.iter().map(parse_volume).collect())
            .unwrap_or_default())
    }

    pub fn volume(&self, id: &str) -> Result<CvVolume, String> {
        let v = self.get(
            &format!("volume/4050-{id}"),
            &[(
                "field_list",
                "id,name,start_year,publisher,count_of_issues,image,description",
            )],
        )?;
        Ok(parse_volume(&v["results"]))
    }

    /// Every issue of a volume (paged 100 at a time).
    pub fn volume_issues(&self, id: &str) -> Result<Vec<CvIssue>, String> {
        let mut out = Vec::new();
        let mut offset = 0;
        loop {
            let off = offset.to_string();
            let filter = format!("volume:{id}");
            let v = self.get(
                "issues",
                &[
                    ("filter", &filter),
                    ("offset", &off),
                    (
                        "field_list",
                        "id,volume,issue_number,name,store_date,cover_date",
                    ),
                    ("sort", "cover_date:asc"),
                ],
            )?;
            let page: Vec<CvIssue> = v["results"]
                .as_array()
                .map(|a| a.iter().map(parse_issue).collect())
                .unwrap_or_default();
            let total = v["number_of_total_results"].as_i64().unwrap_or(0) as usize;
            let n = page.len();
            out.extend(page);
            offset += n;
            if n == 0 || offset >= total {
                break;
            }
        }
        Ok(out)
    }

    pub fn issue(&self, id: &str) -> Result<(CvIssue, Value), String> {
        let v = self.get(&format!("issue/4000-{id}"), &[])?;
        Ok((parse_issue(&v["results"]), v["results"].clone()))
    }

    /// Issues on sale between two dates (YYYY-MM-DD), used by the pull list.
    pub fn releases_between(
        &self,
        start: &str,
        end: &str,
    ) -> Result<Vec<(CvIssue, String)>, String> {
        let mut out = Vec::new();
        let mut offset = 0;
        loop {
            let off = offset.to_string();
            let filter = format!("store_date:{start}|{end}");
            let v = self.get(
                "issues",
                &[
                    ("filter", &filter),
                    ("offset", &off),
                    (
                        "field_list",
                        "id,volume,issue_number,name,store_date,cover_date",
                    ),
                ],
            )?;
            let arr = v["results"].as_array().cloned().unwrap_or_default();
            let total = v["number_of_total_results"].as_i64().unwrap_or(0) as usize;
            for it in &arr {
                out.push((parse_issue(it), String::new()));
            }
            offset += arr.len();
            if arr.is_empty() || offset >= total || offset >= 1000 {
                break;
            }
        }
        Ok(out)
    }

    pub fn volume_publisher(&self, volume_id: &str) -> String {
        self.volume(volume_id)
            .map(|v| v.publisher)
            .unwrap_or_default()
    }

    pub fn story_arc(&self, id: &str) -> Result<(String, String, Vec<CvIssue>), String> {
        let v = self.get(
            &format!("story_arc/4045-{id}"),
            &[("field_list", "id,name,publisher,issues")],
        )?;
        let r = &v["results"];
        let issues = r["issues"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|i| CvIssue {
                        id: s(i, "id"),
                        name: s(i, "name"),
                        ..Default::default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok((
            s(r, "name"),
            r.get("publisher").map(|p| s(p, "name")).unwrap_or_default(),
            issues,
        ))
    }

    pub fn search_arcs(&self, query: &str) -> Result<Vec<(String, String, String)>, String> {
        let v = self.get(
            "search",
            &[
                ("resources", "story_arc"),
                ("query", query),
                ("limit", "20"),
                ("field_list", "id,name,publisher"),
            ],
        )?;
        Ok(v["results"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        (
                            s(x, "id"),
                            s(x, "name"),
                            x.get("publisher").map(|p| s(p, "name")).unwrap_or_default(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// Fills ComicInfo fields from a ComicVine issue record.
pub fn issue_to_comicinfo(
    ci: &mut super::comicinfo::ComicInfo,
    series: &str,
    vol_year: Option<i64>,
    publisher: &str,
    issue: &Value,
) {
    ci.set("Series", series);
    ci.set("Number", s(issue, "issue_number"));
    ci.set("Title", s(issue, "name"));
    ci.set("Summary", strip_html(&s(issue, "description")));
    ci.set("Publisher", publisher);
    if let Some(y) = vol_year {
        ci.set("Volume", y.to_string());
    }
    let date = s(issue, "cover_date");
    if date.len() >= 7 {
        ci.set("Year", &date[..4]);
        ci.set("Month", date[5..7].trim_start_matches('0'));
    }
    let mut roles: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    if let Some(people) = issue["person_credits"].as_array() {
        for p in people {
            let name = s(p, "name");
            let role = s(p, "role").to_lowercase();
            for (needle, field) in [
                ("writer", "Writer"),
                ("pencil", "Penciller"),
                ("ink", "Inker"),
                ("color", "Colorist"),
                ("letter", "Letterer"),
                ("cover", "CoverArtist"),
                ("editor", "Editor"),
                ("artist", "Penciller"),
            ] {
                if role.contains(needle) {
                    roles.entry(field).or_default().push(name.clone());
                }
            }
        }
    }
    for (k, v) in roles {
        let mut v = v;
        v.dedup();
        ci.set(k, v.join(", "));
    }
    let names = |k: &str| {
        issue[k]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| s(x, "name"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    ci.set("Characters", names("character_credits"));
    ci.set("Teams", names("team_credits"));
    ci.set("Locations", names("location_credits"));
    ci.set("StoryArc", names("story_arc_credits"));
    ci.set("Web", s(issue, "site_detail_url"));
    ci.set(
        "Notes",
        format!(
            "Tagged with ComicsCache using ComicVine data [Issue ID {}]",
            s(issue, "id")
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records() {
        let v: Value = serde_json::json!({"id": 4050, "name": "Saga", "start_year": "2012", "publisher": {"name": "Image"}, "count_of_issues": 66, "description": "<p>Space &amp; war</p>"});
        let vol = parse_volume(&v);
        assert_eq!(vol.id, "4050");
        assert_eq!(vol.start_year, Some(2012));
        assert_eq!(vol.description, "Space & war");
        let i: Value = serde_json::json!({"id": 1, "issue_number": "3", "volume": {"id": 4050, "name": "Saga"}, "cover_date": "2012-05-01", "name": "Ch 3",
            "person_credits": [{"name": "BKV", "role": "writer"}, {"name": "FS", "role": "artist, cover"}]});
        let mut ci = super::super::comicinfo::ComicInfo::default();
        issue_to_comicinfo(&mut ci, "Saga", Some(2012), "Image", &i);
        assert_eq!(ci.get("Writer"), "BKV");
        assert_eq!(ci.get("CoverArtist"), "FS");
        assert_eq!(ci.get("Month"), "5");
        assert_eq!(parse_issue(&i).volume_id, "4050");
    }
}
