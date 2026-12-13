//! `fogu:http` module — HTTP server and client with real concurrency.
//!
//! Golden rule: **nothing containing a `Value` crosses a thread**.
//! The channels between the server thread and the main thread only carry
//! `PlainRequest` / `PlainResponse`, which are `Send`.
//!
//! The server thread also does the work that needs no Fogu code: static
//! files (with the SPA fallback), file responses, streamed responses (SSE)
//! and the WebSocket upgrade (bridged to a plain socket for `fogu:websocket`).

use std::cell::RefCell;
use ahash::AHashMap as HashMap;
use std::collections::VecDeque;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full, Limited, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request as HyperRequest, Response as HyperResponse, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

use crate::runtime::environment::Environment;
use crate::runtime::interpreter::Interpreter;
use crate::runtime::sched;
use crate::runtime::value::Str;
use crate::runtime::value::{ModuleValue, NativeFnValue, Value};

use crate::native::serve::Sockets;
use crate::native::object::{FoguObject, NativeObjectRef};

// ================= "PLAIN" TYPES (Send) =================

/// HTTP request without `Value` — every field is `Send`.
#[derive(Clone)]
pub struct PlainRequest {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    /// the body, when it went to a file (`bodyToDisk`); `body` is then empty
    pub spool: Option<std::sync::Arc<Spool>>,
    /// `Upgrade: websocket`
    pub upgrade: bool,
    pub remote: String,
    /// a static file a middleware guards: the program runs the middlewares
    /// and answers `serve_static` when they let it through
    pub static_guard: bool,
    /// it came over HTTP/2
    pub http2: bool,
}

/// A request body written to a temporary file as it arrived (`bodyToDisk`):
/// memory stays at the threshold whatever the size. The file goes with the
/// request, unless `req.save(path)` moved it.
#[derive(Debug)]
pub struct Spool {
    pub path: std::sync::Mutex<PathBuf>,
    pub len: u64,
    /// moved by `save`: no longer ours to delete
    pub kept: std::sync::atomic::AtomicBool,
}

impl Spool {
    pub fn path(&self) -> PathBuf {
        self.path.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        if !self.kept.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = std::fs::remove_file(self.path());
        }
    }
}

/// A new temporary file for a body or an uploaded part, readable only by this user.
pub fn spool_file(dir: Option<&Path>) -> std::io::Result<(std::fs::File, PathBuf)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = dir.map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir)?;
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("fogu-body-{}-{}-{:08x}", std::process::id(), n, rand_u32()));
        let mut o = std::fs::OpenOptions::new();
        o.write(true).read(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        match o.open(&path) {
            Ok(f) => return Ok((f, path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

fn rand_u32() -> u32 {
    let mut b = [0u8; 4];
    let _ = getrandom::getrandom(&mut b);
    u32::from_le_bytes(b)
}

/// HTTP response without `Value` — every field is `Send`.
pub struct PlainResponse {
    pub status: i64,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    /// send this file (read by the server thread)
    pub file: Option<PathBuf>,
    /// streamed body: each item is a chunk; the response ends when the sender is dropped
    pub stream: Option<BodyStream>,
    /// accept a WebSocket upgrade: the plain socket goes through this channel
    pub upgrade: Option<std_mpsc::Sender<crate::native::websocket::WsIo>>,
    /// the middlewares let a guarded static file through: the server thread
    /// serves it (with these headers added)
    pub serve_static: bool,
}

/// The receiving end of a streamed body. `ready` is set (see [`StreamReady`])
/// whenever a chunk was queued or the sending end went away, so a server
/// that sends from the interpreter thread parks behind it instead of asking
/// the channel on every pass.
pub struct BodyStream {
    pub rx: tokio::sync::mpsc::UnboundedReceiver<Bytes>,
    pub ready: sched::Gate,
}

/// The sending end's side of [`BodyStream::ready`]: `signal` after a send;
/// dropping it (the stream ended) signals too.
pub struct StreamReady(sched::Gate);

impl StreamReady {
    pub fn signal(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
        sched::wake();
    }
}

impl Drop for StreamReady {
    fn drop(&mut self) {
        self.signal();
    }
}

/// A channel for a streamed body.
pub fn body_stream() -> (tokio::sync::mpsc::UnboundedSender<Bytes>, std::sync::Arc<StreamReady>, BodyStream) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let ready = sched::Gate::default();
    (tx, std::sync::Arc::new(StreamReady(sched::Gate::clone(&ready))), BodyStream { rx, ready })
}

impl PlainResponse {
    pub fn text(status: i64, body: &str) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "text/plain; charset=utf-8".into());
        Self { status, headers, body: body.as_bytes().to_vec(), file: None, stream: None, upgrade: None, serve_static: false }
    }
}

/// A folder served by the server thread (`app.static`).
#[derive(Clone, Debug)]
pub struct StaticMount {
    /// URL prefix, e.g. `/` or `/assets`
    pub prefix: String,
    pub dir: PathBuf,
    /// serve `index.html` for unknown HTML routes (React, Vue… builds)
    pub spa: bool,
    pub index: String,
    /// `Cache-Control: max-age` in seconds (`index.html` always revalidates)
    pub max_age: u64,
    pub dotfiles: bool,
}

/// The path prefixes of an app's middlewares ("" for a global one), shared
/// with the server thread: a static file under one of them is not served
/// before the middlewares said so (`app.use("/private", auth)` protects
/// `app.static("/private", dir)` too).
pub type Guards = std::sync::Arc<std::sync::RwLock<Vec<String>>>;

/// `/admin` covers `/admin` and `/admin/...`, not `/administrator`; "" covers everything.
pub fn under_prefix(prefix: &str, path: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    prefix.is_empty() || path == prefix || path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/'))
}

/// Server settings decided before `listen`.
#[derive(Clone, Debug)]
pub struct ServerOptions {
    pub host: String,
    /// `maxBody`: the largest request body (413 beyond it)
    pub max_body: usize,
    /// `maxHeaderBytes`: the request line and headers together (431 beyond it)
    pub max_header: usize,
    /// `headerTimeout`: a client must send a request's headers within this
    /// (also how long an idle keep-alive connection stays open)
    pub header_timeout: Duration,
    /// `readTimeout`: then its whole body within this (408 beyond it)
    pub read_timeout: Duration,
    /// `handlerTimeout`: the program must answer within this (504); `None` = no limit
    pub handler_timeout: Option<Duration>,
    pub statics: Vec<StaticMount>,
    /// the app's middleware prefixes (see [`Guards`])
    pub guards: Guards,
    pub quiet: bool,
    /// Socket.IO served on the same port (`app.listen(port, { socketio: io })`)
    pub socketio: Option<crate::native::socketio::WebMount>,
    /// HTTPS: the `tls: { cert, key }` option (`fogu:tls`)
    pub tls: Option<std::sync::Arc<rustls::ServerConfig>>,
    /// `reusePort`: several listeners share the port (one server per
    /// `sync.Worker`); the kernel spreads the connections over them
    pub reuse_port: bool,
    /// `bodyToDisk`: a body bigger than this goes to a temporary file as it
    /// arrives (`req.stream()`, `req.save()`, `req.form({ toDisk })`); `None`: in memory
    pub body_to_disk: Option<usize>,
    /// `maxDiskBody`: the largest body that goes to disk (413 beyond it)
    pub max_disk_body: u64,
    /// `bodyDir`: where those files go (the system's temporary folder)
    pub body_dir: Option<PathBuf>,
}

impl ServerOptions {
    /// The largest body a request may have.
    pub fn body_limit(&self) -> u64 {
        if self.body_to_disk.is_some() { self.max_disk_body.max(self.max_body as u64) } else { self.max_body as u64 }
    }
}

impl Default for ServerOptions {
    fn default() -> Self {
        ServerOptions {
            host: "127.0.0.1".into(),
            max_body: 10 * 1024 * 1024,
            max_header: 64 * 1024,
            header_timeout: Duration::from_secs(30),
            read_timeout: Duration::from_secs(60),
            handler_timeout: Some(Duration::from_secs(60)),
            statics: Vec::new(),
            guards: Guards::default(),
            quiet: false,
            socketio: None,
            body_to_disk: None,
            max_disk_body: 2 << 30,
            body_dir: None,
            tls: None,
            reuse_port: false,
        }
    }
}

/// The bytes of a size written as text: `"4096"`, `"512kb"`, `"10 MB"`, `"1gb"`
/// (powers of 1024, any case).
pub(crate) fn size_of(text: &str) -> Option<i64> {
    let t = text.trim().to_ascii_lowercase();
    let digits = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let n: i64 = t[..digits].parse().ok()?;
    let unit = match t[digits..].trim() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        _ => return None,
    };
    n.checked_mul(unit)
}

/// The options `http.serve` and `app.listen` share.
pub const SERVER_OPTIONS: &str = "tls quiet reusePort maxBody maxHeaderBytes headerTimeout readTimeout handlerTimeout bodyToDisk maxDiskBody bodyDir";

