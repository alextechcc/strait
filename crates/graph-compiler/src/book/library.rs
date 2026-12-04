//! The library (book section 10).
//!
//! The library is fields and structs. Everything the language can state is written in
//! `prelude.graph`, as code a program could have written: the fields every list has (`sum`,
//! `min`, `max`, `reversed`, `sorted`, `repr`), `keys`, and the structs `split`, `join`,
//! `replace`, `same` and `get`. A field of a list value other than its own is read from the
//! library's `List`; `keys` from the library's `Struct` (`library_list_field`,
//! `struct_written_field`).
//!
//! This file is the library's **provided part**, kept as small as it can be: only what the
//! language cannot state.
//!
//! | Provided | Why the language cannot state it |
//! | --- | --- |
//! | a text's `trim` `upper` `lower` | case and white space are tables of characters; and a text is not a struct, so a written field could not name the text it belongs to |
//! | a text's `chars` | it is how a text is seen as a list at all (a view of the text, `texts.rs`) |
//! | a text's `int` `f64` | not moved yet: the prelude's `numeral` now reads digits in the language (it makes every number written out, book "Literals"), but `int` must also give `NotANumber` for any other text and `float` must round, so writing them with it is left for later |
//! | `repr`, `display` of numbers, texts, Bools; `repr` of tags | writing a number or a tag as text needs text made from it, which only `format!` does |
//! | `format` | Rust's `format!`: text built from values |
//! | `fields` of a struct | the language has no way to list the fields of a value |
//! | `program_of`'s `value` (`SyntaxFile`'s `program`) and `program_errors`'s | it is what the language means by a text, and whether it means anything: the compiler works the program out as it works out any file (DESIGN_TYPES §6), `programs.rs` |
//! | a Rust function's `value` (`extern`) | it is Rust |
//!
//! A number's fields `abs` `floor` `ceil` `round` and the operator fields are in `ops.rs` and
//! `opfields.rs`; its `binary`, `decimal`, `f64` and `f32` are written in the prelude
//! (`binary_of`, `decimal_of`, `number_f64`, `number_f32`), and every field of a float
//! (`F64`, `F32`, `float_abs`, …) is too (`floats.rs`).
//!
//! Run-time steps answer written fields of values that arrive while the program runs, as
//! the generated Rust does (`str::split`, an iterator's sum, a sort), and tests check that
//! they agree with the written definitions (`library_tests.rs`): `split`, `join`, `replace`,
//! `same`, `get`, `starts_with`, `ends_with`, `contains`, `sum`, `sorted`, and IEEE 754's
//! operations of a float that arrives (`ieee`, `ieee_eq`, `ieee_cmp`, `ieee_neg`,
//! `float_display_text`, `float_repr_text`: Rust's own `f64` operators and `format!`, `floats.rs`). Known values are
//! worked out from the written definitions, with two exceptions still answered here, which
//! OPEN_QUESTIONS 68 is about: a known list's `len` (the `Vec`'s length) and its `sum`,
//! `min`, `max`, `reversed` and `sorted` (`store_list_field`: the written ones go one
//! member deeper per member, and `sorted` is an insertion sort).

use super::eval::{err, unsupported, Ev, R};
use super::forc::field_name_value;
use super::lists::list_of;
use super::val::*;
use crate::value::{Desc, Value};
use graph_syntax::book as ast;
use graph_syntax::fmtspec;
use num_bigint::BigInt;
use num_traits::Signed;
use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

// `LIBRARY_FILES` and `LIBRARY_SOURCE`: `graphlang.graph` and the files its `include [ … ];`
// names (the prelude's files, `prelude/…`, the postlude, the event system `events.graph`, the
// parser written in the language `parse.graph`, the tools over a program's text
// `tooling.graph`), listed by `build.rs` from that `include`.
include!(concat!(env!("OUT_DIR"), "/library_files.rs"));

/// The library file a line of `LIBRARY_SOURCE` (counted from 1) is in, and the line in that
/// file (counted from 1).
pub fn library_file_at(line: usize) -> (&'static str, usize) {
    let mut before = 0;
    for (name, text) in LIBRARY_FILES {
        let n = text.matches('\n').count();
        if line <= before + n {
            return (name, line - before);
        }
        before += n;
    }
    let (name, _) = LIBRARY_FILES[LIBRARY_FILES.len() - 1];
    (name, line - before)
}

/// How many lines of `LIBRARY_SOURCE` come before the library file `name`: its line `k` is
/// line `k` plus this of the whole. `None` for a name that is no file of the library.
pub fn library_file_start(name: &str) -> Option<usize> {
    let mut before = 0;
    for (n, text) in LIBRARY_FILES {
        if n == name {
            return Some(before);
        }
        before += text.matches('\n').count();
    }
    None
}

/// `LIBRARY_SOURCE`'s tree, read when the compiler was built (`build.rs`): the bytes
/// `graph_syntax::book::packed` writes (empty when the packer could not write it).
pub const LIBRARY_PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/library.packed"));

thread_local! {
    /// `LIBRARY_SOURCE` read: it is the same text for every program, so it is read once in a
    /// thread (each compile reads it otherwise, twice), from the tree read when the compiler
    /// was built (`LIBRARY_PACKED`), the same tree the parser gives
    /// (`the_packed_library_is_the_library_read`).
    static LIBRARY_PROGRAM: Result<Rc<ast::Program>, graph_syntax::Error> =
        match (!LIBRARY_PACKED.is_empty()).then(|| ast::packed::unpack(LIBRARY_PACKED, LIBRARY_SOURCE)).flatten() {
            Some(p) => Ok(Rc::new(p)),
            None => ast::parse_program_str(LIBRARY_SOURCE).map(Rc::new),
        };
}

/// The library's statements, read (`LIBRARY_PROGRAM`): every part of the compiler and of the
/// generator that reads the library's text reads this one tree, so a process reads the text
/// once. Inside `graph!` each expansion reads it afresh: its tokens belong to the expansion
/// that made them.
pub fn library_program() -> Result<Rc<ast::Program>, graph_syntax::Error> {
    if graph_syntax::in_macro() {
        return ast::parse_program_str(LIBRARY_SOURCE).map(Rc::new);
    }
    LIBRARY_PROGRAM.with(|p| p.clone())
}

/// The fields the postlude names as settings (`postlude: { properties: ["build"], … }`), as
/// the library writes them: for what reads the library's text, not its values
/// (`rust_types`, and the tools that ask whether a program says a setting).
pub fn library_properties() -> Vec<String> {
    static PROPS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    PROPS
        .get_or_init(|| {
            let mut out = Vec::new();
            let Ok(p) = library_program() else { return out };
            for it in &p.items {
                let ast::Item::Statement(s) = it else { continue };
                if !s.left.as_name().is_some_and(|n| n.name == "postlude") {
                    continue;
                }
                let ast::ExprKind::Struct { entries } = &s.right.kind else { continue };
                for e in entries {
                    let ast::Entry::Statement(f) = e else { continue };
                    if !f.left.as_name().is_some_and(|n| n.name == "properties") {
                        continue;
                    }
                    if let ast::ExprKind::List { items, .. } = &f.right.kind {
                        for x in items {
                            if let ast::ExprKind::Text(t) = &x.kind {
                                out.push(t.clone());
                            }
                        }
                    }
                }
            }
            out
        })
        .clone()
}

/// The Rust type that keeps the values of each set of the library that says one, as the
/// library says it at the top of its file (`Int32.build.rust: "i32";`, `List.build.rust:
/// "graph_std::VecList<_>";`; section 12, "Choosing the Rust form"). The library's statements
/// are not checked as a program's are, so its settings are read from its text, by the Rust
/// boundary (`lower.rs`) and by the evaluator's floats (`floats.rs`).
pub fn rust_types() -> std::collections::BTreeMap<String, String> {
    static TYPES: std::sync::OnceLock<std::collections::BTreeMap<String, String>> = std::sync::OnceLock::new();
    TYPES
        .get_or_init(|| {
            let mut out = std::collections::BTreeMap::new();
            let props = library_properties();
            let Ok(p) = library_program() else { return out };
            for it in &p.items {
                let ast::Item::Statement(s) = it else { continue };
                let Some((root, fields)) = s.condition_path() else { continue };
                if let ([b, r], ast::ExprKind::Text(t)) = (fields.as_slice(), &s.right.kind) {
                    if props.iter().any(|q| *q == b.name) && r.name == "rust" {
                        out.insert(root.name.to_string(), t.clone());
                    }
                }
            }
            out
        })
        .clone()
}

/// The names that back the language's notation: the holes of `format` and the `suffix` of a
/// literal maker (book, "Literals"). The same list as the library's `notation`
/// (`prelude.graph`; a test checks they agree). A field of one of these names is behaviour;
/// every other field is data (section 10). The operators are no fields (OPEN_QUESTIONS 139,
/// option C): `a + b` reads the table `operators.add`, so a field named `add` is data.
pub const NOTATION: &[&str] = &["repr", "display", "suffix"];

/// The fields every value of a kind has (section 10), by kind: what completion offers after
/// `x.`, and what a "did you mean" looks among.
pub const KIND_FIELDS: &[(&str, &[&str])] = &[
    (
        "number",
        &[
            "abs", "floor", "ceil", "round", "binary", "decimal", "f64", "f32", "zero", "repr",
            "display",
        ],
    ),
    (
        "float",
        &[
            "holds", "abs", "floor", "ceil", "round", "f64", "f32", "zero", "repr", "display",
        ],
    ),
    (
        "list",
        &[
            "first",
            "rest",
            "len",
            "sum",
            "min",
            "max",
            "sorted",
            "reversed",
            "enumerated",
            "pairs",
            "is_unique",
            "product",
            "distinct",
            "take",
            "drop",
            "count",
            "counts",
            "sorted_by",
            "min_by",
            "max_by",
            "repr",
        ],
    ),
    (
        "text",
        &["len", "trim", "upper", "lower", "chars", "int", "f64", "lines", "split", "trimmed", "number", "repr", "display"],
    ),
    ("bool", &["repr", "display"]),
    ("id", &["repr"]),
    ("struct", &[]),
    ("set", &["members", "len"]),
    ("map", &["len"]),
];

