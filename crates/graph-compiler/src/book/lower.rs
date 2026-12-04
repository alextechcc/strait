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
use crate::cx::{Error, Port, TagKey, Term};
use crate::value::{Desc, ExternTy, TermId, Value};
use crate::{Compiled, Export, GraphExport, Output};
use graph_syntax::book as ast;
use proc_macro2::{Span, TokenStream};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::cell::RefCell;
use std::rc::Rc;

/// Something of the program that got no Rust item: its name (`s`, or `s.f` for a field of
/// it), and why, as the error it is when Rust sees that name, pointing at the field or the
/// statement that is the reason.
#[derive(Clone, Debug)]
pub struct Note {
    pub name: String,
    pub why: Error,
}

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "`{}`: {}: {}", self.name, self.why.code, self.why.message)
    }
}

/// What the new pipeline adds to `Compiled` for the code generator: the stores, the known
/// values built in `const` code, and the program for go-to-definition.
pub struct BookItems {
    pub stores: Vec<StoreDef>,
    pub knowns: Vec<KnownDef>,
    /// Known structs of no store, each a constant of a plain struct type of its own field
    /// values (the type of the definition it narrows, `Dims`, or else its own, `Metre`).
    pub plain_types: Vec<PlainType>,
    pub plain_consts: Vec<PlainConst>,
    /// Known sets made with `in` from a list (`vowels: in ["a", "e"]`): constants of the
    /// library's set store.
    pub known_sets: Vec<KnownSet>,
    /// Exported sets of many values of one Rust type (`Count: in 0..=99`, `count: Int32 &
    /// >= 0`): a type alias, and the set's test when the set is narrower than the type.
    pub sets: Vec<SetItem>,
    /// The program's names of sets of many values that were worked out (`NamedSet`).
    pub named_sets: Vec<NamedSet>,
    /// The inputs and outputs of the structs Rust runs whose set is one the program names,
    /// the same set by what the compiler knows of both: (the struct's Rust name, whether it
    /// is an output, the index of the input or output, the set's name).
    pub set_of: Vec<(String, bool, usize, String)>,
    pub program: ast::Program,
    /// Names given a store with `extern`, with the path.
    pub externs: Vec<(ast::Name, Option<ast::RustPath>)>,
    /// What could not be given a Rust item, and why. Not an error here: it is one when the
    /// program makes that name visible (`name.build.visible: true;`, section 12), and the code
    /// generator reports it then.
    pub notes: Vec<Note>,
    /// For each struct Rust runs (by the span of its name): where each output's field is
    /// written, so that its getter goes to the statement.
    pub output_spans: Vec<(Span, Vec<(String, Span)>)>,
    /// The structs Rust runs, by their names in the program: what each is given and gives.
    pub runners: Vec<RunnerInfo>,
    /// The compiler's warnings (a pattern name that tests against one top-level value, say),
    /// for `cargo graph lint`.
    pub warnings: Vec<super::Error>,
    /// The names Rust sees (their `build.visible`, section 12), each with the Rust type that
    /// keeps its values when its `build.rust` names one.
    pub exported: Vec<super::settings::Visible>,
    /// The fields of a store's struct worked out from its stored fields (known, like
    /// `kind: "inc"`, or computed, like `result: x + 1`): by the store's index, as a struct
    /// Rust runs whose inputs are the stored fields and whose outputs are these fields.
    pub store_fields: Vec<(usize, GraphExport)>,
}

/// A struct Rust runs (section 12), as the program names it: its inputs and outputs, each by
/// its path of fields.
#[derive(Clone, Debug)]
pub struct RunnerInfo {
    pub name: String,
    pub rust_name: String,
    /// Each input: its path, the set it is in as the language writes a kind (`Float64`,
    /// `Int32`, `Str`, `Bool`, or `value` for a value kept by a store).
    pub inputs: Vec<(Vec<String>, String)>,
    pub outputs: Vec<Vec<String>>,
}

/// The store of a set: a generated Rust type, or one named with `extern`.
pub struct StoreDef {
    /// The Rust name of the generated type (and the prefix of its `Look` and `Parts`).
    pub name: String,
    /// Where the name is defined in the program.
    pub span: Span,
    pub kind: StoreKind,
    /// `Name.build.rust: "path";`: the Rust type that keeps the values, in place of a generated one.
    pub ext: Option<TokenStream>,
    /// Its entry in `Cx::extern_tys`: terms of this set are recorded as `Desc::Extern` of it.
    pub ty: usize,
    /// The Rust module it is written in: the included file that defines it, if any.
    pub module: Option<String>,
    /// (round 5) Named by where it is made (`{Struct}{field}`), not by the program: the
    /// field of an export it is read through may name it instead (`PortParserResult`).
    pub auto: bool,
}

#[derive(Clone)]
pub enum StoreKind {
    /// A struct: its stored fields (given, not known to one value), each with its set.
    Struct { fields: Vec<StoredField> },
    /// A choice of structs: each alternative's variant name, span and store.
    Enum { alts: Vec<(String, Span, usize)> },
    /// A list store (section 10): the library's `List` store, or one named with `extern`, with
    /// the set of its members (a number or Bool so far).
    List { elem: Rc<Desc> },
    /// `T | None` (section 12): `Option<T>`.
    Option { inner: Rc<Desc> },
    /// A value or one of some tags, a choice of tags, or a choice of values of different
    /// Rust types (section 12): an `enum` with a variant for each kind of value (`Value(T)`
    /// when there is one, else named for its type: `Int32(i32)`, `Str(String)`), and one
    /// variant for each tag (by its id).
    Choice {
        values: Vec<(String, Rc<Desc>)>,
        tags: Vec<(String, usize)>,
    },
    /// One of some known structs: an `enum` of field-less variants (which one it is).
    Known { alts: Vec<(String, Span)> },
    /// A map whose names arrive while the program runs (section 10): `HashMapStore<K, V>`,
    /// or `HashSetStore<K>` for a set held as data (`value` is `None`).
    Map {
        key: Rc<Desc>,
        value: Option<Rc<Desc>>,
    },
}

#[derive(Clone)]
pub struct StoredField {
    pub name: String,
    pub span: Span,
    pub desc: Rc<Desc>,
    /// For a field kept by a store of its own.
    pub store: Option<usize>,
}

/// A known set made from a list: its members, sorted, each once.
pub struct KnownSet {
    pub name: String,
    pub span: Span,
    pub elem: Rc<Desc>,
    pub members: Vec<Value>,
}

/// An exported set of many values whose members have one Rust type: its Rust form is that
/// type, named for the set (`pub type Count = u8;`), and, when the set is narrower than the
/// type, its test (`pub const fn is_count(x: u8) -> bool`), the template `test` whose one
/// parameter is the value.
pub struct SetItem {
    pub name: String,
    pub span: Span,
    pub desc: Rc<Desc>,
    /// The set as the program writes it, in backticks, for the doc of its Rust item.
    pub text: String,
    pub test: Option<usize>,
}

/// A name of the program for a set of many values of one Rust type (`Count: Int32: >= 0:
/// <= 999;`, `Age: Count;`): what the Rust type of an input in that set is named. Two names
/// of the same set (`desc`) are one type, the first written not as another name; the others
/// are aliases of it.
#[derive(Clone)]
pub struct NamedSet {
    pub name: String,
    pub span: Span,
    pub desc: Rc<Desc>,
    /// The name it is written as (`Age: Count;` is `Count`), when it is only another name.
    pub alias_of: Option<String>,
}

/// A known value of a set that has a store: a constant built with the store's `const` code.
/// A plain struct type for known values: each field with its Rust type.
#[derive(Clone, Debug)]
pub struct PlainType {
    pub name: String,
    pub span: Span,
    pub fields: Vec<(String, PlainTy)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlainTy {
    Int(crate::graph::IntTy),
    F64,
    F32,
    Str,
    Bool,
    /// Another plain type, by name.
    Named(String),
    /// A known list whose members have one plain type: an array of them.
    Array(Box<PlainTy>, usize),
    /// An exact number that is not whole (or a field one of whose values is not): a
    /// `Ratio` of this integer type.
    Ratio(crate::graph::IntTy),
}

/// A known value of a plain type.
#[derive(Clone, Debug)]
pub enum PlainVal {
    Scalar(Value),
    Struct(String, Vec<(String, PlainVal)>),
    /// A known list (`names: ["a", "b"]`).
    List(Vec<PlainVal>),
}

pub struct PlainConst {
    pub name: String,
    pub span: Span,
    pub value: PlainVal,
}

pub struct KnownDef {
    pub name: String,
    pub span: Span,
    pub store: usize,
    /// The stored fields' values, in the store's order.
    pub fields: Vec<Value>,
}

/// A name as a Rust `fn` names it: `MaxSize` and `max_size` are `max_size`.
pub fn snake_case(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A field's name made singular, for the struct of one of its members (`comments` →
/// `comment`, `entries` → `entry`, `boxes` → `box`); a name that does not end in `s` is
/// itself.
pub fn singular(s: &str) -> String {
    if let Some(stem) = s.strip_suffix("ies") {
        return format!("{stem}y");
    }
    for end in ["sses", "xes", "ches", "shes", "zes"] {
        if let Some(stem) = s.strip_suffix(end) {
            return format!("{stem}{}", &end[..end.len() - 2]);
        }
    }
    match s.strip_suffix('s') {
        Some(stem) if !stem.is_empty() && !stem.ends_with('s') => stem.to_string(),
        _ => s.to_string(),
    }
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

/// The operator fields (one list, kept in `opfields.rs`).
use super::include::Files;

/// The book's notation in, what the code generator reads out (`crate::Source::lower`): the
/// program's `include`s read relative to `manifest_dir` (or refused).
pub(crate) fn compile_program(
    program: ast::Program,
    manifest_dir: Option<PathBuf>,
    files: Files,
) -> Result<Compiled, Error> {
    // `include` (section 12): the files' statements, in place, relative to the crate
    let program = super::include::expand_in(&program, manifest_dir.as_deref(), files)?;
    // (an `extern` line for a name the program defines is its `build.rust` now)
    super::externs::refuse_defined_externs(&program)?;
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
                return Err(Error::new(
                    "E-UNSUPPORTED",
                    i.span,
                    "not built yet: `include` (section 12)",
                ))
            }
            other => items.push(other.clone()),
        }
    }
    let stripped = ast::Program {
        items,
        doc: program.doc.clone(),
        silences: program.silences.clone(),
        parts: program.parts.clone(),
    };
    let bp = super::compile_parsed(&stripped, None, Files::Read, false, |ev| {
        super::externs::register(ev, &fns, &ext_tys)
    })?;
    let warnings = bp.warnings();
    let mut ev = bp.into_ev();
    // what Rust sees (each name's `build.visible`, found when the program was checked), and
    // the Rust types that keep sets' values (`build.rust`): stores, as `extern` types are
    let export_lines = std::mem::take(&mut ev.visible);
    for (i, path) in ev.rust_settings()? {
        let name = graph_syntax::book::Name { name: graph_syntax::book::Sym::from(ev.defs[i].name.clone()), span: path.span };
        externs.push((name, Some(path)));
    }
    ev.for_rust = true;
    let mut lw = Lower {
        ev: &mut ev,
        stores: vec![],
        store_by_keys: HashMap::new(),
        knowns: vec![],
        plain: vec![],
        known_struct_outs: vec![],
        struct_out_vals: vec![],
        known_sets: vec![],
        set_items: vec![],
        exported: export_lines.iter().filter(|e| e.path.is_none()).map(|e| e.def).collect(),
        exports: vec![],
        notes: vec![],
        output_spans: vec![],
        runners: vec![],
        store_fields: vec![],
        ext: externs
            .iter()
            .map(|(n, p)| (n.name.to_string(), (n.span, p.clone())))
            .collect(),
        sym_paths: HashMap::new(),
        lib_ext: library_externs(),
        list_stores: HashMap::new(),
        choice_stores: HashMap::new(),
        sets: Sets::default(),
        walking: vec![],
        empty_tests: vec![],
        runner: String::new(),
        cur_field: String::new(),
        cur_list_set: None,
        cur_struct: None,
        struct_tys: vec![],
        first_field_span: None,
        implied_pending: vec![],
        properties: vec![],
        float_order: vec![],
        fixing_calls: BTreeSet::new(),
    };
    lw.properties = postlude_properties(lw.ev)?;
    let r = lw.run();
    // the lowering is part of the compile's request (`eval::Budget`)
    if let Some(e) = lw.ev.budget_error() {
        return Err(e);
    }
    r?;
    postlude_answers(lw.ev)?;
    lw.ev.check_passes(Span::call_site())?;
    lw.ev.cx.inlining = postlude_inlining(lw.ev)?;
    let (named_sets, set_of) = lw.named_sets();
    let (plain_types, plain_consts) = lw.plain_items();
    let Lower {
        stores,
        knowns,
        known_sets,
        set_items,
        exports,
        notes,
        output_spans,
        runners,
        store_fields,
        float_order,
        ..
    } = lw;
    let warnings = super::silence::with_late(warnings, float_order, &program.silences);
    // The evaluator's values are kept as long chains of structs and their memos; dropping
    // them goes deep enough to overflow the stack, and the compiler's process ends soon.
    let cx = std::mem::replace(&mut ev.cx, crate::Cx::new());
    // the evaluator's values hold each other in cycles through struct memos: emptied first,
    // they are freed when the evaluator is dropped
    ev.made.forget_memos();
    drop(ev);
    Ok(Compiled {
        cx,
        exports,
        items: BookItems {
            stores,
            knowns,
            plain_types,
            plain_consts,
            known_sets,
            sets: set_items,
            named_sets,
            set_of,
            program,
            externs,
            notes,
            output_spans,
            runners,
            warnings,
            exported: export_lines,
            store_fields,
        },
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

/// The postlude's value of `expr` (`graphlang.graph`), read in the library's own scope.
fn postlude_value(ev: &mut Ev, expr: &str) -> Result<V, Error> {
    let e = ast::parse_expr_str(expr)?;
    let env = ev.lib_env.clone();
    let saved = ev.save();
    let r = ev.eval(&e, &env).and_then(|v| ev.need(v, e.span));
    ev.restore(saved);
    r
}

/// The id a postlude definition is (`Memoized: id;`). A pass's answer is compared with it by
/// identity, never by how the answer's tag is spelt: a program's own `Memoized` is not the
/// postlude's. (The definition itself is still found by its name in the library, as the
/// runtime's are, until they carry marks: OPEN_QUESTIONS 128.)
fn postlude_id(ev: &mut Ev, name: &str) -> Option<Value> {
    let &i = ev.lib_by_name.get(name)?;
    match ev.name_value(i).ok()? {
        V::Val(t @ Value::Tag(..)) => Some(t),
        _ => None,
    }
}

/// Which of the postlude's ids `v` is, as the position in `names` of the definition it is.
fn which_postlude_id(ev: &mut Ev, v: &V, names: &[&str]) -> Option<usize> {
    let V::Val(x @ Value::Tag(..)) = v else { return None };
    names
        .iter()
        .position(|n| postlude_id(ev, n).is_some_and(|t| super::ops::same_value(x, &t)))
}

/// The `capacity` of a value made with the postlude's `LRU`, read as the one field `LRU`
/// writes; `None` when `LRU` did not make it (asked by its literal, as a list is by `List`'s).
fn lru_capacity(ev: &mut Ev, sv: &Rc<StructV>, span: Span) -> Result<Option<V>, Error> {
    let Some(&i) = ev.lib_by_name.get("LRU") else { return Ok(None) };
    let V::Struct(lru) = ev.name_value(i)? else { return Ok(None) };
    if !super::forc::made_by(sv, &lru.lit_keys()) {
        return Ok(None);
    }
    let fields = lru.fields();
    let mut it = fields.iter();
    let (Some(f), None) = (it.next(), it.next()) else { return Ok(None) };
    let c = ev.field(sv, f, span)?;
    ev.need(c, span).map(Some)
}

/// `RuleReads` (`graphlang.graph`) as a value of the language: how a rule reads its own
/// members (the facts `postlude.folds` and `postlude.members` are given).
pub(crate) fn rule_reads_text(back: &[i128], other: bool, from: Option<i128>) -> String {
    let back: Vec<String> = back.iter().map(|c| c.to_string()).collect();
    let from = from.map_or_else(|| "None".to_string(), |f| f.to_string());
    format!("{{ back: [{}], other: {other}, from: {from} }}", back.join(", "))
}

/// The `from` and `window` of a value made with the postlude's `Folded` (asked by its
/// literal, as `LRU` is); `None` when `Folded` did not make it. A window that is no whole
/// number above 0, or a `from` that is not whole, is `E-POSTLUDE`.
pub(crate) fn folded_of(ev: &mut Ev, v: &V, span: Span) -> Result<Option<(i128, usize)>, Error> {
    use num_traits::ToPrimitive;
    let V::Struct(sv) = v else { return Ok(None) };
    let Some(&i) = ev.lib_by_name.get("Folded") else { return Ok(None) };
    let V::Struct(folded) = ev.name_value(i)? else { return Ok(None) };
    if !super::forc::made_by(sv, &folded.lit_keys()) {
        return Ok(None);
    }
    let mut whole = |f: &str| -> Result<Option<i128>, Error> {
        let x = ev.field(sv, f, span)?;
        Ok(match ev.need(x, span)? {
            V::Val(Value::Num(n)) if n.is_integer() => n.to_integer().to_i128(),
            _ => None,
        })
    };
    match (whole("from")?, whole("window")?) {
        (Some(from), Some(w)) if w > 0 && w <= usize::MAX as i128 => Ok(Some((from, w as usize))),
        _ => Err(Error::new("E-POSTLUDE", span, "a `Folded` with no whole `from`, or a `window` that is no whole number above 0")),
    }
}

/// The implementation properties the postlude names (`postlude.properties`).
pub(crate) fn postlude_properties(ev: &mut Ev) -> Result<Vec<String>, Error> {
    postlude_texts(ev, "postlude.properties")
}

/// A list of texts the postlude says (`postlude.properties`, `postlude.compiling`).
pub(crate) fn postlude_texts(ev: &mut Ev, path: &str) -> Result<Vec<String>, Error> {
    let v = postlude_value(ev, path)?;
    let mut out = Vec::new();
    for m in ev.list_items(&v, Span::call_site())?.unwrap_or_default() {
        if let V::Val(Value::Str(s)) = ev.need(m, Span::call_site())? {
            out.push(s.to_string());
        }
    }
    Ok(out)
}

/// The postlude's choice of how the steps of the struct the program calls `name` are kept
/// (`postlude.keeping`, `graphlang.graph`), given the struct's settings (`settings.rs`): the
/// generator obeys it.
fn postlude_keeping(ev: &mut Ev, name: &str, span: Span) -> Result<crate::Keeping, Error> {
    let v = match ev.by_name.get(name).copied() {
        Some(i) => ev.postlude_choice("keeping", i, span)?,
        None => {
            let build = V::Struct(StructV::new(vec![], None, &ev.made));
            ev.postlude_given("keeping", "build", build, span)?
        }
    };
    let V::Struct(sv) = &v else {
        return Err(Error::new("E-POSTLUDE", span, format!("`postlude.keeping` of `{name}` is not a struct")));
    };
    let mut one = |f: &str| -> Result<crate::Keep, Error> {
        let x = ev.field(sv, f, span)?;
        match which_postlude_id(ev, &x, &["Memoized", "Recomputed"]) {
            Some(0) => Ok(crate::Keep::Memoized),
            Some(_) => Ok(crate::Keep::Recomputed),
            None => Err(Error::new(
                "E-POSTLUDE",
                span,
                format!("`postlude.keeping` of `{name}` gives its `{f}` as `{}`, not `Memoized` or `Recomputed`", ev.set_text(&x, 0)),
            )),
        }
    };
    Ok(crate::Keeping { few: one("few")?, more: one("more")?, lent: one("lent")? })
}

/// The postlude's choice of how the answers of each definition that asks for its own answers
/// as the program runs are kept (`postlude.answers`, `graphlang.graph`), given the
/// definition's settings and how many times its work asks for its own answers: for each such
/// template, in `cx.answers`, which the generator obeys.
fn postlude_answers(ev: &mut Ev) -> Result<(), Error> {
    let span = Span::call_site();
    // (a struct that combines with itself, by the literals of its definition; a rule that
    // reads its own members, by the name of the definition that holds it)
    let mut tpls: Vec<(usize, Result<Vec<usize>, String>, Vec<String>)> =
        ev.call_texts.iter().map(|(t, (k, g))| (*t, Ok(k.clone()), g.clone())).collect();
    tpls.extend(ev.rule_calls.iter().map(|(t, (owner, key))| (*t, Err(owner.clone()), vec![key.clone()])));
    tpls.sort();
    for (tpl, keys, given) in tpls {
        if ev.cx.templates.get(tpl).is_none_or(|t| t.body.is_none()) {
            continue;
        }
        // the definition made of these literals, or that holds the rule
        let def = match &keys {
            Ok(keys) => ev.defs.iter().position(|d| {
                matches!(&*d.state.borrow(), super::eval::DefState::Done(V::Struct(sv)) if sv.lit_keys() == *keys)
            }),
            Err(owner) => ev.by_name.get(owner).copied(),
        };
        let name = match (def, &keys) {
            (Some(i), _) => ev.defs[i].name.clone(),
            (None, Err(owner)) => owner.clone(),
            (None, Ok(_)) => ev.cx.templates[tpl].name.clone(),
        };
        let calls = asks_of_itself(&ev.cx, tpl);
        let mut given_facts = vec![("calls".to_string(), V::Val(Value::int(calls)))];
        // a rule that reads its own members: how it reads them, for `postlude.members`, which
        // may fold it into a loop over a window (`Folded`)
        let mut facts: Option<(Vec<i128>, bool, Option<i128>, bool)> = None;
        let part = match &keys {
            Err(_) => {
                let (back, other) = ev.cx.asks_back(tpl);
                let from = match ev.cx.templates[tpl].params.as_slice() {
                    [d] => crate::Cx::whole_from(d),
                    _ => None,
                };
                let rd = ev.cx.templates[tpl].result.clone();
                // (and a struct kept by a store, the member of a rule over lists: a loop keeps
                // it as a local, as it keeps a number)
                let over_lists = matches!(ev.cx.templates[tpl].params.as_slice(), [d] if matches!(**d, Desc::VecT(..)));
                let by_value = match ev.cx.repr_of(&rd, span) {
                    Ok(crate::graph::Repr::Int(_) | crate::graph::Repr::F64 | crate::graph::Repr::F32 | crate::graph::Repr::Bool) => true,
                    Ok(crate::graph::Repr::Extern(_)) => over_lists && matches!(*rd, Desc::Extern(_)),
                    _ => false,
                };
                let reads = rule_reads_text(&back, other, from);
                given_facts.push(("reads".to_string(), ev.fact_value(&reads, span)?));
                given_facts.push(("by_value".to_string(), ev.fact_value(if by_value { "true" } else { "false" }, span)?));
                facts = Some((back, other, from, by_value));
                "members"
            }
            Ok(_) => "answers",
        };
        let v = ev.postlude_choice_with(part, def, given_facts, span)?;
        if let Some((from, window)) = folded_of(ev, &v, span)? {
            // (the checker of DESIGN_OPTIMIZER §3: a fold the facts do not allow is an error,
            // never other Rust)
            let fits = facts.as_ref().is_some_and(|(back, other, f, by_value)| {
                !other && *by_value && *f == Some(from) && back.iter().all(|c| *c as u128 <= window as u128)
            });
            if !fits {
                return Err(Error::new(
                    "E-POSTLUDE",
                    span,
                    format!("`postlude.members` of `{name}` folds it from {from} with a window of {window}, which how it reads its own members does not allow"),
                ));
            }
            ev.cx.answers.insert(tpl, (name, given, crate::Answers::Folded { from, window }));
            continue;
        }
        let lru = match &v {
            V::Struct(sv) => lru_capacity(ev, sv, span)?,
            _ => None,
        };
        let a = match (which_postlude_id(ev, &v, &["Memoized", "Recomputed"]), lru) {
            (Some(0), _) => crate::Answers::Memoized,
            (Some(_), _) => crate::Answers::Recomputed,
            (None, Some(c)) => {
                match c {
                    V::Val(Value::Num(n)) if n.is_integer() && *n > num_traits::Zero::zero() => {
                        crate::Answers::Lru(n.to_integer().try_into().unwrap_or(usize::MAX))
                    }
                    other => {
                        return Err(Error::new(
                            "E-POSTLUDE",
                            span,
                            format!("`postlude.answers` of `{name}` gives a capacity of `{}`, not a whole number above 0", ev.set_text(&other, 0)),
                        ))
                    }
                }
            }
            (None, None) => {
                return Err(Error::new(
                    "E-POSTLUDE",
                    span,
                    format!("`postlude.answers` of `{name}` is `{}`, not `Memoized`, `Recomputed` or an `LRU`", ev.set_text(&v, 0)),
                ))
            }
        };
        ev.cx.answers.insert(tpl, (name, given, a));
    }
    Ok(())
}

/// The postlude's choice of which steps of a struct Rust runs are named (`postlude.inlining`,
/// `graphlang.graph`), the same for every struct of the program: `graph::plan` obeys it.
fn postlude_inlining(ev: &mut Ev) -> Result<crate::Inlining, Error> {
    let span = Span::call_site();
    let (v, _) = ev.pass_answer("inlining", vec![], span)?;
    let V::Struct(sv) = &v else {
        return Err(Error::new("E-POSTLUDE", span, "`postlude.inlining` is not a struct"));
    };
    let mut one = |f: &str| -> Result<crate::Naming, Error> {
        let x = ev.field(sv, f, span)?;
        let x = ev.need(x, span)?;
        match which_postlude_id(ev, &x, &["InlinedStep", "NamedStep"]) {
            Some(0) => Ok(crate::Naming::Inlined),
            Some(_) => Ok(crate::Naming::Named),
            None => Err(Error::new(
                "E-POSTLUDE",
                span,
                format!("`postlude.inlining` gives its `{f}` as `{}`, not `InlinedStep` or `NamedStep`", ev.set_text(&x, 0)),
            )),
        }
    };
    Ok(crate::Inlining { once: one("once")?, fused: one("fused")? })
}

/// Whether the work of `t` sums the floats a walk makes (`[… for x in xs].sum`).
fn float_sum_of_walk(cx: &mut crate::Cx, t: TermId) -> bool {
    use crate::graph::Repr;
    use crate::value::ListOp;
    let (mut seen, mut stack) = (HashSet::new(), vec![t]);
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        if let Term::Prim(crate::cx::Op::List(ListOp::Sum), a) = cx.terms[x as usize].clone() {
            let mut w = a.first().copied();
            while let Some(Term::Cast(y)) = w.map(|w| cx.terms[w as usize].clone()) {
                w = Some(y);
            }
            let walk = w.is_some_and(|w| matches!(cx.terms[w as usize], Term::Each(crate::cx::EachKind::Map | crate::cx::EachKind::Filter, ..)));
            let d = cx.term_desc[x as usize].clone();
            if walk && matches!(cx.repr_of(&d, Span::call_site()), Ok(Repr::F64 | Repr::F32)) {
                return true;
            }
        }
        stack.extend(cx.terms[x as usize].children());
    }
    false
}

/// How many times the work of template `tpl` asks for its own answers: each place in its
/// body that does, and two for one inside a walk (which asks once a member).
fn asks_of_itself(cx: &crate::Cx, tpl: usize) -> i64 {
    let mut n = 0;
    let mut seen = HashSet::new();
    let mut stack: Vec<(TermId, bool)> = cx.templates[tpl].body.iter().map(|b| (*b, false)).collect();
    let mut tpls_seen = HashSet::new();
    while let Some((t, walked)) = stack.pop() {
        if !seen.insert((t, walked)) {
            continue;
        }
        match &cx.terms[t as usize] {
            Term::Call(y, _) if *y == tpl => n += if walked { 2 } else { 1 },
            Term::Each(_, y, _) if tpls_seen.insert(*y) => {
                stack.extend(cx.templates[*y].body.iter().map(|b| (*b, true)));
            }
            _ => {}
        }
        stack.extend(cx.terms[t as usize].children().into_iter().map(|c| (c, walked)));
    }
    n
}

/// The postlude's choice of how the walks of the struct the program calls `name` are run
/// (`postlude.parallel`, `graphlang.graph`), given the struct's settings, its name and whether
/// it sums the floats a walk makes: the generator obeys it, and its warnings
/// (`W-FLOAT-ORDER`) are told at the line each names.
fn postlude_parallel(ev: &mut Ev, name: &str, sums_floats: bool, span: Span) -> Result<(crate::Running, Vec<Error>), Error> {
    let fields = ev.setting_fields();
    let field = fields.first().cloned().unwrap_or_else(|| "build".to_string());
    let build = match ev.by_name.get(name).copied() {
        Some(i) => ev.settings_of(i, &field)?,
        None => V::Struct(StructV::new(vec![], None, &ev.made)),
    };
    let given = vec![
        (field, build),
        ("name".to_string(), V::Val(Value::Str(name.into()))),
        ("sums_floats".to_string(), V::Val(ev.cx.bool_val(sums_floats))),
    ];
    let (v, ws) = ev.pass_answer("parallel", given, span)?;
    let warnings = ev.pass_warnings(&ws, span);
    let V::Struct(sv) = &v else {
        return Err(Error::new("E-POSTLUDE", span, format!("`postlude.parallel` of `{name}` is not a struct")));
    };
    let at_least = match ev.field(sv, "at_least", span)? {
        V::Val(Value::Num(n)) if n.is_integer() => n.to_integer().try_into().unwrap_or(usize::MAX),
        other => {
            return Err(Error::new(
                "E-POSTLUDE",
                span,
                format!("`postlude.parallel` of `{name}` gives its `at_least` as `{}`, not a whole number", ev.set_text(&other, 0)),
            ))
        }
    };
    let mut one = |f: &str| -> Result<crate::Run, Error> {
        let x = ev.field(sv, f, span)?;
        match which_postlude_id(ev, &x, &["Parallel", "Sequential"]) {
            Some(0) => Ok(crate::Run::Parallel),
            Some(_) => Ok(crate::Run::Sequential),
            None => Err(Error::new(
                "E-POSTLUDE",
                span,
                format!("`postlude.parallel` of `{name}` gives its `{f}` as `{}`, not `Parallel` or `Sequential`", ev.set_text(&x, 0)),
            )),
        }
    };
    Ok((crate::Running { few: one("few")?, short: one("short")?, more: one("more")?, floats: one("floats")?, at_least }, warnings))
}

struct Lower<'a> {
    ev: &'a mut Ev,
    stores: Vec<StoreDef>,
    /// The store of each struct definition, by the literals it is made of.
    store_by_keys: HashMap<Vec<usize>, usize>,
    knowns: Vec<KnownDef>,
    /// Known structs of no store: (name, span, value with its plain types).
    plain: Vec<(String, Span, PlainVal)>,
    /// The fields of the struct being lowered that are whole known structs: (how many
    /// outputs were found before it, its path, its value).
    known_struct_outs: Vec<(usize, Vec<String>, PlainVal)>,
    /// Every known struct field of an exported struct (its export and path, span, value),
    /// whose plain types are made with those of `plain`.
    struct_out_vals: Vec<(String, Span, PlainVal)>,
    known_sets: Vec<KnownSet>,
    set_items: Vec<SetItem>,
    /// The definitions whose `build.visible` asks a Rust item for (those with no
    /// `build.rust`): by definition, not spelling, since an included file's name of the same
    /// spelling is hidden by the program's (section 3).
    exported: BTreeSet<usize>,
    exports: Vec<Export>,
    notes: Vec<Note>,
    output_spans: Vec<(Span, Vec<(String, Span)>)>,
    runners: Vec<RunnerInfo>,
    store_fields: Vec<(usize, GraphExport)>,
    ext: BTreeMap<String, (Span, Option<ast::RustPath>)>,
    /// A symbol the evaluator made for a struct given whole (a field read before it was
    /// looked at here), and the field of the value it is: (value's term, field name).
    sym_paths: HashMap<TermId, (TermId, String)>,
    /// The library's `extern` lines (`prelude.graph`): the default stores.
    lib_ext: BTreeMap<String, ast::RustPath>,
    /// List stores made so far, by their Rust type.
    list_stores: HashMap<String, usize>,
    /// Stores of values or tags made so far, by what they keep.
    choice_stores: HashMap<String, usize>,
    /// The sets given values are said to be in, for the tests made when Rust gives them.
    sets: Sets,
    /// The definitions (by their literals) of the structs being walked into, outermost first:
    /// one met again inside itself is a recursion, not something to walk further.
    walking: Vec<Vec<usize>>,
    /// The tests under which the computed fields of the struct being built have a value:
    /// Rust's inputs are tested against them where they are given (rule 4).
    empty_tests: Vec<(TermId, Span, Vec<String>)>,
    /// The struct being run, and the output being written, for naming the stores made for them.
    runner: String,
    cur_field: String,
    /// The set of lists, with a store of its own, the field being written is said to be in.
    cur_list_set: Option<String>,
    /// The struct whose outputs are being made: its term, and its given fields (an `Html`
    /// output that waits for a field of a part that is not one of these is not an output).
    cur_struct: Option<(TermId, Vec<String>)>,
    /// The struct values among the outputs of the struct being lowered: (path, the name of
    /// their definition, if they are of one).
    struct_tys: Vec<(Vec<String>, Option<String>, Vec<String>)>,
    /// The first field of the exported struct being lowered, where a field is added.
    first_field_span: Option<Span>,
    /// The names `E-IMPLIED` found (`unlisted_inputs`).
    implied_pending: Vec<String>,
    /// The implementation properties (`postlude.properties`, `graphlang.graph`): a field of
    /// one of these names is said to the compiler, not an output.
    properties: Vec<String>,
    /// `W-FLOAT-ORDER`: a sum of floats over a walk a struct runs at once.
    float_order: Vec<Error>,
    /// The templates of rules whose members are structs, made in their stores
    /// (`fix_call_template`).
    fixing_calls: BTreeSet<usize>,
}

/// The Rust types the library names for its sets (`List.build.rust: "graph_std::VecList<_>";`).
fn library_externs() -> BTreeMap<String, ast::RustPath> {
    let mut out = BTreeMap::new();
    for (name, text) in super::library::rust_types() {
        if let Ok(p) = super::settings::rust_path(&text, Span::call_site()) {
            out.insert(name, p);
        }
    }
    out
}

/// The set of lists a value not known is in, when it is one (`[Int32; _]`).
fn list_set_of(v: &V) -> Option<Rc<ListSetV>> {
    match v {
        V::ListSet(l) => Some(l.clone()),
        V::Inter(xs) => xs.iter().find_map(list_set_of),
        V::Res(_, s) => list_set_of(s),
        _ => None,
    }
}

/// Whether a value not known is in a set of lists made of parts (`V::Seq`), which has no Rust
/// form yet.
fn made_of_parts(v: &V) -> bool {
    match v {
        V::Seq(_) => true,
        V::Res(_, s) => made_of_parts(s),
        V::Inter(xs) | V::Union(xs) => xs.iter().any(made_of_parts),
        _ => false,
    }
}

/// The Rust type of a number or Bool kept in a list store.
fn scalar_tokens(cx: &mut crate::Cx, d: &Rc<Desc>, span: Span) -> Option<TokenStream> {
    use crate::graph::Repr;
    let r = cx.repr_of(d, span).ok()?;
    let s = match r {
        Repr::Int(t) => t.name(),
        Repr::Ratio(crate::graph::IntTy::I32) => "::graph_std::Ratio<i32>",
        Repr::Ratio(crate::graph::IntTy::I64) => "::graph_std::Ratio<i64>",
        Repr::Ratio(_) => "::graph_std::Ratio<i128>",
        Repr::BigRatio => "::graph_std::BigRational",
        Repr::F64 => "f64",
        Repr::F32 => "f32",
        Repr::Bool => "bool",
        _ => return None,
    };
    s.parse().ok()
}

impl Lower<'_> {
    /// Where name `i` is defined: its first statement (the name in it), or its tag.
    /// A note that `name` has no Rust item: it has no Rust form yet, for the reason `why`
    /// found at `at`.
    fn note(&mut self, name: &str, at: Span, why: impl Into<String>) {
        self.notes.push(Note {
            name: name.to_string(),
            why: Error::new("E-UNSUPPORTED", at, why),
        });
    }

