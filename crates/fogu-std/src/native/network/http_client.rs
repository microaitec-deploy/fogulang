//! The HTTP client of `fogu:http`: `get/post/put/patch/delete/head`,
//! `request({...})`, file uploads (multipart) and downloads.
//!
//! ```fogu
//! import http from "fogu:http"
//!
//! const r = http.get("https://api.example.com/users", { query: { page: 2 }, headers: { authorization: "Bearer " + token } })?
//! print(r.status, r.ok, r.json()?)
//! http.post(url, { name: "Ana" })?                        // a map is sent as JSON
//! http.post(url, nil, { form: { user: "ana", pass: "x" } })?   // application/x-www-form-urlencoded
//! http.post(url, nil, { multipart: {                         // multipart/form-data
//!     title: "report",
//!     file: http.file("report.pdf"),                         // streamed from disk
//!     avatar: { data: bytes, filename: "a.png", type: "image/png" },
//!     tags: ["a", "b"],                                      // a repeated field
//! } })?
//! http.download("https://example.com/big.iso", "big.iso")?   // straight to disk
//! ```
//!
//! Options: `headers`, `query`, `json`, `form`, `multipart`, `body`,
//! `timeout`, `redirects` (default true), `basicAuth: [user, pass]`,
//! `bearer`, `ca` (a PEM certificate or its path, trusted for HTTPS) and
//! `insecure` (true: accept any certificate — development only). Error statuses (4xx/5xx) are responses (`r.ok` is false);
//! network failures are error values.

use ahash::AHashMap as HashMap;
use std::rc::Rc;
use std::time::Duration;

use crate::runtime::value::Str;
use crate::runtime::value::Value;

use crate::native::object::{FoguObject, NativeObjectRef};
use crate::native::util::{bytes_of, duration_arg, list, max_args, str_arg};

/// A file to upload, read when the request is sent (`http.file(path, { filename, type })`).
pub struct FileValue {
    path: String,
    filename: String,
    mime: String,
}

