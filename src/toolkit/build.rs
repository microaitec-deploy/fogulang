//! `fogu build --compile` — standalone executables (spec §64).
//!
//! The output is a copy of the `fogu` binary itself with a *bundle* appended:
//!
//! ```text
//! [ fogu executable ][ bundle: JSON + raw embedded files ][ bundle length: u64 LE ][ MAGIC ]
//! ```
//!
//! The JSON lists the sources as text and each embedded file as `[offset, length]`
//! into the bytes that follow it (no base64: an embedded file costs its own size).
//! Bundles written before 0.8.7 kept the embedded files in the JSON as base64; both
//! are read.
//!
//! The bundle holds the program's entry file, every `.fg` file it imports
//! (followed transitively) and the packages it uses, laid out as a small
//! project (`fogu.json`, sources, `fogu_modules/<name>/…`). When an
//! executable starts and finds the trailer, it extracts the bundle once into
//! a cache folder (keyed by its hash) and runs the entry file from there,
//! passing every command-line argument to the program.
//!
//! Other files can be embedded too (`"embed": ["dist", "templates/*.html"]`
//! in fogu.json, or `--embed <glob>`); the program finds them with
//! `Fogu.asset("dist")`, which also works when running from the sources.
//! Only what the program needs to run goes in: an embedded folder or glob leaves
//! out tests (`*.test.fg`, `tests/`, `test/`), examples, benchmarks, hidden files
//! (`.git`, `.env`…), `node_modules`, `fogu_modules`, `target`, the output folder,
//! the sources already bundled and what fogu.json `"exclude"` lists. A file named
//! exactly (not a glob) is always embedded.
//!
//! Cross-platform: `--target linux-arm64` (or a list, or `all`) appends the
//! same bundle to the Fogu runtime of that platform — a `fogu-<target>`
//! binary found next to this executable, in `dist/`, in `$FOGU_HOME/runtimes`
//! or given with `--runtime`. Each GitHub release has the runtimes of every platform.
//! Smaller executables: the standard library areas a program imports decide
//! the runtime "flavor" — `core` when it only uses the always-built modules
//! (16 MB instead of 61 MB on linux-x64), else e.g. `network+database`. A
//! `fogu-<target>-<flavor>` runtime is used when found (or downloaded); with
//! `--minimal` it is compiled with `cargo` from the Fogu sources (`$FOGU_SRC`
//! or the checkout this `fogu` was built in). Otherwise the full runtime is used.
//!
//! When none is found, the runtime of this Fogu version is downloaded from the
//! Fogu server (`$FOGU_SERVER`, or the address saved in `$FOGU_HOME/server` by
//! the install scripts), checked against its SHA-256 and cached in
//! `$FOGU_HOME/runtimes/<version>/` — so any machine builds for any platform.
//!
//! Libraries: `fogu build --lib` appends the same bundle to the embeddable
//! runtime (`libfogu_rt` .so / .dll / .dylib, the C API of `ffi/fogu.h`)
//! instead of the executable: the output is a shared library that carries
//! the program. A host loads it, calls `fogu_load` (which runs the entry file
//! once, so its top-level functions exist) and then `fogu_call`. A header
//! with the program's functions is written next to it.
//!
//! Services: `--service` (or `"service"` in fogu.json) records service settings
//! in the bundle; the executable then accepts `install`, `uninstall`, `start`,
//! `stop` and `status`, and runs as a Windows service / systemd unit
//! (toolkit/service.rs). A Linux target also gets `<name>.service` next to it.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};

use super::ui;
use crate::pkg::{self, Manifest, MANIFEST};
use crate::runtime::ast::Stmt;
use crate::runtime::{Lexer, Parser};

const MAGIC: &[u8; 8] = b"FOGUBND1";

/// Platforms of `--target`: (name, Rust triple, aliases).
const TARGETS: &[(&str, &str, &[&str])] = &[
    ("linux-x64", "x86_64-unknown-linux-gnu", &["linux"]),
    ("linux-arm64", "aarch64-unknown-linux-gnu", &["raspberry", "rpi", "raspberry-arm64"]),
    ("linux-armv7", "armv7-unknown-linux-gnueabihf", &["raspberry-armv7", "rpi-armv7"]),
    ("windows-x64", "x86_64-pc-windows-gnu", &["windows", "win"]),
    ("windows-x86", "i686-pc-windows-gnu", &["win32", "windows-32", "windows-i686"]),
    ("macos-x64", "x86_64-apple-darwin", &["mac-x64", "darwin-x64"]),
    ("macos-arm64", "aarch64-apple-darwin", &["mac", "macos", "darwin-arm64"]),
    ("wasm", "wasm32-wasip1", &["wasi", "wasm32", "webassembly"]),
];
/// Folders that are never embedded when copying a package.
const SKIP_DIRS: &[&str] = &[".git", "target", "dist", "node_modules"];

/// The program to embed: virtual path → content.
struct Bundle {
    name: String,
    entry: String,
    files: BTreeMap<String, String>,
    /// `fogu:*` modules imported anywhere in the bundle (and `sql` for `Fogu.sql`)
    modules: std::collections::BTreeSet<String>,
    /// `fogu:vm` can import any module at run time: only the full runtime fits
    dynamic: bool,
    /// embedded files (any content)
    assets: BTreeMap<String, Vec<u8>>,
    /// files of the embedded folders and globs left out (tests, examples…)
    left_out: usize,
    /// `"service"` of fogu.json (null when absent)
    service: Json,
    /// `--build`: the functions compiled ahead of time (`fogu_fir::aot`), as text
    native: Option<String>,
}

/// The `--service*` flags of `fogu build`.
#[derive(Default)]
struct ServiceFlags {
    on: bool,
    name: Option<String>,
    display_name: Option<String>,
    description: Option<String>,
    start_type: Option<String>,
}

/// The service settings of the bundle: fogu.json `"service"`, then the flags.
fn service_spec(bundle: &Bundle, f: &ServiceFlags) -> Result<Option<super::service::ServiceSpec>, String> {
    use super::service::{check_name, ServiceSpec, StartType};
    let mut spec = ServiceSpec::from_json(&bundle.service, &bundle.name).map_err(|e| format!("fogu.json: {}", e))?;
    if f.on && spec.is_none() {
        spec = Some(ServiceSpec::new(&bundle.name));
    }
    let Some(mut s) = spec else { return Ok(None) };
    if let Some(n) = &f.name {
        check_name(n)?;
        if f.display_name.is_none() && s.display_name == s.name {
            s.display_name = n.clone();
        }
        s.name = n.clone();
    }
    if let Some(d) = &f.display_name {
        s.display_name = d.clone();
    }
    if let Some(d) = &f.description {
        s.description = d.clone();
    }
    if let Some(t) = &f.start_type {
        s.start_type = StartType::parse(t)?;
    }
    Ok(Some(s))
}

// ---------------------------------------------------------------------
// fogu build
// ---------------------------------------------------------------------