    /// A note that `name` has no Rust item because of the error `d`.
    fn note_error(&mut self, name: &str, d: Error) {
        self.notes.push(Note {
            name: name.to_string(),
            why: d,
        });
    }

    /// Whether definition `i` is hidden in the program's file: its spelling there means
    /// another definition, the program's own (an included file's `P` beside the program's
    /// `P`; section 3). The program has no name for it, so nothing of the program's is named
    /// after it.
    fn hidden(&self, i: usize) -> bool {
        self.ev.by_name.get(self.ev.defs[i].name.as_str()) != Some(&i)
    }

    fn def_span(&self, i: usize) -> Span {
        match self.ev.defs[i].sources.first() {
            Some(super::eval::Source::Stmt(st) | super::eval::Source::Pat(st)) => {
                st.left.as_name().map_or(st.span, |n| n.span)
            }
            None => Span::call_site(),
        }
    }

    fn run(&mut self) -> Result<(), Error> {
        // the program's own names (the library's follow them in `defs`)
        let n = self.ev.defs.iter().take_while(|d| !d.lib).count();
        // a Rust function's lists and values-or-tags are kept by the stores Rust sees at the
        // edge: the same as inputs and outputs (`VecList`, `Option`, …)
        for i in 0..self.ev.cx.extern_fns.len() {
            let name = self.ev.cx.extern_fns[i].name.clone();
            // a Rust function the library uses that gives an `Option` (text-to-number)
            if let Some(crate::cx::Edge::Option { inner, rust }) =
                self.ev.cx.extern_fns[i].edge.clone()
            {
                let tokens: TokenStream =
                    format!("::core::option::Option<{rust}>").parse().unwrap();
                let s = self.new_store(
                    "Option".into(),
                    Span::call_site(),
                    StoreKind::Option { inner },
                    Some(tokens),
                );
                self.ev.cx.extern_fns[i].result = self.store_desc(s);
                continue;
            }
            let Some((ins, out)) = self.ev.fn_sets(&name) else {
                continue;
            };
            let span = self.ev.cx.extern_fns[i].span;
            for (j, v) in ins.iter().enumerate() {
                if let Some(d) = self.edge_desc(v, &format!("{name}_{j}"), span)? {
                    self.ev.cx.extern_fns[i].inputs[j] = d;
                }
            }
            if let Some(d) = self.edge_desc(&out, &format!("{name}_value"), span)? {
                self.ev.cx.extern_fns[i].result = d;
            }
        }
        let mut values = Vec::new();
        for i in 0..n {
            let v = self.ev.name_value(i)?;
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
                        let name = self.ev.defs[i].name.clone();
                        let at = self.def_span(i);
                        self.note(
                            &name,
                            at,
                            "a choice of structs that are not each a named definition has no Rust form yet",
                        );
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
                // a struct that cannot be looked at yet gets no Rust item (and a note), as in
                // step 4; the others are still made
                // (what is met looking at it is its own: `needs_itself_in`)
                let before = self.ev.needs_itself.len();
                if self.exported.contains(&i) {
                    self.ev.export_reads = Some(super::eval::ExportReads { name: name.clone(), ..Default::default() });
                }
                let a = self.analyse(sv, span);
                self.ev.export_reads = None;
                for x in &mut self.ev.needs_itself[before..] {
                    x.2.get_or_insert(i);
                }
                let a = match a {
                    Ok(a) => a,
                    Err(d) => {
                        // (a note is the program's name's: a hidden definition has none)
                        if !self.hidden(i) {
                            self.note_error(&name, d);
                        }
                        continue;
                    }
                };
                // (an exported one with conditions is a struct Rust runs: its `new` tests
                // them, as for any struct with conditions)
                if a.computed.is_empty() && !a.given.is_empty() && !self.runs_conditions(i, &a)? {
                    store_defs.insert(i);
                }
            }
        }
        // 2. the stores of structs (fields that hold a store are made first)
        let mut busy = BTreeSet::new();
        for &i in &store_defs {
            if let Err(d) = self.struct_store(i, &values, &store_defs, &mut busy) {
                let name = self.ev.defs[i].name.clone();
                self.note_error(&name, d);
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
                let name = self.ev.defs[i].name.clone();
                let at = self.def_span(i);
                self.note(&name, at, "an alternative has no store, so the choice has none");
                continue;
            }
            let name = upper_camel(&self.ev.defs[i].name);
            let span = self.def_span(i);
            let ext = self.ext_tokens(&self.ev.defs[i].name.clone());
            let idx = self.new_store(name, span, StoreKind::Enum { alts: out }, ext);
            self.in_module(idx, i);
        }
        // 4. constants, known values of a store, and the structs Rust runs. Each is the
        //    program's item of its name (what Rust sees, by that name), so a definition the
        //    program's own name hides has none: only its store's fields, kept by the store
        //    (section 3: a name made in a scope hides any of the same spelling outside it)
        for i in 0..n {
            if self.hidden(i) && !store_defs.contains(&i) {
                continue;
            }
            let name = self.ev.defs[i].name.clone();
            let span = self.def_span(i);
            match &values[i] {
                V::Val(x) => match x {
                    Value::Num(_) | Value::F64(_) | Value::F32(_) | Value::Str(_) => {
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
                    _ => self.note(&name, span, "an id has no Rust item of its own yet"),
                },
                V::Struct(sv) if !store_defs.contains(&i) => {
                    let sv = sv.clone();
                    // (the steps of a struct Rust does not see are not written: they do not
                    // decide the Rust form of the numbers it works with, `Cx::rat_work`)
                    let counting = self.ev.cx.count_fractions;
                    self.ev.cx.count_fractions = counting && self.exported.contains(&i);
                    // a struct that cannot be run yet gets no Rust item (and a note); the
                    // others are still made
                    let made = self.struct_item(i, &sv, span);
                    self.ev.cx.count_fractions = counting;
                    if let Err(d) = made {
                        self.note_error(&name, d);
                    }
                }
                // a store's struct with fields worked out from its stored ones: those fields,
                // lowered as a struct Rust runs would be, but not one (nothing of it is kept
                // but the fields)
                V::Struct(sv) => {
                    let sv = sv.clone();
                    let Some(&s) = self.store_by_keys.get(&sv.lit_keys()) else {
                        continue;
                    };
                    if self.stores[s].ext.is_some() {
                        continue;
                    }
                    let (ne, nn, no, nr) = (
                        self.exports.len(),
                        self.notes.len(),
                        self.output_spans.len(),
                        self.runners.len(),
                    );
                    let nv = self.struct_out_vals.len();
                    let made = self.struct_item(i, &sv, span);
                    self.struct_out_vals.truncate(nv);
                    self.notes.truncate(nn);
                    self.output_spans.truncate(no);
                    self.runners.truncate(nr);
                    if made.is_ok() && self.exports.len() == ne + 1 {
                        if let Some(Export::Graph(mut ge)) = self.exports.pop() {
                            // and the fields known to one value (`kind: "inc"`), as constants
                            for f in sv.fields() {
                                if ge.outputs.iter().any(|o| o.name == f)
                                    || ge.ports.iter().any(|p| p.name == f)
                                {
                                    continue;
                                }
                                if let Ok(V::Val(v)) = self.ev.field_for_rust(&sv, &f, span) {
                                    let desc = self.ev.to_desc(&V::Val(v.clone()));
                                    let term = self.ev.cx.const_term(v);
                                    ge.outputs.push(Output { name: f, term, desc });
                                }
                            }
                            self.store_fields.push((s, ge));
                        }
                    } else if made.is_ok() && self.exports.len() == ne {
                        // (round 5) nothing worked out, but fields known to one value
                        // (`Circle: { kind: "circle", r: F64 }`): those, as constants
                        let mut outputs = Vec::new();
                        for f in sv.fields() {
                            if let Ok(V::Val(v)) = self.ev.field_for_rust(&sv, &f, span) {
                                let desc = self.ev.to_desc(&V::Val(v.clone()));
                                let term = self.ev.cx.const_term(v);
                                outputs.push(Output { name: f, term, desc });
                            }
                        }
                        if !outputs.is_empty() {
                            self.store_fields.push((
                                s,
                                GraphExport {
                                    name: name.clone(),
                                    rust_name: self.stores[s].name.clone(),
                                    ports: vec![],
                                    outputs,
                                    doors: vec![],
                                    checks: vec![],
                                    check_fields: vec![],
                                    known_structs: vec![],
                                    listed: vec![],
                                    keeping: postlude_keeping(self.ev, &name, span)?,
                                    parallel: {
                                        let (p, ws) = postlude_parallel(self.ev, &name, false, span)?;
                                        self.float_order.extend(ws);
                                        p
                                    },
                                    span,
                                },
                            ));
                        }
                    }
                    self.exports.truncate(ne);
                }
                V::Union(_) => {}
                // an exported set of many values of one Rust type: that type, named, and the
                // set's test
                v if self.exported.contains(&i)
                    && !self.ext.contains_key(&name)
                    && (matches!(v, V::Ty(_) | V::Num(_) | V::Inter(_) | V::Regex(_) | V::Guarded(..))
                        || matches!(v, V::Listed(l) if matches!(&l.list, V::Gen(..))))
                    && {
                        let v = v.clone();
                        self.set_item(&name, &v, span)?
                    } => {}
                // a set made with `in` from a known list: a constant of the set store
                // a range (`0..=9`): its members laid out, when it ends and is not too long
                V::Listed(l) if matches!(&l.list, V::Gen(..))
                    && self.ev.list_ends(&l.list).ok() == Some(Some(true))
                    && self.ev.list_count(&l.list, span).is_ok_and(|n| n <= 1 << 16) =>
                {
                    let items = self.ev.list_items(&l.list, span)?.unwrap_or_default();
                    let members: Vec<Value> = items.iter().filter_map(|x| if let V::Val(v) = x { Some(v.clone()) } else { None }).collect();
                    let elem = list_member_desc(self.ev, &V::union(items.clone()));
                    self.known_sets.push(KnownSet { name, span, elem, members });
                }
                V::Listed(l) if matches!(&l.list, V::Gen(..)) => self.note(
                    &name,
                    span,
                    "a range with no end, or a long one, has no Rust item of its own (it is used where it is named)",
                ),
                V::Gen(..) if self.ev.list_ends(&values[i]).ok() == Some(Some(false)) => {
                    let msg = format!("`{name}` has no end, and Rust is handed only what ends: make a part of it visible, `{name}[..n]`");
                    self.note(&name, span, &msg)
                }
                V::Listed(l) if matches!(&l.list, V::List(xs) if xs.tail.is_none() && xs.items.iter().all(|x| matches!(x, V::Val(Value::Num(_)) | V::Val(Value::Str(_))))) => {
                    let V::List(xs) = &l.list else { unreachable!() };
                    let mut members: Vec<Value> = xs.items.iter().map(|x| if let V::Val(v) = x { v.clone() } else { unreachable!() }).collect();
                    let texts = members.iter().all(|m| matches!(m, Value::Str(_)));
                    let nums = members.iter().all(|m| matches!(m, Value::Num(r) if crate::value::is_whole(r)));
                    if texts || nums {
                        members.sort_by(|a, b| match (a, b) {
                            (Value::Num(x), Value::Num(y)) => x.cmp(y),
                            (Value::Str(x), Value::Str(y)) => x.cmp(y),
                            _ => std::cmp::Ordering::Equal,
                        });
                        members.dedup_by(|a, b| super::ops::same_value(a, b));
                        let elem = if texts { Rc::new(Desc::Str) } else { list_member_desc(self.ev, &V::union(xs.items.clone())) };
                        self.known_sets.push(KnownSet { name, span, elem, members });
                    } else {
                        self.note(&name, span, "a set of members that are not whole numbers or texts has no Rust item yet");
                    }
                }
                V::List(l) if l.tail.is_none() && l.items.iter().all(|x| matches!(x, V::Val(_))) => {
                    let l = l.clone();
                    self.known_list(i, &l, span)?;
                }
                _ => self.note(
                    &name,
                    span,
                    "a set of many values has a Rust item only when its members have one sized Rust type, a number, a Bool or a text (this one is used where it is named)",
                ),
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
            module: None,
            auto: false,
        });
        self.stores.len() - 1
    }

    /// The store of definition `i` is written in the module of the file that defines it,
    /// named there by its path (`units::Quantity`), when the file needs one: when a Rust
    /// name its definitions make is also made by a definition of another file (the program
    /// itself, or another file it includes), the two Rust items are kept apart so. Otherwise
    /// the file's items are written with the program's, as they would be written by hand.
    fn in_module(&mut self, s: usize, i: usize) {
        let scope = self.ev.defs[i].scope;
        let Some(Some(m)) = self.ev.scope_modules.get(scope).cloned() else {
            return;
        };
        if !self.module_needed(scope) {
            return;
        }
        if self.stores[s].ext.is_some() {
            return;
        }
        let ty = self.stores[s].ty;
        let name = self.stores[s].name.clone();
        let span = self.stores[s].span;
        let (mi, ni) = (
            proc_macro2::Ident::new(&m, span),
            proc_macro2::Ident::new(&name, span),
        );
        let tokens: TokenStream = {
            use proc_macro2::{Punct, Spacing, TokenTree};
            [
                TokenTree::Ident(mi),
                TokenTree::Punct(Punct::new(':', Spacing::Joint)),
                TokenTree::Punct(Punct::new(':', Spacing::Alone)),
                TokenTree::Ident(ni),
            ]
            .into_iter()
            .collect()
        };
        let old = self.ev.cx.extern_tys[ty].clone();
        self.ev.cx.extern_tys[ty] = Rc::new(ExternTy {
            id: old.id,
            name: old.name.to_string(),
            path: tokens.to_string(),
            tokens,
        });
        self.stores[s].module = Some(m);
    }

    /// Whether a definition of the file of `scope` makes a Rust name (its name in upper camel
    /// case, as stores and the types that run structs are named) that a definition of another
    /// file of the program makes too.
    fn module_needed(&self, scope: usize) -> bool {
        let rust_names = |inside: bool| -> BTreeSet<String> {
            self.ev
                .defs
                .iter()
                .filter(|d| !d.lib && (d.scope == scope) == inside)
                .map(|d| upper_camel(&d.name))
                .collect()
        };
        !rust_names(true).is_disjoint(&rust_names(false))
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
    ) -> Result<Option<usize>, Error> {
        let V::Struct(sv) = &values[i] else {
            return Ok(None);
        };
        if let Some(s) = self.store_by_keys.get(&sv.lit_keys()) {
            return Ok(Some(*s));
        }
        let span = self.def_span(i);
        let name = self.ev.defs[i].name.clone();
        if !busy.insert(i) {
            return Err(Error::new(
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
                // a field that holds a list: kept by a list store
                GivenField::Scalar(_) if a.given_vals.get(f).and_then(list_set_of).is_some() => {
                    let ls = a.given_vals.get(f).and_then(list_set_of).unwrap();
                    let st = self.list_store(&ls, fspan)?;
                    let desc = self.store_desc(st);
                    fields.push(StoredField {
                        name: f.clone(),
                        span: fspan,
                        desc,
                        store: Some(st),
                    });
                }
                GivenField::Scalar(d) if !self.ev.cx.has_repr(d, fspan) => {
                    self.note(
                        &name,
                        fspan,
                        format!("its field `{f}` is in `{d}`, which has no Rust form, so the set has no store"),
                    );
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
                        return Err(Error::new(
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
        let fnames: Vec<String> = fields
            .iter()
            .filter(|f| f.store.is_none())
            .map(|f| f.name.to_string())
            .collect();
        let s = self.new_store(upper_camel(&name), span, StoreKind::Struct { fields }, ext);
        self.in_module(s, i);
        self.store_by_keys.insert(sv.lit_keys(), s);
        for f in fnames {
            if let Some(V::Res(_, set)) = a.given_vals.get(&f) {
                self.sets.fields.insert((s, f), (**set).clone());
            }
        }
        Ok(Some(s))
    }

    /// The fields of a new value of a struct definition, each as given, known or computed.
    fn analyse(&mut self, sv: &Rc<StructV>, span: Span) -> Result<Analysis, Error> {
        let fresh = sv.fresh(&self.ev.made);
        let inst = self.ev.fresh_sym(crate::types::any());
        fresh.inst.set(Some(inst));
        if let Some(er) = &mut self.ev.export_reads {
            er.inst = inst;
            er.fields = fresh.fields().into_iter().collect();
            // the fields that list a name of the file (`{ n }` is `n: ^n`)
            er.listing = er
                .fields
                .iter()
                .filter(|f| {
                    field_statements_ast(&fresh, f)
                        .iter()
                        .any(|st| reads_outer(&st.right.to_string(), f))
                })
                .cloned()
                .collect();
        }
        let mut a = Analysis {
            inst,
            this: fresh.clone(),
            given: vec![],
            given_vals: HashMap::new(),
            listed: vec![],
            known: vec![],
            computed: vec![],
        };
        // fields whose statements name no other field first: a given struct gets its term
        // before a computed field copies it into a new value (`a: Quantity` in an arm)
        let all: Vec<String> = fresh.fields().into_iter().filter(|f| !self.properties.contains(f)).collect();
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
            if let Some(er) = &mut self.ev.export_reads {
                er.through = f.clone();
            }
            // a given field `in` a list that arrives (`sel: in ids`) is seen as a member of
            // the list's members: the test that it is in the list is a condition of the
            // struct (`listed_conditions`); one seen that way anywhere else is refused below
            let was = std::mem::replace(&mut self.ev.listed_tested, true);
            let seen = self.ev.listed_seen.len();
            let v = self.ev.field_for_rust(&fresh, &f, span);
            self.ev.listed_tested = was;
            let v = v?;
            let listed_here: Vec<(TermId, Rc<ListedV>)> = self.ev.listed_seen.drain(seen..).collect();
            // a map Rust gives under a rule (`rules.rs`): a `HashMap` of the Rust types; a
            // rule that says more than the types say would be checked at the door, which
            // is not built
            if let V::Map(m) = &v {
                if m.known.is_empty() && self.is_own(m.term, inst, &f) {
                    let (key, value) = (m.key.clone(), m.value.clone());
                    let names_ok = matches!(&key, V::Ty(d) if matches!(**d, Desc::Str));
                    let vd = self.ev.to_desc(&value);
                    let sym = self.ev.fresh_sym(vd.clone());
                    let values_ok = matches!(self.test_on(&vd, &value, sym, span), Ok(None));
                    if !names_ok || !values_ok {
                        let what = if names_ok {
                            format!("each member against `{}`", self.ev.set_text(&value, 0))
                        } else {
                            format!("each name against `{}`", self.ev.set_text(&key, 0))
                        };
                        return Err(Error::new(
                            "E-UNSUPPORTED",
                            span,
                            format!("not built yet: `{f}`, a map Rust gives under a rule, checked at the door: testing {what} as the map arrives. A rule `{{ [k: Str]: T }}` with `T` a Rust type (`Int32`, `Str`, `F64`) is a `HashMap<String, T>`"),
                        ));
                    }
                }
            }
            // a struct whose names arrive under a rule that mentions itself: no map holds it
            if let V::Struct(x) = &v {
                if super::rules::rule_only(x).is_some() {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        format!("not built yet: `{f}`, a struct whose names arrive while the program runs under a rule that mentions itself (`{{ [k: Str]: Int | Deep }}`); a rule whose members are of a set that does not mention it is a `HashMap`"),
                    ));
                }
            }
            let class = self.classify(&v, inst, &f, 0, span);
            let own = match class {
                Class::GivenScalar(t) => Some(t),
                _ => None,
            };
            if listed_here.iter().any(|(t, _)| Some(*t) != own) {
                return Err(Error::new(
                    "E-UNSUPPORTED",
                    span,
                    "not built yet: a value said to be `in` a list that arrives while the program runs, other than a field Rust gives (say the set the value is in, and ask `v is in xs` in a `match`)",
                ));
            }
            for (t, l) in listed_here {
                a.listed.push((f.clone(), t, l));
            }
            match class {
                Class::Known => a.known.push(f),
                Class::GivenScalar(_) if made_of_parts(&v) && super::listsets::layout_of(&v).is_none() && super::listsets::parts_of(&v).is_none() && list_set_of(&v).is_none() => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        format!("not built yet: `{f}`, a list made of parts given by Rust with more than one part of any length (or a group whose length varies): only one repeat, with members around it, has a Rust form (OPEN_QUESTIONS 48)"),
                    ))
                }
                Class::GivenScalar(t) => {
                    let d = self.ev.cx.term_desc[t as usize].clone();
                    a.given_vals.insert(f.clone(), v.clone());
                    a.given.push((f, GivenField::Scalar(d)));
                }
                Class::GivenStruct(keys) => a.given.push((f, GivenField::Struct(keys))),
                Class::GivenChoice(keys) => a.given.push((f, GivenField::Choice(keys))),
                // operator fields (section 9) are how the struct is combined, not outputs
                Class::Computed if self.ev.is_computation(&v, span) => {}
                Class::Computed => a.computed.push((f, v)),
            }
        }
        Ok(a)
    }