impl FoguObject for FileValue {
    fn name(&self) -> &str {
        "HttpFile"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "path" => Some(Value::Str(self.path.clone().into())),
            "filename" => Some(Value::Str(self.filename.clone().into())),
            "type" => Some(Value::Str(self.mime.clone().into())),
            _ => None,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

pub fn mime_of(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "txt" | "log" => "text/plain",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "csv" => "text/csv",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "wav" => "audio/wav",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        _ => "application/octet-stream",
    }
}

/// `http.file(path, { filename, type })`
pub fn file(a: &[Value]) -> Result<Value, String> {
    max_args(a, 2, "http.file")?;
    let path = str_arg(a, 0, "http.file")?;
    if !std::path::Path::new(&path).is_file() {
        return Err(io_err!("http.file: {} not found", path));
    }
    let mut filename = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let mut mime = mime_of(&path).to_string();
    if let Some(Value::Map(m)) = a.get(1) {
        let m = m.borrow();
        if let Some(n) = m.get("filename") {
            filename = n.to_display_string();
        }
        if let Some(t) = m.get("type") {
            mime = t.to_display_string();
        }
    }
    Ok(NativeObjectRef::new(FileValue { path, filename, mime }).to_value())
}

// ---------------------------------------------------------------------
// the request, as plain (Send) data
// ---------------------------------------------------------------------

#[derive(Clone)]
enum Part {
    Text(String, String),
    File { field: String, path: String, filename: String, mime: String },
    Bytes { field: String, data: Vec<u8>, filename: String, mime: String },
}

#[derive(Clone)]
enum Body {
    None,
    Raw { data: Vec<u8>, content_type: &'static str },
    Form(Vec<(String, String)>),
    Multipart(Vec<Part>),
}

#[derive(Clone)]
struct Plan {
    /// `cookies: { name: value }`: sent in the Cookie header
    cookies: Vec<(String, String)>,
    /// `cert` / `key`: a client certificate (mTLS), PEM
    identity: Option<(Vec<u8>, Vec<u8>)>,
    /// a session's own client (`http.client`)
    client: Option<reqwest::blocking::Client>,
    method: reqwest::Method,
    url: String,
    headers: Vec<(String, String)>,
    query: Vec<(String, String)>,
    body: Body,
    timeout: Option<Duration>,
    redirects: bool,
    basic: Option<(String, Option<String>)>,
    bearer: Option<String>,
    /// download to this path instead of reading the body
    save_to: Option<String>,
    /// hand the body over unread (`http.stream`)
    stream: bool,
    /// HTTPS: an extra trusted certificate (PEM), and whether to accept any
    ca: Option<Vec<u8>>,
    insecure: bool,
}

fn pairs(v: &Value, what: &str) -> Result<Vec<(String, String)>, String> {
    match v {
        Value::Nil => Ok(Vec::new()),
        Value::Map(m) => {
            let mut out = Vec::new();
            // alphabetical, like json.stringify: the same request every time
            let m = m.borrow();
            let mut keys: Vec<&Str> = m.keys().collect();
            keys.sort();
            for (k, v) in keys.into_iter().map(|k| (k, &m[k])) {
                match v {
                    Value::Nil => {}
                    Value::List(l) => out.extend(l.borrow().iter().map(|x| (k.to_string(), x.to_display_string()))),
                    v => out.push((k.to_string(), v.to_display_string())),
                }
            }
            Ok(out)
        }
        other => Err(format!("http: '{}' must be a map, got '{}'", what, other.type_name())),
    }
}

fn multipart_parts(v: &Value) -> Result<Vec<Part>, String> {
    let Value::Map(m) = v else { return Err(format!("http: 'multipart' must be a map, got '{}'", v.type_name())) };
    let mut out = Vec::new();
    fn one(field: &str, v: &Value, out: &mut Vec<Part>) -> Result<(), String> {
        match v {
            Value::Nil => {}
            Value::Object(o) if o.name() == "HttpFile" => {
                let inner = o.inner();
                let b = inner.borrow();
                let f = b.as_any().downcast_ref::<FileValue>().expect("HttpFile");
                out.push(Part::File { field: field.into(), path: f.path.clone(), filename: f.filename.clone(), mime: f.mime.clone() });
            }
            // { data, filename, type }
            Value::Map(m) if m.borrow().contains_key("data") => {
                let m = m.borrow();
                let data = bytes_of(m.get("data").unwrap_or(&Value::Nil), "multipart data")?;
                let filename = m.get("filename").map(|v| v.to_display_string()).unwrap_or_else(|| field.to_string());
                let mime = m.get("type").map(|v| v.to_display_string()).unwrap_or_else(|| mime_of(&filename).into());
                out.push(Part::Bytes { field: field.into(), data, filename, mime });
            }
            Value::List(l) => {
                for x in l.borrow().iter() {
                    one(field, x, out)?;
                }
            }
            Value::Map(_) => out.push(Part::Text(field.into(), crate::native::json::stringify_value(v))),
            v => out.push(Part::Text(field.into(), v.to_display_string())),
        }
        Ok(())
    }
    let m = m.borrow();
    let mut keys: Vec<&Str> = m.keys().collect();
    keys.sort();
    for k in keys {
        one(k, &m[k], &mut out)?;
    }
    Ok(out)
}

/// `protobuf: { schema, message, value }` → the encoded message.
fn protobuf_body(v: &Value, what: &str) -> Result<Vec<u8>, String> {
    #[cfg(feature = "rpc")]
    {
        let Value::Map(m) = v else { return Err(format!("{}: 'protobuf' must be {{ schema, message, value }}", what)) };
        let m = m.borrow();
        let desc = protobuf_message(m.get("schema"), m.get("message"), what)?;
        let msg = crate::native::protobuf::message_from_value(desc, m.get("value").unwrap_or(&Value::Nil))?;
        Ok(crate::native::protobuf::encode_message(&msg))
    }
    #[cfg(not(feature = "rpc"))]
    {
        let _ = v;
        Err(format!("{}: protobuf bodies need the 'rpc' feature", what))
    }
}

#[cfg(feature = "rpc")]
fn protobuf_message(schema: Option<&Value>, name: Option<&Value>, what: &str) -> Result<prost_reflect::MessageDescriptor, String> {
    let pool = crate::native::protobuf::pool_of(schema.unwrap_or(&Value::Nil)).map_err(|e| format!("{}: {}", what, e))?;
    let name = match name {
        Some(Value::Str(n)) => n.to_string(),
        _ => return Err(format!("{}: protobuf needs 'message', the full name of the message type", what)),
    };
    pool.get_message_by_name(name.trim_start_matches('.')).ok_or_else(|| format!("{}: no message '{}' in the schema", what, name))
}

/// `x.protobuf(schema, message)` of a response or a request: the body decoded
/// as that message, every field present.
pub(crate) fn decode_protobuf(args: &[Value], body: &[u8]) -> Result<Value, String> {
    max_args(args, 2, "protobuf")?;
    #[cfg(feature = "rpc")]
    {
        let desc = protobuf_message(args.first(), args.get(1), "protobuf")?;
        let m = crate::native::protobuf::decode_message(desc, body)?;
        let o = crate::native::util::map(vec![("defaults", Value::Bool(true))]);
        crate::native::protobuf::message_to_value(&m, Some(&o))
    }
    #[cfg(not(feature = "rpc"))]
    {
        let _ = body;
        Err("protobuf: needs the 'rpc' feature".into())
    }
}

/// `(method, url, body?, options?)` → the plan.
fn plan(method: &str, url: &Value, body: Option<&Value>, o: Option<&Value>) -> Result<Plan, String> {
    let what = format!("http.{}", method.to_ascii_lowercase());
    let url = match url {
        Value::Str(s) => s.clone(),
        other => return Err(format!("{}: url must be str, got '{}'", what, other.type_name())),
    };
    let method = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes()).map_err(|e| format!("http: bad method {}: {}", method, e))?;
    let mut p = Plan {
        cookies: Vec::new(),
        identity: None,
        client: None,
        method,
        url: url.into_string(),
        headers: Vec::new(),
        query: Vec::new(),
        body: Body::None,
        timeout: None,
        redirects: true,
        basic: None,
        bearer: None,
        save_to: None,
        stream: false,
        ca: None,
        insecure: false,
    };
    let raw_body = |v: &Value| -> Result<Body, String> {
        Ok(match v {
            Value::Nil => Body::None,
            Value::Str(s) => Body::Raw { data: s.as_bytes().to_vec(), content_type: "text/plain; charset=utf-8" },
            Value::Map(_) | Value::List(_) => Body::Raw { data: crate::native::json::stringify_value(v).into_bytes(), content_type: "application/json" },
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => Body::Raw { data: v.to_display_string().into_bytes(), content_type: "text/plain; charset=utf-8" },
            other => Body::Raw { data: bytes_of(other, &what)?, content_type: "application/octet-stream" },
        })
    };
    if let Some(b) = body {
        p.body = raw_body(b)?;
    }
    match o {
        None | Some(Value::Nil) => {}
        Some(Value::Map(m)) => {
            let m = m.borrow();
            const KNOWN: &[&str] =
                &["headers", "query", "json", "form", "multipart", "formData", "protobuf", "body", "timeout", "redirects", "basicAuth", "bearer", "method", "url", "ca", "insecure", "cookies", "cert", "key"];
            for k in m.keys() {
                if !KNOWN.contains(&k.as_str()) {
                    return Err(format!("{}: unknown option '{}' ({})", what, k, KNOWN.join(" ")));
                }
            }
            if let Some(h) = m.get("headers") {
                p.headers = pairs(h, "headers")?;
            }
            if let Some(q) = m.get("query") {
                p.query = pairs(q, "query")?;
            }
            if let Some(b) = m.get("body") {
                p.body = raw_body(b)?;
            }
            if let Some(j) = m.get("json") {
                p.body = Body::Raw { data: crate::native::json::stringify_value(j).into_bytes(), content_type: "application/json" };
            }
            if let Some(f) = m.get("form") {
                p.body = Body::Form(pairs(f, "form")?);
            }
            // multipart/form-data (`formData`, as the browser names it): text fields,
            // http.file(path) and { data, filename, type } parts
            if let Some(mp) = m.get("multipart").or_else(|| m.get("formData")) {
                p.body = Body::Multipart(multipart_parts(mp)?);
            }
            // { schema, message, value }: a protobuf message (application/x-protobuf)
            if let Some(pb) = m.get("protobuf") {
                p.body = Body::Raw { data: protobuf_body(pb, &what)?, content_type: "application/x-protobuf" };
            }
            if let Some(t) = m.get("timeout") {
                p.timeout = Some(duration_arg(t, &format!("{}: timeout", what))?);
            }
            if let Some(r) = m.get("redirects") {
                p.redirects = r.is_truthy();
            }
            if let Some(Value::List(l)) = m.get("basicAuth") {
                let l = l.borrow();
                p.basic = Some((l.first().map(|v| v.to_display_string()).unwrap_or_default(), l.get(1).map(|v| v.to_display_string())));
            }
            if let Some(t) = m.get("bearer") {
                p.bearer = Some(t.to_display_string());
            }
            if let Some(i) = m.get("insecure") {
                p.insecure = i.is_truthy();
            }
            if let Some(c) = m.get("cookies") {
                p.cookies = pairs(c, "cookies")?;
            }
            // { cert, key }: a client certificate for servers that ask for one (mTLS)
            let pem = |k: &str| -> Result<Option<Vec<u8>>, String> {
                match m.get(k) {
                    None | Some(Value::Nil) => Ok(None),
                    Some(Value::Str(s)) if s.contains("-----BEGIN") => Ok(Some(s.as_bytes().to_vec())),
                    Some(Value::Str(s)) => std::fs::read(s.as_str()).map(Some).map_err(|e| io_err!("{}: {} {}: {}", what, k, s.as_str(), e)),
                    Some(other) => bytes_of(other, &what).map(Some),
                }
            };
            match (pem("cert")?, pem("key")?) {
                (Some(c), Some(k)) => p.identity = Some((c, k)),
                (None, None) => {}
                _ => return Err(format!("{}: a client certificate needs both 'cert' and 'key'", what)),
            }
            match m.get("ca") {
                None | Some(Value::Nil) => {}
                Some(Value::Str(s)) if s.contains("-----BEGIN") => p.ca = Some(s.as_bytes().to_vec()),
                Some(Value::Str(s)) => p.ca = Some(std::fs::read(s.as_str()).map_err(|e| io_err!("{}: ca {}: {}", what, s.as_str(), e))?),
                Some(other) => p.ca = Some(bytes_of(other, &what)?),
            }
        }
        Some(other) => return Err(format!("{}: options must be a map, got '{}'", what, other.type_name())),
    }
    Ok(p)
}

/// The response, as plain data.
struct Got {
    status: u16,
    /// "HTTP/2", "HTTP/1.1"
    version: &'static str,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    saved: Option<u64>,
    /// the response, its body unread (`Plan::stream`)
    unread: Option<reqwest::blocking::Response>,
}

fn no_redirect_client() -> &'static reqwest::blocking::Client {
    static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .timeout(None)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("cannot build the HTTP client")
    })
}