pub fn build(args: &[String]) -> i32 {
    let mut compile = false;
    let mut native = false;
    let mut lib = false;
    let mut targets: Vec<String> = Vec::new();
    let mut runtime: Option<PathBuf> = None;
    let mut used_lean = false;
    let mut used_flavor: Option<String> = None;
    let mut out_dir = PathBuf::from("dist");
    let mut entry_arg: Option<String> = None;
    let mut embed: Vec<String> = Vec::new();
    let mut minimal = false;
    let mut full = false;
    let mut svc = ServiceFlags::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--compile" => compile = true,
            // an executable as `--compile` makes it, with the functions whose types
            // are known compiled now (docs/architecture/native-build.md)
            "--build" => {
                compile = true;
                native = true;
            }
            "--lib" => lib = true,
            "--target" => match it.next() {
                Some(t) => targets.extend(t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
                None => return fail("--target expects a platform (fogu build --targets lists them)"),
            },
            "--runtime" => match it.next() {
                Some(r) => runtime = Some(PathBuf::from(r)),
                None => return fail("--runtime expects the path of a fogu binary"),
            },
            "--targets" => {
                list_targets();
                return 0;
            }
            "--embed" => match it.next() {
                Some(g) => embed.push(g.clone()),
                None => return fail("--embed expects a file, folder or glob"),
            },
            "--minimal" => minimal = true,
            "--service" => svc.on = true,
            "--service-name" | "--display-name" | "--description" | "--start-type" => {
                let Some(v) = it.next() else { return fail(&format!("{} expects a value", a)) };
                svc.on = true;
                let slot = match a.as_str() {
                    "--service-name" => &mut svc.name,
                    "--display-name" => &mut svc.display_name,
                    "--description" => &mut svc.description,
                    _ => &mut svc.start_type,
                };
                *slot = Some(v.clone());
            }
            "--full" => full = true,
            "-o" | "--outdir" => match it.next() {
                Some(d) => out_dir = PathBuf::from(d),
                None => return fail("-o expects a folder"),
            },
            s if s.starts_with('-') => return fail(&format!("unknown option: {}", s)),
            s => entry_arg = Some(s.to_string()),
        }
    }
    if lib {
        if compile || minimal || full || svc.on {
            return fail("--lib does not combine with --compile, --minimal, --full or --service");
        }
        return build_lib(entry_arg.as_deref(), &embed, &targets, runtime.as_deref(), &out_dir);
    }
    if !compile {
        return fail("usage: fogu build --compile | --build [entry.fg] [-o <folder>] [--embed <glob>]... [--target <platform>] [--minimal | --full] [--service [--service-name <n>] [--display-name <n>] [--description <t>] [--start-type auto|manual|delayed]]\n       fogu build --lib [entry.fg] [-o <folder>] [--embed <glob>]... [--target <platform>] [--runtime <libfogu_rt>]");
    }
    let started = std::time::Instant::now();
    #[allow(unused_mut)]
    let mut bundle = match collect(entry_arg.as_deref(), &embed, &out_dir) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    #[cfg(not(target_family = "wasm"))]
    let native_report = if native { native_set(&mut bundle) } else { Vec::new() };
    #[cfg(target_family = "wasm")]
    let _ = native;
    let service = match service_spec(&bundle, &svc) {
        Ok(s) => s,
        Err(e) => return fail(&e),
    };
    // the standard library areas the program needs (None = any: fogu:vm)
    let flavor = if full || bundle.dynamic { None } else { Some(flavor_of(&bundle.modules)) };
    // the platforms and, for each one, the runtime binary to start from
    let mut plan: Vec<(Option<&'static str>, PathBuf)> = Vec::new();
    if targets.is_empty() {
        let lean = match (&runtime, &flavor, host_target()) {
            (None, Some(f), Some(host)) => lean_runtime(host, f, minimal),
            _ => None,
        };
        used_lean = lean.is_some();
        if let Some((_, f)) = &lean {
            used_flavor = Some(f.clone());
        }
        let lean = lean.map(|l| l.0);
        match lean.map(Ok).or_else(|| runtime.clone().map(Ok)).unwrap_or_else(|| std::env::current_exe().map_err(|e| e.to_string())) {
            Ok(exe) => plan.push((None, exe)),
            Err(e) => return fail(&format!("cannot find the fogu executable: {}", e)),
        }
    } else {
        let mut names: Vec<&'static str> = Vec::new();
        for t in &targets {
            if t == "all" {
                names.extend(TARGETS.iter().map(|t| t.0));
                continue;
            }
            match target_name(t) {
                Some(n) => names.push(n),
                None => return fail(&format!("unknown target '{}' (fogu build --targets lists them)", t)),
            }
        }
        names.dedup();
        if runtime.is_some() && names.len() > 1 {
            return fail("--runtime works with a single --target");
        }
        let all = targets.iter().any(|t| t == "all");
        for n in names {
            let lean = match (&runtime, &flavor) {
                (None, Some(f)) => lean_runtime(n, f, minimal),
                _ => None,
            };
            // (the report below says which runtime was really used)
            used_lean = used_lean || lean.is_some();
            if let Some((_, f)) = &lean {
                used_flavor = Some(f.clone());
            }
            let lean = lean.map(|l| l.0);
            match lean.map(Ok).or_else(|| runtime.clone().map(Ok)).unwrap_or_else(|| find_runtime(n, true)) {
                Ok(p) => match check_runtime(&p, n) {
                    Ok(()) => plan.push((Some(n), p)),
                    Err(e) => return fail(&e),
                },
                // with `all`, the platforms without a runtime are skipped
                Err(e) if all => ui::warn(&e),
                Err(e) => return fail(&e),
            }
        }
        if plan.is_empty() {
            return fail("no runtime found for any target (each GitHub release has them: put fogu-<target> in dist/, or set FOGU_SERVER to download them)");
        }
    }

    match &flavor {
        Some(f) if used_lean => {
            let used = used_flavor.clone().unwrap_or_else(|| f.clone());
            let what = if used == "core" {
                "only the always-built modules".to_string()
            } else if &used == f {
                "standard library areas used".to_string()
            } else {
                format!("the smallest published one with the areas used: {}", f)
            };
            println!("  {} {}", ui::dim("runtime:"), ui::dim(&format!("{} ({})", used, what)));
        }
        Some(_) => println!("  {} {}", ui::dim("runtime:"), ui::dim("full (every standard library area)")),
        None => {}
    }
    for f in bundle.files.keys() {
        println!("  {} {}", ui::dim("+"), f);
    }
    #[cfg(not(target_family = "wasm"))]
    if native {
        let done = native_report.iter().filter(|r| r.2.is_ok()).count();
        println!("  {} {}", ui::dim("native:"), ui::dim(&format!("{} function(s) compiled ahead of time, for this machine's platform", done)));
        for (file, name, r) in &native_report {
            match r {
                Ok(()) => println!("  {} {}", ui::dim("  *"), ui::dim(&format!("{} ({})", name, file))),
                Err(why) => println!("  {} {}", ui::dim("  -"), ui::dim(&format!("{} ({}): {}", name, file, why))),
            }
        }
        if native_report.is_empty() {
            println!("  {} {}", ui::dim("  -"), ui::dim("no function with every parameter declared int, float or bool: the program runs as with --compile"));
        }
    }
    if !bundle.assets.is_empty() {
        let bytes: usize = bundle.assets.values().map(Vec::len).sum();
        println!(
            "  {} {} embedded file(s) {}",
            ui::dim("+"),
            bundle.assets.len(),
            ui::dim(&format!("({})", ui::human_size(bytes as u64)))
        );
    }
    if bundle.left_out > 0 {
        println!(
            "  {} {}",
            ui::dim("-"),
            ui::dim(&format!("{} file(s) not needed to run left out (tests, examples, hidden files, \"exclude\")", bundle.left_out))
        );
    }
    if let Some(s) = &service {
        println!(
            "  {} {}",
            ui::dim("service:"),
            ui::dim(&format!("{} (\"{}\", start: {}) — run '<exe> install' as administrator / root", s.name, s.display_name, s.start_type.name()))
        );
    }
    for (target, base_exe) in &plan {
        let platform = target.or(host_target()).unwrap_or("");
        if service.is_some() && !(platform.starts_with("windows") || platform.starts_with("linux")) {
            ui::warn(&format!("{}: services are supported on Windows and Linux; the settings are kept but unused", platform));
        }
        match write_executable(&bundle, service.as_ref(), &out_dir, base_exe, *target) {
            Ok(path) => {
                // Linux: a systemd unit next to the binary (`<exe> install` writes it too)
                if let (Some(s), true) = (&service, platform.starts_with("linux")) {
                    let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let dir = format!("/opt/{}", s.name);
                    let unit = format!(
                        "# Copy {file} to {dir}/ (or edit ExecStart), then this file to /etc/systemd/system/,\n# or simply run `sudo {dir}/{file} install` on the target machine.\n{}",
                        s.systemd_unit(&format!("{}/{}", dir, file), &dir)
                    );
                    let unit_path = path.with_file_name(format!("{}.service", s.name));
                    match std::fs::write(&unit_path, unit) {
                        Ok(()) => println!("{} {}", ui::green("wrote"), unit_path.display()),
                        Err(e) => return fail(&format!("{}: {}", unit_path.display(), e)),
                    }
                }
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                println!(
                    "{} {} {}",
                    ui::green("built"),
                    path.display(),
                    ui::dim(&format!(
                        "({}, {} file(s), {}ms)",
                        ui::human_size(size),
                        bundle.files.len(),
                        started.elapsed().as_millis()
                    ))
                );
            }
            Err(e) => return fail(&e),
        }
    }
    0
}

/// A platform name, alias or Rust triple → the platform name.
fn target_name(t: &str) -> Option<&'static str> {
    let t = t.to_lowercase();
    if t == "native" || t == "host" {
        return host_target();
    }
    TARGETS
        .iter()
        .find(|(n, triple, aliases)| *n == t || *triple == t || aliases.contains(&t.as_str()))
        .map(|t| t.0)
        .or_else(|| {
            // the MSVC build is the same platform for a Windows executable
            (t == "x86_64-pc-windows-msvc").then_some("windows-x64")
        })
}

/// The platform this fogu was built for.
fn host_target() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("linux", "arm") => "linux-armv7",
        ("windows", "x86_64") => "windows-x64",
        ("windows", "x86") => "windows-x86",
        ("macos", "x86_64") => "macos-x64",
        ("macos", "aarch64") => "macos-arm64",
        _ => return None,
    })
}

fn list_targets() {
    let host = host_target();
    for (name, triple, aliases) in TARGETS {
        let found = find_runtime(name, false).is_ok();
        println!(
            "  {:<12} {:<32} {}{}",
            name,
            ui::dim(triple),
            if found { ui::green("runtime found") } else { ui::dim("no runtime") },
            if Some(*name) == host { ui::dim(" (this machine)") } else { String::new() }
        );
        if !aliases.is_empty() {
            println!("  {:<12} {}", "", ui::dim(&format!("aliases: {}", aliases.join(", "))));
        }
    }
}

fn exe_name(base: &str, target: &str) -> String {
    if target == "wasm" {
        return format!("{}.wasm", base);
    }
    if target.starts_with("windows") {
        format!("{}.exe", base)
    } else {
        base.to_string()
    }
}

/// The `fogu-<target>` runtime: `$FOGU_RUNTIMES`, next to this executable
/// (also `runtimes/`), `dist/` of the current folder, `$FOGU_HOME/runtimes`
/// (and its `<version>/` cache); for this machine's platform, this very
/// executable; else, with `download`, the Fogu server's copy of this version.
fn find_runtime(target: &str, download: bool) -> Result<PathBuf, String> {
    let file = exe_name(&format!("fogu-{}", target), target);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("FOGU_RUNTIMES") {
        dirs.push(PathBuf::from(d));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("runtimes"));
        dirs.push(dir);
    }
    dirs.push(PathBuf::from("dist"));
    dirs.push(pkg::home().join("runtimes"));
    dirs.push(pkg::home().join("runtimes").join(env!("CARGO_PKG_VERSION")));
    for d in &dirs {
        let p = d.join(&file);
        if p.is_file() {
            return Ok(p);
        }
    }
    // a source checkout: target/release/fogu → target/wasm32-wasip1/release/fogu.wasm
    if target == "wasm" {
        if let Some(t) = std::env::current_exe().ok().and_then(|e| e.parent()?.parent().map(Path::to_path_buf)) {
            let p = t.join("wasm32-wasip1").join("release").join("fogu.wasm");
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    if host_target() == Some(target) {
        return std::env::current_exe().map_err(|e| e.to_string());
    }
    let server = server_url();
    if download && target != "wasm" {
        if let Some(server) = &server {
            return download_runtime(server, target, &file);
        }
    }
    Err(format!(
        "no fogu runtime for '{}': put {} in {} (from the GitHub release of this version), pass --runtime <path>, or set FOGU_SERVER to a Fogu server to download it{}",
        target,
        file,
        pkg::home().join("runtimes").display(),
        server.map(|s| format!(" (server: {})", s)).unwrap_or_default()
    ))
}

/// The standard library area (cargo feature of `fogu`) a `fogu:*` module needs;
/// `None` = always built. Kept in sync with `fogu-std/src/host.rs` by a test.
fn module_area(module: &str) -> Option<&'static str> {
    Some(match module {
        "etcd" | "kv" | "surrealkv" | "surrealdb" | "sql" | "orm" | "redis" | "scylla" => "database",
        "grpc" | "protobuf" => "rpc",
        "security" | "tls" | "socketio" | "http" | "web" | "topcoat" | "jwt" | "mail" | "websocket" | "ws" | "webrtc" | "html" => "network",
        "broker" | "kafka" | "mq" | "fogumq" | "foguMQ-client" | "nats" | "rabbitmq" | "mqtt" | "bullmq" => "messaging",
        "ai" | "plot" => "ai",
        "s3" | "docker" | "service" | "playbook" | "ssh" => "ops",
        "image" | "webview" => "media",
        _ => return None,
    })
}

