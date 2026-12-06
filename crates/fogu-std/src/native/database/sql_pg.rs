//! PostgreSQL for `fogu:sql`, through sqlx's own PostgreSQL driver (the `Any`
//! driver reads only numbers, text and bytes, and binds every string as
//! TEXT, which a `uuid`, `date` or `jsonb` column refuses).
//!
//! Parameters: the statement is prepared without parameter types, so the
//! server says what each `$n` must be; every value is then sent as that type
//! (`encode`). A value that has no binary form for it (a str for a `date`, an
//! int for a `numeric`, a list for a `text[]`) is sent as its natural type and
//! converted by the server: its placeholder becomes `($n::text::date)`.
//!
//! Results come in PostgreSQL's binary format and are read by type (`decode`):
//! `uuid`, dates and times (ISO 8601 text), `numeric` (exact text), `inet`,
//! `json`/`jsonb` (Fogu values), arrays (lists), enums and domains.

use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgArguments, PgConnection, PgRow, PgTypeInfo, PgTypeKind, Postgres};
use sqlx::{Arguments, Column, Row, Statement, TypeInfo, ValueRef};

use super::sql::{Cell2, Param, PlainRow};

// ---------- type OIDs (pg_type.dat) ----------

const BOOL: u32 = 16;
const BYTEA: u32 = 17;
const CHAR: u32 = 18;
const NAME: u32 = 19;
const INT8: u32 = 20;
const INT2: u32 = 21;
const INT4: u32 = 23;
const TEXT: u32 = 25;
const OID: u32 = 26;
const JSON: u32 = 114;
const XML: u32 = 142;
const CIDR: u32 = 650;
const FLOAT4: u32 = 700;
const FLOAT8: u32 = 701;
const UNKNOWN: u32 = 705;
const MACADDR8: u32 = 774;
const MONEY: u32 = 790;
const MACADDR: u32 = 829;
const INET: u32 = 869;
const BPCHAR: u32 = 1042;
const VARCHAR: u32 = 1043;
const DATE: u32 = 1082;
const TIME: u32 = 1083;
const TIMESTAMP: u32 = 1114;
const TIMESTAMPTZ: u32 = 1184;
const INTERVAL: u32 = 1186;
const TIMETZ: u32 = 1266;
const BIT: u32 = 1560;
const VARBIT: u32 = 1562;
const NUMERIC: u32 = 1700;
const UUID: u32 = 2950;
const JSONB: u32 = 3802;

fn oid(ty: &PgTypeInfo) -> u32 {
    ty.oid().map_or(0, |o| o.0)
}

/// A domain is read and written as its base type.
fn base(ty: &PgTypeInfo) -> &PgTypeInfo {
    match ty.kind() {
        PgTypeKind::Domain(b) => base(b),
        _ => ty,
    }
}

// ---------- parameters ----------

/// A value already in the binary format of the type the server asked for.
struct Bound {
    ty: PgTypeInfo,
    bytes: Option<Vec<u8>>,
}

impl sqlx::Type<Postgres> for Bound {
    fn type_info() -> PgTypeInfo {
        // never used: `produces` names the type of each value
        PgTypeInfo::with_oid(sqlx::postgres::types::Oid(TEXT))
    }
    fn compatible(_: &PgTypeInfo) -> bool {
        true
    }
}

impl sqlx::Encode<'_, Postgres> for Bound {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        match &self.bytes {
            Some(b) => {
                buf.extend_from_slice(b);
                Ok(IsNull::No)
            }
            None => Ok(IsNull::Yes),
        }
    }
    fn produces(&self) -> Option<PgTypeInfo> {
        Some(self.ty.clone())
    }
}

/// The type a value is sent as when the server must convert it.
fn natural(p: &Param) -> &'static str {
    match p {
        Param::Null | Param::Str(_) | Param::List(..) => "text",
        Param::Bool(_) => "bool",
        Param::Int(_) => "int8",
        Param::Float(_) => "float8",
        Param::Bytes(_) => "bytea",
    }
}

