//! `fogu:web` module — mini framework inspired by ElysiaJS.
//!
//! ```fogu
//! import web from "fogu:web"
//!
//! const app = web.app()
//! app.use(web.logger())                           // native middleware
//! app.use(web.cors({ origin: "*" }))
//! app.use("/admin", (ctx) => {                    // scoped to /admin/*
//!     if ctx.headers["x-key"] != "s3cret" {
//!         return web.json({ error: "forbidden" }, { status: 403 })   // stops here
//!     }
//!     ctx.user = "root"                           // visible to the handler
//! })
//! app.get("/admin/stats", auth, (ctx) => ({ user: ctx.user }))  // route middleware
//! app.after((ctx, res) => { ctx.set.headers["x-served-by"] = "fogu" })
//! app.onError((ctx, err) => web.json({ error: err.message }, { status: 500 }))
//! app.listen(3000)
//! ```
//!
//! Request pipeline: global `use` middlewares (in order; a scoped one only
//! runs under its path prefix) → the route's own middlewares → the handler →
//! `after` hooks → native `after` (logger). A middleware returns `nil` to go
//! on, or any response value to answer right away. Errors (a runtime error or
//! a returned `error` value) go to the `onError` handlers, or become a 500.
//! `ctx.set.status` / `ctx.set.headers` adjust the final response.

use std::cell::{Cell, RefCell};
use ahash::AHashMap as HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};

use crate::runtime::environment::Environment;
use crate::runtime::interpreter::Interpreter;
use crate::runtime::sched;
use crate::runtime::value::Str;
use crate::runtime::value::{ErrorValue, ModuleValue, Value, ERR_VALUE_PREFIX};

use crate::native::http as fogu_http;
use crate::native::math::nfn;
use crate::native::object::{FoguObject, NativeObjectRef};
use crate::native::util::{map, nfn_var};

// ================= MODULE =================

fn web_response(body: String, content_type: &str, args: &[Value]) -> Result<Value, String> {
    let (status, headers) = fogu_http::response_opts(content_type, args)?;
    Ok(NativeObjectRef::new(ResponseValue { status, headers, body, file: None }).to_value())
}

pub fn build() -> ModuleValue {
    let mut exports = HashMap::new();

    exports.insert(
        "app".into(),
        nfn("app", 0, |_| Ok(NativeObjectRef::new(AppValue::new()).to_value())),
    );
    // router() — a group of routes another file can export: app.use("/prefix", router)
    exports.insert(
        "router".into(),
        nfn("router", 0, |_| Ok(NativeObjectRef::new(RouterValue::default()).to_value())),
    );

    // bytes(buffer, { status, headers, type }) — a binary answer
    exports.insert("bytes".into(), fogu_http::nfn_opts("bytes", fogu_http::bytes_response));
    // cookies: cookie(name, value, opts) → Set-Cookie text · setCookie(ctx, name, value, opts) ·
    // clearCookie(ctx, name, opts) · cookies(ctx | req, { secret }) → map
    exports.insert("cookie".into(), crate::native::util::nfn_var("cookie", 2, fogu_http::cookie_fn));
    exports.insert("setCookie".into(), crate::native::util::nfn_var("setCookie", 3, |a| {
        crate::native::util::max_args(a, 4, "web.setCookie")?;
        let name = crate::native::util::str_arg(a, 1, "web.setCookie")?;
        let line = crate::native::cookies::set_cookie(&name, &a[2].to_display_string(), a.get(3), "web.setCookie")?;
        add_set_cookie(&a[0], line, "web.setCookie")
    }));
    exports.insert("clearCookie".into(), crate::native::util::nfn_var("clearCookie", 2, |a| {
        crate::native::util::max_args(a, 3, "web.clearCookie")?;
        let name = crate::native::util::str_arg(a, 1, "web.clearCookie")?;
        // the same path and domain as when it was set, and no age
        let opts = match a.get(2) {
            Some(Value::Map(m)) => m.borrow().clone(),
            _ => HashMap::new(),
        };
        let mut o = opts;
        o.insert("maxAge".into(), Value::Int(0));
        o.remove("secret");
        let line = crate::native::cookies::set_cookie(&name, "", Some(&Value::Map(Rc::new(RefCell::new(o)))), "web.clearCookie")?;
        add_set_cookie(&a[0], line, "web.clearCookie")
    }));
    exports.insert("cookies".into(), crate::native::util::nfn_var("cookies", 1, |a| {
        crate::native::util::max_args(a, 2, "web.cookies")?;
        let header = match field_of(&a[0], "headers") {
            Value::Map(h) => h.borrow().get("cookie").map(|v| v.to_display_string()).unwrap_or_default(),
            _ => match &a[0] {
                Value::Object(o) => match o.call("header", &[Value::Str("cookie".into())]) {
                    Ok(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                },
                _ => String::new(),
            },
        };
        let secret = match a.get(1) {
            Some(Value::Map(m)) => m.borrow().get("secret").map(|v| v.to_display_string()),
            None | Some(Value::Nil) => None,
            Some(other) => return Err(format!("web.cookies: options must be a map, got '{}'", other.type_name())),
        };
        Ok(crate::native::cookies::cookies_value(&header, secret.as_deref()))
    }));
    // json/text/html(body, options?) — options: { status: 404, headers: {...} }
    exports.insert(
        "json".into(),
        fogu_http::nfn_opts("json", |args| {
            let body = crate::native::json::stringify_value(&args[0]);
            web_response(body, "application/json", args)
        }),
    );

    exports.insert(
        "text".into(),
        fogu_http::nfn_opts("text", |args| {
            let body = match &args[0] {
                Value::Str(s) => s.clone(),
                Value::Buffer(_) => return fogu_http::buffer_response("text/plain; charset=utf-8", args),
                other => other.to_display_string().into(),
            };
            web_response(body.into_string(), "text/plain; charset=utf-8", args)
        }),
    );

    exports.insert(
        "html".into(),
        fogu_http::nfn_opts("html", |args| {
            let body = match &args[0] {
                Value::Str(s) => s.clone(),
                other => other.to_display_string().into(),
            };
            web_response(body.into_string(), "text/html; charset=utf-8", args)
        }),
    );

    // queryAll(ctx) → { name: [values…] }: every value of every query parameter, in
    // order (`ctx.query` keeps the last one), to refuse a parameter sent twice
    exports.insert(
        "queryAll".into(),
        nfn_var("queryAll", 1, |args| {
            crate::native::util::max_args(args, 1, "queryAll")?;
            let raw = match &args[0] {
                Value::Str(q) => q.to_string(),
                Value::Map(m) => {
                    let req = m.borrow().get("req").cloned();
                    match req {
                        // a request from the server has its query; one given to `app.handler()`, its path
                        Some(r) => req_str(&r, "query")
                            .or_else(|| req_str(&r, "path").and_then(|p| p.split_once('?').map(|(_, q)| q.to_string())))
                            .unwrap_or_default(),
                        None => return Err("queryAll expects the ctx of a fogu:web handler, or a query string".into()),
                    }
                }
                other => return Err(format!("queryAll expects the ctx of a fogu:web handler, or a query string, got '{}'", other.type_name())),
            };
            let raw = raw.strip_prefix('?').unwrap_or(&raw);
            let mut out: HashMap<Str, Value> = HashMap::new();
            for p in raw.split('&').filter(|p| !p.is_empty()) {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                let v = Value::Str(url_decode(v).into());
                match out.get_mut(url_decode(k).as_str()) {
                    Some(Value::List(l)) => l.borrow_mut().push(v),
                    _ => {
                        out.insert(url_decode(k).into(), crate::native::util::list(vec![v]));
                    }
                }
            }
            Ok(Value::Map(Rc::new(RefCell::new(out))))
        }),
    );

    // redirect(url, status = 302)
    exports.insert(
        "redirect".into(),
        nfn_var("redirect", 1, |args| {
            crate::native::util::max_args(args, 2, "redirect")?;
            let url = crate::native::util::str_arg(args, 0, "redirect")?;
            let status = match args.get(1) {
                None | Some(Value::Nil) => 302,
                Some(Value::Int(n)) if (300..400).contains(n) => *n,
                Some(other) => return Err(format!("redirect: status must be 3xx, got {}", other.to_display_string())),
            };
            let mut headers = HashMap::new();
            headers.insert("location".to_string(), url);
            Ok(NativeObjectRef::new(ResponseValue { status, headers, body: String::new(), file: None }).to_value())
        }),
    );

    exports.insert("cors".into(), nfn_var("cors", 0, cors));
    exports.insert("securityHeaders".into(), nfn_var("securityHeaders", 0, security_headers));

    // file(path, { root, dotfiles, download, contentType, status }) — sent by the server
    // thread. A path never climbs with `..`; with `root` it is a name from outside the
    // program (a query, a header) that stays under that folder.
    exports.insert(
        "file".into(),
        nfn_var("file", 1, |args| {
            crate::native::util::max_args(args, 2, "file")?;
            let mut path = crate::native::util::str_arg(args, 0, "file")?;
            let mut status = 200;
            let mut headers = HashMap::new();
            let mut rooted = false;
            if let Some(Value::Map(o)) = args.get(1) {
                let o = o.borrow();
                if let Some(Value::Str(root)) = o.get("root") {
                    let dotfiles = o.get("dotfiles").is_some_and(|v| v.is_truthy());
                    if !dotfiles && path.split(['/', '\\']).any(|part| part.starts_with('.') && part != ".") {
                        return Err(io_err!("web.file: {}: no such file", path));
                    }
                    let inside = crate::native::util::contained(root, &path).map_err(|e| io_err!("web.file: {}", e))?;
                    path = crate::native::util::path_str(&inside);
                    rooted = true;
                }
                // download: "name" or true (the file's own name)
                let name = match o.get("download") {
                    Some(Value::Str(name)) => Some(name.to_string()),
                    Some(Value::Bool(true)) => std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()),
                    _ => None,
                };
                if let Some(name) = name {
                    headers.insert("content-disposition".to_string(), content_disposition(&name));
                }
                if let Some(Value::Str(ct)) = o.get("contentType") {
                    headers.insert("content-type".to_string(), ct.to_string());
                }
                if let Some(Value::Int(n)) = o.get("status") {
                    status = *n;
                }
            }
            if !rooted && path.split(['/', '\\']).any(|part| part == "..") {
                return Err(io_err!("web.file: {}: '..' is not allowed in a path (name the folder with {{ root }})", path));
            }
            if path.contains('\0') || !std::path::Path::new(&path).is_file() {
                return Err(io_err!("web.file: {}: no such file", path));
            }
            Ok(NativeObjectRef::new(ResponseValue { status, headers, body: String::new(), file: Some(PathBuf::from(path)) }).to_value())
        }),
    );

    // stream({ status, headers, contentType, highWaterMark }) — a response whose body
    // the program writes a piece at a time (native/io/stream.rs); return it from the handler
    exports.insert(
        "stream".into(),
        nfn_var("stream", 0, |args| {
            crate::native::util::max_args(args, 1, "web.stream")?;
            let mut status = 200;
            let mut limit = 1usize << 20;
            let mut headers = HashMap::new();
            headers.insert("content-type".to_string(), "application/octet-stream".to_string());
            match args.first() {
                None | Some(Value::Nil) => {}
                Some(Value::Map(o)) => {
                    let o = o.borrow();
                    match o.get("status") {
                        None | Some(Value::Nil) => {}
                        Some(Value::Int(n)) if (100..=599).contains(n) => status = *n,
                        Some(other) => return Err(format!("web.stream: status must be an int between 100 and 599, got {}", other.to_display_string())),
                    }
                    if let Some(Value::Str(t)) = o.get("contentType") {
                        headers.insert("content-type".to_string(), t.to_string());
                    }
                    if let Some(Value::Map(h)) = o.get("headers") {
                        for (k, v) in h.borrow().iter() {
                            headers.insert(k.to_lowercase(), v.to_display_string());
                        }
                    }
                    match o.get("highWaterMark") {
                        None | Some(Value::Nil) => {}
                        Some(Value::Int(n)) if *n > 0 => limit = *n as usize,
                        Some(other) => return Err(format!("web.stream: highWaterMark must be an int > 0, got {}", other.to_display_string())),
                    }
                }
                Some(other) => return Err(format!("web.stream: options must be a map, got '{}'", other.type_name())),
            }
            Ok(crate::native::stream::ResponseStreamValue::new(status, headers, limit))
        }),
    );

    // sse({ retry, headers }) — a Server-Sent Events stream; return it from the handler
    exports.insert(
        "sse".into(),
        nfn_var("sse", 0, |args| {
            crate::native::util::max_args(args, 1, "sse")?;
            let (tx, ready, rx) = fogu_http::body_stream();
            let mut headers = HashMap::new();
            headers.insert("content-type".to_string(), "text/event-stream; charset=utf-8".to_string());
            headers.insert("cache-control".to_string(), "no-cache".to_string());
            headers.insert("x-accel-buffering".to_string(), "no".to_string());
            if let Some(Value::Map(o)) = args.first() {
                let o = o.borrow();
                if let Some(Value::Int(ms)) = o.get("retry") {
                    let _ = tx.send(bytes::Bytes::from(format!("retry: {}\n\n", ms)));
                }
                if let Some(Value::Map(h)) = o.get("headers") {
                    for (k, v) in h.borrow().iter() {
                        headers.insert(k.to_lowercase(), v.to_display_string());
                    }
                }
            }
            Ok(NativeObjectRef::new(SseValue { tx, ready, rx: Some(rx), headers, sent: 0 }).to_value())
        }),
    );
    exports.insert(
        "logger".into(),
        nfn("logger", 0, |_| Ok(NativeObjectRef::new(Logger).to_value())),
    );

    ModuleValue {
        name: "fogu:web".into(),
        exports: RefCell::new(exports),
    }
}

