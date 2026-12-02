//! `fir.num` → machine code with Cranelift (docs/architecture/fir.md, step 1:
//! the part that turns a unit into code; the runtime's JIT is not changed).
//!
//! A unit becomes one function. Errors go through a context, as in the
//! runtime's JIT: a failing op stores the interpreter's error code and its
//! line, and the function returns; a caller checks the context after a call.

use crate::ir::*;
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, BlockArg, InstBuilder, MemFlagsData, UserFuncName};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use fogu_core::runtime::ops;
use fogu_core::runtime::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;

#[repr(C)]
pub struct Ctx {
    /// the interpreter's error code (`ops::code_message`), 0 = none
    pub err: i64,
    /// the line of the op that failed
    pub line: i64,
    /// where the stack limit is (stored code reads it here: `Native::for_aot`)
    pub limit_at: i64,
}

thread_local! {
    static ARGS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static PRINT: Option<Value> = fogu_core::native::NativeContext::new().globals().into_iter().find(|(n, _)| n == "print").map(|(_, v)| v);
}

// ---------- what compiled code calls: the interpreter's own arithmetic ----------

extern "C" fn h_idiv(ctx: *mut Ctx, a: i64, b: i64) -> i64 {
    ops::int_div(a, b).unwrap_or_else(|c| {
        unsafe { (*ctx).err = c };
        0
    })
}
extern "C" fn h_irem(ctx: *mut Ctx, a: i64, b: i64) -> i64 {
    ops::int_rem(a, b).unwrap_or_else(|c| {
        unsafe { (*ctx).err = c };
        0
    })
}
extern "C" fn h_ipow(ctx: *mut Ctx, a: i64, b: i64) -> i64 {
    ops::int_pow(a, b).unwrap_or_else(|c| {
        unsafe { (*ctx).err = c };
        0
    })
}
extern "C" fn h_fmod(a: f64, b: f64) -> f64 {
    a % b
}
extern "C" fn h_fpow(a: f64, b: f64) -> f64 {
    a.powf(b)
}
extern "C" fn h_arg_i(v: i64) {
    ARGS.with(|a| a.borrow_mut().push(Value::Int(v)));
}
extern "C" fn h_arg_f(v: f64) {
    ARGS.with(|a| a.borrow_mut().push(Value::Float(v)));
}
extern "C" fn h_arg_b(v: i64) {
    ARGS.with(|a| a.borrow_mut().push(Value::Bool(v != 0)));
}
/// A text built by compiled code (a builder of the runtime's JIT, consumed here).
extern "C" fn h_arg_sb(b: i64) {
    let text = fogu_core::runtime::jit::sb_take(b);
    ARGS.with(|a| a.borrow_mut().push(Value::str(&text)));
}

thread_local! {
    static TEXTS: RefCell<std::collections::HashSet<&'static str>> = RefCell::new(std::collections::HashSet::new());
}

/// A literal of a compiled unit, kept for the life of the program (compiled
/// code holds its address), once per distinct text.
fn intern(s: &str) -> &'static str {
    TEXTS.with(|t| {
        let mut t = t.borrow_mut();
        match t.get(s) {
            Some(x) => x,
            None => {
                let x: &'static str = Box::leak(s.to_string().into_boxed_str());
                t.insert(x);
                x
            }
        }
    })
}
/// `print` of the collected arguments: the native itself, so the text is the interpreter's.
extern "C" fn h_print() {
    let args = ARGS.with(|a| std::mem::take(&mut *a.borrow_mut()));
    PRINT.with(|p| {
        if let Some(Value::NativeFn(f)) = p {
            let _ = (f.func)(&args);
        }
    });
}

const HELPERS: &[(&str, &[ir::Type], Option<ir::Type>)] = &[
    ("h_idiv", &[types::I64, types::I64, types::I64], Some(types::I64)),
    ("h_irem", &[types::I64, types::I64, types::I64], Some(types::I64)),
    ("h_ipow", &[types::I64, types::I64, types::I64], Some(types::I64)),
    ("h_fmod", &[types::F64, types::F64], Some(types::F64)),
    ("h_fpow", &[types::F64, types::F64], Some(types::F64)),
    ("h_arg_i", &[types::I64], None),
    ("h_arg_f", &[types::F64], None),
    ("h_arg_b", &[types::I64], None),
    ("h_arg_sb", &[types::I64], None),
    ("h_print", &[], None),
];

fn helper_addr(name: &str) -> *const u8 {
    match name {
        "h_idiv" => h_idiv as *const u8,
        "h_irem" => h_irem as *const u8,
        "h_ipow" => h_ipow as *const u8,
        "h_fmod" => h_fmod as *const u8,
        "h_fpow" => h_fpow as *const u8,
        "h_arg_i" => h_arg_i as *const u8,
        "h_arg_f" => h_arg_f as *const u8,
        "h_arg_b" => h_arg_b as *const u8,
        "h_arg_sb" => h_arg_sb as *const u8,
        _ => h_print as *const u8,
    }
}

/// A function of the runtime as an import of the module, declared when it is
/// first needed.
fn import(module: &mut JITModule, helpers: &mut HashMap<&'static str, FuncId>, sigs: &HashMap<&'static str, (Vec<ir::Type>, Option<ir::Type>)>, name: &'static str) -> FuncId {
    if let Some(id) = helpers.get(name) {
        return *id;
    }
    let (params, ret) = &sigs[name];
    let mut sig = module.make_signature();
    for p in params {
        sig.params.push(AbiParam::new(*p));
    }
    if let Some(r) = ret {
        sig.returns.push(AbiParam::new(*r));
    }
    let id = module.declare_function(name, Linkage::Import, &sig).expect("a helper of the runtime declared twice with another shape");
    helpers.insert(name, id);
    id
}

/// The relocations stored code may carry, as numbers of the stored form.
fn reloc_code(r: cranelift_codegen::binemit::Reloc) -> Option<u8> {
    use cranelift_codegen::binemit::Reloc::*;
    Some(match r {
        Abs4 => 1,
        Abs8 => 2,
        X86PCRel4 => 3,
        X86CallPCRel4 => 4,
        X86CallPLTRel4 => 5,
        Arm64Call => 6,
        _ => return None,
    })
}

fn reloc_of(code: u8) -> Option<cranelift_codegen::binemit::Reloc> {
    use cranelift_codegen::binemit::Reloc::*;
    Some(match code {
        1 => Abs4,
        2 => Abs8,
        3 => X86PCRel4,
        4 => X86CallPCRel4,
        5 => X86CallPLTRel4,
        6 => Arm64Call,
        _ => return None,
    })
}

/// The int a value is, when an `i.const` defines it.
fn const_int(u: &Unit, v: ValueId) -> Option<i64> {
    let info = &u.values[v as usize];
    if info.origin != Origin::Result {
        return None;
    }
    let op = &u.ops[info.producer as usize];
    match (op.kind(), u.consts.get(op.a as usize)) {
        (Kind::Num(Num::IConst), Some(Const::Int(n))) => Some(*n),
        _ => None,
    }
}

fn clif(t: Ty) -> ir::Type {
    match t {
        Ty::Float => types::F64,
        Ty::Bool => types::I8,
        _ => types::I64,
    }
}

/// A compiled unit.
pub struct Code {
    /// the entry `(ctx, args*, out*)`
    pub addr: usize,
    params: Vec<Ty>,
    results: Vec<Ty>,
    limit: std::rc::Rc<std::sync::atomic::AtomicI64>,
}

impl Code {
    /// Runs the unit: its results, or the interpreter's error message and the line.
    pub fn call(&self, args: &[Value]) -> Result<Vec<Value>, (String, u32)> {
        let bits: Vec<i64> = args
            .iter()
            .map(|v| match v {
                Value::Int(n) => *n,
                Value::Float(x) => x.to_bits() as i64,
                Value::Bool(b) => *b as i64,
                _ => 0,
            })
            .collect();
        let mut out = vec![0i64; self.results.len().max(1)];
        let mut ctx = Ctx { err: 0, line: 0, limit_at: std::rc::Rc::as_ptr(&self.limit) as i64 };
        // (the outermost call sets the limit; a call made while compiled code runs keeps it)
        let here = &ctx as *const Ctx as i64;
        let outer = self.limit.load(std::sync::atomic::Ordering::Relaxed) == 0;
        if outer {
            self.limit.store(here - STACK_BUDGET, std::sync::atomic::Ordering::Relaxed);
        }
        let _reset = Reset(outer.then(|| self.limit.clone()));
        let f: extern "C" fn(*mut Ctx, *const i64, *mut i64) = unsafe { std::mem::transmute(self.addr) };
        f(&mut ctx, bits.as_ptr(), out.as_mut_ptr());
        if ctx.err != 0 {
            return Err((ops::code_message(ctx.err).to_string(), ctx.line as u32));
        }
        debug_assert_eq!(args.len(), self.params.len());
        Ok(self
            .results
            .iter()
            .zip(&out)
            .map(|(t, b)| match t {
                Ty::Int => Value::Int(*b),
                Ty::Float => Value::Float(f64::from_bits(*b as u64)),
                Ty::Bool => Value::Bool(*b != 0),
                _ => Value::Nil,
            })
            .collect())
    }
}

struct Reset(Option<std::rc::Rc<std::sync::atomic::AtomicI64>>);

