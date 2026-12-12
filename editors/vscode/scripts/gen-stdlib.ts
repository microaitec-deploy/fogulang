// Builds src/data/stdlib.json from the generated standard library reference
// lang/skills/fogu/stdlib.md: the global functions, the `Fogu` object, every
// `fogu:*` module, and the types of the values they return — `web.app()` is an
// App, whose `get(…)` returns an App again; `ctx.req.json()`; `Fogu.signal.on`.
//
// The reference names objects by a variable (`app.get(…)`, `ctx.method`,
// `res.status`): OBJECTS says which type each of those variables is, per
// module. A variable the reference uses that OBJECTS does not know is an
// error, so a new object in the reference is not silently left untyped.
//
// Run with: bun scripts/gen-stdlib.ts [path/to/stdlib.md]
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export interface Member {
  name: string;
  /** e.g. `fs.readText(path)` */
  signature: string;
  returns?: string;
  doc?: string;
  kind: "function" | "property";
  /** the type (a key of `types`) of what it returns, or of the property */
  type?: string;
}

export interface ModuleInfo {
  /** `fs` for `fogu:fs` */
  name: string;
  /** default import name used in the docs */
  alias: string;
  summary: string;
  members: Member[];
}

export interface TypeInfo {
  /** `App`, `str`, `Fogu.signal` */
  name: string;
  /** the module that documents it (`web`); "" for the built-in types and the Fogu object */
  module: string;
  doc?: string;
  members: Member[];
}

export interface StdlibData {
  globals: Member[];
  fogu: Member[];
  modules: ModuleInfo[];
  /** `web.App`, `str`, `Fogu`, `Fogu.signal`, `system.info` … */
  types: Record<string, TypeInfo>;
  /**
   * The variable names the reference gives each module's objects (`ctx` of
   * fogu:web is a Context): the type of a callback's parameter of that name.
   */
  objects: Record<string, Record<string, string>>;
}

/** The variables the reference writes objects as, per module: variable → type name. */
export const OBJECTS: Record<string, Record<string, string>> = {
  types: { schema: "Schema" },
  time: { d: "Date" },
  fs: { r: "ReadStream" },
  stream: { s: "Stream" },
  regex: { re: "Regex" },
  kv: { store: "Store" },
  sql: { db: "Database" },
  orm: { db: "Client" },
  surrealkv: { db: "SurrealKV", tx: "Txn" },
  redis: { r: "Redis" },
  s3: { store: "S3" },
  scylla: { db: "Scylla" },
  surrealdb: { db: "SurrealDB", live: "Live" },
  etcd: { db: "Etcd" },
  http: { res: "Response", req: "Request", server: "Server", ws: "ServerWebSocket" },
  web: { app: "App", router: "Router", ctx: "Context" },
  topcoat: { html: "Html", shard: "Shard", app: "web.App", ui: "tc.ui" },
  socketio: { io: "SocketIoServer", app: "web.App", socket: "Socket", broadcast: "Broadcast", c: "SocketIoClient" },
  grpc: { srv: "GrpcServer", call: "GrpcCall", c: "GrpcClient", s: "GrpcStream" },
  websocket: { ws: "WebSocket" },
  webrtc: { peer: "Peer", ch: "DataChannel" },
  net: { stream: "TcpStream" },
  tls: { stream: "TlsStream" },
  events: { e: "Emitter" },
  cron: { job: "CronJob" },
  nats: { nc: "Nats", sub: "Subscription", msg: "Message", js: "JetStream", consumer: "Consumer", f: "NatsFogu" },
  rabbitmq: { mq: "RabbitMQ", msg: "Message" },
  mqtt: { m: "Mqtt" },
  broker: { b: "Broker" },
  kafka: { k: "Kafka", c: "KafkaConsumer", record: "KafkaRecord" },
  fogumq: { mq: "FoguMQ", channel: "Channel" },
  "foguMQ-client": { mq: "FoguMQClient", job: "Job" },
  bullmq: { q: "BullQueue", w: "BullWorker", job: "BullJob" },
  mail: { mailer: "Mailer" },
  ai: { client: "AiClient", agent: "Agent", server: "McpServer", mcp: "McpClient" },
  ssh: { s: "Ssh", tunnel: "Tunnel", mount: "Mount", sh: "SshShell" },
  ffi: { lib: "Library" },
  vm: { script: "VmScript", ctx: "VmContext", task: "VmTask" },
  html: { doc: "HtmlDocument", el: "HtmlElement" },
  webview: { browser: "Browser", page: "Page" },
  image: { img: "Image" },
  plot: { fig: "Figure" },
  docker: { p: "ComposeProject", df: "Dockerfile" },
  service: { svc: "Service" },
  protobuf: { schema: "ProtoSchema" },
};

