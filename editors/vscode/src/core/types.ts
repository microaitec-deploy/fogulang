// The types of values of the standard library, in the user's code (no vscode
// imports: unit-tested). From the data of stdlib.json — what each function of
// `fogu:*` and of the Fogu object returns, and the members of each of those
// types — it works out what an expression is:
//
//   const app = web.app()          app is an App (fogu:web)
//   app.get("/", (ctx) => …)       ctx is a Context: the reference's name for it
//   ctx.req.json()                 ctx.req is a namespace of Context
//   const [db, err] = sql.open(u)  db is a Database (the value of `Database · error`)
//   Fogu.signal.                   a namespace of the Fogu object
//   "a,b".split(",")               a list
//
// It is a reader of expressions, not a type checker: what it cannot tell, it
// leaves unknown (and the editor then offers nothing rather than a guess).
import { importedModules, moduleByName, stdlib, type Member, type TypeInfo } from "./stdlib";
import { scan } from "./symbols";

/** What an expression is: a type of stdlib.json, or a module (`fs` of `import fs from "fogu:fs"`). */
export type TypeRef = { kind: "type"; key: string } | { kind: "module"; name: string };

const IDENT = /[A-Za-z_][A-Za-z0-9_]*/;
const BUILTIN = new Set(["str", "list", "map", "buffer"]);
const KEYWORDS = new Set(["return", "if", "else", "while", "for", "in", "match", "fn", "let", "const", "fg", "defer", "new", "case", "default"]);

export function typeOf(key: string): TypeInfo | undefined {
  return stdlib.types[key];
}

/** The members of what an expression is (a module's functions, a type's methods and fields). */
export function membersOfRef(ref: TypeRef): Member[] | undefined {
  if (ref.kind === "module") return moduleByName(ref.name)?.members;
  return stdlib.types[ref.key]?.members;
}

// ------------------------------------------------------------------ chains

/**
 * The receiver that ends `code` (strings and comments blanked, as `scan`
 * makes them): `web.app().get("/", f)` in `… = web.app().get("/", f)`.
 * Undefined when what ends it is not a receiver.
 */
export function chainBefore(code: string): string | undefined {
  let i = code.length;
  const skipSpace = () => {
    while (i > 0 && /[ \t]/.test(code[i - 1])) i--;
  };
  skipSpace();
  const end = i;
  for (;;) {
    if (i > 0 && code[i - 1] === "?") i--; // `x?` (an error propagated)
    const c = code[i - 1];
    if (c === ")" || c === "]") {
      const open = c === ")" ? "(" : "[";
      let depth = 0;
      let j = i - 1;
      for (; j >= 0; j--) {
        if (code[j] === c) depth++;
        else if (code[j] === open && --depth === 0) break;
      }
      if (j < 0) return undefined;
      i = j;
      // a call or an index: `f(…)`, `xs[0]`; else a list literal / parenthesized expression
      const k = i;
      while (i > 0 && /\w/.test(code[i - 1])) i--;
      if (i === k) {
        if (c === "]") return code.slice(i, end).trim(); // `[1, 2]`
        if (k > 0 && (code[k - 1] === ")" || code[k - 1] === "]")) continue; // `f(a)(b)`
        return code.slice(i, end).trim(); // `(expr)`
      }
    } else if (c === '"' || c === "'") {
      const j = code.lastIndexOf(c, i - 2);
      if (j < 0) return undefined;
      return code.slice(j, end).trim();
    } else if (c === "}") {
      // a map literal (or a block: then nothing follows it with a dot anyway)
      let depth = 0;
      let j = i - 1;
      for (; j >= 0; j--) {
        if (code[j] === "}") depth++;
        else if (code[j] === "{" && --depth === 0) break;
      }
      if (j < 0) return undefined;
      return code.slice(j, end).trim();
    } else if (c !== undefined && /\w/.test(c)) {
      while (i > 0 && /\w/.test(code[i - 1])) i--;
    } else {
      return undefined;
    }
    // more of the chain before it: `a.b`, `a?.b`, `a\n  .b`
    let j = i;
    while (j > 0 && /\s/.test(code[j - 1])) j--;
    if (j > 0 && code[j - 1] === ".") {
      j--;
      if (j > 0 && code[j - 1] === "?") j--;
      while (j > 0 && /\s/.test(code[j - 1])) j--;
      i = j;
      continue;
    }
    break;
  }
  const out = code.slice(i, end).trim();
  return out || undefined;
}