impl ServerOptions {
    /// Reads one of [`SERVER_OPTIONS`]; false for a key it does not know.
    pub fn set(&mut self, key: &str, v: &Value, what: &str) -> Result<bool, String> {
        // a number of bytes, or a size written out: "512kb", "10mb", "1gb"
        let bytes = |v: &Value, min: i64| {
            let n = match v {
                Value::Int(n) => Some(*n),
                Value::Str(s) => size_of(s),
                _ => None,
            };
            match n {
                Some(n) if n >= min => Ok(n as usize),
                _ => Err(format!("{}: {} must be a number of bytes >= {} (or a size such as \"10mb\"), got {}", what, key, min, v.to_display_string())),
            }
        };
        match key {
            "maxBody" => self.max_body = bytes(v, 1)?,
            "bodyToDisk" => self.body_to_disk = if matches!(v, Value::Nil | Value::Bool(false)) { None } else { Some(bytes(v, 0)?) },
            "maxDiskBody" => self.max_disk_body = bytes(v, 1)? as u64,
            "bodyDir" => self.body_dir = Some(PathBuf::from(v.to_display_string())),
            // hyper refuses a read buffer under 8 KB
            "maxHeaderBytes" => self.max_header = bytes(v, 8192)?,
            "headerTimeout" | "readTimeout" | "handlerTimeout" => {
                let d = crate::native::util::duration_arg(v, &format!("{}: {}", what, key))?;
                match key {
                    "headerTimeout" if !d.is_zero() => self.header_timeout = d,
                    "readTimeout" if !d.is_zero() => self.read_timeout = d,
                    "handlerTimeout" => self.handler_timeout = (!d.is_zero()).then_some(d),
                    _ => return Err(format!("{}: {} must be more than 0", what, key)),
                }
            }
            "quiet" => self.quiet = v.is_truthy(),
            "reusePort" => match v {
                Value::Bool(b) => self.reuse_port = *b,
                other => return Err(format!("{}: reusePort must be a bool, got {}", what, other.to_display_string())),
            },
            "tls" => {
                if !matches!(v, Value::Nil) {
                    self.tls = Some(crate::native::tls::server_config(v, what, &["h2", "http/1.1"])?);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// Where the main thread answers a request (the server task awaits it).
pub type Reply = tokio::sync::oneshot::Sender<PlainResponse>;

/// Message from the server thread to the main thread.
struct ServerToMain {
    /// which server (each `http.serve` / `app.listen` has its own handler)
    server: u64,
    req: PlainRequest,
    reply: Reply,
}

/// Set by a server when it queues a request for its thread: the interpreter
/// checks this flag (one atomic load) instead of draining the channel on
/// every call. One per interpreter thread that has a server — a process with
/// a server per `sync.Worker` must not have them clear each other's flag (a
/// request would wait for the next one to be noticed).
type Waiting = std::sync::Arc<std::sync::atomic::AtomicBool>;

thread_local! {
    /// 0, or the scheduler's epoch + 1 when the pump task was started (tasks forgotten by
    /// `sched::shutdown` — the end of a test — take the pump with them).
    static PUMP: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// This thread's flag, once it has a server (its request queue lives here).
    static WAITING: RefCell<Option<Waiting>> = const { RefCell::new(None) };
}

/// Marks the pump task as started; true the first time only.
pub fn start_pump() -> bool {
    let now = sched::epoch() + 1;
    PUMP.with(|p| p.replace(now)) != now
}

/// Did the server queue requests since they were last taken?
#[inline]
pub fn requests_waiting() -> bool {
    WAITING.with(|w| w.borrow().as_ref().is_some_and(|f| f.load(std::sync::atomic::Ordering::SeqCst)))
}

// ================= MAIN THREAD GLOBAL STATE =================

thread_local! {
    /// The handler of every server this thread started, by server id: a
    /// second `http.serve` / `app.listen` adds one, it never replaces the first.
    static SERVER_HANDLERS: RefCell<HashMap<u64, Value>> = RefCell::new(HashMap::new());
    static NEXT_SERVER: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
    /// One queue for all the servers of this thread: each message names its server.
    static SERVER_TX: RefCell<Option<std_mpsc::Sender<ServerToMain>>> = const { RefCell::new(None) };
    static SERVER_RX: RefCell<Option<std_mpsc::Receiver<ServerToMain>>> = const { RefCell::new(None) };
    static PENDING: RefCell<VecDeque<(u64, PlainRequest, Reply)>> =
        const { RefCell::new(VecDeque::new()) };
}

/// The requests queued so far are about to be read: clear this thread's flag
/// first (a request queued while they are read sets it again).
fn clear_waiting() {
    WAITING.with(|w| {
        if let Some(f) = w.borrow().as_ref() {
            f.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    });
}

// ================= API FOR THE INTERPRETER =================

/// Is a request waiting for the main thread?
pub fn has_pending_request() -> bool {
    clear_waiting();
    SERVER_RX.with(|r| {
        if let Some(rx) = r.borrow().as_ref() {
            while let Ok(msg) = rx.try_recv() {
                PENDING.with(|q| q.borrow_mut().push_back((msg.server, msg.req, msg.reply)));
            }
        }
    });
    PENDING.with(|q| !q.borrow().is_empty())
}

/// Returns the next pending request (its server and the request, already as
/// a `Value::Object(Request)`).
pub fn take_pending_request() -> Option<(u64, Value, Reply)> {
    clear_waiting();
    SERVER_RX.with(|r| {
        let guard = r.borrow();
        if let Some(rx) = guard.as_ref() {
            while let Ok(msg) = rx.try_recv() {
                PENDING.with(|q| q.borrow_mut().push_back((msg.server, msg.req, msg.reply)));
            }
        }
    });
    PENDING.with(|q| {
        let (server, plain, tx) = q.borrow_mut().pop_front()?;
        let value = NativeObjectRef::new(RequestValue {
            method: plain.method,
            path: plain.path,
            query: plain.query,
            headers: plain.headers,
            body: plain.body,
            spool: plain.spool,
            upgrade: plain.upgrade,
            remote: plain.remote,
            static_guard: plain.static_guard,
            http2: plain.http2,
            params: None,
            upgraded: None,
        })
        .to_value();
        Some((server, value, tx))
    })
}

/// Entry point for `web.rs`: a server whose handler is a native dispatcher.
pub fn serve_from_native(port: u16, handler: Value, opts: ServerOptions) -> Result<Value, String> {
    start_server(port, handler, opts)
}

/// Where to listen: an int port (on `default_host`) or a string
/// `"ip:port"`, `"host:port"`, `"[::1]:port"`, `":port"` or `"port"`.
pub fn listen_addr(v: Option<&Value>, default_host: &str, what: &str) -> Result<(String, u16), String> {
    let bad = |got: String| format!("{}: expected a port 1..65535 or \"ip:port\", got {}", what, got);
    let port_of = |p: &str| p.parse::<u16>().ok().filter(|p| *p > 0);
    match v {
        Some(Value::Int(p)) if (1..=65535).contains(p) => Ok((default_host.to_string(), *p as u16)),
        Some(Value::Str(s)) => {
            let s = s.trim();
            if let Some(p) = port_of(s) {
                return Ok((default_host.to_string(), p));
            }
            let (host, port) = s.rsplit_once(':').ok_or_else(|| bad(format!("'{}'", s)))?;
            let port = port_of(port).ok_or_else(|| bad(format!("'{}'", s)))?;
            let host = host.trim_start_matches('[').trim_end_matches(']');
            if host.contains(':') && !s.starts_with('[') {
                return Err(bad(format!("'{}' (write IPv6 hosts as [::1]:port)", s)));
            }
            Ok((if host.is_empty() { default_host.to_string() } else { host.to_string() }, port))
        }
        Some(other) => Err(bad(other.to_display_string())),
        None => Err(format!("{} expects a port or \"ip:port\"", what)),
    }
}

/// `host` (an IP or a name) and `port` as a socket address.
fn socket_addr(host: &str, port: u16) -> Result<SocketAddr, String> {
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(SocketAddr::new(ip, port));
    }
    use std::net::ToSocketAddrs;
    (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .ok_or_else(|| format!("serve: invalid host '{}'", host))
}

/// The handler (Fogu function) of a server.
pub fn handler_of(server: u64) -> Option<Value> {
    SERVER_HANDLERS.with(|h| h.borrow().get(&server).cloned())
}

/// Converts a response `Value` into a `PlainResponse` and sends it.
pub fn send_response(resp: Value, tx: Reply) {
    let _ = tx.send(plain_of(resp));
}

/// The first header of a response that cannot go on the wire (a name that is not a
/// token, a value with a line break or a control character), described.
fn bad_header(headers: &HashMap<String, String>) -> Option<String> {
    let mut names: Vec<&String> = headers.keys().collect();
    names.sort();
    for k in names {
        if hyper::header::HeaderName::from_bytes(k.as_bytes()).is_err() {
            return Some(format!("the response header name {:?} is not valid", k));
        }
        // several Set-Cookie lines travel in one value (`cookies::lines` splits them)
        for line in crate::native::cookies::lines(k, &headers[k]) {
            if hyper::header::HeaderValue::from_str(line).is_err() {
                return Some(format!("the value of the response header '{}' is not valid (a line break or a control character)", k));
            }
        }
    }
    None
}

/// Can every header go on the wire as it is? One pass, no allocation: what the
/// fast path of a server asks before writing; a no sends the response through
/// [`plain_of`], which answers 500 and says why.
pub fn headers_sendable(headers: &HashMap<String, String>) -> bool {
    let token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    headers.iter().all(|(k, v)| {
        !k.is_empty() && k.bytes().all(token)
            // a value: visible characters, spaces and tabs (a Set-Cookie value may hold
            // several lines, which `bad_header` splits and checks one by one)
            && (v.bytes().all(|b| b == b'\t' || (b >= 0x20 && b != 0x7f)) || (k == "set-cookie" && bad_header(headers).is_none()))
    })
}

/// What the server sends for a response `Value`. A response with a header that
/// cannot be sent is a 500 (and a line on stderr), never an empty 200.
pub fn plain_of(resp: Value) -> PlainResponse {
    let p = plain_of_unchecked(resp);
    match bad_header(&p.headers) {
        Some(msg) => {
            eprintln!("[http] {}: answered 500", msg);
            PlainResponse::text(500, "internal error")
        }
        None => p,
    }
}

fn plain_of_unchecked(resp: Value) -> PlainResponse {
    match resp {
        Value::Object(o) => {
            if let Some(p) = crate::native::web::take_special(&o) {
                return p;
            }
            let status = match o.get("status") {
                Some(Value::Int(n)) => n,
                _ => 200,
            };
            let body = match o.get("body") {
                Some(Value::Str(s)) => s.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            let headers = match o.get("headers") {
                Some(Value::Map(m)) => m
                    .borrow()
                    .iter()
                    .filter_map(|(k, v)| match v {
                        Value::Str(s) => Some((k.to_string(), s.to_string())),
                        Value::List(_) => Some((k.to_string(), header_text(v))),
                        _ => None,
                    })
                    .collect(),
                _ => HashMap::new(),
            };
            PlainResponse { status, headers, body, file: None, stream: None, upgrade: None, serve_static: false }
        }
        _ => PlainResponse::text(500, "invalid response"),
    }
}

/// A binary answer (`http.bytes`, `web.bytes`, or a buffer a handler returns):
/// the text responses keep their body as a string.
pub struct BytesResponse {
    pub status: i64,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl BytesResponse {
    /// A buffer as `application/octet-stream`.
    pub fn octets(v: &Value) -> Value {
        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "application/octet-stream".to_string());
        let body = crate::native::util::bytes_of(v, "response").unwrap_or_default();
        NativeObjectRef::new(BytesResponse { status: 200, headers, body }).to_value()
    }
}

impl FoguObject for BytesResponse {
    fn name(&self) -> &str {
        "BytesResponse"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(self.status)),
            "body" => Some(Value::buffer(self.body.clone())),
            "headers" => Some(Value::Map(Rc::new(RefCell::new(self.headers.iter().map(|(k, v)| (k.as_str().into(), Value::Str(v.clone().into()))).collect())))),
            _ => None,
        }
    }

    fn call(&mut self, method: &str, _args: &[Value]) -> Result<Value, String> {
        Err(format!("method '{}' does not exist on BytesResponse", method))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// `bytes(body, { status, headers, type })`: a buffer (or a list of byte ints, or text) as is.
pub(crate) fn bytes_response(args: &[Value]) -> Result<Value, String> {
    let body = crate::native::util::bytes_of(&args[0], "bytes")?;
    let ctype = match args.get(1) {
        Some(Value::Map(m)) => m.borrow().get("type").map(|v| v.to_display_string()),
        _ => None,
    };
    let (status, headers) = response_opts(ctype.as_deref().unwrap_or("application/octet-stream"), args)?;
    Ok(NativeObjectRef::new(BytesResponse { status, headers, body }).to_value())
}

pub(crate) fn cookie_fn(a: &[Value]) -> Result<Value, String> {
    crate::native::util::max_args(a, 3, "cookie")?;
    let name = crate::native::util::str_arg(a, 0, "cookie")?;
    let value = a[1].to_display_string();
    crate::native::cookies::set_cookie(&name, &value, a.get(2), "cookie").map(|s| Value::Str(s.into()))
}

/// A header value: a list (several `Set-Cookie`) is one line per item.
pub(crate) fn header_text(v: &Value) -> String {
    match v {
        Value::List(l) => l.borrow().iter().map(|x| x.to_display_string()).collect::<Vec<_>>().join("\n"),
        v => v.to_display_string(),
    }
}

/// Native function with 1 required argument and 1 optional one (options).
pub(crate) fn nfn_opts(name: &str, f: fn(&[Value]) -> Result<Value, String>) -> Value {
    Value::NativeFn(Rc::new(NativeFnValue {
        name: name.to_string(),
        arity: 1,
        variadic: true,
        func: f,
        intercept: Default::default(),
        typed: None,
    }))
}

/// Reads `(body, options?)` of `text/json/html`: returns the status and the
/// headers (`content_type` + those in `options.headers`). Options: `{ status, headers }`.
pub(crate) fn response_opts(content_type: &str, args: &[Value]) -> Result<(i64, HashMap<String, String>), String> {
    if args.len() > 2 {
        return Err(format!("expects (body, options?), got {} arguments", args.len()));
    }
    let mut status: i64 = 200;
    let mut headers: HashMap<String, String> = HashMap::new();
    headers.insert("content-type".into(), content_type.into());
    match args.get(1) {
        None | Some(Value::Nil) => {}
        Some(Value::Map(m)) => {
            let m = m.borrow();
            match m.get("status") {
                None | Some(Value::Nil) => {}
                Some(Value::Int(n)) if (100..=599).contains(n) => status = *n,
                Some(other) => {
                    return Err(format!(
                        "status must be an int between 100 and 599, got '{}'",
                        other.to_display_string()
                    ))
                }
            }
            match m.get("headers") {
                None | Some(Value::Nil) => {}
                Some(Value::Map(h)) => {
                    for (k, v) in h.borrow().iter() {
                        headers.insert(k.to_lowercase(), header_text(v));
                    }
                }
                Some(other) => return Err(format!("headers must be a map, got '{}'", other.type_name())),
            }
        }
        Some(other) => {
            return Err(format!("response options must be a map {{status, headers}}, got '{}'", other.type_name()))
        }
    }
    Ok((status, headers))
}

/// `text(buffer)` / `html(buffer)`: the bytes are the text, sent as they are.
pub(crate) fn buffer_response(content_type: &str, args: &[Value]) -> Result<Value, String> {
    let body = crate::native::util::bytes_of(&args[0], "text")?;
    let (status, headers) = response_opts(content_type, args)?;
    Ok(NativeObjectRef::new(BytesResponse { status, headers, body }).to_value())
}

fn response(body: String, content_type: &str, args: &[Value]) -> Result<Value, String> {
    let (status, headers) = response_opts(content_type, args)?;
    Ok(NativeObjectRef::new(ResponseValue { status, headers, body }).to_value())
}

// ================= MODULE =================

pub fn build() -> ModuleValue {
    let mut exports = HashMap::new();

    // bytes(buffer, { status, headers, type }) — a binary answer
    exports.insert("bytes".into(), nfn_opts("bytes", bytes_response));
    // cookie(name, value, { path, domain, maxAge, secure, httpOnly, sameSite, secret }) → Set-Cookie text
    exports.insert("cookie".into(), crate::native::util::nfn_var("cookie", 2, cookie_fn));
    // text/json/html(body, options?) — options: { status: 404, headers: {...} }
    exports.insert(
        "text".into(),
        nfn_opts("text", |args| {
            let body = match &args[0] {
                Value::Str(s) => s.clone(),
                Value::Buffer(_) => return buffer_response("text/plain; charset=utf-8", args),
                other => other.to_display_string().into(),
            };
            response(body.into_string(), "text/plain; charset=utf-8", args)
        }),
    );
    exports.insert(
        "json".into(),
        nfn_opts("json", |args| {
            let body = crate::native::json::stringify_value(&args[0]);
            response(body, "application/json", args)
        }),
    );
    exports.insert(
        "html".into(),
        nfn_opts("html", |args| {
            let body = match &args[0] {
                Value::Str(s) => s.clone(),
                other => return Err(format!("html expects str, got '{}'", other.type_name())),
            };
            response(body.into_string(), "text/html; charset=utf-8", args)
        }),
    );
    // the client (http_client.rs): get/delete/head(url, opts?) · post/put/patch(url, body?, opts?)
    use crate::native::http_client as hc;
    exports.insert("get".into(), crate::native::util::nfn_var("get", 1, |a| hc::no_body("GET", a)));
    exports.insert("delete".into(), crate::native::util::nfn_var("delete", 1, |a| hc::no_body("DELETE", a)));
    exports.insert("head".into(), crate::native::util::nfn_var("head", 1, |a| hc::no_body("HEAD", a)));
    exports.insert("post".into(), crate::native::util::nfn_var("post", 1, |a| hc::with_body("POST", a)));
    exports.insert("put".into(), crate::native::util::nfn_var("put", 1, |a| hc::with_body("PUT", a)));
    exports.insert("patch".into(), crate::native::util::nfn_var("patch", 1, |a| hc::with_body("PATCH", a)));
    exports.insert("request".into(), crate::native::util::nfn_var("request", 1, hc::request));
    exports.insert("download".into(), crate::native::util::nfn_var("download", 2, hc::download));
    exports.insert("stream".into(), crate::native::util::nfn_var("stream", 1, hc::stream));
    exports.insert("file".into(), crate::native::util::nfn_var("file", 1, hc::file));
    // client({ baseUrl, cookies, headers, bearer, … }) → a session with a cookie jar
    exports.insert("client".into(), crate::native::util::nfn_var("client", 0, hc::session));
    exports.insert(
        "serve".into(),
        // serve(8080 | "ip:port", handler, { tls: { cert, key }, quiet, maxBody }?)
        // serve({ port, routes, fetch, websocket, error, development, … }) (serve.rs)
        crate::native::util::nfn_var("serve", 1, |args| {
            if let [options @ Value::Map(_)] = args {
                return crate::native::serve::serve(options);
            }
            crate::native::util::max_args(args, 3, "serve")?;
            if args.len() < 2 {
                return Err("serve expects (port, handler) or a map: serve({ port, routes, fetch, websocket })".into());
            }
            let mut opts = ServerOptions::default();
            match args.get(2) {
                None | Some(Value::Nil) => {}
                Some(Value::Map(o)) => {
                    let o = o.borrow();
                    let mut keys: Vec<&Str> = o.keys().collect();
                    keys.sort();
                    for k in keys {
                        let v = &o[k];
                        if matches!(v, Value::Nil) {
                            continue;
                        }
                        if !opts.set(k, v, "serve")? {
                            return Err(format!("serve: unknown option '{}' ({})", k, SERVER_OPTIONS));
                        }
                    }
                }
                Some(other) => return Err(format!("serve: options must be a map, got '{}'", other.type_name())),
            }
            let (host, port) = listen_addr(args.first(), &opts.host, "serve")?;
            opts.host = host;
            start_server(port, args[1].clone(), opts)
        }),
    );
    ModuleValue {
        name: "fogu:http".into(),
        exports: RefCell::new(exports),
    }
}

/// Is an HTTP server running in this program (its requests are served by calls)?
pub fn serving() -> bool {
    SERVER_HANDLERS.with(|h| !h.borrow().is_empty())
}

// ================= SERVER =================

type Body = BoxBody<Bytes, Infallible>;

/// What closes a server: set by `server.close()` (or `app.close()`), read by its
/// accept loop, on whatever thread that runs.
pub struct Closer {
    closed: std::sync::atomic::AtomicBool,
    /// true once closed: the accept loop and every connection of a server on the
    /// I/O threads watch it
    signal: tokio::sync::watch::Sender<bool>,
    /// the listening socket of a server served on the interpreter thread (-1 otherwise):
    /// shut down to wake its accept loop
    #[allow(dead_code)]
    fd: std::sync::atomic::AtomicI64,
}

impl Closer {
    fn new() -> std::sync::Arc<Closer> {
        std::sync::Arc::new(Closer { closed: Default::default(), signal: tokio::sync::watch::Sender::new(false), fd: std::sync::atomic::AtomicI64::new(-1) })
    }
    /// Resolves once the server is closed.
    async fn closed(&self) {
        let mut rx = self.signal.subscribe();
        let _ = rx.wait_for(|c| *c).await;
    }
    pub fn is_closed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(target_os = "linux")]
    pub fn set_fd(&self, fd: i32) {
        self.fd.store(fd as i64, std::sync::atomic::Ordering::SeqCst);
    }
    /// Stops accepting connections; the requests already received are answered.
    fn close(&self) -> bool {
        if self.closed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        // (watched state: a loop or a connection not waiting yet sees it when it does)
        self.signal.send_replace(true);
        #[cfg(target_os = "linux")]
        {
            let fd = self.fd.load(std::sync::atomic::Ordering::SeqCst);
            if fd >= 0 {
                unsafe extern "C" {
                    fn shutdown(fd: std::ffi::c_int, how: std::ffi::c_int) -> std::ffi::c_int;
                }
                const SHUT_RD: std::ffi::c_int = 0;
                // SAFETY: the listener is still open (its accept loop closes it after
                // seeing the flag); shutting down a listening socket wakes its accept
                unsafe { shutdown(fd as std::ffi::c_int, SHUT_RD) };
            }
        }
        crate::runtime::sched::wake();
        true
    }
}

/// Servers whose accept loop still runs (any thread): while there is one, the
/// request pump keeps the program alive.
static LIVE_SERVERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// An accept loop ended (its server was closed).
pub fn server_ended() {
    LIVE_SERVERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    crate::runtime::sched::wake();
}

/// What `http.serve` and `app.listen` return: `server.close()`, `server.port`.
pub struct ServerValue {
    closer: std::sync::Arc<Closer>,
    addr: SocketAddr,
    /// `serve({ websocket })`
    sockets: Option<Rc<Sockets>>,
}

pub(crate) fn set_sockets(server: &NativeObjectRef, sockets: Option<Rc<Sockets>>) {
    let inner = server.inner();
    if let Some(s) = inner.borrow_mut().as_any_mut().downcast_mut::<ServerValue>() {
        s.sockets = sockets;
    }
}

impl FoguObject for ServerValue {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn name(&self) -> &str {
        "Server"
    }
    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "port" => Some(Value::Int(self.addr.port() as i64)),
            "address" => Some(Value::str(self.addr.to_string())),
            "closed" => Some(Value::Bool(self.closer.is_closed())),
            _ => None,
        }
    }
    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            // close(): no new connections from now on; requests in progress finish.
            // The program ends when nothing else keeps it running.
            "close" => {
                crate::native::util::max_args(args, 0, "close")?;
                if self.closer.close() {
                    // a server served on this thread: its idle connections end now
                    #[cfg(target_os = "linux")]
                    crate::native::http_direct::close_idle(&self.closer);
                }
                Ok(Value::Nil)
            }
            // upgrade(req, { data }) → whether the request becomes a WebSocket: return after it
            "upgrade" => {
                crate::native::util::max_args(args, 2, "upgrade")?;
                let sockets = self.sockets.clone().ok_or("upgrade: this server has no websocket callbacks (serve({ websocket: { … } }))")?;
                let data = match args.get(1) {
                    None | Some(Value::Nil) => Value::Nil,
                    Some(Value::Map(m)) => {
                        let m = m.borrow();
                        if let Some(k) = m.keys().find(|k| k.as_str() != "data") {
                            return Err(format!("upgrade: unknown option '{}' (data)", k));
                        }
                        m.get("data").cloned().unwrap_or(Value::Nil)
                    }
                    Some(other) => return Err(format!("upgrade: options must be a map, got '{}'", other.type_name())),
                };
                let accepted = match args.first() {
                    Some(Value::Object(req)) => with_request(req, |r| {
                        if r.upgrade {
                            r.upgraded = Some((data, sockets));
                        }
                        r.upgrade
                    }),
                    _ => None,
                };
                accepted.map(Value::Bool).ok_or_else(|| "upgrade(req, { data }) expects the request".into())
            }
            // publish(topic, data) → to how many · subscriberCount(topic)
            "publish" => {
                crate::native::util::max_args(args, 2, "publish")?;
                let topic = crate::native::util::str_arg(args, 0, "publish")?;
                Ok(Value::Int(self.sockets.as_ref().map_or(0, |s| s.publish(&topic, args.get(1).unwrap_or(&Value::Nil), None))))
            }
            "subscriberCount" => {
                crate::native::util::max_args(args, 1, "subscriberCount")?;
                let topic = crate::native::util::str_arg(args, 0, "subscriberCount")?;
                Ok(Value::Int(self.sockets.as_ref().map_or(0, |s| s.subscribers(&topic))))
            }
            other => Err(format!("Server has no method '{}'", other)),
        }
    }
    fn methods(&self) -> Vec<&'static str> {
        vec!["close", "upgrade", "publish", "subscriberCount"]
    }
}

fn start_server(port: u16, handler: Value, opts: ServerOptions) -> Result<Value, String> {
    match &handler {
        Value::Fn(_) | Value::NativeFn(_) | Value::BoundMethod(_) => {}
        other => return Err(format!("serve: handler must be a function, got '{}'", other.type_name())),
    }
    // bind here, so a busy port is reported to the program
    let addr = socket_addr(&opts.host, port)?;
    let std_listener = if opts.reuse_port {
        // one listener per worker on the same port: the kernel spreads the connections
        #[cfg(unix)]
        {
            let _runtime = crate::native::rt::tokio().enter();
            let bind = || -> std::io::Result<std::net::TcpListener> {
                let sock = if addr.is_ipv4() { tokio::net::TcpSocket::new_v4()? } else { tokio::net::TcpSocket::new_v6()? };
                sock.set_reuseaddr(true)?;
                sock.set_reuseport(true)?;
                sock.bind(addr)?;
                sock.listen(1024)?.into_std()
            };
            bind().map_err(|e| io_err!("http: cannot listen on {}: {}", addr, e))?
        }
        #[cfg(not(unix))]
        return Err(io_err!("http: reusePort is not available on this system"));
    } else {
        std::net::TcpListener::bind(addr).map_err(|e| io_err!("http: cannot listen on {}: {}", addr, e))?
    };
    std_listener.set_nonblocking(true).map_err(|e| io_err!("http: {}", e))?;
    // the port really bound (port 0 picks one)
    let addr = std_listener.local_addr().unwrap_or(addr);
    let closer = Closer::new();
    let handle = NativeObjectRef::new(ServerValue { closer: std::sync::Arc::clone(&closer), addr, sockets: None }).to_value();
    LIVE_SERVERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);