/// `attachment; filename="…"` with an ASCII fallback, plus RFC 6266's
/// `filename*=UTF-8''…` when the name is not plain ASCII.
fn content_disposition(name: &str) -> String {
    let ascii: String = name.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() && c != '"' && c != '\\' { c } else { '_' }).collect();
    if ascii == name {
        return format!("attachment; filename=\"{}\"", name);
    }
    let mut enc = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) {
            enc.push(b as char);
        } else {
            enc.push_str(&format!("%{:02X}", b));
        }
    }
    format!("attachment; filename=\"{}\"; filename*=UTF-8''{}", ascii, enc)
}

// ================= SEGMENTS =================

#[derive(Clone)]
pub(crate) enum Segment {
    Literal(String),
    Param(String),
    Wildcard,
}

pub(crate) fn parse_path(path: &str) -> Vec<Segment> {
    // routes are compared with canonical (decoded) request paths: `/caf%C3%A9`
    // and `/café` name the same route
    let path = fogu_http::canonical_path(path).unwrap_or_else(|_| path.to_string());
    path.trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s == "*" {
                Segment::Wildcard
            } else if let Some(name) = s.strip_prefix(':') {
                Segment::Param(name.to_string())
            } else {
                Segment::Literal(s.to_string())
            }
        })
        .collect()
}

pub(crate) fn match_segments(pattern: &[Segment], path: &[&str]) -> Option<HashMap<Str, Value>> {
    let mut params = HashMap::new();
    let mut pi = 0;
    for seg in pattern {
        match seg {
            Segment::Wildcard => return Some(params),
            Segment::Literal(lit) => {
                if pi >= path.len() || path[pi] != lit {
                    return None;
                }
                pi += 1;
            }
            Segment::Param(name) => {
                if pi >= path.len() {
                    return None;
                }
                // the path is already decoded (`http::canonical_path`): decoding
                // again would turn `%252F` into a `/`
                params.insert(name.as_str().into(), Value::Str(path[pi].into()));
                pi += 1;
            }
        }
    }
    if pi != path.len() {
        return None;
    }
    Some(params)
}

use fogu_http::under_prefix;

pub(crate) use crate::native::util::url_decode;

/// `a=1&b=x%20y&flag` → `{ a: "1", b: "x y", flag: "" }`.
fn parse_query(q: &str) -> HashMap<Str, Value> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (Str::from(url_decode(k)), Value::Str(url_decode(v).into()))
        })
        .collect()
}

// ================= APP =================

#[derive(Clone)]
struct Route {
    method: String,
    segments: Vec<Segment>,
    middlewares: Vec<Value>,
    handler: Value,
}

#[derive(Default)]
struct AppState {
    routes: Vec<Route>,
    /// `(path prefix, middleware)`; the prefix is "" for global ones.
    middlewares: Vec<(String, Value)>,
    after: Vec<Value>,
    on_error: Vec<Value>,
    store: Rc<RefCell<HashMap<Str, Value>>>,
    statics: Vec<fogu_http::StaticMount>,
    /// the middleware prefixes, shared with the server thread (static files)
    guards: fogu_http::Guards,
    ws_routes: Vec<WsRoute>,
    /// fogu:topcoat shards (`POST /_tc/s/<name>`) and procedures (`POST /_tc/p/<name>`).
    shards: HashMap<String, Value>,
    procedures: HashMap<String, Value>,
    /// what `listen` returned, for `app.close()`
    servers: Vec<Value>,
}

/// Makes a shard rendered by a page reachable at `POST /_tc/s/<name>`.
/// The app a request's `ctx` belongs to: the one whose store it carries.
pub fn app_of_ctx(ctx: &Value) -> Option<u64> {
    let Value::Map(c) = ctx else { return None };
    let Some(Value::Map(store)) = c.borrow().get("store").cloned() else { return None };
    APPS.with(|a| a.borrow().iter().find(|(_, st)| Rc::ptr_eq(&st.borrow().store, &store)).map(|(id, _)| *id))
}

pub fn register_shard(app: u64, name: &str, func: Value) {
    if let Some(st) = APPS.with(|a| a.borrow().get(&app).cloned()) {
        st.borrow_mut().shards.insert(name.to_string(), func);
    }
}

#[derive(Clone)]
struct WsRoute {
    segments: Vec<Segment>,
    middlewares: Vec<Value>,
    handler: Value,
    protocols: Vec<String>,
}