fn natural_type(p: &Param) -> PgTypeInfo {
    use sqlx::postgres::types::Oid;
    PgTypeInfo::with_oid(Oid(match p {
        Param::Null | Param::Str(_) | Param::List(..) => TEXT,
        Param::Bool(_) => BOOL,
        Param::Int(_) => INT8,
        Param::Float(_) => FLOAT8,
        Param::Bytes(_) => BYTEA,
    }))
}

/// `p` in the binary format of `ty`; `None` when the server must convert it.
fn encode(p: &Param, ty: &PgTypeInfo) -> Option<Option<Vec<u8>>> {
    let t = base(ty);
    let o = oid(t);
    let text_like = matches!(o, TEXT | VARCHAR | BPCHAR | NAME | UNKNOWN | XML)
        || matches!(t.kind(), PgTypeKind::Enum(_))
        || t.name().eq_ignore_ascii_case("citext");
    Some(Some(match (p, o) {
        (Param::Null, _) => return Some(None),
        (Param::Bool(b), BOOL) => vec![*b as u8],
        (Param::Int(n), INT8) => n.to_be_bytes().to_vec(),
        (Param::Int(n), INT4) => i32::try_from(*n).ok()?.to_be_bytes().to_vec(),
        (Param::Int(n), INT2) => i16::try_from(*n).ok()?.to_be_bytes().to_vec(),
        (Param::Int(n), OID) => u32::try_from(*n).ok()?.to_be_bytes().to_vec(),
        (Param::Int(n), FLOAT8) => (*n as f64).to_be_bytes().to_vec(),
        (Param::Int(n), FLOAT4) => (*n as f32).to_be_bytes().to_vec(),
        (Param::Float(f), FLOAT8) => f.to_be_bytes().to_vec(),
        (Param::Float(f), FLOAT4) => (*f as f32).to_be_bytes().to_vec(),
        (Param::Bytes(b), BYTEA) => b.clone(),
        (Param::Str(s), UUID) => parse_uuid(s)?.to_vec(),
        (Param::Str(s) | Param::List(s, _), JSON) => s.as_bytes().to_vec(),
        (Param::Str(s) | Param::List(s, _), JSONB) => {
            let mut v = Vec::with_capacity(s.len() + 1);
            v.push(1); // jsonb's binary format: a version byte, then the text
            v.extend_from_slice(s.as_bytes());
            v
        }
        (Param::Str(s), _) if text_like => s.as_bytes().to_vec(),
        _ => return None,
    }))
}

/// What a value is when the server converts it from text: a list is an
/// array literal for an array type, else JSON.
fn as_text(p: &Param, ty: &PgTypeInfo) -> Param {
    match p {
        Param::List(_, Some(items)) if matches!(base(ty).kind(), PgTypeKind::Array(_)) => Param::Str(array_literal(items)),
        Param::List(json, _) => Param::Str(json.clone()),
        other => other.clone(),
    }
}

/// `{a,"b c",NULL,{1,2}}`: a list as PostgreSQL's array input.
pub(crate) fn array_literal(items: &[Param]) -> String {
    let mut out = String::from("{");
    for (i, p) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match p {
            Param::Null => out.push_str("NULL"),
            Param::Bool(b) => out.push_str(if *b { "t" } else { "f" }),
            Param::Int(n) => out.push_str(&n.to_string()),
            Param::Float(f) => out.push_str(&f.to_string()),
            Param::List(_, Some(inner)) => out.push_str(&array_literal(inner)),
            Param::Str(s) | Param::List(s, None) => quote_elem(&mut out, s),
            Param::Bytes(b) => {
                let mut s = String::from("\\x");
                for x in b {
                    s.push_str(&format!("{:02x}", x));
                }
                quote_elem(&mut out, &s);
            }
        }
    }
    out.push('}');
    out
}

fn quote_elem(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
}

