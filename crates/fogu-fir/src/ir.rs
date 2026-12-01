//! The data model of FIR (docs/architecture/fir-prototype.md §3).
//!
//! A [`Unit`] is the flat, measured form: every op of the unit in one vector,
//! block by block, values in a table of their own. A [`Draft`] is the form a
//! component edits (the lowering builds one, a pass turns a unit into one and
//! back); [`Draft::finish`] renumbers everything densely and returns the maps
//! from old to new ids.

pub type ValueId = u32;
pub type BlockId = u32;
pub type OpId = u32;

/// "No value" / "not mapped".
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Ty {
    Any,
    Nil,
    Bool,
    Int,
    Float,
    Str,
    Tuple,
    Fn,
    Error,
    Cell,
    /// a list a loop holds in a slot (never made, never reassigned by the unit)
    List,
    /// a map a loop holds in a slot (the same rule)
    Map,
    /// a new value: a list or a map a literal makes, handed to exactly one consumer
    Val,
}

impl Ty {
    pub fn name(self) -> &'static str {
        match self {
            Ty::Any => "any",
            Ty::Nil => "nil",
            Ty::Bool => "bool",
            Ty::Int => "int",
            Ty::Float => "float",
            Ty::Str => "str",
            Ty::Tuple => "tuple",
            Ty::Fn => "fn",
            Ty::Error => "error",
            Ty::Cell => "cell",
            Ty::List => "list",
            Ty::Map => "map",
            Ty::Val => "val",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Origin {
    Result,
    BlockArg,
    Param,
    Capture,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    Core,
    Num,
}

impl Dialect {
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Core => "fir.core",
            Dialect::Num => "fir.num",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitKind {
    Function,
    Loop,
}

macro_rules! opcodes {
    ($name:ident { $($v:ident = $text:expr),* $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u16)]
        pub enum $name { $($v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub fn text(self) -> &'static str {
                match self { $($name::$v => $text),* }
            }
        }
    };
}

// Control flow: shared by every dialect.
opcodes!(Cf {
    Br = "br",
    CondBr = "cond_br",
    Ret = "ret",
    Try = "try",
    // the end of a `match` no arm of which matched: the unit fails here
    NoMatch = "no_match",
});

// fir.core: the language.
opcodes!(Core {
    ConstInt = "const.int",
    ConstFloat = "const.float",
    ConstBool = "const.bool",
    ConstNil = "const.nil",
    ConstStr = "const.str",
    Add = "add",
    Sub = "sub",
    Mul = "mul",
    Div = "div",
    Rem = "rem",
    Pow = "pow",
    Eq = "eq",
    Ne = "ne",
    Lt = "lt",
    Le = "le",
    Gt = "gt",
    Ge = "ge",
    BitAnd = "band",
    BitOr = "bor",
    BitXor = "bxor",
    Shl = "shl",
    Shr = "shr",
    Neg = "neg",
    Not = "not",
    BitNot = "bnot",
    Truthy = "truthy",
    // is the value `nil`? (the test of `a ?? b`)
    IsNil = "is_nil",
    GlobalGet = "global.get",
    GlobalSet = "global.set",
    CellNew = "cell.new",
    CellGet = "cell.get",
    CellSet = "cell.set",
    Closure = "closure",
    Call = "call",
    CallNative = "call.native",
    TupleMake = "tuple.make",
    Unpack = "unpack",
    ErrorTrace = "error.trace",
    DeferPush = "defer.push",
    DeferPushMethod = "defer.push.method",
    RangeBounds = "range.bounds",
    Index = "index",
    CallMethod = "call.method",
    // the element of a list snapshot a `for x in list` walks
    Elem = "elem",
    // a text made of the texts of its parts, in order
    Template = "template",
    // `target[index] = value`
    IndexSet = "index.set",
    // the start of a turn of a loop, in a run with a deadline: the run is
    // stopped here when its time is over
    CancelPoint = "cancel.point",
    // a value under a type annotation (`side`): itself, the float an int becomes, or an error
    Annot = "annot",
    // a list literal: a new list of its items
    ListMake = "list.make",
    // a map literal: a new map; the operands are key, value, key, value …
    MapMake = "map.make",
});

// fir.num: what the JIT compiles.
opcodes!(Num {
    IConst = "i.const",
    FConst = "f.const",
    BConst = "b.const",
    // unchecked: a pass proved that the result fits (ranges.rs)
    IAdd = "i.add",
    ISub = "i.sub",
    IMul = "i.mul",
    IAddOvf = "i.add.ovf",
    ISubOvf = "i.sub.ovf",
    IMulOvf = "i.mul.ovf",
    INegOvf = "i.neg.ovf",
    IDiv = "i.div",
    IRem = "i.rem",
    IPow = "i.pow",
    FAdd = "f.add",
    FSub = "f.sub",
    FMul = "f.mul",
    FDiv = "f.div",
    FRem = "f.rem",
    FPow = "f.pow",
    FNeg = "f.neg",
    ICmpEq = "i.cmp.eq",
    ICmpNe = "i.cmp.ne",
    ICmpLt = "i.cmp.lt",
    ICmpLe = "i.cmp.le",
    ICmpGt = "i.cmp.gt",
    ICmpGe = "i.cmp.ge",
    FCmpEq = "f.cmp.eq",
    FCmpNe = "f.cmp.ne",
    FCmpLt = "f.cmp.lt",
    FCmpLe = "f.cmp.le",
    FCmpGt = "f.cmp.gt",
    FCmpGe = "f.cmp.ge",
    BCmpEq = "b.cmp.eq",
    BCmpNe = "b.cmp.ne",
    IToF = "i.to_f",
    BNot = "b.not",
    // what the natives the requester resolved are, for numbers (`math`, `int`,
    // `float`): the same instructions and functions the runtime's JIT uses
    FSqrt = "f.sqrt",
    FAbs = "f.abs",
    FFloor = "f.floor",
    FCeil = "f.ceil",
    FTrunc = "f.trunc",
    FRound = "f.round",
    // a float as an int (toward zero): NaN or out of the range of an int fails
    FToI = "f.to_i",
    BToI = "b.to_i",
    // the absolute value of the smallest int does not fit: it fails
    IAbs = "i.abs",
    IMin = "i.min",
    IMax = "i.max",
    // see `fir.core`: the stack pointer against the limit the runtime's watchdog raises
    CancelPoint = "cancel.point",
    // a sized integer annotation (`side`): the int is in its range, or the unit fails
    IRange = "i.range",
    // `int8(x)` … `uint64(x)`, by the name of the type: the low bits, sign- or
    // zero-extended (Go's conversion); `uint64` of a negative int fails
    IConv = "i.conv",
    // a float as an int, toward zero, without an error (out of range: the nearest int)
    FToISat = "f.to_i.sat",
    // a float rounded to a 32-bit float
    FF32 = "f.f32",
    // a native with a typed entry (`side`): called directly, an effect
    CallTyped = "call.typed",
    // another function of the program, compiled for the types of these
    // arguments (`side`): an effect, and its error is this unit's
    CallFn = "call.fn",
    // a float function of `math`, by name: one float, two floats
    FCall1 = "f.call1",
    FCall2 = "f.call2",
    // the next number of the runtime's generator: an effect
    FRandom = "f.random",
    // bits of an int: `&`, `|`, `^`, `~` cannot fail; a shift by a negative count does
    // (64 or more gives 0, or the sign for `>>`: the interpreter's rule, `ops::int_shl`)
    IAnd = "i.and",
    IOr = "i.or",
    IXor = "i.xor",
    INot = "i.not",
    IShl = "i.shl",
    IShr = "i.shr",
    CallSelf = "call.self",
    CallNative = "call.native",
    // a list held by a loop slot: reads that speculate an element type (they
    // hand the iteration back to the interpreter when it is another), pushes
    ListLen = "list.len",
    ListGetI = "list.get.i",
    ListGetF = "list.get.f",
    ListGetB = "list.get.b",
    ListPushI = "list.push.i",
    ListPushF = "list.push.f",
    ListPushB = "list.push.b",
    SnapGetI = "snap.get.i",
    SnapGetF = "snap.get.f",
    SnapGetB = "snap.get.b",
    // sized lists (`list<int>`, `list<u8>` …): a slot that holds one is read,
    // measured and pushed to with the ops above (the helpers know which kind of
    // list they are given). Two things differ: the snapshot a `for` walks is
    // the compact storage itself, and a push the list's kind may refuse (an int
    // out of the range of a `u8`, a float into ints) is checked — refused, it
    // pushes nothing and the iteration restarts
    SnapPkGetI = "snap.pk.get.i",
    SnapPkGetF = "snap.pk.get.f",
    SnapPkGetB = "snap.pk.get.b",
    ListPushChkI = "list.push.chk.i",
    ListPushChkF = "list.push.chk.f",
    // texts: expressions, not objects. A text is what its op says (a literal,
    // the text of a number, two texts joined) and exists only where an op
    // consumes it; `snap.get.s` is the one text that is a reference, to an
    // element of the snapshot a `for` walks
    SConst = "s.const",
    SCat = "s.cat",
    SFromI = "s.from.i",
    SFromF = "s.from.f",
    SFromB = "s.from.b",
    SnapGetS = "snap.get.s",
    SLen = "s.len",
    ListPushS = "list.push.s",
    // a map held by a loop slot: a read speculates the type of the value (a
    // missing key, another type: back to the interpreter); the key is a text
    MapLen = "map.len",
    MapGetI = "map.get.i",
    MapGetF = "map.get.f",
    MapGetB = "map.get.b",
    MapSetI = "map.set.i",
    MapSetF = "map.set.f",
    MapSetB = "map.set.b",
    MapSetS = "map.set.s",
    // a list or a map a literal makes: a new object. It is built where the
    // one op that takes it is (`list.push.v`, `map.set.v`, an enclosing
    // literal) — once, because the program makes one object
    VList = "v.list",
    VMap = "v.map",
    ListPushV = "list.push.v",
    MapSetV = "map.set.v",
});

/// The kind of an op: its dialect and opcode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Cf(Cf),
    Core(Core),
    Num(Num),
}

impl Kind {
    /// dialect (4 bits) | opcode (12 bits)
    pub fn encode(self) -> u16 {
        match self {
            Kind::Cf(o) => o as u16,
            Kind::Core(o) => (1 << 12) | o as u16,
            Kind::Num(o) => (2 << 12) | o as u16,
        }
    }