/// The runtime flavor for a set of modules: `core`, or the areas joined by `+`
/// (with the areas they enable: database → rpc, ai → media + network).
fn flavor_of(modules: &std::collections::BTreeSet<String>) -> String {
    let mut areas: std::collections::BTreeSet<&'static str> = modules.iter().filter_map(|m| module_area(m)).collect();
    if areas.contains("database") {
        areas.insert("rpc");
    }
    if areas.contains("ai") {
        areas.insert("media");
        areas.insert("network");
    }
    if areas.is_empty() {
        "core".to_string()
    } else {
        areas.into_iter().collect::<Vec<_>>().join("+")
    }
}

/// The runtimes a release publishes besides the full one (`.github/workflows/release.yml`),
/// smallest first: a program whose areas one of them covers gets it.
const PUBLISHED_FLAVORS: &[&str] = &["core", "network", "database+network+rpc"];

/// The runtimes that can run a program needing `flavor`, smallest first: the
/// flavor itself, then each published one that has all its areas.
fn flavor_candidates(flavor: &str) -> Vec<String> {
    let areas = |f: &str| -> std::collections::BTreeSet<String> { if f == "core" { Default::default() } else { f.split('+').map(str::to_string).collect() } };
    let need = areas(flavor);
    let mut out = vec![flavor.to_string()];
    for p in PUBLISHED_FLAVORS {
        if *p != flavor && areas(p).is_superset(&need) {
            out.push(p.to_string());
        }
    }
    out
}

/// A runtime with only the areas of `flavor`, or the smallest published one
/// that has them: `fogu-<target>-<flavor>` found like the full one (or
/// downloaded); with `minimal`, compiled from the Fogu sources when none is
/// found. Returns the runtime and the flavor it is; `None` = use the full runtime.
fn lean_runtime(target: &str, flavor: &str, minimal: bool) -> Option<(PathBuf, String)> {
    if target == "wasm" {
        return None;
    }
    let candidates = flavor_candidates(flavor);
    let mut why = String::new();
    for f in &candidates {
        match find_lean(target, f) {
            Ok(p) => return Some((p, f.clone())),
            Err(e) if f == flavor => why = e,
            Err(_) => {}
        }
    }
    let version = env!("CARGO_PKG_VERSION");
    let cache = pkg::home().join("runtimes").join(version);
    let file = exe_name(&format!("fogu-{}-{}", target, flavor), target);
    if minimal {
        match build_lean_runtime(target, flavor, &cache.join(&file)) {
            Ok(p) => return Some((p, flavor.to_string())),
            Err(e) => ui::warn(&format!("--minimal: {}; using the full runtime", e)),
        }
    } else {
        eprintln!(
            "{}",
            ui::dim(&format!(
                "no {} runtime for {} found{}: using the full one (`fogu build --compile --minimal` compiles a smaller one)",
                candidates.join(" or "),
                target,
                why
            ))
        );
    }
    None
}

/// The runtime `fogu-<target>-<flavor>`: in the runtime folders, or downloaded.
fn find_lean(target: &str, flavor: &str) -> Result<PathBuf, String> {
    let file = exe_name(&format!("fogu-{}-{}", target, flavor), target);
    let version = env!("CARGO_PKG_VERSION");
    let cache = pkg::home().join("runtimes").join(version);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("FOGU_RUNTIMES") {
        dirs.push(PathBuf::from(d));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("runtimes"));
        dirs.push(dir);
    }
    dirs.push(PathBuf::from("dist"));
    dirs.push(cache.clone());
    if let Some(p) = dirs.iter().map(|d| d.join(&file)).find(|p| p.is_file()) {
        return Ok(p);
    }
    match server_url() {
        Some(server) => download_runtime_file(&server, target, Some(flavor), &file).map_err(|e| format!(" ({})", e)),
        None => Err(String::new()),
    }
}

/// The Fogu sources: `$FOGU_SRC`, or the checkout this `fogu` was built in
/// (`<src>/target/<…>/fogu`).
fn fogu_sources() -> Option<PathBuf> {
    let is_src = |d: &Path| d.join("Cargo.toml").is_file() && d.join("crates").join("fogu-std").is_dir();
    if let Some(d) = std::env::var_os("FOGU_SRC").map(PathBuf::from) {
        return is_src(&d).then_some(d);
    }
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).find(|d| is_src(d)).map(Path::to_path_buf)
}

