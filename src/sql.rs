//! One small database interface with two engines behind it: the bundled SQLite (the default) and an
//! optional PostgreSQL server.
//!
//! It keeps rusqlite's shape (`prepare`, `query_map`, `query_row`, `execute`, `params!`), so the rest of
//! the program writes one set of SQL, in SQLite's dialect. For PostgreSQL that SQL is converted here by
//! [`translate`] and [`translate_ddl`]. When you add SQL, stay with what both engines understand:
//! - `INSERT OR IGNORE`, `COLLATE NOCASE`, `LIKE`, `instr()`, `?1` parameters and `search_fts MATCH ?1` convert;
//! - use `ON CONFLICT … DO UPDATE` rather than `INSERT OR REPLACE`;
//! - cast before joining a number to text (`CAST(year AS TEXT)`), and count with `SUM(CASE WHEN … END)`;
//! - conditions are true or false, not 1 or 0: write `1=1`, never `AND 1`;
//! - write `CAST(?1 AS BIGINT) IS NULL` when nothing else tells the server a parameter's type.
//!
//! `COMICSCACHE_TEST_DATABASE_URL=postgres://… cargo test` runs the whole test suite on PostgreSQL.

use postgres::types::{IsNull, Kind, Type};
use regex::{Captures, Regex};
use rusqlite::types::{FromSql, Value, ValueRef};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::error::Error as StdError;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

pub use rusqlite::{Error, OptionalExtension};
pub type Result<T, E = Error> = std::result::Result<T, E>;

// ------------------------------------------------------------------ parameters

/// Anything that can be passed as a statement's parameters.
pub trait Params {
    fn values(self) -> Vec<Value>;
}

/// A Rust value that can be a parameter.
pub trait Param {
    fn value(&self) -> Value;
}
macro_rules! int_param {
    ($($t:ty)+) => {$(
        impl Param for $t {
            fn value(&self) -> Value {
                Value::Integer(*self as i64)
            }
        }
    )+};
}
int_param!(bool i32 i64 u8 u16 u32 u64 usize);
impl Param for f64 {
    fn value(&self) -> Value {
        Value::Real(*self)
    }
}
impl Param for f32 {
    fn value(&self) -> Value {
        Value::Real(*self as f64)
    }
}
impl Param for str {
    fn value(&self) -> Value {
        Value::Text(self.to_string())
    }
}
impl Param for String {
    fn value(&self) -> Value {
        Value::Text(self.clone())
    }
}
impl Param for std::borrow::Cow<'_, str> {
    fn value(&self) -> Value {
        Value::Text(self.to_string())
    }
}
impl Param for Value {
    fn value(&self) -> Value {
        self.clone()
    }
}
impl<T: Param> Param for Option<T> {
    fn value(&self) -> Value {
        self.as_ref().map_or(Value::Null, |v| v.value())
    }
}
impl<T: Param + ?Sized> Param for &T {
    fn value(&self) -> Value {
        (**self).value()
    }
}

/// Parameters of different types: `params![id, name]`.
#[macro_export]
macro_rules! sql_params {
    ($($p:expr),* $(,)?) => { &[$(&$p as &dyn $crate::sql::Param),*] as &[&dyn $crate::sql::Param] };
}
pub use crate::sql_params as params;

impl Params for &[&dyn Param] {
    fn values(self) -> Vec<Value> {
        self.iter().map(|v| v.value()).collect()
    }
}
impl Params for [&(dyn Param + Send + Sync); 0] {
    fn values(self) -> Vec<Value> {
        Vec::new()
    }
}
macro_rules! array_params {
    ($($n:literal)+) => {$(
        impl<T: Param> Params for [T; $n] {
            fn values(self) -> Vec<Value> {
                self.iter().map(|v| v.value()).collect()
            }
        }
    )+};
}
array_params!(1 2 3 4 5 6 7 8);

pub struct ParamsFromIter<I>(I);
pub fn params_from_iter<I: IntoIterator<Item = T>, T: Param>(i: I) -> ParamsFromIter<I> {
    ParamsFromIter(i)
}
impl<I: IntoIterator<Item = T>, T: Param> Params for ParamsFromIter<I> {
    fn values(self) -> Vec<Value> {
        self.0.into_iter().map(|v| v.value()).collect()
    }
}

// ------------------------------------------------------------------ rows

pub enum Row<'a> {
    Sqlite(&'a rusqlite::Row<'a>),
    Pg { names: &'a [String], values: &'a [Value] },
}

/// A column, by position or by name.
pub trait Column: Copy {
    fn index(self, names: &[String]) -> Option<usize>;
    fn sqlite<T: FromSql>(self, r: &rusqlite::Row) -> Result<T>;
}
impl Column for usize {
    fn index(self, names: &[String]) -> Option<usize> {
        (self < names.len()).then_some(self)
    }
    fn sqlite<T: FromSql>(self, r: &rusqlite::Row) -> Result<T> {
        r.get(self)
    }
}
impl Column for &str {
    fn index(self, names: &[String]) -> Option<usize> {
        names.iter().position(|n| n.eq_ignore_ascii_case(self))
    }
    fn sqlite<T: FromSql>(self, r: &rusqlite::Row) -> Result<T> {
        r.get(self)
    }
}

