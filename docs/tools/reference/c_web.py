"""Standard library reference: HTTP, web, JWT, WebSocket and sockets."""

W = "Web & network"

SECTIONS = [
    {
        "id": "mod-http",
        "group": W,
        "title": "fogu:http",
        "import": 'import http from "fogu:http"',
        "intro": "An HTTP server — one handler for every request, or a map of routes, WebSocket callbacks and HTML pages — and an HTTP client. For middleware, "
        "folders of static files, uploads and SSE use <a class=\"underline\" href=\"#mod-web\">fogu:web</a>.",
        "blocks": [
            {
                "h3": "Client",
                "api": [
                    ("http.get(url, opts?) · http.delete(url, opts?) · http.head(url, opts?)", "Response · error", "Network failures are error values; HTTP 4xx/5xx are normal responses (<code>res.ok</code> is false)."),
                    ("http.post(url, body?, opts?) · http.put(…) · http.patch(…)", "Response · error", "<code>body</code>: a str (text/plain), a map or list (JSON), bytes (octet-stream)."),
                    ("http.request({ method, url, ...opts })", "Response · error", ""),
                    ("opts: { headers, query, json, form, multipart | formData, protobuf, body, timeout, redirects = true, basicAuth: [user, pass], bearer, cookies, ca, insecure, cert, key }", "", "<code>cookies: { name: value }</code> goes in the <code>Cookie</code> header; <code>cert</code>/<code>key</code>: a client certificate for servers that ask for one (mTLS; PEM text or paths, the key PKCS#8). <code>ca</code>: a PEM certificate (or its path) trusted for HTTPS, e.g. a self-signed one; <code>insecure: true</code> accepts any certificate (development only). <code>form</code>: urlencoded fields. <code>multipart</code> (or <code>formData</code>): a map of fields — text values, <code>http.file(path)</code> (streamed from disk), <code>{ data, filename, type }</code> bytes, or a list (a repeated field). Map keys are sent in alphabetical order. <code>protobuf: { schema, message, value }</code>: the message encoded with a <a class=\"underline\" href=\"#mod-protobuf\">fogu:protobuf</a> schema (<code>application/x-protobuf</code>)."),
                    ("http.file(path, { filename, type })", "HttpFile · error", "A file to upload; the type comes from the extension."),
                    ("http.client({ baseUrl, cookies = true, headers, bearer, basicAuth, timeout, ca, insecure, cert, key, redirects })", "HttpClient", "A session: <code>get post put patch delete head request</code> as in <code>http</code>, paths relative to <code>baseUrl</code>, the options as defaults (<code>headers</code>, <code>query</code>, <code>cookies</code> merge key by key), one connection pool, and a cookie jar — the cookies servers set are kept per domain and path (with <code>Max-Age</code>, <code>Expires</code>, <code>Secure</code>) and sent back where they apply, also across the redirects it follows; credentials are not sent to another host. <code>c.cookies</code> (a map), <code>c.cookie(name)</code>, <code>c.setCookie(name, value, { url })</code>, <code>c.clearCookies()</code>; <code>cookies: false</code> keeps none, a map starts with those."),
                    ("http.download(url, path, opts?)", "int · error", "Streams the body to a file; returns the bytes written (non-2xx is an error)."),
                    ("http.stream(url, { method, body, headers, lines, … })", "HttpStream · error", "The response with its body read a piece at a time (a stream of <a href=\"#mod-fs\">fogu:fs</a>: <code>read readLine readAll readText pipe close</code>, <code>for chunk in s</code>), and <code>s.status · s.ok · s.headers · s.url</code>. Any status is a stream; a network failure is an error value. <code>lines: true</code>: <code>for</code> gives lines."),
                    ("res.status · res.ok · res.url · res.headers · res.body · res.version", "", "<code>headers</code>: the first value of each (lower case). <code>version</code>: <code>\"HTTP/2\"</code> when an HTTPS server agreed to it (offered by ALPN), else <code>\"HTTP/1.1\"</code>."),
                    ("res.json() · res.bytes() · res.protobuf(schema, message) · res.header(name) · res.cookies()", "", "<code>bytes()</code>: the body as a <a class=\"underline\" href=\"#values\">buffer</a>; <code>protobuf</code>: the body decoded as that message; <code>header</code> joins repeated values."),
                ],
            },
            {
                "h3": "Server",
                "api": [
                    ("http.serve(port | \"ip:port\", fn(req), { tls: { cert, key }, quiet, reusePort, maxBody, maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, bodyToDisk, maxDiskBody, bodyDir }?)", "Server · error", "Returns the <code>Server</code>: <code>server.close()</code> stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields <code>port address closed</code>. <code>bodyToDisk: \"1mb\"</code>: a request body bigger than that is written to a temporary file as it arrives (memory stays at that size; a 200 MB upload kept the server at 26 MB), up to <code>maxDiskBody</code> (2 GB by default, 413 beyond it), in <code>bodyDir</code> (the system's temporary folder). Read it with <code>req.stream()</code>, <code>req.save(path)</code> or <code>req.form({ toDisk })</code>; <code>req.body</code> still works but reads the file into memory. The file goes with the request unless saved. <code>tls</code> serves HTTPS (see <a class=\"underline\" href=\"#mod-tls\">fogu:tls</a>). <code>reusePort: true</code> lets several servers share the port: one per <code>sync.Worker</code> serves on several cores (the kernel spreads the connections). On Linux a plain HTTP server runs on the interpreter's own thread, one <code>fg</code> task per connection. The handler returns a response (<code>http.text/json/html/bytes</code>), a str (text), a buffer (bytes, <code>application/octet-stream</code>), any other value (JSON), nil (404) or an <code>error</code> (logged; the client gets a 500). Limits (defaults): <code>maxBody</code> (10 MB, 413), <code>maxHeaderBytes</code> (64 KB for the request line and headers, 431), <code>headerTimeout</code> (30s to send the headers; also closes idle keep-alive connections), <code>readTimeout</code> (60s for the body, 408), <code>handlerTimeout</code> (60s for the program's answer, 504; <code>0</code> = none). The request path is made canonical once, before static files, middlewares and routes see it: decoded once (<code>+</code> stays <code>+</code>), repeated slashes collapsed, <code>.</code>/<code>..</code> resolved; an encoded <code>/</code> or <code>\\</code>, a raw <code>\\</code>, a control character or a <code>..</code> above the root is a 400. A Rust panic in a handler answers that request with a 500 and the server goes on. Several servers may run in one program. Requests are answered as soon as they arrive while the program is alive — waiting in <code>Fogu.signal.wait()</code>, <code>time.delay</code>, on a channel… — and each handler runs in its own task, so one that waits does not hold the others. The address is an int port (on 127.0.0.1) or <code>\"0.0.0.0:8080\"</code>, <code>\"[::1]:8080\"</code>, <code>\":8080\"</code>. <code>maxBody</code> (10 MB, 413 beyond it) and <code>maxHeaderBytes</code> are a number of <b>bytes</b> or a size written out: <code>\"512kb\"</code>, <code>\"10mb\"</code>, <code>\"1gb\"</code>."),
                    ("req.method · req.path · req.query · req.headers · req.body · req.version", "", "<code>query</code> is the raw query string. <code>version</code>: <code>\"HTTP/2\"</code> or <code>\"HTTP/1.1\"</code>. With <code>tls</code> the server offers HTTP/2 then HTTP/1.1 by ALPN (<code>tls.alpn</code> changes it); plain HTTP is HTTP/1.1. Over HTTP/2, <code>headers.host</code> is the request's authority."),
                    ("req.cookies · req.signedCookies(secret) · http.cookie(name, value, opts)", "map · str", "The request's cookies (values decoded); <code>signedCookies</code> keeps only those signed with <code>secret</code> (see <code>web.setCookie</code>). <code>http.cookie</code> makes a <code>Set-Cookie</code> line; several go out as a list: <code>headers: { \"set-cookie\": [a, b] }</code>."),
                    ("req.header(name) · req.json() · req.form({ toDisk }) · req.bytes() · req.protobuf(schema, message)", "", "<code>form()</code>: urlencoded and multipart bodies. <code>form({ toDisk: dir })</code> — and any body that went to disk — reads a multipart body in 64 KiB blocks and writes each file part into <code>dir</code> as it is read (an <code>UploadedFile</code> with <code>path</code>; <code>save</code> moves it); text fields stay in memory (1 MiB each)."),
                    ("req.stream({ lines }) · req.save(path) · req.size · req.spooled · req.bodyPath", "ReadStream · str", "The body as a stream (<code>for chunk in req.stream()</code>, <code>read</code>, <code>pipe</code>), or into a file (a body on disk is moved there). <code>spooled</code>: whether it went to disk (<code>bodyToDisk</code>)."),
                    ("http.text(body, opts?) · http.json(value, opts?) · http.html(body, opts?) · http.bytes(buffer, opts?)", "Response", "<code>opts: { status, headers }</code>; <code>bytes</code> also takes <code>type</code> (the content type, <code>application/octet-stream</code> by default) and sends the bytes as they are. <code>text(buffer)</code> sends the buffer's bytes as the text (so does <code>web.text</code>)."),
                ],
                "example": r'''
import http from "fogu:http"

http.serve(8080, (req) => {
    if req.path == "/hello" {
        return http.json({ hello: "world", method: req.method })
    }
    return http.text("not found", { status: 404 })
})
Fogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM
''',
                "title": "server.fg",
            },
            {
                "example": r'''
import http from "fogu:http"
const r = http.get("http://127.0.0.1:8080/hello")?
print(r.status, r.headers["content-type"], r.json())
print(http.get("http://127.0.0.1:8080/nope")?.status)
const _, err = http.get("http://127.0.0.1:1/")
print(err != nil)
''',
                "title": "client.fg",
                "output": "200 application/json {hello: world, method: GET}\n404\ntrue",
            },
            {
                "text": "Forms, file uploads, headers and downloads (here against a <a class=\"underline\" href=\"#mod-web\">fogu:web</a> app in the same program):",
                "example": r'''
import http from "fogu:http"
import web from "fogu:web"
import fs from "fogu:fs"

fs.writeText("report.txt", "hello file\n")?
const app = web.app()
app.post("/echo", (ctx) => ({ type: ctx.headers["content-type"].split(";")[0], body: ctx.body }))
app.post("/upload", (ctx) => {
    const f = ctx.req.form()?
    return { title: f.title, tags: f.tags, file: f.file.filename, text: f.file.text(), avatar: f.avatar.bytes().len() }
})
app.listen(18471, { quiet: true })

let done = false
fg fn() {
    const base = "http://127.0.0.1:18471"
    print(http.post(base + "/echo", { name: "Ana" }, { query: { page: 2 } })?.json())
    print(http.post(base + "/echo", nil, { form: { user: "ana", pass: "a b&c" } })?.json())
    const up = http.post(base + "/upload", nil, { multipart: {
        title: "report", tags: ["a", "b"],
        file: http.file("report.txt"),
        avatar: { data: [1, 2, 3, 4], filename: "a.png" },
    } })?
    print(up.ok, up.json())
    done = true
}()
while !done { Fogu.sleep(10ms) }
''',
                "run": True,
            },
            {
                "h3": "Routes, WebSockets and pages in one map",
                "api": [
                    ("http.serve({ port = 3000, host = \"127.0.0.1\", routes, fetch, websocket, error, development, … })", "Server · error", "The other options are those of <code>serve(port, handler, options)</code>. <code>port: 0</code> takes a free one (<code>server.port</code>). Since 0.8.12."),
                    ("routes: { \"/path\": answer }", "", "<code>answer</code>: a handler <code>(req) => …</code> or <code>(req, server) => …</code>; a response or any other value, sent as a handler's result is; <code>{ GET: …, POST: … }</code> by method (405 with <code>Allow</code> for the others); or an imported HTML page. <code>/users/:id</code> gives <code>req.params.id</code>, <code>*</code> matches the rest. The most exact path wins, whatever the order: <code>/users/me</code>, then <code>/users/:id</code>, then <code>/users/*</code>."),
                    ("fetch: (req, server) => response", "", "What no route answers. Without it: 404."),
                    ("error: (err) => response", "", "When a handler fails or returns an <code>error</code> (also written to the log). Without it: a 500 <code>internal error</code>."),
                    ("server.upgrade(req, { data })", "bool", "Makes the request a WebSocket, if it asks for one: return after a <code>true</code>. <code>data</code> is what the callbacks find in <code>ws.data</code>."),
                    ("websocket: { open(ws), message(ws, data), close(ws, code, reason), protocols }", "", "<code>data</code> is a str, or a buffer for a binary message. The callbacks of one connection run one at a time, in order; one that fails is logged and the connection goes on. Code 1006: the connection was cut."),
                    ("ws.send(data) · ws.close(code, reason) · ws.ping() · ws.data · ws.open · ws.remote", "", "As a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a>'s."),
                    ("ws.subscribe(topic) · ws.unsubscribe(topic) · ws.isSubscribed(topic) · ws.topics", "", "A topic exists while someone is subscribed; a connection that ends leaves its topics."),
                    ("ws.publish(topic, data) · server.publish(topic, data)", "int", "To everyone subscribed but <code>ws</code> · to everyone; returns to how many. The topics are the server's own: with a server per <code>sync.Worker</code> each has its own."),
                    ("server.subscriberCount(topic)", "int", ""),
                    ("import page from \"./index.html\"", "str", "As a route, the page is served with the files it names (<code>src</code>, <code>href</code>, and those its styles and scripts name with <code>url()</code>, <code>@import</code>, <code>import</code>): nothing else of its folder. They are sent as they are: Fogu does not bundle, and refuses a page that loads <code>.ts</code>, <code>.tsx</code> or <code>.jsx</code> (build it first, and load the result or use <code>app.static</code>)."),
                    ("development: true | { hmr, console }", "", "Both on by default. <code>hmr</code>: a saved stylesheet is replaced in the open page, any other file reloads it (a script's state is not kept: it is not module-by-module replacement). <code>console</code>: the page's <code>console.*</code> and uncaught errors print in this terminal. Not for a public server."),
                ],
                "example": r'''
import http from "fogu:http"
import websocket from "fogu:websocket"

const server = http.serve({
    port: 0,
    quiet: true,
    routes: {
        "/": http.text("Welcome to Fogu"),
        "/api/users/:id": (req) => http.json({ id: req.params.id }),
        "/api/posts": {
            GET: () => ["first"],
            POST: (req) => http.json(req.json()?, { status: 201 }),
        },
    },
    fetch: (req, server) => {
        if server.upgrade(req, { data: { room: "lobby" } }) { return }
        return http.text("Expected a WebSocket", { status: 400 })
    },
    websocket: {
        open: (ws) => {
            ws.subscribe(ws.data.room)
            ws.send("welcome")
        },
        message: (ws, message) => { ws.publish(ws.data.room, message) },
    },
})?

const base = "http://127.0.0.1:" + str(server.port)
print(http.get(base + "/")?.body)
print(http.get(base + "/api/users/42")?.json())
print(http.post(base + "/api/posts", { title: "new" })?.status, http.delete(base + "/api/posts")?.status)
print(http.get(base + "/chat")?.status)

const ana = websocket.connect("ws://127.0.0.1:" + str(server.port) + "/chat")?
const rui = websocket.connect("ws://127.0.0.1:" + str(server.port) + "/chat")?
print(ana.next(2s)?.data, rui.next(2s)?.data)
ana.send("hello, room")
print("rui got:", rui.next(2s)?.data)
server.close()
''',
                "run": True,
            },
            {
                "text": "A page, its styles and its scripts, shown again as they are saved:",
                "example": r'''
import http from "fogu:http"
import homepage from "./index.html"
import dashboard from "./dashboard.html"

http.serve({
    routes: {
        "/": homepage,
        "/dashboard": dashboard,
        "/api/health": () => http.json({ ok: true }),
    },
    development: {
        hmr: true,      // saved files show in the open page
        console: true,  // the browser's console prints in this terminal
    },
})?
Fogu.signal.wait()
''',
                "title": "server.fg",
            },
        ],
    },
    {
        "id": "mod-web",
        "group": W,
        "title": "fogu:web",
        "import": 'import web from "fogu:web"',
        "intro": "A web framework: routes with parameters, middleware, static files and SPA builds, uploads, "
        "downloads, Server-Sent Events and WebSocket — on one port. Requests are served as soon as they arrive while "
        "the program waits (<code>Fogu.signal.wait()</code>, <code>time.delay</code>, a channel), each in its own task: "
        "a handler that waits on a query or an HTTP call does not hold the others.",
        "blocks": [
            {
                "h3": "App",
                "api": [
                    ("web.app()", "App", "Methods return the app, so calls can be chained."),
                    ("app.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler)", "App", "<code>/users/:id</code> parameters, <code>*</code> wildcard. A path that has routes, but none for the request's method, answers 405 with <code>Allow</code>; 404 is for a path no route matches."),
                    ("app.route(method, path, ...middlewares, handler) · app.route({ method = \"GET\", path, handler, use }) · app.route({ \"/path\": handler, \"/other\": { GET: …, POST: … } })", "App", "The method as a value: any name, <code>\"all\"</code>, or (in the object) a list of them. <code>use</code>: a middleware or a list. In the map, a path with a handler alone answers every method. Since 0.8.12."),
                    ("app.use(fn) · app.use(prefix, fn)", "App", "Middleware for every request, or under a path prefix."),
                    ("web.router() · app.use(prefix, router) · app.use(router)", "Router · App", "Routes of a file of their own: a router has the app's <code>get … all</code>, <code>route</code>, <code>ws</code>, <code>use</code> and <code>routes</code>, and is served once mounted, under the prefix. What is added to it later is served too; a router can be mounted in another, or in several apps. Its middlewares run for the paths under the prefix (a prefix with <code>:param</code> takes only a router without them). Since 0.8.12."),
                    ("router.get/post/put/patch/delete/head/options/all(path, ...middlewares, handler) · router.route(method, path, ...middlewares, handler) · router.ws(path, ...middlewares, handler) · router.use(fn) · router.use(prefix, fn)", "Router", "As the app's."),
                    ("router.routes()", "list", ""),
                    ("app.after((ctx, res) => …)", "App", "After the handler; returning a value replaces the response."),
                    ("app.onError((ctx, err) => response)", "App", "For runtime errors and returned <code>error</code> values (default: a 500 <code>internal error</code>; the message goes to the log, never to the client)."),
                    ("app.static(dir) · app.static(prefix, dir, { spa, index, maxAge, dotfiles })", "App", "Files served by the server thread: ETag/304, <code>Cache-Control</code>; a file under the prefix of an <code>app.use</code> middleware is served only after the middlewares let the request through; <code>spa: true</code> serves <code>index.html</code> for unknown HTML routes (React, Vue, Svelte builds)."),
                    ("app.ws(path, ...middlewares, (ws, ctx) => …, { protocols })", "App", "WebSocket routes; the handler runs in its own task with a <a class=\"underline\" href=\"#mod-websocket\">WebSocket</a> on the upgraded HTTP connection."),
                    ("app.set(key, value) · app.store", "App · map", "Shared state (<code>ctx.store</code>)."),
                    ("app.listen(port | \"ip:port\", { host = \"127.0.0.1\", maxBody = \"10mb\", maxHeaderBytes, headerTimeout, readTimeout, handlerTimeout, quiet, reusePort, bodyToDisk, maxDiskBody, bodyDir, tls: { cert, key } })", "Server · error", "Returns the <code>Server</code>: <code>server.close()</code> stops new connections (requests in progress are answered), frees the port, and lets the program end when nothing else keeps it running; fields <code>port address closed</code>. Limits, <code>reusePort</code>, bodies on disk and the canonical path as in <code>http.serve</code>; an unknown option stops the program. <code>tls</code> serves HTTPS: PEM text or file paths (<code>tls.selfSigned([\"localhost\"])</code> for development; options as <code>tls.listen</code>). <code>app.listen(\"0.0.0.0:3000\")</code> (or <code>host: \"0.0.0.0\"</code>) accepts other machines; IPv6 as <code>\"[::1]:3000\"</code>. A host in the string wins over <code>host</code>."),
                    ("app.handler()", "fn", "Calls the app without a network (tests): <code>h({ method, path, headers, body })</code> → Response."),
                    ("app.routes()", "list", ""),
                ],
            },
            {
                "h3": "Context and responses",
                "api": [
                    ("ctx.method · ctx.path · ctx.params · ctx.query · ctx.headers · ctx.body", "", "<code>query</code> is a map (a parameter sent twice keeps its last value: see <code>web.queryAll</code>); header names are lower case, and a header sent twice keeps every value, joined with <code>, </code> (<code>cookie</code> with <code>; </code>), as RFC 9110 says."),
                    ("web.queryAll(ctx | queryString)", "map", "Every value of every query parameter, in order: <code>{ client_id: [\"a\", \"b\"] }</code>. For a protocol that must refuse a parameter sent twice (OAuth 2.0, OIDC)."),
                    ("ctx.req.json() · ctx.req.form() · ctx.req.bytes() · ctx.req.version", "", "<code>form()</code>: fields as str (a field sent twice: a list), files as <code>UploadedFile</code>. An error value when the body is not <code>application/x-www-form-urlencoded</code> or <code>multipart/form-data</code>, has an invalid percent-encoding (<code>%zz</code>) or is not UTF-8 once decoded."),
                    ("ctx.set.status · ctx.set.headers", "", "Adjust the final response from middleware or handlers."),
                    ("ctx.store", "map", "The app's shared map."),
                    ("handler result", "", "A str (text or HTML), any value (JSON), a response, or nil (204)."),
                    ("web.setCookie(ctx, name, value, { path = \"/\", domain, maxAge, expires, secure, httpOnly = true, sameSite = \"Lax\", partitioned, secret }) · web.clearCookie(ctx, name, opts) · web.cookies(ctx, { secret }) · web.cookie(name, value, opts)", "nil · map · str", "Cookies on the answer (several cookies, several <code>Set-Cookie</code> lines) and from the request. <code>secret</code> signs the value (HMAC-SHA256 over the name and the value): <code>web.cookies(ctx, { secret })</code> returns only the cookies whose signature holds, unsigned — a session id the client cannot forge. <code>sameSite: \"None\"</code> sets <code>Secure</code>, as browsers require. Values are percent-encoded."),
                    ("web.json/text/html(body, { status, headers }) · web.bytes(buffer, { status, headers, type })", "Response", "A handler may also return a buffer (sent as <code>application/octet-stream</code>). With <code>bodyToDisk</code> on <code>app.listen</code>, a body that went to disk is empty in <code>ctx.body</code>: read it with <code>ctx.req.stream()</code>, <code>ctx.req.save(path)</code> or <code>ctx.req.form({ toDisk })</code>."),
                    ("web.redirect(url, status = 302)", "Response", ""),
                    ("web.file(path, { root, dotfiles, download, contentType, status })", "Response · error", "Sent by the server thread, a chunk at a time (binary safe; a large file does not have to fit in memory). A path with <code>..</code> is refused. <b>A name that comes from the request</b> (a query, a header, a body) goes with <code>root</code>: <code>web.file(ctx.query.f, { root: \"www\" })</code> never leaves that folder (<code>..</code>, drive letters and symbolic links out of it are an error; dotfiles are hidden unless <code>dotfiles: true</code>). Answers <code>Range</code> requests (206, <code>Accept-Ranges</code>, <code>ETag</code>, <code>Last-Modified</code>): downloads resume and media can seek. <code>download: true</code> uses the file's name, <code>download: \"name\"</code> another (non-ASCII names as RFC 6266 <code>filename*</code>)."),
                    ("web.stream({ status, headers, contentType, highWaterMark })", "ResponseStream", "Return it from the handler and write the body a piece at a time from a task: <code>s.write(data)</code> · <code>s.writeLine(data)</code> → bytes · error, <code>s.end(data?)</code> / <code>s.close()</code>. Backpressure: <code>write</code> waits while more than <code>highWaterMark</code> bytes (1 MiB) are queued for a slow client. A readable (<code>fs.createReadStream</code>, <code>http.stream</code>) returned from a handler, or <code>pipe</code>d into the stream, is sent the same way."),
                    ("web.sse({ retry, headers })", "SseStream", "Return it from the handler; <code>send(data, { event, id })</code>, <code>comment(text)</code>, <code>close()</code>, field <code>open</code>."),
                    ("web.cors({ origin, methods, headers, credentials, maxAge })", "middleware", "Answers preflight requests, also as a route's own middleware. <code>credentials: true</code> needs the origins listed (<code>origin: [\"https://app.example\"]</code>): with <code>*</code> the program stops when the middleware is made, and an origin that is not on the list gets no CORS header."),
                    ("web.logger()", "middleware", "<code>GET /path 200 0.4ms</code>."),
                    ("UploadedFile: filename, contentType, size, text(), bytes(), json(), save(path)", "", "<code>save(\"uploads/\")</code> keeps a sanitized file name (no folders, no leading dot, no trailing dot or space, no Windows device name). A path written out (<code>save(\"uploads/\" + name)</code>) is the program's own: it is refused when it has a <code>..</code>, but its name is not sanitized — never build it from <code>filename</code>."),
                ],
                "example": r'''
import web from "fogu:web"
import fs from "fogu:fs"
import time from "fogu:time"

const app = web.app()
app.use(web.logger())
app.use("/api", (ctx) => {
    if ctx.headers["x-key"] != "secret" { return web.json({ error: "forbidden" }, { status: 403 }) }
})
app.get("/api/users/:id", (ctx) => ({ id: ctx.params.id, page: ctx.query.page ?? "1" }))
app.post("/api/upload", (ctx) => {
    const form = ctx.req.form()?
    return { saved: form.file.save("uploads/")?, size: form.file.size }
})
app.get("/events", (ctx) => {
    const stream = web.sse()
    fg fn() {
        for i in 1..4 { stream.send({ n: i }, { event: "tick" }); time.delay(1s) }
        stream.close()
    }()
    return stream
})
// a large body, written a piece at a time (write waits for a slow client)
app.get("/export.csv", (ctx) => {
    const out = web.stream({ contentType: "text/csv" })
    fg fn() {
        for i in 0..1000000 { out.writeLine(`${i},${i * i}`)? }
        out.end()
    }()
    return out
})
// a file as a stream: constant memory, whatever its size
app.get("/logs", (ctx) => fs.createReadStream("app.log")?)
app.ws("/chat", (ws, ctx) => {
    while true {
        const m = ws.next()?
        if m == nil { break }
        ws.send(`echo: ${m.data}`)
    }
})
app.static("/", "dist", { spa: true, maxAge: 1d })
app.listen(3000)?
Fogu.signal.wait()    // serves requests until Ctrl+C / SIGTERM
''',
                "title": "app.fg",
            },
            {
                "text": "Routes in a file of their own, with <code>router()</code>:",
                "example": r'''
import { app, router } from "fogu:web"

// visits.fg would end with: export { visits }, and main.fg import it
const visits = router()
visits.get("/", (ctx) => ["Ana", "Rui"])
visits.get("/:id", (ctx) => "visit " + ctx.params.id)

const server = app()
server.use("/visits", visits)
server.route("GET", "/health", (ctx) => "ok")
server.route({ method: ["PUT", "PATCH"], path: "/visits/:id", handler: (ctx) => ctx.method + " " + ctx.params.id })

const h = server.handler()
for path in ["/visits", "/visits/7", "/health"] { print(path, h({ method: "GET", path: path }).body) }
print(h({ method: "PUT", path: "/visits/7" }).body)
print(server.routes())
''',
                "run": True,
            },
            {
                "text": "Without a network, through <code>app.handler()</code>:",
                "example": r'''
import web from "fogu:web"
const app = web.app()
app.use((ctx) => { ctx.set.headers["x-served-by"] = "fogu" })
app.get("/users/:id", (ctx) => ({ id: ctx.params.id, sort: ctx.query.sort }))
app.get("/old", (ctx) => web.redirect("/new"))
app.get("/fail", (ctx) => error("boom"))
app.onError((ctx, err) => web.json({ error: err.message }, { status: 500 }))
const h = app.handler()
const show = (path) => {
    const r = h({ method: "GET", path: path })
    print(r.status, r.body, r.headers["x-served-by"], r.headers["location"])
}
show("/users/7?sort=name")
show("/old")
show("/fail")
show("/missing")
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-topcoat",
        "group": W,
        "title": "fogu:topcoat",
        "import": 'import tc from "fogu:topcoat"',
        "intro": "Server-rendered reactive pages for <a class=\"underline\" href=\"#mod-web\">fogu:web</a>, in the model of "
        "<a class=\"underline\" href=\"https://github.com/tokio-rs/topcoat\">Topcoat</a>: HTML is built on the server; "
        "<b>signals</b> hold browser state; <code>@event</code> handlers, <code>:attr</code> bindings and live text update "
        "in the browser without a round-trip; <b>shards</b> re-render on the server when their inputs change and are swapped "
        "in place (keeping focus and input state); <b>procedures</b> are server functions called from the browser. The "
        "browser runtime (~18 KB, no build step) and the stylesheets are served by every fogu:web app under <code>/_tc/</code>. "
        "Two UI kits: <code>tc.ui</code> (the look of Topcoat UI) and <code>tc.shadcn</code> (the components of "
        "<a class=\"underline\" href=\"https://github.com/hughdbrown/shadcn-rs\">shadcn-rs</a>), plus Tailwind CSS.",
        "blocks": [
            {
                "h3": "Pages and markup",
                "api": [
                    ("tc.h(tag, attrs?, ...children)", "Html", "Children: strings (escaped), <code>Html</code>, lists, numbers, signals and expressions (live text); <code>nil</code>/<code>false</code> render nothing. Attributes: <code>true</code> → bare, <code>false</code>/<code>nil</code> → left out, <code>class</code> may be a list or a <code>{ name: on }</code> map, <code>style</code> a map."),
                    ("@event: \"js\" · :attr: \"js\" | signal", "", "<code>@click</code> runs JavaScript statements (<code>e</code> is the event, signals are in scope by name, <code>await</code> works); modifiers <code>.prevent .stop .once .self .enter .escape .debounce[.ms]</code>. <code>:value</code>, <code>:hidden</code>, <code>:class</code>, <code>:disabled</code>… follow an expression. Written as <code>tc-on:click</code> / <code>tc-bind:hidden</code> in raw HTML."),
                    ("tc.page({ title, head, body, lang = \"en\", theme = \"light\" | \"dark\" | \"system\", ui = true | \"shadcn\" | false, tailwind, icon, bodyClass })", "Html", "A whole document with the runtime, the stylesheet and the Fogu favicon (<code>icon</code>: another URL, or <code>false</code>). The theme the user picked with <code>ui.themeToggle()</code> is applied before the first paint. Return an <code>Html</code> from a handler: it is sent as HTML with the page's signals."),
                    ("tc.raw(html) · tc.fragment(...children) · tc.escape(str) · html.html", "Html · str", ""),
                    ("tc.script() · tc.styles() · tc.tailwind(true | href)", "Html", "For documents written by hand."),
                ],
            },
            {
                "h3": "Signals, shards and procedures",
                "api": [
                    ("tc.signal(ctx, name, initial)", "Signal", "Browser state named <code>name</code> (a JS identifier). <code>s.value</code> / <code>s.get()</code> read it on the server and make it <b>tracked</b>: a change in the browser renders the page (or the shard that read it) again with the new value. <code>s.peek()</code> reads without tracking. Values sent by the browser are user input: validate them."),
                    ("in the browser: s.get() · set(v) · update(f) · increment(n) · decrement(n) · toggle() · push(x)", "", "Plus <code>call(name, ...args)</code>, <code>navigate(url)</code>, <code>toast(title, { description, type, duration })</code>, <code>await ask(message, { title, confirm, cancel, danger })</code> (a confirmation dialog → bool), <code>copy(text, label)</code>, <code>toggleTheme()</code> and <code>tc.signals</code>."),
                    ("tc.expr(js, initial?)", "Expr", "A browser expression: live text, an <code>:attr</code> value or a shard prop."),
                    ("tc.shard(name, fn(ctx, props)) · shard.render(ctx, props) · app.shard(shard)", "Shard · Html", "Props are fixed values or signals/expressions; when one changes, <code>POST /_tc/s/&lt;name&gt;</code> renders it again and the browser morphs it in. The first page that renders a shard registers it; <code>app.shard</code> does it up front. Check access inside the shard: page middleware scoped to a path does not run for it."),
                    ("app.procedure(name, fn(ctx, ...args))", "App", "<code>await call(name, ...args)</code> in the browser; an <code>error</code> value (or <code>return nil, error(…)</code>) rejects the call with its message."),
                    ("ui.link(children, href) · <a tc-link>", "Html", "Navigation without a full reload (prefetched on hover, history kept)."),
                    ("protocol", "", "Topcoat's frames, one JSON object per line (<code>application/x-ndjson</code>): <code>snapshot</code> (a rerun: <code>POST</code> of the signals to the page URL with <code>x-topcoat: rerun</code>), <code>swap</code>, <code>redirect</code>, <code>error</code>. <code>ctx.tc</code>: <code>{ signals, input, rerun, page }</code>."),
                ],
            },
            {
                "h3": "UI kits and Tailwind",
                "api": [
                    ("tc.ui.button(children, { variant, size, href }) · badge · card(content, { title, description, footer, action }) · stat(label, value, { hint })", "Html", "Topcoat UI's look (its neutral theme tokens, plain CSS: <code>/_tc/ui.css</code>). Variants <code>secondary outline ghost destructive link</code>; badges also <code>success warning</code>; sizes <code>sm lg icon</code>. Extra options become attributes (<code>@click</code>, <code>class</code>…)."),
                    ("tc.ui.icon(name, { size = 16 }) · logo({ size, text }) · sparkline(values, { width, height, area }) · empty(title, { description, icon, action }) · live(text) · themeToggle()", "Html", "35 built-in stroke icons (<code>activity alert arrow-right check chevron-right clock copy database edit eye flame hash home key layers lock logout message moon network plus radio refresh search send server settings shield sun terminal trash users x zap</code>); <code>stat(label, value, { icon, tone, trend: [numbers], hint })</code> draws a trend line; tones <code>primary success warning destructive info</code>. <code>shell</code> nav items take an <code>icon</code>, and <code>footer</code> goes under the nav; <code>grid(children, { min })</code>, <code>table(…, { header: false })</code>."),
                    ("tc.ui.input · textarea · select(options, { value }) · checkbox · switch · label · field(label, control, { description, error })", "Html", ""),
                    ("tc.ui.table(columns, rows, { empty, caption }) · alert(title, text, { variant }) · progress(value) · skeleton · spinner · separator · kbd · tabs · link · shell({ brand, nav, title, actions }, content) · row · stack · grid · container", "Html", "<code>columns</code>: names or <code>{ key, label, align }</code>; rows: maps or lists; cells may be <code>Html</code>."),
                    ("tc.shadcn.button · badge · card · stat · alert · input · textarea · select · checkbox · switch(signal) · label · field · table", "Html", "The markup and class names of shadcn-rs, styled by its stylesheet (<code>page({ ui: \"shadcn\" })</code>). Button variants <code>default primary secondary destructive outline ghost link</code>, sizes <code>xs sm md lg xl</code>."),
                    ("tc.shadcn.tabs(signal, [{ value, label, content }]) · dialog(signal, { title, description, footer, trigger }, content) · accordion([{ title, content, open }], { multiple }) · dropdown(trigger, items) · tooltip(trigger, text) · pagination(page, pages, { href }) · progress · skeleton · separator · avatar · kbd · breadcrumb · shell · toaster", "Html", "Interactive parts run in the browser: tabs and dialogs follow a signal; <code>pagination</code> takes a signal or an <code>href</code> with <code>{page}</code>."),
                    ("tc.page({ tailwind: true }) · tc.page({ tailwind: \"/app.css\" }) · tc.tailwindTheme", "", "<code>true</code> loads Tailwind v4's browser build (development) with the theme tokens as utilities (<code>bg-primary</code>, <code>text-muted-foreground</code>, <code>border-border</code>, <code>dark:</code>); for production build a stylesheet with the Tailwind CLI (<code>@import \"tailwindcss\"; @source \"./**/*.fg\";</code> plus <code>tc.tailwindTheme</code>) and pass its URL."),
                ],
                "example": r'''
import web from "fogu:web"
import tc from "fogu:topcoat"
import json from "fogu:json"
const h = tc.h
const ui = tc.ui

const results = tc.shard("results", fn(ctx, props) {
    const found = ["apple", "banana", "mango"].filter(fn(f) { return f.contains(props.query ?? "") })
    return ui.table(["fruit"], found.map(fn(f) { return { fruit: f } }), { empty: "Nothing found" })
})
const app = web.app()
app.procedure("double", fn(ctx, n) { return n * 2 })
app.get("/", fn(ctx) {
    const count = tc.signal(ctx, "count", 0)
    const query = tc.signal(ctx, "query", "")
    return tc.page({ title: "Demo", body: ui.container([
        h("p", nil, "Count: ", count),
        ui.button("+1", { "@click": "count.increment()" }),
        ui.button("double on the server", { variant: "outline", "@click": "count.set(await call('double', count.get()))" }),
        ui.input({ placeholder: "Search", ":value": query, "@input": "query.set(e.target.value)" }),
        results.render(ctx, { query: tc.expr("query.get()", query.peek()) }),
    ])})
})

// what the browser does, without a network:
const call = app.handler()
print(call({ method: "GET", path: "/" }).body.contains("data-tc-text=\"count.get()\""))
// the runtime sends x-topcoat with every call: requests without it are refused (CSRF)
const swap = json.parse(call({ method: "POST", path: "/_tc/s/results", headers: { "x-topcoat": "shard" }, body: "{\"props\":{\"query\":\"an\"}}" }).body)
print(swap.t, swap.html.contains("banana"), swap.html.contains("apple"))
print(call({ method: "POST", path: "/_tc/p/double", headers: { "x-topcoat": "procedure" }, body: "[21]" }).body)
// app.listen(3000) and Fogu.signal.wait() to serve it
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-jwt",
        "group": W,
        "title": "fogu:jwt",
        "import": 'import jwt from "fogu:jwt"',
        "intro": "JSON Web Tokens signed with HMAC (HS256/HS384/HS512) or a public key (RS256/384/512, PS256/384/512, ES256/384, EdDSA), "
        "with JWK sets fetched from a URL or found by OpenID Connect discovery (Keycloak, Auth0, Entra ID, Google…). A token that fails "
        "verification is an error value. The key decides the algorithms: a secret accepts only HS*, a public key only those of its type "
        "(and a JWK's own <code>alg</code>); <code>alg: none</code> is never accepted.",
        "blocks": [
            {
                "api": [
                    ("jwt.sign(payload, key, { algorithm, keyid, typ, expiresIn, notBefore, issuer, audience, subject, jwtid, header, noTimestamp })", "str", "<code>typ</code>: the header's type (<code>JWT</code> by default; <code>at+jwt</code> for an access token of RFC 9068). A <code>crit</code> header is refused by <code>sign</code> and by <code>verify</code>. <code>key</code>: a secret (HS256 by default) or a PEM private key (its own algorithm by default: RS256, ES256, ES384 or EdDSA). <code>keyid</code> goes in the header as <code>kid</code>. <code>iat</code> is added; durations or seconds for times."),
                    ("jwt.verify(token, key, { algorithms, issuer, audience, subject, leeway, maxAge, ignoreExpiration })", "map · error", "The claims. <code>key</code>: a secret, a PEM public key or certificate, a JWK, a JWK set (<code>{ keys }</code> or a list: the token's <code>kid</code> picks the key; <code>use: enc</code> keys are skipped), or <code>jwt.jwks</code> / <code>jwt.oidc</code>."),
                    ("jwt.jwks(url, { ttl = 10m, minRefresh = 30s, timeout = 5s, issuer })", "Jwks", "Keys fetched on first use (waiting cooperatively: other tasks go on), again after <code>ttl</code>, and when a token names a key id they lack (key rotation) — at most once per <code>minRefresh</code>. If a refresh fails the old keys stay in use. Fields: <code>url issuer kids size error</code>."),
                    ("jwt.oidc(issuer, opts)", "Jwks · error", "OpenID Connect discovery: reads <code>issuer/.well-known/openid-configuration</code>, then its <code>jwks_uri</code>. Tokens must also carry <code>iss: issuer</code>."),
                    ("jwt.decode(token)", "map · error", "<code>{ header, payload }</code> without verifying."),
                    ("jwt.middleware(key, { property = \"user\", optional, …verify options })", "middleware", "For <code>fogu:web</code>: <code>Authorization: Bearer</code> → <code>ctx.user</code>, otherwise 401. Any <code>key</code> <code>verify</code> takes; with <code>jwt.jwks</code> the request waits for the keys without holding up the server."),
                ],
                "example": r'''
import jwt from "fogu:jwt"
const token = jwt.sign({ sub: "42", role: "admin" }, "s3cret", { expiresIn: 1h, issuer: "fogu" })
const claims = jwt.verify(token, "s3cret", { issuer: "fogu" })?
print(claims.sub, claims.role, claims.exp - claims.iat)
print(jwt.decode(token)?.header)
const _, e1 = jwt.verify(token, "wrong")
const _, e2 = jwt.verify(jwt.sign({ a: 1 }, "s3cret", { expiresIn: -10 }), "s3cret")
print(e1, e2)
''',
                "run": True,
            },
            {
                "h3": "Public keys and key sets",
                "example": r'''
import jwt from "fogu:jwt"
import crypto from "fogu:crypto"
const k = crypto.generateKeyPair("p256")
const token = jwt.sign({ sub: "alice", aud: "chat" }, k.privateKey, { keyid: "k1", expiresIn: 5m })
print(jwt.decode(token)?.header)
print(jwt.verify(token, k.publicKey, { audience: "chat" })?.sub)
const set = { keys: [crypto.jwk(k.publicKey, { kid: "k1", use: "sig" })] }
print(jwt.verify(token, set)?.sub)
// an HMAC token never passes a public key (no algorithm confusion)
print(jwt.verify(jwt.sign({ sub: "mallory" }, "a guessed secret"), k.publicKey))
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-socketio",
        "group": W,
        "title": "fogu:socketio",
        "import": 'import socketio from "fogu:socketio"',
        "intro": "Socket.IO (protocol v5) servers and clients, compatible with the official JavaScript, Python and Go "
        "libraries. The server is socketioxide (WebSocket and long polling); the client speaks Engine.IO v4 over WebSocket; it runs standalone or on the port of a "
        "<a class=\"underline\" href=\"#mod-web\">fogu:web</a> app. Handlers run as <code>fg</code> tasks in the order the "
        "messages arrived; keep the program alive meanwhile (<code>Fogu.signal.wait()</code>, a loop…).",
        "blocks": [
            {
                "h3": "Server",
                "api": [
                    ("socketio.server({ path = \"/socket.io\", pingInterval, pingTimeout, ackTimeout, maxPayload, recovery, redis, redisPrefix })", "SocketIoServer · error", "<code>redis: \"redis://host:6379\"</code>: the Redis adapter — several servers (processes, machines) share rooms and broadcasts: <code>io.to(room).emit</code> on one reaches the sockets of every server (<code>redisPrefix</code> names the channels, default <code>\"socket.io\"</code>; Redis 6 or later, RESP3). It speaks socketioxide's protocol, not the one of the JavaScript <code>@socket.io/redis-adapter</code>: do not mix with Node servers. A Redis that cannot be reached is an error value. <code>io.adapter</code>: <code>\"local\"</code> or <code>\"redis\"</code>."),
                    ("socketio.server({ recovery: true | { maxDisconnection = 2m, skipMiddlewares = true } })", "SocketIoServer", "Connection state recovery, as the official servers' <code>connectionStateRecovery</code>: a client that lost its connection (network, transport closed, ping timeout) and comes back within <code>maxDisconnection</code> gets its rooms, its <code>socket.data</code> and the broadcasts it missed, and <code>socket.recovered</code> is true (the middlewares are skipped unless <code>skipMiddlewares: false</code>). Each broadcast then carries an offset as its last argument (the official clients and <code>socketio.connect</code> keep it; a handler with fewer parameters does not get it). <code>socket.id</code> is a new one. A client that left on purpose (<code>disconnect()</code>) starts over. Broadcasts are kept for <code>maxDisconnection</code>; with the Redis adapter, the broadcasts of the same server."),
                    ("io.on(\"connection\", fn(socket)) · io.of(\"/ns\").on(\"connection\", fn)", "nil", "Namespaces."),
                    ("io.use(fn(socket)) · io.of(\"/ns\").use(fn)", "nil", "Handshake middlewares, in order, before <code>connection</code>: check <code>socket.auth</code> (a token…) and keep what you found in <code>socket.data</code>. Returning an error refuses the socket: the client gets <code>connect_error</code> with its message (also the official JavaScript client). Without middlewares no connection waits for the program."),
                    ("io.listen(port | \"host:port\", { tls: { cert, key } }) · app.listen(port, { socketio: io, tls })", "int · nil", "Standalone, or on a fogu:web app (same port). An int port listens on 127.0.0.1; <code>\"0.0.0.0:port\"</code> for other machines. <code>tls</code> serves HTTPS and <code>wss://</code> (both ways)."),
                    ("io.emit(event, ...args) · io.to(room).emit(…) · io.except(room) · io.of(ns).emit(…) · io.close()", "", "Several arguments travel as several arguments."),
                    ("socket.on(event, fn(...args, ack?)) · socket.on(\"disconnect\", fn(reason)) · socket.off(event)", "nil", "<code>ack</code> is passed when the client asked for one: <code>ack(value)</code>."),
                    ("socket.emit(event, ...args) · socket.emitWithAck(event, data, { timeout })", "nil · value", ""),
                    ("socket.join(room) · leave(room) · to(room).emit(…) · broadcast.emit(…) · disconnect()", "", "<code>to</code>/<code>broadcast</code> exclude the socket itself."),
                    ("socket.id · ns · rooms · auth · data · handshake · connected · recovered", "", "<code>recovered</code>: the session came back (<code>recovery</code>). <code>auth</code>: what the client sent; <code>data</code>: a map the program keeps for the socket (from <code>use</code> on); <code>handshake</code>: headers and query."),
                ],
            },
            {
                "h3": "Client",
                "api": [
                    ("socketio.connect(url, { namespace, auth, headers, path = \"/socket.io\", reconnect = true, timeout = 10s })", "SocketIoClient · error", "Returns once connected. Like the JavaScript client, the url's path is the namespace (<code>http://host:3000/admin</code>). A refused connection (auth middleware) is an error value."),
                    ("c.on(event, fn(...args)) · c.on(\"connect\" | \"disconnect\" | \"error\", fn) · c.off(event)", "nil", "Handlers registered right after <code>connect</code> see the first messages."),
                    ("c.emit(event, ...args) · c.emitWithAck(event, data, { timeout = 5s }) · c.disconnect()", "", ""),
                    ("c.id · c.connected · c.recovered", "str · bool · bool", "After a reconnection to a server with <code>recovery</code>, <code>c.recovered</code> says whether the session came back (the missed broadcasts arrive before the next ones)."),
                ],
                "example": r'''
import socketio from "fogu:socketio"
let log = []
const io = socketio.server()
io.on("connection", fn(socket) {
    socket.join("lobby")
    socket.on("chat", fn(msg, ack) {
        io.to("lobby").emit("chat", "echo:" + msg)
        if ack != nil { ack({ ok: true }) }
    })
    socket.on("disconnect", fn(reason) { log.push("bye") })
})
const port = io.listen("127.0.0.1:0")

let got = []
const c = socketio.connect("http://127.0.0.1:" + str(port), { auth: { token: "t1" } })?
c.on("chat", fn(m) { got.push(m) })
c.emit("chat", "hi")
print(c.emitWithAck("chat", "ack me", { timeout: 2s })?)
Fogu.sleep(200ms)
c.disconnect()
Fogu.sleep(200ms)
print(got, log)
io.close()
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-grpc",
        "group": W,
        "title": "fogu:grpc",
        "import": 'import grpc from "fogu:grpc"',
        "intro": "gRPC servers and clients without code generation: the messages are described by a "
        "<a class=\"underline\" href=\"#mod-protobuf\">fogu:protobuf</a> schema (<code>.proto</code> compiled at run time) and "
        "travel as maps. Unary, server streaming, client streaming and bidirectional methods, with each message handled as "
        "it arrives; a stream of messages is a <a class=\"underline\" href=\"#mod-stream\">fogu:stream</a> source and "
        "<code>pipe</code> sends into one. Each request runs as its own <code>fg</code> task. The server answers health checks "
        "(<code>grpc.health.v1</code>) and, when asked, server reflection, so <code>grpcurl</code> works without the <code>.proto</code>.",
        "blocks": [
            {
                "api": [
                    ("grpc.server(schema, { health = true, reflection = false })", "GrpcServer", "<code>health</code>: answer <code>grpc.health.v1.Health/Check</code>; <code>reflection</code>: serve <code>grpc.reflection.v1</code> (and v1alpha)."),
                    ("srv.handle(method, fn(req, call)) · srv.handle({ method: fn }) · srv.service(\"pkg.Service\", { Method: fn })", "nil", "Methods: <code>\"pkg.Service/Method\"</code>, <code>\"pkg.Service.Method\"</code> or a unique <code>\"Method\"</code>. Client streaming and bidirectional: <code>req</code> is a <code>GrpcStream</code> of the requests as they arrive (<code>for m in req</code>, <code>req.next()</code>, <code>stream.from(req)</code>, <code>req.toList()</code>)."),
                    ("call.send(msg) · call.end() · call.metadata · call.peer · call.method · call.cancelled", "", "<code>send</code> for server streaming (or return a list or a stream; <code>s.pipe(call)</code> works too)."),
                    ("srv.use(fn(call))", "nil", "Runs before every handler, in order; returning an error (<code>grpc.status(\"UNAUTHENTICATED\", …)</code>) fails the call."),
                    ("srv.health(service, \"SERVING\" | \"NOT_SERVING\" | \"UNKNOWN\")", "nil", "What health checks answer for <code>service</code> (<code>\"\"</code>: the whole server). By default: <code>SERVING</code> for the server and every service with a handler, <code>NOT_FOUND</code> for others."),
                    ("srv.listen(port | \"host:port\", { cert, key, clientCa })", "int · error", "The port (an int port listens on 127.0.0.1; <code>\"0.0.0.0:port\"</code> for other machines). <code>cert</code>/<code>key</code>: PEM files for TLS; <code>clientCa</code>: clients must present a certificate it signed (mTLS)."),
                    ("srv.serve() · srv.close() · srv.port · srv.address · srv.methods", "", "<code>serve</code> runs until <code>close</code> (start it with <code>fg</code>)."),
                    ("return nil, grpc.status(\"NOT_FOUND\", \"msg\")", "", "Fails the call with that code (any other error is <code>UNKNOWN</code>); <code>grpc.codes</code> lists them."),
                    ("grpc.connect(url, schema, { timeout, metadata, ca, domain, cert, key })", "GrpcClient", "<code>https://</code> uses TLS (system roots or <code>ca</code>; <code>cert</code>/<code>key</code>: a client certificate). Connects on the first call."),
                    ("c.call(method, req, { timeout, metadata })", "value · error", "A list for server streaming; a list of requests for client streaming. Failures: <code>grpc: NOT_FOUND: msg</code>, <code>grpc: DEADLINE_EXCEEDED: …</code>."),
                    ("c.stream(method, req, opts) → s.next() · for m in s · s.toList() · s.close() · s.done · s.received · s.error", "GrpcStream", "The responses one at a time (<code>nil</code> at the end); a <code>fogu:stream</code> source. An error that ends the stream is <code>s.error</code> after a <code>for</code> loop."),
                    ("c.stream(method) → s.send(msg) · s.end() · s.sent", "GrpcStream", "A client-streaming or bidirectional call opened without requests: each <code>send</code> goes out at once, <code>end()</code> says there are no more, and the responses arrive meanwhile. <code>stream.from(ch).pipe(s)</code> sends a channel."),
                    ("c.close() · c.closed", "", "No new calls; the connection closes once the open ones end."),
                ],
                "example": r'''
import grpc from "fogu:grpc"
import protobuf from "fogu:protobuf"
const schema = protobuf.parse("syntax = \"proto3\"; package demo;
message HelloRequest { string name = 1; }
message HelloReply { string message = 1; }
message Num { int32 n = 1; }
service Greeter {
  rpc SayHello (HelloRequest) returns (HelloReply);
  rpc Count (Num) returns (stream Num);
}")?
const srv = grpc.server(schema)
srv.handle("demo.Greeter/SayHello", fn(req, call) {
    if req.name == "" { return nil, grpc.status("INVALID_ARGUMENT", "name is required") }
    return { message: "Hello, " + req.name }
})
srv.handle("Count", fn(req, call) { for i in 0..req.n { call.send({ n: i }) } })
const port = srv.listen("127.0.0.1:0")?
fg srv.serve()

const c = grpc.connect("127.0.0.1:" + str(port), schema)?
print(c.call("SayHello", { name: "Ana" })?)
print(c.call("SayHello", { name: "" }))
print(c.call("Count", { n: 3 })?)
srv.close()
''',
                "run": True,
            },
            {
                "h3": "Streams in both directions",
                "text": "A bidirectional handler reads each request as it arrives and can answer before the next one; the client "
                "sends with <code>send</code> and reads with <code>next</code> or <code>for</code>. Interceptors and health checks need no schema of their own.",
                "example": r'''
import grpc from "fogu:grpc"
import protobuf from "fogu:protobuf"
import stream from "fogu:stream"
const schema = protobuf.parse("syntax = \"proto3\"; package demo;
message Num { int32 n = 1; }
service Calc { rpc Running (stream Num) returns (stream Num); }")?
const srv = grpc.server(schema)
srv.use(fn(call) {
    if call.metadata["token"] != "s3cret" { return nil, grpc.status("UNAUTHENTICATED", "bad token") }
})
srv.handle("Running", fn(nums, call) {
    let total = 0
    for x in nums {
        total = total + x.n
        call.send({ n: total })                 // goes out before the next request
    }
})
const port = srv.listen("127.0.0.1:0")?
fg srv.serve()

const c = grpc.connect("127.0.0.1:" + str(port), schema, { metadata: { token: "s3cret" } })?
const s = c.stream("Running")?
for n in [5, 10, 20] {
    s.send({ n: n })
    print("total", s.next()?.n)
}
s.end()

// a stream of requests, piped in; the responses as a stream
const s2 = c.stream("Running")?
stream.range(1, 5).map(fn(i) { return { n: i } }).pipe(s2)
print(stream.from(s2).map(fn(m) { return m.n }).toList())
srv.close()
''',
                "run": True,
            },
        ],
    },
    {
        "id": "mod-security",
        "group": W,
        "title": "fogu:security",
        "import": 'import security from "fogu:security"',
        "intro": "Security and network auditing: TLS and certificates (rustls, x509-parser, rcgen), port scanning, DNS "
        "(own resolver: UDP with EDNS0, TCP fallback), HTTP security headers, password strength (zxcvbn), TOTP two-factor codes, secret scanning, "
        "Ed25519 signatures, IP ranges (ipnet) and rate limiting. Scan only hosts you are allowed to test.",
        "blocks": [
            {
                "api": [
                    ("security.tls(host, { port = 443, sni, ca, alpn, timeout = 5s })", "map · error", "<code>{ valid, error, protocol, cipher, alpn, daysLeft, handshakeMs, chain }</code> — the chain is inspected even when it is not trusted."),
                    ("security.parseCert(pem | der) · security.selfSigned(names, { days = 365 })", "map · { cert, key }", "<code>subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256</code>."),
                    ("security.scan(host, ports = \"common\", { timeout = 500ms, concurrency = 200, banner = false })", "list · error", "TCP connect scan. Ports: an int, a list, a range (<code>1..1025</code>, end excluded), <code>\"22,80,8000-8100\"</code> (ends included) or <code>\"common\"</code> (about 50 well-known ports). <code>timeout</code>: per connection attempt (a duration or int ms); <code>concurrency</code>: attempts at a time (1–2000). A name with IPv4 and IPv6 addresses is scanned on IPv4. → only the <b>open</b> ports, ascending: <code>[{ port, service, banner }]</code> — <code>service</code> is the well-known name or nil, <code>banner</code> nil unless <code>banner: true</code> and the server sent something within 400 ms (first 256 bytes, trimmed). A name that does not resolve is an error value; closed or filtered ports are just left out."),
                    ("security.dns(name, type = \"A\", { server, timeout = 3s }) · security.reverseDns(ip, opts?)", "list · error", "<code>A AAAA MX TXT NS CNAME SOA CAA SRV PTR…</code> → <code>[{ type, value, ttl }]</code>. Servers: <code>server</code>, <code>$FOGU_DNS</code>, the system's, then 1.1.1.1/8.8.8.8."),
                    ("security.headers(url, { timeout })", "map · error", "HSTS, CSP, X-Content-Type-Options, X-Frame-Options, Referrer-Policy, Permissions-Policy → <code>{ grade, score, present, missing, warnings }</code> (leaky <code>server</code>, unsafe CSP, cookies without Secure/HttpOnly/SameSite…)."),
                    ("security.passwordStrength(pw, [userInputs])", "map", "<code>{ score 0..4, guesses, bits, crackTime, crackTimeOnline, warning, suggestions, estimator }</code> (zxcvbn). The same as <a href=\"#mod-password\"><code>password.strength</code></a>."),
                    ("security.totpSecret() · totp(secret, opts) · verifyTotp(secret, code, { window = 1 }) · otpauthUrl(secret, account, { issuer })", "", "RFC 6238 (SHA-1, 6 digits, 30 s); the URL goes into a QR code for authenticator apps."),
                    ("security.scanSecrets(text) · security.scanFiles(path)", "list", "AWS keys, GitHub/GitLab/Slack/Stripe/OpenAI/Anthropic tokens, private keys, JWTs, passwords in URLs, <code>password = \"…\"</code> → <code>[{ file?, rule, line, column, match }]</code> (redacted)."),
                    ("security.keypair() · sign(privateKey, msg) · verify(publicKey, msg, sig)", "", "Ed25519, base64 keys and signatures."),
                    ("security.constantTimeEq(a, b)", "bool", ""),
                    ("security.cidr(c) · inCidr(ip, c | [c]) · isPrivate(ip) · hosts(c, { limit })", "", ""),
                    ("security.rateLimiter(ratePerSecond, burst) → allow(key?, cost?) · remaining(key) · reset(key?)", "RateLimiter", "A token bucket per key (e.g. the client IP)."),
                ],
                "example": r'''
import security from "fogu:security"
const pair = security.selfSigned(["localhost", "127.0.0.1"], { days: 30 })
const cert = security.parseCert(pair.cert)?
print(cert.commonName, cert.names, cert.daysLeft, cert.selfSigned)
print(security.passwordStrength("password123").score, security.passwordStrength("correct horse battery staple 9!").score)
const secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
print(security.totp(secret, { time: 59, digits: 8 }), security.verifyTotp(secret, "287082", { time: 59 }))
for s in security.scanSecrets("aws_key = \"AKIAIOSFODNN7EXAMPLE\"") { print(s) }
const k = security.keypair()
print(security.verify(k.publicKey, "hello", security.sign(k.privateKey, "hello")))
print(security.cidr("192.168.1.77/24").network, security.inCidr("10.1.2.3", "10.0.0.0/8"), security.isPrivate("8.8.8.8"))
const rl = security.rateLimiter(1, 2)
print(rl.allow("ip"), rl.allow("ip"), rl.allow("ip"))
''',
                "run": True,
            },
            {
                "example": r'''
import security from "fogu:security"
const t = security.tls("example.com")?
print(t.valid, t.protocol, t.daysLeft > 0, t.chain[0].issuer)
print(security.scan("127.0.0.1", "22,80,443,5432")?)
print(security.dns("gmail.com", "MX")?[0].type)
const h = security.headers("https://github.com")?
print(h.grade, h.missing.map(fn(m) { return m.header }))
''',
                "output": "true TLSv1.3 true C=US, O=SSL Corporation, CN=Cloudflare TLS Issuing ECC CA 3\\n[{banner: nil, port: 22, service: ssh}]\\nMX\\nB [permissions-policy]",
                "output_title": "output (with network access)",
            },
        ],
    },
    {
        "id": "mod-websocket",
        "group": W,
        "title": "fogu:websocket",
        "import": 'import websocket from "fogu:websocket"',
        "intro": "WebSocket client (<code>ws://</code>, <code>wss://</code>) and a standalone server; <code>fogu:ws</code> is "
        "the short name of the same module. The same connection object is used by <code>app.ws</code> in "
        "<code>fogu:web</code> and by <code>ws.upgrade</code> in an <code>http.serve</code> handler. Each connection runs on "
        "the shared runtime (no thread per connection): <code>next</code> and <code>accept</code> wait cooperatively and wake "
        "up when a message or a client arrives. A connection is a stream of its messages: <code>for m in ws</code>, "
        "<code>stream.from(ws)</code>, and <code>s.pipe(ws)</code> sends a <a class=\"underline\" href=\"#mod-stream\">stream</a> "
        "or a channel into it.",
        "blocks": [
            {
                "api": [
                    ("import ws from \"fogu:ws\"", "", "The short name of this module: the same functions and connections (<code>ws.connect</code>, <code>ws.listen</code>, <code>ws.upgrade</code>)."),
                    ("websocket.connect(url, { headers, protocols, timeout, ca })", "WebSocket · error", "A rejected handshake (401, 404…) is an error value. <code>ca</code>: a certificate (PEM text or file) to trust for <code>wss://</code>, besides the system's (a self-signed server)."),
                    ("websocket.listen(port, { host, tls: { cert, key } })", "Server · error", "<code>port 0</code> picks a free port; <code>server.accept(timeout?)</code> → WebSocket, fields <code>port url</code>. <code>tls</code> serves <code>wss://</code> (PEM text or files; <code>tls.selfSigned([\"localhost\"])</code> for development)."),
                    ("ws.send(data)", "nil · error", "str → text frame, <a class=\"underline\" href=\"#values\">buffer</a> or list of bytes → binary frame, other values → JSON text."),
                    ("ws.next(timeout?)", "Message · nil", "<code>{ type: \"text\" | \"binary\", data, text, bytes, size, json() }</code>: <code>data</code> is a str for text frames and a buffer for binary ones, <code>text</code> always a str, <code>bytes</code> always a buffer. nil on timeout or when closed."),
                    ("for m in ws · for conn in server", "", "Every message until the connection closes (a network error ends the loop and stays in <code>ws.error</code>) · every client, as <code>accept()</code>."),
                    ("websocket.upgrade(req, (ws, req) => …, { protocols })", "response · error", "In an <a class=\"underline\" href=\"#mod-http\">http.serve</a> handler: return it to answer a request with <code>req.upgrade</code> (101); the function runs in its own task with the connection. <code>protocols</code>: the subprotocols accepted (default: the first the client offers). An error value when the request does not ask for a WebSocket."),
                    ("ws.tryNext() · ws.ping() · ws.close(code = 1000, reason)", "", "<code>tryNext</code>: a queued message or nil, without waiting."),
                    ("ws.open · ws.closeCode · ws.closeReason · ws.path · ws.url · ws.headers · ws.protocol · ws.pending · ws.error", "", "<code>pending</code>: messages queued; <code>error</code>: why the connection failed, or nil."),
                ],
                "example": r'''
import websocket from "fogu:websocket"
const server = websocket.listen(0)?
fg fn() {
    const conn = server.accept()?
    while true {
        const m = conn.next()?
        if m == nil { break }
        if m.type == "binary" {
            conn.send(m.data)                   // a buffer: echoed as a binary frame
        } else {
            conn.send(`echo ${conn.path}: ${m.data}`)
        }
    }
}()
const ws = websocket.connect(server.url + "/room?x=1")?
ws.send("hello")
print(ws.next(2s)?.data)
ws.send({ kind: "json" })
print(ws.next(2s)?.data)
ws.send(bytes([1, 2, 255]))
const m = ws.next(2s)?
print(m.type, m.data, m.size, typeof(m.text))
ws.close()
''',
                "run": True,
            },
            {
                "h3": "Streams, channels and http.serve",
                "example": r'''
import ws from "fogu:ws"
import http from "fogu:http"
import stream from "fogu:stream"

// http.serve: answer the upgrade, the handler runs in its own task
http.serve(18471, (req) => {
    if !req.upgrade { return http.text("a WebSocket endpoint") }
    // each message, upper-cased, straight back: the socket is a stream
    return ws.upgrade(req, (conn, r) => stream.from(conn).map((m) => m.data.upper()).pipe(conn))
}, { quiet: true })?

const conn = ws.connect("ws://127.0.0.1:18471/shout")?
// a channel written by a task goes into the socket...
const lines = chan(8)
fg fn() {
    for w in ["hello", "streams", "and channels"] { lines <- w }
    close(lines)
}()
print("sent", stream.from(lines).pipe(conn, { end: false })?)
// ...and the answers come out of it as a stream
for text in stream.from(conn).map((m) => m.data).take(3) { print(text) }
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-webrtc",
        "group": W,
        "title": "fogu:webrtc",
        "import": 'import webrtc from "fogu:webrtc"',
        "intro": "Peer-to-peer <b>data channels</b> (WebRTC) with other Fogu programs and with browsers, built on "
        "<a class=\"underline\" href=\"https://github.com/algesten/str0m\">str0m</a> (ICE, DTLS, SCTP; no media tracks). "
        "Each peer is a task on the shared runtime with one UDP socket per local address; <code>recv</code>, "
        "<code>accept</code> and <code>wait</code> wait cooperatively. Candidates are gathered before an offer or answer "
        "is made (host addresses, plus a STUN server-reflexive one), so one offer/answer exchange is enough; trickling "
        "with <code>on(\"candidate\")</code> / <code>addCandidate</code> works too. Signaling goes over "
        "<a class=\"underline\" href=\"#mod-web\">fogu:web</a> / <a class=\"underline\" href=\"#mod-websocket\">fogu:websocket</a> "
        "(rooms) or one HTTP POST. Not available on WebAssembly.",
        "blocks": [
            {
                "h3": "Peers and channels",
                "api": [
                    ("webrtc.peer({ iceServers, hosts, port, disconnectTimeout = 15s })", "Peer · error", "<code>iceServers: [{ urls, username?, credential? }]</code> (default <code>stun:stun.l.google.com:19302</code>; <code>[]</code> for none — offline; TURN relays are not supported). <code>hosts</code>: local IPs to use (default: the default-route address and 127.0.0.1)."),
                    ("peer.channel(label, { ordered = true, maxRetransmits, maxPacketLifeTime, protocol, id })", "DataChannel · error", "Gets the open channel with that label, or creates one (before the offer, it goes into it; after the connection, it opens directly)."),
                    ("peer.createOffer() · peer.acceptOffer(sdp) · peer.acceptAnswer(sdp)", "str · error", "SDP text (a browser's <code>{ type, sdp }</code> is accepted too). An offer with no channel asked for opens one named <code>\"data\"</code>. Browser mDNS candidates (<code>*.local</code>) are skipped."),
                    ("peer.addCandidate(c) · peer.on(\"candidate\", fn(c))", "bool", "Trickle ICE: <code>c</code> is <code>\"candidate:…\"</code> or <code>{ candidate }</code>."),
                    ("peer.wait(state = \"connected\", timeout?)", "true · error", "States: <code>new connecting connected disconnected closed</code>; an error on timeout or when the peer closes first."),
                    ("peer.accept(timeout?)", "DataChannel · nil", "A channel the other side opened (nil on timeout or close)."),
                    ("peer.on(event, fn)", "", "<code>state(s)</code>, <code>connected()</code>, <code>channel(ch)</code>, <code>candidate(c)</code>, <code>close()</code> — each call in its own task."),
                    ("peer.state · peer.connected · peer.closed · peer.candidates · peer.addresses · peer.channels · peer.error · peer.close()", "", "A peer whose connection stays lost for <code>disconnectTimeout</code> closes."),
                    ("ch.send(str | buffer)", "nil · error", "str → text message, buffer / list of bytes → binary; queued until the channel opens. At most 128 KB per message (larger: an error value; split it)."),
                    ("ch.recv(timeout?) · for msg in ch · ch.tryRecv()", "str · buffer · nil", "nil on timeout or when the channel closes (which ends the <code>for</code>)."),
                    ("ch.on(\"open\" | \"message\" | \"close\", fn) · ch.wait(timeout?) · ch.close()", "", "With a <code>message</code> handler, messages go to it instead of <code>recv</code>."),
                    ("ch.label · ch.open · ch.closed · ch.ordered · ch.protocol · ch.pending · ch.buffered", "", ""),
                ],
                "example": r'''
import webrtc from "fogu:webrtc"
const opts = { iceServers: [], hosts: ["127.0.0.1"] }
const a = webrtc.peer(opts)?
const b = webrtc.peer(opts)?
const ch = a.channel("chat")
a.acceptAnswer(b.acceptOffer(a.createOffer()?)?)?
a.wait("connected", 5s)?
const other = b.accept(5s)
ch.send("hello")
print(other.label, other.recv(5s))
other.send(bytes([1, 2, 3]))
print(ch.recv(5s))
a.close()
b.close()
''',
                "run": True,
            },
            {
                "h3": "Signaling",
                "api": [
                    ("webrtc.signaling(app, path = \"/rtc\")", "App", "A room-based signaling endpoint on a <code>fogu:web</code> app: a WebSocket at <code>path</code> relaying JSON <code>offer</code>/<code>answer</code>/<code>candidate</code> messages between the members of a room, and the browser client at <code>path/client.js</code>."),
                    ("webrtc.signalingServer(port, { host, path })", "App · error", "The same on its own app and port."),
                    ("webrtc.connect(signalUrl, room, opts?)", "Peer · error", "Joins the room and returns a connected peer whose first channel (<code>opts.label</code>, default <code>\"data\"</code>) is open: <code>peer.channel(\"data\")</code>. The first peer in a room waits (<code>opts.timeout</code>, default forever), the second calls. Also takes the <code>webrtc.peer</code> options, <code>channel</code> and <code>connectTimeout</code>."),
                    ("webrtc.serveHttp(app, path, fn(peer), opts?) · webrtc.connectHttp(url, opts?)", "App · Peer", "Signaling with one HTTP POST (offer in, answer out, <code>application/sdp</code>), like WHIP."),
                    ("webrtc.clientJs", "str", "The browser client: <code>FoguRTC.connect(url, room, { label, iceServers, channel })</code> and <code>FoguRTC.connectHttp(url)</code> resolve to <code>{ pc, channel, send, close }</code>."),
                ],
                "example": r'''
import webrtc from "fogu:webrtc"
import web from "fogu:web"

const app = web.app()
webrtc.signaling(app, "/rtc")           // the room endpoint + /rtc/client.js
app.listen(3000)?

// a Fogu peer waiting in room "chat"; a browser page joins with
//   <script src="/rtc/client.js"></script>
//   const conn = await FoguRTC.connect("/rtc", "chat")
//   conn.channel.onmessage = (e) => console.log(e.data); conn.send("hi")
const peer = webrtc.connect("ws://127.0.0.1:3000/rtc", "chat")?
const ch = peer.channel("data")
for msg in ch { ch.send(str(msg).upper()) }
''',
                "title": "webrtc_chat.fg",
            },
        ],
    },
    {
        "id": "mod-net",
        "group": W,
        "title": "fogu:net",
        "import": 'import net from "fogu:net"',
        "intro": "TCP and UDP sockets on the shared runtime: an operation that waits (<code>accept</code>, reads, writes, "
        "<code>recv</code>, <code>tcpConnect</code>) lets the other <code>fg</code> tasks run. Data is read as a "
        "<a class=\"underline\" href=\"#values\">buffer</a> (<code>read readExact readAll recv</code>) or as text "
        "(<code>readLine readText</code>); writes take a str, a buffer or a list of byte ints. Network failures are error values. "
        "Timeouts are durations or int milliseconds.",
        "blocks": [
            {
                "api": [
                    ("net.tcpListen(\"host:port\", opts?)", "TcpListener · error", "Port 0 picks a free one. Options: <code>reusePort: true</code> (Linux, macOS, BSD) lets several listeners share the port — one per <code>sync.Worker</code> for a server on several cores, the kernel spreads the connections; <code>backlog</code> (default 1024). <code>accept(timeout?)</code> → TcpStream, <code>for conn in listener</code>, <code>setTimeout(d)</code>, <code>close()</code>; fields <code>addr localAddr port</code>."),
                    ("net.tcpConnect(\"host:port\", timeout?)", "TcpStream · error", ""),
                    ("stream.read(n = 64 KiB)", "buffer · nil · error", "What arrived (up to <code>n</code> bytes); <code>nil</code> at the end of the stream."),
                    ("stream.readExact(n) · stream.readAll()", "buffer · error", "Exactly <code>n</code> bytes · everything up to the end of the stream."),
                    ("stream.readLine() · stream.readText(n)", "str · nil · error", "A line without <code>\\n</code>/<code>\\r\\n</code> · up to <code>n</code> bytes as text; <code>nil</code> at the end of the stream."),
                    ("stream.write(data) · stream.writeLine(data)", "int · error", "Bytes written."),
                    ("stream.setTimeout(d) · stream.close()", "", "<code>setTimeout</code> bounds every later operation (a timeout is an error value)."),
                    ("stream.peer · stream.localAddr · stream.open", "", ""),
                    ("net.udpBind(\"host:port\")", "UdpSocket · error", "<code>sendTo(addr, data)</code>, <code>recvFrom(n?)</code> → <code>{ data, text, from, len }</code> (<code>data</code> is a buffer), <code>connect(addr)</code>, <code>send(data)</code>, <code>recv(n?)</code> → buffer, <code>setTimeout(d)</code>, <code>close()</code>; field <code>addr</code>."),
                    ("net.resolve(host)", "list · error", "IP addresses."),
                ],
                "example": r'''
import net from "fogu:net"
const server = net.tcpListen("127.0.0.1:0")?
fg fn() {
    while true {
        const conn = server.accept()?
        fg fn() {                               // one task per connection
            while true {
                const data = conn.read()?       // a buffer · nil at end of stream
                if data == nil { break }
                conn.write(data)?
            }
            conn.close()
        }()
    }
}()

const c = net.tcpConnect(server.addr, 2s)?
c.setTimeout(2s)                                // bounds every later operation
c.write("one\ntwo\n")?
print(c.readLine()?, "|", c.readLine()?)
c.write(bytes([0, 255, 10]))?
const raw = c.readExact(3)?
print(typeof(raw), raw.hex(), raw[1])
c.close()

const a = net.udpBind("127.0.0.1:0")?
const b = net.udpBind("127.0.0.1:0")?
a.sendTo(b.addr, "hello udp")?
const p = b.recvFrom()?
print(p.text, p.len, typeof(p.data), p.from == a.addr)
''',
                "run": True,
            }
        ],
    },
    {
        "id": "mod-tls",
        "group": W,
        "title": "fogu:tls",
        "import": 'import tls from "fogu:tls"',
        "intro": "TLS over TCP (rustls): encrypted clients and servers with the same API as "
        "<a class=\"underline\" href=\"#mod-net\">fogu:net</a> — a <code>TlsStream</code> has every method of a "
        "<code>TcpStream</code> and a <code>TlsListener</code> works like a <code>TcpListener</code> (including "
        "<code>for conn in listener</code>). Certificates and keys are PEM text, a buffer or the path of a PEM file. "
        "HTTPS servers take the same <code>{ cert, key }</code> as the <code>tls</code> option of "
        "<code>app.listen</code> / <code>http.serve</code>.",
        "blocks": [
            {
                "api": [
                    ("tls.connect(\"host:port\", { verify = true, ca, serverName, cert, key, alpn, timeout = 30s })", "TlsStream · error", "<code>ca</code>: the trusted certificates (default: the system's); <code>verify: false</code> accepts any (development only); <code>serverName</code> (alias <code>sni</code>): the name sent and checked (default: the host); <code>cert</code> + <code>key</code>: a client certificate (mutual TLS); <code>alpn</code>: a str or a list."),
                    ("tls.listen(\"host:port\", { cert, key, ca, clientAuth = \"require\", alpn, timeout = 10s })", "TlsListener · error", "<code>ca</code> asks clients for a certificate signed by it (<code>clientAuth: \"optional\"</code> lets clients without one in). Handshakes run in the background (bounded by <code>timeout</code>): <code>accept(timeout?)</code> returns finished connections only; fields <code>addr port failedHandshakes lastError</code>."),
                    ("stream.protocol · stream.cipher · stream.alpn · stream.serverName · stream.peerCert", "", "<code>TLSv1.3</code>, the cipher suite, the negotiated protocol, the SNI name, and the peer's certificate as <code>tls.parseCert</code> describes it (nil when there is none)."),
                    ("tls.upgrade(conn, clientOptions?) · tls.upgradeServer(conn, { cert, key, ... })", "TlsStream · error", "STARTTLS: starts TLS on a plain <code>TcpStream</code> (which is closed afterwards); data received but not read yet is an error."),
                    ("tls.selfSigned(names, { days = 365 })", "{ cert, key } · error", "A self-signed certificate (PEM) for development; names are DNS names or IPs."),
                    ("tls.parseCert(pem | der)", "map · error", "<code>subject commonName issuer names serial notBefore notAfter daysLeft expired selfSigned ca signature keyType keyBits sha256</code>."),
                ],
                "example": r'''
import tls from "fogu:tls"
const pair = tls.selfSigned(["localhost", "127.0.0.1"])?
const server = tls.listen("127.0.0.1:0", { cert: pair.cert, key: pair.key })?
fg fn() {
    for conn in server {
        conn.writeLine("hello " + conn.readLine()?)?
        conn.close()
    }
}()
const c = tls.connect(server.addr, { ca: pair.cert, serverName: "localhost" })?
c.writeLine("tls")?
print(c.readLine()?, c.protocol, c.peerCert.commonName)
c.close()
const _, err = tls.connect(server.addr)       // the system roots do not trust it
print(typeof(err))
''',
                "run": True,
            }
        ],
    },
]
