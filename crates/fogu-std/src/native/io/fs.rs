//! `fogu:fs` module — files and directories (spec §46).
//!
//! ```fogu
//! import fs from "fogu:fs"
//!
//! fs.writeText("notes.txt", "hello")?
//! print(fs.readText("notes.txt")?)
//! for f in fs.glob("src/**/*.fg") { print(f) }
//! ```
//!
//! Failures (missing file, permission denied…) are operational errors, so they
//! reach the program as `error` values.
//!
//! **File I/O does not stop the other `fg` tasks.** What reads or writes a
//! file's contents, walks a tree or waits for the disk (`readText`, `writeText`,
//! `append`, `copy`, `removeAll`, `list`, `glob`, `sync`…) runs on the blocking
//! pool while the caller waits cooperatively (`rt::offload`); with no other
//! task to run it is done inline, at the cost it always had. Questions the
//! kernel answers from memory (`exists`, `stat`, `mkdir`, `move`) stay inline.
//!
//! **Durability**: a write returns when the data is in the system's cache.
//! `{ sync: true }` on `writeText` / `writeBytes` / `append`, or `fs.sync(path)`,
//! waits until the disk has it (`fsync`).

use std::collections::BTreeSet;
use ahash::AHashMap as HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::runtime::value::{ModuleValue, Value};

use crate::native::math::nfn;
use crate::native::rt::offload;
use crate::native::util::{map, max_args, nfn_var, path_str, str_arg, str_list};

/// The `{ sync }` option of the writing functions: wait for the disk (`fsync`)?
fn sync_opt(v: Option<&Value>, what: &str) -> Result<bool, String> {
    match v {
        None | Some(Value::Nil) => Ok(false),
        Some(Value::Map(m)) => {
            let m = m.borrow();
            if let Some(k) = m.keys().find(|k| k.as_str() != "sync") {
                return Err(format!("{}: unknown option '{}' (sync)", what, k.as_str()));
            }
            match m.get("sync") {
                None | Some(Value::Nil) => Ok(false),
                Some(Value::Bool(b)) => Ok(*b),
                Some(other) => Err(format!("{}: 'sync' must be a bool, got '{}'", what, other.type_name())),
            }
        }
        Some(other) => Err(format!("{}: options must be a map, got '{}'", what, other.type_name())),
    }
}

/// Writes (or appends) `data`, then waits for the disk when `sync` is set.
fn write_file(path: &str, data: &[u8], append: bool, sync: bool) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    if append { o.create(true).append(true) } else { o.create(true).write(true).truncate(true) };
    let mut f = o.open(path)?;
    f.write_all(data)?;
    if sync {
        f.sync_all()?;
    }
    Ok(())
}

/// Replaces the file at `path` with `data` so that a crash or a power cut leaves
/// either the old file or the new one, never a mix (`fs.writeAtomic`):
/// the data goes to a new file next to it, is synced, then renamed over the old
/// one, and the folder is synced so the rename itself is durable. A file that
/// was there keeps its permissions (Unix). Without `sync` the replacement is
/// still all-or-nothing for other programs, but not durable across a power cut.
fn write_atomic(path: &str, data: &[u8], sync: bool) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let p = Path::new(path);
    let name = p
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a file name"))?;
    let dir = match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    let tmp = dir.join(format!(
        ".{}.{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let done = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        if cfg!(unix) {
            if let Ok(m) = std::fs::metadata(p) {
                f.set_permissions(m.permissions())?;
            }
        }
        f.write_all(data)?;
        if sync {
            f.sync_all()?;
        }
        drop(f);
        std::fs::rename(&tmp, p)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return done;
    }
    if sync && !cfg!(windows) {
        std::fs::File::open(&dir)?.sync_all()?;
    }
    Ok(())
}

/// `fsync` of a file, or of a directory (which makes the names in it durable:
/// a new file, a rename). Windows has no directory sync and needs none.
fn sync_path(path: &str) -> std::io::Result<()> {
    let p = Path::new(path);
    if p.is_dir() {
        if cfg!(windows) {
            return Ok(());
        }
        return std::fs::File::open(p)?.sync_all();
    }
    // opened for writing where the system allows it: Windows refuses to flush a read-only handle
    match std::fs::OpenOptions::new().write(true).open(p) {
        Ok(f) => f.sync_all(),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && !cfg!(windows) => std::fs::File::open(p)?.sync_all(),
        Err(e) => Err(e),
    }
}

