//! `http.serve({ port, routes, fetch, websocket, error, development })`: a server described by
//! one map — routes by path, WebSockets as callbacks with topics, and HTML pages with the
//! files they load.
//!
//! The requests come to one native function (`__http_routes__#id`), which the interpreter
//! gives back here (`host.rs`): it finds the route and calls its handler with `(req, server)`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ahash::AHashMap as HashMap;

use crate::native::http as fogu_http;
use crate::native::math::nfn;
use crate::native::util::{max_args, str_arg};
use crate::native::web::{self, match_segments, parse_path, Segment};
use crate::native::{FoguObject, NativeObjectRef};
use crate::runtime::environment::Environment;
use crate::runtime::interpreter::Interpreter;
use crate::runtime::value::{Value, ERR_VALUE_PREFIX};

const DISPATCH: &str = "__http_routes__";
pub(crate) const METHODS: &[&str] = &["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"];
/// The paths of the development client.
const DEV_FILES: &str = "/_fogu/dev";
const DEV_CONSOLE: &str = "/_fogu/console";

/// What a route answers with.
enum Answer {
    /// a handler, or a value sent as it is
    One(Value),
    /// `{ GET: …, POST: … }`
    ByMethod(Vec<(String, Value)>),
    Page(Page),
}

struct Route {
    segments: Vec<Segment>,
    answer: Answer,
}

struct Served {
    routes: Vec<Route>,
    fetch: Option<Value>,
    error: Option<Value>,
    dev: Option<Dev>,
    /// the files the pages load, by URL
    files: BTreeMap<String, PathBuf>,
    server: RefCell<Value>,
}

#[derive(Clone, Copy)]
struct Dev {
    reload: bool,
    console: bool,
    /// differs after a restart of the program: the pages reload
    boot: u32,
}

