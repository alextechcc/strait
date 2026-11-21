//! The Rust boundary (book section 12): what the evaluator leaves for run time, lowered to
//! the residual layer the code generator reads (`Compiled`, `GraphExport`, `Port`, `Output`
//! and the terms of `Cx`).
//!
//! Every name of the file is looked at once it has been worked out:
//!
//! - a known number, text or Bool becomes a constant of the same name;
//! - a struct definition that is used as a store (an alternative of a choice, named with
//!   `extern`, or one with no computed field left for run time) becomes the store of its set:
//!   a Rust struct of its given fields that are not known to one value;
//! - a choice of struct definitions (`Step: Inc | Dbl`) becomes an `enum` of their stores;
//! - a struct with computed fields left for run time becomes a Rust type that runs it
//!   (`GraphExport`): its inputs are the given fields its outputs read, its outputs its
//!   computed fields;
//! - a known value of a set with a store becomes a constant built in `const` code.
//!
//! How a struct is run: a new value of the definition is made whose term is a fresh symbol
//! `I`. Each field is read through the evaluator; a given field not known is the term
//! `Field(I, name)` (and `Field(Field(I, a), b)` for a field of a given struct). The terms of
//! the outputs are then rewritten so that each such path that is an input becomes
//! `Term::Port(k)`; reads of a field of an input kept by a store stay `Term::Field` on the
//! port, and inside the arm of a run-time choice of which alternative a value is, the value is
//! seen as that alternative (`Term::Cast` to the alternative's store).

use super::eval::Ev;
use super::val::*;
use crate::cx::{Diag, Port, PortKind, TagKey, Term};
use crate::value::{Desc, ExternTy, TermId, Value};
use crate::{Compiled, Export, GraphExport, Output};
use graph_syntax::book as ast;
use proc_macro2::{Span, TokenStream};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

/// What the new pipeline adds to `Compiled` for the code generator: the stores, the known
/// values built in `const` code, and the program for go-to-definition.
pub struct BookItems {
    pub stores: Vec<StoreDef>,
    pub knowns: Vec<KnownDef>,
    pub program: ast::Program,
    /// Names given a store with `extern`, with the path.
    pub externs: Vec<(ast::Name, Option<ast::RustPath>)>,
    /// What could not be given a Rust item, and why (shown by tests; not an error).
    pub notes: Vec<String>,
    /// For each struct Rust runs (by the span of its name): where each output's field is
    /// written, so that its getter goes to the statement.
    pub output_spans: Vec<(Span, Vec<(String, Span)>)>,
}

/// The store of a set: a generated Rust type, or one named with `extern`.
pub struct StoreDef {
    /// The Rust name of the generated type (and the prefix of its `Look` and `Parts`).
    pub name: String,
    /// Where the name is defined in the program.
    pub span: Span,
    pub kind: StoreKind,
    /// `extern Name = path;`: the Rust type that keeps the values, in place of a generated one.
    pub ext: Option<TokenStream>,
    /// Its entry in `Cx::extern_tys`: terms of this set are recorded as `Desc::Extern` of it.
    pub ty: usize,
}

pub enum StoreKind {
    /// A struct: its stored fields (given, not known to one value), each with its set.
    Struct { fields: Vec<StoredField> },
    /// A choice of structs: each alternative's variant name, span and store.
    Enum { alts: Vec<(String, Span, usize)> },
    /// A list store (section 10): the library's `List` store, or one named with `extern`, with
    /// the set of its members (a number or Bool so far).
    List { elem: Rc<Desc> },
}

pub struct StoredField {
    pub name: String,
    pub span: Span,
    pub desc: Rc<Desc>,
    /// For a field kept by a store of its own.
    pub store: Option<usize>,
}

/// A known value of a set that has a store: a constant built with the store's `const` code.
pub struct KnownDef {
    pub name: String,
    pub span: Span,
    pub store: usize,
    /// The stored fields' values, in the store's order.
    pub fields: Vec<Value>,
}

fn diag(code: &'static str, span: Span, msg: impl Into<String>) -> Diag {
    Diag {
        code,
        msg: msg.into(),
        span,
    }
}

fn book_diag(e: super::BookError) -> Diag {
    let code: &'static str = match e.code.as_str() {
        "E-NEVER" => "E-NEVER",
        "E-NO-FIELD" => "E-NO-FIELD",
        "E-NAME" => "E-NAME",
        "E-SYNTAX" => "E-SYNTAX",
        "E-UNSUPPORTED" => "E-UNSUPPORTED",
        "E-DEPTH" => "E-DEPTH",
        "E-MATCH" => "E-MATCH",
        _ => "E-BOOK",
    };
    let msg = if e.line > 0 {
        format!("{} (line {} of the program)", e.message, e.line)
    } else {
        e.message
    };
    diag(code, Span::call_site(), msg)
}

pub fn upper_camel(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

const OPERATOR_FIELDS: [&str; 7] = ["add", "sub", "mul", "div", "rem", "eq", "cmp"];

/// Compile the inside of `graph_book! { … }`: the book's notation in, what the code
/// generator reads out.
pub fn compile_tokens(ts: TokenStream, manifest_dir: Option<PathBuf>) -> Result<Compiled, Diag> {
    let program = ast::parse_program(ts).map_err(|e| diag(e.code, e.span, e.msg))?;
    compile_program(program, manifest_dir)
}

/// The same, from text (for tests).
pub fn compile_str(src: &str) -> Result<Compiled, Diag> {
    let program = ast::parse_program_str(src).map_err(|e| diag(e.code, e.span, e.msg))?;
    compile_program(program, None)
}

fn compile_program(program: ast::Program, manifest_dir: Option<PathBuf>) -> Result<Compiled, Diag> {
    // `extern` items are read here; the evaluator sees the statements and tags.
    let mut externs = Vec::new();
    let mut ext_tys = Vec::new();
    let mut fns = Vec::new();
    let mut items = Vec::new();
    for it in &program.items {
        match it {
            ast::Item::ExternType(e) => {
                externs.push((e.name.clone(), e.path.clone()));
                ext_tys.push(e.clone());
            }
            ast::Item::ExternRustFn(e) => fns.push(e.clone()),
            ast::Item::Include(i) => {
                return Err(diag(
                    "E-UNSUPPORTED",
                    i.span,
                    "not built yet: `include` (section 12)",
                ))
            }
            other => items.push(other.clone()),
        }
    }
    let stripped = ast::Program { items };
    let bp =
        super::compile_parsed_with(&stripped, |ev| super::externs::register(ev, &fns, &ext_tys))
            .map_err(book_diag)?;
    let mut ev = bp.into_ev();
    ev.cx.manifest_dir = manifest_dir;
    let mut lw = Lower {
        ev: &mut ev,
        stores: vec![],
        store_by_keys: HashMap::new(),
        knowns: vec![],
        exports: vec![],
        notes: vec![],
        output_spans: vec![],
        ext: externs
            .iter()
            .map(|(n, p)| (n.name.clone(), (n.span, p.clone())))
            .collect(),
        sym_paths: HashMap::new(),
        lib_ext: library_externs(),
        list_stores: HashMap::new(),
    };
    lw.run()?;
    let Lower {
        stores,
        knowns,
        exports,
        notes,
        output_spans,
        ..
    } = lw;
    let unit_env =
        crate::value::new_scope(ev.cx.prelude_env.clone(), crate::value::ScopeKind::Plain);
    // The evaluator's values are kept as long chains of structs and their memos; dropping
    // them goes deep enough to overflow the stack, and the compiler's process ends soon.
    let cx = std::mem::replace(&mut ev.cx, crate::Cx::new().0);
    std::mem::forget(ev);
    Ok(Compiled {
        cx,
        exports,
        unit_env,
        items: vec![],
        book: Some(BookItems {
            stores,
            knowns,
            program,
            externs,
            notes,
            output_spans,
        }),
    })
}

/// What a given field of a struct being run is to Rust.
#[derive(Clone)]
enum Given {
    /// A number, text or Bool: an input of its own, of this set.
    Scalar(Rc<Desc>),
    /// A value kept by a store (a named struct or choice): one input of that store's type.
    Store(usize),
}

struct Lower<'a> {
    ev: &'a mut Ev,
    stores: Vec<StoreDef>,
    /// The store of each struct definition, by the literals it is made of.
    store_by_keys: HashMap<Vec<usize>, usize>,
    knowns: Vec<KnownDef>,
    exports: Vec<Export>,
    notes: Vec<String>,
    output_spans: Vec<(Span, Vec<(String, Span)>)>,
    ext: BTreeMap<String, (Span, Option<ast::RustPath>)>,
    /// A symbol the evaluator made for a struct given whole (a field read before it was
    /// looked at here), and the field of the value it is: (value's term, field name).
    sym_paths: HashMap<TermId, (TermId, String)>,
    /// The library's `extern` lines (`library.graph`): the default stores.
    lib_ext: BTreeMap<String, ast::RustPath>,
    /// List stores made so far, by their Rust type.
    list_stores: HashMap<String, usize>,
}