/// The library struct that held the operator fields of every value of a kind, by kind: none
/// since OPEN_QUESTIONS 139, option C. A value has no operator fields: `a + b` reads the
/// prelude's table `operators.add` at the pair, so no kind's struct holds an `add`. Kept, empty,
/// for the tools that list a kind's operators (the outline, the web REPL's docs), which show
/// none until they show the tables' rules (TODO).
pub const OPERATOR_FIELDS: &[(&str, &str, &[&str])] = &[];

/// The fields of a value of a kind written in the library, beyond its operators, each by the
/// library struct whose `value` it is, given the value as a field named for its kind (`number`,
/// `float`): a number's `binary` is `binary_of`'s `value` given the number (`floats.rs`). By kind,
/// field and struct.
pub const OWN_FIELDS: &[(&str, &str, &str)] = &[
    ("number", "binary", "binary_of"),
    ("number", "decimal", "decimal_of"),
    ("number", "f64", "number_f64"),
    ("number", "f32", "number_f32"),
    ("number", "zero", "number_zero"),
    ("float", "abs", "float_abs"),
    ("float", "floor", "float_floor"),
    ("float", "ceil", "float_ceil"),
    ("float", "round", "float_round"),
    ("float", "f64", "float_f64"),
    ("float", "f32", "float_f32"),
    ("float", "zero", "float_zero"),
    ("float", "display", "float_display"),
    ("float", "repr", "float_repr"),
];

/// The library struct whose field `field` a value of kind `kind` has as its operator field
/// (`OPERATOR_FIELDS`).
pub fn operator_home(kind: &str, field: &str) -> Option<&'static str> {
    OPERATOR_FIELDS
        .iter()
        .find(|(k, _, fs)| *k == kind && fs.contains(&field))
        .map(|(_, home, _)| *home)
}

/// A field of a library struct that the provided part works out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvidedOp {
    Split,
    Join,
    Replace,
    Format,
    Same,
    /// The `value` of `starts_with`, `ends_with` and `contains`: where `this` is, by `At`.
    TextTest(At),
    /// The `value` of `ieee`: IEEE 754's `+ - * / %` of what two floats hold. Written in
    /// the prelude; for floats that arrive while the program runs, Rust's own operator
    /// (`floats.rs`, `ieee_step`).
    Ieee,
    /// The `value` of `ieee_eq`, `ieee_cmp` and `ieee_neg`, and the `text` of
    /// `float_display_text` and `float_repr_text`: written in the prelude; for a float that arrives, Rust's own `==`,
    /// `partial_cmp`, `-` and `format!` (`floats.rs`, `float_step`).
    FloatStep(FloatStep),
    /// The `value` of a Rust function named with `extern` (section 12): the function applied
    /// to `inputs`, as the program runs (`externs.rs`).
    Extern(usize),
    /// The `value` of `program_of`: the program a file's statements, as data, mean
    /// (`SyntaxFile`'s `program`, `programs.rs`).
    Program,
    /// The `value` of `program_errors`: what building the program of `program_of` says
    /// (`programs.rs`).
    ProgramErrors,
    /// The `len` of a list seen as the record it is (`list_as_struct`): what its store
    /// holds, counted where it is read, so that a read of `first` does not walk the list to
    /// its end. A list with no end has no whole number for its `len`: none (section 8).
    ListLen,
}

/// Which of the float steps a provided field is (`ProvidedOp::FloatStep`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatStep {
    Eq,
    Cmp,
    Neg,
    Display,
    Repr,
}

/// Where `starts_with`, `ends_with` and `contains` look for `this` in `text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Start,
    End,
    Anywhere,
}

/// The provided fields of a library struct, by the struct's name.
pub fn provided_fields(name: &str) -> &'static [(&'static str, ProvidedOp)] {
    match name {
        "split" => &[("parts", ProvidedOp::Split)],
        "join" => &[("text", ProvidedOp::Join)],
        "replace" => &[("text_after", ProvidedOp::Replace)],
        "Template" => &[("text", ProvidedOp::Format)],
        "float_display_text" => &[("text", ProvidedOp::FloatStep(FloatStep::Display))],
        "float_repr_text" => &[("text", ProvidedOp::FloatStep(FloatStep::Repr))],
        _ => &[],
    }
}

/// The provided answer of the rules of a library definition, by the definition's name: its
/// member at a key (a struct of the inputs, `format[{ text, with }]`) is worked out as the
/// provided field of a struct with those fields was (`provided_answer`, the key read as that
/// struct), or by the rule's written definition where that answers `None`.
pub fn provided_rule(name: &str) -> Option<ProvidedOp> {
    Some(match name {
        "format" => ProvidedOp::Format,
        "same" => ProvidedOp::Same,
        "starts_with" => ProvidedOp::TextTest(At::Start),
        "ends_with" => ProvidedOp::TextTest(At::End),
        "contains" => ProvidedOp::TextTest(At::Anywhere),
        "ieee" => ProvidedOp::Ieee,
        "ieee_eq" => ProvidedOp::FloatStep(FloatStep::Eq),
        "ieee_cmp" => ProvidedOp::FloatStep(FloatStep::Cmp),
        "ieee_neg" => ProvidedOp::FloatStep(FloatStep::Neg),
        "program_of" => ProvidedOp::Program,
        "program_errors" => ProvidedOp::ProgramErrors,
        _ => return None,
    })
}

fn text(s: impl Into<String>) -> V {
    V::Val(Value::Str(Rc::from(s.into().as_str())))
}