thread_local! {
    static SERVED: RefCell<HashMap<u64, Rc<Served>>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

pub fn is_dispatch(name: &str) -> bool {
    name.starts_with(DISPATCH)
}

fn is_fn(v: &Value) -> bool {
    matches!(v, Value::Fn(_) | Value::NativeFn(_) | Value::BoundMethod(_) | Value::StructBoundMethod(_))
}

fn function(v: &Value, what: &str) -> Result<Value, String> {
    if is_fn(v) {
        Ok(v.clone())
    } else {
        Err(format!("serve: {} must be a function, got '{}'", what, v.type_name()))
    }
}

/// `f` with as many of `args` as it takes: `(req) => …` and `(req, server) => …` both work.
fn args_for(f: &Value, mut args: Vec<Value>) -> Vec<Value> {
    if let Value::Fn(f) = f {
        if !f.params.last().is_some_and(|p| p.starts_with("...")) {
            args.truncate(f.params.len());
        }
    }
    args
}

/// `http.serve({ … })`
pub fn serve(options: &Value) -> Result<Value, String> {
    let Value::Map(o) = options else {
        return Err(format!("serve expects (port, handler) or a map of options, got '{}'", options.type_name()));
    };
    let o = o.borrow();
    let mut opts = fogu_http::ServerOptions::default();
    let mut port = 3000u16;
    let (mut routes, mut fetch, mut error, mut sockets, mut dev) = (Vec::new(), None, None, None, None);
    let mut keys: Vec<_> = o.keys().collect();
    keys.sort();
    for k in keys {
        let v = &o[k];
        if matches!(v, Value::Nil) {
            continue;
        }
        match k.as_str() {
            "port" => {
                port = match v {
                    Value::Int(p) if (0..=65535).contains(p) => *p as u16,
                    other => return Err(format!("serve: port must be 0..65535 (0 picks a free one), got {}", other.to_display_string())),
                }
            }
            "host" => match v {
                Value::Str(h) => opts.host = h.to_string(),
                other => return Err(format!("serve: host must be a str, got '{}'", other.type_name())),
            },
            "routes" => routes = read_routes(v)?,
            "fetch" => fetch = Some(function(v, "fetch")?),
            "error" => error = Some(function(v, "error")?),
            "websocket" => sockets = Some(Rc::new(Sockets::read(v)?)),
            "development" => dev = read_dev(v)?,
            _ => {
                if !opts.set(k, v, "serve")? {
                    return Err(format!("serve: unknown option '{}' (port host routes fetch websocket error development {})", k, fogu_http::SERVER_OPTIONS));
                }
            }
        }
    }
    if routes.is_empty() && fetch.is_none() {
        return Err("serve: give it routes or fetch".into());
    }
    let mut files = BTreeMap::new();
    for r in &routes {
        if let Answer::Page(p) = &r.answer {
            p.files(&r.segments, &mut files)?;
        }
    }
    // an exact segment before a parameter, a parameter before `*`, whatever the order given
    routes.sort_by_cached_key(|r| r.segments.iter().map(|s| match s { Segment::Literal(_) => 0u8, Segment::Param(_) => 1, Segment::Wildcard => 2 }).collect::<Vec<_>>());

    let id = NEXT.with(|n| n.replace(n.get() + 1));
    let served = Rc::new(Served { routes, fetch, error, dev, files, server: RefCell::new(Value::Nil) });
    let server = fogu_http::serve_from_native(port, nfn(&format!("{}#{}", DISPATCH, id), 1, |_| Ok(Value::Nil)), opts)?;
    if let Value::Object(s) = &server {
        fogu_http::set_sockets(s, sockets);
    }
    *served.server.borrow_mut() = server.clone();
    SERVED.with(|s| s.borrow_mut().insert(id, served));
    Ok(server)
}

fn read_routes(v: &Value) -> Result<Vec<Route>, String> {
    let Value::Map(m) = v else { return Err(format!("serve: routes must be a map, got '{}'", v.type_name())) };
    let m = m.borrow();
    let mut paths: Vec<_> = m.keys().collect();
    paths.sort();
    let mut routes = Vec::new();
    for path in paths {
        if !path.starts_with('/') {
            return Err(format!("serve: a route starts with '/', got '{}'", path));
        }
        let answer = match &m[path] {
            Value::Nil => return Err(format!("serve: the route '{}' is nil", path)),
            Value::Map(by) if !by.borrow().is_empty() && by.borrow().keys().all(|k| METHODS.contains(&k.as_str())) => {
                let by = by.borrow();
                let mut list: Vec<(String, Value)> = by.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
                list.sort_by(|a, b| a.0.cmp(&b.0));
                Answer::ByMethod(list)
            }
            Value::Str(s) => match crate::runtime::module::page_of(s) {
                Some(file) => Answer::Page(Page { file, text: s.to_string() }),
                None => Answer::One(Value::Str(s.clone())),
            },
            other => Answer::One(other.clone()),
        };
        routes.push(Route { segments: parse_path(path), answer });
    }
    Ok(routes)
}

fn read_dev(v: &Value) -> Result<Option<Dev>, String> {
    let boot = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() ^ d.as_secs() as u32).unwrap_or(0);
    match v {
        Value::Bool(on) => Ok(on.then_some(Dev { reload: true, console: true, boot })),
        Value::Map(m) => {
            let m = m.borrow();
            let mut dev = Dev { reload: true, console: true, boot };
            for (k, v) in m.iter() {
                match k.as_str() {
                    "hmr" => dev.reload = v.is_truthy(),
                    "console" => dev.console = v.is_truthy(),
                    other => return Err(format!("serve: unknown development option '{}' (hmr console)", other)),
                }
            }
            Ok(Some(dev))
        }
        other => Err(format!("serve: development must be a bool or a map, got '{}'", other.type_name())),
    }
}

