//! The text form of a unit (docs/architecture/fir-prototype.md §10).
//! The AST carries no column, so a position is `@line`.

use crate::ir::*;
use std::fmt::Write;

pub fn group(g: &Group) -> String {
    let mut out = String::new();
    for (i, u) in g.units.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        unit(g, u, &mut out);
    }
    out
}

fn lit(u: &Unit, i: u32) -> String {
    match &u.consts[i as usize] {
        Const::Int(n) => n.to_string(),
        Const::Float(x) => {
            let s = format!("{}", x);
            if s.contains('.') || s.contains('e') || s.contains("inf") || s.contains("NaN") { s } else { format!("{}.0", s) }
        }
        Const::Str(s) => format!("{:?}", s),
    }
}

fn vals(vs: &[ValueId]) -> String {
    vs.iter().map(|v| format!("%{}", v)).collect::<Vec<_>>().join(", ")
}

fn succ(u: &Unit, s: &Succ) -> String {
    if s.nargs == 0 { format!("^b{}", s.block) } else { format!("^b{}({})", s.block, vals(u.succ_values(s))) }
}

pub fn unit(g: &Group, u: &Unit, out: &mut String) {
    let params: Vec<String> = u
        .params
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}%{}: {}", if (i as u32) < u.n_params { "" } else { "capture " }, p, u.values[*p as usize].ty.name()))
        .collect();
    let results = match u.kind {
        UnitKind::Function => u.results.first().map(|t| t.name()).unwrap_or("any").to_string(),
        UnitKind::Loop => format!("({})", u.results.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ")),
    };
    let kind = if u.kind == UnitKind::Function { "func" } else { "loop" };
    let _ = writeln!(out, "{} @{}({}) -> {}  // {}{}", kind, u.name, params.join(", "), results, u.dialect.name(), if u.defers { ", defers" } else { "" });
    for (bi, b) in u.blocks.iter().enumerate() {
        let args = u.args_of(bi as u32);
        if args.is_empty() {
            let _ = writeln!(out, "^b{}:", bi);
        } else {
            let a: Vec<String> = args.iter().map(|v| format!("%{}: {}", v, u.values[*v as usize].ty.name())).collect();
            let _ = writeln!(out, "^b{}({}):", bi, a.join(", "));
        }
        for oi in b.first..b.end {
            let op = &u.ops[oi as usize];
            let line = u.lines[oi as usize];
            let line = if line == LINE_OUTER { "outer".to_string() } else { line.to_string() };
            let _ = writeln!(out, "  {}{}  @{}", op_text(g, u, op), state_text(u, oi), line);
        }
    }
}

pub fn op_text(g: &Group, u: &Unit, op: &Op) -> String {
    let kind = op.kind();
    let mut s = String::new();
    let res: Vec<ValueId> = u.results(op).collect();
    if !res.is_empty() {
        let _ = write!(s, "{} = ", vals(&res));
    }
    s.push_str(kind.text());
    match kind.shape() {
        Shape::Imm => match kind {
            Kind::Core(Core::ConstNil) => {}
            Kind::Core(Core::ConstBool) | Kind::Num(Num::BConst) => {
                let _ = write!(s, " {}", op.a != 0);
            }
            _ => {
                let _ = write!(s, " {}", lit(u, op.a));
            }
        },
        Shape::Fixed(1) => {
            let _ = write!(s, " %{}", op.a);
        }
        Shape::Fixed(_) => {
            let _ = write!(s, " %{}, %{}", op.a, op.b);
        }
        Shape::Name => {
            let _ = write!(s, " @{}", u.name_of(op.a));
        }
        Shape::NameValue => {
            let _ = write!(s, " @{}, %{}", u.name_of(op.a), op.b);
        }
        Shape::Unpack => {
            let _ = write!(s, " %{}, {}{}", op.a, op.b & !UNPACK_LITERAL, if op.b & UNPACK_LITERAL != 0 { ", literal" } else { "" });
        }
        Shape::Wide(lead) => {
            let w = u.wide(op);
            match (kind, lead) {
                (Kind::Cf(Cf::Ret), _) => {
                    if !w.is_empty() {
                        let _ = write!(s, " {}", vals(w));
                    }
                }
                (Kind::Core(Core::TupleMake), _) => {
                    let _ = write!(s, " {}", vals(w));
                }
                (Kind::Core(Core::Closure), _) => {
                    let name = g.units.get(w[0] as usize).map(|x| x.name.as_str()).unwrap_or("?");
                    let _ = write!(s, " @{} [{}]", name, vals(&w[1..]));
                }
                (Kind::Core(Core::DeferPushMethod), _) => {
                    let _ = write!(s, " %{}, @{}({})", w[1], u.name_of(w[0]), vals(&w[2..]));
                }
                (_, Lead::Value) => {
                    let _ = write!(s, " %{}({})", w[0], vals(&w[1..]));
                }
                (_, Lead::Name) => {
                    let _ = write!(s, " @{}({})", u.name_of(w[0]), vals(&w[1..]));
                }
                _ => {
                    let _ = write!(s, "({})", vals(w));
                }
            }
        }
        Shape::Br => {
            let _ = write!(s, " {}", succ(u, &u.op_succs(op)[0]));
        }
        Shape::CondBr | Shape::Try => {
            let ss = u.op_succs(op);
            let _ = write!(s, " %{}, {}, {}", op.a, succ(u, &ss[0]), succ(u, &ss[1]));
        }
    }
    s
}

/// The frame state of an op, as printed after it: ` state [%1, %2]`.
pub fn state_text(u: &Unit, op: OpId) -> String {
    let st = u.state_of(op);
    if st.is_empty() {
        String::new()
    } else {
        format!(" state [{}]", vals(st))
    }
}