impl Row<'_> {
    pub fn get<C: Column, T: FromSql>(&self, col: C) -> Result<T> {
        match self {
            Row::Sqlite(r) => col.sqlite(r),
            Row::Pg { names, values } => {
                let i = col.index(names).ok_or(Error::InvalidColumnIndex(names.len()))?;
                let v = ValueRef::from(&values[i]);
                T::column_result(v).map_err(|e| Error::FromSqlConversionFailure(i, v.data_type(), Box::new(e)))
            }
        }
    }
}

// ------------------------------------------------------------------ connections

pub enum Connection {
    Sqlite(rusqlite::Connection),
    Pg(PgConn),
}

pub enum Statement<'c> {
    Sqlite { st: rusqlite::Statement<'c>, names: Vec<String> },
    Pg { conn: &'c PgConn, st: postgres::Statement, names: Vec<String> },
}

impl Statement<'_> {
    pub fn column_names(&self) -> impl Iterator<Item = &str> {
        let (Statement::Sqlite { names, .. } | Statement::Pg { names, .. }) = self;
        names.iter().map(|s| s.as_str())
    }

    /// Runs the query and maps every row. All rows are read before this returns.
    pub fn query_map<T, P: Params, F: FnMut(&Row) -> Result<T>>(&mut self, p: P, mut f: F) -> Result<std::vec::IntoIter<Result<T>>> {
        let vals = p.values();
        let mut out = Vec::new();
        match self {
            Statement::Sqlite { st, .. } => {
                let mut rows = st.query(rusqlite::params_from_iter(vals.iter()))?;
                while let Some(r) = rows.next()? {
                    out.push(f(&Row::Sqlite(r)));
                }
            }
            Statement::Pg { conn, st, names } => {
                for values in conn.query(st, &vals)? {
                    out.push(f(&Row::Pg { names, values: &values }));
                }
            }
        }
        Ok(out.into_iter())
    }
}

impl Connection {
    pub fn is_postgres(&self) -> bool {
        matches!(self, Connection::Pg(_))
    }

    pub fn prepare(&self, sql: &str) -> Result<Statement<'_>> {
        match self {
            Connection::Sqlite(c) => {
                let st = c.prepare(sql)?;
                let names = st.column_names().map(|s| s.to_string()).collect();
                Ok(Statement::Sqlite { st, names })
            }
            Connection::Pg(conn) => {
                let st = conn.prepare(sql)?;
                let names = st.columns().iter().map(|c| c.name().to_string()).collect();
                Ok(Statement::Pg { conn, st, names })
            }
        }
    }

    /// Runs one statement and returns how many rows it changed.
    pub fn execute<P: Params>(&self, sql: &str, p: P) -> Result<usize> {
        match self {
            Connection::Sqlite(c) => c.execute(sql, rusqlite::params_from_iter(p.values().iter())),
            Connection::Pg(c) => {
                let st = c.prepare(sql)?;
                let n = c.execute(&st, &p.values())?;
                c.follow_explicit_id(sql)?;
                Ok(n)
            }
        }
    }

    /// The first row of a query; `Error::QueryReturnedNoRows` when there is none.
    pub fn query_row<T, P: Params, F: FnOnce(&Row) -> Result<T>>(&self, sql: &str, p: P, f: F) -> Result<T> {
        match self {
            Connection::Sqlite(c) => c.query_row(sql, rusqlite::params_from_iter(p.values().iter()), |r| f(&Row::Sqlite(r))),
            Connection::Pg(c) => {
                let st = c.prepare(sql)?;
                let names: Vec<String> = st.columns().iter().map(|c| c.name().to_string()).collect();
                let rows = c.query(&st, &p.values())?;
                let values = rows.first().ok_or(Error::QueryReturnedNoRows)?;
                f(&Row::Pg { names: &names, values })
            }
        }
    }

    /// Runs several statements separated by `;`, table definitions included.
    pub fn execute_batch(&self, sql: &str) -> Result<()> {
        match self {
            Connection::Sqlite(c) => c.execute_batch(sql),
            Connection::Pg(c) => {
                for s in translate_ddl(sql) {
                    c.batch(&s)?;
                    c.follow_explicit_id(&s)?;
                }
                Ok(())
            }
        }
    }

    /// Runs a script exactly as written, for the few that belong to one engine only.
    pub fn raw_batch(&self, sql: &str) -> Result<()> {
        match self {
            Connection::Sqlite(c) => c.execute_batch(sql),
            Connection::Pg(c) => c.batch(sql),
        }
    }

    /// The id given to the row this connection inserted last.
    pub fn last_insert_rowid(&self) -> i64 {
        match self {
            Connection::Sqlite(c) => c.last_insert_rowid(),
            Connection::Pg(_) => self.query_row("SELECT lastval()", [], |r| r.get(0)).unwrap_or(0),
        }
    }

    /// Runs `f` in a write transaction. Write transactions run one at a time on both engines, so
    /// "look, then insert" is safe in one.
    pub fn transaction<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.in_transaction("BEGIN IMMEDIATE", "BEGIN; SELECT pg_advisory_xact_lock(hashtext('comicscache-write'), hashtext(current_schema()))", f)
    }

    /// Runs `f` on one unchanging view of the data, while others go on writing.
    pub fn snapshot<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.in_transaction("BEGIN", "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY", f)
    }

    fn in_transaction<T>(&self, sqlite: &str, pg: &str, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let run = |s: &str| match self {
            Connection::Sqlite(c) => c.execute_batch(s),
            Connection::Pg(c) => c.batch(s),
        };
        if let Connection::Pg(c) = self {
            c.failed.set(false);
        }
        run(if self.is_postgres() { pg } else { sqlite })?;
        let r = f(self);
        // PostgreSQL turns COMMIT into a silent ROLLBACK once any statement has failed. Report that.
        let r = match (r, self) {
            (Ok(_), Connection::Pg(c)) if c.failed.get() => Err(text_error("a statement in this transaction failed, so nothing was saved")),
            (r, _) => r,
        };
        match r {
            Ok(v) => {
                run("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = run("ROLLBACK");
                Err(e)
            }
        }
    }

    /// Goes through a query's rows without holding them all in memory. Call it inside
    /// [`Connection::snapshot`] or [`Connection::transaction`].
    pub fn for_each_row(&self, sql: &str, mut f: impl FnMut(&[Value]) -> Result<()>) -> Result<()> {
        match self {
            Connection::Sqlite(c) => {
                let mut st = c.prepare(sql)?;
                let n = st.column_count();
                let mut rows = st.query([])?;
                while let Some(r) = rows.next()? {
                    f(&(0..n).map(|i| r.get(i)).collect::<Result<Vec<Value>>>()?)?;
                }
                Ok(())
            }
            Connection::Pg(c) => {
                c.batch(&format!("DECLARE cc_rows NO SCROLL CURSOR FOR {}", translate(sql)))?;
                loop {
                    let rows = c.query_text("FETCH 1000 FROM cc_rows")?;
                    if rows.is_empty() {
                        break;
                    }
                    for r in &rows {
                        f(r)?;
                    }
                }
                c.batch("CLOSE cc_rows")
            }
        }
    }
}