/// 32 hex digits, with or without the hyphens (and braces).
fn parse_uuid(s: &str) -> Option<[u8; 16]> {
    let s = s.trim().trim_start_matches('{').trim_end_matches('}');
    let mut out = [0u8; 16];
    let mut n = 0;
    let mut hi: Option<u8> = None;
    for c in s.bytes() {
        if c == b'-' {
            continue;
        }
        let d = (c as char).to_digit(16)? as u8;
        match hi.take() {
            None => hi = Some(d),
            Some(h) => {
                *out.get_mut(n)? = h << 4 | d;
                n += 1;
            }
        }
    }
    (n == 16 && hi.is_none()).then_some(out)
}

/// Each placeholder `$n` that `cast(n)` names is replaced by what it returns.
/// Quoted text, quoted names, dollar-quoted bodies and comments are left alone.
pub(crate) fn rewrite_placeholders(sql: &str, cast: impl Fn(usize) -> Option<String>) -> String {
    let b = sql.as_bytes();
    let mut out = String::with_capacity(sql.len() + 32);
    let (mut i, mut last) = (0, 0);
    while i < b.len() {
        match b[i] {
            q @ (b'\'' | b'"') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                i += 1;
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b'$' if b.get(i + 1).is_some_and(u8::is_ascii_digit) => {
                let start = i;
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let n: usize = sql[start + 1..i].parse().unwrap_or(0);
                if let Some(r) = cast(n) {
                    out.push_str(&sql[last..start]);
                    out.push_str(&r);
                    last = i;
                }
            }
            // $tag$ … $tag$ (a function body): skipped whole
            b'$' => {
                let tag_end = sql[i + 1..].find('$').map(|k| i + 1 + k);
                match tag_end {
                    Some(e) if sql[i + 1..e].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') => {
                        let tag = &sql[i..=e];
                        i = match sql[e + 1..].find(tag) {
                            Some(k) => e + 1 + k + tag.len(),
                            None => b.len(),
                        };
                    }
                    _ => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    out.push_str(&sql[last.min(sql.len())..]);
    out
}

/// A type name for a cast: `text`, `timestamptz`, `"Mood"`, `text[]`.
fn cast_name(ty: &PgTypeInfo) -> String {
    let n = ty.name();
    let (stem, arr) = match n.strip_suffix("[]") {
        Some(s) => (s, "[]"),
        None => (n, ""),
    };
    let plain = stem.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b' ');
    if plain {
        format!("{}{}", stem.to_ascii_lowercase(), arr)
    } else {
        format!("\"{}\"{}", stem.replace('"', "\"\""), arr)
    }
}

/// The types the server wants for the parameters of `sql`. A statement whose
/// parameters it cannot work out alone (`SELECT $1`) is prepared with the
/// values' own types.
async fn param_types(c: &mut PgConnection, sql: &str, params: &[Param]) -> Result<Vec<PgTypeInfo>, sqlx::Error> {
    let r = sqlx::Executor::prepare_with(&mut *c, sql, &[]).await;
    let stmt = match r {
        Ok(s) => s,
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("42P18") => {
            let hint: Vec<PgTypeInfo> = params.iter().map(natural_type).collect();
            sqlx::Executor::prepare_with(&mut *c, sql, &hint).await?
        }
        Err(e) => return Err(e),
    };
    Ok(match stmt.parameters() {
        Some(sqlx::Either::Left(t)) => t.to_vec(),
        _ => Vec::new(),
    })
}

/// The statement to run and its arguments.
pub(crate) async fn bind(c: &mut PgConnection, sql: &str, params: &[Param]) -> Result<(String, PgArguments), sqlx::Error> {
    let types = param_types(c, sql, params).await?;
    let mut encoded = Vec::with_capacity(params.len());
    let mut casts: Vec<Option<String>> = vec![None; params.len()];
    for (i, p) in params.iter().enumerate() {
        match types.get(i) {
            Some(ty) => match encode(p, ty) {
                Some(bytes) => encoded.push(Some(Bound { ty: ty.clone(), bytes })),
                None => {
                    casts[i] = Some(format!("::{}::{}", natural(p), cast_name(ty)));
                    encoded.push(None);
                }
            },
            // more values than placeholders: the server reports it
            None => encoded.push(Some(Bound { ty: natural_type(p), bytes: encode(p, &natural_type(p)).flatten() })),
        }
    }
    if casts.iter().all(Option::is_none) {
        let mut args = PgArguments::default();
        for b in encoded.into_iter().flatten() {
            args.add(b).map_err(sqlx::Error::Encode)?;
        }
        return Ok((sql.to_string(), args));
    }
    // the server converts what has no binary form here
    let sql2 = rewrite_placeholders(sql, |n| {
        let k = n.checked_sub(1)?;
        casts.get(k)?.as_ref().map(|c| format!("(${}{})", n, c))
    });
    let types2 = param_types(c, &sql2, params).await?;
    let mut args = PgArguments::default();
    for (i, p) in params.iter().enumerate() {
        let ty = types2.get(i).cloned().unwrap_or_else(|| natural_type(p));
        let v = if casts[i].is_some() { as_text(p, &types[i]) } else { p.clone() };
        let bytes = encode(&v, &ty).ok_or_else(|| sqlx::Error::Encode(format!("cannot send a {} as {}", natural(p), ty.name()).into()))?;
        args.add(Bound { ty, bytes }).map_err(sqlx::Error::Encode)?;
    }
    Ok((sql2, args))
}

// ---------- results ----------

pub(crate) fn row(row: &PgRow) -> Result<PlainRow, sqlx::Error> {
    let mut out = Vec::with_capacity(row.columns().len());
    for (i, col) in row.columns().iter().enumerate() {
        let v = row.try_get_raw(i)?;
        let cell = if v.is_null() {
            Cell2::Null
        } else {
            let ty = v.type_info().into_owned();
            let bytes = v.as_bytes().map_err(|e| sqlx::Error::Decode(e))?;
            decode(&ty, bytes)
        };
        out.push((col.name().to_string(), cell));
    }
    Ok(out)
}

fn be<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at + N)?.try_into().ok()
}
fn i16_at(b: &[u8], at: usize) -> Option<i16> {
    be::<2>(b, at).map(i16::from_be_bytes)
}
fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    be::<4>(b, at).map(i32::from_be_bytes)
}
fn i64_at(b: &[u8], at: usize) -> Option<i64> {
    be::<8>(b, at).map(i64::from_be_bytes)
}

