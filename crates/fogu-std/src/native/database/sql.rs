//! `fogu:sql` module — multi-database SQL with SQLx: the native SQLite
//! driver for `sqlite:` URLs (every column type, BLOBs), the native
//! PostgreSQL driver (`sql_pg.rs`: uuid, dates, numeric, json, arrays…) and
//! the `Any` driver for MySQL.
//!
//! Supported URLs:
//!   - "sqlite://file.db"                       → SQLite (created if missing)
//!   - "sqlite::memory:"                        → in-memory SQLite
//!   - "postgres://user:pass@host/db"           → PostgreSQL
//!   - "mysql://user:pass@host/db"              → MySQL / MariaDB
//!
//! Usage:
//! ```fogu
//! import sql from "fogu:sql"
//!
//! let db = sql.open("sqlite://demo.db")?
//! db.run("CREATE TABLE IF NOT EXISTS t (id INTEGER, name TEXT)")
//! db.run("INSERT INTO t (id, name) VALUES (?, ?)", [1, "Fogu"])
//! let rows = db.query("SELECT * FROM t")
//! for r in rows { print(r.id, r.name) }
//! db.close()
//!
//! let pg = sql.open("postgres://u:p@host/db")?   // up to 10 connections (`pool`)
//! pg.begin()?            // this task's transaction, on a connection of its own
//! pg.run("UPDATE ...")   // other tasks keep using the rest of the pool
//! pg.commit()?
//! ```

use std::cell::RefCell;
use ahash::AHashMap as HashMap;
use std::rc::Rc;
use std::sync::Arc;

use sqlx::any::{AnyPoolOptions, AnyRow};
use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{AnyPool, Column, Row, SqlitePool, TypeInfo, ValueRef};

use crate::runtime::sched;

use crate::runtime::value::{ModuleValue, Value};

use crate::native::object::{FoguObject, NativeObjectRef, Poller};
use crate::native::rt;

// ---------- Module ----------

pub fn build() -> ModuleValue {
    sqlx::any::install_default_drivers();

    let mut exports = HashMap::new();

    // open(url, { pool = 1 }) → Sql
    exports.insert(
        "open".into(),
        crate::native::util::nfn_var("open", 1, |args| {
            crate::native::util::max_args(args, 2, "sql.open")?;
            let url = match &args[0] {
                Value::Str(s) => s.clone(),
                other => {
                    return Err(format!(
                        "open(url) expects str, got '{}'",
                        other.type_name()
                    ))
                }
            };
            // a misspelt option is an error, not a silent default
            let mut timeout = CONNECT_TIMEOUT;
            if let Some(Value::Map(m)) = args.get(1) {
                let m = m.borrow();
                let mut keys: Vec<&str> = m.keys().map(|k| k.as_str()).collect();
                keys.sort();
                if let Some(k) = keys.iter().find(|k| !matches!(**k, "pool" | "connectTimeout")) {
                    return Err(format!("sql.open: unknown option '{}' (pool connectTimeout)", k));
                }
                if let Some(v) = m.get("connectTimeout").filter(|v| !matches!(v, Value::Nil)) {
                    timeout = crate::native::util::duration_arg(v, "sql.open: connectTimeout")?;
                    if timeout.is_zero() {
                        return Err("sql.open: connectTimeout must be more than 0".into());
                    }
                }
            }
            let size = pool_option(args.get(1), "sql.open", default_pool(&url))?;
            let (pool, url) = connect_within(&url, size, timeout).map_err(|e| io_err!("sql.open: {}", e))?;
            Ok(NativeObjectRef::new(SqlValue::new(pool, url)).to_value())
        }),
    );

    ModuleValue {
        name: "fogu:sql".into(),
        exports: RefCell::new(exports),
    }
}

/// A pooled connection idle this long is pinged before a statement uses it (as
/// pgx does): a busy pool pays nothing; after the server restarted, its dead
/// connections are replaced instead of failing a statement each.
const IDLE_PING: std::time::Duration = std::time::Duration::from_secs(1);

/// How many connections a pool opens when `pool` is not given: a database
/// server serves concurrent statements, a SQLite file takes one writer.
pub(crate) const SERVER_POOL: u32 = 10;

pub(crate) fn default_pool(url: &str) -> u32 {
    if server_addr(url).is_some() { SERVER_POOL } else { 1 }
}

/// `{ pool: n }` (1 to 256; `default` when absent).
pub(crate) fn pool_option(v: Option<&Value>, what: &str, default: u32) -> Result<u32, String> {
    let n = match v {
        None | Some(Value::Nil) => return Ok(default),
        Some(Value::Map(m)) => match m.borrow().get("pool") {
            None | Some(Value::Nil) => return Ok(default),
            Some(Value::Int(n)) => *n,
            Some(other) => return Err(format!("{}: 'pool' must be an int, got '{}'", what, other.type_name())),
        },
        Some(other) => return Err(format!("{}: options must be a map, got '{}'", what, other.type_name())),
    };
    if !(1..=256).contains(&n) {
        return Err(format!("{}: 'pool' must be between 1 and 256, got {}", what, n));
    }
    Ok(n as u32)
}

/// A connection pool: SQLite and PostgreSQL through their own drivers (the
/// `Any` driver cannot read BOOLEAN, DATE, DATETIME nor BLOB columns of
/// SQLite, nor uuid, jsonb, numeric or arrays of PostgreSQL), MySQL through
/// `Any`.
#[derive(Clone)]
pub(crate) struct Pool {
    kind: PoolKind,
    /// How many connections it may open.
    size: u32,
    /// Session settings (`SET`, `RESET`, `USE`) run outside a transaction:
    /// every connection of the pool gets them, a new one when it opens.
    session: Session,
}