/// The `extern` lines of the library (`extern List = graph_std::VecList;`).
fn library_externs() -> BTreeMap<String, ast::RustPath> {
    let mut out = BTreeMap::new();
    if let Ok(p) = ast::parse_program_str(super::library::LIBRARY_SOURCE) {
        for it in p.items {
            if let ast::Item::ExternType(e) = it {
                if let Some(path) = e.path {
                    out.insert(e.name.name, path);
                }
            }
        }
    }
    out
}

/// The set of lists a value not known is in, when it is one (`[Int32 for _ in Finite]`).
fn list_set_of(v: &V) -> Option<Rc<ListSetV>> {
    match v {
        V::ListSet(l) => Some(l.clone()),
        V::Inter(xs) => xs.iter().find_map(list_set_of),
        V::Res(_, s) => list_set_of(s),
        _ => None,
    }
}

/// The Rust type of a number or Bool kept in a list store.
fn scalar_tokens(cx: &mut crate::Cx, d: &Rc<Desc>, span: Span) -> Option<TokenStream> {
    use crate::graph::Repr;
    let r = cx.repr_of(d, span).ok()?;
    let s = match r {
        Repr::Int(t) => t.name(),
        Repr::F64 => "f64",
        Repr::F32 => "f32",
        Repr::Bool => "bool",
        _ => return None,
    };
    s.parse().ok()
}