/** Variables the reference writes that are not objects of that module (a cross-reference). */
const NOT_OBJECTS: Record<string, string[]> = { path: ["fs"] };

/** The built-in types: the section "Strings, lists, maps and buffers" writes them as s, l, m, b. */
const BUILTIN: Record<string, string> = { s: "str", l: "list", m: "map", b: "buffer" };

/** Types that have the members of another (the reference says "as in …"). */
const SAME_AS: Record<string, string> = {
  "http.HttpStream": "fs.ReadStream",
  "fs.WriteStream": "fs.ReadStream",
};

/** Return types a module defines itself, though another module has a type of that name. */
const LOCAL_TYPES: Record<string, string[]> = { web: ["Response"] };

const IDENT = /^[A-Za-z_][A-Za-z0-9_]*$/;

/**
 * The methods and fields a doc lists for the type a function returns, when the
 * reference describes them there instead of in bullets of their own:
 * "`lock()` `unlock()` `tryLock()` → bool, field `locked`".
 */
export function membersInDoc(doc: string, typeName: string, aliases: Set<string> = new Set()): Member[] {
  const out: Member[] = [];
  const seen = new Set<string>();
  const re = /`(?:([a-z]{1,3})\.)?([a-z][A-Za-z0-9_]*)\(([^`]*)\)`(?:\s*→\s*([A-Za-z{][\w{}, ]*?)(?=[,.;]|\s+`|\s*$|\s+[a-z]))?/g;
  for (let m = re.exec(doc); m; m = re.exec(doc)) {
    // `net.tcpListen(…)`, `tls.selfSigned(…)`: a function of a module, not a method
    if (seen.has(m[2]) || (m[1] && aliases.has(m[1]))) continue;
    seen.add(m[2]);
    const member: Member = { name: m[2], signature: `${typeName}.${m[2]}(${m[3]})`, kind: "function" };
    if (m[4]) member.returns = m[4].trim();
    out.push(member);
  }
  // `text(t) succeed(msg?) stop()` inside one pair of backticks
  for (const block of doc.match(/`[a-z][^`]*\)[^`]*`/g) ?? []) {
    for (const c of block.slice(1, -1).matchAll(/(?:^|\s)([a-z][A-Za-z0-9_]*)\(([^()]*)\)/g)) {
      if (seen.has(c[1])) continue;
      seen.add(c[1]);
      out.push({ name: c[1], signature: `${typeName}.${c[1]}(${c[2]})`, kind: "function" });
    }
  }
  // "field `locked`", "fields `available size`", "Fields: `url issuer`", "; field `addr`"
  for (const f of doc.matchAll(/\b[Ff]ields?:?\s+`([a-z][\w ]*)`/g)) {
    for (const n of f[1].split(/\s+/)) {
      if (!n || seen.has(n)) continue;
      seen.add(n);
      out.push({ name: n, signature: `${typeName}.${n}`, kind: "property" });
    }
  }
  return out;
}

