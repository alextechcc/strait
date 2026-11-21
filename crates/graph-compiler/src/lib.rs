//! The compiler as a library: a program in the book's notation in (`book`), a description
//! of what Rust runs out (`Compiled`), for the code generator.

pub mod book;
pub mod cx;
pub mod facts;
pub mod graph;
pub mod support;
pub mod types;
pub mod value;

pub use cx::*;
pub use value::*;

use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

pub struct Output {
    pub name: String,
    pub term: TermId,
    pub desc: Rc<Desc>,
}

pub struct GraphExport {
    pub rust_name: String,
    pub ports: Vec<Port>,
    pub outputs: Vec<Output>,
    /// Door tests for value ports whose Rust type has members outside the port's type:
    /// (port index, template whose body is the test).
    pub doors: Vec<(usize, usize)>,
    /// For a source port: tests for the keys and for the values the host provides.
    pub source_doors: Vec<(usize, Option<usize>, Option<usize>)>,
    pub span: Span,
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
    /// For a program in the book's notation (`book::lower`): its stores and its tree.
    pub book: Option<book::lower::BookItems>,
}

pub const DEFAULT_BUDGET: u64 = 10_000_000;
impl Cx {
    /// The compiler context the book's evaluator uses.
    pub fn new_book() -> Cx {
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
        let tags = vec![
            mk(0, "true", false, false),
            mk(1, "false", false, false),
            mk(2, "Some", true, false),
            mk(3, "None", false, false),
            mk(4, "Pending", false, false),
            mk(5, "Mismatch", true, true),
            mk(6, "Missing", true, true),
        ];
        *tags[2].payload.borrow_mut() = Some(types::any());
        *tags[5].payload.borrow_mut() = Some(Rc::new(Desc::Site));
        *tags[6].payload.borrow_mut() = Some(types::any());
        let d_bool = union_of(vec![
            Rc::new(Desc::Tag(tags[0].clone(), None)),
            Rc::new(Desc::Tag(tags[1].clone(), None)),
        ]);
        let mut cx = Cx {
            terms: vec![],
            term_desc: vec![],
            intern: Default::default(),
            gfacts: vec![],
            prove_memo: Default::default(),
            prove_memo_at: 0,
            repr_memo: Default::default(),
            repr_none: Default::default(),
            lfacts: vec![],
            alt_enums: vec![],
            records: vec![],
            rust_types: Default::default(),
            quiet: 0,
            memo_slots: BTreeSet::new(),
            t_true: tags[0].clone(),
            t_false: tags[1].clone(),
            t_some: tags[2].clone(),
            t_none: tags[3].clone(),
            t_pending: tags[4].clone(),
            t_mismatch: tags[5].clone(),
            t_missing: tags[6].clone(),
            tags,
            extern_tys: vec![],
            extern_fns: vec![],
            templates: vec![],
            ports: vec![],
            lints: vec![],
            steps: 0,
            depth: 0,
            sites: vec![],
            next_sym: 0,
            building: vec![],
            d_bool,
            d_int: None,
            sized: vec![],
            named_unions: vec![],
            manifest_dir: None,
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
        cx.d_int = Some(range(None, None, true));
        cx
    }
}
