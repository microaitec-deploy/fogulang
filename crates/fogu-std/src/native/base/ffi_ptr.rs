//! Pointers, addresses and C struct layouts of `fogu:ffi` (Fogu Native
//! Interoperability, `docs/architecture/fni.md`).
//!
//! ```fogu
//! import ffi from "fogu:ffi"
//!
//! const xs = ffi.new("i32", 4)            // *i32: four zeroed ints
//! xs.write(7)                             // *xs = 7
//! xs.add(1).write(9)                      // xs[1] = 9
//! print(xs.read(), xs.read(1), xs.type)   // 7 9 *i32
//! ffi.free(xs)                            // a later xs.read() is an error, not a crash
//!
//! const Point = ffi.struct([["x", "i32"], ["y", "f64"]])
//! const p = Point.new()
//! Point.write(p, { x: 3, y: 0.5 })
//! print(Point.read(p), Point.size)        // {x: 3, y: 0.5} 16
//! ```
//!
//! A pointer is an address, the type it points to and where the memory came
//! from. Memory Fogu owns (`ffi.alloc`, `ffi.cstring`, `ffi.new`) is known to
//! the pointer: it keeps it alive, every access is checked against its bounds
//! and a freed block is refused. An address that came from C (`ffi.ptr(addr)`,
//! a `*T` result) is as unsafe as in C.

use std::alloc::Layout;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::runtime::fstr::Str;
use crate::runtime::value::Value;

use crate::native::object::{FoguObject, NativeObjectRef};
use crate::native::util::{list, max_args, str_arg};

use super::{read_at, size_of, ty, write_at, Buffer, Callback, Ty};

const WORD: usize = std::mem::size_of::<usize>();

/// What a pointer points to: `*i32` is `{ I32, 1 }`, `**i32` `{ I32, 2 }`,
/// `*void` `{ Void, 1 }`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pointee {
    base: Ty,
    depth: u8,
}

fn ty_name(t: Ty) -> &'static str {
    match t {
        Ty::I8 => "i8",
        Ty::I16 => "i16",
        Ty::I32 => "i32",
        Ty::I64 => "i64",
        Ty::U8 => "u8",
        Ty::U16 => "u16",
        Ty::U32 => "u32",
        Ty::U64 => "u64",
        Ty::Bool => "bool",
        Ty::F32 => "f32",
        Ty::F64 => "f64",
        Ty::Ptr => "ptr",
        Ty::Str => "str",
        Ty::Buffer => "buffer",
        Ty::Void => "void",
    }
}

impl Pointee {
    pub const VOID: Pointee = Pointee { base: Ty::Void, depth: 1 };

    /// A pointer type written `*T` (`*i32`, `**u8`, `*void`, `*`).
    pub fn parse(name: &str) -> Result<Pointee, String> {
        let rest = name.trim_start_matches('*');
        let depth = name.len() - rest.len();
        if depth == 0 || depth > 8 {
            return Err(format!("ffi: '{}' is not a pointer type (write '*i32', '**u8', '*void')", name));
        }
        Pointee::of(rest.trim(), depth as u8)
    }

    /// A pointer to a `name`: `"i32"` → `*i32`, `"*i32"` → `**i32`.
    pub fn to(name: &str) -> Result<Pointee, String> {
        if !name.starts_with('*') {
            return Pointee::of(name, 1);
        }
        let inner = Pointee::parse(name)?;
        if inner.depth >= 8 {
            return Err("ffi: too many levels of pointers".into());
        }
        Ok(Pointee { base: inner.base, depth: inner.depth + 1 })
    }

    fn of(base: &str, depth: u8) -> Result<Pointee, String> {
        let base = if base.is_empty() { Ty::Void } else { ty(base)? };
        match base {
            Ty::Buffer => Err("ffi: a pointer cannot point to a 'buffer' (use '*u8')".into()),
            // a pointer to an untyped pointer is a `**void`
            Ty::Ptr if depth >= 8 => Err("ffi: too many levels of pointers".into()),
            Ty::Ptr => Ok(Pointee { base: Ty::Void, depth: depth + 1 }),
            base => Ok(Pointee { base, depth }),
        }
    }

    pub fn name(self) -> String {
        format!("{}{}", "*".repeat(self.depth as usize), ty_name(self.base))
    }