/// One PostgreSQL connection, with the statements it has prepared so far.
pub struct PgConn {
    client: RefCell<postgres::Client>,
    statements: RefCell<HashMap<String, postgres::Statement>>,
    failed: Cell<bool>,
    last_used: Cell<Instant>,
}

/// Screens page with LIMIT/OFFSET written into the SQL, so the cache needs a limit.
const MAX_STATEMENTS: usize = 300;

impl PgConn {
    fn check<T>(&self, r: std::result::Result<T, postgres::Error>) -> Result<T> {
        self.last_used.set(Instant::now());
        r.map_err(|e| {
            self.failed.set(true);
            pg_error(&e)
        })
    }

    fn prepare(&self, sql: &str) -> Result<postgres::Statement> {
        if let Some(st) = self.statements.borrow().get(sql) {
            return Ok(st.clone());
        }
        let r = self.client.borrow_mut().prepare(&translate(sql));
        let st = self.check(r)?;
        let mut cache = self.statements.borrow_mut();
        if cache.len() >= MAX_STATEMENTS {
            cache.clear();
        }
        cache.insert(sql.to_string(), st.clone());
        Ok(st)
    }

    fn count_params(st: &postgres::Statement, vals: &[Value]) -> Result<()> {
        let want = st.params().len();
        if want == vals.len() { Ok(()) } else { Err(Error::InvalidParameterCount(vals.len(), want)) }
    }

    fn query(&self, st: &postgres::Statement, vals: &[Value]) -> Result<Vec<Vec<Value>>> {
        Self::count_params(st, vals)?;
        let p: Vec<PgParam> = vals.iter().map(PgParam).collect();
        let p: Vec<&(dyn postgres::types::ToSql + Sync)> = p.iter().map(|x| x as _).collect();
        let r = self.client.borrow_mut().query(st, &p);
        rows_to_values(&self.check(r)?)
    }

    fn query_text(&self, sql: &str) -> Result<Vec<Vec<Value>>> {
        let r = self.client.borrow_mut().query(sql, &[]);
        rows_to_values(&self.check(r)?)
    }

    fn execute(&self, st: &postgres::Statement, vals: &[Value]) -> Result<usize> {
        Self::count_params(st, vals)?;
        let p: Vec<PgParam> = vals.iter().map(PgParam).collect();
        let p: Vec<&(dyn postgres::types::ToSql + Sync)> = p.iter().map(|x| x as _).collect();
        let r = self.client.borrow_mut().execute(st, &p);
        Ok(self.check(r)? as usize)
    }

    fn batch(&self, sql: &str) -> Result<()> {
        let r = self.client.borrow_mut().batch_execute(sql);
        self.check(r)
    }

    /// SQLite numbers the next row after the highest id. A PostgreSQL sequence doesn't notice ids that
    /// were written explicitly, so move it along after such an insert.
    fn follow_explicit_id(&self, sql: &str) -> Result<()> {
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*INSERT (?:OR IGNORE )?INTO (\w+)\s*\(id\b").unwrap());
        match RE.captures(sql) {
            Some(c) => self.batch(&reset_ids_sql(&c[1])),
            None => Ok(()),
        }
    }

    /// False when the server went away while this connection sat unused.
    fn usable(&self) -> bool {
        let mut c = self.client.borrow_mut();
        !c.is_closed() && (self.last_used.get().elapsed() < Duration::from_secs(20) || c.is_valid(Duration::from_secs(3)).is_ok())
    }
}

/// Makes `table`'s next automatic id follow the highest one in use.
pub fn reset_ids_sql(table: &str) -> String {
    format!("SELECT setval(pg_get_serial_sequence('{table}','id'), (SELECT COALESCE(MAX(id),0)+1 FROM {table}), false)")
}

/// An error with a message of our own.
pub fn text_error(msg: &str) -> Error {
    Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR), Some(msg.to_string()))
}