pub fn build() -> ModuleValue {
    let mut e: HashMap<String, Value> = HashMap::new();

    // streams: a file read or written a piece at a time (native/io/stream.rs)
    e.insert("createReadStream".into(), crate::native::util::nfn_var("createReadStream", 1, super::stream::create_read_stream));
    e.insert("createWriteStream".into(), crate::native::util::nfn_var("createWriteStream", 1, super::stream::create_write_stream));
    e.insert("realpath".into(), nfn("realpath", 1, super::path::real));
    e.insert("readText".into(), nfn("readText", 1, |a| {
        let p = str_arg(a, 0, "fs.readText")?;
        let path = p.clone();
        // (a UTF-8 byte order mark is not part of the text)
        offload(move || std::fs::read_to_string(&path))?
            .map(|text| match text.strip_prefix('\u{feff}') {
                Some(rest) => Value::str(rest),
                None => Value::str(text),
            })
            .map_err(|err| io_err!("fs.readText: {}: {}", p, err))
    }));
    e.insert("readLines".into(), nfn("readLines", 1, |a| {
        let p = str_arg(a, 0, "fs.readLines")?;
        let path = p.clone();
        let text = offload(move || std::fs::read_to_string(&path))?.map_err(|err| io_err!("fs.readLines: {}: {}", p, err))?;
        Ok(str_list(text.strip_prefix('\u{feff}').unwrap_or(&text).lines().map(str::to_string)))
    }));
    // writeText(path, text, { sync }) · writeBytes(path, data, { sync }) · append(path, text, { sync })
    e.insert("writeText".into(), nfn_var("writeText", 2, |a| {
        max_args(a, 3, "fs.writeText")?;
        let p = str_arg(a, 0, "fs.writeText")?;
        let text = str_arg(a, 1, "fs.writeText")?;
        let sync = sync_opt(a.get(2), "fs.writeText")?;
        let path = p.clone();
        offload(move || write_file(&path, text.as_bytes(), false, sync))?
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.writeText: {}: {}", p, err))
    }));
    // writeAtomic(path, data, { sync: true }): all or nothing, even across a power cut (`write_atomic`)
    e.insert("writeAtomic".into(), nfn_var("writeAtomic", 2, |a| {
        max_args(a, 3, "fs.writeAtomic")?;
        let p = str_arg(a, 0, "fs.writeAtomic")?;
        let data = crate::native::util::bytes_of(a.get(1).unwrap_or(&Value::Nil), "fs.writeAtomic")?.to_vec();
        // synced unless `{ sync: false }` says otherwise
        let given = sync_opt(a.get(2), "fs.writeAtomic")?;
        let sync = match a.get(2) {
            Some(Value::Map(m)) if matches!(m.borrow().get("sync"), Some(Value::Bool(_))) => given,
            _ => true,
        };
        let path = p.clone();
        offload(move || write_atomic(&path, &data, sync))?
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.writeAtomic: {}: {}", p, err))
    }));
    // binary files: a buffer in, a buffer out (writeBytes also takes a str or a list of bytes)
    e.insert("readBytes".into(), nfn("readBytes", 1, |a| {
        let p = str_arg(a, 0, "fs.readBytes")?;
        let path = p.clone();
        offload(move || std::fs::read(&path))?.map(Value::buffer).map_err(|err| io_err!("fs.readBytes: {}: {}", p, err))
    }));
    e.insert("writeBytes".into(), nfn_var("writeBytes", 2, |a| {
        max_args(a, 3, "fs.writeBytes")?;
        let p = str_arg(a, 0, "fs.writeBytes")?;
        let data = crate::native::util::bytes_of(a.get(1).unwrap_or(&Value::Nil), "fs.writeBytes")?.to_vec();
        let sync = sync_opt(a.get(2), "fs.writeBytes")?;
        let path = p.clone();
        offload(move || write_file(&path, &data, false, sync))?
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.writeBytes: {}: {}", p, err))
    }));
    e.insert("append".into(), nfn_var("append", 2, |a| {
        max_args(a, 3, "fs.append")?;
        let p = str_arg(a, 0, "fs.append")?;
        let text = str_arg(a, 1, "fs.append")?;
        let sync = sync_opt(a.get(2), "fs.append")?;
        let path = p.clone();
        offload(move || write_file(&path, text.as_bytes(), true, sync))?
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.append: {}: {}", p, err))
    }));
    // sync(path): returns when the disk has the file's data (fsync); for a folder, the names in it
    e.insert("sync".into(), nfn("sync", 1, |a| {
        let p = str_arg(a, 0, "fs.sync")?;
        let path = p.clone();
        offload(move || sync_path(&path))?.map(|_| Value::Nil).map_err(|err| io_err!("fs.sync: {}: {}", p, err))
    }));
    e.insert("exists".into(), nfn("exists", 1, |a| {
        Ok(Value::Bool(Path::new(&str_arg(a, 0, "fs.exists")?).exists()))
    }));
    e.insert("isFile".into(), nfn("isFile", 1, |a| {
        Ok(Value::Bool(Path::new(&str_arg(a, 0, "fs.isFile")?).is_file()))
    }));
    e.insert("isDir".into(), nfn("isDir", 1, |a| {
        Ok(Value::Bool(Path::new(&str_arg(a, 0, "fs.isDir")?).is_dir()))
    }));
    e.insert("mkdir".into(), nfn("mkdir", 1, |a| {
        let p = str_arg(a, 0, "fs.mkdir")?;
        std::fs::create_dir_all(&p)
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.mkdir: {}: {}", p, err))
    }));
    // remove: a file or an *empty* directory; removeAll: recursive.
    e.insert("remove".into(), nfn("remove", 1, |a| {
        let p = str_arg(a, 0, "fs.remove")?;
        let r = if Path::new(&p).is_dir() {
            std::fs::remove_dir(&p)
        } else {
            std::fs::remove_file(&p)
        };
        r.map(|_| Value::Nil).map_err(|err| io_err!("fs.remove: {}: {}", p, err))
    }));
    e.insert("removeAll".into(), nfn("removeAll", 1, |a| {
        let p = str_arg(a, 0, "fs.removeAll")?;
        let target = p.clone();
        let r = offload(move || {
            let path = Path::new(&target);
            if !path.exists() {
                Ok(())
            } else if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            }
        })?;
        r.map(|_| Value::Nil).map_err(|err| io_err!("fs.removeAll: {}: {}", p, err))
    }));
    e.insert("copy".into(), nfn("copy", 2, |a| {
        let from = str_arg(a, 0, "fs.copy")?;
        let to = str_arg(a, 1, "fs.copy")?;
        let (src, dst) = (from.clone(), to.clone());
        offload(move || copy_any(Path::new(&src), Path::new(&dst)))?
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.copy: {} → {}: {}", from, to, err))
    }));
    e.insert("move".into(), nfn("move", 2, |a| {
        let from = str_arg(a, 0, "fs.move")?;
        let to = str_arg(a, 1, "fs.move")?;
        std::fs::rename(&from, &to)
            .map(|_| Value::Nil)
            .map_err(|err| io_err!("fs.move: {} → {}: {}", from, to, err))
    }));
    e.insert("list".into(), nfn("list", 1, |a| {
        let p = str_arg(a, 0, "fs.list")?;
        let dir = p.clone();
        let names = offload(move || -> std::io::Result<Vec<String>> {
            let mut names: Vec<String> = std::fs::read_dir(&dir)?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
            names.sort();
            Ok(names)
        })?;
        names.map(str_list).map_err(|err| io_err!("fs.list: {}: {}", p, err))
    }));
    e.insert("stat".into(), nfn("stat", 1, |a| {
        let p = str_arg(a, 0, "fs.stat")?;
        let m = std::fs::metadata(&p).map_err(|err| io_err!("fs.stat: {}: {}", p, err))?;
        let modified = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Ok(map(vec![
            ("size", Value::Int(m.len() as i64)),
            ("isFile", Value::Bool(m.is_file())),
            ("isDir", Value::Bool(m.is_dir())),
            ("readonly", Value::Bool(m.permissions().readonly())),
            ("modified", Value::Int(modified)),
        ]))
    }));
    e.insert("glob".into(), nfn("glob", 1, |a| {
        let pattern = str_arg(a, 0, "fs.glob")?;
        Ok(str_list(offload(move || glob(&pattern))?))
    }));
    e.insert("cwd".into(), nfn("cwd", 0, |_| {
        std::env::current_dir()
            .map(|p| Value::Str(path_str(&p).into()))
            .map_err(|err| io_err!("fs.cwd: {}", err))
    }));
    e.insert("tempDir".into(), nfn("tempDir", 0, |_| Ok(Value::Str(path_str(&std::env::temp_dir()).into()))));
    // fs.remote(ssh, { sudo }) → the same operations on a server (see fs_remote.rs)
    #[cfg(feature = "ops")]
    e.insert("remote".into(), crate::native::util::nfn_var("remote", 1, crate::native::fs_remote::remote));

    ModuleValue {
        name: "fogu:fs".into(),
        exports: std::cell::RefCell::new(e),
    }
}

