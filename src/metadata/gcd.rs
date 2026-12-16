//! Grand Comics Database (comics.org) lookups, used to fill gaps ComicVine leaves.

use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct GcdSeries {
    pub id: String,
    pub name: String,
    pub year_began: Option<i64>,
    pub publisher: String,
    pub issue_count: Option<i64>,
    pub notes: String,
}

/// The numeric id at the end of a GCD API address like `.../api/series/207394/?format=json`.
fn id_from_api_url(url: &str) -> String {
    url.split('?')
        .next()
        .unwrap_or("")
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

fn parse_series(v: &Value) -> GcdSeries {
    let id = id_from_api_url(v["api_url"].as_str().unwrap_or(""));
    GcdSeries {
        id: if id.is_empty() {
            v["id"].to_string()
        } else {
            id
        },
        name: v["name"].as_str().unwrap_or("").to_string(),
        year_began: v["year_began"].as_i64(),
        publisher: v["publisher"]
            .as_str()
            .map(id_from_api_url)
            .unwrap_or_default(),
        issue_count: v["issue_count"]
            .as_i64()
            .or_else(|| v["active_issues"].as_array().map(|a| a.len() as i64)),
        notes: v["notes"].as_str().unwrap_or("").to_string(),
    }
}

/// Searches GCD series whose name contains `name` (the API pages results; up to 5 pages are read,
/// stopping early once an exact name match turns up). `year` is used to rank, not to filter.
pub fn search_series(name: &str, year: Option<i64>) -> Result<Vec<GcdSeries>, String> {
    let mut url = Some(format!(
        "https://www.comics.org/api/series/name/{}/?format=json",
        urlencoding::encode(name)
    ));
    let key = crate::naming::match_key(name);
    let mut out = Vec::new();
    let mut pages = 0;
    while let Some(u) = url.take() {
        let body = crate::http::get_text(&u, Duration::from_millis(1500))?;
        let v: Value = serde_json::from_str(&body)
            .map_err(|e| format!("comics.org sent something unexpected: {e}"))?;
        let arr = v["results"]
            .as_array()
            .cloned()
            .or_else(|| v.as_array().cloned())
            .unwrap_or_default();
        out.extend(arr.iter().map(parse_series));
        pages += 1;
        if pages >= 5 || out.iter().any(|s| crate::naming::match_key(&s.name) == key) {
            break;
        }
        url = v["next"].as_str().map(|s| s.to_string());
    }
    if let Some(y) = year {
        out.sort_by_key(|s| s.year_began.map(|b| (b - y).abs()).unwrap_or(1000));
    }
    Ok(out)
}

fn publisher_name(api_url: &str) -> Option<String> {
    if !api_url.starts_with("http") {
        return None;
    }
    let url = if api_url.contains('?') {
        api_url.to_string()
    } else {
        format!("{api_url}?format=json")
    };
    let body = crate::http::get_text(&url, Duration::from_millis(1500)).ok()?;
    let v: Value = serde_json::from_str(&body).ok()?;
    v["name"].as_str().map(|s| s.to_string())
}

/// Fills empty series details (publisher, start year, issue count) from comics.org.
pub fn fill_series(core: &crate::ctx::Core, series_id: i64) -> Result<String, String> {
    let mut s = crate::repo::series(&core.db, series_id)
        .map_err(|e| e.to_string())?
        .ok_or("That series no longer exists")?;
    let results = search_series(&s.name, s.year)?;
    let key = crate::naming::match_key(&s.name);
    let best = results
        .into_iter()
        .find(|r| crate::naming::match_key(&r.name) == key)
        .ok_or("comics.org has no series with that name")?;
    let mut filled = Vec::new();
    if s.year.is_none() && best.year_began.is_some() {
        s.year = best.year_began;
        filled.push("year");
    }
    if s.total_issues.is_none() && best.issue_count.is_some() {
        s.total_issues = best.issue_count;
        filled.push("issue count");
    }
    if s.publisher.is_empty() {
        if let Some(name) = publisher_name(&format!(
            "https://www.comics.org/api/publisher/{}/",
            best.publisher
        )) {
            s.publisher = name;
            filled.push("publisher");
        }
    }
    if s.summary.is_empty() && !best.notes.is_empty() {
        s.summary = best.notes.clone();
        filled.push("notes");
    }
    s.gcd_id = Some(best.id.clone());
    crate::metadata::save_series_metadata(&core.db, &s).map_err(|e| e.to_string())?;
    Ok(if filled.is_empty() {
        format!(
            "Linked to comics.org series {} (nothing was missing)",
            best.id
        )
    } else {
        format!("Filled {} from comics.org", filled.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_series() {
        // Shape copied from a real comics.org reply (series search, 2026-11-09).
        let v = serde_json::json!({"api_url": "https://www.comics.org/api/series/25138/?format=json", "name": "Bone", "country": "us", "language": "en",
            "active_issues": ["https://www.comics.org/api/issue/360326/?format=json", "https://www.comics.org/api/issue/360327/?format=json"],
            "notes": "Reprints.", "year_began": 1991, "year_ended": 2004, "publisher": "https://www.comics.org/api/publisher/1115/?format=json"});
        let s = parse_series(&v);
        assert_eq!(s.id, "25138");
        assert_eq!(s.year_began, Some(1991));
        assert_eq!(s.publisher, "1115");
        assert_eq!(s.issue_count, Some(2));
        assert_eq!(
            id_from_api_url("https://www.comics.org/api/publisher/5143/?format=json"),
            "5143"
        );
    }
}