    let server = NEXT_SERVER.with(|n| n.replace(n.get() + 1));
    SERVER_HANDLERS.with(|h| h.borrow_mut().insert(server, handler));
    // plain HTTP on Linux is served by the interpreter thread itself, on its
    // reactor (see `http_direct`): no other thread touches a request
    #[cfg(target_os = "linux")]
    if crate::native::http_direct::eligible(&opts) {
        if !opts.quiet {
            println!("[http] server listening on http://{}", addr);
        }
        {
            use std::os::fd::AsRawFd;
            closer.set_fd(std_listener.as_raw_fd());
        }
        crate::native::http_direct::queue(server, std_listener, opts, closer);
        // the interpreter's next call notices the flag and starts the server's task
        let waiting: Waiting = WAITING.with(|w| std::sync::Arc::clone(w.borrow_mut().get_or_insert_with(Default::default)));
        waiting.store(true, std::sync::atomic::Ordering::SeqCst);
        return Ok(handle);
    }
    // the first server creates this thread's queue; the next ones share it
    let tx_to_main = SERVER_TX.with(|t| {
        t.borrow_mut()
            .get_or_insert_with(|| {
                let (tx, rx) = std_mpsc::channel::<ServerToMain>();
                SERVER_RX.with(|r| *r.borrow_mut() = Some(rx));
                tx
            })
            .clone()
    });
    // the interpreter's next call notices the flag and starts the pump task
    let waiting: Waiting = WAITING.with(|w| std::sync::Arc::clone(w.borrow_mut().get_or_insert_with(Default::default)));
    waiting.store(true, std::sync::atomic::Ordering::SeqCst);

