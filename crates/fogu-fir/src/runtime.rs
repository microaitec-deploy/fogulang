//! FIR inside the runtime (docs/architecture/fir-prototype.md §15): the
//! compiler the runtime's JIT asks first for a numeric function, when
//! `FOGU_FIR=1` installed it. The function is lowered to `fir.core`, run
//! through the passes, specialized to `fir.num` for the argument types and
//! compiled; anything FIR does not take is left to the runtime's JIT.

use crate::codegen::Native;
use crate::ir::Ty;
use crate::lower::{self, ModuleContext, NATIVES};
use crate::num::{self, Facts};
use crate::passes;
use fogu_core::runtime::value::{FnValue, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

thread_local! {
    /// One generator per interpreter thread (and per stack-limit address).
    static NATIVE: RefCell<Option<(usize, Native)>> = const { RefCell::new(None) };
}

/// Installs FIR as the first compiler of the runtime's JIT.
pub fn install() {
    fogu_core::runtime::jit::set_alt_compiler(compile);
}

fn compile(f: &Rc<FnValue>, tys: &[u8], limit_addr: usize, line_offset: i32) -> Option<(usize, u8)> {
    let env = f.closure.as_ref()?;
    // the natives a unit calls by name must be the natives: a program that
    // redefines `print` makes the name its own
    let mut names = HashSet::new();
    for n in NATIVES {
        if !matches!(env.borrow().get(n), Some(Value::NativeFn(_))) {
            names.insert(n.to_string());
        }
    }
    // a call of the function through its own name is a call of itself only
    // while that binding holds it (the JIT forgets everything when it changes)
    let self_stable = matches!(env.borrow().get(&f.name), Some(Value::Fn(g)) if Rc::ptr_eq(&g, f));
    let file = f.module.as_deref().unwrap_or("<fn>").to_string();
    let ctx = ModuleContext { file, names };
    let group = lower::lower_body(&f.name, &f.params, &f.body, &ctx).ok()?;
    let check = cfg!(debug_assertions);
    if check {
        crate::verify::group(&group).ok()?;
    }
    let group = passes::optimize(&group, check).ok()?;
    let params: Vec<Ty> = tys
        .iter()
        .map(|t| match t {
            1 => Some(Ty::Int),
            2 => Some(Ty::Float),
            3 => Some(Ty::Bool),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let unit = num::specialize(&group, 0, &Facts { params, self_stable }, check).ok()?;
    let ret = match unit.results.first()? {
        Ty::Int => 1,
        Ty::Float => 2,
        Ty::Bool => 3,
        _ => return None,
    };
    NATIVE.with(|n| {
        let mut n = n.borrow_mut();
        if !matches!(&*n, Some((at, _)) if *at == limit_addr) {
            *n = Some((limit_addr, Native::for_runtime(limit_addr, line_offset).ok()?));
        }
        let code = n.as_mut()?.1.compile(&unit).ok()?;
        Some((code.addr, ret))
    })
}