    pub fn decode(code: u16) -> Option<Kind> {
        let i = (code & 0x0fff) as usize;
        match code >> 12 {
            0 => Cf::ALL.get(i).map(|o| Kind::Cf(*o)),
            1 => Core::ALL.get(i).map(|o| Kind::Core(*o)),
            2 => Num::ALL.get(i).map(|o| Kind::Num(*o)),
            _ => None,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Kind::Cf(o) => o.text(),
            Kind::Core(o) => o.text(),
            Kind::Num(o) => o.text(),
        }
    }

    pub fn is_terminator(self) -> bool {
        matches!(self, Kind::Cf(_))
    }

    /// How the operands of an op of this kind are stored (§3.7).
    pub fn shape(self) -> Shape {
        use Shape::*;
        match self {
            Kind::Cf(Cf::Br) => Br,
            Kind::Cf(Cf::CondBr) => CondBr,
            Kind::Cf(Cf::Try) => Try,
            Kind::Cf(Cf::Ret | Cf::NoMatch) => Wide(Lead::None),
            Kind::Core(o) => match o {
                Core::ConstInt | Core::ConstFloat | Core::ConstBool | Core::ConstNil | Core::ConstStr => Imm,
                Core::Neg | Core::Not | Core::BitNot | Core::Truthy | Core::IsNil | Core::CellNew | Core::CellGet | Core::ErrorTrace => Fixed(1),
                Core::GlobalGet => Name,
                Core::Annot => NameValue,
                Core::GlobalSet => NameValue,
                Core::Closure => Wide(Lead::Unit),
                Core::Call | Core::DeferPush => Wide(Lead::Value),
                Core::CallNative | Core::DeferPushMethod | Core::CallMethod => Wide(Lead::Name),
                Core::TupleMake | Core::Template | Core::IndexSet | Core::ListMake | Core::MapMake | Core::CancelPoint => Wide(Lead::None),
                Core::Unpack => Unpack,
                _ => Fixed(2),
            },
            Kind::Num(o) => match o {
                Num::IConst | Num::FConst | Num::BConst | Num::SConst => Imm,
                Num::INegOvf | Num::FNeg | Num::IToF | Num::BNot | Num::INot | Num::FSqrt | Num::FAbs | Num::FFloor | Num::FCeil | Num::FTrunc | Num::FRound | Num::FToI | Num::BToI | Num::IAbs | Num::FToISat | Num::FF32 | Num::ListLen | Num::SFromI | Num::SFromF | Num::SFromB | Num::SLen | Num::MapLen => Fixed(1),
                Num::MapSetI | Num::MapSetF | Num::MapSetB | Num::MapSetS | Num::MapSetV | Num::VList | Num::VMap | Num::FRandom | Num::CancelPoint => Wide(Lead::None),
                Num::FCall1 | Num::IRange | Num::IConv => NameValue,
                Num::FCall2 | Num::CallTyped | Num::CallFn => Wide(Lead::Name),
                Num::CallSelf => Wide(Lead::None),
                Num::CallNative => Wide(Lead::Name),
                _ => Fixed(2),
            },
        }
    }
}

/// What the first entry of a wide operand list is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lead {
    /// every entry is a value
    None,
    /// a value (the callee)
    Value,
    /// an index into the unit's name table
    Name,
    /// an index into the group's units
    Unit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// no value operand; `a` is an immediate (a constant, or an index into `consts`)
    Imm,
    /// `n` value operands, in `a` and `b`
    Fixed(u8),
    /// `a`: a name
    Name,
    /// `a`: a name, `b`: a value
    NameValue,
    /// `operands[a .. a + b]`
    Wide(Lead),
    /// `a`: a value; `b`: the number of results, bit 31 set for a list literal
    Unpack,
    /// `a`: one successor
    Br,
    /// `a`: a value; `b`: two successors
    CondBr,
    /// `a`: a value; `b`: two successors, whose single arguments this op defines
    Try,
}

