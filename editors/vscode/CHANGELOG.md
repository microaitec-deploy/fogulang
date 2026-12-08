# Changelog

## 0.8.10

For Fogu 0.8.10 (no change to the language's syntax).

## 0.8.9

For Fogu 0.8.9 (no change to the language's syntax).

## 0.8.8

For Fogu 0.8.8 (no change to the language's syntax).

- **The types of the `Fogu` object and of every `fogu:*` module.** The standard library data now has the type of
  what each function returns and the members of each of those types — 138 types, 1,177 members, from the
  reference (`scripts/gen-stdlib.ts`; an object the reference writes that has no type is an error of the
  generator). Completion, hover and parameter hints use them:
  - variables: `const app = web.app()` → App, `const [db, err] = sql.open(u)` → Database (the value of
    `Database · error`), `let s: str`, `x = …` (the last assignment before the cursor);
  - chains: `web.app().get(…).`, `sql.open(u)?.`, `time.Date().`, `"a,b".split(",").`, `[…].`, `{…}.`;
  - namespaces: `Fogu.signal.`, `Fogu.host.`, `system.info.`, `ctx.req.`, `ctx.set.`, `tc.ui.`, `test.skip`;
  - callback parameters named as the reference names an object of an imported module: `(ctx) =>` with
    fogu:web, `(req) =>` with fogu:http, `(socket) =>` with fogu:socketio;
  - types the reference describes in a sentence (`sync.Mutex()` → `lock() unlock() tryLock()`, field
    `locked`) have those members too;
  - hover on a variable shows `const app: App (fogu:web)` and its members.
- The test of the libraries' data reads `../libs` of the project, as the generator does (it read `lang/libs`,
  which holds only a copy of desktop); `libs.json` regenerated.

## 0.8.7

For Fogu 0.8.7.

- `defer` (contextual: `defer f()`, `defer wg.done()`, `defer { … }`, not `defer(x)`) is highlighted as a keyword, is
  in the completion list and has snippets (`defer`, and `wg`: a `sync.WaitGroup` with `fg` tasks and
  `defer wg.done()`).
- The conditional `c ? a : b`: a `?` with spaces around it is highlighted as the conditional, the postfix `?` stays
  error propagation; snippets `tern` and `ifv` (an `if` used as a value).
- `const v, err = f()` declares each name (outline, completion, go to definition); the `err` snippet uses it.
- The standard library and libraries data regenerated (`bun run gen`).

## 0.8.2

For Fogu 0.8.2.

- **Your own code, with its types.** Completion, hover, parameter hints, go to
  definition and the outline now know the declarations of the file and of the
  files it imports: `import { … } from "./file.fg"` lists that file's exports with
  their typed signatures (`export fn`, `const`, `struct`, `interface`, export
  lists, `export default`, re-exports); `from "./` completes the project's files;
  members come after a module alias, after a value whose struct or interface is
  declared (`new Point(…)`, `p: Point`), and after `this.`.
- **Parameter hints** for the standard library, `Fogu.` and the published
  libraries too.
- Types: the sized names (`i8` … `u64`, `f32`, `f64`, `int8` … `float64`, `byte`,
  `rune`) and `char` are highlighted and completed.
- Snippets: exports and imports of files with types (`efn`, `econst`, `estruct`,
  `einterface`, `export`, `edefault`, `reexport`, `importf`, `importa`,
  `importd`), `lett`, `any`, `sized`, `impl`, `embed`, `fng`, `verr`, `try`,
  `worker`, `args`, `env`, `exit`.
- Standard library and library data regenerated.

## 0.7.3

For Fogu 0.7.3, desktop 0.5.0 and mcu 0.5.0.

- Warnings of `fogu check` 0.7.3 (`warning[W0001]: …` with the `--> file:line`
  of the errors) are parsed again, in the editor and by the `$fogu-warning` problem
  matcher; the one-line format of 0.7.2 and older still works (`$fogu-warning-legacy`
  for tasks).
- Completion and hover for the published libraries: the module names after
  `import x from "` (`mcu`, `desktop`, `desktop/update.fg`, `datascience/array`, …),
  their members after the alias, and the objects their READMEs document (`pin.`,
  `card.`, `w.`, …). The data comes from the API tables of `libs/*/README.md`
  (`bun scripts/gen-libs.ts`).
- Commands *Desktop: CI Workflow* (`fogu desktop ci`), *Desktop: Update Keys*
  (`fogu desktop keygen`), *MCU: Detect Board and Port* and *MCU: Serial Monitor*.
- Standard library data regenerated (crypto.hashFile / encryptFile / decryptFile, …).

## 0.7.1

First release, for Fogu 0.7.1.

- `.fg` language registration, icon, comments, brackets, auto-closing (including
  backticks), indentation and region folding.
- TextMate grammar: keywords, declarations, template strings with nested `${…}`,
  durations, numbers, operators, type annotations, builtins, `Fogu.*`,
  `"fogu:…"` modules; ` ```fogu ` blocks in Markdown.
- Diagnostics from `fogu check` on open, save and while typing.
- Formatting with `fogu fmt -`.
- Run, check, test commands, CodeLens and editor title button.
- `fogu desktop dev/build` and `fogu mcu run/build` commands with a board picker.
- Task provider (`type: "fogu"`) and problem matchers `$fogu` / `$fogu-warning`.
- Completion and hover for keywords, globals, standard library modules and members.
- Snippets.