type Op = { op: "name"; name: string; call: boolean } | { op: "call" } | { op: "index" };

/** A chain split into its base and what follows it: `a.b(x).c[0]?`. */
export function parseChain(expr: string): { base: string; ops: Op[] } | undefined {
  const s = expr.trim();
  let i = 0;
  let base: string;
  const closeOf = (open: number, a: string, b: string) => {
    let depth = 0;
    for (let j = open; j < s.length; j++) {
      if (s[j] === a) depth++;
      else if (s[j] === b && --depth === 0) return j;
    }
    return -1;
  };
  const first = s[0];
  if (first === '"' || first === "'") {
    const j = s.indexOf(first, 1);
    if (j < 0) return undefined;
    base = '""';
    i = j + 1;
  } else if (first === "[" || first === "{" || first === "(") {
    const j = closeOf(0, first, first === "[" ? "]" : first === "{" ? "}" : ")");
    if (j < 0) return undefined;
    base = first === "[" ? "[]" : first === "{" ? "{}" : s.slice(0, j + 1);
    i = j + 1;
  } else {
    const m = new RegExp("^" + IDENT.source).exec(s);
    if (!m) return undefined;
    base = m[0];
    i = m[0].length;
  }
  const ops: Op[] = [];
  while (i < s.length) {
    const c = s[i];
    if (/\s/.test(c) || c === "?") {
      i++;
      continue;
    }
    if (c === ".") {
      i++;
      while (i < s.length && /\s/.test(s[i])) i++;
      const m = new RegExp("^" + IDENT.source).exec(s.slice(i));
      if (!m) return undefined;
      i += m[0].length;
      let k = i;
      while (k < s.length && /[ \t]/.test(s[k])) k++;
      const call = s[k] === "(";
      ops.push({ op: "name", name: m[0], call });
      if (call) {
        const j = closeOf(k, "(", ")");
        if (j < 0) return { base, ops }; // an unfinished call: what it is so far
        i = j + 1;
      }
      continue;
    }
    if (c === "(") {
      const j = closeOf(i, "(", ")");
      ops.push({ op: "call" });
      if (j < 0) return { base, ops };
      i = j + 1;
      continue;
    }
    if (c === "[") {
      const j = closeOf(i, "[", "]");
      ops.push({ op: "index" });
      if (j < 0) return { base, ops };
      i = j + 1;
      continue;
    }
    return undefined; // an operator: not one chain
  }
  return { base, ops };
}

// --------------------------------------------------------------- resolving

interface Env {
  /** the document, strings and comments blanked */
  code: string;
  /** the position the expression is at (what is declared before it counts) */
  offset: number;
  imports: Map<string, string>;
  /** `name` → `module` for `import { create_client } from "fogu:orm"` */
  named: Map<string, string>;
  depth: number;
}

/** `import { a, b as c } from "fogu:x"`: local name → module. */
export function namedImports(text: string): Map<string, string> {
  const out = new Map<string, string>();
  const re = /\bimport\s*\{([^}]*)\}\s*from\s*["']fogu:([\w-]+)["']/g;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    for (const part of m[1].split(",")) {
      const [name, as] = part.trim().split(/\s+as\s+/);
      if (name) out.set((as ?? name).trim(), m[2] + ":" + name.trim());
    }
  }
  return out;
}

function env(text: string, offset: number, depth = 0): Env {
  return { code: scan(text).code, offset, imports: importedModules(text), named: namedImports(text), depth };
}

/** The type of what a member gives: a call of a function, or a property. */
function through(m: Member | undefined, call: boolean): TypeRef | undefined {
  if (!m || !m.type) return undefined;
  if (m.kind === "function" && !call) {
    // a function used as a value has no members; one with functions of its own does (`test.skip`)
    const t = stdlib.types[m.type];
    return t && !BUILTIN.has(m.type) && /^[a-z]/.test(t.name) ? { kind: "type", key: m.type } : undefined;
  }
  return { kind: "type", key: m.type };
}

function step(ref: TypeRef, op: Op): TypeRef | undefined {
  if (op.op !== "name") return undefined;
  const members = membersOfRef(ref);
  return through(members?.find((m) => m.name === op.name), op.call);
}

/** The type of a chain at a position of a document. */
export function typeOfChain(text: string, expr: string, offset: number): TypeRef | undefined {
  return resolveChain(expr, env(text, offset));
}