pub const UNPACK_LITERAL: u32 = 1 << 31;

/// The line of an op that is on the line of the statement the unit was made
/// from (a loop the runtime hands over, before the first statement of its
/// body): the runtime knows that line, the unit does not.
pub const LINE_OUTER: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Int(i64),
    Float(f64),
    Str(Box<str>),
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Op {
    /// dialect (4 bits) | opcode (12 bits)
    pub kind: u16,
    /// a cache of the first result's type (the value's own type is the truth)
    pub ty: Ty,
    /// number of results (at most 255)
    pub nres: u8,
    pub a: u32,
    pub b: u32,
    /// layout A: the id of the first result; layout B: the start in `Unit::results_tab`
    pub res: u32,
}

impl Op {
    pub fn kind(&self) -> Kind {
        Kind::decode(self.kind).expect("an op with an unknown kind")
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ValueInfo {
    pub ty: Ty,
    pub origin: Origin,
    pub _pad: u16,
    /// the op (`Result`) or the block (`BlockArg`)
    pub producer: u32,
    /// which result, block argument, parameter or capture
    pub index: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub first: OpId,
    pub end: OpId,
    /// start in `block_args`
    pub args: u32,
    pub nargs: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Succ {
    pub block: BlockId,
    /// start in `succ_args`
    pub args: u32,
    pub nargs: u32,
}

/// One unit: a function or a loop (§3.1).
#[derive(Clone, Debug)]
pub struct Unit {
    pub name: String,
    pub kind: UnitKind,
    pub dialect: Dialect,
    pub file: Box<str>,
    /// explicit parameters (a function's) or live-in variables (a loop's)
    pub n_params: u32,
    pub n_captures: u32,
    /// `Param` values, then `Capture` values
    pub params: Vec<ValueId>,
    /// a function: exactly one; a loop: one per live-out variable
    pub results: Vec<Ty>,
    /// a loop's live-in and live-out variables (indices into `names`)
    pub live_in: Vec<u32>,
    pub live_out: Vec<u32>,
    pub blocks: Vec<Block>,
    pub ops: Vec<Op>,
    pub values: Vec<ValueInfo>,
    pub operands: Vec<u32>,
    pub block_args: Vec<ValueId>,
    pub succs: Vec<Succ>,
    pub succ_args: Vec<ValueId>,
    /// layout B only
    pub results_tab: Vec<ValueId>,
    pub consts: Vec<Const>,
    /// the line of each op (the AST carries no column)
    pub lines: Vec<u32>,
    pub names: Vec<Box<str>>,
    pub defers: bool,
    /// what the requester knows of each parameter's range (a fact of a `fir.num` unit; empty: nothing)
    pub param_ranges: Vec<Option<(i64, i64)>>,
    /// what some names of the unit stand for beyond their text (an annotation, a typed native)
    pub side: Vec<(u32, Side)>,
    /// the frame states (§16.5), by op: where the state of an op that may stop starts in `state_vals`
    pub states: Vec<State>,
    pub state_vals: Vec<ValueId>,
}

/// What a name of the unit stands for, when an op needs more than its text.
#[derive(Clone, Debug)]
pub enum Side {
    /// a type annotation: the type, where it stands (0 a declaration, 1 a
    /// parameter, 2 the result of a function) and the name the error gives
    Annot { ty: fogu_core::runtime::ast::TypeExpr, site: u8, name: String },
    /// a native with a typed entry, called directly (`runtime::value::TypedNative`)
    Typed { entry: usize, params: Vec<Ty>, ret: Ty, fallible: bool },
    /// another function of the program, compiled for these argument types:
    /// `spec` names its code to the code generator
    Fn { spec: u32, params: Vec<Ty>, ret: Ty },
}

/// The frame state of one op: the value, at that op, of each variable the
/// loop carries (in the order of `Unit::live_out`).
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub op: OpId,
    /// start in `state_vals`
    pub at: u32,
    pub n: u32,
}

impl Unit {
    /// Does the op leave at the op when it fails ("stop"), with its frame
    /// state? Otherwise, if it leaves, the iteration restarts.
    pub fn stops(&self, op: OpId) -> bool {
        self.states.binary_search_by_key(&op, |s| s.op).is_ok()
    }

    /// What the name stands for (`side`).
    pub fn side_of(&self, name: u32) -> Option<&Side> {
        self.side.iter().find(|(n, _)| *n == name).map(|(_, s)| s)
    }

    /// The frame state of an op that stops (empty too when the loop carries no variable).
    pub fn state_of(&self, op: OpId) -> &[ValueId] {
        match self.states.binary_search_by_key(&op, |s| s.op) {
            Ok(i) => {
                let s = &self.states[i];
                &self.state_vals[s.at as usize..(s.at + s.n) as usize]
            }
            Err(_) => &[],
        }
    }


    /// The results of an op, in order (§3.4). The only way to reach them.
    #[cfg(not(feature = "results-table"))]
    pub fn results(&self, op: &Op) -> impl Iterator<Item = ValueId> + '_ {
        op.res..op.res + op.nres as u32
    }

    #[cfg(feature = "results-table")]
    pub fn results(&self, op: &Op) -> impl Iterator<Item = ValueId> + '_ {
        self.results_tab[op.res as usize..op.res as usize + op.nres as usize].iter().copied()
    }

