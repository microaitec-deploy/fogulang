//! The effects of every op, and on what (docs/architecture/fir-prototype.md §7).

use crate::ir::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffectKind {
    Read,
    Write,
    Alloc,
    MayFail,
    Sync,
    Io,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource {
    None,
    /// a cell of known identity
    Cell(ValueId),
    /// a module binding (an index into the unit's names)
    Global(u32),
    Console,
    Scheduler,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Effect {
    pub kind: EffectKind,
    pub res: Resource,
}

const fn e(kind: EffectKind, res: Resource) -> Effect {
    Effect { kind, res }
}

/// What a call may do when nothing is known about its callee.
pub const CALL: [Effect; 4] = [e(EffectKind::Read, Resource::Unknown), e(EffectKind::Write, Resource::Unknown), e(EffectKind::Io, Resource::Unknown), e(EffectKind::MayFail, Resource::None)];

/// The effects of an op of a unit (an empty list: pure).
pub fn of(u: &Unit, op: &Op) -> Vec<Effect> {
    use EffectKind::*;
    let fail = e(MayFail, Resource::None);
    let alloc = e(Alloc, Resource::None);
    match op.kind() {
        Kind::Cf(Cf::NoMatch) => vec![fail],
        Kind::Cf(_) => Vec::new(),
        Kind::Core(o) => match o {
            Core::ConstInt | Core::ConstFloat | Core::ConstBool | Core::ConstNil | Core::ConstStr => Vec::new(),
            Core::Eq | Core::Ne | Core::Not | Core::Truthy | Core::IsNil | Core::Unpack => Vec::new(),
            Core::Lt | Core::Le | Core::Gt | Core::Ge | Core::RangeBounds => vec![fail],
            Core::Add | Core::Sub | Core::Mul | Core::Div | Core::Rem | Core::Pow | Core::BitAnd | Core::BitOr | Core::BitXor | Core::Shl | Core::Shr | Core::Neg | Core::BitNot => vec![fail, alloc],
            Core::GlobalGet => vec![e(Read, Resource::Global(op.a)), fail],
            Core::GlobalSet => vec![e(Write, Resource::Global(op.a)), fail],
            Core::CellNew | Core::Closure | Core::TupleMake | Core::ErrorTrace => vec![alloc],
            Core::CellGet => vec![e(Read, cell(u, op.a))],
            Core::CellSet => vec![e(Write, cell(u, op.a))],
            Core::Call | Core::CallMethod => CALL.to_vec(),
            Core::Index => vec![e(Read, Resource::Unknown), fail],
            Core::Elem => vec![fail],
            Core::Template | Core::ListMake | Core::MapMake => vec![alloc],
            Core::Annot => vec![fail, alloc],
            Core::CancelPoint => vec![fail],
            Core::IndexSet => vec![e(Write, Resource::Unknown), fail],
            Core::CallNative => native(u.name_of(u.wide(op)[0])),
            Core::DeferPush | Core::DeferPushMethod => Vec::new(),
        },
        Kind::Num(o) => match o {
            Num::IAddOvf | Num::ISubOvf | Num::IMulOvf | Num::INegOvf | Num::IDiv | Num::IRem | Num::IPow | Num::IShl | Num::IShr | Num::IAbs | Num::FToI | Num::IRange | Num::IConv | Num::CancelPoint => vec![fail],
            Num::CallTyped => vec![e(Read, Resource::Unknown), e(Write, Resource::Unknown), e(Io, Resource::Unknown), fail],
            Num::FRandom => vec![e(Write, Resource::Unknown)],
            Num::CallSelf | Num::CallFn => CALL.to_vec(),
            Num::ListLen => vec![e(Read, Resource::Unknown)],
            Num::ListGetI | Num::ListGetF | Num::ListGetB => vec![e(Read, Resource::Unknown), fail],
            Num::SnapGetI | Num::SnapGetF | Num::SnapGetB | Num::SnapGetS | Num::SnapPkGetI | Num::SnapPkGetF | Num::SnapPkGetB => vec![fail],
            Num::ListPushChkI | Num::ListPushChkF => vec![e(Write, Resource::Unknown), fail],
            Num::ListPushI | Num::ListPushF | Num::ListPushB | Num::ListPushS | Num::ListPushV | Num::MapSetV => vec![e(Write, Resource::Unknown)],
            Num::VList | Num::VMap => vec![alloc],
            Num::MapLen | Num::MapGetI | Num::MapGetF | Num::MapGetB => vec![e(Read, Resource::Unknown), fail],
            Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS => vec![e(Write, Resource::Unknown)],
            Num::CallNative => native(u.name_of(u.wide(op)[0])),
            _ => Vec::new(),
        },
    }
}

fn native(name: &str) -> Vec<Effect> {
    use EffectKind::*;
    match name {
        "print" => vec![e(Io, Resource::Console)],
        "error" => vec![e(Alloc, Resource::None), e(MayFail, Resource::None)],
        "len" => vec![e(Read, Resource::Unknown), e(MayFail, Resource::None)],
        "str" => vec![e(Alloc, Resource::None)],
        _ => CALL.to_vec(),
    }
}

/// Only a cell made in this unit, or received as a capture, has a known identity.
fn cell(u: &Unit, v: ValueId) -> Resource {
    let info = &u.values[v as usize];
    let known = match info.origin {
        Origin::Capture => info.ty == Ty::Cell,
        Origin::Result => u.ops[info.producer as usize].kind() == Kind::Core(Core::CellNew),
        _ => false,
    };
    if known { Resource::Cell(v) } else { Resource::Unknown }
}

/// What every exit of the unit carries: the deferred actions it runs.
pub fn exit(u: &Unit) -> &'static [Effect] {
    if u.defers { &CALL } else { &[] }
}

fn may_alias(a: Resource, b: Resource) -> bool {
    a == Resource::Unknown || b == Resource::Unknown || a == b
}

pub fn conflict(a: &Effect, b: &Effect) -> bool {
    use EffectKind::*;
    match (a.kind, b.kind) {
        (Write, Read | Write) | (Read, Write) => may_alias(a.res, b.res),
        (Io, Io) => may_alias(a.res, b.res),
        (Sync, Sync) => true,
        (MayFail, Alloc) | (Alloc, MayFail) => false,
        (MayFail, _) | (_, MayFail) => true,
        _ => false,
    }
}

pub fn conflicts(a: &[Effect], b: &[Effect]) -> bool {
    a.iter().any(|x| b.iter().any(|y| conflict(x, y)))
}

/// May a pass drop the op when its results are unused?
pub fn removable(effects: &[Effect]) -> bool {
    effects.iter().all(|x| x.kind == EffectKind::Alloc)
}