thread_local! {
    /// Apps that are listening or have produced a handler, by id.
    static APPS: RefCell<HashMap<u64, Rc<RefCell<AppState>>>> = RefCell::new(HashMap::new());
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

const DISPATCH: &str = "__web_dispatch__";

pub struct AppValue {
    id: u64,
    state: Rc<RefCell<AppState>>,
}

impl AppValue {
    pub fn new() -> Self {
        let id = NEXT_ID.with(|n| {
            let id = n.get();
            n.set(id + 1);
            id
        });
        Self { id, state: Rc::new(RefCell::new(AppState::default())) }
    }

    /// Another handle to the same app, so calls can be chained.
    fn same(&self) -> Value {
        NativeObjectRef::new(AppValue { id: self.id, state: Rc::clone(&self.state) }).to_value()
    }

    /// Registers the app and returns its dispatch function.
    fn handler(&self) -> Value {
        APPS.with(|a| a.borrow_mut().insert(self.id, Rc::clone(&self.state)));
        nfn(&format!("{}#{}", DISPATCH, self.id), 1, |_| Ok(Value::Nil))
    }
}

fn is_callable(v: &Value) -> bool {
    matches!(v, Value::Fn(_) | Value::NativeFn(_) | Value::BoundMethod(_) | Value::StructBoundMethod(_))
        || matches!(v, Value::Object(o) if o.inner().borrow().methods().contains(&"handle"))
}

fn fn_arg(v: &Value, what: &str) -> Result<Value, String> {
    if is_callable(v) {
        Ok(v.clone())
    } else {
        Err(format!("{}: expected a function, got '{}'", what, v.type_name()))
    }
}

impl FoguObject for AppValue {
    fn name(&self) -> &str {
        "App"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "store" => Some(Value::Map(Rc::clone(&self.state.borrow().store))),
            _ => None,
        }
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "get" | "post" | "put" | "delete" | "patch" | "head" | "options" | "all" | "route" | "ws" | "use" => {
                register(method, args, &Target::App(Rc::clone(&self.state)))?;
                Ok(self.same())
            }

            "after" | "onError" => {
                if args.len() != 1 {
                    return Err(format!("{}(fn) expects 1 argument", method));
                }
                let f = fn_arg(&args[0], method)?;
                let mut st = self.state.borrow_mut();
                if method == "after" { st.after.push(f) } else { st.on_error.push(f) }
                drop(st);
                Ok(self.same())
            }

            "set" => {
                if args.len() != 2 {
                    return Err("set(key, value) expects 2 arguments".into());
                }
                match &args[0] {
                    Value::Str(k) => {
                        fogu_core::runtime::value::wr(&self.state.borrow().store)?.insert(k.into(), args[1].clone());
                        Ok(self.same())
                    }
                    other => Err(format!("set: key must be str, got '{}'", other.type_name())),
                }
            }

            // listen(8080 | "ip:port", { host = "127.0.0.1", maxBody = 10mb, quiet, tls: { cert, key } })
            "listen" => {
                let mut opts = fogu_http::ServerOptions {
                    statics: self.state.borrow().statics.clone(),
                    guards: self.state.borrow().guards.clone(),
                    ..Default::default()
                };
                match args.get(1) {
                    None | Some(Value::Nil) => {}
                    Some(Value::Map(o)) => {
                        let o = o.borrow();
                        // a misspelt option is an error, not a silent default
                        let mut keys: Vec<&Str> = o.keys().collect();
                        keys.sort();
                        for k in keys {
                            let v = &o[k];
                            if matches!(v, Value::Nil) {
                                continue;
                            }
                            match k.as_str() {
                                "host" => match v {
                                    Value::Str(h) => opts.host = h.to_string(),
                                    other => return Err(format!("listen: host must be a str, got '{}'", other.type_name())),
                                },
                                "socketio" => opts.socketio = Some(crate::native::socketio::web_mount(v)?),
                                // HTTPS: { tls: { cert, key } } (fogu:tls; tls.selfSigned for development)
                                _ => {
                                    if !opts.set(k, v, "listen")? {
                                        return Err(format!("listen: unknown option '{}' (host socketio {})", k, fogu_http::SERVER_OPTIONS));
                                    }
                                }
                            }
                        }
                    }
                    Some(other) => return Err(format!("listen: options must be a map, got '{}'", other.type_name())),
                }
                // a host in "ip:port" wins over the `host` option
                let (host, port) = fogu_http::listen_addr(args.first(), &opts.host, "listen")?;
                opts.host = host;
                let server = fogu_http::serve_from_native(port, self.handler(), opts)?;
                self.state.borrow_mut().servers.push(server.clone());
                Ok(server)
            }
            // close(): closes every server this app listens on (`server.close()` closes one)
            "close" => {
                crate::native::util::max_args(args, 0, "close")?;
                let servers = std::mem::take(&mut self.state.borrow_mut().servers);
                for s in servers {
                    if let Value::Object(o) = s {
                        o.call("close", &[])?;
                    }
                }
                Ok(Value::Nil)
            }

            // static(dir) · static(prefix, dir, { spa, index = "index.html", maxAge, dotfiles })
            "static" => {
                let (prefix, dir, o) = match args {
                    [Value::Str(d)] => ("/".to_string(), d.clone(), None),
                    [Value::Str(p), Value::Str(d)] => (p.to_string(), d.clone(), None),
                    [Value::Str(p), Value::Str(d), Value::Map(o)] => (p.to_string(), d.clone(), Some(o.borrow().clone())),
                    [Value::Str(d), Value::Map(o)] => ("/".to_string(), d.clone(), Some(o.borrow().clone())),
                    _ => return Err("static expects (dir), (prefix, dir) or (prefix, dir, options)".into()),
                };
                let dir = PathBuf::from(&dir);
                if !dir.is_dir() {
                    return Err(io_err!("static: {}: no such folder", dir.display()));
                }
                let o = o.unwrap_or_default();
                let max_age = match o.get("maxAge") {
                    None | Some(Value::Nil) => 0,
                    Some(Value::Int(n)) if *n >= 0 => *n as u64,
                    Some(Value::Duration(ns)) if *ns >= 0 => (*ns / 1_000_000_000) as u64,
                    Some(other) => return Err(format!("static: maxAge must be seconds or a duration, got {}", other.to_display_string())),
                };
                self.state.borrow_mut().statics.push(fogu_http::StaticMount {
                    prefix: if prefix.starts_with('/') { prefix } else { format!("/{}", prefix) },
                    dir: dir.canonicalize().unwrap_or(dir),
                    spa: o.get("spa").is_some_and(|v| v.is_truthy()),
                    index: match o.get("index") {
                        Some(Value::Str(i)) => i.to_string(),
                        _ => "index.html".into(),
                    },
                    max_age,
                    dotfiles: o.get("dotfiles").is_some_and(|v| v.is_truthy()),
                });
                Ok(self.same())
            }

            "handler" => Ok(self.handler()),

            // shard(tc.shard(...)) — also registered by the first page that renders it
            "shard" => {
                let (name, func) = match args {
                    [Value::Object(o)] if o.name() == "TopcoatShard" => (o.get("name").unwrap_or(Value::Nil).to_display_string(), o.get("handler").unwrap_or(Value::Nil)),
                    _ => return Err("shard expects a shard made with tc.shard(name, fn)".into()),
                };
                self.state.borrow_mut().shards.insert(name, func);
                Ok(self.same())
            }

            // procedure(name, fn(ctx, ...args)) — called from the browser with call(name, ...args)
            "procedure" => {
                let (name, f) = match args {
                    [Value::Str(n), f] => (n.clone(), fn_arg(f, "procedure")?),
                    _ => return Err("procedure expects (name, fn)".into()),
                };
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
                    return Err(format!("procedure: invalid name '{}' (letters, digits, _ - .)", name));
                }
                self.state.borrow_mut().procedures.insert(name.into_string(), f);
                Ok(self.same())
            }

            "routes" => {
                let names = self.state.borrow().routes.iter().map(route_name).collect();
                Ok(Value::List(Rc::new(RefCell::new(names))))
            }

            other => Err(format!("method '{}' does not exist on App", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec![
            "get", "post", "put", "delete", "patch", "head", "options", "all", "route", "use", "after", "onError", "set",
            "static", "ws", "handler", "listen", "close", "routes", "shard", "procedure",
        ]
    }
}

// ================= ROUTER =================

/// What an app or a router is given: a route, a middleware under a path prefix
/// ("" for every path) or a WebSocket route.
#[derive(Clone)]
enum Entry {
    Route(Route),
    Use(String, Value),
    Ws(WsRoute),
}

impl Entry {
    /// The same entry below `prefix`. A middleware's prefix is compared as text, so one
    /// below `:param` or `*` would never run: refused, not ignored (it may be what
    /// protects the routes).
    fn under(&self, prefix: &str) -> Result<Entry, String> {
        let mut segments = parse_path(prefix);
        let literal = segments.iter().all(|s| matches!(s, Segment::Literal(_)));
        Ok(match self {
            Entry::Route(r) => {
                segments.extend(r.segments.iter().cloned());
                Entry::Route(Route { segments, ..r.clone() })
            }
            Entry::Ws(r) => {
                segments.extend(r.segments.iter().cloned());
                Entry::Ws(WsRoute { segments, ..r.clone() })
            }
            Entry::Use(..) if !literal => {
                return Err(format!(
                    "use: a router with middlewares of its own cannot be mounted at '{}' (a prefix with ':' or '*'): give them to its routes",
                    prefix
                ))
            }
            Entry::Use(p, f) => {
                let parts: Vec<&str> = [prefix, p.as_str()].iter().map(|s| s.trim_matches('/')).filter(|s| !s.is_empty()).collect();
                let path = if parts.is_empty() { String::new() } else { format!("/{}", parts.join("/")) };
                Entry::Use(path, f.clone())
            }
        })
    }
}

#[derive(Default)]
struct RouterState {
    entries: Vec<Entry>,
    /// where it was mounted: what is added later goes there too
    mounts: Vec<(String, Target)>,
}

#[derive(Clone)]
enum Target {
    App(Rc<RefCell<AppState>>),
    Router(Rc<RefCell<RouterState>>),
}

impl Target {
    /// Whether `entry` can be added here and everywhere this is mounted.
    fn check(&self, entry: &Entry) -> Result<(), String> {
        if let Target::Router(r) = self {
            for (prefix, to) in &r.borrow().mounts {
                to.check(&entry.under(prefix)?)?;
            }
        }
        Ok(())
    }

    /// Adds an entry `check` accepted.
    fn add(&self, entry: Entry) -> Result<(), String> {
        match self {
            Target::App(app) => {
                let mut st = app.borrow_mut();
                match entry {
                    Entry::Route(r) => st.routes.push(r),
                    Entry::Ws(r) => st.ws_routes.push(r),
                    Entry::Use(prefix, f) => {
                        // the logger only observes: it does not keep static files from the fast path
                        let guards = !matches!(&f, Value::Object(o) if o.inner().borrow().methods().contains(&"after"));
                        if guards {
                            st.guards.write().unwrap_or_else(|e| e.into_inner()).push(prefix.clone());
                        }
                        st.middlewares.push((prefix, f));
                    }
                }
            }
            Target::Router(r) => {
                r.borrow_mut().entries.push(entry.clone());
                for (prefix, to) in &r.borrow().mounts {
                    to.add(entry.under(prefix)?)?;
                }
            }
        }
        Ok(())
    }

    /// Whether `router` is this one or one this is mounted in (directly or not).
    fn inside(&self, router: &Rc<RefCell<RouterState>>) -> bool {
        match self {
            Target::App(_) => false,
            Target::Router(r) => Rc::ptr_eq(r, router) || r.borrow().mounts.iter().any(|(_, to)| to.inside(router)),
        }
    }
}

/// The methods an app and a router share: `get` … `all`, `route`, `ws` and `use`.
fn register(method: &str, args: &[Value], to: &Target) -> Result<(), String> {
    if method == "route" {
        let entries = routes_of(args)?;
        for e in &entries {
            to.check(e)?;
        }
        return entries.into_iter().try_for_each(|e| to.add(e));
    }
    let entry = match method {
        // use(fn) · use("/prefix", fn) · use(router) · use("/prefix", router)
        "use" => {
            let (prefix, f) = match args {
                [f] => (String::new(), f),
                [Value::Str(p), f] => (p.to_string(), f),
                _ => return Err("use expects (fn), (prefix, fn) or (prefix, router)".into()),
            };
            if let Value::Object(o) = f {
                let router = match o.with_name(|n| n == "Router") {
                    true => o.inner().borrow().as_any().downcast_ref::<RouterValue>().map(|r| Rc::clone(&r.state)),
                    false => None,
                };
                if let Some(router) = router {
                    return mount(prefix, router, to);
                }
            }
            Entry::Use(prefix, fn_arg(f, "use")?)
        }
        // ws(path, ...middlewares, handler(ws, ctx), { protocols }?)
        "ws" => {
            let mut rest: Vec<Value> = args.to_vec();
            let protocols = match rest.last() {
                Some(Value::Map(o)) => {
                    let p = match o.borrow().get("protocols") {
                        Some(Value::List(l)) => l.borrow().iter().map(|v| v.to_display_string()).collect(),
                        _ => Vec::new(),
                    };
                    rest.pop();
                    p
                }
                _ => Vec::new(),
            };
            let (segments, middlewares, handler) = route_args("ws", &rest)?;
            Entry::Ws(WsRoute { segments, middlewares, handler, protocols })
        }
        _ => {
            let (segments, middlewares, handler) = route_args(method, args)?;
            let method = if method == "all" { "*".to_string() } else { method.to_uppercase() };
            Entry::Route(Route { method, segments, middlewares, handler })
        }
    };
    to.check(&entry)?;
    to.add(entry)
}

/// What `route` was given:
/// - `route("GET", path, ...middlewares, handler)`;
/// - `route({ method, path, handler, use })`, `method` a name or a list of them;
/// - `route({ "/path": handler, "/other": { GET: handler, POST: handler } })`.
fn routes_of(args: &[Value]) -> Result<Vec<Entry>, String> {
    const USAGE: &str = "route expects (method, path, ...middlewares, handler), ({ method, path, handler }) or ({ \"/path\": handler })";
    // any method: the program names it
    let method_of = |v: &Value| match v {
        Value::Str(m) if m.eq_ignore_ascii_case("all") => Ok("*".to_string()),
        Value::Str(m) if !m.is_empty() && m.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)) => Ok(m.to_uppercase()),
        other => Err(format!("route: method must be an HTTP method (\"GET\", \"all\"…), got {}", other.to_display_string())),
    };
    let route = |method: String, path: &str, middlewares: Vec<Value>, handler: Value| Entry::Route(Route { method, segments: parse_path(path), middlewares, handler });
    let o = match args {
        [Value::Map(o)] => o.borrow(),
        [m @ Value::Str(_), Value::Str(path), fns @ ..] if !fns.is_empty() => {
            let mut fns = fns.iter().map(|f| fn_arg(f, "route")).collect::<Result<Vec<_>, _>>()?;
            let handler = fns.pop().expect("one at least");
            return Ok(vec![route(method_of(m)?, path, fns, handler)]);
        }
        _ => return Err(USAGE.into()),
    };
    let mut keys: Vec<&Str> = o.keys().collect();
    keys.sort();
    // a map of paths
    if !keys.is_empty() && keys.iter().all(|k| k.starts_with('/')) {
        let mut out = Vec::new();
        for path in keys {
            match &o[path] {
                Value::Map(by) => {
                    let by = by.borrow();
                    let mut methods: Vec<&Str> = by.keys().collect();
                    methods.sort();
                    if let Some(m) = methods.iter().find(|m| !crate::native::serve::METHODS.contains(&m.as_str())) {
                        return Err(format!("route: '{}' of '{}' is not a method ({})", m, path, crate::native::serve::METHODS.join(" ")));
                    }
                    for m in methods {
                        out.push(route(m.to_string(), path, Vec::new(), fn_arg(&by[m], "route")?));
                    }
                }
                f => out.push(route("*".into(), path, Vec::new(), fn_arg(f, "route")?)),
            }
        }
        return Ok(out);
    }
    if let Some(k) = keys.iter().find(|k| !matches!(k.as_str(), "method" | "path" | "handler" | "use")) {
        return Err(format!("route: unknown option '{}' (method path handler use)", k));
    }
    let path = match o.get("path") {
        Some(Value::Str(p)) => p.clone(),
        _ => return Err(USAGE.into()),
    };
    let handler = fn_arg(o.get("handler").ok_or(USAGE)?, "route")?;
    let middlewares = match o.get("use") {
        None | Some(Value::Nil) => Vec::new(),
        Some(Value::List(l)) => l.borrow().iter().map(|f| fn_arg(f, "route: use")).collect::<Result<Vec<_>, _>>()?,
        Some(f) => vec![fn_arg(f, "route: use")?],
    };
    let methods = match o.get("method") {
        None | Some(Value::Nil) => vec!["GET".to_string()],
        Some(Value::List(l)) => l.borrow().iter().map(method_of).collect::<Result<Vec<_>, _>>()?,
        Some(m) => vec![method_of(m)?],
    };
    Ok(methods.into_iter().map(|m| route(m, &path, middlewares.clone(), handler.clone())).collect())
}

