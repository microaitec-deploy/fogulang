//! The reference evaluator (docs/architecture/fir-prototype.md §9, §12): runs
//! units on Fogu values, one op at a time, with the interpreter's own
//! functions. Slow on purpose and never shipped: it proves that a unit carries
//! the program's meaning, by giving what `fogu --no-jit` gives.

use crate::ir::*;
use crate::num::{self, Facts};
use crate::sem;
use fogu_core::runtime::interpreter::{destructure, eval_binary};
use fogu_core::runtime::value::{ErrorValue, Value};
use fogu_core::runtime::Interpreter;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub enum EV {
    V(Value),
    Clos(Rc<Clos>),
    Cell(Rc<RefCell<EV>>),
}

pub struct Clos {
    pub unit: usize,
    pub caps: Vec<EV>,
}

/// Why a run stopped.
#[derive(Debug)]
pub enum Stop {
    /// a run-time error of the program: the interpreter's message, and its line
    Runtime { msg: String, line: u32 },
    /// something the evaluator itself cannot do (never an error of the program)
    Harness(String),
}

enum Deferred {
    Call(EV, Vec<EV>),
    Method(Value, String, Vec<Value>),
}

pub struct Machine<'g> {
    g: &'g Group,
    pub globals: HashMap<String, EV>,
    natives: HashMap<String, Value>,
    interp: Interpreter,
    /// run a function or a loop as `fir.num` whenever the facts allow it
    num: bool,
    cache: HashMap<(usize, Facts), Option<Rc<Unit>>>,
    /// how many units ran as `fir.num`
    pub specialized: usize,
    /// run `fir.num` units as machine code (`codegen.rs`) instead of evaluating them
    native: Option<crate::codegen::Native>,
    codes: HashMap<(usize, Facts), Rc<crate::codegen::Code>>,
}

type Res<T> = Result<T, Stop>;

fn harness<T>(what: &str) -> Res<T> {
    Err(Stop::Harness(what.to_string()))
}

fn plain(v: &EV) -> Res<Value> {
    match v {
        EV::V(x) => Ok(x.clone()),
        EV::Clos(_) => harness("a FIR closure given to something that takes a plain value"),
        EV::Cell(_) => harness("a cell used as a value"),
    }
}

fn ty_of(v: &EV) -> Option<Ty> {
    match v {
        EV::V(Value::Int(_)) => Some(Ty::Int),
        EV::V(Value::Float(_)) => Some(Ty::Float),
        EV::V(Value::Bool(_)) => Some(Ty::Bool),
        _ => None,
    }
}

impl<'g> Machine<'g> {
    pub fn new(g: &'g Group, num: bool) -> Self {
        let natives = fogu_core::native::NativeContext::new().globals().into_iter().collect();
        Machine { g, globals: HashMap::new(), natives, interp: Interpreter::new(), num, cache: HashMap::new(), specialized: 0, native: None, codes: HashMap::new() }
    }

    /// From now on a `fir.num` unit runs as machine code.
    pub fn use_native(&mut self) -> Result<(), String> {
        self.native = Some(crate::codegen::Native::new()?);
        Ok(())
    }

    /// Runs the top-level units of a module, in order.
    pub fn run_top(&mut self, top: &[usize]) -> Res<()> {
        let g = self.g;
        for idx in top {
            let u = &g.units[*idx];
            if u.kind == UnitKind::Loop {
                let mut args = Vec::new();
                for n in &u.live_in {
                    match self.globals.get(u.name_of(*n)) {
                        Some(v) => args.push(v.clone()),
                        None => return harness("a loop unit whose live-in variable does not exist"),
                    }
                }
                let out = self.call_unit(*idx, args, Vec::new(), None)?;
                for (n, v) in u.live_out.iter().zip(out) {
                    self.globals.insert(u.name_of(*n).to_string(), v);
                }
            } else {
                self.call_unit(*idx, Vec::new(), Vec::new(), None)?;
            }
        }
        Ok(())
    }

