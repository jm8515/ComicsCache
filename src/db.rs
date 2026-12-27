//! Storage: the schema, its migrations, and the handle every part of the program uses to reach the
//! database. SQLite is the default; `sql.rs` explains how the same SQL also runs on PostgreSQL.

use crate::sql::{Connection, OptionalExtension, PgServer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub type DbResult<T> = Result<T, crate::sql::Error>;

/// Bumped whenever library content changes so screens know to reload their cached queries.
static DATA_VERSION: AtomicU64 = AtomicU64::new(1);

pub fn bump_version() {
    DATA_VERSION.fetch_add(1, Ordering::SeqCst);
}

pub fn data_version() -> u64 {
    DATA_VERSION.load(Ordering::SeqCst)
}

thread_local! {
    static CONNS: RefCell<HashMap<PathBuf, Connection>> = RefCell::new(HashMap::new());
}

/// Cheap, clonable handle to the database. For SQLite each thread keeps its own connection to the file;
/// for PostgreSQL all threads share a pool.
#[derive(Clone)]
pub struct Db {
    /// The SQLite file (with PostgreSQL: where it would be, though it isn't used).
    pub path: PathBuf,
    server: Option<Arc<PgServer>>,
}

impl Db {
    /// Opens the SQLite file at `path`, creating it when it's missing.
    pub fn open(path: &Path) -> DbResult<Db> {
        #[cfg(test)]
        if let Some(db) = Db::open_test_server(path) {
            return Ok(db);
        }
        Db::open_file(path)
    }

    /// Like [`Db::open`], and SQLite even when the tests run on PostgreSQL (backups are always SQLite files).
    pub fn open_file(path: &Path) -> DbResult<Db> {
        let db = Db { path: path.to_path_buf(), server: None };
        db.with(migrate)?;
        Ok(db)
    }

    /// Opens a PostgreSQL database, setting it up when it's empty.
    pub fn open_server(path: &Path, server: PgServer) -> DbResult<Db> {
        let db = Db { path: path.to_path_buf(), server: Some(Arc::new(server)) };
        // All or nothing, and one copy at a time.
        db.tx(migrate)?;
        Ok(db)
    }

    pub fn server(&self) -> Option<&PgServer> {
        self.server.as_deref()
    }

    /// Opens an in-memory-like temporary database (used by tests).
    pub fn open_temp(dir: &Path) -> DbResult<Db> {
        Db::open(&dir.join("test.db"))
    }

    /// With COMICSCACHE_TEST_DATABASE_URL set, every test database is a schema of its own on that server.
    #[cfg(test)]
    fn open_test_server(path: &Path) -> Option<Db> {
        let url = std::env::var("COMICSCACHE_TEST_DATABASE_URL").ok().filter(|u| !u.is_empty())?;
        let schema = format!("t_{}", &crate::auth::sha256_hex(path.to_string_lossy().as_bytes())[..24]);
        PgServer::new(&url).unwrap().with(|c| c.execute_batch(&format!("CREATE SCHEMA IF NOT EXISTS {schema}"))).expect("the test server");
        Some(Db::open_server(path, PgServer::new(&url).unwrap().with_schema(&schema)).expect("the test schema"))
    }

    fn connect(path: &Path) -> DbResult<Connection> {
        let c = rusqlite::Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(15))?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-16000;",
        )?;
        Ok(Connection::Sqlite(c))
    }

    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> DbResult<T>) -> DbResult<T> {
        if let Some(s) = &self.server {
            return s.with(f);
        }
        CONNS.with(|cell| {
            let mut map = cell.borrow_mut();
            if !map.contains_key(&self.path) {
                let c = Db::connect(&self.path)?;
                map.insert(self.path.clone(), c);
            }
            let c = map.get(&self.path).expect("connection");
            f(c)
        })
    }

    /// Runs `f` inside a transaction.
    pub fn tx<T>(&self, f: impl FnOnce(&Connection) -> DbResult<T>) -> DbResult<T> {
        self.with(|c| c.transaction(f))
    }

    /// Drops this thread's cached connection (needed before replacing the database file).
    pub fn close_thread_connection(&self) {
        CONNS.with(|cell| {
            cell.borrow_mut().remove(&self.path);
        });
    }

    /// How much space the database takes, in bytes.
    pub fn size(&self) -> u64 {
        if self.server.is_some() {
            return self.with(|c| c.query_row("SELECT pg_database_size(current_database())", [], |r| r.get::<_, i64>(0))).unwrap_or(0) as u64;
        }
        std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.with(|c| {
            c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()
        })
        .ok()
        .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> DbResult<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [key, value],
            )?;
            Ok(())
        })
    }
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub const SCHEMA_VERSION: i64 = 4;

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS users(
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT,
    email TEXT NOT NULL DEFAULT '',
    is_admin INTEGER NOT NULL DEFAULT 0,
    all_libraries INTEGER NOT NULL DEFAULT 1,
    age_rating_max INTEGER,
    labels_allow TEXT NOT NULL DEFAULT '',
    labels_exclude TEXT NOT NULL DEFAULT '',
    oidc_subject TEXT,
    locale TEXT NOT NULL DEFAULT 'en',
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS user_library_access(
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    library_id INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
    PRIMARY KEY(user_id, library_id)
);
CREATE TABLE IF NOT EXISTS api_keys(
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    key_hash TEXT NOT NULL UNIQUE,
    prefix TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_used TEXT
);
CREATE TABLE IF NOT EXISTS sessions(
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    remember INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS libraries(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    root_path TEXT NOT NULL,
    settings_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    last_scan TEXT
);

CREATE TABLE IF NOT EXISTS series(
    id INTEGER PRIMARY KEY,
    library_id INTEGER REFERENCES libraries(id) ON DELETE CASCADE,
    folder_path TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL,
    sort_name TEXT NOT NULL DEFAULT '',
    year INTEGER,
    volume INTEGER,
    publisher TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '',
    age_rating INTEGER,
    language TEXT NOT NULL DEFAULT '',
    reading_direction TEXT NOT NULL DEFAULT '',
    genres TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '',
    labels TEXT NOT NULL DEFAULT '',
    total_issues INTEGER,
    cover_book_id INTEGER,
    comicvine_id TEXT,
    gcd_id TEXT,
    monitored INTEGER NOT NULL DEFAULT 0,
    paused INTEGER NOT NULL DEFAULT 0,
    series_type TEXT NOT NULL DEFAULT 'ongoing',
    locked INTEGER NOT NULL DEFAULT 0,
    book_count INTEGER NOT NULL DEFAULT 0,
    missing INTEGER NOT NULL DEFAULT 0,
    last_refreshed TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS ix_series_folder ON series(library_id, folder_path) WHERE folder_path <> '';
CREATE INDEX IF NOT EXISTS ix_series_sort ON series(sort_name);
CREATE INDEX IF NOT EXISTS ix_series_lib ON series(library_id, sort_name);
CREATE INDEX IF NOT EXISTS ix_series_publisher ON series(publisher);
CREATE INDEX IF NOT EXISTS ix_series_cv ON series(comicvine_id);
CREATE INDEX IF NOT EXISTS ix_series_updated ON series(updated_at);

CREATE TABLE IF NOT EXISTS books(
    id INTEGER PRIMARY KEY,
    series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    library_id INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
    path TEXT NOT NULL UNIQUE,
    file_name TEXT NOT NULL,
    format TEXT NOT NULL,
    size INTEGER NOT NULL DEFAULT 0,
    mtime INTEGER NOT NULL DEFAULT 0,
    file_hash TEXT NOT NULL DEFAULT '',
    koreader_hash TEXT NOT NULL DEFAULT '',
    page_count INTEGER NOT NULL DEFAULT 0,
    number TEXT NOT NULL DEFAULT '',
    number_sort REAL NOT NULL DEFAULT 0,
    title TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '',
    release_date TEXT NOT NULL DEFAULT '',
    writers TEXT NOT NULL DEFAULT '',
    artists TEXT NOT NULL DEFAULT '',
    publisher TEXT NOT NULL DEFAULT '',
    genres TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '',
    age_rating INTEGER,
    isbn TEXT NOT NULL DEFAULT '',
    comicvine_id TEXT,
    story_arc TEXT NOT NULL DEFAULT '',
    is_annual INTEGER NOT NULL DEFAULT 0,
    is_text INTEGER NOT NULL DEFAULT 0,
    locked INTEGER NOT NULL DEFAULT 0,
    missing INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_books_series ON books(series_id, number_sort);
CREATE INDEX IF NOT EXISTS ix_books_lib ON books(library_id);
CREATE INDEX IF NOT EXISTS ix_books_hash ON books(file_hash);
CREATE INDEX IF NOT EXISTS ix_books_created ON books(created_at);
CREATE INDEX IF NOT EXISTS ix_books_isbn ON books(isbn);
CREATE INDEX IF NOT EXISTS ix_books_koreader ON books(koreader_hash);

CREATE TABLE IF NOT EXISTS pages(
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    page_index INTEGER NOT NULL,
    name TEXT NOT NULL,
    hash TEXT NOT NULL,
    size INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(book_id, page_index)
);
CREATE INDEX IF NOT EXISTS ix_pages_hash ON pages(hash);

CREATE TABLE IF NOT EXISTS read_progress(
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    page INTEGER NOT NULL DEFAULT 0,
    completed INTEGER NOT NULL DEFAULT 0,
    locator TEXT NOT NULL DEFAULT '',
    device TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    PRIMARY KEY(user_id, book_id)
);
CREATE INDEX IF NOT EXISTS ix_progress_user ON read_progress(user_id, updated_at);

CREATE TABLE IF NOT EXISTS collections(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    ordered INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS collection_series(
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(collection_id, series_id)
);
CREATE TABLE IF NOT EXISTS readlists(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    summary TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS readlist_books(
    readlist_id INTEGER NOT NULL REFERENCES readlists(id) ON DELETE CASCADE,
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(readlist_id, book_id)
);

CREATE TABLE IF NOT EXISTS issues(
    id INTEGER PRIMARY KEY,
    series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    comicvine_id TEXT,
    number TEXT NOT NULL DEFAULT '',
    number_sort REAL NOT NULL DEFAULT 0,
    title TEXT NOT NULL DEFAULT '',
    store_date TEXT NOT NULL DEFAULT '',
    cover_date TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'Skipped',
    book_id INTEGER REFERENCES books(id) ON DELETE SET NULL,
    is_annual INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_issues_series ON issues(series_id, number_sort);
CREATE INDEX IF NOT EXISTS ix_issues_status ON issues(status);
CREATE UNIQUE INDEX IF NOT EXISTS ix_issues_cv ON issues(comicvine_id) WHERE comicvine_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS story_arcs(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    comicvine_id TEXT,
    publisher TEXT NOT NULL DEFAULT '',
    folder_path TEXT NOT NULL DEFAULT '',
    use_arc_folder INTEGER NOT NULL DEFAULT 0,
    want_missing INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS arc_issues(
    id INTEGER PRIMARY KEY,
    arc_id INTEGER NOT NULL REFERENCES story_arcs(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    series_name TEXT NOT NULL DEFAULT '',
    number TEXT NOT NULL DEFAULT '',
    comicvine_issue_id TEXT,
    issue_id INTEGER REFERENCES issues(id) ON DELETE SET NULL,
    book_id INTEGER REFERENCES books(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'Skipped'
);
CREATE INDEX IF NOT EXISTS ix_arc_issues ON arc_issues(arc_id, position);

CREATE TABLE IF NOT EXISTS pull_list(
    id INTEGER PRIMARY KEY,
    week TEXT NOT NULL,
    publisher TEXT NOT NULL DEFAULT '',
    series_name TEXT NOT NULL,
    number TEXT NOT NULL DEFAULT '',
    store_date TEXT NOT NULL DEFAULT '',
    comicvine_issue_id TEXT,
    comicvine_volume_id TEXT,
    UNIQUE(week, comicvine_issue_id)
);
CREATE INDEX IF NOT EXISTS ix_pull_week ON pull_list(week);

CREATE TABLE IF NOT EXISTS indexers(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    url TEXT NOT NULL,
    api_key TEXT NOT NULL DEFAULT '',
    categories TEXT NOT NULL DEFAULT '7030',
    enabled INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL DEFAULT 'manual'
);
CREATE TABLE IF NOT EXISTS download_clients(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    url TEXT NOT NULL DEFAULT '',
    username TEXT NOT NULL DEFAULT '',
    password TEXT NOT NULL DEFAULT '',
    api_key TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT 'comics',
    directory TEXT NOT NULL DEFAULT '',
    enabled INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS downloads(
    id INTEGER PRIMARY KEY,
    issue_id INTEGER REFERENCES issues(id) ON DELETE SET NULL,
    series_id INTEGER REFERENCES series(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    indexer TEXT NOT NULL DEFAULT '',
    client_id INTEGER,
    kind TEXT NOT NULL DEFAULT 'nzb',
    url TEXT NOT NULL DEFAULT '',
    client_ref TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'Snatched',
    size INTEGER NOT NULL DEFAULT 0,
    path TEXT NOT NULL DEFAULT '',
    message TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_downloads_status ON downloads(status);
CREATE TABLE IF NOT EXISTS blocklist(url TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS history(
    id INTEGER PRIMARY KEY,
    at TEXT NOT NULL,
    event TEXT NOT NULL,
    series_id INTEGER,
    issue_id INTEGER,
    message TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS ix_history_at ON history(at);

CREATE TABLE IF NOT EXISTS notifications(
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    config TEXT NOT NULL DEFAULT '{}',
    on_snatch INTEGER NOT NULL DEFAULT 1,
    on_download INTEGER NOT NULL DEFAULT 1,
    on_fail INTEGER NOT NULL DEFAULT 1,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS trash(
    id INTEGER PRIMARY KEY,
    original_path TEXT NOT NULL,
    trash_path TEXT NOT NULL,
    library_id INTEGER,
    size INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS cv_cache(key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS job_log(
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT,
    finished_at TEXT,
    message TEXT NOT NULL DEFAULT ''
);

-- PostgreSQL has its own version of this one: sql::PG_SEARCH_TABLE
CREATE VIRTUAL TABLE IF NOT EXISTS search_fts USING fts5(entity UNINDEXED, entity_id UNINDEXED, title, body, tokenize='unicode61 remove_diacritics 2', prefix='2 3');
"#;

pub fn migrate(c: &Connection) -> DbResult<()> {
    if c.is_postgres() {
        prepare_postgres(c)?;
    }
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v < 1 {
        c.execute_batch(SCHEMA_V1)?;
        c.execute_batch("PRAGMA user_version=1")?;
    }
    if v < 2 {
        // v2: ComicVine volumes of annuals tracked alongside a main series.
        c.execute_batch("ALTER TABLE series ADD COLUMN annual_comicvine_ids TEXT NOT NULL DEFAULT ''; PRAGMA user_version=2;")?;
    }
    if v < 3 {
        // v3: MOBI support. Libraries that still use the old default file list start picking up
        // .mobi files; a library with its own hand-picked list is left alone.
        let old_default: std::collections::BTreeSet<&str> = ["cbz", "zip", "cbr", "rar", "pdf", "epub"].into_iter().collect();
        let rows: Vec<(i64, String)> = {
            let mut st = c.prepare("SELECT id, settings_json FROM libraries")?;
            let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            r
        };
        for (id, json) in rows {
            let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&json) else { continue };
            let Some(list) = v.get("file_types").and_then(|x| x.as_array()) else { continue };
            let have: std::collections::BTreeSet<&str> = list.iter().filter_map(|x| x.as_str()).collect();
            if have == old_default {
                let mut list = list.clone();
                list.push(serde_json::Value::from("mobi"));
                v["file_types"] = serde_json::Value::Array(list);
                c.execute("UPDATE libraries SET settings_json=?2 WHERE id=?1", crate::sql::params![id, v.to_string()])?;
            }
        }
        c.execute_batch("PRAGMA user_version=3")?;
    }
    if v < 4 {
        // v4: every entry of an imported reading list (.cbl), owned or not, in the list's order.
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS readlist_entries(
                id INTEGER PRIMARY KEY,
                readlist_id INTEGER NOT NULL REFERENCES readlists(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                series TEXT NOT NULL DEFAULT '',
                number TEXT NOT NULL DEFAULT '',
                volume TEXT NOT NULL DEFAULT '',
                year TEXT NOT NULL DEFAULT '',
                comicvine_issue_id TEXT,
                book_id INTEGER REFERENCES books(id) ON DELETE SET NULL,
                download_id INTEGER REFERENCES downloads(id) ON DELETE SET NULL
            );
            CREATE INDEX IF NOT EXISTS ix_readlist_entries_list ON readlist_entries(readlist_id, position);
            PRAGMA user_version=4;",
        )?;
    }
    // User groups and hide/allow rules. Not tied to a version number: every statement is
    // idempotent, so it runs on each start and merges cleanly with other schema changes.
    c.execute_batch(crate::groups::SCHEMA)?;
    // Home page widget layouts, and the characters each book features (both idempotent too).
    c.execute_batch(crate::home::SCHEMA)?;
    c.execute_batch(crate::annotations::SCHEMA)?;
    add_column(c, "books", "characters", "TEXT NOT NULL DEFAULT ''")?;
    // Size and time of the cover ComicsCache saved beside the book (see covers.rs); '' when it hasn't.
    add_column(c, "books", "saved_cover", "TEXT NOT NULL DEFAULT ''")?;
    Ok(())
}

/// Sets up what the converted SQL needs, in a PostgreSQL database that ComicsCache hasn't used before.
fn prepare_postgres(c: &Connection) -> DbResult<()> {
    if c.query_row("SELECT to_regclass('comicscache_schema') IS NOT NULL", [], |r| r.get(0))? {
        return Ok(());
    }
    let (version, encoding): (String, String) =
        c.query_row("SELECT current_setting('server_version_num'), current_setting('server_encoding')", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if version.parse().unwrap_or(0) < 130_000 {
        return Err(crate::sql::text_error("ComicsCache needs PostgreSQL 13 or newer"));
    }
    if encoding != "UTF8" {
        return Err(crate::sql::text_error("The PostgreSQL database has to use the UTF8 encoding. Create it with: CREATE DATABASE comicscache ENCODING 'UTF8' TEMPLATE template0"));
    }
    c.raw_batch(crate::sql::PG_PREPARE)
}

/// Adds a column unless the table already has it, so the change can run on every start.
fn add_column(c: &Connection, table: &str, column: &str, decl: &str) -> DbResult<()> {
    if c.is_postgres() {
        return c.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN IF NOT EXISTS {column} {decl}"));
    }
    let has: bool = c.query_row(&format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name=?1"), [column], |r| r.get::<_, i64>(0)).map(|n| n > 0)?;
    if !has {
        c.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
    }
    Ok(())
}

/// Turns a user query into a safe FTS5 prefix query ("bat man" -> "bat"* "man"*).
pub fn fts_query(q: &str) -> String {
    q.split(|ch: char| !ch.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        let v: i64 = db.with(|c| c.query_row("PRAGMA user_version", [], |r| r.get(0))).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        db.set_setting("a", "1").unwrap();
        db.set_setting("a", "2").unwrap();
        assert_eq!(db.setting("a").as_deref(), Some("2"));
        Db::open(&db.path).unwrap();
    }

    #[test]
    fn fts_query_is_sanitised() {
        assert_eq!(fts_query("bat-man \"x"), "\"bat\"* \"man\"* \"x\"*");
        assert_eq!(fts_query("   "), "");
    }
}