fn pg_error(e: &postgres::Error) -> Error {
    let Some(d) = e.as_db_error() else {
        let why = e.source().map(|s| format!(": {s}")).unwrap_or_default();
        return Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR), Some(format!("PostgreSQL: {e}{why}")));
    };
    // Callers recognise SQLite's words for a value that is already taken.
    if d.code() == &postgres::error::SqlState::UNIQUE_VIOLATION {
        return Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT), Some(format!("UNIQUE constraint failed: {}", d.constraint().unwrap_or("?"))));
    }
    // Class 42 is a mistake in the SQL. Many callers fall back to an empty list, so make sure it is noticed.
    if d.code().code().starts_with("42") {
        log::error!(target: "comicscache", "PostgreSQL refused a statement: {}", d.message());
        #[cfg(test)]
        if d.code() != &postgres::error::SqlState::INSUFFICIENT_PRIVILEGE {
            panic!("PostgreSQL refused a statement: {} (at {:?})", d.message(), d.position());
        }
    }
    // Class 23 is "a constraint was violated", the one kind of failure callers may look for.
    let code = if d.code().code().starts_with("23") { rusqlite::ffi::SQLITE_CONSTRAINT } else { rusqlite::ffi::SQLITE_ERROR };
    Error::SqliteFailure(rusqlite::ffi::Error::new(code), Some(format!("PostgreSQL: {}", d.message())))
}

/// A value written in whatever type the server expects for that parameter, as SQLite's column
/// affinity would.
#[derive(Debug)]
struct PgParam<'a>(&'a Value);

type BoxError = Box<dyn StdError + Sync + Send>;

impl postgres::types::ToSql for PgParam<'_> {
    fn to_sql(&self, ty: &Type, out: &mut postgres::types::private::BytesMut) -> std::result::Result<IsNull, BoxError> {
        let int = || -> std::result::Result<i64, BoxError> {
            match self.0 {
                Value::Integer(i) => Ok(*i),
                Value::Real(f) if f.fract() == 0.0 => Ok(*f as i64),
                Value::Text(s) => Ok(s.trim().parse()?),
                v => Err(format!("{v:?} isn't a whole number").into()),
            }
        };
        let float = || -> std::result::Result<f64, BoxError> {
            match self.0 {
                Value::Integer(i) => Ok(*i as f64),
                Value::Real(f) => Ok(*f),
                Value::Text(s) => Ok(s.trim().parse()?),
                v => Err(format!("{v:?} isn't a number").into()),
            }
        };
        if matches!(self.0, Value::Null) {
            return Ok(IsNull::Yes);
        }
        match *ty {
            Type::INT8 => int()?.to_sql(ty, out),
            Type::INT4 => i32::try_from(int()?)?.to_sql(ty, out),
            Type::INT2 => i16::try_from(int()?)?.to_sql(ty, out),
            Type::BOOL => (int()? != 0).to_sql(ty, out),
            Type::FLOAT8 => float()?.to_sql(ty, out),
            Type::FLOAT4 => (float()? as f32).to_sql(ty, out),
            Type::BYTEA => match self.0 {
                Value::Blob(b) => b.to_sql(ty, out),
                Value::Text(s) => s.as_bytes().to_sql(ty, out),
                v => Err(format!("{v:?} isn't binary data").into()),
            },
            Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::UNKNOWN => {
                let s = match self.0 {
                    // PostgreSQL text can't hold a zero byte, which badly made file metadata sometimes has.
                    Value::Text(s) => s.replace('\0', ""),
                    Value::Integer(i) => i.to_string(),
                    Value::Real(f) => f.to_string(),
                    v => return Err(format!("{v:?} isn't text").into()),
                };
                s.to_sql(&Type::TEXT, out)
            }
            _ => Err(format!("ComicsCache doesn't send {ty} parameters").into()),
        }
    }
    fn accepts(_: &Type) -> bool {
        true
    }
    postgres::types::to_sql_checked!();
}

/// A result cell as one of SQLite's value types.
struct Cell_(Value);

impl<'a> postgres::types::FromSql<'a> for Cell_ {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, BoxError> {
        use postgres::types::FromSql as Pg;
        Ok(Cell_(match *ty {
            Type::INT8 => Value::Integer(Pg::from_sql(ty, raw)?),
            Type::INT4 => Value::Integer(<i32 as Pg>::from_sql(ty, raw)? as i64),
            Type::INT2 => Value::Integer(<i16 as Pg>::from_sql(ty, raw)? as i64),
            Type::BOOL => Value::Integer(<bool as Pg>::from_sql(ty, raw)? as i64),
            Type::FLOAT8 => Value::Real(Pg::from_sql(ty, raw)?),
            Type::FLOAT4 => Value::Real(<f32 as Pg>::from_sql(ty, raw)? as f64),
            Type::BYTEA => Value::Blob(Pg::from_sql(ty, raw)?),
            Type::NUMERIC => numeric(raw)?,
            // setval() and friends return nothing useful.
            Type::VOID => Value::Null,
            Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::UNKNOWN => Value::Text(Pg::from_sql(ty, raw)?),
            _ => return Err(format!("ComicsCache doesn't read {ty} columns").into()),
        }))
    }
    fn accepts(ty: &Type) -> bool {
        matches!(ty.kind(), Kind::Simple | Kind::Pseudo)
    }
}