/// `(path, ...middlewares, handler)`
fn route_args(method: &str, args: &[Value]) -> Result<(Vec<Segment>, Vec<Value>, Value), String> {
    if args.len() < 2 {
        return Err(format!("{}(path, ...middlewares, handler) expects at least 2 arguments", method));
    }
    let path = match &args[0] {
        Value::Str(s) => s.clone(),
        other => return Err(format!("{}: path must be str, got '{}'", method, other.type_name())),
    };
    let mut fns = Vec::new();
    for a in &args[1..] {
        fns.push(fn_arg(a, method)?);
    }
    let handler = fns.pop().unwrap();
    Ok((parse_path(&path), fns, handler))
}

fn mount(prefix: String, router: Rc<RefCell<RouterState>>, to: &Target) -> Result<(), String> {
    if to.inside(&router) {
        return Err("use: a router cannot be mounted inside itself".into());
    }
    let entries = router.borrow().entries.iter().map(|e| e.under(&prefix)).collect::<Result<Vec<_>, _>>()?;
    for e in &entries {
        to.check(e)?;
    }
    for e in entries {
        to.add(e)?;
    }
    router.borrow_mut().mounts.push((prefix, to.clone()));
    Ok(())
}

/// `GET /users/:id`
fn route_name(r: &Route) -> Value {
    let path: Vec<String> = r
        .segments
        .iter()
        .map(|s| match s {
            Segment::Literal(l) => l.clone(),
            Segment::Param(p) => format!(":{}", p),
            Segment::Wildcard => "*".into(),
        })
        .collect();
    Value::Str(format!("{} /{}", r.method, path.join("/")).into())
}

/// `web.router()`: routes, middlewares and WebSockets to be mounted in an app (or in
/// another router) under a prefix.
#[derive(Default)]
pub struct RouterValue {
    state: Rc<RefCell<RouterState>>,
}

impl FoguObject for RouterValue {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn name(&self) -> &str {
        "Router"
    }

