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
}

impl From<Diag> for Stop {
    fn from(d: Diag) -> Stop {
        Stop::Diag(d)
    }
}

pub type R<T> = Result<T, Stop>;

pub fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(Stop::Diag(Diag {
        code,
        msg: msg.into(),
        span,
    }))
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
    Wrap {
        bits: u32,
        signed: bool,
    },
    Saturate {
        bits: u32,
        signed: bool,
    },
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
    /// The same term with these children, in the order `children` gives them.
    pub fn with_children(&self, k: &[TermId]) -> Term {
        let t = self;
        match t {
            Term::Port(_) | Term::Param(..) | Term::Sym(_) | Term::Const(_) => t.clone(),
            Term::Prim(op, _) => Term::Prim(*op, k.to_vec()),
            Term::Extern(i, _) => Term::Extern(*i, k.to_vec()),
            Term::Call(i, _) => Term::Call(*i, k.to_vec()),
            Term::Each(kind, i, _) => Term::Each(*kind, *i, k.to_vec()),
            Term::Select(..) => Term::Select(k[0], k[1], k[2]),
            Term::Same(..) => Term::Same(k[0], k[1]),
            Term::TagIs(_, key) => Term::TagIs(k[0], *key),
            Term::KeyIn(_, v) => Term::KeyIn(k[0], v.clone()),
            Term::MkTag(i, _) => Term::MkTag(*i, k[0]),
            Term::Payload(_) => Term::Payload(k[0]),
            Term::Field(_, v) => Term::Field(k[0], v.clone()),
            Term::Cast(_) => Term::Cast(k[0]),
            Term::SourceGet(i, _) => Term::SourceGet(*i, k[0]),
            Term::Trap(_) => Term::Trap(k[0]),
            Term::MkRecord(es) => {
                Term::MkRecord(es.iter().zip(k).map(|(e, t)| (e.0.clone(), *t)).collect())
            }
        }
    }

    pub fn children(&self) -> Vec<TermId> {
        match self {
            Term::Port(_) | Term::Param(..) | Term::Sym(_) | Term::Const(_) => vec![],
            Term::Prim(_, a) | Term::Extern(_, a) | Term::Call(_, a) | Term::Each(_, _, a) => {
                a.clone()
            }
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
    Bound {
        x: Option<TermId>,
        y: Option<TermId>,
        c: Rat,
        strict: bool,
    },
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

pub struct Cx {
    pub terms: Vec<Term>,
    pub term_desc: Vec<Rc<Desc>>,
    pub intern: BTreeMap<(Term, Rc<Desc>), TermId>,
    pub gfacts: Vec<Fact>,
    /// `prove` of a term with no local facts, while `gfacts` has this length: facts only
    /// grow, so an answer stays right until one is added.
    pub prove_memo: std::collections::HashMap<TermId, crate::facts::V3>,
    pub prove_memo_at: usize,
    /// `repr_of`, kept: the types with a Rust representation, and those without.
    pub repr_memo: std::collections::BTreeMap<Rc<Desc>, crate::graph::Repr>,
    pub repr_none: std::collections::BTreeSet<Rc<Desc>>,
    pub lfacts: Vec<Fact>,
    /// Depth of predicate evaluation; lints are not raised inside predicates.
    pub quiet: u32,
    /// Results of functions marked `#[memo]`: each keeps a slot of its own (spec 14.4).
    pub memo_slots: BTreeSet<TermId>,
    /// Closed sets of known values bound to a name at unit level: each becomes a Rust enum.
    pub alt_enums: Vec<AltEnum>,

    pub tags: Vec<Rc<TagDef>>,
    pub records: Vec<RecordDef>,
    /// `#[rust(path)]` on a tag or a named set: the Rust type that stands for it, in
    /// place of a generated one.
    pub rust_types: std::collections::HashMap<String, proc_macro2::TokenStream>,
    pub extern_tys: Vec<Rc<ExternTy>>,
    pub extern_fns: Vec<ExternFn>,
    pub templates: Vec<Template>,
    pub ports: Vec<Port>,

    pub lints: Vec<Lint>,
    pub steps: u64,
    pub depth: u32,
    pub sites: Vec<Span>,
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
    pub fn new_tag(
        &mut self,
        name: &str,
        has_payload: bool,
        failure: bool,
        user: bool,
        span: Span,
    ) -> Rc<TagDef> {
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
        Value::Tag(
            if b {
                self.t_true.clone()
            } else {
                self.t_false.clone()
            },
            None,
        )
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
            Value::Tag(k, None) if k.id == self.t_true.id || k.id == self.t_false.id => {
                self.d_bool.clone()
            }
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
        if self
            .lints
            .iter()
            .any(|l| l.code == code && at(l.span) == at(span) && l.msg == msg)
        {
            return;
        }
        self.lints.push(Lint { code, msg, span });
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