/// A value in PostgreSQL's binary format. Anything not understood is its
/// text when it is UTF-8, else its bytes.
pub(crate) fn decode(ty: &PgTypeInfo, b: &[u8]) -> Cell2 {
    let t = base(ty);
    if let PgTypeKind::Array(elem) = t.kind() {
        return decode_array(elem, b).unwrap_or_else(|| Cell2::Blob(b.to_vec()));
    }
    if let PgTypeKind::Enum(_) = t.kind() {
        return text(b);
    }
    decode_oid(oid(t), b).unwrap_or_else(|| text(b))
}

fn text(b: &[u8]) -> Cell2 {
    match std::str::from_utf8(b) {
        Ok(s) => Cell2::Text(s.to_string()),
        Err(_) => Cell2::Blob(b.to_vec()),
    }
}

fn decode_oid(o: u32, b: &[u8]) -> Option<Cell2> {
    Some(match o {
        BOOL => Cell2::Bool(*b.first()? != 0),
        INT2 => Cell2::Int(i16_at(b, 0)? as i64),
        INT4 => Cell2::Int(i32_at(b, 0)? as i64),
        INT8 | MONEY => Cell2::Int(i64_at(b, 0)?),
        OID => Cell2::Int(u32::from_be_bytes(be::<4>(b, 0)?) as i64),
        FLOAT4 => Cell2::Float(f32::from_be_bytes(be::<4>(b, 0)?) as f64),
        FLOAT8 => Cell2::Float(f64::from_be_bytes(be::<8>(b, 0)?)),
        BYTEA => Cell2::Blob(b.to_vec()),
        TEXT | VARCHAR | BPCHAR | NAME | CHAR | UNKNOWN | XML => text(b),
        JSON => Cell2::Json(String::from_utf8_lossy(b).into_owned()),
        JSONB => Cell2::Json(String::from_utf8_lossy(b.get(1..)?).into_owned()),
        UUID => Cell2::Text(uuid_text(b)?),
        DATE => Cell2::Text(date_text(i32_at(b, 0)?)),
        TIME => Cell2::Text(time_text(i64_at(b, 0)?)),
        TIMETZ => {
            let mut s = time_text(i64_at(b, 0)?);
            s.push_str(&offset_text(-i32_at(b, 8)?));
            Cell2::Text(s)
        }
        TIMESTAMP => Cell2::Text(timestamp_text(i64_at(b, 0)?, false)),
        TIMESTAMPTZ => Cell2::Text(timestamp_text(i64_at(b, 0)?, true)),
        INTERVAL => Cell2::Text(interval_text(i64_at(b, 0)?, i32_at(b, 8)?, i32_at(b, 12)?)),
        NUMERIC => Cell2::Text(numeric_text(b)?),
        INET | CIDR => Cell2::Text(inet_text(b, o == CIDR)?),
        MACADDR | MACADDR8 => Cell2::Text(b.iter().map(|x| format!("{:02x}", x)).collect::<Vec<_>>().join(":")),
        BIT | VARBIT => {
            let n = i32_at(b, 0)? as usize;
            let bits = b.get(4..)?;
            Cell2::Text((0..n).map(|i| if bits.get(i / 8)? >> (7 - i % 8) & 1 == 1 { Some('1') } else { Some('0') }).collect::<Option<String>>()?)
        }
        _ => return None,
    })
}

