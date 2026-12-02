//! Code compiled ahead of time (docs/architecture/native-build.md): what
//! `fogu build --build` stores in an executable, and how the runtime finds it.
//!
//! The code is made by the pipeline the JIT uses — lowering, passes, facts,
//! `fir.num`, Cranelift — run when the program is built instead of when it is
//! hot. It is stored as bytes and relocations by name ([`Blob`]), and used at
//! run time only for a function whose pipeline **input is the same**: the
//! `fir.core` unit and the facts are fingerprinted at build time and again at
//! run time ([`fingerprint`]). So this module adds no rule of the language:
//! code that does not match what the JIT would be given is simply not used.

use crate::ir::{Group, Ty};
use crate::num::Facts;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

/// The machine code of one function: bytes, and where addresses are filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct Blob {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub align: u32,
    pub code: Vec<u8>,
    pub relocs: Vec<BlobReloc>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlobReloc {
    pub offset: u32,
    /// the relocation kind (see `codegen::reloc_code`)
    pub kind: u8,
    pub addend: i64,
    pub target: BlobTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlobTarget {
    /// a function of the runtime, by its name (a helper, a function of `math`)
    Import(String),
    /// another blob of the set
    Blob(u32),
    /// an offset in this blob
    Own(u32),
}

/// A function compiled ahead of time for argument types.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// the fingerprint of its own unit and facts
    pub own: u128,
    /// the functions it calls: the requester's number for each ([`crate::num::Known::Fn`]),
    /// the argument types, and the full fingerprint that callee must have
    pub calls: Vec<(u32, Vec<Ty>, u128)>,
    /// own and callees together
    pub full: u128,
    pub blob: u32,
    /// for the build's report
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    pub blobs: Vec<Blob>,
    pub entries: Vec<Entry>,
}

impl Set {
    /// Another set joined to this one (each file of a program is compiled apart).
    pub fn append(&mut self, other: Set) {
        let base = self.blobs.len() as u32;
        for mut b in other.blobs {
            for r in &mut b.relocs {
                if let BlobTarget::Blob(i) = &mut r.target {
                    *i += base;
                }
            }
            self.blobs.push(b);
        }
        for mut e in other.entries {
            e.blob += base;
            self.entries.push(e);
        }
    }
}

const MAGIC: &[u8; 8] = b"FOGUAOT1";

fn ty_code(t: Ty) -> u8 {
    match t {
        Ty::Int => 1,
        Ty::Float => 2,
        Ty::Bool => 3,
        _ => 0,
    }
}

fn ty_of(c: u8) -> Option<Ty> {
    match c {
        1 => Some(Ty::Int),
        2 => Some(Ty::Float),
        3 => Some(Ty::Bool),
        _ => None,
    }
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u128(&mut self, v: u128) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
    }
    fn tys(&mut self, t: &[Ty]) {
        self.u32(t.len() as u32);
        for x in t {
            self.u8(ty_code(*x));
        }
    }
}

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
    }
    fn u128(&mut self) -> Option<u128> {
        self.take(16).map(|b| u128::from_le_bytes(b.try_into().unwrap()))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    fn tys(&mut self) -> Option<Vec<Ty>> {
        let n = self.u32()? as usize;
        (0..n).map(|_| self.u8().and_then(ty_of)).collect()
    }
}