/** `- \`a.b(x) · a.c(y)\` → ret — doc` */
function parseBullet(line: string): { sigs: string[]; returns?: string; doc?: string } | undefined {
  const m = /^- `([^`]+)`(.*)$/.exec(line);
  if (!m) return undefined;
  let rest = m[2].trim();
  let returns: string | undefined;
  let doc: string | undefined;
  if (rest.startsWith("→")) {
    rest = rest.slice(1).trim();
    const i = rest.indexOf(" — ");
    if (i >= 0) {
      returns = rest.slice(0, i).trim();
      doc = rest.slice(i + 3).trim();
    } else {
      returns = rest.trim();
    }
  } else if (rest.startsWith("—")) {
    doc = rest.slice(1).trim();
  }
  if (returns === "—") returns = undefined;
  return { sigs: m[1].split(" · ").map((s) => s.trim()), returns, doc };
}

/** The top-level `.` segments of a signature: `io.of("/ns").on(x)` → `io`, `of("/ns")`, `on(x)`. */
function segments(sig: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let from = 0;
  for (let i = 0; i < sig.length; i++) {
    const c = sig[i];
    if (c === "(" || c === "[" || c === "{") depth++;
    else if (c === ")" || c === "]" || c === "}") depth--;
    else if (c === "." && depth === 0 && sig[i + 1] !== "." && sig[i - 1] !== ".") {
      out.push(sig.slice(from, i));
      from = i + 1;
    }
  }
  out.push(sig.slice(from));
  return out.map((s) => s.trim());
}

/** The returns of each signature: `a() · b()` → `x · y` gives one each; otherwise all share it. */
function returnsPer(sigs: string[], returns?: string): (string | undefined)[] {
  if (!returns) return sigs.map(() => undefined);
  const parts = returns.split(" · ").map((s) => s.trim());
  if (sigs.length > 1 && parts.length === sigs.length) return parts;
  return sigs.map(() => returns);
}

class Builder {
  data: StdlibData = { globals: [], fogu: [], modules: [], types: {}, objects: {} };
  /** members of each type whose type is to be resolved: [key, member, module] */
  pending: [Member, string][] = [];
  errors: string[] = [];

  type(key: string, name: string, module: string): TypeInfo {
    return (this.data.types[key] ??= { name, module, members: [] });
  }

  /** Adds (or completes) a member; `display` is how its signature starts (`app.get`). */
  add(list: Member[], module: string, display: string, seg: string, returns?: string, doc?: string): Member | undefined {
    const m = /^([A-Za-z_][A-Za-z0-9_]*)\s*(\()?/.exec(seg);
    if (!m || !IDENT.test(m[1])) return undefined;
    const name = m[1];
    const kind: Member["kind"] = m[2] ? "function" : "property";
    const signature = display ? `${display}.${seg}` : seg;
    const existing = list.find((x) => x.name === name);
    if (existing) {
      if (existing.kind === "property" && kind === "function") existing.kind = kind;
      if (!existing.returns && returns) existing.returns = returns;
      if (!existing.doc && doc) existing.doc = doc;
      return existing;
    }
    const member: Member = { name, signature, kind };
    if (returns) member.returns = returns;
    if (doc) member.doc = doc;
    list.push(member);
    this.pending.push([member, module]);
    return member;
  }

  /**
   * One signature of a bullet, on an owner (a type key, or the module's own
   * member list when `ownerKey` is undefined): `a.b.c(x)` walks `a` (a
   * namespace) then adds `c` to it; a call in the middle (`of("/ns")`) adds
   * that call and stops (what it returns is not described).
   */
  addPath(module: string, rootList: Member[], rootDisplay: string, rootKey: string | undefined, segs: string[], returns?: string, doc?: string): string | undefined {
    let list = rootList;
    let display = rootDisplay;
    let key = rootKey;
    for (let i = 0; i < segs.length; i++) {
      const seg = segs[i];
      const last = i === segs.length - 1;
      // `get/post/put(path, …)`
      const slash = /^([A-Za-z_]\w*(?:\/[A-Za-z_]\w*)+)(.*)$/.exec(seg);
      if (slash && last) {
        for (const n of slash[1].split("/")) this.add(list, module, display, n + slash[2], returns, doc);
        return key;
      }
      if (last) {
        this.add(list, module, display, seg, returns, doc);
        return key;
      }
      if (/\(/.test(seg)) {
        // a call in the middle: the member is the call; the rest is on its result
        this.add(list, module, display, seg, undefined, doc);
        return undefined;
      }
      // a namespace: `Fogu.signal`, `system.info`, `ctx.req`, `tc.ui`
      const member = this.add(list, module, display, seg, undefined, undefined);
      if (!member) return undefined;
      const nsKey = key ? `${key}.${member.name}` : `${module}.${member.name}`;
      const nsName = display ? `${display}.${member.name}` : member.name;
      const ns = this.type(nsKey, nsName, module);
      member.type = nsKey;
      list = ns.members;
      display = nsName;
      key = nsKey;
    }
    return key;
  }

  /** One bullet of a module (or of the Fogu object, or of the built-in types). */
  bullet(module: string, alias: string, objects: Record<string, string>, b: { sigs: string[]; returns?: string; doc?: string }, mod?: ModuleInfo) {
    const per = returnsPer(b.sigs, b.returns);
    // where a signature without a prefix goes (`· off(name)`): the owner of the one before it
    let owner: { list: Member[]; display: string; key?: string } | undefined;
    for (let k = 0; k < b.sigs.length; k++) {
      const sig = b.sigs[k];
      const segs = segments(sig);
      const head = /^([A-Za-z_][\w-]*)/.exec(segs[0])?.[1];
      const ret = per[k];
      if (!head || !/^[A-Za-z_]/.test(sig) || /\s/.test(segs[0].replace(/\(.*$/s, ""))) {
        owner = undefined;
        continue; // `@event: "js"`, `in the browser: …`, `opts: { … }`
      }
      const prefixed = segs.length > 1;
      if (prefixed && head === alias && alias) {
        // `fs.readText(…)`, `Fogu.signal.on(…)`, `system.info.os`
        const list = module === "Fogu" ? this.data.fogu : mod!.members;
        const key = module === "Fogu" ? "Fogu" : undefined;
        const ns = this.addPath(module, list, alias, key, segs.slice(1), ret, b.doc);
        owner = ns ? { list: this.data.types[ns].members, display: this.data.types[ns].name, key: ns } : { list, display: alias, key };
        continue;
      }
      if (prefixed && objects[head]) {
        const t = objects[head];
        const key = this.typeKey(module, t);
        const info = this.type(key, key.includes(".") && !BUILTIN_KEYS.has(key) ? key.slice(key.indexOf(".") + 1) : key, key.includes(".") ? key.slice(0, key.indexOf(".")) : "");
        const ns = this.addPath(module, info.members, info.name, key, segs.slice(1), ret, b.doc);
        owner = ns ? { list: this.data.types[ns].members, display: this.data.types[ns].name, key: ns } : { list: info.members, display: info.name, key };
        continue;
      }
      if (prefixed && mod && !alias && mod.members.some((m) => m.name === head)) {
        // a named import with members of its own: `test.skip(…)`, `describe.each(rows)(…)`
        const fn = mod.members.find((m) => m.name === head)!;
        const nsKey = `${module}.${head}`;
        this.type(nsKey, head, module);
        fn.type ??= nsKey;
        this.addPath(module, this.data.types[nsKey].members, head, nsKey, segs.slice(1), ret, b.doc);
        owner = undefined;
        continue;
      }
      if (prefixed && owner && segs[0].includes("(")) {
        // a continuation that is a call on the same owner: `· to(room).emit(…)`
        this.addPath(module, owner.list, owner.display, owner.key, segs, ret, b.doc);
        continue;
      }
      if (prefixed) {
        if (!(NOT_OBJECTS[module] ?? []).includes(head) && head !== alias) this.errors.push(`${module}: \`${sig}\` — the variable \`${head}\` is in no OBJECTS entry`);
        owner = undefined;
        continue;
      }
      // no prefix: a matcher of fogu:test, a continuation, a global, a named import's function
      if (module === "test" && /^to[A-Z]/.test(head)) {
        const info = this.type("test.Expectation", "Expectation", "test");
        this.add(info.members, module, "expect(value)", segs[0], ret, b.doc);
        continue;
      }
      if (owner) {
        this.addPath(module, owner.list, owner.display, owner.key, segs, ret, b.doc);
        continue;
      }
      if (module === "" && !mod) {
        this.add(this.data.globals, "", "", sig, ret, b.doc);
        continue;
      }
      if (mod && !alias) {
        this.add(mod.members, module, "", sig, ret, b.doc);
        owner = { list: mod.members, display: "" };
      }
    }
  }

  /** The key of a type named in OBJECTS: `App` in web → `web.App`; `web.App` and `tc.ui` as written. */
  typeKey(module: string, t: string): string {
    if (BUILTIN_KEYS.has(t)) return t;
    if (t === "tc.ui") return "topcoat.ui";
    return t.includes(".") ? t : `${module}.${t}`;
  }

  /** The type a return text names: `Response · error` → `http.Response`, `list` → `list`. */
  resolve(returns: string | undefined, module: string): string | undefined {
    if (!returns) return undefined;
    for (const raw of returns.split(/\s+·\s+|\s*\|\s*/)) {
      const t = raw.trim().replace(/\?$/, "");
      if (!t || /^(nil|error|value|—|any|bool|int|float|number)$/.test(t)) continue;
      if (t.startsWith("{")) return "map";
      if (t.startsWith("[")) return "list";
      const word = /^([A-Za-z_][\w]*)/.exec(t)?.[1];
      if (!word) return undefined;
      if (BUILTIN_KEYS.has(word)) return word;
      if (word === "Buffer") return "buffer";
      if (!/^[A-Z]/.test(word)) return undefined;
      if (this.data.types[`${module}.${word}`] || (LOCAL_TYPES[module] ?? []).includes(word)) {
        this.type(`${module}.${word}`, word, module);
        return `${module}.${word}`;
      }
      const all = Object.keys(this.data.types).filter((k) => k.endsWith(`.${word}`) && this.data.types[k].name === word);
      if (all.length === 1) return all[0];
      // named but not described: a type of its own, without members (its name shows)
      const key = `${module}.${word}`;
      this.type(key, word, module);
      return key;
    }
    return undefined;
  }
}