/// A client of its own for a custom CA, `insecure` or a client certificate
/// (the shared ones trust the system roots and present none).
fn custom_client(ca: Option<&[u8]>, insecure: bool, identity: Option<&(Vec<u8>, Vec<u8>)>, redirects: bool, what: &str) -> Result<reqwest::blocking::Client, String> {
    let mut b = reqwest::blocking::Client::builder().timeout(None).danger_accept_invalid_certs(insecure);
    b = b.redirect(if redirects { crate::native::util::redirect_policy() } else { reqwest::redirect::Policy::none() });
    if let Some(pem) = ca {
        b = b.add_root_certificate(reqwest::Certificate::from_pem(pem).map_err(|e| io_err!("{}: ca: {}", what, e))?);
    }
    if let Some((cert, key)) = identity {
        let id = reqwest::Identity::from_pkcs8_pem(cert, key).map_err(|e| io_err!("{}: client certificate: {} (the key must be PKCS#8 PEM)", what, e))?;
        b = b.identity(id);
    }
    b.build().map_err(|e| io_err!("{}: {}", what, e))
}

fn send(p: Plan) -> Result<Got, String> {
    let what = format!("http.{}", p.method.as_str().to_ascii_lowercase());
    let custom = if p.client.is_none() && (p.ca.is_some() || p.insecure || p.identity.is_some()) {
        Some(custom_client(p.ca.as_deref(), p.insecure, p.identity.as_ref(), p.redirects, &what)?)
    } else {
        None
    };
    let client = match (&p.client, &custom) {
        (Some(c), _) => c,
        (None, Some(c)) => c,
        (None, None) if p.redirects => crate::native::http::blocking_client(),
        (None, None) => no_redirect_client(),
    };
    let mut req = client.request(p.method, &p.url);
    if !p.query.is_empty() {
        req = req.query(&p.query);
    }
    if let Some(t) = p.timeout {
        req = req.timeout(t);
    }
    if let Some((u, pw)) = p.basic {
        req = req.basic_auth(u, pw);
    }
    if let Some(t) = p.bearer {
        req = req.bearer_auth(t);
    }
    let has_ct = p.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    req = match p.body {
        Body::None => req,
        Body::Raw { data, content_type } => {
            let r = if has_ct { req } else { req.header("content-type", content_type) };
            r.body(data)
        }
        Body::Form(f) => req.form(&f),
        Body::Multipart(parts) => {
            let mut form = reqwest::blocking::multipart::Form::new();
            for part in parts {
                form = match part {
                    Part::Text(k, v) => form.text(k, v),
                    Part::File { field, path, filename, mime } => {
                        let part = reqwest::blocking::multipart::Part::file(&path)
                            .map_err(|e| io_err!("{}: {}: {}", what, path, e))?
                            .file_name(filename)
                            .mime_str(&mime)
                            .map_err(|e| format!("{}: invalid type '{}': {}", what, mime, e))?;
                        form.part(field, part)
                    }
                    Part::Bytes { field, data, filename, mime } => {
                        let part = reqwest::blocking::multipart::Part::bytes(data)
                            .file_name(filename)
                            .mime_str(&mime)
                            .map_err(|e| format!("{}: invalid type '{}': {}", what, mime, e))?;
                        form.part(field, part)
                    }
                };
            }
            req.multipart(form)
        }
    };
    let mut cookie_header = String::new();
    for (k, v) in p.headers {
        if k.eq_ignore_ascii_case("cookie") {
            cookie_header = v;
            continue;
        }
        req = req.header(k, v);
    }
    for (k, v) in &p.cookies {
        if !cookie_header.is_empty() {
            cookie_header.push_str("; ");
        }
        cookie_header.push_str(&format!("{}={}", k, crate::native::cookies::encode(v)));
    }
    if !cookie_header.is_empty() {
        req = req.header("cookie", cookie_header);
    }
    let mut resp = req.send().map_err(|e| io_err!("{}: {}", what, crate::native::http::error_chain(&e)))?;
    let status = resp.status().as_u16();
    let version = version_name(resp.version());
    let url = resp.url().to_string();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
        .collect();
    if let Some(path) = p.save_to {
        if !(200..300).contains(&status) {
            return Err(io_err!("http.download: {}: status {}", url, status));
        }
        let mut f = std::fs::File::create(&path).map_err(|e| io_err!("http.download: {}: {}", path, e))?;
        let n = resp.copy_to(&mut f).map_err(|e| io_err!("http.download: {}", crate::native::http::error_chain(&e)))?;
        return Ok(Got { status, version, url, headers, body: Vec::new(), saved: Some(n), unread: None });
    }
    if p.stream {
        return Ok(Got { status, version, url, headers, body: Vec::new(), saved: None, unread: Some(resp) });
    }
    let body = resp.bytes().map_err(|e| io_err!("{}: {}", what, crate::native::http::error_chain(&e)))?.to_vec();
    Ok(Got { status, version, url, headers, body, saved: None, unread: None })
}

