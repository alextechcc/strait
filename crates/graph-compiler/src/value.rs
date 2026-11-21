//! Values (spec 5), type descriptors (spec 6), abstract values (spec 8.1) and scopes (spec 4).

use graph_syntax::{Arm, Expr, Stmt};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use proc_macro2::Span;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;

pub type Rat = BigRational;
pub type TermId = u32;

pub fn rat(n: i64) -> Rat {
    Rat::from_integer(BigInt::from(n))
}
pub fn rat_big(n: BigInt) -> Rat {
    Rat::from_integer(n)
}
pub fn pow2(bits: u32) -> Rat {
    rat_big(BigInt::one() << bits)
}
pub fn is_whole(r: &Rat) -> bool {
    r.denom().is_one()
}

pub struct TagDef {
    pub id: usize,
    pub name: String,
    /// Payload type; `None` for a payload-less tag.
    pub payload: RefCell<Option<Rc<Desc>>>,
    pub has_payload: bool,
    pub failure: bool,
    /// Declared in the unit (a Rust type is generated for it), as opposed to the prelude.
    pub user: bool,
    pub impls: RefCell<HashMap<String, Value>>,
    pub span: Span,
}

impl fmt::Debug for TagDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Debug)]
pub struct ExternTy {
    pub id: usize,
    pub name: String,
    /// Rust path as written, or the bare name.
    pub path: String,
    pub tokens: proc_macro2::TokenStream,
}

/// The text functions (prelude names in `prelude::BUILTINS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextOp {
    Lt,
    Le,
    Contains,
    StartsWith,
    EndsWith,
    Find,
    Split,
    Join,
    Trim,
    Upper,
    Lower,
    Replace,
    Chars,
    Substring,
    ParseInt,
    ParseFloat,
    /// Whether the whole text matches a regex (the second input, a constant).
    Matches,
}

/// The list functions that are not written in the language (`list::sum`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListOp {
    Sum,
    Sort,
    SortBy,
    Collect,
    /// The distinct members of a list, in the order they first come (a set made with `in`).
    Distinct,
    /// Whether a list has a member equal to a value.
    Contains,
    /// The map of a list of `[name, value]` pairs.
    ToMap,
    /// Whether no name of a list of `[name, value]` pairs comes with two different values.
    UniqueKeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Builtin {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Neg,
    Not,
    Eq,
    Lt,
    Le,
    Same,
    Quot,
    Min,
    Max,
    Abs,
    IsWhole,
    Check,
    Is,
    Wrap,
    Saturate,
    ToFloat64,
    ToFloat32,
    FloatToInt,
    Floor,
    Ceil,
    Round,
    Len,
    Has,
    Get,
    Keys,
    Values,
    Dissoc,
    Concat,
    Push,
    Slice,
    Range,
    Map,
    MapValues,
    Filter,
    Fold,
    FoldEntries,
    TextLen,
    TextConcat,
    Format,
    /// `behaviour(:name)` or `behaviour(:name, default)`: an open function.
    Behaviour,
    /// The structural default of `show`.
    Show,
    Text(TextOp),
    Lists(ListOp),
    /// `only(v)`: the set whose one member is `v`.
    Only,
    /// The condition of a declared type, required of a value being built.
    Require,
    /// `one_of(a, b, c)` or `one_of(tuple)`: the set of these values.
    OneOf,
    Optional,
    List,
    MapType,
    Set,
    Index,
    Events,
    Kept,
    Source,
    Here,
}