type Session = Arc<std::sync::Mutex<Vec<String>>>;

#[derive(Clone)]
enum PoolKind {
    Sqlite(SqlitePool),
    Pg(PgPool),
    Any(AnyPool),
}

impl Pool {
    async fn close(&self) {
        match &self.kind {
            PoolKind::Sqlite(p) => p.close().await,
            PoolKind::Pg(p) => p.close().await,
            PoolKind::Any(p) => p.close().await,
        }
    }
}

/// A connection taken from its pool. sqlx gives it back (or closes it) in a task it spawns
/// from `drop`, which panics outside the I/O runtime — and a program's values are dropped on
/// its own thread: a worker that ends with a transaction open, a database closed inside one.
pub(crate) struct Lent<DB: sqlx::Database>(Option<sqlx::pool::PoolConnection<DB>>);

impl<DB: sqlx::Database> std::ops::Deref for Lent<DB> {
    type Target = sqlx::pool::PoolConnection<DB>;
    fn deref(&self) -> &Self::Target {
        self.0.as_ref().expect("taken only by drop")
    }
}

impl<DB: sqlx::Database> std::ops::DerefMut for Lent<DB> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_mut().expect("taken only by drop")
    }
}

impl<DB: sqlx::Database> Drop for Lent<DB> {
    fn drop(&mut self) {
        let _runtime = rt::tokio().enter();
        self.0.take();
    }
}


/// A connection taken out of the pool by a transaction, until its
/// `commit()` / `rollback()`: every statement of the task that opened it runs
/// on it, while other tasks go on with the rest of the pool.
pub(crate) enum Held {
    Sqlite(Lent<sqlx::Sqlite>),
    Pg(Lent<sqlx::Postgres>),
    Any(Lent<sqlx::Any>),
}

pub(crate) type Tx = Arc<tokio::sync::Mutex<Held>>;

/// Where a statement runs.
#[derive(Clone)]
enum Target {
    Pool(Pool),
    Tx(Tx),
}

/// Opens a pool of `size` connections on the shared runtime (an in-memory
/// SQLite database is one connection: each would see its own empty database).
/// Returns the pool and the effective URL.
/// How long `sql.open` waits for a server, unless `connectTimeout` says otherwise.
pub(crate) const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

pub(crate) fn connect(url: &str, size: u32) -> Result<(Pool, String), String> {
    connect_within(url, size, CONNECT_TIMEOUT)
}

/// `host:port` of a server URL (`postgres://user:pw@host:5432/db`), with the driver's default port.
fn server_addr(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let default = match scheme {
        "postgres" | "postgresql" => 5432,
        "mysql" | "mariadb" => 3306,
        _ => return None,
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if host.is_empty() {
        return None;
    }
    // "[::1]:5432", "[::1]", "host:5432", "host"
    let has_port = match host.rfind(']') {
        Some(i) => host[i..].contains(':'),
        None => host.contains(':'),
    };
    Some(if has_port { host.to_string() } else { format!("{}:{}", host, default) })
}

/// Fails at once when nothing listens at the server's address: the pool would
/// retry a refused connection until its timeout, and report only "timed out".
fn probe(url: &str, timeout: std::time::Duration) -> Result<(), String> {
    use std::net::ToSocketAddrs;
    let Some(addr) = server_addr(url) else { return Ok(()) };
    let target = addr.clone();
    let r = rt::offload(move || -> std::io::Result<()> {
        let mut last = std::io::Error::other("no address");
        for a in target.to_socket_addrs()? {
            match std::net::TcpStream::connect_timeout(&a, timeout) {
                Ok(_) => return Ok(()),
                Err(e) => last = e,
            }
        }
        Err(last)
    })?;
    r.map_err(|e| format!("cannot reach the database server at {}: {}", addr, e))
}

pub(crate) fn connect_within(url: &str, size: u32, timeout: std::time::Duration) -> Result<(Pool, String), String> {
    sqlx::any::install_default_drivers();
    let url = url.to_string();
    if url.starts_with("sqlite:") {
        use std::str::FromStr;
        let size = if url.contains(":memory:") || url.contains("mode=memory") { 1 } else { size };
        // the file is created if it does not exist
        let opts = SqliteConnectOptions::from_str(&url).map_err(|e| crate::native::util::redact_url(&format!("{} at '{}'", e, url)))?.create_if_missing(true);
        let pool = rt::block_on(async move {
            SqlitePoolOptions::new()
                .max_connections(size)
                .min_connections(1)
                .idle_timeout(None)
                .max_lifetime(None)
                .connect_with(opts)
                .await
        })?
        .map_err(|e| crate::native::util::redact_url(&format!("{} at '{}'", e, url)))?;
        return Ok((Pool { kind: PoolKind::Sqlite(pool), size, session: Session::default() }, url));
    }
    let u = url.clone();
    let pg = url.starts_with("postgres:") || url.starts_with("postgresql:");
    probe(&url, timeout)?;
    let session = Session::default();
    let replay = Arc::clone(&session);
    let kind = if pg {
        rt::block_on(async move {
            PgPoolOptions::new()
                .max_connections(size)
                .min_connections(1)
                .acquire_timeout(timeout)
                .idle_timeout(None)
                .max_lifetime(None)
                // no ping before each statement (a round trip each), only before
                // one that has been idle (`IDLE_PING`): one the server closed
                // meanwhile (a restart, an admin) is replaced, not used
                .test_before_acquire(false)
                .before_acquire(|c, meta| Box::pin(async move {
                    Ok(meta.idle_for < IDLE_PING || sqlx::Connection::ping(c).await.is_ok())
                }))
                .after_connect(move |c, _| {
                    let todo = replay.lock().map(|s| s.clone()).unwrap_or_default();
                    Box::pin(async move {
                        for st in todo {
                            sqlx::Executor::execute(&mut *c, sqlx::raw_sql(&st)).await?;
                        }
                        Ok(())
                    })
                })
                .connect(&u)
                .await
                .map(PoolKind::Pg)
        })?
    } else {
        rt::block_on(async move {
            AnyPoolOptions::new()
                .max_connections(size)
                .min_connections(1)
                .acquire_timeout(timeout)
                .idle_timeout(None)
                .max_lifetime(None)
                // no ping before each statement (a round trip each), only before
                // one that has been idle (`IDLE_PING`): one the server closed
                // meanwhile (a restart, an admin) is replaced, not used
                .test_before_acquire(false)
                .before_acquire(|c, meta| Box::pin(async move {
                    Ok(meta.idle_for < IDLE_PING || sqlx::Connection::ping(c).await.is_ok())
                }))
                .after_connect(move |c, _| {
                    let todo = replay.lock().map(|s| s.clone()).unwrap_or_default();
                    Box::pin(async move {
                        for st in todo {
                            sqlx::Executor::execute(&mut *c, sqlx::raw_sql(&st)).await?;
                        }
                        Ok(())
                    })
                })
                .connect(&u)
                .await
                .map(PoolKind::Any)
        })?
    }
    .map_err(|e| crate::native::util::redact_url(&format!("{} at '{}'", e, url)))?;
    Ok((Pool { kind, size, session }, url))
}

/// A parameter that can travel to the runtime's threads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Param {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// a `buffer`: stored as a BLOB, never as its printed form
    Bytes(Vec<u8>),
    /// a list: its JSON text, and its items for a PostgreSQL array
    List(String, Option<Vec<Param>>),
}