/// A request of a server made by [`serve`].
pub fn dispatch(name: &str, req: &Value, it: &Interpreter, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
    let id: u64 = name.rsplit('#').next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let served = SERVED.with(|s| s.borrow().get(&id).cloned()).ok_or("serve: this server is not known here")?;
    let Value::Object(request) = req else { return Err("serve: expected a request".into()) };
    let field = |k: &str| request.get(k).map(|v| v.to_display_string()).unwrap_or_default();
    let (method, path) = (field("method"), field("path"));
    let segments: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();

    let mut handler = None;
    for route in &served.routes {
        let Some(params) = match_segments(&route.segments, &segments) else { continue };
        fogu_http::set_params(request, params);
        match &route.answer {
            Answer::One(v) => handler = Some(v.clone()),
            Answer::ByMethod(by) => {
                let of = |m: &str| by.iter().find(|(k, _)| k == m).map(|(_, v)| v.clone());
                handler = of(&method).or_else(|| if method == "HEAD" { of("GET") } else { None });
                if handler.is_none() {
                    let mut allow: Vec<&str> = by.iter().map(|(k, _)| k.as_str()).collect();
                    if allow.contains(&"GET") && !allow.contains(&"HEAD") {
                        allow.push("HEAD");
                        allow.sort();
                    }
                    return Ok(web::response(405, "method not allowed", &[("content-type", "text/plain; charset=utf-8"), ("allow", &allow.join(", "))]));
                }
            }
            Answer::Page(page) => {
                if method != "GET" && method != "HEAD" {
                    return Ok(web::response(405, "method not allowed", &[("content-type", "text/plain; charset=utf-8"), ("allow", "GET, HEAD")]));
                }
                return Ok(page.answer(served.dev));
            }
        }
        break;
    }
    if handler.is_none() {
        if let Some(r) = served.file(&method, &path, req) {
            return Ok(r);
        }
        handler = served.fetch.clone();
    }
    let Some(handler) = handler else { return Ok(web::text_response(404, "not found")) };
    if !is_fn(&handler) {
        return Ok(handler);
    }
    let server = served.server.borrow().clone();
    let out = fogu_http::call_contained(it, handler.clone(), args_for(&handler, vec![req.clone(), server]), Rc::clone(env));
    // `server.upgrade(req)` was accepted: what the handler returned does not matter
    if let Some((data, sockets)) = fogu_http::take_upgrade(request) {
        return sockets.accept(request, data, it, env);
    }
    let failed = match out {
        Ok(v) => match v.into_result() {
            Ok(v) => return Ok(v),
            Err(e) => Value::Error(e),
        },
        Err(e) => web::error_value(e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e)),
    };
    match &served.error {
        Some(f) => {
            eprintln!("[http] {} {}: {}", method, path, web::err_message(&failed));
            it.call_value(f.clone(), vec![failed], Rc::clone(env))
        }
        None => Ok(failed), // logged and answered 500 by `http::answer`
    }
}

// ================= PAGES =================

/// An HTML page given as a route: `import home from "./index.html"`.
struct Page {
    file: PathBuf,
    /// as it was imported: for an executable that runs without the file
    text: String,
}