/// NUMERIC (what SUM and AVG over whole numbers give): whole numbers stay integers, as in SQLite.
/// Layout: digit count, weight, sign, decimals shown, then base-10000 digits.
fn numeric(raw: &[u8]) -> std::result::Result<Value, BoxError> {
    let word = |i: usize| -> std::result::Result<i16, BoxError> {
        Ok(i16::from_be_bytes(raw.get(i * 2..i * 2 + 2).ok_or("short NUMERIC")?.try_into()?))
    };
    let (n, weight, sign, scale) = (word(0)? as usize, word(1)? as i32, word(2)?, word(3)?);
    let (mut int, mut real) = (Some(0i64), 0f64);
    for i in 0..n {
        let d = word(4 + i)? as i64;
        let exp = weight - i as i32;
        real += d as f64 * 10000f64.powi(exp);
        int = if exp < 0 { int } else { int.and_then(|t| 10000i64.checked_pow(exp as u32)?.checked_mul(d)?.checked_add(t)) };
    }
    let neg = sign != 0;
    Ok(match int {
        Some(v) if scale == 0 => Value::Integer(if neg { -v } else { v }),
        _ => Value::Real(if neg { -real } else { real }),
    })
}

fn rows_to_values(rows: &[postgres::Row]) -> Result<Vec<Vec<Value>>> {
    rows.iter()
        .map(|r| (0..r.len()).map(|i| r.try_get::<_, Option<Cell_>>(i).map(|c| c.map_or(Value::Null, |c| c.0)).map_err(|e| pg_error(&e))).collect())
        .collect()
}

// ------------------------------------------------------------------ the PostgreSQL server

/// A PostgreSQL server and the connections to it that are free right now.
pub struct PgServer {
    config: postgres::Config,
    tls: tokio_postgres_rustls::MakeRustlsConnect,
    idle: Mutex<Vec<PgConn>>,
    /// Held for as long as the program runs, so a second copy can't use the same database.
    claim: Mutex<Option<PgConn>>,
}

const MAX_IDLE: usize = if cfg!(test) { 1 } else { 8 };

impl PgServer {
    /// Reads `postgres://user:password@host:5432/database`. Extra options go after `?`: `sslmode`,
    /// `connect_timeout` and the rest of what PostgreSQL's own tools take, plus `sslrootcert`, a file with the
    /// certificate to trust when the server signed its own.
    pub fn new(url: &str) -> std::result::Result<PgServer, String> {
        let url = url.trim();
        if !url.starts_with("postgres://") && !url.starts_with("postgresql://") {
            return Err("The address should look like postgres://user:password@host:5432/comicscache".into());
        }
        let (url, cert) = take_option(url, "sslrootcert");
        // The parser's own messages can repeat parts of the address, and with it the password.
        let mut config: postgres::Config = url.parse().map_err(|_| "That PostgreSQL address isn't valid. Special characters in the password have to be percent-encoded (@ is %40, / is %2F, # is %23).".to_string())?;
        if config.get_dbname().is_none() {
            return Err("The PostgreSQL address has no database name at the end, for example /comicscache".into());
        }
        if config.get_connect_timeout().is_none() {
            config.connect_timeout(Duration::from_secs(8));
        }
        config.keepalives_idle(Duration::from_secs(60));
        config.tcp_user_timeout(Duration::from_secs(30));
        config.application_name("ComicsCache");
        // Debian's PostgreSQL offers encryption with a certificate it made itself, which can't be checked. Between
        // programs on one computer there is nobody to hide from, so "when offered" means "no" there.
        if cert.is_none() && config.get_ssl_mode() == postgres::config::SslMode::Prefer && is_this_computer(&config) {
            config.ssl_mode(postgres::config::SslMode::Disable);
        }
        if let Some(p) = config.get_password() {
            crate::secrets::remember(&String::from_utf8_lossy(p));
        }
        Ok(PgServer { config, tls: tokio_postgres_rustls::MakeRustlsConnect::new(tls_config(cert.as_deref())?), idle: Mutex::new(Vec::new()), claim: Mutex::new(None) })
    }

    /// Uses `schema` instead of the user's default one.
    #[cfg(test)]
    pub fn with_schema(mut self, schema: &str) -> PgServer {
        self.config.options(&format!("-c search_path={schema}"));
        self
    }

    /// "comicscache on nas:5432", without user name or password.
    pub fn label(&self) -> String {
        use postgres::config::Host;
        let host = match self.config.get_hosts().first() {
            Some(Host::Tcp(h)) => h.clone(),
            #[cfg(unix)]
            Some(Host::Unix(p)) => p.display().to_string(),
            None => "localhost".into(),
        };
        format!("{} on {host}:{}", self.config.get_dbname().unwrap_or("?"), self.config.get_ports().first().unwrap_or(&5432))
    }