    // the server runs on the shared I/O runtime
    {
        crate::native::rt::tokio().spawn(async move {
            let listener = match TcpListener::from_std(std_listener) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("http.serve: {}", e);
                    return;
                }
            };
            if !opts.quiet {
                println!("[http] server listening on {}://{}", if opts.tls.is_some() { "https" } else { "http" }, addr);
            }
            let tls = opts.tls.clone().map(tokio_rustls::TlsAcceptor::from);
            let opts = std::sync::Arc::new(opts);
            loop {
                let accepted = tokio::select! {
                    biased;
                    _ = closer.closed() => break,
                    a = listener.accept() => a,
                };
                let (stream, remote) = match accepted {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("http.serve: accept: {}", e);
                        continue;
                    }
                };
                let tx = tx_to_main.clone();
                let opts = std::sync::Arc::clone(&opts);
                let tls = tls.clone();
                let closer = std::sync::Arc::clone(&closer);
                let waiting = std::sync::Arc::clone(&waiting);
                tokio::spawn(async move {
                    // slow clients (slowloris) cannot hold a connection: the
                    // headers of each request must arrive within headerTimeout
                    // (which also closes idle keep-alive connections), and
                    // they are limited to maxHeaderBytes (431)
                    let mut builder = http1::Builder::new();
                    builder.timer(hyper_util::rt::TokioTimer::new()).header_read_timeout(opts.header_timeout).max_buf_size(opts.max_header);
                    let waiting = std::sync::Arc::clone(&waiting);
                    let opts_h2 = std::sync::Arc::clone(&opts);
                    let service = service_fn(move |req| handle_request(req, server, tx.clone(), std::sync::Arc::clone(&opts), remote, std::sync::Arc::clone(&waiting)));
                    // a closed server: the request in progress is answered, then the
                    // connection ends (an idle one ends at once)
                    macro_rules! serve {
                        ($io:expr) => {{
                            let conn = builder.serve_connection($io, service).with_upgrades();
                            tokio::pin!(conn);
                            tokio::select! {
                                r = conn.as_mut() => r,
                                _ = closer.closed() => {
                                    conn.as_mut().graceful_shutdown();
                                    conn.await
                                }
                            }
                        }};
                    }
                    match tls {
                        // HTTPS: the handshake first (a client that stalls is dropped after 10s)
                        Some(acceptor) => {
                            let Ok(Ok(s)) = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream)).await else { return };
                            // ALPN chose HTTP/2: hyper's HTTP/2 connection, which
                            // sends a GOAWAY when the server closes
                            if s.get_ref().1.alpn_protocol() == Some(b"h2") {
                                let mut h2 = hyper::server::conn::http2::Builder::new(hyper_util::rt::TokioExecutor::new());
                                h2.timer(hyper_util::rt::TokioTimer::new())
                                    .max_header_list_size(opts_h2.max_header as u32)
                                    .keep_alive_interval(Some(Duration::from_secs(30)))
                                    .keep_alive_timeout(Duration::from_secs(20));
                                let conn = h2.serve_connection(TokioIo::new(s), service);
                                tokio::pin!(conn);
                                tokio::select! {
                                    _ = conn.as_mut() => {}
                                    _ = closer.closed() => {
                                        conn.as_mut().graceful_shutdown();
                                        let _ = conn.await;
                                    }
                                }
                                return;
                            }
                            let _ = serve!(TokioIo::new(s));
                        }
                        // plain: the socket comes back when hyper is done with it, so a connection
                        // hyper ended on an error (431, 400, a timeout) is closed without a reset
                        None => {
                            let back = std::sync::Arc::new(std::sync::Mutex::new(None));
                            let kept = Kept { s: Some(stream), back: std::sync::Arc::clone(&back) };
                            let failed = serve!(TokioIo::new(kept)).is_err();
                            let stream = back.lock().ok().and_then(|mut b| b.take());
                            if let (true, Some(s)) = (failed, stream) {
                                linger(s).await;
                            }
                        }
                    }
                });
            }
            // closed: the listener goes with this task, and the port is free
            drop(listener);
            server_ended();
        });
    }
    Ok(handle)
}

/// A connection's socket as hyper holds it: dropped, it goes back to `back` instead of closing,
/// so the server can close it properly (`linger`). An upgraded connection (a WebSocket) drops it
/// later, when nobody holds `back` any more, and the socket closes then. Costs a move.
struct Kept {
    s: Option<tokio::net::TcpStream>,
    back: std::sync::Arc<std::sync::Mutex<Option<tokio::net::TcpStream>>>,
}

impl Kept {
    fn io(&mut self) -> std::pin::Pin<&mut tokio::net::TcpStream> {
        std::pin::Pin::new(self.s.as_mut().expect("Kept: socket in use"))
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let (Some(s), Ok(mut back)) = (self.s.take(), self.back.lock()) {
            *back = Some(s);
        }
    }
}

impl tokio::io::AsyncRead for Kept {
    fn poll_read(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &mut tokio::io::ReadBuf<'_>) -> std::task::Poll<std::io::Result<()>> {
        self.io().poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for Kept {
    fn poll_write(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<std::io::Result<usize>> {
        self.io().poll_write(cx, buf)
    }
    fn poll_write_vectored(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>, bufs: &[std::io::IoSlice<'_>]) -> std::task::Poll<std::io::Result<usize>> {
        self.io().poll_write_vectored(cx, bufs)
    }
    fn is_write_vectored(&self) -> bool {
        self.s.as_ref().is_some_and(|s| s.is_write_vectored())
    }
    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        self.io().poll_flush(cx)
    }
    fn poll_shutdown(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        self.io().poll_shutdown(cx)
    }
}

/// Closes a connection that may still hold unread request bytes (a 431 for headers that are too
/// large, a 400) the way nginx and Go do: the answer is followed by a FIN, then what the client
/// still sends is read and dropped, for at most a second and a megabyte. Closing at once would
/// make the kernel answer the unread bytes with a reset, and the client could lose the answer.
async fn linger(mut s: tokio::net::TcpStream) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let _ = s.shutdown().await;
    let mut buf = [0u8; 8192];
    let mut left: usize = 1 << 20;
    let _ = tokio::time::timeout(Duration::from_secs(1), async {
        while left > 0 {
            match s.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => left = left.saturating_sub(n),
            }
        }
    })
    .await;
}

fn full(b: impl Into<Bytes>) -> Body {
    Full::new(b.into()).boxed()
}

/// The canonical form of a request path, computed once before anything
/// (static files, Socket.IO, middlewares, the router, the handler) looks at
/// it, so they all decide on the same resource:
///
/// - percent escapes are decoded exactly once (`%252F` becomes the literal
///   text `%2F`, never `/`); `+` stays `+` (it means a space only in queries);
/// - an escaped `/` or `\` (`%2F`, `%5C`, any case), a raw `\`, a NUL or
///   another control character, an invalid escape and bytes that are not
///   UTF-8 once decoded make the request invalid (400): a segment can never
///   smuggle a separator;
/// - repeated slashes collapse, `.` segments go away and `..` removes the
///   previous segment (also when written `%2e%2e`); a `..` that would climb
///   above the root makes the request invalid;
/// - the result starts with `/` and keeps a trailing `/` if the request had one.
pub fn canonical_path(raw: &str) -> Result<String, &'static str> {
    let b = raw.as_bytes();
    // fast path: nothing to decode or collapse
    let plain = b.first() == Some(&b'/')
        && !b.iter().any(|&c| c == b'%' || c == b'\\' || c < 0x20 || c == 0x7f)
        && !raw.contains("//")
        && !raw.split('/').any(|s| s == "." || s == "..");
    if plain {
        return Ok(raw.to_string());
    }
    let mut decoded: Vec<u8> = Vec::with_capacity(b.len() + 1);
    if b.first() != Some(&b'/') {
        decoded.push(b'/');
    }
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'%' {
            let (Some(h), Some(l)) = (b.get(i + 1).and_then(|&x| hex(x)), b.get(i + 2).and_then(|&x| hex(x))) else {
                return Err("invalid percent escape in the path");
            };
            let v = h * 16 + l;
            if v == b'/' || v == b'\\' {
                return Err("encoded '/' or '\\' in the path");
            }
            if v < 0x20 || v == 0x7f {
                return Err("control character in the path");
            }
            decoded.push(v);
            i += 3;
            continue;
        }
        if c == b'\\' {
            return Err("'\\' in the path");
        }
        if c < 0x20 || c == 0x7f {
            return Err("control character in the path");
        }
        decoded.push(c);
        i += 1;
    }
    let text = String::from_utf8(decoded).map_err(|_| "the path is not UTF-8")?;
    let mut out: Vec<&str> = Vec::new();
    for seg in text.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.pop().is_none() {
                    return Err("the path climbs above the root");
                }
            }
            s => out.push(s),
        }
    }
    let mut path = String::with_capacity(text.len());
    for s in &out {
        path.push('/');
        path.push_str(s);
    }
    let trailing = text.ends_with('/') || text.ends_with("/.") || text.ends_with("/..");
    if path.is_empty() || trailing {
        path.push('/');
    }
    Ok(path)
}

/// A request body: in memory, or — past `bodyToDisk` — in a temporary file
/// written as the frames arrive. Errors are HTTP statuses.
async fn read_body(body: Incoming, opts: &ServerOptions) -> Result<(Vec<u8>, Option<std::sync::Arc<Spool>>), u16> {
    let Some(threshold) = opts.body_to_disk else {
        return match Limited::new(body, opts.max_body).collect().await {
            Ok(c) => Ok((c.to_bytes().to_vec(), None)),
            Err(_) => Err(413),
        };
    };
    use tokio::io::AsyncWriteExt;
    let mut body = body;
    let mut mem: Vec<u8> = Vec::new();
    let mut file: Option<(tokio::fs::File, Spool)> = None;
    let mut total: u64 = 0;
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.map_err(|_| 400u16)?.into_data() else { continue };
        total += data.len() as u64;
        if total > opts.body_limit() {
            return Err(413);
        }
        match &mut file {
            Some((f, _)) => f.write_all(&data).await.map_err(|_| 500u16)?,
            None => {
                mem.extend_from_slice(&data);
                if mem.len() > threshold {
                    let (f, path) = spool_file(opts.body_dir.as_deref()).map_err(|_| 500u16)?;
                    let spool = Spool { path: std::sync::Mutex::new(path), len: 0, kept: Default::default() };
                    let mut f = tokio::fs::File::from_std(f);
                    f.write_all(&mem).await.map_err(|_| 500u16)?;
                    mem = Vec::new();
                    file = Some((f, spool));
                }
            }
        }
    }
    match file {
        Some((mut f, mut spool)) => {
            f.flush().await.map_err(|_| 500u16)?;
            spool.len = total;
            Ok((Vec::new(), Some(std::sync::Arc::new(spool))))
        }
        None => Ok((mem, None)),
    }
}