/// ndim, has-null, element type, (length, lower bound) per dimension, then
/// each element as length + bytes (-1: NULL).
fn decode_array(elem: &PgTypeInfo, b: &[u8]) -> Option<Cell2> {
    let ndim = i32_at(b, 0)? as usize;
    if ndim == 0 {
        return Some(Cell2::List(Vec::new()));
    }
    let mut dims = Vec::with_capacity(ndim);
    let mut at = 12;
    for _ in 0..ndim {
        dims.push(i32_at(b, at)?.max(0) as usize);
        at += 8;
    }
    let mut cells = Vec::new();
    let total: usize = dims.iter().product();
    for _ in 0..total {
        let len = i32_at(b, at)?;
        at += 4;
        if len < 0 {
            cells.push(Cell2::Null);
        } else {
            let len = len as usize;
            cells.push(decode(elem, b.get(at..at + len)?));
            at += len;
        }
    }
    // nest by dimension, innermost first
    for &d in dims[1..].iter().rev() {
        let mut grouped = Vec::with_capacity(cells.len() / d.max(1));
        let mut it = cells.into_iter();
        loop {
            let group: Vec<Cell2> = it.by_ref().take(d).collect();
            if group.is_empty() {
                break;
            }
            grouped.push(Cell2::List(group));
        }
        cells = grouped;
    }
    Some(Cell2::List(cells))
}

