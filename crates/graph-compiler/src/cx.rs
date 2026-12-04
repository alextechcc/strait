//! The compiler context: the terms of what is left for run time (each made once), the facts
//! the prover knows, and the tables everything else hangs off.

use crate::value::*;
use proc_macro2::Span;
use crate::book::val::{FastMap, FastSet};
use std::collections::BTreeMap;
use std::rc::Rc;

pub use graph_syntax::Error;

/// Why evaluation of a term stopped early.
pub enum Stop {
    Diag(Error),
}

impl From<Error> for Stop {
    fn from(d: Error) -> Stop {
        Stop::Diag(d)
    }
}

pub type R<T> = Result<T, Stop>;

pub fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(Stop::Diag(Error::new(code, span, msg)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Quot,
    Rem,
    Neg,
    Abs,
    Lt,
    Le,
    Eq,
    Not,
    IsWhole,
    ToF64,
    ToF32,
    Len,
    Has,
    /// A vector at a proven position.
    Index,
    /// A vector at a position that may be past either end, counted from the end when it is
    /// below 0 (book section 4, Lists): the member, or `None` (an `Option`).
    At,
    /// A map at a proven key.
    MapAt,
    Push,
    Concat,
    Assoc,
    Keys,
    TextLen,
    Text(TextOp),
    List(ListOp),
    /// A Rust `format!`: the format text (a constant), then the values for its holes.
    Format,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagKey {
    Rational,
    F64,
    F32,
    Str,
    Keyword,
    Map,
    Site,
    User(usize),
    Extern(usize),
    /// The i-th alternative of a closed set of known values.
    Alt(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EachKind {
    Map,
    Filter,
    /// Whether a test holds for every element.
    All,
    /// The lists the template gives for each element, one after another (a `for` with
    /// more than one `in` part over lists that arrive while the program runs).
    FlatMap,
    /// Whether the list is in a set of lists (book section 4), as the program runs: the
    /// automaton `Cx::dfas[i]` read over the members in one pass. The template gives each
    /// member's class (which of the automaton's member sets it is in).
    Dfa(usize),
}

/// A set of lists as the program runs (`EachKind::Dfa`): a deterministic automaton over the
/// classes of members. `table[state * classes + class]` is the next state; `accept[state]`
/// whether a list may end there.
#[derive(Clone, Debug, PartialEq)]
pub struct Dfa {
    pub start: u32,
    pub classes: u32,
    pub table: Vec<u32>,
    pub accept: Vec<bool>,
    /// The set of lists, as the language writes it (for what is left, section 13).
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    MkRecord(Vec<(Value, TermId)>),
    Field(TermId, Value),
    /// The same value viewed at the type recorded for this term.
    Cast(TermId),
    Extern(usize, Vec<TermId>),
    Call(usize, Vec<TermId>),
    /// collection, then (for fold) the initial value, then captured values.
    Each(EachKind, usize, Vec<TermId>),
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
            Term::Field(_, v) => Term::Field(k[0], v.clone()),
            Term::Cast(_) => Term::Cast(k[0]),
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
            Term::TagIs(a, _) | Term::KeyIn(a, _) | Term::Field(a, _) | Term::Cast(a) => vec![*a],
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
    /// How Rust gives its result, when not as the store of `result`.
    pub edge: Option<Edge>,
}

/// How a Rust function the library uses gives its result, when that is not the store of its
/// set: the library's text-to-number is a number or `NotANumber` for the program, and an
/// `Option` of the number from Rust (`None` for `NotANumber`).
#[derive(Clone)]
pub enum Edge {
    /// `Option<rust>`, whose `Some` holds a value of `inner`.
    Option { inner: Rc<Desc>, rust: &'static str },
}

pub struct Template {
    pub name: String,
    pub params: Vec<Rc<Desc>>,
    pub body: Option<TermId>,
    pub result: Rc<Desc>,
    /// Values not known that the template reads from around it, given as extra inputs.
    pub captured: Vec<TermId>,
}

#[derive(Clone)]
pub struct Port {
    pub name: String,
    /// The type the graph sees.
    pub ty: Rc<Desc>,
    pub span: Span,
}

pub struct Cx {
    pub terms: Vec<Term>,
    pub term_desc: Vec<Rc<Desc>>,
    /// Each term once: keyed by the term and the number of its type (`desc_id`).
    pub intern: FastMap<(Term, u32), TermId>,
    /// Types numbered by sameness: a cache by allocation (each `Rc` seen is kept alive so its
    /// address stays its own), then by value.
    pub desc_by_ptr: FastMap<*const Desc, u32>,
    pub desc_by_value: BTreeMap<Rc<Desc>, u32>,
    pub desc_kept: Vec<Rc<Desc>>,
    pub gfacts: Vec<Fact>,
    /// `prove` of a term with no local facts, or with local facts its proof does not read
    /// (`facts_apart_from`), while `gfacts` has this length: facts only grow, so an answer
    /// stays right until one is added.
    pub prove_memo: FastMap<TermId, crate::facts::V3>,
    pub prove_memo_at: usize,
    /// (what `facts_apart_from` works with, kept to be used again)
    pub apart_asked: Vec<TermId>,
    pub apart_stack: Vec<TermId>,
    pub apart_seen: FastSet<TermId>,
    /// `lin` of each term, once worked out.
    pub lin_memo: std::cell::RefCell<FastMap<TermId, crate::facts::Lin>>,
    /// For a test `TagIs(x, Alt(i))` of which set of lists a value is (`[Int32; _] |
    /// [Str; _]`): the type of that alternative, so the code generator finds its variant.
    pub alt_descs: FastMap<TermId, Rc<Desc>>,
    /// Casts that read one variant of a choice of values (the variant proven to be there):
    /// a read, not a computation.
    pub variant_casts: FastSet<TermId>,
    /// `repr_of`, kept: the types with a Rust representation, and those without.
    pub repr_memo: std::collections::BTreeMap<Rc<Desc>, crate::graph::Repr>,
    pub repr_none: std::collections::BTreeSet<Rc<Desc>>,
    /// (codegen loop 6) The sets of maps Rust gives whose every value the program only looks
    /// up in: Rust's `HashMap` (`repr_of`), not the persistent `Map`.
    pub hash_map_descs: std::collections::BTreeSet<Rc<Desc>>,
    /// For each exact term that may not be whole: how large the integers of its numerator,
    /// its denominator and the work making it can be (`facts::RatBound`), or `None` when
    /// nothing bounds them.
    pub rat_bounds: FastMap<TermId, Option<crate::facts::RatBound>>,
    /// For each type of such terms, the largest integer any of them needs (`None`: one of them
    /// is not bounded). Its Rust form is the narrowest `Ratio` that holds it, or a
    /// `BigRational` (`graph::Cx::repr_of`).
    pub rat_work: std::collections::BTreeMap<Rc<Desc>, Option<num_bigint::BigInt>>,
    /// For each term, whether it waits for a member to be given: it reads a symbol
    /// (`Term::Sym`, a value the compiler reasons about while compiling, such as the `x` of
    /// `Congruent`'s `has`) or a walk's member (`Term::Param`). A term reading a symbol never
    /// reaches Rust (lowering puts the inputs Rust gives in its place); one reading a walk's
    /// member reaches it as part of a walk Rust runs. Neither counts for `rat_work` when made:
    /// a walk's step counts when a walk of it is made of what Rust runs (`count_fractions`).
    pub deferred: Vec<bool>,
    /// Whether the terms made or read now count for `rat_work` (not while lowering a struct
    /// Rust does not see: its steps are not written).
    pub count_fractions: bool,
    /// The terms counted for `rat_work`, each once, with what they are made of.
    pub fraction_counted: FastSet<TermId>,
    pub lfacts: Vec<Fact>,
    /// The first truth fact on each term, kept beside the facts so `learn` need not scan them:
    /// global ones for good, local ones with the index of their fact, undone by `reset`.
    pub gtruth: FastMap<TermId, bool>,
    pub ltruth: FastMap<TermId, bool>,
    pub ltruth_log: Vec<(usize, TermId)>,
    /// Whether a contradiction is among the global facts; the first local one's index.
    pub gcontra: bool,
    pub lcontra: Option<usize>,

    pub tags: Vec<Rc<TagDef>>,
    pub extern_tys: Vec<Rc<ExternTy>>,
    pub extern_fns: Vec<ExternFn>,
    pub templates: Vec<Template>,
    /// For a template that asks for its own answers as the program runs (a struct that
    /// combines with itself, `Term::Call`): the definition it is the work of, the names of
    /// its givens (its parameters, in order), and how its answers are kept (its
    /// `build.memoize`, `postlude.answers`), set by the lowering.
    pub answers: std::collections::HashMap<usize, (String, Vec<String>, crate::Answers)>,
    /// Which steps are named and which worked out where they are read (`postlude.inlining`),
    /// set by the lowering; `graph::plan` obeys it.
    pub inlining: crate::Inlining,
    /// The automata of `EachKind::Dfa`.
    pub dfas: Vec<Dfa>,
    pub ports: Vec<Port>,

    pub depth: u32,
    pub sites: Vec<Span>,
    pub next_sym: usize,
    /// Template being built, if any: (template index).
    pub building: Vec<usize>,

    pub t_true: Rc<TagDef>,
    pub t_false: Rc<TagDef>,
    pub d_bool: Rc<Desc>,
    /// The library's sized integer sets by name (`Int32`), for their Rust types.
    pub sized: Vec<(String, Rc<Desc>)>,
    /// A name for a term the program reaches through a field: the first field it was read
    /// as (`db`, `class`), for the Rust local or field that holds it.
    pub term_names: FastMap<TermId, String>,
    /// Names of `term_names` given by a field of one of the library's definitions that the
    /// program reads (`menu.at`): a field of the program's own that names the term later
    /// (`written: (join: …).text`) takes their place.
    pub weak_names: FastSet<TermId>,
    /// Names for a choice not yet written as a term, by its condition and its two sides
    /// (`side_key_…`): the field it was given as, put on the `Select` when it is made.
    pub choice_names: FastMap<(TermId, String, String), String>,
    /// The conditions `choice_names` has a name under: a `Select` on another condition looks
    /// for none (its sides' keys are texts, made only when they could find one).
    pub choice_conds: FastSet<TermId>,
    /// Operand `i` of the operation `t`, a known value the program reaches through a name:
    /// that name as written (`cal.offset`, `limit`), for the Rust constant it becomes. On
    /// the use, not the term: one interned constant serves every place it is written.
    pub operand_names: FastMap<(TermId, u8), String>,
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
        let di = self.desc_id(&d);
        let next = self.terms.len() as TermId;
        match self.intern.entry((t, di)) {
            std::collections::hash_map::Entry::Occupied(e) => {
                let id = *e.get();
                if self.count_fractions && !self.deferred[id as usize] {
                    self.count_for_rust(id);
                }
                id
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                let term = e.key().0.clone();
                let deferred = matches!(term, Term::Sym(_) | Term::Param(..))
                    || term.children().iter().any(|k| self.deferred[*k as usize]);
                self.terms.push(term);
                self.term_desc.push(d.clone());
                self.deferred.push(deferred);
                e.insert(next);
                if self.count_fractions && !deferred {
                    self.count_for_rust(next);
                }
                next
            }
        }
    }

    /// Counts a term Rust may run for the Rust form of exact numbers (`rat_work`): it, what it
    /// is made of, and the steps of the walks it makes (their members' terms), each once.
    fn count_for_rust(&mut self, t: TermId) {
        if self.fraction_counted.contains(&t) {
            return;
        }
        let mut stack = vec![t];
        while let Some(x) = stack.pop() {
            if !self.fraction_counted.insert(x) {
                continue;
            }
            // (a step that reads a symbol is reasoning, not a step Rust runs)
            if matches!(self.terms[x as usize], Term::Sym(_)) {
                continue;
            }
            if crate::facts::may_be_fraction(&self.term_desc[x as usize].clone()) {
                self.note_fraction(x);
            }
            if let Term::Each(_, tpl, _) | Term::Call(tpl, _) = &self.terms[x as usize] {
                if let Some(b) = self.templates.get(*tpl).and_then(|t| t.body) {
                    stack.push(b);
                }
            }
            stack.extend(self.terms[x as usize].children());
        }
    }

    /// The term, if it has been made, without making it.
    pub fn find_term(&self, t: Term, d: &Rc<Desc>) -> Option<TermId> {
        let di = match self.desc_by_ptr.get(&Rc::as_ptr(d)) {
            Some(i) => *i,
            None => *self.desc_by_value.get(d)?,
        };
        self.intern.get(&(t, di)).copied()
    }

    /// The number of this type: the same for every type the same as it.
    fn desc_id(&mut self, d: &Rc<Desc>) -> u32 {
        if let Some(i) = self.desc_by_ptr.get(&Rc::as_ptr(d)) {
            return *i;
        }
        let n = self.desc_by_value.len() as u32;
        let i = *self.desc_by_value.entry(d.clone()).or_insert(n);
        self.desc_by_ptr.insert(Rc::as_ptr(d), i);
        self.desc_kept.push(d.clone());
        i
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
            Value::Num(r) => range(Some(num_rational::BigRational::clone(&r.clone())), Some(num_rational::BigRational::clone(&r.clone())), is_whole(r)),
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

    pub fn site(&mut self, span: Span) -> u32 {
        self.sites.push(span);
        (self.sites.len() - 1) as u32
    }

    /// `select(c, a, b)` with the trivial cases folded.
    /// Names `t` by a field of the program's (`weak`: by a field of the library's that the
    /// program reads), unless a field named it first; a weak name gives way to another.
    pub fn name_term(&mut self, t: TermId, n: &str, weak: bool) {
        match self.term_names.get(&t) {
            Some(_) if !self.weak_names.contains(&t) => {}
            Some(_) if weak => {}
            _ => {
                self.term_names.insert(t, n.to_string());
                if weak {
                    self.weak_names.insert(t);
                } else {
                    self.weak_names.remove(&t);
                }
            }
        }
    }

    pub fn select(&mut self, c: TermId, a: TermId, b: TermId, d: Rc<Desc>) -> TermId {
        if let Some(k) = self.term_const_bool(c) {
            return if k { a } else { b };
        }
        if a == b {
            return a;
        }
        // `if c then true else false` is `c`
        if self.term_const_bool(a) == Some(true) && self.term_const_bool(b) == Some(false) {
            return c;
        }
        let t = self.term(Term::Select(c, a, b), d);
        if self.choice_conds.contains(&c) {
            let side = |cx: &Self, x: TermId| match &cx.terms[x as usize] {
                Term::Const(v) => side_key_val(v),
                _ => side_key_term(x),
            };
            let k = (c, side(self, a), side(self, b));
            if let Some(n) = self.choice_names.get(&k).cloned() {
                self.term_names.entry(t).or_insert(n);
            }
        }
        t
    }
    pub fn and_term(&mut self, a: TermId, b: TermId) -> TermId {
        // a test already asked
        let mut x = a;
        loop {
            if x == b {
                return a;
            }
            match &self.terms[x as usize] {
                Term::Select(p, q, f) if self.term_const_bool(*f) == Some(false) => {
                    if *q == b {
                        return a;
                    }
                    x = *p;
                }
                _ => break,
            }
        }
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
        if a == b {
            return a;
        }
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

/// A side of a choice as `choice_names` keys it: a known value by itself.
pub fn side_key_val(v: &Value) -> String {
    format!("v{v:?}")
}

/// A side of a choice as `choice_names` keys it: a term by its id.
pub fn side_key_term(t: TermId) -> String {
    format!("t{t}")
}