/// `cargo build --release --no-default-features --features <areas>` of the
/// Fogu sources for `target`, copied to `dest`.
fn build_lean_runtime(target: &str, flavor: &str, dest: &Path) -> Result<PathBuf, String> {
    let src = fogu_sources().ok_or("the Fogu sources are not available (set FOGU_SRC to a checkout of lang/)")?;
    let triple = TARGETS.iter().find(|t| t.0 == target).map(|t| t.1).ok_or("unknown target")?;
    let target_dir = pkg::home().join("build");
    let mut cmd = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cmd.current_dir(&src)
        .args(["build", "--release", "-p", "fogu", "--no-default-features"])
        .arg("--target-dir")
        .arg(&target_dir);
    if flavor != "core" {
        cmd.arg("--features").arg(flavor.replace('+', ","));
    }
    let native = host_target() == Some(target);
    if !native {
        cmd.args(["--target", triple]);
    }
    eprintln!("{}", ui::dim(&format!("compiling a {} runtime for {} (cargo, a few minutes the first time)…", flavor, target)));
    let status = cmd.status().map_err(|e| format!("cannot run cargo: {}", e))?;
    if !status.success() {
        return Err(format!("cargo build failed for {}", target));
    }
    let mut built = target_dir.clone();
    if !native {
        built.push(triple);
    }
    built.push("release");
    built.push(exe_name("fogu", target));
    std::fs::create_dir_all(dest.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::copy(&built, dest).map_err(|e| format!("{}: {}", built.display(), e))?;
    Ok(dest.to_path_buf())
}

/// The Fogu server: `$FOGU_SERVER`, else the address the install scripts saved
/// in `$FOGU_HOME/server`, else https://fogulang.microaitec.com.
fn server_url() -> Option<String> {
    pkg::registry::server_url()
}

/// Downloads the runtime of `target` for this Fogu version from the server
/// (`/download/<version>/<file>`, the names the install scripts use), checks
/// its SHA-256 (`<file>.sha256`) and caches it in `$FOGU_HOME/runtimes/<version>/`.
fn download_runtime(server: &str, target: &str, file: &str) -> Result<PathBuf, String> {
    download_runtime_file(server, target, None, file)
}

/// The file names on the server: the full runtimes are named as the install
/// scripts expect (`fogu`, `fogu.exe`, `fogu-<target>`); a flavor adds
/// `-<flavor>` before the extension (`fogu-core`, `fogu-core.exe`,
/// `fogu-linux-arm64-network`).
#[cfg(not(target_family = "wasm"))]
fn download_runtime_file(server: &str, target: &str, flavor: Option<&str>, file: &str) -> Result<PathBuf, String> {
    let stem = match target {
        "linux-x64" | "windows-x64" => "fogu".to_string(),
        t => format!("fogu-{}", t),
    };
    // (`database+network+rpc` is published as `…-database-network-rpc`: no `+` in a file name of a release)
    let stem = match flavor {
        Some(f) => format!("{}-{}", stem, f.replace('+', "-")),
        None => stem,
    };
    let remote = if target.starts_with("windows") { format!("{}.exe", stem) } else { stem };
    download_release(server, target, &remote, file)
}

/// Downloads `remote` of this Fogu version from the server, checks its
/// SHA-256 (`<remote>.sha256`) and caches it as `$FOGU_HOME/runtimes/<version>/<file>`.
#[cfg(not(target_family = "wasm"))]
fn download_release(server: &str, target: &str, remote: &str, file: &str) -> Result<PathBuf, String> {
    let version = env!("CARGO_PKG_VERSION");
    let url = format!("{}/download/{}/{}", server, version, remote);
    eprintln!("{}", ui::dim(&format!("downloading the {} runtime: {}", target, url)));
    let client = pkg::net::blocking_client();
    let get = |u: &str| -> Result<Vec<u8>, String> {
        let res = client
            .get(u)
            .timeout(std::time::Duration::from_secs(600))
            .send()
            .map_err(|e| format!("{}: {}", u, pkg::net::error_chain(&e)))?;
        if !res.status().is_success() {
            return Err(format!("{}: HTTP {}", u, res.status()));
        }
        res.bytes().map(|b| b.to_vec()).map_err(|e| format!("{}: {}", u, pkg::net::error_chain(&e)))
    };
    let bytes = get(&url).map_err(|e| format!("no {} runtime for fogu {} on the server ({})", target, version, e))?;
    let expected = String::from_utf8_lossy(&get(&format!("{}.sha256", url))?)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if expected.is_empty() || expected != actual {
        return Err(format!("the {} runtime from {} does not match its SHA-256 (expected {}, got {})", target, url, expected, actual));
    }
    let dir = pkg::home().join("runtimes").join(version);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let dest = dir.join(file);
    let tmp = dir.join(format!("{}.part", file));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {}", tmp.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, &dest).map_err(|e| format!("{}: {}", dest.display(), e))?;
    eprintln!("{}", ui::dim(&format!("cached {}", dest.display())));
    Ok(dest)
}


#[cfg(target_family = "wasm")]
fn download_runtime_file(_server: &str, target: &str, _flavor: Option<&str>, _file: &str) -> Result<PathBuf, String> {
    Err(format!("no fogu runtime for '{}'", target))
}

#[cfg(test)]
mod flavor_tests {
    use super::*;

    #[test]
    fn a_published_runtime_with_the_areas_used_is_the_fallback() {
        // the flavor itself first, then the published ones that have its areas, smallest first
        assert_eq!(flavor_candidates("core"), vec!["core", "network", "database+network+rpc"]);
        assert_eq!(flavor_candidates("network"), vec!["network", "database+network+rpc"]);
        assert_eq!(flavor_candidates("database+rpc"), vec!["database+rpc", "database+network+rpc"]);
        assert_eq!(flavor_candidates("database+network+rpc"), vec!["database+network+rpc"]);
        // an area no published runtime has: only the exact one (else the full runtime)
        assert_eq!(flavor_candidates("network+ops"), vec!["network+ops"]);
        // every published name is a flavor `flavor_of` can give
        let set = |m: &[&str]| m.iter().map(|s| s.to_string()).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(flavor_of(&set(&["web"])), "network");
        assert_eq!(flavor_of(&set(&["web", "sql"])), "database+network+rpc");
    }

    #[test]
    fn module_areas_match_the_stdlib_registry() {
        // every `ctx.define_lazy("name", …)` under `#[cfg(feature = "area")]`
        let host = include_str!("../../crates/fogu-std/src/host.rs").replace("\r\n", "\n");
        let body = &host[host.find("fn install").expect("install")..];
        let mut feature: Option<String> = None;
        for line in body.lines().map(str::trim) {
            if let Some(f) = line.strip_prefix("#[cfg(feature = \"").and_then(|r| r.split('"').next()) {
                feature = Some(f.to_string());
                continue;
            }
            if line.starts_with("#[cfg(") {
                continue;
            }
            if let Some(name) = line.strip_prefix("ctx.define_lazy(\"").and_then(|r| r.split('"').next()) {
                assert_eq!(module_area(name), feature.as_deref(), "fogu:{} is in area {:?}", name, feature);
            }
            if !line.is_empty() {
                feature = None;
            }
        }
    }

    #[test]
    fn flavors() {
        let set = |m: &[&str]| m.iter().map(|s| s.to_string()).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(flavor_of(&set(&["fs", "shell", "json"])), "core");
        assert_eq!(flavor_of(&set(&["http", "fs"])), "network");
        assert_eq!(flavor_of(&set(&["sql", "web"])), "database+network+rpc");
        assert_eq!(flavor_of(&set(&["ai"])), "ai+media+network");
    }
}

/// Checks that a runtime binary is an executable of the expected platform.
fn check_runtime(path: &Path, target: &str) -> Result<(), String> {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let n = f.read(&mut head).map_err(|e| format!("{}: {}", path.display(), e))?;
    let head = &head[..n];
    let u16le = |i: usize| head.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32le = |i: usize| head.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let found = if head.starts_with(b"\0asm") {
        "wasm"
    } else if head.starts_with(b"\x7fELF") {
        match u16le(18) {
            Some(0x3e) => "linux-x64",
            Some(0xb7) => "linux-arm64",
            Some(0x28) => "linux-armv7",
            _ => "linux (another architecture)",
        }
    } else if head.starts_with(b"MZ") {
        // the PE header (offset at 0x3c) names the machine
        match u32le(0x3c).and_then(|pe| u16le(pe as usize + 4)) {
            Some(0x014c) => "windows-x86",
            Some(0xaa64) => "windows (arm64)",
            _ => "windows-x64",
        }
    } else if u32le(0) == Some(0xfeed_facf) {
        match u32le(4) {
            Some(0x0100_0007) => "macos-x64",
            Some(0x0100_000c) => "macos-arm64",
            _ => "macos (another architecture)",
        }
    } else {
        "not an executable"
    };
    if found != target {
        return Err(format!("{} is not a {} runtime ({})", path.display(), target, found));
    }
    Ok(())
}

// ---------------------------------------------------------------------
// fogu build --lib
// ---------------------------------------------------------------------

/// The C API of the runtime, written next to a built library.
const FOGU_H: &str = include_str!("../../ffi/fogu.h");

/// The embeddable runtime of a platform: its file names (as built by `cargo
/// ffi`, as published on the server) and the name of a library built from it.
fn lib_names(target: &str, name: &str, suffix: bool) -> (Vec<String>, String) {
    let tag = if suffix { format!("-{}", target) } else { String::new() };
    if target.starts_with("windows") {
        (vec![format!("fogu_rt-{}.dll", target), "fogu_rt.dll".into()], format!("{}{}.dll", name, tag))
    } else if target.starts_with("macos") {
        (vec![format!("libfogu_rt-{}.dylib", target), "libfogu_rt.dylib".into()], format!("lib{}{}.dylib", name, tag))
    } else {
        (vec![format!("libfogu_rt-{}.so", target), "libfogu_rt.so".into()], format!("lib{}{}.so", name, tag))
    }
}

/// The `libfogu_rt` of `target`: `$FOGU_RUNTIMES`, next to this executable
/// (also `runtimes/`), `dist/`, `$FOGU_HOME/runtimes` (and its `<version>/`
/// cache), else the Fogu server's copy of this version. The plain names
/// (`libfogu_rt.so`) are only taken for this machine's platform.
fn find_runtime_lib(target: &str) -> Result<PathBuf, String> {
    let (names, _) = lib_names(target, "", false);
    let host = host_target() == Some(target);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("FOGU_RUNTIMES") {
        dirs.push(PathBuf::from(d));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("runtimes"));
        dirs.push(dir);
    }
    dirs.push(PathBuf::from("dist"));
    dirs.push(pkg::home().join("runtimes"));
    dirs.push(pkg::home().join("runtimes").join(env!("CARGO_PKG_VERSION")));
    for d in &dirs {
        for (i, n) in names.iter().enumerate() {
            let p = d.join(n);
            if (i == 0 || host) && p.is_file() {
                return Ok(p);
            }
        }
    }
    #[cfg(not(target_family = "wasm"))]
    if let Some(server) = server_url() {
        return download_release(&server, target, &names[0], &names[0]);
    }
    Err(format!(
        "no embeddable runtime for '{}': put {} in {} (build it with 'cargo ffi' in the Fogu sources), pass --runtime <path>, or set FOGU_SERVER to a Fogu server to download it",
        target,
        names[0],
        pkg::home().join("runtimes").display()
    ))
}

/// The functions the library announces (its header, the build report): the
/// `export fn` of the entry file — or, in a file that exports nothing, every
/// top-level `fn` whose name does not start with `_`. This is the documented
/// API, not a barrier: the host is trusted (`fogu_eval` runs any code), so it
/// must never pass a function name it received from outside to `fogu_call`.
fn entry_functions(bundle: &Bundle) -> Vec<(String, Vec<String>)> {
    use crate::runtime::ast::ExportKind;
    let Some(src) = bundle.files.get(&bundle.entry) else { return Vec::new() };
    let Ok(tokens) = Lexer::new(src).tokenize() else { return Vec::new() };
    let Ok(program) = Parser::new(tokens).parse_program() else { return Vec::new() };
    let (mut exported, mut plain) = (Vec::new(), Vec::new());
    for s in &program {
        match s {
            Stmt::FnDecl { name, params, .. } if !name.starts_with('_') => plain.push((name.clone(), params.clone())),
            Stmt::Export(k) => {
                if let ExportKind::Fn { name, params, .. } = &**k {
                    exported.push((name.clone(), params.clone()));
                }
            }
            _ => {}
        }
    }
    if exported.is_empty() { plain } else { exported }
}

/// `<name>.h`: the C API plus what this library holds.
fn library_header(bundle: &Bundle, functions: &[(String, Vec<String>)]) -> String {
    let guard: String = bundle.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    let mut h = format!(
        "/* {name}.h — the Fogu program '{name}' as a shared library (fogu build --lib, Fogu {version}).\n *\n * Load the library, then:\n *\n *     FoguRuntime *rt = NULL;\n *     char *r = fogu_load(&rt);            // runs {entry} once; {{\"ok\":true,...}} or {{\"ok\":false,\"error\":...}}\n *     fogu_free_string(r);\n *     r = fogu_call(rt, \"<function>\", \"[<json arguments>]\");\n *     ... r is {{\"ok\":true,\"value\":<json>}} ...\n *     fogu_free_string(r);\n *     fogu_free(rt);\n *\n * Functions of the program (call them by name with fogu_call):\n",
        name = bundle.name,
        version = env!("CARGO_PKG_VERSION"),
        entry = bundle.entry,
    );
    if functions.is_empty() {
        h.push_str(" *     (the entry file declares no top-level function)\n");
    }
    for (name, params) in functions {
        h.push_str(&format!(" *     {}({})\n", name, params.join(", ")));
    }
    h.push_str(" */\n");
    h.push_str(&format!("#ifndef {guard}_FOGU_LIB_H\n#define {guard}_FOGU_LIB_H\n\n", guard = guard));
    h.push_str(FOGU_H);
    h.push_str(&format!("\n#endif /* {}_FOGU_LIB_H */\n", guard));
    h
}