    fn get(&self, _: &str) -> Option<Value> {
        None
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "get" | "post" | "put" | "delete" | "patch" | "head" | "options" | "all" | "route" | "ws" | "use" => {
                register(method, args, &Target::Router(Rc::clone(&self.state)))?;
                Ok(NativeObjectRef::new(RouterValue { state: Rc::clone(&self.state) }).to_value())
            }
            "routes" => {
                crate::native::util::max_args(args, 0, "routes")?;
                let names = self.state.borrow().entries.iter().filter_map(|e| if let Entry::Route(r) = e { Some(route_name(r)) } else { None }).collect();
                Ok(Value::List(Rc::new(RefCell::new(names))))
            }
            "listen" | "handler" => Err(format!("a Router has no '{}': mount it in an app, app.use(\"/prefix\", router)", method)),
            other => Err(format!("method '{}' does not exist on Router", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["get", "post", "put", "delete", "patch", "head", "options", "all", "route", "ws", "use", "routes"]
    }
}

// ================= DISPATCH =================

/// Is this native function an app's dispatch function?
pub fn is_dispatch(name: &str) -> bool {
    name.starts_with(DISPATCH)
}

/// Called by the interpreter for a `__web_dispatch__#<id>` function: runs the
/// request through the app's pipeline and returns a `Response`.
pub fn dispatch(
    name: &str,
    req: &Value,
    interp: &Interpreter,
    env: Rc<RefCell<Environment>>,
) -> Result<Value, String> {
    // `app.handler()` takes a plain map: make it the same Request object a real
    // HTTP request is, so ctx.req.json()/form()/bytes() behave alike in tests
    let as_request = match test_request(req) {
        Ok(r) => r,
        Err(why) => return Ok(text_response(400, &format!("bad request: {}", why))),
    };
    let req = as_request.as_ref().unwrap_or(req);
    let id: u64 = name.rsplit('#').next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let state = APPS
        .with(|a| a.borrow().get(&id).cloned())
        .ok_or("web: this app has no handler (call app.handler() or app.listen())")?;

    // A request of the server: its fields are read once, straight from the
    // request (no intermediate values); the header names are already lower
    // case there. Anything else (a map given to `app.handler()` in a test
    // that `test_request` left as it was) goes field by field.
    let direct = match req {
        Value::Object(o) => {
            let rc = o.inner();
            let b = rc.borrow();
            b.as_any().downcast_ref::<fogu_http::RequestValue>().map(|r| {
                let headers: HashMap<Str, Value> = r
                    .headers
                    .iter()
                    .map(|(k, v)| {
                        let key = if k.bytes().any(|c| c.is_ascii_uppercase()) { Str::from(k.to_lowercase()) } else { Str::from(k.as_str()) };
                        (key, Value::Str(v.as_str().into()))
                    })
                    .collect();
                let method = if r.method.bytes().any(|c| c.is_ascii_lowercase()) { r.method.to_uppercase() } else { r.method.clone() };
                let body = Value::Str(String::from_utf8_lossy(&r.body).into_owned().into());
                (method, r.path.clone(), r.query.clone(), headers, r.upgrade, r.static_guard, body)
            })
        }
        _ => None,
    };
    // canonical already (`http::canonical_path`, by the server or `test_request`):
    // the router and every middleware see this same path; a decoded `?` is
    // part of it, the query is a field of its own
    let (mut method, path, query, headers, upgrade, static_guard, body) = match direct {
        Some(d) => d,
        None => {
            let headers: HashMap<Str, Value> = match req_field(req, "headers") {
                Some(Value::Map(h)) => h.borrow().iter().map(|(k, v)| (Str::from(k.to_lowercase()), v.clone())).collect(),
                _ => HashMap::new(),
            };
            (
                req_str(req, "method").unwrap_or_else(|| "GET".into()).to_uppercase(),
                req_str(req, "path").unwrap_or_else(|| "/".into()),
                req_str(req, "query"),
                headers,
                matches!(req_field(req, "upgrade"), Some(Value::Bool(true))),
                // a static file under a middleware's prefix: only the middlewares
                // run, then the server thread serves the file (`StaticPass`)
                false,
                req_field(req, "body").unwrap_or(Value::Str(String::new().into())),
            )
        }
    };
    let full_path = path.clone();
    // fogu:topcoat's browser runtime and stylesheet
    if let Some(r) = topcoat_asset(&method, &path) {
        return Ok(r);
    }
    let segments: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();

    // fogu:topcoat: a page rerun (POST of the signals, rendered as a GET),
    // a shard or a procedure
    let tc_mode = headers.get("x-topcoat").map(|v| v.to_display_string()).unwrap_or_default();
    let tc_body = || -> Value {
        match req_field(req, "body") {
            Some(Value::Str(b)) if !b.is_empty() => crate::native::json::parse_value(&b).unwrap_or(Value::Nil),
            _ => Value::Nil,
        }
    };
    let rerun = tc_mode == "rerun" && method == "POST";
    if rerun {
        method = "GET".into();
    }
    let special = match (method.as_str(), segments.as_slice()) {
        ("POST", ["_tc", "s", name]) => Some(TcCall::Shard(state.borrow().shards.get(*name).cloned())),
        ("POST", ["_tc", "p", name]) => Some(TcCall::Procedure(name.to_string(), state.borrow().procedures.get(*name).cloned())),
        _ => None,
    };
    // CSRF: shards, procedures and reruns change or reveal state with the
    // browser's cookies. The runtime always sends `x-topcoat`, which an HTML
    // form cannot send and a cross-site `fetch` can only send after a CORS
    // preflight; a request a browser marks as coming from another site is refused.
    if (special.is_some() || rerun) && (tc_mode.is_empty() || !same_site(&headers)) {
        eprintln!("[web] {} {}: refused (cross-site or without x-topcoat)", method, path);
        return Ok(json_response(403, &map(vec![("error", Value::Str("forbidden".into()))])));
    }

    // the route, its middlewares and the matching global middlewares
    let (route, global, after, on_error, store, ws_route, preflight, allow) = {
        let st = state.borrow();
        let ws_route = if upgrade {
            st.ws_routes.iter().find_map(|r| {
                match_segments(&r.segments, &segments).map(|p| (r.handler.clone(), r.middlewares.clone(), p, r.protocols.clone()))
            })
        } else {
            None
        };
        let route = if upgrade {
            ws_route.as_ref().map(|w| (w.0.clone(), w.1.clone(), w.2.clone()))
        } else {
            st.routes.iter().find_map(|r| {
            if r.method != "*" && r.method != method && !(method == "HEAD" && r.method == "GET") {
                return None;
            }
            match_segments(&r.segments, &segments).map(|p| (r.handler.clone(), r.middlewares.clone(), p))
            })
        };
        // a CORS preflight (OPTIONS + Access-Control-Request-Method) for a
        // route of another method runs that route's middlewares, so a
        // `web.cors()` given to the route itself can answer it
        let preflight: Vec<Value> = match (&route, method.as_str(), headers.get("access-control-request-method")) {
            (None, "OPTIONS", Some(wanted)) => {
                let wanted = wanted.to_display_string().to_uppercase();
                st.routes
                    .iter()
                    .filter(|r| r.method == "*" || r.method == wanted)
                    .find(|r| match_segments(&r.segments, &segments).is_some())
                    .map(|r| r.middlewares.clone())
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let global: Vec<Value> = st
            .middlewares
            .iter()
            .filter(|(prefix, _)| under_prefix(prefix, &path))
            .map(|(_, f)| f.clone())
            .collect();
        // no route for this method, but routes for others at this path: 405 with `Allow`
        // (RFC 9110 §15.5.6), not 404
        let mut allow: Vec<String> = Vec::new();
        if route.is_none() && !upgrade {
            for r in st.routes.iter().filter(|r| r.method != "*" && match_segments(&r.segments, &segments).is_some()) {
                for m in [r.method.as_str(), if r.method == "GET" { "HEAD" } else { "" }] {
                    if !m.is_empty() && !allow.iter().any(|a| a == m) {
                        allow.push(m.to_string());
                    }
                }
            }
            allow.sort();
        }
        (route, global, st.after.clone(), st.on_error.clone(), Rc::clone(&st.store), ws_route, preflight, allow)
    };
    let route = if static_guard { None } else { route };

    let set = map(vec![("status", Value::Nil), ("headers", map(vec![]))]);
    let ctx = map(vec![
        ("req", req.clone()),
        ("method", Value::Str(method.clone().into())),
        ("path", Value::Str(path.clone().into())),
        ("query", Value::Map(Rc::new(RefCell::new(query.as_deref().map(parse_query).unwrap_or_default())))),
        ("headers", Value::Map(Rc::new(RefCell::new(headers)))),
        ("body", body),
        (
            "params",
            match &route {
                Some((_, _, params)) => Value::Map(Rc::new(RefCell::new(params.clone()))),
                None => map(vec![]),
            },
        ),
        ("store", Value::Map(store)),
        ("set", set.clone()),
    ]);
    // fogu:topcoat's state of the request (`ctx.tc`) is made here only for
    // its own requests; any other gets it when something first asks for it
    // (`topcoat::ctx_state`), so a plain route does not pay for three maps
    let tc_req = if rerun || special.is_some() { tc_body() } else { Value::Nil };
    if rerun || special.is_some() {
        let tc = crate::native::topcoat::ctx_state(&ctx).expect("ctx is a map");
        tc.borrow_mut().insert("app".into(), Value::Int(id as i64));
        tc.borrow_mut().insert("rerun".into(), Value::Bool(rerun));
        if let Value::Map(b) = &tc_req {
            if let Some(Value::Map(sig)) = b.borrow().get("signals") {
                tc.borrow_mut().insert("input".into(), Value::Map(Rc::new(RefCell::new(sig.borrow().clone()))));
            }
            if let Some(p) = b.borrow().get("path") {
                tc.borrow_mut().insert("page".into(), p.clone());
            }
        }
    }

    // `return value, error(...)` counts as the error
    let run = |f: &Value, args: Vec<Value>| invoke(interp, &env, f, args).map(unpair);

    // middlewares → handler
    let mut ran: Vec<Value> = Vec::new();
    let mut outcome: Result<Option<Value>, Value> = Ok(None);
    let route_mws = route.as_ref().map(|r| r.1.clone()).unwrap_or(preflight);
    for mw in global.iter().chain(route_mws.iter()) {
        ran.push(mw.clone());
        match run(mw, vec![ctx.clone()]) {
            Ok(Value::Nil) => {}
            Ok(e @ Value::Error(_)) => {
                outcome = Err(e);
                break;
            }
            Ok(v) => {
                outcome = Ok(Some(v));
                break;
            }
            Err(e) => {
                outcome = Err(e);
                break;
            }
        }
    }
    // WebSocket: accept (101) and run the handler in its own task
    if let (Ok(None), Some((handler, _, _, protocols))) = (&outcome, &ws_route) {
        let headers_map = field_of(&ctx, "headers");
        outcome = Ok(Some(accept_websocket(interp, &env, handler.clone(), ctx.clone(), &headers_map, full_path.clone(), protocols, "web")?));
    }
    if upgrade && ws_route.is_none() {
        outcome = Ok(Some(text_response(404, "no websocket route")));
    }

    if let (Ok(None), Some(call)) = (&outcome, &special) {
        outcome = Ok(Some(match call {
            TcCall::Shard(None) | TcCall::Procedure(_, None) => text_response(404, "not found"),
            TcCall::Shard(Some(func)) => {
                let props = match &tc_req {
                    Value::Map(b) => b.borrow().get("props").cloned().unwrap_or_else(|| map(vec![])),
                    _ => map(vec![]),
                };
                match crate::native::topcoat::render_shard(interp, &env, func, &ctx, props) {
                    Ok(Ok(html)) => ndjson(200, crate::native::topcoat::frame(vec![("t", Value::Str("swap".into())), ("region", Value::Str(String::new().into())), ("html", Value::Str(html.into()))])),
                    Ok(Err(e)) => ndjson(200, error_frame(500, &err_message(&e))),
                    Err(e) => {
                        let msg = e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e).to_string();
                        eprintln!("[web] shard {}: {}", path, msg);
                        ndjson(200, error_frame(500, "internal error"))
                    }
                }
            }
            // the arguments are a JSON list (what the browser runtime sends);
            // anything else is refused before the function runs
            TcCall::Procedure(name, Some(_)) if !matches!(tc_req, Value::List(_)) => {
                let _ = name;
                json_response(400, &map(vec![("error", Value::Str("invalid procedure arguments (expected a JSON list)".into()))]))
            }
            TcCall::Procedure(name, Some(func)) => {
                let mut cargs = vec![ctx.clone()];
                if let Value::List(l) = &tc_req {
                    cargs.extend(l.borrow().iter().cloned());
                }
                // `return value, nil` answers the value; an error (alone or ending a tuple) answers it
                match run(func, cargs).map(Value::into_result) {
                    Ok(Err(e)) => json_response(200, &map(vec![("error", Value::Str(e.message.clone().into()))])),
                    Ok(Ok(v)) => json_response(200, &map(vec![("ok", v)])),
                    Err(e) => {
                        eprintln!("[web] procedure {}: {}", name, err_message(&e));
                        json_response(500, &map(vec![("error", Value::Str("internal error".into()))]))
                    }
                }
            }
        }));
    }

    if static_guard && matches!(outcome, Ok(None)) {
        outcome = Ok(Some(NativeObjectRef::new(StaticPass { headers: HashMap::new() }).to_value()));
    }
    if let Ok(None) = outcome {
        outcome = match &route {
            Some((handler, _, _)) => match run(handler, vec![ctx.clone()]) {
                Ok(e @ Value::Error(_)) => Err(e),
                Ok(v) => Ok(Some(v)),
                Err(e) => Err(e),
            },
            None if !allow.is_empty() && !static_guard => {
                let mut headers = HashMap::new();
                headers.insert("content-type".to_string(), "text/plain; charset=utf-8".to_string());
                headers.insert("allow".to_string(), allow.join(", "));
                Ok(Some(NativeObjectRef::new(ResponseValue { status: 405, headers, body: "method not allowed".into(), file: None }).to_value()))
            }
            None => Ok(Some(text_response(404, "not found"))),
        };
    }

    // errors → onError (the first one that returns a response)
    let mut response = match outcome {
        Ok(v) => v.unwrap_or(Value::Nil),
        Err(err) => {
            let mut handled = None;
            for h in &on_error {
                match run(h, vec![ctx.clone(), err.clone()]) {
                    Ok(Value::Nil) | Ok(Value::Error(_)) => {}
                    Ok(v) => {
                        handled = Some(v);
                        break;
                    }
                    Err(_) => {}
                }
            }
            handled.unwrap_or_else(|| {
                let msg = err_message(&err);
                // the detail is for the log only: it may hold internal paths,
                // queries or secrets (`app.onError` decides what a client sees)
                eprintln!("[web] {} {}: {}", method, path, msg);
                // a file web.file cannot serve (missing, hidden, outside its root) is not found
                if msg.starts_with("web.file: ") {
                    return text_response(404, "not found");
                }
                text_response(500, "internal error")
            })
        }
    };
    response = topcoat_response(response, &ctx, rerun);
    response = normalize_response(response, &set);

    // after hooks may replace the response
    for h in &after {
        match run(h, vec![ctx.clone(), response.clone()]) {
            Ok(Value::Nil) | Ok(Value::Error(_)) => {}
            Ok(v) => response = normalize_response(v, &set),
            Err(e) => eprintln!("[web] after hook: {}", err_message(&e)),
        }
    }
    response = apply_set(response, &set);

    // native middlewares with an `after` step (logger), innermost first
    for mw in ran.iter().rev() {
        if let Value::Object(o) = mw {
            if o.inner().borrow().methods().contains(&"after") {
                if let Ok(v @ Value::Object(_)) = o.call("after", &[ctx.clone(), response.clone()]) {
                    response = v;
                }
            }
        }
    }
    Ok(response)
}

/// Not a request a browser sent from another site: `Sec-Fetch-Site` is not
/// `cross-site`, and an `Origin` (when there is one) names this host.
/// Clients that are not browsers send neither and pass.
fn same_site(headers: &HashMap<Str, Value>) -> bool {
    let h = |k: &str| headers.get(k).map(|v| v.to_display_string());
    // modern browsers say it themselves (and it survives a proxy that rewrites Host)
    if let Some(site) = h("sec-fetch-site") {
        return !site.eq_ignore_ascii_case("cross-site");
    }
    match h("origin") {
        None => true,
        Some(origin) => {
            // `scheme://host[:port]` against the Host header
            let host = origin.split_once("://").map(|(_, rest)| rest).unwrap_or("");
            h("host").is_some_and(|own| !own.is_empty() && own.eq_ignore_ascii_case(host))
        }
    }
}

/// What a handler returned, read as `value, error` (`Value::into_result`): the
/// error of a tuple that ends in one, the value of `return value, nil`. A list is
/// never a pair: it is the answer.
fn unpair(v: Value) -> Value {
    match v.into_result() {
        Ok(v) => v,
        Err(e) => Value::Error(e),
    }
}

/// A `{ method, path, query, headers, body }` map → a `Request` object, its
/// path made canonical as the server does (`Err` when it is invalid: 400).
fn test_request(req: &Value) -> Result<Option<Value>, &'static str> {
    let Value::Map(m) = req else { return Ok(None) };
    let m = m.borrow();
    let text = |k: &str| m.get(k).filter(|v| !matches!(v, Value::Nil)).map(|v| v.to_display_string());
    let full = text("path").unwrap_or_else(|| "/".into());
    let (path, mut query) = match full.split_once('?') {
        Some((p, q)) => (p.to_string(), Some(q.to_string())),
        None => (full, None),
    };
    let path = fogu_http::canonical_path(&path)?;
    if let Some(q) = text("query") {
        query = Some(q);
    }
    let headers = match m.get("headers") {
        Some(Value::Map(h)) => h.borrow().iter().map(|(k, v)| (k.to_lowercase(), v.to_display_string())).collect(),
        _ => HashMap::new(),
    };
    let body = match m.get("body") {
        None | Some(Value::Nil) => Vec::new(),
        // a map is sent as JSON, a list of bytes as bytes, anything else as text
        Some(v @ Value::Map(_)) => crate::native::json::stringify_value(v).into_bytes(),
        Some(v @ Value::List(_)) => crate::native::util::bytes_of(v, "handler body").unwrap_or_else(|_| crate::native::json::stringify_value(v).into_bytes()),
        Some(v @ Value::Buffer(_)) => crate::native::util::bytes_of(v, "handler body").unwrap_or_default(),
        Some(v) => v.to_display_string().into_bytes(),
    };
    Ok(Some(
        NativeObjectRef::new(fogu_http::RequestValue {
            method: text("method").unwrap_or_else(|| "GET".into()).to_uppercase(),
            path,
            query,
            headers,
            body,
            spool: None,
            upgrade: matches!(m.get("upgrade"), Some(Value::Bool(true))),
            remote: text("remote").unwrap_or_else(|| "127.0.0.1:0".into()),
            static_guard: false,
            http2: false,
            params: None,
            upgraded: None,
        })
        .to_value(),
    ))
}

/// A fogu:topcoat request to a server function.
enum TcCall {
    Shard(Option<Value>),
    Procedure(String, Option<Value>),
}

fn ndjson(status: i64, body: String) -> Value {
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), "application/x-ndjson".to_string());
    headers.insert("cache-control".to_string(), "no-store".to_string());
    NativeObjectRef::new(ResponseValue { status, headers, body, file: None }).to_value()
}

