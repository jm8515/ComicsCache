//! Which database ComicsCache uses, and moving a library between the two kinds.
//!
//! SQLite needs no set-up. A PostgreSQL server is chosen with COMICSCACHE_DATABASE_URL or from the
//! Maintenance page, which saves the address (encrypted) as `database.json` in the data folder. A change
//! takes effect at the next start, before anything else runs, so nothing is written while a library moves:
//! - a PostgreSQL database that is still empty first gets a copy of the library in the SQLite file;
//! - going back to SQLite first copies everything from PostgreSQL into a new SQLite file.
//!
//! Backups are SQLite files with either engine, so a backup from one can be restored into the other.

use crate::db::{Db, DbResult};
use crate::legacy::{env_var, DB_FILE};
use crate::sql::{params_from_iter, reset_ids_sql, text_error, Connection, Error, PgServer};
use rusqlite::types::Value;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CONFIG_FILE: &str = "database.json";
const RESTORE_FILE: &str = "restore-pending.db";

#[derive(Serialize, Deserialize)]
struct Config {
    url: String,
    /// Go back to SQLite at the next start.
    #[serde(default)]
    leave: bool,
}

fn read_config(data_dir: &Path) -> Result<Option<Config>, String> {
    let path = data_dir.join(CONFIG_FILE);
    let raw = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Can't read {}: {e}", path.display())),
    };
    let mut c: Config = serde_json::from_str(&raw).map_err(|e| format!("{} is damaged: {e}", path.display()))?;
    c.url = crate::secrets::decrypt(&c.url);
    if c.url.is_empty() {
        return Err(format!("The PostgreSQL address in {} can't be read with this data folder's secret.key", path.display()));
    }
    Ok(Some(c))
}

fn write_config(data_dir: &Path, c: &Config) -> Result<(), String> {
    let saved = Config { url: crate::secrets::encrypt(&c.url), leave: c.leave };
    let tmp = data_dir.join(format!("{CONFIG_FILE}.new"));
    std::fs::write(&tmp, serde_json::to_string_pretty(&saved).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, data_dir.join(CONFIG_FILE)).map_err(|e| e.to_string())
}

fn env_url() -> Option<String> {
    env_var("DATABASE_URL").map(|u| u.trim().to_string()).filter(|u| !u.is_empty())
}

// ------------------------------------------------------------------ choosing (Maintenance page, REST API)

/// The PostgreSQL connection details people fill in.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServerForm {
    pub host: String,
    pub port: String,
    pub database: String,
    pub user: String,
    pub password: String,
    /// `prefer` (encrypt when the server offers it), `require` or `disable`.
    pub sslmode: String,
    /// A certificate file to trust, for servers that signed their own.
    pub certificate: String,
}

impl ServerForm {
    pub fn url(&self) -> Result<String, String> {
        let or = |v: &str, d: &str| if v.trim().is_empty() { d.to_string() } else { v.trim().to_string() };
        if self.user.trim().is_empty() {
            return Err("Enter the PostgreSQL user name".into());
        }
        let port: u16 = or(&self.port, "5432").parse().map_err(|_| "The port should be a number, usually 5432".to_string())?;
        let mode = or(&self.sslmode, "prefer");
        if !["prefer", "require", "disable"].contains(&mode.as_str()) {
            return Err("Encryption should be prefer, require or disable".into());
        }
        let enc = |s: &str| urlencoding::encode(s).into_owned();
        let host = or(&self.host, "localhost");
        // An IPv6 address needs brackets.
        let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host };
        let mut url = format!("postgres://{}:{}@{host}:{port}/{}?sslmode={mode}", enc(self.user.trim()), enc(&self.password), enc(&or(&self.database, "comicscache")));
        if !self.certificate.trim().is_empty() {
            url.push_str(&format!("&sslrootcert={}", enc(self.certificate.trim())));
        }
        Ok(url)
    }
}

/// What the Maintenance page shows about the database.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// `sqlite` or `postgresql`.
    pub engine: &'static str,
    /// The file, or "database on host:port" (never the user or password).
    pub location: String,
    /// The engine used after the next start, when that is a different one.
    pub next: Option<&'static str>,
    /// COMICSCACHE_DATABASE_URL decides, so it can't be changed from the program.
    pub set_by_environment: bool,
}

