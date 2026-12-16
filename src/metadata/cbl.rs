//! ComicRack reading lists (.cbl): parse, keep every entry in order, and match entries to books in the
//! library. Entries the library doesn't have yet stay in the list, so they can be searched for and
//! downloaded, and they link up by themselves once the book arrives.

use crate::db::{bump_version, Db};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CblEntry {
    pub series: String,
    pub number: String,
    pub volume: String,
    pub year: String,
    /// The ComicVine issue id, when the list carries one (`<Database Name="cv" Issue="…"/>`).
    pub comicvine_issue_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Cbl {
    pub name: String,
    pub entries: Vec<CblEntry>,
}

/// Turns the bytes of a .cbl file into text. ComicRack and some list editors save UTF-16 with a byte
/// order mark; everything else is UTF-8 (with or without a mark).
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |le: bool, b: &[u8]| -> String {
        let units: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(true, rest),
        [0xFE, 0xFF, rest @ ..] => utf16(false, rest),
        // UTF-16 without a mark: "<" followed by a zero byte (or the other way round).
        [b'<', 0, ..] => utf16(true, bytes),
        [0, b'<', ..] => utf16(false, bytes),
        _ => String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .to_string(),
    }
}

pub fn parse(xml: &str) -> Result<Cbl, String> {
    let xml = xml.trim_start_matches('\u{feff}').trim_start();
    // The text is already decoded, so a declaration that still names UTF-16 is dropped.
    let xml = match (xml.starts_with("<?xml"), xml.find("?>")) {
        (true, Some(end)) if xml[..end].to_ascii_lowercase().contains("utf-16") => &xml[end + 2..],
        _ => xml,
    };
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("Not a valid .cbl file: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("ReadingList") {
        return Err("Not a ComicRack reading list".into());
    }
    let name = root
        .children()
        .find(|n| n.has_tag_name("Name"))
        .and_then(|n| n.text())
        .unwrap_or("Imported list")
        .trim()
        .to_string();
    let is_cv = |d: &roxmltree::Node| {
        d.has_tag_name("Database")
            && d.attribute("Name")
                .map(|n| n.eq_ignore_ascii_case("cv") || n.eq_ignore_ascii_case("comicvine"))
                .unwrap_or(false)
    };
    let entries = root
        .descendants()
        .filter(|n| n.has_tag_name("Book"))
        .map(|b| CblEntry {
            series: b.attribute("Series").unwrap_or("").trim().to_string(),
            number: b.attribute("Number").unwrap_or("").trim().to_string(),
            volume: b.attribute("Volume").unwrap_or("").trim().to_string(),
            year: b.attribute("Year").unwrap_or("").trim().to_string(),
            comicvine_issue_id: b
                .children()
                .find(is_cv)
                .and_then(|d| d.attribute("Issue"))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        })
        .filter(|e| !e.series.is_empty())
        .collect();
    Ok(Cbl { name, entries })
}

/// A book in the library, as entry matching sees it.
struct Candidate {
    id: i64,
    number_sort: f64,
    series_year: Option<i64>,
    release_date: String,
    is_annual: bool,
}

/// Every book in the library, grouped for matching.
struct Library {
    by_key: std::collections::HashMap<String, Vec<Candidate>>,
    by_cv: std::collections::HashMap<String, i64>,
}

type BookRow = (i64, String, f64, Option<i64>, String, bool, Option<String>);

