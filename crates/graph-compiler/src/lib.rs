//! The compiler as a library: a program in the book's notation in (`Source`), a description
//! of what Rust runs out (`Compiled`), for the code generator; or its values (`BookProgram`),
//! for the REPLs.

pub mod book;
pub mod cx;
pub mod facts;
pub mod graph;
pub mod guard;
pub mod source;
pub mod support;
pub mod types;
pub mod value;

// what the code generator reads of the compiler's context
pub use cx::{
    err, Cx, EachKind, Edge, Error, Fact, Op, Port, Stop, TagKey, Template, Term, R,
};
pub use source::Source;
pub use value::*;

/// Whether a name is one of Rust's keywords (strict and reserved, every edition): the one list
/// the generator reads to write a program's name that is one (`r#type`; CLAUDE.md, "Generated
/// Rust": the language is never shaped around a target's reserved words).
pub fn rust_keyword(name: &str) -> bool {
    matches!(
        name,
        "as" | "break" | "const" | "continue" | "crate" | "else" | "enum" | "extern" | "false"
            | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop" | "match" | "mod" | "move"
            | "mut" | "pub" | "ref" | "return" | "self" | "Self" | "static" | "struct" | "super"
            | "trait" | "true" | "type" | "unsafe" | "use" | "where" | "while" | "async"
            | "await" | "dyn" | "abstract" | "become" | "box" | "do" | "final" | "macro"
            | "override" | "priv" | "typeof" | "unsized" | "virtual" | "yield" | "try" | "gen"
    )
}

use proc_macro2::Span;
use std::rc::Rc;

#[derive(Clone)]
pub struct Output {
    pub name: String,
    pub term: TermId,
    pub desc: Rc<Desc>,
}

#[derive(Clone)]
pub struct GraphExport {
    /// The struct's name in the program.
    pub name: String,
    pub rust_name: String,
    pub ports: Vec<Port>,
    pub outputs: Vec<Output>,
    /// Door tests for value ports whose Rust type has members outside the port's type:
    /// (port index, template whose body is the test).
    pub doors: Vec<(usize, usize)>,
    /// The struct's conditions that Rust tests when it is given inputs: (template whose
    /// body is the test, the ports it reads in the order of its parameters, the statement).
    pub checks: Vec<(usize, Vec<usize>, Span)>,
    /// For each of `checks`, the field (its path joined by `_`) that has no value unless the
    /// test holds (`value: Int8: n`), or `None` for a condition the program states.
    pub check_fields: Vec<Option<String>>,
    /// The fields that are whole structs known when compiling (`speed.unit`): each one
    /// constant of a plain struct type, rather than one per leaf.
    pub known_structs: Vec<KnownStruct>,
    /// The fields the struct lists that the program works out, in order: what Rust reads
    /// (`…Outputs` and the getters). A field that holds a struct is one output, a Rust
    /// struct of its fields worked out as the program runs; the steps of `outputs` are what
    /// they are made of.
    pub listed: Vec<Listed>,
    /// How its steps are kept once worked out: the postlude's choice (`postlude.keeping`,
    /// `graphlang.graph`), which the generator obeys.
    pub keeping: Keeping,
    /// How its walks are run: the postlude's choice (`postlude.parallel`), which the
    /// generator obeys.
    pub parallel: Running,
    pub span: Span,
}

/// How a step of a struct Rust runs is kept once worked out (a struct's `build.memoize`,
/// `graphlang.graph`): in a cell, until an input it reads changes, or worked out again at
/// each read. What a value is never depends on it, only what it costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// `Memoized`: kept in a cell once worked out.
    Memoized,
    /// `Recomputed`: worked out again at each read.
    Recomputed,
}

/// The postlude's choice of how the steps of one struct Rust runs are kept, for each kind of
/// step the Rust generator tells apart (`postlude.keeping` in `graphlang.graph` says what each
/// is): a few operations on a value Rust passes by value, more work on one, and a value Rust
/// lends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keeping {
    pub few: Keep,
    pub more: Keep,
    pub lent: Keep,
}

/// How the answers of a definition worked out for many givens as the program runs are kept
/// (`fib: { n, value: … }` asking for its own `value` at `n - 1` and `n - 2`): its
/// `build.memoize`, or the postlude's choice (`postlude.answers`). What a value is never
/// depends on it, only what it costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answers {
    /// `Recomputed`: none kept; each asked is worked out again.
    Recomputed,
    /// `Memoized`: every answer kept, by its givens.
    Memoized,
    /// `LRU: { capacity }`: the `capacity` most recently used kept, by their givens.
    Lru(usize),
    /// `Folded: { from, window }` (`postlude.folds`): a rule that reads its own members only
    /// a few keys back, worked out in one loop from its least key `from` up to the key asked,
    /// keeping only the `window` members before the one being worked out. Its one given is
    /// a whole number; none is kept between asks.
    Folded { from: i128, window: usize },
}

/// How a walk of a struct Rust runs is run (a struct's `build.parallel`, `graphlang.graph`):
/// its members' work at once, on several threads (`Parallel`, rayon's `par_iter`), or one
/// after another (`Sequential`). What a value is never depends on it, only what it costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Parallel,
    Sequential,
}

/// The postlude's choice of how the walks of one struct Rust runs are run, for each kind of
/// walk the Rust generator tells apart (`postlude.parallel`): one whose work for each member
/// is a few operations, one of a list whose set keeps it shorter than `at_least`, one whose
/// work is more, and a sum of floats; and the fewest members a walk at once gives a thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub few: Run,
    pub short: Run,
    pub more: Run,
    pub floats: Run,
    pub at_least: usize,
}