fn to_param(v: &Value, pg: bool) -> Param {
    match v {
        Value::Nil => Param::Null,
        Value::Bool(b) => Param::Bool(*b),
        Value::Int(n) => Param::Int(*n),
        Value::Float(f) => Param::Float(*f),
        Value::Str(s) => Param::Str(s.to_string()),
        Value::Buffer(_) => Param::Bytes(crate::native::util::bytes_of(v, "sql").unwrap_or_default()),
        // lists and maps as JSON text (not the way `print` shows them)
        Value::List(l) => Param::List(
            crate::native::json::stringify_value(v),
            pg.then(|| l.borrow().iter().map(|x| to_param(x, true)).collect()),
        ),
        Value::Map(_) => Param::Str(crate::native::json::stringify_value(v)),
        other => Param::Str(other.to_display_string()),
    }
}

fn to_params(values: &[Value], pg: bool) -> Vec<Param> {
    values.iter().map(|v| to_param(v, pg)).collect()
}

fn is_pg(url: &str) -> bool {
    url.starts_with("postgres:") || url.starts_with("postgresql:")
}

/// The first two words of a statement that is alone in its text (a `;` at the
/// end at most), upper case.
fn lone_words(sql: &str) -> Option<(String, String)> {
    let s = sql.trim().trim_end_matches(';').trim();
    if s.contains(';') {
        return None;
    }
    let mut w = s.split_whitespace();
    let a = w.next()?.to_ascii_uppercase();
    let b = w.next().unwrap_or("").to_ascii_uppercase();
    Some((a, b))
}

/// A `BEGIN` / `COMMIT` / `ROLLBACK` written as a statement: it opens or ends
/// the task's transaction, on a connection of its own, as `begin()` does.
/// (`ROLLBACK TO` a savepoint and `… AND CHAIN` stay plain statements.)
fn tx_statement(sql: &str) -> Option<&'static str> {
    let (a, b) = lone_words(sql)?;
    let upper = sql.to_ascii_uppercase();
    if upper.contains(" AND CHAIN") {
        return None;
    }
    match (a.as_str(), b.as_str()) {
        ("BEGIN", _) | ("START", "TRANSACTION") => Some("begin"),
        ("COMMIT" | "END", _) => Some("commit"),
        ("ROLLBACK" | "ABORT", b) if b != "TO" && !upper.contains(" TO ") => Some("rollback"),
        _ => None,
    }
}

/// A setting of the session (`SET x = …`, `RESET`, MySQL's `USE db`), not of
/// the transaction (`SET LOCAL`, `SET TRANSACTION`, `SET CONSTRAINTS`).
fn session_statement(sql: &str) -> bool {
    match lone_words(sql) {
        Some((a, b)) => match a.as_str() {
            "SET" => !matches!(b.as_str(), "LOCAL" | "TRANSACTION" | "CONSTRAINTS"),
            "RESET" | "USE" => true,
            _ => false,
        },
        None => false,
    }
}

/// A column value read on the runtime's threads (a row is `Send`, a `Value` is not).
pub(crate) enum Cell2 {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Blob(Vec<u8>),
    /// json / jsonb: parsed on the interpreter's thread
    Json(String),
    /// an array
    List(Vec<Cell2>),
}

pub(crate) type PlainRow = Vec<(String, Cell2)>;

#[derive(Clone, Copy)]
enum Op {
    /// rows affected and last insert id
    Execute,
    Query,
    One,
    /// several statements, no parameters
    Raw,
}

enum Out {
    Done(u64, Option<i64>),
    Rows(Vec<PlainRow>),
    Row(Option<PlainRow>),
}

/// Statements that change the schema: the cached prepared statements (and
/// the column types they remember) are dropped after them.
fn is_ddl(sql: &str) -> bool {
    sql.split(';').any(|st| {
        let w = st.split_whitespace().next().unwrap_or("");
        ["CREATE", "DROP", "ALTER"].iter().any(|k| w.eq_ignore_ascii_case(k))
    })
}