#[derive(Clone)]
pub enum Value {
    Num(Rat),
    F64(f64),
    F32(f32),
    Str(Rc<str>),
    Kw(Rc<str>),
    /// `:k?`, only as a key of a map used as a type.
    OptKw(Rc<str>),
    Map(Rc<BTreeMap<Value, Value>>),
    Tag(Rc<TagDef>, Option<Rc<Value>>),
    /// The constructor of a tag with a payload.
    Ctor(Rc<TagDef>),
    Fn(Rc<Closure>),
    Builtin(Builtin),
    Extern(usize),
    Type(Rc<Desc>),
    Site(u32),
    /// An arbitrary function of the given function type; exists only while a definition is checked.
    Opaque(Rc<Desc>, usize),
    /// An open function: applied to a value, it is the function that the value's tag or
    /// type defines under this name, or else the default.
    Behaviour(Rc<str>, Option<Rc<Value>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Single,
    Positional,
    Named,
}

pub struct Param {
    pub name: String,
    pub ty: Option<Expr>,
    pub span: Span,
}

pub enum FnKind {
    /// `head -> steps…`
    Pipeline { head: Expr, steps: Vec<Expr> },
    Cases(Rc<Vec<Arm>>),
}

pub struct FnDef {
    pub id: usize,
    pub name: Option<String>,
    pub shape: Shape,
    pub params: Vec<Param>,
    pub kind: FnKind,
    pub recursive: Cell<bool>,
    pub memo: bool,
    pub span: Span,
    /// Template index once built (recursive functions applied to residual arguments).
    pub template: Cell<Option<usize>>,
    pub applied: Cell<bool>,
}

pub struct Closure {
    pub def: Rc<FnDef>,
    pub env: Env,
    pub supplied: Vec<Option<AV>>,
    /// What this function is: its definition and what that refers to (see `ident`).
    pub key: std::cell::OnceCell<Rc<crate::ident::DefKey>>,
}

impl Closure {
    pub fn remaining(&self) -> Vec<usize> {
        (0..self.def.params.len()).filter(|i| self.supplied[*i].is_none()).collect()
    }
}

pub struct MapTy {
    /// Known keys to (required, type).
    pub entries: BTreeMap<Value, (bool, Rc<Desc>)>,
    pub pairs: Vec<(Rc<Desc>, Rc<Desc>)>,
    pub closed: bool,
}

pub enum Desc {
    Rational,
    F64,
    F32,
    Str,
    Keyword,
    Fn,
    Type,
    Any,
    Never,
    Site,
    /// An interval of exact numbers; the compiler's own normal form for number ranges.
    Range { lo: Option<Rat>, hi: Option<Rat>, whole: bool },
    Tag(Rc<TagDef>, Option<Rc<Desc>>),
    Extern(Rc<ExternTy>),
    Single(Value),
    Union(Vec<Rc<Desc>>),
    Refine(Rc<Desc>, Value),
    MapT(MapTy),
    VecT(Vec<Rc<Desc>>, Option<Rc<Desc>>),
    FnT { shape: Shape, inputs: Vec<(Option<String>, Rc<Desc>)>, result: Rc<Desc> },
    Events(Rc<Desc>),
    Kept(Rc<Desc>, Value),
    Source(Rc<Desc>, Rc<Desc>),
    /// An arbitrary type; exists only while a definition with a `type` input is checked.
    Opaque(usize),
}

pub struct PMapV {
    pub entries: BTreeMap<Value, AV>,
    pub rest: Option<(TermId, Rc<Desc>)>,
}

#[derive(Clone)]
pub enum AV {
    Known(Value),
    Res(TermId, Rc<Desc>),
    PMap(Rc<PMapV>),
    PTag(Rc<TagDef>, Rc<AV>),
    Choice(TermId, Rc<AV>, Rc<AV>),
    /// A source port (spec 15.4).
    Source(usize),
    /// No value: every path here has already left the function (`?` on a failure).
    Never,
}

// ---------------------------------------------------------------- scopes

pub enum LazyState {
    Todo,
    Busy,
    Done(AV),
}

pub struct LazyStmt {
    pub stmt: Rc<Stmt>,
    pub state: RefCell<LazyState>,
    pub fn_def: RefCell<Option<Rc<FnDef>>>,
    pub used: Cell<bool>,
    pub key: std::cell::OnceCell<Rc<crate::ident::DefKey>>,
}

#[derive(Clone)]
pub enum Slot {
    Val(AV),
    /// A statement of this scope, and the position within a vector binder.
    Lazy(Rc<LazyStmt>, Option<usize>),
}

pub enum ScopeKind {
    Plain,
    /// The value sent to a body; its keyword keys are opened (spec 7.2).
    Opened(AV),
}

pub struct Scope {
    pub vars: RefCell<HashMap<String, Slot>>,
    pub parent: Option<Env>,
    pub kind: ScopeKind,
}

pub type Env = Rc<Scope>;

pub fn new_scope(parent: Option<Env>, kind: ScopeKind) -> Env {
    Rc::new(Scope { vars: RefCell::new(HashMap::new()), parent, kind })
}

// ---------------------------------------------------------------- constructors and helpers

impl Value {
    pub fn int(n: i64) -> Value {
        Value::Num(rat(n))
    }
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    pub fn kw(s: &str) -> Value {
        Value::Kw(Rc::from(s))
    }
    pub fn map(m: BTreeMap<Value, Value>) -> Value {
        Value::Map(Rc::new(m))
    }
    pub fn vector(vs: Vec<Value>) -> Value {
        Value::map(vs.into_iter().enumerate().map(|(i, v)| (Value::int(i as i64), v)).collect())
    }
    pub fn as_num(&self) -> Option<&Rat> {
        match self {
            Value::Num(r) => Some(r),
            _ => None,
        }
    }
    pub fn as_map(&self) -> Option<&BTreeMap<Value, Value>> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }
    pub fn is_function(&self) -> bool {
        matches!(self, Value::Fn(_) | Value::Builtin(_) | Value::Extern(_) | Value::Ctor(_) | Value::Opaque(..) | Value::Behaviour(..))
    }
    fn rank(&self) -> u8 {
        match self {
            Value::Num(_) => 0,
            Value::F32(_) => 1,
            Value::F64(_) => 2,
            Value::Str(_) => 3,
            Value::Kw(_) => 4,
            Value::OptKw(_) => 5,
            Value::Map(_) => 6,
            Value::Tag(..) => 7,
            Value::Ctor(_) => 8,
            Value::Site(_) => 9,
            Value::Builtin(_) => 10,
            Value::Extern(_) => 11,
            Value::Behaviour(..) => 15,
            Value::Fn(_) => 12,
            Value::Type(_) => 13,
            Value::Opaque(..) => 14,
        }
    }
}

