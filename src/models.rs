//! Typed rows shared by the UI, the server and the background jobs.

use crate::sql::Row;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LibrarySettings {
    pub scan_on_startup: bool,
    /// Minutes between automatic scans; 0 turns interval scanning off.
    pub scan_interval_minutes: u32,
    /// Folder or file name patterns to skip (`*` and `?` wildcards).
    pub exclude_patterns: Vec<String>,
    /// File extensions the scanner picks up.
    pub file_types: Vec<String>,
    /// Folder whose files are each treated as a stand-alone one-shot series.
    pub oneshots_folder: String,
    /// Always rescan folders even when their modified time didn't change (cloud drives).
    pub force_directory_mtime: bool,
    pub empty_trash_after_scan: bool,
    pub convert_cbr_to_cbz: bool,
    pub fix_wrong_extensions: bool,
    pub import_comicinfo: bool,
    pub import_epub_metadata: bool,
    pub import_local_artwork: bool,
    /// Save each book's first page beside it as `<book name>.jpg` (also needs `allow_file_changes`).
    pub save_covers: bool,
    pub import_series_json: bool,
    pub write_series_json: bool,
    pub read_isbn_barcodes: bool,
    pub hash_files: bool,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        LibrarySettings {
            scan_on_startup: true,
            scan_interval_minutes: 60,
            exclude_patterns: vec!["#recycle".into(), "@eaDir".into(), ".*".into()],
            file_types: ["cbz", "zip", "cbr", "rar", "pdf", "epub", "mobi"].iter().map(|s| s.to_string()).collect(),
            oneshots_folder: "_oneshots".into(),
            force_directory_mtime: false,
            empty_trash_after_scan: false,
            convert_cbr_to_cbz: false,
            fix_wrong_extensions: false,
            import_comicinfo: true,
            import_epub_metadata: true,
            import_local_artwork: true,
            save_covers: false,
            import_series_json: true,
            write_series_json: false,
            read_isbn_barcodes: false,
            hash_files: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Library {
    pub id: i64,
    pub name: String,
    pub root_path: String,
    pub settings: LibrarySettings,
    pub last_scan: Option<String>,
}

impl Library {
    pub const COLS: &'static str = "id,name,root_path,settings_json,last_scan";
    pub fn from_row(r: &Row) -> crate::sql::Result<Self> {
        let js: String = r.get(3)?;
        Ok(Library {
            id: r.get(0)?,
            name: r.get(1)?,
            root_path: r.get(2)?,
            settings: serde_json::from_str(&js).unwrap_or_default(),
            last_scan: r.get(4)?,
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Series {
    pub id: i64,
    pub library_id: Option<i64>,
    pub folder_path: String,
    pub name: String,
    pub sort_name: String,
    pub year: Option<i64>,
    pub volume: Option<i64>,
    pub publisher: String,
    pub status: String,
    pub summary: String,
    pub age_rating: Option<i64>,
    pub language: String,
    pub reading_direction: String,
    pub genres: String,
    pub tags: String,
    pub labels: String,
    pub total_issues: Option<i64>,
    pub cover_book_id: Option<i64>,
    pub comicvine_id: Option<String>,
    pub gcd_id: Option<String>,
    pub monitored: bool,
    pub paused: bool,
    pub series_type: String,
    pub locked: bool,
    pub book_count: i64,
    pub missing: bool,
    pub last_refreshed: Option<String>,
}

impl Series {
    pub const COLS: &'static str = "s.id,s.library_id,s.folder_path,s.name,s.sort_name,s.year,s.volume,s.publisher,s.status,s.summary,s.age_rating,s.language,s.reading_direction,s.genres,s.tags,s.labels,s.total_issues,s.cover_book_id,s.comicvine_id,s.gcd_id,s.monitored,s.paused,s.series_type,s.locked,s.book_count,s.missing,s.last_refreshed";
    pub fn from_row(r: &Row) -> crate::sql::Result<Self> {
        Ok(Series {
            id: r.get(0)?,
            library_id: r.get(1)?,
            folder_path: r.get(2)?,
            name: r.get(3)?,
            sort_name: r.get(4)?,
            year: r.get(5)?,
            volume: r.get(6)?,
            publisher: r.get(7)?,
            status: r.get(8)?,
            summary: r.get(9)?,
            age_rating: r.get(10)?,
            language: r.get(11)?,
            reading_direction: r.get(12)?,
            genres: r.get(13)?,
            tags: r.get(14)?,
            labels: r.get(15)?,
            total_issues: r.get(16)?,
            cover_book_id: r.get(17)?,
            comicvine_id: r.get(18)?,
            gcd_id: r.get(19)?,
            monitored: r.get(20)?,
            paused: r.get(21)?,
            series_type: r.get(22)?,
            locked: r.get(23)?,
            book_count: r.get(24)?,
            missing: r.get(25)?,
            last_refreshed: r.get(26)?,
        })
    }
}

/// A series as shown in lists, with the viewer's read count.
#[derive(Clone, Debug, Serialize)]
pub struct SeriesCard {
    pub series: Series,
    pub read_count: i64,
    pub cover_book: Option<i64>,
    /// True when the viewer's rules hide the book the series picture is made from. Show
    /// `cover_book`'s own picture instead (it is the first book they can see).
    #[serde(skip)]
    pub cover_hidden: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub series_id: i64,
    pub library_id: i64,
    pub path: String,
    pub file_name: String,
    pub format: String,
    pub size: i64,
    pub mtime: i64,
    pub file_hash: String,
    pub page_count: i64,
    pub number: String,
    pub number_sort: f64,
    pub title: String,
    pub summary: String,
    pub release_date: String,
    pub writers: String,
    pub artists: String,
    pub publisher: String,
    pub genres: String,
    pub tags: String,
    pub age_rating: Option<i64>,
    pub isbn: String,
    pub comicvine_id: Option<String>,
    pub story_arc: String,
    pub is_annual: bool,
    pub is_text: bool,
    pub locked: bool,
    pub missing: bool,
    pub deleted_at: Option<String>,
    /// Characters featured, comma-separated (ComicInfo.xml "Characters").
    #[serde(default)]
    pub characters: String,
}

impl Book {
    pub const COLS: &'static str = "b.id,b.series_id,b.library_id,b.path,b.file_name,b.format,b.size,b.mtime,b.file_hash,b.page_count,b.number,b.number_sort,b.title,b.summary,b.release_date,b.writers,b.artists,b.publisher,b.genres,b.tags,b.age_rating,b.isbn,b.comicvine_id,b.story_arc,b.is_annual,b.is_text,b.locked,b.missing,b.deleted_at,b.characters";
    pub fn from_row(r: &Row) -> crate::sql::Result<Self> {
        Ok(Book {
            id: r.get(0)?,
            series_id: r.get(1)?,
            library_id: r.get(2)?,
            path: r.get(3)?,
            file_name: r.get(4)?,
            format: r.get(5)?,
            size: r.get(6)?,
            mtime: r.get(7)?,
            file_hash: r.get(8)?,
            page_count: r.get(9)?,
            number: r.get(10)?,
            number_sort: r.get(11)?,
            title: r.get(12)?,
            summary: r.get(13)?,
            release_date: r.get(14)?,
            writers: r.get(15)?,
            artists: r.get(16)?,
            publisher: r.get(17)?,
            genres: r.get(18)?,
            tags: r.get(19)?,
            age_rating: r.get(20)?,
            isbn: r.get(21)?,
            comicvine_id: r.get(22)?,
            story_arc: r.get(23)?,
            is_annual: r.get(24)?,
            is_text: r.get(25)?,
            locked: r.get(26)?,
            missing: r.get(27)?,
            deleted_at: r.get(28)?,
            characters: r.get(29)?,
        })
    }

    pub fn display_title(&self) -> String {
        if !self.title.is_empty() {
            if self.number.is_empty() {
                self.title.clone()
            } else {
                format!("#{} {}", self.number, self.title)
            }
        } else if !self.number.is_empty() {
            format!("#{}", self.number)
        } else {
            self.file_name.clone()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    pub page: i64,
    pub completed: bool,
    pub locator: String,
    pub updated_at: String,
}

/// A book together with the viewer's progress, used by shelves and book lists.
#[derive(Clone, Debug, Serialize)]
pub struct BookCard {
    pub book: Book,
    pub series_name: String,
    pub progress: Option<Progress>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub is_admin: bool,
    pub all_libraries: bool,
    pub library_ids: Vec<i64>,
    pub age_rating_max: Option<i64>,
    pub labels_allow: String,
    pub labels_exclude: String,
    pub locale: String,
    /// Groups the user belongs to.
    #[serde(default)]
    pub group_ids: Vec<i64>,
    /// Hide and allow rules that apply to the user: their own plus their groups'.
    #[serde(default)]
    pub rules: Vec<crate::groups::Rule>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub ordered: bool,
    pub series_count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReadList {
    pub id: i64,
    pub name: String,
    pub summary: String,
    pub book_count: i64,
    /// Entries of an imported .cbl list, owned or not (0 for lists made by hand).
    #[serde(default)]
    pub entry_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issue {
    pub id: i64,
    pub series_id: i64,
    pub comicvine_id: Option<String>,
    pub number: String,
    pub number_sort: f64,
    pub title: String,
    pub store_date: String,
    pub cover_date: String,
    pub status: String,
    pub book_id: Option<i64>,
    pub is_annual: bool,
}

impl Issue {
    pub const COLS: &'static str = "i.id,i.series_id,i.comicvine_id,i.number,i.number_sort,i.title,i.store_date,i.cover_date,i.status,i.book_id,i.is_annual";
    pub fn from_row(r: &Row) -> crate::sql::Result<Self> {
        Ok(Issue {
            id: r.get(0)?,
            series_id: r.get(1)?,
            comicvine_id: r.get(2)?,
            number: r.get(3)?,
            number_sort: r.get(4)?,
            title: r.get(5)?,
            store_date: r.get(6)?,
            cover_date: r.get(7)?,
            status: r.get(8)?,
            book_id: r.get(9)?,
            is_annual: r.get(10)?,
        })
    }
}

pub const ISSUE_STATUSES: [&str; 7] = ["Wanted", "Snatched", "Downloaded", "Archived", "Skipped", "Failed", "Ignored"];

pub fn split_list(s: &str) -> Vec<String> {
    s.split([',', ';'])
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

pub fn join_list(v: &[String]) -> String {
    v.iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Age rating names as used in ComicInfo.xml mapped to a minimum age.
pub fn age_rating_from_text(s: &str) -> Option<i64> {
    let s = s.trim().to_ascii_lowercase();
    let v = match s.as_str() {
        "" | "unknown" => return None,
        "everyone" | "g" | "early childhood" | "kids to adults" | "rating pending" => 0,
        "everyone 10+" | "pg" => 10,
        "teen" => 13,
        "ma15+" => 15,
        "mature 17+" | "m" | "r18+" => 17,
        "adults only 18+" | "x18+" | "adult" => 18,
        _ => {
            let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
            return digits.parse().ok();
        }
    };
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_round_trip() {
        let v = split_list("Action, Drama;  ,Sci-Fi");
        assert_eq!(v, vec!["Action", "Drama", "Sci-Fi"]);
        assert_eq!(join_list(&v), "Action, Drama, Sci-Fi");
    }

    #[test]
    fn age_ratings() {
        assert_eq!(age_rating_from_text("Teen"), Some(13));
        assert_eq!(age_rating_from_text("Mature 17+"), Some(17));
        assert_eq!(age_rating_from_text("Unknown"), None);
        assert_eq!(age_rating_from_text("16+"), Some(16));
    }
}