    pub fn result(&self, op: &Op, i: usize) -> ValueId {
        self.results(op).nth(i).expect("an op without that result")
    }

    pub fn wide(&self, op: &Op) -> &[u32] {
        &self.operands[op.a as usize..op.a as usize + op.b as usize]
    }

    /// The wide operands of an op, or nothing when it has none.
    pub fn wide_or_empty(&self, op: &Op) -> &[u32] {
        if matches!(op.kind().shape(), Shape::Wide(_)) { self.wide(op) } else { &[NONE; 1][..0] }
    }

    /// The values a wide op uses (without its leading name or unit).
    pub fn wide_values(&self, op: &Op) -> &[u32] {
        let w = self.wide(op);
        match op.kind().shape() {
            Shape::Wide(Lead::Name) | Shape::Wide(Lead::Unit) => &w[1..],
            _ => w,
        }
    }

    pub fn op_succs(&self, op: &Op) -> &[Succ] {
        match op.kind().shape() {
            Shape::Br => &self.succs[op.a as usize..op.a as usize + 1],
            Shape::CondBr | Shape::Try => &self.succs[op.b as usize..op.b as usize + 2],
            _ => &[],
        }
    }

    pub fn succ_values(&self, s: &Succ) -> &[ValueId] {
        &self.succ_args[s.args as usize..(s.args + s.nargs) as usize]
    }