async fn handle_request(
    mut req: HyperRequest<Incoming>,
    server: u64,
    tx: std_mpsc::Sender<ServerToMain>,
    opts: std::sync::Arc<ServerOptions>,
    remote: SocketAddr,
    waiting: Waiting,
) -> Result<HyperResponse<Body>, Infallible> {
    let method = req.method().to_string();
    // one canonical path for everything below (see `canonical_path`)
    let path = match canonical_path(req.uri().path()) {
        Ok(p) => p,
        Err(why) => return Ok(plain_response(PlainResponse::text(400, &format!("bad request: {}", why))).await),
    };
    // Socket.IO (polling and the WebSocket upgrade) never reaches the program
    if let Some(sio) = &opts.socketio {
        if path == sio.path || path.starts_with(&format!("{}/", sio.path)) {
            return Ok(crate::native::socketio::serve_http(sio, req).await);
        }
    }
    let query = req.uri().query().map(|q| q.to_string());
    let mut headers: HashMap<String, String> = HashMap::with_capacity(req.headers().len());
    // values with bytes >= 0x80 are decoded as UTF-8 (lossy), as the client does;
    // a name sent twice keeps both values
    for (n, v) in req.headers().iter() {
        let v = v.to_str().map(str::to_string).unwrap_or_else(|_| String::from_utf8_lossy(v.as_bytes()).into_owned());
        crate::native::util::add_request_header(&mut headers, n.to_string(), v);
    }
    // HTTP/2 carries the host as the :authority pseudo-header, in the URI
    let http2 = req.version() == hyper::Version::HTTP_2;
    if http2 && !headers.contains_key("host") {
        if let Some(a) = req.uri().authority() {
            headers.insert("host".into(), a.as_str().to_string());
        }
    }
    let upgrade = headers.get("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket"));

    // static files never reach the program, unless a middleware guards them
    let mut static_guard = false;
    if !upgrade && (method == "GET" || method == "HEAD") && !opts.statics.is_empty() {
        let guarded = {
            let g = opts.guards.read().unwrap_or_else(|e| e.into_inner());
            !g.is_empty() && g.iter().any(|p| under_prefix(p, &path))
        };
        if !guarded {
            if let Some(r) = serve_static(&opts.statics, &path, &headers, method == "HEAD", false).await {
                return Ok(r);
            }
        } else {
            static_guard = opts.statics.iter().any(|m| resolve_static(m, &path).is_some());
        }
    }

    let on_upgrade = if upgrade { Some(hyper::upgrade::on(&mut req)) } else { None };
    let (body, spool) = match tokio::time::timeout(opts.read_timeout, read_body(req.into_body(), &opts)).await {
        Ok(Ok(b)) => b,
        Ok(Err(code)) => {
            let msg = match code {
                413 => "request body too large",
                500 => "cannot store the request body",
                _ => "bad request",
            };
            return Ok(plain_response(PlainResponse::text(code as i64, msg)).await);
        }
        Err(_) => return Ok(plain_response(PlainResponse::text(408, "request timeout")).await),
    };
    // what the answer may still need of the request: the headers for a static
    // file or a WebSocket accept — kept only when the server has static
    // mounts or the request asks for an upgrade (not one copy per request)
    let accepts_html = method == "GET" && headers.get("accept").is_some_and(|a| a.contains("text/html"));
    // (a file answer may be asked for in part)
    let range = headers.get("range").map(|r| (r.clone(), headers.get("if-range").cloned()));
    let kept = if upgrade || !opts.statics.is_empty() { headers.clone() } else { HashMap::new() };
    let plain = PlainRequest {
        method: method.clone(),
        path: path.clone(),
        query,
        headers,
        body,
        spool,
        upgrade,
        remote: remote.to_string(),
        static_guard,
        http2,
    };
    let (reply_tx, reply_rx) = tokio::sync::oneshot::channel::<PlainResponse>();
    if tx.send(ServerToMain { server, req: plain, reply: reply_tx }).is_err() {
        return Ok(plain_response(PlainResponse::text(500, "server offline")).await);
    }
    // SeqCst on both sides: the flag is cleared *before* the queue is read, so
    // a request queued while it is read always leaves the flag set
    waiting.store(true, std::sync::atomic::Ordering::SeqCst);
    // a main thread idling in the scheduler (Fogu.signal.wait) serves it now
    crate::runtime::sched::wake();
    // the Fogu handler runs on the main thread; this task just awaits the reply
    let answer = async {
        match opts.handler_timeout {
            Some(t) => tokio::time::timeout(t, reply_rx).await.map_err(|_| ()),
            None => Ok(reply_rx.await),
        }
    };
    let resp = match answer.await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => PlainResponse::text(500, "internal error"),
        Err(_) => PlainResponse::text(504, "timeout"),
    };

    // a guarded static file the middlewares let through
    if resp.serve_static {
        if let Some(mut r) = serve_static(&opts.statics, &path, &kept, method == "HEAD", false).await {
            for (k, v) in &resp.headers {
                for line in crate::native::cookies::lines(k, v) {
                    if let (Ok(k), Ok(v)) = (hyper::header::HeaderName::from_bytes(k.as_bytes()), hyper::header::HeaderValue::from_str(line)) {
                        r.headers_mut().append(k, v);
                    }
                }
            }
            return Ok(r);
        }
        return Ok(plain_response(PlainResponse::text(404, "not found")).await);
    }

    // WebSocket: answer 101, then bridge the upgraded connection
    if let (Some(sock_tx), Some(on_upgrade)) = (resp.upgrade.as_ref().cloned(), on_upgrade) {
        if resp.status == 101 {
            let key = kept.get("sec-websocket-key").cloned().unwrap_or_default();
            let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
            let mut b = HyperResponse::builder()
                .status(StatusCode::SWITCHING_PROTOCOLS)
                .header("upgrade", "websocket")
                .header("connection", "Upgrade")
                .header("sec-websocket-accept", accept);
            if let Some(p) = resp.headers.get("sec-websocket-protocol") {
                b = b.header("sec-websocket-protocol", p.as_str());
            }
            // the upgraded connection itself goes to the WebSocket task (fogu:websocket)
            tokio::spawn(async move {
                // the socket (or the closed channel of a failed upgrade) is
                // visible before the waiting task is woken
                match on_upgrade.await {
                    Ok(upgraded) => {
                        let _ = sock_tx.send(Box::new(TokioIo::new(upgraded)));
                    }
                    Err(_) => drop(sock_tx),
                }
                crate::runtime::sched::wake();
            });
            return Ok(b.body(full(Bytes::new())).unwrap());
        }
    }

    // SPA fallback: an HTML page the program does not know
    if resp.status == 404 && accepts_html {
        if let Some(r) = serve_static(&opts.statics, &path, &kept, false, true).await {
            return Ok(r);
        }
    }
    if resp.file.is_some() {
        return Ok(file_response(resp, range.as_ref().map(|(r, i)| (r.as_str(), i.as_deref())), method == "HEAD").await);
    }
    Ok(plain_response(resp).await)
}

/// What of a file a request asks for (RFC 7233; several ranges at once are
/// answered with the whole file, which the RFC allows).
#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Slice {
    Whole,
    /// first and last byte
    Part(u64, u64),
    /// nothing of the file is in the range (416)
    Outside,
}

pub(crate) fn file_slice(range: Option<(&str, Option<&str>)>, len: u64, etag: &str, modified: &str) -> Slice {
    let Some((range, if_range)) = range else { return Slice::Whole };
    // `If-Range`: the range only counts for the version the client has
    if if_range.is_some_and(|v| v.trim() != etag && v.trim() != modified) {
        return Slice::Whole;
    }
    let Some(spec) = range.trim().strip_prefix("bytes=") else { return Slice::Whole };
    let Some((a, b)) = spec.trim().split_once('-') else { return Slice::Whole };
    let (a, b) = (a.trim(), b.trim());
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
    if a.is_empty() {
        // the last `b` bytes
        if !digits(b) {
            return Slice::Whole;
        }
        return match b.parse::<u64>() {
            Ok(0) => Slice::Outside,
            Ok(n) if len > 0 => Slice::Part(len.saturating_sub(n), len - 1),
            Ok(_) => Slice::Outside,
            Err(_) => Slice::Whole,
        };
    }
    if !digits(a) || !(b.is_empty() || digits(b)) {
        return Slice::Whole;
    }
    let Ok(first) = a.parse::<u64>() else { return Slice::Outside };
    if first >= len {
        return Slice::Outside;
    }
    let last = if b.is_empty() { len - 1 } else { b.parse::<u64>().unwrap_or(u64::MAX).min(len - 1) };
    if last < first {
        return Slice::Whole;
    }
    Slice::Part(first, last)
}

/// The validators of a file answer: (etag, last-modified).
pub(crate) fn file_validators(meta: &std::fs::Metadata) -> (String, String) {
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    (format!("\"{:x}-{:x}\"", meta.len(), mtime), httpdate(mtime))
}

/// The status, the headers a file answer adds and the bytes to send (first, count).
pub(crate) fn file_plan(status: i64, headers: &mut HashMap<String, String>, range: Option<(&str, Option<&str>)>, meta: &std::fs::Metadata) -> (i64, u64, u64) {
    let len = meta.len();
    // (an answer with a status of its own — an error page — is sent whole)
    if status != 200 {
        return (status, 0, len);
    }
    let (etag, modified) = file_validators(meta);
    let slice = file_slice(range, len, headers.get("etag").map_or(etag.as_str(), |e| e.as_str()), &modified);
    headers.entry("accept-ranges".into()).or_insert_with(|| "bytes".into());
    headers.entry("etag".into()).or_insert(etag);
    headers.entry("last-modified".into()).or_insert(modified);
    match slice {
        Slice::Whole => (200, 0, len),
        Slice::Part(a, b) => {
            headers.insert("content-range".into(), format!("bytes {}-{}/{}", a, b, len));
            (206, a, b - a + 1)
        }
        Slice::Outside => {
            headers.insert("content-range".into(), format!("bytes */{}", len));
            (416, 0, 0)
        }
    }
}

/// `web.file`: the file, or the part of it the request asks for, a chunk at a
/// time (64 KiB): a large file does not have to fit in memory.
async fn file_response(mut resp: PlainResponse, range: Option<(&str, Option<&str>)>, head: bool) -> HyperResponse<Body> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let not_found = || HyperResponse::builder().status(StatusCode::NOT_FOUND).header("content-type", "text/plain; charset=utf-8").body(full("file not found")).unwrap();
    let Some(path) = resp.file.take() else { return not_found() };
    let Ok(mut file) = tokio::fs::File::open(&path).await else { return not_found() };
    let Ok(meta) = file.metadata().await else { return not_found() };
    if meta.is_dir() {
        return not_found();
    }
    let (status, first, count) = file_plan(resp.status, &mut resp.headers, range, &meta);
    let mut builder = HyperResponse::builder().status(StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK));
    for (k, v) in &resp.headers {
        for line in crate::native::cookies::lines(k, v) {
            builder = builder.header(k.as_str(), line);
        }
    }
    if !resp.headers.contains_key("content-type") {
        builder = builder.header("content-type", mime_of(&path));
    }
    builder = builder.header("content-length", count);
    if head || count == 0 || (first > 0 && file.seek(std::io::SeekFrom::Start(first)).await.is_err()) {
        return builder.body(full(Bytes::new())).unwrap_or_else(|_| HyperResponse::new(full(Bytes::new())));
    }
    let chunks = futures_lite::stream::unfold((file, count), |(mut file, left)| async move {
        if left == 0 {
            return None;
        }
        let mut buf = vec![0u8; left.min(64 * 1024) as usize];
        match file.read(&mut buf).await {
            Ok(0) | Err(_) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, Infallible>(Frame::data(Bytes::from(buf))), (file, left - n as u64)))
            }
        }
    });
    builder.body(BodyExt::boxed(StreamBody::new(chunks))).unwrap_or_else(|_| HyperResponse::new(full(Bytes::new())))
}

async fn plain_response(resp: PlainResponse) -> HyperResponse<Body> {
    let code = StatusCode::from_u16(resp.status as u16).unwrap_or(StatusCode::OK);
    let mut builder = HyperResponse::builder().status(code);
    for (k, v) in &resp.headers {
        for line in crate::native::cookies::lines(k, v) {
            builder = builder.header(k.as_str(), line);
        }
    }
    let body = if let Some(path) = &resp.file {
        // (file answers go through `file_response`; this is the same file, whole)
        match tokio::fs::read(path).await {
            Ok(data) => {
                if !resp.headers.contains_key("content-type") {
                    builder = builder.header("content-type", mime_of(path));
                }
                full(data)
            }
            Err(_) => {
                return HyperResponse::builder()
                    .status(StatusCode::NOT_FOUND)
                    .header("content-type", "text/plain; charset=utf-8")
                    .body(full("file not found"))
                    .unwrap();
            }
        }
    } else if let Some(body) = resp.stream {
        let stream = futures_lite::stream::unfold(body.rx, |mut rx| async move {
            rx.recv().await.map(|b| (Ok::<_, Infallible>(Frame::data(b)), rx))
        });
        BodyExt::boxed(StreamBody::new(stream))
    } else {
        full(resp.body)
    };
    builder.body(body).unwrap_or_else(|_| HyperResponse::new(full(Bytes::new())))
}

// ================= STATIC FILES =================

pub fn mime_of(p: &Path) -> &'static str {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "txt" | "md" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