macro_rules! bind_all {
    ($q:expr, $params:expr) => {{
        let mut q = $q;
        for p in $params {
            q = match p {
                Param::Null => q.bind(Option::<i64>::None),
                Param::Bool(b) => q.bind(*b),
                Param::Int(n) => q.bind(*n),
                Param::Float(f) => q.bind(*f),
                Param::Str(s) => q.bind(s.clone()),
                Param::Bytes(b) => q.bind(b.clone()),
                Param::List(json, _) => q.bind(json.clone()),
            };
        }
        q
    }};
}

type DbFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, sqlx::Error>> + Send + 'a>>;

// (boxed with their lifetime: sqlx's executors on `&mut` connections are not
// `Send` for every lifetime, which a plain `async fn` would ask)
fn sqlite_on<'a>(c: &'a mut sqlx::SqliteConnection, op: Op, sql: &'a str, params: &'a [Param]) -> DbFuture<'a, Out> {
    Box::pin(async move {
    let out = if let Op::Raw = op {
        let r = sqlx::Executor::execute(&mut *c, sqlx::raw_sql(sql)).await?;
        Out::Done(r.rows_affected(), Some(r.last_insert_rowid()))
    } else {
        let q = bind_all!(sqlx::query(sql), params);
        match op {
            Op::Query => Out::Rows(q.fetch_all(&mut *c).await?.iter().map(sqlite_row).collect()),
            Op::One => Out::Row(q.fetch_optional(&mut *c).await?.as_ref().map(sqlite_row)),
            _ => {
                let r = q.execute(&mut *c).await?;
                Out::Done(r.rows_affected(), Some(r.last_insert_rowid()))
            }
        }
    };
    if matches!(op, Op::Raw | Op::Execute) && is_ddl(sql) {
        use sqlx::Connection;
        let _ = c.clear_cached_statements().await;
    }
    Ok(out)
    })
}

fn pg_on<'a>(c: &'a mut sqlx::PgConnection, op: Op, sql: &'a str, params: Vec<Param>) -> DbFuture<'a, Out> {
    Box::pin(async move {
    if let Op::Raw = op {
        let r = sqlx::Executor::execute(&mut *c, sqlx::raw_sql(sql)).await?;
        if is_ddl(sql) {
            use sqlx::Connection;
            let _ = c.clear_cached_statements().await;
        }
        return Ok(Out::Done(r.rows_affected(), None));
    }
    let (sql2, args) = super::sql_pg::bind(c, sql, &params).await?;
    let q = sqlx::query_with(&sql2, args);
    let out = match op {
        Op::Query => Out::Rows(q.fetch_all(&mut *c).await?.iter().map(super::sql_pg::row).collect::<Result<_, _>>()?),
        Op::One => Out::Row(q.fetch_optional(&mut *c).await?.as_ref().map(super::sql_pg::row).transpose()?),
        _ => {
            let r = q.execute(&mut *c).await?;
            Out::Done(r.rows_affected(), None)
        }
    };
    if matches!(op, Op::Execute) && is_ddl(sql) {
        use sqlx::Connection;
        let _ = c.clear_cached_statements().await;
    }
    Ok(out)
    })
}

fn any_on<'a>(c: &'a mut sqlx::AnyConnection, op: Op, sql: &'a str, params: Vec<Param>) -> DbFuture<'a, Out> {
    Box::pin(async move {
    if let Op::Raw = op {
        let r = sqlx::Executor::execute(&mut *c, sqlx::raw_sql(sql)).await?;
        return Ok(Out::Done(r.rows_affected(), r.last_insert_id()));
    }
    let sql = sql.to_string();
    let q = bind_all!(sqlx::query(&sql), &params);
    let out = match op {
        Op::Query => Out::Rows(q.fetch_all(&mut *c).await?.iter().map(any_row).collect::<Result<_, _>>()?),
        Op::One => Out::Row(q.fetch_optional(&mut *c).await?.as_ref().map(any_row).transpose()?),
        _ => {
            let r = q.execute(&mut *c).await?;
            Out::Done(r.rows_affected(), r.last_insert_id())
        }
    };
    if matches!(op, Op::Execute) && is_ddl(&sql) {
        use sqlx::Connection;
        let _ = c.clear_cached_statements().await;
    }
    Ok(out)
    })
}

fn raw_on<'a>(held: &'a mut Held, sql: &'a str) -> DbFuture<'a, ()> {
    Box::pin(async move {
        match held {
            Held::Sqlite(c) => sqlx::Executor::execute(&mut ***c, sqlx::raw_sql(sql)).await.map(|_| ()),
            Held::Pg(c) => sqlx::Executor::execute(&mut ***c, sqlx::raw_sql(sql)).await.map(|_| ()),
            Held::Any(c) => sqlx::Executor::execute(&mut ***c, sqlx::raw_sql(sql)).await.map(|_| ()),
        }
    })
}

async fn run_op(t: Target, op: Op, sql: String, params: Vec<Param>) -> Result<Out, sqlx::Error> {
    match t {
        Target::Pool(pool) if pool.size > 1 && session_statement(&sql) => session_op(pool, op, sql).await,
        Target::Pool(Pool { kind: PoolKind::Sqlite(p), .. }) => sqlite_on(&mut *p.acquire().await?, op, &sql, &params).await,
        Target::Pool(Pool { kind: PoolKind::Pg(p), .. }) => pg_on(&mut *p.acquire().await?, op, &sql, params).await,
        Target::Pool(Pool { kind: PoolKind::Any(p), .. }) => any_on(&mut *p.acquire().await?, op, &sql, params).await,
        Target::Tx(tx) => match &mut *tx.lock().await {
            Held::Sqlite(c) => sqlite_on(c, op, &sql, &params).await,
            Held::Pg(c) => pg_on(c, op, &sql, params).await,
            Held::Any(c) => any_on(c, op, &sql, params).await,
        },
    }
}