/// How a step of a struct Rust runs is written (`postlude.inlining`): worked out in the one
/// step that reads it, or a step of its own, named (a getter, or a cell). What a value is
/// never depends on it, only how the Rust reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    Inlined,
    Named,
}

/// The postlude's choice of which steps of a struct Rust runs are named, for each kind of
/// step the generator tells apart (`postlude.inlining`): a step one other step reads, and a
/// list a loop makes that one walk over it reads (walked with it, never made).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inlining {
    pub once: Naming,
    pub fused: Naming,
}

impl Default for Inlining {
    fn default() -> Self {
        Inlining { once: Naming::Inlined, fused: Naming::Inlined }
    }
}

impl Default for Running {
    fn default() -> Self {
        Running { few: Run::Sequential, short: Run::Sequential, more: Run::Sequential, floats: Run::Sequential, at_least: 64 }
    }
}

impl Running {
    /// Whether nothing runs at once, whatever the walk.
    pub fn sequential(&self) -> bool {
        [self.few, self.short, self.more, self.floats].iter().all(|r| *r == Run::Sequential)
    }
}

/// A field an exported struct lists, as Rust reads it.
#[derive(Clone, Debug)]
pub struct Listed {
    pub name: String,
    pub shape: Shape,
}

#[derive(Clone, Debug)]
pub enum Shape {
    /// One of the struct's `outputs`, by its index (a known one is a constant).
    Out(usize),
    /// A struct: the Rust type named `ty` (its definition's name in UpperCamel), of the fields
    /// of it worked out as the program runs; its known fields are constants, and a field
    /// Rust gives is not given back.
    Struct { ty: String, fields: Vec<(String, Shape)> },
}

/// A field of an exported struct that is a whole struct known when compiling.
#[derive(Clone)]
pub struct KnownStruct {
    /// How many of `outputs` come before it.
    pub at: usize,
    /// Its path joined by `_` (`speed_unit`).
    pub name: String,
    pub value: book::lower::PlainVal,
}

pub enum Export {
    Const {
        rust_name: String,
        value: Value,
        span: Span,
    },
    Graph(GraphExport),
}

pub struct Compiled {
    pub cx: Cx,
    pub exports: Vec<Export>,
    /// The program's stores and its tree (`book::lower`).
    pub items: book::lower::BookItems,
}

pub const DEFAULT_BUDGET: u64 = 10_000_000;
impl Cx {
    /// The compiler context the book's evaluator uses.
    pub fn new() -> Cx {
        let sp = Span::call_site();
        let mk = |id: usize, name: &str, has_payload: bool, failure: bool| {
            Rc::new(TagDef {
                id,
                name: name.to_string(),
                payload: Default::default(),
                has_payload,
                failure,
                user: false,
                impls: Default::default(),
                span: sp,
            })
        };
        let tags = vec![mk(0, "true", false, false), mk(1, "false", false, false)];
        let d_bool = union_of(vec![
            Rc::new(Desc::Tag(tags[0].clone(), None)),
            Rc::new(Desc::Tag(tags[1].clone(), None)),
        ]);
        let mut cx = Cx {
            terms: vec![],
            term_desc: vec![],
            intern: Default::default(),
            desc_by_ptr: Default::default(),
            desc_by_value: Default::default(),
            desc_kept: vec![],
            gfacts: vec![],
            prove_memo: Default::default(),
            prove_memo_at: 0,
            apart_asked: Vec::new(),
            apart_stack: Vec::new(),
            apart_seen: Default::default(),
            lin_memo: Default::default(),
            alt_descs: Default::default(),
            variant_casts: Default::default(),
            repr_memo: Default::default(),
            repr_none: Default::default(),
            hash_map_descs: Default::default(),
            rat_bounds: Default::default(),
            rat_work: Default::default(),
            deferred: Vec::new(),
            count_fractions: true,
            fraction_counted: Default::default(),
            lfacts: vec![],
            gtruth: Default::default(),
            ltruth: Default::default(),
            ltruth_log: vec![],
            gcontra: false,
            lcontra: None,
            t_true: tags[0].clone(),
            t_false: tags[1].clone(),
            tags,
            extern_tys: vec![],
            extern_fns: vec![],
            templates: vec![],
            answers: Default::default(),
            inlining: Default::default(),
            dfas: vec![],
            ports: vec![],
            depth: 0,
            sites: vec![],
            next_sym: 0,
            building: vec![],
            d_bool,
            sized: vec![],
            term_names: Default::default(),
            weak_names: Default::default(),
            choice_names: Default::default(),
            choice_conds: Default::default(),
            operand_names: Default::default(),
        };
        // the book's evaluator has its own sets: the residual layer needs only the sized
        // integer sets (to choose Rust's integer types) and `Int`
        for (name, bits, signed) in [
            ("Int8", 8, true),
            ("Int16", 16, true),
            ("Int32", 32, true),
            ("Int64", 64, true),
            ("Int128", 128, true),
            ("UInt8", 8, false),
            ("UInt16", 16, false),
            ("UInt32", 32, false),
            ("UInt64", 64, false),
        ] {
            let iv = facts::sized_iv(bits, signed);
            cx.sized.push((name.to_string(), range(iv.lo, iv.hi, true)));
        }
        cx
    }
}