/// A file of a mount for a URL path (never outside the folder). `path` is
/// already canonical (`canonical_path`: decoded once, no `..`): it is not
/// decoded again.
fn resolve_static(m: &StaticMount, path: &str) -> Option<PathBuf> {
    let prefix = m.prefix.trim_end_matches('/');
    let rest = if prefix.is_empty() {
        path
    } else if path == prefix {
        "/"
    } else {
        path.strip_prefix(prefix).filter(|r| r.starts_with('/'))?
    };
    let mut out = m.dir.clone();
    for part in rest.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            p if p.starts_with('.') && !m.dotfiles => return None,
            p if p.contains('\\') || p.contains(':') => return None,
            p => out.push(p),
        }
    }
    if out.is_dir() {
        out.push(&m.index);
    }
    if !out.is_file() {
        return None;
    }
    // the name asked for is not always the file's real name: a Windows 8.3
    // short name (`ENV~1` for `.env`) or a symlink can reach a dotfile or
    // leave the folder, so the check is repeated on the real path
    if !m.dotfiles {
        let real = out.canonicalize().ok()?;
        let inside = real.strip_prefix(&m.dir).ok()?;
        if inside.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
            return None;
        }
    }
    Some(out)
}

async fn serve_static(mounts: &[StaticMount], path: &str, headers: &HashMap<String, String>, head: bool, spa_only: bool) -> Option<HyperResponse<Body>> {
    for m in mounts {
        let file = if spa_only {
            if !m.spa {
                continue;
            }
            let prefix = m.prefix.trim_end_matches('/');
            if !prefix.is_empty() && path != prefix && !path.starts_with(&format!("{}/", prefix)) {
                continue;
            }
            // a missing asset (with an extension) is a real 404
            let last = path.rsplit('/').next().unwrap_or("");
            if last.contains('.') {
                continue;
            }
            let index = m.dir.join(&m.index);
            if !index.is_file() {
                continue;
            }
            index
        } else {
            match resolve_static(m, path) {
                Some(f) => f,
                None => continue,
            }
        };
        let meta = tokio::fs::metadata(&file).await.ok()?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let etag = format!("\"{:x}-{:x}\"", meta.len(), mtime);
        let is_html = file.extension().is_some_and(|e| e == "html" || e == "htm");
        let cache = if is_html || m.max_age == 0 { "no-cache".to_string() } else { format!("public, max-age={}", m.max_age) };
        let base = HyperResponse::builder()
            .header("etag", etag.as_str())
            .header("cache-control", cache)
            .header("last-modified", httpdate(mtime))
            .header("x-content-type-options", "nosniff");
        if headers.get("if-none-match").is_some_and(|v| v.split(',').any(|t| t.trim() == etag)) {
            return Some(base.status(StatusCode::NOT_MODIFIED).body(full(Bytes::new())).unwrap());
        }
        let base = base.header("content-type", mime_of(&file)).header("accept-ranges", "bytes");
        let range = headers.get("range").map(|r| (r.as_str(), headers.get("if-range").map(String::as_str)));
        let (first, count) = match file_slice(range, meta.len(), &etag, &httpdate(mtime)) {
            Slice::Whole => (0, meta.len()),
            Slice::Part(a, b) => {
                let builder = base.status(StatusCode::PARTIAL_CONTENT).header("content-range", format!("bytes {}-{}/{}", a, b, meta.len())).header("content-length", b - a + 1);
                if head {
                    return Some(builder.body(full(Bytes::new())).unwrap());
                }
                use tokio::io::{AsyncReadExt, AsyncSeekExt};
                let mut f = tokio::fs::File::open(&file).await.ok()?;
                f.seek(std::io::SeekFrom::Start(a)).await.ok()?;
                let mut data = Vec::with_capacity((b - a + 1) as usize);
                f.take(b - a + 1).read_to_end(&mut data).await.ok()?;
                return Some(builder.body(full(data)).unwrap());
            }
            Slice::Outside => {
                return Some(base.status(StatusCode::RANGE_NOT_SATISFIABLE).header("content-range", format!("bytes */{}", meta.len())).header("content-length", 0).body(full(Bytes::new())).unwrap());
            }
        };
        let _ = first;
        let builder = base.status(StatusCode::OK).header("content-length", count);
        if head {
            return Some(builder.body(full(Bytes::new())).unwrap());
        }
        let data = tokio::fs::read(&file).await.ok()?;
        return Some(builder.body(full(data)).unwrap());
    }
    None
}

/// RFC 7231 date (`Tue, 15 Nov 1994 08:12:31 GMT`).
pub(crate) fn httpdate(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days.rem_euclid(7)) as usize];
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m - 1) as usize];
    format!("{}, {:02} {} {} {:02}:{:02}:{:02} GMT", weekday, d, month, y, rem / 3600, rem % 3600 / 60, rem % 60)
}

// ================= CLIENT =================

pub use crate::native::util::{blocking_client, error_chain};

/// The task that starts the handlers of queued requests (the first time a server of the
/// I/O threads is seen: the others need no pump). The scheduler runs it when the running
/// task waits or ends, so requests are served while the program waits in `time.delay` or
/// on a channel — and a handler never starts in the middle of another task's statement.
/// A running server is waiting for work, not deadlocked.
fn ensure_pump(it: &Interpreter, env: &Rc<RefCell<Environment>>) {
    if !SERVER_TX.with(|t| t.borrow().is_some()) || !start_pump() {
        return;
    }
    let env = env.clone();
    let started = it.spawn_task(Box::new(move |it| {
        let serving = sched::IoGuard::new();
        // a new task runs at once: give the turn back, whoever started it goes on first
        sched::yield_now()?;
        loop {
            sched::wait_until(|| requests_waiting() || LIVE_SERVERS.load(std::sync::atomic::Ordering::SeqCst) == 0)?;
            serve_pending(it, &env);
            // every server was closed: nothing more will come (a new server starts a new pump)
            if LIVE_SERVERS.load(std::sync::atomic::Ordering::SeqCst) == 0 && !requests_waiting() {
                PUMP.with(|p| p.set(0));
                drop(serving);
                return Ok(());
            }
        }
    }));
    if let Err(e) = started {
        eprintln!("[http] cannot start the server task: {}", e);
    }
}

/// Before an interpreter call, while a server's flag is set. A call is not a place where
/// another request's handler starts (`docs/architecture/http-handler-start.md`): this only
/// makes sure the pump exists. The flag stays set until the pump takes the requests.
pub fn at_call(it: &Interpreter, env: &Rc<RefCell<Environment>>) {
    #[cfg(target_os = "linux")]
    crate::native::http_direct::start_queued(it, env);
    if !SERVER_TX.with(|t| t.borrow().is_some()) {
        clear_waiting();
        return;
    }
    ensure_pump(it, env);
}

/// Starts the handlers of the requests the server queued, in the order they came: called
/// by the pump task and by `Fogu.signal.wait`, that is, where a task waits. The handlers
/// run here, on the interpreter thread, each in its own task: one that
/// waits (a query, an HTTP call) does not hold the others.
pub fn serve_pending(it: &Interpreter, env: &Rc<RefCell<Environment>>) {
    #[cfg(target_os = "linux")]
    crate::native::http_direct::start_queued(it, env);
    ensure_pump(it, env);
    if !SERVER_TX.with(|t| t.borrow().is_some()) {
        clear_waiting();
        return;
    }
    let text = |code, msg: &str| NativeObjectRef::new(ResponseValue::text(code, msg)).to_value();
    while let Some((server, req, tx)) = take_pending_request() {
        // nobody waits for the answer any more (the client left, or the server
        // already answered 504): running the handler would only add load
        if tx.is_closed() {
            continue;
        }
        let Some(handler) = handler_of(server) else {
            send_response(text(500, "internal error"), tx);
            continue;
        };
        let env = env.clone();
        let task = it.spawn_task(Box::new(move |it| {
            send_response(answer(it, handler, req, env), tx);
            Ok(())
        }));
        if let Err(e) = task {
            eprintln!("[http] cannot start a handler: {}", e);
        }
    }
}

/// Runs a request's handler and turns what it returns into a response value.
pub fn answer(it: &Interpreter, handler: Value, req: Value, env: Rc<RefCell<Environment>>) -> Value {
    let text = |code, msg: &str| NativeObjectRef::new(ResponseValue::text(code, msg)).to_value();
    // "GET /path", for the log: built only when something is logged
    let logged = req.clone();
    let what = move || match &logged {
        Value::Object(o) => {
            let f = |k| o.get(k).map(|v| v.to_display_string()).unwrap_or_default();
            format!("{} {}", f("method"), f("path"))
        }
        _ => String::new(),
    };
    match call_contained(it, handler, vec![req], env) {
        // Handler without an explicit response.
        Ok(Value::Nil) => text(404, "route not found"),
        // `return value, error(...)` or an `error` value: logged, never sent
        Ok(Value::Error(e)) => {
            eprintln!("[http] {}: {}", what(), e.message);
            text(500, "internal error")
        }
        Ok(Value::List(l)) if l.borrow().len() == 2 && matches!(l.borrow()[1], Value::Error(_)) => {
            let msg = match &l.borrow()[1] {
                Value::Error(e) => e.message.clone(),
                _ => String::new(),
            };
            eprintln!("[http] {}: {}", what(), msg);
            text(500, "internal error")
        }
        // a str is text, a buffer bytes, other values JSON (as in fogu:web)
        Ok(Value::Str(s)) => text(200, &s),
        Ok(v @ Value::Buffer(_)) => BytesResponse::octets(&v),
        Ok(v @ Value::Object(_)) => v,
        Ok(v) => {
            let mut r = ResponseValue::text(200, &crate::native::json::stringify_value(&v));
            r.headers.insert("content-type".into(), "application/json".into());
            NativeObjectRef::new(r).to_value()
        }
        // the message (a runtime error, a panic) may hold internal
        // details: it goes to the log, the client gets a generic 500
        Err(e) => {
            eprintln!("[http] {}: {}", what(), e.strip_prefix(crate::runtime::value::ERR_VALUE_PREFIX).unwrap_or(&e));
            text(500, "internal error")
        }
    }
}

/// Calls a request handler and contains a Rust panic in it: the panic
/// becomes `Err` (the request gets a 500) instead of unwinding through the
/// scheduler and killing the server. This is containment for panics nobody
/// knows about yet, not the fix of a known one. What a handler shares with
/// others stays usable: `RefCell` borrows are released while unwinding, and
/// the scheduler restores the interpreter's position at the next switch.
pub fn call_contained(it: &Interpreter, f: Value, args: Vec<Value>, env: Rc<RefCell<Environment>>) -> Result<Value, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| it.call_value(f, args, env))) {
        Ok(r) => r,
        // the handler's task is being dropped with its ended worker: the unwind goes on
        // (FDE M3, `docs/architecture/fde-m3.md` §3.5 A.2)
        Err(p) if crate::runtime::sched::discarding() => std::panic::resume_unwind(p),
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown".into());
            Err(format!("internal panic: {}", msg))
        }
    }
}

// ================= FOGU TYPES =================

pub struct RequestValue {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    /// the body in a temporary file (`bodyToDisk`)
    pub spool: Option<std::sync::Arc<Spool>>,
    pub upgrade: bool,
    pub remote: String,
    /// see [`PlainRequest::static_guard`]
    pub static_guard: bool,
    pub http2: bool,
    /// the `:name` parts of the route (`http.serve({ routes })`)
    pub params: Option<HashMap<Str, Value>>,
    /// `server.upgrade(req, { data })` was accepted: the data, and the server's WebSockets
    pub upgraded: Option<(Value, Rc<Sockets>)>,
}

/// Runs `f` on a server's request (`None` for another object).
fn with_request<R>(o: &NativeObjectRef, f: impl FnOnce(&mut RequestValue) -> R) -> Option<R> {
    if !o.with_name(|n| n == "Request") {
        return None;
    }
    let inner = o.inner();
    let mut b = inner.borrow_mut();
    b.as_any_mut().downcast_mut::<RequestValue>().map(f)
}

pub(crate) fn set_params(o: &NativeObjectRef, params: HashMap<Str, Value>) {
    with_request(o, |r| r.params = Some(params));
}

pub(crate) fn take_upgrade(o: &NativeObjectRef) -> Option<(Value, Rc<Sockets>)> {
    with_request(o, |r| r.upgraded.take()).flatten()
}

impl RequestValue {
    /// The whole body (read from its file when it went to disk).
    fn whole(&self) -> Result<std::borrow::Cow<'_, [u8]>, String> {
        match &self.spool {
            None => Ok(std::borrow::Cow::Borrowed(&self.body)),
            Some(s) => std::fs::read(s.path()).map(std::borrow::Cow::Owned).map_err(|e| io_err!("request body: {}", e)),
        }
    }

    fn size(&self) -> u64 {
        self.spool.as_ref().map_or(self.body.len() as u64, |s| s.len)
    }
}