fn error_frame(status: i64, message: &str) -> String {
    crate::native::topcoat::frame(vec![("t", Value::Str("error".into())), ("status", Value::Int(status)), ("message", Value::Str(message.to_string().into()))])
}

/// `GET /_tc/runtime.js` and `/_tc/ui.css`.
fn topcoat_asset(method: &str, path: &str) -> Option<Value> {
    if method != "GET" && method != "HEAD" {
        return None;
    }
    let (body, ctype) = match path {
        "/_tc/runtime.js" => (crate::native::topcoat::RUNTIME_JS, "text/javascript; charset=utf-8"),
        "/_tc/ui.css" => (crate::native::topcoat::UI_CSS, "text/css; charset=utf-8"),
        "/_tc/shadcn.css" => (crate::native::topcoat::SHADCN_CSS, "text/css; charset=utf-8"),
        _ => return None,
    };
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), ctype.to_string());
    headers.insert("cache-control".to_string(), "public, max-age=3600".to_string());
    Some(NativeObjectRef::new(ResponseValue { status: 200, headers, body: body.to_string(), file: None }).to_value())
}

/// `Html` results become HTML responses carrying the page's signals; a rerun
/// answers with Topcoat frames (snapshot, redirect or error).
fn topcoat_response(resp: Value, ctx: &Value, rerun: bool) -> Value {
    let html = crate::native::topcoat::as_html(&resp).or_else(|| match (&resp, rerun) {
        (Value::Str(s), true) if content_type_of(s).starts_with("text/html") => Some(s.to_string()),
        _ => None,
    });
    if let Some(h) = html {
        let h = crate::native::topcoat::with_signals(h, ctx);
        if rerun {
            return ndjson(200, crate::native::topcoat::frame(vec![("t", Value::Str("snapshot".into())), ("html", Value::Str(h.into()))]));
        }
        let status = match field_of(&field_of(ctx, "set"), "status") {
            Value::Int(n) => n,
            _ => 200,
        };
        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "text/html; charset=utf-8".to_string());
        return NativeObjectRef::new(ResponseValue { status, headers, body: h, file: None }).to_value();
    }
    if rerun {
        if let Value::Object(o) = &resp {
            if o.name() == "Response" {
                let status = match o.get("status") {
                    Some(Value::Int(n)) => n,
                    _ => 200,
                };
                let location = match o.get("headers") {
                    Some(Value::Map(h)) => h.borrow().get("location").map(|v| v.to_display_string()),
                    _ => None,
                };
                if let (300..=399, Some(loc)) = (status, location) {
                    return ndjson(200, crate::native::topcoat::frame(vec![("t", Value::Str("redirect".into())), ("location", Value::Str(loc.into()))]));
                }
                if status >= 400 {
                    let body = match o.get("body") {
                        Some(Value::Str(b)) => b,
                        _ => String::new().into(),
                    };
                    return ndjson(200, error_frame(status, &body));
                }
            }
        }
    }
    resp
}

/// Calls a Fogu function, or the `handle` method of a native middleware
/// (which may wait cooperatively, e.g. jwt fetching its keys).
/// A runtime error comes back as `Err(error value)`.
fn invoke(interp: &Interpreter, env: &Rc<RefCell<Environment>>, f: &Value, args: Vec<Value>) -> Result<Value, Value> {
    let r = match f {
        // only jwt's may wait (for its keys): the others stay on the direct call
        Value::Object(o) if o.with_name(|n| n == "JwtMiddleware") => interp.call_native_method(o, "handle", &args),
        Value::Object(o) => o.call("handle", &args),
        _ => interp.call_value(f.clone(), args, Rc::clone(env)),
    };
    r.map_err(|e| {
        let message = e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e).to_string();
        Value::Error(Rc::new(ErrorValue { message, cause: Value::Nil, trace: Vec::new() }))
    })
}

pub(crate) fn err_message(e: &Value) -> String {
    match e {
        Value::Error(e) => e.message.clone(),
        other => other.to_display_string(),
    }
}

/// Reads a request field from a `Request` object or a plain map.
fn req_field(v: &Value, field: &str) -> Option<Value> {
    match v {
        Value::Object(o) => o.get(field),
        Value::Map(m) => m.borrow().get(field).cloned(),
        _ => None,
    }
}

fn req_str(v: &Value, field: &str) -> Option<String> {
    match req_field(v, field) {
        Some(Value::Str(s)) => Some(s.into_string()),
        _ => None,
    }
}

fn content_type_of(s: &str) -> &'static str {
    // simple HTML: starts with `<` and contains a `>`
    if s.trim_start().starts_with('<') && s.contains('>') {
        "text/html; charset=utf-8"
    } else {
        "text/plain; charset=utf-8"
    }
}

/// Any handler result → `Response` (`ctx.set.status` applies to plain values).
fn normalize_response(v: Value, set: &Value) -> Value {
    if let Value::Object(o) = &v {
        if o.with_name(is_special) {
            return v;
        }
    }
    let status = match field_of(set, "status") {
        Value::Int(n) => n,
        _ => 200,
    };
    if let Value::Buffer(_) = &v {
        return fogu_http::BytesResponse::octets(&v);
    }
    let (ctype, body) = match v {
        Value::Nil => ("text/plain; charset=utf-8", String::new()),
        Value::Str(s) => (content_type_of(&s), s.to_string()),
        other => ("application/json", crate::native::json::stringify_value(&other)),
    };
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), ctype.to_string());
    // a str guessed to be HTML: the browser must not guess something else (S09)
    if ctype.starts_with("text/html") {
        headers.insert("x-content-type-options".to_string(), "nosniff".to_string());
    }
    let status = if status == 200 && body.is_empty() { 204 } else { status };
    NativeObjectRef::new(ResponseValue { status, headers, body, file: None }).to_value()
}

/// Adds `ctx.set.headers` to the response.
fn apply_set(resp: Value, set: &Value) -> Value {
    let extra = match field_of(set, "headers") {
        Value::Map(h) if !h.borrow().is_empty() => h,
        _ => return resp,
    };
    let Value::Object(o) = &resp else { return resp };
    // web responses, streams and accepts are changed in place
    if o.with_name(is_special) {
        let inner = o.inner();
        let mut b = inner.borrow_mut();
        let any = b.as_any_mut();
        let target = if let Some(r) = any.downcast_mut::<ResponseValue>() {
            Some(&mut r.headers)
        } else if let Some(s) = any.downcast_mut::<SseValue>() {
            Some(&mut s.headers)
        } else if let Some(p) = any.downcast_mut::<StaticPass>() {
            Some(&mut p.headers)
        } else if let Some(r) = any.downcast_mut::<crate::native::stream::ResponseStreamValue>() {
            Some(&mut r.headers)
        } else if let Some(r) = any.downcast_mut::<crate::native::http::BytesResponse>() {
            // (`web.bytes(…)`: rebuilt as a text response below, its body was lost)
            Some(&mut r.headers)
        } else {
            any.downcast_mut::<WsAccept>().map(|w| &mut w.headers)
        };
        if let Some(h) = target {
            for (k, v) in extra.borrow().iter() {
                h.insert(k.to_lowercase(), v.to_display_string());
            }
            drop(b);
            return resp;
        }
    }
    let status = match o.get("status") {
        Some(Value::Int(n)) => n,
        _ => 200,
    };
    let body = match o.get("body") {
        Some(Value::Str(s)) => s,
        _ => String::new().into(),
    };
    let mut headers: HashMap<String, String> = match o.get("headers") {
        Some(Value::Map(h)) => h.borrow().iter().map(|(k, v)| (k.to_string(), v.to_display_string())).collect(),
        _ => HashMap::new(),
    };
    for (k, v) in extra.borrow().iter() {
        headers.insert(k.to_lowercase(), v.to_display_string());
    }
    NativeObjectRef::new(ResponseValue { status, headers, body: body.into_string(), file: None }).to_value()
}

fn field_of(v: &Value, k: &str) -> Value {
    match v {
        Value::Map(m) => m.borrow().get(k).cloned().unwrap_or(Value::Nil),
        _ => Value::Nil,
    }
}

pub fn text_response(status: i64, body: &str) -> Value {
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), "text/plain; charset=utf-8".to_string());
    NativeObjectRef::new(ResponseValue { status, headers, body: body.to_string(), file: None }).to_value()
}

pub(crate) fn response(status: i64, body: &str, headers: &[(&str, &str)]) -> Value {
    let headers = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    NativeObjectRef::new(ResponseValue { status, headers, body: body.to_string(), file: None }).to_value()
}

pub(crate) fn file_response(path: PathBuf, cache: &str) -> Value {
    let headers = HashMap::from([("cache-control".to_string(), cache.to_string())]);
    NativeObjectRef::new(ResponseValue { status: 200, headers, body: String::new(), file: Some(path) }).to_value()
}

pub(crate) fn error_value(message: &str) -> Value {
    Value::Error(Rc::new(ErrorValue { message: message.to_string(), cause: Value::Nil, trace: Vec::new() }))
}

pub fn json_response(status: i64, body: &Value) -> Value {
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), "application/json".to_string());
    let body = crate::native::json::stringify_value(body);
    NativeObjectRef::new(ResponseValue { status, headers, body, file: None }).to_value()
}

/// `ctx.set.headers[name] = value` from native middleware.
/// A `Set-Cookie` line into `ctx.set.headers` (several cookies stay several lines).
fn add_set_cookie(ctx: &Value, line: String, what: &str) -> Result<Value, String> {
    match field_of(&field_of(ctx, "set"), "headers") {
        Value::Map(h) => {
            crate::native::cookies::add_to(&mut *fogu_core::runtime::value::wr(&h)?, line);
            Ok(Value::Nil)
        }
        _ => Err(format!("{}: expects the ctx of a fogu:web handler", what)),
    }
}

pub fn set_header(ctx: &Value, name: &str, value: &str) {
    if let Value::Map(h) = field_of(&field_of(ctx, "set"), "headers") {
        match h.try_borrow_mut() {
            Ok(mut h) => {
                h.insert(name.into(), Value::Str(value.to_string().into()));
            }
            // `const h = ctx.set.headers` in a handler: the map can no longer change
            Err(_) => eprintln!("fogu:web: the header '{}' was not set: a const holds ctx.set.headers", name),
        }
    }
}