/// `fogu build --lib`: the program as a shared library for each target.
fn build_lib(entry_arg: Option<&str>, embed: &[String], targets: &[String], runtime: Option<&Path>, out_dir: &Path) -> i32 {
    let started = std::time::Instant::now();
    let bundle = match collect(entry_arg, embed, out_dir) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let mut names: Vec<&'static str> = Vec::new();
    let all = targets.iter().any(|t| t == "all");
    if targets.is_empty() {
        match host_target() {
            Some(h) => names.push(h),
            None => return fail("--lib needs --target on this platform"),
        }
    }
    for t in targets {
        if t == "all" {
            names.extend(TARGETS.iter().map(|t| t.0).filter(|n| *n != "wasm"));
            continue;
        }
        match target_name(t) {
            Some("wasm") => return fail("--lib has no WebAssembly target (use --compile --target wasm)"),
            Some(n) => names.push(n),
            None => return fail(&format!("unknown target '{}' (fogu build --targets lists them)", t)),
        }
    }
    names.dedup();
    if runtime.is_some() && names.len() > 1 {
        return fail("--runtime works with a single --target");
    }
    for f in bundle.files.keys() {
        println!("  {} {}", ui::dim("+"), f);
    }
    let functions = entry_functions(&bundle);
    let mut built = 0;
    for n in names {
        let base = match runtime.map(|r| Ok(r.to_path_buf())).unwrap_or_else(|| find_runtime_lib(n)) {
            Ok(p) => p,
            // with `all`, the platforms without a runtime are skipped
            Err(e) if all => {
                ui::warn(&e);
                continue;
            }
            Err(e) => return fail(&e),
        };
        if let Err(e) = check_runtime(&base, n) {
            return fail(&e);
        }
        let (_, file) = lib_names(n, &bundle.name, !targets.is_empty());
        match write_bundled(&bundle, None, out_dir, &base, None, &file) {
            Ok(path) => {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                println!(
                    "{} {} {}",
                    ui::green("built"),
                    path.display(),
                    ui::dim(&format!("({}, {} file(s), {}ms)", ui::human_size(size), bundle.files.len(), started.elapsed().as_millis()))
                );
                if n.starts_with("macos") {
                    ui::warn("macOS: sign the library before loading it (codesign --force -s - <file>); appending the program changed its contents");
                }
                built += 1;
            }
            Err(e) => return fail(&e),
        }
    }
    if built == 0 {
        return fail("no embeddable runtime found for any target (build them with 'cargo ffi')");
    }
    let header = out_dir.join(format!("{}.h", bundle.name));
    match std::fs::write(&header, library_header(&bundle, &functions)) {
        Ok(()) => println!("{} {}", ui::green("wrote"), header.display()),
        Err(e) => return fail(&format!("{}: {}", header.display(), e)),
    }
    if functions.is_empty() {
        ui::warn("the entry file declares no top-level function: a host has nothing to call");
    } else {
        println!("  {} {}", ui::dim("functions:"), functions.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
    }
    0
}

fn fail(msg: &str) -> i32 {
    ui::error(msg);
    1
}

/// Finds the entry file and every module it needs.
fn collect(entry_arg: Option<&str>, extra_embed: &[String], out_dir: &Path) -> Result<Bundle, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let root = pkg::find_root(&cwd);
    let manifest = root.as_ref().and_then(|r| Manifest::load(&r.join(MANIFEST)).ok());

    let entry_path = match entry_arg {
        Some(e) => cwd.join(e),
        None => {
            let e = manifest
                .as_ref()
                .and_then(|m| m.entry())
                .ok_or("no entry file: pass one (fogu build --compile main.fg) or set \"entry\" in fogu.json")?;
            root.clone().unwrap_or_else(|| cwd.clone()).join(e)
        }
    };
    let entry_path = entry_path
        .canonicalize()
        .map_err(|e| format!("entry file '{}': {}", entry_path.display(), e))?;
    // The bundle's root: the project folder (or the entry's folder).
    let base = match &root {
        Some(r) if entry_path.starts_with(r.canonicalize().unwrap_or(r.clone())) => {
            r.canonicalize().unwrap_or(r.clone())
        }
        _ => entry_path.parent().map(Path::to_path_buf).unwrap_or(cwd.clone()),
    };

    let name = manifest
        .as_ref()
        .and_then(|m| m.str_field("name"))
        .unwrap_or_else(|| {
            entry_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "app".into())
        });
    let name: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' })
        .collect();

    pkg::set_main_dir(&base);
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut packages: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut modules: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // imported data files (`import cfg from "./config.json"`)
    let mut data: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut queue: VecDeque<(PathBuf, Option<(String, PathBuf)>)> = VecDeque::new();
    queue.push_back((entry_path.clone(), None));

    while let Some((file, in_pkg)) = queue.pop_front() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let src = std::fs::read_to_string(&file)
            .map_err(|e| format!("error reading '{}': {}", file.display(), e))?;
        let tokens = Lexer::new(&src).tokenize().map_err(|e| format!("{}: {}", file.display(), e))?;
        let dynamic = dynamic_imports(&tokens);
        let program = Parser::new(tokens).parse_program().map_err(|e| format!("{}: {}", file.display(), e))?;

        // Files of the project itself are stored by their path relative to
        // the root; package files are copied whole further below.
        if in_pkg.is_none() {
            let rel = file.strip_prefix(&base).map_err(|_| {
                format!(
                    "'{}' is outside the project folder '{}'; move it inside to bundle it",
                    file.display(),
                    base.display()
                )
            })?;
            files.insert(virtual_path(rel), src.clone());
        }

        if src.contains("Fogu.sql") {
            modules.insert("sql".to_string());
        }
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        for spec in imports(&program).into_iter().chain(dynamic) {
            if let Some(m) = spec.strip_prefix("fogu:") {
                modules.insert(m.to_string());
                continue;
            }
            let bare = !(spec.starts_with('.') || spec.starts_with('/') || spec.contains(":\\"));
            if bare {
                if let Some((pname, pdir)) = pkg::package_dir(&spec, &dir) {
                    packages.entry(pname).or_insert(pdir);
                    if let Some(target) = pkg::resolve_import(&spec, &dir)? {
                        let target = target.canonicalize().map_err(|e| e.to_string())?;
                        let owner = packages
                            .iter()
                            .find(|(_, d)| target.starts_with(d.canonicalize().unwrap_or((*d).clone())))
                            .map(|(n, d)| (n.clone(), d.clone()));
                        queue.push_back((target, owner));
                    }
                    continue;
                }
            }
            let target = crate::runtime::module::resolve_path(&spec, &dir)?;
            if let Some(e) = crate::runtime::module::unknown_type(&target) {
                return Err(format!("{}: {}", file.display(), e));
            }
            if crate::runtime::module::data_kind(&target).is_some() {
                let target = target
                    .canonicalize()
                    .map_err(|e| format!("cannot resolve '{}' (from {}): {}", spec, file.display(), e))?;
                let vpath = match &in_pkg {
                    Some((pname, pdir)) => {
                        let pdir = pdir.canonicalize().unwrap_or(pdir.clone());
                        let rel = target.strip_prefix(&pdir).map_err(|_| {
                            format!("'{}' is outside the package '{}'; it cannot be bundled", target.display(), pname)
                        })?;
                        format!("fogu_modules/{}/{}", pname, virtual_path(rel))
                    }
                    None => virtual_path(target.strip_prefix(&base).map_err(|_| {
                        format!(
                            "'{}' is outside the project folder '{}'; move it inside to bundle it",
                            target.display(),
                            base.display()
                        )
                    })?),
                };
                if !data.contains_key(&vpath) {
                    let bytes = std::fs::read(&target).map_err(|e| format!("error reading '{}': {}", target.display(), e))?;
                    data.insert(vpath, bytes);
                }
                continue;
            }
            match &in_pkg {
                // a relative import inside a package stays inside that package
                Some(owner) => {
                    let target = target
                        .canonicalize()
                        .map_err(|e| format!("cannot resolve '{}': {}", spec, e))?;
                    queue.push_back((target, Some(owner.clone())));
                }
                None => {
                    let target = target
                        .canonicalize()
                        .map_err(|e| format!("cannot resolve '{}' (from {}): {}", spec, file.display(), e))?;
                    queue.push_back((target, None));
                }
            }
        }
    }

    // packages: copied into fogu_modules/<name>/ (vendoring layout), all but their
    // tests, examples and what their fogu.json excludes — unless an import reaches it
    for (pname, pdir) in &packages {
        copy_package(pdir, &format!("fogu_modules/{}", pname), &seen, &mut files)?;
    }

    // a manifest makes the extracted folder a project root (vendored packages)
    let mut m = json!({ "name": name, "version": "0.0.0", "entry": "", "dependencies": {} });
    if let Some(man) = &manifest {
        m = man.json.clone();
    }
    let entry_rel = virtual_path(entry_path.strip_prefix(&base).map_err(|e| e.to_string())?);
    m["entry"] = Json::String(entry_rel.clone());
    files.insert(MANIFEST.into(), serde_json::to_string_pretty(&m).unwrap_or_default());

    // embedded files: fogu.json "embed" + --embed
    let mut patterns: Vec<String> = manifest
        .as_ref()
        .and_then(|m| m.json["embed"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    patterns.extend(extra_embed.iter().cloned());
    let skip = EmbedSkip::new(&base, out_dir, &files);
    let (mut assets, left_out) = collect_assets(&base, &patterns, &skip)?;
    // imported data files: text ones go with the sources (the in-memory file
    // system of a WebAssembly build serves them), the others are assets
    for (vpath, bytes) in data {
        let binary = crate::runtime::module::data_kind(Path::new(&vpath)) == Some(crate::runtime::module::DataKind::Binary);
        match String::from_utf8(bytes) {
            Ok(text) if !binary => {
                files.insert(vpath, text);
            }
            Ok(text) => {
                assets.insert(vpath, text.into_bytes());
            }
            Err(e) => {
                assets.insert(vpath, e.into_bytes());
            }
        }
    }

    let dynamic = modules.contains("vm");
    let service = manifest.as_ref().map(|m| m.json["service"].clone()).unwrap_or(Json::Null);
    Ok(Bundle {
        name,
        entry: entry_rel,
        files,
        modules,
        dynamic,
        assets,
        left_out,
        service,
        native: None,
    })
}

/// `fogu build --build`: the functions of the bundle whose argument types are
/// known when it is built — every parameter declared `int`, `float` or `bool` —
/// compiled now, by the pipeline the JIT uses (`fogu_fir::runtime::compile_ahead`).
///
/// The pipeline needs what the names a function uses are bound to. The program
/// is not run here, so each file's bindings are mirrored from its text: the
/// built-ins, `import … from "fogu:math"`, the functions declared at the top,
/// the constants declared there with a number or a bool. Whatever the mirror
/// gets wrong costs nothing but the stored code: at run time a function's
/// stored code is used only if its fingerprint — its unit and its facts, found
/// from the real bindings — is the one it was made from.
#[cfg(not(target_family = "wasm"))]
fn native_set(bundle: &mut Bundle) -> Vec<(String, String, Result<(), String>)> {
    use crate::runtime::ast::{Expr, ImportKind, TypeExpr};
    use crate::runtime::environment::Environment;
    use crate::runtime::value::{FnValue, Value};
    use fogu_fir::ir::Ty;
    use std::rc::Rc;
    let mut set = fogu_fir::aot::Set::default();
    let mut report = Vec::new();
    for (path, src) in &bundle.files {
        if !path.ends_with(".fg") {
            continue;
        }
        let Ok(program) = Lexer::new(src).tokenize().and_then(|t| Parser::new(t).parse_program()) else { continue };
        let env = Environment::new();
        for (name, v) in crate::native::NativeContext::new().globals() {
            env.borrow_mut().define(name, v, false);
        }
        let mut fns: Vec<(Rc<FnValue>, Vec<Ty>)> = Vec::new();
        for s in &program {
            match s {
                Stmt::Import { kind, path } if path == "fogu:math" => {
                    let module = Rc::new(crate::native::math::build());
                    let mut kind = kind;
                    loop {
                        match kind {
                            ImportKind::Named { alias } | ImportKind::Namespace { alias } => env.borrow_mut().define(alias, Value::Module(module.clone()), false),
                            ImportKind::Members { members } => {
                                for (name, alias) in members {
                                    if let Some(v) = module.exports.borrow().get(name) {
                                        env.borrow_mut().define(alias, v.clone(), false);
                                    }
                                }
                            }
                            ImportKind::Combined { alias, rest } => {
                                env.borrow_mut().define(alias, Value::Module(module.clone()), false);
                                kind = rest;
                                continue;
                            }
                        }
                        break;
                    }
                }
                Stmt::Let { name, mutable: false, init, .. } => {
                    let v = match init {
                        Expr::Int(n) => Value::Int(*n),
                        Expr::Float(x) => Value::Float(*x),
                        Expr::Bool(b) => Value::Bool(*b),
                        _ => continue,
                    };
                    env.borrow_mut().define(name, v, false);
                }
                Stmt::FnDecl { name, params, body } => {
                    let f = Rc::new(FnValue {
                        name: name.clone(),
                        params: params.clone(),
                        param_syms: params.iter().map(|p| crate::runtime::symbol::intern(p)).collect(),
                        body: body.clone(),
                        closure: Some(env.clone()),
                        module: Some(path.as_str().into()),
                    });
                    env.borrow_mut().define(name, Value::Fn(f.clone()), false);
                    // the declared type of each parameter (`fn f(x: int)` checks it first thing)
                    let declared = |p: &String| {
                        body.iter().find_map(|s| match s {
                            Stmt::CheckType { name, ty: TypeExpr::Named(t) } if name == p => match t.as_str() {
                                "int" => Some(Ty::Int),
                                "float" => Some(Ty::Float),
                                "bool" => Some(Ty::Bool),
                                _ => None,
                            },
                            _ => None,
                        })
                    };
                    if let (false, Some(tys)) = (params.is_empty(), params.iter().map(declared).collect::<Option<Vec<Ty>>>()) {
                        fns.push((f, tys));
                    }
                }
                _ => {}
            }
        }
        if fns.is_empty() {
            continue;
        }
        let (part, done) = fogu_fir::runtime::compile_ahead(&fns);
        set.append(part);
        report.extend(done.into_iter().map(|(name, r)| (path.clone(), name, r)));
    }
    if !set.entries.is_empty() {
        bundle.native = Some(fogu_fir::aot::to_hex(&set.to_bytes()));
    }
    report
}

/// Folders an embedded folder or glob never takes: tests, examples, benchmarks,
/// dependencies and build output — nothing a program reads to run.
const EMBED_SKIP_DIRS: &[&str] = &["tests", "test", "examples", "example", "bench", "benches", "node_modules", "fogu_modules", "target"];

/// What an embedded folder or glob leaves out (see the module comment).
struct EmbedSkip {
    /// fogu.json `"exclude"` of the project
    excludes: Vec<String>,
    /// the output folder (`dist/` by default), when it is inside the project
    out_dir: Option<PathBuf>,
    /// the sources already in the bundle
    bundled: HashSet<String>,
}

impl EmbedSkip {
    fn new(base: &Path, out_dir: &Path, files: &BTreeMap<String, String>) -> Self {
        let out = std::env::current_dir().map(|c| c.join(out_dir)).unwrap_or_else(|_| out_dir.to_path_buf());
        EmbedSkip {
            excludes: package_excludes(base),
            out_dir: out.canonicalize().ok().filter(|o| o.starts_with(base)),
            bundled: files.keys().cloned().collect(),
        }
    }

    /// Whether the folder `p` (relative path `rel`) is left out whole.
    fn dir(&self, p: &Path, rel: &str) -> bool {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        name.starts_with('.')
            || EMBED_SKIP_DIRS.contains(&name.as_str())
            || self.out_dir.as_deref().is_some_and(|o| o == p)
            || (!rel.is_empty() && excluded(&format!("{}/", rel), &self.excludes))
    }

    /// Whether the file `rel` (relative to the project, with `/`) is left out.
    fn file(&self, rel: &str) -> bool {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        name.starts_with('.')
            || name.ends_with(".test.fg")
            || self.bundled.contains(rel)
            || rel.split('/').rev().skip(1).any(|d| d.starts_with('.') || EMBED_SKIP_DIRS.contains(&d))
            || excluded(rel, &self.excludes)
    }
}

/// Files (any content) matching the embed patterns: a file, a folder (taken
/// whole) or a glob with `*`, `?` and `**`, relative to the project root.
/// Returns them with the number of files left out (see [`EmbedSkip`]): a file
/// named exactly is always taken; the contents of folders and the matches of
/// globs are filtered.
fn collect_assets(base: &Path, patterns: &[String], skip: &EmbedSkip) -> Result<(BTreeMap<String, Vec<u8>>, usize), String> {
    struct Walk<'a> {
        base: &'a Path,
        skip: &'a EmbedSkip,
        out: BTreeMap<String, Vec<u8>>,
        left_out: usize,
    }
    impl Walk<'_> {
        /// `named`: the path was written as it is (no glob), so it is taken.
        fn add(&mut self, p: &Path, named: bool) -> Result<(), String> {
            let rel = virtual_path(p.strip_prefix(self.base).map_err(|_| format!("embed: '{}' is outside the project folder", p.display()))?);
            if p.is_dir() {
                if !named && self.skip.dir(p, &rel) {
                    self.left_out += count_files(p);
                    return Ok(());
                }
                let mut entries: Vec<_> = std::fs::read_dir(p).map_err(|e| format!("embed: {}: {}", p.display(), e))?.flatten().collect();
                entries.sort_by_key(|e| e.file_name());
                for ent in entries {
                    self.add(&ent.path(), false)?;
                }
                return Ok(());
            }
            if !named && self.skip.file(&rel) {
                self.left_out += 1;
                return Ok(());
            }
            let data = std::fs::read(p).map_err(|e| format!("embed: {}: {}", p.display(), e))?;
            self.out.insert(rel, data);
            Ok(())
        }
    }
    let mut w = Walk { base, skip, out: BTreeMap::new(), left_out: 0 };
    for pat in patterns {
        let full = base.join(pat);
        let matches: Vec<PathBuf> = if pat.contains(['*', '?']) {
            // the glob does not understand the \?\ prefix of canonical Windows paths
            let text = full.to_string_lossy().to_string();
            let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
            crate::native::fs::glob(&text).into_iter().map(PathBuf::from).collect()
        } else if full.exists() {
            vec![full.clone()]
        } else {
            return Err(format!("embed: '{}' does not exist", pat));
        };
        if matches.is_empty() {
            return Err(format!("embed: '{}' matches no file", pat));
        }
        let glob = pat.contains(['*', '?']);
        for m in matches {
            let m = m.canonicalize().unwrap_or(m);
            // named as it is: taken (a folder still loses its tests, examples,
            // hidden files… inside it)
            w.add(&m, !glob)?;
        }
    }
    Ok((w.out, w.left_out))
}

