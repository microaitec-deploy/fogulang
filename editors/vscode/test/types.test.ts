import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { membersInDoc, parseStdlib } from "../scripts/gen-stdlib";
import { completionContext, stdlib } from "../src/core/stdlib";
import { scan } from "../src/core/symbols";
import { chainBefore, membersOfRef, parseChain, receiverType, refLabel, typeMarkdown, variableType } from "../src/core/types";

const md = readFileSync(join(import.meta.dir, "../../../skills/fogu/stdlib.md"), "utf8");

describe("gen-stdlib: the types of the standard library", () => {
  const { data, errors } = parseStdlib(md);

  test("every object the reference writes has a type, and the shipped data is current", () => {
    expect(errors).toEqual([]);
    // src/data/stdlib.json is what the extension ships: regenerate it with `bun run gen`
    expect(JSON.parse(JSON.stringify(data))).toEqual(stdlib);
  });

  test("functions return types, and methods return them again", () => {
    const web = data.modules.find((m) => m.name === "web")!;
    expect(web.members.find((m) => m.name === "app")!.type).toBe("web.App");
    const app = data.types["web.App"].members;
    for (const n of ["get", "post", "put", "patch", "delete", "head", "options", "all"]) expect(app.find((m) => m.name === n)?.type).toBe("web.App");
    // fogu:topcoat and fogu:socketio add their own methods to fogu:web's App
    expect(app.map((m) => m.name)).toContain("procedure");
    expect(data.modules.find((m) => m.name === "sql")!.members.find((m) => m.name === "open")!.type).toBe("sql.Database");
    expect(data.types["sql.Database"].members.find((m) => m.name === "query")!.type).toBe("list");
  });

  test("namespaces: Fogu.signal, system.info, ctx.req, tc.ui, test.skip", () => {
    expect(data.fogu.find((m) => m.name === "signal")!.type).toBe("Fogu.signal");
    expect(data.types["Fogu.signal"].members.map((m) => m.name)).toEqual(expect.arrayContaining(["wait", "on", "off", "emit"]));
    expect(data.types["Fogu"].members).toBe(data.fogu);
    expect(data.types["system.info"].members.map((m) => m.name)).toContain("os");
    expect(data.types["web.Context"].members.find((m) => m.name === "req")!.type).toBe("web.Context.req");
    expect(data.types["web.Context.req"].members.map((m) => m.name)).toEqual(["json", "form", "bytes", "version"]);
    expect(data.types["topcoat.ui"].members.find((m) => m.name === "button")!.type).toBe("topcoat.Html");
    expect(data.types["test.test"].members.map((m) => m.name)).toContain("skip");
    expect(data.types["test.Expectation"].members.map((m) => m.name)).toContain("toEqual");
  });

  test("returns of `a() · b()` → `x · y` are one each", () => {
    const list = data.types["list"].members;
    expect(list.find((m) => m.name === "unshift")!.returns).toBe("nil");
    expect(list.find((m) => m.name === "shift")!.returns).toBe("value");
    expect(data.types["str"].members.find((m) => m.name === "split")!.type).toBe("list");
  });

  test("types described in the doc of the function that returns them", () => {
    expect(data.types["sync.Mutex"].members.map((m) => m.name)).toEqual(["lock", "unlock", "tryLock", "locked"]);
    expect(data.types["sync.Semaphore"].members.map((m) => m.name)).toEqual(["acquire", "tryAcquire", "release", "available", "size"]);
    expect(data.types["net.TcpListener"].members.find((m) => m.name === "accept")!.type).toBe("net.TcpStream");
    // `net.tcpListen(…)` in a doc is a function of fogu:net, not a method
    expect(data.types["sync.Worker"].members.map((m) => m.name)).not.toContain("tcpListen");
    expect(membersInDoc("`lock()` `unlock()` `tryLock()` → bool, field `locked`.", "Mutex").map((m) => [m.name, m.returns])).toEqual([
      ["lock", undefined],
      ["unlock", undefined],
      ["tryLock", "bool"],
      ["locked", undefined],
    ]);
    expect(data.types["http.HttpStream"].members.map((m) => m.name)).toContain("readLine");
    expect(data.types["log.Logger"].members.map((m) => m.name)).toEqual(expect.arrayContaining(["info", "child"]));
    expect(data.types["security.RateLimiter"].members.map((m) => m.name)).toEqual(["allow", "remaining", "reset"]);
  });

  test("an object the reference starts to write without a type is an error", () => {
    const extra = md.replace("## fogu:cron", "## fogu:cron\n\n- `zz.go()` → nil — An object nobody typed.\n");
    expect(parseStdlib(extra).errors.join("\n")).toContain("`zz`");
  });
});