impl Lower<'_> {
    fn def_span(&self, i: usize) -> Span {
        for s in &self.ev.defs[i].sources {
            match s {
                super::eval::Source::Stmt(st) | super::eval::Source::Pat(st) => {
                    if let Some(n) = st.left.as_name() {
                        return n.span;
                    }
                    return st.span;
                }
                super::eval::Source::Tag(sp) => return *sp,
            }
        }
        Span::call_site()
    }

    fn run(&mut self) -> Result<(), Diag> {
        // the program's own names (the library's follow them in `defs`)
        let n = self.ev.defs.iter().take_while(|d| !d.lib).count();
        let mut values = Vec::new();
        for i in 0..n {
            let v = self.ev.name_value(i).map_err(book_diag)?;
            values.push(v);
        }
        // an `extern` name with no definition is carried, not looked inside (`externs.rs`)
        let defined = self.ev.by_name.clone();
        self.ext.retain(|name, _| defined.contains_key(name));
        // 1. which struct definitions are stores: alternatives of a choice, `extern`ed ones,
        //    and those with nothing computed left for run time
        let mut store_defs: BTreeSet<usize> = BTreeSet::new();
        let mut enum_defs = Vec::new();
        let key_of_def: Vec<Option<Vec<usize>>> = values
            .iter()
            .map(|v| match v {
                V::Struct(sv) => Some(sv.lit_keys()),
                _ => None,
            })
            .collect();
        let def_with_keys = |k: &Vec<usize>| key_of_def.iter().position(|d| d.as_ref() == Some(k));
        for (i, v) in values.iter().enumerate() {
            if let V::Union(alts) = v {
                if alts.iter().all(|a| matches!(a, V::Struct(_))) {
                    let mut ok = true;
                    for a in alts.iter() {
                        let V::Struct(sv) = a else { unreachable!() };
                        match def_with_keys(&sv.lit_keys()) {
                            Some(d) => {
                                store_defs.insert(d);
                            }
                            None => ok = false,
                        }
                    }
                    if ok {
                        enum_defs.push(i);
                    } else {
                        self.notes.push(format!(
                            "`{}`: a choice of structs that are not each a named definition has no Rust form yet",
                            self.ev.defs[i].name
                        ));
                    }
                }
            }
        }
        for (i, v) in values.iter().enumerate() {
            if let V::Struct(sv) = v {
                let name = self.ev.defs[i].name.clone();
                if self.ext.contains_key(&name) || store_defs.contains(&i) {
                    store_defs.insert(i);
                    continue;
                }
                let span = self.def_span(i);
                let a = self.analyse(sv, span)?;
                if a.computed.is_empty() && !a.given.is_empty() {
                    store_defs.insert(i);
                }
            }
        }
        // 2. the stores of structs (fields that hold a store are made first)
        let mut busy = BTreeSet::new();
        for &i in &store_defs {
            if let Err(d) = self.struct_store(i, &values, &store_defs, &mut busy) {
                self.notes
                    .push(format!("`{}`: {}: {}", self.ev.defs[i].name, d.code, d.msg));
            }
        }
        // 3. the stores of choices
        for &i in &enum_defs {
            let V::Union(alts) = &values[i] else {
                unreachable!()
            };
            let mut out = Vec::new();
            for a in alts.iter() {
                let V::Struct(sv) = a else { unreachable!() };
                let d = def_with_keys(&sv.lit_keys()).unwrap();
                let Some(s) = self.store_by_keys.get(&sv.lit_keys()).copied() else {
                    continue;
                };
                out.push((upper_camel(&self.ev.defs[d].name), self.def_span(d), s));
            }
            if out.len() != alts.len() {
                self.notes.push(format!(
                    "`{}`: an alternative has no store, so the choice has none",
                    self.ev.defs[i].name
                ));
                continue;
            }
            let name = upper_camel(&self.ev.defs[i].name);
            let span = self.def_span(i);
            let ext = self.ext_tokens(&self.ev.defs[i].name.clone());
            let idx = self.new_store(name, span, StoreKind::Enum { alts: out }, ext);
            let _ = idx;
        }
        // 4. constants, known values of a store, and the structs Rust runs
        for i in 0..n {
            let name = self.ev.defs[i].name.clone();
            let span = self.def_span(i);
            match &values[i] {
                V::Val(x) => match x {
                    Value::Num(r) if crate::value::is_whole(r) => self.exports.push(Export::Const {
                        rust_name: name,
                        value: x.clone(),
                        span,
                    }),
                    Value::Num(_) => self.notes.push(format!(
                        "`{name}`: an exact number that is not whole has no Rust form"
                    )),
                    Value::F64(_) | Value::F32(_) | Value::Str(_) => {
                        self.exports.push(Export::Const {
                            rust_name: name,
                            value: x.clone(),
                            span,
                        })
                    }
                    v if self.ev.cx.as_bool(v).is_some() => self.exports.push(Export::Const {
                        rust_name: name,
                        value: x.clone(),
                        span,
                    }),
                    _ => self.notes.push(format!("`{name}`: a tag has no Rust item of its own yet")),
                },
                V::Struct(sv) if !store_defs.contains(&i) => {
                    let sv = sv.clone();
                    // a struct that cannot be run yet gets no Rust item (and a note); the
                    // others are still made
                    if let Err(d) = self.struct_item(i, &sv, span) {
                        self.notes.push(format!("`{}`: {}: {}", self.ev.defs[i].name, d.code, d.msg));
                    }
                }
                V::Struct(_) | V::Union(_) => {}
                V::List(l) if l.tail.is_none() && l.items.iter().all(|x| matches!(x, V::Val(_))) => {
                    let l = l.clone();
                    self.known_list(i, &l, span)?;
                }
                _ => self.notes.push(format!(
                    "`{name}`: a set of many values has no Rust item of its own (it is used where it is named)"
                )),
            }
        }
        Ok(())
    }

    fn ext_tokens(&self, name: &str) -> Option<TokenStream> {
        self.ext.get(name).map(|(sp, p)| match p {
            Some(p) => p.tokens.clone(),
            None => {
                let i = proc_macro2::Ident::new(name, *sp);
                quote_ident(i)
            }
        })
    }

    fn new_store(
        &mut self,
        name: String,
        span: Span,
        kind: StoreKind,
        ext: Option<TokenStream>,
    ) -> usize {
        let tokens = match &ext {
            Some(t) => t.clone(),
            None => quote_ident(proc_macro2::Ident::new(&name, span)),
        };
        let id = self.ev.cx.extern_tys.len();
        self.ev.cx.extern_tys.push(Rc::new(ExternTy {
            id,
            name: name.clone(),
            path: tokens.to_string(),
            tokens,
        }));
        self.stores.push(StoreDef {
            name,
            span,
            kind,
            ext,
            ty: id,
        });
        self.stores.len() - 1
    }

    fn store_desc(&self, s: usize) -> Rc<Desc> {
        Rc::new(Desc::Extern(
            self.ev.cx.extern_tys[self.stores[s].ty].clone(),
        ))
    }

    /// The store of the struct definition `i`: its given fields not known to one value.
    fn struct_store(
        &mut self,
        i: usize,
        values: &[V],
        store_defs: &BTreeSet<usize>,
        busy: &mut BTreeSet<usize>,
    ) -> Result<Option<usize>, Diag> {
        let V::Struct(sv) = &values[i] else {
            return Ok(None);
        };
        if let Some(s) = self.store_by_keys.get(&sv.lit_keys()) {
            return Ok(Some(*s));
        }
        let span = self.def_span(i);
        let name = self.ev.defs[i].name.clone();
        if !busy.insert(i) {
            return Err(diag(
                "E-UNSUPPORTED",
                span,
                format!("not built yet: the store of `{name}`, which keeps a value of itself"),
            ));
        }
        let a = self.analyse(sv, span)?;
        let mut fields = Vec::new();
        for (f, g) in &a.given {
            let fspan = field_span(sv, f).unwrap_or(span);
            match g {
                GivenField::Scalar(d) if self.ev.cx.repr_of(d, fspan).is_err() => {
                    self.notes.push(format!(
                        "`{name}`: its field `{f}` is in `{d}`, which has no Rust form, so the set has no store"
                    ));
                    busy.remove(&i);
                    return Ok(None);
                }
                GivenField::Scalar(d) => fields.push(StoredField {
                    name: f.clone(),
                    span: fspan,
                    desc: d.clone(),
                    store: None,
                }),
                GivenField::Struct(keys) | GivenField::Choice(keys) => {
                    let d = values.iter().position(|v| match v {
                        V::Struct(s2) => &s2.lit_keys() == keys,
                        _ => false,
                    });
                    let s = match d {
                        Some(d) if store_defs.contains(&d) => {
                            self.struct_store(d, values, store_defs, busy)?
                        }
                        _ => None,
                    };
                    let Some(s) = s else {
                        return Err(diag(
                            "E-UNSUPPORTED",
                            fspan,
                            format!("not built yet: the field `{f}` of `{name}` holds a struct that is not a named definition, so it has no store"),
                        ));
                    };
                    let desc = self.store_desc(s);
                    fields.push(StoredField {
                        name: f.clone(),
                        span: fspan,
                        desc,
                        store: Some(s),
                    });
                }
            }
        }
        let ext = self.ext_tokens(&name);
        let s = self.new_store(upper_camel(&name), span, StoreKind::Struct { fields }, ext);
        self.store_by_keys.insert(sv.lit_keys(), s);
        Ok(Some(s))
    }

    /// The fields of a new value of a struct definition, each as given, known or computed.
    fn analyse(&mut self, sv: &Rc<StructV>, span: Span) -> Result<Analysis, Diag> {
        let fresh = sv.fresh();
        let inst = self.ev.fresh_sym(crate::types::any());
        fresh.inst.set(Some(inst));
        let mut a = Analysis {
            inst,
            this: fresh.clone(),
            given: vec![],
            known: vec![],
            computed: vec![],
        };
        // fields whose statements name no other field first: a given struct gets its term
        // before a computed field copies it into a new value (`a & Quantity` in an arm)
        let all = fresh.fields();
        let mut order: Vec<String> = Vec::new();
        let mut later: Vec<String> = Vec::new();
        for f in &all {
            let mut names = Vec::new();
            for st in field_statements_ast(&fresh, f) {
                expr_names(&st.right, &mut names);
            }
            if names.iter().any(|n| all.contains(n) && n != f) {
                later.push(f.clone());
            } else {
                order.push(f.clone());
            }
        }
        order.extend(later);
        for f in order {
            let v = self.ev.field(&fresh, &f, span).map_err(book_diag)?;
            let own = self
                .ev
                .cx
                .term(Term::Field(inst, Value::kw(&f)), crate::types::any());
            match self.classify(&v, inst, &f, 0, span) {
                Class::Known => a.known.push(f),
                Class::GivenScalar(t) => {
                    let d = self.ev.cx.term_desc[t as usize].clone();
                    a.given.push((f, GivenField::Scalar(d)));
                }
                Class::GivenStruct(keys) => a.given.push((f, GivenField::Struct(keys))),
                Class::GivenChoice(keys) => a.given.push((f, GivenField::Choice(keys))),
                // operator fields (section 9) are how the struct is combined, not outputs
                Class::Computed if OPERATOR_FIELDS.contains(&f.as_str()) => {}
                Class::Computed => a.computed.push((f, v)),
            }
            let _ = own;
        }
        Ok(a)
    }

    /// A struct definition with computed fields left for run time: a Rust type that runs it.
    fn struct_item(&mut self, i: usize, sv: &Rc<StructV>, span: Span) -> Result<(), Diag> {
        let name = self.ev.defs[i].name.clone();
        let a = self.analyse(sv, span)?;
        if a.computed.is_empty() {
            if a.given.is_empty() {
                self.known_struct(&name, sv, span)?;
            }
            return Ok(());
        }
        // kept fields (section 12): the fields named in `next`. Rust gives their first value;
        // after each settle each is what `next` said at the settle before.
        let mut kept: Vec<String> = Vec::new();
        let mut outs: Vec<(Vec<String>, TermId)> = Vec::new();
        if let Some((_, nv)) = a.computed.iter().find(|(f, _)| f == "next").cloned() {
            let V::Struct(nsv) = nv else {
                return Err(diag(
                    "E-BOOK",
                    span,
                    format!("`next` of `{name}` is a struct: one field for each kept field"),
                ));
            };
            for k in nsv.fields() {
                if !a
                    .given
                    .iter()
                    .any(|(g, gf)| *g == k && matches!(gf, GivenField::Scalar(_)))
                {
                    return Err(diag(
                        "E-BOOK",
                        field_span(&nsv, &k).unwrap_or(span),
                        format!("`next.{k}` is given, but `{name}` has no given field `{k}` (not known) for it to keep"),
                    ));
                }
                let v = self.ev.field(&nsv, &k, span).map_err(book_diag)?;
                let n0 = outs.len();
                self.flatten(vec![k.clone()], v, &mut outs, span, 0)?;
                if outs.len() != n0 + 1 {
                    return Err(diag(
                        "E-UNSUPPORTED",
                        span,
                        format!("not built yet: `next.{k}` that is known, or a struct"),
                    ));
                }
                kept.push(k);
            }
        }
        // outputs: the computed fields, a number, text or Bool each; a computed struct gives
        // one output for each of its fields not known, named by the path
        for (f, v) in a.computed.clone() {
            if f == "next" {
                continue;
            }
            self.flatten(vec![f.clone()], v, &mut outs, span, 0)?;
        }
        if outs.is_empty() {
            // everything computed is known: nothing to run
            return Ok(());
        }
        // inputs: the given paths the outputs read
        let mut given: HashMap<Vec<String>, Given> = HashMap::new();
        self.given_paths(&a.this, a.inst, vec![], &mut given, span, 0)?;
        let mut sub = Subst {
            inst: a.inst,
            given,
            ports: vec![],
            port_of: HashMap::new(),
            memo: HashMap::new(),
        };
        let mut outputs = Vec::new();
        let ospans = outs
            .iter()
            .map(|(p, _)| (p.join("_"), path_span(&a.this, p).unwrap_or(span)))
            .collect();
        self.output_spans.push((span, ospans));
        // a kept field is an input whether or not anything reads it
        for k in &kept {
            let g = sub.given.get(&vec![k.clone()]).cloned().unwrap();
            self.port(&mut sub, &[k.clone()], g);
        }
        for (path, t) in outs {
            let nt = self.subst(&mut sub, t, &[], span)?;
            let mut desc = self.ev.cx.term_desc[nt as usize].clone();
            // a list worked out as the program runs is given to Rust in the store of `List`
            if let Ok(crate::graph::Repr::Vector(el)) = self.ev.cx.repr_of(&desc, span) {
                if let Ok(ed) = self.ev.cx.natural(&el, span) {
                    if let Some(s) = self.default_list_store(ed, span) {
                        desc = self.store_desc(s);
                    }
                }
            }
            outputs.push(Output {
                name: path.join("_"),
                term: nt,
                desc,
            });
        }
        let mut ports = Vec::new();
        for (path, g) in &sub.ports {
            let ty = match g {
                Given::Scalar(d) => d.clone(),
                Given::Store(s) => self.store_desc(*s),
            };
            let pspan = path_span(&a.this, path).unwrap_or(span);
            let is_kept = path.len() == 1 && kept.contains(&path[0]);
            ports.push(Port {
                name: path.join("_"),
                kind: if is_kept {
                    PortKind::Kept
                } else {
                    PortKind::Value
                },
                ty,
                source: None,
                start: None,
                span: pspan,
            });
        }
        let mut ge = GraphExport {
            rust_name: upper_camel(&name),
            ports,
            outputs,
            doors: vec![],
            source_doors: vec![],
            span,
        };
        // an input whose set says more than its Rust type is tested when it is given
        self.ev.cx.ports = std::mem::take(&mut ge.ports);
        let r = crate::graph::door_tests(&mut self.ev.cx, &mut ge);
        ge.ports = std::mem::take(&mut self.ev.cx.ports);
        r.map_err(|e| match e {
            crate::cx::Stop::Diag(d) => d,
            _ => diag("E-BOOK", span, "a test of an input could not be made"),
        })?;
        // every input and output needs a Rust form (section 12's table)
        for p in &ge.ports {
            let d = p.ty.clone();
            self.ev.cx.repr_of(&d, p.span).map_err(|_| diag("E-UNBOUNDED", p.span, format!("the input `{}` is in `{d}`, which has no Rust form (say a sized set such as `Int32`)", p.name)))?;
        }
        for o in &ge.outputs {
            let d = o.desc.clone();
            self.ev.cx.repr_of(&d, span).map_err(|_| diag("E-UNBOUNDED", span, format!("the output `{}` is in `{d}`, which has no Rust form (narrow it to a sized set with a `match`)", o.name)))?;
        }
        self.exports.push(Export::Graph(ge));
        Ok(())
    }

    /// A known list: a constant built by its store in `const` code. The store is that of a
    /// set the definition narrows (`table: Readings & [1, 2, 3]`), or the store of `List`.
    fn known_list(&mut self, i: usize, l: &Rc<ListV>, span: Span) -> Result<(), Diag> {
        let name = self.ev.defs[i].name.clone();
        let vals: Vec<Value> = l
            .items
            .iter()
            .map(|x| match x {
                V::Val(v) => v.clone(),
                _ => unreachable!(),
            })
            .collect();
        let member = V::union(l.items.clone());
        let member = match member {
            V::Union(_) => {
                // the smallest Rust number that holds them all
                let d = self.ev.to_desc(&member);
                let _ = d;
                member
            }
            m => m,
        };
        let elem = list_member_desc(&mut self.ev, &member);
        let Some(et) = scalar_tokens(&mut self.ev.cx, &elem, span) else {
            self.notes.push(format!("`{name}`: a known list of members that are not numbers or Bools has no Rust item yet"));
            return Ok(());
        };
        // a set named on the right of the definition, with a store of its own
        let mut path = None;
        for src in &self.ev.defs[i].sources {
            if let super::eval::Source::Stmt(st) = src {
                for n in top_names(&st.right) {
                    if let Some((_, Some(p))) = self.ext.get(&n) {
                        path = Some((n.clone(), p.tokens.clone()));
                    }
                }
            }
        }
        let (sname, tokens) = match path {
            Some(x) => x,
            None => {
                let p = match self.ext.get("List").cloned() {
                    Some((_, Some(p))) => p.tokens,
                    _ => match self.lib_ext.get("List") {
                        Some(p) => p.tokens.clone(),
                        None => return Ok(()),
                    },
                };
                ("List".to_string(), p)
            }
        };
        let tokens = with_member(tokens, et);
        let key = tokens.to_string();
        let s = match self.list_stores.get(&key) {
            Some(s) => *s,
            None => {
                let s = self.new_store(sname, span, StoreKind::List { elem }, Some(tokens));
                self.list_stores.insert(key, s);
                s
            }
        };
        self.knowns.push(KnownDef {
            name,
            span,
            store: s,
            fields: vals,
        });
        Ok(())
    }

    /// A struct whose fields are all known: a constant of its store, when its set has one.
    fn known_struct(&mut self, name: &str, sv: &Rc<StructV>, span: Span) -> Result<(), Diag> {
        // the store of a definition this value is a narrowing of
        let keys = sv.lit_keys();
        let mut found = None;
        for (k, s) in &self.store_by_keys {
            if k.iter().all(|x| keys.contains(x)) && !k.is_empty() {
                found = Some(*s);
            }
        }
        let Some(s) = found else {
            self.notes.push(format!(
                "`{name}`: a known struct whose set has no store has no Rust item yet"
            ));
            return Ok(());
        };
        let StoreKind::Struct { fields } = &self.stores[s].kind else {
            return Ok(());
        };
        let fnames: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
        let mut vals = Vec::new();
        for f in fnames {
            let v = self.ev.field(sv, &f, span).map_err(book_diag)?;
            match v {
                V::Val(x) => vals.push(x),
                _ => {
                    self.notes.push(format!(
                        "`{name}`: the field `{f}` is not a known number, text or Bool, so no constant is made yet"
                    ));
                    return Ok(());
                }
            }
        }
        self.knowns.push(KnownDef {
            name: name.to_string(),
            span,
            store: s,
            fields: vals,
        });
        Ok(())
    }

    /// The outputs a computed value gives: itself when it is a number, text or Bool, or each
    /// of its fields not known when it is a struct.
    fn flatten(
        &mut self,
        path: Vec<String>,
        v: V,
        outs: &mut Vec<(Vec<String>, TermId)>,
        span: Span,
        depth: u32,
    ) -> Result<(), Diag> {
        let what = path.join(".");
        match &v {
            V::Val(_) => Ok(()),
            V::Res(..) | V::Choice(..) => {
                if let V::Choice(..) = &v {
                    if has_struct(&v) {
                        return Err(diag(
                            "E-UNSUPPORTED",
                            span,
                            format!("not built yet: the output `{what}` is a run-time choice between structs"),
                        ));
                    }
                }
                let Some(t) = self.ev.term_of(&v) else {
                    return Err(diag("E-UNSUPPORTED", span, format!("not built yet: the output `{what}`")));
                };
                outs.push((path, t));
                Ok(())
            }
            V::Struct(sv) if depth < 4 => {
                let sv = sv.clone();
                for f in sv.fields() {
                    if OPERATOR_FIELDS.contains(&f.as_str()) {
                        continue;
                    }
                    let fv = match self.ev.field(&sv, &f, span) {
                        Ok(x) => x,
                        Err(e) => return Err(book_diag(e)),
                    };
                    let mut p = path.clone();
                    p.push(f);
                    self.flatten(p, fv, outs, span, depth + 1)?;
                }
                Ok(())
            }
            V::Guarded(..) | V::Never => Err(diag(
                "E-NEVER",
                span,
                format!("the output `{what}` may have no value: its set may be empty (narrow it with a `match`)"),
            )),
            _ => Err(diag(
                "E-UNSUPPORTED",
                span,
                format!("not built yet: the output `{what}` has no Rust form"),
            )),
        }
    }

    /// Every given path of a value being run, and what it is to Rust.
    fn given_paths(
        &mut self,
        sv: &Rc<StructV>,
        base: TermId,
        path: Vec<String>,
        out: &mut HashMap<Vec<String>, Given>,
        span: Span,
        depth: u32,
    ) -> Result<(), Diag> {
        if depth > 6 {
            return Ok(());
        }
        for f in sv.fields() {
            if OPERATOR_FIELDS.contains(&f.as_str()) {
                continue;
            }
            let v = match self.ev.field(sv, &f, span) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let mut p = path.clone();
            p.push(f.clone());
            match self.classify(&v, base, &f, 0, span) {
                Class::GivenScalar(_) if list_set_of(&v).is_some() => {
                    let ls = list_set_of(&v).unwrap();
                    let s = self.list_store(&ls, span)?;
                    out.insert(p, Given::Store(s));
                }
                Class::GivenScalar(t) => {
                    out.insert(p, Given::Scalar(self.ev.cx.term_desc[t as usize].clone()));
                }
                Class::GivenStruct(keys) | Class::GivenChoice(keys) => {
                    if let Some(s) = self.store_of_keys(&keys) {
                        out.insert(p, Given::Store(s));
                    } else if let V::Struct(s2) = &v {
                        let t = s2.inst.get().unwrap();
                        let s2 = s2.clone();
                        self.given_paths(&s2, t, p, out, span, depth + 1)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn store_of_keys(&self, keys: &[usize]) -> Option<usize> {
        if let Some(s) = self.store_by_keys.get(keys) {
            return Some(*s);
        }
        // a choice: the store whose alternatives are these definitions
        for (i, s) in self.stores.iter().enumerate() {
            if let StoreKind::Enum { alts } = &s.kind {
                let mut ks: Vec<usize> = Vec::new();
                for (_, _, a) in alts {
                    for (k, s2) in &self.store_by_keys {
                        if s2 == a {
                            ks.extend(k.iter().copied());
                        }
                    }
                }
                ks.sort();
                ks.dedup();
                if ks == keys {
                    return Some(i);
                }
            }
        }
        None
    }

    /// The path of fields from the value being run to `t`, if `t` is one.
    fn path_of(&self, t: TermId, inst: TermId) -> Option<Vec<String>> {
        if t == inst {
            return Some(vec![]);
        }
        match &self.ev.cx.terms[t as usize] {
            Term::Field(x, Value::Kw(k)) => {
                let mut p = self.path_of(*x, inst)?;
                p.push(k.to_string());
                Some(p)
            }
            Term::Sym(_) => {
                let (b, f) = self.sym_paths.get(&t)?.clone();
                let mut p = self.path_of(b, inst)?;
                p.push(f);
                Some(p)
            }
            _ => None,
        }
    }

    fn port(&mut self, sub: &mut Subst, path: &[String], g: Given) -> TermId {
        if let Some(t) = sub.port_of.get(path) {
            return *t;
        }
        let k = sub.ports.len();
        let d = match &g {
            Given::Scalar(d) => d.clone(),
            Given::Store(s) => self.store_desc(*s),
        };
        sub.ports.push((path.to_vec(), g));
        let t = self.ev.cx.term(Term::Port(k), d);
        sub.port_of.insert(path.to_vec(), t);
        t
    }

    /// `t` with each given path an input, and inside the arm of a choice of which
    /// alternative a value is, the value seen as that alternative.
    fn subst(
        &mut self,
        sub: &mut Subst,
        t: TermId,
        arms: &[(TermId, usize)],
        span: Span,
    ) -> Result<TermId, Diag> {
        if let Some(r) = sub.memo.get(&(t, arms.to_vec())) {
            return Ok(*r);
        }
        let r = self.subst_inner(sub, t, arms, span)?;
        sub.memo.insert((t, arms.to_vec()), r);
        Ok(r)
    }

    fn subst_inner(
        &mut self,
        sub: &mut Subst,
        t: TermId,
        arms: &[(TermId, usize)],
        span: Span,
    ) -> Result<TermId, Diag> {
        let term = self.ev.cx.terms[t as usize].clone();
        let desc = self.ev.cx.term_desc[t as usize].clone();
        if let Some(p) = self.path_of(t, sub.inst) {
            if p.is_empty() {
                return Err(diag(
                    "E-UNSUPPORTED",
                    span,
                    "not built yet: the whole struct being run used as a value",
                ));
            }
            // the longest given prefix
            for n in (1..=p.len()).rev() {
                let pre = &p[..n];
                if let Some(g) = sub.given.get(pre).cloned() {
                    let mut cur = self.port(sub, pre, g.clone());
                    let mut cur_store = match g {
                        Given::Store(s) => Some(s),
                        Given::Scalar(_) => None,
                    };
                    let mut prefix_term = self.prefix_term(t, p.len() - n);
                    let _ = &mut prefix_term;
                    for (j, f) in p[n..].iter().enumerate() {
                        let Some(s) = cur_store else {
                            return Err(diag(
                                "E-UNSUPPORTED",
                                span,
                                format!("not built yet: reading `{f}` of a number"),
                            ));
                        };
                        // seen as one alternative, inside the arm that knows which it is
                        let orig_prefix = self.prefix_term(t, p.len() - n - j);
                        let s = match &self.stores[s].kind {
                            StoreKind::Enum { alts } => {
                                let alts = alts.clone();
                                let Some((_, ai)) = arms.iter().find(|(x, _)| *x == orig_prefix)
                                else {
                                    // read in every alternative alike
                                    let fd = self.field_desc_any(&alts, f, span)?;
                                    cur = self
                                        .ev
                                        .cx
                                        .term(Term::Field(cur, Value::kw(f)), fd.0.clone());
                                    cur_store = fd.1;
                                    continue;
                                };
                                let a = alts[*ai].2;
                                let ad = self.store_desc(a);
                                cur = self.ev.cx.term(Term::Cast(cur), ad);
                                a
                            }
                            StoreKind::Struct { .. } => s,
                            StoreKind::List { .. } => {
                                return Err(diag(
                                    "E-UNSUPPORTED",
                                    span,
                                    format!(
                                        "not built yet: reading `{f}` of a list kept by a store"
                                    ),
                                ))
                            }
                        };
                        let StoreKind::Struct { fields } = &self.stores[s].kind else {
                            unreachable!()
                        };
                        let Some(fd) = fields.iter().find(|x| &x.name == f) else {
                            return Err(diag(
                                "E-UNSUPPORTED",
                                span,
                                format!(
                                    "not built yet: reading `{f}`, which the store does not keep"
                                ),
                            ));
                        };
                        let (fdesc, fstore) = (fd.desc.clone(), fd.store);
                        cur = self.ev.cx.term(Term::Field(cur, Value::kw(f)), fdesc);
                        cur_store = fstore;
                    }
                    // the evaluator's set for the value may be narrower than the store's
                    if cur_store.is_none()
                        && self.ev.cx.term_desc[cur as usize] != desc
                        && !matches!(*desc, Desc::Any)
                    {
                        cur = self.ev.cx.term(Term::Cast(cur), desc);
                    }
                    return Ok(cur);
                }
            }
            return Err(diag(
                "E-UNSUPPORTED",
                span,
                format!(
                    "not built yet: `{}` is read as a whole value from Rust",
                    p.join(".")
                ),
            ));
        }
        match &term {
            Term::Sym(_) => {
                if std::env::var_os("GRAPH_DEBUG").is_some() {
                    eprintln!(
                        "symbol {t} left; runner inst {}; known paths {:?}",
                        sub.inst, self.sym_paths
                    );
                }
                return Err(diag(
                    "E-UNSUPPORTED",
                    span,
                    "not built yet: a value the evaluator leaves as a symbol (a struct that combines with itself on values not known, which needs template terms)",
                ));
            }
            Term::Select(c, a, b) => {
                if let Term::TagIs(x, TagKey::Alt(i)) = self.ev.cx.terms[*c as usize].clone() {
                    let nc = self.subst(sub, *c, arms, span)?;
                    let mut aa = arms.to_vec();
                    aa.push((x, i));
                    let na = self.subst(sub, *a, &aa, span)?;
                    // the other arm: when one alternative is left, it is that one
                    let mut bb = arms.to_vec();
                    if let Some(left) = self.last_alt(sub, x, *b, i) {
                        bb.push((x, left));
                    }
                    let nb = self.subst(sub, *b, &bb, span)?;
                    return Ok(self.ev.cx.term(Term::Select(nc, na, nb), desc));
                }
            }
            _ => {}
        }
        let kids = term.children();
        let mut nk = Vec::with_capacity(kids.len());
        for k in &kids {
            nk.push(self.subst(sub, *k, arms, span)?);
        }
        if nk == kids {
            return Ok(t);
        }
        let nt = with_children(&term, &nk);
        let desc = self.retype(&nt, desc);
        Ok(self.ev.cx.term(nt, desc))
    }

    /// The members' set of a term kept by a list store.
    fn list_elem(&self, t: TermId) -> Option<Rc<Desc>> {
        let Desc::Extern(e) = &*self.ev.cx.term_desc[t as usize] else {
            return None;
        };
        self.stores.iter().find_map(|s| match &s.kind {
            StoreKind::List { elem } if s.ty == e.id => Some(elem.clone()),
            _ => None,
        })
    }

    /// What a read of a list kept by a store gives: the evaluator records the length and the
    /// members of a list not known as `_`; the store says what they are.
    fn retype(&self, t: &Term, desc: Rc<Desc>) -> Rc<Desc> {
        match t {
            Term::Prim(crate::cx::Op::Len, a) if self.list_elem(a[0]).is_some() => {
                crate::value::range(
                    Some(crate::value::rat(0)),
                    Some(crate::value::pow2(63) - crate::value::rat(1)),
                    true,
                )
            }
            Term::Field(x, Value::Num(_)) => self.list_elem(*x).unwrap_or(desc),
            _ => desc,
        }
    }

    /// The store of `List` for these members: the program's `extern List`, or the library's.
    fn default_list_store(&mut self, elem: Rc<Desc>, span: Span) -> Option<usize> {
        let et = match &*elem {
            Desc::Str => "::std::string::String".parse().ok()?,
            _ => scalar_tokens(&mut self.ev.cx, &elem, span)?,
        };
        let p = match self.ext.get("List").cloned() {
            Some((_, Some(p))) => p.tokens,
            _ => self.lib_ext.get("List")?.tokens.clone(),
        };
        let tokens = with_member(p, et);
        let key = tokens.to_string();
        if let Some(s) = self.list_stores.get(&key) {
            return Some(*s);
        }
        let s = self.new_store("List".into(), span, StoreKind::List { elem }, Some(tokens));
        self.list_stores.insert(key, s);
        Some(s)
    }

    /// The store of a set of lists: the one named with `extern` for a set of the program
    /// that this is (`Readings`), or else the store of `List` (the program's `extern List`, or
    /// the library's). A store named without type arguments gets the member's store as one.
    fn list_store(&mut self, ls: &Rc<ListSetV>, span: Span) -> Result<usize, Diag> {
        let elem = self.ev.to_desc(&ls.member);
        let Some(et) = scalar_tokens(&mut self.ev.cx, &elem, span) else {
            return Err(diag(
                "E-UNSUPPORTED",
                span,
                "not built yet: a list of members that are not numbers or Bools, kept by a store",
            ));
        };
        let mut path: Option<(String, TokenStream)> = None;
        for i in 0..self.ev.n_user {
            let name = self.ev.defs[i].name.clone();
            let Some((_, Some(p))) = self.ext.get(&name).cloned() else {
                continue;
            };
            if let super::eval::DefState::Done(v) = &*self.ev.defs[i].state.borrow() {
                if list_set_of(v).is_some_and(|l| Rc::ptr_eq(&l, ls)) {
                    path = Some((name, p.tokens.clone()));
                }
            }
        }
        let (name, tokens) = match path {
            Some(x) => x,
            None => {
                let p = match self.ext.get("List").cloned() {
                    Some((_, Some(p))) => p,
                    _ => match self.lib_ext.get("List") {
                        Some(p) => p.clone(),
                        None => {
                            return Err(diag("E-UNSUPPORTED", span, "no store is named for `List`"))
                        }
                    },
                };
                ("List".to_string(), p.tokens)
            }
        };
        let tokens = with_member(tokens, et);
        let key = tokens.to_string();
        if let Some(s) = self.list_stores.get(&key) {
            return Ok(*s);
        }
        let s = self.new_store(name, span, StoreKind::List { elem }, Some(tokens));
        self.list_stores.insert(key, s);
        Ok(s)
    }

    /// The term `n` steps up a path of fields from `t`.
    fn prefix_term(&self, t: TermId, n: usize) -> TermId {
        let mut cur = t;
        for _ in 0..n {
            if let Term::Field(x, _) = &self.ev.cx.terms[cur as usize] {
                cur = *x;
            }
        }
        cur
    }

    /// In `select(tag_is(x, i), a, b)`, the one alternative left in `b` when `b` tests no
    /// other (the evaluator tests all but the last).
    fn last_alt(&self, sub: &Subst, x: TermId, b: TermId, i: usize) -> Option<usize> {
        let p = self.path_of(x, sub.inst)?;
        let Given::Store(s) = sub.given.get(&p)? else {
            return None;
        };
        let StoreKind::Enum { alts } = &self.stores[*s].kind else {
            return None;
        };
        if let Term::Select(c, ..) = &self.ev.cx.terms[b as usize] {
            if matches!(self.ev.cx.terms[*c as usize], Term::TagIs(y, TagKey::Alt(_)) if y == x) {
                return None;
            }
        }
        if alts.len() == i + 2 {
            Some(i + 1)
        } else {
            None
        }
    }

    fn field_desc_any(
        &self,
        alts: &[(String, Span, usize)],
        f: &str,
        span: Span,
    ) -> Result<(Rc<Desc>, Option<usize>), Diag> {
        let mut found: Option<(Rc<Desc>, Option<usize>)> = None;
        for (_, _, a) in alts {
            let StoreKind::Struct { fields } = &self.stores[*a].kind else {
                continue;
            };
            let Some(fd) = fields.iter().find(|x| x.name == f) else {
                return Err(diag("E-UNSUPPORTED", span, format!("not built yet: reading `{f}` of a choice whose alternatives do not all keep it")));
            };
            match &found {
                None => found = Some((fd.desc.clone(), fd.store)),
                Some((d, _)) if *d == fd.desc => {}
                Some(_) => return Err(diag("E-UNSUPPORTED", span, format!("not built yet: reading `{f}` of a choice whose alternatives keep it differently"))),
            }
        }
        found.ok_or_else(|| {
            diag(
                "E-UNSUPPORTED",
                span,
                format!("not built yet: reading `{f}`"),
            )
        })
    }
}

struct Subst {
    inst: TermId,
    given: HashMap<Vec<String>, Given>,
    ports: Vec<(Vec<String>, Given)>,
    port_of: HashMap<Vec<String>, TermId>,
    memo: HashMap<(TermId, Vec<(TermId, usize)>), TermId>,
}

struct Analysis {
    inst: TermId,
    this: Rc<StructV>,
    given: Vec<(String, GivenField)>,
    #[allow(dead_code)]
    known: Vec<String>,
    computed: Vec<(String, V)>,
}

enum GivenField {
    Scalar(Rc<Desc>),
    Struct(Vec<usize>),
    Choice(Vec<usize>),
}

enum Class {
    Known,
    GivenScalar(TermId),
    GivenStruct(Vec<usize>),
    GivenChoice(Vec<usize>),
    Computed,
}

fn strip_cast(cx: &crate::Cx, mut t: TermId) -> TermId {
    while let Term::Cast(x) = &cx.terms[t as usize] {
        t = *x;
    }
    t
}

impl Lower<'_> {
    fn is_own(&self, t: TermId, base: TermId, f: &str) -> bool {
        let t = strip_cast(&self.ev.cx, t);
        match &self.ev.cx.terms[t as usize] {
            Term::Field(b, Value::Kw(k)) => *b == base && &**k == f,
            Term::Sym(_) => self
                .sym_paths
                .get(&t)
                .is_some_and(|(b, k)| *b == base && k == f),
            _ => false,
        }
    }

    /// What a field of a value whose term is `base` is: given (its value is the field itself,
    /// not known), known, or computed from the others. A struct is given when each of its
    /// fields is known or given in it.
    fn classify(&mut self, v: &V, base: TermId, f: &str, depth: u32, span: Span) -> Class {
        match v {
            V::Val(_) => Class::Known,
            V::Res(t, _) if self.is_own(*t, base, f) => Class::GivenScalar(*t),
            V::Struct(sv) => {
                let own = self
                    .ev
                    .cx
                    .term(Term::Field(base, Value::kw(f)), crate::types::any());
                match sv.inst.get() {
                    Some(t) if self.is_own(t, base, f) => return Class::GivenStruct(sv.lit_keys()),
                    Some(t)
                        if matches!(self.ev.cx.terms[t as usize], Term::Sym(_))
                            && !self.sym_paths.contains_key(&t) =>
                    {
                        match (depth > 4, self.all_given(sv, t, depth, span)) {
                            (false, Some(true)) => {}
                            (false, Some(false)) => return Class::Known,
                            _ => return Class::Computed,
                        }
                        self.sym_paths.insert(t, (base, f.to_string()));
                        return Class::GivenStruct(sv.lit_keys());
                    }
                    Some(_) => return Class::Computed,
                    None => {}
                }
                sv.inst.set(Some(own));
                match (depth > 4, self.all_given(sv, own, depth, span)) {
                    (false, Some(true)) => Class::GivenStruct(sv.lit_keys()),
                    (false, Some(false)) => Class::Known,
                    _ => Class::Computed,
                }
            }
            V::Choice(..) => {
                let mut keys = Vec::new();
                if self.choice_of_views(v, base, f, &mut keys) {
                    keys.sort();
                    keys.dedup();
                    Class::GivenChoice(keys)
                } else {
                    Class::Computed
                }
            }
            _ => Class::Computed,
        }
    }

    /// Whether every field of a struct is known or given in it: `None` when one is computed,
    /// `Some(true)` when one is given, `Some(false)` when all are known.
    fn all_given(&mut self, sv: &Rc<StructV>, t: TermId, depth: u32, span: Span) -> Option<bool> {
        let mut any = false;
        for g in sv.fields() {
            if OPERATOR_FIELDS.contains(&g.as_str()) {
                continue;
            }
            let Ok(x) = self.ev.field(sv, &g, span) else {
                return None;
            };
            match self.classify(&x, t, &g, depth + 1, span) {
                Class::Computed => return None,
                Class::Known => {}
                _ => any = true,
            }
        }
        Some(any)
    }

    fn choice_of_views(&self, v: &V, base: TermId, f: &str, keys: &mut Vec<usize>) -> bool {
        match v {
            V::Choice(c, a, b) => {
                matches!(&self.ev.cx.terms[*c as usize], Term::TagIs(x, TagKey::Alt(_)) if self.is_own(*x, base, f))
                    && self.choice_of_views(a, base, f, keys)
                    && self.choice_of_views(b, base, f, keys)
            }
            V::Struct(sv) if sv.inst.get().is_some_and(|t| self.is_own(t, base, f)) => {
                keys.extend(sv.lit_keys());
                true
            }
            _ => false,
        }
    }
}

fn has_struct(v: &V) -> bool {
    match v {
        V::Struct(_) | V::List(_) => true,
        V::Choice(_, a, b) => has_struct(a) || has_struct(b),
        V::Guarded(_, x) => has_struct(x),
        _ => false,
    }
}

fn with_children(t: &Term, k: &[TermId]) -> Term {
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

fn quote_ident(i: proc_macro2::Ident) -> TokenStream {
    TokenStream::from(proc_macro2::TokenTree::Ident(i))
}

/// Where a field of a struct definition is written (its first statement).
fn field_span(sv: &StructV, f: &str) -> Option<Span> {
    for p in sv.pieces.iter().rev() {
        if let Piece::Lit { lit, skip, .. } = p {
            if skip.contains(f) {
                continue;
            }
            for st in &lit.stmts {
                if let ast::Left::Pattern(pt) = &st.left {
                    for n in pt.names() {
                        if n.name == f {
                            return Some(n.span);
                        }
                    }
                }
            }
        }
    }
    None
}

fn path_span(sv: &StructV, path: &[String]) -> Option<Span> {
    path.first().and_then(|f| field_span(sv, f))
}

#[cfg(test)]
mod tests {
    #[test]
    fn scale_lowers() {
        match super::compile_str(
            "scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };",
        ) {
            Ok(c) => assert_eq!(c.exports.len(), 1),
            Err(d) => panic!("{} {}", d.code, d.msg),
        }
    }
}

/// `path`, with the member's store as its type argument when it is written without one.
fn with_member(path: TokenStream, member: TokenStream) -> TokenStream {
    use proc_macro2::{Punct, Spacing, TokenTree};
    if path.to_string().contains('<') {
        return path;
    }
    let mut out = path;
    out.extend([TokenTree::Punct(Punct::new('<', Spacing::Alone))]);
    out.extend(member);
    out.extend([TokenTree::Punct(Punct::new('>', Spacing::Alone))]);
    out
}

/// The names that are operands of `&` at the top of an expression.
fn top_names(e: &ast::Expr) -> Vec<String> {
    match &e.kind {
        ast::ExprKind::Name(n) => vec![n.name.clone()],
        ast::ExprKind::Binary {
            op: ast::BinOp::Both,
            left,
            right,
            ..
        } => {
            let mut v = top_names(left);
            v.extend(top_names(right));
            v
        }
        _ => vec![],
    }
}

/// The set of the members of a known list, as one Rust number: an `Int32` when the members
/// are whole numbers that fit, as section 12 keeps a plain number, else the range they span.
fn list_member_desc(ev: &mut Ev, member: &V) -> Rc<Desc> {
    let vals: Vec<Value> = match member {
        V::Union(xs) => xs
            .iter()
            .filter_map(|x| {
                if let V::Val(v) = x {
                    Some(v.clone())
                } else {
                    None
                }
            })
            .collect(),
        V::Val(v) => vec![v.clone()],
        _ => vec![],
    };
    if !vals.is_empty()
        && vals
            .iter()
            .all(|v| matches!(v, Value::Num(r) if crate::value::is_whole(r)))
    {
        let nums: Vec<_> = vals
            .iter()
            .map(|v| {
                if let Value::Num(r) = v {
                    r.clone()
                } else {
                    unreachable!()
                }
            })
            .collect();
        let lo = nums.iter().min().unwrap().clone();
        let hi = nums.iter().max().unwrap().clone();
        let i32lo = -crate::value::pow2(31);
        let i32hi = crate::value::pow2(31) - crate::value::rat(1);
        if lo >= i32lo && hi <= i32hi {
            return crate::value::range(Some(i32lo), Some(i32hi), true);
        }
        return crate::value::range(Some(lo), Some(hi), true);
    }
    if vals.iter().all(|v| matches!(v, Value::F64(_))) {
        return Rc::new(Desc::F64);
    }
    if vals.iter().all(|v| matches!(v, Value::F32(_))) {
        return Rc::new(Desc::F32);
    }
    ev.to_desc(member)
}

/// The statements written about a field in the pieces of a struct.
pub(crate) fn field_statements_ast(sv: &StructV, f: &str) -> Vec<Rc<ast::Statement>> {
    let mut out = Vec::new();
    for p in sv.pieces.iter() {
        if let Piece::Lit { lit, skip, .. } = p {
            if skip.contains(f) {
                continue;
            }
            for st in &lit.stmts {
                if let ast::Left::Pattern(pt) = &st.left {
                    if pt.names().iter().any(|n| n.name == f) {
                        out.push(st.clone());
                    }
                }
            }
        }
    }
    out
}

/// Every name an expression mentions (over-approximate: names made in arms count too).
pub(crate) fn expr_names(e: &ast::Expr, out: &mut Vec<String>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(n) => out.push(n.name.clone()),
        K::Field { base, .. } => expr_names(base, out),
        K::Index { base, index } => {
            expr_names(base, out);
            expr_names(index, out);
        }
        K::Slice { base, from, to } => {
            expr_names(base, out);
            for x in from.iter().chain(to.iter()) {
                expr_names(x, out);
            }
        }
        K::Range { from, to } => {
            expr_names(from, out);
            for x in to.iter() {
                expr_names(x, out);
            }
        }
        K::Neg(x) | K::Not(x) | K::In(x) => expr_names(x, out),
        K::Bound { value, .. } => expr_names(value, out),
        K::Binary { left, right, .. } => {
            expr_names(left, out);
            expr_names(right, out);
        }
        K::List { items, rest } => {
            for x in items.iter().chain(rest.iter().map(|b| &**b)) {
                expr_names(x, out);
            }
        }
        K::Struct { entries } => {
            for en in entries {
                match en {
                    ast::Entry::Statement(st) => {
                        if let ast::Left::Condition(c) = &st.left {
                            expr_names(c, out);
                        }
                        expr_names(&st.right, out);
                    }
                    ast::Entry::Copy { from, .. } => expr_names(from, out),
                }
            }
        }
        K::ListFor(f) | K::StructFor(f) => {
            expr_names(&f.body, out);
            for c in &f.clauses {
                match c {
                    ast::Clause::Walk { list, .. } => expr_names(list, out),
                    ast::Clause::Condition(st) => expr_names(&st.right, out),
                }
            }
        }
        K::Match { subject, arms } => {
            expr_names(subject, out);
            for a in arms {
                expr_names(&a.result, out);
            }
        }
        _ => {}
    }
}