/// A session setting outside a transaction, with several connections: it is
/// run on every connection of the pool (all are taken, so busy ones are
/// waited for) and kept for the connections opened later.
async fn session_op(pool: Pool, op: Op, sql: String) -> Result<Out, sqlx::Error> {
    let mut held = Vec::with_capacity(pool.size as usize);
    for _ in 0..pool.size {
        held.push(match &pool.kind {
            PoolKind::Sqlite(p) => Held::Sqlite(Lent(Some(p.acquire().await?))),
            PoolKind::Pg(p) => Held::Pg(Lent(Some(p.acquire().await?))),
            PoolKind::Any(p) => Held::Any(Lent(Some(p.acquire().await?))),
        });
    }
    for h in &mut held {
        raw_on(h, &sql).await?;
    }
    if let Ok(mut s) = pool.session.lock() {
        s.push(sql);
    }
    Ok(match op {
        Op::Query => Out::Rows(Vec::new()),
        Op::One => Out::Row(None),
        _ => Out::Done(0, None),
    })
}

/// `begin()`: a connection of the pool, inside a new transaction.
async fn begin_tx(pool: Pool, sql: String) -> Result<Tx, sqlx::Error> {
    let mut held = match pool.kind {
        PoolKind::Sqlite(p) => Held::Sqlite(Lent(Some(p.acquire().await?))),
        PoolKind::Pg(p) => Held::Pg(Lent(Some(p.acquire().await?))),
        PoolKind::Any(p) => Held::Any(Lent(Some(p.acquire().await?))),
    };
    raw_on(&mut held, &sql).await?;
    Ok(Arc::new(tokio::sync::Mutex::new(held)))
}

/// `commit()` / `rollback()`: the connection goes back to the pool afterwards.
async fn end_tx(tx: Tx, sql: String) -> Result<(), sqlx::Error> {
    let mut g = tx.lock().await;
    raw_on(&mut g, &sql).await
}

/// A transaction nobody will end (its task is over): rolled back, and the connection goes
/// back to the pool — or is closed, when the rollback fails, never returned inside a
/// transaction. Nobody waits for it: whoever needs the connection waits in the pool.
fn abandon(tx: Tx) {
    rt::tokio().spawn(async move {
        let mut held = tx.lock().await;
        if raw_on(&mut held, "ROLLBACK").await.is_err() {
            let _ = match &mut *held {
                Held::Sqlite(c) => c.0.take().map(|c| drop(c.detach())),
                Held::Pg(c) => c.0.take().map(|c| drop(c.detach())),
                Held::Any(c) => c.0.take().map(|c| drop(c.detach())),
            };
        }
    });
}

/// The open transactions of a database, by task (`sched::task_id`).
#[derive(Clone, Default)]
pub(crate) struct Txs(Rc<RefCell<HashMap<usize, Tx>>>);

impl Txs {
    /// `task` (the running one) began `tx`. A task that ends without `commit()` or
    /// `rollback()` — an error after `begin()` — would keep the connection for ever.
    fn open(&self, task: usize, tx: Tx) {
        self.0.borrow_mut().insert(task, tx);
        let txs = Rc::downgrade(&self.0);
        sched::at_task_end(Rc::as_ptr(&self.0) as usize, move || {
            let left = txs.upgrade().and_then(|t| t.borrow_mut().remove(&task));
            if let Some(tx) = left {
                abandon(tx);
            }
        });
    }

    fn mine(&self) -> Option<Tx> {
        let txs = self.0.borrow();
        if txs.is_empty() {
            return None;
        }
        txs.get(&sched::task_id()).cloned()
    }

    fn target(&self, pool: &Pool) -> Target {
        match self.mine() {
            Some(tx) => Target::Tx(tx),
            None => Target::Pool(pool.clone()),
        }
    }

    /// With one connection, another task's transaction holds it: wait
    /// (cooperatively, without a deadline) instead of queueing in the pool.
    fn wait_free(&self, pool_size: u32) -> Option<Box<dyn Fn() -> bool>> {
        if pool_size > 1 || self.0.borrow().is_empty() {
            return None;
        }
        let txs = Rc::clone(&self.0);
        let free = move || {
            let t = txs.borrow();
            t.is_empty() || t.contains_key(&sched::task_id())
        };
        if free() { None } else { Some(Box::new(free)) }
    }
}

/// A connection pool used by other native modules (fogu:orm), from code that
/// holds no object borrowed: statements wait cooperatively, so other tasks
/// run meanwhile. A transaction belongs to the task that began it, on its own
/// connection.
pub(crate) struct SqlConn {
    pool: RefCell<Option<Pool>>,
    txs: Txs,
    pg: bool,
}

fn sql_err(e: sqlx::Error) -> String {
    e.to_string()
}

impl SqlConn {
    pub(crate) fn open(url: &str, size: u32) -> Result<SqlConn, String> {
        let (pool, _) = connect(url, size)?;
        Ok(SqlConn { pool: RefCell::new(Some(pool)), txs: Txs::default(), pg: is_pg(url) })
    }

    fn pool(&self) -> Result<Pool, String> {
        self.pool.borrow().clone().ok_or_else(|| "the database connection is closed".to_string())
    }

    fn run(&self, op: Op, sql: &str, params: &[Value]) -> Result<Out, String> {
        let pool = self.pool()?;
        if let Some(wait) = self.txs.wait_free(pool.size) {
            sched::wait_until(wait)?;
        }
        let target = self.txs.target(&pool);
        rt::block_on(run_op(target, op, sql.to_string(), to_params(params, self.pg)))?.map_err(sql_err)
    }