/// If the map's keys are exactly 0..n-1, its values in order.
pub fn as_vector<V>(m: &BTreeMap<Value, V>) -> Option<Vec<&V>> {
    let mut out = Vec::with_capacity(m.len());
    for (i, (k, v)) in m.iter().enumerate() {
        match k {
            Value::Num(r) if is_whole(r) && r.numer().to_usize() == Some(i) => out.push(v),
            _ => return None,
        }
    }
    Some(out)
}

fn total_f64(a: f64, b: f64) -> Ordering {
    a.total_cmp(&b)
}

/// Canonical order (spec 5.7), extended to a total order on all values.
impl Ord for Value {
    fn cmp(&self, o: &Value) -> Ordering {
        match (self, o) {
            (Value::Num(a), Value::Num(b)) => a.cmp(b),
            (Value::F64(a), Value::F64(b)) => total_f64(*a, *b),
            (Value::F32(a), Value::F32(b)) => a.total_cmp(b),
            (Value::Str(a), Value::Str(b)) => a.cmp(b),
            (Value::Kw(a), Value::Kw(b)) => a.cmp(b),
            (Value::OptKw(a), Value::OptKw(b)) => a.cmp(b),
            (Value::Map(a), Value::Map(b)) => a.iter().cmp(b.iter()),
            (Value::Tag(a, pa), Value::Tag(b, pb)) => {
                a.name.cmp(&b.name).then(a.id.cmp(&b.id)).then_with(|| pa.cmp(pb))
            }
            (Value::Ctor(a), Value::Ctor(b)) => a.id.cmp(&b.id),
            (Value::Site(a), Value::Site(b)) => a.cmp(b),
            (Value::Builtin(a), Value::Builtin(b)) => a.cmp(b),
            (Value::Extern(a), Value::Extern(b)) => a.cmp(b),
            (Value::Behaviour(a, x), Value::Behaviour(b, y)) => a.cmp(b).then_with(|| x.cmp(y)),
            (Value::Fn(a), Value::Fn(b)) => {
                if Rc::ptr_eq(a, b) {
                    return Ordering::Equal;
                }
                // a function is its definition: the same text, referring to the same things
                crate::ident::key_cmp(&crate::ident::closure_key(a), &crate::ident::closure_key(b))
                    .then_with(|| a.supplied.len().cmp(&b.supplied.len()))
                    .then_with(|| {
                        for (x, y) in a.supplied.iter().zip(&b.supplied) {
                            let c = match (x, y) {
                                (None, None) => Ordering::Equal,
                                (None, Some(_)) => Ordering::Less,
                                (Some(_), None) => Ordering::Greater,
                                (Some(x), Some(y)) => av_cmp(x, y),
                            };
                            if c != Ordering::Equal {
                                return c;
                            }
                        }
                        Ordering::Equal
                    })
            }
            (Value::Type(a), Value::Type(b)) => a.cmp(b),
            (Value::Opaque(_, a), Value::Opaque(_, b)) => a.cmp(b),
            _ => self.rank().cmp(&o.rank()),
        }
    }
}
impl PartialOrd for Value {
    fn partial_cmp(&self, o: &Value) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Value {
    fn eq(&self, o: &Value) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Value {}

/// A structural order on abstract values, used only to compare supplied inputs of functions.
pub fn av_cmp(a: &AV, b: &AV) -> Ordering {
    fn rank(a: &AV) -> u8 {
        match a {
            AV::Known(_) => 0,
            AV::Res(..) => 1,
            AV::PMap(_) => 2,
            AV::PTag(..) => 3,
            AV::Choice(..) => 4,
            AV::Source(_) => 5,
            AV::Never => 6,
        }
    }
    match (a, b) {
        (AV::Known(x), AV::Known(y)) => x.cmp(y),
        (AV::Res(x, _), AV::Res(y, _)) => x.cmp(y),
        (AV::PMap(x), AV::PMap(y)) => {
            let mut xi = x.entries.iter();
            let mut yi = y.entries.iter();
            loop {
                match (xi.next(), yi.next()) {
                    (None, None) => break,
                    (None, _) => return Ordering::Less,
                    (_, None) => return Ordering::Greater,
                    (Some((ka, va)), Some((kb, vb))) => {
                        let c = ka.cmp(kb).then_with(|| av_cmp(va, vb));
                        if c != Ordering::Equal {
                            return c;
                        }
                    }
                }
            }
            x.rest.as_ref().map(|r| r.0).cmp(&y.rest.as_ref().map(|r| r.0))
        }
        (AV::PTag(k, x), AV::PTag(l, y)) => k.id.cmp(&l.id).then_with(|| av_cmp(x, y)),
        (AV::Choice(c, x1, x2), AV::Choice(d, y1, y2)) => {
            c.cmp(d).then_with(|| av_cmp(x1, y1)).then_with(|| av_cmp(x2, y2))
        }
        (AV::Source(x), AV::Source(y)) => x.cmp(y),
        (AV::Never, AV::Never) => Ordering::Equal,
        _ => rank(a).cmp(&rank(b)),
    }
}

impl Desc {
    fn rank(&self) -> u8 {
        match self {
            Desc::Rational => 0,
            Desc::F64 => 1,
            Desc::F32 => 2,
            Desc::Str => 3,
            Desc::Keyword => 4,
            Desc::Fn => 5,
            Desc::Type => 6,
            Desc::Any => 7,
            Desc::Never => 8,
            Desc::Site => 9,
            Desc::Range { .. } => 10,
            Desc::Tag(..) => 11,
            Desc::Extern(_) => 12,
            Desc::Single(_) => 13,
            Desc::Union(_) => 14,
            Desc::Refine(..) => 15,
            Desc::MapT(_) => 16,
            Desc::VecT(..) => 17,
            Desc::FnT { .. } => 18,
            Desc::Events(_) => 19,
            Desc::Kept(..) => 20,
            Desc::Source(..) => 21,
            Desc::Opaque(_) => 22,
        }
    }
}

/// The fixed order on descriptors (spec 6.4); equality is sameness of normal forms.
impl Ord for Desc {
    fn cmp(&self, o: &Desc) -> Ordering {
        if std::ptr::eq(self, o) {
            return Ordering::Equal;
        }
        match (self, o) {
            (Desc::Range { lo: a, hi: b, whole: w }, Desc::Range { lo: c, hi: d, whole: x }) => {
                a.cmp(c).then_with(|| b.cmp(d)).then(w.cmp(x))
            }
            (Desc::Tag(a, pa), Desc::Tag(b, pb)) => a.id.cmp(&b.id).then_with(|| pa.cmp(pb)),
            (Desc::Extern(a), Desc::Extern(b)) => a.id.cmp(&b.id),
            (Desc::Single(a), Desc::Single(b)) => a.cmp(b),
            (Desc::Union(a), Desc::Union(b)) => a.cmp(b),
            (Desc::Refine(a, p), Desc::Refine(b, q)) => a.cmp(b).then_with(|| p.cmp(q)),
            (Desc::MapT(a), Desc::MapT(b)) => a
                .closed
                .cmp(&b.closed)
                .then_with(|| a.entries.iter().cmp(b.entries.iter()))
                .then_with(|| a.pairs.cmp(&b.pairs)),
            (Desc::VecT(a, r), Desc::VecT(b, s)) => a.cmp(b).then_with(|| r.cmp(s)),
            (
                Desc::FnT { shape: s1, inputs: i1, result: r1 },
                Desc::FnT { shape: s2, inputs: i2, result: r2 },
            ) => (*s1 as u8).cmp(&(*s2 as u8)).then_with(|| i1.cmp(i2)).then_with(|| r1.cmp(r2)),
            (Desc::Events(a), Desc::Events(b)) => a.cmp(b),
            (Desc::Kept(a, v), Desc::Kept(b, w)) => a.cmp(b).then_with(|| v.cmp(w)),
            (Desc::Source(a, v), Desc::Source(b, w)) => a.cmp(b).then_with(|| v.cmp(w)),
            (Desc::Opaque(a), Desc::Opaque(b)) => a.cmp(b),
            _ => self.rank().cmp(&o.rank()),
        }
    }
}
impl PartialOrd for Desc {
    fn partial_cmp(&self, o: &Desc) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Desc {
    fn eq(&self, o: &Desc) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Desc {}

/// Normal form of a union (spec 6.4).
pub fn union_of(members: Vec<Rc<Desc>>) -> Rc<Desc> {
    let mut flat: Vec<Rc<Desc>> = Vec::new();
    fn push(flat: &mut Vec<Rc<Desc>>, d: &Rc<Desc>) {
        match &**d {
            Desc::Union(ms) => ms.iter().for_each(|m| push(flat, m)),
            Desc::Never => {}
            _ => flat.push(d.clone()),
        }
    }
    for m in &members {
        push(&mut flat, m);
    }
    if flat.iter().any(|d| matches!(**d, Desc::Any)) {
        return Rc::new(Desc::Any);
    }
    flat.sort();
    flat.dedup();
    match flat.len() {
        0 => Rc::new(Desc::Never),
        1 => flat.pop().unwrap(),
        _ => Rc::new(Desc::Union(flat)),
    }
}

/// `Single(v)`, normalized: a payload-less tag value is `Tag(K)`.
pub fn single(v: Value) -> Rc<Desc> {
    match &v {
        Value::Tag(k, None) => Rc::new(Desc::Tag(k.clone(), None)),
        Value::Tag(k, Some(p)) => Rc::new(Desc::Tag(k.clone(), Some(single((**p).clone())))),
        _ => Rc::new(Desc::Single(v)),
    }
}

pub fn range(lo: Option<Rat>, hi: Option<Rat>, whole: bool) -> Rc<Desc> {
    Rc::new(Desc::Range { lo, hi, whole })
}

// ---------------------------------------------------------------- display

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Num(r) => {
                if is_whole(r) {
                    write!(f, "{}", r.numer())
                } else {
                    write!(f, "{}/{}", r.numer(), r.denom())
                }
            }
            Value::F64(x) => write!(f, "{x:?}f64"),
            Value::F32(x) => write!(f, "{x:?}f32"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Kw(k) => write!(f, ".{k}"),
            Value::OptKw(k) => write!(f, ":{k}?"),
            Value::Map(m) => {
                if let Some(vs) = as_vector(m) {
                    write!(f, "[")?;
                    for (i, v) in vs.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{v}")?;
                    }
                    write!(f, "]")
                } else {
                    write!(f, "{{")?;
                    for (i, (k, v)) in m.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{k} {v}")?;
                    }
                    write!(f, "}}")
                }
            }
            Value::Tag(k, None) => write!(f, "{}", k.name),
            Value::Tag(k, Some(p)) => write!(f, "{}({})", k.name, p),
            Value::Ctor(k) => write!(f, "{}", k.name),
            Value::Fn(c) => write!(f, "<function {}>", c.def.name.as_deref().unwrap_or("_")),
            Value::Builtin(b) => write!(f, "<prelude {b:?}>"),
            Value::Extern(_) => write!(f, "<extern function>"),
            Value::Behaviour(n, _) => write!(f, "<behaviour {n}>"),
            Value::Type(d) => write!(f, "{d}"),
            Value::Site(_) => write!(f, "<site>"),
            Value::Opaque(..) => write!(f, "<function>"),
        }
    }
}