fn uuid_text(b: &[u8]) -> Option<String> {
    let b: [u8; 16] = b.try_into().ok()?;
    let h: String = b.iter().map(|x| format!("{:02x}", x)).collect();
    Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

/// Days since 1970-01-01 → (year, month, day) (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// PostgreSQL counts from 2000-01-01.
const PG_EPOCH_DAYS: i64 = 10_957;

fn ymd(days_since_2000: i64) -> String {
    let (y, m, d) = civil(days_since_2000 + PG_EPOCH_DAYS);
    if y > 0 {
        format!("{:04}-{:02}-{:02}", y, m, d)
    } else {
        // ISO 8601 has no year 0 in PostgreSQL's sense: 1 BC is year 0
        format!("{:05}-{:02}-{:02}", y, m, d)
    }
}

fn date_text(days: i32) -> String {
    match days {
        i32::MAX => "infinity".into(),
        i32::MIN => "-infinity".into(),
        d => ymd(d as i64),
    }
}

/// `HH:MM:SS`, with the fraction when there is one (trailing zeros dropped).
fn time_text(us: i64) -> String {
    let secs = us.div_euclid(1_000_000);
    let frac = us.rem_euclid(1_000_000);
    let mut s = format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
    if frac != 0 {
        let f = format!("{:06}", frac);
        s.push('.');
        s.push_str(f.trim_end_matches('0'));
    }
    s
}

/// `+02:00` for seconds east of UTC.
fn offset_text(east: i32) -> String {
    let sign = if east < 0 { '-' } else { '+' };
    let a = east.unsigned_abs();
    format!("{}{:02}:{:02}", sign, a / 3600, a / 60 % 60)
}

fn timestamp_text(us: i64, utc: bool) -> String {
    match us {
        i64::MAX => return "infinity".into(),
        i64::MIN => return "-infinity".into(),
        _ => {}
    }
    let day_us = 86_400_000_000i64;
    let days = us.div_euclid(day_us);
    let mut s = ymd(days);
    s.push('T');
    s.push_str(&time_text(us.rem_euclid(day_us)));
    if utc {
        s.push('Z');
    }
    s
}

/// ISO 8601: `P1Y2M3DT4H5M6.5S`, `PT0S`.
fn interval_text(us: i64, days: i32, months: i32) -> String {
    let mut s = String::from("P");
    let (y, m) = (months / 12, months % 12);
    if y != 0 {
        s.push_str(&format!("{}Y", y));
    }
    if m != 0 {
        s.push_str(&format!("{}M", m));
    }
    if days != 0 {
        s.push_str(&format!("{}D", days));
    }
    if us != 0 {
        s.push('T');
        let neg = us < 0;
        let a = us.unsigned_abs();
        let (h, min, sec, frac) = (a / 3_600_000_000, a / 60_000_000 % 60, a / 1_000_000 % 60, a % 1_000_000);
        let sign = if neg { "-" } else { "" };
        if h != 0 {
            s.push_str(&format!("{}{}H", sign, h));
        }
        if min != 0 {
            s.push_str(&format!("{}{}M", sign, min));
        }
        if sec != 0 || frac != 0 {
            s.push_str(&format!("{}{}", sign, sec));
            if frac != 0 {
                s.push('.');
                s.push_str(format!("{:06}", frac).trim_end_matches('0'));
            }
            s.push('S');
        }
    }
    if s == "P" {
        s.push_str("T0S");
    }
    s
}

/// ndigits, weight, sign, display scale, then base-10000 digits.
fn numeric_text(b: &[u8]) -> Option<String> {
    let ndigits = i16_at(b, 0)? as i32;
    let weight = i16_at(b, 2)? as i32;
    let sign = u16::from_be_bytes(be::<2>(b, 4)?);
    let dscale = i16_at(b, 6)?.max(0) as usize;
    match sign {
        0xC000 => return Some("NaN".into()),
        0xD000 => return Some("Infinity".into()),
        0xF000 => return Some("-Infinity".into()),
        _ => {}
    }
    let digit = |i: i32| -> Option<i32> {
        if i < 0 || i >= ndigits {
            Some(0)
        } else {
            i16_at(b, 8 + 2 * i as usize).map(|d| d as i32)
        }
    };
    let mut s = String::new();
    if sign == 0x4000 {
        s.push('-');
    }
    if weight < 0 {
        s.push('0');
    } else {
        for i in 0..=weight {
            let d = digit(i)?;
            if i == 0 {
                s.push_str(&d.to_string());
            } else {
                s.push_str(&format!("{:04}", d));
            }
        }
    }
    if dscale > 0 {
        let mut frac = String::new();
        let mut i = weight + 1;
        while frac.len() < dscale {
            frac.push_str(&format!("{:04}", digit(i)?));
            i += 1;
        }
        frac.truncate(dscale);
        s.push('.');
        s.push_str(&frac);
    }
    Some(s)
}

/// family (2: IPv4, 3: IPv6), prefix bits, is-cidr, address length, address.
fn inet_text(b: &[u8], cidr: bool) -> Option<String> {
    let family = *b.first()?;
    let bits = *b.get(1)?;
    let addr = b.get(4..)?;
    let (ip, max) = match family {
        2 => (std::net::IpAddr::from(<[u8; 4]>::try_from(addr).ok()?), 32),
        3 => (std::net::IpAddr::from(<[u8; 16]>::try_from(addr).ok()?), 128),
        _ => return None,
    };
    Some(if cidr || bits != max { format!("{}/{}", ip, bits) } else { ip.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders() {
        let s = rewrite_placeholders("SELECT $1, '$1', \"$2\", $2 -- $1\n, $tag$ $1 $tag$, $10", |n| (n == 1 || n == 10).then(|| format!("(${}::text)", n)));
        assert_eq!(s, "SELECT ($1::text), '$1', \"$2\", $2 -- $1\n, $tag$ $1 $tag$, ($10::text)");
        assert_eq!(rewrite_placeholders("SELECT $$ $1 $$, $1", |_| Some("X".into())), "SELECT $$ $1 $$, X");
    }

    #[test]
    fn arrays_as_text() {
        let items = vec![Param::Str("a b".into()), Param::Str("q\"\\".into()), Param::Null, Param::Int(3), Param::List("[1]".into(), Some(vec![Param::Int(1), Param::Int(2)]))];
        assert_eq!(array_literal(&items), r#"{"a b","q\"\\",NULL,3,{1,2}}"#);
        assert_eq!(array_literal(&[]), "{}");
    }

    #[test]
    fn values() {
        assert_eq!(parse_uuid("A0EEBC99-9C0B-4EF8-BB6D-6BB9BD380A11").unwrap()[0], 0xa0);
        assert!(parse_uuid("a0eebc999c0b4ef8bb6d6bb9bd380a1").is_none());
        assert_eq!(uuid_text(&parse_uuid("{a0eebc999c0b4ef8bb6d6bb9bd380a11}").unwrap()).unwrap(), "a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11");
        assert_eq!(date_text(0), "2000-01-01");
        assert_eq!(date_text(9471), "2025-12-06");
        assert_eq!(date_text(-1), "1999-12-31");
        assert_eq!(timestamp_text(1_500_000, true), "2000-01-01T00:00:01.5Z");
        assert_eq!(timestamp_text(-1, false), "1999-12-31T23:59:59.999999");
        assert_eq!(offset_text(-12600), "-03:30");
        assert_eq!(interval_text(0, 0, 14), "P1Y2M");
        assert_eq!(interval_text(3_723_500_000, 3, 0), "P3DT1H2M3.5S");
        assert_eq!(interval_text(-60_000_000, 0, 0), "PT-1M");
        assert_eq!(interval_text(0, 0, 0), "PT0S");
        // 12345.678 = [1, 2345, 6780], weight 1, dscale 3
        let n = [0, 3, 0, 1, 0, 0, 0, 3, 0, 1, 0x09, 0x29, 0x1a, 0x7c];
        assert_eq!(numeric_text(&n).unwrap(), "12345.678");
        // -0.05 = [500], weight -1, dscale 2
        let n = [0, 1, 0xff, 0xff, 0x40, 0, 0, 2, 0x01, 0xf4];
        assert_eq!(numeric_text(&n).unwrap(), "-0.05");
        // 0, dscale 2
        assert_eq!(numeric_text(&[0, 0, 0, 0, 0, 0, 0, 2]).unwrap(), "0.00");
        assert_eq!(inet_text(&[2, 32, 0, 4, 10, 0, 0, 1], false).unwrap(), "10.0.0.1");
        assert_eq!(inet_text(&[2, 24, 1, 4, 10, 0, 0, 0], true).unwrap(), "10.0.0.0/24");
        let mut v6 = vec![3, 128, 0, 16];
        v6.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(inet_text(&v6, false).unwrap(), "::1");
    }
}
