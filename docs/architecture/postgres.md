# Design note: PostgreSQL in fogu:sql

Status: implemented (0.8.9) · `crates/fogu-std/src/native/database/sql.rs` (the pool,
transactions, session settings) and `sql_pg.rs` (parameters and results) · tests
`tests/db/postgres.fg` (needs a server: `sh tests/db/run.sh`) and the unit tests of
both files · benchmark `bench/sql/pg.fg` against `bench/sql/pg.py` (psycopg 3).

## Problem

From the FoguIAM report:

- **L1.** PostgreSQL went through sqlx's `Any` driver, which reads numbers, text and
  bytes only: a `uuid`, `jsonb`, `numeric`, `inet`, `date`, `timestamptz` or array
  column failed to read ("any driver does not support the Postgres type"). Writing
  failed too: every string was bound as `text`, and PostgreSQL refuses `text` for a
  `uuid` or `date` column (there is no implicit cast). Only `$1::uuid` written by hand
  worked.
- **L2.** `sql.open` opened one connection unless `pool` was given, so concurrent
  statements queued: ten statements of 200 ms took 2.1 s.
- **D2.** Statements were slower than psycopg 3: 2.3 ms against 1.0 ms for a point
  `SELECT` in the report's run.

## Decisions

### The native driver, and the server's types

PostgreSQL URLs open a `PgPool` (sqlx's own driver); MySQL stays on `Any`, SQLite on
its own driver.

**Parameters.** A statement is prepared once without parameter types
(`prepare_with(sql, &[])`, cached per connection by sqlx), so the server works out
what each `$n` must be. Each Fogu value is then sent in the binary format of that
type (`sql_pg::encode`): bool, the integer and float types (with a range check),
`bytea`, the text types, enums, domains (as their base type), `uuid` (parsed),
`json` and `jsonb` (a map or a list as JSON). A value with no binary form for the
type the server wants (a str for a `date`, an int for a `numeric`, a list for a
`text[]`) is sent as its own type and converted by the server: its placeholder is
rewritten to `($n::text::date)` and that statement is prepared (and cached) in turn.
A list sent to an array type becomes an array literal (`{"a","b c",NULL}`), else JSON.

A statement whose parameters the server cannot type alone (`SELECT $1`, error
42P18) is prepared with the values' own types, as before.

NULL no longer needs the old workaround (writing `NULL` into the statement): it is
bound with the type the server asked for.

**Results** come in the binary format and are read by type OID (`sql_pg::decode`):

| type | Fogu value |
|---|---|
| `uuid` | str, `a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11` |
| `date`, `timestamp`, `timestamptz`, `time`, `timetz` | str, ISO 8601 (`2025-12-06`, `…T10:30:00.25`, `…Z`); `infinity` kept |
| `interval` | str, ISO 8601 duration (`P1DT2H3M4S`) |
| `numeric` | str, exact (`12.500`, `NaN`) — a float would lose digits |
| `inet`, `cidr`, `macaddr` | str (`10.0.0.0/24`, `::1`) |
| `json`, `jsonb` | the parsed value (map, list…) |
| arrays (any element type, any dimensions) | lists (nested), NULL → `nil` |
| enums, `citext`, other text types | str |
| `money` | int (minor units) |
| anything else | str when it is UTF-8, else a buffer |

### The pool

- **Default size**: 10 connections for a server URL (`sql.SERVER_POOL`), 1 for SQLite
  (one writer). A pool opens connections as statements need them, from one.
- The two reasons the default used to be 1 are handled instead of avoided:
  - a `BEGIN` / `START TRANSACTION` given to `run`, `exec`, `query` or `one` opens
    the task's transaction exactly like `db.begin()`: the task keeps one connection
    until its `COMMIT` / `ROLLBACK` (`ROLLBACK TO`, `… AND CHAIN` stay plain
    statements; a `COMMIT` with no transaction open runs as written);
  - a session setting outside a transaction (`SET x = …`, `RESET`, MySQL's `USE`; not
    `SET LOCAL` / `TRANSACTION` / `CONSTRAINTS`) runs on every connection of the pool:
    all of them are taken (busy ones are waited for, within `connectTimeout`), and
    the statement is kept for connections opened later (`after_connect`).
- **No ping before each statement.** sqlx tests a connection when it leaves the pool
  (`test_before_acquire`), a round trip per statement. It is off: a connection the
  server dropped fails the statement that finds it and is discarded.

## Measurements

`bench/sql/pg.fg` and `bench/sql/pg.py`, PostgreSQL 16 in Docker on the same Mac
(Intel, 8 threads), quiet machine, best of 5 runs (best of two interleaved rounds for
0.8.9 and psycopg), ms. psycopg 3.3.9, autocommit, the default text results; its rows
turned into dicts as `fogu:sql` returns maps.

| case | 0.8.8 (`Any`) | 0.8.9 | psycopg 3 |
|---|---|---|---|
| 5000 point `SELECT`s | 12187 | 3971 | 3945 |
| 2000 `INSERT`s, autocommit | 6551 | 2919 | 3425 |
| 2000 `INSERT`s in one transaction | 1498 | 1240 | 1456 |
| one `SELECT` of 50,000 rows × 5 columns | 166 | 102 | 155 |
| 10 × `pg_sleep(0.2)` at once | 2037 | 203 | 204 |

Point `SELECT`s are three times faster than 0.8.8 (the per-statement ping was a round
trip each) and equal to psycopg's; `INSERT`s and large results are faster than
psycopg's; concurrent statements run at once. Measured while another build loaded the
machine, the autocommit `INSERT`s varied by ±30% (each waits for the server's commit,
an fsync inside Docker's virtual machine): compare on a quiet machine.

## Not done

- `numeric` stays exact text; there is no decimal type in Fogu.
- Composite types and ranges are read as text when UTF-8 (they are not in binary).
- A session setting with a pool waits for every connection; a task that keeps a
  transaction open longer than `connectTimeout` makes it fail.
- MySQL keeps the `Any` driver and its limits (no `JSON` parsing, no arrays).