    /// The size of what it points to; a `*void` advances a byte at a time.
    fn size(self) -> usize {
        if self.depth > 1 {
            WORD
        } else if self.base == Ty::Void {
            1
        } else {
            size_of(self.base)
        }
    }
}

/// Memory of `ffi.new`: freed by `ffi.free`, or when its last pointer goes.
struct Block {
    base: usize,
    layout: Layout,
    freed: Cell<bool>,
}

impl Block {
    fn release(&self) {
        if !self.freed.replace(true) {
            // SAFETY: allocated with this layout in `new_block`, freed once.
            unsafe { std::alloc::dealloc(self.base as *mut u8, self.layout) };
        }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        self.release();
    }
}

/// Where a pointer's memory came from.
#[derive(Clone)]
enum Origin {
    /// An address from C: nothing is known about it.
    Raw,
    /// Inside an `ffi.alloc` / `ffi.cstring` Buffer.
    Buffer(Rc<RefCell<Vec<u8>>>),
    /// Inside an `ffi.new` block.
    Heap(Rc<Block>),
}

pub struct Pointer {
    addr: usize,
    to: Pointee,
    origin: Origin,
}

fn in_bounds(addr: usize, size: usize, base: usize, len: usize) -> bool {
    addr >= base && addr.checked_add(size).is_some_and(|end| end <= base + len)
}

impl Pointer {
    fn value(addr: usize, to: Pointee, origin: Origin) -> Value {
        NativeObjectRef::new(Pointer { addr, to, origin }).to_value()
    }

    /// A pointer result of C: `nil` for NULL.
    pub fn from_c(word: u64, to: Pointee) -> Value {
        if word == 0 { Value::Nil } else { Pointer::value(word as usize, to, Origin::Raw) }
    }

    /// The address, for a call: a freed block is refused, NULL is allowed.
    pub fn word(&self, what: &str, keep: &mut Vec<Rc<RefCell<Vec<u8>>>>) -> Result<u64, String> {
        match &self.origin {
            Origin::Heap(b) if b.freed.get() => return Err(format!("{}: the memory was freed (ffi.free)", what)),
            Origin::Buffer(d) => keep.push(Rc::clone(d)),
            _ => {}
        }
        Ok(self.addr as u64)
    }

    /// The address of `size` bytes at `off`, checked against what is known of the memory.
    pub fn at(&self, off: usize, size: usize, what: &str) -> Result<usize, String> {
        let addr = self.addr.checked_add(off).ok_or_else(|| format!("{}: the address overflows", what))?;
        if self.addr == 0 {
            return Err(format!("{}: NULL pointer", what));
        }
        let outside = |len: usize, base: usize| {
            format!("{}: {} bytes at offset {} are outside the memory of the pointer ({} bytes)", what, size, addr as i128 - base as i128, len)
        };
        match &self.origin {
            Origin::Raw => {}
            Origin::Buffer(d) => {
                let mut d = d.borrow_mut();
                let (base, len) = (d.as_mut_ptr() as usize, d.len());
                if !in_bounds(addr, size, base, len) {
                    return Err(outside(len, base));
                }
            }
            Origin::Heap(b) => {
                if b.freed.get() {
                    return Err(format!("{}: the memory was freed (ffi.free)", what));
                }
                if !in_bounds(addr, size, b.base, b.layout.size()) {
                    return Err(outside(b.layout.size(), b.base));
                }
            }
        }
        Ok(addr)
    }

    fn index(&self, v: Option<&Value>, what: &str) -> Result<usize, String> {
        let i = match v {
            None | Some(Value::Nil) => 0,
            Some(Value::Int(i)) => *i,
            Some(other) => return Err(format!("{}: the index must be an int, got '{}'", what, other.type_name())),
        };
        // a negative index reaches back, as in C; the bounds check decides
        Ok((i.wrapping_mul(self.to.size() as i64)) as usize)
    }

    fn read(&self, off: usize, what: &str) -> Result<Value, String> {
        let to = self.to;
        if to.depth == 1 && to.base == Ty::Void {
            return Err(format!("{}: a *void pointer has no type to read: cast it first (p.cast(\"i32\"))", what));
        }
        let p = self.at_wrapping(off, to.size(), what)? as *const u8;
        // SAFETY: checked against the memory when it is known; else the program's word, as in C.
        unsafe {
            if to.depth > 1 {
                let w = p.cast::<usize>().read_unaligned();
                return Ok(Pointer::from_c(w as u64, Pointee { base: to.base, depth: to.depth - 1 }));
            }
            read_at(p, to.base, what)
        }
    }