/// The relative files a text names: `src="…"` and `href="…"` of a page, `url(…)` and
/// `@import "…"` of a stylesheet, `import … from "…"` of a script.
fn references(text: &str, ext: &str) -> Vec<String> {
    thread_local! {
        static RE: [regex::Regex; 3] = [
            regex::Regex::new(r#"(?i)\b(?:src|href)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("a valid pattern"),
            regex::Regex::new(r#"(?i)(?:url\(\s*["']?([^"')]+)["']?\s*\)|@import\s+["']([^"']+)["'])"#).expect("a valid pattern"),
            regex::Regex::new(r#"(?:\bfrom\s*|\bimport\s*\(?\s*)(?:"([^"\n]+)"|'([^'\n]+)')"#).expect("a valid pattern"),
        ];
    }
    let kind = match ext {
        "html" | "htm" => 0,
        "css" => 1,
        "js" | "mjs" => 2,
        _ => return Vec::new(),
    };
    RE.with(|re| {
        re[kind]
            .captures_iter(text)
            .filter_map(|c| c.get(1).or(c.get(2)).map(|m| m.as_str().trim().split(['?', '#']).next().unwrap_or("").to_string()))
            // a script's `import "lodash"` is not a file
            .filter(|r| !r.is_empty() && !r.contains(':') && !r.starts_with("//") && (kind != 2 || r.starts_with(['.', '/'])))
            .collect()
    })
}

fn extension(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

impl Page {
    fn read(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap_or_else(|_| self.text.clone())
    }

    /// The files this page loads, and what they load, by URL. Only what is named, inside
    /// the page's folder: nothing else of the folder is served.
    fn files(&self, at: &[Segment], out: &mut BTreeMap<String, PathBuf>) -> Result<(), String> {
        let Some(root) = self.file.parent().and_then(|d| d.canonicalize().ok()) else { return Ok(()) };
        // the URL's folder: a browser resolves `./app.js` of `/a/b` as `/a/app.js`
        let base: Vec<String> = at.iter().take(at.len().saturating_sub(1)).map(|s| match s { Segment::Literal(l) => l.clone(), _ => "*".into() }).collect();
        let mut todo = vec![(base, root.clone(), self.read(), "html".to_string(), self.file.clone())];
        while let Some((url_dir, dir, text, ext, named_in)) = todo.pop() {
            for r in references(&text, &ext) {
                let (mut url, mut file) = if r.starts_with('/') { (Vec::new(), root.clone()) } else { (url_dir.clone(), dir.clone()) };
                for part in r.split('/') {
                    match part {
                        "" | "." => {}
                        ".." => {
                            url.pop();
                            file.pop();
                        }
                        p => {
                            url.push(p.to_string());
                            file.push(p);
                        }
                    }
                }
                let Ok(real) = file.canonicalize() else { continue };
                let hidden = real.strip_prefix(&root).map_or(true, |inner| inner.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')));
                if hidden || !real.is_file() {
                    continue;
                }
                let ext = extension(&real);
                if matches!(ext.as_str(), "ts" | "tsx" | "jsx") {
                    return Err(format!(
                        "serve: {} loads {}: Fogu does not compile TypeScript or JSX; build it first (Vite, esbuild…) and load the result",
                        crate::runtime::module::display_path(&named_in),
                        r
                    ));
                }
                // another page is a route of its own
                if ext == "html" || ext == "htm" {
                    continue;
                }
                if out.insert(format!("/{}", url.join("/")), real.clone()).is_none() && matches!(ext.as_str(), "css" | "js" | "mjs") {
                    url.pop();
                    let text = std::fs::read_to_string(&real).unwrap_or_default();
                    todo.push((url, real.parent().unwrap_or(&root).to_path_buf(), text, ext, real));
                }
            }
        }
        Ok(())
    }

    fn answer(&self, dev: Option<Dev>) -> Value {
        let mut text = self.read();
        if let Some(d) = dev.filter(|d| d.reload || d.console) {
            let script = format!("<script>{}</script>\n", DEV_CLIENT.replace("$RELOAD", &d.reload.to_string()).replace("$CONSOLE", &d.console.to_string()));
            match text.to_ascii_lowercase().rfind("</head>") {
                Some(i) => text.insert_str(i, &script),
                None => text.insert_str(0, &script),
            }
        }
        web::response(200, &text, &[("content-type", "text/html; charset=utf-8"), ("cache-control", "no-cache"), ("x-content-type-options", "nosniff")])
    }
}

/// Text of a browser for the terminal: no control characters (an escape sequence would
/// act on the terminal), and not without end.
fn printable(s: &str) -> String {
    s.chars().take(4000).map(|c| if c.is_control() && c != '\n' && c != '\t' { ' ' } else { c }).collect()
}

impl Served {
    /// A file of a page, or the development client's requests.
    fn file(&self, method: &str, path: &str, req: &Value) -> Option<Value> {
        let Some(dev) = self.dev else {
            let file = self.files.get(path).filter(|_| matches!(method, "GET" | "HEAD"))?;
            return Some(web::file_response(file.clone(), "no-cache"));
        };
        // (read again: the page may name another file since it was served)
        let files = || {
            let mut files = BTreeMap::new();
            for r in &self.routes {
                if let Answer::Page(p) = &r.answer {
                    let _ = p.files(&r.segments, &mut files);
                }
            }
            files
        };
        if path == DEV_CONSOLE && method == "POST" && dev.console {
            let body = match req {
                // the header makes a page of another site ask first (a CORS preflight, refused here)
                Value::Object(o) if matches!(o.call("header", &[Value::str("x-fogu-dev")]), Ok(Value::Str(_))) => o.call("json", &[]).ok(),
                _ => None,
            };
            let Some(Value::Map(m)) = body else { return Some(web::text_response(403, "forbidden")) };
            let m = m.borrow();
            let text = |k: &str| m.get(k).map(|v| printable(&v.to_display_string())).unwrap_or_default();
            println!("[browser] {}: {}", text("level"), text("text"));
            return Some(web::response(204, "", &[]));
        }
        if path == DEV_FILES && method == "GET" && dev.reload {
            let stamp = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
            let mut all = HashMap::new();
            all.insert("boot".into(), Value::Int(dev.boot as i64));
            for r in &self.routes {
                if let Answer::Page(p) = &r.answer {
                    all.insert(format!("page {}", p.file.file_name().unwrap_or_default().to_string_lossy()).as_str().into(), Value::Int(stamp(&p.file)));
                }
            }
            for (url, f) in files() {
                all.insert(url.as_str().into(), Value::Int(stamp(&f)));
            }
            return Some(web::json_response(200, &Value::Map(Rc::new(RefCell::new(all)))));
        }
        let file = files().remove(path).filter(|_| matches!(method, "GET" | "HEAD"))?;
        Some(web::file_response(file, "no-store"))
    }
}

/// Runs in the pages of a server in development: asks which files changed — a stylesheet
/// is loaded again in place, anything else reloads the page — and sends the console here.
const DEV_CLIENT: &str = r#"(() => {
  if ($CONSOLE) {
    const send = (level, args) => {
      const text = args.map((a) => { if (a instanceof Error) return a.stack || String(a); if (typeof a === "string") return a; try { return JSON.stringify(a) ?? String(a) } catch { return String(a) } }).join(" ");
      fetch("/_fogu/console", { method: "POST", keepalive: true, headers: { "content-type": "application/json", "x-fogu-dev": "1" }, body: JSON.stringify({ level, text: text.slice(0, 4000) }) }).catch(() => {});
    };
    for (const level of ["log", "info", "warn", "error", "debug"]) {
      const real = console[level].bind(console);
      console[level] = (...args) => { real(...args); send(level, args); };
    }
    addEventListener("error", (e) => send("error", [e.error || e.message]));
    addEventListener("unhandledrejection", (e) => send("error", ["unhandled rejection:", e.reason]));
  }
  if ($RELOAD) {
    let last = null;
    const look = async () => {
      try {
        const now = await (await fetch("/_fogu/dev", { cache: "no-store" })).json();
        const changed = last ? [...new Set([...Object.keys(now), ...Object.keys(last)])].filter((k) => now[k] !== last[k]) : [];
        last = now;
        if (changed.some((k) => !k.endsWith(".css"))) return location.reload();
        if (changed.length) {
          for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
            const url = new URL(link.href);
            if (url.origin !== location.origin) continue;
            url.searchParams.set("_fogu", Date.now());
            link.href = url;
          }
        }
      } catch {}
      setTimeout(look, 400);
    };
    look();
  }
})()"#;

// ================= WEBSOCKETS =================

/// The WebSockets of a server: `websocket: { open(ws), message(ws, data), close(ws, code, reason) }`.
pub struct Sockets {
    open: Option<Value>,
    message: Option<Value>,
    close: Option<Value>,
    protocols: Vec<String>,
    /// who subscribed to each topic, by socket
    topics: RefCell<HashMap<String, BTreeMap<u64, NativeObjectRef>>>,
    next: Cell<u64>,
}

impl Sockets {
    fn read(v: &Value) -> Result<Sockets, String> {
        let Value::Map(m) = v else { return Err(format!("serve: websocket must be a map, got '{}'", v.type_name())) };
        let mut s = Sockets { open: None, message: None, close: None, protocols: Vec::new(), topics: Default::default(), next: Cell::new(1) };
        for (k, v) in m.borrow().iter() {
            match (k.as_str(), v) {
                (_, Value::Nil) => {}
                ("open", f) => s.open = Some(function(f, "websocket.open")?),
                ("message", f) => s.message = Some(function(f, "websocket.message")?),
                ("close", f) => s.close = Some(function(f, "websocket.close")?),
                ("protocols", Value::List(l)) => s.protocols = l.borrow().iter().map(|v| v.to_display_string()).collect(),
                ("protocols", other) => return Err(format!("serve: websocket.protocols must be a list, got '{}'", other.type_name())),
                (other, _) => return Err(format!("serve: unknown websocket option '{}' (open message close protocols)", other)),
            }
        }
        Ok(s)
    }

    /// Sends to a topic's subscribers, but `except`; how many it was sent to.
    pub fn publish(&self, topic: &str, data: &Value, except: Option<u64>) -> i64 {
        let to: Vec<NativeObjectRef> = match self.topics.borrow().get(topic) {
            Some(subs) => subs.iter().filter(|(id, _)| Some(**id) != except).map(|(_, c)| c.clone()).collect(),
            None => return 0,
        };
        // (one that closed meanwhile leaves its topics when its task sees it)
        to.iter().filter(|c| c.call("send", std::slice::from_ref(data)).is_ok()).count() as i64
    }

    pub fn subscribers(&self, topic: &str) -> i64 {
        self.topics.borrow().get(topic).map_or(0, |s| s.len() as i64)
    }

    fn leave(&self, id: u64, topic: &str) -> bool {
        let mut topics = self.topics.borrow_mut();
        let Some(subs) = topics.get_mut(topic) else { return false };
        let was = subs.remove(&id).is_some();
        if subs.is_empty() {
            topics.remove(topic);
        }
        was
    }

    /// The 101 of an upgraded request; its callbacks run in a task of their own.
    fn accept(self: Rc<Self>, request: &NativeObjectRef, data: Value, it: &Interpreter, env: &Rc<RefCell<Environment>>) -> Result<Value, String> {
        let headers = request.get("headers").unwrap_or(Value::Nil);
        let path = request.get("path").map(|v| v.to_display_string()).unwrap_or_default();
        let remote = request.get("remote").unwrap_or(Value::Nil);
        let me = Rc::clone(&self);
        web::accept_socket(it, env, &headers, path, &self.protocols, Box::new(move |it, conn, env| {
            let Value::Object(conn) = conn else { return };
            let id = me.next.replace(me.next.get() + 1);
            let topics = Rc::new(RefCell::new(BTreeSet::new()));
            let ws = NativeObjectRef::new(SocketValue { id, conn: conn.clone(), data, remote, topics: Rc::clone(&topics), sockets: Rc::clone(&me) }).to_value();
            let call = |f: &Option<Value>, what: &str, args: Vec<Value>| {
                let Some(f) = f else { return };
                let failed = match fogu_http::call_contained(it, f.clone(), args_for(f, args), Rc::clone(&env)) {
                    Ok(Value::Error(e)) => e.message.clone(),
                    Ok(_) => return,
                    Err(e) => e.strip_prefix(ERR_VALUE_PREFIX).unwrap_or(&e).to_string(),
                };
                eprintln!("[http] websocket {}: {}", what, failed);
            };
            call(&me.open, "open", vec![ws.clone()]);
            while let Ok(Value::Object(m)) = it.call_native_method(&conn, "next", &[]) {
                call(&me.message, "message", vec![ws.clone(), m.get("data").unwrap_or(Value::Nil)]);
            }
            for t in std::mem::take(&mut *topics.borrow_mut()) {
                me.leave(id, &t);
            }
            let code = conn.get("closeCode").filter(|c| !matches!(c, Value::Nil)).unwrap_or(Value::Int(1006));
            call(&me.close, "close", vec![ws, code, conn.get("closeReason").unwrap_or(Value::Nil)]);
        }))
    }
}

/// What the callbacks receive: the connection, the data given to `server.upgrade`, its topics.
struct SocketValue {
    id: u64,
    conn: NativeObjectRef,
    data: Value,
    remote: Value,
    topics: Rc<RefCell<BTreeSet<String>>>,
    sockets: Rc<Sockets>,
}

impl FoguObject for SocketValue {
    fn name(&self) -> &str {
        "ServerWebSocket"
    }

    fn get(&self, field: &str) -> Option<Value> {
        match field {
            "data" => Some(self.data.clone()),
            "remote" => Some(self.remote.clone()),
            "topics" => Some(Value::List(Rc::new(RefCell::new(self.topics.borrow().iter().map(|t| Value::str(t.as_str())).collect())))),
            "open" | "path" | "protocol" | "headers" | "closeCode" | "closeReason" => self.conn.get(field),
            _ => None,
        }
    }

    fn set(&mut self, field: &str, value: Value) -> Result<(), String> {
        if field != "data" {
            return Err(format!("ServerWebSocket: '{}' cannot be assigned (data can)", field));
        }
        self.data = value;
        Ok(())
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            "send" | "ping" | "close" => self.conn.call(method, args),
            "subscribe" => {
                max_args(args, 1, "subscribe")?;
                let topic = str_arg(args, 0, "subscribe")?.to_string();
                // (a closed one would stay subscribed for good)
                if matches!(self.conn.get("open"), Some(Value::Bool(true))) && self.topics.borrow_mut().insert(topic.clone()) {
                    self.sockets.topics.borrow_mut().entry(topic).or_default().insert(self.id, self.conn.clone());
                }
                Ok(Value::Nil)
            }
            "unsubscribe" => {
                max_args(args, 1, "unsubscribe")?;
                let topic = str_arg(args, 0, "unsubscribe")?.to_string();
                self.topics.borrow_mut().remove(&topic);
                Ok(Value::Bool(self.sockets.leave(self.id, &topic)))
            }
            "isSubscribed" => {
                max_args(args, 1, "isSubscribed")?;
                Ok(Value::Bool(self.topics.borrow().contains(&str_arg(args, 0, "isSubscribed")?.to_string())))
            }
            "publish" => {
                max_args(args, 2, "publish")?;
                let topic = str_arg(args, 0, "publish")?.to_string();
                Ok(Value::Int(self.sockets.publish(&topic, args.get(1).unwrap_or(&Value::Nil), Some(self.id))))
            }
            other => Err(format!("method '{}' does not exist on ServerWebSocket (send publish subscribe unsubscribe isSubscribed ping close)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["send", "publish", "subscribe", "unsubscribe", "isSubscribed", "ping", "close"]
    }
}