impl FoguObject for RequestValue {
    fn name(&self) -> &str {
        "Request"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "method" => Some(Value::Str(self.method.clone().into())),
            "path" => Some(Value::Str(self.path.clone().into())),
            "query" => Some(self.query.clone().map_or(Value::Nil, Value::str)),
            "version" => Some(Value::str(if self.http2 { "HTTP/2" } else { "HTTP/1.1" })),
            "body" => Some(Value::Str(String::from_utf8_lossy(&self.whole().unwrap_or_default()).into_owned().into())),
            "size" => Some(Value::Int(self.size() as i64)),
            "spooled" => Some(Value::Bool(self.spool.is_some())),
            // the Cookie header as a map (values decoded)
            "cookies" => Some(crate::native::cookies::cookies_value(self.headers.get("cookie").map_or("", |s| s.as_str()), None)),
            "bodyPath" => Some(self.spool.as_ref().map_or(Value::Nil, |s| Value::Str(crate::native::util::path_str(&s.path()).into()))),
            "params" => Some(Value::Map(Rc::new(RefCell::new(self.params.clone().unwrap_or_default())))),
            "upgrade" => Some(Value::Bool(self.upgrade)),
            "remote" => Some(Value::Str(self.remote.clone().into())),
            "headers" => {
                let m: HashMap<Str, Value> = self.headers.iter().map(|(k, v)| (k.as_str().into(), Value::Str(v.clone().into()))).collect();
                Some(Value::Map(Rc::new(RefCell::new(m))))
            }
            _ => None,
        }
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "header" => {
                if args.len() != 1 {
                    return Err("header(name) expects 1 argument".into());
                }
                match &args[0] {
                    Value::Str(k) => Ok(self.headers.get(&k.to_lowercase()).cloned().map(Value::str).unwrap_or(Value::Nil)),
                    other => Err(format!("header expects str, got '{}'", other.type_name())),
                }
            }
            "json" => crate::native::json::parse_value(&String::from_utf8_lossy(&self.whole()?)).map_err(|e| io_err!("json: {}", e)),
            "bytes" => Ok(crate::native::util::list(self.whole()?.iter().map(|b| Value::Int(*b as i64)).collect())),
            // form({ toDisk }) → { field: value | UploadedFile | [..] } for multipart and urlencoded
            // bodies; a body on disk, or `toDisk: dir`, is read in blocks and its files written
            // to disk (only text fields are kept in memory)
            "form" => {
                crate::native::util::max_args(args, 1, "form")?;
                let ct = self.headers.get("content-type").cloned().unwrap_or_default();
                let to_disk = match args.first() {
                    None | Some(Value::Nil) => None,
                    Some(Value::Map(m)) => m.borrow().get("toDisk").filter(|v| !matches!(v, Value::Nil)).map(|v| PathBuf::from(v.to_display_string())),
                    Some(other) => return Err(format!("form: options must be a map, got '{}'", other.type_name())),
                };
                let multipart = ct.to_ascii_lowercase().starts_with("multipart/form-data");
                match (&self.spool, to_disk) {
                    (None, None) => form_value(&ct, &self.body),
                    (spool, dir) if multipart => {
                        let boundary = boundary_of(&ct)?;
                        let keep = dir.is_some();
                        let dir = dir.or_else(|| spool.as_ref().and_then(|s| s.path().parent().map(Path::to_path_buf)));
                        let parts = match spool {
                            Some(s) => {
                                let f = std::fs::File::open(s.path()).map_err(|e| io_err!("form: {}", e))?;
                                multipart_to_disk(f, &boundary, dir.as_deref(), keep)
                            }
                            None => multipart_to_disk(std::io::Cursor::new(&self.body[..]), &boundary, dir.as_deref(), keep),
                        };
                        Ok(form_of_parts(parts.map_err(|e| io_err!("{}", e))?))
                    }
                    _ => form_value(&ct, &self.whole()?),
                }
            }
            // stream() → a ReadStream of the body (from its file, or from memory)
            "stream" => {
                crate::native::util::max_args(args, 1, "stream")?;
                let lines = matches!(args.first(), Some(Value::Map(m)) if m.borrow().get("lines").is_some_and(|v| v.is_truthy()));
                let src: crate::native::stream::Source = match &self.spool {
                    Some(s) => {
                        let f = std::fs::File::open(s.path()).map_err(|e| io_err!("stream: {}", e))?;
                        crate::native::stream::source(f, 64 * 1024)
                    }
                    None => crate::native::stream::source(std::io::Cursor::new(self.body.clone()), 64 * 1024),
                };
                Ok(crate::native::stream::ReadStreamValue::new("ReadStream", src, None, lines, vec![("size", Value::Int(self.size() as i64))]))
            }
            // save(path) → the path: the body into a file (a body on disk is moved there)
            "save" => {
                let target = crate::native::util::str_arg(args, 0, "save")?;
                if target.split(['/', '\\']).any(|part| part == "..") || target.contains('\0') {
                    return Err(io_err!("save: {}: '..' is not allowed in a path", target));
                }
                let path = PathBuf::from(&target);
                if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| io_err!("save: {}: {}", dir.display(), e))?;
                }
                match &self.spool {
                    Some(s) => {
                        let from = s.path();
                        if std::fs::rename(&from, &path).is_err() {
                            std::fs::copy(&from, &path).map_err(|e| io_err!("save: {}: {}", path.display(), e))?;
                            let _ = std::fs::remove_file(&from);
                        }
                        *s.path.lock().unwrap_or_else(|e| e.into_inner()) = path.clone();
                        s.kept.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    None => std::fs::write(&path, &self.body).map_err(|e| io_err!("save: {}: {}", path.display(), e))?,
                }
                Ok(Value::Str(crate::native::util::path_str(&path).into()))
            }
            // protobuf(schema, message) → the body decoded as that message
            "protobuf" => crate::native::http_client::decode_protobuf(args, &self.whole()?),
            // signedCookies(secret) → the cookies whose signature holds, with their values
            "signedCookies" => {
                let secret = crate::native::util::str_arg(args, 0, "signedCookies")?;
                Ok(crate::native::cookies::cookies_value(self.headers.get("cookie").map_or("", |s| s.as_str()), Some(&secret)))
            }
            other => Err(format!("method '{}' does not exist on Request (header json bytes form stream save protobuf)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["header", "json", "bytes", "form", "stream", "save", "protobuf", "signedCookies"]
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ================= FORMS AND UPLOADS =================

#[derive(Debug, Clone)]
pub struct Part {
    pub name: String,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub data: Vec<u8>,
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// `name="x"; filename="a.txt"` parameters of a Content-Disposition header.
fn disposition_param(header: &str, key: &str) -> Option<String> {
    // compared byte by byte, ignoring ASCII case only: lowercasing the whole
    // header changes the length of some characters (`İ`), and the indices
    // found in the lowercase copy would not be valid in the original
    let (h, k) = (header.as_bytes(), key.as_bytes());
    let n = k.len() + 1;
    let mut start = 0;
    while start + n <= h.len() {
        let hit = h[start..start + k.len()].eq_ignore_ascii_case(k) && h[start + k.len()] == b'=';
        // must be a whole parameter name
        if hit && (start == 0 || matches!(h[start - 1], b';' | b' ' | b'\t')) {
            // `key=` is ASCII, so `start + n` is a char boundary
            let v = &header[start + n..];
            return Some(if let Some(rest) = v.strip_prefix('"') {
                rest.split('"').next().unwrap_or("").to_string()
            } else {
                v.split(';').next().unwrap_or("").trim().to_string()
            });
        }
        start += 1;
    }
    None
}

pub fn parse_multipart(body: &[u8], boundary: &str) -> Result<Vec<Part>, String> {
    let delim = format!("--{}", boundary).into_bytes();
    let mut parts = Vec::new();
    let mut pos = find(body, &delim, 0).ok_or("form: multipart boundary not found")? + delim.len();
    loop {
        if body.get(pos..pos + 2) == Some(b"--") {
            break;
        }
        // skip the CRLF after the boundary
        if body.get(pos..pos + 2) == Some(b"\r\n") {
            pos += 2;
        }
        let head_end = find(body, b"\r\n\r\n", pos).ok_or("form: malformed part headers")?;
        let head = String::from_utf8_lossy(&body[pos..head_end]).to_string();
        let data_start = head_end + 4;
        let next = find(body, &[b"\r\n".as_slice(), &delim].concat(), data_start).ok_or("form: unterminated part")?;
        let mut name = String::new();
        let mut filename = None;
        let mut content_type = None;
        for line in head.split("\r\n") {
            let (k, v) = line.split_once(':').unwrap_or((line, ""));
            match k.trim().to_lowercase().as_str() {
                "content-disposition" => {
                    name = disposition_param(v, "name").unwrap_or_default();
                    filename = disposition_param(v, "filename");
                }
                "content-type" => content_type = Some(v.trim().to_string()),
                _ => {}
            }
        }
        parts.push(Part { name, filename, content_type, data: body[data_start..next].to_vec() });
        pos = next + 2 + delim.len();
    }
    Ok(parts)
}

fn boundary_of(content_type: &str) -> Result<String, String> {
    content_type
        .split(';')
        .find_map(|p| p.trim().strip_prefix("boundary=").or_else(|| p.trim().strip_prefix("BOUNDARY=")))
        .map(|b| b.trim_matches('"').to_string())
        .ok_or_else(|| io_err!("form: multipart without boundary"))
}

/// A part read by [`multipart_to_disk`]: a text field in memory, or a file on disk.
struct DiskPart {
    part: Part,
    file: Option<std::sync::Arc<Spool>>,
}

/// Parses a multipart body read in blocks from `src`: the files go to `dir` as
/// they are read (kept there when `keep`, else deleted with the request), text
/// fields stay in memory (1 MiB each at most). Memory stays at a few blocks.
fn multipart_to_disk(mut src: impl std::io::Read, boundary: &str, dir: Option<&Path>, keep: bool) -> Result<Vec<DiskPart>, String> {
    use std::io::Write;
    const BLOCK: usize = 64 * 1024;
    const MAX_FIELD: usize = 1 << 20;
    const MAX_HEAD: usize = 16 * 1024;
    const MAX_PARTS: usize = 1000;
    let delim = format!("--{}", boundary).into_bytes();
    let sep = [b"\r\n".as_slice(), &delim].concat();
    let mut buf: Vec<u8> = Vec::with_capacity(2 * BLOCK);
    let mut eof = false;
    // more bytes; false at the end of the body
    let mut fill = |buf: &mut Vec<u8>, eof: &mut bool| -> Result<bool, String> {
        if *eof {
            return Ok(false);
        }
        let start = buf.len();
        buf.resize(start + BLOCK, 0);
        let n = src.read(&mut buf[start..]).map_err(|e| format!("form: {}", e))?;
        buf.truncate(start + n);
        if n == 0 {
            *eof = true;
        }
        Ok(n > 0)
    };
    // the first boundary
    let mut pos = loop {
        if let Some(i) = find(&buf, &delim, 0) {
            break i + delim.len();
        }
        if buf.len() > MAX_HEAD || !fill(&mut buf, &mut eof)? {
            return Err("form: multipart boundary not found".into());
        }
    };
    let mut parts = Vec::new();
    loop {
        while buf.len() < pos + 2 && fill(&mut buf, &mut eof)? {}
        if buf.get(pos..pos + 2) == Some(b"--") || buf.len() < pos + 2 {
            break;
        }
        if buf.get(pos..pos + 2) == Some(b"\r\n") {
            pos += 2;
        }
        // the part's headers
        let head_end = loop {
            if let Some(i) = find(&buf, b"\r\n\r\n", pos) {
                break i;
            }
            if buf.len() - pos > MAX_HEAD || !fill(&mut buf, &mut eof)? {
                return Err("form: malformed part headers".into());
            }
        };
        let head = String::from_utf8_lossy(&buf[pos..head_end]).to_string();
        let (mut name, mut filename, mut content_type) = (String::new(), None, None);
        for line in head.split("\r\n") {
            let (k, v) = line.split_once(':').unwrap_or((line, ""));
            match k.trim().to_lowercase().as_str() {
                "content-disposition" => {
                    name = disposition_param(v, "name").unwrap_or_default();
                    filename = disposition_param(v, "filename");
                }
                "content-type" => content_type = Some(v.trim().to_string()),
                _ => {}
            }
        }
        buf.drain(..head_end + 4);
        // the data, up to the next boundary
        let mut file = match &filename {
            Some(_) => {
                let (f, path) = spool_file(dir).map_err(|e| format!("form: {}", e))?;
                let spool = Spool { path: std::sync::Mutex::new(path), len: 0, kept: std::sync::atomic::AtomicBool::new(keep) };
                Some((f, spool))
            }
            None => None,
        };
        let mut text = Vec::new();
        let mut written = 0u64;
        let end = loop {
            if let Some(i) = find(&buf, &sep, 0) {
                break i;
            }
            // all but what could be the start of the boundary goes out
            let safe = buf.len().saturating_sub(sep.len());
            if safe > 0 {
                match &mut file {
                    Some((f, _)) => f.write_all(&buf[..safe]).map_err(|e| format!("form: {}", e))?,
                    None => text.extend_from_slice(&buf[..safe]),
                }
                written += safe as u64;
                buf.drain(..safe);
            }
            if text.len() > MAX_FIELD {
                return Err(format!("form: the field '{}' is larger than 1 MiB", name));
            }
            if !fill(&mut buf, &mut eof)? {
                return Err("form: unterminated part".into());
            }
        };
        match &mut file {
            Some((f, _)) => f.write_all(&buf[..end]).map_err(|e| format!("form: {}", e))?,
            None => text.extend_from_slice(&buf[..end]),
        }
        written += end as u64;
        buf.drain(..end + sep.len());
        pos = 0;
        let file = file.map(|(_, mut s)| {
            s.len = written;
            std::sync::Arc::new(s)
        });
        parts.push(DiskPart { part: Part { name, filename, content_type, data: text }, file });
        if parts.len() > MAX_PARTS {
            return Err("form: more than 1000 parts".into());
        }
    }
    Ok(parts)
}

fn form_of_parts(parts: Vec<DiskPart>) -> Value {
    let mut out: HashMap<Str, Value> = HashMap::new();
    for p in parts {
        let v = match &p.part.filename {
            Some(_) => NativeObjectRef::new(UploadedFile { part: p.part.clone(), file: p.file }).to_value(),
            None => Value::Str(String::from_utf8_lossy(&p.part.data).into_owned().into()),
        };
        match out.get_mut(p.part.name.as_str()) {
            Some(Value::List(l)) => l.borrow_mut().push(v),
            Some(existing) => {
                let first = existing.clone();
                *existing = crate::native::util::list(vec![first, v]);
            }
            None => {
                out.insert(p.part.name.as_str().into(), v);
            }
        }
    }
    Value::Map(Rc::new(RefCell::new(out)))
}

fn form_value(content_type: &str, body: &[u8]) -> Result<Value, String> {
    let mut out: HashMap<Str, Value> = HashMap::new();
    let mut add = |name: String, v: Value| match out.get_mut(name.as_str()) {
        Some(Value::List(l)) => l.borrow_mut().push(v),
        Some(existing) => {
            let first = existing.clone();
            *existing = crate::native::util::list(vec![first, v]);
        }
        None => {
            out.insert(name.into(), v);
        }
    };
    let ct = content_type.to_lowercase();
    if ct.starts_with("multipart/form-data") {
        let boundary = content_type
            .split(';')
            .find_map(|p| p.trim().strip_prefix("boundary=").or_else(|| p.trim().strip_prefix("BOUNDARY=")))
            .map(|b| b.trim_matches('"').to_string())
            .ok_or_else(|| io_err!("form: multipart without boundary"))?;
        for p in parse_multipart(body, &boundary).map_err(|e| io_err!("{}", e))? {
            let v = match &p.filename {
                Some(_) => NativeObjectRef::new(UploadedFile { part: p.clone(), file: None }).to_value(),
                None => Value::Str(String::from_utf8_lossy(&p.data).into_owned().into()),
            };
            add(p.name, v);
        }
    } else {
        // only a form says it is one: a JSON or text body is not read as fields
        let kind = ct.split(';').next().unwrap_or("").trim();
        if kind != "application/x-www-form-urlencoded" {
            return Err(io_err!("form: the body is '{}', not application/x-www-form-urlencoded or multipart/form-data", if kind.is_empty() { "of no declared type" } else { kind }));
        }
        let text = std::str::from_utf8(body).map_err(|_| io_err!("form: the body is not UTF-8"))?;
        for pair in text.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let k = crate::native::util::url_decode_strict(k).map_err(|e| io_err!("form: {}", e))?;
            let v = crate::native::util::url_decode_strict(v).map_err(|e| io_err!("form: {}", e))?;
            add(k, Value::Str(v.into()));
        }
    }
    Ok(Value::Map(Rc::new(RefCell::new(out))))
}

/// A file sent in a multipart form: in memory, or on disk (`form({ toDisk })`).
pub struct UploadedFile {
    part: Part,
    file: Option<std::sync::Arc<Spool>>,
}

impl UploadedFile {
    fn data(&self) -> Result<std::borrow::Cow<'_, [u8]>, String> {
        match &self.file {
            None => Ok(std::borrow::Cow::Borrowed(&self.part.data)),
            Some(s) => std::fs::read(s.path()).map(std::borrow::Cow::Owned).map_err(|e| io_err!("upload: {}", e)),
        }
    }
}

impl FoguObject for UploadedFile {
    fn name(&self) -> &str {
        "UploadedFile"
    }

    fn get(&self, field: &str) -> Option<Value> {
        Some(match field {
            "field" => Value::Str(self.part.name.clone().into()),
            "filename" | "name" => Value::Str(self.part.filename.clone().unwrap_or_default().into()),
            "contentType" | "type" => self.part.content_type.clone().map_or(Value::Nil, Value::str),
            "size" => Value::Int(self.file.as_ref().map_or(self.part.data.len() as u64, |s| s.len) as i64),
            "path" => self.file.as_ref().map_or(Value::Nil, |s| Value::Str(crate::native::util::path_str(&s.path()).into())),
            _ => return None,
        })
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "text" => Ok(Value::Str(String::from_utf8_lossy(&self.data()?).into_owned().into())),
            "bytes" => Ok(crate::native::util::list(self.data()?.iter().map(|b| Value::Int(*b as i64)).collect())),
            "json" => crate::native::json::parse_value(&String::from_utf8_lossy(&self.data()?)).map_err(|e| io_err!("json: {}", e)),
            // save(path): a folder keeps the original (sanitized) file name; returns the path.
            // A path written out is the program's own, but the client's file name often
            // ends up in it: it never climbs with `..`
            "save" => {
                let target = crate::native::util::str_arg(args, 0, "save")?;
                let mut path = PathBuf::from(&target);
                if path.is_dir() || target.ends_with('/') || target.ends_with('\\') {
                    path = path.join(safe_file_name(self.part.filename.as_deref().unwrap_or("upload")));
                } else if target.split(['/', '\\']).any(|part| part == "..") || target.contains('\0') {
                    return Err(io_err!("save: {}: '..' is not allowed in a path (save into a folder: save(\"uploads/\"))", target));
                }
                if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| io_err!("save: {}: {}", dir.display(), e))?;
                }
                match &self.file {
                    // a file on disk is moved (copied across file systems)
                    Some(s) => {
                        let from = s.path();
                        if std::fs::rename(&from, &path).is_err() {
                            std::fs::copy(&from, &path).map_err(|e| io_err!("save: {}: {}", path.display(), e))?;
                            if !s.kept.load(std::sync::atomic::Ordering::Relaxed) {
                                let _ = std::fs::remove_file(&from);
                            }
                        }
                        *s.path.lock().unwrap_or_else(|e| e.into_inner()) = path.clone();
                        s.kept.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    None => std::fs::write(&path, &self.part.data).map_err(|e| io_err!("save: {}: {}", path.display(), e))?,
                }
                Ok(Value::Str(crate::native::util::path_str(&path).into()))
            }
            other => Err(format!("method '{}' does not exist on UploadedFile (text bytes json save)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["text", "bytes", "json", "save"]
    }
}

/// The name an uploaded file is saved under: the last component of what the
/// client sent, without anything a file system treats specially — separators,
/// drive and stream marks, a leading dot, the trailing dots and spaces Windows
/// drops (`a.txt.` is `a.txt` there) and its device names (`NUL`, `CON`, `COM1`…).
pub(crate) fn safe_file_name(given: &str) -> String {
    let last = given.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = last.chars().map(|c| if c.is_alphanumeric() || "._- ".contains(c) { c } else { '_' }).collect();
    let clean = clean.trim_start_matches('.').trim_end_matches(['.', ' ']).trim_start();
    if clean.is_empty() {
        return "upload".to_string();
    }
    let stem = clean.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if device { format!("_{}", clean) } else { clean.to_string() }
}

pub struct ResponseValue {
    pub status: i64,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl ResponseValue {
    pub fn text(status: i64, body: &str) -> Self {
        let mut headers = HashMap::new();
        headers.insert("content-type".into(), "text/plain; charset=utf-8".into());
        Self { status, headers, body: body.to_string() }
    }
}

impl FoguObject for ResponseValue {
    fn name(&self) -> &str {
        "Response"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(self.status)),
            "body" => Some(Value::Str(self.body.clone().into())),
            "headers" => {
                let m: HashMap<Str, Value> = self.headers.iter().map(|(k, v)| (k.as_str().into(), Value::Str(v.clone().into()))).collect();
                Some(Value::Map(Rc::new(RefCell::new(m))))
            }
            _ => None,
        }
    }

    fn call(&mut self, method: &str, _args: &[Value]) -> Result<Value, String> {
        match method {
            "json" => crate::native::json::parse_value(&self.body).map_err(|e| io_err!("json: {}", e)),
            other => Err(format!("method '{}' does not exist on Response", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["json"]
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_addresses() {
        let at = |v: Value| listen_addr(Some(&v), "127.0.0.1", "listen");
        let s = |x: &str| Value::Str(x.into());
        assert_eq!(at(Value::Int(8080)).unwrap(), ("127.0.0.1".into(), 8080));
        assert_eq!(at(s("8080")).unwrap(), ("127.0.0.1".into(), 8080));
        assert_eq!(at(s(":8080")).unwrap(), ("127.0.0.1".into(), 8080));
        assert_eq!(at(s("0.0.0.0:80")).unwrap(), ("0.0.0.0".into(), 80));
        assert_eq!(at(s("[::1]:3000")).unwrap(), ("::1".into(), 3000));
        assert_eq!(at(s("localhost:3000")).unwrap(), ("localhost".into(), 3000));
        for bad in [s("0.0.0.0"), s("h:0"), s("h:70000"), s("::1:80"), Value::Int(0), Value::Bool(true)] {
            assert!(at(bad).is_err());
        }
        assert_eq!(socket_addr("::1", 80).unwrap().to_string(), "[::1]:80");
    }

    #[test]
    fn multipart() {
        let body = b"--XyZ\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nHello\r\n--XyZ\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a b.txt\"\r\nContent-Type: text/plain\r\n\r\nline1\r\nline2\r\n--XyZ--\r\n";
        let parts = parse_multipart(body, "XyZ").unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!((parts[0].name.as_str(), parts[0].data.as_slice()), ("title", b"Hello".as_slice()));
        assert_eq!(parts[1].filename.as_deref(), Some("a b.txt"));
        assert_eq!(parts[1].data, b"line1\r\nline2");
        assert_eq!(disposition_param(" form-data; name=\"f\"; filename=\"x\"", "name").as_deref(), Some("f"));
    }

    #[test]
    fn statics() {
        let dir = std::env::temp_dir().join("fogu-static-test");
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("index.html"), "<h1>x</h1>").unwrap();
        std::fs::write(dir.join("assets/app.js"), "x").unwrap();
        // as web.static does: the temporary folder is a symlink on macOS
        let dir = dir.canonicalize().unwrap();
        let m = StaticMount { prefix: "/".into(), dir: dir.clone(), spa: true, index: "index.html".into(), max_age: 0, dotfiles: false };
        assert!(resolve_static(&m, "/").unwrap().ends_with("index.html"));
        assert!(resolve_static(&m, "/assets/app.js").is_some());
        assert!(resolve_static(&m, "/../secret").is_none());
        assert!(resolve_static(&m, "/assets/%2e%2e/index.html").is_none());
        let m2 = StaticMount { prefix: "/static".into(), ..m };
        assert!(resolve_static(&m2, "/static/assets/app.js").is_some());
        assert!(resolve_static(&m2, "/staticx/assets/app.js").is_none());
        assert_eq!(httpdate(784_111_777), "Sun, 06 Nov 1994 08:49:37 GMT");
    }
}
