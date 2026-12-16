//! Interface text lookup. English ships built in; other languages are JSON files with the same keys
//! placed in `<data dir>/i18n/<code>.json` (missing keys fall back to English).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

const EN: &str = include_str!("../i18n/en.json");

fn english() -> &'static HashMap<String, String> {
    static M: OnceLock<HashMap<String, String>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(EN).expect("en.json is valid"))
}

fn current() -> &'static RwLock<HashMap<String, &'static str>> {
    static C: OnceLock<RwLock<HashMap<String, &'static str>>> = OnceLock::new();
    C.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Loads a language; strings are leaked once per load so lookups can hand out `&'static str`.
pub fn set_language(data_dir: &std::path::Path, code: &str) {
    let mut map: HashMap<String, &'static str> = HashMap::new();
    if code != "en" {
        if let Ok(raw) = std::fs::read_to_string(data_dir.join("i18n").join(format!("{code}.json")))
        {
            if let Ok(m) = serde_json::from_str::<HashMap<String, String>>(&raw) {
                for (k, v) in m {
                    map.insert(k, Box::leak(v.into_boxed_str()));
                }
            }
        }
    }
    *current().write().unwrap() = map;
}

/// Looks up interface text by key.
pub fn t(key: &str) -> &'static str {
    if let Some(v) = current().read().unwrap().get(key) {
        return v;
    }
    match english().get(key) {
        Some(v) => v.as_str(),
        None => {
            debug_assert!(false, "missing i18n key {key}");
            "?"
        }
    }
}

/// Languages available: English plus any files in the i18n folder.
pub fn available(data_dir: &std::path::Path) -> Vec<String> {
    let mut v = vec!["en".to_string()];
    if let Ok(rd) = std::fs::read_dir(data_dir.join("i18n")) {
        for e in rd.flatten() {
            if let Some(stem) = e.path().file_stem().and_then(|s| s.to_str()) {
                if e.path().extension().map(|x| x == "json").unwrap_or(false) && stem != "en" {
                    v.push(stem.to_string());
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_key_used_in_the_interface_has_english_text() {
        let re = regex::Regex::new(r#"t\("([a-z0-9_]+\.[a-z0-9_.]+)"\)"#).unwrap();
        let mut missing = Vec::new();
        for e in walkdir::WalkDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
            .into_iter()
            .flatten()
        {
            if e.path().extension().map(|x| x == "rs").unwrap_or(false) {
                let src = std::fs::read_to_string(e.path()).unwrap();
                for c in re.captures_iter(&src) {
                    if !super::english().contains_key(&c[1]) {
                        missing.push(c[1].to_string());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing English text for {missing:?}");
    }

    #[test]
    fn hide_and_allow_screens_have_english_text() {
        // These keys are picked at run time, so the test above can't see them.
        let mut keys: Vec<&str> = crate::groups::RuleField::ALL
            .iter()
            .map(|f| f.i18n_key())
            .collect();
        keys.extend([
            "rule.search_series",
            "rule.search_books",
            "rule.pick_first",
            "rule.need_value",
            "rule.nothing_to_pick",
            "rule.choose",
        ]);
        for k in keys {
            assert!(super::english().contains_key(k), "missing i18n key {k}");
        }
    }

    #[test]
    fn english_loads() {
        assert_eq!(super::t("nav.home"), "Home");
    }
}