    /// Runs a statement; returns (rows affected, last insert id).
    pub(crate) fn execute(&self, sql: &str, params: &[Value]) -> Result<(u64, Option<i64>), String> {
        match self.run(Op::Execute, sql, params)? {
            Out::Done(n, id) => Ok((n, id)),
            _ => Ok((0, None)),
        }
    }

    /// Runs a query; returns the rows as maps.
    pub(crate) fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Value>, String> {
        match self.run(Op::Query, sql, params)? {
            Out::Rows(rows) => Ok(rows.into_iter().map(row_to_map).collect()),
            _ => Ok(Vec::new()),
        }
    }

    /// `BEGIN` on a connection of its own, for the calling task.
    pub(crate) fn begin(&self, sql: &'static str) -> Result<(), String> {
        if self.txs.mine().is_some() {
            return Err("a transaction is already open in this task".into());
        }
        let pool = self.pool()?;
        if let Some(wait) = self.txs.wait_free(pool.size) {
            sched::wait_until(wait)?;
        }
        let task = sched::task_id();
        let tx = rt::block_on(begin_tx(pool, sql.to_string()))?.map_err(sql_err)?;
        self.txs.open(task, tx);
        Ok(())
    }

    /// `COMMIT` / `ROLLBACK` of the calling task's transaction.
    pub(crate) fn end(&self, sql: &'static str) -> Result<(), String> {
        let tx = self.txs.0.borrow_mut().remove(&sched::task_id()).ok_or("no transaction is open in this task")?;
        rt::block_on(end_tx(tx, sql.to_string()))?.map_err(sql_err)
    }

    /// Whether the calling task has a transaction open.
    pub(crate) fn in_tx(&self) -> bool {
        self.txs.mine().is_some()
    }

    pub(crate) fn close(&self) {
        self.txs.0.borrow_mut().clear();
        let pool = self.pool.borrow_mut().take();
        if let Some(pool) = pool {
            let _ = rt::block_on(async move { pool.close().await });
        }
    }
}

// ---------- SQL object ----------

pub struct SqlValue {
    pool: Option<Pool>,
    url: String,
    /// Open transactions, each on its own connection, by task.
    txs: Txs,
}

impl SqlValue {
    pub(crate) fn new(pool: Pool, url: String) -> Self {
        Self { pool: Some(pool), url, txs: Txs::default() }
    }

    fn pool(&self) -> Result<Pool, String> {
        self.pool.clone().ok_or_else(|| "sql: database is closed".to_string())
    }

    /// A `BEGIN` / `COMMIT` / `ROLLBACK` given to `run`, `exec`, `query` or
    /// `one`: the task's transaction (a `COMMIT` with none open runs as it is).
    fn manual_tx(&self, method: &str, args: &[Value]) -> Option<(&'static str, String)> {
        if !matches!(method, "run" | "execute" | "query" | "one" | "exec") {
            return None;
        }
        let Some(Value::Str(sql)) = args.first() else { return None };
        let kind = tx_statement(sql)?;
        if kind != "begin" && self.txs.mine().is_none() {
            return None;
        }
        Some((kind, sql.to_string()))
    }

    /// The statement a method runs: (op, sql, params, name for errors).
    fn statement(&self, method: &str, args: &[Value]) -> Result<Option<(Op, String, Vec<Param>)>, String> {
        let (op, with_params) = match method {
            "run" | "execute" => (Op::Execute, true),
            "query" => (Op::Query, true),
            "one" => (Op::One, true),
            "exec" => (Op::Raw, false),
            _ => return Ok(None),
        };
        if with_params {
            if args.is_empty() {
                return Err(format!("{}(sql [, params]) expects 1 or 2 arguments", method));
            }
        } else if args.len() != 1 {
            return Err(format!("{}(sql) expects 1 argument", method));
        }
        let sql = str_arg(&args[0], method)?;
        let params = if with_params { to_params(&params_arg(args.get(1))?, is_pg(&self.url)) } else { Vec::new() };
        Ok(Some((op, sql, params)))
    }

    fn tx_sql(&self, method: &str) -> &'static str {
        match method {
            "begin" if self.url.starts_with("mysql:") || self.url.starts_with("mariadb:") => "START TRANSACTION",
            "begin" => "BEGIN",
            "commit" => "COMMIT",
            _ => "ROLLBACK",
        }
    }

    /// The work of `begin` / `commit` / `rollback` for the current task, as a
    /// future (`sql`: the statement written by the program, else the plain one).
    #[allow(clippy::type_complexity)]
    fn tx_op(&self, method: &str, sql: Option<String>) -> Result<std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Tx>, sqlx::Error>> + Send>>, String> {
        let sql = sql.unwrap_or_else(|| self.tx_sql(method).to_string());
        if method == "begin" {
            if self.txs.mine().is_some() {
                return Err(io_err!("sql.begin: a transaction is already open in this task"));
            }
            let pool = self.pool()?;
            return Ok(Box::pin(async move { begin_tx(pool, sql).await.map(Some) }));
        }
        let tx = self.txs.0.borrow_mut().remove(&sched::task_id()).ok_or_else(|| io_err!("sql.{}: no transaction is open in this task", method))?;
        Ok(Box::pin(async move { end_tx(tx, sql).await.map(|_| None) }))
    }
}

/// The result of a statement as a Fogu value.
fn finish(method: &str, r: Result<Out, sqlx::Error>) -> Result<Value, String> {
    let what = if method == "execute" { "run" } else { method };
    match r.map_err(|e| io_err!("sql.{}: {}", what, e))? {
        Out::Done(n, _) if method != "exec" => Ok(Value::Int(n as i64)),
        Out::Done(..) => Ok(Value::Nil),
        Out::Rows(rows) => {
            let rows = rows.into_iter().map(row_to_map).collect::<Vec<_>>();
            Ok(Value::List(Rc::new(RefCell::new(rows))))
        }
        Out::Row(row) => Ok(row.map(row_to_map).unwrap_or(Value::Nil)),
    }
}