/// Copies a file, or a directory recursively.
fn copy_any(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_any(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

// ---------- glob ----------

/// Files matching a pattern with `*`, `?` and `**` (any number of folders),
/// sorted. Names starting with `.` only match a pattern that starts with `.`.
pub fn glob(pattern: &str) -> Vec<String> {
    let pattern = pattern.replace('\\', "/");
    let parts: Vec<&str> = pattern.split('/').collect();
    let first_wild = parts.iter().position(|p| p.contains(['*', '?'])).unwrap_or(parts.len());
    let base = parts[..first_wild].join("/");
    let rest = &parts[first_wild..];
    let mut out = BTreeSet::new();
    if rest.is_empty() {
        if Path::new(&base).exists() {
            out.insert(base);
        }
    } else {
        // `/*` has an empty base but starts at the root
        let (dir, prefix) = match (base.is_empty(), pattern.starts_with('/')) {
            (true, true) => (PathBuf::from("/"), "/".to_string()),
            (true, false) => (PathBuf::from("."), String::new()),
            _ => (PathBuf::from(&base), base.clone()),
        };
        walk(&dir, &prefix, rest, &mut out);
    }
    out.into_iter().collect()
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else if prefix.ends_with('/') {
        format!("{}{}", prefix, name)
    } else {
        format!("{}/{}", prefix, name)
    }
}

fn walk(dir: &Path, prefix: &str, rest: &[&str], out: &mut BTreeSet<String>) {
    let Some((comp, tail)) = rest.split_first() else { return };
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<(String, PathBuf, bool)> = rd
        .flatten()
        .map(|e| {
            let p = e.path();
            (e.file_name().to_string_lossy().to_string(), p.clone(), p.is_dir())
        })
        .collect();
    entries.sort();
    if *comp == "**" {
        // zero folders
        if tail.is_empty() {
            for (name, path, is_dir) in &entries {
                if name.starts_with('.') {
                    continue;
                }
                let shown = join(prefix, name);
                if *is_dir {
                    walk(path, &shown, rest, out);
                } else {
                    out.insert(shown);
                }
            }
            return;
        }
        walk(dir, prefix, tail, out);
        // one or more folders
        for (name, path, is_dir) in &entries {
            if *is_dir && !name.starts_with('.') {
                walk(path, &join(prefix, name), rest, out);
            }
        }
        return;
    }
    for (name, path, is_dir) in &entries {
        if name.starts_with('.') && !comp.starts_with('.') {
            continue;
        }
        if !wildcard(comp, name) {
            continue;
        }
        let shown = join(prefix, name);
        if tail.is_empty() {
            out.insert(shown);
        } else if *is_dir {
            walk(path, &shown, tail, out);
        }
    }
}

/// `*` (any run of characters) and `?` (one character).
fn wildcard(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let s: Vec<char> = name.chars().collect();
    let (mut i, mut j) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while j < s.len() {
        if i < p.len() && (p[i] == '?' || p[i] == s[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(st) = star {
            i = st + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

#[cfg(test)]
mod tests {
    use super::wildcard;

    #[test]
    fn wildcards() {
        assert!(wildcard("*.fg", "main.fg"));
        assert!(!wildcard("*.fg", "main.rs"));
        assert!(wildcard("a?c", "abc"));
        assert!(wildcard("*", "anything"));
        assert!(wildcard("m*n*.fg", "main.fg"));
        assert!(!wildcard("m*x", "main"));
    }
}
