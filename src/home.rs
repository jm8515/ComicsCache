//! The customizable Home page: each user's widget layout, the grid that places the widgets, and the
//! data the widgets show. Both front ends (desktop window and web page) use this module.

use crate::auth::Access;
use crate::ctx::Core;
use crate::db::{now, Db};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Idempotent: runs on every start, like the user-group schema.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS home_layouts(
    user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    layout TEXT NOT NULL,
    updated_at TEXT NOT NULL
);";

pub const MIN_WIDGETS: usize = 2;
pub const MAX_WIDGETS: usize = 12;
/// How many items the list and cover widgets load (the widget's size decides how many show).
pub const ITEM_LIMIT: i64 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    KeepReading,
    OnDeck,
    RecentSeries,
    RecentBooks,
    Collections,
    ReadLists,
    LibraryStats,
    Publishers,
    ThisWeek,
    NextWeek,
    Wanted,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::KeepReading,
        Kind::OnDeck,
        Kind::RecentSeries,
        Kind::RecentBooks,
        Kind::Collections,
        Kind::ReadLists,
        Kind::LibraryStats,
        Kind::Publishers,
        Kind::ThisWeek,
        Kind::NextWeek,
        Kind::Wanted,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Kind::KeepReading => "keep_reading",
            Kind::OnDeck => "on_deck",
            Kind::RecentSeries => "recent_series",
            Kind::RecentBooks => "recent_books",
            Kind::Collections => "collections",
            Kind::ReadLists => "read_lists",
            Kind::LibraryStats => "library_stats",
            Kind::Publishers => "publishers",
            Kind::ThisWeek => "this_week",
            Kind::NextWeek => "next_week",
            Kind::Wanted => "wanted",
        }
    }

    pub fn from_id(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == s)
    }

    /// The interface-text key of the widget's name (see i18n/en.json).
    pub fn title_key(self) -> String {
        format!("widget.{}", self.id())
    }

    /// Collections and read lists can show one chosen list instead of all of them.
    pub fn has_target(self) -> bool {
        matches!(self, Kind::Collections | Kind::ReadLists)
    }

    /// Downloader widgets (release lists, wanted issues) show titles outside the library, so only
    /// admins get them, the same as the pull-list API.
    pub fn admin_only(self) -> bool {
        matches!(self, Kind::ThisWeek | Kind::NextWeek | Kind::Wanted)
    }

    pub fn default_size(self) -> Size {
        match self {
            Kind::KeepReading | Kind::OnDeck | Kind::RecentSeries | Kind::RecentBooks => Size::Wide,
            Kind::LibraryStats => Size::Small,
            Kind::Publishers => Size::Large,
            _ => Size::Medium,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Small,
    Medium,
    Large,
    Wide,
}

impl Size {
    pub const ALL: [Size; 4] = [Size::Small, Size::Medium, Size::Large, Size::Wide];

    pub fn id(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
            Size::Wide => "wide",
        }
    }

    pub fn from_id(s: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|k| k.id() == s)
    }

    /// Columns and rows taken on a grid `cols` wide: Small 1×1, Medium 2×1, Large 2×2, Wide a full row.
    pub fn span(self, cols: usize) -> (usize, usize) {
        let cols = cols.max(1);
        match self {
            Size::Small => (1, 1),
            Size::Medium => (2.min(cols), 1),
            Size::Large => (2.min(cols), 2),
            Size::Wide => (cols, 1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub kind: Kind,
    pub size: Size,
    /// For collections and read lists: show this one (by id) instead of the list of all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<i64>,
}

impl Widget {
    pub fn new(kind: Kind) -> Widget {
        Widget {
            kind,
            size: kind.default_size(),
            target: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub widgets: Vec<Widget>,
}

impl Default for Layout {
    /// The Home page as it always was: four shelves, one per row.
    fn default() -> Self {
        Layout {
            widgets: [
                Kind::KeepReading,
                Kind::OnDeck,
                Kind::RecentSeries,
                Kind::RecentBooks,
            ]
            .into_iter()
            .map(Widget::new)
            .collect(),
        }
    }
}

impl Layout {
    /// Checks the widget count, and that only admins have admin-only widgets.
    pub fn validate_for(&self, is_admin: bool) -> Result<(), String> {
        if !is_admin && self.widgets.iter().any(|w| w.kind.admin_only()) {
            return Err("Release and wanted widgets are for admins only".into());
        }
        self.validate()
    }

    pub fn validate(&self) -> Result<(), String> {
        let n = self.widgets.len();
        if n < MIN_WIDGETS {
            return Err(format!(
                "The Home page needs at least {MIN_WIDGETS} widgets"
            ));
        }
        if n > MAX_WIDGETS {
            return Err(format!("The Home page holds at most {MAX_WIDGETS} widgets"));
        }
        Ok(())
    }

    pub fn can_add(&self) -> bool {
        self.widgets.len() < MAX_WIDGETS
    }

    pub fn can_remove(&self) -> bool {
        self.widgets.len() > MIN_WIDGETS
    }

    /// Moves widget `i` one place earlier (`-1`) or later (`1`). Returns false at either end.
    pub fn shift(&mut self, i: usize, by: isize) -> bool {
        let j = i as isize + by;
        if i >= self.widgets.len() || j < 0 || j as usize >= self.widgets.len() {
            return false;
        }
        self.widgets.swap(i, j as usize);
        true
    }
}

/// The user's layout, or the default one when they never changed it (or it no longer reads).
pub fn load(db: &Db, user_id: i64) -> Layout {
    let raw: Option<String> = db
        .with(|c| {
            c.query_row(
                "SELECT layout FROM home_layouts WHERE user_id=?1",
                [user_id],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten();
    raw.and_then(|r| serde_json::from_str::<Layout>(&r).ok())
        .filter(|l| l.validate().is_ok())
        .unwrap_or_default()
}

pub fn save(db: &Db, user_id: i64, layout: &Layout) -> Result<(), String> {
    layout.validate()?;
    let raw = serde_json::to_string(layout).map_err(|e| e.to_string())?;
    db.with(|c| {
        c.execute(
            "INSERT INTO home_layouts(user_id,layout,updated_at) VALUES(?1,?2,?3) ON CONFLICT(user_id) DO UPDATE SET layout=excluded.layout, updated_at=excluded.updated_at",
            params![user_id, raw, now()],
        )
    })
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Back to the default layout.
pub fn reset(db: &Db, user_id: i64) -> Result<(), String> {
    db.with(|c| c.execute("DELETE FROM home_layouts WHERE user_id=?1", [user_id]))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// A widget's place on the grid, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub col: usize,
    pub row: usize,
    pub w: usize,
    pub h: usize,
}

/// Places widgets in order on a grid `cols` wide, each in the first free spot it fits (scanning
/// row by row), so a Small widget fills a gap left beside a Large one. This is the same rule as
/// CSS `grid-auto-flow: dense`, which the web page uses, so both front ends lay out alike.
/// Returns each widget's cell and the number of rows used.
pub fn pack(sizes: &[Size], cols: usize) -> (Vec<Cell>, usize) {
    let cols = cols.max(1);
    let mut used: Vec<Vec<bool>> = Vec::new();
    let mut out = Vec::with_capacity(sizes.len());
    for s in sizes {
        let (w, h) = s.span(cols);
        let mut row = 0;
        let place = loop {
            while used.len() < row + h {
                used.push(vec![false; cols]);
            }
            let fits = |col: usize| (row..row + h).all(|r| (col..col + w).all(|c| !used[r][c]));
            if let Some(col) = (0..=cols - w).find(|&c| fits(c)) {
                break Cell { col, row, w, h };
            }
            row += 1;
        };
        for row in used.iter_mut().skip(place.row).take(h) {
            row[place.col..place.col + w].fill(true);
        }
        out.push(place);
    }
    let rows = out.iter().map(|c| c.row + c.h).max().unwrap_or(0);
    (out, rows)
}

/// How many columns fit in `width` (desktop window or browser), keeping widgets at least
/// `min_cell` wide.
pub fn columns_for(width: f32, min_cell: f32) -> usize {
    if width >= min_cell * 4.0 {
        4
    } else if width >= min_cell * 2.0 {
        2
    } else {
        1
    }
}

// ------------------------------------------------------------------ widget data

#[derive(Clone, Debug, Default, Serialize)]
pub struct PublisherStat {
    /// Empty when the books carry no publisher.
    pub name: String,
    pub series: i64,
    pub books: i64,
    pub characters: i64,
}

/// Series, books and distinct characters per publisher, most series first. The series'
/// publisher wins; a book's own publisher is used when the series has none.
pub fn publisher_stats(db: &Db, access: &Access) -> Vec<PublisherStat> {
    let publisher = "COALESCE(NULLIF(s.publisher,''), NULLIF(b.publisher,''), '')";
    let counts: Vec<(String, i64, i64)> = db
        .with(|c| {
            let mut st = c.prepare(&format!("SELECT {publisher} AS p, COUNT(DISTINCT s.id), COUNT(*) FROM books b JOIN series s ON s.id=b.series_id WHERE {} GROUP BY p", access.book_sql()))?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    let chars: Vec<(String, String)> = db
        .with(|c| {
            let mut st = c.prepare(&format!("SELECT {publisher}, b.characters FROM books b JOIN series s ON s.id=b.series_id WHERE {} AND b.characters<>''", access.book_sql()))?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default();
    let mut seen: HashMap<String, HashSet<String>> = HashMap::new();
    for (p, list) in chars {
        let set = seen.entry(p).or_default();
        for ch in crate::models::split_list(&list) {
            set.insert(ch.to_lowercase());
        }
    }
    let mut v: Vec<PublisherStat> = counts
        .into_iter()
        .map(|(name, series, books)| PublisherStat {
            characters: seen.get(&name).map(|s| s.len() as i64).unwrap_or(0),
            name,
            series,
            books,
        })
        .collect();
    v.sort_by(|a, b| {
        b.series
            .cmp(&a.series)
            .then(b.books.cmp(&a.books))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    v
}

/// Library totals for the Library widget. Admins see everything; other users see counts of what
/// they can open and nothing about the rest (size, pages, wanted and watched stay 0), like `/stats`.
pub fn library_stats(db: &Db, access: &Access) -> crate::repo::Stats {
    if access.is_admin {
        return crate::repo::stats(db);
    }
    use crate::repo::{BookFilter, SeriesFilter};
    let series = crate::repo::list_series(db, access, &SeriesFilter::default(), 0, 1)
        .map(|x| x.1)
        .unwrap_or(0);
    let books = crate::repo::list_books(db, access, &BookFilter::default(), 0, 1)
        .map(|x| x.1)
        .unwrap_or(0);
    crate::repo::Stats {
        series,
        books,
        ..Default::default()
    }
}

/// The user's own reading: books finished and books part-read.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ReadingStats {
    pub read: i64,
    pub in_progress: i64,
}

pub fn reading_stats(db: &Db, user_id: i64) -> ReadingStats {
    db.with(|c| {
        c.query_row(
            "SELECT COALESCE(SUM(p.completed=1),0), COALESCE(SUM(p.completed=0 AND p.page>0),0) FROM read_progress p JOIN books b ON b.id=p.book_id WHERE p.user_id=?1 AND b.deleted_at IS NULL",
            [user_id],
            |r| Ok(ReadingStats { read: r.get(0)?, in_progress: r.get(1)? }),
        )
    })
    .unwrap_or_default()
}

/// The first day (Monday) of this week (`0`) or next week (`1`).
pub fn week(offset: i64) -> chrono::NaiveDate {
    let today = chrono::Local::now().date_naive();
    crate::downloader::watch::week_start(today) + chrono::Duration::days(7 * offset)
}

/// Collections or read lists the user can see, as (id, name, count), for the target picker.
pub fn targets(db: &Db, access: &Access, kind: Kind) -> Vec<(i64, String, i64)> {
    match kind {
        Kind::Collections => crate::repo::collections_for(db, access)
            .into_iter()
            .map(|c| (c.id, c.name, c.series_count))
            .collect(),
        Kind::ReadLists => crate::repo::readlists_for(db, access)
            .into_iter()
            .map(|r| (r.id, r.name, r.book_count))
            .collect(),
        _ => vec![],
    }
}

/// Everything one widget shows, as JSON for the web page and the API.
pub fn widget_json(core: &Core, access: &Access, kind: Kind, target: Option<i64>) -> Value {
    use crate::repo;
    use crate::repo::{BookFilter, SeriesFilter};
    let db = &core.db;
    if kind.admin_only() && !access.is_admin {
        return json!({"admin_only": true});
    }
    match kind {
        Kind::KeepReading => json!({"books": repo::keep_reading(db, access, ITEM_LIMIT)}),
        Kind::OnDeck => json!({"books": repo::on_deck(db, access, ITEM_LIMIT)}),
        Kind::RecentSeries => {
            json!({"series": repo::recently_added_series(db, access, ITEM_LIMIT)})
        }
        Kind::RecentBooks => json!({"books": repo::recently_added_books(db, access, ITEM_LIMIT)}),
        Kind::Collections => match target.and_then(|t| {
            repo::collections_for(db, access)
                .into_iter()
                .find(|c| c.id == t)
        }) {
            Some(c) => {
                let (items, total) = repo::list_series(
                    db,
                    access,
                    &SeriesFilter {
                        collection_id: Some(c.id),
                        ..Default::default()
                    },
                    0,
                    ITEM_LIMIT,
                )
                .unwrap_or_default();
                json!({"name": c.name, "series": items, "total": total})
            }
            None => json!({"lists": repo::collections_for(db, access)}),
        },
        Kind::ReadLists => match target.and_then(|t| {
            repo::readlists_for(db, access)
                .into_iter()
                .find(|r| r.id == t)
        }) {
            Some(r) => {
                let (items, total) = repo::list_books(
                    db,
                    access,
                    &BookFilter {
                        readlist_id: Some(r.id),
                        ..Default::default()
                    },
                    0,
                    ITEM_LIMIT,
                )
                .unwrap_or_default();
                json!({"name": r.name, "books": items, "total": total})
            }
            None => json!({"lists": repo::readlists_for(db, access)}),
        },
        Kind::LibraryStats => {
            json!({"library": library_stats(db, access), "reading": reading_stats(db, access.user_id), "full": access.is_admin})
        }
        Kind::Publishers => json!({"publishers": publisher_stats(db, access)}),
        Kind::ThisWeek | Kind::NextWeek => {
            let wk = week(if kind == Kind::ThisWeek { 0 } else { 1 });
            let rows = crate::downloader::watch::pull_list(core, wk);
            json!({"week": wk.to_string(), "releases": rows, "on_watchlist": rows.iter().filter(|r| r.series_id.is_some()).count()})
        }
        Kind::Wanted => {
            let rows: Vec<Value> = repo::issues_with_status(db, "Wanted", ITEM_LIMIT)
                .into_iter()
                .map(|(i, series)| json!({"issue": i, "series_name": series}))
                .collect();
            json!({"total": repo::stats(db).wanted, "issues": rows})
        }
    }
}

/// Names and sizes for the web page's "Add widget" menu (admin-only widgets only for admins).
pub fn catalog(is_admin: bool) -> Value {
    let kinds: Vec<Value> = Kind::ALL.iter().filter(|k| is_admin || !k.admin_only()).map(|k| json!({"id": k.id(), "title": crate::i18n::t(&k.title_key()), "default_size": k.default_size().id(), "has_target": k.has_target()})).collect();
    let sizes: BTreeMap<&str, &str> = Size::ALL
        .iter()
        .map(|s| (s.id(), crate::i18n::t(&format!("widget.size.{}", s.id()))))
        .collect();
    json!({"kinds": kinds, "sizes": sizes, "min": MIN_WIDGETS, "max": MAX_WIDGETS})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A user with a random password (these tests never sign in).
    fn user(db: &Db, name: &str, admin: bool) -> i64 {
        crate::auth::create_user(db, name, &crate::auth::random_token(16), admin).unwrap()
    }

    #[test]
    fn default_layout_is_the_old_home_page() {
        let l = Layout::default();
        assert_eq!(
            l.widgets.iter().map(|w| w.kind).collect::<Vec<_>>(),
            vec![
                Kind::KeepReading,
                Kind::OnDeck,
                Kind::RecentSeries,
                Kind::RecentBooks
            ]
        );
        assert!(l.widgets.iter().all(|w| w.size == Size::Wide));
        assert!(l.validate().is_ok());
    }

    #[test]
    fn layout_keeps_between_2_and_12_widgets() {
        let mut l = Layout {
            widgets: vec![Widget::new(Kind::Wanted)],
        };
        assert!(l.validate().is_err());
        l.widgets = vec![Widget::new(Kind::Wanted); 13];
        assert!(l.validate().is_err());
        l.widgets.pop();
        assert!(l.validate().is_ok());
        assert!(!l.can_add());
        assert!(l.can_remove());
    }

    #[test]
    fn saves_loads_and_resets_per_user() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let a = user(&db, "a", true);
        let b = user(&db, "b", false);
        let mine = Layout {
            widgets: vec![
                Widget {
                    kind: Kind::Collections,
                    size: Size::Large,
                    target: Some(7),
                },
                Widget::new(Kind::Publishers),
                Widget::new(Kind::ThisWeek),
            ],
        };
        save(&db, a, &mine).unwrap();
        assert_eq!(load(&db, a), mine);
        assert_eq!(load(&db, b), Layout::default());
        assert!(save(&db, a, &Layout { widgets: vec![] }).is_err());
        assert_eq!(load(&db, a), mine, "a bad layout is refused, not saved");
        reset(&db, a).unwrap();
        assert_eq!(load(&db, a), Layout::default());
    }

    #[test]
    fn unreadable_saved_layout_falls_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let a = user(&db, "a", true);
        db.with(|c| c.execute("INSERT INTO home_layouts(user_id,layout,updated_at) VALUES(?1,'{\"widgets\":[{\"kind\":\"gone\",\"size\":\"small\"}]}','x')", [a])).unwrap();
        assert_eq!(load(&db, a), Layout::default());
    }

    #[test]
    fn layout_json_uses_readable_names() {
        let l = Layout {
            widgets: vec![
                Widget::new(Kind::ThisWeek),
                Widget {
                    kind: Kind::ReadLists,
                    size: Size::Small,
                    target: Some(3),
                },
            ],
        };
        let s = serde_json::to_string(&l).unwrap();
        assert_eq!(
            s,
            r#"{"widgets":[{"kind":"this_week","size":"medium"},{"kind":"read_lists","size":"small","target":3}]}"#
        );
        for k in Kind::ALL {
            assert_eq!(Kind::from_id(k.id()), Some(k));
            assert!(
                !crate::i18n::t(&k.title_key()).starts_with("widget."),
                "missing text for {}",
                k.id()
            );
        }
        for s in Size::ALL {
            assert_eq!(Size::from_id(s.id()), Some(s));
        }
    }

    #[test]
    fn downloader_widgets_are_for_admins() {
        let l = Layout {
            widgets: vec![Widget::new(Kind::KeepReading), Widget::new(Kind::Wanted)],
        };
        assert!(l.validate_for(true).is_ok());
        assert!(l.validate_for(false).is_err());
        assert!(Layout::default().validate_for(false).is_ok());
        let kinds = |admin: bool| catalog(admin)["kinds"].as_array().unwrap().len();
        assert_eq!(kinds(true), Kind::ALL.len());
        assert_eq!(kinds(false), Kind::ALL.len() - 3);
    }

    #[test]
    fn moves_widgets() {
        let mut l = Layout::default();
        assert!(!l.shift(0, -1));
        assert!(l.shift(0, 1));
        assert_eq!(l.widgets[1].kind, Kind::KeepReading);
        assert!(!l.shift(3, 1));
    }

    #[test]
    fn packs_widgets_densely() {
        use Size::*;
        // Large (2×2) then two Smalls fill the right half of the first two rows... and a third
        // Small wraps under them, then Wide takes a fresh row.
        let (cells, rows) = pack(&[Large, Small, Small, Small, Small, Wide], 4);
        assert_eq!(
            cells[0],
            Cell {
                col: 0,
                row: 0,
                w: 2,
                h: 2
            }
        );
        assert_eq!(
            cells[1],
            Cell {
                col: 2,
                row: 0,
                w: 1,
                h: 1
            }
        );
        assert_eq!(
            cells[2],
            Cell {
                col: 3,
                row: 0,
                w: 1,
                h: 1
            }
        );
        assert_eq!(
            cells[3],
            Cell {
                col: 2,
                row: 1,
                w: 1,
                h: 1
            }
        );
        assert_eq!(
            cells[4],
            Cell {
                col: 3,
                row: 1,
                w: 1,
                h: 1
            }
        );
        assert_eq!(
            cells[5],
            Cell {
                col: 0,
                row: 2,
                w: 4,
                h: 1
            }
        );
        assert_eq!(rows, 3);
        // A gap left by a Wide row is filled by a later Small (dense).
        let (cells, _) = pack(&[Medium, Wide, Small], 4);
        assert_eq!(
            cells[2],
            Cell {
                col: 2,
                row: 0,
                w: 1,
                h: 1
            }
        );
        // On a narrow screen everything still fits.
        let (cells, rows) = pack(&[Large, Wide, Medium], 1);
        assert!(cells.iter().all(|c| c.w == 1));
        assert_eq!(rows, 4);
    }

    #[test]
    fn column_count_follows_width() {
        assert_eq!(columns_for(1300.0, 280.0), 4);
        assert_eq!(columns_for(800.0, 280.0), 2);
        assert_eq!(columns_for(400.0, 280.0), 1);
    }

    #[test]
    fn publisher_stats_count_series_books_and_characters() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let uid = user(&db, "u", true);
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO libraries(id,name,root_path,created_at) VALUES(1,'L','/x','t');
                 INSERT INTO series(id,library_id,folder_path,name,publisher,book_count,created_at,updated_at) VALUES
                   (1,1,'/x/a','Batman','DC',2,'t','t'),(2,1,'/x/b','Superman','DC',1,'t','t'),(3,1,'/x/c','Saga','Image',1,'t','t'),(4,1,'/x/d','Loose','',1,'t','t');
                 INSERT INTO books(id,series_id,library_id,path,file_name,format,characters,created_at,updated_at) VALUES
                   (1,1,1,'/x/a/1','1','cbz','Batman, Robin','t','t'),(2,1,1,'/x/a/2','2','cbz','batman; Alfred','t','t'),
                   (3,2,1,'/x/b/1','1','cbz','Superman, Batman','t','t'),(4,3,1,'/x/c/1','1','cbz','','t','t');
                 INSERT INTO books(id,series_id,library_id,path,file_name,format,publisher,created_at,updated_at) VALUES(5,4,1,'/x/d/1','1','cbz','Marvel','t','t');",
            )
        })
        .unwrap();
        let access = Access {
            user_id: uid,
            is_admin: true,
            ..Default::default()
        };
        let v = publisher_stats(&db, &access);
        assert_eq!(v[0].name, "DC");
        assert_eq!(
            (v[0].series, v[0].books, v[0].characters),
            (2, 3, 4),
            "Batman, Robin, Alfred, Superman"
        );
        let image = v.iter().find(|p| p.name == "Image").unwrap();
        assert_eq!((image.series, image.books, image.characters), (1, 1, 0));
        assert!(
            v.iter().any(|p| p.name == "Marvel"),
            "a book's own publisher is used when the series has none"
        );
    }

    #[test]
    fn reading_stats_count_only_this_user() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let a = user(&db, "a", true);
        let b = user(&db, "b", false);
        db.with(|c| {
            c.execute_batch("INSERT INTO libraries(id,name,root_path,created_at) VALUES(1,'L','/x','t'); INSERT INTO series(id,library_id,folder_path,name,created_at,updated_at) VALUES(1,1,'/x/a','A','t','t');")?;
            for i in 1..=3 {
                c.execute("INSERT INTO books(id,series_id,library_id,path,file_name,format,created_at,updated_at) VALUES(?1,1,1,?2,'f','cbz','t','t')", params![i, format!("/x/a/{i}")])?;
            }
            c.execute("INSERT INTO read_progress(user_id,book_id,page,completed,updated_at) VALUES(?1,1,9,1,'t'),(?1,2,3,0,'t'),(?2,3,9,1,'t')", [a, b])
        })
        .unwrap();
        let s = reading_stats(&db, a);
        assert_eq!((s.read, s.in_progress), (1, 1));
    }

    #[test]
    fn weeks_start_on_monday() {
        use chrono::Datelike;
        assert_eq!(week(0).weekday(), chrono::Weekday::Mon);
        assert_eq!(week(1) - week(0), chrono::Duration::days(7));
    }
}