    fn connect(&self) -> Result<PgConn> {
        let client = self.config.connect(self.tls.clone()).map_err(|e| pg_error(&e))?;
        Ok(PgConn { client: RefCell::new(client), statements: Default::default(), failed: Cell::new(false), last_used: Cell::new(Instant::now()) })
    }

    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = loop {
            let next = self.idle.lock().unwrap().pop();
            match next {
                Some(c) if c.usable() => break c,
                Some(_) => continue,
                None => break self.connect()?,
            }
        };
        let conn = Connection::Pg(conn);
        let r = f(&conn);
        if let Connection::Pg(c) = conn {
            let mut idle = self.idle.lock().unwrap();
            if !c.client.borrow().is_closed() && idle.len() < MAX_IDLE {
                idle.push(c);
            }
        }
        r
    }

    /// Reserves this database for this running copy. False when another copy has it.
    pub fn claim(&self) -> Result<bool> {
        let c = self.connect()?;
        let rows = c.query_text("SELECT pg_try_advisory_lock(hashtext('comicscache-running'), hashtext(current_schema()))")?;
        let ok = rows.first().and_then(|r| r.first()) == Some(&Value::Integer(1));
        if ok {
            *self.claim.lock().unwrap() = Some(c);
        }
        Ok(ok)
    }
}

fn is_this_computer(config: &postgres::Config) -> bool {
    use postgres::config::Host;
    let hosts = config.get_hosts();
    let addrs = config.get_hostaddrs();
    addrs.iter().all(|a| a.is_loopback())
        && (!hosts.is_empty() || !addrs.is_empty())
        && hosts.iter().all(|h| match h {
            Host::Tcp(h) => h.eq_ignore_ascii_case("localhost") || h.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback()),
            #[cfg(unix)]
            Host::Unix(_) => true,
        })
}

/// Takes `name=value` out of an address's options.
fn take_option(url: &str, name: &str) -> (String, Option<String>) {
    let Some((base, query)) = url.split_once('?') else { return (url.to_string(), None) };
    let mut found = None;
    let rest: Vec<&str> = query
        .split('&')
        .filter(|kv| match kv.split_once('=') {
            Some((k, v)) if k == name => {
                found = Some(urlencoding::decode(v).map(|v| v.into_owned()).unwrap_or_else(|_| v.to_string()));
                false
            }
            _ => !kv.is_empty(),
        })
        .collect();
    (if rest.is_empty() { base.to_string() } else { format!("{base}?{}", rest.join("&")) }, found)
}

/// Certificates are always checked: against the public authorities and, when given, one extra file.
fn tls_config(extra_cert: Option<&str>) -> std::result::Result<rustls::ClientConfig, String> {
    use rustls::pki_types::{pem::PemObject, CertificateDer};
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(path) = extra_cert {
        let certs = CertificateDer::pem_file_iter(path).map_err(|e| format!("Can't read the certificate file (sslrootcert): {e}"))?;
        for c in certs {
            let c = c.map_err(|e| format!("Can't read the certificate file (sslrootcert): {e}"))?;
            roots.add(c).map_err(|e| format!("The certificate file (sslrootcert) can't be used: {e}"))?;
        }
    }
    let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|e| e.to_string())?;
    Ok(builder.with_root_certificates(roots).with_no_client_auth())
}