fn version_name(v: reqwest::Version) -> &'static str {
    match v {
        reqwest::Version::HTTP_2 => "HTTP/2",
        reqwest::Version::HTTP_3 => "HTTP/3",
        reqwest::Version::HTTP_10 => "HTTP/1.0",
        reqwest::Version::HTTP_09 => "HTTP/0.9",
        _ => "HTTP/1.1",
    }
}

fn run(p: Plan) -> Result<Value, String> {
    // off the interpreter thread: the other `fg` tasks keep going
    let g = crate::native::rt::offload(move || send(p))??;
    if let Some(n) = g.saved {
        return Ok(Value::Int(n as i64));
    }
    Ok(NativeObjectRef::new(ClientResponse { status: g.status as i64, version: g.version, url: g.url, headers: g.headers, body: Rc::new(g.body) }).to_value())
}

/// get/delete/head(url, options?)
pub fn no_body(method: &'static str, a: &[Value]) -> Result<Value, String> {
    max_args(a, 2, &format!("http.{}", method.to_ascii_lowercase()))?;
    run(plan(method, &a[0], None, a.get(1))?)
}

/// post/put/patch(url, body?, options?)
pub fn with_body(method: &'static str, a: &[Value]) -> Result<Value, String> {
    max_args(a, 3, &format!("http.{}", method.to_ascii_lowercase()))?;
    run(plan(method, &a[0], a.get(1), a.get(2))?)
}