    /// Runs a unit of the group: as `fir.num` when asked and possible.
    fn call_unit(&mut self, idx: usize, args: Vec<EV>, caps: Vec<EV>, me: Option<&Rc<Clos>>) -> Res<Vec<EV>> {
        let g = self.g;
        let u = &g.units[idx];
        if self.num && caps.is_empty() && !u.name.starts_with("main") {
            let tys: Option<Vec<Ty>> = args.iter().map(ty_of).collect();
            if let Some(params) = tys {
                let self_stable = match (me, self.globals.get(&u.name)) {
                    (Some(c), Some(EV::Clos(gc))) => Rc::ptr_eq(c, gc),
                    _ => false,
                };
                let facts = Facts { params, self_stable, ranges: Vec::new(), elems: Vec::new(), packed: Vec::new(), frozen: Vec::new(), natives: Vec::new() };
                let key = (idx, facts.clone());
                if !self.cache.contains_key(&key) {
                    let nu = match num::specialize(g, idx, &facts, true) {
                        Ok(u) => Some(Rc::new(u)),
                        Err(e) if e.construct.contains("does not verify") => return harness(&e.construct),
                        Err(_) => None,
                    };
                    self.cache.insert(key.clone(), nu);
                }
                if let Some(nu) = self.cache[&key].clone() {
                    self.specialized += 1;
                    if let Some(native) = &mut self.native {
                        if !self.codes.contains_key(&key) {
                            let code = native.compile(&nu).map_err(|e| Stop::Harness(format!("codegen: {}", e)))?;
                            self.codes.insert(key.clone(), Rc::new(code));
                        }
                        let code = self.codes[&key].clone();
                        let vals: Vec<Value> = args.iter().map(plain).collect::<Res<_>>()?;
                        return match code.call(&vals) {
                            Ok(out) => Ok(out.into_iter().map(EV::V).collect()),
                            Err((msg, line)) => Err(Stop::Runtime { msg, line }),
                        };
                    }
                    return self.exec(&nu, args, caps);
                }
            }
        }
        self.exec(u, args, caps)
    }

    fn call(&mut self, callee: &EV, mut args: Vec<EV>, line: u32) -> Res<EV> {
        match callee {
            EV::Clos(c) => {
                let u = &self.g.units[c.unit];
                args.resize(u.n_params as usize, EV::V(Value::Nil));
                // (an error without a line: the callee failed before its first statement)
                let mut out = self.call_unit(c.unit, args, c.caps.clone(), Some(c)).map_err(|e| match e {
                    Stop::Runtime { msg, line: 0 } => Stop::Runtime { msg, line },
                    other => other,
                })?;
                Ok(out.pop().unwrap_or(EV::V(Value::Nil)))
            }
            EV::V(Value::NativeFn(f)) => {
                let vals: Vec<Value> = args.iter().map(plain).collect::<Res<_>>()?;
                (f.func)(&vals).map(EV::V).map_err(|msg| Stop::Runtime { msg, line })
            }
            EV::V(other) => Err(Stop::Runtime { msg: format!("value of type '{}' is not callable", other.type_name()), line }),
            EV::Cell(_) => harness("a call of a cell"),
        }
    }

    fn native(&mut self, name: &str, args: &[EV], line: u32) -> Res<EV> {
        let Some(f) = self.natives.get(name).cloned() else {
            return harness("an unknown native");
        };
        self.call(&EV::V(f), args.to_vec(), line)
    }