const program = `import web from "fogu:web"
import sql from "fogu:sql"
import time from "fogu:time"
import { test, expect } from "fogu:test"

const app = web.app()
const [db, err] = sql.open("sqlite://x")
const d, e2 = time.parse("2026-01-01")
let parts = "a,b".split(",")
let title: str = load()
const home = Fogu.env["HOME"] ?? "/"
fn handler(n) { return n }

app.get("/", (ctx) => {
    const body = ctx.req.json()
    return ctx.query
})
test("x", () => { expect(1).toBe(1) })
`;
const end = program.length;
const label = (expr: string) => {
  const r = receiverType(program, expr, end);
  return r ? refLabel(r) : undefined;
};

describe("types: what an expression of the standard library is", () => {
  test("variables, from what they were given", () => {
    expect(label("app")).toBe("App (fogu:web)");
    expect(label("db")).toBe("Database (fogu:sql)");
    expect(label("d")).toBe("Date (fogu:time)");
    expect(label("parts")).toBe("list");
    expect(label("title")).toBe("str");
    expect(label("home")).toBe("str");
  });

  test("chains: calls, namespaces, literals, `?`", () => {
    expect(label("web.app()")).toBe("App (fogu:web)");
    expect(label('web.app().get("/", f).post("/a", g)')).toBe("App (fogu:web)");
    expect(label("sql.open(url)?")).toBe("Database (fogu:sql)");
    expect(label("Fogu.signal")).toBe("Fogu.signal");
    expect(label('Fogu.file("x")')).toBe("Fogu.File");
    expect(label('"abc"')).toBe("str");
    expect(label("[1, 2]")).toBe("list");
    expect(label("{ a: 1 }")).toBe("map");
    expect(label("expect(1)")).toBe("Expectation (fogu:test)");
    expect(label("web")).toBe("module fogu:web");
  });

  test("a parameter named as the reference names an object of an imported module", () => {
    expect(label("ctx")).toBe("Context (fogu:web)");
    expect(label("ctx.req")).toBe("Context.req");
    // not when the name is declared otherwise: a function, a parameter with a type
    expect(label("handler")).toBeUndefined();
    expect(receiverType("import web from \"fogu:web\"\nfn f(ctx: Ctx) { ctx }", "ctx", 40)).toBeUndefined();
    // and only with the module imported
    expect(receiverType("app.get(\"/\", (ctx) => ctx)", "ctx", 20)).toBeUndefined();
  });

  test("what is declared after the position does not count", () => {
    const text = "import web from \"fogu:web\"\nx.\nconst x = web.app()\n";
    expect(receiverType(text, "x", text.indexOf("x."))).toBeUndefined();
    expect(receiverType(text, "x", text.length)).toEqual({ kind: "type", key: "web.App" });
  });

  test("unknown stays unknown", () => {
    expect(label("load()")).toBeUndefined();
    expect(label("parts[0]")).toBeUndefined();
    expect(label("nobody")).toBeUndefined();
  });

  test("members and hover text", () => {
    const app = membersOfRef(receiverType(program, "app", end)!)!.map((m) => m.name);
    expect(app).toEqual(expect.arrayContaining(["get", "use", "listen", "static", "ws"]));
    expect(variableType(program, "db", end)).toEqual({ kind: "type", key: "sql.Database" });
    const md = typeMarkdown({ kind: "type", key: "web.App" }, "const app: App (fogu:web)");
    expect(md).toContain("const app: App (fogu:web)");
    expect(md).toContain("`listen(…)`");
  });
});

describe("types: the receiver before a dot", () => {
  const before = (line: string) => chainBefore(scan(line).code);
  test("chains, with strings blanked", () => {
    expect(before('const x = web.app().get("/a.b", f)')).toBe('web.app().get("    ", f)');
    expect(before("    return ctx.req")).toBe("ctx.req");
    expect(before("x = foo?.bar(1)?")).toBe("foo?.bar(1)?");
    expect(before("print(a + b")).toBe("b");
    expect(before("x = [1, 2]")).toBe("[1, 2]");
  });
  test("parseChain", () => {
    expect(parseChain("a.b(x).c[0]?")).toEqual({
      base: "a",
      ops: [
        { op: "name", name: "b", call: true },
        { op: "name", name: "c", call: false },
        { op: "index" },
      ],
    });
    expect(parseChain("a + b")).toBeUndefined();
  });
  test("completion after a call or a literal", () => {
    expect(completionContext("web.app().", "web.app().")).toEqual({ kind: "member", object: "", prefix: "" });
    expect(completionContext('"a,b".sp', '"a,b".sp')).toEqual({ kind: "member", object: "", prefix: "sp" });
    expect(completionContext("ctx.req.js", "ctx.req.js")).toEqual({ kind: "member", object: "req", prefix: "js" });
  });
});