    fn write(&self, v: &Value, off: usize, what: &str) -> Result<(), String> {
        let to = self.to;
        if to.depth == 1 && to.base == Ty::Void {
            return Err(format!("{}: a *void pointer has no type to write: cast it first (p.cast(\"i32\"))", what));
        }
        let p = self.at_wrapping(off, to.size(), what)? as *mut u8;
        // SAFETY: as for `read`.
        unsafe {
            if to.depth > 1 || to.base == Ty::Str {
                p.cast::<usize>().write_unaligned(address_of(v, what)?);
                return Ok(());
            }
            write_at(p, to.base, v, what)
        }
    }

    /// `at` for an offset that may be "negative" (wrapped).
    fn at_wrapping(&self, off: usize, size: usize, what: &str) -> Result<usize, String> {
        if self.addr == 0 {
            return Err(format!("{}: NULL pointer", what));
        }
        let moved = Pointer { addr: self.addr.wrapping_add(off), to: self.to, origin: self.origin.clone() };
        moved.at(0, size, what)
    }
}

impl FoguObject for Pointer {
    fn name(&self) -> &str {
        "Pointer"
    }

    fn get(&self, field: &str) -> Option<Value> {
        Some(match field {
            "address" => Value::Int(self.addr as i64),
            "type" => Value::Str(self.to.name().into()),
            "null" => Value::Bool(self.addr == 0),
            // the size of what it points to
            "size" => Value::Int(self.to.size() as i64),
            _ => return None,
        })
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        match method {
            // read(index = 0): the value it points to (the index counts values, not bytes)
            "read" => {
                max_args(args, 1, "read")?;
                self.read(self.index(args.first(), "read")?, "read")
            }
            // write(value, index = 0)
            "write" => {
                max_args(args, 2, "write")?;
                let v = args.first().ok_or("write(value, index = 0) expects a value")?;
                self.write(v, self.index(args.get(1), "write")?, "write")?;
                Ok(Value::Nil)
            }
            // add(n): the pointer n values further (n may be negative)
            "add" => {
                max_args(args, 1, "add")?;
                if !matches!(args.first(), Some(Value::Int(_))) {
                    return Err("add(n) expects an int".into());
                }
                let off = self.index(args.first(), "add")?;
                Ok(Pointer::value(self.addr.wrapping_add(off), self.to, self.origin.clone()))
            }
            // cast(type): the same address, seen as a pointer to `type`
            "cast" => {
                max_args(args, 1, "cast")?;
                let to = Pointee::to(&str_arg(args, 0, "cast")?)?;
                Ok(Pointer::value(self.addr, to, self.origin.clone()))
            }
            // string(len?): the C string there (up to NUL, or len bytes)
            "string" => {
                max_args(args, 1, "string")?;
                if self.addr == 0 {
                    return Ok(Value::Nil);
                }
                let bytes = match args.first() {
                    None | Some(Value::Nil) => self.c_string("string")?,
                    Some(Value::Int(n)) if *n >= 0 => self.slice(*n as usize, "string")?,
                    _ => return Err("string(len?): len must be an int >= 0".into()),
                };
                Ok(Value::Str(String::from_utf8_lossy(&bytes).into_owned().into()))
            }
            // bytes(len): a copy of len bytes, as a buffer
            "bytes" => {
                max_args(args, 1, "bytes")?;
                match args.first() {
                    Some(Value::Int(n)) if (0..=1 << 30).contains(n) => Ok(Value::buffer(self.slice(*n as usize, "bytes")?)),
                    _ => Err("bytes(len): len must be an int between 0 and 1 GB".into()),
                }
            }
            // equals(other): the same address (a pointer, a Buffer, an int or nil)
            "equals" => {
                max_args(args, 1, "equals")?;
                let other = args.first().ok_or("equals(other) expects a pointer")?;
                Ok(Value::Bool(address_of(other, "equals")? == self.addr))
            }
            other => Err(format!("method '{}' does not exist on Pointer (read write add cast string bytes equals)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["read", "write", "add", "cast", "string", "bytes", "equals"]
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Pointer {
    fn slice(&self, n: usize, what: &str) -> Result<Vec<u8>, String> {
        let p = self.at(0, n, what)?;
        // SAFETY: in bounds when the memory is known; else the program's word.
        Ok(unsafe { std::slice::from_raw_parts(p as *const u8, n) }.to_vec())
    }

    /// The bytes up to the first NUL; inside known memory the search stops at its end.
    fn c_string(&self, what: &str) -> Result<Vec<u8>, String> {
        let limit = match &self.origin {
            Origin::Raw => None,
            Origin::Buffer(d) => {
                let mut d = d.borrow_mut();
                Some((d.as_mut_ptr() as usize + d.len()).saturating_sub(self.addr))
            }
            Origin::Heap(b) => Some((b.base + b.layout.size()).saturating_sub(self.addr)),
        };
        let p = self.at(0, 0, what)? as *const u8;
        // SAFETY: bounded by `limit` in known memory; a C string by the program's word otherwise.
        unsafe {
            match limit {
                Some(max) => {
                    let all = std::slice::from_raw_parts(p, max);
                    let end = all.iter().position(|b| *b == 0).ok_or_else(|| format!("{}: no NUL byte before the end of the memory", what))?;
                    Ok(all[..end].to_vec())
                }
                None => Ok(std::ffi::CStr::from_ptr(p.cast()).to_bytes().to_vec()),
            }
        }
    }
}

/// The address a value stands for: a pointer, a Buffer, a callback, an int, `nil` (NULL).
pub fn address_of(v: &Value, what: &str) -> Result<usize, String> {
    match v {
        Value::Int(n) => Ok(*n as usize),
        Value::Nil => Ok(0),
        Value::Object(o) => {
            let inner = o.inner();
            let b = inner.borrow();
            let any = b.as_any();
            if let Some(p) = any.downcast_ref::<Pointer>() {
                Ok(p.addr)
            } else if let Some(buf) = any.downcast_ref::<Buffer>() {
                Ok(buf.data.borrow_mut().as_mut_ptr() as usize)
            } else if let Some(cb) = any.downcast_ref::<Callback>() {
                Ok(cb.addr)
            } else {
                Err(format!("{}: a '{}' has no address (expected a pointer, a Buffer, a callback or an int)", what, b.name()))
            }
        }
        other => Err(format!("{}: a '{}' has no address (expected a pointer, a Buffer, a callback or an int)", what, other.type_name())),
    }
}

/// The address of `size` bytes at `off` of `v`, for `ffi.read` / `ffi.write` /
/// `ffi.string` / `ffi.bytes` and struct access: checked when `v` is a Buffer
/// or a pointer into memory Fogu owns.
pub fn checked(v: Option<&Value>, off: usize, size: usize, what: &str) -> Result<usize, String> {
    match v {
        Some(Value::Int(p)) if *p != 0 => (*p as usize).checked_add(off).ok_or_else(|| format!("{}: the address overflows", what)),
        Some(Value::Int(_)) | Some(Value::Nil) => Err(format!("{}: NULL pointer", what)),
        Some(Value::Object(o)) => {
            let inner = o.inner();
            let b = inner.borrow();
            if let Some(p) = b.as_any().downcast_ref::<Pointer>() {
                p.at(off, size, what)
            } else if let Some(buf) = b.as_any().downcast_ref::<Buffer>() {
                Ok(buf.at(off, size, what)? as usize)
            } else {
                Err(format!("{}: expected a pointer, an address (int) or a Buffer", what))
            }
        }
        _ => Err(format!("{}: expected a pointer, an address (int) or a Buffer", what)),
    }
}

/// ffi.ptr(value, type = "void"): a pointer to `type` at the address of `value`.
pub fn ptr(a: &[Value]) -> Result<Value, String> {
    max_args(a, 2, "ffi.ptr")?;
    let to = match a.get(1) {
        None | Some(Value::Nil) => None,
        Some(Value::Str(s)) => Some(Pointee::to(s)?),
        Some(other) => return Err(format!("ffi.ptr(value, type): the type must be a str, got '{}'", other.type_name())),
    };
    if let Some(Value::Object(o)) = a.first() {
        let inner = o.inner();
        let b = inner.borrow();
        if let Some(p) = b.as_any().downcast_ref::<Pointer>() {
            return Ok(Pointer::value(p.addr, to.unwrap_or(p.to), p.origin.clone()));
        }
        if let Some(buf) = b.as_any().downcast_ref::<Buffer>() {
            let addr = buf.data.borrow_mut().as_mut_ptr() as usize;
            return Ok(Pointer::value(addr, to.unwrap_or(Pointee { base: Ty::U8, depth: 1 }), Origin::Buffer(Rc::clone(&buf.data))));
        }
    }
    let addr = address_of(a.first().unwrap_or(&Value::Nil), "ffi.ptr")?;
    Ok(Pointer::value(addr, to.unwrap_or(Pointee::VOID), Origin::Raw))
}

/// ffi.addr(value): the address of a pointer, a Buffer or a callback, as an int.
pub fn addr(a: &[Value]) -> Result<Value, String> {
    max_args(a, 1, "ffi.addr")?;
    Ok(Value::Int(address_of(a.first().unwrap_or(&Value::Nil), "ffi.addr")? as i64))
}

const MAX_BLOCK: usize = 64 * 1024 * 1024;

fn new_block(size: usize, what: &str) -> Result<Rc<Block>, String> {
    if size == 0 || size > MAX_BLOCK {
        return Err(format!("{}: the size must be between 1 byte and 64 MB, got {}", what, size));
    }
    let layout = Layout::from_size_align(size, 16).map_err(|e| format!("{}: {}", what, e))?;
    // SAFETY: the size is not zero.
    let base = unsafe { std::alloc::alloc_zeroed(layout) } as usize;
    if base == 0 {
        return Err(io_err!("{}: out of memory ({} bytes)", what, size));
    }
    Ok(Rc::new(Block { base, layout, freed: Cell::new(false) }))
}

fn count(v: Option<&Value>, what: &str) -> Result<usize, String> {
    match v {
        None | Some(Value::Nil) => Ok(1),
        Some(Value::Int(n)) if *n >= 1 => Ok(*n as usize),
        _ => Err(format!("{}: the count must be an int >= 1", what)),
    }
}

/// ffi.new(type, count = 1): zeroed memory for `count` values, as a `*type`.
pub fn new(a: &[Value]) -> Result<Value, String> {
    max_args(a, 2, "ffi.new")?;
    let to = Pointee::to(&str_arg(a, 0, "ffi.new")?)?;
    if to == Pointee::VOID {
        return Err("ffi.new: 'void' has no size (ffi.new(\"u8\", bytes) for raw memory)".into());
    }
    let n = count(a.get(1), "ffi.new")?;
    let size = to.size().checked_mul(n).ok_or("ffi.new: the size overflows")?;
    let block = new_block(size, "ffi.new")?;
    Ok(Pointer::value(block.base, to, Origin::Heap(block)))
}

/// ffi.free(pointer): releases memory of `ffi.new` now; every pointer into it is then refused.
pub fn free(a: &[Value]) -> Result<Value, String> {
    max_args(a, 1, "ffi.free")?;
    if let Some(Value::Object(o)) = a.first() {
        let inner = o.inner();
        let b = inner.borrow();
        if let Some(p) = b.as_any().downcast_ref::<Pointer>() {
            return match &p.origin {
                Origin::Heap(block) if block.freed.get() => Err("ffi.free: the memory was already freed".into()),
                Origin::Heap(block) => {
                    block.release();
                    Ok(Value::Nil)
                }
                Origin::Buffer(_) => Err("ffi.free: the memory of a Buffer is freed with the Buffer".into()),
                Origin::Raw => Err("ffi.free: this memory came from C: free it with the function of its library".into()),
            };
        }
    }
    Err("ffi.free(pointer) expects a pointer made by ffi.new".into())
}

// ---------------------------------------------------------------------
// Struct layouts
// ---------------------------------------------------------------------

#[derive(Clone)]
enum FieldTy {
    Scalar(Ty),
    Ptr(Pointee),
    Array(Ty, usize),
    Nested(Rc<StructLayout>),
}

struct Field {
    name: String,
    ty: FieldTy,
    offset: usize,
}

/// A C struct: its fields in order, at the offsets a C compiler gives them.
struct StructLayout {
    fields: Vec<Field>,
    size: usize,
    align: usize,
}

impl FieldTy {
    fn size_align(&self) -> (usize, usize) {
        match self {
            FieldTy::Scalar(t) => (size_of(*t), size_of(*t).clamp(1, 8)),
            FieldTy::Ptr(_) => (WORD, WORD),
            FieldTy::Array(t, n) => (size_of(*t) * n, size_of(*t).clamp(1, 8)),
            FieldTy::Nested(l) => (l.size, l.align),
        }
    }

    fn parse(v: &Value, what: &str) -> Result<FieldTy, String> {
        match v {
            Value::Str(s) if s.starts_with('*') => Ok(FieldTy::Ptr(Pointee::parse(s)?)),
            Value::Str(s) => match ty(s)? {
                Ty::Void | Ty::Buffer => Err(format!("{}: '{}' is not a field type", what, s.as_str())),
                Ty::Ptr => Ok(FieldTy::Ptr(Pointee::VOID)),
                t => Ok(FieldTy::Scalar(t)),
            },
            // [type, n]: n values in a row
            Value::List(l) => {
                let l = l.borrow();
                match l.as_slice() {
                    [Value::Str(s), Value::Int(n)] if (1..=1 << 20).contains(n) => match ty(s)? {
                        Ty::Void | Ty::Buffer | Ty::Str | Ty::Ptr => Err(format!("{}: an array field holds numbers, not '{}'", what, s.as_str())),
                        t => Ok(FieldTy::Array(t, *n as usize)),
                    },
                    _ => Err(format!("{}: an array field is [type, count]", what)),
                }
            }
            Value::Object(o) => {
                let inner = o.inner();
                let b = inner.borrow();
                match b.as_any().downcast_ref::<Struct>() {
                    Some(s) => Ok(FieldTy::Nested(Rc::clone(&s.layout))),
                    None => Err(format!("{}: a field type is a type name, [type, count] or a struct", what)),
                }
            }
            _ => Err(format!("{}: a field type is a type name, [type, count] or a struct", what)),
        }
    }
}

pub struct Struct {
    layout: Rc<StructLayout>,
}

/// ffi.struct([[name, type], ...]): the layout of a C struct.
pub fn new_struct(a: &[Value]) -> Result<Value, String> {
    max_args(a, 1, "ffi.struct")?;
    const USAGE: &str = "ffi.struct(fields) expects a list of [name, type] pairs (a list keeps the order of the fields)";
    let Some(Value::List(items)) = a.first() else {
        return Err(USAGE.into());
    };
    let (mut fields, mut offset, mut align) = (Vec::<Field>::new(), 0usize, 1usize);
    for item in items.borrow().iter() {
        let Value::List(pair) = item else {
            return Err(USAGE.into());
        };
        let pair = pair.borrow();
        let [Value::Str(name), t] = pair.as_slice() else {
            return Err(USAGE.into());
        };
        if fields.iter().any(|f| f.name == name.as_str()) {
            return Err(format!("ffi.struct: field '{}' is declared twice", name.as_str()));
        }
        let ty = FieldTy::parse(t, "ffi.struct")?;
        let (size, a) = ty.size_align();
        offset = offset.next_multiple_of(a);
        fields.push(Field { name: name.to_string(), ty, offset });
        offset = offset.checked_add(size).filter(|s| *s <= MAX_BLOCK).ok_or("ffi.struct: the struct is larger than 64 MB")?;
        align = align.max(a);
    }
    if fields.is_empty() {
        return Err("ffi.struct: a struct needs at least one field".into());
    }
    let layout = StructLayout { fields, size: offset.next_multiple_of(align), align };
    Ok(NativeObjectRef::new(Struct { layout: Rc::new(layout) }).to_value())
}

/// Reads the value of a field at `p`.
///
/// # Safety
/// `p` must point to readable memory holding the field.
unsafe fn read_field(t: &FieldTy, p: *const u8, what: &str) -> Result<Value, String> {
    // SAFETY: see above.
    unsafe {
        Ok(match t {
            FieldTy::Scalar(t) => read_at(p, *t, what)?,
            FieldTy::Ptr(to) => Pointer::from_c(p.cast::<usize>().read_unaligned() as u64, *to),
            FieldTy::Array(t, n) => {
                let mut out = Vec::with_capacity(*n);
                for i in 0..*n {
                    out.push(read_at(p.add(i * size_of(*t)), *t, what)?);
                }
                list(out)
            }
            FieldTy::Nested(l) => read_struct(l, p, what)?,
        })
    }
}

/// # Safety
/// `p` must point to readable memory holding the struct.
unsafe fn read_struct(l: &StructLayout, p: *const u8, what: &str) -> Result<Value, String> {
    let mut m: ahash::AHashMap<Str, Value> = Default::default();
    for f in &l.fields {
        // SAFETY: the field is inside the struct.
        m.insert(Str::from(f.name.as_str()), unsafe { read_field(&f.ty, p.add(f.offset), what)? });
    }
    Ok(Value::Map(Rc::new(RefCell::new(m))))
}

/// # Safety
/// `p` must point to writable memory with room for the field.
unsafe fn write_field(t: &FieldTy, p: *mut u8, v: &Value, what: &str) -> Result<(), String> {
    // SAFETY: see above.
    unsafe {
        match t {
            FieldTy::Scalar(Ty::Str) => p.cast::<usize>().write_unaligned(address_of(v, what)?),
            FieldTy::Scalar(t) => write_at(p, *t, v, what)?,
            FieldTy::Ptr(_) => p.cast::<usize>().write_unaligned(address_of(v, what)?),
            FieldTy::Array(t, n) => {
                let Value::List(items) = v else {
                    return Err(format!("{}: an array field takes a list of {} values, got '{}'", what, n, v.type_name()));
                };
                let items = items.borrow();
                if items.len() > *n {
                    return Err(format!("{}: {} values do not fit in an array of {}", what, items.len(), n));
                }
                for (i, x) in items.iter().enumerate() {
                    write_at(p.add(i * size_of(*t)), *t, x, what)?;
                }
            }
            FieldTy::Nested(l) => write_struct(l, p, v, what)?,
        }
    }
    Ok(())
}

/// Writes the fields `v` (a map) names; the others keep their value.
///
/// # Safety
/// `p` must point to writable memory with room for the struct.
unsafe fn write_struct(l: &StructLayout, p: *mut u8, v: &Value, what: &str) -> Result<(), String> {
    let Value::Map(m) = v else {
        return Err(format!("{}: a struct takes a map of its fields, got '{}'", what, v.type_name()));
    };
    let m = m.borrow();
    // checked first: nothing is written when a name is wrong
    for k in m.keys() {
        if !l.fields.iter().any(|f| f.name == k.as_str()) {
            return Err(format!("{}: the struct has no field '{}' ({})", what, k.as_str(), l.names().join(" ")));
        }
    }
    for f in &l.fields {
        if let Some(x) = m.get(f.name.as_str()) {
            // SAFETY: the field is inside the struct.
            unsafe { write_field(&f.ty, p.add(f.offset), x, &format!("{}: field '{}'", what, f.name))? };
        }
    }
    Ok(())
}

impl StructLayout {
    fn names(&self) -> Vec<String> {
        self.fields.iter().map(|f| f.name.clone()).collect()
    }

    fn field(&self, v: Option<&Value>, what: &str) -> Result<&Field, String> {
        let Some(Value::Str(name)) = v else {
            return Err(format!("{}: the field name must be a str", what));
        };
        self.fields
            .iter()
            .find(|f| f.name == name.as_str())
            .ok_or_else(|| format!("{}: the struct has no field '{}' ({})", what, name.as_str(), self.names().join(" ")))
    }

    /// The byte offset of struct `index` of an array of them.
    fn nth(&self, v: Option<&Value>, what: &str) -> Result<usize, String> {
        match v {
            None | Some(Value::Nil) => Ok(0),
            Some(Value::Int(i)) if *i >= 0 => (*i as usize).checked_mul(self.size).ok_or_else(|| format!("{}: the index overflows", what)),
            _ => Err(format!("{}: the index must be an int >= 0", what)),
        }
    }
}

impl FoguObject for Struct {
    fn name(&self) -> &str {
        "Struct"
    }

    fn get(&self, field: &str) -> Option<Value> {
        Some(match field {
            "size" => Value::Int(self.layout.size as i64),
            "align" => Value::Int(self.layout.align as i64),
            "fields" => crate::native::util::str_list(self.layout.names()),
            _ => return None,
        })
    }

    fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        let l = &self.layout;
        match method {
            // new(count = 1): zeroed memory for count structs (freed with ffi.free, or with its last pointer)
            "new" => {
                max_args(args, 1, "new")?;
                let n = count(args.first(), "new")?;
                let block = new_block(l.size.checked_mul(n).ok_or("new: the size overflows")?, "new")?;
                Ok(Pointer::value(block.base, Pointee::VOID, Origin::Heap(block)))
            }
            // offset(field): where the field starts, in bytes
            "offset" => {
                max_args(args, 1, "offset")?;
                Ok(Value::Int(l.field(args.first(), "offset")?.offset as i64))
            }
            // read(ptr, index = 0): the struct there, as a map
            "read" => {
                max_args(args, 2, "read")?;
                let p = checked(args.first(), l.nth(args.get(1), "read")?, l.size, "read")?;
                // SAFETY: checked against the memory when it is known; else the program's word.
                unsafe { read_struct(l, p as *const u8, "read") }
            }
            // write(ptr, {field: value}, index = 0): the fields the map names
            "write" => {
                max_args(args, 3, "write")?;
                let v = args.get(1).ok_or("write(ptr, fields, index = 0) expects a map")?;
                let p = checked(args.first(), l.nth(args.get(2), "write")?, l.size, "write")?;
                // SAFETY: as for read.
                unsafe { write_struct(l, p as *mut u8, v, "write")? };
                Ok(Value::Nil)
            }
            // get(ptr, field, index = 0) · set(ptr, field, value, index = 0): one field
            "get" => {
                max_args(args, 3, "get")?;
                let f = l.field(args.get(1), "get")?;
                let p = checked(args.first(), l.nth(args.get(2), "get")? + f.offset, f.ty.size_align().0, "get")?;
                // SAFETY: as for read.
                unsafe { read_field(&f.ty, p as *const u8, "get") }
            }
            "set" => {
                max_args(args, 4, "set")?;
                let f = l.field(args.get(1), "set")?;
                let v = args.get(2).ok_or("set(ptr, field, value, index = 0) expects a value")?;
                let p = checked(args.first(), l.nth(args.get(3), "set")? + f.offset, f.ty.size_align().0, "set")?;
                // SAFETY: as for read.
                unsafe { write_field(&f.ty, p as *mut u8, v, &format!("set: field '{}'", f.name))? };
                Ok(Value::Nil)
            }
            // ptr(ptr, field, index = 0): a pointer to the field (out-parameters, nested structs)
            "ptr" => {
                max_args(args, 3, "ptr")?;
                let f = l.field(args.get(1), "ptr")?;
                let off = l.nth(args.get(2), "ptr")? + f.offset;
                checked(args.first(), off, f.ty.size_align().0, "ptr")?;
                let to = match &f.ty {
                    FieldTy::Scalar(Ty::Str) => Pointee { base: Ty::Str, depth: 1 },
                    FieldTy::Scalar(t) | FieldTy::Array(t, _) => Pointee { base: *t, depth: 1 },
                    FieldTy::Ptr(to) if to.depth < 8 => Pointee { base: to.base, depth: to.depth + 1 },
                    FieldTy::Ptr(_) | FieldTy::Nested(_) => Pointee::VOID,
                };
                let base = ptr(&args[..1])?;
                let Value::Object(o) = &base else { unreachable!() };
                let inner = o.inner();
                let b = inner.borrow();
                let p = b.as_any().downcast_ref::<Pointer>().ok_or("ptr: internal error")?;
                Ok(Pointer::value(p.addr.wrapping_add(off), to, p.origin.clone()))
            }
            other => Err(format!("method '{}' does not exist on Struct (new offset read write get set ptr)", other)),
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        vec!["new", "offset", "read", "write", "get", "set", "ptr"]
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_types() {
        assert_eq!(Pointee::parse("*i32").unwrap().name(), "*i32");
        assert_eq!(Pointee::parse("**u8").unwrap().name(), "**u8");
        assert_eq!(Pointee::parse("*").unwrap(), Pointee::VOID);
        assert_eq!(Pointee::to("ptr").unwrap().name(), "**void");
        assert_eq!(Pointee::to("double").unwrap().name(), "*f64");
        assert_eq!(Pointee::to("*u8").unwrap().name(), "**u8");
        assert!(Pointee::parse("i32").is_err());
        assert!(Pointee::parse("*buffer").is_err());
        assert_eq!(Pointee::parse("**i8").unwrap().size(), WORD);
        assert_eq!(Pointee::parse("*i16").unwrap().size(), 2);
    }

    #[test]
    fn bounds() {
        assert!(in_bounds(100, 4, 100, 4));
        assert!(!in_bounds(100, 5, 100, 4));
        assert!(!in_bounds(99, 1, 100, 4));
        assert!(in_bounds(104, 0, 100, 4));
        assert!(!in_bounds(usize::MAX, 2, 100, 4));
    }
}