function resolveChain(expr: string, e: Env): TypeRef | undefined {
  const chain = parseChain(expr);
  if (!chain) return undefined;
  let ref = resolveBase(chain.base, chain.ops[0], e);
  let ops = chain.ops;
  // `f(x)` of a global or a named import: the base already took the call
  if (ref && ops[0]?.op === "call") ops = ops.slice(1);
  for (const op of ops) {
    if (!ref) return undefined;
    ref = step(ref, op);
  }
  return ref;
}

function resolveBase(base: string, next: Op | undefined, e: Env): TypeRef | undefined {
  if (base === '""') return { kind: "type", key: "str" };
  if (base === "[]") return { kind: "type", key: "list" };
  if (base === "{}") return { kind: "type", key: "map" };
  if (base.startsWith("(")) return resolveExpression(base.slice(1, -1), e);
  if (base === "Fogu") return { kind: "type", key: "Fogu" };
  const mod = e.imports.get(base);
  if (mod) return mod.startsWith("lib:") ? undefined : { kind: "module", name: mod };
  const called = next?.op === "call";
  const declared = declarationOf(base, e);
  if (declared !== undefined) return declared ?? undefined;
  const named = e.named.get(base);
  if (named) {
    const [module, name] = named.split(":");
    return through(moduleByName(module)?.members.find((m) => m.name === name), called);
  }
  if (called) {
    const g = stdlib.globals.find((m) => m.name === base);
    if (g) return through(g, true);
  }
  return conventionType(base, e);
}

/**
 * A parameter named as the reference names an object of an imported module
 * (`ctx` with fogu:web, `req` with fogu:http): that object, when exactly one
 * imported module uses the name.
 */
function conventionType(name: string, e: Env): TypeRef | undefined {
  const found = new Set<string>();
  for (const mod of e.imports.values()) {
    const key = stdlib.objects[mod]?.[name];
    if (key) found.add(key);
  }
  for (const spec of e.named.values()) {
    const key = stdlib.objects[spec.split(":")[0]]?.[name];
    if (key) found.add(key);
  }
  return found.size === 1 ? { kind: "type", key: [...found][0] } : undefined;
}

/**
 * The type a variable was given where it was last declared or assigned before
 * the position: undefined when it is not declared there (a parameter, say),
 * null when it is declared but its type is not known.
 */
function declarationOf(name: string, e: Env): TypeRef | null | undefined {
  if (e.depth > 8) return null;
  const code = e.code.slice(0, e.offset);
  const n = name.replace(/[$]/g, "\\$&");
  let best = -1;
  let found: TypeRef | null | undefined;
  const take = (re: RegExp, pick: (m: RegExpExecArray, end: number) => TypeRef | null) => {
    for (let m = re.exec(code); m; m = re.exec(code)) {
      if (m.index <= best) continue;
      best = m.index;
      found = pick(m, m.index + m[0].length);
    }
  };
  const valueAt = (end: number) => {
    const expr = statementAt(e.code, end);
    return resolveExpression(expr, { ...e, offset: end, depth: e.depth + 1 }) ?? null;
  };
  // `let x: str = …`, `const x = …`, `x = …` (not `==`), `const x, err = …`, `const [x, err] = …`
  take(new RegExp(`\\b(?:let|const)\\s+${n}\\s*:\\s*(${IDENT.source})[^=\\n]*?=(?!=)`, "g"), (m, end) => annotated(m[1]) ?? valueAt(end));
  take(new RegExp(`\\b(?:let|const)\\s+${n}\\s*:\\s*(${IDENT.source})\\s*$`, "gm"), (m) => annotated(m[1]) ?? null);
  take(new RegExp(`\\b(?:let|const)\\s+${n}\\s*=(?!=)`, "g"), (_m, end) => valueAt(end));
  take(new RegExp(`\\b(?:let|const)\\s+${n}\\s*,\\s*${IDENT.source}\\s*=(?!=)`, "g"), (_m, end) => valueAt(end));
  take(new RegExp(`\\b(?:let|const)\\s*\\[\\s*${n}\\s*,[^\\]]*\\]\\s*=(?!=)`, "g"), (_m, end) => valueAt(end));
  take(new RegExp(`(?:^|[;{}]|\\n)[ \\t]*${n}\\s*=(?![=>])`, "g"), (_m, end) => valueAt(end));
  // a parameter with a type: `(ctx: Context)` is the user's own, `(s: str)` a built-in
  take(new RegExp(`[(,]\\s*${n}\\s*:\\s*(${IDENT.source})`, "g"), (m) => annotated(m[1]) ?? null);
  // `fn name(…)`, `struct name`: not a value of the standard library
  take(new RegExp(`\\b(?:fn|struct|interface)\\s+${n}\\b`, "g"), () => null);
  // `for x in …`: an element, unknown
  take(new RegExp(`\\bfor\\s+${n}\\b`, "g"), () => null);
  return found;
}