    pub fn args_of(&self, b: BlockId) -> &[ValueId] {
        let b = &self.blocks[b as usize];
        &self.block_args[b.args as usize..(b.args + b.nargs) as usize]
    }

    /// Every value the op uses: its operands and what its successors pass.
    pub fn uses(&self, op: &Op, out: &mut Vec<ValueId>) {
        out.clear();
        match op.kind().shape() {
            Shape::Imm | Shape::Name | Shape::Br => {}
            Shape::Fixed(1) | Shape::Unpack | Shape::CondBr | Shape::Try => out.push(op.a),
            Shape::Fixed(_) => {
                out.push(op.a);
                out.push(op.b);
            }
            Shape::NameValue => out.push(op.b),
            Shape::Wide(_) => out.extend_from_slice(self.wide_values(op)),
        }
        for s in self.op_succs(op) {
            out.extend_from_slice(self.succ_values(s));
        }
    }

    /// Every value the op needs: what it uses, and its frame state.
    pub fn all_uses(&self, op: OpId, out: &mut Vec<ValueId>) {
        self.uses(&self.ops[op as usize], out);
        out.extend_from_slice(self.state_of(op));
    }

    /// The blocks in reverse post-order: a block after the blocks that dominate it.
    pub fn rpo(&self) -> Vec<BlockId> {
        fn dfs(u: &Unit, b: u32, seen: &mut [bool], order: &mut Vec<u32>) {
            seen[b as usize] = true;
            for s in u.op_succs(u.terminator(b)) {
                if !seen[s.block as usize] {
                    dfs(u, s.block, seen, order);
                }
            }
            order.push(b);
        }
        let mut order = Vec::new();
        let mut seen = vec![false; self.blocks.len()];
        dfs(self, 0, &mut seen, &mut order);
        order.reverse();
        order
    }

    /// `dom[b][d]`: block `d` dominates block `b`.
    pub fn dominators(&self) -> Vec<Vec<bool>> {
        let n = self.blocks.len();
        let mut preds: Vec<Vec<u32>> = vec![Vec::new(); n];
        for b in 0..n as u32 {
            for s in self.op_succs(self.terminator(b)) {
                preds[s.block as usize].push(b);
            }
        }
        let mut dom = vec![vec![true; n]; n];
        dom[0] = vec![false; n];
        dom[0][0] = true;
        let mut changed = true;
        while changed {
            changed = false;
            for b in 1..n {
                let mut new = vec![true; n];
                for p in &preds[b] {
                    for (x, d) in new.iter_mut().zip(&dom[*p as usize]) {
                        *x = *x && *d;
                    }
                }
                new[b] = true;
                if new != dom[b] {
                    dom[b] = new;
                    changed = true;
                }
            }
        }
        dom
    }