// ------------------------------------------------------------------ SQLite's SQL → PostgreSQL's

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"'(?:[^']|'')*'|"(?:[^"]|"")*"|--[^\n]*"#).unwrap());

/// Rewrites the parts of `sql` outside quotes and comments; those stay as they are.
fn outside_quotes(sql: &str, mut f: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(sql.len() + 32);
    let mut at = 0;
    for m in QUOTED.find_iter(sql) {
        out.push_str(&f(&sql[at..m.start()]));
        out.push_str(m.as_str());
        at = m.end();
    }
    out.push_str(&f(&sql[at..]));
    out
}

/// Converts a query or a change. `COLLATE NOCASE` needs nothing: the schema defines a collation of that name.
pub fn translate(sql: &str) -> String {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*PRAGMA\s+user_version\s*(?:=\s*(\d+))?\s*$").unwrap());
    static PARAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\?(\d*)").unwrap());
    static LIKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bLIKE\b").unwrap());
    static MATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bsearch_fts MATCH (\$\d+)").unwrap());
    static IGNORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bINSERT OR IGNORE\b").unwrap());
    if let Some(c) = VERSION.captures(sql) {
        return match c.get(1) {
            Some(v) => format!("UPDATE comicscache_schema SET version={}", v.as_str()),
            None => "SELECT version FROM comicscache_schema".into(),
        };
    }
    let mut next = 0;
    let mut ignore = false;
    let mut out = outside_quotes(sql, |s| {
        let s = PARAM.replace_all(s, |c: &Captures| {
            next = c[1].parse().unwrap_or(next + 1);
            format!("${next}")
        });
        let s = LIKE.replace_all(&s, "ILIKE");
        let s = MATCH.replace_all(&s, "search_fts.words @@ cc_query($1)");
        ignore |= IGNORE.is_match(&s);
        IGNORE.replace_all(&s, "INSERT").into_owned()
    });
    if ignore {
        out.push_str(" ON CONFLICT DO NOTHING");
    }
    out
}

/// Splits a script into statements and converts each one, table definitions included. Tables are put
/// after the ones they refer to, which PostgreSQL insists on and SQLite doesn't.
pub fn translate_ddl(script: &str) -> Vec<String> {
    static TYPES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"(?i)\bINTEGER PRIMARY KEY REFERENCES\b", "BIGINT PRIMARY KEY REFERENCES"),
            (r"(?i)\bINTEGER PRIMARY KEY\b", "BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY"),
            (r"(?i)\bINTEGER\b", "BIGINT"),
            (r"(?i)\bREAL\b", "DOUBLE PRECISION"),
            (r"(?i)\bBLOB\b", "BYTEA"),
            // Text compares byte by byte, as in SQLite, whatever language the server is set to.
            (r"(?i)\bTEXT\b([^,;]*\bCOLLATE NOCASE)", "\u{1}$1"),
            (r"(?i)\bTEXT\b", "TEXT COLLATE \"C\""),
            ("\u{1}", "TEXT"),
        ]
        .into_iter()
        .map(|(r, to)| (Regex::new(r).unwrap(), to))
        .collect()
    });
    static CREATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^CREATE TABLE (?:IF NOT EXISTS )?(\w+)").unwrap());
    static REFS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bREFERENCES (\w+)").unwrap());

    let script = QUOTED.replace_all(script, |c: &Captures| if c[0].starts_with("--") { String::new() } else { c[0].to_string() });
    let marked = outside_quotes(&script, |s| s.replace(';', "\u{2}"));
    let mut tables: Vec<(String, String)> = Vec::new();
    let mut rest = Vec::new();
    for s in marked.split('\u{2}').map(str::trim).filter(|s| !s.is_empty()) {
        let up = s.to_ascii_uppercase();
        if up.starts_with("CREATE VIRTUAL TABLE") {
            rest.push(PG_SEARCH_TABLE.to_string());
        } else if up.starts_with("CREATE") || up.starts_with("ALTER") {
            let d = TYPES.iter().fold(s.to_string(), |d, (re, to)| outside_quotes(&d, |x| re.replace_all(x, *to).into_owned()));
            match CREATE.captures(&d).map(|c| c[1].to_ascii_lowercase()) {
                Some(name) => tables.push((name, d)),
                None => rest.push(d),
            }
        } else {
            rest.push(translate(s));
        }
    }
    let mut out = Vec::new();
    while !tables.is_empty() {
        let waiting: Vec<String> = tables.iter().map(|t| t.0.clone()).collect();
        let ready = tables.iter().position(|(name, d)| REFS.captures_iter(d).all(|c| c[1].eq_ignore_ascii_case(name) || !waiting.contains(&c[1].to_ascii_lowercase())));
        out.push(tables.remove(ready.unwrap_or(0)).1);
    }
    out.extend(rest);
    out
}

/// What the converted SQL relies on, created once in an empty database.
pub const PG_PREPARE: &str = r#"
CREATE TABLE comicscache_schema(version BIGINT NOT NULL);
INSERT INTO comicscache_schema VALUES(0);
-- "Batman" = "batman", "Pokémon" <> "Pokemon"
CREATE COLLATION nocase (provider = icu, locale = 'und-u-ks-level2', deterministic = false);
CREATE FUNCTION instr(text, text) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT pg_catalog.strpos($1, $2) $$;
-- Text as search words: lower case, accents off, punctuation to spaces.
CREATE FUNCTION cc_fold(text) RETURNS text LANGUAGE sql IMMUTABLE AS $$
    SELECT pg_catalog.regexp_replace(pg_catalog.regexp_replace(pg_catalog.normalize(pg_catalog.lower($1 COLLATE pg_catalog."und-x-icu"), 'NFD'),
        '[\u0300-\u036f]', '', 'g'), '[\u0001-\u002f:-@\[-`{-\u00bf\u2000-\u206f\u3000-\u303f]+', ' ', 'g') $$;
-- Every word typed has to start some word of the entry.
CREATE FUNCTION cc_query(text) RETURNS tsquery LANGUAGE sql STABLE AS $$
    SELECT pg_catalog.to_tsquery('pg_catalog.simple', NULLIF(pg_catalog.regexp_replace(pg_catalog.btrim(cc_fold($1)), ' +', ':* & ', 'g'), '') || ':*') $$;
"#;

const PG_SEARCH_TABLE: &str = "CREATE TABLE IF NOT EXISTS search_fts(entity TEXT NOT NULL, entity_id BIGINT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
    words TSVECTOR GENERATED ALWAYS AS (to_tsvector('pg_catalog.simple', cc_fold(left(title || ' ' || body, 200000)))) STORED);