/// request({ method = "GET", url, ...options })
pub fn request(a: &[Value]) -> Result<Value, String> {
    max_args(a, 1, "http.request")?;
    let Some(Value::Map(m)) = a.first() else { return Err("http.request expects a map { method, url, ... }".into()) };
    let (method, url) = {
        let m = m.borrow();
        (m.get("method").map(|v| v.to_display_string()).unwrap_or_else(|| "GET".into()), m.get("url").cloned().unwrap_or(Value::Nil))
    };
    run(plan(&method, &url, None, a.first())?)
}

/// stream(url, { method, body, headers, lines, ... }) → HttpStream: the
/// response with its body read a piece at a time (`native/io/stream.rs`).
/// Any status is a stream (check `status` / `ok`); network failures are errors.
pub fn stream(a: &[Value]) -> Result<Value, String> {
    max_args(a, 2, "http.stream")?;
    let (method, lines) = match a.get(1) {
        Some(Value::Map(m)) => {
            let m = m.borrow();
            (m.get("method").map(|v| v.to_display_string()).unwrap_or_else(|| "GET".into()), matches!(m.get("lines"), Some(Value::Bool(true))))
        }
        _ => ("GET".to_string(), false),
    };
    // `lines` is the stream's option, not the request's
    let opts = match a.get(1) {
        Some(Value::Map(m)) if m.borrow().contains_key("lines") => {
            let mut copy = m.borrow().clone();
            copy.remove("lines");
            Some(Value::Map(std::rc::Rc::new(std::cell::RefCell::new(copy))))
        }
        other => other.cloned(),
    };
    let mut p = plan(&method, &a[0], None, opts.as_ref())?;
    p.stream = true;
    let g = crate::native::rt::offload(move || send(p))??;
    let Some(resp) = g.unread else { return Err("http.stream: no body".into()) };
    let headers = crate::native::util::map(g.headers.iter().map(|(k, v)| (k.as_str(), Value::Str(v.as_str().into()))).collect());
    let fields = vec![
        ("status", Value::Int(g.status as i64)),
        ("ok", Value::Bool((200..300).contains(&g.status))),
        ("url", Value::Str(g.url.into())),
        ("headers", headers),
    ];
    let src = crate::native::stream::source(resp, crate::native::stream::CHUNK);
    Ok(crate::native::stream::ReadStreamValue::new("HttpStream", src, None, lines, fields))
}