fn load_library(db: &Db) -> Library {
    let rows: Vec<BookRow> = db
        .with(|c| {
            let mut st = c.prepare("SELECT b.id, s.name, b.number_sort, s.year, b.release_date, b.is_annual, b.comicvine_id FROM books b JOIN series s ON s.id=b.series_id WHERE b.deleted_at IS NULL AND b.missing=0")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    let mut lib = Library {
        by_key: Default::default(),
        by_cv: Default::default(),
    };
    for (id, name, number_sort, series_year, release_date, is_annual, cv) in rows {
        if let Some(cv) = cv.filter(|c| !c.is_empty()) {
            lib.by_cv.insert(cv, id);
        }
        lib.by_key
            .entry(crate::naming::match_key(&name))
            .or_default()
            .push(Candidate {
                id,
                number_sort,
                series_year,
                release_date,
                is_annual,
            });
    }
    lib
}

/// The library book that best fits one entry: by ComicVine id, then series name and number (an
/// "X Annual" entry also matches annuals filed under X), preferring the series that started in the
/// entry's Volume year, then a book released in the entry's Year.
fn match_entry(lib: &Library, e: &CblEntry) -> Option<i64> {
    if let Some(id) = e
        .comicvine_issue_id
        .as_ref()
        .and_then(|cv| lib.by_cv.get(cv))
    {
        return Some(*id);
    }
    let ns = crate::naming::number_sort(&e.number);
    let key = crate::naming::match_key(&e.series);
    let mut cands: Vec<&Candidate> = lib
        .by_key
        .get(&key)
        .map(|v| {
            v.iter()
                .filter(|c| (c.number_sort - ns).abs() < 1e-6)
                .collect()
        })
        .unwrap_or_default();
    if cands.is_empty() {
        if let Some(base) = key.strip_suffix("annual") {
            cands = lib
                .by_key
                .get(base)
                .map(|v| {
                    v.iter()
                        .filter(|c| c.is_annual && (c.number_sort - ns).abs() < 1e-6)
                        .collect()
                })
                .unwrap_or_default();
        }
    } else if cands.iter().any(|c| !c.is_annual) {
        cands.retain(|c| !c.is_annual);
    }
    cands
        .iter()
        .find(|c| {
            !e.volume.is_empty()
                && c.series_year
                    .map(|y| y.to_string() == e.volume)
                    .unwrap_or(false)
        })
        .or_else(|| {
            cands
                .iter()
                .find(|c| !e.year.is_empty() && c.release_date.starts_with(&e.year))
        })
        .or_else(|| cands.first())
        .map(|c| c.id)
}

/// Finds the best book for each entry. Returns one slot per entry, in order (None = not in the library).
pub fn match_books(db: &Db, cbl: &Cbl) -> Vec<Option<i64>> {
    let lib = load_library(db);
    cbl.entries.iter().map(|e| match_entry(&lib, e)).collect()
}

/// Stores every entry of a list (replacing what was there) and puts the owned books in the read list in
/// the list's order. Returns how many entries the library has.
pub fn store_entries(db: &Db, readlist_id: i64, cbl: &Cbl) -> rusqlite::Result<usize> {
    let matches = match_books(db, cbl);
    let owned = matches.iter().filter(|m| m.is_some()).count();
    db.tx(|c| {
        c.execute("DELETE FROM readlist_entries WHERE readlist_id=?1", [readlist_id])?;
        c.execute("DELETE FROM readlist_books WHERE readlist_id=?1", [readlist_id])?;
        for (pos, (e, book)) in cbl.entries.iter().zip(&matches).enumerate() {
            let pos = pos as i64 + 1;
            c.execute(
                "INSERT INTO readlist_entries(readlist_id,position,series,number,volume,year,comicvine_issue_id,book_id) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![readlist_id, pos, e.series, e.number, e.volume, e.year, e.comicvine_issue_id, book],
            )?;
            if let Some(b) = book {
                c.execute("INSERT OR IGNORE INTO readlist_books(readlist_id,book_id,position) VALUES(?1,?2,?3)", params![readlist_id, b, pos])?;
            }
        }
        Ok(())
    })?;
    bump_version();
    Ok(owned)
}

/// One row of a reading list's table.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub position: i64,
    pub series: String,
    pub number: String,
    pub volume: String,
    pub year: String,
    pub comicvine_issue_id: Option<String>,
    /// The library's book for this entry; None while it's missing.
    pub book_id: Option<i64>,
    /// "" or the state of the last download started from the list ("Snatched", "Downloading",
    /// "Failed", …), straight from the download queue.
    pub status: String,
}

impl Entry {
    pub fn owned(&self) -> bool {
        self.book_id.is_some()
    }
    /// "Batman (2016) #12" style label.
    pub fn label(&self) -> String {
        let vol = if self.volume.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.volume)
        };
        let num = if self.number.is_empty() {
            String::new()
        } else {
            format!(" #{}", self.number)
        };
        format!("{}{vol}{num}", self.series)
    }
}

/// Links missing entries to books that have arrived since, and drops links to books that are gone.
/// Cheap when nothing is missing; called whenever a list's table is shown.
pub fn relink(db: &Db, readlist_id: i64) -> rusqlite::Result<usize> {
    let missing: Vec<(i64, i64, CblEntry)> = db.with(|c| {
        c.execute("UPDATE readlist_entries SET book_id=NULL WHERE readlist_id=?1 AND book_id IN (SELECT id FROM books WHERE deleted_at IS NOT NULL OR missing=1)", [readlist_id])?;
        let mut st = c.prepare("SELECT id,position,series,number,volume,year,comicvine_issue_id FROM readlist_entries WHERE readlist_id=?1 AND book_id IS NULL")?;
        let v = st
            .query_map([readlist_id], |r| Ok((r.get(0)?, r.get(1)?, CblEntry { series: r.get(2)?, number: r.get(3)?, volume: r.get(4)?, year: r.get(5)?, comicvine_issue_id: r.get(6)? })))?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })?;
    if missing.is_empty() {
        return Ok(0);
    }
    let lib = load_library(db);
    let found: Vec<(i64, i64, i64)> = missing
        .iter()
        .filter_map(|(id, pos, e)| match_entry(&lib, e).map(|b| (*id, *pos, b)))
        .collect();
    if found.is_empty() {
        return Ok(0);
    }
    db.tx(|c| {
        for (id, pos, book) in &found {
            c.execute("UPDATE readlist_entries SET book_id=?2 WHERE id=?1", params![id, book])?;
            c.execute("INSERT OR IGNORE INTO readlist_books(readlist_id,book_id,position) VALUES(?1,?2,?3)", params![readlist_id, book, pos])?;
        }
        Ok(())
    })?;
    bump_version();
    Ok(found.len())
}