CREATE INDEX IF NOT EXISTS ix_search_words ON search_fts USING gin(words);
CREATE INDEX IF NOT EXISTS ix_search_entity ON search_fts(entity, entity_id)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_converted_outside_quotes_only() {
        assert_eq!(translate("SELECT a FROM t WHERE a=?2 AND b LIKE ?1 AND c<>'what? LIKE this'"), "SELECT a FROM t WHERE a=$2 AND b ILIKE $1 AND c<>'what? LIKE this'");
        assert_eq!(translate("UPDATE t SET a=?, b=?"), "UPDATE t SET a=$1, b=$2");
        assert_eq!(translate("INSERT OR IGNORE INTO t(a) VALUES(?1)"), "INSERT INTO t(a) VALUES($1) ON CONFLICT DO NOTHING");
        assert_eq!(translate("SELECT 1 FROM search_fts WHERE search_fts MATCH ?1"), "SELECT 1 FROM search_fts WHERE search_fts.words @@ cc_query($1)");
        assert_eq!(translate("PRAGMA user_version"), "SELECT version FROM comicscache_schema");
    }

    #[test]
    fn tables_are_converted_and_put_in_order() {
        let v = translate_ddl("-- a note; not a statement\nCREATE TABLE a(id INTEGER PRIMARY KEY, b_id INTEGER REFERENCES b(id), n TEXT DEFAULT ';'); CREATE TABLE b(id INTEGER PRIMARY KEY, n TEXT NOT NULL UNIQUE COLLATE NOCASE, x REAL); PRAGMA user_version=5;");
        assert_eq!(
            v,
            [
                "CREATE TABLE b(id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, n TEXT NOT NULL UNIQUE COLLATE NOCASE, x DOUBLE PRECISION)",
                "CREATE TABLE a(id BIGINT GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, b_id BIGINT REFERENCES b(id), n TEXT COLLATE \"C\" DEFAULT ';')",
                "UPDATE comicscache_schema SET version=5",
            ]
        );
    }

    #[test]
    fn addresses_are_checked_without_repeating_the_password() {
        for bad in ["mysql://u:hunter22@h/db", "postgres://u:hunter22@h:notaport/db", "postgres://u:hunter22@h"] {
            let e = PgServer::new(bad).err().expect(bad);
            assert!(!e.contains("hunter22"), "{e}");
        }
        let s = PgServer::new("postgres://me:hunter22@nas:5433/comics?sslmode=disable").unwrap();
        assert_eq!(s.label(), "comics on nas:5433");
        assert_eq!(take_option("postgres://h/d?sslrootcert=%2Fca.pem&sslmode=require", "sslrootcert"), ("postgres://h/d?sslmode=require".into(), Some("/ca.pem".into())));
        assert!(PgServer::new("postgres://h/d?sslrootcert=/no/such/file.pem").err().unwrap().contains("certificate file"));
    }

    #[test]
    fn numeric_keeps_whole_numbers_whole() {
        let n = |w: &[i16]| numeric(&w.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>()).unwrap();
        assert_eq!(n(&[2, 1, 0, 0, 12, 3456]), Value::Integer(123_456));
        assert_eq!(n(&[1, 0, 0x4000, 0, 7]), Value::Integer(-7));
        assert_eq!(n(&[0, 0, 0, 0]), Value::Integer(0));
        assert_eq!(n(&[2, 0, 0, 1, 2, 5000]), Value::Real(2.5));
    }

    /// Prepares every fixed statement in the source on the engine under test, so one that only SQLite
    /// understands is caught even when no other test runs it.
    #[test]
    fn encryption_is_skipped_only_on_this_computer() {
        use postgres::config::SslMode;
        for (url, mode) in [
            ("postgres://u:p@localhost/d", SslMode::Disable),
            ("postgres://u:p@127.0.0.1/d", SslMode::Disable),
            ("postgres://u:p@[::1]/d", SslMode::Disable),
            ("postgres://u:p@localhost/d?sslmode=require", SslMode::Require),
            ("postgres://u:p@nas/d", SslMode::Prefer),
            ("postgres://u:p@192.168.1.10/d?sslmode=prefer", SslMode::Prefer),
            ("postgres://u:p@localhost,nas/d", SslMode::Prefer),
            ("postgres://u:p@localhost/d?hostaddr=192.168.1.10", SslMode::Prefer),
        ] {
            assert_eq!(PgServer::new(url).unwrap().config.get_ssl_mode(), mode, "{url}");
        }
    }

    #[test]
    fn every_fixed_statement_is_accepted() {
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    sources(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("sql.rs") && !p.ends_with("storage.rs") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let literal = Regex::new(r#"(?s)"((?:SELECT|INSERT|UPDATE|DELETE|WITH) (?:[^"\\]|\\.)*)""#).unwrap();
        let line_end = Regex::new(r"\\\n\s*").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let db = crate::db::Db::open_temp(dir.path()).unwrap();
        let mut n = 0;
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let text = text.split("#[cfg(test)]\nmod").next().unwrap();
            for c in literal.captures_iter(text) {
                let sql = line_end.replace_all(&c[1], "").replace("\\\"", "\"");
                // Statements put together at run time are covered by the tests of what uses them.
                if sql.contains('{') || sql.contains("server_version_num") || sql.contains("pg_database_size") || sql.contains("to_regclass") || sql.contains("search_fts(search_fts") {
                    continue;
                }
                db.with(|c| c.prepare(&sql).map(|_| ())).unwrap_or_else(|e| panic!("{}: {sql}\n{e}", f.display()));
                n += 1;
            }
        }
        assert!(n > 200, "only {n} statements found");
    }
}