impl Drop for Reset {
    fn drop(&mut self) {
        if let Some(l) = &self.0 {
            l.store(0, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

pub struct Native {
    module: JITModule,
    helpers: HashMap<&'static str, FuncId>,
    helper_sigs: HashMap<&'static str, (Vec<ir::Type>, Option<ir::Type>)>,
    count: usize,
    /// the lowest address the stack pointer may reach (read by compiled code, as
    /// the runtime's JIT reads its own): set before each call from Rust
    limit: std::rc::Rc<std::sync::atomic::AtomicI64>,
    /// where compiled code reads the stack limit, and where it writes the line of an error
    limit_addr: i64,
    line_off: i32,
    /// the code is to be stored (`fogu build --build`): it carries no address of
    /// this process — the stack limit is read through the context, and what
    /// would need such an address is not compiled
    aot: bool,
    /// the stored form of each function compiled so, by its id in the module
    blobs: HashMap<u32, crate::aot::Blob>,
    /// the bodies small enough to be put where they are called (the runtime's own rule and table)
    bodies: fogu_core::runtime::jit::Bodies,
    /// the functions compiled so far that others may call: body, parameters, result
    specs: Vec<(FuncId, Vec<Ty>, Ty)>,
}

/// How much stack a call from Rust lets compiled code use.
const STACK_BUDGET: i64 = 4 << 20;

impl Native {
    /// The same settings as the runtime's JIT (`jit.rs`, `Inner::new`).
    /// A generator whose code runs inside the runtime's JIT: the stack limit
    /// and the layout of the context are the runtime's.
    pub fn for_runtime(limit_addr: usize, line_offset: i32) -> Result<Self, String> {
        let mut n = Self::new()?;
        n.limit_addr = limit_addr as i64;
        n.line_off = line_offset;
        Ok(n)
    }

    /// A generator whose code is stored and loaded later, in another process
    /// (`fogu build --build`); the layout of the context is the runtime's.
    pub fn for_aot(line_offset: i32) -> Result<Self, String> {
        let mut n = Self::new()?;
        n.line_off = line_offset;
        n.aot = true;
        Ok(n)
    }

    pub fn new() -> Result<Self, String> {
        let mut flags = settings::builder();
        for (k, v) in [("use_colocated_libcalls", "false"), ("is_pic", "false"), ("opt_level", "speed"), ("unwind_info", "false")] {
            flags.set(k, v).map_err(|e| e.to_string())?;
        }
        if !cfg!(debug_assertions) {
            flags.set("enable_verifier", "false").map_err(|e| e.to_string())?;
        }
        let mut isa_builder = cranelift_native::builder().map_err(|e| e.to_string())?;
        #[cfg(target_arch = "x86_64")]
        for f in ["has_avx", "has_avx2", "has_fma", "has_avx512f", "has_avx512vl", "has_avx512dq", "has_avx512bitalg", "has_avx512vbmi"] {
            let _ = isa_builder.set(f, "false");
        }
        let isa = isa_builder.finish(settings::Flags::new(flags)).map_err(|e| e.to_string())?;
        let mut jb = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        for (name, _, _) in HELPERS {
            jb.symbol(*name, helper_addr(name));
        }
        // the runtime's own helpers (lists, maps, texts): the very same functions
        let theirs = fogu_core::runtime::jit::helper_table();
        for (name, addr, _, _) in &theirs {
            jb.symbol(*name, *addr as *const u8);
        }
        let math = fogu_core::runtime::jit::math_symbols();
        for (name, addr, _) in &math {
            jb.symbol(name.as_str(), *addr as *const u8);
        }
        let module = JITModule::new(jb);
        // (a helper is declared in the module when a unit first calls it: most
        // programs use a few of the seventy)
        let mut helper_sigs: HashMap<&'static str, (Vec<ir::Type>, Option<ir::Type>)> = HashMap::new();
        for (name, _, params, ret) in theirs {
            helper_sigs.insert(name, (params, ret));
        }
        for (name, params, ret) in HELPERS {
            helper_sigs.insert(*name, (params.to_vec(), *ret));
        }
        // the float functions of `math`, by the names stored code uses for them
        for (name, _, n) in math {
            helper_sigs.insert(intern(&name), (vec![types::F64; n], Some(types::F64)));
        }
        let helpers = HashMap::new();
        let limit = std::rc::Rc::new(std::sync::atomic::AtomicI64::new(0));
        let limit_addr = std::rc::Rc::as_ptr(&limit) as i64;
        Ok(Native { module, helpers, helper_sigs, count: 0, limit, limit_addr, line_off: 8, aot: false, blobs: HashMap::new(), bodies: Default::default(), specs: Vec::new() })
    }

    /// A loop for the runtime's JIT: one function `(ctx, slots*) -> i64` that
    /// reads its parameters from the slots and writes the slots it assigns
    /// before it returns. It returns 0 when the loop ended, or when an op failed
    /// for good: then the slots are the op's frame state and the context holds
    /// the error and its line ("stop"). It returns 1, with the slots as they
    /// were when the current iteration began and `resume` set, when a
    /// speculation failed or an op without a frame state did ("restart").
    /// `out_index`: the slot of each live-out; `counter`: a `for` loop.
    pub fn compile_runtime_loop(&mut self, u: &Unit, out_index: &[u32], counter: bool, resume_off: i32, deopt_off: i32) -> Result<usize, String> {
        if u.dialect != Dialect::Num || u.kind != UnitKind::Loop {
            return Err("only a fir.num loop unit".into());
        }
        let t = u.terminator(0);
        if t.kind() != Kind::Cf(Cf::Br) {
            return Err("the loop does not start with its header".into());
        }
        let header = u.op_succs(t)[0].block;
        if u.args_of(header).len() != out_index.len() + usize::from(counter) {
            return Err("the header does not carry the loop's variables".into());
        }
        // an op that restarts must be inside the loop: its exit reads the header's arguments
        let dom = u.dominators();
        for (bi, b) in u.blocks.iter().enumerate() {
            for oi in b.first..b.end {
                let fallible = crate::runtime::may_leave(u.ops[oi as usize].kind()) && !u.stops(oi);
                if fallible && !dom[bi][header as usize] {
                    return Err("an op that may fail outside the loop".into());
                }
            }
        }
        self.count += 1;
        let mut sig = self.module.make_signature();
        sig.params.push(AbiParam::new(types::I64));
        sig.params.push(AbiParam::new(types::I64));
        sig.returns.push(AbiParam::new(types::I64));
        let id = self.module.declare_function(&format!("fir_loop_{}", self.count), Linkage::Local, &sig).map_err(|e| e.to_string())?;
        let mut ctx = self.module.make_context();
        ctx.func.signature = sig;
        ctx.func.name = UserFuncName::user(0, id.as_u32());
        let mut fbc = FunctionBuilderContext::new();
        {
            let b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let rt = RtLoop { out_index: out_index.to_vec(), counter, resume_off, deopt_off, header, slots: None, deopt: None, stop: HashMap::new() };
            Gen { u, b, module: &mut self.module, helpers: &mut self.helpers, helper_sigs: &self.helper_sigs, aot: self.aot, specs: &self.specs, me: id, vals: vec![None; u.values.len()], blocks: Vec::new(), ranges: crate::ranges::analyze(u), limit_addr: self.limit_addr, line_off: self.line_off, rt: Some(rt), ctx_ptr: None, out_ptr: None, traps: HashMap::new(), fail: None, prop: None }.unit()?;
        }
        let t0 = std::time::Instant::now();
        // the small functions the loop calls are put where they are called
        fogu_core::runtime::jit::inline_into(&mut ctx, &mut self.bodies, None)?;
        fogu_core::runtime::jit::order_branches(&mut ctx.func);
        let t1 = t0.elapsed();
        self.module.define_function(id, &mut ctx).map_err(|e| format!("{:?}", e))?;
        let t2 = t0.elapsed();
        self.module.clear_context(&mut ctx);
        self.module.finalize_definitions().map_err(|e| format!("{:?}", e))?;
        if std::env::var_os("FOGU_FIR_TIMES").is_some() {
            eprintln!("[fir] code: inline+order {:?}, cranelift {:?}, finalize {:?} ({} insts)", t1, t2 - t1, t0.elapsed() - t2, ctx.func.dfg.num_insts());
        }
        Ok(self.module.get_finalized_function(id) as usize)
    }

    pub fn compile(&mut self, u: &Unit) -> Result<Code, String> {
        let body = self.body(u)?;
        let params: Vec<Ty> = u.params.iter().map(|p| u.values[*p as usize].ty).collect();
        let addr = self.thunk(body, &params, &u.results, u.kind == UnitKind::Loop)?;
        Ok(Code { addr, params, results: u.results.clone(), limit: self.limit.clone() })
    }

    /// A function other units call: its body, and the name its callers use for it
    /// (`Side::Fn::spec`). Nothing is finalized until an entry is asked for.
    pub fn add_callee(&mut self, u: &Unit) -> Result<u32, String> {
        if u.kind != UnitKind::Function {
            return Err("only a function is called".into());
        }
        if u.dialect != Dialect::Num {
            return Err("only fir.num units are compiled".into());
        }
        let params: Vec<Ty> = u.params.iter().map(|p| u.values[*p as usize].ty).collect();
        let spec = self.declare(&params, u.results[0])?;
        self.define(spec, u)?;
        Ok(spec)
    }

    /// A function compiled with [`Native::add_callee`] or loaded with
    /// [`Native::load`], to call from Rust (the harness and the tests).
    pub fn code(&mut self, spec: u32) -> Result<Code, String> {
        let (_, params, ret) = self.specs.get(spec as usize).cloned().ok_or("no such function")?;
        Ok(Code { addr: self.entry(spec)?, params, results: vec![ret], limit: self.limit.clone() })
    }

    /// The entry `(ctx, args*, out*)` of a function compiled with [`Native::add_callee`].
    pub fn entry(&mut self, spec: u32) -> Result<usize, String> {
        let (body, params, ret) = self.specs.get(spec as usize).cloned().ok_or("no such function")?;
        self.thunk(body, &params, &[ret], false)
    }

    /// The body of a unit: `(ctx, [out,] params…) -> [result]`, defined in the module.
    fn body(&mut self, u: &Unit) -> Result<FuncId, String> {
        if u.dialect != Dialect::Num {
            return Err("only fir.num units are compiled".into());
        }
        let is_loop = u.kind == UnitKind::Loop;
        let params: Vec<Ty> = u.params.iter().map(|p| u.values[*p as usize].ty).collect();
        let body = self.declare_body(&params, (!is_loop).then(|| u.results[0]), is_loop)?;
        self.define_body(body, u)?;
        Ok(body)
    }

    /// The name and shape of a body: `(ctx, [out,] params…) -> [result]`.
    fn declare_body(&mut self, params: &[Ty], ret: Option<Ty>, is_loop: bool) -> Result<FuncId, String> {
        self.count += 1;
        let mut sig = self.module.make_signature();
        sig.params.push(AbiParam::new(types::I64));
        if is_loop {
            sig.params.push(AbiParam::new(types::I64));
        }
        for t in params {
            sig.params.push(AbiParam::new(clif(*t)));
        }
        if let Some(r) = ret {
            sig.returns.push(AbiParam::new(clif(r)));
        }
        self.module.declare_function(&format!("fir_{}", self.count), Linkage::Local, &sig).map_err(|e| e.to_string())
    }

    /// The code of a declared body, from its unit.
    fn define_body(&mut self, body: FuncId, u: &Unit) -> Result<(), String> {
        let sig = self.module.declarations().get_function_decl(body).signature.clone();
        let mut ctx = self.module.make_context();
        ctx.func.signature = sig;
        ctx.func.name = UserFuncName::user(0, body.as_u32());
        let mut fbc = FunctionBuilderContext::new();
        {
            let b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            Gen { u, b, module: &mut self.module, helpers: &mut self.helpers, helper_sigs: &self.helper_sigs, aot: self.aot, specs: &self.specs, me: body, vals: vec![None; u.values.len()], blocks: Vec::new(), ranges: crate::ranges::analyze(u), limit_addr: self.limit_addr, line_off: self.line_off, rt: None, ctx_ptr: None, out_ptr: None, traps: HashMap::new(), fail: None, prop: None }.unit()?;
        }
        // a small function is put where it is called — in itself, and in its callers (the runtime's own rule)
        fogu_core::runtime::jit::inline_into(&mut ctx, &mut self.bodies, Some(body.as_u32()))?;
        // a branch that can leave a loop leaves through its first target (the runtime's own pass)
        fogu_core::runtime::jit::order_branches(&mut ctx.func);
        if self.aot {
            self.define_stored(body, &mut ctx)?;
        } else {
            self.module.define_function(body, &mut ctx).map_err(|e| format!("{:?}", e))?;
        }
        self.module.clear_context(&mut ctx);
        Ok(())
    }

    /// The function compiled to bytes and relocations, which are kept
    /// ([`Native::export`]) and also become its code here, the way stored code
    /// is loaded.
    fn define_stored(&mut self, id: FuncId, ctx: &mut cranelift_codegen::Context) -> Result<(), String> {
        use crate::aot::{Blob, BlobReloc, BlobTarget};
        use cranelift_module::{ModuleReloc, ModuleRelocTarget};
        let (params, ret) = match self.specs.iter().find(|s| s.0 == id) {
            Some((_, p, r)) => (p.clone(), *r),
            None => return Err("a function stored without its types".into()),
        };
        let mut blob = Blob { params, ret, align: 16, code: Vec::new(), relocs: Vec::new() };
        let mut relocs = Vec::new();
        {
            ctx.compile(self.module.isa(), &mut cranelift_codegen::control::ControlPlane::default()).map_err(|e| format!("{:?}", e.inner))?;
            let code = ctx.compiled_code().ok_or("no code")?;
            blob.code = code.code_buffer().to_vec();
            for r in code.buffer.relocs() {
                relocs.push(ModuleReloc::from_mach_reloc(r, &ctx.func, id));
            }
        }
        for r in &relocs {
            let Some(kind) = reloc_code(r.kind) else { return Err(format!("a relocation ({}) stored code does not carry", r.kind)) };
            let target = match &r.name {
                ModuleRelocTarget::User { namespace: 0, index } => {
                    let decl = self.module.declarations().get_function_decl(FuncId::from_u32(*index));
                    match (&decl.linkage, &decl.name) {
                        (Linkage::Import, Some(name)) => BlobTarget::Import(name.clone()),
                        // (the id in this module: `export` gives each its place in the set)
                        _ => BlobTarget::Blob(*index),
                    }
                }
                ModuleRelocTarget::FunctionOffset(_, off) => BlobTarget::Own(*off),
                other => return Err(format!("a reference ({:?}) stored code does not carry", other)),
            };
            blob.relocs.push(BlobReloc { offset: r.offset, kind, addend: r.addend, target });
        }
        self.module.define_function_bytes(id, blob.align as u64, &blob.code, &relocs).map_err(|e| format!("{:?}", e))?;
        self.blobs.insert(id.as_u32(), blob);
        Ok(())
    }

    /// The stored form of everything compiled so far, and where each function
    /// others call ([`Native::add_callee`]) is in it.
    pub fn export(&self) -> (Vec<crate::aot::Blob>, Vec<Option<u32>>) {
        use crate::aot::BlobTarget;
        let mut ids: Vec<u32> = self.blobs.keys().copied().collect();
        ids.sort_unstable();
        let place = |id: u32| ids.binary_search(&id).ok().map(|i| i as u32);
        let mut out = Vec::new();
        for id in &ids {
            let mut b = self.blobs[id].clone();
            for r in &mut b.relocs {
                if let BlobTarget::Blob(i) = &mut r.target {
                    *i = place(*i).expect("stored code that calls a function that was not stored");
                }
            }
            out.push(b);
        }
        (out, self.specs.iter().map(|s| place(s.0.as_u32())).collect())
    }

    /// Stored code as code of this module: blob `idx` of the set and the blobs
    /// it calls, each declared, then each given its bytes with the addresses of
    /// this process filled in by the module. `loaded`: the name ([`Native::add_callee`])
    /// of each blob already here.
    pub fn load(&mut self, set: &crate::aot::Set, idx: u32, loaded: &mut Vec<Option<u32>>) -> Result<u32, String> {
        use crate::aot::BlobTarget;
        use cranelift_module::{ModuleReloc, ModuleRelocTarget};
        loaded.resize(set.blobs.len(), None);
        // what is needed and not here yet
        let (mut need, mut stack) = (Vec::new(), vec![idx]);
        while let Some(i) = stack.pop() {
            if loaded[i as usize].is_some() || need.contains(&i) {
                continue;
            }
            need.push(i);
            for r in &set.blobs[i as usize].relocs {
                if let BlobTarget::Blob(j) = r.target {
                    stack.push(j);
                }
            }
        }
        for i in &need {
            let b = &set.blobs[*i as usize];
            loaded[*i as usize] = Some(self.declare(&b.params, b.ret)?);
        }
        for i in &need {
            let b = &set.blobs[*i as usize];
            let me = self.specs[loaded[*i as usize].unwrap() as usize].0;
            let mut relocs = Vec::with_capacity(b.relocs.len());
            for r in &b.relocs {
                let Some(kind) = reloc_of(r.kind) else { return Err("stored code with a relocation this build does not know".into()) };
                let name = match &r.target {
                    BlobTarget::Import(name) => {
                        let Some((key, _)) = self.helper_sigs.get_key_value(name.as_str()) else { return Err(format!("stored code that calls '{}', which this runtime does not have", name)) };
                        let id = import(&mut self.module, &mut self.helpers, &self.helper_sigs, key);
                        ModuleRelocTarget::user(0, id.as_u32())
                    }
                    BlobTarget::Blob(j) => ModuleRelocTarget::user(0, self.specs[loaded[*j as usize].unwrap() as usize].0.as_u32()),
                    BlobTarget::Own(off) => ModuleRelocTarget::FunctionOffset(me, *off),
                };
                relocs.push(ModuleReloc { offset: r.offset, kind, name, addend: r.addend });
            }
            self.module.define_function_bytes(me, b.align as u64, &b.code, &relocs).map_err(|e| format!("{:?}", e))?;
        }
        Ok(loaded[idx as usize].unwrap())
    }

    /// A function others will call, named before its code exists: the
    /// functions of a cycle of calls call each other's names
    /// ([`Native::define`] gives each its code).
    pub fn declare(&mut self, params: &[Ty], ret: Ty) -> Result<u32, String> {
        let body = self.declare_body(params, Some(ret), false)?;
        self.specs.push((body, params.to_vec(), ret));
        Ok(self.specs.len() as u32 - 1)
    }

    pub fn define(&mut self, spec: u32, u: &Unit) -> Result<(), String> {
        if u.dialect != Dialect::Num || u.kind != UnitKind::Function {
            return Err("only a fir.num function is called".into());
        }
        let (body, params, ret) = self.specs.get(spec as usize).cloned().ok_or("no such function")?;
        let got: Vec<Ty> = u.params.iter().map(|p| u.values[*p as usize].ty).collect();
        if got != params || u.results.first() != Some(&ret) {
            return Err("a function that is not what its callers were compiled for".into());
        }
        self.define_body(body, u)
    }

    /// The entry `(ctx, args*, out*)`: loads the arguments, calls the body, stores the result.
    fn thunk(&mut self, body: FuncId, params: &[Ty], results: &[Ty], is_loop: bool) -> Result<usize, String> {
        self.count += 1;
        let mut ctx = self.module.make_context();
        let mut fbc = FunctionBuilderContext::new();
        // the entry: (ctx, args*, out*) — loads the arguments, calls the body, stores the result
        let mut tsig = self.module.make_signature();
        for _ in 0..3 {
            tsig.params.push(AbiParam::new(types::I64));
        }
        let thunk = self.module.declare_function(&format!("fir_entry_{}", self.count), Linkage::Local, &tsig).map_err(|e| e.to_string())?;
        ctx.func.signature = tsig;
        ctx.func.name = UserFuncName::user(0, thunk.as_u32());
        {
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = b.create_block();
            b.append_block_params_for_function_params(entry);
            b.switch_to_block(entry);
            let ps = b.block_params(entry).to_vec();
            let mut args = vec![ps[0]];
            if is_loop {
                args.push(ps[2]);
            }
            for (i, t) in params.iter().enumerate() {
                let off = (8 * i) as i32;
                args.push(match t {
                    Ty::Float => b.ins().load(types::F64, MemFlagsData::trusted(), ps[1], off),
                    Ty::Bool => {
                        let w = b.ins().load(types::I64, MemFlagsData::trusted(), ps[1], off);
                        b.ins().ireduce(types::I8, w)
                    }
                    _ => b.ins().load(types::I64, MemFlagsData::trusted(), ps[1], off),
                });
            }
            let fr = self.module.declare_func_in_func(body, b.func);
            let inst = b.ins().call(fr, &args);
            if !is_loop {
                let r = b.inst_results(inst)[0];
                let r = if results[0] == Ty::Bool { b.ins().uextend(types::I64, r) } else { r };
                b.ins().store(MemFlagsData::trusted(), r, ps[2], 0);
            }
            b.ins().return_(&[]);
            b.seal_all_blocks();
            let cfg = self.module.target_config();
            b.finalize(cfg);
        }
        self.module.define_function(thunk, &mut ctx).map_err(|e| format!("{:?}", e))?;
        self.module.clear_context(&mut ctx);
        self.module.finalize_definitions().map_err(|e| format!("{:?}", e))?;
        Ok(self.module.get_finalized_function(thunk) as usize)
    }
}

/// How a loop talks to the runtime's JIT: its slots, and what it does when an op fails.
struct RtLoop {
    /// the slot of each live-out variable
    out_index: Vec<u32>,
    /// the header's first argument is the counter of a `for`
    counter: bool,
    /// where the context keeps the iteration the interpreter resumes at, and
    /// the flag a helper sets when what it read is not what the loop assumed
    resume_off: i32,
    deopt_off: i32,
    header: u32,
    slots: Option<ir::Value>,
    deopt: Option<ir::Block>,
    /// the "stop" exits, by the error each stores (-1: the one a helper stored its error for)
    stop: HashMap<i64, ir::Block>,
}

struct Gen<'a> {
    u: &'a Unit,
    b: FunctionBuilder<'a>,
    module: &'a mut JITModule,
    helpers: &'a mut HashMap<&'static str, FuncId>,
    helper_sigs: &'a HashMap<&'static str, (Vec<ir::Type>, Option<ir::Type>)>,
    /// see [`Native::aot`]
    aot: bool,
    /// the functions this unit may call (`Side::Fn::spec`)
    specs: &'a [(FuncId, Vec<Ty>, Ty)],
    me: FuncId,
    vals: Vec<Option<ir::Value>>,
    blocks: Vec<ir::Block>,
    ctx_ptr: Option<ir::Value>,
    out_ptr: Option<ir::Value>,
    ranges: crate::ranges::Ranges,
    limit_addr: i64,
    line_off: i32,
    /// a loop compiled for the runtime's JIT (`Native::compile_runtime_loop`)
    rt: Option<RtLoop>,
    /// cold exits: an error by its code (an overflow, a negative shift), a failed helper, an error of a callee
    traps: HashMap<i64, ir::Block>,
    fail: Option<ir::Block>,
    prop: Option<ir::Block>,
}

impl Gen<'_> {
    fn v(&self, v: ValueId) -> ir::Value {
        self.vals[v as usize].expect("a value used before its definition was compiled")
    }

    fn zero_return(&mut self) {
        if self.u.kind == UnitKind::Loop {
            self.b.ins().return_(&[]);
            return;
        }
        let z = match self.u.results[0] {
            Ty::Float => self.b.ins().f64const(0.0),
            Ty::Bool => self.b.ins().iconst(types::I8, 0),
            _ => self.b.ins().iconst(types::I64, 0),
        };
        self.b.ins().return_(&[z]);
    }

    /// A cold block that leaves the function with an error: `code` stored if
    /// given (else the helper or the callee stored it), the line if `with_line`.
    fn exit_block(&mut self, code: Option<i64>, with_line: bool) -> ir::Block {
        let cur = self.b.current_block().unwrap();
        let blk = self.b.create_block();
        self.b.set_cold_block(blk);
        if with_line {
            self.b.append_block_param(blk, types::I64);
        }
        self.b.switch_to_block(blk);
        let ctx = self.ctx_ptr.unwrap();
        if let Some(c) = code {
            let c = self.b.ins().iconst(types::I64, c);
            self.b.ins().store(MemFlagsData::trusted(), c, ctx, 0);
        }
        if with_line {
            let line = self.b.block_params(blk)[0];
            self.b.ins().store(MemFlagsData::trusted(), line, ctx, self.line_off);
        }
        self.zero_return();
        self.b.switch_to_block(cur);
        blk
    }

    fn line_arg(&mut self, line: u32) -> BlockArg {
        // (0: no line recorded — the one the runtime is on stands)
        let line = if line == LINE_OUTER { 0 } else { line };
        BlockArg::Value(self.b.ins().iconst(types::I64, line as i64))
    }

    /// A runtime loop does not report an error itself: it gives the iteration
    /// back to the interpreter, as it was when it began (the header's
    /// arguments), and the interpreter redoes it and reports what it finds.
    fn deopt_block(&mut self) -> ir::Block {
        if let Some(b) = self.rt.as_ref().and_then(|r| r.deopt) {
            return b;
        }
        let cur = self.b.current_block().unwrap();
        let blk = self.b.create_block();
        self.b.set_cold_block(blk);
        self.b.switch_to_block(blk);
        let (header, counter, resume_off, slots) = {
            let r = self.rt.as_ref().unwrap();
            (r.header, r.counter, r.resume_off, r.slots.unwrap())
        };
        let ctx = self.ctx_ptr.unwrap();
        let args = self.u.args_of(header).to_vec();
        let first = usize::from(counter);
        for (k, a) in args[first..].iter().enumerate() {
            let x = self.v(*a);
            let x = if self.u.values[*a as usize].ty == Ty::Bool { self.b.ins().uextend(types::I64, x) } else { x };
            let at = self.rt.as_ref().unwrap().out_index[k] as i32;
            self.b.ins().store(MemFlagsData::trusted(), x, slots, 8 * at);
        }
        let resume = if counter { self.v(args[0]) } else { self.b.ins().iconst(types::I64, 0) };
        self.b.ins().store(MemFlagsData::trusted(), resume, ctx, resume_off);
        // (a helper may have stored its error: the interpreter will find it itself)
        let zero = self.b.ins().iconst(types::I64, 0);
        self.b.ins().store(MemFlagsData::trusted(), zero, ctx, 0);
        let one = self.b.ins().iconst(types::I64, 1);
        self.b.ins().return_(&[one]);
        self.b.switch_to_block(cur);
        self.rt.as_mut().unwrap().deopt = Some(blk);
        blk
    }

    /// A runtime loop stops at an op that failed for good: the loop's
    /// variables as they are at the op (its frame state, the block's
    /// parameters after the line) go to their slots, the error and its line to
    /// the context, and the error is the result of the loop.
    fn stop_block(&mut self, code: Option<i64>) -> ir::Block {
        let which = code.unwrap_or(-1);
        if let Some(b) = self.rt.as_ref().and_then(|r| r.stop.get(&which).copied()) {
            return b;
        }
        let cur = self.b.current_block().unwrap();
        let blk = self.b.create_block();
        self.b.set_cold_block(blk);
        self.b.append_block_param(blk, types::I64);
        for t in &self.u.results {
            self.b.append_block_param(blk, clif(*t));
        }
        self.b.switch_to_block(blk);
        let ps = self.b.block_params(blk).to_vec();
        let ctx = self.ctx_ptr.unwrap();
        let (slots, index) = {
            let r = self.rt.as_ref().unwrap();
            (r.slots.unwrap(), r.out_index.clone())
        };
        for (k, t) in self.u.results.iter().enumerate() {
            let x = if *t == Ty::Bool { self.b.ins().uextend(types::I64, ps[1 + k]) } else { ps[1 + k] };
            self.b.ins().store(MemFlagsData::trusted(), x, slots, 8 * index[k] as i32);
        }
        let mut line = ps[0];
        if let Some(c) = code {
            let c = self.b.ins().iconst(types::I64, c);
            self.b.ins().store(MemFlagsData::trusted(), c, ctx, 0);
        } else {
            // what stored the error may have recorded its own line (a native that ran
            // Fogu code): it stands, as in the runtime's JIT
            let theirs = self.b.ins().load(types::I64, MemFlagsData::trusted(), ctx, self.line_off);
            line = self.b.ins().select(theirs, theirs, line);
        }
        self.b.ins().store(MemFlagsData::trusted(), line, ctx, self.line_off);
        let zero = self.b.ins().iconst(types::I64, 0);
        self.b.ins().return_(&[zero]);
        self.b.switch_to_block(cur);
        self.rt.as_mut().unwrap().stop.insert(which, blk);
        blk
    }

    /// The exit of an op of a runtime loop that failed: "stop" with its frame
    /// state if it has one, else "restart".
    fn loop_exit(&mut self, failed: ir::Value, code: Option<i64>, line: u32, op: OpId) {
        let state = self.u.state_of(op).to_vec();
        let cont = self.b.create_block();
        if !self.u.stops(op) {
            let eb = self.deopt_block();
            self.b.ins().brif(failed, eb, &[], cont, &[]);
        } else {
            let eb = self.stop_block(code);
            let mut args = vec![self.line_arg(line)];
            args.extend(state.iter().map(|v| BlockArg::Value(self.v(*v))));
            self.b.ins().brif(failed, eb, &args, cont, &[]);
        }
        self.b.switch_to_block(cont);
    }

    fn trap_overflow(&mut self, of: ir::Value, line: u32, op: OpId) {
        self.trap(of, ops::CODE_OVERFLOW, line, op)
    }

    /// The op fails with the interpreter's error `code` when `failed` is not 0.
    fn trap(&mut self, of: ir::Value, code: i64, line: u32, op: OpId) {
        if self.rt.is_some() {
            return self.loop_exit(of, Some(code), line, op);
        }
        let eb = match self.traps.get(&code).copied() {
            Some(b) => b,
            None => {
                let b = self.exit_block(Some(code), true);
                self.traps.insert(code, b);
                b
            }
        };
        let cont = self.b.create_block();
        let l = self.line_arg(line);
        self.b.ins().brif(of, eb, &[l], cont, &[]);
        self.b.switch_to_block(cont);
    }

    /// After a helper that may have stored an error.
    fn check_helper(&mut self, line: u32, op: OpId) {
        if self.rt.is_some() {
            let e = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx_ptr.unwrap(), 0);
            return self.loop_exit(e, None, line, op);
        }
        let eb = match self.fail {
            Some(b) => b,
            None => {
                let b = self.exit_block(None, true);
                self.fail = Some(b);
                b
            }
        };
        let e = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx_ptr.unwrap(), 0);
        let cont = self.b.create_block();
        let l = self.line_arg(line);
        self.b.ins().brif(e, eb, &[l], cont, &[]);
        self.b.switch_to_block(cont);
    }