pub fn status(core: &crate::ctx::Core) -> Status {
    let engine = if core.db.server().is_some() { "postgresql" } else { "sqlite" };
    let set_by_environment = env_url().is_some();
    let chosen = match read_config(&core.data_dir) {
        _ if set_by_environment => engine,
        Ok(Some(c)) if !c.leave => "postgresql",
        Ok(_) => "sqlite",
        Err(_) => engine,
    };
    Status {
        engine,
        location: core.db.server().map(|s| s.label()).unwrap_or_else(|| core.db.path.display().to_string()),
        next: (chosen != engine).then_some(chosen),
        set_by_environment,
    }
}

/// Tries a server without changing anything, and says what switching to it would do.
pub fn test(url: &str) -> Result<String, String> {
    let server = PgServer::new(url)?;
    let r: DbResult<(i64, bool, Option<i64>)> = server.with(|c| {
        let (v, can, used) = c.query_row(
            "SELECT current_setting('server_version_num'), COALESCE(has_schema_privilege(current_schema(),'CREATE'), false), to_regclass('comicscache_schema') IS NOT NULL",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, bool>(2)?)),
        )?;
        let books = if used { Some(c.query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0))?) } else { None };
        Ok((v.parse().unwrap_or(0), can, books))
    });
    let (version, can_create, books) = r.map_err(|e| explain(&e))?;
    if version < 130_000 {
        return Err("ComicsCache needs PostgreSQL 13 or newer".into());
    }
    if !can_create {
        return Err("Connected, but this user isn't allowed to create tables there. Make the user the owner of the database.".into());
    }
    Ok(match books {
        Some(n) if n > 0 => format!("Connected to PostgreSQL {}. This database already holds a ComicsCache library with {n} books, which will be used as it is.", version / 10_000),
        _ => format!("Connected to PostgreSQL {}. The database is empty, so your library will be copied into it.", version / 10_000),
    })
}

/// Checks the server and uses it from the next start on.
pub fn use_server(core: &crate::ctx::Core, url: &str) -> Result<String, String> {
    changeable()?;
    let found = test(url)?;
    if core.db.server().is_some() && found.contains("is empty") {
        return Err("That database is empty. To move to another server, go back to SQLite first (that brings your library along), then switch to the new one.".into());
    }
    write_config(&core.data_dir, &Config { url: url.trim().to_string(), leave: false })?;
    Ok(format!("{found} Restart ComicsCache to switch."))
}

/// Goes back to SQLite at the next start, taking the library along.
pub fn use_sqlite(core: &crate::ctx::Core) -> Result<String, String> {
    changeable()?;
    if core.db.server().is_none() {
        return cancel_switch(core);
    }
    let mut c = read_config(&core.data_dir)?.ok_or("There is no saved PostgreSQL address")?;
    c.leave = true;
    write_config(&core.data_dir, &c)?;
    Ok("Restart ComicsCache to copy your library back to SQLite and use that".into())
}

/// Forgets a switch that was waiting for the next start.
pub fn cancel_switch(core: &crate::ctx::Core) -> Result<String, String> {
    changeable()?;
    if core.db.server().is_some() {
        let mut c = read_config(&core.data_dir)?.ok_or("There is no saved PostgreSQL address")?;
        c.leave = false;
        write_config(&core.data_dir, &c)?;
        return Ok("ComicsCache keeps using PostgreSQL".into());
    }
    let file = core.data_dir.join(CONFIG_FILE);
    if file.exists() {
        std::fs::remove_file(file).map_err(|e| e.to_string())?;
    }
    Ok("ComicsCache keeps using SQLite".into())
}

fn changeable() -> Result<(), String> {
    match env_url() {
        Some(_) => Err("The database is set by COMICSCACHE_DATABASE_URL, so change it there".into()),
        None => Ok(()),
    }
}

/// True when the server was chosen in the program, so the program can also drop it.
pub fn can_forget_server(data_dir: &Path) -> bool {
    env_url().is_none() && data_dir.join(CONFIG_FILE).exists()
}

/// Forgets the saved server without copying anything (when it can't be reached any more).
pub fn forget_server(data_dir: &Path) -> bool {
    can_forget_server(data_dir) && std::fs::rename(data_dir.join(CONFIG_FILE), data_dir.join("database-unused.json")).is_ok()
}