// ================= NATIVE MIDDLEWARES =================

/// `web.cors({ origin, methods, headers, credentials, maxAge })`.
struct Cors {
    origin: String,
    methods: String,
    headers: String,
    credentials: bool,
    max_age: Option<i64>,
}

fn cors(args: &[Value]) -> Result<Value, String> {
    crate::native::util::max_args(args, 1, "cors")?;
    let opts = match args.first() {
        None | Some(Value::Nil) => HashMap::new(),
        Some(Value::Map(m)) => m.borrow().clone(),
        Some(other) => return Err(format!("cors(options?) expects a map, got '{}'", other.type_name())),
    };
    let s = |k: &str, d: &str| -> String {
        match opts.get(k) {
            Some(Value::Str(s)) => s.to_string(),
            Some(Value::List(l)) => l.borrow().iter().map(|v| v.to_display_string()).collect::<Vec<_>>().join(", "),
            _ => d.to_string(),
        }
    };
    // any origin together with credentials would let every site read the answers a
    // visitor's cookies unlock: credentials need the origins named
    let credentials = opts.get("credentials").is_some_and(|v| v.is_truthy());
    if credentials && s("origin", "*").split(',').any(|o| o.trim() == "*") {
        return Err("cors: credentials need the allowed origins listed (origin: [\"https://app.example\"]), not '*'".to_string());
    }
    Ok(NativeObjectRef::new(Cors {
        origin: s("origin", "*"),
        methods: s("methods", "GET, POST, PUT, PATCH, DELETE, OPTIONS"),
        headers: s("headers", "Content-Type, Authorization"),
        credentials,
        max_age: match opts.get("maxAge") {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        },
    })
    .to_value())
}

impl FoguObject for Cors {
    fn name(&self) -> &str {
        "Middleware"
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        if method != "handle" {
            return Err(format!("method '{}' does not exist on cors middleware", method));
        }
        let ctx = args.first().cloned().unwrap_or(Value::Nil);
        // with a list of origins, echo the request origin when allowed
        let req_origin = || match field_of(&field_of(&ctx, "headers"), "origin") {
            Value::Nil => String::new(),
            v => v.to_display_string(),
        };
        // named origins (one or several): the request's own, when it is one of them —
        // any other origin gets no CORS header at all
        let origin = if self.origin != "*" {
            let req_origin = req_origin();
            if self.origin.split(',').any(|o| o.trim() == req_origin) { req_origin } else { String::new() }
        } else {
            self.origin.clone()
        };
        if !origin.is_empty() {
            set_header(&ctx, "access-control-allow-origin", &origin);
            if origin != "*" {
                set_header(&ctx, "vary", "Origin");
            }
            // (never for an origin that is not on the list)
            if self.credentials {
                set_header(&ctx, "access-control-allow-credentials", "true");
            }
        }
        if field_of(&ctx, "method").to_display_string() == "OPTIONS" {
            set_header(&ctx, "access-control-allow-methods", &self.methods);
            set_header(&ctx, "access-control-allow-headers", &self.headers);
            if let Some(age) = self.max_age {
                set_header(&ctx, "access-control-max-age", &age.to_string());
            }
            // preflight: answered here
            let mut headers = HashMap::new();
            headers.insert("content-length".to_string(), "0".to_string());
            return Ok(NativeObjectRef::new(ResponseValue { status: 204, headers, body: String::new(), file: None }).to_value());
        }
        Ok(Value::Nil)
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["handle"]
    }
}

/// `web.securityHeaders({ csp, frame, referrer, hsts })` (S16): the headers a site
/// exposed to the Internet sends with every answer — no type sniffing, no framing by
/// other sites, no referrer to other origins — plus a Content-Security-Policy and HSTS
/// when asked for (HSTS only means something over HTTPS). Each value may be replaced
/// with a str, or left out with `false`.
struct SecurityHeaders {
    headers: Vec<(&'static str, String)>,
}

fn security_headers(args: &[Value]) -> Result<Value, String> {
    crate::native::util::max_args(args, 1, "securityHeaders")?;
    let opts = match args.first() {
        None | Some(Value::Nil) => HashMap::new(),
        Some(Value::Map(m)) => m.borrow().clone(),
        Some(other) => return Err(format!("securityHeaders(options?) expects a map, got '{}'", other.type_name())),
    };
    let mut headers = vec![("x-content-type-options", "nosniff".to_string())];
    // a default, replaced by a str, dropped with `false` (an unknown option is a mistake)
    for k in opts.keys() {
        if !matches!(&**k, "frame" | "referrer" | "csp" | "hsts" | "coop") {
            return Err(format!("securityHeaders: unknown option '{}' (expected frame, referrer, coop, csp, hsts)", k));
        }
    }
    let pick = |key: &str, default: Option<&str>| -> Result<Option<String>, String> {
        match opts.get(key) {
            None => Ok(default.map(str::to_string)),
            Some(Value::Bool(false)) | Some(Value::Nil) => Ok(None),
            Some(Value::Bool(true)) => Ok(default.map(str::to_string)),
            Some(Value::Str(s)) => Ok(Some(s.to_string())),
            Some(other) => Err(format!("securityHeaders: '{}' must be a str or false, got '{}'", key, other.type_name())),
        }
    };
    if let Some(v) = pick("frame", Some("DENY"))? {
        headers.push(("x-frame-options", v));
    }
    if let Some(v) = pick("referrer", Some("strict-origin-when-cross-origin"))? {
        headers.push(("referrer-policy", v));
    }
    if let Some(v) = pick("coop", Some("same-origin"))? {
        headers.push(("cross-origin-opener-policy", v));
    }
    // off unless given: a policy that is too strict breaks the site's own scripts
    if let Some(v) = pick("csp", Some("default-src 'self'; frame-ancestors 'none'; object-src 'none'"))? {
        if opts.contains_key("csp") {
            headers.push(("content-security-policy", v));
        }
    }
    match opts.get("hsts") {
        None | Some(Value::Bool(false)) | Some(Value::Nil) => {}
        Some(Value::Bool(true)) => headers.push(("strict-transport-security", "max-age=31536000; includeSubDomains".to_string())),
        Some(Value::Str(s)) => headers.push(("strict-transport-security", s.to_string())),
        Some(other) => return Err(format!("securityHeaders: 'hsts' must be a bool or a str, got '{}'", other.type_name())),
    }
    Ok(NativeObjectRef::new(SecurityHeaders { headers }).to_value())
}

impl FoguObject for SecurityHeaders {
    fn name(&self) -> &str {
        "Middleware"
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        if method != "handle" {
            return Err(format!("method '{}' does not exist on securityHeaders middleware", method));
        }
        let ctx = args.first().cloned().unwrap_or(Value::Nil);
        for (k, v) in &self.headers {
            set_header(&ctx, k, v);
        }
        Ok(Value::Nil)
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["handle"]
    }
}

/// `web.logger()`: prints `GET /path 200 1.2ms` when the response is ready.
struct Logger;

impl FoguObject for Logger {
    fn name(&self) -> &str {
        "Middleware"
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        let ctx = args.first().cloned().unwrap_or(Value::Nil);
        match method {
            "handle" => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_micros() as i64)
                    .unwrap_or(0);
                if let Value::Map(c) = &ctx {
                    if let Ok(mut c) = c.try_borrow_mut() {
                        c.insert("__start_us".into(), Value::Int(now));
                    }
                }
                Ok(Value::Nil)
            }
            "after" => {
                let start = match field_of(&ctx, "__start_us") {
                    Value::Int(n) => n,
                    _ => 0,
                };
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_micros() as i64)
                    .unwrap_or(0);
                let status = match args.get(1) {
                    Some(Value::Object(o)) => o.get("status").map(|s| s.to_display_string()).unwrap_or_default(),
                    _ => String::new(),
                };
                println!(
                    "{} {} {} {:.1}ms",
                    field_of(&ctx, "method").to_display_string(),
                    field_of(&ctx, "path").to_display_string(),
                    status,
                    (now - start) as f64 / 1000.0
                );
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on logger middleware", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["handle", "after"]
    }
}

// ================= TYPES =================

pub struct ResponseValue {
    pub status: i64,
    pub headers: HashMap<String, String>,
    pub body: String,
    /// `web.file`: the server thread sends this file
    pub file: Option<PathBuf>,
}

/// The values a handler may return that are not turned into JSON: responses,
/// streams, accepted upgrades.
fn is_special(name: &str) -> bool {
    matches!(name, "Response" | "SseStream" | "WsAccept" | "StaticPass" | "ResponseStream" | "ReadStream" | "HttpStream" | "BytesResponse")
}

/// The payload of special responses for the server thread (see `http::send_response`).
pub fn take_special(o: &NativeObjectRef) -> Option<fogu_http::PlainResponse> {
    // only these types can be downcast (others do not implement `as_any`)
    if !o.with_name(is_special) {
        return None;
    }
    let inner = o.inner();
    let mut b = inner.borrow_mut();
    let any = b.as_any_mut();
    if let Some(r) = any.downcast_mut::<fogu_http::BytesResponse>() {
        return Some(fogu_http::PlainResponse {
            status: r.status,
            headers: std::mem::take(&mut r.headers),
            body: std::mem::take(&mut r.body),
            file: None,
            stream: None,
            upgrade: None,
            serve_static: false,
        });
    }
    if let Some(r) = any.downcast_mut::<ResponseValue>() {
        // straight to what the server sends: no map of values built from the
        // headers and turned back into headers
        return Some(fogu_http::PlainResponse {
            status: r.status,
            headers: r.headers.clone(),
            body: if r.file.is_some() { Vec::new() } else { r.body.as_bytes().to_vec() },
            file: r.file.clone(),
            stream: None,
            upgrade: None,
            serve_static: false,
        });
    }
    if let Some(s) = any.downcast_mut::<SseValue>() {
        let rx = s.rx.take()?;
        return Some(fogu_http::PlainResponse { status: 200, headers: s.headers.clone(), body: Vec::new(), file: None, stream: Some(rx), upgrade: None, serve_static: false });
    }
    if let Some(p) = any.downcast_mut::<StaticPass>() {
        return Some(fogu_http::PlainResponse { status: 200, headers: p.headers.clone(), body: Vec::new(), file: None, stream: None, upgrade: None, serve_static: true });
    }
    if let Some(w) = any.downcast_mut::<WsAccept>() {
        let tx = w.tx.take()?;
        return Some(fogu_http::PlainResponse { status: 101, headers: w.headers.clone(), body: Vec::new(), file: None, stream: None, upgrade: Some(tx), serve_static: false });
    }
    if let Some(r) = any.downcast_mut::<crate::native::stream::ResponseStreamValue>() {
        let rx = r.rx.take()?;
        return Some(fogu_http::PlainResponse { status: r.status, headers: r.headers.clone(), body: Vec::new(), file: None, stream: Some(rx), upgrade: None, serve_static: false });
    }
    drop(b);
    // a readable returned as it is: its bytes are the body
    let (rx, ctype) = crate::native::stream::readable_body(o)?;
    let mut headers = HashMap::new();
    headers.insert("content-type".to_string(), ctype.unwrap_or_else(|| "application/octet-stream".into()));
    Some(fogu_http::PlainResponse { status: 200, headers, body: Vec::new(), file: None, stream: Some(rx), upgrade: None, serve_static: false })
}