/// A transaction step's outcome: the new transaction is the task's. `caller`:
/// the method the program called (`run("BEGIN")` gives what `run` gives).
fn finish_tx(method: &str, caller: &str, txs: &Txs, task: usize, r: Result<Option<Tx>, sqlx::Error>) -> Result<Value, String> {
    let what = if caller == method { method } else { caller };
    if let Some(tx) = r.map_err(|e| io_err!("sql.{}: {}", what, e))? {
        txs.open(task, tx);
    }
    Ok(match caller {
        "run" | "execute" => Value::Int(0),
        "query" => Value::List(Rc::new(RefCell::new(Vec::new()))),
        _ => Value::Nil,
    })
}

impl FoguObject for SqlValue {
    fn name(&self) -> &str {
        "Sql"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "url" => Some(Value::Str(self.url.clone().into())),
            "driver" => Some(Value::Str(driver_name(&self.url).into())),
            "pool" => Some(Value::Int(self.pool.as_ref().map_or(0, |p| p.size as i64))),
            "inTransaction" => Some(Value::Bool(self.txs.mine().is_some())),
            _ => None,
        }
    }

    /// Statements run on the shared runtime while other `fg` tasks keep
    /// going (inside a transaction too: on its own connection) — or inline
    /// when no other task could run meanwhile.
    fn start_async(&mut self, method: &str, args: &[Value]) -> Option<Result<Poller, String>> {
        if !rt::concurrent() {
            return None;
        }
        let manual = self.manual_tx(method, args);
        if manual.is_some() || matches!(method, "begin" | "commit" | "rollback") {
            let (kind, sql) = match manual {
                Some((k, s)) => (k, Some(s)),
                None => (method_kind(method), None),
            };
            let fut = match self.tx_op(kind, sql) {
                Ok(f) => f,
                Err(e) => return Some(Err(e)),
            };
            let (txs, task, kind, caller) = (self.txs.clone(), sched::task_id(), kind, method.to_string());
            let pending = rt::spawn(fut);
            return Some(Ok(Box::new(move || pending.try_take().map(|r| finish_tx(kind, &caller, &txs, task, r)))));
        }
        let (op, sql, params) = match self.statement(method, args) {
            Ok(Some(s)) => s,
            Ok(None) => return None,
            Err(e) => return Some(Err(e)),
        };
        let pool = match self.pool() {
            Ok(p) => p,
            Err(e) => return Some(Err(e)),
        };
        let target = self.txs.target(&pool);
        let pending = rt::spawn(run_op(target, op, sql, params));
        let method = method.to_string();
        Some(Ok(Box::new(move || pending.try_take().map(|r| finish(&method, r)))))
    }

    /// With one connection, the statements of other tasks wait while a
    /// task's transaction is open (the common case costs one check).
    fn wait_for(&self, method: &str) -> Option<Box<dyn Fn() -> bool>> {
        if !matches!(method, "run" | "execute" | "query" | "one" | "exec" | "begin") {
            return None;
        }
        self.txs.wait_free(self.pool.as_ref().map_or(1, |p| p.size))
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        if let Some((kind, sql)) = self.manual_tx(method, args) {
            let fut = self.tx_op(kind, Some(sql))?;
            let r = rt::tokio().block_on(fut);
            return finish_tx(kind, method, &self.txs, sched::task_id(), r);
        }
        if let Some((op, sql, params)) = self.statement(method, args)? {
            let target = self.txs.target(&self.pool()?);
            return finish(method, rt::tokio().block_on(run_op(target, op, sql, params)));
        }
        match method {
            "begin" | "commit" | "rollback" => {
                let fut = self.tx_op(method, None)?;
                let r = rt::tokio().block_on(fut);
                finish_tx(method, method, &self.txs, sched::task_id(), r)
            }
            "close" => {
                self.txs.0.borrow_mut().clear();
                if let Some(pool) = self.pool.take() {
                    rt::tokio().block_on(pool.close());
                }
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on Sql", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec![
            "run", "execute", "query", "one", "exec",
            "begin", "commit", "rollback", "close",
        ]
    }
}

// ---------- Helpers ----------

fn method_kind(method: &str) -> &'static str {
    match method {
        "begin" => "begin",
        "commit" => "commit",
        _ => "rollback",
    }
}

/// The URL scheme: `sqlite://x.db` and `sqlite::memory:` → `sqlite`.
fn driver_name(url: &str) -> String {
    url.split(':').next().filter(|s| !s.is_empty()).unwrap_or("?").to_string()
}

fn str_arg(v: &Value, ctx: &str) -> Result<String, String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(format!(
            "{}: expected str, got '{}'",
            ctx,
            other.type_name()
        )),
    }
}

fn params_arg(v: Option<&Value>) -> Result<Vec<Value>, String> {
    let v = match v {
        Some(v) if !matches!(v, Value::Nil) => v,
        _ => return Ok(Vec::new()),
    };

    match v {
        Value::List(l) => Ok(l.borrow().clone()),
        other => Err(format!(
            "parameters must be a list, got '{}'",
            other.type_name()
        )),
    }
}

fn row_to_map(row: PlainRow) -> Value {
    let mut map = HashMap::new();
    for (name, cell) in row {
        let v = match cell {
            Cell2::Null => Value::Nil,
            Cell2::Bool(b) => Value::Bool(b),
            Cell2::Int(n) => Value::Int(n),
            Cell2::Float(f) => Value::Float(f),
            Cell2::Text(t) => Value::str(t),
            other => cell_value(other),
        };
        map.insert(name.into(), v);
    }
    Value::Map(Rc::new(RefCell::new(map)))
}