    /// A struct definition with computed fields left for run time: a Rust type that runs it.
    fn struct_item(&mut self, i: usize, sv: &Rc<StructV>, span: Span) -> Result<(), Error> {
        let name = self.ev.defs[i].name.clone();
        self.runner = name.clone();
        self.empty_tests.clear();
        let outer_known = std::mem::take(&mut self.known_struct_outs);
        let outer_tys = std::mem::take(&mut self.struct_tys);
        let outer_reads = self.ev.export_reads.take();
        if self.exported.contains(&i) {
            self.ev.export_reads = Some(super::eval::ExportReads { name: name.clone(), ..Default::default() });
        }
        // its inputs are implied (the designer, 2026-11-24): a name of the file it reads that
        // nothing decides is given to it as a field of that name, as `{ n }` would list it
        let mut sv = sv.clone();
        let mut added: Vec<String> = Vec::new();
        let r = loop {
            let r = self.struct_item_inner(i, &sv, span, &name);
            let pending = std::mem::take(&mut self.implied_pending);
            if r.is_ok() || pending.is_empty() || added.len() > 64 {
                break r;
            }
            let new: Vec<String> = pending
                .into_iter()
                .filter(|n| !added.contains(n) && self.ev.by_name.contains_key(n))
                .fold(Vec::new(), |mut v, n| {
                    if !v.contains(&n) {
                        v.push(n);
                    }
                    v
                });
            if new.is_empty() {
                break r;
            }
            // `n: ^n` written in its braces, as `{ n }` writes it
            let Some(k) = sv.pieces.iter().position(|p| matches!(p, Piece::Lit { .. })) else { break r };
            let Piece::Lit { lit, skip, env, group, copied } = sv.pieces[k].clone() else { break r };
            let mut stmts = lit.stmts.clone();
            let mut written: BTreeSet<String> = (*lit.written).clone();
            let mut names: BTreeSet<String> = (**group.names.borrow()).clone();
            for n in &new {
                let nm = ast::Name { name: graph_syntax::book::Sym::from(n.clone()), span };
                stmts.push(Rc::new(ast::Statement {
                    left: ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(nm.clone()), span }),
                    right: ast::Expr { kind: ast::ExprKind::Outer { name: nm, up: 1 }, span },
                    span,
                    doc: None,
                }));
                written.insert(n.clone());
                names.insert(n.clone());
                added.push(n.clone());
            }
            let (stmts_kept, written_kept) = (stmts.clone(), written.clone());
            let lit = Rc::new(Lit {
                key: lit.key,
                stmts,
                conds: lit.conds.clone(),
                copies: lit.copies.clone(),
                rules: lit.rules.clone(),
                whole: lit.whole.clone(),
                whole_at: lit.whole_at,
                written: Rc::new(written),
                line: lit.line,
                // (the statements added, `n: ^n`, write no `id`)
                place_id: std::cell::Cell::new(lit.place_id.get()),
                shape: super::val::Shape::of(&stmts_kept),
                syms: Rc::new(super::val::SymSet::of_names(written_kept.iter())),
            });
            let new_group = Rc::new(Group { syms: RefCell::new(Rc::new(super::val::SymSet::of_names(names.iter()))), names: RefCell::new(Rc::new(names)), copied: RefCell::new(group.copied.borrow().clone()), kept_out: RefCell::new(group.kept_out.borrow().clone()), around: RefCell::new(group.around.borrow().clone()) });
            let pieces: Vec<Piece> = sv
                .pieces
                .iter()
                .enumerate()
                .map(|(j, p)| match p {
                    _ if j == k => Piece::Lit { lit: lit.clone(), skip: skip.clone(), env: env.clone(), group: new_group.clone(), copied },
                    Piece::Lit { lit: l2, skip: s2, env: e2, group: g2, copied: c2 } if Rc::ptr_eq(g2, &group) => Piece::Lit {
                        lit: l2.clone(),
                        skip: s2.clone(),
                        env: e2.clone(),
                        group: new_group.clone(),
                        copied: *c2,
                    },
                    other => other.clone(),
                })
                .collect();
            sv = StructV::new(pieces, None, &self.ev.made);
            self.known_struct_outs.clear();
            self.struct_tys.clear();
            if self.exported.contains(&i) {
                self.ev.export_reads = Some(super::eval::ExportReads { name: name.clone(), ..Default::default() });
            }
        };
        // what it was given because it reads it is an input, not something it gives
        if r.is_ok() && !added.is_empty() {
            if let Some(Export::Graph(ge)) = self.exports.last_mut() {
                if ge.name == name {
                    drop_listed(ge, &added);
                }
            }
            if let Some(ri) = self.runners.iter_mut().rev().find(|r| r.name == name) {
                ri.outputs.retain(|p| !added.contains(&p[0]));
            }
        }
        self.ev.export_reads = outer_reads;
        self.known_struct_outs = outer_known;
        self.struct_tys = outer_tys;
        r
    }

    fn struct_item_inner(&mut self, i: usize, sv: &Rc<StructV>, span: Span, name: &str) -> Result<(), Error> {
        let name = name.to_string();
        let needs_itself = self.ev.needs_itself.len();
        let a = self.analyse(sv, span)?;
        // nothing given and every computed field a known list (`Cfg: { names: ["a", "b"], n:
        // 3 }`): known as a whole, a constant like any other known struct
        let all_known = a.given.is_empty()
            && a.computed.iter().all(|(_, v)| {
                matches!(v, V::List(l) if l.tail.is_none() && l.items.iter().all(|x| matches!(x, V::Val(_))))
            });
        let conditions = self.runs_conditions(i, &a)?;
        if (a.computed.is_empty() || all_known) && !conditions {
            // (codegen loop 6) a struct of no fields whose rule lets names arrive (`Prices: {
            // [k: Str]: Int32 }`) is a set of maps, not one known value: no constant, no
            // plain struct of no fields (Rust names the set's maps, `pub type Prices = …`)
            if a.given.is_empty() && sv.fields().is_empty() && sv.pieces.iter().any(|p| matches!(p, Piece::Rule(_))) {
                return Ok(());
            }
            if a.given.is_empty() {
                self.known_struct(&name, sv, span)?;
            }
            return Ok(());
        }
        let mut outs: Vec<(Vec<String>, TermId)> = Vec::new();
        // outputs: the computed fields, a number, text or Bool each; a computed struct gives
        // one output for each of its fields not known, named by the path
        self.cur_struct = Some((a.inst, a.given.iter().map(|(g, _)| g.clone()).collect()));
        // the fields that could not be made outputs, and why
        let mut left_out: Vec<Error> = Vec::new();
        for (f, v) in a.computed.clone() {
            // a field said to be in a set of lists with a store of its own (`events: Events &
            // …`): its lists are kept there
            self.cur_list_set = None;
            for st in field_statements_ast(&a.this, &f) {
                for n in top_names(&st.right) {
                    if self.ext.get(&n).is_some_and(|e| e.1.is_some()) {
                        self.cur_list_set = Some(n);
                    }
                }
            }
            // a field that holds a struct with no Rust form (a component still waiting for
            // some of its fields, such as `UserProfile: { db: … }`) is used by the other
            // fields and is not an output of its own: noted, and left out
            let is_struct = matches!(v, V::Struct(_));
            let before = outs.len();
            let fspan = field_span(&a.this, &f).unwrap_or(span);
            if let Some(er) = &mut self.ev.export_reads {
                er.through = f.clone();
            }
            if let Err(d) = self.flatten(vec![f.clone()], v, &mut outs, fspan, 0) {
                if !is_struct {
                    // named with its set as written (`a: Inc | Str`)
                    let written: Vec<String> = field_statements_ast(&a.this, &f)
                        .iter()
                        .map(|st| st.right.to_string())
                        .collect();
                    let message = format!("the field `{f}: {}`: {}", written.join(": "), d.message);
                    return Err(Error::new(d.code, d.at, message));
                }
                outs.truncate(before);
                let why = Error::new(d.code, d.at, format!("not an output: {}", d.message));
                left_out.push(Error::new(d.code, d.at, format!("the field `{f}`: {}", d.message)));
                self.note_error(&format!("{name}.{f}"), why);
            }
            self.cur_list_set = None;
        }
        // the fields known when compiling are outputs too, each a constant (a known struct
        // gives one for each of its fields, named by the path)
        for f in a.known.clone() {
            let fspan = field_span(&a.this, &f).unwrap_or(span);
            let v = self.ev.field_for_rust(&a.this, &f, fspan)?;
            if self.ev.is_computation(&v, fspan) {
                continue;
            }
            let before = outs.len();
            if let Err(d) = self.flatten(vec![f.clone()], v, &mut outs, fspan, 0) {
                outs.truncate(before);
                let why = Error::new(d.code, d.at, format!("not an output: {}", d.message));
                left_out.push(Error::new(d.code, d.at, format!("the field `{f}`: {}", d.message)));
                self.note_error(&format!("{name}.{f}"), why);
            }
        }
        if let Some(er) = self.ev.export_reads.clone() {
            self.clash_error(&name, &a, &er)?;
            self.unlisted_inputs(&name, &a, &er)?;
        }
        // a field that needs itself inside a choice made as the program runs (`fact: { n: n
        // - 1 }` in an arm of `match n`: inside the braces `n` is the new struct's own field,
        // and nothing is one less than itself): that arm is empty, so the struct would have a
        // value only for the inputs of the other arms, and Rust would refuse every other
        // input at the door. Refused instead, naming the field (rust-gaps G0; a struct that
        // combines with itself on values from Rust is not built yet, G6)
        let found = self
            .ev
            .needs_itself
            .get(needs_itself)
            .map(|x| (x.0.clone(), x.1))
            .or_else(|| self.needs_itself_in(i));
        if let Some((f, at)) = found {
            return Err(Error::new(
                "E-UNSUPPORTED",
                at,
                format!("not built yet: in a choice made as the program runs, the field `{f}` of a struct `{name}` reads needs itself (inside braces `{f}` is the new struct's own field), so that arm is empty and Rust would refuse at the door every input that reaches it. Name the outer value in the arm (`m: > 0 => … {{ {f}: m - 1 }}`); a struct that combines with itself on values from Rust has no Rust form yet"),
            ));
        }
        if outs.is_empty() && self.known_struct_outs.is_empty() && !conditions {
            // no output at all: the struct has no Rust item, and the reason is the field
            // that could not be made one (never an export that silently gives nothing)
            return Err(left_out.into_iter().next().unwrap_or_else(|| {
                Error::new(
                    "E-UNSUPPORTED",
                    span,
                    format!("not built yet: `{name}` has no output Rust could read (every computed field is a struct given whole)"),
                )
            }));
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
        let mut ospan_paths: Vec<Vec<String>> = Vec::new();
        let ospans = outs
            .iter()
            .map(|(p, _)| (p.join("_"), path_span(&a.this, p).unwrap_or(span)))
            .collect();
        self.output_spans.push((span, ospans));
        let struct_outs = std::mem::take(&mut self.known_struct_outs);
        let mut known_structs: Vec<crate::KnownStruct> = Vec::new();
        let n_outs = outs.len();
        for (j, (path, t)) in outs.into_iter().enumerate() {
            for (at, p, v) in &struct_outs {
                if *at == j {
                    known_structs.push(crate::KnownStruct {
                        at: outputs.len(),
                        name: p.join("_"),
                        value: v.clone(),
                    });
                }
            }
            self.cur_field = path.join("_");
            let nt = self.subst(&mut sub, t, &[], span)?;
            // a given field of a computed struct is what Rust gave: not an output of its own
            if path.len() > 1
                && matches!(
                    self.ev.cx.terms[strip_cast(&self.ev.cx, nt) as usize],
                    Term::Port(_)
                )
            {
                continue;
            }
            let mut desc = self.ev.cx.term_desc[nt as usize].clone();
            // a list of known length written out of run-time values (section 12): an array
            // when its members have one Rust type, else a tuple
            if let (Term::MkRecord(es), Desc::VecT(ds, None)) =
                (self.ev.cx.terms[nt as usize].clone(), &*desc.clone())
            {
                if !es.is_empty() {
                    let ed = crate::value::union_of(ds.clone());
                    if let Ok(r) = self.ev.cx.repr_of(&ed, span) {
                        let same = ds
                            .iter()
                            .all(|d| self.ev.cx.repr_of(d, span).is_ok_and(|x| x == r));
                        if same {
                            if let Ok(ed) = self.ev.cx.natural(&r, span) {
                                desc = Rc::new(Desc::Array(ed, ds.len()));
                            }
                        }
                    }
                }
            }
            // a map is given to Rust in the library's map (or set) store
            if let Some(d) = self.map_store_desc(&desc, span) {
                desc = d;
            }
            // a list worked out as the program runs is given to Rust in the store of `List`
            if let Ok(crate::graph::Repr::Vector(el)) = self.ev.cx.repr_of(&desc, span) {
                if let Ok(ed) = self.ev.cx.natural(&el, span) {
                    if let Some(s) = self.default_list_store(ed, span) {
                        desc = self.store_desc(s);
                    }
                }
            }
            ospan_paths.push(path.clone());
            outputs.push(Output {
                name: path.join("_"),
                term: nt,
                desc,
            });
        }
        for (at, p, v) in &struct_outs {
            if *at >= n_outs {
                known_structs.push(crate::KnownStruct {
                    at: outputs.len(),
                    name: p.join("_"),
                    value: v.clone(),
                });
            }
        }
        for k in &known_structs {
            self.struct_out_vals.push((format!("{name}.{}", k.name), span, k.value.clone()));
        }
        // what Rust reads: the fields the struct lists, a struct one output of its own
        let mut listed = self.listed(&name, &ospan_paths);
        // in the order the struct writes them
        listed.sort_by_key(|l| field_span(&a.this, &l.name).map(|s| (s.start().line, s.start().column)));
        // the struct's conditions (`n * 2 < 100: true`): each is tested when Rust gives the
        // inputs it reads, as the evaluator tests it (`fits` of the condition's value)
        let mut cond_terms = Vec::new();
        // every field that may be empty has a value for the inputs given
        for (c, csp, path) in std::mem::take(&mut self.empty_tests) {
            // refused at the field that would be empty, not at the start of the statement
            let csp = path_span(&a.this, &path).unwrap_or(csp);
            let field = path.join("_");
            let nt = self.subst(&mut sub, c, &[], csp)?;
            if !self.runs_in_rust(nt, csp) {
                return Err(Error::new(
                    "E-NEVER",
                    csp,
                    "a field may have no value for some inputs, and the test for it cannot be made while the program runs (narrow it with a `match`)",
                ));
            }
            cond_terms.push((nt, csp, Some(field)));
        }
        let conds = self.ev.struct_conditions(&a.this)?;
        for (ca, cb, csp) in conds {
            match self.ev.condition_fit(&ca, &cb, csp)? {
                Fit::Yes => {}
                Fit::Test(c) => {
                    let nt = self.subst(&mut sub, c, &[], csp)?;
                    cond_terms.push((nt, csp, None));
                }
                Fit::No => return Err(Error::new("E-NEVER", csp, "this condition does not hold")),
                Fit::Partly => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        csp,
                        "not built yet: a condition whose value is a set, tested by Rust",
                    ))
                }
            }
        }
        // what narrows the members of a given list by another input (`[{ user: in ids, … };
        // _]`, `user: author`): a condition of the struct, tested when either is given
        for (csp, c) in self.member_conditions(&a, span)? {
            let nt = self.subst(&mut sub, c, &[], csp)?;
            cond_terms.push((nt, csp, None));
        }
        // a given field `in` a list another input decides (`sel: in ids`): that it is a
        // member of the list, tested when either is given
        for (csp, c) in self.listed_conditions(&a, span)? {
            let nt = self.subst(&mut sub, c, &[], csp)?;
            cond_terms.push((nt, csp, None));
        }
        // what an exported struct reads, it lists (the designer, 2026-11-24): a name of the
        // file read as a value is its field of that name, and each field Rust gives is read
        // a field Rust gives that nothing reads is an input all the same (question 78)
        if self.ev.export_reads.is_some() {
            let mut paths: Vec<(Vec<String>, Given)> =
                sub.given.iter().map(|(p, g)| (p.clone(), g.clone())).collect();
            paths.sort_by(|a, b| a.0.cmp(&b.0));
            let all: Vec<Vec<String>> = paths.iter().map(|x| x.0.clone()).collect();
            for (path, g) in paths {
                let parent = all.iter().any(|q| q.len() > path.len() && q.starts_with(&path));
                let under_port = sub.port_of.keys().any(|q| path.starts_with(q));
                // (one with no Rust form is left out: nothing needs it)
                let sized = match &g {
                    Given::Scalar(d) => self.ev.cx.repr_of(&self.sized_desc(d), span).is_ok(),
                    Given::Store(_) => true,
                };
                if !parent && !under_port && sized && a.given.iter().any(|(f, _)| *f == path[0]) {
                    self.port(&mut sub, &path, g);
                }
            }
        }
        let mut ports = Vec::new();
        for (path, g) in &sub.ports {
            let ty = match g {
                Given::Scalar(d) => d.clone(),
                Given::Store(s) => self.store_desc(*s),
            };
            let pspan = path_span(&a.this, path).unwrap_or(span);
            ports.push(Port {
                name: path.join("_"),
                ty,
                span: pspan,
            });
        }
        // the Rust name: the name in UpperCamel, unless another item of the program has that
        // name already (a set `Grade` beside a struct `grade`); then the name as written
        let mut rust_name = upper_camel(&name);
        let taken = |n: &str, me: &Self| {
            me.stores.iter().any(|s| {
                s.ext.is_none()
                    && (s.name == n
                        || format!("{}Look", s.name) == n
                        || format!("{}Parts", s.name) == n)
            }) || me
                .exports
                .iter()
                .any(|e| matches!(e, Export::Graph(g) if g.rust_name == n))
                || (0..me.ev.n_user).any(|i| me.ev.defs[i].name == n && me.ev.defs[i].name != name)
        };
        if rust_name != name
            && ["", "Inputs", "Settled", "Outputs"]
                .iter()
                .any(|suf| taken(&format!("{rust_name}{suf}"), self))
        {
            // the item is made: a note of how it is named, not of a reason it is missing
            let why = Error::new(
                "W-RUST-NAME",
                span,
                format!("its Rust type is `{name}`, since `{rust_name}` is another item's name"),
            );
            self.note_error(&name, why);
            rust_name = name.clone();
        }
        // what the struct is given and gives, by path, for tools (the web REPL's runtime)
        {
            let mut inputs = Vec::new();
            for (path, g) in &sub.ports {
                let kind = match g {
                    Given::Scalar(d) => {
                        use crate::graph::Repr;
                        match self.ev.cx.repr_of(d, span) {
                            Ok(Repr::F64) => "F64".to_string(),
                            Ok(Repr::F32) => "F32".to_string(),
                            Ok(Repr::Bool) => "Bool".to_string(),
                            Ok(Repr::Str) => "Str".to_string(),
                            Ok(Repr::Int(t)) => t.sized_name().to_string(),
                            Ok(Repr::Ratio(_) | Repr::BigRatio) => "Rational".to_string(),
                            _ => "value".to_string(),
                        }
                    }
                    Given::Store(_) => "value".to_string(),
                };
                inputs.push((path.clone(), kind));
            }
            let outputs = listed.iter().map(|l| vec![l.name.to_string()]).collect();
            self.runners.push(RunnerInfo {
                name: name.clone(),
                rust_name: rust_name.clone(),
                inputs,
                outputs,
            });
        }
        // (a sum of floats over a walk the struct says runs at once: its additions may come in
        // another order, and the answer differ in its last bits, question 116 (i); the pass
        // warns, `W-FLOAT-ORDER`)
        let sums_floats = outputs.iter().any(|o| float_sum_of_walk(&mut self.ev.cx, o.term));
        let (parallel, ws) = postlude_parallel(self.ev, &name, sums_floats, span)?;
        self.float_order.extend(ws);
        let mut ge = GraphExport {
            name: name.clone(),
            rust_name,
            ports,
            outputs,
            doors: vec![],
            checks: vec![],
            check_fields: vec![],
            known_structs,
            listed,
            keeping: postlude_keeping(self.ev, &name, span)?,
            parallel,
            span,
        };
        for (t, csp, field) in cond_terms {
            let check = self.check_template(t, &ge.ports, csp);
            ge.checks.push(check);
            ge.check_fields.push(field);
        }
        // an input whose set says more than its Rust type is tested when it is given: the
        // test is the evaluator's own (`fits` of a value of the Rust type against the input's
        // set), for a number, a stored field, or a list's members
        for (i, (path, g)) in sub.ports.iter().enumerate() {
            if ge.doors.iter().any(|d| d.0 == i) {
                continue;
            }
            if let Some(tpl) = self.door(path, g, span)? {
                ge.doors.push((i, tpl));
            }
        }
        // every input and output needs a Rust form (section 12's table)
        for p in &ge.ports {
            let d = p.ty.clone();
            self.ev.cx.repr_of(&d, p.span).map_err(|_| {
                Error::new(
                    "E-UNBOUNDED",
                    p.span,
                    format!("the input `{}` is in `{}`, which has no Rust form", p.name, super::explain::desc_text(&d)),
                )
                .with_because("a value Rust gives is kept in a Rust type of a size, and this set has no end (section 12)")
                .with_help(format!("say a sized set for it, such as `{}: Int32`", p.name))
            })?;
        }
        for o in &ge.outputs {
            // (a known output is a constant: the code generator writes its value)
            if matches!(self.ev.cx.terms[strip_cast(&self.ev.cx, o.term) as usize], Term::Const(_)) {
                continue;
            }
            let d = o.desc.clone();
            self.ev.cx.repr_of(&d, span).map_err(|_| Error::new("E-UNBOUNDED", span, format!("the output `{}` is in `{d}`, which has no Rust form (narrow it to a sized set with a `match`)", o.name)))?;
        }
        self.exports.push(Export::Graph(ge));
        Ok(())
    }

    /// Whether an exported struct with fields Rust gives has conditions (`lo <= hi: true`):
    /// then it is a struct Rust runs, whose `new` tests them, even with nothing to work out.
    fn runs_conditions(&mut self, i: usize, a: &Analysis) -> Result<bool, Error> {
        Ok(self.exported.contains(&i)
            && !a.given.is_empty()
            && !self.ev.struct_conditions(&a.this)?.is_empty())
    }

    /// The names of the file an exported struct reads as values that are not fields of it:
    /// its inputs too (implied, the designer, 2026-11-24). `E-IMPLIED` names them, for
    /// `struct_item` to give them to it as fields and lower it again.
    fn unlisted_inputs(&mut self, _name: &str, a: &Analysis, er: &super::eval::ExportReads) -> Result<(), Error> {
        // where a field is added: before the first field written
        let first = a
            .this
            .fields()
            .into_iter()
            .filter_map(|f| field_span(&a.this, &f))
            .min_by_key(|s| (s.start().line, s.start().column));
        self.first_field_span = first;
        if !er.unlisted.is_empty() {
            let mut names: Vec<String> = Vec::new();
            for (n, _, _) in &er.unlisted {
                if !names.contains(n) {
                    names.push(n.clone());
                }
            }
            self.implied_pending.extend(names);
            return Err(Error::new("E-IMPLIED", er.unlisted[0].2, "an input it reads, to be given to it"));
        }
        Ok(())
    }

    /// A name an exported struct reads two ways: a field of its own (`n: Int32`) and, through
    /// another definition, the name of the file (`n: Int32;`, read by `foo: { a: n * 2 }`).
    /// The two would be one input without a word, so it is an error naming both.
    fn clash_error(&mut self, name: &str, a: &Analysis, er: &super::eval::ExportReads) -> Result<(), Error> {
        let Some((n, through, read_at, def_at)) = &er.clash else { return Ok(()) };
        let own_at = field_span(&a.this, n).unwrap_or(*read_at);
        let place = |s: &Span| format!("line {}, column {}", s.start().line, s.start().column + 1);
        let mut e = Error::new(
            "E-TWO-NAMES",
            own_at,
            format!(
                "`{name}` has a field `{n}` of its own (at {}), and reads the name of the file `{n}` (written at {}, read at {} through `{through}`): they are two values, and Rust would give them as one input",
                place(&own_at),
                place(def_at),
                place(read_at),
            ),
        )
        .with_because(format!("inside `{name}`, `{n}` is its own field; the definition `{through}` reads reaches the `{n}` of the file"))
        .with_help(format!("rename one of the two, or make the field list the file's: `{n}` (short for `{n}: ^{n}`)"));
        if let Some(f) = statement_span(&a.this, n) {
            e = e.with_fix(graph_syntax::Fix { at: f, text: n.clone(), insert: false, remove_comma: false });
        }
        Err(e)
    }


    /// The fields a struct lists that Rust reads, from the paths of its outputs: a path of
    /// one field is that output; a longer one is a field of the struct its first field
    /// holds, which is one output of a Rust struct type (`f: Foo` for `f.a`, `f.junk`).
    fn listed(&self, name: &str, paths: &[Vec<String>]) -> Vec<crate::Listed> {
        use crate::{Listed, Shape};
        fn insert(fields: &mut Vec<(String, Shape)>, path: &[String], at: &[String], j: usize, ty: &dyn Fn(&[String]) -> String) {
            let f = &path[0];
            if path.len() == 1 {
                fields.push((f.clone(), Shape::Out(j)));
                return;
            }
            let mut here: Vec<String> = at.to_vec();
            here.push(f.clone());
            let k = match fields.iter().position(|(g, s)| g == f && matches!(s, Shape::Struct { .. })) {
                Some(k) => k,
                None => {
                    fields.push((f.clone(), Shape::Struct { ty: ty(&here), fields: vec![] }));
                    fields.len() - 1
                }
            };
            if let Shape::Struct { fields: inner, .. } = &mut fields[k].1 {
                insert(inner, &path[1..], &here, j, ty);
            }
        }
        // a struct of a definition is of that definition's type; another is named by where
        // it is (`OutF`)
        let ty = |p: &[String]| -> String {
            match self.struct_tys.iter().find(|(q, _, _)| q.as_slice() == p) {
                Some((_, Some(d), _)) => upper_camel(d),
                _ => upper_camel(&format!("{name}_{}", p.join("_"))),
            }
        };
        let mut fields: Vec<(String, Shape)> = Vec::new();
        for (j, p) in paths.iter().enumerate() {
            insert(&mut fields, p, &[], j, &ty);
        }
        // the fields of each struct in the order its definition writes them
        fn order(fields: &mut [(String, Shape)], at: &[String], tys: &[(Vec<String>, Option<String>, Vec<String>)]) {
            for (f, s) in fields.iter_mut() {
                if let Shape::Struct { fields: inner, .. } = s {
                    let mut here = at.to_vec();
                    here.push(f.clone());
                    if let Some((_, _, o)) = tys.iter().find(|(q, _, _)| *q == here) {
                        inner.sort_by_key(|(g, _)| o.iter().position(|x| x == g).unwrap_or(usize::MAX));
                    }
                    order(inner, &here, tys);
                }
            }
        }
        order(&mut fields, &[], &self.struct_tys);
        fields.into_iter().map(|(name, shape)| Listed { name, shape }).collect()
    }

    /// A field that needs itself inside a choice made as the program runs, met while the
    /// value of definition `i`, or of one it names (by its statements, through any number of
    /// others), was worked out.
    fn needs_itself_in(&self, i: usize) -> Option<(String, Span)> {
        if self.ev.needs_itself.is_empty() {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut stack = vec![i];
        while let Some(d) = stack.pop() {
            if !seen.insert(d) || d >= self.ev.n_user {
                continue;
            }
            if let Some(x) = self.ev.needs_itself.iter().find(|x| x.2 == Some(d)) {
                return Some((x.0.clone(), x.1));
            }
            for src in &self.ev.defs[d].sources {
                if let super::eval::Source::Stmt(st) = src {
                    let mut names = Vec::new();
                    expr_names(&st.right, &mut names);
                    stack.extend(names.iter().filter_map(|n| self.ev.by_name.get(n).copied()));
                }
            }
        }
        None
    }

    /// A known list: a constant built by its store in `const` code. The store is that of a
    /// set the definition narrows (`table: Readings: [1, 2, 3]`), or the store of `List`.
    fn known_list(&mut self, i: usize, l: &Rc<ListV>, span: Span) -> Result<(), Error> {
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
        let named = self.ev.defs[i].sources.iter().any(|src| {
            matches!(src, super::eval::Source::Stmt(st)
                if top_names(&st.right).iter().any(|n| matches!(self.ext.get(n), Some((_, Some(_))))))
        });
        // no store named for it: a constant array, or a tuple (section 12)
        if !named {
            self.exports.push(Export::Const {
                rust_name: name,
                value: Value::vector(vals),
                span,
            });
            return Ok(());
        }
        let Some(et) = scalar_tokens(&mut self.ev.cx, &elem, span) else {
            self.note(&name, span, "a known list of members that are not numbers or Bools has no Rust item yet");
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
            // no store named for it: a constant array (section 12)
            None => {
                self.exports.push(Export::Const {
                    rust_name: name,
                    value: Value::vector(vals),
                    span,
                });
                return Ok(());
            }
        };
        let s = self.list_store_at(sname, tokens, et, elem, span);
        self.knowns.push(KnownDef {
            name,
            span,
            store: s,
            fields: vals,
        });
        Ok(())
    }

    /// An exported set's Rust form (`SetItem`), when its members have one Rust type that is a
    /// number, a Bool or a text; `false` (and nothing made) otherwise.
    fn set_item(&mut self, name: &str, set: &V, span: Span) -> Result<bool, Error> {
        use crate::graph::Repr;
        let d = self.ev.to_desc(set);
        let Ok(r) = self.ev.cx.repr_of(&d, span) else {
            return Ok(false);
        };
        if !matches!(
            r,
            Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str
        ) {
            return Ok(false);
        }
        let b = self.ev.cx.d_bool.clone();
        let tpl = self.ev.cx.templates.len();
        self.ev.cx.templates.push(crate::cx::Template {
            name: format!("is_{}", snake_case(name)),
            params: vec![d.clone()],
            body: None,
            result: b,
            captured: vec![],
        });
        let param = self.ev.cx.term(Term::Param(tpl, 0), d.clone());
        let test = self.test_on(&d, set, param, span)?;
        if let Some(c) = test {
            self.ev.cx.templates[tpl].body = Some(c);
        }
        self.set_items.push(SetItem {
            name: name.to_string(),
            span,
            text: self
                .ev
                .by_name
                .get(name)
                .and_then(|&i| {
                    self.ev.defs[i].sources.iter().find_map(|src| match src {
                        // as written, where the text is at hand (the tree writes `0..=99`
                        // as `0..100`: else the compiler's words)
                        super::eval::Source::Stmt(st) => st.right.span.source_text().map(|t| {
                            let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                            if t.chars().count() > 60 {
                                format!("`{}…`", t.chars().take(57).collect::<String>())
                            } else {
                                format!("`{t}`")
                            }
                        }),
                        _ => None,
                    })
                })
                .unwrap_or_else(|| format!("`{}`", super::explain::desc_text(&d))),
            desc: d,
            test: test.map(|_| tpl),
        });
        Ok(true)
    }

    /// The test of a value Rust gives against the set it is said to be in, as a template whose
    /// one parameter is the value; `None` when every value of its Rust type is in the set.
    fn door(&mut self, path: &[String], g: &Given, span: Span) -> Result<Option<usize>, Error> {
        let pd = match g {
            Given::Scalar(d) => d.clone(),
            Given::Store(s) => self.store_desc(*s),
        };
        let b = self.ev.cx.d_bool.clone();
        let name = format!("door_{}", path.join("_"));
        // the door's index is taken first: a list's members' test is a template of its own
        let tpl = self.ev.cx.templates.len();
        self.ev.cx.templates.push(crate::cx::Template {
            name,
            params: vec![pd.clone()],
            body: None,
            result: b.clone(),
            captured: vec![],
        });
        let param = self.ev.cx.term(Term::Param(tpl, 0), pd.clone());
        let layout = self.sets.layouts.get(path).cloned();
        let multi = self.sets.multi.get(path).cloned();
        let body = match g {
            // several parts: each member, each repeat's groups and count
            _ if multi.is_some() => {
                let (ps, stores) = multi.unwrap();
                let Desc::VecT(ds, None) = &*pd.clone() else { unreachable!() };
                let mut acc: Option<TermId> = None;
                for (i, part) in ps.iter().enumerate() {
                    let at = self.ev.cx.term(Term::Field(param, Value::int(i as i64)), ds[i].clone());
                    let c = match part {
                        super::listsets::LPart::One(x) => self.test_on(&ds[i].clone(), x, at, span)?,
                        super::listsets::LPart::Rep { group, count } => {
                            let l = super::listsets::Layout {
                                pre: vec![],
                                group: group.clone(),
                                count: count.clone(),
                                suf: vec![],
                            };
                            let mut sp = path.to_vec();
                            sp.push(i.to_string());
                            self.layout_test(&sp, &l, stores[i].unwrap(), &ds[i].clone(), at, span)?
                        }
                    };
                    if let Some(c) = c {
                        acc = Some(match acc {
                            Some(a) => self.ev.cx.and_term(a, c),
                            None => c,
                        });
                    }
                }
                acc
            }
            // a list made of parts: the members around the repeat, each group, and how many
            _ if layout.is_some() => {
                let (l, s) = layout.unwrap();
                self.layout_test(path, &l, s, &pd, param, span)?
            }
            // a tuple: each member tested against its set
            Given::Scalar(d) if matches!(&**d, Desc::VecT(_, None) | Desc::Array(..)) => {
                let ds = match &**d {
                    Desc::VecT(ds, None) => ds.clone(),
                    Desc::Array(e, n) => vec![e.clone(); *n],
                    _ => unreachable!(),
                };
                match self.sets.paths.get(path).cloned() {
                    Some(V::List(l)) if l.items.len() == ds.len() => {
                        let mut acc: Option<TermId> = None;
                        for (i, (md, ms)) in ds.iter().zip(l.items.iter()).enumerate() {
                            let at = self
                                .ev
                                .cx
                                .term(Term::Field(param, Value::int(i as i64)), md.clone());
                            if let Some(c) = self.test_on(md, ms, at, span)? {
                                acc = Some(match acc {
                                    Some(a) => self.ev.cx.and_term(a, c),
                                    None => c,
                                });
                            }
                        }
                        acc
                    }
                    _ => None,
                }
            }
            Given::Scalar(_) => match self.sets.paths.get(path).cloned() {
                Some(set) => self.test_on(&pd, &set, param, span)?,
                None => None,
            },
            Given::Store(s) => match self.stores[*s].kind.clone() {
                StoreKind::Struct { fields } => {
                    let mut acc: Option<TermId> = None;
                    for f in fields.iter().filter(|f| f.store.is_none()) {
                        let Some(set) = self.sets.fields.get(&(*s, f.name.to_string())).cloned() else {
                            continue;
                        };
                        let at = self
                            .ev
                            .cx
                            .term(Term::Field(param, Value::kw(&f.name)), f.desc.clone());
                        if let Some(c) = self.test_on(&f.desc, &set, at, span)? {
                            acc = Some(match acc {
                                Some(a) => self.ev.cx.and_term(a, c),
                                None => c,
                            });
                        }
                    }
                    acc
                }
                // one of some sets of lists: the test of the one it is
                StoreKind::Choice { values, .. }
                    if matches!(self.sets.paths.get(path), Some(V::Union(xs))
                        if xs.iter().all(|x| list_set_of(x).is_some() || matches!(x, V::Seq(_)))) =>
                {
                    self.lists_choice_test(path, &values, param, span)?
                }
                // a choice of values: the test of the value it is
                StoreKind::Choice { .. } => match self.sets.paths.get(path).cloned() {
                    Some(set) => self.test_on(&pd, &set, param, span)?,
                    None => None,
                },
                StoreKind::List { elem } => {
                    let members = self.list_members_test(path, s, &elem, param, span)?;
                    let whole = self.list_whole_test(path, *s, param, span)?;
                    let shape = self.list_shape_test(path, param, span)?;
                    let mut acc = match (members, whole) {
                        (Some(a), Some(b)) => Some(self.ev.cx.and_term(b, a)),
                        (a, b) => a.or(b),
                    };
                    if let Some(c) = shape {
                        acc = Some(match acc {
                            Some(a) => self.ev.cx.and_term(a, c),
                            None => c,
                        });
                    }
                    acc
                }
                _ => None,
            },
        };
        match body {
            Some(c) => {
                self.ev.cx.templates[tpl].body = Some(c);
                Ok(Some(tpl))
            }
            // the template stays, unused: indices of later templates must not move
            None => Ok(None),
        }
    }

    /// The test of a value of one of some sets of lists that Rust gives (`[Int32 & > 0; _] |
    /// [Str; _]`, `door`): for the variant it is, its list's members and length against that
    /// set's. `None` when every variant's Rust type says it all.
    fn lists_choice_test(
        &mut self,
        path: &[String],
        values: &[(String, Rc<Desc>)],
        param: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        let Some(V::Union(alts)) = self.sets.paths.get(path).cloned() else {
            return Ok(None);
        };
        let b = self.ev.cx.d_bool.clone();
        let mut acc: Option<TermId> = None;
        let mut tested = false;
        for (i, alt) in alts.iter().enumerate() {
            let d = self.ev.to_desc(alt);
            let Some(vd) = self.list_variant(values, &d, span) else {
                return Err(Error::new(
                    "E-UNSUPPORTED",
                    span,
                    "not built yet: a choice of sets of lists whose members have the same Rust type",
                ));
            };
            let Desc::Extern(e) = &*vd else { unreachable!() };
            let s = self.stores.iter().position(|x| x.ty == e.id).unwrap();
            let StoreKind::List { elem } = self.stores[s].kind.clone() else {
                unreachable!()
            };
            let cast = self.ev.cx.term(Term::Cast(param), vd.clone());
            self.ev.cx.variant_casts.insert(cast);
            let mut sub = path.to_vec();
            sub.push(i.to_string());
            let test = match list_set_of(alt) {
                Some(ls) => {
                    self.sets.lists.insert(sub.clone(), (alt.clone(), ls.clone()));
                    let members = self.list_members_test(&sub, &s, &elem, cast, span)?;
                    let whole = self.list_whole_test(&sub, s, cast, span)?;
                    match (whole, members) {
                        (Some(a), Some(m)) => Some(self.ev.cx.and_term(a, m)),
                        (a, m) => a.or(m),
                    }
                }
                // a count that is not any number (`[Int32; <= 3]`): its members and how many
                _ => {
                    let Some(l) = super::listsets::layout_of(alt) else {
                        return Ok(None);
                    };
                    let every = self.ev.every_list_set()?;
                    let ls = Rc::new(ListSetV {
                        source: every,
                        member: l.member(),
                        source_name: Some("List".into()),
                    });
                    let mut gp = sub.clone();
                    gp.push("groups".into());
                    self.sets.lists.insert(gp, (V::ListSet(ls.clone()), ls));
                    self.layout_test(&sub, &l, s, &vd, cast, span)?
                }
            };
            tested |= test.is_some();
            let tag = self.ev.cx.term(Term::TagIs(param, TagKey::Alt(i)), b.clone());
            self.ev.cx.alt_descs.insert(tag, d);
            let part = match test {
                Some(t) => self.ev.cx.and_term(tag, t),
                None => tag,
            };
            acc = Some(match acc {
                Some(a) => self.ev.cx.or_term(a, part),
                None => part,
            });
        }
        Ok(if tested { acc } else { None })
    }

    /// The test of a list made of parts that Rust gives (`door`): each member around the
    /// repeat against its set, each group's members against theirs, and the number of groups
    /// against the count.
    fn layout_test(
        &mut self,
        path: &[String],
        l: &super::listsets::Layout,
        s: usize,
        pd: &Rc<Desc>,
        param: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        let mut acc: Option<TermId> = None;
        let mut and = |me: &mut Self, c: Option<TermId>| {
            if let Some(c) = c {
                acc = Some(match acc {
                    Some(a) => me.ev.cx.and_term(a, c),
                    None => c,
                });
            }
        };
        let groups = if l.bare() {
            param
        } else {
            let Desc::VecT(ds, None) = &**pd else {
                return Ok(None);
            };
            let around: Vec<(usize, V)> = l
                .pre
                .iter()
                .cloned()
                .enumerate()
                .chain(
                    l.suf
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(|(j, x)| (l.pre.len() + 1 + j, x)),
                )
                .collect();
            for (i, set) in around {
                let at = self
                    .ev
                    .cx
                    .term(Term::Field(param, Value::int(i as i64)), ds[i].clone());
                let c = self.test_on(&ds[i].clone(), &set, at, span)?;
                and(self, c);
            }
            self.ev.cx.term(
                Term::Field(param, Value::int(l.pre.len() as i64)),
                ds[l.pre.len()].clone(),
            )
        };
        let elem = match &self.stores[s].kind {
            StoreKind::List { elem } => elem.clone(),
            _ => return Ok(acc),
        };
        let mut gp = path.to_vec();
        gp.push("groups".into());
        let c = self.list_members_test(&gp, &s, &elem, groups, span)?;
        and(self, c);
        // how many groups (nothing to test when any number is allowed)
        let every = matches!(
            self.ev.counts_of(&l.count, 0)?,
            Some(c) if c == super::auto::Counts::all()
        );
        if !matches!(l.count, V::Any) && !every {
            let len = self.ev.cx.len_term(groups);
            let ld = self.ev.cx.term_desc[len as usize].clone();
            let c = self.test_on(&ld, &l.count, len, span)?;
            and(self, c);
        }
        Ok(acc)
    }

    /// What a list input's set says of the order of its members beyond each member's set
    /// (`[Int32; _]: [_, _, _; _]`): its automaton, run over the members (section 4).
    fn list_shape_test(
        &mut self,
        path: &[String],
        param: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        let Some((set, ls)) = self.sets.lists.get(path).cloned() else {
            return Ok(None);
        };
        let parts: Vec<V> = match &set {
            V::Inter(ps) => ps.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        let mut acc: Option<TermId> = None;
        for p in parts {
            if !matches!(p, V::Seq(_)) {
                continue;
            }
            match self.ev.res_fits_by_automaton(param, &ls.member, &p, span)? {
                Some(Fit::Test(c)) => {
                    acc = Some(match acc {
                        Some(a) => self.ev.cx.and_term(a, c),
                        None => c,
                    })
                }
                Some(Fit::No) => {
                    return Err(Error::new(
                        "E-PORT-TYPE",
                        span,
                        "no list of the input's Rust type is in its set",
                    ))
                }
                Some(_) => {}
                None => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "not built yet: testing this input against its set of lists as the program runs (its automaton is too large)",
                    ))
                }
            }
        }
        Ok(acc)
    }

    /// What a list input's set says of its length (`[Int32; <= 2]`),
    /// tested on `param`. Only what its store does not already say: a store given with
    /// `Name.build.rust: "path";` keeps only values of `Name` (section 12), so a `Window` kept in a
    /// pool of eight needs no test of `len: <= 8`.
    fn list_whole_test(
        &mut self,
        path: &[String],
        s: usize,
        param: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        let Some((set, _)) = self.sets.lists.get(path).cloned() else {
            return Ok(None);
        };
        let len = self.ev.cx.len_term(param);
        let ld = self.ev.cx.term_desc[len as usize].clone();
        let Some(said) = self.len_set_of(&set, &ld, span)? else {
            return Ok(None);
        };
        if self.stores[s].ext.is_some() {
            let name = self.stores[s].name.clone();
            if let Some(i) = (0..self.ev.n_user).find(|i| self.ev.defs[*i].name == name) {
                let own = self.ev.name_value(i)?;
                if let Some(kept) = self.len_set_of(&own, &ld, span)? {
                    let sym = self.ev.fresh_sym(ld.clone());
                    let fit = self.ev.fits(&V::Res(sym, Rc::new(kept)), &said, span)?;
                    if matches!(fit, Fit::Yes) {
                        return Ok(None);
                    }
                }
            }
        }
        self.test_on(&ld, &said, len, span)
    }

    /// What a set of lists says of their `len`, within a `Vec`'s lengths (`ld`), as the
    /// evaluator reads it for a list not known (`res_list_field`); `None` if it says nothing.
    fn len_set_of(&mut self, set: &V, ld: &Rc<Desc>, span: Span) -> Result<Option<V>, Error> {
        let parts: Vec<V> = match set {
            V::Inter(ps) => ps.iter().cloned().collect(),
            V::Res(_, s) => return self.len_set_of(&s.clone(), ld, span),
            other => vec![other.clone()],
        };
        let mut out = V::Ty(ld.clone());
        let mut said = false;
        for p in parts {
            let V::Struct(sv) = p else { continue };
            if sv.has("len") && self.ev.field_is_given(&sv, "len") {
                let probe = sv.fresh(&self.ev.made);
                let w = self.ev.statements_for(&sv, &probe, "len")?;
                let w = self.ev.top_ref(w);
                out = self.ev.meet(out, w, span)?;
                said = true;
            }
        }
        Ok(said.then_some(out))
    }

    /// The test of each member of a list input against its members' set.
    fn list_members_test(
        &mut self,
        path: &[String],
        s: &usize,
        elem: &Rc<Desc>,
        param: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        let b = self.ev.cx.d_bool.clone();
        let elem = elem.clone();
        // the members' set of this input (stores are shared by Rust type, so the store's own
        // is that of the first input that made it)
        let own = self.sets.lists.get(path).map(|x| x.1.member.clone());
        Ok(match own.or_else(|| self.sets.members.get(s).cloned()) {
            Some(set) => {
                let mtpl = self.ev.cx.templates.len();
                self.ev.cx.templates.push(crate::cx::Template {
                    name: format!("member_{}", path.join("_")),
                    params: vec![elem.clone()],
                    body: None,
                    result: b.clone(),
                    captured: vec![],
                });
                let mparam = self.ev.cx.term(Term::Param(mtpl, 0), elem.clone());
                match self.test_on(&elem, &set, mparam, span)? {
                    // a test that reads another input (`user: in ids`, `user: author`): not
                    // the list's door, but a condition of the struct (`member_conditions`)
                    Some(c) if !self.ev.cx.captured(mtpl, c).is_empty() => None,
                    Some(c) => {
                        self.ev.cx.templates[mtpl].body = Some(c);
                        Some(self.ev.cx.term(
                            Term::Each(crate::cx::EachKind::All, mtpl, vec![param]),
                            b.clone(),
                        ))
                    }
                    None => None,
                }
            }
            None => None,
        })
    }

    /// The conditions on the members of the struct's given lists that read another input:
    /// for each such list, that every member's fields are in their sets (`Each(All, …)` of a
    /// member test whose template reads the other inputs), at the first field whose set
    /// reads one. A member test that reads only the member is the list's door instead.
    fn member_conditions(&mut self, a: &Analysis, span: Span) -> Result<Vec<(Span, TermId)>, Error> {
        let b = self.ev.cx.d_bool.clone();
        let mut out = Vec::new();
        for (f, _) in &a.given {
            let Some(V::Res(t, set)) = a.given_vals.get(f) else { continue };
            let Some(ls) = list_set_of(&V::Res(*t, set.clone())) else { continue };
            let V::Struct(msv) = &ls.member else { continue };
            let msv = msv.clone();
            let place = std::mem::replace(&mut self.cur_field, f.clone());
            let elem = self.member_store(&ls.member, span);
            self.cur_field = place;
            let Some((elem, _)) = elem else { continue };
            let mtpl = self.ev.cx.templates.len();
            self.ev.cx.templates.push(crate::cx::Template {
                name: format!("member_{f}"),
                params: vec![elem.clone()],
                body: None,
                result: b.clone(),
                captured: vec![],
            });
            let mparam = self.ev.cx.term(Term::Param(mtpl, 0), elem.clone());
            // (the members' set is read as a set: a name of the file in it, `user: Users`,
            // is not a value the struct reads)
            let reads = self.ev.export_reads.take();
            let c = self.test_on(&elem, &ls.member, mparam, span);
            self.ev.export_reads = reads;
            let Some(c) = c? else { continue };
            let captured = self.ev.cx.captured(mtpl, c);
            if captured.is_empty() {
                continue;
            }
            // where: the first field of the member whose set reads another input
            let mut at = field_span(&msv, f).unwrap_or(span);
            let reads = self.ev.export_reads.take();
            for g in msv.fields() {
                let Ok(gset) = self.ev.field_for_rust(&msv, &g, span) else { continue };
                if self.ev.term_of(&gset).is_some() || matches!(&gset, V::Listed(l) if matches!(l.list, V::Res(..))) {
                    at = field_span(&msv, &g).unwrap_or(at);
                    break;
                }
            }
            self.ev.export_reads = reads;
            self.ev.cx.templates[mtpl].body = Some(c);
            self.ev.cx.templates[mtpl].captured = captured.clone();
            let mut args = vec![*t];
            args.extend(captured);
            out.push((at, self.ev.cx.term(Term::Each(crate::cx::EachKind::All, mtpl, args), b.clone())));
        }
        Ok(out)
    }

    /// The conditions that the struct's given fields said to be `in` a list that arrives
    /// (`sel: in ids`, `sel: in [k for [k, _] in users]`, `i: in 0..n`) are members of it, as
    /// the evaluator tests a value against a set made with `in` (`fits_listed_res`).
    fn listed_conditions(&mut self, a: &Analysis, span: Span) -> Result<Vec<(Span, TermId)>, Error> {
        let mut out = Vec::new();
        for (f, t, l) in &a.listed {
            let at = field_span(&a.this, f).unwrap_or(span);
            let member = V::Res(*t, Rc::new(l.members.clone()));
            match self.ev.fits_listed_res(&member, l, at)? {
                Fit::Test(c) => out.push((at, c)),
                Fit::Yes => {}
                Fit::No => return Err(Error::new("E-NEVER", at, format!("no value of `{f}` is in its list"))),
                Fit::Partly => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        at,
                        format!("not built yet: testing that `{f}` is in its list as the program runs"),
                    ))
                }
            }
        }
        Ok(out)
    }

    /// A condition over ports as a template of its own: one parameter for each port it
    /// reads, so Rust can test it on inputs not yet given to the struct.
    fn check_template(
        &mut self,
        t: TermId,
        ports: &[Port],
        span: Span,
    ) -> (usize, Vec<usize>, Span) {
        let mut read = BTreeSet::new();
        let mut stack = vec![t];
        let mut seen = HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match &self.ev.cx.terms[x as usize] {
                Term::Port(j) => {
                    read.insert((*j, x));
                }
                term => stack.extend(term.children()),
            }
        }
        let tpl = self.ev.cx.templates.len();
        let order: Vec<(usize, TermId)> = read.into_iter().collect();
        self.ev.cx.templates.push(crate::cx::Template {
            name: format!("condition_{tpl}"),
            params: order.iter().map(|(j, _)| ports[*j].ty.clone()).collect(),
            body: None,
            result: self.ev.cx.d_bool.clone(),
            captured: vec![],
        });
        let mut body = t;
        for (k, (j, pt)) in order.iter().enumerate() {
            let param = self.ev.cx.term(Term::Param(tpl, k), ports[*j].ty.clone());
            body = self.replace_term(body, *pt, param);
        }
        self.ev.cx.templates[tpl].body = Some(body);
        (tpl, order.into_iter().map(|(j, _)| j).collect(), span)
    }

    /// The run-time test that `at`, a value of the Rust type for `d`, is in `set`.
    fn test_on(
        &mut self,
        d: &Rc<Desc>,
        set: &V,
        at: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        use crate::graph::{IntTy, Repr};
        // a tuple (a group of a list made of parts, `[Str, Int32]`): each member
        if let (Desc::VecT(ds, None), V::List(l)) = (&**d, set) {
            if l.tail.is_none() && l.items.len() == ds.len() {
                let mut acc: Option<TermId> = None;
                for (i, (md, ms)) in ds.clone().iter().zip(l.items.iter()).enumerate() {
                    let ai = self.ev.cx.term(Term::Field(at, Value::int(i as i64)), md.clone());
                    if let Some(c) = self.test_on(md, ms, ai, span)? {
                        acc = Some(match acc {
                            Some(a) => self.ev.cx.and_term(a, c),
                            None => c,
                        });
                    }
                }
                return Ok(acc);
            }
        }
        let Ok(r) = self.ev.cx.repr_of(d, span) else {
            return Ok(None);
        };
        // every value of the Rust type, as the evaluator writes sets
        fn nat_of(me: &Lower, r: &Repr) -> Option<V> {
            Some(match r {
                Repr::Int(t) => {
                    let (bits, signed) = match t {
                        IntTy::I8 => (8, true),
                        IntTy::I16 => (16, true),
                        IntTy::I32 => (32, true),
                        IntTy::I64 => (64, true),
                        IntTy::I128 => (128, true),
                        IntTy::U8 => (8, false),
                        IntTy::U16 => (16, false),
                        IntTy::U32 => (32, false),
                        IntTy::U64 => (64, false),
                    };
                    let iv = crate::facts::sized_iv(bits, signed);
                    V::Ty(crate::value::range(iv.lo, iv.hi, true))
                }
                // every exact number: a `BigRational` holds any, and a `Ratio` given by Rust
                // is tested against the whole of the input's set
                Repr::Ratio(_) | Repr::BigRatio => V::Ty(Rc::new(Desc::Rational)),
                Repr::F64 => V::Ty(Rc::new(Desc::F64)),
                Repr::F32 => V::Ty(Rc::new(Desc::F32)),
                Repr::Str => V::Ty(Rc::new(Desc::Str)),
                // a choice of values (and tags): every value of each variant
                Repr::Extern(id) => {
                    let s = me.stores.iter().find(|s| s.ty == *id)?;
                    let StoreKind::Choice { values, tags } = &s.kind else {
                        return None;
                    };
                    let mut alts = Vec::new();
                    for (_, v) in values {
                        alts.push(nat_of(me, me.ev.cx.repr_memo.get(v)?)?);
                    }
                    for (_, k) in tags {
                        alts.push(V::Val(Value::Tag(me.ev.cx.tags[*k].clone(), None)));
                    }
                    V::union(alts)
                }
                _ => return None,
            })
        }
        // a choice of values: each variant's value against the set, under the test of
        // which variant it is
        if let Repr::Extern(id) = &r {
            let kind = self.stores.iter().find(|s| s.ty == *id).map(|s| s.kind.clone());
            if let Some(StoreKind::Choice { values, tags }) = kind {
                if values.len() > 1 {
                    return self.variants_test(&values, &tags, set, at, span);
                }
            }
        }
        // a struct kept by a store (a member of a list, `[Comment; _]`): each stored field
        // against what the set says of it (`user: Users`, `user: in ids`)
        if let Repr::Extern(id) = &r {
            let kind = self.stores.iter().find(|s| s.ty == *id).map(|s| s.kind.clone());
            if let Some(StoreKind::Struct { fields }) = kind {
                let msv = match set {
                    V::Struct(x) => x.clone(),
                    V::Res(_, x) => match &**x {
                        V::Struct(x) => x.clone(),
                        _ => return Ok(None),
                    },
                    _ => return Ok(None),
                };

                let mut acc: Option<TermId> = None;
                for f in fields.iter().filter(|f| f.store.is_none()) {
                    // (the test is made here: what is seen through the members is let go)
                    let was = std::mem::replace(&mut self.ev.listed_tested, true);
                    let seen = self.ev.listed_seen.len();
                    let fset = self.ev.field_for_rust(&msv, &f.name, span);
                    self.ev.listed_tested = was;
                    let listed: Vec<(TermId, Rc<ListedV>)> = self.ev.listed_seen.drain(seen..).collect();
                    let Ok(fset) = fset else {
                        continue;
                    };
                    // a member's own field is a value of what the set says of it: that set
                    // (for one `in` a list that arrives, the set made with `in`)
                    let fset = match &fset {
                        V::Res(t, s) if msv.inst.get().is_some_and(|i| {
                            matches!(self.ev.cx.terms[*t as usize], Term::Field(b, _) if b == i)
                        }) => match listed.iter().find(|(x, _)| x == t) {
                            Some((_, l)) => V::Listed(l.clone()),
                            None => (**s).clone(),
                        },
                        _ => fset,
                    };
                    let fat = self.ev.cx.term(Term::Field(at, Value::kw(&f.name)), f.desc.clone());
                    if let Some(c) = self.test_on(&f.desc, &fset, fat, span)? {
                        acc = Some(match acc {
                            Some(a) => self.ev.cx.and_term(a, c),
                            None => c,
                        });
                    }
                }
                return Ok(acc);
            }
        }
        let Some(nat) = nat_of(self, &r) else {
            return Ok(None);
        };
        let nd = self.ev.to_desc(&nat);
        let sym = self.ev.fresh_sym(nd);
        let fit = self.ev.fits(&V::Res(sym, Rc::new(nat)), set, span)?;
        match fit {
            Fit::Test(c) => Ok(Some(self.replace_term(c, sym, at))),
            Fit::No => Err(Error::new(
                "E-PORT-TYPE",
                span,
                "no value of the input's Rust type is in its set",
            )),
            _ => Ok(None),
        }
    }

    /// The test that a value of a choice of several values (`at`) is in `set`: for each
    /// variant, whether it is that variant and its value is in the set; `None` when every
    /// value of every variant is.
    fn variants_test(
        &mut self,
        values: &[(String, Rc<Desc>)],
        tags: &[(String, usize)],
        set: &V,
        at: TermId,
        span: Span,
    ) -> Result<Option<TermId>, Error> {
        use crate::graph::Repr;
        let b = self.ev.cx.d_bool.clone();
        let mut acc: Option<TermId> = None;
        let mut tested = false;
        let mut any = false;
        for (_, vd) in values {
            let key = match self.ev.cx.repr_of(vd, span) {
                Ok(Repr::Int(_)) => TagKey::Rational,
                Ok(Repr::F64) => TagKey::F64,
                Ok(Repr::F32) => TagKey::F32,
                Ok(Repr::Str) => TagKey::Str,
                // a variant this test cannot ask for: the value tested as a whole
                _ => return Ok(None),
            };
            let cast = self.ev.cx.term(Term::Cast(at), vd.clone());
            self.ev.cx.variant_casts.insert(cast);
            let part = match self.test_on(vd, set, cast, span) {
                Ok(t) => t,
                // no value of this variant is in the set: the variant is refused
                Err(e) if e.code == "E-PORT-TYPE" => Some(self.ev.cx.const_bool(false)),
                Err(e) => return Err(e),
            };
            let is = self.ev.cx.term(Term::TagIs(at, key), b.clone());
            let p = match part {
                Some(t) => {
                    tested = true;
                    self.ev.cx.and_term(is, t)
                }
                None => is,
            };
            any |= self.ev.cx.term_const_bool(p) != Some(false);
            acc = Some(match acc {
                Some(a) => self.ev.cx.or_term(a, p),
                None => p,
            });
        }
        for (_, k) in tags {
            let tag = V::Val(Value::Tag(self.ev.cx.tags[*k].clone(), None));
            let td = self.ev.to_desc(&tag);
            let sym = self.ev.fresh_sym(td);
            match self.ev.fits(&V::Res(sym, Rc::new(tag)), set, span)? {
                Fit::Yes => {
                    any = true;
                    let is = self.ev.cx.term(Term::TagIs(at, TagKey::User(*k)), b.clone());
                    acc = Some(match acc {
                        Some(a) => self.ev.cx.or_term(a, is),
                        None => is,
                    });
                }
                _ => tested = true,
            }
        }
        if !any {
            return Err(Error::new(
                "E-PORT-TYPE",
                span,
                "no value of the input's Rust type is in its set",
            ));
        }
        Ok(if tested { acc } else { None })
    }

    /// `t` with `from` replaced by `to`.
    fn replace_term(&mut self, t: TermId, from: TermId, to: TermId) -> TermId {
        if t == from {
            return to;
        }
        let term = self.ev.cx.terms[t as usize].clone();
        let kids = term.children();
        let nk: Vec<TermId> = kids
            .iter()
            .map(|k| self.replace_term(*k, from, to))
            .collect();
        if nk == kids {
            return t;
        }
        let d = self.ev.cx.term_desc[t as usize].clone();
        self.ev.cx.term(term.with_children(&nk), d)
    }

    /// A struct whose fields are all known: a constant of its store, when its set has one.
    fn known_struct(&mut self, name: &str, sv: &Rc<StructV>, span: Span) -> Result<(), Error> {
        // the store of a definition this value is a narrowing of
        let keys = sv.lit_keys();
        let mut found = None;
        for (k, s) in &self.store_by_keys {
            if k.iter().all(|x| keys.contains(x)) && !k.is_empty() {
                found = Some(*s);
            }
        }
        let Some(s) = found else {
            // a constant of a plain struct of its values
            match self.plain_value(sv, name, span, 0) {
                Ok(v) => self.plain.push((name.to_string(), span, v)),
                Err(why) => self.note(name, span, format!("{why}, so it has no Rust item")),
            }
            return Ok(());
        };
        let StoreKind::Struct { fields } = &self.stores[s].kind else {
            return Ok(());
        };
        let fnames: Vec<String> = fields.iter().map(|f| f.name.to_string()).collect();
        let mut vals = Vec::new();
        for f in fnames {
            let v = self.ev.field_for_rust(sv, &f, span)?;
            match v {
                V::Val(x) => vals.push(x),
                _ => {
                    let at = field_span(sv, &f).unwrap_or(span);
                    self.note(
                        name,
                        at,
                        format!("the field `{f}` is not a known number, text or Bool, so no constant is made yet"),
                    );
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

    /// The struct definition of the program a struct value is of: the one it narrows with
    /// the most fields written (`Volts`, not `Quantity`), or else the one only it fits.
    fn def_of(&mut self, sv: &Rc<StructV>, span: Span) -> (Option<String>, Option<Rc<StructV>>) {
        self.def_of_made(sv, span, false)
    }

    /// The definition a struct is of. With `made`, only the literals it is made of count, not
    /// those it copies with `..` (codegen loop 6: the library's `add` makes `Quantity: { ..a,
    /// … }`, a `Quantity` whatever unit `a` is in, so `trip`'s `whole` is a `Quantity`, as
    /// `pace`'s `speed` is).
    fn def_of_made(&mut self, sv: &Rc<StructV>, span: Span, made: bool) -> (Option<String>, Option<Rc<StructV>>) {
        let mut keys = sv.lit_keys();
        if made {
            let mut own: Vec<usize> = sv
                .pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Lit { lit, copied: false, .. } => Some(lit.key),
                    _ => None,
                })
                .collect();
            own.sort();
            own.dedup();
            if !own.is_empty() {
                keys = own;
            }
        }
        // the sets of the program that are structs (not known values)
        let mut sets: Vec<(String, Rc<StructV>)> = Vec::new();
        for i in 0..self.ev.n_user {
            let d = match &*self.ev.defs[i].state.borrow() {
                super::eval::DefState::Done(V::Struct(d)) => d.clone(),
                _ => continue,
            };
            if !self.known_struct_value(&d, span, 0) {
                sets.push((self.ev.defs[i].name.clone(), d));
            }
        }
        // the one it narrows, or else the one it is in
        let narrows = sets
            .iter()
            .filter(|(_, d)| {
                let dk = d.lit_keys();
                !dk.is_empty() && dk.iter().all(|k| keys.contains(k))
            })
            .max_by_key(|(_, d)| d.lit_keys().len())
            .map(|x| x.0.clone());
        let fits = || -> Option<String> {
            let mut found = None;
            for (n, d) in &sets {
                let f = self
                    .ev
                    .fits(&V::Struct(sv.clone()), &V::Struct(d.clone()), span)
                    .ok()?;
                if matches!(f, Fit::Yes) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(n.clone());
                }
            }
            found
        };
        let def_name = narrows.or_else(fits);
        let def_sv = def_name
            .as_ref()
            .and_then(|n| sets.iter().find(|(x, _)| x == n).map(|x| x.1.clone()));
        (def_name, def_sv)
    }

    /// A known struct as a value of a plain type: the type of the definition it narrows
    /// (`no_dims` is a `Dims`), or else one named after it (`metre`, a `Metre`; a struct in
    /// a field, after the field: `MetreDims`).
    fn plain_value(
        &mut self,
        sv: &Rc<StructV>,
        own: &str,
        span: Span,
        depth: u32,
    ) -> Result<PlainVal, String> {
        if depth > 16 || self.walking_into(sv) {
            return Err("it holds a struct of its own definition".into());
        }
        let keys = sv.lit_keys();
        let (def_name, def_sv) = self.def_of(sv, span);
        // the fields in the order the definition writes them (`m, kg, s, A, …`), then the
        // value's own
        let mut order: Vec<String> = Vec::new();
        for src in def_sv.iter().chain(std::iter::once(sv)) {
            for p in &src.pieces {
                if let Piece::Lit { lit, .. } = p {
                    for st in &lit.stmts {
                        if let ast::Left::Pattern(pt) = &st.left {
                            for n in pt.names() {
                                if !order.iter().any(|q| *q == n.name) {
                                    order.push(n.name.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut names: Vec<String> = sv.fields().into_iter().collect();
        names.sort_by_key(|n| order.iter().position(|x| x == n).unwrap_or(usize::MAX));
        let ty = upper_camel(&def_name.unwrap_or_else(|| own.to_string()));
        self.walking.push(keys);
        let r = (|| {
            let mut fields = Vec::new();
            for f in names {
                let v = self.ev.field_for_rust(sv, &f, span).map_err(|e| e.message.clone())?;
                if self.ev.is_computation(&v, span) {
                    continue;
                }
                let pv = match v {
                    V::Val(x @ (Value::Num(_) | Value::F64(_) | Value::F32(_) | Value::Str(_))) => {
                        PlainVal::Scalar(x)
                    }
                    V::Val(x) if self.ev.cx.as_bool(&x).is_some() => PlainVal::Scalar(x),
                    V::Struct(s2) => self.plain_value(&s2, &format!("{own}_{f}"), span, depth + 1)?,
                    V::List(l) if l.tail.is_none() => {
                        let mut items = Vec::new();
                        for x in &l.items {
                            items.push(match x {
                                V::Val(x @ (Value::Num(_) | Value::F64(_) | Value::F32(_) | Value::Str(_))) => {
                                    PlainVal::Scalar(x.clone())
                                }
                                V::Val(x) if self.ev.cx.as_bool(x).is_some() => PlainVal::Scalar(x.clone()),
                                _ => return Err(format!("its field `{f}` is a list of members that are not one number, text or Bool each")),
                            });
                        }
                        PlainVal::List(items)
                    }
                    _ => return Err(format!("its field `{f}` is not a known number, text, Bool, list or struct")),
                };
                fields.push((f, pv));
            }
            Ok(PlainVal::Struct(ty, fields))
        })();
        self.walking.pop();
        r
    }
    /// The program's names of sets of many values (`NamedSet`), each worked out already (a
    /// name nothing read is not worked out for this).
    fn named_sets(&mut self) -> (Vec<NamedSet>, Vec<(String, bool, usize, String)>) {
        let mut out = Vec::new();
        let mut values: Vec<V> = Vec::new();
        for i in 0..self.ev.defs.len() {
            let def = self.ev.defs[i].clone();
            if def.lib {
                continue;
            }
            let v = match &*def.state.borrow() {
                super::eval::DefState::Done(v) => v.clone(),
                _ => continue,
            };
            if matches!(v, V::Val(_) | V::Never | V::Any) {
                continue;
            }
            // (codegen loop 6) a struct whose Rust form is a map, its names arriving with it
            // (`{ [k: Str]: Int32 }`), is a set of maps the program names
            let desc = self.ev.to_desc(&v);
            use crate::graph::Repr;
            let scalar_or_map = match self.ev.cx.repr_of(&desc, def.span) {
                Ok(Repr::Int(_) | Repr::Ratio(_) | Repr::BigRatio | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Str) => {
                    !matches!(v, V::Struct(_))
                }
                Ok(Repr::Map(..)) => true,
                _ => false,
            };
            if !scalar_or_map {
                continue;
            }
            let alias_of = match def.sources.as_slice() {
                [super::eval::Source::Stmt(st)] => match &st.right.kind {
                    ast::ExprKind::Name(n) if self.ev.by_name.contains_key(n.name.as_str()) => Some(n.name.to_string()),
                    _ => None,
                },
                _ => None,
            };
            values.push(V::Ty(desc.clone()));
            out.push(NamedSet { name: def.name.to_string(), span: def.span, desc, alias_of });
        }
        // the inputs and outputs in one of these sets: the first written as itself
        let mut order: Vec<usize> = (0..out.len()).collect();
        order.sort_by_key(|k| out[*k].alias_of.is_some());
        let mut set_of = Vec::new();
        let exports: Vec<(String, Vec<Rc<Desc>>, Vec<Rc<Desc>>)> = self
            .exports
            .iter()
            .filter_map(|e| match e {
                Export::Graph(g) => Some((
                    g.rust_name.clone(),
                    g.ports.iter().map(|p| p.ty.clone()).collect(),
                    g.outputs.iter().map(|o| o.desc.clone()).collect(),
                )),
                _ => None,
            })
            .collect();
        // an output whose field the program writes in a named set (`now: Count: match …`)
        // is of that set
        let names_of: Vec<String> = out.iter().map(|n| n.name.to_string()).collect();
        for e in &self.exports {
            let Export::Graph(g) = e else { continue };
            let Some(&di) = self.ev.by_name.get(&g.name) else { continue };
            for src in &self.ev.defs[di].sources {
                let super::eval::Source::Stmt(st) = src else { continue };
                let ast::ExprKind::Struct { entries } = &st.right.kind else { continue };
                for en in entries {
                    let ast::Entry::Statement(fst) = en else { continue };
                    let ast::Left::Pattern(pt) = &fst.left else { continue };
                    let mut x = &fst.right;
                    while let ast::ExprKind::Binary { op: ast::BinOp::Both, left, .. } = &x.kind {
                        x = left;
                    }
                    let ast::ExprKind::Name(n) = &x.kind else { continue };
                    if !names_of.iter().any(|q| *q == n.name) {
                        continue;
                    }
                    for f in pt.names() {
                        if let Some(k) = g.outputs.iter().position(|o| o.name == f.name) {
                            set_of.push((g.rust_name.clone(), true, k, n.name.to_string()));
                        }
                    }
                }
            }
        }
        for (rust, ins, outs) in exports {
            for (is_out, descs) in [(false, ins), (true, outs)] {
                for (k, d) in descs.iter().enumerate() {
                    if set_of.iter().any(|x| x.0 == rust && x.1 == is_out && x.2 == k) {
                        continue;
                    }
                    let dv = V::Ty(d.clone());
                    for &n in &order {
                        // (codegen loop 6: a set of maps by its description, which says all
                        // of it)
                        let same = (matches!(**d, Desc::MapT(_)) && *out[n].desc == **d)
                            || (self.ev.includes(&dv, &values[n]).unwrap_or(false)
                                && self.ev.includes(&values[n], &dv).unwrap_or(false));
                        if same {
                            set_of.push((rust.clone(), is_out, k, out[n].name.to_string()));
                            break;
                        }
                    }
                }
            }
        }
        (out, set_of)
    }


    /// The plain types the known structs of no store need, and their constants: a field's
    /// type is the narrowest that holds the value of every constant of the type.
    fn plain_items(&mut self) -> (Vec<PlainType>, Vec<PlainConst>) {
        use crate::graph::IntTy;
        let mut types: Vec<PlainType> = Vec::new();
        fn walk(
            v: &PlainVal,
            span: Span,
            types: &mut Vec<PlainType>,
            cx: &crate::Cx,
            clash: &mut bool,
        ) -> Option<PlainTy> {
            match v {
                // the narrowest signed integer from `i32` up that holds it (or its numerator
                // and denominator, in a `Ratio`)
                PlainVal::Scalar(Value::Num(n)) => {
                    let width = |x: &num_bigint::BigInt| {
                        let x = crate::value::Rat::from_integer(x.clone());
                        let fits = |bits: u32| {
                            x >= -crate::value::pow2(bits - 1) && x < crate::value::pow2(bits - 1)
                        };
                        if fits(32) {
                            Some(IntTy::I32)
                        } else if fits(64) {
                            Some(IntTy::I64)
                        } else if fits(128) {
                            Some(IntTy::I128)
                        } else {
                            None
                        }
                    };
                    if crate::value::is_whole(n) {
                        Some(PlainTy::Int(width(n.numer())?))
                    } else {
                        let (a, b) = (width(n.numer())?, width(n.denom())?);
                        Some(PlainTy::Ratio(wider(a, b)))
                    }
                }
                PlainVal::Scalar(Value::F64(_)) => Some(PlainTy::F64),
                PlainVal::Scalar(Value::F32(_)) => Some(PlainTy::F32),
                PlainVal::Scalar(Value::Str(_)) => Some(PlainTy::Str),
                PlainVal::Scalar(_) => Some(PlainTy::Bool),
                // an array of one type for every member (the widest integer of them)
                PlainVal::List(xs) => {
                    let mut elem: Option<PlainTy> = None;
                    for x in xs {
                        let t = walk(x, span, types, cx, clash)?;
                        elem = Some(match (elem, t) {
                            (None, t) => t,
                            (Some(a), b) => match join(&a, &b) {
                                Some(t) => t,
                                None => {
                                    *clash = true;
                                    return None;
                                }
                            },
                        });
                    }
                    // (an empty list: an array of no `i32`s)
                    Some(PlainTy::Array(Box::new(elem.unwrap_or(PlainTy::Int(IntTy::I32))), xs.len()))
                }
                PlainVal::Struct(name, fs) => {
                    let mut fields = Vec::new();
                    for (f, x) in fs {
                        fields.push((f.clone(), walk(x, span, types, cx, clash)?));
                    }
                    match types.iter_mut().find(|t| &t.name == name) {
                        Some(t) => {
                            if t.fields.len() != fields.len()
                                || t.fields.iter().zip(&fields).any(|(a, b)| a.0 != b.0)
                            {
                                *clash = true;
                                return None;
                            }
                            for (a, b) in t.fields.iter_mut().zip(fields) {
                                // the wider of two number types; any other difference clashes
                                match join(&a.1, &b.1) {
                                    Some(j) => a.1 = j,
                                    None => {
                                        *clash = true;
                                        return None;
                                    }
                                }
                            }
                        }
                        None => types.push(PlainType {
                            name: name.clone(),
                            span,
                            fields,
                        }),
                    }
                    Some(PlainTy::Named(name.clone()))
                }
            }
        }
        fn rank(t: IntTy) -> u8 {
            match t {
                IntTy::I128 => 3,
                IntTy::I64 => 2,
                _ => 1,
            }
        }
        fn wider(a: IntTy, b: IntTy) -> IntTy {
            if rank(a) >= rank(b) {
                a
            } else {
                b
            }
        }
        /// One type for the values of two: the wider integer, a `Ratio` when either is,
        /// arrays of one length joined member by member; else none.
        fn join(a: &PlainTy, b: &PlainTy) -> Option<PlainTy> {
            Some(match (a, b) {
                (PlainTy::Int(x), PlainTy::Int(y)) => PlainTy::Int(wider(*x, *y)),
                (PlainTy::Int(x) | PlainTy::Ratio(x), PlainTy::Int(y) | PlainTy::Ratio(y)) => {
                    PlainTy::Ratio(wider(*x, *y))
                }
                (PlainTy::Array(x, n), PlainTy::Array(y, m)) if n == m => {
                    PlainTy::Array(Box::new(join(x, y)?), *n)
                }
                (x, y) if x == y => x.clone(),
                _ => return None,
            })
        }
        let mut consts = Vec::new();
        // the known struct fields of exported structs first: their types are those of the
        // constants too
        for (name, span, v) in std::mem::take(&mut self.struct_out_vals) {
            let mut clash = false;
            if walk(&v, span, &mut types, &self.ev.cx, &mut clash).is_none() || clash {
                self.note(
                    &name,
                    span,
                    "its fields do not match those of another known value of the same type",
                );
            }
        }
        for (name, span, v) in std::mem::take(&mut self.plain) {
            let mut clash = false;
            let before = types.len();
            let ok = walk(&v, span, &mut types, &self.ev.cx, &mut clash).is_some();
            if !ok || clash {
                types.truncate(before);
                self.note(
                    &name,
                    span,
                    "its fields do not match those of another constant of the same type, so it has no Rust item",
                );
                continue;
            }
            consts.push(PlainConst {
                name,
                span,
                value: v,
            });
        }
        // a type the program already has an item of keeps that item; the constant goes
        let taken: BTreeSet<String> = self
            .stores
            .iter()
            .map(|s| s.name.to_string())
            .chain(self.exports.iter().filter_map(|e| match e {
                Export::Graph(g) => Some(g.rust_name.clone()),
                _ => None,
            }))
            .collect();
        let bad: BTreeSet<String> = types
            .iter()
            .filter(|t| taken.contains(&t.name))
            .map(|t| t.name.to_string())
            .collect();
        if !bad.is_empty() {
            // the type of `v` (or of a field in it) whose name is taken
            fn uses<'v>(v: &'v PlainVal, bad: &BTreeSet<String>) -> Option<&'v str> {
                match v {
                    PlainVal::Scalar(_) | PlainVal::List(_) => None,
                    PlainVal::Struct(n, _) if bad.contains(n) => Some(n),
                    PlainVal::Struct(_, fs) => fs.iter().find_map(|f| uses(&f.1, bad)),
                }
            }
            consts.retain(|c| match uses(&c.value, &bad) {
                None => true,
                Some(t) => {
                    let why = format!(
                        "its type would be `{t}`, which is another item's name, so it has no Rust item"
                    );
                    self.note(&c.name, c.span, why);
                    false
                }
            });
            types.retain(|t| !bad.contains(&t.name));
        }
        (types, consts)
    }

    /// Whether a value is a field of a computed part of the struct being made (`profile.user_id`,
    /// `profile` computed): such a field is not given by Rust, the part still waits for it.
    fn waits_on_a_part(&self, v: &V) -> bool {
        let (V::Res(t, _), Some((inst, given))) = (v, &self.cur_struct) else { return false };
        let mut t = *t;
        let first: String;
        loop {
            match &self.ev.cx.terms[t as usize] {
                Term::Field(b, Value::Kw(k)) => {
                    if *b == *inst {
                        first = k.to_string();
                        break;
                    }
                    t = *b;
                }
                Term::Cast(b) => t = *b,
                _ => return false,
            }
        }
        // a field of the struct itself is given; one under a computed part waits
        let V::Res(t0, _) = v else { return false };
        let under_a_part = matches!(&self.ev.cx.terms[*t0 as usize], Term::Field(b, _) if *b != *inst);
        under_a_part && !given.contains(&first)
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
    ) -> Result<(), Error> {
        let what = path.join(".");
        // HTML (the library's `Html`: a text of HTML, an element, a component) is given to
        // Rust as its finished text, its `html`, and a template (`f"…"`, a `Str`) as the text
        // it is: its `template` is known, and its `values` are what the text is made from
        // (section 12)
        if let V::Struct(sv) = &v {
            let field = if self.ev.is_html(&v, span) {
                Some("html")
            } else if self.ev.is_template(&v, span) {
                Some("text")
            } else {
                None
            };
            if let Some(field) = field {
                // a component still waiting for a field of its own (`UserProfile: { db: … }`,
                // its `user_id` a set): what it would show is not an output; it is used where
                // the program gives it the rest
                for f in sv.fields() {
                    if f == field {
                        continue;
                    }
                    let fv = self.ev.field_for_rust(&sv.clone(), &f, span)?;
                    if self.ev.is_computation(&fv, span) {
                        continue;
                    }
                    if matches!(fv, V::Ty(_) | V::Union(_) | V::Inter(_) | V::Cmp(..) | V::Rec(_) | V::Any | V::Num(_)) && !fv.is_value() || self.waits_on_a_part(&fv) {
                        return Err(Error::new(
                            "E-UNSUPPORTED",
                            span,
                            format!("`{what}` waits for its field `{f}`, which nothing gives it"),
                        ));
                    }
                }
                let text = self.ev.field_for_rust(&sv.clone(), field, span)?;
                return self.flatten(path, text, outs, span, depth);
            }
        }
        match &v {
            // known when compiling: still an output, whose term is the constant (the code
            // generator writes it as an associated `const`, read like the other outputs)
            V::Val(x) => {
                let t = self.ev.cx.const_term(x.clone());
                outs.push((path, t));
                Ok(())
            }
            // a known list (not one kept by a store the field names): one constant
            V::List(l)
                if l.tail.is_none()
                    && self.cur_list_set.is_none()
                    && l.items.iter().all(|x| matches!(x, V::Val(_))) =>
            {
                let vals: Vec<Value> = l
                    .items
                    .iter()
                    .map(|x| match x {
                        V::Val(v) => v.clone(),
                        _ => unreachable!(),
                    })
                    .collect();
                let t = self.ev.cx.const_term(Value::vector(vals));
                outs.push((path, t));
                Ok(())
            }
            V::Res(..) | V::Choice(..) => {
                if let V::Choice(..) = &v {
                    if has_list(&v) {
                        // a run-time choice of lists: one list store, filled in each arm
                        let t = self.list_value(&v, span)?;
                        outs.push((path, t));
                        return Ok(());
                    }
                    if has_struct(&v) {
                        // a choice of structs of named sets: the `enum` of their stores
                        let t = self.store_value(&v, span)?;
                        outs.push((path, t));
                        return Ok(());
                    }
                }
                // a choice one of whose values may be nothing (`match n { 0 => …, > 0 => …,
                // _ => never }`): the struct has a value only when the one chosen has, and
                // that test is made where Rust gives the inputs (rule 4), as for a field that
                // has a value only when a test holds (below)
                if let V::Choice(..) = &v {
                    if let (Some(c), x) = self.split_guards(&v) {
                        self.empty_tests.push((c, span, path.clone()));
                        return self.flatten(path, x, outs, span, depth);
                    }
                }
                let Some(t) = self.ev.term_of(&v) else {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        format!("not built yet: the output `{what}`"),
                    ));
                };
                outs.push((path, t));
                Ok(())
            }
            // a list written out of values that arrive while the program runs (`[n, n]`)
            // a list of structs (of named sets), or one the field says is of a set with a store
            V::List(l)
                if l.tail.is_none()
                    && (l.items.iter().any(|x| matches!(x, V::Struct(_)))
                        || self.cur_list_set.is_some()) =>
            {
                let t = self.list_value(&v, span)?;
                outs.push((path, t));
                Ok(())
            }
            V::List(l)
                if l.tail.is_none()
                    && !l.items.is_empty()
                    && l.items
                        .iter()
                        .all(|x| matches!(x, V::Val(_) | V::Res(..) | V::Choice(..))) =>
            {
                let mut es = Vec::new();
                let mut ds = Vec::new();
                for (i, x) in l.items.iter().enumerate() {
                    let Some(t) = self.ev.term_of(x) else {
                        return Err(Error::new(
                            "E-UNSUPPORTED",
                            span,
                            format!("not built yet: the output `{what}`"),
                        ));
                    };
                    ds.push(self.ev.to_desc(x));
                    es.push((Value::int(i as i64), t));
                }
                let d = Rc::new(Desc::VecT(ds, None));
                let t = self.ev.cx.term(Term::MkRecord(es), d);
                outs.push((path, t));
                Ok(())
            }
            // a whole struct known when compiling (`speed.unit`): one constant of a plain
            // struct type, not one per leaf
            V::Struct(sv) if !self.walking_into(sv) && {
                let sv = sv.clone();
                match self.plain_value(&sv, &path.join("_"), span, 0) {
                    Ok(pv @ PlainVal::Struct(_, _)) if matches!(&pv, PlainVal::Struct(_, fs) if !fs.is_empty()) => {
                        self.known_struct_outs.push((outs.len(), path.clone(), pv));
                        true
                    }
                    _ => false,
                }
            } => Ok(()),
            V::Struct(sv) if !self.walking_into(sv) => {
                let sv = sv.clone();
                let (def, def_sv) = self.def_of_made(&sv, span, true);
                // its fields in the order its definition writes them, then its own
                let mut order: Vec<String> = Vec::new();
                for src in def_sv.iter().chain(std::iter::once(&sv)) {
                    for p in &src.pieces {
                        if let Piece::Lit { lit, .. } = p {
                            for st in &lit.stmts {
                                if let ast::Left::Pattern(pt) = &st.left {
                                    for n in pt.names() {
                                        if !order.iter().any(|q| *q == n.name) {
                                            order.push(n.name.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                self.struct_tys.push((path.clone(), def, order));
                self.walking.push(sv.lit_keys());
                let r = (|| {
                    for f in sv.fields() {
                        let fv = self.ev.field_for_rust(&sv, &f, span)?;
                        if self.ev.is_computation(&fv, span) {
                            continue;
                        }
                        let mut p = path.clone();
                        p.push(f);
                        self.flatten(p, fv, outs, span, depth + 1)?;
                    }
                    Ok(())
                })();
                self.walking.pop();
                r
            }
            V::Struct(_) => Err(Error::new(
                "E-UNSUPPORTED",
                span,
                format!("not built yet: the output `{what}` holds a struct of its own definition"),
            )),
            // a field that has a value only when a test holds (section 3: then so does the
            // struct): the test is made where Rust gives the inputs (rule 4), the value is
            // the output
            V::Guarded(c, inner) => {
                self.empty_tests.push((*c, span, path.clone()));
                let inner = (**inner).clone();
                // a value known where it is one (`match t { r"…" => 1, _ => never }`): still
                // an output, so that the struct is made, with its test
                if let V::Val(x) = &inner {
                    let t = self.ev.cx.const_term(x.clone());
                    outs.push((path, t));
                    return Ok(());
                }
                self.flatten(path, inner, outs, span, depth)
            }
            V::Never => Err(Error::new(
                "E-NEVER",
                span,
                format!("the output `{what}` has no value: its set is empty"),
            )),
            _ => Err(Error::new(
                "E-UNSUPPORTED",
                span,
                format!("not built yet: the output `{what}` has no Rust form"),
            )),
        }
    }

    /// A value that may be nothing, split into the test that holds exactly when it is
    /// something (`None`: it always is) and the value where it is.
    fn split_guards(&mut self, v: &V) -> (Option<TermId>, V) {
        match v {
            V::Never => (Some(self.ev.cx.const_bool(false)), V::Never),
            V::Guarded(c, x) => match self.split_guards(x) {
                (None, x) => (Some(*c), x),
                (Some(d), x) => (Some(self.ev.cx.and_term(*c, d)), x),
            },
            V::Choice(c, a, b) => {
                let c = *c;
                let ((ca, a), (cb, b)) = (self.split_guards(a), self.split_guards(b));
                if ca.is_none() && cb.is_none() {
                    return (None, v.clone());
                }
                let yes = self.ev.cx.const_bool(true);
                let (ca, cb) = (ca.unwrap_or(yes), cb.unwrap_or(yes));
                let nc = self.ev.cx.not_term(c);
                let x = self.ev.cx.and_term(c, ca);
                let y = self.ev.cx.and_term(nc, cb);
                let test = self.ev.cx.or_term(x, y);
                let value = match (&a, &b) {
                    (V::Never, _) => b,
                    (_, V::Never) => a,
                    _ => self.ev.choice(c, a, b),
                };
                (Some(test), value)
            }
            other => (None, other.clone()),
        }
    }

    /// Whether every part of a term has a Rust form, so it can be worked out as Rust runs.
    fn runs_in_rust(&mut self, t: TermId, span: Span) -> bool {
        let mut stack = vec![t];
        let mut seen = HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            let d = self.ev.cx.term_desc[x as usize].clone();
            if !self.ev.cx.has_repr(&d, span) {
                return false;
            }
            stack.extend(self.ev.cx.terms[x as usize].children());
        }
        true
    }

    /// Whether this struct is one of a definition already being walked into (a recursion).
    fn walking_into(&self, sv: &StructV) -> bool {
        let k = sv.lit_keys();
        !k.is_empty() && self.walking.contains(&k)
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
    ) -> Result<(), Error> {
        // the fields of a struct that holds a struct of its own definition are worked out by
        // that recursion, not given
        if self.walking_into(sv) {
            return Ok(());
        }
        self.walking.push(sv.lit_keys());
        let r = self.given_paths_in(sv, base, path, out, span, depth);
        self.walking.pop();
        r
    }

    fn given_paths_in(
        &mut self,
        sv: &Rc<StructV>,
        base: TermId,
        path: Vec<String>,
        out: &mut HashMap<Vec<String>, Given>,
        span: Span,
        depth: u32,
    ) -> Result<(), Error> {
        for f in sv.fields() {
            let v = match self.ev.field_for_rust(sv, &f, span) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if self.ev.is_computation(&v, span) {
                continue;
            }
            let mut p = path.clone();
            p.push(f.clone());
            // (paths are those of the struct being run: another's of the same path is gone)
            self.sets.layouts.remove(&p);
            self.sets.multi.remove(&p);
            // (what a store made for this field is named after)
            self.cur_field = p.join("_");
            match self.classify(&v, base, &f, 0, span) {
                Class::GivenScalar(_) if list_set_of(&v).is_some() => {
                    let ls = list_set_of(&v).unwrap();
                    // the whole set too: what it says of the list beyond its members (`len`)
                    if let V::Res(_, set) = &v {
                        self.sets
                            .lists
                            .insert(p.clone(), ((**set).clone(), ls.clone()));
                    }
                    let s = self.list_store(&ls, span)?;
                    out.insert(p, Given::Store(s));
                }
                // several parts of any length: a tuple of the members and a `Vec` per repeat
                Class::GivenScalar(_) if super::listsets::parts_of(&v).is_some() => {
                    let ps = super::listsets::parts_of(&v).unwrap();
                    let mut ds = Vec::new();
                    let mut stores = Vec::new();
                    for part in &ps {
                        match part {
                            super::listsets::LPart::One(x) => {
                                ds.push(self.ev.to_desc(x));
                                stores.push(None);
                            }
                            super::listsets::LPart::Rep { group, .. } => {
                                let every = self.ev.every_list_set()?;
                                let ls = Rc::new(ListSetV {
                                    source: every,
                                    member: super::listsets::LPart::member(group),
                                    source_name: Some("List".into()),
                                });
                                let s = self.list_store(&ls, span)?;
                                ds.push(self.store_desc(s));
                                stores.push(Some(s));
                            }
                        }
                    }
                    self.sets.multi.insert(p.clone(), (ps, stores));
                    out.insert(p, Given::Scalar(Rc::new(Desc::VecT(ds, None))));
                }
                Class::GivenScalar(_) if super::listsets::layout_of(&v).is_some() => {
                    // a list made of parts (section 12): a `Vec` of the groups, or a tuple
                    // of the members around the repeat and that `Vec`
                    let l = super::listsets::layout_of(&v).unwrap();
                    let every = self.ev.every_list_set()?;
                    let ls = Rc::new(ListSetV {
                        source: every,
                        member: l.member(),
                        source_name: Some("List".into()),
                    });
                    let s = self.list_store(&ls, span)?;
                    self.sets.layouts.insert(p.clone(), (l.clone(), s));
                    if l.bare() {
                        out.insert(p, Given::Store(s));
                    } else {
                        let mut ds = Vec::new();
                        for x in &l.pre {
                            ds.push(self.ev.to_desc(x));
                        }
                        ds.push(self.store_desc(s));
                        for x in &l.suf {
                            ds.push(self.ev.to_desc(x));
                        }
                        out.insert(p, Given::Scalar(Rc::new(Desc::VecT(ds, None))));
                    }
                }
                Class::GivenScalar(t) => {
                    if let V::Res(_, set) = &v {
                        self.sets.paths.insert(p.clone(), (**set).clone());
                    }
                    // one of some sets of lists: the sets
                    if let V::Choice(..) = &v {
                        let mut sets = Vec::new();
                        Self::lists_of_choice(&v, &mut sets);
                        self.sets.paths.insert(p.clone(), V::union(sets));
                    }
                    // a tuple: each member against its own set
                    if let V::List(l) = &v {
                        let sets = l
                            .items
                            .iter()
                            .map(|x| match x {
                                V::Res(_, s) => (**s).clone(),
                                other => other.clone(),
                            })
                            .collect();
                        self.sets.paths.insert(p.clone(), super::lists::list_of(sets));
                    }
                    let d = self.ev.cx.term_desc[t as usize].clone();
                    if !self.ev.cx.has_repr(&d, span) {
                        if let Some(s) = self.choice_store(&d, &p.join("_"), span) {
                            out.insert(p, Given::Store(s));
                            continue;
                        }
                    }
                    out.insert(p, Given::Scalar(d));
                }
                Class::GivenChoice(keys) if self.store_of_keys(&keys).is_none() => {
                    if let Some(s) = self.known_choice_store(&v, &keys, &p.join("_"), span) {
                        out.insert(p, Given::Store(s));
                    } else if let Some(s) = self.anon_choice_store(&v, &p.join("_"), span)? {
                        out.insert(p, Given::Store(s));
                    }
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
        let g = match g {
            Given::Scalar(d) => Given::Scalar(self.sized_desc(&d)),
            other => other,
        };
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
    ) -> Result<TermId, Error> {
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
    ) -> Result<TermId, Error> {
        let term = self.ev.cx.terms[t as usize].clone();
        let desc = self.ev.cx.term_desc[t as usize].clone();
        if let Some(p) = self.path_of(t, sub.inst) {
            if p.is_empty() {
                return Err(Error::new(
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
                            return Err(Error::new(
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
                            StoreKind::List { .. }
                            | StoreKind::Option { .. }
                            | StoreKind::Choice { .. }
                            | StoreKind::Known { .. }
                            | StoreKind::Map { .. } => {
                                return Err(Error::new(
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
                            return Err(Error::new(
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
                    // the evaluator's set for the value may be narrower than the store's (a
                    // tuple holding a store is read part by part, as kept)
                    let holds_store = matches!(&*self.ev.cx.term_desc[cur as usize], Desc::VecT(ds, None) if ds.iter().any(|d| matches!(**d, Desc::Extern(_))))
                        || matches!(&*self.ev.cx.term_desc[cur as usize], Desc::Array(..));
                    if cur_store.is_none()
                        && !holds_store
                        && self.ev.cx.term_desc[cur as usize] != desc
                        && !matches!(*desc, Desc::Any)
                    {
                        cur = self.ev.cx.term(Term::Cast(cur), desc);
                    }
                    return Ok(cur);
                }
            }
            return Err(Error::new(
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
                // a struct of the file an exported struct reads, with a field nothing
                // decides: an input it does not list
                // a set of maps of the file (`users[who for [who, name] in …]: name; users: {}`,
                // its value a symbol of its own): the value of that name, wherever it is
                // read, so the input of that name when the struct has one
                if let Some(n) = self.ev.map_set_name(t) {
                    let path = vec![n.clone()];
                    if let Some(g) = sub.given.get(&path).cloned() {
                        return Ok(self.port(sub, &path, g));
                    }
                }
                if let Some(er) = &self.ev.export_reads {
                    // a set of maps of the file it reads: an input it does not list
                    if let Some(n) = self.ev.map_set_name(t) {
                        self.implied_pending.push(n);
                        return Err(Error::new("E-IMPLIED", span, "an input it reads, to be given to it"));
                    }
                    let through = er
                        .structs
                        .iter()
                        .find(|(_, t)| self.cur_field == *t || self.cur_field.starts_with(&format!("{t}_")))
                        .cloned();
                    if let Some((n, _)) = &through {
                        self.implied_pending.push(n.clone());
                        return Err(Error::new("E-IMPLIED", span, "an input it reads, to be given to it"));
                    }
                }
                return Err(Error::new(
                    "E-UNSUPPORTED",
                    span,
                    "not built yet: a value the evaluator leaves as a symbol (a struct that combines with itself on sets of many values, which needs template terms)",
                ));
            }
            // (which of some structs; which of some sets of lists is a test like any other)
            Term::Select(c, a, b) if !self.ev.cx.alt_descs.contains_key(c) => {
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
                // a test made of tests of which alternative one value is (`k: OnKey` after
                // other arms: "not the first, and the third"): where it holds for exactly one
                // alternative, that arm sees the value as that one, and so does the other arm
                if let Some((x, n)) = self.alt_test_subject(sub, *c) {
                    if !arms.iter().any(|(y, _)| *y == x) {
                        let truth: Option<Vec<bool>> =
                            (0..n).map(|i| self.alt_truth(*c, x, i)).collect();
                        if let Some(truth) = truth {
                            let one = |want: bool| {
                                let v: Vec<usize> = (0..n).filter(|i| truth[*i] == want).collect();
                                (v.len() == 1).then(|| v[0])
                            };
                            let nc = self.subst(sub, *c, arms, span)?;
                            let mut aa = arms.to_vec();
                            if let Some(i) = one(true) {
                                aa.push((x, i));
                            }
                            let na = self.subst(sub, *a, &aa, span)?;
                            let mut bb = arms.to_vec();
                            if let Some(i) = one(false) {
                                bb.push((x, i));
                            }
                            let nb = self.subst(sub, *b, &bb, span)?;
                            return Ok(self.ev.cx.term(Term::Select(nc, na, nb), desc));
                        }
                    }
                }
            }
            _ => {}
        }
        let kids = term.children();
        let mut nk = Vec::with_capacity(kids.len());
        for k in &kids {
            nk.push(self.subst(sub, *k, arms, span)?);
        }
        // a walk over a list kept by a store: its member is of the store's member set
        if let Term::Each(_, tpl, _) = &term {
            if let Some(elem) = nk.first().and_then(|l| self.list_elem(*l)) {
                self.fix_template(*tpl, elem, span);
            }
            // a walk that makes structs: each made in its store
            self.fix_record_template(*tpl, span);
        }
        // a rule whose members are structs (a fold over lists of a struct, OPEN_QUESTIONS
        // 144): each member made in its store, and the template's result the store's set
        if let Term::Call(tpl, _) = &term {
            self.fix_call_template(*tpl, span);
        }
        // a struct value made while running: made in the store of its definition
        if let Some(r) = self.record_into_store(t, &term, &nk) {
            return Ok(r);
        }
        let nk = self.retype_vector_kids(&term, nk);
        let nt = term.with_children(&nk);
        let nd = self.retype(&nt, desc.clone(), span);
        if nk == kids && nd == desc {
            return Ok(t);
        }
        let r = self.ev.cx.term(nt.clone(), nd.clone());
        // a read of one variant of a choice of values
        if let Term::Cast(x) = &nt {
            if let Desc::Extern(e) = &*self.ev.cx.term_desc[*x as usize].clone() {
                let variant = self.stores.iter().any(|s| {
                    s.ty == e.id
                        && matches!(&s.kind, StoreKind::Choice { values, .. }
                            if values.len() > 1 && values.iter().any(|v| v.1 == nd))
                });
                if variant {
                    self.ev.cx.variant_casts.insert(r);
                }
            }
        }
        // the names the program reads it and its known operands by go with it
        let cx = &mut self.ev.cx;
        if let Some(n) = cx.term_names.get(&t).cloned() {
            cx.term_names.entry(r).or_insert(n);
        }
        // and which set of lists a test asks for
        if let Some(d) = cx.alt_descs.get(&t).cloned() {
            cx.alt_descs.entry(r).or_insert(d);
        }
        if matches!(term, Term::Prim(..)) {
            for (i, (k, n)) in kids.iter().zip(&nk).enumerate() {
                if k != n {
                    continue;
                }
                if let Some(name) = cx.operand_names.get(&(t, i as u8)).cloned() {
                    cx.operand_names.entry((r, i as u8)).or_insert(name);
                }
            }
        }
        Ok(r)
    }

    /// `t` seen at the set `d`: a known value is written at that set (no step is left for a
    /// constant); anything else is viewed as it (`Term::Cast`).
    fn fit_term(&mut self, t: TermId, d: Rc<Desc>) -> TermId {
        match self.ev.cx.terms[t as usize].clone() {
            Term::Const(v) if !matches!(*d, Desc::Extern(_)) => self.ev.cx.term(Term::Const(v), d),
            _ => self.ev.cx.term(Term::Cast(t), d),
        }
    }

    /// The store of a struct definition, by the literals a value of it is made of.
    fn store_for_keys(&self, keys: &[usize]) -> Option<usize> {
        if let Some(s) = self.store_by_keys.get(keys) {
            return Some(*s);
        }
        self.store_by_keys
            .iter()
            .filter(|(k, _)| !k.is_empty() && k.iter().all(|x| keys.contains(x)))
            .max_by_key(|(k, _)| k.len())
            .map(|(_, s)| *s)
    }

    /// A record of a struct value (`MkRecord` of all its fields, `record_defs` naming its
    /// definition) as a value of that definition's store: only its stored fields.
    fn record_into_store(&mut self, orig: TermId, term: &Term, nk: &[TermId]) -> Option<TermId> {
        let Term::MkRecord(es) = term else {
            return None;
        };
        let keys = self.ev.record_defs.get(&orig)?.clone();
        let s = self.store_for_keys(&keys)?;
        let StoreKind::Struct { fields } = self.stores[s].kind.clone() else {
            return None;
        };
        let mut out = Vec::new();
        for f in &fields {
            let i = es
                .iter()
                .position(|(k, _)| matches!(k, Value::Kw(n) if **n == f.name))?;
            let t = nk[i];
            let t = if self.ev.cx.term_desc[t as usize] == f.desc {
                t
            } else {
                self.fit_term(t, f.desc.clone())
            };
            out.push((Value::kw(&f.name), t));
        }
        let d = self.store_desc(s);
        // (each field read from one value of the same store, field for field: that value, as
        // it is, not made again; a rule's member read whole, `now: trend[xs]`)
        let whole = |cx: &crate::Cx, t: TermId, f: &Value| match &cx.terms[t as usize] {
            Term::Field(x, g) if g == f && cx.term_desc[*x as usize] == d => Some(*x),
            _ => None,
        };
        let same: Vec<Option<TermId>> = out.iter().map(|(f, t)| whole(&self.ev.cx, *t, f)).collect();
        if let Some(Some(x)) = same.first() {
            if !out.is_empty() && same.iter().all(|y| *y == Some(*x)) {
                return Some(*x);
            }
        }
        let r = self.ev.cx.term(Term::MkRecord(out), d);
        self.ev.record_defs.insert(r, keys);
        Some(r)
    }

    /// The template of a walk whose body makes struct values: each made in its store, and the
    /// template's result the store's set.
    fn fix_record_template(&mut self, tpl: usize, span: Span) {
        let Some(body) = self.ev.cx.templates[tpl].body else {
            return;
        };
        let mut memo = HashMap::new();
        let nb = self.rerecord(body, &mut memo, span);
        if nb != body {
            self.ev.cx.templates[tpl].body = Some(nb);
            let d = self.ev.cx.term_desc[nb as usize].clone();
            self.ev.cx.templates[tpl].result = d;
        }
    }

    /// The template of a rule whose members are structs, asked by a `Call`: its members made
    /// in their store, and its result that store's set, which its own asks (`before`) are read
    /// at too (so worked out twice: the second time with the result known).
    fn fix_call_template(&mut self, tpl: usize, span: Span) {
        if matches!(*self.ev.cx.templates[tpl].result, Desc::Extern(_)) || !self.fixing_calls.insert(tpl) {
            return;
        }
        let Some(body) = self.ev.cx.templates[tpl].body else {
            return;
        };
        let mut nb = self.rerecord(body, &mut HashMap::new(), span);
        let mut d = self.ev.cx.term_desc[nb as usize].clone();
        // a set written in place (`running[xs]: { total: F64, count: Int64 }: …`): a store of
        // its own, as a struct written in braces where a value of it is kept has, named for
        // the rule (`Running`), and the members made in it as in a named set's
        if !matches!(*d, Desc::Extern(_)) && self.in_place_rule_store(tpl, span).is_some() {
            nb = self.rerecord(body, &mut HashMap::new(), span);
            d = self.ev.cx.term_desc[nb as usize].clone();
        }
        if !matches!(*d, Desc::Extern(_)) {
            return;
        }
        self.ev.cx.templates[tpl].result = d;
        let nb = self.rerecord(body, &mut HashMap::new(), span);
        self.ev.cx.templates[tpl].body = Some(nb);
        // (a member known when compiling, the one at `[]`, is written where it is read: it is
        // no value from around the rule)
        fn known(cx: &crate::Cx, t: TermId) -> bool {
            match &cx.terms[t as usize] {
                Term::Const(_) => true,
                Term::MkRecord(es) => es.iter().all(|(_, x)| known(cx, *x)),
                Term::Cast(x) => known(cx, *x),
                _ => false,
            }
        }
        let captured = self.ev.cx.captured(tpl, nb).into_iter().filter(|c| !known(&self.ev.cx, *c)).collect();
        self.ev.cx.templates[tpl].captured = captured;
    }

    /// The store of the set a rule over lists says its members are in, when that set is a
    /// struct written in braces (`{ total: F64, count: Int64 }`): `braces_store`, named for
    /// the rule as a struct in braces is named for the field it is in. `None` when the rule
    /// says a named set (it has its definition's store) or one with no Rust form.
    fn in_place_rule_store(&mut self, tpl: usize, span: Span) -> Option<usize> {
        let (rule, _, _) = self.ev.rule_tpls.iter().find(|(_, _, t)| *t == tpl)?.clone();
        let V::Struct(sv) = self.ev.rule_sets_said.get(&(Rc::as_ptr(&rule) as usize))?.clone() else {
            return None;
        };
        let name = self.ev.rule_calls.get(&tpl)?.0.clone();
        let place = std::mem::replace(&mut self.cur_field, name);
        let s = self.braces_store(&sv, span);
        self.cur_field = place;
        s
    }

    fn rerecord(&mut self, t: TermId, memo: &mut HashMap<TermId, TermId>, span: Span) -> TermId {
        if let Some(r) = memo.get(&t) {
            return *r;
        }
        let term = self.ev.cx.terms[t as usize].clone();
        let desc = self.ev.cx.term_desc[t as usize].clone();
        let kids = term.children();
        let nk: Vec<TermId> = kids.iter().map(|c| self.rerecord(*c, memo, span)).collect();
        let r = if let Some(r) = self.record_into_store(t, &term, &nk) {
            r
        } else {
            let nk = self.retype_vector_kids(&term, nk);
            let nt = term.with_children(&nk);
            let nd = self.retype(&nt, desc.clone(), span);
            if nk == kids && nd == desc {
                t
            } else {
                self.ev.cx.term(nt, nd)
            }
        };
        // (the name the program reads it by goes with it, and the set of lists a test asks for)
        if r != t {
            if let Some(n) = self.ev.cx.term_names.get(&t).cloned() {
                self.ev.cx.term_names.entry(r).or_insert(n);
            }
            if let Some(d) = self.ev.cx.alt_descs.get(&t).cloned() {
                self.ev.cx.alt_descs.entry(r).or_insert(d);
            }
        }
        memo.insert(t, r);
        r
    }

    /// The set of the members of a list made while running, from what is pushed onto it: a
    /// struct's store, or the `enum` store of a choice of them (`Node: Open | Text | Close`).
    fn member_store_of(&self, a: &Rc<Desc>, b: &Rc<Desc>) -> Option<Rc<Desc>> {
        let id = |d: &Rc<Desc>| match &**d {
            Desc::Extern(e) => self.stores.iter().position(|s| s.ty == e.id),
            _ => None,
        };
        let (x, y) = (id(a)?, id(b)?);
        if x == y {
            return Some(a.clone());
        }
        // the enum that has both (as alternatives, or as itself)
        let alts_of = |s: usize| -> Vec<usize> {
            match &self.stores[s].kind {
                StoreKind::Enum { alts } => alts.iter().map(|a| a.2).collect(),
                _ => vec![s],
            }
        };
        let need: Vec<usize> = alts_of(x).into_iter().chain(alts_of(y)).collect();
        let e = self.stores.iter().position(|s| matches!(&s.kind, StoreKind::Enum { alts } if need.iter().all(|n| alts.iter().any(|a| a.2 == *n))))?;
        Some(self.store_desc(e))
    }

    /// `Push(list, member)` onto a list whose members are structs kept by stores: the list's
    /// members are of the member's store (or the choice of them); the empty list it starts
    /// from is of that set too.
    fn retype_vector_kids(&mut self, term: &Term, nk: Vec<TermId>) -> Vec<TermId> {
        let Term::Prim(crate::cx::Op::Push, _) = term else {
            return nk;
        };
        let ed = self.ev.cx.term_desc[nk[1] as usize].clone();
        if !matches!(*ed, Desc::Extern(_)) {
            return nk;
        }
        let ld = self.ev.cx.term_desc[nk[0] as usize].clone();
        let le = match &*ld {
            Desc::VecT(_, Some(e)) => e.clone(),
            _ => return nk,
        };
        let me = if matches!(*le, Desc::Extern(_)) {
            self.member_store_of(&le, &ed).unwrap_or(ed.clone())
        } else {
            ed.clone()
        };
        let vd = Rc::new(Desc::VecT(vec![], Some(me)));
        let mut nk = nk;
        if let Term::Const(v) = self.ev.cx.terms[nk[0] as usize].clone() {
            nk[0] = self.ev.cx.term(Term::Const(v), vd);
        } else if ld != vd {
            nk[0] = self.ev.cx.term(Term::Cast(nk[0]), vd);
        }
        nk
    }

    /// The template of a walk, with its member (its last parameter) of the set `elem`, and the
    /// reads of fields of that member of the sets its store keeps them in.
    fn fix_template(&mut self, tpl: usize, elem: Rc<Desc>, span: Span) {
        let n = self.ev.cx.templates[tpl].params.len();
        if n == 0 || self.ev.cx.templates[tpl].params[n - 1] == elem {
            return;
        }
        if self
            .ev
            .cx
            .repr_of(&self.ev.cx.templates[tpl].params[n - 1].clone(), span)
            .is_ok()
        {
            return;
        }
        self.ev.cx.templates[tpl].params[n - 1] = elem.clone();
        let Some(body) = self.ev.cx.templates[tpl].body else {
            return;
        };
        let mut memo = HashMap::new();
        let nb = self.retemplate(body, tpl, n - 1, &elem, &mut memo, span);
        self.ev.cx.templates[tpl].body = Some(nb);
        // what each member gives, kept by the store its body's value is now kept by
        let res = self.ev.cx.templates[tpl].result.clone();
        let bd = self.ev.cx.term_desc[nb as usize].clone();
        if !self.ev.cx.has_repr(&res, span) && matches!(*bd, Desc::Extern(_)) {
            self.ev.cx.templates[tpl].result = bd;
        }
    }

    fn retemplate(
        &mut self,
        t: TermId,
        tpl: usize,
        k: usize,
        elem: &Rc<Desc>,
        memo: &mut HashMap<TermId, TermId>,
        span: Span,
    ) -> TermId {
        if let Some(r) = memo.get(&t) {
            return *r;
        }
        let term = self.ev.cx.terms[t as usize].clone();
        let desc = self.ev.cx.term_desc[t as usize].clone();
        let r = match &term {
            Term::Param(a, b) if *a == tpl && *b == k => {
                self.ev.cx.term(term.clone(), elem.clone())
            }
            _ => {
                let kids = term.children();
                let nk: Vec<TermId> = kids
                    .iter()
                    .map(|c| self.retemplate(*c, tpl, k, elem, memo, span))
                    .collect();
                let nt = term.with_children(&nk);
                // a field of a member kept by a struct's store: the set the store keeps it in
                let mut nd = match &nt {
                    Term::Field(x, Value::Kw(f)) => {
                        let xd = self.ev.cx.term_desc[*x as usize].clone();
                        let fd = self.stores.iter().find_map(|s| match (&s.kind, &*xd) {
                            (StoreKind::Struct { fields }, Desc::Extern(e)) if e.id == s.ty => {
                                fields
                                    .iter()
                                    .find(|g| g.name == **f)
                                    .map(|g| g.desc.clone())
                            }
                            _ => None,
                        });
                        fd.unwrap_or(desc.clone())
                    }
                    _ => desc.clone(),
                };
                nd = self.retype(&nt, nd, span);
                if nk == kids && nd == desc {
                    t
                } else {
                    self.ev.cx.term(nt, nd)
                }
            }
        };
        // (the name the program reads it by goes with it, and the set of lists a test asks for)
        if r != t {
            if let Some(n) = self.ev.cx.term_names.get(&t).cloned() {
                self.ev.cx.term_names.entry(r).or_insert(n);
            }
            if let Some(d) = self.ev.cx.alt_descs.get(&t).cloned() {
                self.ev.cx.alt_descs.entry(r).or_insert(d);
            }
        }
        memo.insert(t, r);
        r
    }

    /// The members' set of a term kept by a list store.
    fn list_elem(&self, t: TermId) -> Option<Rc<Desc>> {
        // the members a filter keeps are those of the list it walks
        if let Term::Each(crate::cx::EachKind::Filter, _, a) = &self.ev.cx.terms[t as usize] {
            return a.first().and_then(|l| self.list_elem(*l));
        }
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
    fn retype(&mut self, t: &Term, desc: Rc<Desc>, span: Span) -> Rc<Desc> {
        // a list whose members differ only in known values (`[="a", Str] | [="b", Str]`): its
        // members are kept as their sets (a text, a text)
        let desc = if !self.ev.cx.has_repr(&desc, span) {
            let w = widen_desc(&desc);
            if self.ev.cx.has_repr(&w, span) {
                w
            } else {
                desc
            }
        } else {
            desc
        };
        // one variant of a choice of values (a list of one of some sets of lists): kept as
        // that variant keeps it
        if let Term::Cast(x) = t {
            if let Some(v) = self.variant_desc(*x, &desc, span) {
                return v;
            }
        }
        // a value or one of some tags is kept by a store of its own
        if !matches!(t, Term::Const(_)) && !self.ev.cx.has_repr(&desc, span) {
            let hint = self.cur_field.clone();
            if let Some(s) = self.choice_store(&desc, &hint, span) {
                return self.store_desc(s);
            }
            // a list of members that are a choice of values (`[Int32 | Str; _]`): a list of
            // that choice's store
            if let Desc::VecT(ps, Some(e)) = &*desc {
                if ps.is_empty() && !self.ev.cx.has_repr(e, span) {
                    let e = widen_desc(e);
                    if let Some(s) = self.choice_store(&e, &format!("{hint}_item"), span) {
                        return Rc::new(Desc::VecT(vec![], Some(self.store_desc(s))));
                    }
                }
            }
        }
        match t {
            // a filter of a list kept by a store: a list of the store's members
            Term::Each(crate::cx::EachKind::Filter, _, a) if self.list_elem(a[0]).is_some() => {
                let e = self.list_elem(a[0]).unwrap();
                Rc::new(Desc::VecT(vec![], Some(e)))
            }
            // the length of a list Rust keeps (a `Vec`, or a list kept by a store): a `usize`
            Term::Prim(crate::cx::Op::Len, a)
                if self.list_elem(a[0]).is_some()
                    || matches!(&*self.ev.cx.term_desc[a[0] as usize], Desc::VecT(_, Some(_))) =>
            {
                crate::value::range(
                    Some(crate::value::rat(0)),
                    Some(crate::value::pow2(63) - crate::value::rat(1)),
                    true,
                )
            }
            // a member of a tuple kept as given (a list made of parts): its own type
            Term::Field(x, Value::Num(n))
                if matches!(&*self.ev.cx.term_desc[*x as usize], Desc::VecT(_, None)) =>
            {
                let xd = self.ev.cx.term_desc[*x as usize].clone();
                let Desc::VecT(ds, None) = &*xd else { unreachable!() };
                let i: usize = n.to_integer().try_into().unwrap_or(usize::MAX);
                ds.get(i).cloned().unwrap_or(desc)
            }
            Term::Field(x, Value::Num(_)) => self.list_elem(*x).unwrap_or(desc),
            // the library's text-to-number: a value or `NotANumber` for the program, an
            // `Option` from Rust
            Term::Extern(i, _) if self.ev.cx.extern_fns[*i].edge.is_some() => desc,
            Term::Extern(i, _) => self.ev.cx.extern_fns[*i].result.clone(),
            // a rule's member kept by a store (`fix_call_template`): of the store's set
            Term::Call(tpl, _) if matches!(*self.ev.cx.templates[*tpl].result, Desc::Extern(_)) => self.ev.cx.templates[*tpl].result.clone(),
            Term::Each(crate::cx::EachKind::Map, tpl, _) => {
                let r = self.ev.cx.templates[*tpl].result.clone();
                if matches!(*r, Desc::Extern(_)) {
                    Rc::new(Desc::VecT(vec![], Some(r)))
                } else {
                    desc
                }
            }
            Term::Prim(crate::cx::Op::Push, a) => {
                let ld = self.ev.cx.term_desc[a[0] as usize].clone();
                if matches!(&*ld, Desc::VecT(_, Some(e)) if matches!(**e, Desc::Extern(_))) {
                    ld
                } else {
                    desc
                }
            }
            Term::Select(_, a, b) => {
                let (x, y) = (
                    self.ev.cx.term_desc[*a as usize].clone(),
                    self.ev.cx.term_desc[*b as usize].clone(),
                );
                if matches!(*x, Desc::Extern(_)) && matches!(*y, Desc::Extern(_)) {
                    self.member_store_of(&x, &y).unwrap_or(desc)
                } else {
                    desc
                }
            }
            _ => desc,
        }
    }

    /// The store of a set that is a value or one of some tags (`Int32 | None`, `Fast | Slow`),
    /// or a choice of values of different Rust types (`Int32 | Str`, `Int32 | Str | None`):
    /// `Option<T>` for `T | None`, else an `enum`. The values whose Rust types join into one
    /// are one variant, `Value(T)` when there is one such kind of value; several kinds are a
    /// variant each, named for its type (`Int32(i32)`, `Str(String)`); each tag is a variant
    /// of its own. Named after the program's name for the set when it has one (`Mode`), else
    /// after where it is (`{runner}{field}`).
    fn choice_store(&mut self, d: &Rc<Desc>, hint: &str, span: Span) -> Option<usize> {
        let (values, tags, key) = self.choice_form(d, span)?;
        if let Some(s) = self.choice_stores.get(&key) {
            return Some(*s);
        }
        let s = if tags.len() == 1 && tags[0].name == "None" && values.len() == 1 {
            let inner = values[0].1.clone();
            let it = scalar_tokens(&mut self.ev.cx, &inner, span).or_else(|| match &*inner {
                Desc::Str => "::std::string::String".parse().ok(),
                _ => None,
            })?;
            let tokens: TokenStream = format!("::core::option::Option<{it}>").parse().ok()?;
            self.new_store(
                "Option".into(),
                span,
                StoreKind::Option { inner },
                Some(tokens),
            )
        } else {
            // the program's name for this set (or for a set of the same Rust form), if it
            // has one
            let mut name = format!("{}{}", upper_camel(&self.runner), upper_camel(hint));
            let mut nspan = span;
            for i in 0..self.ev.n_user {
                let xs = match &*self.ev.defs[i].state.borrow() {
                    super::eval::DefState::Done(V::Union(xs)) => xs.clone(),
                    _ => continue,
                };
                let ids: Vec<usize> = xs
                    .iter()
                    .filter_map(|x| match x {
                        V::Val(Value::Tag(k, None)) => Some(k.id),
                        _ => None,
                    })
                    .collect();
                let same = if values.is_empty() {
                    ids.len() == xs.len()
                        && ids.len() == tags.len()
                        && tags.iter().all(|t| ids.contains(&t.id))
                } else {
                    // a choice of values: the definition's set has this Rust form
                    let dd = self.ev.to_desc(&V::Union(xs.clone()));
                    values.len() > 1
                        && self.choice_form(&dd, span).is_some_and(|f| f.2 == key)
                };
                if same {
                    name = upper_camel(&self.ev.defs[i].name);
                    nspan = self.def_span(i);
                }
            }
            let auto = name == format!("{}{}", upper_camel(&self.runner), upper_camel(hint))
                && !(0..self.ev.n_user).any(|i| upper_camel(&self.ev.defs[i].name) == name);
            if self.stores.iter().any(|x| x.name == name) && !self.choice_stores.contains_key(&key)
            {
                name = format!("{name}{}", self.stores.len());
            }
            let tags = tags.iter().map(|t| (t.rust_name(), t.id)).collect();
            let s = self.new_store(name, nspan, StoreKind::Choice { values, tags }, None);
            self.stores[s].auto = auto;
            s
        };
        self.choice_stores.insert(key, s);
        Some(s)
    }

    /// The Rust form of a set that is a choice of values or tags: each kind of value's
    /// variant (its name and the type it keeps), the tags, and a key that is the same for
    /// every set of this form.
    #[allow(clippy::type_complexity)]
    fn choice_form(
        &mut self,
        d: &Rc<Desc>,
        span: Span,
    ) -> Option<(Vec<(String, Rc<Desc>)>, Vec<Rc<crate::value::TagDef>>, String)> {
        let members: Vec<Rc<Desc>> = match &**d {
            Desc::Union(ms) => ms.clone(),
            _ => return None,
        };
        let mut values = Vec::new();
        let mut tags: Vec<Rc<crate::value::TagDef>> = Vec::new();
        for m in members {
            match &*m {
                Desc::Tag(k, None) if k.id > 1 => tags.push(k.clone()),
                Desc::Single(Value::Tag(k, None)) if k.id > 1 => tags.push(k.clone()),
                _ => values.push(m),
            }
        }
        // the values, in groups whose Rust types join into one (`Int8 | Int32` is an `i32`)
        let mut groups: Vec<Rc<Desc>> = Vec::new();
        for v in values {
            let joined = groups.iter().position(|g| {
                let u = crate::value::union_of(vec![g.clone(), v.clone()]);
                self.ev.cx.has_repr(&u, span)
            });
            match joined {
                Some(i) => groups[i] = crate::value::union_of(vec![groups[i].clone(), v]),
                None => groups.push(v),
            }
        }
        if tags.is_empty() && groups.len() < 2 {
            return None;
        }
        // in one order, whatever order the set was written in: numbers, Bools, texts, lists,
        // then values of stores
        fn rank(d: &Desc) -> usize {
            match (d, crate::types::tag_set(d)) {
                // a list by its members
                (Desc::VecT(ps, Some(e)), _) if ps.is_empty() => 10 + rank(e),
                (_, Some(ks)) if ks.contains(&TagKey::Rational) => 0,
                (_, Some(ks)) if ks.contains(&TagKey::F64) || ks.contains(&TagKey::F32) => 1,
                (_, Some(ks)) if ks.contains(&TagKey::Str) => 3,
                (_, Some(ks)) if ks.contains(&TagKey::Map) => 20,
                (_, Some(ks)) if ks.iter().any(|k| matches!(k, TagKey::User(_))) => 2,
                _ => 30,
            }
        }
        groups.sort_by_key(|g| rank(g));
        let mut kept = Vec::new();
        let several = groups.len() > 1;
        for g in groups {
            self.ev.cx.repr_of(&g, span).ok()?;
            // a list of any length among several kinds of value (`[Int32; _] | [Str; _]`):
            // kept by `List`'s store, as a list given alone is
            let g = match &*g {
                Desc::VecT(ps, Some(e)) if ps.is_empty() && several => {
                    match self.default_list_store(self.sized_desc(&widen_desc(e)), span) {
                        Some(s) => self.store_desc(s),
                        None => g,
                    }
                }
                _ => g,
            };
            kept.push(self.map_store_desc(&g, span).unwrap_or(g));
        }
        // each value's variant: `Value` when there is one kind of value, else named for it
        let values: Vec<(String, Rc<Desc>)> = if kept.len() == 1 {
            vec![("Value".to_string(), kept[0].clone())]
        } else {
            let mut named: Vec<(String, Rc<Desc>)> = Vec::new();
            for g in kept {
                let r = self.ev.cx.repr_of(&g, span).ok()?;
                let mut n = self.variant_name(&r);
                if named.iter().any(|x| x.0 == n) || tags.iter().any(|t| t.name == n) {
                    n = format!("{n}{}", named.len());
                }
                named.push((n, g));
            }
            named
        };
        // one store for each Rust form: the same variants holding the same Rust types
        let mut forms: Vec<(String, crate::graph::Repr)> = Vec::new();
        for (n, v) in &values {
            let r = self.ev.cx.repr_of(v, span).ok()?;
            // two kinds of value Rust keeps alike (`[Int32: > 0; _] | [Int32: < 0; _]`):
            // which one a value is would have to be kept beside it; no Rust form yet
            if forms.iter().any(|f| f.1 == r) {
                return None;
            }
            forms.push((n.clone(), r));
        }
        let key = format!(
            "{forms:?} {:?}",
            tags.iter().map(|t| t.id).collect::<Vec<_>>()
        );
        Some((values, tags, key))
    }

    /// For `x` kept by a choice of values, seen as one kind of value `d` (a list of numbers):
    /// the variant's own type for it (the list store that variant holds).
    fn variant_desc(&mut self, x: TermId, d: &Rc<Desc>, span: Span) -> Option<Rc<Desc>> {
        let Desc::Extern(e) = &*self.ev.cx.term_desc[x as usize].clone() else {
            return None;
        };
        let StoreKind::Choice { values, .. } = &self.stores.iter().find(|s| s.ty == e.id)?.kind
        else {
            return None;
        };
        self.list_variant(&values.clone(), d, span)
    }

    /// Of a choice of values, the variant that keeps lists of the type `d` (`[Int32; _]`):
    /// its list store's type.
    fn list_variant(
        &mut self,
        values: &[(String, Rc<Desc>)],
        d: &Rc<Desc>,
        span: Span,
    ) -> Option<Rc<Desc>> {
        let Desc::VecT(ps, Some(m)) = &**d else {
            return None;
        };
        if !ps.is_empty() {
            return None;
        }
        let mr = self.ev.cx.repr_of(&self.sized_desc(&widen_desc(m)), span).ok()?;
        for (_, v) in values.iter().cloned() {
            let Desc::Extern(ve) = &*v else { continue };
            let found = self.stores.iter().any(|s| {
                s.ty == ve.id
                    && matches!(&s.kind, StoreKind::List { elem }
                        if self.ev.cx.repr_memo.get(elem) == Some(&mr))
            });
            if found {
                return Some(v);
            }
        }
        None
    }

    /// The name of a variant that holds values of this Rust type: the program's name for the
    /// type (`Int32`, `F64`, `Str`, `Bool`, a struct's name), a list's for its members.
    fn variant_name(&self, r: &crate::graph::Repr) -> String {
        use crate::graph::Repr;
        match r {
            Repr::Int(t) => t.sized_name().to_string(),
            Repr::Ratio(_) | Repr::BigRatio => "Rational".into(),
            Repr::F64 => "F64".into(),
            Repr::F32 => "F32".into(),
            Repr::Bool => "Bool".into(),
            Repr::Str => "Str".into(),
            Repr::Unit(k) => self.ev.cx.tags[*k].name.clone(),
            Repr::Vector(e) | Repr::Array(e, _) => self.variant_name(e),
            // the list of no members (`[]`, Rust's `()`): there is nothing to name it for
            Repr::Tuple(rs) if rs.is_empty() => "Empty".into(),
            Repr::Tuple(rs) => rs.iter().map(|x| self.variant_name(x)).collect(),
            Repr::Map(..) | Repr::HashMap(..) => "Map".into(),
            Repr::Extern(id) => match self.stores.iter().find(|s| s.ty == *id) {
                Some(StoreDef {
                    kind: StoreKind::List { elem },
                    ..
                }) => match self.ev.cx.repr_memo.get(elem) {
                    Some(er) => self.variant_name(&er.clone()),
                    None => "List".into(),
                },
                Some(s) => s.name.to_string(),
                None => upper_camel(&self.ev.cx.extern_tys[*id].name),
            },
        }
    }

    /// The store of a given field that is a choice of structs not each a named definition:
    /// a store for each alternative (`{Runner}{Field}{i}`) and the `enum` of them
    /// (`{Runner}{Field}`), alternatives named `V0`, `V1`, … unless a definition names them.
    fn anon_choice_store(&mut self, v: &V, hint: &str, span: Span) -> Result<Option<usize>, Error> {
        let mut leaves = Vec::new();
        fn walk(v: &V, out: &mut Vec<Rc<StructV>>) {
            match v {
                V::Choice(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                V::Struct(s) => out.push(s.clone()),
                _ => {}
            }
        }
        walk(v, &mut leaves);
        if leaves.is_empty() {
            return Ok(None);
        }
        let base = format!("{}{}", upper_camel(&self.runner), upper_camel(hint));
        let mut alts = Vec::new();
        for (j, l) in leaves.iter().enumerate() {
            let s = match self.store_by_keys.get(&l.lit_keys()) {
                Some(s) => *s,
                None => {
                    let a = self.analyse(l, span)?;
                    let mut fields = Vec::new();
                    for (f, g) in &a.given {
                        match g {
                            GivenField::Scalar(d) if self.ev.cx.has_repr(d, span) => {
                                fields.push(StoredField {
                                    name: f.clone(),
                                    span: field_span(l, f).unwrap_or(span),
                                    desc: d.clone(),
                                    store: None,
                                })
                            }
                            _ => return Ok(None),
                        }
                    }
                    let s = self.new_store(
                        format!("{base}{j}"),
                        span,
                        StoreKind::Struct { fields },
                        None,
                    );
                    self.store_by_keys.insert(l.lit_keys(), s);
                    s
                }
            };
            alts.push((format!("V{j}"), span, s));
        }
        let e = self.new_store(base, span, StoreKind::Enum { alts }, None);
        Ok(Some(e))
    }

    /// Whether every field of a struct (but its operator fields) is known.
    fn known_struct_value(&mut self, sv: &Rc<StructV>, span: Span, depth: u32) -> bool {
        // a struct that holds one of its own definition is not one known value
        if self.walking_into(sv) {
            return false;
        }
        self.walking.push(sv.lit_keys());
        let mut known = true;
        for f in sv.fields() {
            if self.ev.field_is_computation(sv, &f, span) {
                continue;
            }
            match self.ev.field_for_rust(sv, &f, span) {
                Ok(V::Val(_)) => {}
                Ok(V::Struct(s2)) if self.known_struct_value(&s2, span, depth + 1) => {}
                _ => {
                    known = false;
                    break;
                }
            }
        }
        self.walking.pop();
        known
    }

    /// The store of a given field that is one of some known structs: which one it is.
    fn known_choice_store(
        &mut self,
        v: &V,
        keys: &[usize],
        hint: &str,
        span: Span,
    ) -> Option<usize> {
        let mut leaves = Vec::new();
        fn walk(v: &V, out: &mut Vec<Rc<StructV>>) {
            match v {
                V::Choice(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                V::Struct(s) => out.push(s.clone()),
                _ => {}
            }
        }
        walk(v, &mut leaves);
        let mut alts = Vec::new();
        for (j, l) in leaves.iter().enumerate() {
            if !self.known_struct_value(l, span, 0) {
                return None;
            }
            let lk = l.lit_keys();
            let d = (0..self.ev.n_user).find(|i| matches!(&*self.ev.defs[*i].state.borrow(), super::eval::DefState::Done(V::Struct(s)) if s.lit_keys() == lk));
            alts.push(match d {
                Some(i) => (upper_camel(&self.ev.defs[i].name), self.def_span(i)),
                None => (format!("V{j}"), span),
            });
        }
        let key = format!("known {keys:?}");
        if let Some(s) = self.choice_stores.get(&key) {
            return Some(*s);
        }
        let mut name = format!("{}{}", upper_camel(&self.runner), upper_camel(hint));
        let mut nspan = span;
        for i in 0..self.ev.n_user {
            if let super::eval::DefState::Done(V::Union(xs)) = &*self.ev.defs[i].state.borrow() {
                let mut ks: Vec<usize> = xs
                    .iter()
                    .flat_map(|x| match x {
                        V::Struct(s) => s.lit_keys(),
                        _ => vec![],
                    })
                    .collect();
                ks.sort();
                ks.dedup();
                if ks == keys {
                    name = upper_camel(&self.ev.defs[i].name);
                    nspan = self.def_span(i);
                }
            }
        }
        let s = self.new_store(name, nspan, StoreKind::Known { alts }, None);
        self.choice_stores.insert(key, s);
        Some(s)
    }

    /// How a list keeps its members: a number or Bool as itself, a text as a `String`, a struct
    /// or choice of a named set by its store, a Rust type with no definition as that type.
    fn member_store(&mut self, m: &V, span: Span) -> Option<(Rc<Desc>, TokenStream)> {
        let m = match m {
            V::Res(_, s) => (**s).clone(),
            other => other.clone(),
        };
        let keys = match &m {
            V::Struct(sv) => Some(sv.lit_keys()),
            V::Union(xs) if xs.iter().all(|x| matches!(x, V::Struct(_))) => {
                let mut ks: Vec<usize> = xs
                    .iter()
                    .flat_map(|x| {
                        if let V::Struct(s) = x {
                            s.lit_keys()
                        } else {
                            vec![]
                        }
                    })
                    .collect();
                ks.sort();
                ks.dedup();
                Some(ks)
            }
            _ => None,
        };
        if let Some(keys) = keys {
            // a struct written in braces (not a named definition): a store of its own
            let s = match (self.store_of_keys(&keys), &m) {
                (Some(s), _) => s,
                (None, V::Struct(sv)) => {
                    let sv = sv.clone();
                    self.braces_store(&sv, span)?
                }
                (None, _) => return None,
            };
            let d = self.store_desc(s);
            let t = self.ev.cx.extern_tys[self.stores[s].ty].tokens.clone();
            return Some((d, t));
        }
        // a list of fixed length (`[Str, Int32]`, a pair): a Rust tuple
        if let V::List(l) = &m {
            if l.tail.is_none() && !l.items.is_empty() {
                let mut ds = Vec::new();
                let mut ts = Vec::new();
                for x in l.items.clone() {
                    let (d, t) = self.member_store(&x, span)?;
                    if matches!(*d, Desc::Extern(_)) {
                        return None;
                    }
                    ds.push(d);
                    ts.push(t.to_string());
                }
                let tokens: TokenStream = format!("({},)", ts.join(", ")).parse().ok()?;
                return Some((Rc::new(Desc::VecT(ds, None)), tokens));
            }
        }
        let d = widen_desc(&self.ev.to_desc(&m));
        if let Desc::Extern(e) = &*d {
            return Some((d.clone(), e.tokens.clone()));
        }
        // a choice of values of different Rust types (`[Int32 | Str; _]`): each member an
        // `enum` of them
        if !self.ev.cx.has_repr(&d, span) {
            let hint = format!("{}_item", self.cur_field);
            let s = self.choice_store(&d, &hint, span)?;
            let t = self.ev.cx.extern_tys[self.stores[s].ty].tokens.clone();
            return Some((self.store_desc(s), t));
        }
        if matches!(*d, Desc::Str) {
            return Some((d, "::std::string::String".parse().ok()?));
        }
        let d = self.sized_desc(&d);
        let t = scalar_tokens(&mut self.ev.cx, &d, span)?;
        Some((d, t))
    }

    /// Whether the term `t` reads the value `of` (a symbol), anywhere inside it.
    fn reads_term(&self, t: TermId, of: TermId) -> bool {
        let mut stack = vec![t];
        let mut seen = HashSet::new();
        while let Some(x) = stack.pop() {
            if x == of {
                return true;
            }
            if seen.insert(x) {
                stack.extend(self.ev.cx.terms[x as usize].children());
            }
        }
        false
    }

    /// The store of a struct written in braces where a value of it is kept (a member of a
    /// list, `[{ user: Int32, text: Str }; _]`): its given fields, as a named definition's
    /// store has, named for the field it is in, made singular (`comments` → `Comment`,
    /// OPEN_QUESTIONS "Names of structs written in braces"). Two with the same fields of the
    /// same Rust types are one store (what narrows each is tested where it is given, not
    /// kept in the type); another of that name with other fields is named with the struct
    /// it is in too (`ThreadComment`). `None` when a field has no Rust form, or the struct
    /// works fields out (it is not only data).
    fn braces_store(&mut self, sv: &Rc<StructV>, span: Span) -> Option<usize> {
        let keys = sv.lit_keys();
        if let Some(s) = self.store_by_keys.get(&keys) {
            return Some(*s);
        }
        // (a field `in` a list that arrives is seen as a member of the list's members: the
        // test that it is in the list is the struct's condition, `member_conditions`)
        let was = std::mem::replace(&mut self.ev.listed_tested, true);
        let a = self.analyse(sv, span);
        self.ev.listed_tested = was;
        let a = a.ok()?;
        // a field that is a value from outside the member (`user: author`) is given by Rust
        // with the member too, and tested against that value where the list is given; one
        // worked out from the member's own fields makes it more than data
        let mut outside = Vec::new();
        for (f, v) in &a.computed {
            match v {
                V::Res(t, _) if !self.reads_term(*t, a.inst) => outside.push((f.clone(), self.ev.cx.term_desc[*t as usize].clone())),
                _ => return None,
            }
        }
        if a.given.is_empty() && outside.is_empty() {
            return None;
        }
        let place = self.cur_field.clone();
        let mut fields = Vec::new();
        for (f, d) in outside {
            let fspan = field_span(sv, &f).unwrap_or(span);
            if !self.ev.cx.has_repr(&d, fspan) {
                return None;
            }
            fields.push(StoredField { name: f, span: fspan, desc: d, store: None });
        }
        for (f, g) in &a.given {
            let fspan = field_span(sv, f).unwrap_or(span);
            match g {
                GivenField::Scalar(_) if a.given_vals.get(f).and_then(list_set_of).is_some() => {
                    let ls = a.given_vals.get(f).and_then(list_set_of).unwrap();
                    self.cur_field = format!("{place}_{f}");
                    let st = self.list_store(&ls, fspan).ok();
                    self.cur_field = place.clone();
                    let st = st?;
                    fields.push(StoredField { name: f.clone(), span: fspan, desc: self.store_desc(st), store: Some(st) });
                }
                GivenField::Scalar(d) if self.ev.cx.has_repr(d, fspan) => fields.push(StoredField {
                    name: f.clone(),
                    span: fspan,
                    desc: d.clone(),
                    store: None,
                }),
                GivenField::Struct(keys) | GivenField::Choice(keys) => {
                    // (a struct in braces inside one: not yet)
                    let st = self.store_of_keys(keys)?;
                    fields.push(StoredField { name: f.clone(), span: fspan, desc: self.store_desc(st), store: Some(st) });
                }
                _ => return None,
            }
        }
        let name = upper_camel(&singular(place.rsplit('_').next().unwrap_or(&place)));
        // (the same Rust type: what narrows a field is tested where it is given)
        let same = |me: &mut Self, x: &StoredField, y: &StoredField| {
            x.name == y.name
                && x.store == y.store
                && match (me.ev.cx.repr_of(&x.desc, span), me.ev.cx.repr_of(&y.desc, span)) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => x.desc == y.desc,
                }
        };
        let mut name = name;
        if let Some(i) = self.stores.iter().position(|st| st.name == name) {
            let theirs = match &self.stores[i].kind {
                StoreKind::Struct { fields } if self.stores[i].ext.is_none() => Some(fields.clone()),
                _ => None,
            };
            let mut fields_sorted = fields.clone();
            fields_sorted.sort_by(|a, b| a.name.cmp(&b.name));
            let alike = match theirs {
                Some(mut theirs) if theirs.len() == fields.len() => {
                    theirs.sort_by(|a, b| a.name.cmp(&b.name));
                    theirs.iter().zip(&fields_sorted).all(|(x, y)| same(self, x, y))
                }
                _ => false,
            };
            if alike {
                self.store_by_keys.insert(keys, i);
                return Some(i);
            }
            name = format!("{}{name}", upper_camel(&self.runner));
        }
        if self.stores.iter().any(|st| st.name == name) {
            return None;
        }
        let s = self.new_store(name, span, StoreKind::Struct { fields }, None);
        self.store_by_keys.insert(keys, s);
        Some(s)
    }

    /// A value of a struct, or a run-time choice of structs, as a term kept by the stores of
    /// their sets: each struct made from its stored fields (`Term::MkRecord`), the choice a
    /// `Select` whose value is the `enum` of the alternatives' stores.
    fn store_value(&mut self, v: &V, span: Span) -> Result<TermId, Error> {
        fn leaves(v: &V, out: &mut Vec<V>) {
            match v {
                V::Choice(_, a, b) => {
                    leaves(a, out);
                    leaves(b, out);
                }
                other => out.push(other.clone()),
            }
        }
        let mut ls = Vec::new();
        leaves(v, &mut ls);
        let mixed = ls.iter().any(|leaf| !matches!(leaf, V::Struct(_)));
        // what a choice of structs and other values is when it has no Rust form: one of its
        // other values is not a value Rust holds (a given input's set, `a: Inc | Str`)
        let not_built = || Error::new(
            "E-UNSUPPORTED",
            span,
            "not built yet: a run-time choice of structs and other values",
        );
        // the store of each alternative: a struct definition it is made from
        let mut alt_stores = Vec::new();
        let mut alternatives = Vec::new();
        for l in &ls {
            let V::Struct(l) = l else {
                let term = self.ev.term_of(l).ok_or_else(not_built)?;
                alternatives.push(self.ev.cx.term_desc[term as usize].clone());
                continue;
            };
            let keys = l.lit_keys();
            let found = self
                .store_by_keys
                .iter()
                .filter(|(k, _)| !k.is_empty() && k.iter().all(|x| keys.contains(x)))
                .max_by_key(|(k, _)| k.len())
                .map(|(_, s)| *s);
            let Some(s) = found else {
                return Err(Error::new("E-UNSUPPORTED", span, "not built yet: a run-time choice of structs that are not of named sets with stores"));
            };
            alt_stores.push(s);
            alternatives.push(self.store_desc(s));
        }
        if mixed {
            let desc = crate::value::union_of(alternatives);
            let store = self.choice_store(&desc, "result", span).ok_or_else(not_built)?;
            return self.make_choice_term(v, &self.store_desc(store), span);
        }
        alt_stores.sort_unstable();
        alt_stores.dedup();
        if alt_stores.len() == 1 {
            return self.make_choice_term(v, &self.store_desc(alt_stores[0]), span);
        }
        let enum_store = self.stores.iter().position(|st| match &st.kind {
            StoreKind::Enum { alts } => alts.len() == alt_stores.len()
                && alt_stores.iter().all(|a| alts.iter().any(|x| x.2 == *a)),
            _ => false,
        });
        let e = match enum_store {
            Some(e) => e,
            // A shared error vocabulary may be wider than this result. Keep exactly the
            // alternatives this computation can produce, without requiring a named union.
            None => self.choice_store(&crate::value::union_of(alternatives), "result", span)
                .ok_or_else(|| Error::new("E-UNSUPPORTED", span, "this choice of records has no Rust representation"))?,
        };
        let ed = self.store_desc(e);
        self.make_choice_term(v, &ed, span)
    }

    fn make_choice_term(&mut self, v: &V, ed: &Rc<Desc>, span: Span) -> Result<TermId, Error> {
        match v {
            V::Choice(c, a, b) => {
                let x = self.make_choice_term(a, ed, span)?;
                let y = self.make_choice_term(b, ed, span)?;
                Ok(self.ev.cx.term(Term::Select(*c, x, y), ed.clone()))
            }
            V::Struct(sv) => {
                // the store of its definition, or else the store the place expects (a struct
                // written out, `{ name: "class", value: c }`, where an `Attr` is kept)
                let expected = match &**ed {
                    Desc::Extern(e) => self.stores.iter().position(|st| {
                        st.ty == e.id && matches!(st.kind, StoreKind::Struct { .. })
                    }),
                    _ => None,
                };
                let Some(s) = self.store_for_keys(&sv.lit_keys()).or(expected) else {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "not built yet: a struct given to Rust that is not of a set with a store",
                    ));
                };
                let StoreKind::Struct { fields } = self.stores[s].kind.clone() else {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "not built yet: this struct given to Rust",
                    ));
                };
                let mut es = Vec::new();
                for f in fields {
                    let x = self.ev.field_for_rust(sv, &f.name, span)?;
                    let list_elem = f.store.and_then(|st| match &self.stores[st].kind {
                        StoreKind::List { elem } => Some(elem.clone()),
                        _ => None,
                    });
                    let t = match &x {
                        // a field that holds a list: the list made in its store
                        V::List(_) if list_elem.is_some() => {
                            let fd = f.desc.clone();
                            self.list_term(&x, &fd, &list_elem.unwrap(), span)?
                        }
                        V::Struct(_) | V::Choice(..) if f.store.is_some() && has_struct(&x) => {
                            self.store_value(&x, span)?
                        }
                        _ => self.ev.term_of(&x).ok_or_else(|| {
                            Error::new(
                                "E-UNSUPPORTED",
                                span,
                                format!(
                                    "not built yet: the field `{}` of a struct given to Rust",
                                    f.name
                                ),
                            )
                        })?,
                    };
                    // each field at the set its store keeps it in
                    let t = if self.ev.cx.term_desc[t as usize] == f.desc {
                        t
                    } else {
                        self.fit_term(t, f.desc.clone())
                    };
                    es.push((Value::kw(&f.name), t));
                }
                let d = self.store_desc(s);
                Ok(self.ev.cx.term(Term::MkRecord(es), d))
            }
            _ => self.ev.term_of(v).ok_or_else(|| Error::new(
                "E-UNSUPPORTED", span, "not built yet: this value given to Rust",
            )),
        }
    }

    /// A list written out (or a run-time choice of such lists) as a value of a list store:
    /// `MkRecord` of its members with the store as its set; a choice is a `Select`. The store
    /// is the one of the set the field is said to be in, else the store of `List`.
    fn list_value(&mut self, v: &V, span: Span) -> Result<TermId, Error> {
        // the members' set, from the first member of any arm
        fn first_member(v: &V) -> Option<V> {
            match v {
                V::List(l) => l.items.first().cloned(),
                V::Choice(_, a, b) => first_member(a).or_else(|| first_member(b)),
                _ => None,
            }
        }
        let Some(m) = first_member(v) else {
            return Err(Error::new(
                "E-UNSUPPORTED",
                span,
                "not built yet: a list output that is always empty",
            ));
        };
        // every struct member, in every arm: one store, or the choice that has them all
        fn struct_members(v: &V, out: &mut Vec<Rc<StructV>>) {
            match v {
                V::List(l) => l.items.iter().for_each(|x| {
                    if let V::Struct(s) = x {
                        out.push(s.clone())
                    }
                }),
                V::Choice(_, a, b) => {
                    struct_members(a, out);
                    struct_members(b, out);
                }
                _ => {}
            }
        }
        let (elem, et) = match &m {
            V::Struct(_) => {
                let mut ms = Vec::new();
                struct_members(v, &mut ms);
                let mut acc: Option<Rc<Desc>> = None;
                for sv in ms {
                    let Some(s) = self.store_for_keys(&sv.lit_keys()) else {
                        return Err(Error::new("E-UNSUPPORTED", span, "not built yet: a list of structs that are not of a named set with a store"));
                    };
                    let d = self.store_desc(s);
                    acc = Some(match acc {
                        None => d,
                        Some(a) => match self.member_store_of(&a, &d) {
                            Some(x) => x,
                            None => return Err(Error::new("E-UNSUPPORTED", span, "not built yet: a list of structs of different sets with no named choice of them (`Node: Open | Text | Close`)")),
                        },
                    });
                }
                let d = acc.unwrap();
                let Desc::Extern(e) = &*d else { unreachable!() };
                let t = e.tokens.clone();
                (d.clone(), t)
            }
            other => match self.member_store(other, span) {
                Some(x) => x,
                None => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "not built yet: a list of members with no Rust form",
                    ))
                }
            },
        };
        let store = match self
            .cur_list_set
            .clone()
            .and_then(|n| self.ext.get(&n).cloned().map(|e| (n, e)))
        {
            Some((n, (_, Some(p)))) => {
                self.list_store_at(n, p.tokens.clone(), et, elem.clone(), span)
            }
            _ => match self.default_list_store(elem.clone(), span) {
                Some(s) => s,
                None => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "not built yet: this list's store",
                    ))
                }
            },
        };
        let d = self.store_desc(store);
        self.list_term(v, &d, &elem, span)
    }

    fn list_term(
        &mut self,
        v: &V,
        d: &Rc<Desc>,
        elem: &Rc<Desc>,
        span: Span,
    ) -> Result<TermId, Error> {
        match v {
            V::Choice(c, a, b) => {
                let x = self.list_term(a, d, elem, span)?;
                let y = self.list_term(b, d, elem, span)?;
                Ok(self.ev.cx.term(Term::Select(*c, x, y), d.clone()))
            }
            V::List(l) if l.tail.is_none() => {
                let mut es = Vec::new();
                for (i, x) in l.items.iter().enumerate() {
                    let t = match x {
                        V::Struct(sv) => {
                            // made in its own store; put into the choice's store by Rust
                            let own = self
                                .store_for_keys(&sv.lit_keys())
                                .map(|s| self.store_desc(s))
                                .unwrap_or(elem.clone());
                            let t = self.make_choice_term(x, &own, span)?;
                            if own == *elem {
                                t
                            } else {
                                self.ev.cx.term(Term::Cast(t), elem.clone())
                            }
                        }
                        _ => {
                            // (a member of fixed positions, `[a, b]`: the record of them)
                            let t = match self.ev.term_of(x) {
                                Some(t) => t,
                                None if matches!(x, V::List(_)) => self.ev.materialize(x, span).map_err(|_| {
                                    Error::new("E-UNSUPPORTED", span, "not built yet: a member of a list given to Rust")
                                })?,
                                None => {
                                    return Err(Error::new(
                                        "E-UNSUPPORTED",
                                        span,
                                        "not built yet: a member of a list given to Rust",
                                    ))
                                }
                            };
                            if self.ev.cx.term_desc[t as usize] == *elem {
                                t
                            } else {
                                self.fit_term(t, elem.clone())
                            }
                        }
                    };
                    es.push((Value::int(i as i64), t));
                }
                Ok(self.ev.cx.term(Term::MkRecord(es), d.clone()))
            }
            _ => Err(Error::new(
                "E-UNSUPPORTED",
                span,
                "not built yet: a list given to Rust that is not written out",
            )),
        }
    }

    /// The store a set given to or by Rust is kept by, when it is not a plain number, text or
    /// Bool: a list's store, or the store of a value or some tags.
    fn edge_desc(&mut self, v: &V, hint: &str, span: Span) -> Result<Option<Rc<Desc>>, Error> {
        if let Some(ls) = list_set_of(v) {
            let s = self.list_store(&ls, span)?;
            return Ok(Some(self.store_desc(s)));
        }
        let d = self.ev.to_desc(v);
        if !self.ev.cx.has_repr(&d, span) {
            if let Some(s) = self.choice_store(&d, hint, span) {
                return Ok(Some(self.store_desc(s)));
            }
        }
        Ok(None)
    }

    /// For a map of the residual layer (`Desc::MapT`): the library's store for it at the edge,
    /// `HashMapStore<K, V>`, or `HashSetStore<K>` when every value is `None`.
    fn map_store_desc(&mut self, d: &Rc<Desc>, span: Span) -> Option<Rc<Desc>> {
        use crate::graph::Repr;
        let Ok(Repr::Map(kr, vr)) = self.ev.cx.repr_of(d, span) else {
            return None;
        };
        let Desc::MapT(mt) = &**d else { return None };
        let (kd, vd) = mt.pairs.first()?.clone();
        let ktok = self.repr_tokens(&kr)?;
        let set = matches!(*vr, Repr::Unit(_));
        let (tokens, value): (TokenStream, Option<Rc<Desc>>) = if set {
            (
                format!("::graph_std::HashSetStore<{ktok}>").parse().ok()?,
                None,
            )
        } else {
            let vtok = self.repr_tokens(&vr)?;
            (
                format!("::graph_std::HashMapStore<{ktok}, {vtok}>")
                    .parse()
                    .ok()?,
                Some(vd),
            )
        };
        let key = tokens.to_string();
        if let Some(s) = self.choice_stores.get(&key) {
            return Some(self.store_desc(*s));
        }
        let s = self.new_store(
            "Map".into(),
            span,
            StoreKind::Map { key: kd, value },
            Some(tokens),
        );
        self.choice_stores.insert(key, s);
        Some(self.store_desc(s))
    }

    /// The Rust type of a number, Bool or text representation.
    fn repr_tokens(&self, r: &crate::graph::Repr) -> Option<String> {
        use crate::graph::Repr;
        Some(match r {
            Repr::Int(t) => t.name().to_string(),
            Repr::Ratio(t) => format!("::graph_std::Ratio<{}>", t.name()),
            Repr::BigRatio => "::graph_std::BigRational".into(),
            Repr::F64 => "f64".into(),
            Repr::F32 => "f32".into(),
            Repr::Bool => "bool".into(),
            Repr::Str => "::std::string::String".into(),
            _ => return None,
        })
    }

    /// The Rust path of `List`'s store: the program's `extern List`, or the library's.
    fn list_path(&self) -> Option<TokenStream> {
        match self.ext.get("List") {
            Some((_, Some(p))) => Some(p.tokens.clone()),
            _ => self.lib_ext.get("List").map(|p| p.tokens.clone()),
        }
    }

    /// The list store of this path for these members (`et` their Rust type): one for each
    /// Rust type, made the first time.
    fn list_store_at(
        &mut self,
        name: String,
        path: TokenStream,
        et: TokenStream,
        elem: Rc<Desc>,
        span: Span,
    ) -> usize {
        let tokens = with_member(path, et);
        let key = tokens.to_string();
        if let Some(s) = self.list_stores.get(&key) {
            return *s;
        }
        let s = self.new_store(name, span, StoreKind::List { elem }, Some(tokens));
        self.list_stores.insert(key, s);
        s
    }

    /// The store of `List` for these members: the program's `extern List`, or the library's.
    fn default_list_store(&mut self, elem: Rc<Desc>, span: Span) -> Option<usize> {
        let et = self.member_tokens(&elem, span)?;
        let p = self.list_path()?;
        Some(self.list_store_at("List".into(), p, et, elem, span))
    }

    /// The Rust type of a list's member of the descriptor `d`: a text, a store, a scalar, or
    /// a tuple of these (a member of fixed positions, `[a, b]`).
    fn member_tokens(&mut self, d: &Rc<Desc>, span: Span) -> Option<TokenStream> {
        match &**d {
            Desc::Str => "::std::string::String".parse().ok(),
            Desc::Extern(e) => Some(e.tokens.clone()),
            Desc::VecT(ds, None) if !ds.is_empty() => {
                let mut ts = Vec::new();
                for x in ds.clone() {
                    ts.push(self.member_tokens(&self.sized_desc(&x), span)?.to_string());
                }
                format!("({},)", ts.join(", ")).parse().ok()
            }
            _ => scalar_tokens(&mut self.ev.cx, d, span),
        }
    }

    /// The store of a set of lists: the one named with `extern` for a set of the program
    /// that this is (`Readings`), or else the store of `List` (the program's `extern List`, or
    /// the library's). A store named without type arguments gets the member's store as one.
    fn list_store(&mut self, ls: &Rc<ListSetV>, span: Span) -> Result<usize, Error> {
        let Some((elem, et)) = self.member_store(&ls.member, span) else {
            return Err(Error::new(
                "E-UNSUPPORTED",
                span,
                "not built yet: a list of members with no Rust form, kept by a store",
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
            None => match self.list_path() {
                Some(p) => ("List".to_string(), p),
                None => {
                    return Err(Error::new(
                        "E-UNSUPPORTED",
                        span,
                        "no store is named for `List`",
                    ))
                }
            },
        };
        let s = self.list_store_at(name, tokens, et, elem, span);
        self.sets
            .members
            .entry(s)
            .or_insert_with(|| ls.member.clone());
        Ok(s)
    }

    /// A range that is exactly one of `Int8` … `UInt64` as the residual layer names that set,
    /// so that its Rust type is that size (`UInt16` is a `u16`, section 12).
    fn sized_desc(&self, d: &Rc<Desc>) -> Rc<Desc> {
        if let Desc::Range {
            lo: Some(lo),
            hi: Some(hi),
            whole: true,
        } = &**d
        {
            for (bits, signed) in [
                (8, true),
                (16, true),
                (32, true),
                (64, true),
                (8, false),
                (16, false),
                (32, false),
                (64, false),
            ] {
                let iv = crate::facts::sized_iv(bits, signed);
                if iv.lo.as_ref() == Some(lo) && iv.hi.as_ref() == Some(hi) {
                    let name = format!("{}Int{bits}", if signed { "" } else { "U" });
                    if let Some((_, sd)) = self.ev.cx.sized.iter().find(|s| s.0 == name) {
                        return sd.clone();
                    }
                }
            }
        }
        d.clone()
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

    /// The value a test asks which alternative it is, when the test is made only of such
    /// questions about one value kept by a choice of structs, and how many alternatives it has.
    fn alt_test_subject(&self, sub: &Subst, c: TermId) -> Option<(TermId, usize)> {
        fn first(terms: &[Term], c: TermId) -> Option<TermId> {
            match &terms[c as usize] {
                Term::TagIs(y, TagKey::Alt(_)) => Some(*y),
                Term::Select(p, q, r) => first(terms, *p)
                    .or_else(|| first(terms, *q))
                    .or_else(|| first(terms, *r)),
                _ => None,
            }
        }
        let x = first(&self.ev.cx.terms, c)?;
        let p = self.path_of(x, sub.inst)?;
        let Given::Store(s) = sub.given.get(&p)? else {
            return None;
        };
        match &self.stores[*s].kind {
            StoreKind::Enum { alts } => Some((x, alts.len())),
            _ => None,
        }
    }

    /// Whether the test `c` holds of the value `x` when it is alternative `i`; `None` when
    /// the test asks anything else.
    fn alt_truth(&self, c: TermId, x: TermId, i: usize) -> Option<bool> {
        match &self.ev.cx.terms[c as usize] {
            Term::TagIs(y, TagKey::Alt(j)) if *y == x => Some(i == *j),
            Term::Const(v) => self.ev.cx.as_bool(v),
            Term::Select(p, q, r) => {
                if self.alt_truth(*p, x, i)? {
                    self.alt_truth(*q, x, i)
                } else {
                    self.alt_truth(*r, x, i)
                }
            }
            _ => None,
        }
    }

    fn field_desc_any(
        &self,
        alts: &[(String, Span, usize)],
        f: &str,
        span: Span,
    ) -> Result<(Rc<Desc>, Option<usize>), Error> {
        let mut found: Option<(Rc<Desc>, Option<usize>)> = None;
        for (_, _, a) in alts {
            let StoreKind::Struct { fields } = &self.stores[*a].kind else {
                continue;
            };
            let Some(fd) = fields.iter().find(|x| x.name == f) else {
                return Err(Error::new("E-UNSUPPORTED", span, format!("not built yet: reading `{f}` of a choice whose alternatives do not all keep it")));
            };
            match &found {
                None => found = Some((fd.desc.clone(), fd.store)),
                Some((d, _)) if *d == fd.desc => {}
                Some(_) => return Err(Error::new("E-UNSUPPORTED", span, format!("not built yet: reading `{f}` of a choice whose alternatives keep it differently"))),
            }
        }
        found.ok_or_else(|| {
            Error::new(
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

/// The sets of what Rust gives: an input's own set, a stored field's set, a list's members'
/// set. Where one says more than the Rust type, the value is tested when it is given.
#[derive(Default)]
struct Sets {
    paths: HashMap<Vec<String>, V>,
    /// A list input's whole set, and the set of lists of its members it is part of.
    lists: HashMap<Vec<String>, (V, Rc<ListSetV>)>,
    fields: HashMap<(usize, String), V>,
    members: HashMap<usize, V>,
    /// A list made of parts given by Rust: its layout and the store of its groups.
    layouts: HashMap<Vec<String>, (super::listsets::Layout, usize)>,
    /// A list of several parts of any length given by Rust: its parts, and each repeat's store.
    multi: HashMap<Vec<String>, (Vec<super::listsets::LPart>, Vec<Option<usize>>)>,
}

struct Analysis {
    inst: TermId,
    this: Rc<StructV>,
    given: Vec<(String, GivenField)>,
    given_vals: HashMap<String, V>,
    /// The given fields said to be `in` a list that arrives (`sel: in ids`): each field,
    /// its term and the set (`listed_conditions`).
    listed: Vec<(String, TermId, Rc<ListedV>)>,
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
    /// The term of a list of known length that Rust gives whole (`[Str, Int32]`, `[T; 3]`):
    /// each member is read at its position of the field `f` of `base`. Its type is the
    /// tuple of the members' types.
    fn given_tuple(&mut self, l: &ListV, base: TermId, f: &str) -> Option<TermId> {
        let mut whole: Option<TermId> = None;
        let mut ds = Vec::new();
        for (i, it) in l.items.iter().enumerate() {
            let V::Res(ti, _) = it else { return None };
            let ti = strip_cast(&self.ev.cx, *ti);
            let Term::Field(x, Value::Num(n)) = &self.ev.cx.terms[ti as usize] else {
                return None;
            };
            if *n != std::rc::Rc::new(crate::value::rat(i as i64)) || whole.is_some_and(|w| w != *x) {
                return None;
            }
            whole = Some(*x);
            ds.push(self.ev.cx.term_desc[ti as usize].clone());
        }
        let x = whole?;
        if !self.is_own(x, base, f) {
            return None;
        }
        // written `[T; n]`: an array (section 12)
        let array = self.ev.arrays.contains_key(&(l as *const ListV as usize))
            && ds.iter().all(|d| *d == ds[0]);
        let d = if array {
            Rc::new(Desc::Array(ds[0].clone(), ds.len()))
        } else {
            Rc::new(Desc::VecT(ds, None))
        };
        Some(self.ev.cx.term(Term::Cast(x), d))
    }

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
            // a map Rust gives (a struct that is only a rule, `rules.rs`): a `HashMap`
            V::Map(m) if self.is_own(m.term, base, f) => Class::GivenScalar(m.term),
            // a list of known length given by Rust, each member read at its position: one
            // input, a Rust tuple (or array) of the members (section 12)
            V::List(l) if l.tail.is_none() && !l.items.is_empty() => {
                match self.given_tuple(l, base, f) {
                    Some(t) => Class::GivenScalar(t),
                    None => Class::Computed,
                }
            }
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
                        // a struct of a definition being walked into: computed by that
                        // recursion (checked first, so the fields below are not worked out)
                        if self.walking_into(sv) {
                            return Class::Computed;
                        }
                        match self.all_given(sv, t, depth, span) {
                            Some(true) => {}
                            Some(false) => return Class::Known,
                            None => return Class::Computed,
                        }
                        self.sym_paths.insert(t, (base, f.to_string()));
                        return Class::GivenStruct(sv.lit_keys());
                    }
                    Some(_) => return Class::Computed,
                    None => {}
                }
                if self.walking_into(sv) {
                    return Class::Computed;
                }
                sv.inst.set(Some(own));
                match self.all_given(sv, own, depth, span) {
                    Some(true) => Class::GivenStruct(sv.lit_keys()),
                    Some(false) => Class::Known,
                    None => Class::Computed,
                }
            }
            V::Choice(..) => {
                // one of some sets of lists, given by Rust: which one, and that list
                if let Some(x) = self.choice_of_lists(v, base, f) {
                    return Class::GivenScalar(x);
                }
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
        self.walking.push(sv.lit_keys());
        let r = (|| {
            let mut any = false;
            for g in sv.fields() {
                let Ok(x) = self.ev.field_for_rust(sv, &g, span) else {
                    return None;
                };
                if self.ev.is_computation(&x, span) {
                    continue;
                }
                match self.classify(&x, t, &g, depth + 1, span) {
                    Class::Computed => return None,
                    Class::Known => {}
                    _ => any = true,
                }
            }
            Some(any)
        })();
        self.walking.pop();
        r
    }

    /// A value of one of some sets of lists that Rust gives (`[Int32; _] | [Str; _]`), seen
    /// as a choice of which it is: the field itself.
    fn choice_of_lists(&self, v: &V, base: TermId, f: &str) -> Option<TermId> {
        match v {
            V::Choice(c, a, b) => {
                let Term::TagIs(x, TagKey::Alt(_)) = &self.ev.cx.terms[*c as usize] else {
                    return None;
                };
                if !self.is_own(*x, base, f) || !self.ev.cx.alt_descs.contains_key(c) {
                    return None;
                }
                let (y, z) = (
                    self.choice_of_lists(a, base, f)?,
                    self.choice_of_lists(b, base, f)?,
                );
                (y == *x && z == *x).then_some(*x)
            }
            V::Res(t, s) if list_set_of(s).is_some() || matches!(&**s, V::Seq(_)) => {
                match &self.ev.cx.terms[*t as usize] {
                    Term::Cast(x) if self.is_own(*x, base, f) => Some(*x),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The sets of a choice of some sets of lists (`choice_of_lists`): the set they make.
    fn lists_of_choice(v: &V, out: &mut Vec<V>) {
        match v {
            V::Choice(_, a, b) => {
                Self::lists_of_choice(a, out);
                Self::lists_of_choice(b, out);
            }
            V::Res(_, s) => out.push((**s).clone()),
            _ => {}
        }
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

fn has_list(v: &V) -> bool {
    match v {
        V::List(_) => true,
        V::Choice(_, a, b) => has_list(a) || has_list(b),
        _ => false,
    }
}

fn has_struct(v: &V) -> bool {
    match v {
        // (a template is a `Str`, `templates.rs`)
        V::Struct(_) if super::templates::text_template(v) => false,
        V::Struct(_) | V::List(_) => true,
        V::Choice(_, a, b) => has_struct(a) || has_struct(b),
        V::Guarded(_, x) => has_struct(x),
        _ => false,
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

/// The whole statement that gives a field of a struct (`n: Int32`), its last if several.
fn statement_span(sv: &StructV, f: &str) -> Option<Span> {
    for p in sv.pieces.iter().rev() {
        if let Piece::Lit { lit, skip, .. } = p {
            if skip.contains(f) {
                continue;
            }
            for st in lit.stmts.iter().rev() {
                if let ast::Left::Pattern(pt) = &st.left {
                    if pt.names().iter().any(|n| n.name == f) {
                        return Some(st.span);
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
        match crate::Source::text(
            "scale: { a: F64, b: F64, double: a * 2.0, triple: b * 3.0 };",
        )
        .lower()
        {
            Ok(c) => assert_eq!(c.exports.len(), 1),
            Err(d) => panic!("{} {}", d.code, d.message),
        }
    }
}

/// `path`, with the member's store as its type argument when it is written without one.
fn with_member(path: TokenStream, member: TokenStream) -> TokenStream {
    use proc_macro2::{Group, Punct, Spacing, TokenTree};
    // `_` stands for the members' store (`graph_std::VecList<_>`, `PoolVec<_, 64>`)
    fn fill(ts: TokenStream, member: &TokenStream, found: &mut bool) -> TokenStream {
        ts.into_iter()
            .flat_map(|t| -> Vec<TokenTree> {
                match t {
                    TokenTree::Ident(i) if i == "_" => {
                        *found = true;
                        member.clone().into_iter().collect()
                    }
                    TokenTree::Group(g) => {
                        let mut n = Group::new(g.delimiter(), fill(g.stream(), member, found));
                        n.set_span(g.span());
                        vec![TokenTree::Group(n)]
                    }
                    t => vec![t],
                }
            })
            .collect()
    }
    let mut found = false;
    let filled = fill(path.clone(), &member, &mut found);
    if found {
        return filled;
    }
    if path.to_string().contains('<') {
        return path;
    }
    let mut out = path;
    out.extend([TokenTree::Punct(Punct::new('<', Spacing::Alone))]);
    out.extend(member);
    out.extend([TokenTree::Punct(Punct::new('>', Spacing::Alone))]);
    out
}

/// The names that are operands of `:` at the top of an expression.
fn top_names(e: &ast::Expr) -> Vec<String> {
    match &e.kind {
        ast::ExprKind::Name(n) => vec![n.name.to_string()],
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
        if *lo >= i32lo && *hi <= i32hi {
            return crate::value::range(Some(i32lo), Some(i32hi), true);
        }
        return crate::value::range(Some(num_rational::BigRational::clone(&lo)), Some(num_rational::BigRational::clone(&hi)), true);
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
/// The listed fields of an export that it was given (its inputs implied), and the outputs
/// only they were made of, left out of what it gives.
fn drop_listed(ge: &mut GraphExport, names: &[String]) {
    use crate::Shape;
    ge.listed.retain(|l| !names.contains(&l.name));
    fn used(s: &Shape, out: &mut BTreeSet<usize>) {
        match s {
            Shape::Out(o) => {
                out.insert(*o);
            }
            Shape::Struct { fields, .. } => fields.iter().for_each(|f| used(&f.1, out)),
        }
    }
    let mut keep = BTreeSet::new();
    ge.listed.iter().for_each(|l| used(&l.shape, &mut keep));
    let map: BTreeMap<usize, usize> = keep.iter().enumerate().map(|(new, old)| (*old, new)).collect();
    fn remap(s: &mut Shape, map: &BTreeMap<usize, usize>) {
        match s {
            Shape::Out(o) => *o = map[o],
            Shape::Struct { fields, .. } => fields.iter_mut().for_each(|f| remap(&mut f.1, map)),
        }
    }
    ge.listed.iter_mut().for_each(|l| remap(&mut l.shape, &map));
    let outputs = std::mem::take(&mut ge.outputs);
    ge.outputs = outputs.into_iter().enumerate().filter(|(k, _)| keep.contains(k)).map(|(_, o)| o).collect();
    ge.known_structs.retain(|k| !names.iter().any(|n| k.name == *n || k.name.starts_with(&format!("{n}_"))));
    for k in ge.known_structs.iter_mut() {
        k.at = keep.iter().filter(|o| **o < k.at).count();
    }
}

/// Whether an expression, as written, reads `^f` (`n: ^n` lists the file's `n`).
fn reads_outer(written: &str, f: &str) -> bool {
    let pat = format!("^{f}");
    written.match_indices(&pat).any(|(i, _)| {
        !written[i + pat.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

pub(crate) fn expr_names(e: &ast::Expr, out: &mut Vec<String>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(n) => out.push(n.name.to_string()),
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
        K::Concat { parts, .. } => {
            for x in parts {
                expr_names(x.inner(), out);
            }
        }
        K::Repeat { group, count } => {
            expr_names(group, out);
            expr_names(count, out);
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
                    ast::Entry::Rule(r) => {
                        r.key.each_expr(&mut |x| expr_names(x, out));
                        expr_names(&r.value, out);
                    }
                }
            }
        }
        K::ListFor(f) | K::StructFor(f) => {
            expr_names(&f.body, out);
            for c in &f.clauses {
                expr_names(&c.list, out);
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

/// A set with each known value in a list's positions widened to the set of its kind (a text
/// to `Str`, a number to the range it is in), and a choice of lists of one length made one
/// list of the choices at each position.
fn widen_desc(d: &Rc<Desc>) -> Rc<Desc> {
    match &**d {
        Desc::Single(Value::Str(_)) => Rc::new(Desc::Str),
        Desc::Single(Value::F64(_)) => Rc::new(Desc::F64),
        Desc::Single(Value::F32(_)) => Rc::new(Desc::F32),
        Desc::VecT(fixed, rest) => Rc::new(Desc::VecT(
            fixed.iter().map(widen_desc).collect(),
            rest.as_ref().map(widen_desc),
        )),
        Desc::Union(ms) => {
            let ws: Vec<Rc<Desc>> = ms.iter().map(widen_desc).collect();
            // lists of one length: one list of the positions' choices
            let n = match &*ws[0] {
                Desc::VecT(f, None) => Some(f.len()),
                _ => None,
            };
            if let Some(n) = n {
                if ws
                    .iter()
                    .all(|w| matches!(&**w, Desc::VecT(f, None) if f.len() == n))
                {
                    let mut pos = Vec::new();
                    for i in 0..n {
                        let at: Vec<Rc<Desc>> = ws
                            .iter()
                            .map(|w| match &**w {
                                Desc::VecT(f, _) => f[i].clone(),
                                _ => unreachable!(),
                            })
                            .collect();
                        pos.push(widen_desc(&crate::value::union_of(at)));
                    }
                    return Rc::new(Desc::VecT(pos, None));
                }
            }
            crate::value::union_of(ws)
        }
        _ => d.clone(),
    }
}