const ENTRY_SELECT: &str = "SELECT e.readlist_id,e.id,e.position,e.series,e.number,e.volume,e.year,e.comicvine_issue_id,e.book_id,COALESCE(d.status,'') FROM readlist_entries e LEFT JOIN downloads d ON d.id=e.download_id";

fn entry_from_row(r: &rusqlite::Row) -> rusqlite::Result<(i64, Entry)> {
    Ok((
        r.get(0)?,
        Entry {
            id: r.get(1)?,
            position: r.get(2)?,
            series: r.get(3)?,
            number: r.get(4)?,
            volume: r.get(5)?,
            year: r.get(6)?,
            comicvine_issue_id: r.get(7)?,
            book_id: r.get(8)?,
            status: r.get(9)?,
        },
    ))
}

/// A list's entries in order (empty for lists that weren't imported from a .cbl file).
pub fn entries(db: &Db, readlist_id: i64) -> Vec<Entry> {
    let _ = relink(db, readlist_id);
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "{ENTRY_SELECT} WHERE e.readlist_id=?1 ORDER BY e.position, e.id"
        ))?;
        let v = st
            .query_map([readlist_id], |r| Ok(entry_from_row(r)?.1))?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

/// One entry and the read list it belongs to.
pub fn entry(db: &Db, entry_id: i64) -> Option<(i64, Entry)> {
    db.with(|c| {
        c.query_row(
            &format!("{ENTRY_SELECT} WHERE e.id=?1"),
            [entry_id],
            entry_from_row,
        )
        .optional()
    })
    .ok()
    .flatten()
}

/// Remembers the download started for an entry, so the table can show how it's going.
pub fn set_entry_download(db: &Db, entry_id: i64, download_id: i64) {
    let _ = db.with(|c| {
        c.execute(
            "UPDATE readlist_entries SET download_id=?2 WHERE id=?1",
            params![entry_id, download_id],
        )
    });
    bump_version();
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?><ReadingList><Name>Event</Name><Books><Book Series="Saga" Number="1" Volume="2012" Year="2012"><Id>x</Id><Database Name="cv" Series="1" Issue="333"/></Book><Book Series="Paper Girls" Number="2" Volume="2015" Year="2015"/></Books></ReadingList>"#;

    #[test]
    fn parses_cbl() {
        let c = parse(XML).unwrap();
        assert_eq!(c.name, "Event");
        assert_eq!(c.entries.len(), 2);
        assert_eq!(c.entries[1].series, "Paper Girls");
        assert_eq!(c.entries[0].comicvine_issue_id.as_deref(), Some("333"));
        assert_eq!(c.entries[1].comicvine_issue_id, None);
    }

    #[test]
    fn reads_utf16_files() {
        let xml = XML.replace(
            r#"<?xml version="1.0"?>"#,
            r#"<?xml version="1.0" encoding="utf-16"?>"#,
        );
        let mut le = vec![0xFF, 0xFE];
        le.extend(xml.encode_utf16().flat_map(|u| u.to_le_bytes()));
        let mut be = vec![0xFE, 0xFF];
        be.extend(xml.encode_utf16().flat_map(|u| u.to_be_bytes()));
        for bytes in [le, be] {
            let c = parse(&decode(&bytes)).unwrap();
            assert_eq!(c.entries.len(), 2);
        }
        let mut bom8 = vec![0xEF, 0xBB, 0xBF];
        bom8.extend(XML.as_bytes());
        assert_eq!(parse(&decode(&bom8)).unwrap().name, "Event");
    }

    #[test]
    fn labels_entries() {
        let e = Entry {
            id: 1,
            position: 1,
            series: "Batman".into(),
            number: "12".into(),
            volume: "2016".into(),
            year: "2017".into(),
            comicvine_issue_id: None,
            book_id: None,
            status: String::new(),
        };
        assert_eq!(e.label(), "Batman (2016) #12");
        assert!(!e.owned());
    }
}
