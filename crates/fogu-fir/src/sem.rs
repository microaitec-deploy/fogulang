//! The meaning of the ops, taken from the interpreter itself: `eval_binary`,
//! `destructure`, `ops.rs`, `Value::is_truthy`. Shared by the fold pass, its
//! check and the reference evaluator, so none of them has a semantics of its own.

use crate::ir::*;
use fogu_core::runtime::ast::BinaryOp;
use fogu_core::runtime::interpreter::eval_binary;
use fogu_core::runtime::ops;
use fogu_core::runtime::value::Value;

pub fn binop(o: Core) -> Option<BinaryOp> {
    Some(match o {
        Core::Add => BinaryOp::Add,
        Core::Sub => BinaryOp::Sub,
        Core::Mul => BinaryOp::Mul,
        Core::Div => BinaryOp::Div,
        Core::Rem => BinaryOp::Rem,
        Core::Pow => BinaryOp::Pow,
        Core::Eq => BinaryOp::Eq,
        Core::Ne => BinaryOp::Ne,
        Core::Lt => BinaryOp::Lt,
        Core::Le => BinaryOp::Le,
        Core::Gt => BinaryOp::Gt,
        Core::Ge => BinaryOp::Ge,
        Core::BitAnd => BinaryOp::BitAnd,
        Core::BitOr => BinaryOp::BitOr,
        Core::BitXor => BinaryOp::BitXor,
        Core::Shl => BinaryOp::Shl,
        Core::Shr => BinaryOp::Shr,
        _ => return None,
    })
}

/// `-x`, as `Interpreter::eval_unary` (which takes an expression, so its few
/// lines for ints and floats are repeated here; step 1 shares them).
pub fn neg(v: Value) -> Result<Value, String> {
    match v {
        Value::Int(n) => n.checked_neg().map(Value::Int).ok_or_else(|| ops::ERR_OVERFLOW.to_string()),
        Value::Float(n) => Ok(Value::Float(-n)),
        Value::Duration(n) => n.checked_neg().map(Value::Duration).ok_or_else(|| ops::ERR_OVERFLOW.to_string()),
        other => Err(format!("operator '-' not applicable to '{}'", other.type_name())),
    }
}

/// A `fir.core` op with one or two operands and no effect but failing.
pub fn core_pure(o: Core, a: Value, b: Option<Value>) -> Option<Result<Value, String>> {
    Some(match o {
        Core::Neg => neg(a),
        Core::Not => Ok(Value::Bool(!a.is_truthy())),
        // (as `Interpreter::eval_unary`)
        Core::BitNot => match a {
            Value::Int(n) => Ok(Value::Int(!n)),
            other => Err(format!("operator '~' not applicable to '{}'", other.type_name())),
        },
        Core::Truthy => Ok(Value::Bool(a.is_truthy())),
        Core::IsNil => Ok(Value::Bool(matches!(a, Value::Nil))),
        _ => eval_binary(a, binop(o)?, b?),
    })
}

/// The value of a constant op of the unit.
pub fn constant(u: &Unit, op: &Op) -> Option<Value> {
    Some(match op.kind() {
        Kind::Core(Core::ConstNil) => Value::Nil,
        Kind::Core(Core::ConstBool) | Kind::Num(Num::BConst) => Value::Bool(op.a != 0),
        Kind::Core(Core::ConstInt | Core::ConstFloat | Core::ConstStr) | Kind::Num(Num::IConst | Num::FConst | Num::SConst) => match &u.consts[op.a as usize] {
            Const::Int(n) => Value::Int(*n),
            Const::Float(x) => Value::Float(*x),
            Const::Str(s) => Value::str(&**s),
        },
        _ => return None,
    })
}

/// The constant a value is, when the op that defines it is a constant.
pub fn constant_value(u: &Unit, v: ValueId) -> Option<Value> {
    let info = &u.values[v as usize];
    if info.origin != Origin::Result {
        return None;
    }
    constant(u, &u.ops[info.producer as usize])
}

/// What a pure `fir.core` op gives when all its operands are constants.
pub fn fold(u: &Unit, op: &Op) -> Option<Result<Value, String>> {
    let Kind::Core(o) = op.kind() else { return None };
    match op.kind().shape() {
        Shape::Fixed(1) => core_pure(o, constant_value(u, op.a)?, None),
        Shape::Fixed(_) => core_pure(o, constant_value(u, op.a)?, Some(constant_value(u, op.b)?)),
        _ => None,
    }
}

pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x.to_bits() == y.to_bits(),
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Nil, Value::Nil) => true,
        (Value::Str(x), Value::Str(y)) => **x == **y,
        _ => false,
    }
}
