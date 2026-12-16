//! series.json files (the Mylar series.json schema) for third-party apps.

use crate::models::Series;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeriesJsonMeta {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub imprint: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub comicid: Option<serde_json::Value>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub description_text: Option<String>,
    #[serde(default)]
    pub description_formatted: Option<String>,
    #[serde(default)]
    pub volume: Option<i64>,
    #[serde(default)]
    pub booktype: Option<String>,
    #[serde(default)]
    pub age_rating: Option<String>,
    #[serde(default)]
    pub collects: Option<serde_json::Value>,
    #[serde(rename = "ComicImage", default)]
    pub comic_image: Option<String>,
    #[serde(default)]
    pub total_issues: Option<i64>,
    #[serde(default)]
    pub publication_run: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeriesJson {
    pub version: String,
    pub metadata: SeriesJsonMeta,
}

pub fn from_series(s: &Series) -> SeriesJson {
    let booktype = match s.series_type.as_str() {
        "tpb" => "TPB",
        "gn" => "GN",
        "oneshot" => "One-Shot",
        _ => "Print",
    };
    SeriesJson {
        version: "1.0.2".into(),
        metadata: SeriesJsonMeta {
            kind: "comicSeries".into(),
            publisher: Some(s.publisher.clone()).filter(|x| !x.is_empty()),
            imprint: None,
            name: s.name.clone(),
            comicid: s.comicvine_id.as_ref().map(|id| {
                id.parse::<i64>()
                    .map(serde_json::Value::from)
                    .unwrap_or(serde_json::Value::from(id.clone()))
            }),
            year: s.year,
            description_text: Some(s.summary.clone()).filter(|x| !x.is_empty()),
            description_formatted: None,
            volume: s.volume,
            booktype: Some(booktype.into()),
            age_rating: s.age_rating.map(|a| format!("{a}+")),
            collects: None,
            comic_image: None,
            total_issues: s.total_issues,
            publication_run: None,
            status: Some(if s.status.is_empty() {
                "Continuing".into()
            } else {
                s.status.clone()
            }),
        },
    }
}

pub fn write(folder: &Path, s: &Series) -> Result<(), String> {
    let js = serde_json::to_string_pretty(&from_series(s)).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("series.json"), js)
        .map_err(|e| format!("Couldn't write series.json: {e}"))
}

pub fn read(folder: &Path) -> Option<SeriesJson> {
    let raw = std::fs::read_to_string(folder.join("series.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Copies series.json values into a series (only filling fields that are empty).
pub fn apply(sj: &SeriesJson, s: &mut Series) {
    let m = &sj.metadata;
    if !m.name.is_empty() && s.name.is_empty() {
        s.name = m.name.clone();
    }
    if s.publisher.is_empty() {
        s.publisher = m.publisher.clone().unwrap_or_default();
    }
    if s.year.is_none() {
        s.year = m.year;
    }
    if s.volume.is_none() {
        s.volume = m.volume;
    }
    if s.summary.is_empty() {
        s.summary = m.description_text.clone().unwrap_or_default();
    }
    if s.total_issues.is_none() {
        s.total_issues = m.total_issues;
    }
    if s.status.is_empty() {
        s.status = m.status.clone().unwrap_or_default();
    }
    if s.comicvine_id.is_none() {
        s.comicvine_id = m
            .comicid
            .as_ref()
            .map(|v| v.to_string().trim_matches('"').to_string());
    }
    if s.age_rating.is_none() {
        s.age_rating = m
            .age_rating
            .as_deref()
            .and_then(crate::models::age_rating_from_text);
    }
    if let Some(bt) = &m.booktype {
        s.series_type = match bt.to_ascii_uppercase().as_str() {
            "TPB" | "HC" => "tpb",
            "GN" => "gn",
            "ONE-SHOT" => "oneshot",
            _ => "ongoing",
        }
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let s = Series {
            name: "Saga".into(),
            publisher: "Image".into(),
            year: Some(2012),
            comicvine_id: Some("49901".into()),
            series_type: "tpb".into(),
            ..Default::default()
        };
        write(dir.path(), &s).unwrap();
        let raw = std::fs::read_to_string(dir.path().join("series.json")).unwrap();
        assert!(raw.contains("\"comicid\": 49901"));
        assert!(raw.contains("\"booktype\": \"TPB\""));
        let sj = read(dir.path()).unwrap();
        let mut back = Series::default();
        apply(&sj, &mut back);
        assert_eq!(back.name, "Saga");
        assert_eq!(back.comicvine_id.as_deref(), Some("49901"));
        assert_eq!(back.series_type, "tpb");
    }
}