fn explain(e: &Error) -> String {
    let m = e.to_string();
    let hint = if m.contains("certificate") {
        ". If the server made its own certificate, give ComicsCache that certificate file (sslrootcert), or turn encryption off on a network you trust (sslmode=disable)"
    } else if m.contains("permission denied") {
        ". Make this user the owner of the database: ALTER DATABASE comicscache OWNER TO the_user"
    } else {
        ""
    };
    format!("{m}{hint}")
}

// ------------------------------------------------------------------ opening

/// Opens the chosen database at start-up, doing any pending move or restore first. Waits up to `patience`
/// for a server that isn't up yet. Returns the database and messages for the log.
pub fn open(data_dir: &Path, patience: Duration, exclusive: bool) -> Result<(Db, Vec<String>), String> {
    let file = data_dir.join(DB_FILE);
    let mut log = Vec::new();
    let config = match env_url() {
        Some(url) => Some(Config { url, leave: false }),
        None => read_config(data_dir)?,
    };
    if let Some(c) = &config {
        let db = open_server(&file, &c.url, patience, exclusive)?;
        if !c.leave {
            bring_data(&db, data_dir, &mut log)?;
            return Ok((db, log));
        }
        backup(&db, &data_dir.join(RESTORE_FILE)).map_err(|e| format!("Couldn't copy the library back to SQLite, so nothing was changed: {e}"))?;
        std::fs::remove_file(data_dir.join(CONFIG_FILE)).map_err(|e| e.to_string())?;
        log.push("Copied the library from PostgreSQL back to SQLite. The copy on the server was left as it is.".into());
    }
    log.extend(crate::maintenance::apply_pending_restore(data_dir));
    let db = Db::open_file(&file).map_err(|e| e.to_string())?;
    Ok((db, log))
}