    /// The block in which each value is defined.
    pub fn def_blocks(&self) -> Vec<BlockId> {
        let mut at = vec![0u32; self.values.len()];
        for (bi, b) in self.blocks.iter().enumerate() {
            for a in self.args_of(bi as u32) {
                at[*a as usize] = bi as u32;
            }
            for oi in b.first..b.end {
                for r in self.results(&self.ops[oi as usize]) {
                    at[r as usize] = bi as u32;
                }
            }
        }
        at
    }

    pub fn terminator(&self, b: BlockId) -> &Op {
        &self.ops[self.blocks[b as usize].end as usize - 1]
    }

    pub fn name_of(&self, i: u32) -> &str {
        &self.names[i as usize]
    }

    /// The memory this unit holds, in bytes: (ops, values, everything).
    pub fn bytes(&self) -> (usize, usize, usize) {
        use std::mem::size_of;
        let ops = self.ops.len() * size_of::<Op>();
        let values = self.values.len() * size_of::<ValueInfo>();
        let side = self.operands.len() * 4
            + self.block_args.len() * 4
            + self.succs.len() * size_of::<Succ>()
            + self.succ_args.len() * 4
            + self.results_tab.len() * 4
            + self.states.len() * size_of::<State>()
            + self.state_vals.len() * 4
            + self.blocks.len() * size_of::<Block>()
            + self.lines.len() * 4
            + self.params.len() * 4
            + self.consts.iter().map(|c| size_of::<Const>() + if let Const::Str(s) = c { s.len() } else { 0 }).sum::<usize>()
            + self.names.iter().map(|n| size_of::<Box<str>>() + n.len()).sum::<usize>();
        (ops, values, ops + values + side)
    }
}

/// A unit and the units of the functions nested in it (§3.1). `units[0]` is
/// the one that was asked for.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub units: Vec<Unit>,
}

// ---------------------------------------------------------------------------
// The editable form
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DSucc {
    pub block: usize,
    pub args: Vec<ValueId>,
}

#[derive(Clone, Debug)]
pub struct DOp {
    pub kind: Kind,
    pub a: u32,
    pub b: u32,
    pub wide: Vec<u32>,
    pub succs: Vec<DSucc>,
    pub res: Vec<ValueId>,
    /// the op leaves at the op when it fails, handing over its frame state (§16.5)
    pub stops: bool,
    /// the frame state: the value of each variable the loop carries (none when it carries none)
    pub state: Vec<ValueId>,
    pub line: u32,
    /// the op of the unit this draft was made from (`NONE` for a new op)
    pub origin: u32,
}

impl DOp {
    pub fn new(kind: Kind, line: u32) -> Self {
        DOp { kind, a: NONE, b: NONE, wide: Vec::new(), succs: Vec::new(), res: Vec::new(), stops: false, state: Vec::new(), line, origin: NONE }
    }