impl fmt::Display for Desc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Desc::Rational => write!(f, "Rational"),
            Desc::F64 => write!(f, "Float64"),
            Desc::F32 => write!(f, "Float32"),
            Desc::Str => write!(f, "Str"),
            Desc::Keyword => write!(f, "Keyword"),
            Desc::Fn => write!(f, "Fn"),
            Desc::Type => write!(f, "type"),
            Desc::Any => write!(f, "any"),
            Desc::Never => write!(f, "never"),
            Desc::Site => write!(f, "Site"),
            Desc::Range { lo, hi, whole } => {
                let s = |b: &Option<Rat>| b.as_ref().map(|r| Value::Num(r.clone()).to_string());
                write!(
                    f,
                    "{} in [{}, {}]",
                    if *whole { "Int" } else { "Rational" },
                    s(lo).unwrap_or("-inf".into()),
                    s(hi).unwrap_or("+inf".into())
                )
            }
            Desc::Tag(k, None) => write!(f, "{}", k.name),
            Desc::Tag(k, Some(p)) => write!(f, "{}({})", k.name, p),
            Desc::Extern(e) => write!(f, "{}", e.name),
            Desc::Single(v) => write!(f, "={v}"),
            Desc::Union(ms) => {
                for (i, m) in ms.iter().enumerate() {
                    if i > 0 {
                        write!(f, " | ")?;
                    }
                    write!(f, "{m}")?;
                }
                Ok(())
            }
            Desc::Refine(b, _) => write!(f, "({b} where …)"),
            Desc::MapT(m) => {
                write!(f, "{{")?;
                let mut first = true;
                for (k, (req, d)) in &m.entries {
                    if !first {
                        write!(f, " ")?;
                    }
                    first = false;
                    write!(f, "{k}{} {d}", if *req { "" } else { "?" })?;
                }
                for (k, v) in &m.pairs {
                    if !first {
                        write!(f, " ")?;
                    }
                    first = false;
                    write!(f, "{k} {v}")?;
                }
                write!(f, "}}")
            }
            Desc::VecT(ps, rest) => {
                write!(f, "[")?;
                for (i, p) in ps.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{p}")?;
                }
                if let Some(r) = rest {
                    write!(f, "{}..{r}", if ps.is_empty() { "" } else { " " })?;
                }
                write!(f, "]")
            }
            Desc::FnT { inputs, result, .. } => {
                write!(f, "fn [")?;
                for (i, (_, d)) in inputs.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{d}")?;
                }
                write!(f, "] => {result}")
            }
            Desc::Events(t) => write!(f, "Events({t})"),
            Desc::Kept(t, v) => write!(f, "Kept({t}, {v})"),
            Desc::Source(k, v) => write!(f, "Source({k}, {v})"),
            Desc::Opaque(n) => write!(f, "T{n}"),
        }
    }
}