/// Files under `dir` (for the count of what was left out).
fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|it| it.flatten().map(|e| if e.path().is_dir() { count_files(&e.path()) } else { 1 }).sum())
        .unwrap_or(0)
}

/// `import ... from "spec"` and `export ... from "spec"` specifiers of a
/// program (imports are top-level only).
fn imports(program: &[Stmt]) -> Vec<String> {
    use crate::runtime::ast::ExportKind;
    program
        .iter()
        .filter_map(|s| match s {
            Stmt::Import { path, .. } => Some(path.clone()),
            Stmt::Export(e) => match &**e {
                ExportKind::Names { from: Some(path), .. } | ExportKind::All { from: path, .. } => Some(path.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `import("spec")` with a literal path anywhere in the code: bundled like a
/// static import (a computed path cannot be known; list it in "embed").
fn dynamic_imports(tokens: &[crate::runtime::token::Spanned]) -> Vec<String> {
    use crate::runtime::token::Token;
    tokens
        .windows(4)
        .filter_map(|w| match (&w[0].tok, &w[1].tok, &w[2].tok, &w[3].tok) {
            (Token::Import, Token::LParen, Token::Str(s), Token::RParen) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// `a\b.fg` → `a/b.fg`.
fn virtual_path(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

/// Folders of a package a program does not run: left out of a bundle (unless imported).
const PACKAGE_SKIP_DIRS: &[&str] = &["tests", "test", "examples", "example", "bench", "benches", "docs"];

/// The `"exclude"` list of a package's fogu.json: paths relative to the package
/// (`"build.fg"`, `"tools/"`, `"*.test.fg"`, `"tools/*"`).
fn package_excludes(dir: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(dir.join(MANIFEST)) else { return Vec::new() };
    let Ok(j) = serde_json::from_str::<Json>(&text) else { return Vec::new() };
    j.get("exclude").and_then(Json::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.trim_start_matches("./").to_string())).collect()).unwrap_or_default()
}

/// Whether `rel` (a package-relative path with `/`) matches an exclude pattern: a file,
/// a folder (`"tools"`, `"tools/"`) or a glob (`*` within a name, `**` across folders).
fn excluded(rel: &str, patterns: &[String]) -> bool {
    fn glob(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') if p.get(1) == Some(&b'*') => (0..=s.len()).any(|i| glob(&p[2..], &s[i..])),
            Some(b'*') => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != b'/').any(|i| glob(&p[1..], &s[i..])),
            Some(c) => s.first() == Some(c) && glob(&p[1..], &s[1..]),
        }
    }
    patterns.iter().any(|p| {
        let p = p.trim_end_matches('/');
        if p.contains('*') {
            // a pattern without a folder matches a name anywhere ("*.test.fg")
            glob(p.as_bytes(), rel.as_bytes()) || (!p.contains('/') && rel.rsplit('/').next().is_some_and(|n| glob(p.as_bytes(), n.as_bytes())))
        } else {
            rel == p || rel.starts_with(&format!("{}/", p))
        }
    })
}

fn copy_package(dir: &Path, prefix: &str, reached: &HashSet<PathBuf>, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    fn walk(base: &Path, dir: &Path, prefix: &str, skip: &[String], reached: &HashSet<PathBuf>, files: &mut BTreeMap<String, String>) -> Result<(), String> {
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        for ent in entries.flatten() {
            let p = ent.path();
            let name = ent.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    walk(base, &p, prefix, skip, reached, files)?;
                }
            } else if name.ends_with(".fg") || name == MANIFEST {
                let rel = virtual_path(p.strip_prefix(base).map_err(|e| e.to_string())?);
                let first = rel.split('/').next().unwrap_or("");
                // (the package's own fogu.json always goes; one of an example or a test does not)
                let unused = (name != MANIFEST || rel.contains('/'))
                    && ((rel.contains('/') && PACKAGE_SKIP_DIRS.contains(&first)) || name.ends_with(".test.fg") || excluded(&rel, skip));
                if unused && !reached.contains(&p.canonicalize().unwrap_or_else(|_| p.clone())) {
                    continue;
                }
                let src = std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
                files.insert(format!("{}/{}", prefix, rel), src);
            }
        }
        Ok(())
    }
    let skip = package_excludes(dir);
    walk(dir, dir, prefix, &skip, reached, files)
}

/// Copies the runtime (without any previous bundle) and appends the bundle.
/// With a target the file is named `<name>-<target>`.
fn write_executable(bundle: &Bundle, service: Option<&super::service::ServiceSpec>, out_dir: &Path, exe: &Path, target: Option<&str>) -> Result<PathBuf, String> {
    let file_name = match target {
        Some(t) => exe_name(&format!("{}-{}", bundle.name, t), t),
        None if cfg!(windows) => format!("{}.exe", bundle.name),
        None => bundle.name.clone(),
    };
    write_bundled(bundle, service, out_dir, exe, target, &file_name)
}

/// Writes `out_dir/file_name`: the binary `exe` (an executable or the
/// embeddable runtime library) followed by the bundle.
fn write_bundled(bundle: &Bundle, service: Option<&super::service::ServiceSpec>, out_dir: &Path, exe: &Path, target: Option<&str>, file_name: &str) -> Result<PathBuf, String> {
    let mut bytes = std::fs::read(exe).map_err(|e| format!("cannot read {}: {}", exe.display(), e))?;
    if let Some((start, _)) = find_bundle(&bytes) {
        bytes.truncate(start);
    }
    // the embedded files follow the JSON as they are: [offset, length] each —
    // or, for a runtime not known to read that (one from before 0.8.7 given with
    // `--runtime`, a desktop host), inside the JSON as base64, which all read
    let legacy = target != Some("wasm") && reads_only_base64(&bytes);
    let mut blob: Vec<u8> = Vec::with_capacity(if legacy { 0 } else { bundle.assets.values().map(Vec::len).sum() });
    let mut index = serde_json::Map::new();
    if legacy {
        use base64::Engine as _;
        for (rel, data) in &bundle.assets {
            index.insert(rel.clone(), json!(base64::engine::general_purpose::STANDARD.encode(data)));
        }
    } else if target != Some("wasm") {
        for (rel, data) in &bundle.assets {
            index.insert(rel.clone(), json!([blob.len(), data.len()]));
            blob.extend_from_slice(data);
        }
    }
    let mut payload = json!({
        "name": bundle.name,
        "entry": bundle.entry,
        "files": bundle.files,
        "assets": index,
    });
    if let Some(s) = service {
        payload["service"] = s.to_json();
    }
    // code compiled ahead of time is for the machine that built it: an executable
    // for another platform carries none (and runs as with --compile)
    if let Some(n) = &bundle.native {
        if target.is_none() || target == host_target() {
            payload["native"] = Json::String(n.clone());
        }
    }
    let mut payload = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    payload.extend_from_slice(&blob);
    drop(blob);
    if target == Some("wasm") {
        // WebAssembly: the bundle goes into the module's memory (wasm_embed.rs)
        bytes = super::wasm_embed::embed(&bytes, &payload).map_err(|e| format!("{}: {}", exe.display(), e))?;
    } else {
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(MAGIC);
    }

    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {}", out_dir.display(), e))?;
    let out = out_dir.join(file_name);
    std::fs::write(&out, &bytes).map_err(|e| format!("cannot write {}: {}", out.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755));
    }
    Ok(out)
}

/// Position (start, length) of an appended bundle, if the bytes have one.
fn find_bundle(bytes: &[u8]) -> Option<(usize, usize)> {
    let n = bytes.len();
    if n < 16 || &bytes[n - 8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(bytes[n - 16..n - 8].try_into().ok()?) as usize;
    let start = n.checked_sub(16)?.checked_sub(len)?;
    Some((start, len))
}

// ---------------------------------------------------------------------
// Running an embedded program
// ---------------------------------------------------------------------

/// The bundle slot of the WebAssembly runtime: the marker, then the address
/// and length of the bundle, filled in by `fogu build --target wasm`.
#[cfg(target_family = "wasm")]
#[used]
#[unsafe(no_mangle)]
static FOGU_WASM_SLOT: [u8; 24] = *b"FOGU-WASM-BUNDLE\0\0\0\0\0\0\0\0";

/// WebAssembly: the bundle sits in memory; its sources are served by the
/// in-memory file system (runtime/vfs.rs), assets are written next to the
/// program when the host gives access to a folder.
#[cfg(target_family = "wasm")]
pub fn embedded_entry() -> Option<Result<PathBuf, String>> {
    let slot: [u8; 24] = unsafe { std::ptr::read_volatile(&FOGU_WASM_SLOT) };
    let ptr = u32::from_le_bytes([slot[16], slot[17], slot[18], slot[19]]) as usize;
    let len = u32::from_le_bytes([slot[20], slot[21], slot[22], slot[23]]) as usize;
    if len == 0 {
        return None;
    }
    let payload = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
    Some((|| {
        let (j, _) = split_payload(payload)?;
        let entry = j["entry"].as_str().ok_or("corrupted bundle: no entry")?.to_string();
        let files = j["files"].as_object().ok_or("corrupted bundle: no files")?;
        crate::runtime::vfs::install(files.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())));
        Ok(Path::new(crate::runtime::vfs::ROOT).join(entry))
    })())
}

/// If this executable carries a bundle, extracts it (once) and returns the
/// path of the entry file to run.
#[cfg(not(target_family = "wasm"))]
pub fn embedded_entry() -> Option<Result<PathBuf, String>> {
    embedded().map(|r| r.map(|e| e.entry))
}

/// The program embedded in this executable.
pub struct Embedded {
    pub entry: PathBuf,
    /// The folder the bundle was extracted to (the project's root: embedded
    /// files keep their paths relative to it).
    pub root: PathBuf,
    /// service settings (`fogu build --service`)
    pub service: Option<super::service::ServiceSpec>,
}

/// Like `embedded_entry`, with the service settings of the bundle.
#[cfg(not(target_family = "wasm"))]
pub fn embedded() -> Option<Result<Embedded, String>> {
    let exe = std::env::current_exe().ok()?;
    let bytes = read_tail(&exe)?;
    Some(extract(&bytes, false))
}

/// Like [`embedded`], but the program's own Fogu sources (the `.fg` files
/// outside `fogu_modules/`) are not written to disk: they are installed in
/// the in-memory file system (`runtime::vfs`) laid over the extracted folder,
/// which only receives the other files (assets, packages, fogu.json). Used by
/// hosts that embed the runtime (the desktop host); the runtime must run in
/// this process.
#[cfg(not(target_family = "wasm"))]
pub fn embedded_in_memory() -> Option<Result<Embedded, String>> {
    let exe = std::env::current_exe().ok()?;
    let bytes = read_tail(&exe)?;
    Some(extract(&bytes, true))
}

/// The program appended to the file at `path` (a shared library built by
/// `fogu build --lib` asks for its own file), extracted once.
#[cfg(not(target_family = "wasm"))]
pub fn embedded_at(path: &Path) -> Option<Result<Embedded, String>> {
    let bytes = read_tail(path)?;
    Some(extract(&bytes, false))
}

/// Whether a bundle file stays in memory with `embedded_in_memory`.
#[cfg(not(target_family = "wasm"))]
fn kept_in_memory(rel: &str) -> bool {
    rel.ends_with(".fg") && !rel.starts_with("fogu_modules/")
}

#[cfg(target_family = "wasm")]
pub fn embedded() -> Option<Result<Embedded, String>> {
    embedded_entry().map(|r| r.map(|entry| Embedded { entry, root: PathBuf::from(crate::runtime::vfs::ROOT), service: None }))
}



/// Reads the executable only when it ends with the bundle trailer.
#[cfg(not(target_family = "wasm"))]
fn read_tail(exe: &Path) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(exe).ok()?;
    let size = f.metadata().ok()?.len();
    if size < 16 {
        return None;
    }
    let mut tail = [0u8; 16];
    f.seek(SeekFrom::End(-16)).ok()?;
    f.read_exact(&mut tail).ok()?;
    if &tail[8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(tail[..8].try_into().ok()?);
    f.seek(SeekFrom::End(-16 - len as i64)).ok()?;
    let mut payload = vec![0u8; len as usize];
    f.read_exact(&mut payload).ok()?;
    Some(payload)
}

/// What tells the writer that a runtime reads raw embedded files: this mark, kept
/// in every runtime from 0.8.8 on, or the message below, which the 0.8.7 runtimes
/// have (not all of them: where the compiler builds short texts in code, as on
/// macOS x64, it is not in the file — such a runtime gets base64, which it reads too).
#[used]
static RAW_MARK: [u8; 24] = *b"FOGU-BUNDLE-RAW-FILES-01";
const RAW_READER: &str = "corrupted bundle: empty";

/// Must the embedded files go into the JSON as base64? Yes unless `runtime` is
/// known to read them raw: a runtime from before 0.8.7 reads a bundle as one JSON
/// document, so bytes after the JSON are "trailing characters" to it, and base64
/// is what every runtime reads.
fn reads_only_base64(runtime: &[u8]) -> bool {
    fn has(hay: &[u8], needle: &[u8]) -> bool {
        let mut at = 0;
        while let Some(i) = hay[at..].iter().position(|&b| b == needle[0]) {
            if hay[at + i..].starts_with(needle) {
                return true;
            }
            at += i + 1;
        }
        false
    }
    !has(runtime, &RAW_MARK) && !has(runtime, RAW_READER.as_bytes())
}

/// The JSON of a bundle and the bytes after it (the embedded files).
fn split_payload(payload: &[u8]) -> Result<(Json, &[u8]), String> {
    let mut it = serde_json::Deserializer::from_slice(payload).into_iter::<Json>();
    let j = match it.next() {
        Some(Ok(j)) => j,
        Some(Err(e)) => return Err(format!("corrupted bundle: {}", e)),
        None => return Err(RAW_READER.into()),
    };
    Ok((j, &payload[it.byte_offset()..]))
}

/// The bytes of an embedded file: `[offset, length]` into `blob`, or base64
/// (bundles written before 0.8.7).
#[cfg(not(target_family = "wasm"))]
fn asset_bytes<'a>(data: &Json, blob: &'a [u8]) -> Option<std::borrow::Cow<'a, [u8]>> {
    use base64::Engine as _;
    match data {
        Json::Array(a) => {
            let at = a.first()?.as_u64()? as usize;
            let len = a.get(1)?.as_u64()? as usize;
            blob.get(at..at.checked_add(len)?).map(std::borrow::Cow::Borrowed)
        }
        Json::String(s) => base64::engine::general_purpose::STANDARD.decode(s).ok().map(std::borrow::Cow::Owned),
        _ => None,
    }
}