    /// Calls `f` on every value the op uses (operands, successor arguments, then its frame state).
    pub fn for_each_use(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self.kind.shape() {
            Shape::Imm | Shape::Name | Shape::Br => {}
            Shape::Fixed(1) | Shape::Unpack | Shape::CondBr | Shape::Try => f(&mut self.a),
            Shape::Fixed(_) => {
                f(&mut self.a);
                f(&mut self.b);
            }
            Shape::NameValue => f(&mut self.b),
            Shape::Wide(lead) => {
                let skip = usize::from(matches!(lead, Lead::Name | Lead::Unit));
                for v in self.wide.iter_mut().skip(skip) {
                    f(v);
                }
            }
        }
        for s in &mut self.succs {
            for v in &mut s.args {
                f(v);
            }
        }
        for v in &mut self.state {
            f(v);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DBlock {
    pub args: Vec<ValueId>,
    pub ops: Vec<DOp>,
    pub dead: bool,
    /// the block of the unit this draft was made from (`NONE` for a new block)
    pub origin: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DValue {
    pub ty: Ty,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub name: String,
    pub kind: UnitKind,
    pub dialect: Dialect,
    pub file: Box<str>,
    pub n_params: u32,
    pub n_captures: u32,
    pub params: Vec<ValueId>,
    pub results: Vec<Ty>,
    pub live_in: Vec<u32>,
    pub live_out: Vec<u32>,
    pub blocks: Vec<DBlock>,
    pub values: Vec<DValue>,
    pub consts: Vec<Const>,
    pub names: Vec<Box<str>>,
    pub defers: bool,
    pub param_ranges: Vec<Option<(i64, i64)>>,
    pub side: Vec<(u32, Side)>,
    /// ops and blocks of the unit this draft was made from
    pub src_ops: usize,
    pub src_blocks: usize,
}

/// The maps from the ids before a rebuild to the ids after it (§9.2).
/// `NONE`: removed.
#[derive(Clone, Debug, Default)]
pub struct Maps {
    pub values: Vec<u32>,
    pub blocks: Vec<u32>,
    pub ops: Vec<u32>,
    /// a block merged into another: the block it went into (before the rebuild)
    pub merged: Vec<(u32, u32)>,
}

impl Draft {
    pub fn new(name: &str, kind: UnitKind, dialect: Dialect, file: &str) -> Self {
        Draft {
            name: name.to_string(),
            kind,
            dialect,
            file: file.into(),
            n_params: 0,
            n_captures: 0,
            params: Vec::new(),
            results: Vec::new(),
            live_in: Vec::new(),
            live_out: Vec::new(),
            blocks: Vec::new(),
            values: Vec::new(),
            consts: Vec::new(),
            names: Vec::new(),
            defers: false,
            param_ranges: Vec::new(),
            side: Vec::new(),
            src_ops: 0,
            src_blocks: 0,
        }
    }

    pub fn value(&mut self, ty: Ty, origin: Origin) -> ValueId {
        self.values.push(DValue { ty, origin });
        (self.values.len() - 1) as ValueId
    }

    pub fn block(&mut self) -> usize {
        self.blocks.push(DBlock { origin: NONE, ..DBlock::default() });
        self.blocks.len() - 1
    }

    pub fn block_arg(&mut self, block: usize, ty: Ty) -> ValueId {
        let v = self.value(ty, Origin::BlockArg);
        self.blocks[block].args.push(v);
        v
    }

    pub fn name(&mut self, name: &str) -> u32 {
        if let Some(i) = self.names.iter().position(|n| &**n == name) {
            return i as u32;
        }
        self.names.push(name.into());
        (self.names.len() - 1) as u32
    }

    pub fn konst(&mut self, c: Const) -> u32 {
        self.consts.push(c);
        (self.consts.len() - 1) as u32
    }

    /// The editable form of a unit: same ids, each op and block linked to its origin.
    pub fn from_unit(u: &Unit) -> Draft {
        let mut d = Draft::new(&u.name, u.kind, u.dialect, &u.file);
        d.n_params = u.n_params;
        d.n_captures = u.n_captures;
        d.params = u.params.clone();
        d.results = u.results.clone();
        d.live_in = u.live_in.clone();
        d.live_out = u.live_out.clone();
        d.consts = u.consts.clone();
        d.names = u.names.clone();
        d.defers = u.defers;
        d.param_ranges = u.param_ranges.clone();
        d.side = u.side.clone();
        d.src_ops = u.ops.len();
        d.src_blocks = u.blocks.len();
        d.values = u.values.iter().map(|v| DValue { ty: v.ty, origin: v.origin }).collect();
        for (bi, b) in u.blocks.iter().enumerate() {
            let mut db = DBlock { args: u.args_of(bi as u32).to_vec(), ops: Vec::new(), dead: false, origin: bi as u32 };
            for oi in b.first..b.end {
                let op = &u.ops[oi as usize];
                let kind = op.kind();
                let mut o = DOp::new(kind, u.lines[oi as usize]);
                o.origin = oi;
                o.res = u.results(op).collect();
                match kind.shape() {
                    Shape::Wide(_) => o.wide = u.wide(op).to_vec(),
                    Shape::Br => {}
                    Shape::CondBr | Shape::Try => o.a = op.a,
                    _ => {
                        o.a = op.a;
                        o.b = op.b;
                    }
                }
                o.succs = u.op_succs(op).iter().map(|s| DSucc { block: s.block as usize, args: u.succ_values(s).to_vec() }).collect();
                o.stops = u.stops(oi);
                o.state = u.state_of(oi).to_vec();
                db.ops.push(o);
            }
            d.blocks.push(db);
        }
        d
    }

    /// The flat unit: blocks, ops and values renumbered densely, in order.
    pub fn finish(mut self) -> (Unit, Maps) {
        let mut maps = Maps { values: vec![NONE; self.values.len()], blocks: vec![NONE; self.blocks.len()], ops: vec![NONE; self.src_ops], merged: Vec::new() };
        // new block ids
        let mut nb = 0u32;
        for (i, b) in self.blocks.iter().enumerate() {
            if !b.dead {
                maps.blocks[i] = nb;
                nb += 1;
            }
        }
        // new value ids: parameters, then per block its arguments and its ops' results
        let mut values: Vec<ValueInfo> = Vec::with_capacity(self.values.len());
        let mut define = |old: ValueId, origin: Origin, producer: u32, index: u32, dv: &[DValue], maps: &mut Maps| {
            maps.values[old as usize] = values.len() as u32;
            values.push(ValueInfo { ty: dv[old as usize].ty, origin, _pad: 0, producer, index });
        };
        for (i, p) in self.params.iter().enumerate() {
            let (origin, index) = if (i as u32) < self.n_params { (Origin::Param, i as u32) } else { (Origin::Capture, i as u32 - self.n_params) };
            define(*p, origin, NONE, index, &self.values, &mut maps);
        }
        let mut next_op = 0u32;
        for (bi, b) in self.blocks.iter().enumerate() {
            if b.dead {
                continue;
            }
            for (i, a) in b.args.iter().enumerate() {
                define(*a, Origin::BlockArg, maps.blocks[bi], i as u32, &self.values, &mut maps);
            }
            for o in &b.ops {
                // layout B: results in reverse id order, so nothing can lean on neighbours
                let order: Vec<usize> = if cfg!(feature = "results-table") { (0..o.res.len()).rev().collect() } else { (0..o.res.len()).collect() };
                for i in order {
                    define(o.res[i], Origin::Result, next_op, i as u32, &self.values, &mut maps);
                }
                next_op += 1;
            }
        }
        let mut u = Unit {
            name: std::mem::take(&mut self.name),
            kind: self.kind,
            dialect: self.dialect,
            file: std::mem::take(&mut self.file),
            n_params: self.n_params,
            n_captures: self.n_captures,
            params: self.params.iter().map(|p| maps.values[*p as usize]).collect(),
            results: std::mem::take(&mut self.results),
            live_in: std::mem::take(&mut self.live_in),
            live_out: std::mem::take(&mut self.live_out),
            blocks: Vec::with_capacity(nb as usize),
            ops: Vec::with_capacity(next_op as usize),
            values,
            operands: Vec::new(),
            block_args: Vec::new(),
            succs: Vec::new(),
            succ_args: Vec::new(),
            results_tab: Vec::new(),
            consts: std::mem::take(&mut self.consts),
            lines: Vec::with_capacity(next_op as usize),
            names: std::mem::take(&mut self.names),
            defers: self.defers,
            param_ranges: std::mem::take(&mut self.param_ranges),
            side: std::mem::take(&mut self.side),
            states: Vec::new(),
            state_vals: Vec::new(),
        };
        let vmap = |v: ValueId| -> ValueId {
            let n = maps.values[v as usize];
            debug_assert!(n != NONE, "a use of a value that has no definition (%{})", v);
            n
        };
        for b in self.blocks.iter_mut() {
            if b.dead {
                continue;
            }
            let first = u.ops.len() as u32;
            let args = u.block_args.len() as u32;
            u.block_args.extend(b.args.iter().map(|a| vmap(*a)));
            for o in &mut b.ops {
                if o.origin != NONE {
                    maps.ops[o.origin as usize] = u.ops.len() as u32;
                }
                o.for_each_use(|v| *v = vmap(*v));
                let (mut a, mut bb) = (o.a, o.b);
                match o.kind.shape() {
                    Shape::Wide(_) => {
                        a = u.operands.len() as u32;
                        bb = o.wide.len() as u32;
                        u.operands.extend_from_slice(&o.wide);
                    }
                    Shape::Br | Shape::CondBr | Shape::Try => {
                        let at = u.succs.len() as u32;
                        for s in &o.succs {
                            let sa = u.succ_args.len() as u32;
                            u.succ_args.extend_from_slice(&s.args);
                            u.succs.push(Succ { block: maps.blocks[s.block], args: sa, nargs: s.args.len() as u32 });
                        }
                        if o.kind.shape() == Shape::Br {
                            a = at;
                        } else {
                            bb = at;
                        }
                    }
                    _ => {}
                }
                if o.stops {
                    u.states.push(State { op: u.ops.len() as u32, at: u.state_vals.len() as u32, n: o.state.len() as u32 });
                    u.state_vals.extend_from_slice(&o.state);
                }
                let res_ids: Vec<ValueId> = o.res.iter().map(|r| maps.values[*r as usize]).collect();
                let res = if cfg!(feature = "results-table") {
                    let at = u.results_tab.len() as u32;
                    u.results_tab.extend_from_slice(&res_ids);
                    at
                } else {
                    res_ids.first().copied().unwrap_or(NONE)
                };
                let ty = res_ids.first().map(|r| u.values[*r as usize].ty).unwrap_or(Ty::Nil);
                u.ops.push(Op { kind: o.kind.encode(), ty, nres: o.res.len() as u8, a, b: bb, res });
                u.lines.push(o.line);
            }
            u.blocks.push(Block { first, end: u.ops.len() as u32, args, nargs: b.args.len() as u32 });
        }
        (u, maps)
    }
}