    fn exec(&mut self, u: &Unit, args: Vec<EV>, caps: Vec<EV>) -> Res<Vec<EV>> {
        let mut vals: Vec<Option<EV>> = vec![None; u.values.len()];
        for (p, v) in u.params.iter().zip(args.into_iter().chain(caps)) {
            vals[*p as usize] = Some(v);
        }
        let mut deferred: Vec<Deferred> = Vec::new();
        // (the result, did the body end with an error or a `?` propagation, the line where it ended)
        let (mut out, body_failed, end_line) = match self.body(u, &mut vals, &mut deferred) {
            Ok((v, propagated, line)) => (Ok(v), propagated, line),
            Err(Stop::Runtime { msg, line }) => (Err(Stop::Runtime { msg, line }), true, line),
            Err(h) => return Err(h),
        };
        // §8.5: every action runs, last first; the body's own error stands
        while let Some(d) = deferred.pop() {
            let r = match d {
                Deferred::Call(f, a) => self.call(&f, a, end_line).map(|_| ()),
                Deferred::Method(recv, name, a) => match fogu_core::native::collections::call_method(&self.interp, &recv, &name, &a) {
                    Some(Ok(_)) => Ok(()),
                    Some(Err(msg)) => Err(Stop::Runtime { msg, line: end_line }),
                    None => Err(Stop::Runtime { msg: format!("'{}' has no method '{}'", recv.type_name(), name), line: end_line }),
                },
            };
            match r {
                Ok(()) => {}
                Err(Stop::Runtime { msg, .. }) => {
                    if out.is_ok() && !body_failed {
                        // reported at the line where the body ended
                        out = Err(Stop::Runtime { msg, line: end_line });
                    }
                }
                Err(h) => return Err(h),
            }
        }
        out
    }