pub fn rat_floor(r: &Rat) -> Rat {
    r.floor()
}
pub fn rat_ceil(r: &Rat) -> Rat {
    r.ceil()
}
pub fn rat_trunc(r: &Rat) -> Rat {
    r.trunc()
}
/// Round half away from zero.
pub fn rat_round(r: &Rat) -> Rat {
    let half = Rat::new(BigInt::one(), BigInt::from(2));
    if r.is_negative() {
        (r - half).ceil()
    } else {
        (r + half).floor()
    }
}

/// Round an exact number to the nearest `f64`, ties to even.
pub fn rat_to_f64(r: &Rat) -> f64 {
    if r.is_zero() {
        return 0.0;
    }
    let neg = r.is_negative();
    let n: BigInt = r.numer().abs();
    let d: BigInt = r.denom().clone();
    // q = floor(n * 2^shift / d) has 56 or 57 significant bits
    let shift: i64 = 56 + d.bits() as i64 - n.bits() as i64;
    let (num, den) = if shift >= 0 { (&n << (shift as usize), d) } else { (n.clone(), &d << ((-shift) as usize)) };
    let q: BigInt = &num / &den;
    let sticky = !(&num % &den).is_zero();
    let bits = q.bits() as i64;
    let top = bits - 1 - shift; // the value lies in [2^top, 2^(top+1))
    if top > 1023 {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let mut drop = bits - 53;
    if top < -1022 {
        drop += -1022 - top;
    }
    let mant: u64 = if drop >= bits + 1 {
        0
    } else {
        let m: BigInt = &q >> (drop as usize);
        let rem: BigInt = &q - (&m << (drop as usize));
        let half: BigInt = BigInt::one() << ((drop - 1) as usize);
        let mut m = m.to_u64().unwrap();
        if rem > half || (rem == half && (sticky || m & 1 == 1)) {
            m += 1;
        }
        m
    };
    let mut x = mant as f64;
    let mut k = drop - shift;
    while k > 0 {
        let s = k.min(900);
        x *= 2f64.powi(s as i32);
        k -= s;
    }
    while k < 0 {
        let s = (-k).min(900);
        x /= 2f64.powi(s as i32);
        k += s;
    }
    if neg {
        -x
    } else {
        x
    }
}

pub fn rat_to_f32(r: &Rat) -> f32 {
    // Double rounding is avoided by rounding from the exact decimal expansion when the
    // f64 result sits on an f32 rounding boundary; in every other case f64 -> f32 is exact rounding.
    let d = rat_to_f64(r);
    let f = d as f32;
    if !f.is_finite() || f64_to_rat(d).map(|x| &x == r).unwrap_or(false) {
        return f;
    }
    // d was inexact: compare r against the midpoint between f's neighbours to fix ties.
    let fr = f64_to_rat(f as f64).unwrap();
    let (lo, hi) = if &fr <= r { (f, next_up32(f)) } else { (next_down32(f), f) };
    if !lo.is_finite() || !hi.is_finite() {
        return f;
    }
    let lr = f64_to_rat(lo as f64).unwrap();
    let hr = f64_to_rat(hi as f64).unwrap();
    let mid = (&lr + &hr) / rat(2);
    match r.cmp(&mid) {
        Ordering::Less => lo,
        Ordering::Greater => hi,
        Ordering::Equal => {
            if lo.to_bits() & 1 == 0 {
                lo
            } else {
                hi
            }
        }
    }
}

fn next_up32(f: f32) -> f32 {
    if f == 0.0 {
        return f32::from_bits(1);
    }
    let b = f.to_bits();
    f32::from_bits(if f > 0.0 { b + 1 } else { b - 1 })
}
fn next_down32(f: f32) -> f32 {
    -next_up32(-f)
}

pub fn f64_to_rat(f: f64) -> Option<Rat> {
    Rat::from_float(f)
}
