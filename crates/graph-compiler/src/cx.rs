//! The compiler context: residual terms (spec 14.1, shared structurally per 14.2),
//! diagnostics, and the tables everything else hangs off.

use crate::value::*;
use proc_macro2::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Diag {
    pub code: &'static str,
    pub msg: String,
    pub span: Span,
}

/// Why evaluation of a term stopped early.
pub enum Stop {
    Diag(Diag),
    /// `t?` met a known failure: the enclosing function's result is this value.
    Exit(AV),
}

impl From<Diag> for Stop {
    fn from(d: Diag) -> Stop {
        Stop::Diag(d)
    }
}

pub type R<T> = Result<T, Stop>;

pub fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(Stop::Diag(Diag { code, msg: msg.into(), span }))
}

#[derive(Debug, Clone)]
pub struct Lint {
    pub code: &'static str,
    pub msg: String,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Quot,
    Rem,
    Neg,
    Min,
    Max,
    Abs,
    Lt,
    Le,
    Eq,
    Not,
    IsWhole,
    ToF64,
    ToF32,
    FloatToInt,
    Wrap { bits: u32, signed: bool },
    Saturate { bits: u32, signed: bool },
    Len,
    Has,
    Get,
    /// A vector at a proven position.
    Index,
    /// A map at a proven key.
    MapAt,
    Push,
    Concat,
    Assoc,
    Keys,
    Values,
    Dissoc,
    Slice,
    Range,
    TextLen,
    TextConcat,
    Text(TextOp),
    List(ListOp),
    /// A Rust `format!`: the format text (a constant), then the values for its holes.
    Format,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TagKey {
    Rational,
    F64,
    F32,
    Str,
    Keyword,
    Map,
    Fn,
    Type,
    Site,
    User(usize),
    Extern(usize),
    /// The i-th alternative of a closed set of known values.
    Alt(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EachKind {
    Map,
    Filter,
    Fold,
    MapValues,
    FoldEntries,
    /// Whether a test holds for every element.
    All,
    /// The lists the template gives for each element, one after another (a `for` with
    /// more than one `in` part over lists that arrive while the program runs).
    FlatMap,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Term {
    Port(usize),
    /// Parameter `1` of template `0`.
    Param(usize, usize),
    /// A fresh symbol used by inclusion rule 6; never reaches the residual program.
    Sym(usize),
    Const(Value),
    Prim(Op, Vec<TermId>),
    Select(TermId, TermId, TermId),
    TagIs(TermId, TagKey),
    KeyIn(TermId, Value),
    Same(TermId, TermId),
    MkTag(usize, TermId),
    Payload(TermId),
    MkRecord(Vec<(Value, TermId)>),
    Field(TermId, Value),
    /// The same value viewed at the type recorded for this term.
    Cast(TermId),
    Extern(usize, Vec<TermId>),
    Call(usize, Vec<TermId>),
    /// collection, then (for fold) the initial value, then captured values.
    Each(EachKind, usize, Vec<TermId>),
    SourceGet(usize, TermId),
    Trap(TermId),
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl Term {
    pub fn children(&self) -> Vec<TermId> {
        match self {
            Term::Port(_) | Term::Param(..) | Term::Sym(_) | Term::Const(_) => vec![],
            Term::Prim(_, a) | Term::Extern(_, a) | Term::Call(_, a) | Term::Each(_, _, a) => a.clone(),
            Term::Select(a, b, c) => vec![*a, *b, *c],
            Term::Same(a, b) => vec![*a, *b],
            Term::TagIs(a, _)
            | Term::KeyIn(a, _)
            | Term::MkTag(_, a)
            | Term::Payload(a)
            | Term::Field(a, _)
            | Term::Cast(a)
            | Term::SourceGet(_, a)
            | Term::Trap(a) => vec![*a],
            Term::MkRecord(es) => es.iter().map(|e| e.1).collect(),
        }
    }
}

#[derive(Clone)]
pub enum Fact {
    /// `x - y <= c`, or `<` when strict. `None` is the constant zero.
    Bound { x: Option<TermId>, y: Option<TermId>, c: Rat, strict: bool },
    Whole(TermId),
    /// `x != y + c`
    Apart(Option<TermId>, Option<TermId>, Rat),
    Same(TermId, TermId),
    Truth(TermId, bool),
    Key(TermId, Value, bool),
    Tag(TermId, TagKey, bool),
    Contra,
}

pub struct ExternFn {
    pub name: String,
    pub path: String,
    /// The path as written, with its spans.
    pub tokens: proc_macro2::TokenStream,
    pub inputs: Vec<Rc<Desc>>,
    pub result: Rc<Desc>,
    /// When the result type mentions the inputs: its term, its scope and the input names.
    pub dependent: Option<(graph_syntax::Expr, Env, Vec<Option<String>>)>,
    pub span: Span,
}

/// A type declared as a map with open fields: a struct in Rust, named as the type is.
pub struct RecordDef {
    pub name: String,
    /// The type: its fields, and what it requires of them.
    pub desc: Rc<Desc>,
    /// The fields alone.
    pub base: Rc<Desc>,
    pub fields: Vec<(String, Rc<Desc>)>,
}

pub struct AltEnum {
    pub name: String,
    pub span: Span,
    pub desc: Rc<Desc>,
    /// Variant name and the value it stands for.
    pub alts: Vec<(String, Value)>,
    /// Where each variant's value is named.
    pub alt_spans: Vec<Span>,
}

pub struct Template {
    pub name: String,
    pub params: Vec<Rc<Desc>>,
    pub body: Option<TermId>,
    pub result: Rc<Desc>,
    /// Residual values the function captures, passed as extra arguments.
    pub captured: Vec<TermId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortKind {
    Value,
    Events,
    Kept,
    Source,
}

pub struct Port {
    pub name: String,
    pub kind: PortKind,
    /// The type the graph sees: `T`, or `[..T]` for events.
    pub ty: Rc<Desc>,
    /// For a source: key and value types.
    pub source: Option<(Rc<Desc>, Rc<Desc>)>,
    pub start: Option<Value>,
    pub span: Span,
}

pub struct Frame {
    pub path_base: usize,
    pub exits: Vec<(TermId, AV)>,
}

pub struct Cx {
    pub terms: Vec<Term>,
    pub term_desc: Vec<Rc<Desc>>,
    pub intern: BTreeMap<(Term, Rc<Desc>), TermId>,
    pub gfacts: Vec<Fact>,
    pub lfacts: Vec<Fact>,
    pub typed_terms: BTreeSet<TermId>,
    /// While set, facts from types go to the local layer (fresh symbols of inclusion rule 6).
    pub local_type_facts: bool,
    pub in_export_head: bool,
    pub fold_acc_ty: Option<Rc<Desc>>,
    /// Depth of predicate evaluation; lints are not raised inside predicates.
    pub quiet: u32,
    /// Structs with fields not yet known, kept as what waits for those fields (see `structs`).
    /// The next application wants the whole struct, not its `is`.
    pub whole_once: bool,
    /// For a struct kept as what waits for its fields: the set of structs of its shape.
    pub struct_sets: std::collections::HashMap<usize, (graph_syntax::Expr, Env)>,
    /// The name a `match` is about, for the arms to narrow.
    pub subject: Option<String>,
    pub struct_fns: std::collections::HashSet<usize>,
    /// For a struct declared as a type, the same struct as what waits for its fields.
    pub struct_src: std::collections::HashMap<usize, (graph_syntax::Expr, Env)>,
    /// Results of functions marked `#[memo]`: each keeps a slot of its own (spec 14.4).
    pub memo_slots: BTreeSet<TermId>,
    pub deferrable: bool,
    /// Payload types of tags not yet evaluated: (tag, type term, scope).
    pub pending_payloads: Vec<(usize, graph_syntax::Expr, Env)>,
    /// Functions whose definitions are being checked with arbitrary types or functions.
    pub checking: BTreeSet<usize>,
    /// Closed sets of known values bound to a name at unit level: each becomes a Rust enum.
    pub alt_enums: Vec<AltEnum>,
    pub pending_impls: Vec<(usize, graph_syntax::Expr, Env)>,

    pub tags: Vec<Rc<TagDef>>,
    /// `impl Type {...}`: behaviours of types that are not tags, in order of declaration.
    pub type_impls: Vec<(Rc<Desc>, std::collections::HashMap<String, Value>)>,
    pub prelude_env: Option<Env>,
    pub records: Vec<RecordDef>,
    /// The names of the stand-ins made by `f.inputs`.
    pub input_names: BTreeMap<TermId, String>,
    /// Sets of values that nobody named may be given an enum of their own. Not while the
    /// unit's statements are evaluated: the named sets are not all known yet.
    pub anon_sets: bool,
    /// `#[rust(path)]` on a tag or a named set: the Rust type that stands for it, in
    /// place of a generated one.
    pub rust_types: std::collections::HashMap<String, proc_macro2::TokenStream>,
    /// For editors: keywords that read a field of a tagged value (span, tag, field).
    pub nav_fields: Vec<(Span, String, String)>,
    pub nav_seen: std::collections::BTreeSet<(String, usize)>,
    pub extern_tys: Vec<Rc<ExternTy>>,
    pub extern_fns: Vec<ExternFn>,
    pub templates: Vec<Template>,
    pub ports: Vec<Port>,

    pub lints: Vec<Lint>,
    pub steps: u64,
    pub budget: u64,
    pub depth: u32,
    pub memo: BTreeMap<(usize, Vec<Value>), AV>,
    pub sites: Vec<Span>,
    pub call_sites: Vec<u32>,
    pub frames: Vec<Frame>,
    pub path: Vec<TermId>,
    pub next_fn: usize,
    pub next_sym: usize,
    /// Template being built, if any: (template index).
    pub building: Vec<usize>,

    pub t_true: Rc<TagDef>,
    pub t_false: Rc<TagDef>,
    pub t_some: Rc<TagDef>,
    pub t_none: Rc<TagDef>,
    pub t_pending: Rc<TagDef>,
    pub t_mismatch: Rc<TagDef>,
    pub t_missing: Rc<TagDef>,
    pub d_bool: Rc<Desc>,
    pub d_int: Option<Rc<Desc>>,
    /// Prelude number types by name, for the boundary mapping of spec 15.5.
    pub sized: Vec<(String, Rc<Desc>)>,
    /// Unit-level names bound to unions of tags, for generated enums.
    pub named_unions: Vec<(String, Rc<Desc>)>,
    pub manifest_dir: Option<std::path::PathBuf>,
}

impl Cx {
    pub fn new_tag(&mut self, name: &str, has_payload: bool, failure: bool, user: bool, span: Span) -> Rc<TagDef> {
        let t = Rc::new(TagDef {
            id: self.tags.len(),
            name: name.to_string(),
            payload: Default::default(),
            has_payload,
            failure,
            user,
            impls: Default::default(),
            span,
        });
        self.tags.push(t.clone());
        t
    }

    pub fn term(&mut self, t: Term, d: Rc<Desc>) -> TermId {
        if let Some(id) = self.intern.get(&(t.clone(), d.clone())) {
            return *id;
        }
        let id = self.terms.len() as TermId;
        self.terms.push(t.clone());
        self.term_desc.push(d.clone());
        self.intern.insert((t, d), id);
        id
    }

    pub fn bool_val(&self, b: bool) -> Value {
        Value::Tag(if b { self.t_true.clone() } else { self.t_false.clone() }, None)
    }
    pub fn known_bool(&self, b: bool) -> AV {
        AV::Known(self.bool_val(b))
    }
    pub fn as_bool(&self, v: &Value) -> Option<bool> {
        match v {
            Value::Tag(k, None) if k.id == self.t_true.id => Some(true),
            Value::Tag(k, None) if k.id == self.t_false.id => Some(false),
            _ => None,
        }
    }
    pub fn const_term(&mut self, v: Value) -> TermId {
        let d = match &v {
            Value::Num(r) => range(Some(r.clone()), Some(r.clone()), is_whole(r)),
            Value::Tag(k, None) if k.id == self.t_true.id || k.id == self.t_false.id => self.d_bool.clone(),
            _ => single(v.clone()),
        };
        self.term(Term::Const(v), d)
    }
    pub fn const_bool(&mut self, b: bool) -> TermId {
        let v = self.bool_val(b);
        self.const_term(v)
    }
    pub fn term_const_bool(&self, t: TermId) -> Option<bool> {
        match &self.terms[t as usize] {
            Term::Const(v) => self.as_bool(v),
            _ => None,
        }
    }

    pub fn lint(&mut self, code: &'static str, span: Span, msg: impl Into<String>) {
        if self.quiet > 0 {
            return;
        }
        let msg = msg.into();
        let at = |s: Span| (s.start().line, s.start().column);
        if self.lints.iter().any(|l| l.code == code && at(l.span) == at(span) && l.msg == msg) {
            return;
        }
        self.lints.push(Lint { code, msg, span });
    }

    pub fn step(&mut self, span: Span) -> R<()> {
        self.steps += 1;
        if self.steps > self.budget {
            return err("E-BUDGET", span, "evaluation exceeded its step budget (raise it with #[budget(n)])");
        }
        Ok(())
    }

    pub fn site(&mut self, span: Span) -> u32 {
        self.sites.push(span);
        (self.sites.len() - 1) as u32
    }

    /// `select(c, a, b)` with the trivial cases folded.
    pub fn select(&mut self, c: TermId, a: TermId, b: TermId, d: Rc<Desc>) -> TermId {
        if let Some(k) = self.term_const_bool(c) {
            return if k { a } else { b };
        }
        if a == b {
            return a;
        }
        self.term(Term::Select(c, a, b), d)
    }
    pub fn and_term(&mut self, a: TermId, b: TermId) -> TermId {
        match (self.term_const_bool(a), self.term_const_bool(b)) {
            (Some(true), _) => b,
            (Some(false), _) => a,
            (_, Some(true)) => a,
            _ => {
                let f = self.const_bool(false);
                let d = self.d_bool.clone();
                self.select(a, b, f, d)
            }
        }
    }
    pub fn or_term(&mut self, a: TermId, b: TermId) -> TermId {
        match (self.term_const_bool(a), self.term_const_bool(b)) {
            (Some(false), _) => b,
            (Some(true), _) => a,
            (_, Some(false)) => a,
            _ => {
                let t = self.const_bool(true);
                let d = self.d_bool.clone();
                self.select(a, t, b, d)
            }
        }
    }
    pub fn not_term(&mut self, a: TermId) -> TermId {
        if let Some(k) = self.term_const_bool(a) {
            return self.const_bool(!k);
        }
        if let Term::Prim(Op::Not, x) = &self.terms[a as usize] {
            return x[0];
        }
        let d = self.d_bool.clone();
        self.term(Term::Prim(Op::Not, vec![a]), d)
    }
}