impl Set {
    /// The stored form. It is for one machine architecture and one version of
    /// Fogu: both are part of what is checked when it is read back.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = W(MAGIC.to_vec());
        w.bytes(stamp().as_bytes());
        w.u32(self.blobs.len() as u32);
        for b in &self.blobs {
            w.tys(&b.params);
            w.u8(ty_code(b.ret));
            w.u32(b.align);
            w.bytes(&b.code);
            w.u32(b.relocs.len() as u32);
            for r in &b.relocs {
                w.u32(r.offset);
                w.u8(r.kind);
                w.u64(r.addend as u64);
                match &r.target {
                    BlobTarget::Import(n) => {
                        w.u8(0);
                        w.bytes(n.as_bytes());
                    }
                    BlobTarget::Blob(i) => {
                        w.u8(1);
                        w.u32(*i);
                    }
                    BlobTarget::Own(o) => {
                        w.u8(2);
                        w.u32(*o);
                    }
                }
            }
        }
        w.u32(self.entries.len() as u32);
        for e in &self.entries {
            w.u128(e.own);
            w.u128(e.full);
            w.u32(e.blob);
            w.bytes(e.name.as_bytes());
            w.u32(e.calls.len() as u32);
            for (g, tys, fp) in &e.calls {
                w.u32(*g);
                w.tys(tys);
                w.u128(*fp);
            }
        }
        w.0
    }

    /// `None`: not a set, damaged, or made for another architecture or version
    /// (then the program runs as if it had none).
    pub fn from_bytes(bytes: &[u8]) -> Option<Set> {
        let mut r = R(bytes);
        if r.take(8)? != MAGIC || r.bytes()? != stamp().as_bytes() {
            return None;
        }
        let mut set = Set::default();
        for _ in 0..r.u32()? {
            let params = r.tys()?;
            let ret = ty_of(r.u8()?)?;
            let align = r.u32()?;
            let code = r.bytes()?.to_vec();
            let mut relocs = Vec::new();
            for _ in 0..r.u32()? {
                let (offset, kind, addend) = (r.u32()?, r.u8()?, r.u64()? as i64);
                let target = match r.u8()? {
                    0 => BlobTarget::Import(String::from_utf8(r.bytes()?.to_vec()).ok()?),
                    1 => BlobTarget::Blob(r.u32()?),
                    2 => BlobTarget::Own(r.u32()?),
                    _ => return None,
                };
                relocs.push(BlobReloc { offset, kind, addend, target });
            }
            set.blobs.push(Blob { params, ret, align, code, relocs });
        }
        for _ in 0..r.u32()? {
            let (own, full, blob) = (r.u128()?, r.u128()?, r.u32()?);
            let name = String::from_utf8(r.bytes()?.to_vec()).ok()?;
            let mut calls = Vec::new();
            for _ in 0..r.u32()? {
                calls.push((r.u32()?, r.tys()?, r.u128()?));
            }
            if blob as usize >= set.blobs.len() {
                return None;
            }
            set.entries.push(Entry { own, calls, full, blob, name });
        }
        // every blob a relocation names exists
        let n = set.blobs.len() as u32;
        if set.blobs.iter().flat_map(|b| &b.relocs).any(|r| matches!(r.target, BlobTarget::Blob(i) if i >= n)) {
            return None;
        }
        Some(set)
    }
}

/// What a stored set is only valid for: this version of Fogu, this
/// architecture and operating system (the calling convention of the helpers).
fn stamp() -> String {
    format!("{} {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH, std::env::consts::OS)
}

fn hash2(parts: &[&[u8]]) -> u128 {
    let one = |seed: u8| {
        // (`DefaultHasher::new()` has fixed keys: the same in the build and in the run)
        let mut h = std::collections::hash_map::DefaultHasher::new();
        seed.hash(&mut h);
        for p in parts {
            p.len().hash(&mut h);
            h.write(p);
        }
        h.finish()
    };
    ((one(1) as u128) << 64) | one(2) as u128
}

/// The fingerprint of what the pipeline is given for a function: its
/// `fir.core` unit (as printed, after the passes) and the facts.
pub fn fingerprint(group: &Group, facts: &Facts, checked: bool) -> u128 {
    let text = crate::print::group(group);
    let facts = format!("{:?} {}", facts, checked);
    hash2(&[stamp().as_bytes(), text.as_bytes(), facts.as_bytes()])
}

/// A function's fingerprint together with those of the functions it calls.
pub fn full_fingerprint(own: u128, calls: &[(u32, Vec<Ty>, u128)]) -> u128 {
    let text = format!("{:?}", calls);
    hash2(&[&own.to_le_bytes(), text.as_bytes()])
}

static INSTALLED: OnceLock<Vec<u8>> = OnceLock::new();

/// The set an executable carries (given once, where the runtime starts).
pub fn install(bytes: Vec<u8>) {
    let _ = INSTALLED.set(bytes);
}

/// The installed set, if there is one and it is for this build of Fogu.
pub fn installed() -> Option<Set> {
    INSTALLED.get().and_then(|b| Set::from_bytes(b))
}

pub fn to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        s.push(char::from_digit((b & 15) as u32, 16).unwrap());
    }
    s
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let t = text.trim().as_bytes();
    if t.len() % 2 != 0 {
        return None;
    }
    t.chunks(2).map(|c| Some(((c[0] as char).to_digit(16)? * 16 + (c[1] as char).to_digit(16)?) as u8)).collect()
}