/// `web.sse()`: `send(data, { event, id })`, `comment(text)`, `close()`, field `open`.
pub struct SseValue {
    tx: tokio::sync::mpsc::UnboundedSender<bytes::Bytes>,
    /// tells the server a chunk is queued (dropped after `tx`: the end too)
    ready: std::sync::Arc<fogu_http::StreamReady>,
    rx: Option<fogu_http::BodyStream>,
    headers: HashMap<String, String>,
    sent: i64,
}

impl FoguObject for SseValue {
    fn name(&self) -> &str {
        "SseStream"
    }

    fn get(&self, field: &str) -> Option<Value> {
        Some(match field {
            "open" => Value::Bool(!self.tx.is_closed()),
            "sent" => Value::Int(self.sent),
            "status" => Value::Int(200),
            "headers" => map(self.headers.iter().map(|(k, v)| (k.as_str(), Value::Str(v.clone().into()))).collect()),
            _ => return None,
        })
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        let push = |s: &mut Self, text: String| -> Result<Value, String> {
            s.tx.send(bytes::Bytes::from(text)).map_err(|_| io_err!("sse: the client disconnected"))?;
            s.ready.signal();
            Ok(Value::Nil)
        };
        match method {
            // send(data, { event, id }): str as is, other values as JSON
            "send" => {
                crate::native::util::max_args(args, 2, "send")?;
                let data = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    Some(v) => crate::native::json::stringify_value(v).into(),
                    None => String::new().into(),
                };
                let mut out = String::new();
                if let Some(Value::Map(o)) = args.get(1) {
                    let o = o.borrow();
                    if let Some(e) = o.get("event").filter(|v| !matches!(v, Value::Nil)) {
                        out.push_str(&format!("event: {}\n", e.to_display_string().replace('\n', " ")));
                    }
                    if let Some(i) = o.get("id").filter(|v| !matches!(v, Value::Nil)) {
                        out.push_str(&format!("id: {}\n", i.to_display_string().replace('\n', " ")));
                    }
                }
                for line in data.split('\n') {
                    out.push_str(&format!("data: {}\n", line.trim_end_matches('\r')));
                }
                out.push('\n');
                self.sent += 1;
                push(self, out)
            }
            // comment(text): keeps idle connections alive
            "comment" => {
                let text = match args.first() {
                    Some(v) => v.to_display_string(),
                    None => String::new(),
                };
                push(self, format!(": {}\n\n", text.replace('\n', " ")))
            }
            "close" => {
                let (tx, _) = tokio::sync::mpsc::unbounded_channel();
                self.tx = tx; // dropping the sender ends the response
                self.ready.signal();
                Ok(Value::Nil)
            }
            other => Err(format!("method '{}' does not exist on SseStream (send comment close)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["send", "comment", "close"]
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// "Serve the static file": the middlewares let a guarded static file through (internal).
pub struct StaticPass {
    headers: HashMap<String, String>,
}

impl FoguObject for StaticPass {
    fn name(&self) -> &str {
        "StaticPass"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(200)),
            "headers" => Some(map(self.headers.iter().map(|(k, v)| (k.as_str(), Value::Str(v.clone().into()))).collect())),
            _ => None,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Accepts a WebSocket upgrade: the 101 answer to return, and `handler(ws, arg)` in its own
/// task once the server hands over the connection (`app.ws` routes, `ws.upgrade` in an
/// `http.serve` handler). `protocols`: the subprotocols accepted (empty: the first offered).
pub(crate) fn accept_websocket(
    interp: &Interpreter,
    env: &Rc<RefCell<Environment>>,
    handler: Value,
    arg: Value,
    headers_src: &Value,
    full_path: String,
    protocols: &[String],
    label: &'static str,
) -> Result<Value, String> {
    let run = move |it: &Interpreter, conn: Value, env: Rc<RefCell<Environment>>| {
        if let Err(e) = it.call_value(handler, vec![conn, arg], env) {
            eprintln!("[{}] websocket handler: {}", label, e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e));
        }
    };
    accept_socket(interp, env, headers_src, full_path, protocols, Box::new(run))
}

/// What runs with an accepted connection, in its own task.
pub(crate) type SocketTask = Box<dyn FnOnce(&Interpreter, Value, Rc<RefCell<Environment>>)>;

/// The 101 answer; `run` gets the connection once the server has sent it.
pub(crate) fn accept_socket(
    interp: &Interpreter,
    env: &Rc<RefCell<Environment>>,
    headers_src: &Value,
    full_path: String,
    protocols: &[String],
    run: SocketTask,
) -> Result<Value, String> {
    let requested: Vec<String> = match headers_src {
        Value::Map(h) => h
            .borrow()
            .get("sec-websocket-protocol")
            .map(|v| v.to_display_string().split(',').map(|p| p.trim().to_string()).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let chosen = if protocols.is_empty() {
        requested.first().cloned()
    } else {
        requested.iter().find(|p| protocols.contains(p)).cloned()
    };
    let (tx, rx) = std_mpsc::channel::<crate::native::websocket::WsIo>();
    let mut headers = HashMap::new();
    if let Some(p) = &chosen {
        headers.insert("sec-websocket-protocol".to_string(), p.clone());
    }
    let raw_headers: Vec<(String, String)> = match headers_src {
        Value::Map(h) => h.borrow().iter().map(|(k, v)| (k.to_string(), v.to_display_string())).collect(),
        _ => Vec::new(),
    };
    let host = raw_headers.iter().find(|(k, _)| k == "host").map(|(_, v)| v.clone()).unwrap_or_default();
    let url = format!("ws://{}{}", host, full_path);
    let (env2, path2) = (Rc::clone(env), full_path);
    interp.spawn_task(Box::new(move |it| {
        // the server sends the upgraded connection (and wakes us) once the 101 is out
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut sock: Option<Option<crate::native::websocket::WsIo>> = None;
        let guard = sched::IoGuard::new();
        sched::wait_until(|| {
            if sock.is_none() {
                match rx.try_recv() {
                    Ok(s) => sock = Some(Some(s)),
                    Err(std_mpsc::TryRecvError::Disconnected) => sock = Some(None),
                    Err(std_mpsc::TryRecvError::Empty) if Instant::now() >= deadline => sock = Some(None),
                    Err(std_mpsc::TryRecvError::Empty) => sched::add_timer(deadline),
                }
            }
            sock.is_some()
        })?;
        drop(guard);
        let Some(Some(tcp)) = sock else { return Ok(()) };
        let conn = crate::native::websocket::server_conn(tcp, url, path2, raw_headers, chosen);
        run(it, conn, env2);
        Ok(())
    }))?;
    Ok(NativeObjectRef::new(WsAccept { tx: Some(tx), headers }).to_value())
}

/// `ws.upgrade(req, (ws, req) => …, { protocols })` in an `http.serve` handler: the 101
/// answer to return; the handler runs in its own task with the connection.
pub fn intercept_upgrade(callee: &Value, args: &[Value], interp: &Interpreter, env: &Rc<RefCell<Environment>>) -> Option<Result<Value, String>> {
    let Value::NativeFn(f) = callee else { return None };
    if f.name != "websocket.upgrade" {
        return None;
    }
    Some((|| {
        crate::native::util::max_args(args, 3, "upgrade")?;
        let req = args.first().cloned().unwrap_or(Value::Nil);
        let handler = match args.get(1) {
            Some(h @ (Value::Fn(_) | Value::NativeFn(_))) => h.clone(),
            Some(other) => return Err(format!("upgrade: the handler must be a function, got '{}'", other.type_name())),
            None => return Err("upgrade: expects the request and a handler (ws, req) => …".into()),
        };
        let protocols: Vec<String> = match args.get(2) {
            None | Some(Value::Nil) => Vec::new(),
            Some(Value::Map(m)) => match m.borrow().get("protocols") {
                None | Some(Value::Nil) => Vec::new(),
                Some(Value::List(l)) => l.borrow().iter().map(|v| v.to_display_string()).collect(),
                Some(other) => return Err(format!("upgrade: protocols must be a list, got '{}'", other.type_name())),
            },
            Some(other) => return Err(format!("upgrade: options must be a map, got '{}'", other.type_name())),
        };
        if !matches!(req_field(&req, "upgrade"), Some(Value::Bool(true))) {
            return Ok(Value::Error(Rc::new(crate::runtime::value::ErrorValue {
                message: "websocket.upgrade: the request does not ask for a WebSocket".into(),
                cause: Value::Nil,
                trace: Vec::new(),
            })));
        }
        let headers = req_field(&req, "headers").unwrap_or(Value::Nil);
        let path = req_str(&req, "path").unwrap_or_else(|| "/".into());
        accept_websocket(interp, env, handler, req, &headers, path, &protocols, "http")
    })())
}

/// The 101 answer of a WebSocket route (internal).
pub struct WsAccept {
    tx: Option<std_mpsc::Sender<crate::native::websocket::WsIo>>,
    headers: HashMap<String, String>,
}

impl FoguObject for WsAccept {
    fn name(&self) -> &str {
        "WsAccept"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(101)),
            "headers" => Some(map(self.headers.iter().map(|(k, v)| (k.as_str(), Value::Str(v.clone().into()))).collect())),
            _ => None,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl FoguObject for ResponseValue {
    fn name(&self) -> &str {
        "Response"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "status" => Some(Value::Int(self.status)),
            // a `web.file` answer read by the program (a test through `app.handler()`):
            // the file's text — the server itself sends the file, never this
            "body" => Some(match &self.file {
                Some(path) => Value::Str(String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned().into()),
                None => Value::Str(self.body.clone().into()),
            }),
            "headers" => {
                let mut m = HashMap::new();
                for (k, v) in &self.headers {
                    m.insert(Str::from(k.as_str()), Value::Str(v.clone().into()));
                }
                Some(Value::Map(Rc::new(RefCell::new(m))))
            }
            _ => None,
        }
    }

    fn call(&mut self, method: &str, _args: &[Value]) -> Result<Value, String> {
        match method {
            "json" => crate::native::json::parse_value(&self.body).map_err(|e| io_err!("json: {}", e)),
            // the body as bytes (the file of a `web.file` answer, exactly)
            "bytes" => match &self.file {
                Some(path) => std::fs::read(path).map(Value::buffer).map_err(|e| io_err!("bytes: {}: {}", path.display(), e)),
                None => Ok(Value::buffer(self.body.as_bytes().to_vec())),
            },
            other => Err(format!("method '{}' does not exist on Response (json bytes)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["json", "bytes"]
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
    use super::{parse_query, under_prefix, url_decode};
    use crate::runtime::value::Value;

    #[test]
    fn helpers() {
        assert_eq!(url_decode("a%20b+c%2F"), "a b c/");
        assert_eq!(url_decode("100%"), "100%");
        assert!(under_prefix("/admin", "/admin"));
        assert!(under_prefix("/admin/", "/admin/x"));
        assert!(!under_prefix("/admin", "/administrator"));
        let q = parse_query("a=1&b=x%20y&flag");
        assert!(matches!(q.get("b"), Some(Value::Str(s)) if s == "x y"));
        assert!(matches!(q.get("flag"), Some(Value::Str(s)) if s.is_empty()));
    }
}