    /// After a call of a compiled function: its error stands, and its line —
    /// or this call's line, when the callee failed before its first statement.
    fn check_callee(&mut self, line: u32) {
        let eb = match self.prop {
            Some(b) => b,
            None => {
                let cur = self.b.current_block().unwrap();
                let blk = self.b.create_block();
                self.b.set_cold_block(blk);
                self.b.append_block_param(blk, types::I64);
                self.b.switch_to_block(blk);
                let ctx = self.ctx_ptr.unwrap();
                let mine = self.b.block_params(blk)[0];
                let theirs = self.b.ins().load(types::I64, MemFlagsData::trusted(), ctx, self.line_off);
                let none = self.b.ins().icmp_imm_s(IntCC::Equal, theirs, 0);
                let l = self.b.ins().select(none, mine, theirs);
                self.b.ins().store(MemFlagsData::trusted(), l, ctx, self.line_off);
                self.zero_return();
                self.b.switch_to_block(cur);
                self.prop = Some(blk);
                blk
            }
        };
        let e = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx_ptr.unwrap(), 0);
        let cont = self.b.create_block();
        let l = self.line_arg(line);
        self.b.ins().brif(e, eb, &[l], cont, &[]);
        self.b.switch_to_block(cont);
    }

    /// Division or remainder by a constant that is not 0 or -1, as the runtime's JIT
    /// writes it (`Gen::div_const`), with its own multipliers (`div_magic`, `small_magic`).
    fn div_const(&mut self, div: bool, a: ir::Value, d: i64, known: Option<(i64, i64)>) -> ir::Value {
        use fogu_core::runtime::jit::{div_magic, small_magic};
        if d == 1 {
            return if div { a } else { self.b.ins().iconst(types::I64, 0) };
        }
        let ad = d.unsigned_abs();
        let q = if ad.is_power_of_two() {
            let k = ad.trailing_zeros() as i64;
            // rounds toward zero: negative values get 2^k - 1 added first
            let sign = self.b.ins().sshr_imm_s(a, 63);
            let bias = self.b.ins().ushr_imm_s(sign, 64 - k);
            let t = self.b.ins().iadd(a, bias);
            if !div {
                let low = self.b.ins().band_imm_s(t, (ad - 1) as i64);
                return self.b.ins().isub(low, bias);
            }
            let q = self.b.ins().sshr_imm_s(t, k);
            if d < 0 { self.b.ins().ineg(q) } else { q }
        } else if let Some((m, s)) = known.and_then(|(lo, hi)| if lo >= 0 { small_magic(ad, hi as u64) } else { None }) {
            // a dividend known to be small and not negative: one multiplication and a shift
            let p = self.b.ins().imul_imm_s(a, m as i64);
            let q = self.b.ins().ushr_imm_s(p, s as i64);
            if d < 0 { self.b.ins().ineg(q) } else { q }
        } else {
            let (m, s) = div_magic(d);
            let mc = self.b.ins().iconst(types::I64, m);
            let mut q = self.b.ins().smulhi(a, mc);
            if d > 0 && m < 0 {
                q = self.b.ins().iadd(q, a);
            } else if d < 0 && m > 0 {
                q = self.b.ins().isub(q, a);
            }
            if s > 0 {
                q = self.b.ins().sshr_imm_s(q, s as i64);
            }
            let sign = self.b.ins().ushr_imm_s(q, 63);
            self.b.ins().iadd(q, sign)
        };
        if div {
            return q;
        }
        let qd = self.b.ins().imul_imm_s(q, d);
        self.b.ins().isub(a, qd)
    }

    /// The stack pointer against the limit: a recursion too deep ends with the
    /// interpreter's error, as in the runtime's JIT (`Gen::limit_check`).
    fn limit_check(&mut self, line: u32) {
        let sp = self.b.ins().get_stack_pointer(types::I64);
        let at = self.limit_at();
        // an atomic load: the runtime's watchdog writes the limit from another thread
        let lim = self.b.ins().atomic_load(types::I64, MemFlagsData::trusted(), at);
        let over = self.b.ins().icmp(IntCC::UnsignedLessThan, sp, lim);
        // no line: the function has not reached its first statement, so the caller's stands
        let _ = line;
        let eb = self.exit_block(Some(ops::CODE_STACK), false);
        let cont = self.b.create_block();
        self.b.ins().brif(over, eb, &[], cont, &[]);
        self.b.switch_to_block(cont);
    }

    /// After a helper that speculates: if what it read is not what the loop
    /// assumed, the iteration goes back to the interpreter.
    fn check_guard(&mut self) -> Result<(), String> {
        let Some(off) = self.rt.as_ref().map(|r| r.deopt_off) else {
            return Err("a speculating read outside a runtime loop".into());
        };
        let eb = self.deopt_block();
        let dflag = self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx_ptr.unwrap(), off);
        let cont = self.b.create_block();
        self.b.ins().brif(dflag, eb, &[], cont, &[]);
        self.b.switch_to_block(cont);
        Ok(())
    }

    /// A text as an object: a builder of the runtime's JIT that holds it, to be
    /// handed to exactly one helper, which takes it. A text is an expression
    /// (`s.const`, `s.cat` …): it is built here, where an op consumes it, from
    /// values that already exist — so nothing can leave between the builder's
    /// creation and its consumption, and no builder is ever left behind.
    fn text(&mut self, v: ValueId) -> Result<ir::Value, String> {
        let b = self.helper("fogu_sb_new", &[]).unwrap();
        self.text_parts(v, b)?;
        Ok(b)
    }

    fn text_parts(&mut self, v: ValueId, b: ir::Value) -> Result<(), String> {
        let u = self.u;
        let info = &u.values[v as usize];
        if info.origin != Origin::Result {
            return Err("a text that no op makes".into());
        }
        let op = &u.ops[info.producer as usize];
        match op.kind() {
            Kind::Num(Num::SConst) => {
                let Some(Const::Str(s)) = u.consts.get(op.a as usize) else { return Err("s.const without a text".into()) };
                self.no_aot("a text of the program")?;
                let st = intern(s);
                let p = self.b.ins().iconst(types::I64, st.as_ptr() as i64);
                let n = self.b.ins().iconst(types::I64, st.len() as i64);
                self.helper("fogu_sb_bytes", &[b, p, n]);
            }
            Kind::Num(Num::SCat) => {
                self.text_parts(op.a, b)?;
                self.text_parts(op.b, b)?;
            }
            Kind::Num(Num::SFromI) => {
                let x = self.v(op.a);
                self.helper("fogu_sb_i64", &[b, x]);
            }
            Kind::Num(Num::SFromF) => {
                let x = self.v(op.a);
                self.helper("fogu_sb_f64", &[b, x]);
            }
            Kind::Num(Num::SFromB) => {
                let x = self.v(op.a);
                let w = self.b.ins().uextend(types::I64, x);
                self.helper("fogu_sb_bool", &[b, w]);
            }
            // an element of the snapshot: its text is copied
            Kind::Num(Num::SnapGetS) => {
                let p = self.v(v);
                self.helper("fogu_sb_str", &[b, p]);
            }
            other => return Err(format!("'{}' does not make a text", other.text())),
        }
        Ok(())
    }

    /// A new list or map as an object: the literal built with the runtime's
    /// own constructors, here — where the one op that takes it is — and handed
    /// to that op's helper. Its items exist already; nothing can leave midway.
    fn boxed(&mut self, v: ValueId) -> Result<ir::Value, String> {
        let u = self.u;
        match u.values[v as usize].ty {
            Ty::Int => return Ok(self.helper("fogu_v_int", &[self.v(v)]).unwrap()),
            Ty::Float => return Ok(self.helper("fogu_v_float", &[self.v(v)]).unwrap()),
            Ty::Bool => {
                let x = self.v(v);
                let w = self.b.ins().uextend(types::I64, x);
                return Ok(self.helper("fogu_v_bool", &[w]).unwrap());
            }
            Ty::Str => {
                let t = self.text(v)?;
                return Ok(self.helper("fogu_v_str", &[t]).unwrap());
            }
            Ty::Val => {}
            other => return Err(format!("a {} inside a literal", other.name())),
        }
        let info = &u.values[v as usize];
        if info.origin != Origin::Result {
            return Err("a new value that no literal makes".into());
        }
        let op = &u.ops[info.producer as usize];
        let w = u.wide(op).to_vec();
        match op.kind() {
            Kind::Num(Num::VList) => {
                let cap = self.b.ins().iconst(types::I64, w.len() as i64);
                let l = self.helper("fogu_v_list", &[cap]).unwrap();
                for item in w {
                    let x = self.boxed(item)?;
                    self.helper("fogu_v_list_add", &[l, x]);
                }
                Ok(l)
            }
            Kind::Num(Num::VMap) => {
                let cap = self.b.ins().iconst(types::I64, (w.len() / 2) as i64);
                let m = self.helper("fogu_v_map", &[cap]).unwrap();
                for kv in w.chunks(2) {
                    let key = &u.values[kv[0] as usize];
                    let kop = &u.ops[key.producer as usize];
                    let (Kind::Num(Num::SConst), Some(Const::Str(s))) = (kop.kind(), u.consts.get(kop.a as usize)) else {
                        return Err("a map literal whose key is not a text of the program".into());
                    };
                    self.no_aot("a text of the program")?;
                    let st = intern(s);
                    let x = self.boxed(kv[1])?;
                    let p = self.b.ins().iconst(types::I64, st.as_ptr() as i64);
                    let n = self.b.ins().iconst(types::I64, st.len() as i64);
                    self.helper("fogu_v_map_set", &[m, p, n, x]);
                }
                Ok(m)
            }
            other => Err(format!("'{}' does not make a value", other.text())),
        }
    }

    /// `lo <= v <= hi`, or the op fails with `code` (`Gen::range_guard` of the runtime's JIT).
    fn range_guard(&mut self, v: ir::Value, lo: i64, hi: i64, code: i64, line: u32, op: OpId) {
        let d = if lo == 0 { v } else { self.b.ins().iadd_imm_s(v, lo.wrapping_neg()) };
        let span = self.b.ins().iconst(types::I64, hi.wrapping_sub(lo));
        let out = self.b.ins().icmp(IntCC::UnsignedGreaterThan, d, span);
        self.trap(out, code, line, op);
    }

    /// Where the stack limit is: an address of this thread, or — in code that is
    /// stored — what the context says (`JitCtx::stack_limit`).
    fn limit_at(&mut self) -> ir::Value {
        if self.aot {
            self.b.ins().load(types::I64, MemFlagsData::trusted(), self.ctx_ptr.unwrap(), 16)
        } else {
            self.b.ins().iconst(types::I64, self.limit_addr)
        }
    }

    /// What stored code cannot hold: an address or a number that only means
    /// something in the process that compiled it.
    fn no_aot(&self, what: &str) -> Result<(), String> {
        if self.aot { Err(format!("{} is not compiled ahead of time yet", what)) } else { Ok(()) }
    }

    /// A float function of `math`: by its address, or — in code that is stored —
    /// by its name (`jit::math_symbols`).
    fn math_call(&mut self, symbol: &str, addr: usize, nargs: usize, args: &[ir::Value]) -> ir::Value {
        if self.aot {
            return self.helper(intern(symbol), args).unwrap();
        }
        self.call_addr(addr, nargs, args)
    }

    /// A call of a function of the runtime by its address (a float function of `math`).
    fn call_addr(&mut self, addr: usize, nargs: usize, args: &[ir::Value]) -> ir::Value {
        let mut sig = self.module.make_signature();
        for _ in 0..nargs {
            sig.params.push(AbiParam::new(types::F64));
        }
        sig.returns.push(AbiParam::new(types::F64));
        let sr = self.b.import_signature(sig);
        let f = self.b.ins().iconst(types::I64, addr as i64);
        let inst = self.b.ins().call_indirect(sr, f, args);
        self.b.inst_results(inst)[0]
    }

    fn helper(&mut self, name: &'static str, args: &[ir::Value]) -> Option<ir::Value> {
        let id = import(self.module, self.helpers, self.helper_sigs, name);
        let fr = self.module.declare_func_in_func(id, self.b.func);
        let inst = self.b.ins().call(fr, args);
        self.b.inst_results(inst).first().copied()
    }

    fn succ_args(&self, s: &Succ) -> Vec<BlockArg> {
        self.u.succ_values(s).iter().map(|v| BlockArg::Value(self.v(*v))).collect()
    }

    fn unit(mut self) -> Result<(), String> {
        let u = self.u;
        for bi in 0..u.blocks.len() {
            let blk = self.b.create_block();
            if bi > 0 {
                for a in u.args_of(bi as u32) {
                    self.b.append_block_param(blk, clif(u.values[*a as usize].ty));
                }
            }
            self.blocks.push(blk);
        }
        let entry = self.blocks[0];
        self.b.append_block_params_for_function_params(entry);
        let ps = self.b.block_params(entry).to_vec();
        self.ctx_ptr = Some(ps[0]);
        if self.rt.is_some() {
            // (ctx, slots*): the parameters are read from the slots
            self.b.switch_to_block(entry);
            self.rt.as_mut().unwrap().slots = Some(ps[1]);
            for (i, p) in u.params.iter().enumerate() {
                let off = (8 * i) as i32;
                let v = match u.values[*p as usize].ty {
                    Ty::Float => self.b.ins().load(types::F64, MemFlagsData::trusted(), ps[1], off),
                    Ty::Bool => {
                        let w = self.b.ins().load(types::I64, MemFlagsData::trusted(), ps[1], off);
                        self.b.ins().ireduce(types::I8, w)
                    }
                    _ => self.b.ins().load(types::I64, MemFlagsData::trusted(), ps[1], off),
                };
                self.vals[*p as usize] = Some(v);
            }
        } else {
            let first = if u.kind == UnitKind::Loop {
                self.out_ptr = Some(ps[1]);
                2
            } else {
                1
            };
            for (i, p) in u.params.iter().enumerate() {
                self.vals[*p as usize] = Some(ps[first + i]);
            }
        }
        for bi in 1..u.blocks.len() {
            let bp = self.b.block_params(self.blocks[bi]).to_vec();
            for (a, v) in u.args_of(bi as u32).iter().zip(bp) {
                self.vals[*a as usize] = Some(v);
            }
        }
        // reverse post-order: a block after the blocks that dominate it
        let order = u.rpo();
        let mut checked = u.kind != UnitKind::Function;
        for bi in order {
            self.b.switch_to_block(self.blocks[bi as usize]);
            let blk = u.blocks[bi as usize];
            if !checked {
                // a function: the stack limit, once, where it starts
                checked = true;
                self.limit_check(u.lines[blk.first as usize]);
            }
            for oi in blk.first..blk.end {
                let op = &u.ops[oi as usize];
                let line = u.lines[oi as usize];
                let Kind::Num(o) = op.kind() else {
                    self.terminator(op, oi)?;
                    continue;
                };
                let res = u.results(op).next();
                // the operands of an op with one or two of them
                // (a text has no value of its own: it is built where it is consumed)
                let (x, y) = match op.kind().shape() {
                    Shape::Fixed(1) => (self.vals[op.a as usize], None),
                    Shape::Fixed(_) => (self.vals[op.a as usize], self.vals[op.b as usize]),
                    _ => (None, None),
                };
                let out: Option<ir::Value> = match o {
                    Num::IConst => match &u.consts[op.a as usize] {
                        Const::Int(n) => Some(self.b.ins().iconst(types::I64, *n)),
                        _ => return Err("i.const without an int".into()),
                    },
                    Num::FConst => match &u.consts[op.a as usize] {
                        Const::Float(x) => Some(self.b.ins().f64const(*x)),
                        _ => return Err("f.const without a float".into()),
                    },
                    Num::BConst => Some(self.b.ins().iconst(types::I8, op.a as i64)),
                    Num::IAddOvf | Num::ISubOvf | Num::IMulOvf => {
                        let (a, b) = (x.unwrap(), y.unwrap());
                        let (r, of) = match o {
                            Num::IAddOvf => self.b.ins().sadd_overflow(a, b),
                            Num::ISubOvf => self.b.ins().ssub_overflow(a, b),
                            _ => self.b.ins().smul_overflow(a, b),
                        };
                        self.trap_overflow(of, line, oi);
                        Some(r)
                    }
                    Num::INegOvf => {
                        let z = self.b.ins().iconst(types::I64, 0);
                        let a = x.unwrap();
                        let (r, of) = self.b.ins().ssub_overflow(z, a);
                        self.trap_overflow(of, line, oi);
                        Some(r)
                    }
                    Num::ListLen => self.helper("fogu_list_len", &[x.unwrap()]),
                    // texts and literals: nothing to do until an op consumes them
                    Num::SConst | Num::SCat | Num::SFromI | Num::SFromF | Num::SFromB | Num::VList | Num::VMap => None,
                    Num::ListPushV => {
                        let x = self.boxed(op.b)?;
                        self.helper("fogu_list_push_v", &[self.vals[op.a as usize].unwrap(), x])
                    }
                    Num::MapSetV => {
                        let w = u.wide(op).to_vec();
                        let map = self.v(w[0]);
                        let x = self.boxed(w[2])?;
                        let key = self.text(w[1])?;
                        self.helper("fogu_map_set_v", &[map, key, x])
                    }
                    Num::SnapGetS => {
                        let args = [self.ctx_ptr.unwrap(), x.unwrap(), y.unwrap()];
                        let r = self.helper("fogu_elem_str", &args);
                        self.check_guard()?;
                        r
                    }
                    Num::SLen => self.helper("fogu_str_len", &[x.unwrap()]),
                    Num::ListPushS => {
                        let t = self.text(op.b)?;
                        self.helper("fogu_list_push_sb", &[x.unwrap(), t])
                    }
                    Num::MapLen => {
                        let args = [self.ctx_ptr.unwrap(), x.unwrap()];
                        let r = self.helper("fogu_map_len", &args);
                        self.check_guard()?;
                        r
                    }
                    Num::MapGetI | Num::MapGetF | Num::MapGetB => {
                        let name = match o {
                            Num::MapGetI => "fogu_map_get_i64",
                            Num::MapGetF => "fogu_map_get_f64",
                            _ => "fogu_map_get_bool",
                        };
                        // (the helper takes the key before it can leave)
                        let key = self.text(op.b)?;
                        let args = [self.ctx_ptr.unwrap(), x.unwrap(), key];
                        let r = self.helper(name, &args).unwrap();
                        self.check_guard()?;
                        Some(if o == Num::MapGetB { self.b.ins().ireduce(types::I8, r) } else { r })
                    }
                    Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS => {
                        let w = u.wide(op).to_vec();
                        let map = self.v(w[0]);
                        let key = self.text(w[1])?;
                        match o {
                            Num::MapSetS => {
                                let t = self.text(w[2])?;
                                self.helper("fogu_map_set_sb", &[map, key, t])
                            }
                            Num::MapSetB => {
                                let x = self.v(w[2]);
                                let x = self.b.ins().uextend(types::I64, x);
                                self.helper("fogu_map_set_bool", &[map, key, x])
                            }
                            Num::MapSetF => {
                                let x = self.v(w[2]);
                                self.helper("fogu_map_set_f64", &[map, key, x])
                            }
                            _ => {
                                let x = self.v(w[2]);
                                self.helper("fogu_map_set_i64", &[map, key, x])
                            }
                        }
                    }
                    Num::ListGetI | Num::ListGetF | Num::ListGetB | Num::SnapGetI | Num::SnapGetF | Num::SnapGetB | Num::SnapPkGetI | Num::SnapPkGetF | Num::SnapPkGetB => {
                        let name = match o {
                            Num::SnapPkGetI => "fogu_elem_pk_i64",
                            Num::SnapPkGetF => "fogu_elem_pk_f64",
                            Num::SnapPkGetB => "fogu_elem_pk_bool",
                            Num::ListGetI => "fogu_list_get_i64",
                            Num::ListGetF => "fogu_list_get_f64",
                            Num::ListGetB => "fogu_list_get_bool",
                            Num::SnapGetI => "fogu_elem_i64",
                            Num::SnapGetF => "fogu_elem_f64",
                            _ => "fogu_elem_bool",
                        };
                        let args = [self.ctx_ptr.unwrap(), x.unwrap(), y.unwrap()];
                        let r = self.helper(name, &args).unwrap();
                        self.check_guard()?;
                        // (the helpers give a bool as an int)
                        Some(if matches!(o, Num::ListGetB | Num::SnapGetB | Num::SnapPkGetB) { self.b.ins().ireduce(types::I8, r) } else { r })
                    }
                    // refused by the list's kind: nothing is pushed, the iteration restarts
                    Num::ListPushChkI | Num::ListPushChkF => {
                        let name = if o == Num::ListPushChkI { "fogu_list_push_chk_i64" } else { "fogu_list_push_chk_f64" };
                        let args = [self.ctx_ptr.unwrap(), x.unwrap(), y.unwrap()];
                        self.helper(name, &args);
                        self.check_guard()?;
                        None
                    }
                    Num::ListPushI => self.helper("fogu_list_push_i64", &[x.unwrap(), y.unwrap()]),
                    Num::ListPushF => self.helper("fogu_list_push_f64", &[x.unwrap(), y.unwrap()]),
                    Num::ListPushB => {
                        let w = self.b.ins().uextend(types::I64, y.unwrap());
                        self.helper("fogu_list_push_bool", &[x.unwrap(), w])
                    }
                    // a sized integer annotation: one unsigned comparison, as the runtime's JIT writes it
                    Num::IRange => {
                        self.no_aot("a sized annotation (its error is a number of this process)")?;
                        use fogu_core::runtime::jit::{annotation_for, AnnOut, AnnSite};
                        let Some(Side::Annot { ty, site, name }) = u.side_of(op.a) else { return Err("i.range without its annotation".into()) };
                        let site = match site {
                            0 => AnnSite::Let(name),
                            1 => AnnSite::Param(name),
                            _ => AnnSite::Return(name),
                        };
                        let AnnOut::Range { lo, hi, message } = annotation_for(ty, 1, &site) else { return Err("i.range of an annotation that is not a range".into()) };
                        let v = self.v(op.b);
                        self.range_guard(v, lo, hi, ops::custom_code(&message), line, oi);
                        None
                    }
                    // Go's conversion: the low bits, sign- or zero-extended
                    Num::IConv => {
                        use fogu_core::runtime::ops::Sized;
                        let name = u.name_of(op.a);
                        let Some(kind) = Sized::from_name(name) else { return Err(format!("no sized integer '{}'", name)) };
                        let n = self.v(op.b);
                        let narrow = |g: &mut Self, ty: ir::Type, signed: bool| {
                            let r = g.b.ins().ireduce(ty, n);
                            if signed { g.b.ins().sextend(types::I64, r) } else { g.b.ins().uextend(types::I64, r) }
                        };
                        Some(match kind {
                            Sized::I8 => narrow(&mut self, types::I8, true),
                            Sized::I16 => narrow(&mut self, types::I16, true),
                            Sized::I32 => narrow(&mut self, types::I32, true),
                            Sized::U8 => narrow(&mut self, types::I8, false),
                            Sized::U16 => narrow(&mut self, types::I16, false),
                            Sized::U32 => narrow(&mut self, types::I32, false),
                            Sized::U64 => {
                                self.no_aot("uint64 (its error is a number of this process)")?;
                                let code = ops::custom_code(&ops::err_negative(name));
                                self.range_guard(n, 0, i64::MAX, code, line, oi);
                                n
                            }
                            _ => n,
                        })
                    }
                    Num::FToISat => Some(self.b.ins().fcvt_to_sint_sat(types::I64, x.unwrap())),
                    Num::FF32 => {
                        let s = self.b.ins().fdemote(types::F32, x.unwrap());
                        Some(self.b.ins().fpromote(types::F64, s))
                    }
                    // a native with a typed entry, called directly; its error, if it may leave one
                    Num::CallTyped => {
                        self.no_aot("a native with a typed entry")?;
                        let w = u.wide(op).to_vec();
                        let Some(Side::Typed { entry, params, ret, fallible }) = u.side_of(w[0]) else { return Err("call.typed without its entry".into()) };
                        let mut sig = self.module.make_signature();
                        let mut args = Vec::new();
                        for (p, a) in params.iter().zip(&w[1..]) {
                            sig.params.push(AbiParam::new(clif(*p)));
                            args.push(self.v(*a));
                        }
                        sig.returns.push(AbiParam::new(clif(*ret)));
                        let sr = self.b.import_signature(sig);
                        let f = self.b.ins().iconst(types::I64, *entry as i64);
                        let inst = self.b.ins().call_indirect(sr, f, &args);
                        let r = self.b.inst_results(inst)[0];
                        if *fallible {
                            let mut csig = self.module.make_signature();
                            csig.params.push(AbiParam::new(types::I64));
                            let csr = self.b.import_signature(csig);
                            let cf = self.b.ins().iconst(types::I64, fogu_core::runtime::jit::typed_check_addr() as i64);
                            let ctx = self.ctx_ptr.unwrap();
                            self.b.ins().call_indirect(csr, cf, &[ctx]);
                            if self.rt.is_some() {
                                self.check_helper(line, oi);
                            } else {
                                self.check_callee(line);
                            }
                        }
                        Some(r)
                    }
                    // the stack pointer against the limit, which the runtime's watchdog raises
                    // above any address when the run's time is over (`Gen::limit_check` of its JIT)
                    Num::CancelPoint => {
                        let sp = self.b.ins().get_stack_pointer(types::I64);
                        let at = self.limit_at();
                        let lim = self.b.ins().atomic_load(types::I64, MemFlagsData::trusted(), at);
                        let over = self.b.ins().icmp(IntCC::UnsignedLessThan, sp, lim);
                        self.trap(over, ops::CODE_STACK, line, oi);
                        None
                    }
                    Num::FSqrt => Some(self.b.ins().sqrt(x.unwrap())),
                    Num::FAbs => Some(self.b.ins().fabs(x.unwrap())),
                    Num::FFloor => Some(self.b.ins().floor(x.unwrap())),
                    Num::FCeil => Some(self.b.ins().ceil(x.unwrap())),
                    Num::FTrunc => Some(self.b.ins().trunc(x.unwrap())),
                    // halves away from zero, as `f64::round` (the instruction rounds to even)
                    Num::FRound => Some(self.math_call("fogu_math_round", fogu_core::runtime::jit::math_round_addr(), 1, &[x.unwrap()])),
                    // as the runtime's JIT writes it (`Gen::float_to_int`)
                    Num::FToI => {
                        let v = x.unwrap();
                        let lo = self.b.ins().f64const(-9_223_372_036_854_775_808.0);
                        let hi = self.b.ins().f64const(9_223_372_036_854_775_808.0);
                        let below = self.b.ins().fcmp(FloatCC::UnorderedOrLessThan, v, lo);
                        let above = self.b.ins().fcmp(FloatCC::UnorderedOrGreaterThanOrEqual, v, hi);
                        let bad = self.b.ins().bor(below, above);
                        self.trap(bad, ops::CODE_FLOAT_INT, line, oi);
                        Some(self.b.ins().fcvt_to_sint_sat(types::I64, v))
                    }
                    Num::BToI => Some(self.b.ins().uextend(types::I64, x.unwrap())),
                    Num::IAbs => {
                        let a = x.unwrap();
                        let is_min = self.b.ins().icmp_imm_s(IntCC::Equal, a, i64::MIN);
                        self.trap(is_min, ops::CODE_OVERFLOW, line, oi);
                        Some(self.b.ins().iabs(a))
                    }
                    Num::IMin => Some(self.b.ins().smin(x.unwrap(), y.unwrap())),
                    Num::IMax => Some(self.b.ins().smax(x.unwrap(), y.unwrap())),
                    Num::FCall1 => {
                        let Some(addr) = fogu_core::runtime::jit::math_addr(u.name_of(op.a), 1) else { return Err(format!("no math function '{}' of one float", u.name_of(op.a))) };
                        let a = self.v(op.b);
                        Some(self.math_call(&format!("fogu_math1_{}", u.name_of(op.a)), addr, 1, &[a]))
                    }
                    Num::FCall2 => {
                        let w = u.wide(op).to_vec();
                        let Some(addr) = fogu_core::runtime::jit::math_addr(u.name_of(w[0]), 2) else { return Err(format!("no math function '{}' of two floats", u.name_of(w[0]))) };
                        let (a, b) = (self.v(w[1]), self.v(w[2]));
                        Some(self.math_call(&format!("fogu_math2_{}", u.name_of(w[0])), addr, 2, &[a, b]))
                    }
                    Num::FRandom => Some(self.math_call("fogu_math_random", fogu_core::runtime::jit::math_random_addr(), 0, &[])),
                    Num::IAnd => Some(self.b.ins().band(x.unwrap(), y.unwrap())),
                    Num::IOr => Some(self.b.ins().bor(x.unwrap(), y.unwrap())),
                    Num::IXor => Some(self.b.ins().bxor(x.unwrap(), y.unwrap())),
                    Num::INot => Some(self.b.ins().bnot(x.unwrap())),
                    // as the runtime's JIT writes them: a negative count is the interpreter's
                    // error; the machine shift takes the count modulo 64
                    Num::IShl | Num::IShr => {
                        let (a, n) = (x.unwrap(), y.unwrap());
                        let neg = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, n, 0);
                        self.trap(neg, ops::CODE_SHIFT, line, oi);
                        let lim = self.b.ins().iconst(types::I64, 63);
                        Some(if o == Num::IShl {
                            // 64 or more: every bit is shifted out
                            let r = self.b.ins().ishl(a, n);
                            let big = self.b.ins().icmp(IntCC::UnsignedGreaterThan, n, lim);
                            let z = self.b.ins().iconst(types::I64, 0);
                            self.b.ins().select(big, z, r)
                        } else {
                            let c = self.b.ins().umin(n, lim);
                            self.b.ins().sshr(a, c)
                        })
                    }
                    Num::IAdd => Some(self.b.ins().iadd(x.unwrap(), y.unwrap())),
                    Num::ISub => Some(self.b.ins().isub(x.unwrap(), y.unwrap())),
                    Num::IMul => Some(self.b.ins().imul(x.unwrap(), y.unwrap())),
                    // a constant divisor that is not 0 or -1 cannot fail: a multiplication
                    Num::IDiv | Num::IRem if const_int(u, op.b).is_some_and(|d| d != 0 && d != -1) => {
                        let d = const_int(u, op.b).unwrap();
                        let known = self.ranges.of(op.a, bi);
                        Some(self.div_const(o == Num::IDiv, x.unwrap(), d, known))
                    }
                    Num::IDiv | Num::IRem | Num::IPow => {
                        let name = match o {
                            Num::IDiv => "h_idiv",
                            Num::IRem => "h_irem",
                            _ => "h_ipow",
                        };
                        let args = [self.ctx_ptr.unwrap(), x.unwrap(), y.unwrap()];
                        let r = self.helper(name, &args);
                        self.check_helper(line, oi);
                        r
                    }
                    Num::FAdd => Some(self.b.ins().fadd(x.unwrap(), y.unwrap())),
                    Num::FSub => Some(self.b.ins().fsub(x.unwrap(), y.unwrap())),
                    Num::FMul => Some(self.b.ins().fmul(x.unwrap(), y.unwrap())),
                    Num::FDiv => Some(self.b.ins().fdiv(x.unwrap(), y.unwrap())),
                    Num::FRem => self.helper("h_fmod", &[x.unwrap(), y.unwrap()]),
                    Num::FPow => self.helper("h_fpow", &[x.unwrap(), y.unwrap()]),
                    Num::FNeg => Some(self.b.ins().fneg(x.unwrap())),
                    Num::ICmpEq | Num::BCmpEq => Some(self.b.ins().icmp(IntCC::Equal, x.unwrap(), y.unwrap())),
                    Num::ICmpNe | Num::BCmpNe => Some(self.b.ins().icmp(IntCC::NotEqual, x.unwrap(), y.unwrap())),
                    Num::ICmpLt => Some(self.b.ins().icmp(IntCC::SignedLessThan, x.unwrap(), y.unwrap())),
                    Num::ICmpLe => Some(self.b.ins().icmp(IntCC::SignedLessThanOrEqual, x.unwrap(), y.unwrap())),
                    Num::ICmpGt => Some(self.b.ins().icmp(IntCC::SignedGreaterThan, x.unwrap(), y.unwrap())),
                    Num::ICmpGe => Some(self.b.ins().icmp(IntCC::SignedGreaterThanOrEqual, x.unwrap(), y.unwrap())),
                    Num::FCmpEq => Some(self.b.ins().fcmp(FloatCC::Equal, x.unwrap(), y.unwrap())),
                    Num::FCmpNe => Some(self.b.ins().fcmp(FloatCC::NotEqual, x.unwrap(), y.unwrap())),
                    Num::FCmpLt => Some(self.b.ins().fcmp(FloatCC::LessThan, x.unwrap(), y.unwrap())),
                    Num::FCmpLe => Some(self.b.ins().fcmp(FloatCC::LessThanOrEqual, x.unwrap(), y.unwrap())),
                    Num::FCmpGt => Some(self.b.ins().fcmp(FloatCC::GreaterThan, x.unwrap(), y.unwrap())),
                    Num::FCmpGe => Some(self.b.ins().fcmp(FloatCC::GreaterThanOrEqual, x.unwrap(), y.unwrap())),
                    Num::IToF => Some(self.b.ins().fcvt_from_sint(types::F64, x.unwrap())),
                    Num::BNot => Some(self.b.ins().icmp_imm_u(IntCC::Equal, x.unwrap(), 0)),
                    // another function of the program: a direct call of its code; its error is this unit's
                    Num::CallFn => {
                        let w = u.wide(op).to_vec();
                        let Some(Side::Fn { spec, .. }) = u.side_of(w[0]) else { return Err("call.fn without its function".into()) };
                        let Some((callee, _, _)) = self.specs.get(*spec as usize) else { return Err("call.fn of a function that was not compiled".into()) };
                        let mut args = vec![self.ctx_ptr.unwrap()];
                        args.extend(w[1..].iter().map(|v| self.v(*v)));
                        let fr = self.module.declare_func_in_func(*callee, self.b.func);
                        let inst = self.b.ins().call(fr, &args);
                        let r = self.b.inst_results(inst)[0];
                        if self.rt.is_some() {
                            self.check_helper(line, oi);
                        } else {
                            self.check_callee(line);
                        }
                        Some(r)
                    }
                    Num::CallSelf => {
                        let mut args = vec![self.ctx_ptr.unwrap()];
                        args.extend(u.wide(op).iter().map(|v| self.v(*v)));
                        let fr = self.module.declare_func_in_func(self.me, self.b.func);
                        let inst = self.b.ins().call(fr, &args);
                        let r = self.b.inst_results(inst)[0];
                        self.check_callee(line);
                        Some(r)
                    }
                    Num::CallNative => {
                        for a in &u.wide(op)[1..] {
                            if u.values[*a as usize].ty == Ty::Str {
                                let t = self.text(*a)?;
                                self.helper("h_arg_sb", &[t]);
                                continue;
                            }
                            let v = self.v(*a);
                            match u.values[*a as usize].ty {
                                Ty::Float => self.helper("h_arg_f", &[v]),
                                Ty::Bool => {
                                    let w = self.b.ins().uextend(types::I64, v);
                                    self.helper("h_arg_b", &[w])
                                }
                                _ => self.helper("h_arg_i", &[v]),
                            };
                        }
                        self.helper("h_print", &[]);
                        Some(self.b.ins().iconst(types::I64, 0))
                    }
                };
                if let (Some(r), Some(v)) = (res, out) {
                    self.vals[r as usize] = Some(v);
                }
            }
        }
        self.b.seal_all_blocks();
        let cfg = self.module.target_config();
        self.b.finalize(cfg);
        Ok(())
    }

    fn terminator(&mut self, op: &Op, oi: OpId) -> Result<(), String> {
        let u = self.u;
        match op.kind() {
            // no arm of a `match` matched: the interpreter's error, at this line
            Kind::Cf(Cf::NoMatch) => {
                let line = u.lines[oi as usize];
                if self.rt.is_some() && !u.stops(oi) {
                    let eb = self.deopt_block();
                    self.b.ins().jump(eb, &[]);
                } else if self.rt.is_some() {
                    let eb = self.stop_block(Some(ops::CODE_MATCH));
                    let mut args = vec![self.line_arg(line)];
                    args.extend(u.state_of(oi).iter().map(|v| BlockArg::Value(self.v(*v))));
                    self.b.ins().jump(eb, &args);
                } else {
                    let eb = match self.traps.get(&ops::CODE_MATCH).copied() {
                        Some(b) => b,
                        None => {
                            let b = self.exit_block(Some(ops::CODE_MATCH), true);
                            self.traps.insert(ops::CODE_MATCH, b);
                            b
                        }
                    };
                    let l = self.line_arg(line);
                    self.b.ins().jump(eb, &[l]);
                }
            }
            Kind::Cf(Cf::Br) => {
                let s = &u.op_succs(op)[0];
                let args = self.succ_args(s);
                self.b.ins().jump(self.blocks[s.block as usize], &args);
            }
            Kind::Cf(Cf::CondBr) => {
                let ss = u.op_succs(op);
                let (ta, fa) = (self.succ_args(&ss[0]), self.succ_args(&ss[1]));
                let c = self.v(op.a);
                self.b.ins().brif(c, self.blocks[ss[0].block as usize], &ta, self.blocks[ss[1].block as usize], &fa);
            }
            Kind::Cf(Cf::Ret) => {
                let w = u.wide(op);
                if let Some(r) = &self.rt {
                    // the slots it assigns, then "the loop ended"
                    let (slots, index) = (r.slots.unwrap(), r.out_index.clone());
                    for (k, v) in w.iter().enumerate() {
                        let x = self.v(*v);
                        let x = if u.values[*v as usize].ty == Ty::Bool { self.b.ins().uextend(types::I64, x) } else { x };
                        self.b.ins().store(MemFlagsData::trusted(), x, slots, 8 * index[k] as i32);
                    }
                    let zero = self.b.ins().iconst(types::I64, 0);
                    self.b.ins().return_(&[zero]);
                } else if u.kind == UnitKind::Loop {
                    let out = self.out_ptr.unwrap();
                    for (i, v) in w.iter().enumerate() {
                        let x = self.v(*v);
                        let x = if u.values[*v as usize].ty == Ty::Bool { self.b.ins().uextend(types::I64, x) } else { x };
                        self.b.ins().store(MemFlagsData::trusted(), x, out, (8 * i) as i32);
                    }
                    self.b.ins().return_(&[]);
                } else {
                    let x = self.v(w[0]);
                    self.b.ins().return_(&[x]);
                }
            }
            other => return Err(format!("'{}' is not compiled", other.text())),
        }
        Ok(())
    }
}