/// A known text, shared.
fn rc_text(v: &V) -> Option<Rc<str>> {
    match v {
        V::Val(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Whether one of the values a provided field is worked out from is empty: then the field
/// has no value either, as its written definition says (a `match` of `never` takes no arm).
/// (A field that needs itself is empty: `(join: { parts: [c for c in text.chars] }).text`
/// reads `join`'s own `text`.)
fn no_value(vs: &[&V]) -> bool {
    vs.iter().any(|v| v.is_never())
}

pub(crate) fn known_text(v: &V) -> Option<String> {
    match v {
        V::Val(Value::Str(s)) => Some(s.to_string()),
        _ => None,
    }
}

impl Ev {
    /// The answer of a provided field of a library struct, or `None` when the field's
    /// written definition in `prelude.graph` is to be worked out instead.
    ///
    /// - `format`, `fields` and a Rust function's `value` have no written definition: the
    ///   language cannot state them, so they are always answered here.
    /// - `split`, `join`, `replace`, `starts_with`, `ends_with` and `contains` of texts held
    ///   whole are Rust's `str` operations (decided E, the primitives exception for texts,
    ///   `texts.rs`); the written definitions in `graphlang.graph` are what they mean, and
    ///   `library_tests.rs` checks the two agree (`texts_agree_with_the_written_definitions`).
    ///   `Ev::texts_as_written` works the written definitions out instead.
    /// - `same` and `get` are written in `prelude.graph`, and that definition is what they
    ///   mean: when what they are worked out from is one value, the written definition is
    ///   worked out (`None` here). When it arrives while the program runs, a run-time
    ///   step answers (Rust's `str::split` and the like), which must agree with the written
    ///   definition (checked in `library_tests.rs`).
    pub fn provided_answer(
        &mut self,
        op: ProvidedOp,
        sv: &Rc<StructV>,
        span: Span,
    ) -> R<Option<V>> {
        // (a template given where a text is read is the text it is, `templates.rs`)
        let get = |ev: &mut Ev, f: &str| -> R<V> {
            let v = ev.field(sv, f, span)?;
            let v = ev.need(v, span)?;
            ev.as_text(v, span)
        };
        Ok(Some(match op {
            ProvidedOp::Extern(i) => return self.extern_value(i, sv, span).map(Some),
            ProvidedOp::Program => return self.program_of(sv, span).map(Some),
            ProvidedOp::ProgramErrors => return self.program_errors(sv, span).map(Some),
            ProvidedOp::ListLen => {
                let Some(list) = sv.pieces.iter().find_map(|p| match p {
                    Piece::Given { name, val } if name.as_str() == "self" => Some(val.clone()),
                    _ => None,
                }) else {
                    return Ok(None);
                };
                // (a list given later: the length it arrives with)
                if matches!(list, V::Res(..)) {
                    return self.get_field(list, "len", span).map(Some);
                }
                if self.list_ends(&list)? == Some(false) {
                    return Ok(Some(V::Never));
                }
                self.lenient += 1;
                let len = self.list_len(&list, span);
                self.lenient -= 1;
                return len.map(Some);
            }
            ProvidedOp::Format => {
                // `format`'s `value` from `text` and `with`; a template's `text` (the text it
                // is) from `template` and `values`, met with a text it was narrowed to
                // (`templates.rs`)
                let template = sv.has("template") && sv.has("values");
                let (tf, wf) = if template { ("template", "values") } else { ("text", "with") };
                let r = self.provided_format(sv, tf, wf, span)?;
                if template {
                    let given = sv.pieces.iter().find_map(|p| match p {
                        Piece::Given { name, val } if name == "text" => Some(val.clone()),
                        _ => None,
                    });
                    if let (Some(g), Some(r)) = (given, &r) {
                        return self.meet(r.clone(), g, span).map(Some);
                    }
                }
                return Ok(r);
            }
            ProvidedOp::Split => {
                let (t, b) = (get(self, "text")?, get(self, "by")?);
                if no_value(&[&t, &b]) {
                    return Ok(Some(V::Never));
                }
                // known texts: Rust's `str::split` (`texts.rs`); the written `split` is
                // `never` for an empty `by`, which it works out itself
                if let (Some(t), Some(b), false) = (rc_text(&t), rc_text(&b), self.texts_as_written) {
                    if !b.is_empty() {
                        return Ok(Some(list_of(t.split(&*b).map(text).collect())));
                    }
                }
                if self.known(&t) && self.known(&b) {
                    return Ok(None);
                }
                // the written `split` is `never` for an empty `by`: at run time too
                self.not_empty_text(&b, "split", "by", span)?;
                self.res_text(crate::value::TextOp::Split, &[t, b], span)?
            }
            ProvidedOp::Join => {
                let (p, b) = (get(self, "parts")?, get(self, "by")?);
                if no_value(&[&p, &b]) {
                    return Ok(Some(V::Never));
                }
                // known texts: one after another with `by` between (`texts.rs`); a view of a
                // text's chars joined by `""` is the part of the text it views
                if let (Some(by), false) = (rc_text(&b), self.texts_as_written) {
                    if let (Some((c, off)), true) = (super::texts::as_chars(&p), by.is_empty()) {
                        return Ok(Some(super::texts::spelt(c, off)));
                    }
                    if self.known(&p) || self.list_items(&p, span)?.is_some_and(|xs| xs.iter().any(super::templates::text_template)) {
                        if let Some(items) = self.list_items(&p, span)? {
                            let mut texts = Vec::with_capacity(items.len());
                            for x in items {
                                let x = self.need(x, span)?;
                                texts.push(self.as_text(x, span)?);
                            }
                            let parts: Option<Vec<Rc<str>>> = texts.iter().map(rc_text).collect();
                            if let Some(parts) = parts {
                                let strs: Vec<&str> = parts.iter().map(|s| &**s).collect();
                                return Ok(Some(text(strs.join(&*by))));
                            }
                        }
                    }
                }
                if self.known(&p) && self.known(&b) {
                    return Ok(None);
                }
                let p = match self.chosen_list(&p, span)? {
                    Some(l) => l,
                    None => p,
                };
                if !matches!(p, V::Res(..)) {
                    // a list of a known length: one run-time `format!` with a hole for each
                    // member not known, the known ones written in
                    let Some(items) = self.list_items(&p, span)? else {
                        return unsupported(span, "`join` of this list");
                    };
                    let Some(by) = known_text(&b) else {
                        return unsupported(span, "`join` with a `by` that is a set of many texts");
                    };
                    let pat =
                        vec!["{}"; items.len()].join(&by.replace('{', "{{").replace('}', "}}"));
                    return self.res_format(&pat, &items, span).map(Some);
                }
                self.res_text(crate::value::TextOp::Join, &[p, b], span)?
            }
            ProvidedOp::Replace => {
                let (t, a, w) = (get(self, "text")?, get(self, "this")?, get(self, "with")?);
                if no_value(&[&t, &a, &w]) {
                    return Ok(Some(V::Never));
                }
                // known texts: Rust's `str::replace` (`texts.rs`); an empty `this` is `never`
                // as written (it is `split` by it)
                if let (Some(t), Some(a), Some(w), false) = (rc_text(&t), rc_text(&a), rc_text(&w), self.texts_as_written) {
                    if !a.is_empty() {
                        return Ok(Some(text(t.replace(&*a, &w))));
                    }
                }
                if self.known(&t) && self.known(&a) && self.known(&w) {
                    return Ok(None);
                }
                self.not_empty_text(&a, "replace", "this", span)?;
                self.res_text(crate::value::TextOp::Replace, &[t, a, w], span)?
            }
            ProvidedOp::Same => {
                let (a, b) = (get(self, "a")?, get(self, "b")?);
                if self.known_data(&a) && self.known_data(&b) {
                    return Ok(None);
                }
                match (self.term_of(&a), self.term_of(&b)) {
                    (Some(x), Some(y))
                        if !matches!(a, V::Struct(_)) && !matches!(b, V::Struct(_)) =>
                    {
                        let d = self.cx.d_bool.clone();
                        let t = self.cx.term(crate::cx::Term::Same(x, y), d);
                        self.bool_res(t)
                    }
                    // structs whose fields are not known: a Bool not known yet
                    _ => self.bool_set(),
                }
            }
            ProvidedOp::Ieee => {
                let (op, a, b, to) = (get(self, "op")?, get(self, "a")?, get(self, "b")?, get(self, "to")?);
                if self.known(&a) && self.known(&b) {
                    return Ok(None);
                }
                return self.ieee_step(&op, &a, &b, &to, span).map(Some);
            }
            ProvidedOp::FloatStep(which) => {
                let names: &[&str] = match which {
                    FloatStep::Eq | FloatStep::Cmp => &["a", "b"],
                    _ => &["holds"],
                };
                let mut vals = Vec::new();
                for n in names {
                    vals.push(get(self, n)?);
                }
                if vals.iter().all(|v| self.known(v)) {
                    return Ok(None);
                }
                return self.float_step(which, &vals, span).map(Some);
            }
            ProvidedOp::TextTest(at) => {
                let (t, a) = (get(self, "text")?, get(self, "this")?);
                if no_value(&[&t, &a]) {
                    return Ok(Some(V::Never));
                }
                // known texts: Rust's `starts_with`, `ends_with` and `contains` (`texts.rs`)
                if let (Some(t), Some(a), false) = (rc_text(&t), rc_text(&a), self.texts_as_written) {
                    let yes = match at {
                        At::Start => t.starts_with(&*a),
                        At::End => t.ends_with(&*a),
                        At::Anywhere => t.contains(&*a),
                    };
                    return Ok(Some(V::Val(self.cx.bool_val(yes))));
                }
                if self.known(&t) && self.known(&a) {
                    return Ok(None);
                }
                // a text that arrives while the program runs, asked about a `this` that is
                // known: the run-time test of a regex (section 2) that is `this` written out,
                // with anything before or after it. The written definition says the same.
                let Some(a) = known_text(&a) else {
                    return unsupported(
                        span,
                        "`starts_with`, `ends_with` and `contains` with a `this` that is a set of many texts",
                    );
                };
                let lit = regex::escape(&a);
                let pat = match at {
                    At::Start => format!("(?s){lit}.*"),
                    At::End => format!("(?s).*{lit}"),
                    At::Anywhere => format!("(?s).*{lit}.*"),
                };
                let V::Regex(r) = self.regex_value(&pat, span)? else {
                    return unsupported(span, "this test of a text");
                };
                match self.fits_regex(&t, &r, span)? {
                    Fit::Yes => V::Val(self.cx.bool_val(true)),
                    Fit::No => V::Val(self.cx.bool_val(false)),
                    Fit::Test(c) => self.bool_res(c),
                    _ => return unsupported(span, "this test of a text that is a set of many texts"),
                }
            }
        }))
    }

    /// A text a library struct needs not to be empty (its written definition is `never` for
    /// `""`): known not to be, or the program does not build (narrow it with a `match`).
    fn not_empty_text(&mut self, v: &V, what: &str, field: &str, span: Span) -> R<()> {
        let some = self.regex_value("(?s).+", span)?;
        match self.fits(v, &some, span)? {
            Fit::Yes => Ok(()),
            _ => err(
                "E-NEVER",
                span,
                format!("`{what}` needs a `{field}` known not to be empty (narrow it with a `match`, for example `b: r\"(?s).+\"`)"),
            ),
        }
    }

    /// Whether a value is known when compiling, all through.
    pub fn known(&mut self, v: &V) -> bool {
        let mut busy = Vec::new();
        self.known_in(v, &mut busy, false)
    }

    /// What kind of value `v` is (a key of `KIND_FIELDS`), and the fields it is known to
    /// have of its own: for completion and for "did you mean".
    pub fn value_shape(&mut self, v: &V) -> (&'static str, Vec<String>) {
        let v = match v {
            V::Lazy(i) => match self.resolve_lazy(*i) {
                Ok(Some(x)) => x,
                _ => return ("unknown", vec![]),
            },
            other => other.clone(),
        };
        match &v {
            V::Val(Value::Num(_)) => ("number", vec![]),
            V::Val(Value::F64(_) | Value::F32(_)) => ("float", vec![]),
            V::Val(Value::Str(_)) => ("text", vec![]),
            V::Val(x) if self.cx.as_bool(x).is_some() => ("bool", vec![]),
            V::Val(_) => ("id", vec![]),
            V::List(_) | V::Gen(..) | V::ListSet(_) => ("list", vec![]),
            V::Listed(_) => ("set", vec![]),
            V::Map(m) => ("map", m.known.iter().map(|(k, _)| k.clone()).collect()),
            V::Struct(sv) => {
                let own: Vec<String> = super::show::sorted_fields(sv.fields()).into_iter().collect();
                // (a list when `List` made it, whatever its fields are called)
                if self.struct_is_list(sv).unwrap_or(false) {
                    ("list", own)
                } else {
                    ("struct", own)
                }
            }
            V::Res(_, s) => match &**s {
                V::ListSet(_) | V::Inter(_) if self.res_member_set(s).is_some() => ("list", vec![]),
                V::Ty(d) if matches!(**d, Desc::Str) => ("text", vec![]),
                V::Regex(_) => ("text", vec![]),
                V::Ty(d) if matches!(**d, Desc::F64 | Desc::F32 | Desc::Range { .. }) => {
                    ("number", vec![])
                }
                V::Num(_) => ("number", vec![]),
                V::Struct(sv) => {
                    let own = super::show::sorted_fields(sv.fields());
                    ("struct", own)
                }
                _ => ("unknown", vec![]),
            },
            V::Ty(d) if matches!(**d, Desc::Str) => ("text", vec![]),
            V::Ty(_) | V::Num(_) => ("number", vec![]),
            _ => ("unknown", vec![]),
        }
    }

    /// Every field name `v` is known to have: its own, then its kind's (section 10), with
    /// the names that back notation last.
    pub fn known_field_names(&mut self, v: &V) -> Vec<String> {
        let (kind, own) = self.value_shape(v);
        let mut out: Vec<String> = own;
        if let Some((_, fs)) = KIND_FIELDS.iter().find(|(k, _)| *k == kind) {
            for f in fs.iter() {
                if !out.iter().any(|o| o == f) {
                    out.push(f.to_string());
                }
            }
        }
        let (data, notation): (Vec<String>, Vec<String>) = out
            .into_iter()
            .partition(|f| !NOTATION.contains(&f.as_str()));
        data.into_iter().chain(notation).collect()
    }

    /// What to say when `v` has no field `name`: why, and what to write instead.
    pub fn field_hint(&mut self, v: &V, name: &str) -> Option<String> {
        let (kind, _) = self.value_shape(v);
        if kind == "list" && matches!(name, "members" | "values" | "items" | "elements") {
            return Some("a list is its own members: use the list itself (`for x in xs`)".into());
        }
        if kind == "set" && matches!(name, "values" | "items" | "elements") {
            return Some("a set's members are its field `members`".into());
        }
        if let Some(h) = other_name_for_field(kind, name) {
            return Some(h.to_string());
        }
        let names = self.known_field_names(v);
        // (the name itself is no suggestion: the value may have it in another of its forms)
        closest(name, &names)
            .filter(|c| *c != name)
            .map(|c| format!("did you mean `{c}`?"))
    }

    /// The kind of value `v` is, as an error says it: "list", "text", "number", "struct", …,
    /// or "value" when the compiler cannot tell.
    pub fn kind_word(&mut self, v: &V) -> &'static str {
        match self.value_shape(v).0 {
            "bool" => "Bool",
            "unknown" => "value",
            other => other,
        }
    }

    /// `known`, of the data of a value only: its fields that back the language's notation
    /// (`NOTATION`) are not looked at, as `same` does not compare them.
    pub fn known_data(&mut self, v: &V) -> bool {
        let mut busy = Vec::new();
        self.known_in(v, &mut busy, true)
    }

    /// `known`, with the struct values being looked at in `busy`: a value that holds itself
    /// is not known all through (it has no end to look at).
    fn known_in(&mut self, v: &V, busy: &mut Vec<usize>, data: bool) -> bool {
        match v {
            V::Val(_) => true,
            V::Struct(sv) => {
                let p = Rc::as_ptr(sv) as usize;
                if sv.inst.get().is_some() || busy.contains(&p) {
                    return false;
                }
                busy.push(p);
                let sv = sv.clone();
                let mut all = true;
                for f in sv.fields() {
                    if data && NOTATION.contains(&f.as_str()) {
                        continue;
                    }
                    self.lenient += 1;
                    let x = self.field(&sv, &f, Span::call_site());
                    self.lenient -= 1;
                    // one level deeper, with the guard every deep walk has
                    let inner = x.and_then(|x| {
                        self.deep(Span::call_site(), |ev| Ok(ev.known_in(&x, busy, data)))
                    });
                    match inner {
                        Ok(true) => {}
                        _ => {
                            all = false;
                            break;
                        }
                    }
                }
                busy.pop();
                all
            }
            V::List(l) => {
                let l = l.clone();
                l.items.iter().all(|x| self.known_in(x, busy, data))
                    && l.tail.as_ref().is_none_or(|t| self.known_in(t, busy, data))
            }
            V::Gen(..) => true,
            _ => false,
        }
    }

    /// The `[name, value]` pairs `for [k, v] in s` walks (section 7): one for every field the
    /// struct is known to have, given or computed, operators included (OPEN_QUESTIONS 7,
    /// decided).
    pub fn fields_of(&mut self, sv: &Rc<StructV>, span: Span) -> R<V> {
        let own = sv.clone();
        // a struct with no value has no fields to list (a struct with an empty field is
        // empty, section 3)
        match self.need_struct(own.clone(), span)? {
            V::Struct(_) => {}
            _ => {
                return err(
                    "E-NEVER",
                    span,
                    "this struct has no value, so it has no `fields`",
                )
            }
        }
        // every field, given or computed, copied or from another piece, and the members
        // statements whose path begins with a pattern give it (`self`, `owners.rs`)
        let names: Vec<String> = super::show::sorted_fields(self.walked_fields(&own, span)?).into_iter().collect();
        let mut out = Vec::new();
        for f in names {
            let k = field_name_value(&f);
            let x = self.field(&own, &f, span)?;
            out.push(list_of(vec![k, x]));
        }
        Ok(list_of(out))
    }

    /// Whether two values are the same, field by field, when the compiler can see it.
    pub fn known_same(&mut self, a: &V, b: &V, span: Span) -> R<Option<bool>> {
        Ok(match (a, b) {
            (V::Val(x), V::Val(y)) => Some(super::ops::same_value(x, y)),
            (V::Struct(x), V::Struct(y)) => {
                let (fx, fy) = (x.fields(), y.fields());
                if fx != fy {
                    return Ok(Some(false));
                }
                let mut all = Some(true);
                for f in fx {
                    let p = self.field(x, &f, span)?;
                    let q = self.field(y, &f, span)?;
                    match self.known_same(&p, &q, span)? {
                        Some(true) => {}
                        Some(false) => return Ok(Some(false)),
                        None => all = None,
                    }
                }
                all
            }
            (V::List(_) | V::Gen(..), V::List(_) | V::Gen(..)) => {
                match (self.list_items(a, span)?, self.list_items(b, span)?) {
                    (Some(xs), Some(ys)) => {
                        if xs.len() != ys.len() {
                            return Ok(Some(false));
                        }
                        let mut all = Some(true);
                        for (x, y) in xs.iter().zip(ys.iter()) {
                            match self.known_same(x, y, span)? {
                                Some(true) => {}
                                Some(false) => return Ok(Some(false)),
                                None => all = None,
                            }
                        }
                        all
                    }
                    _ => None,
                }
            }
            (V::Val(_), V::Struct(_) | V::List(_) | V::Gen(..))
            | (V::Struct(_) | V::List(_) | V::Gen(..), V::Val(_))
            | (V::Struct(_), V::List(_) | V::Gen(..))
            | (V::List(_) | V::Gen(..), V::Struct(_)) => Some(false),
            _ => None,
        })
    }

    // ------------------------------------------------------------------ fields values have

    /// The fields a value already has (section 10), when `name` is one of them and the value
    /// is of a kind that has it. `None` leaves the field to the other readers.
    pub fn library_value_field(&mut self, v: &V, name: &str, span: Span) -> R<Option<V>> {
        match name {
            // a struct has `repr` and `display` only when it gives them (section 10)
            "repr" | "display" if !matches!(v, V::Struct(_)) => {
                if let V::Res(t, s) = v {
                    let (t, s) = (*t, s.clone());
                    return self.res_text_form(t, &s, name == "repr", span).map(Some);
                }
                if matches!(v, V::List(_) | V::Gen(..)) {
                    // a list's `repr` is written in the library's `List`; it has no `display`
                    return match self.library_list_field(v, name, span)? {
                        Some(x) => Ok(Some(x)),
                        None => err("E-NO-FIELD", span, format!("a list has no `{name}`")),
                    };
                }
                if !matches!(v, V::Val(_)) {
                    return Ok(None);
                }
                let r = if name == "repr" {
                    self.repr_text(v, span)?
                } else {
                    self.display_text(v, span)?
                };
                return match r {
                    Some(s) => Ok(Some(text(s))),
                    None => unsupported(
                        span,
                        &format!("the `{name}` of a set of many values"),
                    ),
                };
            }
            _ => {}
        }
        match v {
            V::Res(t, s) => {
                let (t, s) = (*t, s.clone());
                if let Some(x) = self.res_list_field(t, &s, name, span)? {
                    return Ok(Some(x));
                }
                self.res_scalar_field(t, &s, name, span)
            }
            V::Val(Value::Str(s)) => {
                let s = s.clone();
                self.text_field(&s, name, span)
            }
            V::List(_) | V::Gen(..) => self.library_list_field(v, name, span),
            V::Struct(sv) if !sv.has(name) => {
                let sv = sv.clone();
                self.struct_written_field(&sv, name, span)
            }
            _ => Ok(None),
        }
    }


    fn text_field(&mut self, s: &Rc<str>, name: &str, _span: Span) -> R<Option<V>> {
        Ok(Some(match name {
            // a view of the text: the text and two positions (`texts.rs`)
            "chars" if !self.texts_as_written => super::texts::chars_view(s.clone()),
            "trim" => text(s.trim()),
            "upper" => text(s.to_uppercase()),
            "lower" => text(s.to_lowercase()),
            "chars" => list_of(s.chars().map(super::texts::char_text).collect()),
            // the same reading as the program's at run time: an `Int64`, or `NotANumber`
            "int" => match graph_std::text::parse_int(s) {
                Some(n) => V::Val(Value::int(n)),
                None => V::Val(self.library_tag("NotANumber").expect("a library tag")),
            },
            "f64" => match graph_std::text::parse_float(s).ok_or(()) {
                Ok(f) => V::Val(Value::F64(f)),
                Err(_) => V::Val(self.library_tag("NotANumber").expect("a library tag")),
            },
            _ => return Ok(None),
        }))
    }

    /// A field of a list value other than what it holds (its `len` and its entries): read
    /// from the library's `List` definition (`lists.graph`), as the field of this list seen as
    /// the record it is, with field names meaning this list's fields (`first: self[0]`, `rest:
    /// self[1..]`, and those written from them).
    ///
    /// The list's `len` and its entries are its store's answers (for `len`, the length of
    /// the `Vec`; `xs[i]`, the member kept at `i`).
    pub fn library_list_field(&mut self, v: &V, name: &str, span: Span) -> R<Option<V>> {
        if name == "len" {
            return Ok(None);
        }
        // a list described with no end has no `len` (section 8: every read ends): a field
        // that reads it has no value, and is refused as reading to the end; `first` and `rest`
        // read no further than they need
        if self.list_ends(v)? == Some(false) {
            return match self.written_list_field(v, name, span) {
                Ok(Some(x)) if !x.is_never() => Ok(Some(x)),
                Ok(None) => Ok(None),
                Err(e) if e.code != "E-NO-END" && e.code != "E-NEVER" && e.code != "E-EMPTY" => Err(e),
                _ => super::lists::endless_field(name, span),
            };
        }
        // the store's answer, for a list that ends whose members are kept: what the written
        // definition means, worked out without walking it step by step (`library_tests.rs`
        // checks that the two agree). For a known list this is the evaluator answering a
        // written field natively, which OPEN_QUESTIONS 68 (point 2) keeps open: the written
        // `sum` of 20 000 members goes 20 000 fields deep, and `sorted` is an insertion sort
        // (`library_fields_of_long_lists_are_quick` does not finish within 3 GB without it).
        if let Some(x) = self.store_list_field(v, name, span)? {
            return Ok(Some(x));
        }
        // `is_unique` of a list of known length with members not known when compiling: the
        // written `==` of each pair is decided as the program runs, so the list is asked then
        // (as `sorted` of such a list is sorted then). A known list is worked out as written.
        if name == "is_unique" && self.list_ends(v)? == Some(true) {
            if let Some(items) = self.list_items(v, span)? {
                if items.iter().any(|x| matches!(x, V::Res(..))) {
                    if let Some(x) = self.unique_of_members_as_it_runs(&items, span)? {
                        return Ok(Some(x));
                    }
                }
            }
        }
        self.written_list_field(v, name, span)
    }

    /// A field of a list as the library's `List` writes it, worked out step by step.
    pub fn written_list_field(&mut self, v: &V, name: &str, span: Span) -> R<Option<V>> {
        let Some(view) = self.list_written_view(v, span)? else {
            return Ok(None);
        };
        if !view.has(name) {
            return Ok(None);
        }
        let x = self.field(&view, name, span)?;
        // a field the empty list has no value for (`min`, `max`): said so, where it is read
        if x.is_never() && self.list_at(v, 0, span)?.is_none() && self.list_ends(v)? == Some(true) {
            return err(
                "E-NO-FIELD",
                span,
                format!("`{name}` needs a list known not to be empty"),
            );
        }
        Ok(Some(x))
    }

    /// `sum`, `min`, `max`, `reversed` and `sorted` of a list that ends, answered by the
    /// list's store: one pass (a merge sort for `sorted`). `None` where the store does not
    /// answer (members whose order is not known when compiling): the written definition is
    /// worked out then.
    fn store_list_field(&mut self, v: &V, name: &str, span: Span) -> R<Option<V>> {
        if !matches!(name, "sum" | "min" | "max" | "reversed" | "sorted") {
            return Ok(None);
        }
        if self.list_ends(v)? != Some(true) {
            return Ok(None);
        }
        let Some(items) = self.list_items(v, span)? else {
            return Ok(None);
        };
        if items.is_empty() {
            return Ok(match name {
                "reversed" | "sorted" => Some(list_of(vec![])),
                // as the written `List`: an empty list's `sum` is `0` (`Empty`'s), and it has
                // no `min` or `max`
                "sum" => Some(V::Val(Value::int(0))),
                _ => {
                    return err(
                        "E-NO-FIELD",
                        span,
                        format!("`{name}` needs a list known not to be empty"),
                    )
                }
            });
        }
        Ok(Some(match name {
            "reversed" => {
                let mut out = items;
                out.reverse();
                list_of(out)
            }
            "sum" => {
                // `first + rest.sum`: from the last member, each added before the sum of those
                // after it (for floats the order is the value: `[1f64, 1e16, -1e16]` is `1`)
                let mut acc = items[items.len() - 1].clone();
                for x in items.into_iter().rev().skip(1) {
                    acc = self.arith(ast::BinOp::Add, x, acc, span)?;
                }
                acc
            }
            "min" | "max" => {
                // `first <= rest.min` keeps the first of equal members, as the written one
                let op = if name == "min" {
                    ast::Compare::Le
                } else {
                    ast::Compare::Ge
                };
                let mut acc = items[items.len() - 1].clone();
                for x in items.into_iter().rev().skip(1) {
                    let c = self.compare(op, x.clone(), acc.clone(), span)?;
                    acc = match c.bool_val() {
                        Some(true) => x,
                        Some(false) => acc,
                        None => match self.term_of(&c) {
                            Some(t) => self.choice(t, x, acc),
                            None => return Ok(None),
                        },
                    };
                }
                acc
            }
            _ => {
                // a stable merge sort; two members that are `Unordered` leave nothing, as
                // the written `insert` does
                match self.merge_sort(items.clone(), span)? {
                    Some(Some(out)) => list_of(out),
                    Some(None) => V::Never,
                    // an order not known when compiling: sorted as the program runs
                    None => match self.sorted_as_it_runs(&items, span)? {
                        Some(v) => v,
                        None => return Ok(None),
                    },
                }
            }
        }))
    }

    /// The members in order: `Some(None)` when two are `Unordered`; `None` when an order is
    /// not known when compiling.
    fn merge_sort(&mut self, xs: Vec<V>, span: Span) -> R<Option<Option<Vec<V>>>> {
        if xs.len() <= 1 {
            return Ok(Some(Some(xs)));
        }
        let mid = xs.len() / 2;
        let right = xs[mid..].to_vec();
        let mut left = xs;
        left.truncate(mid);
        let l = match self.merge_sort(left, span)? {
            Some(Some(l)) => l,
            other => return Ok(other),
        };
        let r = match self.merge_sort(right, span)? {
            Some(Some(r)) => r,
            other => return Ok(other),
        };
        let mut out = Vec::with_capacity(l.len() + r.len());
        let (mut i, mut j) = (0, 0);
        while i < l.len() && j < r.len() {
            // the left one first unless the right one is before it
            let before = self.compare(ast::Compare::Lt, r[j].clone(), l[i].clone(), span)?;
            match before.bool_val() {
                Some(true) => {
                    out.push(r[j].clone());
                    j += 1;
                }
                Some(false) => {
                    let after = self.compare(ast::Compare::Le, l[i].clone(), r[j].clone(), span)?;
                    match after.bool_val() {
                        Some(true) => {
                            out.push(l[i].clone());
                            i += 1;
                        }
                        Some(false) => return Ok(Some(None)),
                        None => return Ok(None),
                    }
                }
                None => return Ok(None),
            }
        }
        out.extend(l[i..].iter().cloned());
        out.extend(r[j..].iter().cloned());
        Ok(Some(Some(out)))
    }

    /// The list seen as the record the library's `List` makes: what it holds given (its
    /// `len`, and itself as `self`, whose entries are its members), and the written statements
    /// of the other fields. Kept per list value.
    pub fn list_written_view(&mut self, v: &V, span: Span) -> R<Option<Rc<StructV>>> {
        // (a list given later is seen afresh at each read: its term may be one of a
        // template since dropped)
        let key = match v {
            V::List(l) => Some((Rc::as_ptr(l) as usize, 0usize)),
            V::Gen(g, off) => Some((Rc::as_ptr(g) as usize, *off)),
            V::Res(..) => None,
            _ => return Ok(None),
        };
        if let Some((held, sv)) = key.and_then(|k| self.list_views.get(&k)) {
            if held.alive() {
                return Ok(Some(sv.clone()));
            }
        }
        let Some(li) = self.lib_by_name.get("List").copied() else {
            return Ok(None);
        };
        let V::Struct(alt) = self.name_value(li)? else {
            return Ok(None);
        };
        let own = self.list_as_struct(v, span)?;
        let mut pieces = own.pieces.clone();
        // what it holds (its `len`, and itself as `self`), which its store answers: those
        // `list_as_struct` gives, left out of the library's statements
        let mine: BTreeSet<String> = own.fields();
        for p in &alt.pieces {
            if let Piece::Lit {
                lit,
                skip,
                env,
                group,
                copied,
            } = p
            {
                let mut s2: BTreeSet<String> = (**skip).clone();
                s2.extend(mine.iter().cloned());
                pieces.push(Piece::Lit {
                    lit: lit.clone(),
                    skip: Rc::new(s2),
                    env: env.clone(),
                    group: group.clone(),
                    copied: *copied,
                });
            }
        }
        let sv = StructV::new(pieces, None, &self.made);
        let Some(key) = key else { return Ok(Some(sv)) };
        self.list_views.insert(key, (Weakly::of(v), sv.clone()));
        let mut mark = self.cache_marks[1];
        prune_dead(&mut self.list_views, |(k, _)| k.alive(), &mut mark);
        self.cache_marks[1] = mark;
        Ok(Some(sv))
    }

    /// A field every struct has from the library's `Struct` definition (`fields`, `keys`),
    /// read with this struct's own fields.
    fn struct_written_field(&mut self, sv: &Rc<StructV>, name: &str, span: Span) -> R<Option<V>> {
        let Some(si) = self.lib_by_name.get("Struct").copied() else {
            return Ok(None);
        };
        let def = self.name_value(si)?;
        let V::Struct(lib) = def else { return Ok(None) };
        if !lib.has(name) || sv.has(name) {
            return Ok(None);
        }
        let mut pieces = sv.pieces.clone();
        pieces.extend(lib.pieces.iter().cloned());
        let view = StructV::new(pieces, None, &self.made);
        Ok(Some(self.field(&view, name, span)?))
    }

    /// Whether a field of a struct is given (written with a value or a set) rather than
    /// computed from the other fields.
    pub fn field_is_given(&self, sv: &StructV, f: &str) -> bool {
        for p in &sv.pieces {
            match p {
                Piece::Lit {
                    lit, skip, group, ..
                } => {
                    if skip.contains(f) || !lit.written.contains(f) {
                        continue;
                    }
                    // (a name of the struct is one of its braces' or of any other piece of
                    // it: `events` in the braces of `Todo: EventHandler: { … }` is
                    // `EventHandler`'s field, so a field reading it is worked out from it)
                    let group_names = group.names.borrow();
                    // (and a member every struct has, `self`, a name in any braces: `owners.rs`)
                    let is_one = |n: &str| group_names.contains(n) || lit.written.contains(n) || sv.has(n) || self.owners.every_has(n);
                    for st in &lit.stmts {
                        match &st.left {
                            ast::Left::Pattern(ast::Pattern {
                                kind: ast::PatternKind::Name(n),
                                ..
                            }) if n.name == f => {
                                if mentions_any(&st.right, &is_one) {
                                    return false;
                                }
                            }
                            ast::Left::Pattern(p) if p.makes(f) => {
                                return false
                            }
                            _ => {}
                        }
                    }
                }
                Piece::Given { .. } | Piece::Later { .. } | Piece::Rule(_) => {}
                Piece::Provided { name, .. } => {
                    if name == f {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whether a field has somewhere to start (section 8) that is a set, not one value: a
    /// statement about it with a part, among those joined with `:`, that mentions no field of
    /// the struct (`lo: Int32: <= hi` starts from `Int32`; `n: n - 1` has nowhere to start),
    /// and no part that is a value written out (`lo: 2`) or given.
    pub fn field_starts_from_a_set(&self, sv: &StructV, f: &str) -> bool {
        fn written_value(e: &ast::Expr) -> bool {
            match &e.kind {
                ast::ExprKind::Number(_) | ast::ExprKind::Text(_) | ast::ExprKind::Bool(_) => true,
                ast::ExprKind::Neg(x) => written_value(x),
                ast::ExprKind::List { items, rest } => {
                    rest.is_none() && items.iter().all(written_value)
                }
                _ => false,
            }
        }
        let mut start = false;
        fn parts<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
            match &e.kind {
                ast::ExprKind::Binary {
                    op: ast::BinOp::Both,
                    left,
                    right,
                    ..
                } => {
                    parts(left, out);
                    parts(right, out);
                }
                _ => out.push(e),
            }
        }
        for p in &sv.pieces {
            match p {
                Piece::Lit {
                    lit, skip, group, ..
                } => {
                    if skip.contains(f) || !lit.written.contains(f) {
                        continue;
                    }
                    let mut names: BTreeSet<String> = (**group.names.borrow()).clone();
                    names.extend(lit.written.iter().cloned());
                    for st in &lit.stmts {
                        if let ast::Left::Pattern(ast::Pattern {
                            kind: ast::PatternKind::Name(n),
                            ..
                        }) = &st.left
                        {
                            if n.name == f {
                                let mut ps = Vec::new();
                                parts(&st.right, &mut ps);
                                if ps.iter().any(|x| written_value(x)) {
                                    return false;
                                }
                                if ps.iter().any(|x| !mentions(x, &names)) {
                                    start = true;
                                }
                            }
                        }
                    }
                }
                Piece::Given { name, .. } if name == f => return false,
                _ => {}
            }
        }
        start
    }

    // ------------------------------------------------------------------ repr and display

    /// `repr` (section 10, like Rust's `Debug`): the value written in the language. A list
    /// has one when its members do; a struct when it gives one. `None` when the value is not
    /// known when compiling.
    pub fn repr_text(&mut self, v: &V, span: Span) -> R<Option<String>> {
        match v {
            // a float's `repr` is written in the prelude (`F64`)
            V::Val(x) if super::floats::value_fkind(x).is_some() => self.float_text_field(x, "repr", span),
            // the field `repr` of a number, text or Bool: written whole
            V::Val(x) => Ok(Some(super::show::fmt_value(x))),
            _ => self.debug_text(v, false, span),
        }
    }

    /// What `{:?}` writes (`{:#?}` when `full`): a struct's own `repr` when it gives one, and
    /// otherwise the library's view of the value (`view.rs`): bounded, or everything for
    /// `{:#?}`. `None` when the value is not known when compiling.
    pub fn debug_text(&mut self, v: &V, full: bool, span: Span) -> R<Option<String>> {
        match v {
            V::Struct(_) if super::view::gives_repr(v) => self.own_text_field(v, "repr", span),
            V::Val(_) | V::List(_) | V::Gen(..) | V::Struct(_) => {
                let b = super::view::Bounds {
                    bounded: !full,
                    known: true,
                };
                match self.view_text(v, b, span) {
                    Ok(s) => Ok(Some(s)),
                    Err(e) if e.code == "E-MANY-VALUES" => Ok(None),
                    Err(e) => Err(e),
                }
            }
            V::Never => err("E-NEVER", span, "this has no value: its set is empty"),
            _ => Ok(None),
        }
    }

    /// `display` (section 10, like Rust's `Display`): a text for people. Numbers, texts and
    /// Bools have one; a struct when it gives one; lists and tags have none.
    pub fn display_text(&mut self, v: &V, span: Span) -> R<Option<String>> {
        match v {
            V::Val(Value::Str(s)) => Ok(Some(s.to_string())),
            V::Val(Value::Num(r)) => Ok(Some(super::show::fmt_rat(r))),
            V::Val(x @ (Value::F64(_) | Value::F32(_))) => self.float_text_field(x, "display", span),
            V::Val(x) if self.cx.as_bool(x).is_some() => {
                Ok(Some(format!("{}", self.cx.as_bool(x).unwrap())))
            }
            V::Val(_) => err("E-NO-FIELD", span, "an id has no `display` (only `repr`)"),
            V::List(_) | V::Gen(..) => {
                err("E-NO-FIELD", span, "a list has no `display` (only `repr`)")
            }
            V::Struct(_) => self.own_text_field(v, "display", span),
            V::Never => err("E-NEVER", span, "this has no value: its set is empty"),
            _ => Ok(None),
        }
    }

    /// A known float's `repr` or `display`, as its struct writes it (`F64` in the prelude).
    fn float_text_field(&mut self, x: &Value, name: &str, span: Span) -> R<Option<String>> {
        let v = self.float_field(x, name, span)?;
        Ok(known_text(&v))
    }

    /// A struct's own `repr` or `display`: the text it gives.
    fn own_text_field(&mut self, v: &V, name: &str, span: Span) -> R<Option<String>> {
        let V::Struct(sv) = v else { return Ok(None) };
        if !sv.has(name) {
            return err(
                "E-NO-FIELD",
                span,
                format!(
                    "this struct gives no `{name}`, so it cannot be written that way (section 10)"
                ),
            );
        }
        let sv = sv.clone();
        let x = self.field(&sv, name, span)?;
        let x = self.need(x, span)?;
        let x = self.as_text(x, span)?;
        match x {
            V::Val(Value::Str(s)) => Ok(Some(s.to_string())),
            V::Res(..) | V::Choice(..) => Ok(None),
            _ => err("E-NOT-TEXT", span, format!("a struct's `{name}` is a text")),
        }
    }

    // ------------------------------------------------------------------ format

    /// Rust's `format!` of the text in the field `tf` with each `{}` filled from the list in
    /// `wf`: `format`'s `value`, a template's `text`.
    fn provided_format(&mut self, sv: &Rc<StructV>, tf: &str, wf: &str, span: Span) -> R<Option<V>> {
        let t = self.field(sv, tf, span)?;
        let t = self.need(t, span)?;
        let t = self.as_text(t, span)?;
        if t.is_never() {
            return Ok(Some(V::Never));
        }
        // (sets that hold no term, kept as they are where nothing is given later
        // (`field_end`): needed, they would be made one member given later)
        let w = self.field(sv, wf, span)?;
        let w = if super::residual::sets_without_term(&w) { w } else { self.need(w, span)? };
        if w.is_never() {
            return Ok(Some(V::Never));
        }
        let Some(t) = known_text(&t) else {
            return unsupported(span, "`format` with a text that is a set of many texts");
        };
        self.format_list(&t, w, span).map(Some)
    }

    /// `format` of the text `t` with the list `w`: of a list chosen as the program runs (a hole
    /// that is one of two values then, `state.shown` read in an arm of a step), the text of
    /// each, chosen the same way, as `+` of such a choice is.
    pub(crate) fn format_list(&mut self, t: &str, w: V, span: Span) -> R<V> {
        match w {
            V::Choice(c, a, b) => {
                let a = self.format_list(t, (*a).clone(), span)?;
                let b = self.format_list(t, (*b).clone(), span)?;
                return Ok(self.choice(c, a, b));
            }
            V::Guarded(c, x) => {
                let x = self.format_list(t, (*x).clone(), span)?;
                return Ok(V::Guarded(c, Rc::new(x)));
            }
            V::Never => return Ok(V::Never),
            _ => {}
        }
        let Some(items) = self.list_items(&w, span)? else {
            return unsupported(span, "`format` with a list that is a set of many lists");
        };
        Ok(match self.format_text(t, &items, span)? {
            Some(s) => text(s),
            None => self.res_format(t, &items, span)?,
        })
    }

    /// Rust's `format!` (section 10): `{}` reads `display`, `{:?}` reads `repr`, with Rust's
    /// whole spec (`fmtspec`). `None` when a value is not known.
    fn format_text(&mut self, t: &str, with: &[V], span: Span) -> R<Option<String>> {
        // (a set held as a set writes many texts: not one text, and not to be made one member
        // by needing it, `res_format`)
        if with.iter().any(super::residual::set_without_term) {
            return Ok(None);
        }
        let pieces = fmtspec::split(t).map_err(|m| format_error(m, span))?;
        let mut out = String::new();
        let mut next = 0usize;
        for p in pieces {
            match p {
                fmtspec::Piece::Lit(s) => out.push_str(&s),
                fmtspec::Piece::Hole { arg, spec } => {
                    let Some((v, spec)) = self.format_hole(arg, spec, with, &mut next, span)?
                    else {
                        return Ok(None);
                    };
                    match self.format_one(&v, &spec, span)? {
                        Some(s) => out.push_str(&s),
                        None => return Ok(None),
                    }
                }
            }
        }
        Ok(Some(out))
    }

    /// The value a hole writes, and its spec with each width and precision written out
    /// (`1$` and `.*` read from `with`, as in Rust). `None` when a width or precision is not
    /// known when compiling.
    pub fn format_hole(
        &mut self,
        arg: Option<usize>,
        mut spec: fmtspec::Spec,
        with: &[V],
        next: &mut usize,
        span: Span,
    ) -> R<Option<(V, fmtspec::Spec)>> {
        let take = |i: usize| {
            with.get(i).cloned().ok_or_else(|| {
                format_error(
                    "the format text has more holes than `with` has members".into(),
                    span,
                )
            })
        };
        if spec.precision == Some(fmtspec::Count::Star) {
            // `.*`: the precision is the next member, before the value
            spec.precision = Some(fmtspec::Count::Index(*next));
            *next += 1;
        }
        let idx = match arg {
            Some(n) => n,
            None => {
                *next += 1;
                *next - 1
            }
        };
        let v = take(idx)?;
        let v = self.need(v, span)?;
        // a template that is a text writes the text it is (`templates.rs`)
        let v = self.as_text(v, span)?;
        for c in [&mut spec.width, &mut spec.precision].into_iter().flatten() {
            match c {
                fmtspec::Count::Lit(_) => {}
                fmtspec::Count::Index(i) => {
                    let n = take(*i)?;
                    let n = self.need(n, span)?;
                    match &n {
                        V::Val(Value::Num(r))
                            if crate::value::is_whole(r)
                                && !r.is_negative()
                                && r.numer() <= &BigInt::from(fmtspec::MAX_COUNT) =>
                        {
                            *c = fmtspec::Count::Lit(num_traits::ToPrimitive::to_usize(r.numer()).unwrap());
                        }
                        V::Val(_) | V::Struct(_) | V::List(_) | V::Gen(..) => {
                            return Err(format_error(
                                "a width or precision is a whole number from 0 to 65535 (as in Rust)".into(),
                                span,
                            ))
                        }
                        _ => return Ok(None),
                    }
                }
                fmtspec::Count::Name(n) => {
                    return Err(format_error(
                        format!("`{n}$` names a value, and `format` has its values in `with`: write its position, as `1$` (or write the text as `f\"…\"`)"),
                        span,
                    ))
                }
                fmtspec::Count::Star => {
                    return Err(format_error("`*` is a precision only".into(), span))
                }
            }
        }
        Ok(Some((v, spec)))
    }

    /// One value written as a hole with this spec says (its counts written out), as Rust's
    /// `format!` writes it. `None` when the value is not known.
    pub fn format_one(&mut self, v: &V, sp: &fmtspec::Spec, span: Span) -> R<Option<String>> {
        use fmtspec::{Count, Kind};
        let lit = |c: &Option<Count>| match c {
            Some(Count::Lit(n)) => Some(*n),
            _ => None,
        };
        let (width, prec) = (lit(&sp.width).unwrap_or(0), lit(&sp.precision));
        let kind = sp.kind;
        let upper = matches!(kind, Kind::UpperHex | Kind::DebugUpperHex | Kind::UpperExp);
        let numeric = matches!(v, V::Val(Value::Num(_) | Value::F64(_) | Value::F32(_)));
        let (mut sign, mut prefix) = ("", "");
        let body = if numeric {
            let s = if let Some(radix) = kind.radix() {
                let V::Val(Value::Num(r)) = v else {
                    return Err(format_error(
                        format!(
                            "`{{:{}}}` writes a whole number in base {radix}, not a float",
                            kind.text()
                        ),
                        span,
                    ));
                };
                if !crate::value::is_whole(r) {
                    return Err(format_error(
                        format!(
                            "`{{:{}}}` writes a whole number in base {radix}",
                            kind.text()
                        ),
                        span,
                    ));
                }
                if r.is_negative() {
                    return unsupported(
                        span,
                        "a negative number written in base 16, 8 or 2: Rust writes the bits of the integer that keeps it, which depend on its size",
                    );
                }
                if sp.alt {
                    prefix = match radix {
                        16 => "0x",
                        8 => "0o",
                        _ => "0b",
                    };
                }
                let d = r.numer().to_str_radix(radix);
                if upper {
                    d.to_uppercase()
                } else {
                    d
                }
            } else if matches!(kind, Kind::LowerExp | Kind::UpperExp) {
                fn exp<T: std::fmt::LowerExp + std::fmt::UpperExp>(
                    x: T,
                    upper: bool,
                    p: Option<usize>,
                ) -> String {
                    match (upper, p) {
                        (false, None) => format!("{x:e}"),
                        (false, Some(p)) => format!("{x:.p$e}"),
                        (true, None) => format!("{x:E}"),
                        (true, Some(p)) => format!("{x:.p$E}"),
                    }
                }
                match v {
                    V::Val(Value::Num(r)) if crate::value::is_whole(r) => {
                        let Some(i) = num_traits::ToPrimitive::to_i128(r.numer()) else {
                            return unsupported(span, "`{:e}` of a whole number beyond 128 bits");
                        };
                        exp(i, upper, prec)
                    }
                    V::Val(Value::Num(r)) => exp(
                        num_traits::ToPrimitive::to_f64(&**r).unwrap_or(f64::NAN),
                        upper,
                        prec,
                    ),
                    V::Val(Value::F64(f)) => exp(*f, upper, prec),
                    V::Val(Value::F32(f)) => exp(*f, upper, prec),
                    _ => unreachable!("a number"),
                }
            } else {
                let debug = kind.is_debug();
                match (v, prec) {
                    // a whole number is written as Rust writes an integer: a precision does
                    // not change it
                    (V::Val(Value::Num(r)), _) if crate::value::is_whole(r) => {
                        r.numer().to_string()
                    }
                    (V::Val(Value::Num(r)), Some(p)) => {
                        let f = num_traits::ToPrimitive::to_f64(&**r).unwrap_or(f64::NAN);
                        format!("{f:.p$}")
                    }
                    (V::Val(Value::F64(f)), Some(p)) => format!("{f:.p$}"),
                    (V::Val(Value::F32(f)), Some(p)) => format!("{f:.p$}"),
                    _ if debug => match self.debug_text(v, sp.alt, span)? {
                        Some(s) => s,
                        None => return Ok(None),
                    },
                    _ => match self.display_text(v, span)? {
                        Some(s) => s,
                        None => return Ok(None),
                    },
                }
            };
            match s.strip_prefix('-') {
                Some(rest) => {
                    sign = "-";
                    rest.to_string()
                }
                None => {
                    if sp.plus && s != "NaN" {
                        sign = "+";
                    }
                    s
                }
            }
        } else {
            if kind.radix().is_some() || matches!(kind, Kind::LowerExp | Kind::UpperExp) {
                if matches!(kind, Kind::DebugLowerHex | Kind::DebugUpperHex) {
                    return unsupported(span, "`{:x?}` of a value that is not a number");
                }
                if !self.known(v) {
                    return Ok(None);
                }
                return Err(format_error(
                    format!("`{{:{}}}` writes a number", kind.text()),
                    span,
                ));
            }
            if kind.is_debug() {
                match self.debug_text(v, sp.alt, span)? {
                    Some(s) => s,
                    None => return Ok(None),
                }
            } else {
                match (v, prec) {
                    (V::Val(Value::Str(s)), Some(p)) => s.chars().take(p).collect(),
                    _ => match self.display_text(v, span)? {
                        Some(s) => s,
                        None => return Ok(None),
                    },
                }
            }
        };
        let n = sign.chars().count() + prefix.chars().count() + body.chars().count();
        if n >= width {
            return Ok(Some(format!("{sign}{prefix}{body}")));
        }
        let pad = width - n;
        if sp.zero && numeric {
            // zeros after the sign and the `0x`, whatever the alignment, as in Rust
            let z: String = std::iter::repeat_n('0', pad).collect();
            return Ok(Some(format!("{sign}{prefix}{z}{body}")));
        }
        let a = sp.align.unwrap_or(if numeric { '>' } else { '<' });
        let (l, r) = match a {
            '<' => (0, pad),
            '>' => (pad, 0),
            _ => (pad / 2, pad - pad / 2),
        };
        let f = |k: usize| std::iter::repeat_n(sp.fill, k).collect::<String>();
        Ok(Some(format!("{}{sign}{prefix}{body}{}", f(l), f(r))))
    }
}

/// An error of a format text.
pub fn format_error(msg: String, span: Span) -> super::Error {
    super::Error::new("E-FORMAT", span, msg)
}

/// Whether an expression mentions any of these names (conservatively: a name anywhere in it,
/// even one an inner scope makes).
pub fn mentions(e: &ast::Expr, names: &BTreeSet<String>) -> bool {
    mentions_in(e, &|n| names.contains(n), 0)
}

/// `mentions`, with the names said by `is_one` (one of several sets, none of them copied).
pub fn mentions_any(e: &ast::Expr, is_one: &dyn Fn(&str) -> bool) -> bool {
    mentions_in(e, is_one, 0)
}

fn mentions_in(e: &ast::Expr, names: &dyn Fn(&str) -> bool, nested: u32) -> bool {
    use ast::ExprKind as K;
    let m = |x: &ast::Expr| mentions_in(x, names, nested);
    let inner = |x: &ast::Expr| mentions_in(x, names, nested + 1);
    match &e.kind {
        K::Name(n) => names(&n.name),
        // A shorthand inside nested braces (`{ text, with }`) reads the enclosing
        // fields. That dependency still makes its owner's result computed, not input.
        // A `^name` at this expression's own level refers outside the owner instead.
        K::Outer { name, up } => *up <= nested && names(&name.name),
        K::Number(_)
        | K::Text(_)
        | K::Regex(_)
        | K::Bool(_)
        | K::Any
        | K::Never
        | K::Id { .. }
        | K::Subject
        | K::FieldName(_) => false,
        K::Section(x) => m(x),
        K::Is { value, .. } => m(value),
        K::Field { base, .. } => m(base),
        K::Index { base, index } => m(base) || m(index),
        K::Slice { base, from, to } => {
            m(base) || from.as_ref().is_some_and(|x| m(x)) || to.as_ref().is_some_and(|x| m(x))
        }
        K::Range { from, to } => m(from) || to.as_ref().is_some_and(|x| m(x)),
        K::Neg(x) | K::Not(x) | K::In(x) => m(x),
        K::Bound { value, .. } => m(value),
        K::Binary { left, right, .. } => m(left) || m(right),
        K::List { items, rest } => items.iter().any(m) || rest.as_ref().is_some_and(|x| m(x)),
        K::Concat { parts, .. } => parts.iter().any(|p| m(p.inner())),
        K::Repeat { group, count } => m(group) || m(count),
        K::Struct { entries } => entries.iter().any(|en| match en {
            ast::Entry::Statement(s) => {
                inner(&s.right) || matches!(&s.left, ast::Left::Condition(c) if inner(c))
            }
            ast::Entry::Copy { from, .. } => inner(from),
            ast::Entry::Rule(r) => inner(&r.value),
        }),
        K::ListFor(f) | K::StructFor(f) => {
            inner(&f.body)
                || f.clauses.iter().any(|c| inner(&c.list))
        }
        K::Match { subject, arms } => m(subject) || arms.iter().any(|a| inner(&a.result)),
    }
}

/// What a field of a value of this kind is called here, when `name` is what other languages
/// call it, or how the same thing is written when it is not a field at all.
fn other_name_for_field(kind: &str, name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase().replace('_', "");
    let n = n.as_str();
    // on any kind of value
    match n {
        "tostring" | "string" | "str" | "tostr" | "show" => {
            return Some("a value is written as text by its `display` (for people) or `repr` (as written in the language), or in a hole: `f\"{x}\"` (section 10)");
        }
        "typeof" | "kind" | "class" if kind != "struct" => {
            return Some("the set a value is known to be in is what the REPL answers for its name; a check of your own is a condition you write, `Checked: { valid_if: value >= 0 }`");
        }
        _ => {}
    }
    Some(match (kind, n) {
        ("text", "length" | "size" | "count") => "the number of characters is the field `len`",
        ("list", "length" | "size") => "the number of members is the field `len` (and how many are equal to `x`, `xs.count[x]`)",
        ("set" | "map", "length" | "size" | "count") => "the number of members is the field `len`",
        ("struct", "length" | "size" | "count" | "len") => "a struct has no `len`: `[k for [k, _] in s.fields].len` counts its fields, and `Map` gives a value with entries a `len` (section 7)",
        ("list", "head") => "the first member of a list is its field `first`, and the others its `rest` (section 4)",
        ("list", "tail") => "the members after the first are the field `rest` (section 4)",
        ("list", "last") => "the last member is at position `len - 1`: `xs[xs.len - 1]`",
        ("list", "reverse") => "did you mean `reversed`?",
        ("list", "sort") => "did you mean `sorted`?",
        ("list", "sortby" | "sortbykey" | "sortedby") => "sorting by a key is `xs.sorted_by[key]`, with `key` a rule named first (`age[p: Person]: p.age;`)",
        ("list", "minby" | "minbykey" | "maxby" | "maxbykey") => "did you mean `min_by[key]` or `max_by[key]`?",
        ("list", "enumerate") => "did you mean `enumerated`?",
        ("list", "map" | "filter" | "each" | "foreach" | "flatmap" | "collect") => {
            "changing and choosing members is `for`: `[x * 2 for x in xs]`, `[x for x: > 1 in xs]` (section 7)"
        }
        ("list", "fold" | "reduce" | "foldl" | "foldr" | "scan") => {
            "carrying a value along a list is a list that mentions itself: `sums: [0, ..[sums[i] + xs[i] for i in 0..xs.len]];` (section 8)"
        }
        ("list", "contains" | "includes" | "has" | "member") => "whether a value is a member is `x is in xs` (section 5)",
        ("list", "isempty" | "empty") => "whether a list is empty is `xs is []`, or `xs.len == 0`",
        ("list", "unique" | "dedup" | "toset") => "the members of a list, each once, in order, are its field `distinct`",
        ("list", "join") => "texts are joined by the library's `join`: `(join: { parts: xs, by: \", \" }).text` (section 10)",
        ("list", "zip" | "zipped" | "zip_with") => "two lists side by side are the library's `zip`: `zip[{ left: xs, right: ys }]` (section 10)",
        ("list", "skip") => "the members after the first `n` are `xs.drop[n]`",
        ("text", "uppercase" | "toupper" | "touppercase" | "upcase") => "did you mean `upper`?",
        ("text", "lowercase" | "tolower" | "tolowercase" | "downcase") => "did you mean `lower`?",
        ("text", "strip") => "did you mean `trimmed`?",
        ("text", "replace") => "the library's `replace` does this: `(replace: { text: s, this: \"a\", with: \"b\" }).text_after` (section 10)",
        ("text", "startswith" | "hasprefix") => "a text's `starts_with` asks this: `s.starts_with[\"ab\"]` (section 10)",
        ("text", "endswith" | "hassuffix") => "a text's `ends_with` asks this: `s.ends_with[\"ab\"]` (section 10)",
        ("text", "contains" | "includes" | "has") => "a text's `contains` asks this: `s.contains[\"ab\"]` (section 10)",
        ("text", "first" | "rest" | "head" | "tail" | "last" | "reversed" | "sorted" | "characters" | "bytes" | "codepoints") => {
            "a text is not a list: its characters are the list `chars`, as in `s.chars[0]` (section 7)"
        }
        ("text", "toint" | "parse" | "parseint" | "tonumber" | "integer") => "the number a text spells is its member `number`, which is the number or `None`",
        ("text", "splitlines") => "did you mean `lines`?",
        ("text", "isempty" | "empty") => "whether a text is empty is `s == \"\"`, or `s.len == 0`",
        ("number", "tofloat" | "asfloat" | "float" | "double" | "float32") => "the `F64` nearest a number (Rust's `f64`) is its field `f64`, and the `F32` its `f32` (section 2)",
        ("number", "int" | "toint" | "trunc" | "truncate" | "integer") => "a number is made whole by `floor`, `ceil` or `round` (section 10)",
        ("number", "sqrt" | "pow" | "exp" | "ln" | "log" | "sin" | "cos" | "tan") => {
            "the library has no such field: a number has `abs`, `floor`, `ceil`, `round`, `binary`, `decimal`, `f64` and `f32` (section 10). A Rust function can be named with `extern` (section 12)"
        }
        ("number", "neg" | "negate") => "the number with the other sign is `-x`",
        ("struct" | "map", "keys" | "names") => "the names of a struct's fields are `[k for [k, _] in s.fields]`, the keys of its entries `[k for [k, _] in s]`, and `Map` gives a value with entries its `keys` (section 10)",
        ("struct" | "map", "values") => "the values of a struct's fields are `[v for [_, v] in s.fields]`, of its entries `[v for [_, v] in s]` (section 10)",
        ("struct" | "map", "items" | "pairs" | "data") => "a struct's fields as `[name, value]` pairs are `[[k, v] for [k, v] in s.fields]`, its entries `[[k, v] for [k, v] in s]` (section 10)",
        ("struct" | "map", "get") => "an entry is read with brackets, `m[k] or d`, and a field by a name worked out with `s.fields[k] or d` (OPEN_QUESTIONS 159)",
        _ => return None,
    })
}

/// The name in `names` closest to `name` by edits, when it is close enough to be a slip.
pub(super) fn closest<'a>(name: &str, names: &'a [String]) -> Option<&'a str> {
    fn dist(a: &str, b: &str) -> usize {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut prev = row[0];
            row[0] = i;
            for j in 1..=b.len() {
                let cur = row[j];
                row[j] = (row[j] + 1)
                    .min(row[j - 1] + 1)
                    .min(prev + usize::from(a[i - 1] != b[j - 1]));
                prev = cur;
            }
        }
        row[b.len()]
    }
    let limit = ((name.chars().count() + 2) / 3).max(1);
    names
        .iter()
        .map(|n| (dist(name, n), n))
        .filter(|(d, _)| *d <= limit)
        // two edits away is a slip only when it starts the same way: `point` is not `join`
        .filter(|(d, n)| *d <= 1 || n.chars().next() == name.chars().next())
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n.as_str())
}
