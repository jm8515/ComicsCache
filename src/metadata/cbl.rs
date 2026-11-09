//! ComicRack reading lists (.cbl): parse and match entries to books in the library.

use crate::db::Db;

#[derive(Clone, Debug, PartialEq)]
pub struct CblEntry {
    pub series: String,
    pub number: String,
    pub volume: String,
    pub year: String,
}

#[derive(Clone, Debug)]
pub struct Cbl {
    pub name: String,
    pub entries: Vec<CblEntry>,
}

pub fn parse(xml: &str) -> Result<Cbl, String> {
    let xml = xml.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("Not a valid .cbl file: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("ReadingList") {
        return Err("Not a ComicRack reading list".into());
    }
    let name = root.children().find(|n| n.has_tag_name("Name")).and_then(|n| n.text()).unwrap_or("Imported list").trim().to_string();
    let entries = root
        .descendants()
        .filter(|n| n.has_tag_name("Book"))
        .map(|b| CblEntry {
            series: b.attribute("Series").unwrap_or("").to_string(),
            number: b.attribute("Number").unwrap_or("").to_string(),
            volume: b.attribute("Volume").unwrap_or("").to_string(),
            year: b.attribute("Year").unwrap_or("").to_string(),
        })
        .collect();
    Ok(Cbl { name, entries })
}

/// Finds the best book for each entry. Returns (matched book ids in order, unmatched entries).
pub fn match_books(db: &Db, cbl: &Cbl) -> (Vec<i64>, Vec<CblEntry>) {
    let rows: Vec<(i64, String, f64, Option<i64>, String)> = db
        .with(|c| {
            let mut st = c.prepare("SELECT b.id, s.name, b.number_sort, s.year, b.release_date FROM books b JOIN series s ON s.id=b.series_id WHERE b.deleted_at IS NULL")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    let mut by_key: std::collections::HashMap<String, Vec<(i64, f64, Option<i64>, String)>> = Default::default();
    for (id, name, ns, year, rd) in rows {
        by_key.entry(crate::naming::match_key(&name)).or_default().push((id, ns, year, rd));
    }
    let mut ids = Vec::new();
    let mut missing = Vec::new();
    for e in &cbl.entries {
        let key = crate::naming::match_key(&e.series);
        let ns = crate::naming::number_sort(&e.number);
        let cands: Vec<&(i64, f64, Option<i64>, String)> = by_key.get(&key).map(|v| v.iter().filter(|c| (c.1 - ns).abs() < 1e-6).collect()).unwrap_or_default();
        // Prefer the candidate whose series year matches the list's Volume (ComicRack stores the start year there).
        let best = cands
            .iter()
            .find(|c| c.2.map(|y| y.to_string() == e.volume).unwrap_or(false))
            .or_else(|| cands.iter().find(|c| !e.year.is_empty() && c.3.starts_with(&e.year)))
            .or_else(|| cands.first());
        match best {
            Some(b) if !ids.contains(&b.0) => ids.push(b.0),
            Some(_) => {}
            None => missing.push(e.clone()),
        }
    }
    (ids, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cbl() {
        let xml = r#"<?xml version="1.0"?><ReadingList><Name>Event</Name><Books><Book Series="Saga" Number="1" Volume="2012" Year="2012"><Id>x</Id></Book><Book Series="Paper Girls" Number="2" Volume="2015" Year="2015"/></Books></ReadingList>"#;
        let c = parse(xml).unwrap();
        assert_eq!(c.name, "Event");
        assert_eq!(c.entries.len(), 2);
        assert_eq!(c.entries[1].series, "Paper Girls");
    }
}