fn cell_value(c: Cell2) -> Value {
    match c {
        Cell2::Null => Value::Nil,
        Cell2::Bool(b) => Value::Bool(b),
        Cell2::Int(n) => Value::Int(n),
        Cell2::Float(f) => Value::Float(f),
        Cell2::Text(t) => Value::str(t),
        Cell2::Blob(b) => Value::buffer(b),
        Cell2::Json(t) => crate::native::json::parse_value(&t).unwrap_or_else(|_| Value::str(t)),
        Cell2::List(items) => Value::List(Rc::new(RefCell::new(items.into_iter().map(cell_value).collect()))),
    }
}

/// A SQLite row: each value is read by what it really holds (SQLite's
/// storage class: INTEGER, REAL, TEXT, BLOB), not by the declared type of its
/// column, which SQLite does not enforce. An integer in a BOOLEAN / BOOL
/// column is a `bool`; DATE / DATETIME values are the text (or number) stored.
fn sqlite_row(row: &SqliteRow) -> PlainRow {
    row.columns()
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let storage = match row.try_get_raw(i) {
                Ok(v) if !v.is_null() => Some(v.type_info().name().to_string()),
                _ => None,
            };
            let cell = match storage.as_deref() {
                None | Some("NULL") => Cell2::Null,
                Some("INTEGER" | "BOOLEAN" | "NUMERIC") => {
                    let n = row.try_get_unchecked::<i64, _>(i).unwrap_or(0);
                    let decl = col.type_info().name().to_ascii_uppercase();
                    if decl == "BOOLEAN" || decl == "BOOL" {
                        Cell2::Bool(n != 0)
                    } else {
                        Cell2::Int(n)
                    }
                }
                Some("REAL") => Cell2::Float(row.try_get_unchecked::<f64, _>(i).unwrap_or(0.0)),
                Some("BLOB") => Cell2::Blob(row.try_get_unchecked::<Vec<u8>, _>(i).unwrap_or_default()),
                Some(_) => match row.try_get_unchecked::<String, _>(i) {
                    Ok(t) => Cell2::Text(t),
                    Err(_) => Cell2::Blob(row.try_get_unchecked::<Vec<u8>, _>(i).unwrap_or_default()),
                },
            };
            (col.name().to_string(), cell)
        })
        .collect()
}

/// A PostgreSQL / MySQL row through the `Any` driver.
fn any_row(row: &AnyRow) -> Result<PlainRow, sqlx::Error> {
    let mut out = Vec::with_capacity(row.columns().len());
    for (i, col) in row.columns().iter().enumerate() {
        out.push((col.name().to_string(), any_value(row, i)?));
    }
    Ok(out)
}

fn any_value(row: &AnyRow, i: usize) -> Result<Cell2, sqlx::Error> {
    let type_name = {
        let vr = row.try_get_raw(i)?;
        if vr.is_null() {
            return Ok(Cell2::Null);
        }
        vr.type_info().name().to_string()
    };
    Ok(match type_name.as_str() {
        "BOOL" | "BOOLEAN" => Cell2::Bool(row.try_get::<bool, _>(i)?),
        "INT2" | "SMALLINT" | "TINYINT" => Cell2::Int(row.try_get::<i16, _>(i)? as i64),
        "INT4" | "INTEGER" | "INT" | "MEDIUMINT" => Cell2::Int(row.try_get::<i32, _>(i)? as i64),
        "INT8" | "BIGINT" => Cell2::Int(row.try_get::<i64, _>(i)?),
        "FLOAT4" | "REAL" => Cell2::Float(row.try_get::<f32, _>(i)? as f64),
        "FLOAT8" | "DOUBLE" | "DOUBLE PRECISION" => Cell2::Float(row.try_get::<f64, _>(i)?),
        "BLOB" | "BYTEA" | "VARBINARY" | "BINARY" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" => Cell2::Blob(row.try_get::<Vec<u8>, _>(i)?),
        _ => match row.try_get::<String, _>(i) {
            Ok(t) => Cell2::Text(t),
            Err(_) => Cell2::Blob(row.try_get::<Vec<u8>, _>(i)?),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statements_that_need_the_pool() {
        assert_eq!(tx_statement("BEGIN"), Some("begin"));
        assert_eq!(tx_statement(" begin isolation level serializable; "), Some("begin"));
        assert_eq!(tx_statement("START TRANSACTION"), Some("begin"));
        assert_eq!(tx_statement("commit"), Some("commit"));
        assert_eq!(tx_statement("END"), Some("commit"));
        assert_eq!(tx_statement("ROLLBACK"), Some("rollback"));
        assert_eq!(tx_statement("ROLLBACK TO SAVEPOINT a"), None);
        assert_eq!(tx_statement("COMMIT AND CHAIN"), None);
        assert_eq!(tx_statement("BEGIN; INSERT INTO t VALUES (1)"), None);
        assert_eq!(tx_statement("SELECT 1"), None);
        assert!(session_statement("SET search_path TO app"));
        assert!(session_statement("set time zone 'UTC';"));
        assert!(session_statement("RESET ALL"));
        assert!(!session_statement("SET LOCAL statement_timeout = 1000"));
        assert!(!session_statement("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE"));
        assert!(!session_statement("SET a = 1; SELECT 1"));
        assert!(!session_statement("SELECT set_config('a', 'b', false)"));
        assert_eq!(default_pool("postgres://u@h/db"), SERVER_POOL);
        assert_eq!(default_pool("sqlite://x.db"), 1);
    }
}