#[cfg(not(target_family = "wasm"))]
fn extract(payload: &[u8], memory: bool) -> Result<Embedded, String> {
    let (j, blob) = split_payload(payload)?;
    // the functions compiled when the executable was built (`fogu build --build`)
    #[cfg(not(target_family = "wasm"))]
    if let Some(bytes) = j["native"].as_str().and_then(fogu_fir::aot::from_hex) {
        fogu_fir::aot::install(bytes);
    }
    let entry = j["entry"].as_str().ok_or("corrupted bundle: no entry")?.to_string();
    let service = super::service::ServiceSpec::from_json(&j["service"], j["name"].as_str().unwrap_or("app"))
        .map_err(|e| format!("corrupted bundle: {}", e))?;
    let files = j["files"].as_object().ok_or("corrupted bundle: no files")?;

    let mut hash: String = Sha256::digest(payload).iter().take(8).map(|b| format!("{:02x}", b)).collect();
    if memory {
        // never the folder of an extraction that wrote the sources
        hash.push_str("-m");
    }
    let dir = std::env::temp_dir().join("fogu-bundles").join(hash);
    let done = dir.join(".complete");
    if memory {
        let mut kept = Vec::new();
        for (rel, content) in files {
            if kept_in_memory(rel) {
                if rel.split('/').any(|c| c == ".." || c.is_empty()) {
                    return Err(format!("corrupted bundle: invalid path '{}'", rel));
                }
                kept.push((rel.clone(), content.as_str().unwrap_or_default().to_string()));
            }
        }
        // sources embedded with --embed (modules loaded at run time, e.g. workers)
        if let Some(assets) = j["assets"].as_object() {
            for (rel, data) in assets {
                if kept_in_memory(rel) && !rel.split('/').any(|c| c == ".." || c.is_empty()) {
                    if let Some(text) = asset_bytes(data, blob).and_then(|b| String::from_utf8(b.into_owned()).ok()) {
                        kept.push((rel.clone(), text));
                    }
                }
            }
        }
        crate::runtime::vfs::install_at(&dir, kept);
    }
    if !done.is_file() {
        for (rel, content) in files {
            if rel.split('/').any(|c| c == ".." || c.is_empty()) {
                return Err(format!("corrupted bundle: invalid path '{}'", rel));
            }
            if memory && kept_in_memory(rel) {
                continue;
            }
            let p = dir.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
            }
            std::fs::write(&p, content.as_str().unwrap_or_default())
                .map_err(|e| format!("{}: {}", p.display(), e))?;
        }
        if let Some(assets) = j["assets"].as_object() {
            for (rel, data) in assets {
                if rel.split('/').any(|c| c == ".." || c.is_empty()) {
                    return Err(format!("corrupted bundle: invalid path '{}'", rel));
                }
                if memory && kept_in_memory(rel) {
                    continue;
                }
                let bytes = asset_bytes(data, blob).ok_or_else(|| format!("corrupted bundle: bad data for '{}'", rel))?;
                let p = dir.join(rel);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
                }
                std::fs::write(&p, &*bytes).map_err(|e| format!("{}: {}", p.display(), e))?;
            }
        }
        std::fs::write(&done, b"").map_err(|e| e.to_string())?;
    }
    Ok(Embedded { entry: dir.join(entry), root: dir, service })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_excludes_match() {
        let p: Vec<String> = ["build.fg", "tools/", "*.test.fg", "ci/**", "x/*.fg"].iter().map(|s| s.to_string()).collect();
        assert!(excluded("build.fg", &p));
        assert!(!excluded("src/build.fg", &p));
        assert!(excluded("tools/stamp.fg", &p));
        assert!(excluded("a/b/c.test.fg", &p));
        assert!(excluded("ci/a/b.fg", &p));
        assert!(excluded("x/y.fg", &p));
        assert!(!excluded("x/z/y.fg", &p));
        assert!(!excluded("main.fg", &p));
    }

    #[test]
    fn an_old_runtime_gets_its_embedded_files_as_base64() {
        // what tells the runtimes apart is in the binary as text
        let old = b"\x7fELF..corrupted bundle: no entry..corrupted bundle: no files..".to_vec();
        let new = b"\x7fELF..corrupted bundle: no entry..corrupted bundle: empty..".to_vec();
        assert!(reads_only_base64(&old));
        assert!(!reads_only_base64(&new));
        assert!(!reads_only_base64(b"..FOGU-BUNDLE-RAW-FILES-01.."));
        // unknown (a 0.8.6 macOS x64 runtime has neither text): what every runtime reads
        assert!(reads_only_base64(b"\xcf\xfa\xed\xfe corrupted bundle: "));
        // this very executable reads raw files
        assert!(!reads_only_base64(&std::fs::read(std::env::current_exe().unwrap()).unwrap()));

        let dir = std::env::temp_dir().join(format!("fogu-bundle-compat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bundle = Bundle {
            name: "app".into(),
            entry: "main.fg".into(),
            files: Default::default(),
            modules: Default::default(),
            dynamic: false,
            assets: Default::default(),
            left_out: 0,
            service: Json::Null,
            native: None,
        };
        bundle.files.insert("main.fg".into(), "print(1)".into());
        bundle.assets.insert("ui/a.bin".into(), vec![0u8, 255, 10, 34]);
        for (runtime, raw) in [(&old, false), (&new, true)] {
            let exe = dir.join("runtime");
            std::fs::write(&exe, runtime).unwrap();
            let out = write_bundled(&bundle, None, &dir, &exe, None, "out").unwrap();
            let bytes = std::fs::read(&out).unwrap();
            let (start, len) = find_bundle(&bytes).unwrap();
            let payload = &bytes[start..start + len];
            // an old runtime parses the whole payload as one JSON document
            assert_eq!(serde_json::from_slice::<Json>(payload).is_ok(), !raw);
            let (j, blob) = split_payload(payload).unwrap();
            assert_eq!(&*asset_bytes(&j["assets"]["ui/a.bin"], blob).unwrap(), &[0u8, 255, 10, 34]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_an_appended_bundle() {
        let mut bytes = b"EXECUTABLE".to_vec();
        assert_eq!(find_bundle(&bytes), None);
        let payload = b"{}";
        bytes.extend_from_slice(payload);
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        assert_eq!(find_bundle(&bytes), Some((10, 2)));
    }

    #[test]
    fn embedded_files_follow_the_json_raw() {
        let mut payload = serde_json::to_vec(&json!({ "entry": "main.fg", "files": {}, "assets": { "a.bin": [0, 3], "b.txt": [3, 2] } })).unwrap();
        payload.extend_from_slice(b"\x00\xffzok");
        let (j, blob) = split_payload(&payload).unwrap();
        assert_eq!(&*asset_bytes(&j["assets"]["a.bin"], blob).unwrap(), b"\x00\xffz");
        assert_eq!(&*asset_bytes(&j["assets"]["b.txt"], blob).unwrap(), b"ok");
        assert!(asset_bytes(&json!([4, 9]), blob).is_none());
        // a bundle of an earlier version: base64 in the JSON
        assert_eq!(&*asset_bytes(&json!("b2s="), b"").unwrap(), b"ok");
    }

    #[test]
    fn embedding_leaves_out_what_does_not_run() {
        let dir = std::env::temp_dir().join(format!("fogu-embed-skip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["web/index.html", "web/app.test.fg", "web/tests/t.fg", "web/examples/e.fg", "web/.env", "web/.git/HEAD", "web/lib.fg", "web/node_modules/x.js", "web/notes.tmp"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "x").unwrap();
        }
        std::fs::write(dir.join("fogu.json"), r#"{"exclude": ["*.tmp"]}"#).unwrap();
        let base = dir.canonicalize().unwrap();
        let mut files = BTreeMap::new();
        files.insert("web/lib.fg".to_string(), String::new());
        let skip = EmbedSkip::new(&base, Path::new("dist"), &files);
        let (assets, left_out) = collect_assets(&base, &["web".to_string()], &skip).unwrap();
        assert_eq!(assets.keys().collect::<Vec<_>>(), ["web/index.html"]);
        assert_eq!(left_out, 8);
        // a file named as it is is always taken
        let (assets, _) = collect_assets(&base, &["web/app.test.fg".to_string()], &skip).unwrap();
        assert_eq!(assets.keys().collect::<Vec<_>>(), ["web/app.test.fg"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn target_names_and_aliases() {
        assert_eq!(target_name("raspberry"), Some("linux-arm64"));
        assert_eq!(target_name("aarch64-apple-darwin"), Some("macos-arm64"));
        assert_eq!(target_name("x86_64-pc-windows-msvc"), Some("windows-x64"));
        assert_eq!(target_name("win32"), Some("windows-x86"));
        assert_eq!(target_name("i686-pc-windows-gnu"), Some("windows-x86"));
        assert_eq!(target_name("amiga"), None);
        assert_eq!(exe_name("app-windows-x64", "windows-x64"), "app-windows-x64.exe");
    }

    #[test]
    fn virtual_paths_use_slashes() {
        assert_eq!(virtual_path(Path::new("src").join("a.fg").as_path()), "src/a.fg");
    }
}