/// download(url, path, options?) → bytes written
pub fn download(a: &[Value]) -> Result<Value, String> {
    max_args(a, 3, "http.download")?;
    let path = str_arg(a, 1, "http.download")?;
    let mut p = plan("GET", &a[0], None, a.get(2))?;
    p.save_to = Some(path);
    run(p)
}

/// A response of the client.
pub struct ClientResponse {
    status: i64,
    version: &'static str,
    url: String,
    headers: Vec<(String, String)>,
    body: Rc<Vec<u8>>,
}

impl FoguObject for ClientResponse {
    fn name(&self) -> &str {
        "Response"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(self.status)),
            "version" => Some(Value::str(self.version)),
            "ok" => Some(Value::Bool((200..300).contains(&self.status))),
            "url" => Some(Value::Str(self.url.clone().into())),
            "body" | "text" => Some(Value::Str(String::from_utf8_lossy(&self.body).into_owned().into())),
            // the first value of each header (lower case); `header(name)` joins repeated ones
            "headers" => {
                let mut m: HashMap<Str, Value> = HashMap::new();
                for (k, v) in &self.headers {
                    m.entry(k.as_str().into()).or_insert_with(|| Value::Str(v.clone().into()));
                }
                Some(Value::Map(Rc::new(std::cell::RefCell::new(m.into_iter().collect()))))
            }
            _ => None,
        }
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "json" => crate::native::json::parse_value(&String::from_utf8_lossy(&self.body)).map_err(|e| io_err!("json: {}", e)),
            "bytes" => Ok(crate::native::util::bytes_value(self.body.as_ref().clone())),
            // protobuf(schema, message) → the body decoded as that message (every field present)
            "protobuf" => decode_protobuf(args, &self.body),
            // header(name) → all its values joined by ", " (nil when missing)
            "header" => {
                max_args(args, 1, "header")?;
                let name = str_arg(args, 0, "header")?.to_ascii_lowercase();
                let vals: Vec<&str> = self.headers.iter().filter(|(k, _)| *k == name).map(|(_, v)| v.as_str()).collect();
                Ok(if vals.is_empty() { Value::Nil } else { Value::Str(vals.join(", ").into()) })
            }
            "cookies" => Ok(list(
                self.headers.iter().filter(|(k, _)| k == "set-cookie").map(|(_, v)| Value::Str(v.clone().into())).collect(),
            )),
            other => Err(format!("method '{}' does not exist on Response (json bytes protobuf header cookies)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["json", "bytes", "protobuf", "header", "cookies"]
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ---------------------------------------------------------------------
// http.client(): a session — defaults, a base URL and a cookie jar
// ---------------------------------------------------------------------

type SharedJar = std::sync::Arc<std::sync::Mutex<crate::native::cookies::Jar>>;

/// `http.client({ baseUrl, cookies = true, headers, bearer, basicAuth, timeout, ca, insecure, cert, key, redirects })`.
/// Its requests share one connection pool, the defaults, and the cookies the
/// servers set (kept per domain and path, sent back where they apply, also
/// across the redirects it follows itself).
pub struct HttpSession {
    base: Option<reqwest::Url>,
    defaults: HashMap<Str, Value>,
    jar: Option<SharedJar>,
    client: reqwest::blocking::Client,
    follow: bool,
}

fn lock(j: &SharedJar) -> std::sync::MutexGuard<'_, crate::native::cookies::Jar> {
    j.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn session(a: &[Value]) -> Result<Value, String> {
    max_args(a, 1, "http.client")?;
    let mut o: HashMap<Str, Value> = match a.first() {
        None | Some(Value::Nil) => HashMap::new(),
        Some(Value::Map(m)) => m.borrow().clone(),
        Some(other) => return Err(format!("http.client: options must be a map, got '{}'", other.type_name())),
    };
    let base = match o.remove("baseUrl") {
        None | Some(Value::Nil) => None,
        Some(v) => {
            let s = v.to_display_string();
            let s = if s.ends_with('/') { s } else { format!("{}/", s) };
            Some(reqwest::Url::parse(&s).map_err(|e| format!("http.client: invalid baseUrl '{}': {}", s, e))?)
        }
    };
    // cookies: true (the default) / false, or a map of cookies to start with
    let initial = match o.get("cookies") {
        Some(Value::Map(m)) => Some(pairs(&Value::Map(m.clone()), "cookies")?),
        _ => None,
    };
    let jar_on = !matches!(o.remove("cookies"), Some(Value::Bool(false)) | Some(Value::Nil));
    let jar = jar_on.then(|| std::sync::Arc::new(std::sync::Mutex::new(crate::native::cookies::Jar::default())));
    if let (Some(j), Some(cs), Some(b)) = (&jar, initial, &base) {
        for (k, v) in cs {
            lock(j).set(b, &k, &v);
        }
    }
    // the TLS settings make the session's own client; the rest are defaults of every request
    let probe = plan("GET", &Value::Str("http://localhost/".into()), None, Some(&Value::Map(Rc::new(std::cell::RefCell::new(o.clone())))))?;
    let client = custom_client(probe.ca.as_deref(), probe.insecure, probe.identity.as_ref(), false, "http.client")?;
    for k in ["ca", "insecure", "cert", "key", "redirects"] {
        o.remove(k);
    }
    Ok(NativeObjectRef::new(HttpSession { base, defaults: o, jar, client, follow: probe.redirects }).to_value())
}

/// The defaults under a request's options (`headers`, `query` and `cookies` merge key by key).
fn merged(defaults: &HashMap<Str, Value>, opts: Option<&Value>) -> Result<Value, String> {
    let mut out = defaults.clone();
    match opts {
        None | Some(Value::Nil) => {}
        Some(Value::Map(m)) => {
            for (k, v) in m.borrow().iter() {
                match (k.as_str(), out.get(k), v) {
                    ("headers" | "query" | "cookies", Some(Value::Map(base)), Value::Map(extra)) => {
                        let mut both = base.borrow().clone();
                        for (kk, vv) in extra.borrow().iter() {
                            both.insert(kk.clone(), vv.clone());
                        }
                        out.insert(k.clone(), Value::Map(Rc::new(std::cell::RefCell::new(both))));
                    }
                    _ => {
                        out.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        Some(other) => return Err(format!("http.client: options must be a map, got '{}'", other.type_name())),
    }
    Ok(Value::Map(Rc::new(std::cell::RefCell::new(out))))
}

/// A request of the session: the jar's cookies go out, the answer's come in,
/// and redirects are followed here so that each hop does both. Credentials
/// stay with the host they were given for.
fn send_session(mut p: Plan, jar: Option<SharedJar>, follow: bool) -> Result<Got, String> {
    p.redirects = false;
    for _ in 0..10 {
        let url = reqwest::Url::parse(&p.url).map_err(|e| io_err!("http: invalid URL '{}': {}", p.url, e))?;
        let mut hop = p.clone();
        if let Some(j) = &jar {
            // what the request names itself (`cookies: { … }` or a Cookie header) wins over the jar
            let own: Vec<String> = hop
                .cookies
                .iter()
                .map(|(k, _)| k.clone())
                .chain(hop.headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case("cookie")).flat_map(|(_, v)| crate::native::cookies::parse_header(v).into_iter().map(|(k, _)| k)))
                .collect();
            let jar_header = lock(j).header_for(&url).map(|h| {
                h.split("; ").filter(|p| !own.iter().any(|n| p.split_once('=').is_some_and(|(k, _)| k == n))).collect::<Vec<_>>().join("; ")
            });
            if let Some(c) = jar_header.filter(|c| !c.is_empty()) {
                match hop.headers.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("cookie")) {
                    Some((_, v)) => *v = format!("{}; {}", c, v),
                    None => hop.headers.push(("cookie".into(), c)),
                }
            }
        }
        let g = send(hop)?;
        if let Some(j) = &jar {
            let mut j = lock(j);
            for (k, v) in &g.headers {
                if k.eq_ignore_ascii_case("set-cookie") {
                    j.store(&url, v);
                }
            }
        }
        let location = g.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("location")).map(|(_, v)| v.clone());
        match (follow, g.status, location) {
            (true, 301 | 302 | 303 | 307 | 308, Some(loc)) => {
                let Ok(next) = url.join(&loc) else { return Ok(g) };
                if !matches!(next.scheme(), "http" | "https") {
                    return Ok(g);
                }
                if g.status == 303 || (matches!(g.status, 301 | 302) && p.method != reqwest::Method::GET && p.method != reqwest::Method::HEAD) {
                    p.method = reqwest::Method::GET;
                    p.body = Body::None;
                }
                if next.host_str() != url.host_str() {
                    p.bearer = None;
                    p.basic = None;
                    p.headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
                }
                p.url = next.to_string();
            }
            _ => return Ok(g),
        }
    }
    Err(io_err!("http: more than 10 redirects"))
}

impl HttpSession {
    fn plan_for(&self, method: &str, args: &[Value]) -> Result<Plan, String> {
        let what = format!("client.{}", method.to_ascii_lowercase());
        let (url, body, opts) = match method {
            "REQUEST" => {
                max_args(args, 1, &what)?;
                let Some(Value::Map(m)) = args.first() else { return Err("client.request expects a map { method, url, ... }".into()) };
                let (mth, url) = {
                    let m = m.borrow();
                    (m.get("method").map(|v| v.to_display_string()).unwrap_or_else(|| "GET".into()), m.get("url").cloned().unwrap_or(Value::Nil))
                };
                let mut o = m.borrow().clone();
                o.remove("method");
                o.remove("url");
                let mut p = self.plan_url(&mth, &url, None, Some(&Value::Map(Rc::new(std::cell::RefCell::new(o)))))?;
                p.client = Some(self.client.clone());
                return Ok(p);
            }
            "POST" | "PUT" | "PATCH" => {
                max_args(args, 3, &what)?;
                (args.first().cloned().unwrap_or(Value::Nil), args.get(1), args.get(2))
            }
            _ => {
                max_args(args, 2, &what)?;
                (args.first().cloned().unwrap_or(Value::Nil), None, args.get(1))
            }
        };
        let mut p = self.plan_url(method, &url, body, opts)?;
        p.client = Some(self.client.clone());
        Ok(p)
    }

    fn plan_url(&self, method: &str, url: &Value, body: Option<&Value>, opts: Option<&Value>) -> Result<Plan, String> {
        let u = match url {
            Value::Str(s) => s.to_string(),
            other => return Err(format!("client.{}: url must be str, got '{}'", method.to_ascii_lowercase(), other.type_name())),
        };
        let full = match &self.base {
            Some(b) if !u.contains("://") => b.join(u.trim_start_matches('/')).map_err(|e| format!("client: '{}': {}", u, e))?.to_string(),
            _ => u,
        };
        plan(method, &Value::Str(full.into()), body, Some(&merged(&self.defaults, opts)?))
    }

    fn jar_url(&self, args: &[Value], i: usize) -> Result<reqwest::Url, String> {
        let given = match args.get(i) {
            Some(Value::Map(m)) => m.borrow().get("url").map(|v| v.to_display_string()),
            _ => None,
        };
        match (given, &self.base) {
            (Some(u), _) => reqwest::Url::parse(&u).map_err(|e| format!("client: invalid url '{}': {}", u, e)),
            (None, Some(b)) => Ok(b.clone()),
            (None, None) => Err("client: no baseUrl: give { url } for the cookie".into()),
        }
    }
}

impl FoguObject for HttpSession {
    fn name(&self) -> &str {
        "HttpClient"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "baseUrl" => Some(self.base.as_ref().map_or(Value::Nil, |b| Value::Str(b.to_string().into()))),
            "cookies" => Some(match &self.jar {
                Some(j) => crate::native::util::map(lock(j).values().iter().map(|(k, v)| (k.as_str(), Value::Str(v.clone().into()))).collect()),
                None => crate::native::util::map(vec![]),
            }),
            _ => None,
        }
    }

    // the requests wait off the interpreter's thread (other tasks go on)
    fn start_async(&mut self, method: &str, args: &[Value]) -> Option<Result<crate::native::object::Poller, String>> {
        let m = match method {
            "get" | "delete" | "head" | "post" | "put" | "patch" | "request" => method.to_ascii_uppercase(),
            _ => return None,
        };
        let p = match self.plan_for(&m, args) {
            Ok(p) => p,
            Err(e) => return Some(Err(e)),
        };
        let (jar, follow) = (self.jar.clone(), self.follow);
        let pending = crate::native::rt::spawn_blocking(move || send_session(p, jar, follow));
        Some(Ok(Box::new(move || {
            pending.try_take().map(|r| {
                r.map(|g| NativeObjectRef::new(ClientResponse { status: g.status as i64, version: g.version, url: g.url, headers: g.headers, body: Rc::new(g.body) }).to_value())
            })
        })))
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            // cookie(name) → its value (nil when the jar has none)
            "cookie" => {
                max_args(args, 1, "cookie")?;
                let name = str_arg(args, 0, "cookie")?;
                Ok(self.jar.as_ref().and_then(|j| lock(j).values().into_iter().find(|(k, _)| *k == name)).map_or(Value::Nil, |(_, v)| Value::Str(v.into())))
            }
            // setCookie(name, value, { url }): for baseUrl's host (or url's)
            "setCookie" => {
                max_args(args, 3, "setCookie")?;
                let name = str_arg(args, 0, "setCookie")?;
                let value = args.get(1).map(|v| v.to_display_string()).unwrap_or_default();
                let url = self.jar_url(args, 2)?;
                match &self.jar {
                    Some(j) => lock(j).set(&url, &name, &value),
                    None => return Err("setCookie: this client keeps no cookies ({ cookies: false })".into()),
                }
                Ok(Value::Nil)
            }
            "clearCookies" => {
                if let Some(j) = &self.jar {
                    lock(j).clear();
                }
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on HttpClient ({})", other, self.methods().join(" "))),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["get", "post", "put", "patch", "delete", "head", "request", "cookie", "setCookie", "clearCookies"]
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