const BUILTIN_KEYS = new Set(["str", "list", "map", "buffer"]);

export function parseStdlib(md: string): { data: StdlibData; errors: string[] } {
  const B = new Builder();
  const data = B.data;
  for (const k of BUILTIN_KEYS) B.type(k, k, "");
  B.type("Fogu", "Fogu", "");
  const sections = md.split(/^## /m).slice(1);
  for (const sec of sections) {
    const lines = sec.split("\n");
    const title = lines[0].trim();
    const body = lines.slice(1);
    const bullets = () => {
      const out: { sigs: string[]; returns?: string; doc?: string }[] = [];
      let inCode = false;
      for (const l of body) {
        if (l.startsWith("```")) {
          inCode = !inCode;
          continue;
        }
        if (inCode) continue;
        const b = parseBullet(l);
        if (b) out.push(b);
      }
      return out;
    };
    if (title === "Global functions") {
      for (const b of bullets()) B.bullet("", "", {}, b);
    } else if (title === "Strings, lists, maps and buffers") {
      for (const b of bullets()) B.bullet("", "", BUILTIN, b, { name: "", alias: "", summary: "", members: [] });
    } else if (title === "The Fogu object") {
      for (const b of bullets()) B.bullet("Fogu", "Fogu", {}, b);
    } else if (title.startsWith("fogu:")) {
      const name = title.slice(5).trim();
      // the section's own import (the first one naming this module)
      const imp = body.map((l) => new RegExp(`^import\\s+([A-Za-z_]\\w*)\\s+from\\s+"fogu:${name}"`).exec(l)).find(Boolean);
      const named = body.some((l) => new RegExp(`^import\\s*\\{[^}]*\\}\\s*from\\s+"fogu:${name}"`).test(l));
      // modules used with named imports only (fogu:test, fogu:orm): bare member names
      const alias = imp ? imp[1] : named ? "" : name.replace(/[^A-Za-z0-9_]/g, "_");
      const summary =
        body.find((l) => l.trim() !== "" && !l.startsWith("```") && !l.startsWith("import ") && !l.startsWith("- ") && !l.startsWith("#"))?.trim() ?? "";
      const mod: ModuleInfo = { name, alias, summary, members: [] };
      data.modules.push(mod);
      for (const b of bullets()) B.bullet(name, alias, OBJECTS[name] ?? {}, b, mod);
      for (const v of Object.keys(OBJECTS[name] ?? {})) {
        const key = B.typeKey(name, OBJECTS[name][v]);
        if (!data.types[key]) B.errors.push(`${name}: OBJECTS names \`${v}\` but the reference never writes it`);
      }
    }
  }
  // the type of what each member returns (now that every type is known)
  for (const [m, module] of B.pending) {
    if (m.type) continue;
    const t = B.resolve(m.returns, module);
    if (t) m.type = t;
  }
  const aliases = new Set(data.modules.map((m) => m.alias).filter(Boolean));
  // types described only in the doc of the function that returns them
  for (const [m, module] of B.pending) {
    const t = m.type && data.types[m.type];
    if (!t || t.members.length || BUILTIN_KEYS.has(m.type!) || !m.doc || m.type!.split(".").length !== 2) continue;
    for (const x of membersInDoc(m.doc, t.name, aliases)) {
      const r = B.resolve(x.returns, module);
      if (r) x.type = r;
      t.members.push(x);
    }
  }
  for (const [key, from] of Object.entries(SAME_AS)) {
    const t = data.types[key];
    const src = data.types[from];
    if (t && src) for (const m of src.members) if (!t.members.some((x) => x.name === m.name)) t.members.push(m);
  }
  // http.client(…) takes the functions of the module as methods
  const httpClient = data.types["http.HttpClient"];
  const http = data.modules.find((m) => m.name === "http");
  if (httpClient && http) {
    for (const n of ["get", "post", "put", "patch", "delete", "head", "request"]) {
      const m = http.members.find((x) => x.name === n);
      if (m && !httpClient.members.some((x) => x.name === n)) httpClient.members.push({ ...m, signature: m.signature.replace(/^http\./, "client.") });
    }
  }
  // a child logger: "same methods + `child`"
  const logger = data.types["log.Logger"];
  const log = data.modules.find((m) => m.name === "log");
  if (logger && log) for (const m of log.members) if (!logger.members.some((x) => x.name === m.name)) logger.members.push({ ...m, signature: m.signature.replace(/^log\./, "logger.") });
  // `security.rateLimiter(rate, burst) → allow(key?, cost?) · remaining(key) · reset(key?)` (in the signature itself)
  const limiter = data.types["security.RateLimiter"];
  const security = data.modules.find((m) => m.name === "security");
  if (limiter && security) {
    for (const [n, params, ret] of [["allow", "key?, cost?", "bool"], ["remaining", "key", "int"], ["reset", "key?", undefined]] as const) {
      security.members = security.members.filter((x) => x.name !== n);
      limiter.members.push({ name: n, signature: `limiter.${n}(${params})`, kind: "function", ...(ret ? { returns: ret } : {}) });
    }
  }
  data.types.Fogu.members = data.fogu;
  for (const [module, vars] of Object.entries(OBJECTS)) {
    data.objects[module] = {};
    for (const [v, t] of Object.entries(vars)) {
      const key = B.typeKey(module, t);
      if (data.types[key]) data.objects[module][v] = key;
    }
  }
  // a type's doc: where it comes from
  for (const [key, t] of Object.entries(data.types)) {
    if (t.doc) continue;
    if (BUILTIN_KEYS.has(key)) t.doc = `The built-in \`${key}\` type.`;
    else if (key === "Fogu") t.doc = "The runtime object, available everywhere without an import.";
    else if (t.module) t.doc = `From \`fogu:${t.module}\`.`;
  }
  return { data, errors: B.errors };
}

if (import.meta.main) {
  const src = process.argv[2] ?? join(import.meta.dir, "../../../skills/fogu/stdlib.md");
  const { data, errors } = parseStdlib(readFileSync(src, "utf8"));
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exit(1);
  }
  const outDir = join(import.meta.dir, "../src/data");
  mkdirSync(outDir, { recursive: true });
  writeFileSync(join(outDir, "stdlib.json"), JSON.stringify(data, null, 1) + "\n");
  const n = data.modules.reduce((a, m) => a + m.members.length, 0);
  const types = Object.values(data.types);
  const typed = [...data.modules.flatMap((m) => m.members), ...types.flatMap((t) => t.members)].filter((m) => m.type).length;
  console.log(
    `stdlib.json: ${data.globals.length} globals, ${data.fogu.length} Fogu members, ${data.modules.length} modules, ${n} module members, ` +
      `${types.length} types with ${types.reduce((a, t) => a + t.members.length, 0)} members, ${typed} members with a known result type`
  );
}