function annotated(type: string): TypeRef | undefined {
  if (BUILTIN.has(type)) return { kind: "type", key: type };
  if (type === "bytes") return { kind: "type", key: "buffer" };
  return undefined;
}

/** The expression that starts at `from`: up to the end of its line, or further while a bracket is open. */
function statementAt(code: string, from: number): string {
  let depth = 0;
  let i = from;
  for (; i < code.length; i++) {
    const c = code[i];
    if (c === "(" || c === "[" || c === "{") depth++;
    else if (c === ")" || c === "]" || c === "}") {
      if (depth === 0) break;
      depth--;
    } else if ((c === "\n" || c === ";") && depth === 0) break;
  }
  return code.slice(from, i).trim();
}

/** An expression on the right of `=`: a chain, a literal, `c ? a : b` (its first branch), `a ?? b`. */
function resolveExpression(expr: string, e: Env): TypeRef | undefined {
  let s = expr.trim();
  if (!s) return undefined;
  if (s.startsWith("`")) return { kind: "type", key: "str" };
  // a template string was blanked by scan: an empty start means a string (` … ` → spaces)
  if (/^(?:await\s+)/.test(s)) s = s.replace(/^await\s+/, "");
  const word = new RegExp("^" + IDENT.source).exec(s)?.[0];
  if (word && KEYWORDS.has(word)) return undefined;
  const chain = parseChain(s);
  if (chain) return resolveChain(s, e);
  // `a ?? b`, `c ? a : b`: the type of the value the program usually has
  const sides = s.split("??");
  if (sides.length > 1) return resolveExpression(sides[0], e) ?? resolveExpression(sides.slice(1).join("??"), e);
  const ternary = /^[^?]*\?\s*([^:]+):/.exec(s);
  if (ternary) return resolveExpression(ternary[1], e);
  // `"a" + x`: a text
  if (/^["']/.test(s)) return { kind: "type", key: "str" };
  return undefined;
}

// ---------------------------------------------------------- the editor's use

/** The type of the receiver `expr` (the text before a `.`), at `offset` of `text`. */
export function receiverType(text: string, expr: string, offset: number): TypeRef | undefined {
  return typeOfChain(text, expr, offset);
}

/** The type of a variable at a position (for hover): only what is known. */
export function variableType(text: string, name: string, offset: number): TypeRef | undefined {
  const e = env(text, offset);
  const d = declarationOf(name, e);
  if (d) return d;
  if (d === null) return undefined;
  return conventionType(name, e);
}

/** How a type reference is shown: `App (fogu:web)`, `str`, `module fogu:fs`. */
export function refLabel(ref: TypeRef): string {
  if (ref.kind === "module") return `module fogu:${ref.name}`;
  const t = stdlib.types[ref.key];
  if (!t) return ref.key;
  if (t.module === "Fogu") return t.name.startsWith("Fogu.") ? t.name : `Fogu.${t.name}`;
  return t.module && !t.name.includes(".") ? `${t.name} (fogu:${t.module})` : t.name;
}

/** The hover text of a type: its name, where it is from, and its members. */
export function typeMarkdown(ref: TypeRef, title?: string): string {
  const members = membersOfRef(ref) ?? [];
  const head = "```fogu\n" + (title ?? refLabel(ref)) + "\n```";
  const t = ref.kind === "type" ? stdlib.types[ref.key] : undefined;
  const lines = members.slice(0, 24).map((m) => {
    const name = m.kind === "function" ? `${m.name}(…)` : m.name;
    return `- \`${name}\`${m.returns ? ` → ${m.returns}` : ""}`;
  });
  if (members.length > 24) lines.push(`- … ${members.length - 24} more`);
  return [head, t?.doc, lines.join("\n")].filter(Boolean).join("\n\n");
}