fn open_server(file: &Path, url: &str, patience: Duration, exclusive: bool) -> Result<Db, String> {
    let until = Instant::now() + patience;
    let server = PgServer::new(url)?;
    let label = server.label();
    loop {
        let why = match if exclusive { server.claim() } else { server.with(|_| Ok(true)) } {
            Ok(true) => break,
            Ok(false) => "another running copy of ComicsCache is using this database".to_string(),
            Err(e) => {
                let m = explain(&e);
                // Only wait for what can pass: a server that is unreachable or still starting.
                let passing = m.contains("starting up") || matches!(&e, Error::SqliteFailure(f, _) if f.extended_code.get() == rusqlite::ffi::SQLITE_IOERR && !m.contains("certificate"));
                if !passing {
                    return Err(format!("{label}: {m}"));
                }
                m
            }
        };
        if Instant::now() >= until {
            return Err(format!("{label}: {why}"));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Db::open_server(file, server).map_err(|e| format!("{label}: {}", explain(&e)))
}

/// Restores a waiting backup into the server, or fills an empty one from the SQLite file.
fn bring_data(db: &Db, data_dir: &Path, log: &mut Vec<String>) -> Result<(), String> {
    let pending = data_dir.join(RESTORE_FILE);
    let file = data_dir.join(DB_FILE);
    if pending.exists() {
        let safety = data_dir.join("backups").join(format!("comicscache-before-restore-{}.db", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        std::fs::create_dir_all(safety.parent().unwrap()).map_err(|e| e.to_string())?;
        backup(db, &safety)?;
        let from = Db::open_file(&pending).map_err(|e| e.to_string())?;
        let r = copy(&from, db, true);
        from.close_thread_connection();
        r.map_err(|e| format!("Couldn't restore the backup, so nothing was changed: {e}"))?;
        remove_sqlite(&pending);
        log.push("Restored the database from a backup".into());
    } else if is_empty(db)? && file.exists() {
        let from = Db::open_file(&file).map_err(|e| e.to_string())?;
        let r = if is_empty(&from)? { Ok(0) } else { copy(&from, db, false) };
        from.close_thread_connection();
        let rows = r.map_err(|e| format!("Couldn't copy the library to PostgreSQL, so nothing was changed: {e}"))?;
        if rows > 0 {
            log.push(format!("Copied the library to PostgreSQL ({rows} rows). {} was left as it is.", file.display()));
        }
    }
    Ok(())
}

fn is_empty(db: &Db) -> Result<bool, String> {
    db.with(|c| c.query_row("SELECT (SELECT COUNT(*) FROM users) + (SELECT COUNT(*) FROM libraries)", [], |r| r.get::<_, i64>(0))).map(|n| n == 0).map_err(|e| e.to_string())
}

fn remove_sqlite(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", path.display())));
    }
}

// ------------------------------------------------------------------ copying

/// Saves a PostgreSQL database as a SQLite file. `dest` only appears once the copy is complete.
pub fn backup(db: &Db, dest: &Path) -> Result<(), String> {
    let part = PathBuf::from(format!("{}.part", dest.display()));
    remove_sqlite(&part);
    let to = Db::open_file(&part).map_err(|e| e.to_string())?;
    // Back to a single file: no -wal beside it.
    let r = copy(db, &to, false).and_then(|_| to.with(|c| c.execute_batch("PRAGMA journal_mode=DELETE")).map_err(|e| e.to_string()));
    to.close_thread_connection();
    if let Err(e) = r {
        remove_sqlite(&part);
        return Err(e);
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Copies every table from one engine to the other, all or nothing, and returns the number of rows.
/// `replace` empties the target first.
fn copy(from: &Db, to: &Db, replace: bool) -> Result<u64, String> {
    assert!(from.server().is_some() != to.server().is_some(), "copies go between the two engines");
    let rows = from
        .with(|f| f.snapshot(|f| to.with(|t| t.transaction(|t| copy_tables(f, t, replace)))))
        .map_err(|e| e.to_string())?;
    crate::repo::rebuild_index(to).map_err(|e| e.to_string())?;
    // Let the engine plan its queries for the size the tables have now.
    let _ = to.with(|c| c.execute_batch("ANALYZE"));
    Ok(rows)
}

fn copy_tables(from: &Connection, to: &Connection, replace: bool) -> DbResult<u64> {
    let have = tables(to)?;
    let names: Vec<String> = tables(from)?.into_iter().filter(|t| have.contains(t)).collect();
    if replace {
        // Children first, so no row is left pointing at one that is gone.
        for t in names.iter().rev() {
            to.execute(&format!("DELETE FROM \"{t}\""), [])?;
        }
    }
    let mut total = 0;
    for t in &names {
        total += copy_table(from, to, t).map_err(|e| text_error(&format!("table {t}: {e}")))?;
    }
    Ok(total)
}

fn copy_table(from: &Connection, to: &Connection, table: &str) -> DbResult<u64> {
    let have = columns(to, table)?;
    let cols: Vec<String> = columns(from, table)?.into_iter().filter(|c| have.contains(c)).collect();
    let list = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
    let insert = |rows: usize| {
        let row = |r: usize| format!("({})", (1..=cols.len()).map(|c| format!("?{}", r * cols.len() + c)).collect::<Vec<_>>().join(","));
        format!("INSERT INTO \"{table}\"({list}) VALUES {}", (0..rows).map(row).collect::<Vec<_>>().join(","))
    };
    // Both engines cap the number of parameters in a statement (SQLite at 32766).
    let batch = (16_000 / cols.len().max(1)).clamp(1, 500);
    let full = insert(batch);
    let mut waiting: Vec<Value> = Vec::with_capacity(batch * cols.len());
    let mut rows = 0u64;
    from.for_each_row(&format!("SELECT {list} FROM \"{table}\""), |r| {
        waiting.extend_from_slice(r);
        rows += 1;
        if waiting.len() == batch * cols.len() {
            to.execute(&full, params_from_iter(waiting.drain(..)))?;
        }
        Ok(())
    })?;
    if !waiting.is_empty() {
        to.execute(&insert(waiting.len() / cols.len()), params_from_iter(waiting.drain(..)))?;
    }
    let arrived: i64 = to.query_row(&format!("SELECT COUNT(*) FROM \"{table}\""), [], |r| r.get(0))?;
    if arrived as u64 != rows {
        return Err(text_error(&format!("{rows} rows were read but {arrived} arrived")));
    }
    if to.is_postgres() && cols.iter().any(|c| c == "id") {
        to.raw_batch(&reset_ids_sql(table))?;
    }
    Ok(rows)
}

fn strings(c: &Connection, sql: &str) -> DbResult<Vec<String>> {
    c.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
}

/// The program's own tables, each after the ones it refers to. The search index is left out: it is rebuilt.
fn tables(c: &Connection) -> DbResult<Vec<String>> {
    let pg = c.is_postgres();
    let all = strings(
        c,
        if pg {
            "SELECT relname FROM pg_class WHERE relnamespace = current_schema()::regnamespace AND relkind='r' AND relname NOT IN ('search_fts','comicscache_schema') ORDER BY 1"
        } else {
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite%' AND name NOT LIKE 'search_fts%' ORDER BY 1"
        },
    )?;
    let mut left = Vec::new();
    for t in all {
        let refs = strings(
            c,
            &if pg {
                format!("SELECT p.relname FROM pg_constraint k JOIN pg_class p ON p.oid=k.confrelid WHERE k.contype='f' AND k.conrelid = '\"{t}\"'::regclass")
            } else {
                format!("SELECT \"table\" FROM pragma_foreign_key_list('{t}')")
            },
        )?;
        left.push((t, refs));
    }
    let mut out: Vec<String> = Vec::new();
    while !left.is_empty() {
        let i = left
            .iter()
            .position(|(t, refs)| refs.iter().all(|r| r == t || !left.iter().any(|(x, _)| x == r)))
            .ok_or_else(|| text_error("the tables refer to each other in a circle"))?;
        out.push(left.remove(i).0);
    }
    Ok(out)
}

fn columns(c: &Connection, table: &str) -> DbResult<Vec<String>> {
    strings(
        c,
        &if c.is_postgres() {
            format!("SELECT attname FROM pg_attribute WHERE attrelid = '\"{table}\"'::regclass AND attnum > 0 AND NOT attisdropped AND attgenerated = '' ORDER BY attnum")
        } else {
            format!("SELECT name FROM pragma_table_info('{table}')")
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_makes_a_safe_address() {
        let f = ServerForm { host: "nas".into(), user: "me".into(), password: "p@ss/#1".into(), ..Default::default() };
        assert_eq!(f.url().unwrap(), "postgres://me:p%40ss%2F%231@nas:5432/comicscache?sslmode=prefer");
        assert_eq!(PgServer::new(&f.url().unwrap()).unwrap().label(), "comicscache on nas:5432");
        let v6 = ServerForm { host: "fd00::5".into(), ..f.clone() };
        assert!(PgServer::new(&v6.url().unwrap()).unwrap().label().contains("fd00::5"));
        assert!(ServerForm { port: "x".into(), ..f.clone() }.url().is_err());
        assert!(ServerForm { user: String::new(), ..f }.url().is_err());
    }

    #[test]
    fn saved_address_is_encrypted_and_can_be_dropped() {
        let dir = tempfile::tempdir().unwrap();
        write_config(dir.path(), &Config { url: "postgres://u:hunter22@h/db".into(), leave: false }).unwrap();
        assert!(!std::fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap().contains("hunter22"));
        assert_eq!(read_config(dir.path()).unwrap().unwrap().url, "postgres://u:hunter22@h/db");
        assert!(forget_server(dir.path()));
        assert!(read_config(dir.path()).unwrap().is_none());
    }

    #[test]
    fn without_a_choice_it_is_sqlite() {
        let dir = tempfile::tempdir().unwrap();
        let (db, _) = open(dir.path(), Duration::ZERO, true).unwrap();
        assert!(db.server().is_none());
        assert!(dir.path().join(DB_FILE).exists());
    }

    /// The whole journey: SQLite → PostgreSQL → backup → restore → back to SQLite. Needs a server, so it
    /// only does anything with COMICSCACHE_TEST_DATABASE_URL set.
    #[test]
    fn a_library_moves_to_the_server_and_back() {
        let Ok(base) = std::env::var("COMICSCACHE_TEST_DATABASE_URL") else { return };
        let dir = tempfile::tempdir().unwrap();
        let schema = format!("move_{}", std::process::id());
        PgServer::new(&base).unwrap().with(|c| c.raw_batch(&format!("DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}"))).unwrap();
        let url = format!("{base}{}options=-c%20search_path%3D{schema}", if base.contains('?') { "&" } else { "?" });
        let choose = |leave| write_config(dir.path(), &Config { url: url.clone(), leave }).unwrap();
        let start = || open(dir.path(), Duration::from_secs(5), true).unwrap();
        let find = |db: &Db, q: &str| -> i64 {
            db.with(|c| c.query_row("SELECT COUNT(*) FROM search_fts WHERE search_fts MATCH ?1", [crate::db::fts_query(q)], |r| r.get(0))).unwrap()
        };
        let count = |db: &Db, t: &str| -> i64 { db.with(|c| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))).unwrap() };

        // A SQLite library, with more rows than one batch and a zero byte that PostgreSQL can't store.
        let (lite, _) = start();
        let password: String = {
            use rand::RngExt;
            rand::rng().sample_iter(&rand::distr::Alphanumeric).take(12).map(char::from).collect()
        };
        crate::auth::create_user(&lite, "John", &password, true).unwrap();
        lite.tx(|c| {
            c.execute("INSERT INTO libraries(id,name,root_path,created_at) VALUES(7,'L','/x','t')", [])?;
            for i in 1..=1234i64 {
                c.execute("INSERT INTO series(id,library_id,folder_path,name,year,created_at,updated_at) VALUES(?1,7,?2,?3,?4,'t','t')", crate::sql::params![i, format!("/x/{i}"), if i == 5 { "Pok\u{e9}mon\0".to_string() } else { format!("Series {i}") }, (i % 2 == 0).then_some(1990 + i % 30)])?;
            }
            c.execute("INSERT INTO books(series_id,library_id,path,file_name,format,number_sort,created_at,updated_at) VALUES(5,7,'/x/5/1.cbz','1.cbz','cbz',1.5,'t','t')", [])?;
            Ok(())
        })
        .unwrap();
        lite.close_thread_connection();

        choose(false);
        let (pg, log) = start();
        assert!(log[0].starts_with("Copied the library to PostgreSQL"), "{log:?}");
        assert!(pg.server().is_some());
        assert_eq!((count(&pg, "series"), count(&pg, "books"), count(&pg, "users")), (1234, 1, 1));
        assert_eq!(count(&pg, "series WHERE year IS NULL"), 617);
        assert_eq!((find(&pg, "pokemon"), find(&pg, "POK\u{c9}"), find(&pg, "nothing")), (2, 2, 0), "the series and its book");
        assert!(crate::auth::create_user(&pg, "JOHN", &password, false).is_err(), "names differ only in case");
        // New rows are numbered after the copied ones.
        let id = pg.with(|c| c.execute("INSERT INTO series(library_id,folder_path,name,created_at,updated_at) VALUES(7,'/new','New','t','t')", []).map(|_| c.last_insert_rowid())).unwrap();
        assert_eq!(id, 1235);
        // A second copy of the program is kept out.
        assert!(open(dir.path(), Duration::ZERO, true).err().unwrap().contains("another running copy"));

        // A backup is an ordinary SQLite library; restoring brings the server back to it.
        let saved = dir.path().join("saved.db");
        backup(&pg, &saved).unwrap();
        assert!(!dir.path().join("saved.db.part").exists());
        pg.with(|c| c.execute("DELETE FROM series WHERE id > 10", [])).unwrap();
        std::fs::copy(&saved, dir.path().join(RESTORE_FILE)).unwrap();
        drop(pg);
        let (pg, log) = start();
        assert_eq!(log, ["Restored the database from a backup"]);
        assert_eq!(count(&pg, "series"), 1235);
        assert!(!dir.path().join(RESTORE_FILE).exists());
        assert_eq!(std::fs::read_dir(dir.path().join("backups")).unwrap().count(), 1, "what was replaced is kept");
        drop(pg);
        // Starting again changes nothing.
        let (pg, log) = start();
        assert!(log.is_empty(), "{log:?}");
        drop(pg);

        choose(true);
        let (lite, _) = start();
        assert!(lite.server().is_none());
        assert_eq!((count(&lite, "series"), find(&lite, "pokemon")), (1235, 2));
        assert!(read_config(dir.path()).unwrap().is_none());
    }
}
