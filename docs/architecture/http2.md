# Design note: HTTP/2

Status: implemented (0.8.9) · `crates/fogu-std/src/native/network/http.rs` (the
server), `http_client.rs` (the client) · test `tests/spec/http2_tls.fg`.

## Problem

The FoguIAM report listed HTTP/2 as "not validated". It was not there: an HTTPS
server offered only `http/1.1` by ALPN, and `fogu:http`'s client (reqwest without its
`http2` feature) spoke only HTTP/1.1. Browsers and proxies that would use HTTP/2 fell
back to one request per connection at a time.

## Decisions

- **Server, over TLS.** `http.serve` / `app.listen` with `tls` offers `h2` then
  `http/1.1` by ALPN (a `tls.alpn` option still decides). When the handshake chooses
  `h2`, the connection is served by hyper's HTTP/2 connection
  (`hyper::server::conn::http2`) with the same service as HTTP/1.1, so routes,
  middlewares, limits, timeouts of handlers and errors behave the same. Header lists
  are limited to `maxHeaderBytes`; keep-alive pings every 30 s drop dead clients. A
  closed server sends GOAWAY and lets the streams in progress finish.
- **The host.** HTTP/2 has no `Host` header (it is the `:authority` pseudo-header,
  in the URI): it is copied into `headers.host` when the client sent none, so code that
  reads it works on both versions.
- **`req.version`**: `"HTTP/2"` or `"HTTP/1.1"` (also `ctx.req.version` in `fogu:web`).
- **Client.** reqwest's `http2` and `native-tls-alpn` features: an HTTPS request
  offers `h2` and uses it when the server agrees. `res.version` says which.
- **Plain HTTP stays HTTP/1.1.** No h2c (HTTP/2 without TLS): browsers never use it,
  and the plain server on Linux is the direct server on the interpreter's reactor
  (`direct-http.md`), whose parser is HTTP/1.1. A TLS-terminating proxy in front talks
  HTTP/1.1 to it, as nginx does by default.

## What it costs

Nothing on the plain path (no change). On TLS, one check of the negotiated protocol
per connection. The client gains the `h2` crate, already linked through hyper and
tonic.

## Not done

- h2c, prior knowledge or `Upgrade: h2c`.
- WebSocket over HTTP/2 (RFC 8441): browsers open an HTTP/1.1 connection for it,
  which the server still offers.
- Server push (browsers dropped it).