    #[allow(clippy::type_complexity)]
    fn body(&mut self, u: &Unit, vals: &mut [Option<EV>], deferred: &mut Vec<Deferred>) -> Res<(Vec<EV>, bool, u32)> {
        let g = self.g;
        let mut block = 0u32;
        let mut propagating = false;
        loop {
            let b = u.blocks[block as usize];
            let mut next: Option<u32> = None;
            for oi in b.first..b.end {
                let op = &u.ops[oi as usize];
                let line = u.lines[oi as usize];
                // (before the first statement of a function: the line is the caller's)
                let line = if line == LINE_OUTER { 0 } else { line };
                let get = |vals: &[Option<EV>], v: ValueId| -> EV { vals[v as usize].clone().expect("a value read before it is defined") };
                let fail = |msg: String| Stop::Runtime { msg, line };
                let kind = op.kind();
                let res: Vec<ValueId> = u.results(op).collect();
                match kind {
                    Kind::Cf(Cf::Br) => {
                        let s = &u.op_succs(op)[0];
                        let passed: Vec<EV> = u.succ_values(s).iter().map(|v| get(vals, *v)).collect();
                        for (a, v) in u.args_of(s.block).iter().zip(passed) {
                            vals[*a as usize] = Some(v);
                        }
                        next = Some(s.block);
                    }
                    Kind::Cf(Cf::CondBr) => {
                        let c = matches!(get(vals, op.a), EV::V(Value::Bool(true)));
                        let s = &u.op_succs(op)[if c { 0 } else { 1 }];
                        let passed: Vec<EV> = u.succ_values(s).iter().map(|v| get(vals, *v)).collect();
                        for (a, v) in u.args_of(s.block).iter().zip(passed) {
                            vals[*a as usize] = Some(v);
                        }
                        next = Some(s.block);
                    }
                    Kind::Cf(Cf::Try) => {
                        // `Interpreter::propagate`
                        let v = plain(&get(vals, op.a))?;
                        let (value, err) = match &v {
                            Value::Error(_) => (None, Some(v.clone())),
                            Value::Tuple(t) => match t.last() {
                                Some(e @ Value::Error(_)) => (None, Some(e.clone())),
                                Some(Value::Nil) if t.len() == 2 => (Some(t[0].clone()), None),
                                Some(Value::Nil) if t.len() > 2 => (Some(Value::tuple(t[..t.len() - 1].to_vec())), None),
                                _ => (Some(v.clone()), None),
                            },
                            _ => (Some(v.clone()), None),
                        };
                        let ss = u.op_succs(op);
                        let (s, x) = match err {
                            Some(e) => {
                                propagating = true;
                                (&ss[1], e)
                            }
                            None => (&ss[0], value.unwrap_or(Value::Nil)),
                        };
                        vals[u.args_of(s.block)[0] as usize] = Some(EV::V(x));
                        next = Some(s.block);
                    }
                    Kind::Cf(Cf::NoMatch) => return Err(Stop::Runtime { msg: fogu_core::runtime::ops::ERR_MATCH.to_string(), line }),
                    Kind::Cf(Cf::Ret) => {
                        let out: Vec<EV> = u.wide(op).iter().map(|v| get(vals, *v)).collect();
                        return Ok((out, propagating, line));
                    }
                    Kind::Core(o) => match o {
                        Core::ConstInt | Core::ConstFloat | Core::ConstBool | Core::ConstNil | Core::ConstStr => {
                            vals[res[0] as usize] = Some(EV::V(sem::constant(u, op).unwrap()));
                        }
                        Core::GlobalGet => {
                            let name = u.name_of(op.a);
                            let v = match self.globals.get(name) {
                                Some(v) => v.clone(),
                                None => match self.natives.get(name) {
                                    Some(n) => EV::V(n.clone()),
                                    None => return Err(fail(format!("undefined variable '{}'", name))),
                                },
                            };
                            vals[res[0] as usize] = Some(v);
                        }
                        Core::GlobalSet => {
                            self.globals.insert(u.name_of(op.a).to_string(), get(vals, op.b));
                        }
                        Core::CellNew => vals[res[0] as usize] = Some(EV::Cell(Rc::new(RefCell::new(get(vals, op.a))))),
                        Core::CellGet => {
                            let EV::Cell(c) = get(vals, op.a) else { return harness("cell.get of something that is not a cell") };
                            let v = c.borrow().clone();
                            vals[res[0] as usize] = Some(v);
                        }
                        Core::CellSet => {
                            let EV::Cell(c) = get(vals, op.a) else { return harness("cell.set of something that is not a cell") };
                            *c.borrow_mut() = get(vals, op.b);
                        }
                        Core::Closure => {
                            let w = u.wide(op);
                            let caps = w[1..].iter().map(|v| get(vals, *v)).collect();
                            vals[res[0] as usize] = Some(EV::Clos(Rc::new(Clos { unit: w[0] as usize, caps })));
                        }
                        Core::Call => {
                            let w = u.wide(op);
                            let callee = get(vals, w[0]);
                            let args = w[1..].iter().map(|v| get(vals, *v)).collect();
                            vals[res[0] as usize] = Some(self.call(&callee, args, line)?);
                        }
                        Core::CallNative => {
                            let w = u.wide(op);
                            let args: Vec<EV> = w[1..].iter().map(|v| get(vals, *v)).collect();
                            vals[res[0] as usize] = Some(self.native(u.name_of(w[0]), &args, line)?);
                        }
                        Core::TupleMake => {
                            let items: Vec<Value> = u.wide(op).iter().map(|v| plain(&get(vals, *v))).collect::<Res<_>>()?;
                            vals[res[0] as usize] = Some(EV::V(Value::tuple(items)));
                        }
                        Core::Unpack => {
                            let v = plain(&get(vals, op.a))?;
                            let n = (op.b & !UNPACK_LITERAL) as usize;
                            let items = destructure(&v, op.b & UNPACK_LITERAL != 0, n);
                            for (r, x) in res.iter().zip(items) {
                                vals[*r as usize] = Some(EV::V(x));
                            }
                        }
                        Core::ErrorTrace => {
                            let Value::Error(e) = plain(&get(vals, op.a))? else { return harness("error.trace of something that is not an error") };
                            let mut trace = e.trace.clone();
                            trace.push(format!("{}:{}", u.file, line));
                            vals[res[0] as usize] = Some(EV::V(Value::Error(Rc::new(ErrorValue { message: e.message.clone(), cause: e.cause.clone(), trace }))));
                        }
                        Core::DeferPush => {
                            let w = u.wide(op);
                            deferred.push(Deferred::Call(get(vals, w[0]), w[1..].iter().map(|v| get(vals, *v)).collect()));
                        }
                        Core::DeferPushMethod => {
                            let w = u.wide(op);
                            let recv = plain(&get(vals, w[1]))?;
                            let args: Vec<Value> = w[2..].iter().map(|v| plain(&get(vals, *v))).collect::<Res<_>>()?;
                            deferred.push(Deferred::Method(recv, u.name_of(w[0]).to_string(), args));
                        }
                        Core::RangeBounds => match (plain(&get(vals, op.a))?, plain(&get(vals, op.b))?) {
                            (Value::Int(a), Value::Int(b)) => {
                                vals[res[0] as usize] = Some(EV::V(Value::Int(a)));
                                vals[res[1] as usize] = Some(EV::V(Value::Int(b)));
                            }
                            _ => return Err(fail("range '..' requires integers".into())),
                        },
                        // the text of each part as `str` gives it, joined
                        Core::Template => {
                            let mut text = String::new();
                            for v in u.wide(op) {
                                match plain(&self.native("str", &[get(vals, *v)], line)?)? {
                                    Value::Str(s) => text.push_str(s.as_str()),
                                    _ => return harness("'str' gave something that is not a text"),
                                }
                            }
                            vals[res[0] as usize] = Some(EV::V(Value::Str(text.into())));
                        }
                        Core::ListMake => {
                            let items: Vec<Value> = u.wide(op).iter().map(|v| plain(&get(vals, *v))).collect::<Res<_>>()?;
                            vals[res[0] as usize] = Some(EV::V(Value::List(std::rc::Rc::new(std::cell::RefCell::new(items)))));
                        }
                        Core::MapMake => {
                            let map = Value::Map(Default::default());
                            for kv in u.wide(op).chunks(2) {
                                let Value::Str(k) = plain(&get(vals, kv[0]))? else { return harness("a map literal whose key is not a text") };
                                let x = plain(&get(vals, kv[1]))?;
                                if let Value::Map(m) = &map {
                                    m.borrow_mut().insert(k, x);
                                }
                            }
                            vals[res[0] as usize] = Some(EV::V(map));
                        }
                        // (the reference evaluator runs without a deadline)
                        Core::CancelPoint => {}
                        Core::Annot => return harness("type annotations are not run by the reference evaluator (they are tested inside fogu, with FOGU_FIR=1)"),
                        Core::Index | Core::CallMethod | Core::Elem | Core::IndexSet => return harness("lists are not run by the reference evaluator (they are tested inside fogu, with FOGU_FIR=1)"),
                        _ => {
                            let a = plain(&get(vals, op.a))?;
                            let b = if kind.shape() == Shape::Fixed(2) { Some(plain(&get(vals, op.b))?) } else { None };
                            let v = sem::core_pure(o, a, b).expect("an op without a meaning").map_err(fail)?;
                            vals[res[0] as usize] = Some(EV::V(v));
                        }
                    },
                    Kind::Num(o) => {
                        use fogu_core::runtime::ast::BinaryOp as B;
                        let bin = |vals: &[Option<EV>], b: B| -> Res<EV> {
                            // typed operands through the interpreter's own arithmetic
                            eval_binary(plain(&get(vals, op.a))?, b, plain(&get(vals, op.b))?).map(EV::V).map_err(|msg| Stop::Runtime { msg, line })
                        };
                        let v = match o {
                            Num::ListLen | Num::ListGetI | Num::ListGetF | Num::ListGetB | Num::ListPushI | Num::ListPushF | Num::ListPushB | Num::SnapGetI | Num::SnapGetF | Num::SnapGetB => {
                                return harness("lists are not run by the reference evaluator (they are tested inside fogu, with FOGU_FIR=1)");
                            }
                            Num::VList | Num::VMap | Num::ListPushV | Num::MapSetV | Num::SnapPkGetI | Num::SnapPkGetF | Num::SnapPkGetB | Num::ListPushChkI | Num::ListPushChkF | Num::SnapGetS | Num::SLen | Num::ListPushS | Num::MapLen | Num::MapGetI | Num::MapGetF | Num::MapGetB | Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS => {
                                return harness("lists and maps are not run by the reference evaluator (they are tested inside fogu, with FOGU_FIR=1)");
                            }
                            // texts: what the interpreter's own `str` and `+` give
                            Num::SConst => EV::V(sem::constant(u, op).unwrap()),
                            Num::SCat => bin(vals, B::Add)?,
                            Num::SFromI | Num::SFromF | Num::SFromB => self.native("str", &[get(vals, op.a)], line)?,
                            Num::IConst | Num::FConst | Num::BConst => EV::V(sem::constant(u, op).unwrap()),
                            Num::IAddOvf | Num::FAdd => bin(vals, B::Add)?,
                            Num::ISubOvf | Num::FSub => bin(vals, B::Sub)?,
                            Num::IMulOvf | Num::FMul => bin(vals, B::Mul)?,
                            // unchecked: proved to fit. The evaluator still checks, so a wrong proof shows
                            Num::IAdd | Num::ISub | Num::IMul => {
                                let b = match o {
                                    Num::IAdd => B::Add,
                                    Num::ISub => B::Sub,
                                    _ => B::Mul,
                                };
                                match bin(vals, b) {
                                    Ok(v) => v,
                                    Err(Stop::Runtime { .. }) => return harness("an unchecked op overflowed: its range proof is wrong"),
                                    Err(h) => return Err(h),
                                }
                            }
                            Num::IDiv | Num::FDiv => bin(vals, B::Div)?,
                            Num::IRem | Num::FRem => bin(vals, B::Rem)?,
                            Num::IPow | Num::FPow => bin(vals, B::Pow)?,
                            Num::ICmpEq | Num::FCmpEq | Num::BCmpEq => bin(vals, B::Eq)?,
                            Num::ICmpNe | Num::FCmpNe | Num::BCmpNe => bin(vals, B::Ne)?,
                            Num::ICmpLt | Num::FCmpLt => bin(vals, B::Lt)?,
                            Num::ICmpLe | Num::FCmpLe => bin(vals, B::Le)?,
                            Num::ICmpGt | Num::FCmpGt => bin(vals, B::Gt)?,
                            Num::ICmpGe | Num::FCmpGe => bin(vals, B::Ge)?,
                            Num::INegOvf | Num::FNeg => EV::V(sem::neg(plain(&get(vals, op.a))?).map_err(fail)?),
                            Num::IToF => match get(vals, op.a) {
                                EV::V(Value::Int(n)) => EV::V(Value::Float(n as f64)),
                                _ => return harness("i.to_f of something that is not an int"),
                            },
                            Num::IRange | Num::IConv | Num::FToISat | Num::FF32 | Num::CallTyped | Num::CallFn | Num::FSqrt | Num::FAbs | Num::FFloor | Num::FCeil | Num::FTrunc | Num::FRound | Num::FToI | Num::BToI | Num::IAbs | Num::IMin | Num::IMax | Num::FCall1 | Num::FCall2 | Num::FRandom => {
                                return harness("natives resolved by the runtime are not run by the reference evaluator (they are tested inside fogu, with FOGU_FIR=1)");
                            }
                            Num::CancelPoint => EV::V(Value::Nil),
                            Num::IAnd => bin(vals, B::BitAnd)?,
                            Num::IOr => bin(vals, B::BitOr)?,
                            Num::IXor => bin(vals, B::BitXor)?,
                            Num::IShl => bin(vals, B::Shl)?,
                            Num::IShr => bin(vals, B::Shr)?,
                            Num::INot => EV::V(sem::core_pure(Core::BitNot, plain(&get(vals, op.a))?, None).unwrap().map_err(|msg| Stop::Runtime { msg, line })?),
                            Num::BNot => EV::V(Value::Bool(!matches!(get(vals, op.a), EV::V(Value::Bool(true))))),
                            Num::CallSelf => {
                                let args: Vec<EV> = u.wide(op).iter().map(|v| get(vals, *v)).collect();
                                let mut out = self.exec(u, args, Vec::new())?;
                                out.pop().unwrap_or(EV::V(Value::Nil))
                            }
                            Num::CallNative => {
                                let w = u.wide(op);
                                let args: Vec<EV> = w[1..].iter().map(|v| get(vals, *v)).collect();
                                self.native(u.name_of(w[0]), &args, line)?
                            }
                        };
                        if let Some(r) = res.first() {
                            vals[*r as usize] = Some(v);
                        }
                    }
                }
            }
            let _ = g;
            block = next.expect("a block without a terminator");
        }
    }
}
