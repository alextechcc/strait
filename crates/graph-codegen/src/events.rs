//! A program on events written as Rust (`DESIGN_EVENTS.md`; the hand-written targets are
//! `tests/targets/events/`, and their README's "Targets for the new design" lists the rules
//! N1–N10 this follows): one `App` that Rust makes with `App::new()` (which hands in `Start`)
//! and hands one event at a time with `app.handle(e)`, an `enum In` with a variant per input,
//! an `enum Out` of what is sent to things outside the program, and what is kept of each
//! input, updated in place.
//!
//! The rules, none of them about a particular program or name:
//!
//! - **Inputs** (N1). A field of a thing (a statement no other narrows, made with an `id` of
//!   its own) that is a list of events nothing gives (`steps: [OnClick; _]`), and a statement
//!   whose value is such a list (a topic, `notices: [Notice; _]`), are inputs. The runtime's
//!   own topics (`start`, `runs`) are inputs Rust does not hand into.
//! - **What is kept** (N3, the keep policy) follows from how each value reads an input:
//!   `xs.len` is a count, `xs is [.., P, ..]` a `bool` set once, `xs[0..n]` a window of the
//!   newest `n`, and a `match` on the list that looks only at its newest member (`[e, ..]`,
//!   `[]`, `_`) the value it gives, worked out again as each event arrives. A rule over lists
//!   read at an input (`monitor[means]`, a `match` on its key whose arm for one more member
//!   reads the rule at `rest`) is the same `match`: its member at `rest` is the value as it was
//!   kept before the event, so the fold is never worked out again. Everything else is worked
//!   out where it is read.
//! - **`EventMapping`** (N5, found as the runtime finds it: by its literal in the library) is
//!   written in the arm of its `each`'s input, after that input's updates (its `event`, `each[0]`,
//!   is the handed-in event there); what it sends goes where its
//!   `to` says (N4): into an input, which is that input's arm written in place, or outside, an
//!   `Out`; a `to` chosen at run time is a `match` on the `Entity`.
//! - **The watches** (N7): a handler that hears `Changed: { watched: v }` is handed the change at
//!   the end of `handle`, when `v` worked out now is not what it was at the start of the run
//!   (read from what is kept: nothing is stored for it).
//! - **`new()`** does the first look with every value known when compiling, so what it sends
//!   and what is kept after it are constants; a kept `Option` that is never `None` after it is
//!   kept as its inner value.
//! - **The library's definitions are found by what they are, never by their spelling**
//!   (CLAUDE.md): the rates a handler may write are the fields `EventHandler`'s own `rates`
//!   walks it for, each lowered by what the definition its `rate` narrows holds
//!   (`RateDef`, `RateShape`): the request a rate with a timer sends and the answer it hears
//!   are the kinds its definition sends and hears; `Changed` is the kind made with its
//!   literal; a set of values (not a value) is a statement that writes one (`library_sets`).
//!   What the runtime itself acts on (`EventHandler`, `Changed`, `Entity`,
//!   `Host`, a page's `BrowserPage`) is found by its literal, as the evaluator finds it
//!   (OPEN_QUESTIONS 128).
//! - **Values known when compiling** (N6) are literals, or `const`s where they are an
//!   instance's fields (named for the field).
//! - **Kept structs and lists** (`lists`, README R7–R10): a kept struct is one kept value per
//!   field, a kept list a `Vec` stepped in place, and rows made from its members that list.

use graph_compiler::Error;
use graph_syntax::book as ast;
use proc_macro2::{Delimiter, Group, Ident, Literal, Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

mod lists;
mod page;
mod rows;

type R<T> = Result<T, Error>;

fn sp() -> Span {
    Span::call_site()
}

/// Whether `GRAPH_APP_TRACE` asks for a trace (read once: `field` asks at every field).
pub(crate) fn trace_on() -> bool {
    thread_local!(static ON: bool = std::env::var_os("GRAPH_APP_TRACE").is_some());
    ON.with(|b| *b)
}

fn not_built<T>(what: impl Into<String>) -> R<T> {
    let what = what.into();
    if trace_on() {
        let fields = TRACE_FIELDS.with(|t| t.borrow().join(" / "));
        eprintln!("NOT BUILT: {what}\n  in {fields}\n{}", std::backtrace::Backtrace::force_capture());
    }
    Err(Error::new("E-UNSUPPORTED", sp(), format!("not built yet in the Rust of a program on events: {what}")))
}

thread_local! {
    /// The fields being worked out, for `GRAPH_APP_TRACE`.
    static TRACE_FIELDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn camel(s: &str) -> String {
    graph_compiler::book::lower::upper_camel(s)
}

/// A kind's name as a method's: `TooHot` is `too_hot`.
fn snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A name of the program as Rust writes it: a keyword raw (`r#type`), and the four `r#`
/// cannot take with a `_` after them (`self_`), as `post::raw_program_keywords` writes them.
fn ident(name: &str) -> Ident {
    match name {
        "self" | "Self" | "super" | "crate" => Ident::new(&format!("{name}_"), sp()),
        n if graph_compiler::rust_keyword(n) => Ident::new_raw(n, sp()),
        n => Ident::new(n, sp()),
    }
}

fn key<T>(x: &T) -> usize {
    x as *const T as usize
}


// ---------------------------------------------------------------- the program as written

/// A kind of event: a statement whose value is a struct literal with an id of its own.
struct KindDef<'a> {
    name: &'a str,
    /// Written in the program (not the library): one of `Event`'s kinds.
    user: bool,
    /// Its fields but `id`, each with the set it is written with.
    fields: Vec<(&'a str, &'a ast::Expr)>,
    /// Declared by a library with a Rust side (a `Host`): the crate's type (`knob::Turned`),
    /// not generated.
    rust: Option<String>,
}

/// A library's host (`device: Host: { rust: "knob::DeviceApp", things: Knob, events:
/// KnobEvent, commands: SetLed }`): the generator implements its trait for the program.
struct HostDef<'a> {
    /// The statement's name: the method of the trait, and the name of the command sink.
    name: &'a str,
    /// The trait's path (the library's kinds are in its crate, next to it).
    rust: String,
    /// The literals of the things' definitions (`Knob`; `Element | VoidElement`).
    things: Vec<usize>,
    /// The events' Rust type (`knob::KnobEvent`) and the commands' (`knob::SetLed`).
    events: String,
    commands: String,
    /// The kinds of its commands.
    command_kinds: Vec<usize>,
}

/// A rate a handler may write, read from the library's `EventHandler` (never by its
/// spelling): the field its `rates` walks the handler for (`quiet`), and what the definition
/// its `rate` narrows for that field (`Debounced`) holds, which says how it is lowered.
#[derive(Clone)]
struct RateDef<'a> {
    field: &'a str,
    shape: RateShape,
}

#[derive(Clone)]
enum RateShape {
    /// The definition holds a handler that asks a thing outside the program for an answer
    /// (`Debounced`'s `wake`): the kind it asks with (`TickRequest`), the field of that kind
    /// beside its address, which carries the rate's number (`ms`), and the kind the
    /// definition hears back (the member of its list of events: `Tick`).
    Quiet { request: usize, number: String, answer: usize },
    /// The definition holds a rule over the list of events that reads itself one member back,
    /// reading a field of each (`Throttled`, by `time_ms`).
    AtMost { time: String },
    /// Neither: the events in groups of the rate's number (`Batched`).
    Groups,
}

struct Model<'a> {
    /// The program as written (its `include`s read in place): what the postlude's passes read.
    program: &'a ast::Program,
    /// The program's statements, in order.
    order: Vec<&'a ast::Statement>,
    user: HashMap<&'a str, Vec<&'a ast::Statement>>,
    lib: HashMap<&'a str, Vec<&'a ast::Statement>>,
    /// The library's literals the runtime knows: `EventMapping`, `Entity`, `format`, `same`.
    lit_map: usize,
    /// `EventHandler`: a thing that takes events (the kinds its arms name, `event`) and sends (`send`),
    /// stepping over its `events`; and `Changed`, the kind that says a watched value changed.
    lit_handler: usize,
    lit_changed: usize,
    /// The kind of event whose literal is `lit_changed` (the program's own copy of it is not).
    changed: Option<usize>,
    /// Every handler's first event (`Init`), the kind its `event` is before any step: the one
    /// `EventHandler`'s `event` names beside what the handler takes (`event: Init | taken`).
    init: Option<usize>,
    lit_entity: usize,
    lit_format: usize,
    lit_template: usize,
    lit_same: usize,
    /// `BrowserPage`: a page shown in a browser, lowered by `page`.
    lit_page: usize,
    /// The names other statements narrow: definitions, not values.
    narrowed: HashSet<String>,
    tags: Vec<&'a str>,
    tag_of: HashMap<&'a str, usize>,
    kinds: Vec<KindDef<'a>>,
    kind_of: HashMap<&'a str, usize>,
    /// Things outside the program (an `Entity` with no input), and whether the program names
    /// them (not the library).
    outside: Vec<(&'a str, bool)>,
    outside_of: HashMap<&'a str, usize>,
    /// Topics: statements whose value is a list of events (`notices: [Notice; _]`), and whether
    /// the runtime adds to them (the library's).
    topics: Vec<(&'a str, &'a ast::Expr, bool)>,
    topic_of: HashMap<&'a str, usize>,
    /// The hosts of the libraries the program includes, and the named sets of their kinds
    /// (`KnobEvent`), each the crate's type.
    hosts: Vec<HostDef<'a>>,
    host_sets: HashMap<&'a str, (String, Vec<usize>)>,
    /// The rates a handler may write, read from `EventHandler`'s definition.
    rates: Vec<RateDef<'a>>,
    /// The library's names of sets of values, not values (`Str`, `Int32`, `Event`, `F64`):
    /// the language's own sets, and each library statement whose value writes a set (`sets`).
    sets: HashSet<&'a str>,
    /// The members every struct has that are the struct itself (`self`, by the prelude's
    /// `(s: {}).self: s;`, OPEN_QUESTIONS 149): read from the statements, never by spelling.
    itself: HashSet<&'a str>,
    /// The program's own sets of texts (`Filter: in ["all", "active", "completed"]`), each its
    /// texts in the order written: a value of one is a generated `enum`.
    text_sets: Vec<(&'a str, Vec<String>)>,
    /// The names the language's own library (the prelude) says, and the literals of its
    /// definitions: a name a pattern in one of them reads is one of these (it does not see
    /// the program or the files the program includes).
    prelude_names: HashSet<&'a str>,
    prelude_lits: HashSet<usize>,
    /// Every statement, the program's then the library's (the files it includes among them),
    /// with whether it is the library's: what the operator tables' rules are found in.
    every: Vec<(&'a ast::Statement, bool)>,
    /// The literals of the library's definitions a statement of the program narrows (`log:
    /// FileLines: { … }`): their fields name what is kept of them, as the program's own do.
    narrowed_lits: HashSet<usize>,
    /// Expressions the generator writes from the program's text, kept as long as the model:
    /// what a handler takes, the sets its arms name (`takes`).
    made: RefCell<Vec<Box<ast::Expr>>>,
}

fn statements<'a>(items: &'a [ast::Item], out: &mut Vec<&'a ast::Statement>) {
    for it in items {
        match it {
            ast::Item::Statement(s) => out.push(s),
            ast::Item::Scope(sc) => statements(&sc.items, out),
            _ => {}
        }
    }
}

/// The first struct literal written at the top of a definition (`Door: EventHandler: { … }`).
fn first_literal(e: &ast::Expr) -> Option<&ast::Expr> {
    match &e.kind {
        ast::ExprKind::Struct { .. } => Some(e),
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => first_literal(right).or_else(|| first_literal(left)),
        _ => None,
    }
}

/// Whether a literal writes an id of its own: `{ id }`, `{ id: id[k] }`.
fn own_id(lit: &ast::Expr) -> bool {
    let ast::ExprKind::Struct { entries } = &lit.kind else { return false };
    entries.iter().any(|en| match en {
        ast::Entry::Statement(st) => {
            st.left.as_name().is_some_and(|n| n.name == "id")
                && match &st.right.kind {
                    ast::ExprKind::Id { .. } => true,
                    ast::ExprKind::Index { base, .. } => matches!(base.kind, ast::ExprKind::Id { .. }),
                    _ => false,
                }
        }
        _ => false,
    })
}

/// The member set of a list of events written `[M; _]`.
fn list_set(e: &ast::Expr) -> Option<&ast::Expr> {
    match &e.kind {
        ast::ExprKind::Repeat { group, count } if matches!(count.kind, ast::ExprKind::Any) => match &group.kind {
            ast::ExprKind::List { items, rest: None } if items.len() == 1 => Some(&items[0]),
            _ => None,
        },
        _ => None,
    }
}

/// The pattern a part of a `for` names its member with: `s` of `s: K in xs` (written as a walk
/// of fields, `[s, K]`, with the member narrowed to `K`), else its pattern.
fn clause_name(c: &ast::Clause) -> &ast::Pattern {
    match (&c.pattern.kind, &c.member) {
        (ast::PatternKind::List { items, rest: None }, Some(_)) if c.fields && items.len() == 2 => &items[0],
        _ => &c.pattern,
    }
}

/// A second part of a `for` that gives the member or nothing (`keep in match … { "" => [], _
/// => [s] }`): a name or `_` over a list it works out.
/// A `Bool` a `match` chooses by known arms (`match flag { true => true, false => false }`):
/// the value matched, its negation, or the test of the arms that give `true`.
fn bool_cases<'a>(scrut: &TokenStream, arms: &[(TokenStream, bool)]) -> V<'a> {
    if arms.iter().all(|(_, b)| *b == arms[0].1) {
        return V::Bool(arms[0].1);
    }
    let pats: Vec<String> = arms.iter().map(|(p, _)| p.to_string()).collect();
    let by_bool = pats.iter().all(|p| p == "true" || p == "false" || p == "_");
    if by_bool {
        // (on a `bool`: the arm `true` takes, or the one `_` stands for)
        let when_true = arms.iter().find(|(p, _)| p.to_string() == "true").or_else(|| arms.iter().find(|(p, _)| p.to_string() == "_")).map(|(_, b)| *b);
        return match when_true {
            Some(true) => V::rust(scrut.clone(), Ty::Bool),
            _ => V::rust(quote!(!#scrut), Ty::Bool),
        };
    }
    // the arms before the first `_` that give `true`, where `_` gives `false`
    let last = arms.iter().position(|(p, _)| p.to_string() == "_");
    let (yes, rest_true) = match last {
        Some(n) => (arms[..n].iter().filter(|(_, b)| *b).map(|(p, _)| p.clone()).collect::<Vec<_>>(), arms[n].1),
        None => (arms.iter().filter(|(_, b)| *b).map(|(p, _)| p.clone()).collect(), false),
    };
    if rest_true {
        let no: Vec<TokenStream> = arms[..last.unwrap()].iter().filter(|(_, b)| !*b).map(|(p, _)| p.clone()).collect();
        return V::rust(quote!(!matches!(#scrut, #(#no)|*)), Ty::Bool);
    }
    V::rust(quote!(matches!(#scrut, #(#yes)|*)), Ty::Bool)
}

/// A choice whose arms choose again by the same `match` (`match left { 0 => match left { 0 =>
/// "a", _ => "b" }, _ => … }`): each arm the inner one of the same pattern takes.
fn flat_cases<'a>(c: Cases<'a>) -> V<'a> {
    let scrut = c.scrut.to_string();
    let arms = c
        .arms
        .into_iter()
        .map(|(p, v)| {
            let v = match &v {
                V::Cases(inner) if inner.scrut.to_string() == scrut => inner.arms.iter().find(|(q, _)| q.to_string() == p.to_string()).map_or(v.clone(), |(_, x)| x.clone()),
                _ => v,
            };
            (p, v)
        })
        .collect();
    V::Cases(Rc::new(Cases { scrut: c.scrut, arms, bind: c.bind }))
}

/// A choice (`match`, nested or not) of known texts, none empty and none to escape in HTML,
/// as Rust: the text it chooses, lent (`match left { 1 => "item", _ => "items" }`).
fn texts_choice(v: &V<'_>) -> Option<TokenStream> {
    match v {
        V::Text(t) if !t.is_empty() && !t.contains(['&', '<', '>', '"']) => {
            let l = Literal::string(t);
            Some(quote!(#l))
        }
        V::Cases(c) => {
            let scrut = &c.scrut;
            let mut arms = Vec::new();
            for (p, x) in &c.arms {
                arms.push((strip_binding(p), texts_choice(x)?));
            }
            // (a test and the other arm: `if`, as a Rust programmer writes it)
            if let [(p0, x0), (p1, x1)] = arms.as_slice() {
                let other = p1.to_string() == "_" || p0.to_string() == "true" && p1.to_string() == "false";
                if other {
                    let c = choice_cond(scrut, p0);
                    let starts_if = matches!(x1.clone().into_iter().next(), Some(TokenTree::Ident(i)) if i == "if");
                    return Some(if starts_if { quote!(if #c { #x0 } else #x1) } else { quote!(if #c { #x0 } else { #x1 }) });
                }
            }
            let arms = arms.iter().map(|(p, x)| quote!(#p => #x,));
            Some(quote!(match #scrut { #(#arms)* }))
        }
        _ => None,
    }
}

/// The test that `scrut` fits the pattern `p` (of a `match` of two arms, the second the rest):
/// `c`, `!c`, `xs.is_empty()`, `n == 0`, else `matches!`.
fn choice_cond(scrut: &TokenStream, p: &TokenStream) -> TokenStream {
    if let Some(c) = bool_condition(scrut, p) {
        return c;
    }
    let literal = matches!(p.clone().into_iter().collect::<Vec<_>>().as_slice(), [TokenTree::Literal(_)]);
    if !literal {
        return quote!(matches!(#scrut, #p));
    }
    // (`(xs.len() as i64) == 0`: `xs.is_empty()`)
    if p.to_string() == "0" {
        if let [TokenTree::Group(g)] = scrut.clone().into_iter().collect::<Vec<_>>().as_slice() {
            let v: Vec<TokenTree> = g.stream().into_iter().collect();
            let n = v.len();
            if n > 5 && g.delimiter() == Delimiter::Parenthesis {
                if let (TokenTree::Punct(d), TokenTree::Ident(l), TokenTree::Group(e), TokenTree::Ident(a), TokenTree::Ident(_)) = (&v[n - 5], &v[n - 4], &v[n - 3], &v[n - 2], &v[n - 1]) {
                    if d.as_char() == '.' && l == "len" && e.delimiter() == Delimiter::Parenthesis && e.stream().is_empty() && a == "as" {
                        let base: TokenStream = v[..n - 5].iter().cloned().collect();
                        return quote!(#base.is_empty());
                    }
                }
            }
        }
    }
    quote!(#scrut == #p)
}

/// A known value as a text to tell values apart by.
fn known_text(v: &V<'_>) -> String {
    match v {
        V::Int(n, _) => format!("int {n}"),
        V::Float(f, _) => format!("float {f}"),
        V::Ratio(n, d) => format!("ratio {n}/{d}"),
        V::Text(t) => format!("text {t:?}"),
        V::Bool(b) => format!("bool {b}"),
        V::NoneV => "none".into(),
        V::Tag(t) => format!("tag {t}"),
        V::Kind(k) => format!("kind {k}"),
        V::Outside(o) => format!("outside {o}"),
        V::List(l) => format!("[{}]", l.iter().map(known_text).collect::<Vec<_>>().join(", ")),
        _ => "?".into(),
    }
}

fn keep_clause(c: &ast::Clause) -> bool {
    !c.fields && c.member.is_none() && matches!(c.pattern.kind, ast::PatternKind::Name(_) | ast::PatternKind::Any)
}

/// The texts of a set written `in ["a", "b"]`: a closed choice of texts.
fn text_set(e: &ast::Expr) -> Option<Vec<String>> {
    let ast::ExprKind::In(list) = &e.kind else { return None };
    let ast::ExprKind::List { items, rest: None } = &list.kind else { return None };
    let texts: Vec<String> = items
        .iter()
        .filter_map(|x| match &x.kind {
            ast::ExprKind::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    (!texts.is_empty() && texts.len() == items.len()).then_some(texts)
}

fn lib_stmts<'a>(lib: &HashMap<&'a str, Vec<&'a ast::Statement>>) -> Vec<&'a ast::Statement> {
    let mut v: Vec<&ast::Statement> = lib.values().flatten().copied().collect();
    v.sort_by_key(|s| key(*s));
    v
}

fn narrowed_in(e: &ast::Expr, out: &mut HashSet<String>) {
    e.each(&mut |x| {
        if let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &x.kind {
            for side in [left, right] {
                if let ast::ExprKind::Name(n) = &side.kind {
                    out.insert(n.name.to_string());
                }
            }
        }
    });
}

/// The library's names of sets of values, not values, found from their statements (never by
/// their spelling), worked out until no more are found: the language's own sets (`Str`,
/// `Number`, `Id`), a name the library keeps in a Rust type of its own, which only a set of
/// values is (`F64.build.rust: "f64";`, `Int32.build.rust: "i32";`), and a statement whose
/// value writes a set (`writes_set`).
fn library_sets<'a>(lib: &[&'a ast::Statement]) -> HashSet<&'a str> {
    let mut sets: HashSet<&'a str> = graph_compiler::book::definition::SETS.iter().copied().collect();
    let kept = graph_compiler::book::library::rust_types();
    for st in lib {
        if let Some(n) = st.left.as_name() {
            if kept.contains_key(n.name.as_str()) {
                sets.insert(n.name.as_str());
            }
        }
    }
    loop {
        let before = sets.len();
        for st in lib {
            let Some(n) = st.left.as_name() else { continue };
            if !sets.contains(n.name.as_str()) && writes_set(&st.right, &sets) {
                sets.insert(n.name.as_str());
            }
        }
        if sets.len() == before {
            return sets;
        }
    }
}

/// Whether a library statement's value is a set of values: `_`, a list of any length, a
/// choice (`Bool: true | false`), a set's name (`Rational: Number`); a set narrowed by tests
/// and by givens (`Int: Rational: % 1 == 0`, `Int8: Int: Within: { lo: -128, hi: 127 }`), not
/// by a struct that adds fields (`Host: Entity: { rust: Str, … }` is a struct); a struct whose
/// `id` is any id (`Event: { id: Id }`); and a struct with an id of its own some of whose fields
/// are sets and some worked out (one whose fields are all sets or names of sets is a kind of
/// event, `Click: { id, target: Target, time_ms: Int64 }`; `F64: { id, holds: Float64 | … }`
/// is that shape too, and is a set because the library keeps it in a Rust type,
/// `library_sets`).
fn writes_set(e: &ast::Expr, sets: &HashSet<&str>) -> bool {
    let set = |e: &ast::Expr| is_set(e, sets);
    match &e.kind {
        ast::ExprKind::Struct { entries } => {
            let fields: Vec<(&str, &ast::Expr)> = entries
                .iter()
                .filter_map(|en| match en {
                    ast::Entry::Statement(s) => s.left.as_name().map(|n| (n.name.as_str(), &s.right)),
                    _ => None,
                })
                .collect();
            if own_id(e) {
                // (a field narrowed to a name is a set of the values it names: `target: Target`)
                let open = fields.iter().any(|(f, v)| *f != "id" && set(v));
                let worked = fields.iter().any(|(f, v)| *f != "id" && !set(v) && !matches!(v.kind, ast::ExprKind::Name(_)));
                open && worked
            } else {
                fields.iter().any(|(f, v)| *f == "id" && set(v))
            }
        }
        ast::ExprKind::Binary { op: ast::BinOp::Both, .. } => {
            let mut parts = Vec::new();
            flatten_both(e, &mut parts);
            set(parts[0])
                && parts[1..].iter().all(|p| match &p.kind {
                    ast::ExprKind::Struct { entries } => !own_id(p) && entries.iter().all(|en| matches!(en, ast::Entry::Statement(s) if !set(&s.right))),
                    _ => true,
                })
        }
        _ => set(e),
    }
}

impl<'a> Model<'a> {
    fn new(program: &'a ast::Program, lib: &'a ast::Program) -> Model<'a> {
        // the program's own statements: the root's, or, for a root that only includes a file
        // (and says settings of its names, `initial_current.build.visible: true;`), that
        // file's; the files they include are read as the library is
        let mut order = Vec::new();
        let mut lib_order = Vec::new();
        let settings = graph_compiler::book::library::library_properties();
        let says_setting = |s: &ast::Statement| s.condition_path().is_some_and(|(_, f)| settings.iter().any(|q| *q == f[0].name));
        let own_root = program.items.iter().any(|i| matches!(i, ast::Item::Statement(s) if !says_setting(s)));
        for it in &program.items {
            match it {
                ast::Item::Statement(s) => order.push(s),
                ast::Item::Scope(sc) if !own_root => {
                    for x in &sc.items {
                        match x {
                            ast::Item::Statement(s) => order.push(s),
                            ast::Item::Scope(inner) => statements(&inner.items, &mut lib_order),
                            _ => {}
                        }
                    }
                }
                ast::Item::Scope(sc) => statements(&sc.items, &mut lib_order),
                _ => {}
            }
        }
        statements(&lib.items, &mut lib_order);
        let mut user: HashMap<&str, Vec<&ast::Statement>> = HashMap::new();
        for st in &order {
            if let Some(n) = st.left.as_name() {
                user.entry(n.name.as_str()).or_default().push(st);
            }
        }
        let mut libm: HashMap<&str, Vec<&ast::Statement>> = HashMap::new();
        for st in &lib_order {
            if let Some(n) = st.left.as_name() {
                libm.entry(n.name.as_str()).or_default().push(st);
            }
        }
        let lit_of = |name: &str| -> usize { libm.get(name).and_then(|v| v.iter().find_map(|st| first_literal(&st.right))).map(key).unwrap_or(0) };
        let every: Vec<(&ast::Statement, bool)> = order.iter().map(|s| (*s, false)).chain(lib_order.iter().map(|s| (*s, true))).collect();
        let mut m = Model {
            program,
            lit_map: lit_of("EventMapping"),
            lit_handler: lit_of("EventHandler"),
            lit_changed: lit_of("Changed"),
            changed: None,
            init: None,
            lit_entity: lit_of("Entity"),
            lit_format: lit_of("format"),
            lit_template: lit_of("Template"),
            lit_same: lit_of("same"),
            lit_page: lit_of("BrowserPage"),
            order,
            user,
            lib: libm,
            narrowed: HashSet::new(),
            tags: Vec::new(),
            tag_of: HashMap::new(),
            kinds: Vec::new(),
            kind_of: HashMap::new(),
            outside: Vec::new(),
            outside_of: HashMap::new(),
            topics: Vec::new(),
            topic_of: HashMap::new(),
            hosts: Vec::new(),
            host_sets: HashMap::new(),
            rates: Vec::new(),
            sets: HashSet::new(),
            itself: HashSet::new(),
            text_sets: Vec::new(),
            prelude_names: HashSet::new(),
            prelude_lits: HashSet::new(),
            narrowed_lits: HashSet::new(),
            made: RefCell::new(Vec::new()),
            every,
        };
        {
            let mut prelude = Vec::new();
            statements(&lib.items, &mut prelude);
            for st in prelude {
                if let Some(n) = st.left.as_name() {
                    m.prelude_names.insert(n.name.as_str());
                }
                if let Some(l) = first_literal(&st.right) {
                    m.prelude_lits.insert(key(l));
                }
            }
        }
        for st in m.order.clone() {
            narrowed_in(&st.right, &mut m.narrowed);
        }
        // (the library's own handler definitions only: not a file the program includes, whose
        // definitions, an element's or a page's, keep their names as before)
        {
            let mut own = Vec::new();
            statements(&lib.items, &mut own);
            for st in own {
                let Some(n) = st.left.as_name() else { continue };
                if !m.narrowed.contains(n.name.as_str()) || m.user.contains_key(n.name.as_str()) || !m.chain_has(&st.right, m.lit_handler, true, 0) {
                    continue;
                }
                if let Some(l) = first_literal(&st.right) {
                    m.narrowed_lits.insert(key(l));
                }
            }
        }
        m.sets = library_sets(&lib_order);
        m.itself = members_itself(&lib.items);
        // the program's own sets of texts, written with `in` (a set, not a value)
        for st in m.order.clone() {
            let Some(n) = st.left.as_name() else { continue };
            if let Some(texts) = text_set(&st.right) {
                if !m.text_sets.iter().any(|(x, _)| *x == n.name) {
                    m.sets.insert(n.name.as_str());
                    m.text_sets.push((n.name.as_str(), texts));
                }
            }
        }
        for (stmts, is_lib) in [(m.order.clone(), false), (lib_order, true)] {
            for st in stmts {
                let Some(n) = st.left.as_name() else { continue };
                let name = n.name.as_str();
                if is_lib && m.user.contains_key(name) {
                    continue;
                }
                if m.tag_of.contains_key(name) || m.kind_of.contains_key(name) || m.outside_of.contains_key(name) || m.topic_of.contains_key(name) || (is_lib && m.sets.contains(name)) {
                    continue;
                }
                match &st.right.kind {
                    ast::ExprKind::Id { .. } => {
                        m.tag_of.insert(name, m.tags.len());
                        m.tags.push(name);
                    }
                    ast::ExprKind::Struct { entries } if own_id(&st.right) && !entries.iter().any(|e| matches!(e, ast::Entry::Statement(s) if s.left.as_name().is_some_and(|f| f.name != "id") && list_set(&s.right).is_some())) => {
                        let fields = entries
                            .iter()
                            .filter_map(|en| match en {
                                ast::Entry::Statement(s) => s.left.as_name().filter(|f| f.name != "id").map(|f| (f.name.as_str(), &s.right)),
                                _ => None,
                            })
                            .collect();
                        if key(&st.right) == m.lit_changed {
                            m.changed = Some(m.kinds.len());
                        }
                        m.kind_of.insert(name, m.kinds.len());
                        m.kinds.push(KindDef { name, user: !is_lib, fields, rust: None });
                    }
                    ast::ExprKind::Binary { op: ast::BinOp::Both, .. } if first_literal(&st.right).is_some_and(own_id) && m.chain_has(&st.right, m.lit_entity, is_lib, 0) => {
                        m.outside_of.insert(name, m.outside.len());
                        m.outside.push((name, !is_lib));
                    }
                    _ => {}
                }
            }
        }
        // a topic: a statement whose value is a list of events
        for (stmts, is_lib) in [(m.order.clone(), false), (lib_stmts(&m.lib), true)] {
            for st in stmts {
                let Some(n) = st.left.as_name() else { continue };
                let name = n.name.as_str();
                if (is_lib && m.user.contains_key(name)) || m.topic_of.contains_key(name) {
                    continue;
                }
                if let Some(member) = list_set(&st.right) {
                    if m.events_set(member) {
                        m.topic_of.insert(name, m.topics.len());
                        m.topics.push((name, member, is_lib));
                    }
                }
            }
        }
        m.find_hosts();
        // (the first event before the rates: a rate's handler says what it hears back beside
        // it, `event: Init | Tick`)
        m.init = m.first_event();
        m.rates = m.handler_rates();
        m
    }

    /// The kind `EventHandler`'s `event` names beside the value the runtime gives it (`event:
    /// Init | taken`): its first event.
    fn first_event(&self) -> Option<usize> {
        let ast::ExprKind::Struct { entries } = &self.lib_stmts_of_literal(self.lit_handler)?.kind else { return None };
        let right = entries.iter().find_map(|e| match e {
            ast::Entry::Statement(s) if s.left.as_name().is_some_and(|n| n.name == "event") => Some(&s.right),
            _ => None,
        })?;
        let ast::ExprKind::Binary { op: ast::BinOp::Either, left, .. } = &right.kind else { return None };
        let ast::ExprKind::Name(n) = &left.kind else { return None };
        self.kind_of.get(n.name.as_str()).copied()
    }

    /// The rates a handler may write, read from `EventHandler`'s definition: its walk of
    /// itself for each rate's field (`rates: [[ms for ["quiet", ms] in h], …]`), and the
    /// definition its `match` on that walk narrows for each (`[[ms], [], []] => Debounced: …`),
    /// whose shape says how the rate is lowered (`rate_shape`).
    fn handler_rates(&self) -> Vec<RateDef<'a>> {
        let Some(handler) = self.lib_stmts_of_literal(self.lit_handler) else { return Vec::new() };
        let ast::ExprKind::Struct { entries } = &handler.kind else { return Vec::new() };
        let stmts: Vec<&'a ast::Statement> = entries
            .iter()
            .filter_map(|e| match e {
                ast::Entry::Statement(s) => Some(&**s),
                _ => None,
            })
            .collect();
        // the walk: a list of walks of the handler's fields, each for the field of one name
        let walked = |e: &'a ast::Expr| -> Option<&'a str> {
            let ast::ExprKind::ListFor(f) = &e.kind else { return None };
            let [c] = f.clauses.as_slice() else { return None };
            let ast::PatternKind::List { items, .. } = &c.pattern.kind else { return None };
            match items.first().map(|p| &p.kind) {
                Some(ast::PatternKind::Test(t)) if !c.fields => match &t.kind {
                    ast::ExprKind::Text(name) => Some(name.as_str()),
                    _ => None,
                },
                _ => None,
            }
        };
        let Some((walk, fields)) = stmts.iter().find_map(|st| {
            let ast::ExprKind::List { items, rest: None } = &st.right.kind else { return None };
            let fields: Option<Vec<&'a str>> = items.iter().map(walked).collect();
            Some((st.left.as_name()?.name.as_str(), fields.filter(|f| !f.is_empty())?))
        }) else {
            return Vec::new();
        };
        for st in &stmts {
            let ast::ExprKind::Match { subject, arms } = &st.right.kind else { continue };
            if !matches!(&subject.kind, ast::ExprKind::Name(n) if n.name == walk) {
                continue;
            }
            let mut out = Vec::new();
            for arm in arms {
                // the arm of one rate: the walk of its field found something, the others not
                let ast::PatternKind::List { items, .. } = &arm.pattern.kind else { continue };
                let found: Vec<usize> = items.iter().enumerate().filter(|(_, p)| matches!(&p.kind, ast::PatternKind::List { items, .. } if !items.is_empty())).map(|(i, _)| i).collect();
                let ([j], Some(&field)) = (found.as_slice(), found.first().and_then(|&j| fields.get(j))) else { continue };
                let _ = j;
                let mut parts = Vec::new();
                flatten_both(&arm.result, &mut parts);
                let def = parts.iter().find_map(|p| match &p.kind {
                    ast::ExprKind::Name(n) => self.lib.get(n.name.as_str()).and_then(|v| v.iter().find_map(|st| first_literal(&st.right))),
                    _ => None,
                });
                if let Some(shape) = def.and_then(|d| self.rate_shape(d)) {
                    out.push(RateDef { field, shape });
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
        Vec::new()
    }

    /// The library's literal whose key is `lit`, as written.
    fn lib_stmts_of_literal(&self, lit: usize) -> Option<&'a ast::Expr> {
        if lit == 0 {
            return None;
        }
        self.lib.values().flatten().find_map(|st| first_literal(&st.right).filter(|l| key(*l) == lit))
    }

    /// How a rate's definition is lowered, from what it holds (`RateShape`).
    fn rate_shape(&self, def: &'a ast::Expr) -> Option<RateShape> {
        let ast::ExprKind::Struct { entries } = &def.kind else { return None };
        let values: Vec<&'a ast::Expr> = entries
            .iter()
            .filter_map(|e| match e {
                ast::Entry::Statement(s) => Some(&s.right),
                _ => None,
            })
            .collect();
        // a handler that asks a thing outside: the kind it sends with an address outside
        // (`TickRequest: { to: clock, ms: ^ms }`), and its one other field
        if let Some(asks) = values.iter().find(|v| self.lit_handler != 0 && self.chain_has(v, self.lit_handler, true, 0)) {
            let mut request = None;
            asks.each(&mut |x| {
                let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &x.kind else { return };
                let (ast::ExprKind::Name(k), ast::ExprKind::Struct { entries }) = (&left.kind, &right.kind) else { return };
                let Some(&k) = self.kind_of.get(k.name.as_str()) else { return };
                let fields: Vec<(&str, &ast::Expr)> = entries
                    .iter()
                    .filter_map(|e| match e {
                        ast::Entry::Statement(s) => s.left.as_name().map(|n| (n.name.as_str(), &s.right)),
                        _ => None,
                    })
                    .collect();
                let outside = |e: &ast::Expr| matches!(&e.kind, ast::ExprKind::Name(n) if self.outside_of.contains_key(n.name.as_str()));
                let others: Vec<&str> = fields.iter().filter(|(_, v)| !outside(v)).map(|(f, _)| *f).collect();
                if request.is_none() && fields.iter().any(|(_, v)| outside(v)) {
                    if let [number] = others.as_slice() {
                        request = Some((k, number.to_string()));
                    }
                }
            });
            // what it hears back: the kind it narrows its `event` to (`event: Init | Tick`)
            let answer = entries.iter().find_map(|e| match e {
                ast::Entry::Statement(s) if s.left.as_name().is_some_and(|n| n.name == "event") => {
                    let mut each = Vec::new();
                    flatten_either(&s.right, &mut each);
                    each.into_iter().find_map(|y| match &y.kind {
                        ast::ExprKind::Name(k) => self.kind_of.get(k.name.as_str()).copied().filter(|k| Some(*k) != self.init),
                        _ => None,
                    })
                }
                _ => None,
            });
            let ((request, number), answer) = (request?, answer?);
            return Some(RateShape::Quiet { request, number, answer });
        }
        // a rule over the list of events, reading itself one member back (`last[steps: …]:
        // match steps { [] => …, [e, ..rest] => … last[rest] … }`): the field it reads of the
        // newest (`e.time_ms`)
        let fold = values.iter().find_map(|v| match &v.kind {
            ast::ExprKind::Struct { entries } => entries.iter().find_map(|en| match en {
                ast::Entry::Rule(r) => Some(&r.value),
                _ => None,
            }),
            _ => None,
        });
        if let Some(fold) = fold {
            let mut time = None;
            fold.each(&mut |x| {
                let ast::ExprKind::Match { arms, .. } = &x.kind else { return };
                for arm in arms {
                    let ast::PatternKind::List { items, .. } = &arm.pattern.kind else { continue };
                    let Some(ast::PatternKind::Name(e)) = items.first().map(|p| &p.kind) else { continue };
                    arm.result.each(&mut |y| {
                        if let ast::ExprKind::Field { base, name } = &y.kind {
                            if time.is_none() && matches!(&base.kind, ast::ExprKind::Name(b) if b.name == e.name) {
                                time = Some(name.name.to_string());
                            }
                        }
                    });
                }
            });
            return Some(RateShape::AtMost { time: time? });
        }
        Some(RateShape::Groups)
    }

    /// The hosts declared (`x: Host: { rust, things, events, commands }`), their kinds made the
    /// crate's types.
    fn find_hosts(&mut self) {
        let lit_host = self.lib.get("Host").and_then(|v| v.iter().find_map(|st| first_literal(&st.right))).map(key).unwrap_or(0);
        if lit_host == 0 {
            return;
        }
        let stmts: Vec<&'a ast::Statement> = lib_stmts(&self.lib).into_iter().chain(self.order.iter().copied()).collect();
        for st in stmts {
            let Some(n) = st.left.as_name() else { continue };
            let ast::ExprKind::Binary { op: ast::BinOp::Both, .. } = &st.right.kind else { continue };
            if !self.chain_has(&st.right, lit_host, true, 0) {
                continue;
            }
            let Some(lit) = first_literal(&st.right) else { continue };
            let ast::ExprKind::Struct { entries } = &lit.kind else { continue };
            let field = |f: &str| {
                entries.iter().find_map(|en| match en {
                    ast::Entry::Statement(s) if s.left.as_name().is_some_and(|x| x.name == f) => Some(&s.right),
                    _ => None,
                })
            };
            let (Some(rust), Some(things), Some(events), Some(commands)) = (field("rust"), field("things"), field("events"), field("commands")) else { continue };
            let ast::ExprKind::Text(rust) = &rust.kind else { continue };
            let rust = rust.as_str().to_string();
            let krate = rust.rsplit_once("::").map_or(String::new(), |(c, _)| c.to_string());
            let mut things_parts = Vec::new();
            flatten_either(things, &mut things_parts);
            let things_lit: Vec<usize> = things_parts
                .iter()
                .filter_map(|t| match &t.kind {
                    ast::ExprKind::Name(t) => self.defs(t.name.as_str(), false).and_then(|(v, _)| v.iter().find_map(|st| first_literal(&st.right))).map(key),
                    _ => None,
                })
                .collect();
            let ty_of = |e: &'a ast::Expr, m: &mut Model<'a>| -> (String, Vec<usize>) {
                let ast::ExprKind::Name(x) = &e.kind else { return (String::new(), Vec::new()) };
                let path = format!("{krate}::{}", x.name);
                if let Some(&k) = m.kind_of.get(x.name.as_str()) {
                    return (path, vec![k]);
                }
                // a named set of kinds: the crate's `enum`
                let mut kinds = Vec::new();
                if let Some((sts, _)) = m.defs(x.name.as_str(), false) {
                    for s in sts {
                        let mut parts = Vec::new();
                        flatten_either(&s.right, &mut parts);
                        for p in parts {
                            if let ast::ExprKind::Name(k) = &p.kind {
                                if let Some(&k) = m.kind_of.get(k.name.as_str()) {
                                    kinds.push(k);
                                }
                            }
                        }
                    }
                }
                m.host_sets.insert(x.name.as_str(), (path.clone(), kinds.clone()));
                (path, kinds)
            };
            let (events_ty, event_kinds) = ty_of(events, self);
            let (commands_ty, command_kinds) = ty_of(commands, self);
            for &k in event_kinds.iter().chain(&command_kinds) {
                self.kinds[k].rust = Some(format!("{krate}::{}", self.kinds[k].name));
            }
            self.hosts.push(HostDef { name: n.name.as_str(), rust, things: things_lit, events: events_ty, commands: commands_ty, command_kinds });
        }
    }

    /// Whether a set is of events: kinds, a choice of kinds, or `Event`.
    fn events_set(&self, e: &ast::Expr) -> bool {
        let mut parts = Vec::new();
        flatten_either(e, &mut parts);
        parts.iter().all(|p| matches!(&p.kind, ast::ExprKind::Name(n) if n.name == "Event" || self.kind_of.contains_key(n.name.as_str())))
    }

    /// `e`, kept as long as the model (`made`).
    fn keep(&'a self, e: ast::Expr) -> &'a ast::Expr {
        let b = Box::new(e);
        let at: *const ast::Expr = &*b;
        self.made.borrow_mut().push(b);
        // SAFETY: the box is never dropped nor moved out of before the model is (`made` only
        // grows), and its contents do not move when the vector holding it grows
        unsafe { &*at }
    }

    /// What the handler `o` takes when no piece of its own says its `events` (OPEN_QUESTIONS
    /// 134, 154; `graph_compiler::book::takes`): the set its `event` is narrowed to (`event:
    /// Init | Click`), else the sets the arms of its `match event`s name, as one set `A | B | …`
    /// (`Init` left out: it is every handler's first event, `App::new`), with the scope of the
    /// piece they are written in. A set that names nothing (`never`) when no arm names a kind.
    fn takes(&'a self, o: &Obj<'a>) -> Option<(&'a ast::Expr, Env<'a>, usize)> {
        let own: Vec<&Piece<'a>> = o.pieces.iter().filter(|p| p.lit != self.lit_handler).collect();
        // (it steps over a list it says, `events: alarms`: no input)
        for p in &own {
            if !graph_compiler::book::takes::writes_events(p.entries) {
                continue;
            }
            return p.entries.iter().find_map(|en| match en {
                ast::Entry::Statement(st) if st.left.as_name().is_some_and(|n| n.name == "events") => {
                    list_set(&st.right).map(|m| (m, p.env.clone(), p.lit))
                }
                _ => None,
            });
        }
        let mut parts: Vec<ast::Expr> = Vec::new();
        let mut env = None;
        // (it narrows its `event`, `event: Init | Click`: that set without `Init`; its arms name
        // some of it, which the evaluator checks)
        for p in &own {
            for en in p.entries {
                let ast::Entry::Statement(st) = en else { continue };
                if !st.left.as_name().is_some_and(|n| n.name == "event") {
                    continue;
                }
                let mut each = Vec::new();
                flatten_either(&st.right, &mut each);
                for y in each {
                    if let ast::ExprKind::Name(n) = &y.kind {
                        if self.init.is_some() && self.kind_of.get(n.name.as_str()).copied() == self.init {
                            continue;
                        }
                    }
                    if !parts.iter().any(|q| same_expr(q, y)) {
                        parts.push(y.clone());
                    }
                }
                env.get_or_insert_with(|| (p.env.clone(), p.lit));
            }
        }
        let said = !parts.is_empty();
        for p in own.iter().filter(|_| !said) {
            let stmts = p.entries.iter().filter_map(|e| match e {
                ast::Entry::Statement(st) => Some(&**st),
                _ => None,
            });
            let arms = graph_compiler::book::takes::event_arms(stmts, &mut |chain| self.chain_has(chain, self.lit_handler, p.lib, 0));
            for a in arms {
                let Some(x) = self.pattern_set(a) else { continue };
                let mut each = Vec::new();
                flatten_either(&x, &mut each);
                for y in each {
                    // (`Init` is the start; a kind named twice is taken once)
                    if let ast::ExprKind::Name(n) = &y.kind {
                        if self.init.is_some() && self.kind_of.get(n.name.as_str()).copied() == self.init {
                            continue;
                        }
                    }
                    if !parts.iter().any(|q| same_expr(q, y)) {
                        parts.push(y.clone());
                    }
                }
                env.get_or_insert_with(|| (p.env.clone(), p.lit));
            }
        }
        let span = proc_macro2::Span::call_site();
        let set = parts.into_iter().reduce(|left, right| ast::Expr {
            kind: ast::ExprKind::Binary { op: ast::BinOp::Either, op_span: span, left: Box::new(left), right: Box::new(right) },
            span,
        });
        let set = set.unwrap_or(ast::Expr { kind: ast::ExprKind::Never, span });
        let (env, lit) = env.or_else(|| own.first().map(|p| (p.env.clone(), p.lit))).unwrap_or_default();
        Some((self.keep(set), env, lit))
    }

    /// The set a pattern of an arm of a `match event` names, written as an expression: `Click`,
    /// `KeyDown: { key: "Enter" }` (of `k: KeyDown: { key: "Enter" }`), `Push | Lock`; `None`
    /// for `_` and a name made. Before `:`, a name is the kind's when it names one (`Changed:
    /// { new: true }`), else the name the pattern makes (`k`).
    fn pattern_set(&self, p: &ast::Pattern) -> Option<ast::Expr> {
        use ast::PatternKind as P;
        match &p.kind {
            P::Any | P::List { .. } | P::Seq { .. } | P::Struct { .. } => None,
            P::Name(n) => Some(ast::Expr { kind: ast::ExprKind::Name(n.clone()), span: n.span }),
            P::Test(e) => Some(e.clone()),
            P::Within { pattern, set } => {
                let inner = match &pattern.kind {
                    P::Name(n) if !self.kind_of.contains_key(n.name.as_str()) => None,
                    _ => self.pattern_set(pattern),
                };
                Some(match inner {
                    Some(i) => ast::Expr {
                        kind: ast::ExprKind::Binary { op: ast::BinOp::Both, op_span: p.span, left: Box::new(i), right: set.clone() },
                        span: p.span,
                    },
                    None => (**set).clone(),
                })
            }
        }
    }

    /// The parts of what a handler takes (`takes`): the kinds of event.
    fn heard_parts<'e>(&self, e: &'e ast::Expr) -> Vec<&'e ast::Expr> {
        let mut parts = Vec::new();
        flatten_either(e, &mut parts);
        parts
    }

    /// Whether a part of what a handler takes is a narrowing of `Changed` (`Changed: { watched: room.temp }`):
    /// what the program delivers to itself when a watched value changes, never handed in.
    fn is_changed(&self, e: &ast::Expr) -> bool {
        self.lit_changed != 0 && self.chain_has(e, self.lit_changed, false, 0)
    }

    /// The values a handler watches: the `watched` of each `Changed` among what it takes.
    fn watched(&self, takes: &'a ast::Expr) -> Vec<&'a ast::Expr> {
        let mut parts = Vec::new();
        flatten_either(takes, &mut parts);
        let mut out = Vec::new();
        for p in parts.into_iter().filter(|p| self.is_changed(p)) {
            let mut pieces = Vec::new();
            flatten_both(p, &mut pieces);
            for x in pieces {
                if let ast::ExprKind::Struct { entries } = &x.kind {
                    for en in entries {
                        if let ast::Entry::Statement(st) = en {
                            // (a value watched in two arms, `Changed: { watched: x, new: Open }` and
                            // `… new: Closed`, is watched once)
                            if st.left.as_name().is_some_and(|n| n.name == "watched") && !out.iter().any(|o: &&ast::Expr| same_expr(o, &st.right)) {
                                out.push(&st.right);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The statements of a name: the program's, else the library's.
    fn defs(&self, name: &str, lib_only: bool) -> Option<(&Vec<&'a ast::Statement>, bool)> {
        if !lib_only {
            if let Some(v) = self.user.get(name) {
                return Some((v, false));
            }
        }
        self.lib.get(name).map(|v| (v, true))
    }

    /// Whether the definition `e` is made with the library literal `lit`.
    fn chain_has(&self, e: &ast::Expr, lit: usize, lib: bool, depth: usize) -> bool {
        if depth > 24 {
            return false;
        }
        match &e.kind {
            ast::ExprKind::Struct { .. } => key(e) == lit,
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => self.chain_has(left, lit, lib, depth + 1) || self.chain_has(right, lit, lib, depth + 1),
            ast::ExprKind::Name(n) => match self.defs(&n.name, lib) {
                Some((sts, is_lib)) => sts.iter().any(|st| self.chain_has(&st.right, lit, is_lib, depth + 1)),
                None => false,
            },
            _ => false,
        }
    }
}

// ---------------------------------------------------------------- values while compiling

/// One struct literal of an object, with where its names are read.
#[derive(Clone)]
struct Piece<'a> {
    entries: &'a [ast::Entry],
    env: Env<'a>,
    lit: usize,
    lib: bool,
    /// Whether it is what braces say of a member that is the struct itself (`self: f"…"`):
    /// read inside the braces that say it, with the same value (the evaluator's
    /// `Group::around`).
    around: bool,
}

/// A struct value: its literals, most particular first.
struct Obj<'a> {
    pieces: Vec<Piece<'a>>,
    /// The name of a value of the program it is (`counter`, `viewer.read`): what is kept of it
    /// is named for it.
    path: Vec<String>,
    /// The names written in the program at each step of `path` (a field written in the
    /// library, `seen`, is no part of a name).
    named: Vec<bool>,
    own_id: bool,
    /// The library's names of sets (`Model::sets`), to tell a field written as a set.
    sets: &'a HashSet<&'a str>,
    /// The fields that are objects, worked out once (an object is the same object however
    /// often it is read).
    memo: RefCell<HashMap<String, V<'a>>>,
    /// The members every struct has that are the struct itself (`Model::itself`): no field,
    /// each the value itself.
    itself: &'a HashSet<&'a str>,
}

impl<'a> Obj<'a> {
    fn lits(&self) -> std::vec::IntoIter<usize> {
        self.pieces.iter().map(|p| p.lit).collect::<Vec<_>>().into_iter()
    }
    /// The expression that gives field `name`: the first that is no set, else the first set,
    /// with the piece it is written in.
    fn entry(&self, name: &str) -> Option<(&'a ast::Expr, &Piece<'a>, bool)> {
        let mut set = None;
        if self.itself.contains(name) {
            return None;
        }
        for p in &self.pieces {
            for en in p.entries {
                if let ast::Entry::Statement(st) = en {
                    if st.left.as_name().is_some_and(|n| n.name == name) {
                        if is_set(&st.right, self.sets) {
                            set.get_or_insert((&st.right, p, true));
                        } else {
                            return Some((&st.right, p, false));
                        }
                    }
                }
            }
        }
        set
    }
    fn has(&self, name: &str) -> bool {
        self.entry(name).is_some()
    }
    /// The field names, in the order written (most particular piece first).
    fn names(&self) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for p in self.pieces.iter().rev() {
            for en in p.entries {
                if let ast::Entry::Statement(st) = en {
                    if let Some(n) = st.left.as_name() {
                        if !out.contains(&n.name.as_str()) && !self.itself.contains(n.name.as_str()) {
                            out.push(n.name.as_str());
                        }
                    }
                }
            }
        }
        out
    }
    fn name(&self) -> String {
        let parts: Vec<&str> = self.path.iter().zip(&self.named).filter(|(_, n)| **n).map(|(p, _)| p.as_str()).collect();
        parts.join("_")
    }
    /// Whether `name`, a member every struct has, is the value itself in its braces: it is,
    /// but in braces that copy it (`{ ..self, … }`), where it keeps its outer meaning.
    fn is_itself(&self, name: &str) -> bool {
        self.itself.contains(name)
            && !self.pieces.first().is_some_and(|p| {
                p.entries.iter().any(|en| matches!(en, ast::Entry::Copy { from, .. } if matches!(&from.kind, ast::ExprKind::Name(n) if n.name == name)))
            })
    }
}

/// The members every struct has that are the struct itself, from the library's statements
/// whose path begins with a pattern over every struct (`(s: {}).self: s;`): those whose value
/// is the pattern's own name.
fn members_itself<'a>(items: &'a [ast::Item]) -> HashSet<&'a str> {
    let mut out = HashSet::new();
    let mut stmts = Vec::new();
    statements(items, &mut stmts);
    for st in stmts {
        let Some((pattern, fields)) = st.owner_path() else { continue };
        let [member] = fields.as_slice() else { continue };
        let ast::PatternKind::Within { pattern: inner, set } = &pattern.kind else { continue };
        let ast::PatternKind::Name(n) = &inner.kind else { continue };
        let every = matches!(&set.kind, ast::ExprKind::Struct { entries } if entries.is_empty());
        if every && matches!(&st.right.kind, ast::ExprKind::Name(r) if r.name == n.name) {
            out.insert(member.name.as_str());
        }
    }
    out
}

/// Whether an expression writes a set of values rather than one (`Str`, `[Event; _]`, `_`,
/// `A | B`), given the library's names of sets (`Model::sets`).
fn is_set(e: &ast::Expr, sets: &HashSet<&str>) -> bool {
    match &e.kind {
        ast::ExprKind::Any => true,
        ast::ExprKind::Name(n) => sets.contains(n.name.as_str()),
        ast::ExprKind::Repeat { .. } => true,
        ast::ExprKind::Binary { op: ast::BinOp::Either, .. } => true,
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => is_set(left, sets) && is_set(right, sets) || matches!(right.kind, ast::ExprKind::Section(_) | ast::ExprKind::Bound { .. }),
        _ => false,
    }
}

#[derive(Clone, Default)]
struct Env<'a>(Option<Rc<Frame<'a>>>);

enum FrameKind<'a> {
    /// The library's scope: below it, only the library's names.
    Lib,
    Obj(Rc<Obj<'a>>),
    Locals(Vec<(String, V<'a>)>),
    /// The fields of an event being made: they hide the names outside.
    Hide(Vec<String>),
}

struct Frame<'a> {
    kind: FrameKind<'a>,
    up: Env<'a>,
}

impl<'a> Env<'a> {
    fn lib() -> Env<'a> {
        Env::default().push(FrameKind::Lib)
    }
    fn push(&self, kind: FrameKind<'a>) -> Env<'a> {
        Env(Some(Rc::new(Frame { kind, up: self.clone() })))
    }
    fn locals(&self, binds: Vec<(String, V<'a>)>) -> Env<'a> {
        if binds.is_empty() {
            self.clone()
        } else {
            self.push(FrameKind::Locals(binds))
        }
    }
    fn is_lib(&self) -> bool {
        let mut f = &self.0;
        while let Some(fr) = f {
            if matches!(fr.kind, FrameKind::Lib) {
                return true;
            }
            f = &fr.up.0;
        }
        false
    }
    /// The innermost object its names are read in.
    fn obj(&self) -> Option<Rc<Obj<'a>>> {
        let mut f = &self.0;
        while let Some(fr) = f {
            if let FrameKind::Obj(o) = &fr.kind {
                return Some(o.clone());
            }
            f = &fr.up.0;
        }
        None
    }
}

/// The Rust type of a value worked out at run time.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Ty {
    I32,
    I64,
    F64,
    Bool,
    Str,
    /// One of some ids (`Closed | Open | Locked`): a generated `enum`.
    Tags(Rc<BTreeSet<usize>>),
    /// One of a set of texts the program writes (`Filter: in ["all", …]`, by its index in
    /// `Model::text_sets`): a generated `enum`, a variant per text.
    Texts(usize),
    Opt(Box<Ty>),
    /// An event of one kind: its struct (nothing, for a kind with no fields).
    Kind(usize),
    /// An event of one of some kinds: a generated `enum`, by index.
    Kinds(usize),
    Entity,
    /// The newest `n` of a list, newest first.
    Deque(Box<Ty>),
    /// A struct a host's kind holds (`html.graph`'s `Target`, the `target` of a `Click`): its
    /// crate's type, with the kind it is reached from and its path in it (`target`), so that
    /// what the program reads of it is what crosses (`target.value`).
    Part { kind: usize, path: Rc<str>, def: Rc<str> },
    /// An event's place: how many events arrived before it (`Place`, a `u64`).
    Place,
    /// How many members of a list came before a member (`n` of `for [n, k] in
    /// xs.enumerated`), where it keys rows: a `u64`, as a host's key is.
    Index,
    /// A list kept as the program runs, stepped in place (`lists`): a `Vec`.
    Vec(Box<Ty>),
    /// A text lent from another (`value.trim`): a `&str`, made a `String` where one is kept.
    StrRef,
    /// A rule's member at a list that grows as events arrive, a struct of numbers, Bools and
    /// ids (`monitor[means]`): a `Copy` struct of its own, by index in `L::states`.
    State(usize),
    /// A list of a set the program names that holds a few members at most (`Window: [UInt16;
    /// <= 8]`): graph-std's `PoolVec`, by index in `L::pools`.
    Pool(usize),
    /// A whole number of no sign worked out at run time (a sum of a pool's members): a `u32`.
    U32,
}

/// A value worked out at run time: Rust tokens and their type.
struct RV {
    ts: TokenStream,
    ty: Ty,
    /// A place (`l.path`): cloned where an owned value is wanted and it is not `Copy`.
    place: bool,
    /// Read from the event handed in, which may be moved.
    ev: bool,
    /// A name a pattern bound in a match on a reference: a reference.
    by_ref: bool,
    /// A text made by a format (`f"{n}° "`): its text with `{}` holes and the value of each,
    /// for a page, which writes the pieces straight into its HTML.
    fmt: Option<Rc<(String, Vec<(TokenStream, Ty)>)>>,
}

/// An event whose kind is known when compiling.
struct EvV<'a> {
    kind: usize,
    fields: Vec<(String, V<'a>)>,
    /// A Rust value of the kind's struct it copies (`{ ..a, to: pager }`): fields not given
    /// are read from it.
    whole: Option<Rc<RV>>,
    to: Option<V<'a>>,
}

/// A value chosen at run time by a `match`.
struct Cases<'a> {
    scrut: TokenStream,
    arms: Vec<(TokenStream, V<'a>)>,
    /// The name the arm that takes every other value gives the value matched (`typed`).
    bind: Option<String>,
}

#[derive(Clone)]
enum V<'a> {
    Int(i128, Option<Rc<Spell<'a>>>),
    Ratio(i128, i128),
    Float(f64, Option<Rc<Spell<'a>>>),
    Text(Rc<str>),
    Bool(bool),
    NoneV,
    Tag(usize),
    /// An event of a kind, no field given.
    Kind(usize),
    Event(Rc<EvV<'a>>),
    Outside(usize),
    /// An input or a topic, whole.
    Input(usize),
    /// What a handler takes at this step: the newest member of the input (`event`), read
    /// where it is kept.
    Receive(usize),
    Obj(Rc<Obj<'a>>),
    List(Rc<Vec<V<'a>>>),
    Rust(Rc<RV>),
    Cases(Rc<Cases<'a>>),
    /// A handler's history: the value after each step, newest first (`states` one on).
    History(Rc<Obj<'a>>),
    /// A handler's `states`: its `history` from one step ago.
    States(Rc<Obj<'a>>),
    /// A value as it was before the event being handled (`state`, a rule at `rest`).
    Before(Rc<Obj<'a>>),
    /// A value before any step (`states[-1]`, `history[-1]`).
    InitOf(Rc<Obj<'a>>),
    /// The rest of a list read as it grows (`rest` of `[x, ..rest]` in a `match` on an input or
    /// a walk of one): the list as it was before its newest member, so a rule read at it is
    /// its member one step ago (`monitor[rest]`).
    Rest(Rc<V<'a>>),
    /// The newest `n` of an input (`xs[0..n]`).
    Window(usize, usize),
    /// A set (a field nothing gives).
    Set,
    /// The members of an input that fit a pattern (`[t for t: K in xs]`).
    /// The members of an input that fit a pattern, each worked out by the `for`'s body, and
    /// where the `for` has a second part that gives the member or nothing (`keep in match … {
    /// "" => [], _ => [s] }`), only those it gives: `[s.value.trim for s: SaveEdit in xs]`.
    Walked(usize, &'a ast::For, Env<'a>),
    /// An event worked out at run time of any kind, sent to `to` (`{ ..e, to: notices }`).
    Routed(Rc<RV>, Box<V<'a>>),
    /// The member of a `for` that makes things while running (`a` of `[… for a in
    /// events.reversed]`): the event where a row is made.
    Row(usize),
    /// Its position in that list (`n` of `[… for [n, a] in events.reversed.enumerated]`): how
    /// many events of the input came before it.
    RowIndex(usize),
    /// The rows themselves, as a list (`rows.pairs`), and the test a `for` keeps them by
    /// (`pair: [_, { deleted: false }]`), if any.
    Rows(usize, Option<(&'a ast::Pattern, Env<'a>)>),
    /// The rows for which a test worked out at run time holds (`match filter { "active" =>
    /// !row.done, … }`, reading the row as `row`): a choice of tests on the same rows.
    RowsShown(usize, Rc<TokenStream>),
    /// The rows' things (`rows.values`), and the test a `for` keeps them by
    /// (`one: { done: false }`), if any.
    RowValues(usize, Option<(&'a ast::Pattern, Env<'a>)>),
    /// A struct whose fields are values of their own (a kept struct, read: each field is kept
    /// on its own, `lists`).
    Rec(Rc<Vec<(String, V<'a>)>>),
    /// A kept list, as it is where it is read (`lists`).
    KList(usize),
    /// A kept list after a step done in place (`[..xs, x]`, a walk that keeps some, a struct
    /// that names itself to walk it): `lists`.
    ListOp(Rc<lists::ListOp<'a>>),
    /// A list of known members, then one member list per event of an input, oldest first
    /// (`[..first, ..[w.text for w in steps.reversed]]`): `lists`.
    Grown(Rc<lists::Grown<'a>>),
}

/// How a number known when compiling is written where it is read: a `const` named for the
/// field that gives it, or an operation on such numbers.
enum Spell<'a> {
    Const(Ident, Ty, TokenStream, String),
    Op(ast::BinOp, V<'a>, V<'a>),
}

impl<'a> V<'a> {
    fn rust(ts: TokenStream, ty: Ty) -> V<'a> {
        V::Rust(Rc::new(RV { ts, ty, place: false, ev: false, by_ref: false, fmt: None }))
    }
    fn ev(ts: TokenStream, ty: Ty) -> V<'a> {
        V::Rust(Rc::new(RV { ts, ty, place: true, ev: true, by_ref: false, fmt: None }))
    }
    fn place(ts: TokenStream, ty: Ty) -> V<'a> {
        V::Rust(Rc::new(RV { ts, ty, place: true, ev: false, by_ref: false, fmt: None }))
    }
    fn known(&self) -> bool {
        match self {
            V::Int(..) | V::Ratio(..) | V::Float(..) | V::Text(_) | V::Bool(_) | V::NoneV | V::Tag(_) | V::Kind(_) | V::Outside(_) => true,
            V::Event(e) => e.whole.is_none() && e.fields.iter().all(|(_, v)| v.known()) && e.to.as_ref().is_none_or(|t| t.known() || matches!(t, V::Input(_) | V::Obj(_))),
            V::List(l) => l.iter().all(V::known),
            _ => false,
        }
    }
    fn describe(&self) -> &'static str {
        match self {
            V::Int(..) | V::Ratio(..) | V::Float(..) => "a number",
            V::Text(_) => "a text",
            V::Bool(_) => "a Bool",
            V::NoneV => "None",
            V::Tag(_) => "an id",
            V::Kind(_) | V::Event(_) => "an event",
            V::Outside(_) => "a thing outside",
            V::Input(_) => "an input",
            V::Receive(_) => "the event a handler hears, read where it is kept",
            V::Obj(_) => "a struct",
            V::List(_) => "a list",
            V::Rust(_) => "a value worked out at run time",
            V::Cases(_) => "a value a match chooses at run time",
            V::History(_) | V::States(_) => "a history",
            V::Before(_) => "a value one step ago",
            V::InitOf(_) => "a value before any step",
            V::Rest(_) => "a list as it was one step ago",
            V::Window(..) => "the newest members of an input",
            V::Set => "a set",
            V::Walked(..) => "some members of an input",
            V::Routed(..) => "an event sent on",
            V::Row(_) => "the member a row is made from",
            V::RowIndex(_) => "the position of the member a row is made from",
            V::Rows(..) => "the things made while running",
            V::RowValues(..) => "the things made while running, without their keys",
            V::RowsShown(..) => "the things made while running that a test chosen at run time keeps",
            V::Rec(_) => "a kept struct",
            V::KList(_) => "a kept list",
            V::ListOp(_) => "a kept list stepped",
            V::Grown(_) => "a list that grows with an input",
        }
    }
}

// ---------------------------------------------------------------- what the program keeps

#[derive(Clone)]
enum Form<'a> {
    /// `xs.len`, or the count of the members that fit a pattern.
    Count(Option<(&'a ast::Pattern, Env<'a>)>),
    /// `xs is [.., P, ..]`.
    Any(&'a ast::Pattern, Env<'a>),
    /// `[body for p in xs[0..n]]` (`None`: the members themselves).
    Window(usize, Option<(&'a ast::Pattern, &'a ast::Expr, Env<'a>)>),
    /// A `match` on the list that looks at its newest member only.
    Newest(&'a ast::Expr, Env<'a>),
    /// A whole number that is a sum of counts and a constant (`20 + warmer.events.len -
    /// cooler.events.len`), where nothing else reads the counts: one number, which each
    /// count's events step by its coefficient.
    Sum,
    /// A field of a kept struct (`Kept::part_of`): stepped with it.
    Part,
}

struct Kept<'a> {
    name: String,
    /// The path of the field that reads the input (`["log", "lines"]`), for the keep policy.
    at: Vec<String>,
    input: usize,
    form: Form<'a>,
    ty: Ty,
    init: V<'a>,
    /// Not stored: worked out from what it reads (see the module's doc, "the looks").
    derived: bool,
    /// What a window's length is called (`LOG_LINES`).
    len_const: Option<Ident>,
    /// The step of a value whose type is generated is a method of that type.
    step: Option<usize>,
    /// A count read only as part of a sum: not stored, its events step the sum (the kept
    /// value) by the coefficient.
    folded: Option<(usize, i128)>,
    /// A count read only as whether it is odd (or even): a `bool`, flipped by each event.
    flip: bool,
    /// A row's flag that never goes back, read by nothing else: the row is dropped once it is
    /// set.
    drops: bool,
    /// A count read only as whether it is above 0: a `bool` set by its first event.
    once: bool,
    /// A struct kept as its fields, each a kept value of its own (`lists`): the fields.
    parts: Option<Vec<(String, usize)>>,
    /// The kept struct this is a field of.
    part_of: Option<usize>,
    /// A kept list whose members are the keys of rows made from them (`rows`): kept as the
    /// rows, in its order.
    fused: Option<usize>,
}

/// A field whose value may be kept as one sum of counts (`sum_candidates`): the counts it reads,
/// each with its coefficient, and the constant.
struct SumCand<'a> {
    obj: Rc<Obj<'a>>,
    field: String,
    counts: Vec<usize>,
    coef: Vec<i128>,
    start: i128,
}

/// A window as long as the input: every member (`KeptWhole`).
const WHOLE: usize = usize::MAX;

/// What the keep policy (`postlude.kept`) chose for a reader of an input.
#[derive(Clone, Debug, PartialEq)]
enum Choice {
    Count,
    Sum,
    Parity,
    Flag,
    Dropped,
    Newest(usize),
    Value,
    Nothing,
    Whole,
}

/// A field whose value is kept as one sum of counts (`Form::Sum`).
struct SumOf<'a> {
    obj: Rc<Obj<'a>>,
    field: String,
    kept: usize,
    /// Its value before any event.
    start: V<'a>,
    /// A field one of two values: the value while the kept `bool` is `false`, and while it is
    /// `true` (`"light"`, `"dark"`).
    choose: Option<(V<'a>, V<'a>)>,
}

/// An input: a field of a thing, or a topic.
struct Input<'a> {
    /// Its name, as the evaluator's runtime names it (`counter`, `kitchen`).
    name: String,
    variant: Ident,
    member: &'a ast::Expr,
    member_env: Env<'a>,
    /// The thing whose field it is.
    owner: Option<Rc<Obj<'a>>>,
    /// The runtime adds to it (`start`, `runs`): no `In` variant.
    runtime: bool,
    /// The name the arm gives the event (the first name a reader gives a member).
    var: RefCell<Option<String>>,
    /// An event went into it at `Start`: it is never empty after.
    started: Cell<bool>,
    /// The values whose changes its handler hears (`Changed: { watched: … }` among what it takes).
    watches: Vec<(&'a ast::Expr, Env<'a>)>,
    /// A thing made while running (`rows`): its input is the row's, by its key.
    rows: Option<usize>,
    /// The literal of the handler's own whose arms (or `events`) say what it takes: its
    /// definition names the kinds' `enum` (`DoorEvent`).
    written_in: Option<usize>,
}

/// An `EventMapping` reached from the program's statements.
struct MapP<'a> {
    obj: Rc<Obj<'a>>,
    /// The thing around it with an id, where an event with no `to` goes.
    near: Option<Rc<Obj<'a>>>,
}

/// A rate written on a handler (one of the library's `rates`, `RateDef`: the field written),
/// lowered to plain state.
#[derive(Clone)]
enum RateKind<'a> {
    /// `quiet: ms`: the newest event waiting (`<name>_waiting: Option<E>`), a request per
    /// event (`TickRequest: { ms }`), and its answer (the clock's `Tick`) an `In` variant of its
    /// own.
    Quiet { ms: V<'a>, request: usize, number: &'a str, answer: usize },
    /// `at_most: ms`: the time of the newest event that passed (`<name>_last: Option<i64>`),
    /// by the event's field `time` (`time_ms`).
    AtMost { ms: V<'a>, time: &'a str },
    /// `in_groups_of: n`: the group so far in a fixed buffer (`<name>: [E; N]`) and its length;
    /// `field` the rate's own (its number's `const` is named for it).
    Groups { n: usize, field: &'a str },
}

/// The state of one rate.
struct RateSt<'a> {
    /// The mapping's name (`search`), which its state and its `In` variant are named for.
    name: String,
    kind: RateKind<'a>,
    /// The input it is the arm of, and the type of its members.
    input: usize,
    ty: Ty,
    near: Option<Rc<Obj<'a>>>,
    obj: Rc<Obj<'a>>,
}

/// A generated `enum` of some kinds (`CounterEvent`, `Event`).
struct KindEnum {
    name: String,
    kinds: Vec<usize>,
    /// A host's set: the crate's `enum` at this path, not generated.
    external: Option<String>,
}

/// One variant of `Out`.
struct OutV {
    kind: usize,
    /// Where it goes is chosen at run time and is no field of the event.
    to: bool,
}

/// The moment a value is worked out for.
#[derive(Clone)]
enum Moment<'a> {
    /// Before any event: every input empty.
    Init,
    /// From what is kept.
    Now,
    /// An event has just gone into `input`.
    Arm { input: usize, ev: V<'a> },
    /// The program as it was at the start of the run (what is kept, before it changed).
    Before,
}

/// What a step function is written for: the type it is a method of, and its body.
struct StepFn {
    ty: Ty,
    ev_ty: Ty,
    body: String,
    tokens: TokenStream,
}

/// A rule over lists read at a list that grows as events arrive, whose members are structs
/// of numbers, Bools and ids (`monitor[steps: [F64; _]]: match steps { [] => { … }, [mean,
/// ..rest] => { before: monitor[rest], … } }`): its member at the list is one value of a
/// `Copy` struct named for the rule (`Monitor`), whose `INIT` is the member at `[]` and whose
/// `step` is the member at one more member, from the member at the rest (`self`). What the
/// member at the rest is (`before`) is no field of it: the step reads it as `self`.
struct PoolTy {
    /// The set's name (`Window`), the Rust type of its members (`u16`) and the greatest
    /// member, and the most members it holds.
    name: String,
    elem: String,
    elem_max: u128,
    len: usize,
    /// The pool's type, as the program's `build.rust` says it (`graph_std::PoolVec`), else
    /// graph-std's.
    path: String,
    /// Visible to Rust (`Window.build.visible: true`): its alias is written with the program's
    /// visible items, not here.
    visible: bool,
}

struct StateTy<'a> {
    /// The struct's name (`Monitor`) and the rule's (`monitor`).
    name: String,
    rule: String,
    /// Its fields, as the member at `[]` writes them, each with its type.
    fields: Vec<(String, Ty)>,
    /// The member at `[]`.
    init: Vec<(String, V<'a>)>,
    /// The step, once written: the name of the member it is given, its type, and its body.
    step: Option<(Ident, Ty, TokenStream)>,
}

struct L<'a> {
    m: &'a Model<'a>,
    /// The statements that are values of the program (not definitions, kinds, ids or topics),
    /// in order.
    roots: Vec<(&'a str, &'a ast::Statement)>,
    root_objs: RefCell<HashMap<String, V<'a>>>,
    inputs: RefCell<Vec<Input<'a>>>,
    kept: RefCell<Vec<Kept<'a>>>,
    kept_of: RefCell<HashMap<(usize, usize), usize>>,
    ons: RefCell<Vec<MapP<'a>>>,
    tag_enums: RefCell<Vec<(Rc<BTreeSet<usize>>, String)>>,
    /// The sets of texts whose `enum` the code names.
    texts_used: RefCell<BTreeSet<usize>>,
    kind_enums: RefCell<Vec<KindEnum>>,
    structs: RefCell<BTreeSet<usize>>,
    outs: RefCell<Vec<OutV>>,
    consts: RefCell<Vec<(Ident, TokenStream, TokenStream, String)>>,
    moment: RefCell<Vec<Moment<'a>>>,
    /// While `new()` is worked out: what each kept value is, known when compiling.
    statics: RefCell<Option<Vec<V<'a>>>>,
    static_out: RefCell<Vec<TokenStream>>,
    /// The kept values assigned so far in the arm being written, and the values before the
    /// arm that its reads need (`let before_x = self.x;`).
    assigned: RefCell<Vec<usize>>,
    prelude: RefCell<Vec<(usize, Ident)>>,
    /// The kept values read as they were at the start of the run (`let x = self.x;` first).
    snapshots: RefCell<BTreeSet<usize>>,
    /// Kept values read while this is on (a look's reads), and written.
    reads: RefCell<Option<BTreeSet<usize>>>,
    writes: RefCell<Option<BTreeSet<usize>>>,
    step_fns: RefCell<Vec<StepFn>>,
    /// The rules over lists whose members are kept as a struct of their own (`StateTy`), and
    /// the rule of each `match` a rule over lists writes (by the match's key): its name.
    states: RefCell<Vec<StateTy<'a>>>,
    /// The sets of lists the program names that a pool keeps (`Ty::Pool`).
    pools: RefCell<Vec<PoolTy>>,
    rule_bodies: RefCell<HashMap<usize, String>>,
    /// While the types of a `StateTy`'s fields are found: its step is worked out, not called.
    state_typing: Cell<bool>,
    /// In a step function: the kept value that is `self`.
    step_self: Cell<Option<usize>>,
    /// The event handed in is moved into what is kept, not cloned.
    owned: Cell<bool>,
    /// A value not stored is being worked out as it was at the start of the run.
    snapshot_mode: Cell<bool>,
    entity_used: Cell<bool>,
    /// The hosts whose command sink the code calls, and the fields of each host kind read.
    hosts_used: RefCell<BTreeSet<usize>>,
    host_fields: RefCell<HashMap<usize, BTreeSet<String>>>,
    /// Fields being walked: what a kept value is named for.
    naming: RefCell<Vec<(String, bool)>>,
    depth: Cell<usize>,
    /// How often an input has been read: a value that fails before reading one reads none.
    touched: Cell<usize>,
    /// The rates of the `EventMapping`s, by mapping.
    rates: RefCell<Vec<RateSt<'a>>>,
    /// While a mapping with a rate sends: the mapping and the events it answers (`events`,
    /// newest first; `event` the first).
    answering: RefCell<Vec<(usize, V<'a>)>>,
    /// The value watched whose change is being delivered (`watches`), innermost last: an
    /// arm's `Changed: { watched: v }` takes the change of that value, and only of it.
    watching: RefCell<Vec<&'a ast::Expr>>,
    /// The inputs an event is being delivered into, outermost first: an event sent into one of
    /// them again goes around a cycle (`left` answers `right`, which answers `left`).
    delivering: RefCell<Vec<usize>>,
    /// The events sent to things inside that wait for the run's earlier events (all the
    /// answers to one event come before any answer to those answers): a frame per delivery
    /// that handles them once its own event is handled, each event with the inputs it was
    /// delivered through; `None`, code written in a block of its own (an arm chosen at run
    /// time), where events are delivered where they are sent.
    pending: RefCell<Vec<Option<std::collections::VecDeque<(usize, V<'a>, Vec<usize>, usize)>>>>,
    /// How many events a frame has bound to locals (`sent_…`), for their names.
    sent_locals: Cell<usize>,
    /// Whole numbers worked out at run time by `+`, `-` or `*` (by their Rust), with the
    /// operation and its operands: the exact value, which a `match` on the sets it may leave
    /// works out with Rust's checked operation.
    exact: RefCell<HashMap<String, (ast::BinOp, V<'a>, V<'a>)>>,
    /// How deep the code being written is in blocks run only on a condition (an arm chosen at
    /// run time, a change of a value watched), counted from the arm of `handle`.
    cond_depth: Cell<usize>,
    /// The kept counts the arm being written steps whatever happens (`self.n += 1;` outside
    /// any condition): each is not what it was at the start of the run.
    stepped: RefCell<BTreeSet<usize>>,
    /// The inputs on a cycle: an event sent into one from another's arm waits in the run's
    /// queue, handled after the event before it, in the log's order (README rule H10).
    cyclic: RefCell<BTreeSet<usize>>,
    /// The looks after the run's queue are being written (no event of the cascade is counted
    /// there).
    in_looks: Cell<bool>,
    /// The program's page (`BrowserPage`), lowered by `page`.
    page: RefCell<Option<page::PageOf<'a>>>,
    /// Methods of `App` beside `new`, `start` and `handle` (the page's `page_html`).
    methods: RefCell<Vec<TokenStream>>,
    /// Kept values that are not `Copy`, read as they were at the start of the run in the arm
    /// being written: cloned at its start.
    arm_snaps: RefCell<BTreeSet<usize>>,
    /// The fields being worked out, innermost last, and the fields each count is read in.
    field_stack: RefCell<Vec<(Rc<Obj<'a>>, String)>>,
    count_readers: RefCell<HashMap<usize, Vec<(Rc<Obj<'a>>, String)>>>,
    /// The fields kept as sums of counts.
    sums: RefCell<Vec<SumOf<'a>>>,
    /// While a sum's coefficients are found: fields are worked out as written.
    probing: Cell<bool>,
    /// Things made while running (`rows`).
    rows: RefCell<Vec<rows::RowsOf<'a>>>,
    /// A field written in the prelude is being worked out (`pattern_reads`).
    in_prelude: Cell<bool>,
    /// Whether the field being worked out is written in a library definition the program
    /// narrows (`Model::narrowed_lits`): it names what is kept.
    lib_named: Cell<bool>,
    /// The second part of a `for` a count reads (`[s for s: SaveEdit in xs for keep in …].len`), by
    /// the first part's pattern: an event counts only where it gives the member.
    count_keeps: RefCell<HashMap<usize, (&'a ast::Clause, &'a ast::Pattern)>>,
    /// The kept values read inside another field (not only by the walk of a thing's fields).
    read_inside: RefCell<BTreeSet<usize>>,
    /// An event's place is read: each event handed in takes the next.
    places_used: Cell<bool>,
    /// The key of the row the arm being written made (`place`, `n`).
    made_key: RefCell<Option<TokenStream>>,
    /// The input whose arm is being written.
    arm_input: Cell<Option<usize>>,
    /// A test that keeps some rows (`{ deleted: false }`) is being looked at: what it reads
    /// is no reading of a row's flag (`find_drops`).
    row_filter: Cell<bool>,
    /// The rows something reads whole, with none left out: none of them may be dropped.
    rows_whole: RefCell<BTreeSet<usize>>,
    /// The rows whose view is being lowered for the page (an element's address holds the key).
    page_row: Cell<Option<usize>>,
    /// What is kept is settled (the first pass found the sums, flips, flags and drops).
    settled: Cell<bool>,
    /// The page's functions beside `App` (a row's HTML, `row_html`).
    page_fns: RefCell<Vec<(Ident, TokenStream)>>,
    /// The elements (by their paths) whose inside is a part whose nodes come and go (`page`).
    region_paths: RefCell<BTreeSet<String>>,
    /// A region's method is being written, which names the page's types by their last names.
    short_names: Cell<bool>,
    /// While the start of what a row keeps is worked out where it is made: the rows, and the
    /// moment it is made in (`row_given`).
    making_start: RefCell<Option<(usize, Moment<'a>)>>,
    /// The handlers inside rows that step over a topic (`answer: EventHandler: { events:
    /// every_todo, … }`): the rows, the handler (in the rows' template) and the topic.
    row_ons: RefCell<Vec<(usize, Rc<Obj<'a>>, usize)>>,
    /// The maps of rows the arm being written changes (a row made, dropped or stepped there).
    rows_written: RefCell<BTreeSet<String>>,
    /// The page's methods beside `page_html` (a part whose nodes come and go, `region_fn`).
    page_methods: RefCell<Vec<(Ident, TokenStream)>>,
    /// What the arm being written keeps of the program as it was at its start, for the page's
    /// parts whose nodes come and go (`let was = …;`, `region_fn`).
    arm_was: RefCell<Option<TokenStream>>,
    /// The kept values the arm whose page parts are being written changed.
    arm_written: RefCell<BTreeSet<usize>>,
    /// The nodes a part whose nodes come and go puts in, each written by a `const` or a
    /// function of its own (`page`).
    node_fns: RefCell<Vec<page::NodeFn>>,
    /// The page's HTML is being written with the nodes' `const`s and functions.
    node_calls: Cell<bool>,
    /// The node whose function is being written (not written by itself).
    skip_sig: RefCell<Option<String>>,
    /// While a region's method is written: which arm each choice shows, by the value and the
    /// pattern (`page`'s `choice_flags`), and where that is worked out (at the method's start, or
    /// of a row's changes).
    region_choices: RefCell<Vec<(String, TokenStream, TokenStream, bool)>>,
    region_lets: RefCell<Vec<TokenStream>>,
    row_lets: RefCell<Vec<TokenStream>>,
    /// The rows whose own changes are being written.
    region_row: Cell<Option<usize>>,
    /// The program's fields worked out at run time to a number, by their Rust: a method that
    /// reads one more than once works it out once, named for its field (`page`'s `bind_named`).
    named: RefCell<Vec<(String, String)>>,
    /// The program's postlude (`graph_compiler::book::passes`), made the first time a pass is
    /// asked.
    postlude: RefCell<Option<Rc<graph_compiler::book::passes::Postlude>>>,
    /// How many of the kept values the keep policy has been asked about.
    kept_asked: Cell<usize>,
    /// The warnings the passes gave (`W-KEEPS-ALL`).
    warnings: RefCell<Vec<Error>>,
    /// What is known where code is being written inside the arms of a `match` (`lists`).
    facts: RefCell<Vec<lists::Fact>>,
    /// The kept whole numbers proved equal to a growing list's length (`lists`).
    proofs: RefCell<HashMap<(usize, usize), bool>>,
}

/// How deep fields may be read through each other (a definition that names itself, `join`
/// of a list of texts, reads itself once a member); past it a field reads itself.
const MAX_FIELD_DEPTH: usize = 1000;

/// How deep deliveries straight into a thing inside may nest (a chain of things each sending
/// to the next); a cycle is found long before, so past it something else has gone wrong.
const MAX_DELIVERY_DEPTH: usize = 64;

/// How many times the watches may look again after one run before the program is taken to be
/// one whose watches keep changing what they watch.
const MAX_LOOKS: usize = 16;

/// The token the generator writes where an event joins the run's queue (`__graph_queue(In::Left
/// (…));`), replaced in `write` by the queue's own form: `next = Some(…)` when no arm adds more
/// than one, else `queue.push_back(…)`.
const QUEUE_PUSH: &str = "__graph_queue";

/// The token the generator writes where a row is dropped (its flag that never goes back was
/// set), replaced in the row's arm by the removal from its map.
const DROP_ROW: &str = "__graph_drop_row";


/// The `App` of a program on events, or `None` when the program has no input.
pub(crate) fn app(program: &ast::Program) -> R<Option<TokenStream>> {
    let lib = graph_compiler::book::library::library_program()?;
    app_with(program, &lib)
}

/// The `App` of a program on events read with the library `lib`.
fn app_with(program: &ast::Program, lib: &ast::Program) -> R<Option<TokenStream>> {
    app_and_warnings(program, lib).map(|(a, _)| a)
}

/// The `App` of a program on events read with the library `lib`, and the warnings the passes
/// gave while it was written (`W-KEEPS-ALL`).
fn app_and_warnings(program: &ast::Program, lib: &ast::Program) -> R<(Option<TokenStream>, Vec<Error>)> {
    let m = Model::new(program, lib);
    let l = L::new(&m)?;
    if !l.inputs.borrow().iter().any(|i| !i.runtime) {
        return Ok((None, Vec::new()));
    }
    l.walk()?;
    l.name_kept_by_field();
    // on events: something reads an input, or a thing has one
    if l.kept.borrow().is_empty() && l.ons.borrow().is_empty() && !l.inputs.borrow().iter().any(|i| i.owner.is_some()) {
        return Ok((None, Vec::new()));
    }
    // (`fn`s that say the same written once, as for every program)
    let app = l.lower().map(|t| Some(crate::post::share_tokens(t)))?;
    Ok((app, l.warnings.take()))
}

/// The warnings the passes give while the `App` of a program on events is written
/// (`W-KEEPS-ALL`), for `cargo graph lint` and the tests (`graph!` cannot show a warning),
/// those a `// silence:` comment names among them: the host leaves those out with the
/// compiler's own (`cargo graph lint`). A program the generator does not write yet gives
/// that error.
pub fn app_warnings(program: &ast::Program) -> R<Vec<Error>> {
    let lib = graph_compiler::book::library::library_program()?;
    app_and_warnings(program, &lib).map(|(_, w)| w)
}

/// The kinds of event a program declares (with their fields) and the things with an id it
/// names, read with the files it includes as the library is: for a host that hands events in
/// as the program writes them.
pub fn hearing(program: &ast::Program, included: Vec<ast::Item>) -> R<(Vec<(String, Vec<String>)>, Vec<String>)> {
    let mut lib = (*graph_compiler::book::library::library_program()?).clone();
    lib.items.extend(included);
    let m = Model::new(program, &lib);
    let kinds = m.kinds.iter().filter(|k| k.user).map(|k| (k.name.to_string(), k.fields.iter().map(|(f, _)| f.to_string()).collect())).collect();
    let l = L::new(&m)?;
    let mut things: Vec<String> = Vec::new();
    for i in l.inputs.borrow().iter() {
        if let Some(o) = &i.owner {
            let n = o.path.join(".");
            if !things.contains(&n) {
                things.push(n);
            }
        }
    }
    things.extend(m.outside.iter().filter(|o| o.1).map(|o| o.0.to_string()));
    Ok((kinds, things))
}

impl<'a> L<'a> {
    fn new(m: &'a Model<'a>) -> R<L<'a>> {
        let mut roots = Vec::new();
        let mut seen = HashSet::new();
        for st in &m.order {
            let Some(n) = st.left.as_name() else { continue };
            let name = n.name.as_str();
            if m.narrowed.contains(name) || m.text_sets.iter().any(|(n, _)| *n == name) || m.tag_of.contains_key(name) || m.kind_of.contains_key(name) || m.outside_of.contains_key(name) || m.topic_of.contains_key(name) || !seen.insert(name) {
                continue;
            }
            // a name said more than once is a check, proved when compiling
            if m.user.get(name).is_some_and(|v| v.len() > 1) {
                continue;
            }
            roots.push((name, *st));
        }
        let l = L {
            m,
            roots,
            root_objs: RefCell::new(HashMap::new()),
            inputs: RefCell::new(Vec::new()),
            kept: RefCell::new(Vec::new()),
            kept_of: RefCell::new(HashMap::new()),
            ons: RefCell::new(Vec::new()),
            tag_enums: RefCell::new(Vec::new()),
            texts_used: RefCell::new(BTreeSet::new()),
            kind_enums: RefCell::new(Vec::new()),
            structs: RefCell::new(BTreeSet::new()),
            outs: RefCell::new(Vec::new()),
            consts: RefCell::new(Vec::new()),
            moment: RefCell::new(vec![Moment::Now]),
            statics: RefCell::new(None),
            static_out: RefCell::new(Vec::new()),
            assigned: RefCell::new(Vec::new()),
            prelude: RefCell::new(Vec::new()),
            snapshots: RefCell::new(BTreeSet::new()),
            reads: RefCell::new(None),
            writes: RefCell::new(None),
            step_fns: RefCell::new(Vec::new()),
            states: RefCell::new(Vec::new()),
            pools: RefCell::new(Vec::new()),
            rule_bodies: RefCell::new(HashMap::new()),
            state_typing: Cell::new(false),
            step_self: Cell::new(None),
            owned: Cell::new(false),
            snapshot_mode: Cell::new(false),
            entity_used: Cell::new(false),
            hosts_used: RefCell::new(BTreeSet::new()),
            host_fields: RefCell::new(HashMap::new()),
            naming: RefCell::new(Vec::new()),
            depth: Cell::new(0),
            touched: Cell::new(0),
            rates: RefCell::new(Vec::new()),
            answering: RefCell::new(Vec::new()),
            watching: RefCell::new(Vec::new()),
            delivering: RefCell::new(Vec::new()),
            pending: RefCell::new(Vec::new()),
            sent_locals: Cell::new(0),
            exact: RefCell::new(HashMap::new()),
            cond_depth: Cell::new(0),
            stepped: RefCell::new(BTreeSet::new()),
            cyclic: RefCell::new(BTreeSet::new()),
            in_looks: Cell::new(false),
            page: RefCell::new(None),
            methods: RefCell::new(Vec::new()),
            arm_snaps: RefCell::new(BTreeSet::new()),
            field_stack: RefCell::new(Vec::new()),
            count_readers: RefCell::new(HashMap::new()),
            sums: RefCell::new(Vec::new()),
            probing: Cell::new(false),
            rows: RefCell::new(Vec::new()),
            read_inside: RefCell::new(BTreeSet::new()),
            count_keeps: RefCell::new(HashMap::new()),
            in_prelude: Cell::new(false),
            lib_named: Cell::new(false),
            places_used: Cell::new(false),
            made_key: RefCell::new(None),
            arm_input: Cell::new(None),
            row_filter: Cell::new(false),
            rows_whole: RefCell::new(BTreeSet::new()),
            page_row: Cell::new(None),
            settled: Cell::new(false),
            page_fns: RefCell::new(Vec::new()),
            page_methods: RefCell::new(Vec::new()),
            rows_written: RefCell::new(BTreeSet::new()),
            region_paths: RefCell::new(BTreeSet::new()),
            row_ons: RefCell::new(Vec::new()),
            making_start: RefCell::new(None),
            short_names: Cell::new(false),
            arm_was: RefCell::new(None),
            arm_written: RefCell::new(BTreeSet::new()),
            node_fns: RefCell::new(Vec::new()),
            node_calls: Cell::new(false),
            skip_sig: RefCell::new(None),
            region_choices: RefCell::new(Vec::new()),
            region_lets: RefCell::new(Vec::new()),
            row_lets: RefCell::new(Vec::new()),
            region_row: Cell::new(None),
            named: RefCell::new(Vec::new()),
            postlude: RefCell::new(None),
            kept_asked: Cell::new(0),
            warnings: RefCell::new(Vec::new()),
            facts: RefCell::new(Vec::new()),
            proofs: RefCell::new(HashMap::new()),
        };
        // the inputs: the program's things' lists of events nothing gives (a thing anywhere in a
        // value, `counter → plus`), then the topics
        for (name, _) in l.roots.clone() {
            let Ok(V::Obj(o)) = l.root(name) else { continue };
            l.thing_inputs(&o, 0, None);
        }
        for (name, member, runtime) in &m.topics {
            l.inputs.borrow_mut().push(Input {
                name: name.to_string(),
                variant: format_ident!("{}", camel(name)),
                member,
                member_env: if *runtime { Env::lib() } else { Env::default() },
                owner: None,
                runtime: *runtime,
                var: RefCell::new(None),
                started: Cell::new(false),
                watches: Vec::new(),
                written_in: None,
                rows: None,
            });
        }
        // the handlers inside each row that step over a topic
        for r in 0..l.rows.borrow().len() {
            let t = l.rows.borrow()[r].template.clone();
            l.row_handlers(r, &t, 0);
        }
        l.find_page()?;
        Ok(l)
    }

    /// The handlers in a row's fields that step over a topic (`answer: EventHandler: { events:
    /// every_todo, … }`): each row's, stepped by the topic's events (`row_ons`).
    fn row_handlers(&self, r: usize, o: &Rc<Obj<'a>>, depth: usize) {
        if depth > 4 {
            return;
        }
        for f in o.names() {
            let Some((e, p, false)) = o.entry(f) else { continue };
            if p.lib || !self.makes_obj(e, p.lib) {
                continue;
            }
            let Ok(V::Obj(x)) = self.field(o, f) else { continue };
            if self.is_handler(&x) && !x.own_id && x.has("events") {
                if let Ok(V::Input(t)) = self.at(Moment::Now, || self.field(&x, "events")) {
                    if self.inputs.borrow()[t].owner.is_none() && !self.row_ons.borrow().iter().any(|(_, y, _)| y.path == x.path) {
                        self.row_ons.borrow_mut().push((r, x.clone(), t));
                    }
                }
            }
            self.row_handlers(r, &x, depth + 1);
        }
    }

    /// The inputs of the thing `o` (and of the things in its fields the program writes, at
    /// any depth): a handler's `events` nobody narrows, of the kinds its arms name, and
    /// any other list of events nothing gives, each named for its path (`CounterPlus`).
    fn thing_inputs(&self, o: &Rc<Obj<'a>>, depth: usize, rows: Option<usize>) {
        let l = self;
        if depth > 8 {
            return;
        }
        let name = o.path.join("_");
        let name = name.as_str();
        let shown = o.path.join(" → ");
        // only an `EventHandler` hears events (an `id` alone makes nothing hear); a page hears
        // only its parts' changes, which `page` lowers
        let hears = o.own_id && (l.m.lit_handler == 0 || l.is_handler(o)) && !l.is_page(o);
        for f in o.names().into_iter().filter(|_| hears) {
            if let Some((e, p, true)) = o.entry(f) {
                // a handler's `events`, nobody narrowing it: it takes the kinds its arms name
                // (`takes`), or the set it narrows `event` to; one that steps over a list it says takes no input
                let heard = if f == "events" && o.lits().any(|x| x == l.m.lit_handler) && l.m.lit_handler != 0 {
                    l.m.takes(o)
                } else {
                    None
                };
                // (a handler whose arms name no kind takes nothing: no input)
                if heard.as_ref().is_some_and(|(r, _, _)| matches!(r.kind, ast::ExprKind::Never)) {
                    continue;
                }
                let member = match &heard {
                    Some((r, _, _)) => Some(*r),
                    None => list_set(e).filter(|m| l.m.events_set(m)),
                };
                if let Some(member) = member {
                    let p_env = heard.as_ref().map_or_else(|| p.env.clone(), |(_, env, _)| env.clone());
                    // a handler that hears only changes of values is handed nothing from
                    // outside
                    let inside_only = heard.is_some() && l.m.heard_parts(member).iter().all(|x| l.m.is_changed(x));
                    let path = if o.names().iter().filter(|g| matches!(o.entry(g), Some((x, _, true)) if list_set(x).is_some())).count() > 1 { format!("{name}_{f}") } else { name.to_string() };
                    l.inputs.borrow_mut().push(Input {
                        // as the runtime names it: the thing, or the thing → the list
                        name: if path == name { shown.clone() } else { format!("{shown} → {f}") },
                        variant: format_ident!("{}", camel(&path)),
                        member,
                        member_env: p_env,
                        owner: Some(o.clone()),
                        runtime: inside_only,
                        var: RefCell::new(None),
                        started: Cell::new(false),
                        watches: heard.as_ref().map(|(r, env, _)| l.m.watched(r).into_iter().map(|x| (x, env.clone())).collect()).unwrap_or_default(),
                        written_in: heard.as_ref().map(|(_, _, lit)| *lit),
                        rows,
                    });
                }
            }
        }
        // the things in the fields the program writes (an element that hears, in a component)
        for f in o.names() {
            if let Some((e, p, false)) = o.entry(f) {
                if !p.lib && self.makes_obj(e, p.lib) {
                    if let Ok(V::Obj(x)) = self.field(o, f) {
                        self.thing_inputs(&x, depth + 1, rows);
                    }
                }
                // things made while running, one per event of an input
                if !p.lib {
                    if let Some(r) = self.rows_in(o, f, e, &p.env) {
                        let t = self.rows.borrow()[r].template.clone();
                        self.thing_inputs(&t, depth + 1, Some(r));
                    }
                }
            }
        }
    }

    fn moment(&self) -> Moment<'a> {
        self.moment.borrow().last().cloned().unwrap_or(Moment::Now)
    }

    fn at<T>(&self, m: Moment<'a>, f: impl FnOnce() -> R<T>) -> R<T> {
        self.moment.borrow_mut().push(m);
        let r = f();
        self.moment.borrow_mut().pop();
        r
    }

    fn statics_on(&self) -> bool {
        self.statics.borrow().is_some()
    }

    // ------------------------------------------------------------ objects

    /// A statement's value: an object, or what its expression gives.
    fn root(&self, name: &str) -> R<V<'a>> {
        if let Some(v) = self.root_objs.borrow().get(name) {
            return Ok(v.clone());
        }
        let st = self.roots.iter().find(|(n, _)| *n == name).map(|(_, s)| *s);
        let Some(st) = st else { return not_built(format!("`{name}` is no value of the program")) };
        let v = if self.makes_obj(&st.right, false) {
            V::Obj(self.make_obj(&st.right, &Env::default(), vec![name.to_string()], vec![true])?)
        } else {
            self.naming.borrow_mut().push((name.to_string(), true));
            let v = self.eval(&st.right, &Env::default());
            self.naming.borrow_mut().pop();
            v?
        };
        if matches!(v, V::Obj(_)) {
            self.root_objs.borrow_mut().insert(name.to_string(), v.clone());
        }
        Ok(v)
    }

    /// Whether an expression makes a struct that is no event (`Counter: { id }`, `{ … }`).
    fn makes_obj(&self, e: &ast::Expr, lib: bool) -> bool {
        // (an `f"…"` is a `Str`, written where it is: `eval_inner`)
        if is_fstring(e) {
            return false;
        }
        match &e.kind {
            ast::ExprKind::Struct { entries } => !entries.iter().any(|en| matches!(en, ast::Entry::Copy { .. })),
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
                let mut parts = Vec::new();
                flatten_both(e, &mut parts);
                let _ = (left, right);
                !parts.iter().any(|p| matches!(&p.kind, ast::ExprKind::Name(n) if self.m.kind_of.contains_key(n.name.as_str()) || self.m.sets.contains(n.name.as_str())))
                    && parts.iter().any(|p| match &p.kind {
                        ast::ExprKind::Struct { .. } => true,
                        ast::ExprKind::Name(n) => self.m.defs(&n.name, lib).is_some_and(|(sts, l)| sts.iter().any(|st| self.makes_obj(&st.right, l))),
                        _ => false,
                    })
            }
            // (a kind of event is no struct: `onclick: Destroy` is the event)
            ast::ExprKind::Name(n) => self.m.narrowed.contains(n.name.as_str()) && !self.m.kind_of.contains_key(n.name.as_str()) && self.m.defs(&n.name, lib).is_some_and(|(sts, l)| sts.iter().any(|st| self.makes_obj(&st.right, l))),
            _ => false,
        }
    }

    fn make_obj(&self, e: &'a ast::Expr, env: &Env<'a>, path: Vec<String>, named: Vec<bool>) -> R<Rc<Obj<'a>>> {
        let mut pieces = Vec::new();
        self.pieces(e, env, env.is_lib(), &mut pieces, 0)?;
        let own_id = pieces.iter().any(|p| own_id_entries(p.entries));
        Ok(Rc::new(Obj { pieces, path, named, own_id, sets: &self.m.sets, memo: RefCell::new(HashMap::new()), itself: &self.m.itself }))
    }

    fn pieces(&self, e: &'a ast::Expr, env: &Env<'a>, lib: bool, out: &mut Vec<Piece<'a>>, depth: usize) -> R<()> {
        if depth > 32 {
            return not_built("a definition made of itself");
        }
        match &e.kind {
            ast::ExprKind::Struct { entries } => {
                out.push(Piece { entries, env: env.clone(), lit: key(e), lib, around: false });
                // what the braces say of a member that is the struct itself (`self: f"…"`) is
                // one more piece of it, read in the braces' scope (`owners.rs`)
                for en in entries.iter() {
                    if let ast::Entry::Statement(st) = en {
                        if st.left.as_name().is_some_and(|n| self.m.itself.contains(n.name.as_str())) {
                            let from = out.len();
                            self.pieces(&st.right, env, lib, out, depth + 1)?;
                            for p in &mut out[from..] {
                                p.around = true;
                            }
                        }
                    }
                }
            }
            // an `f"…"` narrowed by a struct set (`Html: f"…"`): that set takes the template's
            // parts, its `template` and `values` (the evaluator's `templates.rs`)
            ast::ExprKind::Binary { op: ast::BinOp::Both, right, .. } if depth > 0 && is_fstring(e) => {
                self.pieces(right, env, lib, out, depth + 1)?;
            }
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
                // `attrs: { … }` with `attrs` a field around (a component's `attrs`): that
                // struct, narrowed
                if let ast::ExprKind::Name(n) = &left.kind {
                    if self.m.defs(&n.name, lib).is_none() && self.in_frames(&n.name, env) {
                        self.pieces(right, env, lib, out, depth + 1)?;
                        if let V::Obj(x) = self.lookup(&n.name, 0, env)? {
                            out.extend(x.pieces.iter().map(|p| Piece { entries: p.entries, env: p.env.clone(), lit: p.lit, lib: p.lib, around: p.around }));
                        }
                        return Ok(());
                    }
                }
                self.pieces(right, env, lib, out, depth + 1)?;
                self.pieces(left, env, lib, out, depth + 1)?;
            }
            ast::ExprKind::Name(n) => {
                if self.m.sets.contains(n.name.as_str()) {
                    return Ok(());
                }
                let Some((sts, is_lib)) = self.m.defs(&n.name, lib) else {
                    // a struct a field around holds (`button: attrs: { … }`): its pieces
                    if self.in_frames(&n.name, env) {
                        if let V::Obj(x) = self.lookup(&n.name, 0, env)? {
                            out.extend(x.pieces.iter().map(|p| Piece { entries: p.entries, env: p.env.clone(), lit: p.lit, lib: p.lib, around: p.around }));
                            return Ok(());
                        }
                    }
                    return not_built(format!("nothing called `{}`", n.name));
                };
                let denv = if is_lib { Env::lib() } else { Env::default() };
                for st in sts {
                    self.pieces(&st.right, &denv, is_lib, out, depth + 1)?;
                }
            }
            // a struct an operator works out, narrowed (`Pressure: ((volts - sensor_zero) /
            // sensitivity)`): its pieces
            ast::ExprKind::Binary { op: ast::BinOp::Add | ast::BinOp::Sub | ast::BinOp::Mul | ast::BinOp::Div, .. } => {
                if let V::Obj(x) = self.eval(e, env)? {
                    out.extend(x.pieces.iter().map(|p| Piece { entries: p.entries, env: p.env.clone(), lit: p.lit, lib: p.lib, around: p.around }));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A field of an object, as the moment reads it.
    fn field(&self, o: &Rc<Obj<'a>>, name: &str) -> R<V<'a>> {
        let d = self.depth.get();
        if d > MAX_FIELD_DEPTH {
            return not_built(format!("`{}.{name}` worked out from itself", o.path.join(".")));
        }
        self.depth.set(d + 1);
        self.field_stack.borrow_mut().push((o.clone(), name.to_string()));
        let trace = trace_on();
        if trace {
            TRACE_FIELDS.with(|t| t.borrow_mut().push(format!("{}.{name}", o.path.join("."))));
        }
        let r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || self.field_inner(o, name));
        // (a number the program's field is worked out to from the program as it is now: named for
        // the field where a method reads it more than once, `page`'s `bind_named`)
        if let Ok(V::Rust(rv)) = &r {
            let free = |n: &str| mentions(&rv.ts, n);
            if !rv.place && matches!(rv.ty, Ty::I32 | Ty::I64) && matches!(self.moment(), Moment::Now) && self.page_row.get().is_none() && free("self") && !free("k") && !free("was_row") && !free("was") && syn::parse_str::<Ident>(name).is_ok() {
                let t = rv.ts.to_string();
                let mut nb = self.named.borrow_mut();
                if !nb.iter().any(|(x, _)| *x == t) {
                    nb.push((t, name.to_string()));
                }
            }
        }
        if trace {
            TRACE_FIELDS.with(|t| t.borrow_mut().pop());
        }
        self.field_stack.borrow_mut().pop();
        self.depth.set(d);
        r
    }

    fn field_inner(&self, o: &Rc<Obj<'a>>, name: &str) -> R<V<'a>> {
        if let Some(v) = o.memo.borrow().get(name) {
            return Ok(v.clone());
        }
        // a field a row is given, read where the row is not being made: the row's
        if let Some(v) = self.row_given(o, name) {
            return v;
        }
        // a sum of counts: the one number kept
        if !self.probing.get() {
            let sum = self.sums.borrow().iter().find(|x| Rc::ptr_eq(&x.obj, o) && x.field == name).map(|x| (x.kept, x.start.clone(), x.choose.clone()));
            if let Some((k, start, choose)) = sum {
                if let Some((a, b)) = choose {
                    // one of two values, by the kept `bool`
                    return match (self.moment(), self.read_kept(k)?) {
                        (Moment::Init, _) if !self.statics_on() => Ok(a),
                        (_, V::Bool(false)) => Ok(a),
                        (_, V::Bool(true)) => Ok(b),
                        (_, flag) => {
                            let scrut = self.scrut(&flag)?;
                            Ok(V::Cases(Rc::new(Cases { scrut, arms: vec![(quote!(true), b), (quote!(false), a)], bind: None })))
                        }
                    };
                }
                if matches!(self.moment(), Moment::Init) && !self.statics_on() {
                    return Ok(start);
                }
                return self.read_kept(k);
            }
        }
        // what an `EventMapping` answers with, as the library works it out from its rate
        // (`rates`, `rate`, `heard`): the events of the run it sends in
        if o.lits().any(|l| l == self.m.lit_map) && matches!(name, "event" | "events" | "rates" | "rate" | "heard") {
            return self.mapping_field(o, name);
        }
        // what an `EventHandler` takes and steps over, as the runtime gives it: `event` the
        // event of this step (`Init` at the start), `steps` its `events` (or what its rate
        // leaves of it)
        if self.is_handler(o) && matches!(name, "event" | "steps" | "rates" | "rate" | "sent") {
            return self.handler_field(o, name);
        }
        // a handler's `states`: the value one step ago, and before, kept as the fold needs it
        if name == "states" && self.is_handler(o) {
            return Ok(V::States(o.clone()));
        }
        // its `state`: the value one step ago, none at the start
        if name == "state" && self.is_handler(o) {
            return self.index(V::History(o.clone()), V::Int(1, None));
        }
        let Some((e, p, set)) = o.entry(name) else {
            return not_built(format!("`{}` has no field `{name}`", o.path.join(".")));
        };
        if set {
            if let Some(i) = self.input_of(o, name) {
                self.touched.set(self.touched.get() + 1);
                return Ok(V::Input(i));
            }
            return Ok(V::Set);
        }
        let mut env = p.env.push(FrameKind::Obj(o.clone()));
        if p.around {
            env = env.push(FrameKind::Obj(o.clone()));
        }
        // (a field written in the prelude: the names its patterns read are the prelude's)
        let outer_prelude = self.in_prelude.replace(self.m.prelude_lits.contains(&p.lit));
        let outer_named = self.lib_named.replace(p.lib && self.m.narrowed_lits.contains(&p.lit));
        let r = self.field_value(o, name, e, p.lib, env);
        self.in_prelude.set(outer_prelude);
        self.lib_named.set(outer_named);
        r
    }

    /// `field_inner` once the expression is found: `e`, written in a piece of the library or
    /// not (`lib`), read in `env`.
    fn field_value(&self, o: &Rc<Obj<'a>>, name: &str, e: &'a ast::Expr, lib: bool, env: Env<'a>) -> R<V<'a>> {
        // a value kept as each event arrives, read in the arm after it was stepped: what is kept
        // (worked out once, `self.total`, not again from the event)
        if let (Moment::Arm { .. }, false) = (self.moment(), self.statics_on()) {
            let k = self.kept_of.borrow().get(&(key(e), key(&**o))).copied();
            if let Some(k) = k {
                let plain = {
                    let kb = self.kept.borrow();
                    !kb[k].derived && kb[k].parts.is_none() && kb[k].part_of.is_none() && matches!(kb[k].form, Form::Newest(..))
                };
                if plain && self.assigned.borrow().contains(&k) && self.kept_row(k).is_none() {
                    return self.at(Moment::Now, || self.read_kept(k));
                }
            }
        }
        // (a format's or a template's own fields are no part of a name)
        let named = (!lib || self.lib_named.get()) && !o.lits().any(|l| l == self.m.lit_format || l == self.m.lit_template);
        if self.makes_obj(e, lib) {
            let mut path = o.path.clone();
            path.push(name.to_string());
            let mut nm = o.named.clone();
            nm.push(named);
            let v = V::Obj(self.make_obj(e, &env, path, nm)?);
            o.memo.borrow_mut().insert(name.to_string(), v.clone());
            return Ok(v);
        }
        // a field that walks a kept list by naming its own definition on the list's rest
        if let Some(v) = self.self_walk(o, name, e, &env)? {
            return Ok(v);
        }
        self.naming.borrow_mut().push((name.to_string(), named));
        // (while the app is made, a value that reads what is kept is no constant of the
        // instance: it is what is kept at that moment)
        let outer = self.statics_on().then(|| self.reads.borrow_mut().replace(BTreeSet::new()));
        let v = self.eval(e, &env);
        let reads_kept = match outer {
            Some(outer) => {
                let read = std::mem::replace(&mut *self.reads.borrow_mut(), outer).unwrap_or_default();
                if let Some(r) = self.reads.borrow_mut().as_mut() {
                    r.extend(read.iter().copied());
                }
                !read.is_empty()
            }
            None => false,
        };
        // the newest members of an input, kept as they are (`moves: notices[0..100]`)
        let v = match v {
            Ok(V::Window(i, n)) => match self.moment() {
                Moment::Init => Ok(V::List(Rc::new(Vec::new()))),
                _ => self.keep(i, key(e), Form::Window(n, None)).and_then(|k| self.read_kept(k)),
            },
            other => other,
        };
        self.naming.borrow_mut().pop();
        // a number an instance gives is a constant named for its field
        // (a field kept as events arrive is no constant either, at the start)
        let kept_field = self.kept_of.borrow().contains_key(&(key(e), key(&**o)));
        if o.path.len() == 1 && named && !reads_kept && !kept_field {
            return v.map(|v| self.named_number(o, name, v));
        }
        v
    }

    fn is_handler(&self, o: &Obj<'a>) -> bool {
        self.m.lit_handler != 0 && o.lits().any(|l| l == self.m.lit_handler)
    }

    /// `event` and `steps` of an `EventHandler`.
    fn handler_field(&self, o: &Rc<Obj<'a>>, name: &str) -> R<V<'a>> {
        let rate = self.rate_of(o)?;
        let answering = self.answering.borrow().iter().rev().find(|(k, _)| *k == Rc::as_ptr(o) as usize).map(|(_, v)| v.clone());
        match name {
            "event" => {
                if let Some(events) = answering {
                    // a group is heard whole; any other rate passes one event at a time
                    return match rate {
                        Some(RateKind::Groups { .. }) => Ok(events),
                        _ => self.index(events, V::Int(0, None)),
                    };
                }
                if rate.is_some() {
                    return not_built("`event` of a handler with a rate, read where it does not step");
                }
                match self.field(o, "events")? {
                    V::Input(i) => match self.moment() {
                        Moment::Arm { input, ev } if input == i => Ok(ev),
                        Moment::Init => match self.m.init {
                            Some(k) => Ok(V::Kind(k)),
                            None => not_built("a handler's first event, with no `Init` in the library"),
                        },
                        _ => Ok(V::Receive(i)),
                    },
                    other => not_built(format!("a handler stepping over {}", other.describe())),
                }
            }
            "steps" if rate.is_none() => self.field(o, "events"),
            _ => not_built(format!("the field `{name}` of a handler read")),
        }
    }

    /// The rate written on a handler, if any: of the library's rates (`Model::rates`, read
    /// from `EventHandler`'s `rates`), the one whose field is written.
    fn rate_of(&self, o: &Rc<Obj<'a>>) -> R<Option<RateKind<'a>>> {
        let written: Vec<&'a RateDef<'a>> = self.m.rates.iter().filter(|r| matches!(o.entry(r.field), Some((_, _, false)))).collect();
        match written.as_slice() {
            [] => Ok(None),
            [r] => {
                let v = self.field(o, r.field)?;
                Ok(Some(match &r.shape {
                    RateShape::Quiet { request, number, answer } => RateKind::Quiet { ms: v, request: *request, number, answer: *answer },
                    RateShape::AtMost { time } => RateKind::AtMost { ms: v, time },
                    RateShape::Groups => match v {
                        V::Int(n, _) if (1..=4096).contains(&n) => RateKind::Groups { n: n as usize, field: r.field },
                        _ => return not_built("a group whose size is a set of many sizes"),
                    },
                }))
            }
            _ => {
                let names: Vec<&str> = written.iter().map(|r| r.field).collect();
                Err(Error::new("E-MATCH", sp(), format!("`{}` has more than one rate (`{}`): one a piece", o.path.join("."), names.join("`, `"))))
            }
        }
    }

    /// `event` and `events` of an `EventMapping`: with no rate, the event handed in (`each[0]`);
    /// with one, what the rate answers with (set while it sends).
    fn mapping_field(&self, o: &Rc<Obj<'a>>, name: &str) -> R<V<'a>> {
        let answering = self.answering.borrow().iter().rev().find(|(k, _)| *k == Rc::as_ptr(o) as usize).map(|(_, v)| v.clone());
        let events = match answering {
            Some(v) => v,
            None => {
                if self.rate_of(o)?.is_some() {
                    return not_built(format!("`{name}` of a mapping with a rate read where it does not send"));
                }
                if !matches!(name, "event" | "events") {
                    return not_built(format!("the field `{name}` of a mapping read"));
                }
                let each = self.field(o, "each")?;
                match self.index(each, V::Int(0, None))? {
                    V::NoneV => V::List(Rc::new(Vec::new())),
                    e => V::List(Rc::new(vec![e])),
                }
            }
        };
        match name {
            "events" => Ok(events),
            "event" => self.index(events, V::Int(0, None)),
            _ => not_built(format!("the field `{name}` of a mapping read")),
        }
    }

    fn input_of(&self, o: &Rc<Obj<'a>>, field: &str) -> Option<usize> {
        let ins = self.inputs.borrow();
        let (e, _, _) = o.entry(field)?;
        // a handler's input is its `events`, of the kinds it takes
        let events = field == "events" && self.is_handler(o);
        ins.iter().position(|i| i.owner.as_ref().is_some_and(|w| Rc::ptr_eq(w, o)) && (events || std::ptr::eq(i.member, list_set(e).unwrap_or(e))))
    }

    // ------------------------------------------------------------ names

    fn lookup(&self, name: &str, mut up: u32, env: &Env<'a>) -> R<V<'a>> {
        let mut f = &env.0;
        let mut lib = false;
        while let Some(fr) = f {
            match &fr.kind {
                FrameKind::Lib => lib = true,
                FrameKind::Obj(o) => {
                    if o.has(name) {
                        if up == 0 {
                            return self.field(o, name);
                        }
                        up -= 1;
                    }
                    // a member every struct has that is the struct itself (`self`): the value
                    if o.is_itself(name) {
                        if up == 0 {
                            return Ok(V::Obj(o.clone()));
                        }
                        up -= 1;
                    }
                }
                FrameKind::Locals(bs) => {
                    if let Some((_, v)) = bs.iter().rev().find(|(n, _)| n == name) {
                        if up == 0 {
                            return Ok(v.clone());
                        }
                        up -= 1;
                    }
                }
                FrameKind::Hide(ns) => {
                    if ns.iter().any(|n| n == name) {
                        if up == 0 {
                            return not_built(format!("`{name}` read inside the event that makes it"));
                        }
                        up -= 1;
                    }
                }
            }
            f = &fr.up.0;
        }
        self.global(name, lib)
    }

    fn global(&self, name: &str, lib: bool) -> R<V<'a>> {
        let m = self.m;
        if name == "None" && !m.user.contains_key("None") {
            return Ok(V::NoneV);
        }
        if m.sets.contains(name) && !m.user.contains_key(name) {
            return Ok(V::Set);
        }
        if let Some(&t) = m.tag_of.get(name) {
            return Ok(V::Tag(t));
        }
        if let Some(&k) = m.kind_of.get(name) {
            return Ok(V::Kind(k));
        }
        if let Some(&o) = m.outside_of.get(name) {
            return Ok(V::Outside(o));
        }
        if m.topic_of.contains_key(name) {
            let i = self.inputs.borrow().iter().position(|i| i.owner.is_none() && i.name == name);
            if let Some(i) = i {
                self.touched.set(self.touched.get() + 1);
                return Ok(V::Input(i));
            }
        }
        if !lib && self.roots.iter().any(|(n, _)| *n == name) {
            return self.root(name);
        }
        if m.sets.contains(name) {
            return Ok(V::Set);
        }
        match m.defs(name, lib) {
            Some((sts, is_lib)) => {
                let st = sts[0];
                let env = if is_lib { Env::lib() } else { Env::default() };
                if self.makes_obj(&st.right, is_lib) {
                    Ok(V::Obj(self.make_obj(&st.right, &env, vec![name.to_string()], vec![!is_lib])?))
                } else {
                    self.eval(&st.right, &env)
                }
            }
            None => not_built(format!("nothing called `{name}`")),
        }
    }

    // ------------------------------------------------------------ expressions

    fn eval(&self, e: &'a ast::Expr, env: &Env<'a>) -> R<V<'a>> {
        let d = self.depth.get();
        if d > 200 {
            return not_built("a value worked out from itself");
        }
        self.depth.set(d + 1);
        let r = self.eval_inner(e, env);
        self.depth.set(d);
        r
    }

    fn eval_inner(&self, e: &'a ast::Expr, env: &Env<'a>) -> R<V<'a>> {
        use ast::ExprKind as K;
        // `f"…"`, `Template: { template, values }` (OPEN_QUESTIONS 137 to 139): a `Str`, the
        // text its parts write (`format!`), written where it is; narrowed by a struct set
        // (`Html: f"…"`) it is that set's struct, made where it is narrowed (`make_value`)
        if is_fstring(e) {
            if let V::Obj(o) = self.make_value(e, env)? {
                return self.lib_value(self.m.lit_template, &o);
            }
        }
        match &e.kind {
            K::Number(n) => {
                // `0.2f64`: the `F64` nearest the number written (Rust's own reading of it)
                if n.suffix.as_ref().is_some_and(|s| s.name == "f64") {
                    let v: f64 = n.text.replace('_', "").parse().or_else(|_| not_built("a float"))?;
                    return Ok(V::Float(v, None));
                }
                if n.suffix.is_some() {
                    return not_built(format!("the number `{}`", n.written()));
                }
                num(&n.text).ok_or(()).or_else(|_| not_built(format!("the number `{}`", n.text)))
            }
            K::Text(s) => Ok(V::Text(s.as_str().into())),
            K::Bool(b) => Ok(V::Bool(*b)),
            K::Name(n) => match self.lookup(&n.name, 0, env)? {
                // the position of the member a row is made from: read where the row is made
                V::RowIndex(r) => self.row_index(r),
                // the member of a list a row is made from: its key, where the row is made
                V::Row(r) if self.rows_over(r).is_some() => self.row_member(r),
                v => Ok(v),
            },
            K::Outer { name, up } => self.lookup(&name.name, *up, env),
            K::Any | K::Repeat { .. } => Ok(V::Set),
            K::Field { base, name } => {
                if name.name == "f64" {
                    if let K::Number(n) = &base.kind {
                        let v: f64 = n.text.replace('_', "").parse().or_else(|_| not_built("a float"))?;
                        return Ok(V::Float(v, None));
                    }
                }
                let b = self.eval(base, env)?;
                self.get_field(b, &name.name)
            }
            K::Index { base, index } => {
                let b = self.eval(base, env)?;
                let i = self.eval(index, env)?;
                self.index(b, i)
            }
            K::Slice { base, from, to } => {
                let b = self.eval(base, env)?;
                let from = match from {
                    Some(f) => self.eval(f, env)?,
                    None => V::Int(0, None),
                };
                let to = match to {
                    Some(t) => self.eval(t, env)?,
                    None => return not_built("a part of a list with no end"),
                };
                match (b, from, to) {
                    (V::Input(i), V::Int(0, _), V::Int(n, _)) if n >= 0 => Ok(V::Window(i, n as usize)),
                    (b, ..) => not_built(format!("a part of {}", b.describe())),
                }
            }
            K::Neg(x) => {
                let v = self.eval(x, env)?;
                self.arith(ast::BinOp::Sub, V::Int(0, None), v)
            }
            K::Not(x) => {
                let v = self.eval(x, env)?;
                self.not(v)
            }
            K::Binary { op, left, right, .. } => match op {
                ast::BinOp::Both => self.make_value(e, env),
                ast::BinOp::Either => Ok(V::Set),
                ast::BinOp::And => {
                    let a = self.eval(left, env)?;
                    let b = self.eval(right, env)?;
                    self.logic(*op, a, b)
                }
                // `a or b`: of two Bools, either; of a `Failure` (`None`), `b`; of an `Option`,
                // its `unwrap_or`; of any other value, itself (the prelude's `operators.or`)
                ast::BinOp::Or => {
                    let a = self.eval(left, env)?;
                    match a {
                        V::NoneV => self.eval(right, env),
                        V::Rust(r) if matches!(r.ty, Ty::Opt(_)) => {
                            let b = self.eval(right, env)?;
                            let Ty::Opt(inner) = &r.ty else { unreachable!() };
                            let bt = self.to_rust(&b, inner)?;
                            let ts = &r.ts;
                            Ok(V::rust(quote!(#ts.unwrap_or(#bt)), (**inner).clone()))
                        }
                        other @ (V::Int(..) | V::Ratio(..) | V::Float(..) | V::Text(_) | V::Tag(_) | V::Kind(_) | V::List(_)) => Ok(other),
                        V::Rust(r) if !matches!(r.ty, Ty::Bool) => Ok(V::Rust(r)),
                        a => {
                            let b = self.eval(right, env)?;
                            self.logic(*op, a, b)
                        }
                    }
                }
                ast::BinOp::Compare(c) => {
                    let a = self.eval(left, env)?;
                    let b = self.eval(right, env)?;
                    self.compare(*c, a, b)
                }
                _ => {
                    let a = self.eval(left, env)?;
                    let b = self.eval(right, env)?;
                    self.arith(*op, a, b)
                }
            },
            K::Struct { .. } => self.make_value(e, env),
            K::Concat { parts, .. } => self.concat(parts, env),
            K::List { items, rest } => {
                let mut vs = items.iter().map(|x| self.eval(x, env)).collect::<R<Vec<_>>>()?;
                // (`[q, ..more]` with `more` a list: its members after)
                if let Some(r) = rest {
                    match self.eval(r, env)? {
                        V::List(l) => vs.extend(l.iter().cloned()),
                        // a rest a `match` chooses at run time (`[entry, ..match n { 0 => [], _ =>
                        // [rows] }]`, a page's body): kept as one member, the lists it chooses
                        // between (what a page's nodes read)
                        c @ V::Cases(_) if matches!(&c, V::Cases(cs) if cs.arms.iter().all(|(_, x)| matches!(x, V::List(_)))) => vs.push(c),
                        _ => return not_built("a list with a rest that is no list"),
                    }
                }
                Ok(V::List(Rc::new(vs)))
            }
            K::Is { value, pattern } => {
                let v = self.eval(value, env)?;
                if let V::Input(i) = v {
                    return self.read_any(i, pattern, env);
                }
                match self.fit(&v, pattern, env)? {
                    Fit::No => Ok(V::Bool(false)),
                    Fit::Yes(_) => Ok(V::Bool(true)),
                    Fit::Rust(p, _) => {
                        let s = self.scrut(&v)?;
                        Ok(V::rust(quote!(matches!(#s, #p)), Ty::Bool))
                    }
                }
            }
            // the list that makes things while running is the rows themselves (`rows`)
            K::ListFor(_) if self.rows.borrow().iter().any(|r| std::ptr::eq(r.made_by, e)) => {
                let r = self.rows.borrow().iter().position(|r| std::ptr::eq(r.made_by, e)).unwrap();
                Ok(V::Rows(r, None))
            }
            K::ListFor(f) => self.list_for(f, env),
            K::Match { subject, arms } => {
                let s = self.eval(subject, env)?;
                if let V::Input(i) = s {
                    return self.read_newest(i, e, arms, env);
                }
                if let V::Walked(i, f, fenv) = s {
                    return self.read_newest_walked(i, f, &fenv, e, arms, env);
                }
                if let V::Receive(i) = s {
                    // a value worked out from the event of each step: kept as each arrives
                    for a in arms {
                        self.note_var(i, &a.pattern, env);
                    }
                    let k = self.keep(i, key(e), Form::Newest(e, env.clone()))?;
                    return self.read_kept(k);
                }
                self.eval_match(s, arms, env)
            }
            _ => not_built(format!("the expression `{}`", describe_expr(e))),
        }
    }

    /// A `match` on a whole number worked out at run time by `+`, `-` or `*`, whose first arm
    /// takes the values of a set of whole numbers Rust has a type for and whose other arm takes
    /// the rest (`match state.total + a.step { t: Int64 => t, _ => 0 }`): the sum is exact, so
    /// it is Rust's checked operation in that type, `None` where the exact value leaves it.
    fn match_exact(&self, s: &V<'a>, arms: &'a [ast::Arm], env: &Env<'a>) -> R<Option<V<'a>>> {
        let V::Rust(r) = s else { return Ok(None) };
        let Some((op, a, b)) = self.exact.borrow().get(&r.ts.to_string()).cloned() else { return Ok(None) };
        let [first, rest] = arms else { return Ok(None) };
        if !matches!(rest.pattern.kind, ast::PatternKind::Any) {
            return Ok(None);
        }
        let (name, set) = match &first.pattern.kind {
            ast::PatternKind::Within { pattern, set } => match &pattern.kind {
                ast::PatternKind::Name(n) => (Some(n.name.to_string()), set),
                ast::PatternKind::Any => (None, set),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let ty = match self.set_ty(set, env, "") {
            Ok(t @ (Ty::I32 | Ty::I64)) => t,
            _ => return Ok(None),
        };
        let x = self.operand(&a, &ty, 9, false)?;
        let y = self.to_rust(&b, &ty)?;
        let method = match op {
            ast::BinOp::Add => format_ident!("checked_add"),
            ast::BinOp::Sub => format_ident!("checked_sub"),
            _ => format_ident!("checked_mul"),
        };
        let bound = format_ident!("{}", name.clone().unwrap_or_else(|| "n".into()));
        let binds = match &name {
            Some(n) => vec![(n.clone(), V::rust(quote!(#bound), ty.clone()))],
            None => Vec::new(),
        };
        let fits = self.eval(&first.result, &env.locals(binds))?;
        let other = self.eval(&rest.result, env)?;
        let pat = if name.is_some() { quote!(Some(#bound)) } else { quote!(Some(_)) };
        Ok(Some(V::Cases(Rc::new(Cases { scrut: quote!(#x.#method(#y)), arms: vec![(pat, fits), (quote!(None), other)], bind: None }))))
    }

    fn logic(&self, op: ast::BinOp, a: V<'a>, b: V<'a>) -> R<V<'a>> {
        let and = op == ast::BinOp::And;
        match (&a, &b) {
            (V::Bool(x), V::Bool(y)) => Ok(V::Bool(if and { *x && *y } else { *x || *y })),
            (V::Bool(x), _) => Ok(if *x == and { b } else { a }),
            (_, V::Bool(y)) => Ok(if *y == and { a } else { b }),
            _ => {
                let (x, y) = (self.to_rust(&a, &Ty::Bool)?, self.to_rust(&b, &Ty::Bool)?);
                Ok(V::rust(if and { quote!(#x && #y) } else { quote!(#x || #y) }, Ty::Bool))
            }
        }
    }

    fn not(&self, v: V<'a>) -> R<V<'a>> {
        match v {
            V::Bool(b) => Ok(V::Bool(!b)),
            other => {
                let t = self.to_rust(&other, &Ty::Bool)?;
                Ok(V::rust(quote!(!(#t)), Ty::Bool))
            }
        }
    }

    fn get_field(&self, b: V<'a>, name: &str) -> R<V<'a>> {
        match b {
            V::Obj(o) => {
                if name == "text" && o.lits().any(|l| l == self.m.lit_template) {
                    return self.lib_value(self.m.lit_template, &o);
                }
                if name == "states" && self.is_handler(&o) {
                    return Ok(V::States(o));
                }
                if name == "state" && self.is_handler(&o) {
                    return self.index(V::History(o), V::Int(1, None));
                }
                self.field(&o, name)
            }
            V::Before(o) => {
                if self.statics_on() {
                    return self.at(Moment::Init, || self.field(&o, name));
                }
                self.at(Moment::Before, || self.field(&o, name))
            }
            V::InitOf(o) => self.at(Moment::Init, || self.field(&o, name)),
            V::Event(ev) => self.event_field(&ev, name),
            V::Kind(k) => self.event_field(&EvV { kind: k, fields: Vec::new(), whole: None, to: None }, name),
            V::Row(r) => {
                let m = self.row_member(r)?;
                self.get_field(m, name)
            }
            V::Input(i) if name == "len" => self.read_count(i, None),
            // the input oldest first
            V::Input(i) if name == "reversed" => Ok(self.oldest_first(i, &Env::default())),
            V::Rec(fs) => match fs.iter().find(|(n, _)| n == name) {
                Some((_, v)) => Ok(v.clone()),
                None => not_built(format!("the field `{name}` of a kept struct that has none")),
            },
            V::KList(c) if name == "len" => {
                let (store, _) = self.list_store(c);
                Ok(V::rust(quote!(#store.len()), Ty::I64))
            }
            V::RowValues(r, test) if name == "len" => self.rows_count(r, test),
            V::Walked(i, f, env) if name == "len" => {
                // (a count of the members that fit, and with a second part, of those it gives:
                // the part is kept with it)
                let c = &f.clauses[0];
                let p = c.member.as_ref().unwrap_or(&c.pattern);
                if let Some(k) = f.clauses.get(1) {
                    self.count_keeps.borrow_mut().insert(key(p), (k, clause_name(c)));
                }
                self.read_count(i, Some((p, env)))
            }
            V::Rust(r) => match &r.ty {
                // a pool's members summed where they are kept, in a `u32` when the most it can
                // hold, each at its greatest, fits one (checked here), and how many it holds
                Ty::Pool(p) if name == "sum" => {
                    let (max, len) = {
                        let pb = self.pools.borrow();
                        (pb[*p].elem_max, pb[*p].len)
                    };
                    if max.saturating_mul(len as u128) > u32::MAX as u128 {
                        return not_built("the sum of a pool whose greatest sum is past a `u32`");
                    }
                    let t = &r.ts;
                    Ok(V::rust(quote!(#t.as_slice().iter().copied().map(u32::from).sum::<u32>()), Ty::U32))
                }
                Ty::Pool(_) if name == "len" => {
                    let t = &r.ts;
                    Ok(V::rust(quote!(#t.len()), Ty::Index))
                }
                // a whole number as the `F64` nearest it: exact for a `u32`
                Ty::U32 if name == "f64" => {
                    let t = &r.ts;
                    Ok(V::rust(quote!(f64::from(#t)), Ty::F64))
                }
                Ty::Index if name == "f64" => {
                    let t = &r.ts;
                    Ok(V::rust(quote!(#t as f64), Ty::F64))
                }
                // a field of a rule's member kept as a struct of its own
                Ty::State(s) => {
                    let ty = self.states.borrow()[*s].fields.iter().find(|(f, _)| f == name).map(|(_, t)| t.clone());
                    let Some(ty) = ty else { return not_built(format!("the field `{name}` of a rule's member that has none")) };
                    let (base, f) = (&r.ts, ident(name));
                    Ok(V::Rust(Rc::new(RV { ts: quote!(#base.#f), ty, place: true, ev: false, by_ref: false, fmt: None })))
                }
                // an event's place: each event handed in takes the next
                Ty::Kind(_) if name == "place" && r.ev => {
                    self.places_used.set(true);
                    Ok(V::rust(quote!(place), Ty::Place))
                }
                Ty::Kind(k) => {
                    let k = *k;
                    let Some((_, set)) = self.m.kinds[k].fields.iter().find(|(f, _)| *f == name) else {
                        return not_built(format!("the field `{name}` of a `{}`", self.m.kinds[k].name));
                    };
                    let host = self.m.kinds[k].rust.is_some().then_some(k);
                    self.part_field(&r, host, name, set, name)
                }
                // the id of an event of one of some kinds that carry nothing else: which kind it
                // is, and the `enum` of those kinds says just that (`e.id` of `[e.id for e in
                // events]`)
                Ty::Kinds(x) if name == "id" && self.kind_enums.borrow()[*x].kinds.iter().all(|&k| self.m.kinds[k].fields.is_empty()) => Ok(V::Rust(r.clone())),
                Ty::Part { kind, path, def } => {
                    let (kind, full) = (*kind, format!("{path}.{name}"));
                    let Some(set) = self.struct_field_set(def, name) else {
                        return not_built(format!("the field `{name}` of a `{def}`"));
                    };
                    self.part_field(&r, Some(kind), name, set, &full)
                }
                // a text with no white space at either end: Rust's `str::trim`, which removes
                // what the library's `trim` does
                Ty::Str | Ty::StrRef if name == "trim" => {
                    let t = &r.ts;
                    Ok(V::rust(quote!(#t.trim()), Ty::StrRef))
                }
                _ => not_built(format!("the field `{name}` of a value worked out at run time")),
            },
            V::List(l) if name == "len" => Ok(V::Int(l.len() as i128, None)),
            other => not_built(format!("the field `{name}` of {}", other.describe())),
        }
    }

    /// The field `name` of `r` (an event, or a part of a host's event), whose set is `set`:
    /// read from a host's kind `host` at `path` (`target.value`), a leaf read is what crosses
    /// from the host, and a struct of the host's (`Target`) is a part, read further.
    fn part_field(&self, r: &Rc<RV>, host: Option<usize>, name: &str, set: &'a ast::Expr, path: &str) -> R<V<'a>> {
        let base = &r.ts;
        let f = ident(name);
        if let Some(k) = host {
            if let Some(def) = self.host_struct(set) {
                let ty = Ty::Part { kind: k, path: Rc::from(path), def: Rc::from(def) };
                return Ok(V::Rust(Rc::new(RV { ts: quote!(#base.#f), ty, place: true, ev: r.ev, by_ref: false, fmt: None })));
            }
            self.host_fields.borrow_mut().entry(k).or_default().insert(path.to_string());
        }
        let ty = self.set_ty(set, &Env::default(), name)?;
        Ok(V::Rust(Rc::new(RV { ts: quote!(#base.#f), ty, place: true, ev: r.ev, by_ref: false, fmt: None })))
    }

    /// A part of a host's event `kind` at `path` used whole: each of its leaves crosses
    /// (`target.value`, `target.checked`), as the host reads them.
    fn part_crosses(&self, kind: usize, path: &str, def: &str) {
        let Some((sts, _)) = self.m.defs(def, false) else { return };
        for st in sts {
            let ast::ExprKind::Struct { entries } = &st.right.kind else { continue };
            for en in entries {
                let ast::Entry::Statement(s) = en else { continue };
                let Some(f) = s.left.as_name() else { continue };
                let full = format!("{path}.{}", f.name);
                match self.host_struct(&s.right) {
                    Some(inner) => self.part_crosses(kind, &full, inner),
                    None => {
                        self.host_fields.borrow_mut().entry(kind).or_default().insert(full);
                    }
                }
            }
        }
    }

    /// The name of a plain struct (no id: no kind) a set names (`Target`).
    fn host_struct(&self, set: &ast::Expr) -> Option<&'a str> {
        let ast::ExprKind::Name(n) = &set.kind else { return None };
        if self.m.kind_of.contains_key(n.name.as_str()) || self.m.sets.contains(n.name.as_str()) {
            return None;
        }
        let (sts, _) = self.m.defs(&n.name, false)?;
        let st = sts.iter().find(|st| matches!(st.right.kind, ast::ExprKind::Struct { .. }))?;
        st.left.as_name().map(|x| x.name.as_str())
    }

    /// The set the plain struct `def` writes its field `name` in.
    fn struct_field_set(&self, def: &str, name: &str) -> Option<&'a ast::Expr> {
        let (sts, _) = self.m.defs(def, false)?;
        sts.iter().find_map(|st| match &st.right.kind {
            ast::ExprKind::Struct { entries } => entries.iter().find_map(|en| match en {
                ast::Entry::Statement(s) if s.left.as_name().is_some_and(|x| x.name == name) => Some(&s.right),
                _ => None,
            }),
            _ => None,
        })
    }

    fn event_field(&self, ev: &EvV<'a>, name: &str) -> R<V<'a>> {
        if let Some((_, v)) = ev.fields.iter().find(|(n, _)| n == name) {
            return Ok(v.clone());
        }
        if name == "to" {
            return ev.to.clone().ok_or(()).or_else(|_| not_built("the `to` of an event that has none"));
        }
        // the id of an event of a kind that carries nothing else: the kind, as the event of it
        // with nothing given is written (`e.id` of a `Note` is `Note`)
        if name == "id" && self.m.kinds[ev.kind].fields.is_empty() && ev.whole.is_none() {
            return Ok(V::Kind(ev.kind));
        }
        if let Some(w) = &ev.whole {
            return self.get_field(V::Rust(w.clone()), name);
        }
        not_built(format!("the field `{name}` of a `{}` not given", self.m.kinds[ev.kind].name))
    }

    fn index(&self, b: V<'a>, i: V<'a>) -> R<V<'a>> {
        if let V::Grown(g) = &b {
            return self.grown_at(g, &i);
        }
        // a member of a rule (`monitor[means]`): what the rule writes, with its key
        if let V::Obj(o) = &b {
            // (`format[{ text, with }]` and `same[{ a, b }]`: Rust's `format!` and `==`, read
            // from the key's fields)
            if let V::Obj(k) = &i {
                if let Some(lit) = o.lits().find(|l| *l == self.m.lit_format || *l == self.m.lit_same) {
                    return self.lib_value(lit, k);
                }
            }
            if let Some(r) = self.rule_read(o, &i)? {
                return Ok(r);
            }
        }
        let V::Int(k, _) = i else { return not_built("an index worked out at run time") };
        match b {
            // a handler's `states[k]`: the value `k + 1` steps ago, its history at `k + 1`
            V::States(o) => self.index(V::History(o), V::Int(if k < 0 { k } else { k + 1 }, None)),
            V::History(o) => match (k, self.moment()) {
                (0, _) => Ok(V::Obj(o)),
                (-1, _) => Ok(V::InitOf(o)),
                (1, Moment::Init) => Ok(V::NoneV),
                (1, Moment::Arm { .. } | Moment::Before) => Ok(V::Before(o)),
                // the value one step ago, read where a value is worked out from what is kept
                // (the walk): as it was at the start of the run
                (1, Moment::Now) => Ok(V::Before(o)),
                _ => not_built(format!("`history[{k}]` read where nothing keeps it")),
            },
            // `each[0]` of an `EventMapping`: the event that has just gone into the input
            V::Input(i) => match (k, self.moment()) {
                (0, Moment::Arm { input, ev }) if input == i => Ok(ev),
                _ => not_built("a member of an input read outside its arm"),
            },
            V::List(l) => {
                let n = l.len() as i128;
                let at = if k < 0 { n + k } else { k };
                Ok(if (0..n).contains(&at) { l[at as usize].clone() } else { V::NoneV })
            }
            other => not_built(format!("a member of {}", other.describe())),
        }
    }

    /// The member of a rule written in `o` (`monitor[steps: [F64; _]]: match steps { … }`) at
    /// `at`, a list that grows as events arrive (an input, or a walk of one): what the rule
    /// writes, its key's name the list. Its `match` on the list keeps the member as each event
    /// arrives, as any `match` on an input's newest member is kept; at `rest` (the list one
    /// member back) it is that member as it was before the event. `None` where `o` writes no
    /// rule, or `at` is no such list.
    fn rule_read(&self, o: &Rc<Obj<'a>>, at: &V<'a>) -> R<Option<V<'a>>> {
        let found = o.pieces.iter().find_map(|p| {
            p.entries.iter().find_map(|en| match en {
                ast::Entry::Rule(r) => Some((&**r, p.env.clone())),
                _ => None,
            })
        });
        let Some((rule, env)) = found else { return Ok(None) };
        match at {
            V::Rest(whole) => {
                let whole = (**whole).clone();
                if self.statics_on() {
                    return not_built("a rule read one step back while the app is made");
                }
                return self.at(Moment::Before, || self.rule_read(o, &whole));
            }
            V::Input(_) | V::Walked(..) => {}
            _ => return Ok(None),
        }
        // (the key's pattern names the list: `steps`, `steps: [F64; _]`)
        let name = match &rule.key.kind {
            ast::PatternKind::Name(n) => n.name.to_string(),
            ast::PatternKind::Within { pattern, .. } => match &pattern.kind {
                ast::PatternKind::Name(n) => n.name.to_string(),
                _ => return not_built("a rule over a list whose key is taken apart where it is named"),
            },
            _ => return not_built("a rule over a list whose key is taken apart where it is named"),
        };
        // (the set the rule says its members are in, before what it writes, `F64: match …`:
        // what it writes, which is in that set)
        let mut body = &rule.value;
        while let ast::ExprKind::Binary { op: ast::BinOp::Both, right, .. } = &body.kind {
            if !matches!(right.kind, ast::ExprKind::Match { .. } | ast::ExprKind::Binary { op: ast::BinOp::Both, .. }) {
                break;
            }
            body = right;
        }
        if let Some(n) = o.path.last() {
            self.rule_bodies.borrow_mut().insert(key(body), n.clone());
        }
        self.eval(body, &env.locals(vec![(name, at.clone())])).map(Some)
    }

    /// `format[{ … }]`, a template's text and `same[{ … }]` (`o` the key, or the template):
    /// Rust's `format!` and `==`, which do exactly what the library's definitions say.
    fn lib_value(&self, lit: usize, o: &Rc<Obj<'a>>) -> R<V<'a>> {
        if lit == self.m.lit_same {
            let a = self.field(o, "a")?;
            let b = self.field(o, "b")?;
            return self.compare(ast::Compare::Eq, a, b);
        }
        let (tf, wf) = if lit == self.m.lit_template { ("template", "values") } else { ("text", "with") };
        let V::Text(text) = self.field(o, tf)? else { return not_built("a format whose text is worked out at run time") };
        let V::List(with) = self.field(o, wf)? else { return not_built("a format whose values are worked out at run time") };
        if with.iter().all(V::known) {
            let mut out = String::new();
            let mut it = with.iter();
            let mut rest = text.as_ref();
            // (a hole found by its bytes: a searcher made for `"{}"` at each format cost more
            // than the search)
            while let Some(at) = rest.as_bytes().windows(2).position(|w| w == b"{}") {
                out.push_str(&rest[..at]);
                match it.next() {
                    Some(V::Text(t)) => out.push_str(t),
                    Some(V::Int(n, _)) => out.push_str(&n.to_string()),
                    _ => return not_built("a format of a value that is no number or text"),
                }
                rest = &rest[at + 2..];
            }
            out.push_str(rest);
            return Ok(V::Text(out.into()));
        }
        // the values known but for one `match`'s choice of known values: the texts it chooses
        // between (`match left { 0 => "btn btn-success", _ => "btn" }`)
        let with: Vec<V<'a>> = with.iter().map(|v| match v {
            V::Cases(c) => flat_cases(Cases { scrut: c.scrut.clone(), arms: c.arms.clone(), bind: c.bind.clone() }),
            other => other.clone(),
        }).collect();
        let chosen: Vec<&Rc<Cases<'a>>> = with.iter().filter_map(|v| match v {
            V::Cases(c) if c.arms.iter().all(|(_, x)| x.known()) => Some(c),
            _ => None,
        }).collect();
        if let Some(c) = chosen.first() {
            let scrut = c.scrut.to_string();
            if chosen.iter().all(|x| x.scrut.to_string() == scrut && x.arms.len() == c.arms.len()) && with.iter().all(|v| v.known() || matches!(v, V::Cases(_))) {
                let mut arms = Vec::new();
                for (n, (p, _)) in c.arms.iter().enumerate() {
                    let pick: Vec<V<'a>> = with.iter().map(|v| match v {
                        V::Cases(x) => x.arms[n].1.clone(),
                        other => other.clone(),
                    }).collect();
                    let mut out = String::new();
                    let mut it = pick.iter();
                    let mut rest = text.as_ref();
                    while let Some(at) = rest.as_bytes().windows(2).position(|w| w == b"{}") {
                        out.push_str(&rest[..at]);
                        match it.next() {
                            Some(V::Text(t)) => out.push_str(t),
                            Some(V::Int(n, _)) => out.push_str(&n.to_string()),
                            _ => return not_built("a format of a value that is no number or text"),
                        }
                        rest = &rest[at + 2..];
                    }
                    out.push_str(rest);
                    arms.push((p.clone(), V::Text(out.into())));
                }
                return Ok(V::Cases(Rc::new(Cases { scrut: c.scrut.clone(), arms, bind: c.bind.clone() })));
            }
        }
        if text.as_ref() == "{}" && with.len() == 1 {
            if let V::Rust(r) = &with[0] {
                if r.ty == Ty::Str {
                    return Ok(with[0].clone());
                }
            }
        }
        let args = with.iter().map(|v| -> R<(TokenStream, Ty)> {
            match v {
                V::Rust(r) => Ok((r.ts.clone(), r.ty.clone())),
                // (a choice of known texts: the text it chooses, lent)
                V::Cases(_) if texts_choice(v).is_some() => Ok((texts_choice(v).unwrap(), Ty::StrRef)),
                other => {
                    let t = self.ty_of(other)?;
                    Ok((self.to_rust(other, &t)?, t))
                }
            }
        });
        let args = args.collect::<R<Vec<_>>>()?;
        // (a known text or number in a plain hole is written into the text, as Rust's own
        // `Display` writes it: only what is worked out at run time is an argument)
        let (text, args) = inline_known(&text, &with, args);
        let lit = Literal::string(&text);
        let ts: Vec<&TokenStream> = args.iter().map(|(t, _)| t).collect();
        let made = quote!(format!(#lit, #(#ts),*));
        Ok(V::Rust(Rc::new(RV { ts: made, ty: Ty::Str, place: false, ev: false, by_ref: false, fmt: Some(Rc::new((text.to_string(), args))) })))
    }

    /// A struct or event made with `:` and braces.
    fn make_value(&self, e: &'a ast::Expr, env: &Env<'a>) -> R<V<'a>> {
        let mut parts = Vec::new();
        flatten_both(e, &mut parts);
        let kind = parts.iter().find_map(|p| match &p.kind {
            ast::ExprKind::Name(n) => self.m.kind_of.get(n.name.as_str()).copied(),
            _ => None,
        });
        // a value narrowed by sets: the value (`(match …): Event | None`)
        let values: Vec<&ast::Expr> = parts.iter().copied().filter(|p| !is_set(p, &self.m.sets) && !matches!(&p.kind, ast::ExprKind::Struct { .. } | ast::ExprKind::Name(_))).collect();
        if kind.is_none() && values.len() == 1 && parts.iter().all(|p| std::ptr::eq(*p, values[0]) || is_set(p, &self.m.sets)) {
            return self.eval(values[0], env);
        }
        let lits: Vec<&ast::Expr> = parts.iter().copied().filter(|p| matches!(p.kind, ast::ExprKind::Struct { .. })).collect();
        let copies = lits.iter().any(|l| matches!(&l.kind, ast::ExprKind::Struct { entries } if entries.iter().any(|en| matches!(en, ast::Entry::Copy { .. }))));
        if kind.is_none() && !copies {
            let mut path: Vec<String> = self.naming.borrow().iter().map(|(n, _)| n.clone()).collect();
            let mut named: Vec<bool> = self.naming.borrow().iter().map(|(_, n)| *n).collect();
            if path.is_empty() {
                path.push("value".into());
                named.push(true);
            }
            return Ok(V::Obj(self.make_obj(e, env, path, named)?));
        }
        // a struct copied from a struct (`{ ..Btn, look: "ghost" }`): the fields written, then the
        // copied struct's (whose own fields read the ones written, as the copy's)
        if kind.is_none() {
            if let [lit] = lits.as_slice() {
                if let ast::ExprKind::Struct { entries } = &lit.kind {
                    let froms: Vec<&ast::Expr> = entries.iter().filter_map(|en| match en {
                        ast::Entry::Copy { from, .. } => Some(from),
                        _ => None,
                    }).collect();
                    if let [from] = froms.as_slice() {
                        if let V::Obj(x) = self.eval(from, env)? {
                            let mut path: Vec<String> = self.naming.borrow().iter().map(|(n, _)| n.clone()).collect();
                            let mut named: Vec<bool> = self.naming.borrow().iter().map(|(_, n)| *n).collect();
                            if path.is_empty() {
                                path.push("value".into());
                                named.push(true);
                            }
                            let mut pieces = vec![Piece { entries, env: env.clone(), lit: key(*lit), lib: env.is_lib(), around: false }];
                            pieces.extend(x.pieces.iter().map(|p| Piece { entries: p.entries, env: p.env.clone(), lit: p.lit, lib: p.lib, around: p.around }));
                            let own_id = pieces.iter().any(|p| own_id_entries(p.entries));
                            return Ok(V::Obj(Rc::new(Obj { pieces, path, named, own_id, sets: &self.m.sets, memo: RefCell::new(HashMap::new()), itself: x.itself })));
                        }
                    }
                }
            }
        }
        // an event: its fields, read where the braces are written
        let mut ev = EvV { kind: kind.unwrap_or(usize::MAX), fields: Vec::new(), whole: None, to: None };
        let mut routed: Option<Rc<RV>> = None;
        for l in lits.iter().rev() {
            let ast::ExprKind::Struct { entries } = &l.kind else { continue };
            let mut names: Vec<String> = entries.iter().filter_map(|en| match en {
                ast::Entry::Statement(s) => s.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            }).collect();
            // (the event's braces have what every struct has, `self`: `^self` there is the
            // struct around)
            names.extend(self.m.itself.iter().map(|n| n.to_string()));
            let inner = env.push(FrameKind::Hide(names));
            for en in entries {
                match en {
                    ast::Entry::Copy { from, .. } => match self.eval(from, env)? {
                        V::Event(b) => {
                            if ev.kind == usize::MAX {
                                ev.kind = b.kind;
                            }
                            ev.fields.extend(b.fields.iter().cloned());
                            ev.whole = b.whole.clone();
                            if ev.to.is_none() {
                                ev.to = b.to.clone();
                            }
                        }
                        V::Kind(k) => {
                            if ev.kind == usize::MAX {
                                ev.kind = k;
                            }
                        }
                        V::Rust(r) => match &r.ty {
                            Ty::Kind(k) => {
                                if ev.kind == usize::MAX {
                                    ev.kind = *k;
                                }
                                ev.whole = Some(r.clone());
                            }
                            Ty::Kinds(_) => routed = Some(r.clone()),
                            _ => return not_built("a copy of a value that is no event"),
                        },
                        other => return not_built(format!("a copy of {}", other.describe())),
                    },
                    ast::Entry::Statement(s) => {
                        let Some(n) = s.left.as_name() else { return not_built("a condition in an event") };
                        if n.name == "id" || n.name == "place" {
                            continue;
                        }
                        let v = self.eval(&s.right, &inner)?;
                        if n.name == "to" {
                            ev.to = Some(v);
                        } else {
                            ev.fields.retain(|(f, _)| f != &n.name);
                            ev.fields.push((n.name.to_string(), v));
                        }
                    }
                    ast::Entry::Rule(_) => return not_built("a rule in an event"),
                }
            }
        }
        if let Some(r) = routed {
            // an event of any kind sent on: only its `to` is new
            return match (ev.fields.is_empty(), ev.to) {
                (true, Some(to)) => Ok(V::Routed(r, Box::new(to))),
                _ => not_built("a copy of an event of a kind chosen at run time with new fields"),
            };
        }
        if ev.kind == usize::MAX {
            return not_built("a struct copied from a value that is no event");
        }
        Ok(V::Event(Rc::new(ev)))
    }

    // ------------------------------------------------------------ numbers and comparisons

    fn arith(&self, op: ast::BinOp, a: V<'a>, b: V<'a>) -> R<V<'a>> {
        use ast::BinOp as B;
        let spelled = |v: &V<'a>| matches!(v, V::Int(_, Some(_)) | V::Float(_, Some(_)));
        // known when compiling
        // a side that is a struct (a quantity): the operator table's rule about the pair
        if matches!(a, V::Obj(_)) || matches!(b, V::Obj(_)) {
            return self.operator_rule(op, a, b);
        }
        let known = match (&a, &b) {
            // exact numbers, not both whole: exact (`1.0021 * (3.3 / 4096)`), made an `F64`
            // only where one meets an `F64`
            (V::Int(..) | V::Ratio(..), V::Int(..) | V::Ratio(..)) if matches!(a, V::Ratio(..)) || matches!(b, V::Ratio(..)) || op == B::Div => {
                let parts = |v: &V<'a>| match v {
                    V::Int(n, _) => (*n, 1i128),
                    V::Ratio(n, d) => (*n, *d),
                    _ => unreachable!(),
                };
                let ((p, q), (r, t)) = (parts(&a), parts(&b));
                let exact = match op {
                    B::Add => p.checked_mul(t).zip(r.checked_mul(q)).and_then(|(x, y)| x.checked_add(y)).zip(q.checked_mul(t)),
                    B::Sub => p.checked_mul(t).zip(r.checked_mul(q)).and_then(|(x, y)| x.checked_sub(y)).zip(q.checked_mul(t)),
                    B::Mul => p.checked_mul(r).zip(q.checked_mul(t)),
                    B::Div if r != 0 => p.checked_mul(t).zip(q.checked_mul(r)),
                    _ => None,
                };
                exact.map(|(n, d)| {
                    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
                    let g = gcd(n, d);
                    if d / g == 1 { V::Int(n / g, None) } else { V::Ratio(n / g, d / g) }
                })
            }
            (V::Int(x, _), V::Int(y, _)) => match op {
                B::Add => x.checked_add(*y).map(|n| V::Int(n, None)),
                B::Sub => x.checked_sub(*y).map(|n| V::Int(n, None)),
                B::Mul => x.checked_mul(*y).map(|n| V::Int(n, None)),
                B::Rem if *y != 0 => Some(V::Int(x.rem_euclid(*y), None)),
                _ => None,
            },
            (V::Float(..) | V::Int(..) | V::Ratio(..), V::Float(..) | V::Int(..) | V::Ratio(..)) if matches!(a, V::Float(..)) || matches!(b, V::Float(..)) => {
                let (x, y) = (as_f64(&a).unwrap(), as_f64(&b).unwrap());
                match op {
                    B::Add => Some(V::Float(x + y, None)),
                    B::Sub => Some(V::Float(x - y, None)),
                    B::Mul => Some(V::Float(x * y, None)),
                    B::Div => Some(V::Float(x / y, None)),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(k) = known {
            // a value made from a named constant keeps its spelling
            if spelled(&a) || spelled(&b) {
                let sp = Some(Rc::new(Spell::Op(op, a, b)));
                return Ok(match k {
                    V::Float(f, _) => V::Float(f, sp),
                    V::Int(n, _) => V::Int(n, sp),
                    other => other,
                });
            }
            return Ok(k);
        }
        let ta = self.ty_of(&a)?;
        let tb = self.ty_of(&b)?;
        // (a whole number written, beside an `Int32`, is one: `made + 1`, as Rust reads it)
        let lit32 = |v: &V<'a>| matches!(v, V::Int(n, None) if i32::try_from(*n).is_ok());
        let ty = if ta == Ty::F64 || tb == Ty::F64 {
            Ty::F64
        } else if (ta == Ty::I32 && lit32(&b) || tb == Ty::I32 && lit32(&a)) && matches!(op, B::Add | B::Sub) {
            Ty::I32
        } else if matches!(ta, Ty::I32 | Ty::I64) && matches!(tb, Ty::I32 | Ty::I64) {
            if ta == Ty::I64 || tb == Ty::I64 || !(a.known() || b.known()) { if ta == tb { ta.clone() } else { Ty::I64 } } else { Ty::I32 }
        } else {
            return not_built(format!("arithmetic on {} and {}", a.describe(), b.describe()));
        };
        let (x, y) = (self.operand(&a, &ty, prec(op), false)?, self.operand(&b, &ty, prec(op), true)?);
        let o = arith_op(op);
        let ts = quote!(#x #o #y);
        if matches!(ty, Ty::I32 | Ty::I64) && matches!(op, B::Add | B::Sub | B::Mul) {
            self.exact.borrow_mut().insert(ts.to_string(), (op, a, b));
        }
        Ok(V::rust(ts, ty))
    }

    /// `a op b` where a side is a struct: the member of the operator's table at the pair
    /// (`operators.sub[pair: { left: Quantity, right: Quantity }]: …`, OPEN_QUESTIONS 139
    /// option C), from the rules the program and the files it includes write about that table,
    /// the first whose key the pair fits. What the rule gives is worked out where it is read:
    /// a quantity's `amount` alone, where its `unit` and `dims` are known and read by nothing.
    fn operator_rule(&self, op: ast::BinOp, a: V<'a>, b: V<'a>) -> R<V<'a>> {
        use ast::BinOp as B;
        let table = match op {
            B::Add => "add",
            B::Sub => "sub",
            B::Mul => "mul",
            B::Div => "div",
            _ => return not_built(format!("an operator on {} and {}", a.describe(), b.describe())),
        };
        for (st, lib) in self.m.every.iter().copied() {
            let Some((root, fields)) = st.condition_path() else { continue };
            if root.name != "operators" || !matches!(fields.as_slice(), [f] if f.name == table) {
                continue;
            }
            let ast::ExprKind::Struct { entries } = &st.right.kind else { continue };
            let env = if lib { Env::lib() } else { Env::default() };
            for en in entries {
                let ast::Entry::Rule(r) = en else { continue };
                if let Some(binds) = self.pair_fits(&r.key, &a, &b, &env)? {
                    return self.eval(&r.value, &env.locals(binds));
                }
            }
        }
        not_built(format!("`{}` on {} and {}: no rule of `operators.{table}` is about them", arith_op(op), a.describe(), b.describe()))
    }

    /// The names a rule's key gives the pair `{ left: a, right: b }` when the pair fits it
    /// (`pair: { left: Quantity, right: Number | F64 }`, or `{ left: Number, right: q:
    /// Quantity }`), `None` where it does not. A side worked out at run time is a number here.
    fn pair_fits(&self, key: &'a ast::Pattern, a: &V<'a>, b: &V<'a>, env: &Env<'a>) -> R<Option<Vec<(String, V<'a>)>>> {
        use ast::PatternKind as P;
        let pair = V::Rec(Rc::new(vec![("left".to_string(), a.clone()), ("right".to_string(), b.clone())]));
        match &key.kind {
            P::Within { pattern, set } => {
                let ast::ExprKind::Struct { entries } = &set.kind else { return Ok(None) };
                for en in entries {
                    let ast::Entry::Statement(st) = en else { return Ok(None) };
                    let Some(f) = st.left.as_name() else { return Ok(None) };
                    let side = match f.name.as_str() {
                        "left" => a,
                        "right" => b,
                        _ => return Ok(None),
                    };
                    if !self.value_in(side, &st.right, env)? {
                        return Ok(None);
                    }
                }
                match &pattern.kind {
                    P::Name(n) => Ok(Some(vec![(n.name.to_string(), pair)])),
                    P::Any => Ok(Some(Vec::new())),
                    _ => Ok(None),
                }
            }
            P::Struct { fields } => {
                let mut binds = Vec::new();
                for fp in fields {
                    let side = match fp.field.name.as_str() {
                        "left" => a,
                        "right" => b,
                        _ => return Ok(None),
                    };
                    match &fp.pattern.kind {
                        P::Within { pattern, set } => {
                            if !self.value_in(side, set, env)? {
                                return Ok(None);
                            }
                            if let P::Name(n) = &pattern.kind {
                                binds.push((n.name.to_string(), side.clone()));
                            }
                        }
                        P::Test(set) => {
                            if !self.value_in(side, set, env)? {
                                return Ok(None);
                            }
                            binds.push((fp.field.name.to_string(), side.clone()));
                        }
                        P::Name(n) => binds.push((n.name.to_string(), side.clone())),
                        _ => return Ok(None),
                    }
                }
                Ok(Some(binds))
            }
            _ => Ok(None),
        }
    }

    /// Whether `v` is in the set `set` writes, where that is known when compiling: a number in
    /// the library's sets of numbers (`Number | F64`), a struct made with a definition
    /// (`Quantity`) and whose fields are as the braces after it say (`Quantity: { unit: {
    /// offset: 0 } }`). A test that would be worked out at run time is not built.
    fn value_in(&self, v: &V<'a>, set: &'a ast::Expr, env: &Env<'a>) -> R<bool> {
        let mut alts = Vec::new();
        flatten_either(set, &mut alts);
        for alt in alts {
            let mut parts = Vec::new();
            flatten_both(alt, &mut parts);
            let mut fits = true;
            for p in parts {
                let ok = match (&p.kind, v) {
                    // a number, worked out or known
                    (ast::ExprKind::Name(n), V::Int(..) | V::Ratio(..) | V::Float(..)) => self.m.sets.contains(n.name.as_str()) && !matches!(n.name.as_str(), "Str" | "Bool"),
                    (ast::ExprKind::Name(n), V::Rust(r)) => self.m.sets.contains(n.name.as_str()) && matches!(r.ty, Ty::F64 | Ty::I32 | Ty::I64 | Ty::U32) && !matches!(n.name.as_str(), "Str" | "Bool"),
                    // a struct made with the definition named
                    (ast::ExprKind::Name(n), V::Obj(o)) => match self.m.defs(&n.name, env.is_lib()) {
                        Some((sts, _)) => sts.iter().any(|st| first_literal(&st.right).is_some_and(|l| o.lits().any(|x| x == key(l)))),
                        None => false,
                    },
                    // its fields as the braces say
                    (ast::ExprKind::Struct { entries }, V::Obj(_) | V::Rec(_)) => {
                        let mut all = true;
                        for en in entries {
                            let ast::Entry::Statement(st) = en else { return not_built("a test of a struct's fields with a copy in it") };
                            let Some(f) = st.left.as_name() else { return not_built("a test of a struct's fields with a condition in it") };
                            let got = self.get_field(v.clone(), &f.name)?;
                            let holds = match &st.right.kind {
                                ast::ExprKind::Struct { .. } => self.value_in(&got, &st.right, env)?,
                                _ => {
                                    let want = self.eval(&st.right, env)?;
                                    match self.compare(ast::Compare::Eq, got, want)? {
                                        V::Bool(b) => b,
                                        _ => return not_built("a test of a struct's field worked out at run time"),
                                    }
                                }
                            };
                            all &= holds;
                        }
                        all
                    }
                    _ => false,
                };
                fits &= ok;
                if !fits {
                    break;
                }
            }
            if fits {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// An operand of an operator of precedence `p`, in parentheses where it binds less tightly.
    fn operand(&self, v: &V<'a>, ty: &Ty, p: u8, right: bool) -> R<TokenStream> {
        let ts = self.to_rust(v, ty)?;
        let low = ts.clone().into_iter().any(|t| matches!(&t, TokenTree::Punct(x) if {
            let q = match x.as_char() { '+' | '-' => 1, '*' | '/' | '%' => 2, '<' | '>' | '=' | '!' | '&' | '|' => 0, _ => 9 };
            q < p || (right && q == p)
        }));
        Ok(if low { quote!((#ts)) } else { ts })
    }

    fn compare(&self, c: ast::Compare, a: V<'a>, b: V<'a>) -> R<V<'a>> {
        if a.known() && b.known() {
            if let Some(r) = static_compare(c, &a, &b) {
                return Ok(V::Bool(r));
            }
        }
        // one of some known values a `match` chooses, compared with a known value: the `match`'s
        // test (`theme == "dark"`, `theme` `"dark"` when the kept `bool` is)
        for (x, y, flipped) in [(&a, &b, false), (&b, &a, true)] {
            if let (V::Cases(cs), true) = (x, y.known()) {
                if cs.arms.iter().all(|(_, v)| v.known()) {
                    let mut arms = Vec::new();
                    for (p, v) in &cs.arms {
                        let r = if flipped { static_compare(c, y, v) } else { static_compare(c, v, y) };
                        let Some(r) = r else { break };
                        arms.push((p.clone(), r));
                    }
                    if arms.len() == cs.arms.len() {
                        return Ok(bool_cases(&cs.scrut, &arms));
                    }
                }
            }
        }
        let ta = self.ty_of(&a)?;
        let tb = self.ty_of(&b)?;
        let ty = match (&ta, &tb) {
            (Ty::F64, _) | (_, Ty::F64) => Ty::F64,
            (Ty::Opt(x), y) | (y, Ty::Opt(x)) if **x == *y || matches!((&**x, y), (Ty::Tags(_), Ty::Tags(_))) => ta.clone().max_opt(&tb),
            (Ty::Tags(x), Ty::Tags(y)) => Ty::Tags(Rc::new(x.union(y).copied().collect())),
            _ if ta == tb => ta.clone(),
            // a text compared with one of a set of texts: its variant
            (Ty::Texts(_), Ty::Str) if matches!(b, V::Text(_)) => ta.clone(),
            (Ty::Str, Ty::Texts(_)) if matches!(a, V::Text(_)) => tb.clone(),
            (Ty::I32 | Ty::I64, Ty::I32 | Ty::I64) => Ty::I64,
            _ => return not_built(format!("comparing {} with {}", a.describe(), b.describe())),
        };
        // (Rust's comparisons do not chain: a side that is itself a comparison, or a test
        // made of them, is put in parentheses)
        let side = |ts: TokenStream| {
            let cmp = ts.clone().into_iter().any(|t| matches!(&t, TokenTree::Punct(x) if matches!(x.as_char(), '<' | '>' | '=' | '&' | '|')));
            if cmp {
                quote!((#ts))
            } else {
                ts
            }
        };
        // (a text written, beside a text: compared as it is written, `value == "Escape"`)
        let lit = |v: &V<'a>| match (v, &ty) {
            (V::Text(t), Ty::Str | Ty::StrRef) => {
                let l = Literal::string(t);
                Some(quote!(#l))
            }
            _ => None,
        };
        let x = match lit(&a) {
            Some(l) => l,
            None => side(self.operand(&a, &ty, 0, false)?),
        };
        let y = match lit(&b) {
            Some(l) => l,
            None => side(self.operand(&b, &ty, 0, true)?),
        };
        let o = compare_op(c);
        Ok(V::rust(quote!(#x #o #y), Ty::Bool))
    }

    // ------------------------------------------------------------ patterns

    fn fit(&self, v: &V<'a>, p: &'a ast::Pattern, env: &Env<'a>) -> R<Fit<'a>> {
        use ast::PatternKind as P;
        match &p.kind {
            P::Any => Ok(Fit::Yes(Vec::new())),
            // a name that names something where the pattern is written is a test of it
            P::Name(n) if self.pattern_reads(&n.name, env) => {
                let s = self.lookup(&n.name, 0, env)?;
                Ok(match self.fit_set(v, &s)? {
                    SetFit::No => Fit::No,
                    SetFit::Yes => Fit::Yes(Vec::new()),
                    SetFit::Rust(p, _) => Fit::Rust(strip_binding(&p), Vec::new()),
                })
            }
            P::Name(n) => Ok(Fit::Yes(vec![(n.name.to_string(), v.clone())])),
            // `Changed: { new: Open }`: an event of a kind whose fields fit these
            P::Within { pattern, set } if matches!((&set.kind, v), (ast::ExprKind::Struct { .. }, V::Event(_))) => {
                let (ast::ExprKind::Struct { entries }, V::Event(ev)) = (&set.kind, v) else { unreachable!() };
                for en in entries {
                    let ast::Entry::Statement(st) = en else { return not_built("this pattern on an event") };
                    let Some(f) = st.left.as_name() else { return not_built("this pattern on an event") };
                    // `watched` of a change being delivered: the arm names the value watched, and
                    // takes the change of that value only (`watched` is that value now)
                    if f.name == "watched" && Some(ev.kind) == self.m.changed && !ev.fields.iter().any(|(n, _)| n == "watched") {
                        let watched = self.watching.borrow().last().copied();
                        if let Some(w) = watched {
                            if same_expr(w, &st.right) {
                                continue;
                            }
                            return Ok(Fit::No);
                        }
                    }
                    let want = self.eval(&st.right, env)?;
                    let have = self.event_field(ev, &f.name)?;
                    match self.fit_set(&have, &want)? {
                        SetFit::No => return Ok(Fit::No),
                        SetFit::Yes => {}
                        SetFit::Rust(..) => return not_built("a test of a field of an event worked out at run time"),
                    }
                }
                self.fit(v, pattern, env)
            }
            // a set written as a list or a struct of what each part is in (`[_, { deleted: false
            // }]`), on a list or a struct: each part fits its part
            P::Within { pattern, set } if matches!((&set.kind, v), (ast::ExprKind::List { rest: None, .. }, V::List(_)) | (ast::ExprKind::Struct { .. }, V::Obj(_))) => {
                match self.fit_written(v, set, env)? {
                    true => self.fit(v, pattern, env),
                    false => Ok(Fit::No),
                }
            }
            P::Within { pattern, set } => {
                let s = self.eval(set, env)?;
                match self.fit_set(v, &s)? {
                    SetFit::No => Ok(Fit::No),
                    SetFit::Yes => self.fit(v, pattern, env),
                    SetFit::Rust(pat, held) => {
                        // the binding is what the variant holds
                        match (&pattern.kind, held) {
                            (P::Any, _) => Ok(Fit::Rust(pat, Vec::new())),
                            (P::Name(n), Some(held)) => {
                                let id = ident(&n.name);
                                let pat = fill_binding(pat, &id);
                                let (from_ev, by_ref) = match v {
                                    V::Rust(r) => (r.ev, r.place && !self.copy(&r.ty) && !(r.ev && self.owned.get())),
                                    _ => (false, false),
                                };
                                Ok(Fit::Rust(pat, vec![(n.name.to_string(), V::Rust(Rc::new(RV { ts: quote!(#id), ty: held, place: true, ev: from_ev, by_ref, fmt: None })))]))
                            }
                            (P::Name(n), None) => Ok(Fit::Rust(pat, vec![(n.name.to_string(), v.clone())])),
                            _ => not_built("a pattern inside a kind's pattern"),
                        }
                    }
                }
            }
            P::Test(x) => {
                let s = self.eval(x, env)?;
                Ok(match self.fit_set(v, &s)? {
                    SetFit::No => Fit::No,
                    SetFit::Yes => Fit::Yes(Vec::new()),
                    SetFit::Rust(p, _) => Fit::Rust(strip_binding(&p), Vec::new()),
                })
            }
            P::List { items, rest } => match v {
                V::List(l) => {
                    if l.len() < items.len() || (rest.is_none() && l.len() != items.len()) {
                        return Ok(Fit::No);
                    }
                    let mut binds = Vec::new();
                    let mut pats = Vec::new();
                    let mut rust = false;
                    for (x, q) in l.iter().zip(items) {
                        match self.fit(x, q, env)? {
                            Fit::No => return Ok(Fit::No),
                            Fit::Yes(b) => {
                                binds.extend(b);
                                pats.push(quote!(_));
                            }
                            Fit::Rust(p, b) => {
                                rust = true;
                                binds.extend(b);
                                pats.push(p);
                            }
                        }
                    }
                    // (`..more`: the members after, as a list)
                    if let Some(r) = rest {
                        if !matches!(r.kind, P::Any) {
                            let after = V::List(Rc::new(l[items.len()..].to_vec()));
                            match self.fit(&after, r, env)? {
                                Fit::Yes(b) => binds.extend(b),
                                Fit::No => return Ok(Fit::No),
                                Fit::Rust(..) => return not_built("the rest of a list chosen at run time"),
                            }
                        }
                    }
                    if rust {
                        // only the members worked out at run time are in the tuple
                        let kept: Vec<TokenStream> = l.iter().zip(pats).filter(|(x, _)| !x.known()).map(|(_, p)| p).collect();
                        let pat = if kept.len() == 1 { kept[0].clone() } else { quote!((#(#kept),*)) };
                        Ok(Fit::Rust(pat, binds))
                    } else {
                        Ok(Fit::Yes(binds))
                    }
                }
                _ => not_built(format!("a list pattern on {}", v.describe())),
            },
            // `{ deleted: false }` on a struct: each field fits its pattern, decided when
            // compiling
            P::Struct { fields } => match v {
                V::Obj(o) => {
                    let mut binds = Vec::new();
                    for fp in fields {
                        if !o.has(&fp.field.name) {
                            return Ok(Fit::No);
                        }
                        let x = self.field(o, &fp.field.name)?;
                        match self.fit(&x, &fp.pattern, env)? {
                            Fit::No => return Ok(Fit::No),
                            Fit::Yes(b) => binds.extend(b),
                            Fit::Rust(..) => return not_built("a struct pattern whose fit is decided at run time"),
                        }
                    }
                    Ok(Fit::Yes(binds))
                }
                _ => not_built(format!("a struct pattern on {}", v.describe())),
            },
            _ => not_built("this pattern"),
        }
    }

    /// Whether `v` (a list or a struct known when compiling) is in the set `set` writes as a
    /// list or a struct of the sets each part is in (`[_, { deleted: false }]`), decided when
    /// compiling.
    fn fit_written(&self, v: &V<'a>, set: &'a ast::Expr, env: &Env<'a>) -> R<bool> {
        match (&set.kind, v) {
            (ast::ExprKind::Any, _) => Ok(true),
            (ast::ExprKind::List { items, rest: None }, V::List(l)) => {
                if l.len() != items.len() {
                    return Ok(false);
                }
                for (x, s) in l.iter().zip(items) {
                    if !self.fit_written(x, s, env)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (ast::ExprKind::Struct { entries }, V::Obj(o)) => {
                for en in entries {
                    let ast::Entry::Statement(st) = en else { return not_built("this set of structs") };
                    let Some(f) = st.left.as_name() else { return not_built("this set of structs") };
                    if !o.has(&f.name) {
                        return Ok(false);
                    }
                    let x = self.field(o, &f.name)?;
                    if !self.fit_written(&x, &st.right, env)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => {
                let s = self.eval(set, env)?;
                match self.fit_set(v, &s)? {
                    SetFit::No => Ok(false),
                    SetFit::Yes => Ok(true),
                    SetFit::Rust(..) => not_built("a part of a set decided at run time"),
                }
            }
        }
    }

    /// Whether a name in a pattern names something where it is written (then the pattern tests
    /// it, else it names the value), as the evaluator reads it.
    /// Whether a struct or a pattern around (not a statement of the program) says `name`.
    fn in_frames(&self, name: &str, env: &Env<'a>) -> bool {
        let mut f = &env.0;
        while let Some(fr) = f {
            let said = match &fr.kind {
                FrameKind::Obj(o) => o.has(name) || o.is_itself(name),
                FrameKind::Locals(bs) => bs.iter().any(|(n, _)| n == name),
                FrameKind::Hide(ns) => ns.iter().any(|n| n == name),
                FrameKind::Lib => false,
            };
            if said {
                return true;
            }
            f = &fr.up.0;
        }
        false
    }

    fn pattern_reads(&self, name: &str, env: &Env<'a>) -> bool {
        let mut f = &env.0;
        while let Some(fr) = f {
            let said = match &fr.kind {
                FrameKind::Obj(o) => o.has(name) || o.is_itself(name),
                FrameKind::Locals(bs) => bs.iter().any(|(n, _)| n == name),
                FrameKind::Hide(ns) => ns.iter().any(|n| n == name),
                FrameKind::Lib => false,
            };
            if said {
                return true;
            }
            f = &fr.up.0;
        }
        // a field written in the prelude sees only the prelude's names
        if self.in_prelude.get() {
            return self.m.prelude_names.contains(name);
        }
        self.m.user.contains_key(name) || self.m.lib.contains_key(name)
    }

    /// Whether `v` is in the set `s`: known, or a Rust pattern (and the type of what a kind's
    /// variant holds, which a name binds).
    fn fit_set(&self, v: &V<'a>, s: &V<'a>) -> R<SetFit> {
        let yes = |b: bool| if b { SetFit::Yes } else { SetFit::No };
        Ok(match (v, s) {
            (_, V::Set) => SetFit::Yes,
            (V::Rust(r), _) => return self.rust_pattern(&r.ty, s),
            (V::Routed(r, _), _) => return self.rust_pattern(&r.ty, s),
            (V::Cases(_), _) => return not_built("a pattern on a value a match chooses at run time"),
            (V::Kind(a), V::Kind(b)) => yes(a == b),
            (V::Event(e), V::Kind(b)) => yes(e.kind == *b),
            (V::Tag(a), V::Tag(b)) => yes(a == b),
            (V::NoneV, V::NoneV) => SetFit::Yes,
            (a, b) if a.known() && b.known() => yes(static_compare(ast::Compare::Eq, a, b).unwrap_or(false)),
            _ => SetFit::No,
        })
    }

    fn rust_pattern(&self, ty: &Ty, s: &V<'a>) -> R<SetFit> {
        Ok(match (ty, s) {
            (_, V::Set) => SetFit::Yes,
            (Ty::Kinds(e), V::Kind(k)) => {
                let has = self.kind_enums.borrow()[*e].kinds.contains(k);
                if !has {
                    return Ok(SetFit::No);
                }
                let n = self.enum_path(*e);
                let var = format_ident!("{}", self.m.kinds[*k].name);
                if self.m.kinds[*k].fields.is_empty() {
                    SetFit::Rust(quote!(#n::#var), None)
                } else {
                    SetFit::Rust(quote!(#n::#var(__bind)), Some(Ty::Kind(*k)))
                }
            }
            (Ty::Kind(a), V::Kind(b)) => {
                if a == b {
                    SetFit::Yes
                } else {
                    SetFit::No
                }
            }
            (Ty::Tags(set), V::Tag(t)) => {
                if !set.contains(t) {
                    return Ok(SetFit::No);
                }
                SetFit::Rust(self.tag_path(set, *t), None)
            }
            (Ty::Opt(_), V::NoneV) => SetFit::Rust(quote!(None), None),
            (Ty::Opt(inner), other) => match self.rust_pattern(inner, other)? {
                SetFit::Rust(p, b) => SetFit::Rust(quote!(Some(#p)), b),
                f => f,
            },
            (_, V::NoneV) => SetFit::No,
            (Ty::Bool, V::Bool(b)) => SetFit::Rust(if *b { quote!(true) } else { quote!(false) }, None),
            (Ty::I32 | Ty::I64, V::Int(n, _)) => {
                let l = Literal::i128_unsuffixed(*n);
                SetFit::Rust(quote!(#l), None)
            }
            (Ty::Str | Ty::StrRef, V::Text(t)) => {
                let l = Literal::string(t);
                SetFit::Rust(quote!(#l), None)
            }
            (Ty::Texts(i), V::Text(t)) => match self.text_path(*i, t) {
                Some(p) => SetFit::Rust(p, None),
                None => SetFit::No,
            },
            _ => return not_built(format!("a pattern of {} on a value worked out at run time", s.describe())),
        })
    }

    /// Matches a value on arms: known when compiling, or a Rust `match`.
    fn eval_match(&self, s: V<'a>, arms: &'a [ast::Arm], env: &Env<'a>) -> R<V<'a>> {
        if let Some(v) = self.match_exact(&s, arms, env)? {
            return Ok(v);
        }
        // a match on a value a match chooses: each of its values matched (`match words { "" => "",
        // _ => f" {words}" }` on `match left { 0 => "a", _ => "b" }`), chosen by the same `match`
        if let V::Cases(c) = &s {
            if c.arms.iter().all(|(_, v)| v.known()) {
                let mut out = Vec::new();
                for (p, v) in &c.arms {
                    out.push((p.clone(), self.eval_match(v.clone(), arms, env)?));
                }
                return Ok(flat_cases(Cases { scrut: c.scrut.clone(), arms: out, bind: c.bind.clone() }));
            }
        }
        let mut out = Vec::new();
        let mut bind = None;
        // (what is known where the code is written: an arm of a `match` on the same value around
        // it, `lists`)
        let known = !self.facts.borrow().is_empty();
        let scrut = if known { self.scrut(&s).ok() } else { None };
        for arm in arms {
            match self.fit(&s, &arm.pattern, env)? {
                Fit::No => {}
                Fit::Yes(b) => {
                    if let ast::PatternKind::Name(n) = &arm.pattern.kind {
                        bind = Some(n.name.to_string());
                    }
                    let v = self.eval(&arm.result, &env.locals(b))?;
                    if out.is_empty() {
                        return Ok(v);
                    }
                    out.push((quote!(_), v));
                    break;
                }
                Fit::Rust(p, b) => {
                    match scrut.as_ref().and_then(|sc| self.fact_says(sc, &p)) {
                        Some((false, _)) => continue,
                        Some((true, bound)) => {
                            // the arm taken around: its pattern binds the value it holds
                            let b = b.into_iter().map(|(n, v)| match (&bound, v) {
                                (Some(id), V::Rust(r)) => (n, V::Rust(Rc::new(RV { ts: quote!(#id), ty: r.ty.clone(), place: r.place, ev: r.ev, by_ref: r.by_ref, fmt: None }))),
                                (_, v) => (n, v),
                            });
                            let v = self.eval(&arm.result, &env.locals(b.collect()))?;
                            if out.is_empty() {
                                return Ok(v);
                            }
                            out.push((quote!(_), v));
                            break;
                        }
                        None => {}
                    }
                    let v = self.eval(&arm.result, &env.locals(b))?;
                    out.push((p, v));
                }
            }
        }
        if out.is_empty() {
            return not_built(format!("a match no arm of which fits, on {}", s.describe()));
        }
        let scrut = self.scrut(&s)?;
        // a choice of the same rows by tests (`match filter { "active" => [pair for pair: [_, {
        // done: false }] in rows.pairs], …, _ => rows.pairs }`): the rows the chosen test keeps
        if let Some((_, V::Rows(r, _))) = out.first() {
            let r = *r;
            if out.iter().all(|(_, v)| matches!(v, V::Rows(x, _) if *x == r)) {
                let mut arms = Vec::new();
                for (p, v) in &out {
                    let V::Rows(_, t) = v else { unreachable!() };
                    let test = match t {
                        None => quote!(true),
                        Some((tp, tenv)) if self.every_row_passes(r, tp, tenv)? => quote!(true),
                        Some((tp, tenv)) => self.row_pair_test(r, tp, tenv)?,
                    };
                    let p = strip_binding(p);
                    arms.push(quote!(#p => #test,));
                }
                return Ok(V::RowsShown(r, Rc::new(quote!(match #scrut { #(#arms)* }))));
            }
        }
        Ok(V::Cases(Rc::new(Cases { scrut, arms: out, bind })))
    }

    /// What a Rust `match` is on: a value, or the tuple of the members of a list worked out at
    /// run time.
    fn scrut(&self, s: &V<'a>) -> R<TokenStream> {
        match s {
            V::Rust(r) => Ok(if r.place && !self.copy(&r.ty) && !(r.ev && self.owned.get()) { let t = &r.ts; quote!(&#t) } else { r.ts.clone() }),
            V::Routed(r, _) => Ok(if !self.copy(&r.ty) && !self.owned.get() { let t = &r.ts; quote!(&#t) } else { r.ts.clone() }),
            V::List(l) => {
                let parts: Vec<TokenStream> = l.iter().filter(|x| !x.known()).map(|x| self.scrut(x)).collect::<R<_>>()?;
                Ok(if parts.len() == 1 { parts[0].clone() } else { quote!((#(#parts),*)) })
            }
            other => not_built(format!("a match on {}", other.describe())),
        }
    }

    // ------------------------------------------------------------ reading an input

    fn note_var(&self, i: usize, p: &ast::Pattern, env: &Env<'a>) {
        // the name a pattern gives the member: a name that names nothing where it is written
        // (`None` is a test), alone, narrowed (`r: Reading`) or the newest of a list (`[e, ..]`)
        fn given<'p>(p: &'p ast::Pattern) -> Option<&'p str> {
            match &p.kind {
                ast::PatternKind::Name(n) => Some(n.name.as_str()),
                ast::PatternKind::Within { pattern, .. } => given(pattern),
                ast::PatternKind::List { items, .. } if items.len() == 1 => given(&items[0]),
                _ => None,
            }
        }
        let name = given(p).filter(|n| !self.pattern_reads(n, env)).map(str::to_string);
        if let Some(n) = name {
            let ins = self.inputs.borrow();
            let mut v = ins[i].var.borrow_mut();
            if v.is_none() {
                *v = Some(n);
            }
        }
    }

    fn read_count(&self, i: usize, only: Option<(&'a ast::Pattern, Env<'a>)>) -> R<V<'a>> {
        if let Moment::Init = self.moment() {
            return Ok(V::Int(0, None));
        }
        let k = self.keep(i, only.as_ref().map_or(i, |(p, _)| key(*p)), Form::Count(only.clone()))?;
        self.read_kept(k)
    }

    fn read_any(&self, i: usize, p: &'a ast::Pattern, env: &Env<'a>) -> R<V<'a>> {
        // `[.., P, ..]`: some member fits `P`
        let ast::PatternKind::Seq { parts } = &p.kind else { return not_built("this pattern on an input") };
        let [ast::Part::Spread(a), ast::Part::One(q), ast::Part::Spread(b)] = parts.as_slice() else { return not_built("this pattern on an input") };
        if !matches!(a.kind, ast::PatternKind::Any) || !matches!(b.kind, ast::PatternKind::Any) {
            return not_built("this pattern on an input");
        }
        if let Moment::Init = self.moment() {
            return Ok(V::Bool(false));
        }
        let k = self.keep(i, key(p), Form::Any(q, env.clone()))?;
        self.read_kept(k)
    }

    fn read_newest(&self, i: usize, e: &'a ast::Expr, arms: &'a [ast::Arm], env: &Env<'a>) -> R<V<'a>> {
        for a in arms {
            self.note_var(i, &a.pattern, env);
        }
        match self.moment() {
            Moment::Init => self.match_list(i, &V::Input(i), None, arms, env),
            Moment::Arm { input, ev } if input == i => {
                if let Some(v) = self.state_stepped(i, e, env)? {
                    return Ok(v);
                }
                self.match_list_stepping(i, &V::Input(i), Some(ev), arms, env, self.state_kept(i, e, env))
            }
            _ => {
                if self.statics_on() {
                    // `new()`: every input is as it was at the start but what is kept
                    let k = self.keep(i, key(e), Form::Newest(e, env.clone()))?;
                    return self.read_kept(k);
                }
                let k = self.keep(i, key(e), Form::Newest(e, env.clone()))?;
                self.read_kept(k)
            }
        }
    }

    /// A `match` on the members of an input a `for` keeps and works out (`match [s.value.trim
    /// for s: SaveEdit in events] { [w, ..] => w, [] => added }`): kept, and stepped by each
    /// event the `for` keeps, with its member worked out; another event leaves it as it was.
    fn read_newest_walked(&self, i: usize, f: &'a ast::For, fenv: &Env<'a>, e: &'a ast::Expr, arms: &'a [ast::Arm], env: &Env<'a>) -> R<V<'a>> {
        let whole = V::Walked(i, f, fenv.clone());
        match self.moment() {
            Moment::Init => self.match_list(i, &whole, None, arms, env),
            Moment::Arm { input, ev } if input == i => {
                if let Some(v) = self.state_stepped(i, e, env)? {
                    return Ok(v);
                }
                let unchanged = || -> R<V<'a>> {
                    let k = self.keep(i, key(e), Form::Newest(e, env.clone()))?;
                    if self.statics_on() {
                        return Ok(self.statics.borrow().as_ref().unwrap()[k].clone());
                    }
                    self.at(Moment::Now, || self.read_kept(k))
                };
                let c = &f.clauses[0];
                let fit = self.walk_fit(&ev, c, fenv)?;
                let member = |binds: Vec<(String, V<'a>)>| -> R<Option<V<'a>>> {
                    let benv = fenv.locals(binds);
                    if let Some(k) = f.clauses.get(1) {
                        match self.eval(&k.list, &benv)? {
                            V::List(l) if l.is_empty() => return Ok(None),
                            V::List(l) if l.len() == 1 => {}
                            _ => return not_built("a newest member kept by a second part chosen at run time"),
                        }
                    }
                    self.eval(&f.body, &benv).map(Some)
                };
                match fit {
                    WFit::No => unchanged(),
                    WFit::Yes(b) => match member(b)? {
                        Some(x) => self.match_list_stepping(i, &whole, Some(x), arms, env, self.state_kept(i, e, env)),
                        None => unchanged(),
                    },
                    WFit::Rust(p, b) => {
                        let now = match member(b)? {
                            Some(x) => self.match_list_stepping(i, &whole, Some(x), arms, env, self.state_kept(i, e, env))?,
                            None => unchanged()?,
                        };
                        let scrut = self.scrut(&ev)?;
                        Ok(V::Cases(Rc::new(Cases { scrut, arms: vec![(p, now), (quote!(_), unchanged()?)], bind: None })))
                    }
                    // (kept only where a test of the event's fields holds: `EditKey: { value:
                    // "Escape" }`)
                    WFit::Cond(cond, b) => {
                        let now = match member(b)? {
                            Some(x) => self.match_list_stepping(i, &whole, Some(x), arms, env, self.state_kept(i, e, env))?,
                            None => unchanged()?,
                        };
                        Ok(V::Cases(Rc::new(Cases { scrut: cond, arms: vec![(quote!(true), now), (quote!(false), unchanged()?)], bind: None })))
                    }
                }
            }
            _ => {
                let k = self.keep(i, key(e), Form::Newest(e, env.clone()))?;
                self.read_kept(k)
            }
        }
    }

    /// A list worked out at run time (a pool) tested against a list pattern of `_`s (`[_, ..]`:
    /// at least one member; `[_, _]`: two): the test, as Rust. `None` for any other pattern.
    fn list_test(&self, got: &V<'a>, p: &ast::Pattern) -> R<Option<TokenStream>> {
        let ast::PatternKind::List { items, rest } = &p.kind else { return Ok(None) };
        let any = |p: &ast::Pattern| matches!(p.kind, ast::PatternKind::Any);
        if !items.iter().all(any) || rest.as_ref().is_some_and(|x| !any(x)) {
            return Ok(None);
        }
        self.list_len_test(got, items.len(), rest.is_some())
    }

    /// A pool worked out at run time holds exactly `n` members, or (`more`) at least `n`.
    fn list_len_test(&self, got: &V<'a>, n: usize, more: bool) -> R<Option<TokenStream>> {
        let V::Rust(r) = got else { return Ok(None) };
        if !matches!(r.ty, Ty::Pool(_)) {
            return Ok(None);
        }
        let (t, l) = (&r.ts, Literal::usize_unsuffixed(n));
        Ok(Some(match (n, more) {
            (0, true) => quote!(true),
            (1, true) => quote!(!#t.is_empty()),
            (_, true) => quote!(#t.len() >= #l),
            (0, false) => quote!(#t.is_empty()),
            (_, false) => quote!(#t.len() == #l),
        }))
    }

    /// Whether the event `ev` is a member the part of a `for` keeps (`e: StartEdit | SaveEdit |
    /// (EditKey: { value: "Escape" }) in events`), with the name it is given: a choice of
    /// kinds, each perhaps narrowed by tests of its fields, which hold or not when the kind is
    /// known (`key.value == "Escape"`).
    fn walk_fit(&self, ev: &V<'a>, c: &'a ast::Clause, env: &Env<'a>) -> R<WFit<'a>> {
        let name = clause_name(c);
        let filter = c.member.as_ref().or(match &c.pattern.kind {
            ast::PatternKind::Within { .. } => Some(&c.pattern),
            _ => None,
        });
        let set = filter.and_then(|p| match &p.kind {
            ast::PatternKind::Within { set, .. } => Some(&**set),
            ast::PatternKind::Test(e) => Some(e),
            _ => None,
        });
        let binds = || -> Vec<(String, V<'a>)> {
            match &name.kind {
                ast::PatternKind::Name(n) => vec![(n.name.to_string(), ev.clone())],
                ast::PatternKind::Within { pattern, .. } => match &pattern.kind {
                    ast::PatternKind::Name(n) => vec![(n.name.to_string(), ev.clone())],
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            }
        };
        // a struct pattern on the member's fields (`s: { counts: [_, ..] }`), on a member
        // worked out at run time: each field read and tested where it is
        let fields_pattern = match c.member.as_ref().map(|m| &m.kind) {
            Some(ast::PatternKind::Struct { fields }) => Some(fields),
            _ => None,
        };
        // (the same written as a set, `s: { counts: [_, ..] }` read as `{ counts: … }` the set
        // `s` is in)
        if let (Some(ast::Expr { kind: ast::ExprKind::Struct { entries }, .. }), V::Rust(_)) = (set, ev) {
            let mut conds = Vec::new();
            for en in entries {
                let ast::Entry::Statement(st) = en else { return not_built("a test of a member's fields with a copy in it") };
                let Some(f) = st.left.as_name() else { return not_built("a test of a member's fields with a condition in it") };
                let got = self.get_field(ev.clone(), &f.name)?;
                let ast::ExprKind::List { items, rest } = &st.right.kind else { return not_built("a test of a member's field that is no list's length") };
                let any = |x: &ast::Expr| matches!(x.kind, ast::ExprKind::Any);
                if !items.iter().all(any) || rest.as_ref().is_some_and(|x| !any(x)) {
                    return not_built("a test of a member's field that is no list's length");
                }
                match self.list_len_test(&got, items.len(), rest.is_some())? {
                    Some(c) => conds.push(c),
                    None => return not_built("a test of a member's field that is no list's length"),
                }
            }
            return Ok(if conds.is_empty() { WFit::Yes(binds()) } else { WFit::Cond(quote!(#(#conds)&&*), binds()) });
        }
        if let (Some(fields), V::Rust(_)) = (fields_pattern, ev) {
            let mut conds = Vec::new();
            for fp in fields {
                let got = self.get_field(ev.clone(), &fp.field.name)?;
                match self.list_test(&got, &fp.pattern)? {
                    Some(c) => conds.push(c),
                    None => return not_built("a test of a member's field that is no list's length"),
                }
            }
            return Ok(if conds.is_empty() { WFit::Yes(binds()) } else { WFit::Cond(quote!(#(#conds)&&*), binds()) });
        }
        let Some(set) = set.filter(|s| matches!(s.kind, ast::ExprKind::Binary { op: ast::BinOp::Either, .. })) else {
            // (one kind, or no narrowing: as any pattern fits)
            let fit = match &c.member {
                Some(m) => match self.fit(ev, m, env)? {
                    Fit::Yes(mut b) => match self.fit(ev, name, env)? {
                        Fit::Yes(b2) => {
                            b.extend(b2);
                            Fit::Yes(b)
                        }
                        other => other,
                    },
                    other => other,
                },
                None => self.fit(ev, &c.pattern, env)?,
            };
            return Ok(match fit {
                Fit::No => WFit::No,
                Fit::Yes(b) => WFit::Yes(b),
                Fit::Rust(p, b) => WFit::Rust(p, b),
            });
        };
        let mut parts = Vec::new();
        flatten_either(set, &mut parts);
        let (mut rust, mut conds) = (Vec::new(), Vec::new());
        for alt in parts {
            let (kind, tests) = match &alt.kind {
                ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } if matches!(right.kind, ast::ExprKind::Struct { .. }) => (&**left, Some(&**right)),
                _ => (alt, None),
            };
            let kv = self.eval(kind, env)?;
            match self.fit_set(ev, &kv)? {
                SetFit::No => {}
                SetFit::Rust(p, _) if tests.is_none() => rust.push(strip_binding(&p)),
                // (in an arm of every kind: the kind, with the tests of what it holds as its
                // guard, `matches!(e, TodoEvent::EditKey(x) if x.value == "Escape")`)
                SetFit::Rust(p, Some(held)) => {
                    let Some(ast::Expr { kind: ast::ExprKind::Struct { entries }, .. }) = tests else { unreachable!() };
                    let x = format_ident!("x");
                    let p = fill_binding(p, &x);
                    let held_v = V::Rust(Rc::new(RV { ts: quote!(#x), ty: held, place: true, ev: false, by_ref: true, fmt: None }));
                    let mut all = Vec::new();
                    for en in entries {
                        let ast::Entry::Statement(st) = en else { return not_built("a test of an event's fields with a copy in it") };
                        let Some(f) = st.left.as_name() else { return not_built("a test of an event's fields with a condition in it") };
                        let want = self.eval(&st.right, env)?;
                        let got = self.get_field(held_v.clone(), &f.name)?;
                        all.push(self.to_rust(&self.compare(ast::Compare::Eq, got, want)?, &Ty::Bool)?);
                    }
                    let scrut = self.scrut(ev)?;
                    conds.push(quote!(matches!(#scrut, #p if #(#all)&&*)));
                }
                SetFit::Rust(..) => return not_built("a kind narrowed by tests of its fields, in an arm of every kind"),
                SetFit::Yes => {
                    let Some(ast::Expr { kind: ast::ExprKind::Struct { entries }, .. }) = tests else { return Ok(WFit::Yes(binds())) };
                    let mut all = Vec::new();
                    let mut holds = true;
                    for en in entries {
                        let ast::Entry::Statement(st) = en else { return not_built("a test of an event's fields with a copy in it") };
                        let Some(f) = st.left.as_name() else { return not_built("a test of an event's fields with a condition in it") };
                        let want = self.eval(&st.right, env)?;
                        let got = self.get_field(ev.clone(), &f.name)?;
                        match self.compare(ast::Compare::Eq, got, want)? {
                            V::Bool(true) => {}
                            V::Bool(false) => holds = false,
                            other => all.push(self.to_rust(&other, &Ty::Bool)?),
                        }
                    }
                    if !holds {
                        continue;
                    }
                    if all.is_empty() {
                        return Ok(WFit::Yes(binds()));
                    }
                    conds.push(quote!(#(#all)&&*));
                }
            }
        }
        Ok(match (rust.is_empty(), conds.is_empty()) {
            (true, true) => WFit::No,
            (false, true) => WFit::Rust(quote!(#(#rust)|*), binds()),
            (true, false) => WFit::Cond(if conds.len() == 1 { conds[0].clone() } else { quote!(#((#conds))||*) }, binds()),
            // (kinds and tests of another kind's fields: each kind a test too)
            (false, false) => {
                let scrut = self.scrut(ev)?;
                let mut all: Vec<TokenStream> = rust.iter().map(|p| quote!(matches!(#scrut, #p))).collect();
                all.extend(conds);
                WFit::Cond(quote!(#((#all))||*), binds())
            }
        })
    }

    /// A `match` on an input: with no member (`None`), or with `ev` the newest.
    /// A `match` on the list `whole` (input `i`, or a walk of it), at its newest member `ev`
    /// (`None` before any).
    fn match_list(&self, i: usize, whole: &V<'a>, ev: Option<V<'a>>, arms: &'a [ast::Arm], env: &Env<'a>) -> R<V<'a>> {
        self.match_list_stepping(i, whole, ev, arms, env, None)
    }

    /// `match_list`, where the `match` is a rule's member kept as a struct of its own (`step`,
    /// the kept value): its arm for one more member is that struct's `step`, called.
    fn match_list_stepping(&self, i: usize, whole: &V<'a>, ev: Option<V<'a>>, arms: &'a [ast::Arm], env: &Env<'a>, step: Option<usize>) -> R<V<'a>> {
        use ast::PatternKind as P;
        let mut out: Vec<(TokenStream, V<'a>)> = Vec::new();
        let result = |arm: &'a ast::Arm, b: Vec<(String, V<'a>)>| -> R<V<'a>> {
            if let (Some(k), Some(x)) = (step, &ev) {
                if matches!(&arm.pattern.kind, P::List { items, rest: Some(r) } if items.len() == 1 && matches!(r.kind, P::Name(_))) {
                    return self.state_step_call(k, i, whole, arm, x, env);
                }
            }
            self.eval(&arm.result, &env.locals(b))
        };
        for arm in arms {
            let fit = match (&arm.pattern.kind, &ev) {
                (P::Any, _) => Fit::Yes(Vec::new()),
                (P::Name(n), _) => Fit::Yes(vec![(n.name.to_string(), whole.clone())]),
                (P::List { items, rest: None }, None) if items.is_empty() => Fit::Yes(Vec::new()),
                (P::List { .. } | P::Seq { .. }, None) => Fit::No,
                (P::List { items, rest: None }, Some(_)) if items.is_empty() => Fit::No,
                (P::List { items, rest: Some(r) }, Some(e)) if items.len() == 1 && matches!(r.kind, P::Any) => self.fit(e, &items[0], env)?,
                // (`[x, ..rest]`: `rest` the list as it was before `x`)
                (P::List { items, rest: Some(r) }, Some(e)) if items.len() == 1 && matches!(r.kind, P::Name(_)) => {
                    let P::Name(n) = &r.kind else { unreachable!() };
                    let rest = (n.name.to_string(), V::Rest(Rc::new(whole.clone())));
                    match self.fit(e, &items[0], env)? {
                        Fit::Yes(mut b) => {
                            b.push(rest);
                            Fit::Yes(b)
                        }
                        Fit::Rust(p, mut b) => {
                            b.push(rest);
                            Fit::Rust(p, b)
                        }
                        Fit::No => Fit::No,
                    }
                }
                _ => return not_built("a match that reads more than the newest member of an input"),
            };
            match fit {
                Fit::No => {}
                Fit::Yes(b) => {
                    let v = result(arm, b)?;
                    if out.is_empty() {
                        return Ok(v);
                    }
                    out.push((quote!(_), v));
                    break;
                }
                Fit::Rust(p, b) => {
                    let v = result(arm, b)?;
                    out.push((p, v));
                }
            }
        }
        let Some(ev) = ev else { return not_built("a match on an empty input that no arm takes") };
        if out.is_empty() {
            return not_built("a match on an input that no arm takes");
        }
        let scrut = self.scrut(&ev)?;
        Ok(V::Cases(Rc::new(Cases { scrut, arms: out, bind: None })))
    }

    fn list_for(&self, f: &'a ast::For, env: &Env<'a>) -> R<V<'a>> {
        if f.fields || f.clauses.is_empty() {
            return not_built("a `for` of more than one list");
        }
        let c = &f.clauses[0];
        let list = self.eval(&c.list, env)?;
        // a list that grows with an input, or a kept list walked to keep some of it (`lists`)
        if let Some(v) = self.for_over(&list, f, env)? {
            return Ok(v);
        }
        // a second part that gives the member or nothing, over an input: the members it gives
        let keeps = f.clauses.len() == 2 && matches!(list, V::Input(_)) && keep_clause(&f.clauses[1]);
        if f.clauses.len() != 1 && !keeps {
            return not_built("a `for` of more than one list");
        }
        // `t: K in xs`: the members that fit
        let (pat, member) = match (&c.pattern.kind, &c.member) {
            (_, Some(m)) => (&c.pattern, Some(m)),
            (ast::PatternKind::Within { .. }, None) => (&c.pattern, None),
            _ => (&c.pattern, None),
        };
        match list {
            V::Window(i, n) => {
                self.note_var(i, pat, env);
                if let Moment::Init = self.moment() {
                    return Ok(V::List(Rc::new(Vec::new())));
                }
                let body = match (&pat.kind, &f.body.kind) {
                    (ast::PatternKind::Name(a), ast::ExprKind::Name(b)) if a.name == b.name => None,
                    _ => Some((pat, &*f.body, env.clone())),
                };
                let k = self.keep(i, key(f), Form::Window(n, body))?;
                self.read_kept(k)
            }
            V::Input(i) => {
                // `[t for t: K in xs]`, read for its length
                let filter = member.or(match &pat.kind {
                    ast::PatternKind::Within { .. } => Some(pat),
                    _ => None,
                });
                match filter {
                    // (the `for` itself: its members are worked out, and a second part may keep
                    // some of them)
                    Some(_) => {
                        self.note_var(i, pat, env);
                        Ok(V::Walked(i, f, env.clone()))
                    }
                    // a walk of the whole input: every event, newest first (the keep policy
                    // warns, `W-KEEPS-ALL`)
                    None => {
                        self.note_var(i, pat, env);
                        if let Moment::Init = self.moment() {
                            return Ok(V::List(Rc::new(Vec::new())));
                        }
                        let body = match (&pat.kind, &f.body.kind) {
                            (ast::PatternKind::Name(a), ast::ExprKind::Name(b)) if a.name == b.name => None,
                            _ => Some((pat, &*f.body, env.clone())),
                        };
                        let k = self.keep(i, key(f), Form::Window(WHOLE, body))?;
                        self.read_kept(k)
                    }
                }
            }
            V::List(l) => {
                let mut out = Vec::new();
                for x in l.iter() {
                    if let Fit::Yes(b) = self.fit(x, pat, env)? {
                        out.push(self.eval(&f.body, &env.locals(b))?);
                    } else if !matches!(self.fit(x, pat, env)?, Fit::No) {
                        return not_built("a `for` whose members are chosen at run time");
                    }
                }
                Ok(V::List(Rc::new(out)))
            }
            // rows kept by a test every row the map holds passes (a flag that drops the row,
            // `rows`): every row
            V::Rows(r, Some((t, tenv))) if self.every_row_passes(r, t, &tenv)? => self.list_for_over(V::Rows(r, None), f, env),
            other => self.list_for_over(other, f, env),
        }
    }

    /// `list_for` over the list `list` it walks, of the members it keeps.
    fn list_for_over(&self, list: V<'a>, f: &'a ast::For, env: &Env<'a>) -> R<V<'a>> {
        let c = &f.clauses[0];
        let (pat, member) = (&c.pattern, c.member.as_ref());
        match list {
            // the rows kept by a test (`[pair for pair: [_, { deleted: false }] in rows.pairs]`):
            // the rows, with the test (`rows`)
            V::Rows(r, None) => match (&pat.kind, member, &f.body.kind) {
                (ast::PatternKind::Name(a), Some(m), ast::ExprKind::Name(b)) if a.name == b.name => Ok(V::Rows(r, Some((m, env.clone())))),
                // (`pair: P in xs` is written as a walk of fields, `[pair, P]`; over a list it is
                // a member narrowed, `P`)
                (ast::PatternKind::List { items, rest: None }, Some(m), ast::ExprKind::Name(b)) if c.fields && items.len() == 2 && matches!(&items[0].kind, ast::PatternKind::Name(a) if a.name == b.name) => Ok(V::Rows(r, Some((m, env.clone())))),
                (ast::PatternKind::Within { pattern, .. }, None, ast::ExprKind::Name(b)) if matches!(&pattern.kind, ast::PatternKind::Name(a) if a.name == b.name) => Ok(V::Rows(r, Some((pat, env.clone())))),
                // the rows' things, their keys left out (`[v for [_, v] in pairs]`)
                (ast::PatternKind::List { items, rest: None }, None, ast::ExprKind::Name(b)) if items.len() == 2 && matches!(items[0].kind, ast::PatternKind::Any) && matches!(&items[1].kind, ast::PatternKind::Name(a) if a.name == b.name) => Ok(V::RowValues(r, None)),
                _ => not_built("a `for` over things made while running, other than one that keeps some of them"),
            },
            // the rows' things that fit a test (`[one for one: { done: false } in rows.values]`)
            V::RowValues(r, None) => match (&pat.kind, member, &f.body.kind) {
                (ast::PatternKind::List { items, rest: None }, Some(m), ast::ExprKind::Name(b)) if c.fields && items.len() == 2 && matches!(&items[0].kind, ast::PatternKind::Name(a) if a.name == b.name) => Ok(V::RowValues(r, Some((m, env.clone())))),
                (ast::PatternKind::Name(a), Some(m), ast::ExprKind::Name(b)) if a.name == b.name => Ok(V::RowValues(r, Some((m, env.clone())))),
                (ast::PatternKind::Name(a), None, ast::ExprKind::Name(b)) if a.name == b.name => Ok(V::RowValues(r, None)),
                (ast::PatternKind::Within { pattern, .. }, None, ast::ExprKind::Name(b)) if matches!(&pattern.kind, ast::PatternKind::Name(a) if a.name == b.name) => Ok(V::RowValues(r, Some((pat, env.clone())))),
                _ => not_built("a `for` over the things made while running, other than one that keeps some of them"),
            },
            other => not_built(format!("a `for` over {}", other.describe())),
        }
    }

    /// Whether every row of `r` the map holds passes the test `t` (`[_, { deleted: false }]`):
    /// it does where the flag it reads drops the row once set (`rows`); before what is kept is
    /// settled (the flag may still be read as a count), it is taken to.
    fn every_row_passes(&self, r: usize, t: &'a ast::Pattern, env: &Env<'a>) -> R<bool> {
        if !self.settled.get() {
            return Ok(true);
        }
        let template = self.rows.borrow()[r].template.clone();
        let kty = self.row_key_ty(r)?;
        let row = V::List(Rc::new(vec![V::rust(quote!(k), kty), V::Obj(template)]));
        let was = self.row_filter.replace(true);
        let fit = self.fit(&row, t, env);
        self.row_filter.set(was);
        // (a test decided at run time does not keep every row)
        Ok(matches!(fit, Ok(Fit::Yes(_))))
    }

    // ------------------------------------------------------------ kept values

    /// A thing that keeps several values names each for its field (`log_status` beside
    /// `log_count`), not one of them for the thing alone (`log`): a thing that keeps one value
    /// keeps it under its own name (`front_door`).
    fn name_kept_by_field(&self) {
        let mut kb = self.kept.borrow_mut();
        let n = kb.len();
        for k in 0..n {
            let at = kb[k].at.clone();
            if at.len() < 2 || kb[k].name != at[..at.len() - 1].join("_") {
                continue;
            }
            let thing = &at[..at.len() - 1];
            if (0..n).any(|j| j != k && kb[j].at.len() == at.len() && kb[j].at[..at.len() - 1] == *thing) {
                kb[k].name = at.join("_");
            }
        }
    }

    /// What is kept for a reader of input `i`, registered the first time it is read.
    fn keep(&self, i: usize, at: usize, form: Form<'a>) -> R<usize> {
        let owner = match &form {
            // (one read in no struct, a rule's member at a list: one per input it is read at)
            Form::Newest(_, env) => env.obj().map_or(usize::MAX / 2 - i, |o| key(&*o)),
            Form::Any(_, env) => env.obj().map_or(0, |o| key(&*o)),
            Form::Window(_, Some((_, _, env))) => env.obj().map_or(0, |o| key(&*o)),
            // a count is one per input (and test): however it is reached
            Form::Count(_) => usize::MAX - i,
            _ => self.naming.borrow().len(),
        };
        if let Some(&k) = self.kept_of.borrow().get(&(at, owner)) {
            return Ok(k);
        }
        if self.statics_on() {
            return not_built("a value read first while the app is made");
        }
        // named for the fields being worked out
        let objs_name = match &form {
            Form::Newest(_, env) | Form::Any(_, env) | Form::Window(_, Some((_, _, env))) => env.obj().map(|o| o.name()),
            _ => None,
        };
        let naming: Vec<String> = self.naming.borrow().iter().filter(|(_, n)| *n).map(|(n, _)| n.clone()).collect();
        let mut name = match objs_name {
            Some(o) if !o.is_empty() => {
                let mut parts = vec![o];
                // the fields below the object (`view` → `body`)
                let last = naming.last().cloned();
                if let Some(l) = last {
                    if !parts[0].ends_with(&l) {
                        parts.push(l);
                    }
                }
                parts.join("_")
            }
            _ => naming.join("_"),
        };
        if name.is_empty() {
            name = self.inputs.borrow()[i].name.clone();
        }
        // what a row keeps is a field of the row: named for the field that reads it (`done`)
        if self.inputs.borrow()[i].rows.is_some() {
            if let Some((_, f)) = self.field_stack.borrow().last() {
                name = f.clone();
            }
        }
        let ev_ty = self.member_ty(i)?;
        let k = self.kept.borrow().len();
        let reader_at = match self.field_stack.borrow().last() {
            Some((o, f)) => o.path.iter().cloned().chain(std::iter::once(f.clone())).collect(),
            None => vec![self.inputs.borrow()[i].name.clone()],
        };
        self.kept.borrow_mut().push(Kept { name: name.clone(), at: reader_at, input: i, form: form.clone(), ty: Ty::Bool, init: V::Bool(false), derived: false, len_const: None, step: None, folded: None, flip: false, drops: false, once: false, parts: None, part_of: None, fused: None });
        self.kept_of.borrow_mut().insert((at, owner), k);
        let (ty, init) = match &form {
            Form::Count(_) | Form::Sum | Form::Part => (Ty::I64, V::Int(0, None)),
            Form::Any(..) => (Ty::Bool, V::Bool(false)),
            Form::Window(n, body) => {
                let elem = match body {
                    None => ev_ty.clone(),
                    Some((p, b, env)) => {
                        let ev = V::rust(quote!(e), ev_ty.clone());
                        let binds = match self.fit(&ev, p, env)? {
                            Fit::Yes(b) => b,
                            _ => return not_built("a window whose members are chosen"),
                        };
                        let v = self.at(Moment::Arm { input: i, ev }, || self.eval(b, &env.locals(binds)))?;
                        self.ty_of(&v)?
                    }
                };
                let n = *n;
                if n != WHOLE {
                    let c = format_ident!("{}", name.to_uppercase());
                    let nl = Literal::usize_unsuffixed(n);
                    self.consts.borrow_mut().push((c.clone(), quote!(usize), quote!(#nl), format!("How many `{}` keeps: the newest {n}.", name.replace('_', "."))));
                    self.kept.borrow_mut()[k].len_const = Some(c);
                }
                (Ty::Deque(Box::new(elem)), V::List(Rc::new(Vec::new())))
            }
            Form::Newest(e, env) => {
                // (a row's: what it is given, typed first, which its start may read)
                if let Some(r) = self.inputs.borrow()[i].rows {
                    self.given_types(r)?;
                }
                let init = self.at(Moment::Init, || self.eval(e, env))?;
                // a struct the program writes: a rule's member at a list, of numbers, Bools and
                // ids, a struct of its own (`StateTy`); else kept as its fields (`lists`)
                if self.plain_struct(&init) {
                    let rule = self.rule_bodies.borrow().get(&key(*e)).cloned();
                    if let Some(rule) = rule {
                        if self.keep_state(k, i, e, env, &init, &rule)? {
                            return Ok(k);
                        }
                    }
                    self.keep_struct(k, i, e, env, init)?;
                    return Ok(k);
                }
                let mut ty = self.ty_of(&init)?;
                // a whole number written at the start takes the type the events give it, where it
                // fits (`None => 0` beside an `Int32`)
                if matches!(init, V::Int(n, _) if i32::try_from(n).is_ok()) {
                    ty = Ty::I32;
                }
                // the type the newest event gives, until it is the same as the one assumed (a
                // handler that hears only changes is given them inside: its type is the start's)
                let inside_only = self.inputs.borrow()[i].runtime && self.inputs.borrow()[i].owner.is_some();
                for _ in 0..if inside_only { 0 } else { 4 } {
                    self.kept.borrow_mut()[k].ty = ty.clone();
                    let ev = V::rust(quote!(e), ev_ty.clone());
                    let v = self.at(Moment::Arm { input: i, ev }, || self.eval(e, env))?;
                    let t = self.join(&ty, &self.ty_of(&v)?);
                    if t == ty {
                        break;
                    }
                    ty = t;
                }
                (ty, init)
            }
        };
        {
            let mut kb = self.kept.borrow_mut();
            kb[k].ty = ty.clone();
            kb[k].init = init;
        }
        // a value of a generated type is named for it: the field it is named for is not said
        // again (`front_door.state` is `front_door: State`)
        if let Ty::Tags(set) = &ty {
            let en = self.tag_enum(set);
            let last = name.rsplit('_').next().unwrap_or("").to_string();
            if camel(&last) == en && name.len() > last.len() {
                self.kept.borrow_mut()[k].name = name[..name.len() - last.len() - 1].to_string();
            }
        }
        // one name per value
        let mut n = self.kept.borrow()[k].name.clone();
        let mut j = 2;
        while self.kept.borrow().iter().enumerate().any(|(x, o)| x != k && o.name == n) {
            n = format!("{}_{j}", self.kept.borrow()[k].name);
            j += 1;
        }
        self.kept.borrow_mut()[k].name = n;
        Ok(k)
    }

    /// The kept value `k`, a rule's member at a list (`rule`, a `match` `e` on input `i` or a
    /// walk of it) whose value is the struct `init` at the start, kept as one value of a struct
    /// of its own (`StateTy`) when each field is a number, a Bool or an id: `true` when it is.
    fn keep_state(&self, k: usize, i: usize, e: &'a ast::Expr, env: &Env<'a>, init: &V<'a>, rule: &str) -> R<bool> {
        let V::Obj(o) = init else { return Ok(false) };
        let scalar = |t: &Ty| matches!(t, Ty::F64 | Ty::I32 | Ty::I64 | Ty::Bool | Ty::Tags(_));
        let mut fields = Vec::new();
        let mut inits = Vec::new();
        for f in o.names() {
            let v0 = self.at(Moment::Init, || self.field(o, f))?;
            if !v0.known() {
                return Ok(false);
            }
            // (written as the number it is: `INIT` is the member at `[]`, no instance's constant)
            let v0 = match v0 {
                V::Int(n, _) => V::Int(n, None),
                V::Float(x, _) => V::Float(x, None),
                other => other,
            };
            let ty = match &v0 {
                V::Int(n, _) if i32::try_from(*n).is_ok() => Ty::I32,
                other => self.ty_of(other)?,
            };
            if !scalar(&ty) {
                return Ok(false);
            }
            fields.push((f.to_string(), ty));
            inits.push((f.to_string(), v0));
        }
        // (named for the rule, apart from every name the program gives a type)
        let mut name = camel(rule);
        if self.m.kind_of.contains_key(name.as_str()) || self.m.user.contains_key(name.as_str()) || self.states.borrow().iter().any(|st| st.name == name) {
            name.push_str("Member");
        }
        let s = self.states.borrow().len();
        self.states.borrow_mut().push(StateTy { name, rule: rule.to_string(), fields: fields.clone(), init: inits.clone(), step: None });
        {
            let mut kb = self.kept.borrow_mut();
            kb[k].ty = Ty::State(s);
            kb[k].init = V::Rec(Rc::new(inits));
        }
        // the types the step gives each field, until they are the same as those assumed
        let ev_ty = self.member_ty(i)?;
        let prev = self.state_typing.replace(true);
        let r = (|| -> R<()> {
            for _ in 0..4 {
                let ev = V::rust(quote!(e), ev_ty.clone());
                let v = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.eval(e, env))?;
                let mut same = true;
                for (j, (f, t)) in fields.clone().iter().enumerate() {
                    let x = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.project(&v, f))?;
                    let u = self.join(t, &self.ty_of(&x)?);
                    if !scalar(&u) {
                        return not_built(format!("`{rule}`'s member whose `{f}` is no number, Bool or id after a step"));
                    }
                    if u != *t {
                        fields[j].1 = u;
                        same = false;
                    }
                }
                self.states.borrow_mut()[s].fields = fields.clone();
                if same {
                    break;
                }
            }
            Ok(())
        })();
        self.state_typing.set(prev);
        r?;
        Ok(true)
    }

    /// The kept value that is a rule's member kept as a struct of its own (`StateTy`), when
    /// the `match` `e` on input `i` (or a walk of it) is the rule's: stepped by its `step`.
    fn state_kept(&self, i: usize, e: &'a ast::Expr, env: &Env<'a>) -> Option<usize> {
        if self.state_typing.get() || self.statics_on() {
            return None;
        }
        let owner = env.obj().map_or(usize::MAX / 2 - i, |o| key(&*o));
        let k = *self.kept_of.borrow().get(&(key(e), owner))?;
        matches!(self.kept.borrow()[k].ty, Ty::State(_)).then_some(k)
    }

    /// A rule's member kept as a struct of its own, read in the arm of its input after the arm
    /// stepped it: what is kept (`self.now`), not the step worked out again.
    fn state_stepped(&self, i: usize, e: &'a ast::Expr, env: &Env<'a>) -> R<Option<V<'a>>> {
        match self.state_kept(i, e, env) {
            Some(k) if self.assigned.borrow().contains(&k) => self.at(Moment::Now, || self.read_kept(k)).map(Some),
            _ => Ok(None),
        }
    }

    /// The rule's member kept as `k` (a `StateTy`) one member on, `x` that member: its `step`
    /// called on the member one step ago (`self.now.step(mean)`), the step written the first
    /// time from the rule's arm for one more member, `arm`.
    fn state_step_call(&self, k: usize, i: usize, whole: &V<'a>, arm: &'a ast::Arm, x: &V<'a>, env: &Env<'a>) -> R<V<'a>> {
        use ast::PatternKind as P;
        let Ty::State(s) = self.kept.borrow()[k].ty.clone() else { return not_built("a rule's step of a value kept otherwise") };
        let mty = self.ty_of(x)?;
        let written = self.states.borrow()[s].step.as_ref().map(|(_, t, _)| t.clone());
        match written {
            Some(t) if t != mty => return not_built("a rule's step given members of two types"),
            Some(_) => {}
            None => {
                let P::List { items, rest: Some(r) } = &arm.pattern.kind else { return not_built("a rule's step that is no `[x, ..rest]`") };
                let named = |p: &ast::Pattern| match &p.kind {
                    P::Name(n) => Some(n.name.to_string()),
                    P::Within { pattern, .. } => match &pattern.kind {
                        P::Name(n) => Some(n.name.to_string()),
                        _ => None,
                    },
                    _ => None,
                };
                let param = ident(&named(&items[0]).unwrap_or_else(|| "member".to_string()));
                let pv = V::rust(quote!(#param), mty.clone());
                let mut b = match self.fit(&pv, &items[0], env)? {
                    Fit::Yes(b) => b,
                    _ => return not_built("a rule's step whose newest member is tested"),
                };
                if let P::Name(n) = &r.kind {
                    b.push((n.name.to_string(), V::Rest(Rc::new(whole.clone()))));
                }
                let prev = self.step_self.replace(Some(k));
                let assigned = std::mem::take(&mut *self.assigned.borrow_mut());
                let outer = self.reads.replace(Some(BTreeSet::new()));
                let body = self.at(Moment::Arm { input: i, ev: pv.clone() }, || self.eval(&arm.result, &env.locals(b))).and_then(|v| self.to_rust(&v, &Ty::State(s)));
                let read = std::mem::replace(&mut *self.reads.borrow_mut(), outer).unwrap_or_default();
                *self.assigned.borrow_mut() = assigned;
                self.step_self.set(prev);
                let body = body?;
                if read.iter().any(|r| *r != k) {
                    return not_built("a rule's step that reads another value kept as the program runs");
                }
                self.states.borrow_mut()[s].step = Some((param, mty.clone(), body));
            }
        }
        let xt = self.to_rust(x, &mty)?;
        let before = self.at(Moment::Before, || self.read_kept(k))?;
        let V::Rust(b) = before else { return not_built("a rule's member one step ago that is not kept") };
        let bt = &b.ts;
        Ok(V::rust(quote!(#bt.step(#xt)), Ty::State(s)))
    }

    /// A rule's member kept as a struct of its own (`StateTy` `s`), made from the struct `o`
    /// the rule writes: a field another field reads is worked out once, before (`let
    /// pressure = …;`).
    fn state_rust(&self, s: usize, o: &Rc<Obj<'a>>) -> R<TokenStream> {
        let (name, fields) = {
            let st = &self.states.borrow()[s];
            (format_ident!("{}", st.name), st.fields.clone())
        };
        let mut first = Vec::new();
        for (f, t) in &fields {
            let v = self.field(o, f)?;
            first.push(self.to_rust(&v, t)?.to_string());
        }
        let mut lets = Vec::new();
        for (j, (f, t)) in fields.iter().enumerate() {
            let id = ident(f);
            let read = first.iter().enumerate().any(|(m, x)| m != j && x.contains(&first[j]));
            if !read || syn::parse_str::<Ident>(&first[j]).is_ok() || syn::parse_str::<Literal>(&first[j]).is_ok() {
                continue;
            }
            let v = self.field(o, f)?;
            let x = self.to_rust(&v, t)?;
            lets.push(quote!(let #id = #x;));
            o.memo.borrow_mut().insert(f.to_string(), V::rust(quote!(#id), t.clone()));
        }
        let mut out = Vec::new();
        for (f, t) in &fields {
            let v = self.field(o, f)?;
            let x = self.to_rust(&v, t)?;
            let id = ident(f);
            out.push(if x.to_string() == id.to_string() { quote!(#id) } else { quote!(#id: #x) });
        }
        Ok(if lets.is_empty() { quote!(#name { #(#out),* }) } else { quote!({ #(#lets)* #name { #(#out),* } }) })
    }

    /// The rows a kept value is of: the row's input's.
    fn kept_row(&self, k: usize) -> Option<usize> {
        let i = self.kept.borrow()[k].input;
        self.inputs.borrow().get(i).and_then(|x| x.rows)
    }

    /// Where a kept value is: the app's field, or the row's.
    fn kept_place(&self, k: usize) -> TokenStream {
        let id = self.kept_ident(k);
        if self.kept_row(k).is_some() {
            quote!(row.#id)
        } else {
            quote!(self.#id)
        }
    }

    fn kept_ident(&self, k: usize) -> Ident {
        ident(&self.kept.borrow()[k].name)
    }

    /// A kept value, read at the moment.
    fn read_kept(&self, k: usize) -> R<V<'a>> {
        if let Some(r) = self.reads.borrow_mut().as_mut() {
            r.insert(k);
        }
        // (a row's flag read by anything but the walk of the row's own fields, or a test that
        // keeps the rows it is not set on: read)
        if !self.statics_on() && self.field_stack.borrow().len() >= 2 && !self.row_filter.get() {
            self.read_inside.borrow_mut().insert(k);
        }
        // (the fields a count is read in: one that reads it only as part of a sum keeps the sum)
        if matches!(self.kept.borrow()[k].form, Form::Count(_) | Form::Any(..)) && !self.statics_on() {
            if let Some((o, f)) = self.field_stack.borrow().last() {
                let mut cr = self.count_readers.borrow_mut();
                let rs = cr.entry(k).or_default();
                if !rs.iter().any(|(x, g)| Rc::ptr_eq(x, o) && g == f) {
                    rs.push((o.clone(), f.clone()));
                }
            }
        }
        // a kept struct: each field as it is read
        let parts = self.kept.borrow()[k].parts.clone();
        if let Some(parts) = parts {
            return self.read_struct(&parts);
        }
        if let Some(st) = self.statics.borrow().as_ref() {
            return Ok(st[k].clone());
        }
        // a kept list: stepped in place, read where it is (`lists`)
        if matches!(self.kept.borrow()[k].ty, Ty::Vec(_)) {
            if matches!(self.moment(), Moment::Before) && self.assigned.borrow().contains(&k) {
                return not_built("a kept list read as it was before the arm stepped it");
            }
            return Ok(V::KList(k));
        }
        let (ty, derived) = {
            let kb = self.kept.borrow();
            (kb[k].ty.clone(), kb[k].derived)
        };
        if derived {
            return self.derived_value(k);
        }
        let id = self.kept_ident(k);
        // what is kept of a row: the row's, as it is looked at
        if self.kept_row(k).is_some() {
            // a row whose flag is set is gone: every row there has it unset
            if self.kept.borrow()[k].drops {
                return Ok(V::Bool(false));
            }
            if matches!(self.moment(), Moment::Before) {
                // a value not changed in this arm is as it is; a flipped one was the other
                if !self.assigned.borrow().contains(&k) && !self.arm_written.borrow().contains(&k) {
                    return Ok(V::place(quote!(row.#id), ty));
                }
                if self.kept.borrow()[k].flip {
                    return Ok(V::rust(quote!(!row.#id), ty));
                }
                // (before what is kept is settled, a flip may still be read as a count)
                if !self.settled.get() {
                    return Ok(V::place(quote!(row.#id), ty));
                }
                return not_built("a row's value as it was at the start of the run");
            }
            return Ok(V::place(quote!(row.#id), ty));
        }
        if let Moment::Before = self.moment() {
            if self.step_self.get() == Some(k) {
                return Ok(V::rust(quote!(self), ty));
            }
            // a `bool` flipped by each event of the arm whose page parts are written was the
            // other (as a row's is)
            if self.kept.borrow()[k].flip && self.arm_written.borrow().contains(&k) {
                return Ok(V::rust(quote!(!self.#id), ty));
            }
            if self.assigned.borrow().contains(&k) {
                let b = format_ident!("before_{}", self.kept.borrow()[k].name);
                if !self.prelude.borrow().iter().any(|(x, _)| *x == k) {
                    self.prelude.borrow_mut().push((k, b.clone()));
                }
                return Ok(V::rust(quote!(#b), ty));
            }
            if self.snapshot_mode.get() {
                // (a value that is not `Copy` is cloned at the start of the arm that reads it so)
                if self.copy(&ty) {
                    self.snapshots.borrow_mut().insert(k);
                } else {
                    self.arm_snaps.borrow_mut().insert(k);
                }
                return Ok(V::rust(quote!(#id), ty));
            }
        }
        Ok(V::place(quote!(self.#id), ty))
    }

    /// A kept value that is not stored: its arm, worked out now (or, one step ago, on the
    /// values as they were at the start of the run).
    fn derived_value(&self, k: usize) -> R<V<'a>> {
        let (form, i) = {
            let kb = self.kept.borrow();
            (kb[k].form.clone(), kb[k].input)
        };
        let Form::Newest(e, env) = form else { return not_built("a derived value that is no match") };
        let ast::ExprKind::Match { arms, .. } = &e.kind else { return not_built("a derived value that is no match") };
        let arm = arms.iter().find(|a| !is_empty_pattern(&a.pattern)).ok_or(()).or_else(|_| not_built("a derived value with no arm"))?;
        let _ = i;
        let before = matches!(self.moment(), Moment::Before);
        let prev = self.snapshot_mode.replace(before);
        let r = self.eval(&arm.result, &env);
        self.snapshot_mode.set(prev);
        r
    }

    // ------------------------------------------------------------ types

    fn member_ty(&self, i: usize) -> R<Ty> {
        let (member, env, owner) = {
            let ins = self.inputs.borrow();
            let inp = &ins[i];
            (inp.member, inp.member_env.clone(), inp.owner.clone())
        };
        let owner_name = match &owner {
            Some(o) => {
                // named for the definition the input is written in
                let mut n = self.inputs.borrow()[i].written_in.and_then(|lit| self.def_name(lit));
                for p in &o.pieces {
                    if p.entries.iter().any(|en| matches!(en, ast::Entry::Statement(s) if std::ptr::eq(list_set(&s.right).unwrap_or(&s.right), member))) {
                        n = self.def_name(p.lit);
                    }
                }
                // (a type's name: `rec`'s kinds are `RecEvent`)
                n.map(|n| camel(&n)).unwrap_or_else(|| camel(&o.path.join("_")))
            }
            None => camel(&self.inputs.borrow()[i].name),
        };
        self.kinds_ty(member, &env, &owner_name)
    }

    /// The name of the definition a literal is written in.
    fn def_name(&self, lit: usize) -> Option<String> {
        for st in &self.m.order {
            if let Some(l) = first_literal(&st.right) {
                if key(l) == lit {
                    return st.left.as_name().map(|n| n.name.to_string());
                }
            }
        }
        // a library definition the program narrows (`log: FileLines: { … }`): its own name
        if self.m.narrowed_lits.contains(&lit) {
            for (n, sts) in &self.m.lib {
                if sts.iter().any(|st| first_literal(&st.right).is_some_and(|l| key(l) == lit)) {
                    return Some(n.to_string());
                }
            }
        }
        None
    }

    /// The type of an event of the set `e`: one kind, a choice of kinds (an `enum` named for
    /// `owner`), or any event (`Event`, every kind the program declares).
    fn kinds_ty(&self, e: &'a ast::Expr, env: &Env<'a>, owner: &str) -> R<Ty> {
        let parts = self.m.heard_parts(e);
        let mut kinds = Vec::new();
        let mut all = false;
        for p in parts {
            if self.m.is_changed(p) {
                continue;
            }
            match &p.kind {
                ast::ExprKind::Name(n) if n.name == "Event" => all = true,
                ast::ExprKind::Name(n) if self.m.host_sets.contains_key(n.name.as_str()) => {
                    let (path, ks) = self.m.host_sets[n.name.as_str()].clone();
                    return Ok(Ty::Kinds(self.external_enum(&path, ks)));
                }
                ast::ExprKind::Name(n) => match self.lookup(&n.name, 0, env)? {
                    V::Kind(k) => {
                        if !kinds.contains(&k) {
                            kinds.push(k);
                        }
                    }
                    _ => return not_built(format!("a list of `{}`, which is no kind of event", n.name)),
                },
                // a kind narrowed by tests of its fields (`KeyDown: { key: "Enter" }`): of that
                // kind (the tests are the host's to make: `Listen`'s `only`)
                ast::ExprKind::Binary { op: ast::BinOp::Both, left, .. } => match &left.kind {
                    ast::ExprKind::Name(n) => match self.lookup(&n.name, 0, env)? {
                        V::Kind(k) => {
                            if !kinds.contains(&k) {
                                kinds.push(k);
                            }
                        }
                        _ => return not_built(format!("`{}` narrowed, which is no kind of event", n.name)),
                    },
                    _ => return not_built("a list of events of this set"),
                },
                _ => return not_built("a list of events of this set"),
            }
        }
        if all {
            let kinds: Vec<usize> = (0..self.m.kinds.len()).filter(|&k| self.m.kinds[k].user).collect();
            return Ok(Ty::Kinds(self.kind_enum("Event", kinds)));
        }
        if kinds.len() == 1 {
            // one kind is its struct (a unit struct when it has no fields)
            self.structs.borrow_mut().insert(kinds[0]);
            return Ok(Ty::Kind(kinds[0]));
        }
        Ok(Ty::Kinds(self.kind_enum(&format!("{owner}Event"), kinds)))
    }

    fn kind_enum(&self, name: &str, kinds: Vec<usize>) -> usize {
        for &k in &kinds {
            if !self.m.kinds[k].fields.is_empty() {
                self.structs.borrow_mut().insert(k);
            }
        }
        let mut ke = self.kind_enums.borrow_mut();
        if let Some(i) = ke.iter().position(|x| x.kinds == kinds) {
            return i;
        }
        ke.push(KindEnum { name: name.to_string(), kinds, external: None });
        ke.len() - 1
    }

    /// A host's named set of kinds: the crate's `enum`.
    fn external_enum(&self, path: &str, kinds: Vec<usize>) -> usize {
        let mut ke = self.kind_enums.borrow_mut();
        if let Some(i) = ke.iter().position(|x| x.external.as_deref() == Some(path)) {
            return i;
        }
        ke.push(KindEnum { name: path.to_string(), kinds, external: Some(path.to_string()) });
        ke.len() - 1
    }

    /// A kind's Rust type: its struct, or the crate's type of a host's kind.
    fn kind_path(&self, k: usize) -> TokenStream {
        match &self.m.kinds[k].rust {
            Some(p) => syn::parse_str::<syn::Path>(p).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(())),
            None => {
                let n = format_ident!("{}", self.m.kinds[k].name);
                quote!(#n)
            }
        }
    }

    /// A choice of kinds' Rust type: its `enum`, or a host's.
    fn enum_path(&self, x: usize) -> TokenStream {
        let ke = self.kind_enums.borrow();
        match &ke[x].external {
            Some(p) => syn::parse_str::<syn::Path>(p).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(())),
            None => {
                let n = format_ident!("{}", ke[x].name);
                quote!(#n)
            }
        }
    }

    /// The type of the values of a set written for a field (`Str`, `Closed | Open | None`).
    fn set_ty(&self, e: &'a ast::Expr, env: &Env<'a>, field: &str) -> R<Ty> {
        // the library's sets a Rust type keeps whole
        let library = |e: &ast::Expr| {
            let ast::ExprKind::Name(n) = &e.kind else { return None };
            match n.name.as_str() {
                "Str" => Some(Ty::Str),
                "Int32" => Some(Ty::I32),
                "Int64" | "Int" => Some(Ty::I64),
                "F64" => Some(Ty::F64),
                "Bool" => Some(Ty::Bool),
                "Entity" => {
                    self.entity_used.set(true);
                    Some(Ty::Entity)
                }
                _ => None,
            }
        };
        if let Some(t) = library(e) {
            return Ok(t);
        }
        if let Some(t) = self.texts_ty(e) {
            return Ok(t);
        }
        if let Some(t) = self.pool_ty(e)? {
            return Ok(t);
        }
        let mut parts = Vec::new();
        flatten_either(e, &mut parts);
        let mut tags = BTreeSet::new();
        let mut none = false;
        let mut kinds = Vec::new();
        let mut whole = Vec::new();
        for p in parts {
            if let Some(t) = library(p) {
                whole.push(t);
                continue;
            }
            match self.eval(p, env)? {
                V::Tag(t) => {
                    tags.insert(t);
                }
                V::NoneV => none = true,
                V::Kind(k) => kinds.push(k),
                _ => return not_built(format!("the set of `{field}`")),
            }
        }
        let t = if let ([t], true, true) = (whole.as_slice(), tags.is_empty(), kinds.is_empty()) {
            // one of the library's sets, with `None` beside it (`Str | None`)
            t.clone()
        } else if !whole.is_empty() {
            return not_built(format!("the set of `{field}`"));
        } else if !tags.is_empty() && kinds.is_empty() {
            let set = Rc::new(tags);
            self.tag_enum_named(&set, &camel(field));
            Ty::Tags(set)
        } else if kinds.len() == 1 && tags.is_empty() {
            if !self.m.kinds[kinds[0]].fields.is_empty() {
                self.structs.borrow_mut().insert(kinds[0]);
            }
            Ty::Kind(kinds[0])
        } else {
            return not_built(format!("the set of `{field}`"));
        };
        Ok(if none { Ty::Opt(Box::new(t)) } else { t })
    }

    /// A set of lists the program names whose members are whole numbers a Rust type keeps
    /// and that holds a few at most (`Window: [UInt16; <= 8]`): kept in a pool of that many,
    /// a `PoolVec`, named for the set (`pub type Window = …`). The pool's type is the program's
    /// `build.rust` when it says one (`"graph_std::PoolVec<u16, 8>"`).
    fn pool_ty(&self, e: &ast::Expr) -> R<Option<Ty>> {
        let ast::ExprKind::Name(n) = &e.kind else { return Ok(None) };
        if let Some(i) = self.pools.borrow().iter().position(|p| p.name == n.name.as_str()) {
            return Ok(Some(Ty::Pool(i)));
        }
        let Some(sts) = self.m.user.get(n.name.as_str()) else { return Ok(None) };
        let Some(ast::ExprKind::Repeat { group, count }) = sts.first().map(|st| &st.right.kind) else { return Ok(None) };
        // (the members written before `;`: one set, `[UInt16; …]`)
        let group = match &group.kind {
            ast::ExprKind::List { items, rest: None } if items.len() == 1 => &items[0],
            _ => &**group,
        };
        let ast::ExprKind::Name(g) = &group.kind else { return Ok(None) };
        let types = graph_compiler::book::library::rust_types();
        let Some(elem) = types.get(g.name.as_str()) else { return Ok(None) };
        let elem_max: u128 = match elem.as_str() {
            "u8" => u8::MAX.into(),
            "u16" => u16::MAX.into(),
            "u32" => u32::MAX.into(),
            _ => return Ok(None),
        };
        let len = match &count.kind {
            ast::ExprKind::Bound { op: ast::Compare::Le, value, .. } => match &value.kind {
                ast::ExprKind::Number(x) => x.text.replace('_', "").parse::<usize>().ok(),
                _ => None,
            },
            _ => None,
        };
        let Some(len) = len.filter(|l| (1..=4096).contains(l)) else { return Ok(None) };
        // (the program's `Window.build.rust: "graph_std::PoolVec<u16, 8>"`: its path)
        let said = self.m.order.iter().find_map(|st| {
            let (root, fields) = st.condition_path()?;
            match (fields.as_slice(), &st.right.kind) {
                ([b, r], ast::ExprKind::Text(t)) if root.name == n.name && b.name == "build" && r.name == "rust" => Some(t.clone()),
                _ => None,
            }
        });
        let visible = self.m.order.iter().any(|st| {
            st.condition_path().is_some_and(|(root, fields)| root.name == n.name && matches!(fields.as_slice(), [b, v] if b.name == "build" && v.name == "visible"))
                && matches!(st.right.kind, ast::ExprKind::Bool(true))
        });
        let path = match said {
            Some(t) => match t.split_once('<') {
                Some((p, _)) if p.trim().ends_with("PoolVec") => p.trim().to_string(),
                _ => return Ok(None),
            },
            None => "::graph_std::PoolVec".to_string(),
        };
        let mut pools = self.pools.borrow_mut();
        pools.push(PoolTy { name: n.name.to_string(), elem: elem.clone(), elem_max, len, path, visible });
        Ok(Some(Ty::Pool(pools.len() - 1)))
    }

    /// A set of texts the program writes, named (`Filter`): its type.
    fn texts_ty(&self, e: &ast::Expr) -> Option<Ty> {
        let ast::ExprKind::Name(n) = &e.kind else { return None };
        self.m.text_sets.iter().position(|(x, _)| *x == n.name).map(Ty::Texts)
    }

    /// The variant of a set of texts' `enum` that is the text `t`.
    fn text_path(&self, i: usize, t: &str) -> Option<TokenStream> {
        let (name, texts) = &self.m.text_sets[i];
        texts.iter().any(|x| x == t).then(|| {
            self.texts_used.borrow_mut().insert(i);
            let n = format_ident!("{}", name);
            let v = format_ident!("{}", camel(t));
            quote!(#n::#v)
        })
    }

    fn tag_enum_named(&self, set: &Rc<BTreeSet<usize>>, name: &str) -> String {
        let mut te = self.tag_enums.borrow_mut();
        if let Some((_, n)) = te.iter().find(|(s, _)| s == set) {
            return n.clone();
        }
        te.push((set.clone(), name.to_string()));
        name.to_string()
    }

    fn tag_enum(&self, set: &Rc<BTreeSet<usize>>) -> String {
        let field = self.naming.borrow().last().map(|(n, _)| n.clone()).unwrap_or_else(|| "Tag".into());
        self.tag_enum_named(set, &camel(&field))
    }

    fn tag_path(&self, set: &Rc<BTreeSet<usize>>, t: usize) -> TokenStream {
        let en = format_ident!("{}", self.tag_enum(set));
        let v = format_ident!("{}", self.m.tags[t]);
        quote!(#en::#v)
    }

    fn ty_of(&self, v: &V<'a>) -> R<Ty> {
        Ok(match v {
            V::Int(..) => Ty::I64,
            V::Float(..) | V::Ratio(..) => Ty::F64,
            V::Text(_) => Ty::Str,
            V::Bool(_) => Ty::Bool,
            V::Tag(t) => Ty::Tags(Rc::new(BTreeSet::from([*t]))),
            V::Kind(k) => Ty::Kind(*k),
            V::Event(e) => Ty::Kind(e.kind),
            V::Rust(r) => r.ty.clone(),
            V::Cases(c) => {
                let mut t: Option<Ty> = None;
                for (_, v) in &c.arms {
                    let x = self.ty_of(v)?;
                    t = Some(match t {
                        None => x,
                        Some(y) => self.join(&y, &x),
                    });
                }
                t.unwrap_or(Ty::Bool)
            }
            V::NoneV => Ty::Opt(Box::new(Ty::Bool)),
            V::List(l) if l.is_empty() => Ty::Deque(Box::new(Ty::Bool)),
            V::List(l) => {
                let mut t = self.ty_of(&l[0])?;
                for x in &l[1..] {
                    t = self.join(&t, &self.ty_of(x)?);
                }
                Ty::Vec(Box::new(t))
            }
            V::KList(c) => self.kept.borrow()[*c].ty.clone(),
            V::ListOp(op) => self.kept.borrow()[op.list()].ty.clone(),
            V::Outside(_) => {
                self.entity_used.set(true);
                Ty::Entity
            }
            other => return not_built(format!("the type of {}", other.describe())),
        })
    }

    /// The type of values of either type.
    fn join(&self, a: &Ty, b: &Ty) -> Ty {
        match (a, b) {
            _ if a == b => a.clone(),
            (Ty::Opt(x), Ty::Opt(y)) if **x == Ty::Bool && !matches!(**y, Ty::Bool) => b.clone(),
            (Ty::Opt(x), Ty::Opt(y)) if **y == Ty::Bool && !matches!(**x, Ty::Bool) => a.clone(),
            (Ty::Opt(x), y) | (y, Ty::Opt(x)) => {
                if **x == Ty::Bool && *y != Ty::Bool {
                    // `None` met first: its type was a placeholder
                    Ty::Opt(Box::new(y.clone()))
                } else {
                    Ty::Opt(Box::new(self.join(x, y)))
                }
            }
            (Ty::Tags(x), Ty::Tags(y)) => {
                let set: BTreeSet<usize> = x.union(y).copied().collect();
                Ty::Tags(Rc::new(set))
            }
            (Ty::I32, Ty::I64) | (Ty::I64, Ty::I32) => Ty::I64,
            (Ty::Vec(x), Ty::Vec(y)) => Ty::Vec(Box::new(self.join(x, y))),
            (Ty::Str, Ty::StrRef) | (Ty::StrRef, Ty::Str) => Ty::Str,
            // (a text written beside one of a set of texts: of the set, where it is one of them,
            // which `to_rust` checks)
            (Ty::Str, Ty::Texts(i)) | (Ty::Texts(i), Ty::Str) => Ty::Texts(*i),
            (Ty::Deque(x), Ty::Deque(y)) if **x == Ty::Bool => Ty::Deque(y.clone()),
            _ => a.clone(),
        }
    }

    fn copy(&self, t: &Ty) -> bool {
        match t {
            Ty::Str | Ty::Deque(_) | Ty::Part { .. } | Ty::Vec(_) | Ty::Pool(_) => false,
            Ty::Opt(x) => self.copy(x),
            Ty::Kind(k) => self.m.kinds[*k].fields.iter().all(|(f, s)| self.set_ty(s, &Env::default(), f).map(|t| self.copy(&t)).unwrap_or(false)),
            Ty::Kinds(e) => {
                let kinds = self.kind_enums.borrow()[*e].kinds.clone();
                kinds.iter().all(|&k| self.copy(&Ty::Kind(k)))
            }
            _ => true,
        }
    }

    fn eq(&self, t: &Ty) -> bool {
        match t {
            Ty::F64 | Ty::Pool(_) => false,
            Ty::State(s) => {
                let fs: Vec<Ty> = self.states.borrow()[*s].fields.iter().map(|(_, t)| t.clone()).collect();
                fs.iter().all(|t| self.eq(t))
            }
            Ty::Opt(x) | Ty::Deque(x) | Ty::Vec(x) => self.eq(x),
            // a host's kind: its crate's type, which derives `Eq` and `Hash` (a convention of the
            // host crates, as of the generated kinds)
            Ty::Kind(k) if self.m.kinds[*k].rust.is_some() => true,
            Ty::Kind(k) => self.m.kinds[*k].fields.iter().all(|(f, s)| self.set_ty(s, &Env::default(), f).map(|t| self.eq(&t)).unwrap_or(false)),
            Ty::Kinds(e) => {
                let kinds = self.kind_enums.borrow()[*e].kinds.clone();
                kinds.iter().all(|&k| self.eq(&Ty::Kind(k)))
            }
            _ => true,
        }
    }

    fn rust_ty(&self, t: &Ty) -> TokenStream {
        match t {
            Ty::State(s) => {
                let n = format_ident!("{}", self.states.borrow()[*s].name);
                quote!(#n)
            }
            Ty::Pool(p) => {
                let n = format_ident!("{}", self.pools.borrow()[*p].name);
                quote!(#n)
            }
            Ty::U32 => quote!(u32),
            Ty::I32 => quote!(i32),
            Ty::I64 => quote!(i64),
            Ty::F64 => quote!(f64),
            Ty::Bool => quote!(bool),
            Ty::Str => quote!(String),
            Ty::StrRef => quote!(&str),
            Ty::Vec(x) => {
                let x = self.rust_ty(x);
                quote!(Vec<#x>)
            }
            Ty::Place => quote!(Place),
            Ty::Index => quote!(u64),
            Ty::Tags(s) => {
                let n = format_ident!("{}", self.tag_enum(s));
                quote!(#n)
            }
            Ty::Texts(i) => {
                self.texts_used.borrow_mut().insert(*i);
                let n = format_ident!("{}", self.m.text_sets[*i].0);
                quote!(#n)
            }
            Ty::Opt(x) => {
                let x = self.rust_ty(x);
                quote!(Option<#x>)
            }
            Ty::Kind(k) => self.kind_path(*k),
            Ty::Kinds(e) => self.enum_path(*e),
            Ty::Entity => quote!(Entity),
            Ty::Deque(x) => {
                let x = self.rust_ty(x);
                quote!(::std::collections::VecDeque<#x>)
            }
            Ty::Part { kind, def, .. } => {
                let krate = self.m.kinds[*kind].rust.as_deref().and_then(|p| p.rsplit_once("::")).map_or("", |(c, _)| c);
                syn::parse_str::<syn::Path>(&format!("{krate}::{def}")).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(()))
            }
        }
    }

    // ------------------------------------------------------------ values as Rust

    /// A value as Rust of type `ty`, owned.
    fn to_rust(&self, v: &V<'a>, ty: &Ty) -> R<TokenStream> {
        if let Ty::Opt(inner) = ty {
            return match v {
                V::NoneV => Ok(quote!(None)),
                V::Rust(r) if matches!(r.ty, Ty::Opt(_)) => self.rust_value(r),
                V::Cases(_) => self.cases_rust(v, ty),
                other => {
                    let x = self.to_rust(other, inner)?;
                    Ok(quote!(Some(#x)))
                }
            };
        }
        match v {
            V::Int(n, sp) => Ok(match sp {
                Some(s) => self.spell(s, ty)?,
                None => match ty {
                    Ty::F64 => {
                        let l = Literal::f64_unsuffixed(*n as f64);
                        quote!(#l)
                    }
                    _ => {
                        let l = Literal::i128_unsuffixed(*n);
                        quote!(#l)
                    }
                },
            }),
            V::Float(f, sp) => Ok(match sp {
                Some(s) => self.spell(s, ty)?,
                None => {
                    let l = Literal::f64_unsuffixed(*f);
                    quote!(#l)
                }
            }),
            V::Ratio(n, d) => {
                let l = Literal::f64_unsuffixed(*n as f64 / *d as f64);
                Ok(quote!(#l))
            }
            V::Text(t) if matches!(ty, Ty::Texts(_)) => {
                let Ty::Texts(i) = ty else { unreachable!() };
                self.text_path(*i, t).ok_or(()).or_else(|_| not_built(format!("the text {t:?} as one of a set it is not in")))
            }
            V::Text(t) => Ok(if t.is_empty() {
                quote!(String::new())
            } else {
                let l = Literal::string(t);
                quote!(#l.to_string())
            }),
            V::Bool(b) => Ok(if *b { quote!(true) } else { quote!(false) }),
            V::Tag(t) => match ty {
                Ty::Tags(set) => Ok(self.tag_path(set, *t)),
                _ => {
                    let set = Rc::new(BTreeSet::from([*t]));
                    Ok(self.tag_path(&set, *t))
                }
            },
            V::Kind(k) => self.event_rust(&EvV { kind: *k, fields: Vec::new(), whole: None, to: None }, ty),
            V::Event(e) => self.event_rust(e, ty),
            V::Rust(r) => {
                // a part of a host's event used whole: all of it crosses
                if let Ty::Part { kind, path, def } = &r.ty {
                    self.part_crosses(*kind, path, def);
                }
                let x = self.rust_value(r)?;
                // (an `Int32` where an `Int64` is wanted, as a field of an event sent: widened,
                // which never loses anything)
                Ok(match (&r.ty, ty) {
                    (Ty::I32, Ty::I64) => quote!(i64::from(#x)),
                    // (a text lent, where one is kept: made one's own)
                    (Ty::StrRef, Ty::Str) => quote!(#x.to_string()),
                    _ => x,
                })
            }
            V::Cases(_) => self.cases_rust(v, ty),
            V::Obj(o) if matches!(ty, Ty::State(_)) => {
                let Ty::State(s) = ty else { unreachable!() };
                self.state_rust(*s, o)
            }
            V::Rec(fs) if matches!(ty, Ty::State(_)) => {
                let Ty::State(s) = ty else { unreachable!() };
                let (name, fields, init) = {
                    let st = &self.states.borrow()[*s];
                    (format_ident!("{}", st.name), st.fields.clone(), st.init.clone())
                };
                let same = |a: &V<'a>, b: &V<'a>| match (a, b) {
                    (V::Int(x, _), V::Int(y, _)) => x == y,
                    (V::Float(x, _), V::Float(y, _)) => x == y,
                    (V::Ratio(a, b), V::Ratio(c, d)) => a == c && b == d,
                    (V::Bool(x), V::Bool(y)) => x == y,
                    (V::Tag(x), V::Tag(y)) => x == y,
                    _ => false,
                };
                if fs.len() == init.len() && fs.iter().zip(&init).all(|((f, a), (g, b))| f == g && same(a, b)) {
                    return Ok(quote!(#name::INIT));
                }
                let mut out = Vec::new();
                for (f, t) in &fields {
                    let Some((_, x)) = fs.iter().find(|(g, _)| g == f) else { return not_built(format!("a rule's member with no `{f}`")) };
                    let x = self.to_rust(x, t)?;
                    let id = ident(f);
                    out.push(quote!(#id: #x));
                }
                Ok(quote!(#name { #(#out),* }))
            }
            V::Outside(o) => {
                self.entity_used.set(true);
                let n = format_ident!("{}", camel(self.m.outside[*o].0));
                Ok(quote!(Entity::#n))
            }
            V::List(l) if l.is_empty() => Ok(quote!(::std::collections::VecDeque::new())),
            other => not_built(format!("{} as a Rust value", other.describe())),
        }
    }

    /// A value worked out at run time, owned: a place cloned (or copied out of a reference).
    fn rust_value(&self, r: &RV) -> R<TokenStream> {
        let ts = &r.ts;
        if r.by_ref && self.copy(&r.ty) {
            Ok(quote!(*#ts))
        } else if r.place && !self.copy(&r.ty) && !(r.ev && self.owned.get()) {
            Ok(quote!(#ts.clone()))
        } else {
            Ok(ts.clone())
        }
    }

    fn cases_rust(&self, v: &V<'a>, ty: &Ty) -> R<TokenStream> {
        let V::Cases(c) = v else { unreachable!() };
        let scrut = &c.scrut;
        let arms = c.arms.iter().map(|(p, v)| -> R<TokenStream> {
            let p = strip_binding(p);
            let x = self.to_rust(v, ty)?;
            Ok(quote!(#p => #x,))
        });
        let arms = arms.collect::<R<Vec<_>>>()?;
        Ok(quote!(match #scrut { #(#arms)* }))
    }

    /// An event as Rust: its struct (or variant of the `enum` it is a member of).
    fn event_rust(&self, e: &EvV<'a>, ty: &Ty) -> R<TokenStream> {
        let kd = &self.m.kinds[e.kind];
        let n = format_ident!("{}", kd.name);
        let path = self.kind_path(e.kind);
        let body = if kd.fields.is_empty() {
            None
        } else if let (Some(w), true) = (&e.whole, e.fields.is_empty()) {
            Some(self.to_rust(&V::Rust(w.clone()), &Ty::Kind(e.kind))?)
        } else {
            let fs = self.event_fields(e)?;
            Some(quote!(#path { #(#fs),* }))
        };
        match ty {
            Ty::Kinds(x) => {
                let en = self.enum_path(*x);
                Ok(match body {
                    None => quote!(#en::#n),
                    Some(b) => quote!(#en::#n(#b)),
                })
            }
            // a kind with no fields is a unit struct
            _ => Ok(body.unwrap_or(path)),
        }
    }

    fn event_fields(&self, e: &EvV<'a>) -> R<Vec<TokenStream>> {
        let kd = &self.m.kinds[e.kind];
        let mut out = Vec::new();
        for (f, set) in &kd.fields {
            let t = self.set_ty(set, &Env::default(), f)?;
            let v = self.event_field(e, f)?;
            let x = self.to_rust(&v, &t)?;
            let id = ident(f);
            out.push(if x.to_string() == id.to_string() { quote!(#id) } else { quote!(#id: #x) });
        }
        Ok(out)
    }

    // ------------------------------------------------------------ the walk

    /// Every value of the program read for what it keeps, and every `EventMapping` found, in the order
    /// written (depth first).
    fn walk(&self) -> R<()> {
        // (rows made from a kept list's members are stored as that list)
        self.resolve_list_rows()?;
        for (name, _) in self.roots.clone() {
            let before = self.touched.get();
            let v = match self.root(name) {
                Ok(v) => v,
                // a value that reads no input is no part of the program on events
                Err(_) if self.touched.get() == before => continue,
                Err(e) => return Err(e),
            };
            if let V::Obj(o) = v {
                self.walk_obj(&o, None, 0)?;
            }
        }
        // the things made while running: what is kept of each
        let templates: Vec<Rc<Obj<'a>>> = self.rows.borrow().iter().map(|r| r.template.clone()).collect();
        for t in templates {
            self.walk_obj(&t, Some(t.clone()), 1)?;
        }
        Ok(())
    }

    fn walk_obj(&self, o: &Rc<Obj<'a>>, near: Option<Rc<Obj<'a>>>, depth: usize) -> R<()> {
        if depth > 8 {
            return Ok(());
        }
        let near = if o.own_id { Some(o.clone()) } else { near };
        // a page is lowered whole (`page`), and so are things made while running (`rows`)
        if self.is_page(o) || self.holds_rows(o) {
            return Ok(());
        }
        // a struct given the rows as a list (`OrderedMap: { pairs: [pair for pair: … in
        // rows.pairs] }`), or given such a struct (`KeyedRows: { rows: kept }`): its library
        // fields are lowered where they are read
        // (a row's given fields, from the event that made it, keep nothing)
        let given: Vec<String> = match self.rows_of_template(o) {
            Some(r) => self.rows.borrow()[r].given.borrow().iter().map(|(n, _)| n.clone()).collect(),
            None => Vec::new(),
        };
        if o.lits().any(|l| l == self.m.lit_map) {
            if !self.ons.borrow().iter().any(|x| Rc::ptr_eq(&x.obj, o)) {
                self.ons.borrow_mut().push(MapP { obj: o.clone(), near });
            }
            return Ok(());
        }
        let handler = self.is_handler(o);
        // a handler that sends: it sends at each step (`send` is there only when written)
        // (not one inside each row that steps over a topic: the topic's arm walks the rows)
        let in_rows = self.row_ons.borrow().iter().any(|(_, x, _)| x.path == o.path);
        if handler && o.entry("send").is_some() && !in_rows && !self.ons.borrow().iter().any(|x| Rc::ptr_eq(&x.obj, o)) {
            self.ons.borrow_mut().push(MapP { obj: o.clone(), near: near.clone() });
        }
        for f in o.names() {
            if f == "id" || handler && matches!(f, "states" | "state") {
                continue;
            }
            if given.iter().any(|g| g == f) {
                continue;
            }
            if handler && (matches!(f, "event" | "events" | "steps" | "rates" | "rate" | "sent" | "send") || self.m.rates.iter().any(|r| r.field == f)) {
                continue;
            }
            for (n, b) in o.path.iter().zip(&o.named) {
                self.naming.borrow_mut().push((n.clone(), *b));
            }
            let before = self.touched.get();
            let r = self.field(o, f);
            for _ in &o.path {
                self.naming.borrow_mut().pop();
            }
            // a stored value is named for the field whose value it is (`counter.count`), where
            // that is a shorter name than the field it was first read in (`counter.plus.body`)
            if let (Ok(V::Rust(rv)), Some(true)) = (&r, o.named.last()) {
                let field_name = format!("{}_{f}", o.name());
                let found = (0..self.kept.borrow().len()).find(|&k| self.kept_row(k).is_none() && {
                    let id = self.kept_ident(k);
                    quote!(self.#id).to_string() == rv.ts.to_string()
                });
                if let Some(k) = found {
                    let shorter = field_name.len() < self.kept.borrow()[k].name.len();
                    let free = !self.kept.borrow().iter().any(|x| x.name == field_name);
                    if shorter && free && !o.name().is_empty() {
                        self.kept.borrow_mut()[k].name = field_name;
                    }
                }
            }
            let touched = self.touched.get() != before;
            match r {
                Ok(V::Obj(x)) => self.walk_obj(&x, near.clone(), depth + 1)?,
                Ok(_) => {}
                Err(_) if !touched => {}
                // a struct given the rows as a list (`OrderedMap: { pairs: [pair for pair: … in
                // rows.pairs] }`), or given such a struct (`KeyedRows: { rows: kept }`): its
                // library fields are lowered where they are read, not walked
                Err(_) if self.rows_of_template(o).is_none() && self.given_rows(o, 1) => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

impl<'a> L<'a> {
    /// Whether a field the program gives `o` is the rows as a list, or (`depth` deeper) a
    /// struct given them.
    fn given_rows(&self, o: &Rc<Obj<'a>>, depth: usize) -> bool {
        let handler = self.is_handler(o);
        o.names().into_iter().any(|f| {
            matches!(o.entry(f), Some((_, p, false)) if !p.lib)
                // (what a handler hears and sends is no struct of the rows, and is worked out
                // where it steps)
                && !(handler && matches!(f, "event" | "events" | "steps" | "rates" | "rate" | "sent" | "send" | "states" | "state"))
                && match self.field(o, f) {
                    Ok(V::Rows(..) | V::RowsShown(..) | V::RowValues(..)) => true,
                    Ok(V::Obj(x)) if depth > 0 => self.given_rows(&x, depth - 1),
                    _ => false,
                }
        })
    }
}

fn own_id_entries(entries: &[ast::Entry]) -> bool {
    entries.iter().any(|en| match en {
        ast::Entry::Statement(st) => st.left.as_name().is_some_and(|n| n.name == "id") && matches!(st.right.kind, ast::ExprKind::Id { .. }),
        _ => false,
    })
}

fn is_empty_pattern(p: &ast::Pattern) -> bool {
    matches!(&p.kind, ast::PatternKind::List { items, rest: None } if items.is_empty())
}

/// Whether an event is a member a part of a `for` keeps (`walk_fit`): no, yes with these names,
/// a Rust pattern that tests it at run time, or a test of its fields at run time.
enum WFit<'a> {
    No,
    Yes(Vec<(String, V<'a>)>),
    Rust(TokenStream, Vec<(String, V<'a>)>),
    Cond(TokenStream, Vec<(String, V<'a>)>),
}

/// What fitting a pattern gives: no, yes with these names, or a Rust pattern that tests it at
/// run time with these names (and the type of what a kind's variant holds).
enum Fit<'a> {
    No,
    Yes(Vec<(String, V<'a>)>),
    Rust(TokenStream, Vec<(String, V<'a>)>),
}

/// Whether a value is in a set: no, yes, or a Rust pattern (with the type of what a kind's
/// variant holds).
enum SetFit {
    No,
    Yes,
    Rust(TokenStream, Option<Ty>),
}

fn fill_binding(p: TokenStream, id: &Ident) -> TokenStream {
    p.into_iter()
        .map(|t| match t {
            TokenTree::Ident(i) if i == "__bind" => TokenTree::Ident(id.clone()),
            TokenTree::Group(g) => {
                let mut n = Group::new(g.delimiter(), fill_binding(g.stream(), id));
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            o => o,
        })
        .collect()
}

/// A pattern with the name `id` written `__bind` (for `strip_binding`).
fn fill_binding_named(p: TokenStream, id: &Ident) -> TokenStream {
    p.into_iter()
        .map(|t| match t {
            TokenTree::Ident(i) if i == *id => TokenTree::Ident(Ident::new("__bind", sp())),
            TokenTree::Group(g) => {
                let mut n = Group::new(g.delimiter(), fill_binding_named(g.stream(), id));
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            o => o,
        })
        .collect()
}

/// A kept text given the text it was with more after it (`f"{state.text}{c.text}"`, a
/// `format!` whose first hole is the place and starts its text): the rest added in place, as
/// a Rust programmer writes it (`self.text.push_str(&c.text);`), with no copy of what came
/// before. `None` for any other value.
fn appended(at: &TokenStream, v: &V<'_>) -> Option<TokenStream> {
    let V::Rust(r) = v else { return None };
    let (text, args) = &**r.fmt.as_ref()?;
    let rest = text.strip_prefix("{}")?;
    let ((first, _), more) = args.split_first()?;
    if first.to_string() != at.to_string() || r.ty != Ty::Str {
        return None;
    }
    let plain = !rest.replace("{{", "").replace("}}", "").contains(['{', '}']);
    Some(match more {
        [] if plain => {
            let lit = Literal::string(&rest.replace("{{", "{").replace("}}", "}"));
            quote!(#at.push_str(#lit);)
        }
        [(x, Ty::Str)] if rest == "{}" => quote!(#at.push_str(&#x);),
        [(x, Ty::StrRef)] if rest == "{}" => quote!(#at.push_str(#x);),
        _ => {
            let lit = Literal::string(rest);
            let xs = more.iter().map(|(x, _)| x);
            quote!(#at.push_str(&format!(#lit, #(#xs),*));)
        }
    })
}

fn strip_binding(p: &TokenStream) -> TokenStream {
    fill_binding(p.clone(), &Ident::new("_", sp()))
}

/// A pattern with the name a variant's payload is bound to taken away (`Kind::Line(l)` is
/// `Kind::Line(_)`): what a `matches!` with no guard reads of it is only that it fits.
fn unbound(p: &TokenStream) -> TokenStream {
    p.clone()
        .into_iter()
        .map(|t| match t {
            TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let stream = match inner.as_slice() {
                    [TokenTree::Ident(i)] if i.to_string().starts_with(|c: char| c.is_ascii_lowercase()) => quote!(_),
                    _ => unbound(&g.stream()),
                };
                let mut n = Group::new(Delimiter::Parenthesis, stream);
                n.set_span(g.span());
                TokenTree::Group(n)
            }
            other => other,
        })
        .collect()
}

fn flatten_both<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            flatten_both(left, out);
            flatten_both(right, out);
        }
        _ => out.push(e),
    }
}

fn flatten_either<'a>(e: &'a ast::Expr, out: &mut Vec<&'a ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Either, left, right, .. } => {
            flatten_either(left, out);
            flatten_either(right, out);
        }
        _ => out.push(e),
    }
}

fn num<'a>(text: &str) -> Option<V<'a>> {
    let t: String = text.chars().filter(|c| *c != '_').collect();
    match t.split_once('.') {
        None => t.parse().ok().map(|n| V::Int(n, None)),
        Some((a, b)) => {
            let d = 10i128.checked_pow(b.len() as u32)?;
            let neg = a.starts_with('-');
            let whole: i128 = a.trim_start_matches('-').parse().unwrap_or(0);
            let frac: i128 = if b.is_empty() { 0 } else { b.parse().ok()? };
            let n = whole.checked_mul(d)?.checked_add(frac)?;
            let n = if neg { -n } else { n };
            let g = gcd(n, d);
            let (n, d) = (n / g, d / g);
            Some(if d == 1 { V::Int(n, None) } else { V::Ratio(n, d) })
        }
    }
}

/// A format text (`"pressure {:.1} {} is above {} {}"`) with its values (`with`) and their
/// Rust (`args`, one per hole), with each value known when compiling (a text, a whole number,
/// an `F64`) in a plain hole (`{}`) written into the text, escaped, as Rust's `Display` writes
/// it: the text and the arguments left.
fn inline_known(text: &str, with: &[V<'_>], args: Vec<(TokenStream, Ty)>) -> (String, Vec<(TokenStream, Ty)>) {
    let mut out = String::new();
    let mut kept = Vec::new();
    let mut it = with.iter().zip(args);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push_str("{{");
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push_str("}}");
            }
            '{' => {
                let mut spec = String::new();
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                    spec.push(d);
                }
                let Some((v, a)) = it.next() else { return (text.to_string(), Vec::new()) };
                let known = match v {
                    V::Text(t) => Some(t.to_string()),
                    V::Int(n, None) => Some(n.to_string()),
                    V::Float(f, None) => Some(f.to_string()),
                    _ => None,
                };
                match known.filter(|_| spec.is_empty()) {
                    Some(k) => out.push_str(&k.replace('{', "{{").replace('}', "}}")),
                    None => {
                        out.push('{');
                        out.push_str(&spec);
                        out.push('}');
                        kept.push(a);
                    }
                }
            }
            other => out.push(other),
        }
    }
    (out, kept)
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a.abs().max(1)
    } else {
        gcd(b, a % b)
    }
}

fn as_f64(v: &V<'_>) -> Option<f64> {
    match v {
        V::Int(n, _) => Some(*n as f64),
        V::Ratio(n, d) => Some(*n as f64 / *d as f64),
        V::Float(f, _) => Some(*f),
        _ => None,
    }
}

fn static_compare(c: ast::Compare, a: &V<'_>, b: &V<'_>) -> Option<bool> {
    use ast::Compare as C;
    let ord = match (a, b) {
        (V::Int(x, _), V::Int(y, _)) => x.cmp(y),
        (x, y) if as_f64(x).is_some() && as_f64(y).is_some() => {
            let (p, q) = (as_f64(x)?, as_f64(y)?);
            match p.partial_cmp(&q) {
                Some(o) => o,
                None => return Some(c == C::Ne),
            }
        }
        (V::Text(x), V::Text(y)) => x.cmp(y),
        (V::Bool(x), V::Bool(y)) => x.cmp(y),
        _ => {
            let eq = match (a, b) {
                (V::Tag(x), V::Tag(y)) => x == y,
                (V::Kind(x), V::Kind(y)) => x == y,
                (V::NoneV, V::NoneV) => true,
                (V::NoneV, _) | (_, V::NoneV) => false,
                (V::Tag(_), _) | (_, V::Tag(_)) => false,
                _ => return None,
            };
            return match c {
                C::Eq => Some(eq),
                C::Ne => Some(!eq),
                _ => None,
            };
        }
    };
    Some(match c {
        C::Eq => ord.is_eq(),
        C::Ne => ord.is_ne(),
        C::Lt => ord.is_lt(),
        C::Le => ord.is_le(),
        C::Gt => ord.is_gt(),
        C::Ge => ord.is_ge(),
    })
}

fn arith_op(op: ast::BinOp) -> TokenStream {
    match op {
        ast::BinOp::Add => quote!(+),
        ast::BinOp::Sub => quote!(-),
        ast::BinOp::Mul => quote!(*),
        ast::BinOp::Div => quote!(/),
        _ => quote!(%),
    }
}

fn prec(op: ast::BinOp) -> u8 {
    match op {
        ast::BinOp::Add | ast::BinOp::Sub => 1,
        _ => 2,
    }
}

fn compare_op(c: ast::Compare) -> TokenStream {
    use ast::Compare as C;
    match c {
        C::Eq => quote!(==),
        C::Ne => quote!(!=),
        C::Lt => quote!(<),
        C::Le => quote!(<=),
        C::Gt => quote!(>),
        C::Ge => quote!(>=),
    }
}

/// A path the program writes (`b.count`) as one name (`b_count`).
fn path_name(e: &ast::Expr) -> Option<String> {
    match &e.kind {
        ast::ExprKind::Name(n) => Some(n.name.to_string()),
        ast::ExprKind::Field { base, name } => Some(format!("{}_{}", path_name(base)?, name.name)),
        _ => None,
    }
}

fn describe_expr(e: &ast::Expr) -> String {
    let s = format!("{:?}", e.kind);
    s.chars().take(60).collect()
}

impl Ty {
    fn max_opt(&self, o: &Ty) -> Ty {
        if matches!(self, Ty::Opt(_)) { self.clone() } else { o.clone() }
    }
}


// ---------------------------------------------------------------- writing the Rust

impl<'a> L<'a> {
    /// How a number known when compiling is written: its `const` (written once), or the
    /// operation on such numbers.
    fn spell(&self, s: &Spell<'a>, ty: &Ty) -> R<TokenStream> {
        match s {
            Spell::Const(id, cty, value, doc) => {
                if !self.consts.borrow().iter().any(|(c, ..)| c == id) {
                    let t = self.rust_ty(cty);
                    self.consts.borrow_mut().push((id.clone(), t, value.clone(), doc.clone()));
                }
                Ok(quote!(#id))
            }
            Spell::Op(op, a, b) => {
                let t = if matches!(ty, Ty::F64) || matches!(a, V::Float(..)) || matches!(b, V::Float(..)) { Ty::F64 } else { ty.clone() };
                let x = self.operand(a, &t, prec(*op), false)?;
                let y = self.operand(b, &t, prec(*op), true)?;
                let o = arith_op(*op);
                Ok(quote!((#x #o #y)))
            }
        }
    }

    /// A number an instance gives a field, read at run time: a `const` named for the field.
    fn named_number(&self, o: &Obj<'a>, field: &str, v: V<'a>) -> V<'a> {
        let name = {
            let clash = self.roots.iter().filter(|(n, _)| self.root_objs.borrow().get(*n).is_some_and(|x| matches!(x, V::Obj(r) if r.entry(field).is_some()))).count() > 1;
            if clash { format!("{}_{field}", o.path.join("_")) } else { field.to_string() }
        };
        let id = format_ident!("{}", name.to_uppercase());
        let doc = format!("`{}.{field}`.", o.path.join("."));
        match v {
            V::Int(n, None) => {
                let l = Literal::i128_unsuffixed(n);
                V::Int(n, Some(Rc::new(Spell::Const(id, Ty::I64, quote!(#l), doc))))
            }
            V::Float(f, None) => {
                let l = Literal::f64_unsuffixed(f);
                V::Float(f, Some(Rc::new(Spell::Const(id, Ty::F64, quote!(#l), doc))))
            }
            other => other,
        }
    }

    fn ons_of(&self, i: usize) -> R<Vec<(Rc<Obj<'a>>, Option<Rc<Obj<'a>>>)>> {
        let ons: Vec<(Rc<Obj<'a>>, Option<Rc<Obj<'a>>>)> = self.ons.borrow().iter().map(|o| (o.obj.clone(), o.near.clone())).collect();
        let mut out = Vec::new();
        for (o, near) in ons {
            let each = if self.is_handler(&o) { "events" } else { "each" };
            if let V::Input(j) = self.at(Moment::Now, || self.field(&o, each))? {
                if j == i {
                    out.push((o, near));
                }
            }
        }
        Ok(out)
    }

    fn kept_of_input(&self, i: usize) -> Vec<usize> {
        self.kept.borrow().iter().enumerate().filter(|(_, k)| k.input == i && !k.derived).map(|(n, _)| n).collect()
    }

    /// An event goes into input `i`: what is kept of it is updated, then each `EventMapping` over it
    /// sends (the program just after the event). All the answers to one event come before any
    /// answer to those answers, as the evaluator's run handles them: an event sent to a thing
    /// inside while another is delivered waits in the frame of the delivery that began the run
    /// (its fields that read the program worked out where it is sent), and the frame handles
    /// what waits, in the order sent, once its own event is handled.
    fn deliver(&self, i: usize, ev: V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let nested = !self.delivering.borrow().is_empty();
        if nested {
            if matches!(self.pending.borrow().last(), Some(Some(_))) && self.can_wait(&ev) {
                let chain = self.delivering.borrow().clone();
                let at = code.len();
                if let Some(Some(q)) = self.pending.borrow_mut().last_mut() {
                    q.push_back((i, ev, chain, at));
                }
                return Ok(());
            }
            return self.deliver_now(i, ev, code);
        }
        self.pending.borrow_mut().push(Some(std::collections::VecDeque::new()));
        self.sent_locals.set(0);
        let r = (|| -> R<()> {
            self.deliver_now(i, ev, code)?;
            loop {
                let next = match self.pending.borrow_mut().last_mut() {
                    Some(Some(q)) => q.pop_front(),
                    _ => None,
                };
                let Some((j, e, chain, at)) = next else { return Ok(()) };
                let e = self.as_sent(e, at, code)?;
                let outer = std::mem::replace(&mut *self.delivering.borrow_mut(), chain);
                let r = self.deliver_now(j, e, code);
                *self.delivering.borrow_mut() = outer;
                r?;
            }
        })();
        self.pending.borrow_mut().pop();
        r
    }

    /// Whether an event sent to a thing inside can wait for the run's earlier events: not a copy
    /// of an event worked out at run time that reads the program.
    fn can_wait(&self, ev: &V<'a>) -> bool {
        match ev {
            V::Kind(_) => true,
            V::Event(e) => !e.whole.as_ref().is_some_and(|w| mentions(&w.ts, "self")),
            V::Rust(r) => !mentions(&r.ts, "self"),
            _ => false,
        }
    }

    /// An event that waited, as it was when it was sent (at `at` in `code`): a field that reads
    /// what the code written since changes is worked out where it was sent (`let sent_n = …;`).
    fn as_sent(&self, ev: V<'a>, at: usize, code: &mut Vec<TokenStream>) -> R<V<'a>> {
        let V::Event(e) = ev else { return Ok(ev) };
        if self.statics_on() {
            return Ok(V::Event(e));
        }
        let mut e = EvV { kind: e.kind, fields: e.fields.clone(), whole: e.whole.clone(), to: e.to.clone() };
        for (name, v) in e.fields.iter_mut() {
            if !matches!(v, V::Rust(_) | V::Cases(_)) {
                continue;
            }
            let ty = self.ty_of(v)?;
            let ts = self.to_rust(v, &ty)?;
            // (what it reads of the program, and whether the code since mentions it)
            let mut read = Vec::new();
            let toks: Vec<TokenTree> = ts.clone().into_iter().collect();
            for w in toks.windows(3) {
                if let [TokenTree::Ident(a), TokenTree::Punct(d), TokenTree::Ident(f)] = w {
                    if a == "self" && d.as_char() == '.' {
                        read.push(f.to_string());
                    }
                }
            }
            let since: TokenStream = code[at..].iter().cloned().collect();
            if !read.iter().any(|f| mentions(&since, f)) {
                continue;
            }
            let n = self.sent_locals.get();
            self.sent_locals.set(n + 1);
            let id = if n == 0 { format_ident!("sent_{}", name) } else { format_ident!("sent_{}_{}", name, n + 1) };
            code.insert(at, quote!(let #id = #ts;));
            // (what waits after it was sent later, further on)
            if let Some(Some(q)) = self.pending.borrow_mut().last_mut() {
                for item in q.iter_mut() {
                    if item.3 >= at {
                        item.3 += 1;
                    }
                }
            }
            *v = V::rust(quote!(#id), ty);
        }
        Ok(V::Event(Rc::new(e)))
    }

    /// `deliver`, now: the event is handled where it is written.
    fn deliver_now(&self, i: usize, ev: V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        // an event into a topic the rows step over is handled in a walk that changes every row:
        // a field of it worked out from the program's values (`done: left > 0`) is worked out
        // first, as it was when the event was sent
        let ev = match ev {
            V::Event(e) if self.row_ons.borrow().iter().any(|(_, _, t)| *t == i) => {
                let mut e = EvV { kind: e.kind, fields: e.fields.clone(), whole: e.whole.clone(), to: e.to.clone() };
                for (name, v) in e.fields.iter_mut() {
                    if !matches!(v, V::Rust(_) | V::Cases(_)) {
                        continue;
                    }
                    let ty = self.ty_of(v)?;
                    let ts = self.to_rust(v, &ty)?;
                    if mentions(&ts, "self") {
                        let id = format_ident!("sent_{}", name);
                        code.push(quote!(let #id = #ts;));
                        *v = V::rust(quote!(#id), ty);
                    }
                }
                V::Event(Rc::new(e))
            }
            other => other,
        };
        let d = self.depth.get();
        if d > 150 {
            return not_built(format!("events into `{}` that cause each other", self.inputs.borrow()[i].name));
        }
        // an event into an input it is already being delivered into has gone around a cycle:
        // every input from there on is on it
        let at = self.delivering.borrow().iter().position(|&j| j == i);
        if let Some(at) = at {
            let on: Vec<usize> = self.delivering.borrow()[at..].to_vec();
            self.cyclic.borrow_mut().extend(on);
        }
        let nested = !self.delivering.borrow().is_empty();
        // an event into an input on a cycle, sent from another's arm, waits in the run's
        // queue: how long the cascade goes on is known only as the program runs
        if nested && self.cyclic.borrow().contains(&i) {
            return self.queue(i, ev, code);
        }
        if self.delivering.borrow().len() > MAX_DELIVERY_DEPTH {
            return not_built(format!("a chain of more than {MAX_DELIVERY_DEPTH} things each sending to the next, into `{}`", self.inputs.borrow()[i].name));
        }
        // (where a cascade is counted, an event delivered straight into a thing inside is one
        // of the events it caused, as the evaluator's run counts it)
        if nested && self.counts_caused() {
            code.push(quote!(caused += 1;));
        }
        self.delivering.borrow_mut().push(i);
        let r = self.deliver_here(i, ev, code);
        self.delivering.borrow_mut().pop();
        r
    }

    /// Whether some events go around a cycle: `handle` then runs a queue, counting what each
    /// event handed in causes against a limit.
    fn cascades(&self) -> bool {
        !self.cyclic.borrow().is_empty()
    }

    /// Whether the code being written counts the events it causes: in `handle`'s queue.
    fn counts_caused(&self) -> bool {
        self.cascades() && !self.statics_on() && !self.in_looks.get()
    }

    /// An event into input `i` added to the run's queue, as the variant of `In` Rust would
    /// hand it in as.
    fn queue(&self, i: usize, ev: V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        if self.statics_on() {
            return not_built("events that go around a cycle before any event is handed in");
        }
        if self.in_looks.get() {
            return not_built("a look at the end of a run that sends around a cycle");
        }
        let (runtime, variant, name) = {
            let ins = self.inputs.borrow();
            (ins[i].runtime, ins[i].variant.clone(), ins[i].name.clone())
        };
        if runtime {
            return not_built(format!("a cycle of events through `{name}`, which Rust hands nothing into"));
        }
        let ty = self.member_ty(i)?;
        let value = self.to_rust(&ev, &ty)?;
        let push = format_ident!("{}", QUEUE_PUSH);
        code.push(quote!(#push(In::#variant(#value)); caused += 1;));
        Ok(())
    }

    /// `deliver`, the input `i` on the stack of deliveries.
    fn deliver_here(&self, i: usize, ev: V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        if self.statics_on() {
            self.inputs.borrow()[i].started.set(true);
        }
        // the rows its events make (first: a row's key is read as it was before the event, its
        // position among the input's events)
        self.make_row(i, &ev, code)?;
        let keeps = self.kept_of_input(i);
        for k in keeps {
            let target = self.kept.borrow()[k].folded.map_or(k, |(s, _)| s);
            let before = code.len();
            self.update(k, &ev, code)?;
            // (written where the arm writes it: a value this kind of event leaves as it was is
            // not)
            let stepped = !matches!(self.kept.borrow()[k].form, Form::Newest(..) | Form::Count(_) | Form::Any(..)) || code.len() > before || self.statics_on();
            if let (true, Some(w)) = (stepped, self.writes.borrow_mut().as_mut()) {
                w.insert(target);
            }
        }
        for (o, near) in self.ons_of(i)? {
            match self.rate_of(&o)? {
                None => {
                    let send = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.field(&o, "send"))?;
                    self.emit(send, &near, code)?;
                }
                Some(kind) => self.rated(&o, near, kind, i, &ev, code)?,
            }
        }
        // the handlers inside each row that step over this topic: each row's sends, a walk of
        // the rows (where a row's own event drops it, the rows kept are those it does not)
        let row_ons: Vec<(usize, Rc<Obj<'a>>)> = self.row_ons.borrow().iter().filter(|(_, _, t)| *t == i).map(|(r, o, _)| (*r, o.clone())).collect();
        for (r, o) in row_ons {
            if self.statics_on() {
                continue;
            }
            let (template, name) = {
                let rb = self.rows.borrow();
                (rb[r].template.clone(), rb[r].name.clone())
            };
            let map = ident(&name);
            let mut body = Vec::new();
            let send = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.field(&o, "send"))?;
            self.in_block(|| self.emit(send, &Some(template), &mut body))?;
            if body.is_empty() {
                continue;
            }
            self.rows_written.borrow_mut().insert(name.to_string());
            let all: TokenStream = body.iter().cloned().collect();
            let marker = format_ident!("{}", DROP_ROW);
            let key = if mentions(&all, "k") { quote!(&k) } else { quote!(_) };
            if mentions(&all, DROP_ROW) {
                // `if c { drop }`: the rows kept are those `!c` holds for
                let drop_only = |ts: &TokenStream| -> Option<TokenStream> {
                    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
                    match v.as_slice() {
                        [TokenTree::Ident(i), cond @ .., TokenTree::Group(g)] if i == "if" && g.stream().to_string() == quote!(#marker;).to_string() => Some(cond.iter().cloned().collect()),
                        _ => None,
                    }
                };
                match (body.as_slice(), body.first().and_then(drop_only)) {
                    ([_], Some(c)) => {
                        let keep = bool_condition(&c, &quote!(false)).unwrap_or_else(|| quote!(!(#c)));
                        code.push(quote!(self.#map.retain(|#key, row| #keep);));
                    }
                    _ => {
                        let from: Vec<TokenTree> = quote!(#marker;).into_iter().collect();
                        let body: Vec<TokenStream> = body.iter().map(|b| lists::replace_run(b.clone(), &from, &quote!(return false;))).collect();
                        code.push(quote!(self.#map.retain(|#key, row| { #(#body)* true });));
                    }
                }
            } else if mentions(&all, "k") {
                code.push(quote!(for (&k, row) in self.#map.iter_mut() { #(#body)* }));
            } else {
                code.push(quote!(for row in self.#map.values_mut() { #(#body)* }));
            }
        }
        Ok(())
    }

    /// The state of a rate, registered once.
    fn rate_state(&self, o: &Rc<Obj<'a>>, near: Option<Rc<Obj<'a>>>, kind: RateKind<'a>, i: usize) -> R<(String, Ty)> {
        if self.statics_on() {
            return not_built("a rate while the app is made");
        }
        let ty = self.member_ty(i)?;
        let name = o.name();
        if name.is_empty() {
            return not_built("a mapping with a rate that the program does not name");
        }
        let mut rs = self.rates.borrow_mut();
        if !rs.iter().any(|r| Rc::ptr_eq(&r.obj, o)) {
            rs.push(RateSt { name: name.clone(), kind, input: i, ty: ty.clone(), near, obj: o.clone() });
        }
        Ok((name, ty))
    }

    /// The `const` a group's size is (a `usize`, the length of its buffer): named for the
    /// rate's field (`IN_GROUPS_OF`), and for the mapping too when the program has more than
    /// one group.
    fn group_const(&self, name: &str, field: &str) -> Ident {
        let groups: Vec<String> = self.rates.borrow().iter().filter(|r| matches!(r.kind, RateKind::Groups { .. })).map(|r| r.name.to_string()).collect();
        if groups.first().is_some_and(|g| g == name) {
            format_ident!("{}", field.to_uppercase())
        } else {
            format_ident!("{}_{}", name.to_uppercase(), field.to_uppercase())
        }
    }

    /// The arm of the clock's `Tick` for a mapping with `quiet`: the event that waited is sent,
    /// once.
    fn quiet_arm(&self, r: usize) -> R<(TokenStream, Vec<TokenStream>)> {
        let at = r;
        let (name, ty, input, near, o) = {
            let rs = self.rates.borrow();
            (rs[r].name.clone(), rs[r].ty.clone(), rs[r].input, rs[r].near.clone(), rs[r].obj.clone())
        };
        let var = self.inputs.borrow()[input].var.borrow().clone().unwrap_or_else(|| "e".into());
        let vid = ident(&var);
        let w = format_ident!("{}_waiting", name);
        let v = format_ident!("{}", camel(&name));
        self.assigned.borrow_mut().clear();
        self.prelude.borrow_mut().clear();
        self.owned.set(true);
        let mut sub = Vec::new();
        let ev = V::Rust(Rc::new(RV { ts: quote!(#vid), ty, place: true, ev: true, by_ref: false, fmt: None }));
        let r = self.send_with(&o, &near, V::List(Rc::new(vec![ev])), Moment::Now, &mut sub);
        self.owned.set(false);
        r?;
        let body = self.with_prelude(vec![quote! {
            if let Some(#vid) = self.#w.take() {
                #(#sub)*
            }
        }]);
        let t = self.answer(at);
        Ok((quote!(In::#v(#t)), body))
    }

    /// The answer a rate with `quiet` hears (the clock's `Tick`: the kind of its definition's
    /// list of events, `RateShape::Quiet`), as a unit struct.
    fn answer(&self, r: usize) -> TokenStream {
        let RateKind::Quiet { answer: k, .. } = self.rates.borrow()[r].kind else { return quote!(()) };
        self.structs.borrow_mut().insert(k);
        let n = format_ident!("{}", self.m.kinds[k].name);
        quote!(#n)
    }

    /// What `send` of mapping `o` sends, worked out with `events` the events it answers.
    fn send_with(&self, o: &Rc<Obj<'a>>, near: &Option<Rc<Obj<'a>>>, events: V<'a>, at: Moment<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        self.answering.borrow_mut().push((Rc::as_ptr(o) as usize, events));
        let send = self.at(at, || self.field(o, "send"));
        self.answering.borrow_mut().pop();
        self.emit(send?, near, code)
    }

    /// An event arrives in input `i`, which mapping `o` with a rate answers: its state is
    /// updated, and it sends when the rate lets an event through.
    fn rated(&self, o: &Rc<Obj<'a>>, near: Option<Rc<Obj<'a>>>, kind: RateKind<'a>, i: usize, ev: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let (name, ty) = self.rate_state(o, near.clone(), kind.clone(), i)?;
        let at = Moment::Arm { input: i, ev: ev.clone() };
        match kind {
            RateKind::Quiet { ms, request, number, .. } => {
                let w = format_ident!("{}_waiting", name);
                let x = self.to_rust(ev, &ty)?;
                code.push(quote!(self.#w = Some(#x);));
                let e = EvV { kind: request, fields: vec![(number.into(), ms)], whole: None, to: None };
                self.out_push(&V::Event(Rc::new(e)), None, None, code)
            }
            RateKind::AtMost { ms, time } => {
                let last = format_ident!("{}_last", name);
                let t = self.get_field(ev.clone(), time)?;
                let t = self.to_rust(&t, &Ty::I64)?;
                let ms = self.to_rust(&ms, &Ty::I64)?;
                let mut sub = Vec::new();
                sub.push(quote!(self.#last = Some(#t);));
                self.in_block(|| self.send_with(o, &near, V::List(Rc::new(vec![ev.clone()])), at, &mut sub))?;
                code.push(quote! {
                    if self.#last.is_none_or(|t| #t - t >= #ms) {
                        #(#sub)*
                    }
                });
                Ok(())
            }
            RateKind::Groups { n, field } => {
                let buf = format_ident!("{}", name);
                let len = format_ident!("{}_len", name);
                let c = self.group_const(&name, field);
                let x = self.to_rust(ev, &ty)?;
                // the group, newest first: the buffer from its end
                let group: Vec<V<'a>> = (0..n).rev().map(|k| {
                    let k = Literal::usize_unsuffixed(k);
                    V::place(quote!(self.#buf[#k]), ty.clone())
                }).collect();
                let mut sub = Vec::new();
                sub.push(quote!(self.#len = 0;));
                self.in_block(|| self.send_with(o, &near, V::List(Rc::new(group)), at, &mut sub))?;
                code.push(quote! {
                    self.#buf[self.#len] = #x;
                    self.#len += 1;
                    if self.#len == #c {
                        #(#sub)*
                    }
                });
                Ok(())
            }
        }
    }

    /// The new value of kept value `k` as `ev` arrives.
    fn update(&self, k: usize, ev: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let (form, i, ty) = {
            let kb = self.kept.borrow();
            (kb[k].form.clone(), kb[k].input, kb[k].ty.clone())
        };
        let id = self.kept_ident(k);
        let arm = Moment::Arm { input: i, ev: ev.clone() };
        let statics = self.statics_on();
        let set_static = |v: V<'a>| -> R<()> {
            if !v.known() {
                return not_built("a value worked out at run time while the app is made");
            }
            self.statics.borrow_mut().as_mut().unwrap()[k] = v;
            Ok(())
        };
        let now = |k: usize| self.statics.borrow().as_ref().unwrap()[k].clone();
        match form {
            Form::Count(only) => {
                let fit = match &only {
                    None => Fit::Yes(Vec::new()),
                    Some((p, env)) => self.fit(ev, p, env)?,
                };
                // a count read only in a sum steps the sum by its coefficient
                let folded = self.kept.borrow()[k].folded;
                let flip = self.kept.borrow()[k].flip;
                let (once, drops) = (self.kept.borrow()[k].once, self.kept.borrow()[k].drops);
                let (k, by) = match folded {
                    Some((s, c)) => (s, c),
                    None => (k, 1),
                };
                let at = self.kept_place(k);
                let drop_row = format_ident!("{}", DROP_ROW);
                let step = match by {
                    // (a count read only as whether it is odd: flipped)
                    _ if flip => quote!(#at = !#at;),
                    // (a count read only as whether it is above 0: set; a row's flag read by
                    // nothing else drops the row, `rows`)
                    _ if once && drops => quote!(#drop_row;),
                    _ if once => quote!(#at = true;),
                    1 => quote!(#at += 1;),
                    -1 => quote!(#at -= 1;),
                    c if c < 0 => {
                        let l = Literal::i128_unsuffixed(-c);
                        quote!(#at -= #l;)
                    }
                    c => {
                        let l = Literal::i128_unsuffixed(c);
                        quote!(#at += #l;)
                    }
                };
                // a count of the members a `for`'s second part gives: where it gives none, no
                // step; where a `match` chooses, the step in the arms that give the member
                let keep = only.as_ref().and_then(|(p, _)| self.count_keeps.borrow().get(&key(*p)).copied());
                let mut step = step;
                let mut fit = fit;
                if let (Some((c, named)), Fit::Yes(binds)) = (keep, &fit) {
                    let oenv = &only.as_ref().unwrap().1;
                    let mut binds = binds.clone();
                    if let Fit::Yes(b) = self.fit(ev, named, oenv)? {
                        binds.extend(b);
                    }
                    let benv = oenv.locals(binds);
                    match self.at(arm.clone(), || self.eval(&c.list, &benv))? {
                        V::List(l) if l.is_empty() => fit = Fit::No,
                        V::List(l) if l.len() == 1 => {}
                        V::Cases(cs) if !statics && cs.arms.iter().all(|(_, v)| matches!(v, V::List(l) if l.len() <= 1)) => {
                            let arms = cs.arms.iter().map(|(p, v)| (strip_binding(p), if matches!(v, V::List(l) if l.is_empty()) { Vec::new() } else { vec![step.clone()] })).collect();
                            step = match_code(&cs.scrut, arms);
                        }
                        _ => return not_built("a count of the members a second part chosen at run time gives"),
                    }
                } else if keep.is_some() && matches!(fit, Fit::Rust(..)) {
                    return not_built("a count of some kinds' members a second part gives, in an arm of every kind");
                }
                match fit {
                    Fit::No => {}
                    Fit::Yes(_) => {
                        if statics {
                            let next = match now(k) {
                                V::Bool(_) if once => V::Bool(true),
                                V::Bool(b) => V::Bool(!b),
                                V::Int(n, _) => V::Int(n + by, None),
                                _ => unreachable!(),
                            };
                            self.statics.borrow_mut().as_mut().unwrap()[k] = next;
                        } else {
                            // (a count stepped whatever happens is not what it was)
                            if by != 0 && !flip && !once && self.cond_depth.get() == 0 {
                                self.stepped.borrow_mut().insert(k);
                            }
                            code.push(step);
                        }
                    }
                    Fit::Rust(p, _) => {
                        if statics {
                            return not_built("a count chosen at run time while the app is made");
                        }
                        let s = self.scrut(ev)?;
                        let p = unbound(&strip_binding(&p));
                        code.push(quote!(if matches!(#s, #p) { #step }));
                    }
                }
                self.assigned.borrow_mut().push(k);
                return Ok(());
            }
            Form::Sum | Form::Part => return Ok(()),
            // a kept struct: worked out once, each field written where it changes (`lists`)
            Form::Newest(e, env) if self.kept.borrow()[k].parts.is_some() => {
                let v = self.at(arm.clone(), || self.eval(e, &env))?;
                if statics {
                    self.at(arm, || self.step_struct_static(k, &v))?;
                } else {
                    self.at(arm, || self.assign_struct(k, &v, code))?;
                }
            }
            Form::Any(p, env) => match self.fit(ev, p, &env)? {
                Fit::No => {}
                // a row's flag read by nothing else: the row is gone (`rows`)
                Fit::Yes(_) if self.kept.borrow()[k].drops && !statics => {
                    let m = format_ident!("{}", DROP_ROW);
                    code.push(quote!(#m;));
                }
                Fit::Yes(_) => {
                    if statics {
                        set_static(V::Bool(true))?;
                    } else {
                        let at = self.kept_place(k);
                        code.push(quote!(#at = true;));
                    }
                }
                Fit::Rust(p, _) => {
                    if statics {
                        return not_built("a test chosen at run time while the app is made");
                    }
                    let s = self.scrut(ev)?;
                    let p = strip_binding(&p);
                    let at = self.kept_place(k);
                    code.push(quote!(if matches!(#s, #p) { #at = true; }));
                }
            },
            Form::Window(n, body) => {
                let elem = match &body {
                    None => ev.clone(),
                    Some((p, b, env)) => {
                        let binds = match self.fit(ev, p, env)? {
                            Fit::Yes(b) => b,
                            _ => return not_built("a window whose members are chosen"),
                        };
                        self.at(arm, || self.eval(b, &env.locals(binds)))?
                    }
                };
                if statics {
                    let V::List(l) = now(k) else { unreachable!() };
                    let mut l: Vec<V<'a>> = (*l).clone();
                    l.insert(0, elem);
                    l.truncate(n);
                    set_static(V::List(Rc::new(l)))?;
                } else {
                    let Ty::Deque(et) = &ty else { return not_built(format!("a window of an input kept as {ty:?}")) };
                    let x = self.to_rust(&elem, et)?;
                    match self.kept.borrow()[k].len_const.clone() {
                        Some(c) => code.push(quote! {
                            if self.#id.len() == #c {
                                self.#id.pop_back();
                            }
                            self.#id.push_front(#x);
                        }),
                        // (every event: `KeptWhole`)
                        None => code.push(quote!(self.#id.push_front(#x);)),
                    }
                }
            }
            Form::Newest(e, env) => {
                if statics {
                    let v = self.at(arm, || self.eval(e, &env))?;
                    set_static(v)?;
                } else if let Some(step) = self.step_of(k, i, e, &env)? {
                    let ev_ty = self.member_ty(i)?;
                    let x = self.to_rust(ev, &ev_ty)?;
                    let _ = step;
                    code.push(quote!(self.#id = self.#id.step(#x);));
                } else {
                    let v = self.at(arm, || self.eval(e, &env))?;
                    let at = self.kept_place(k);
                    // (the value as it was: nothing written; a choice some of whose arms give
                    // it: written in the others)
                    let same = |v: &V<'a>| matches!(v, V::Rust(r) if r.ts.to_string() == at.to_string());
                    match &v {
                        _ if same(&v) => {}
                        // (a value a test of the event chooses, as it was where the test fails:
                        // written where it holds)
                        // (or a value that is no `Copy`, which the other arms would clone: a
                        // `String` kept as it is, or added to in place)
                        V::Cases(c) if c.arms.iter().any(|(_, x)| same(x)) && (!self.copy(&ty) || c.arms.iter().all(|(p, _)| matches!(p.to_string().as_str(), "true" | "false"))) => {
                            let mut arms = Vec::new();
                            for (p, x) in &c.arms {
                                let (p, body) = if same(x) {
                                    (unbound(&strip_binding(p)), Vec::new())
                                } else {
                                    let w = self.to_rust(x, &ty)?;
                                    (strip_binding(p), vec![appended(&at, x).unwrap_or_else(|| quote!(#at = #w;))])
                                };
                                arms.push((p, body));
                            }
                            let m = match_code(&c.scrut, arms);
                            if !m.is_empty() {
                                code.push(m);
                            }
                        }
                        _ => {
                            let x = self.to_rust(&v, &ty)?;
                            code.push(quote!(#at = #x;));
                        }
                    }
                }
            }
        }
        self.assigned.borrow_mut().push(k);
        Ok(())
    }

    /// The step of a kept value whose type is generated (a handler's `status`), as a `const fn` of the value
    /// one step ago and the event (one per definition, however many things it makes).
    fn step_of(&self, k: usize, i: usize, e: &'a ast::Expr, env: &Env<'a>) -> R<Option<usize>> {
        if let Some(s) = self.kept.borrow()[k].step {
            return Ok(Some(s));
        }
        let ty = self.kept.borrow()[k].ty.clone();
        if !matches!(ty, Ty::Tags(_)) {
            return Ok(None);
        }
        let ev_ty = self.member_ty(i)?;
        if !self.copy(&ev_ty) {
            return Ok(None);
        }
        let ev = V::rust(quote!(e), ev_ty.clone());
        let prev = self.step_self.replace(Some(k));
        let assigned = std::mem::take(&mut *self.assigned.borrow_mut());
        let r = self.at(Moment::Arm { input: i, ev }, || self.eval(e, env)).and_then(|v| self.to_rust(&v, &ty));
        *self.assigned.borrow_mut() = assigned;
        self.step_self.set(prev);
        let body = r?;
        let text = body.to_string();
        // a fold of its own earlier value, reading nothing else that is kept
        if !mentions(&body, "self") || text.contains("self .") {
            return Ok(None);
        }
        let mut fns = self.step_fns.borrow_mut();
        let at = match fns.iter().position(|f| f.ty == ty && f.ev_ty == ev_ty && f.body == text) {
            Some(x) => x,
            None => {
                if fns.iter().any(|f| f.ty == ty) {
                    return Ok(None);
                }
                fns.push(StepFn { ty: ty.clone(), ev_ty, body: text, tokens: body });
                fns.len() - 1
            }
        };
        drop(fns);
        self.kept.borrow_mut()[k].step = Some(at);
        Ok(Some(at))
    }

    /// What a piece sends: nothing, an event, or one chosen at run time.
    fn emit(&self, v: V<'a>, near: &Option<Rc<Obj<'a>>>, code: &mut Vec<TokenStream>) -> R<()> {
        match v {
            V::NoneV => Ok(()),
            V::Kind(k) => self.send(&EvV { kind: k, fields: Vec::new(), whole: None, to: None }, near, code),
            V::Event(e) => self.send(&e, near, code),
            V::Routed(r, to) => self.route(V::Rust(r), None, *to, near, code),
            // several events, sent in the order written
            V::List(xs) => {
                for x in xs.iter() {
                    self.emit(x.clone(), near, code)?;
                }
                Ok(())
            }
            V::Cases(c) => {
                if self.statics_on() {
                    return not_built("an event chosen at run time while the app is made");
                }
                // (each arm a block of its own: what it sends is delivered there)
                let mut arms = Vec::new();
                let r = self.in_block(|| {
                    for (p, x) in c.arms.iter() {
                        let mut sub = Vec::new();
                        self.emit(x.clone(), near, &mut sub)?;
                        arms.push((p.clone(), sub));
                    }
                    Ok(())
                });
                r?;
                code.push(match_code(&c.scrut, arms));
                Ok(())
            }
            other => not_built(format!("sending {}", other.describe())),
        }
    }

    /// Code written in a block of its own (an arm chosen at run time, a walk of the rows): an
    /// event sent there to a thing inside is delivered where it is sent.
    fn in_block<T>(&self, f: impl FnOnce() -> R<T>) -> R<T> {
        self.pending.borrow_mut().push(None);
        let r = self.on_condition(f);
        self.pending.borrow_mut().pop();
        r
    }

    /// Code written in a block run only on a condition.
    fn on_condition<T>(&self, f: impl FnOnce() -> R<T>) -> R<T> {
        self.cond_depth.set(self.cond_depth.get() + 1);
        let r = f();
        self.cond_depth.set(self.cond_depth.get() - 1);
        r
    }

    fn send(&self, e: &EvV<'a>, near: &Option<Rc<Obj<'a>>>, code: &mut Vec<TokenStream>) -> R<()> {
        let to = e.to.clone();
        let plain = EvV { kind: e.kind, fields: e.fields.clone(), whole: e.whole.clone(), to: None };
        match to {
            None => {
                let Some(n) = near else { return not_built("an event with no `to` and no thing around it") };
                // the nearest thing around the one that sent it that takes it (OPEN_QUESTIONS
                // 133: as the browser's events go to the nearest around the element)
                let i = match self.taker_around(n, e.kind)? {
                    Some(i) => i,
                    None => self.only_input(n)?,
                };
                self.deliver(i, V::Event(Rc::new(plain)), code)
            }
            Some(to) => self.route(V::Event(Rc::new(plain)), Some(e), to, near, code),
        }
    }

    /// The input of the nearest thing around `thing` (a thing whose path is the start of its
    /// path, the longest first) that takes events of the kind `k`.
    fn taker_around(&self, thing: &Rc<Obj<'a>>, k: usize) -> R<Option<usize>> {
        for len in (1..thing.path.len()).rev() {
            let around = &thing.path[..len];
            let ins: Vec<usize> = self
                .inputs
                .borrow()
                .iter()
                .enumerate()
                .filter(|(_, x)| x.owner.as_ref().is_some_and(|o| o.path == around))
                .map(|(n, _)| n)
                .collect();
            for i in ins {
                let takes = match self.member_ty(i)? {
                    Ty::Kind(x) => x == k,
                    Ty::Kinds(x) => self.kind_enums.borrow()[x].kinds.contains(&k),
                    _ => false,
                };
                if takes {
                    return Ok(Some(i));
                }
            }
        }
        Ok(None)
    }

    fn only_input(&self, thing: &Rc<Obj<'a>>) -> R<usize> {
        let ins: Vec<usize> = self.inputs.borrow().iter().enumerate().filter(|(_, x)| x.owner.as_ref().is_some_and(|o| Rc::ptr_eq(o, thing))).map(|(n, _)| n).collect();
        match ins.as_slice() {
            [i] => Ok(*i),
            [] => Err(Error::new("E-EVENTS-NOT-HANDLER", sp(), format!("an event to `{}`, which hears nothing: only an `EventHandler` hears events (or send it to a thing outside)", thing.path.join(".")))),
            _ => Err(Error::new("E-EVENTS-TWO-INPUTS", sp(), format!("`{}` has more than one input: name the list (`to: {}.…`)", thing.path.join("."), thing.path.join(".")))),
        }
    }

    /// An event sent to `to`: an input (its arm written here), outside (`out`), or an `Entity`
    /// chosen at run time.
    fn route(&self, ev: V<'a>, whole: Option<&EvV<'a>>, to: V<'a>, near: &Option<Rc<Obj<'a>>>, code: &mut Vec<TokenStream>) -> R<()> {
        let _ = near;
        match to {
            V::Input(j) => self.deliver(j, ev, code),
            V::Obj(o) => {
                // a command of a host, to one of its things: the host's sink
                if let Some(h) = self.host_of(&o) {
                    let kind = match (&ev, whole) {
                        (V::Event(e), _) => Some(e.kind),
                        (V::Kind(k), _) => Some(*k),
                        (_, Some(w)) => Some(w.kind),
                        _ => None,
                    };
                    if let Some(k) = kind.filter(|k| self.m.hosts[h].command_kinds.contains(k)) {
                        return self.host_command(h, &o.path, k, &ev, code);
                    }
                }
                let j = self.only_input(&o)?;
                self.deliver(j, ev, code)
            }
            V::Outside(_) => self.out_push(&ev, whole, None, code),
            V::Rust(r) if r.ty == Ty::Entity => {
                if self.statics_on() {
                    return not_built("an event to a thing chosen at run time while the app is made");
                }
                self.entity_used.set(true);
                let things = self.entity_things();
                let mut arms = Vec::new();
                for (name, input) in things {
                    if let Some(j) = input {
                        let mut sub = Vec::new();
                        self.in_block(|| self.deliver(j, ev.clone(), &mut sub))?;
                        let v = format_ident!("{}", camel(&name));
                        arms.push((quote!(Entity::#v), sub));
                    }
                }
                let mut sub = Vec::new();
                self.out_push(&ev, whole, Some(&r), &mut sub)?;
                arms.push((quote!(_), sub));
                let s = &r.ts;
                code.push(match_code(s, arms));
                Ok(())
            }
            other => not_built(format!("an event to {}", other.describe())),
        }
    }

    /// The host whose thing `o` is.
    fn host_of(&self, o: &Obj<'a>) -> Option<usize> {
        self.m.hosts.iter().position(|h| o.lits().any(|l| h.things.contains(&l)))
    }

    /// The `const` of a name along a path (`VOLUME`: `Step::Name("volume")`).
    fn step_const(&self, name: &str) -> Ident {
        let id = format_ident!("{}", name.to_uppercase());
        if !self.consts.borrow().iter().any(|(c, ..)| *c == id) {
            let doc = format!("`{name}`, along a path.");
            self.consts.borrow_mut().push((id.clone(), quote!(::graph_runtime::host::Step), quote!(::graph_runtime::host::Step::Name(#name)), doc));
        }
        id
    }

    /// A command to a host's thing at `path`: the host's sink, with the thing's path.
    fn host_command(&self, h: usize, path: &[String], k: usize, ev: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let e = match ev {
            V::Event(e) => e.clone(),
            V::Kind(k) => Rc::new(EvV { kind: *k, fields: Vec::new(), whole: None, to: None }),
            _ => return not_built("a command of a kind chosen at run time"),
        };
        let _ = k;
        let value = self.event_rust(&e, &Ty::Kind(e.kind))?;
        let steps: Vec<Ident> = path.iter().map(|p| self.step_const(p)).collect();
        let sink = ident(self.m.hosts[h].name);
        self.hosts_used.borrow_mut().insert(h);
        let call = quote!(#sink(&[#(#steps),*], #value););
        let call = if self.counts_caused() { quote!(#call caused += 1;) } else { call };
        if self.statics_on() {
            self.static_out.borrow_mut().push(call);
        } else {
            code.push(call);
        }
        Ok(())
    }

    /// The things the program names with an id, and the input of each that has one: the
    /// `Entity` values the program can write.
    fn entity_things(&self) -> Vec<(String, Option<usize>)> {
        let mut out: Vec<(String, Option<usize>)> = Vec::new();
        for (n, i) in self.inputs.borrow().iter().enumerate() {
            if let Some(o) = &i.owner {
                let name = o.path.join("_");
                if !out.iter().any(|(x, _)| *x == name) {
                    out.push((name, Some(n)));
                }
            }
        }
        for (o, user) in &self.m.outside {
            if *user {
                out.push((o.to_string(), None));
            }
        }
        out
    }

    /// An event to a thing outside: an `Out`, carrying where it goes when that is chosen at run
    /// time and is no field of the event.
    fn out_push(&self, ev: &V<'a>, whole: Option<&EvV<'a>>, to: Option<&Rc<RV>>, code: &mut Vec<TokenStream>) -> R<()> {
        let e = match (ev, whole) {
            (V::Event(e), _) => e.clone(),
            (V::Kind(k), _) => Rc::new(EvV { kind: *k, fields: Vec::new(), whole: None, to: None }),
            (_, Some(w)) => Rc::new(EvV { kind: w.kind, fields: w.fields.clone(), whole: w.whole.clone(), to: None }),
            _ => return not_built("an event of a kind chosen at run time sent outside"),
        };
        let carried = match to {
            None => false,
            Some(t) => {
                // a `to` read from the event's own field is not carried twice
                let own = e.whole.as_ref().is_some_and(|w| self.m.kinds[e.kind].fields.iter().any(|(f, _)| {
                    let fid = ident(f);
                    let base = &w.ts;
                    quote!(#base.#fid).to_string() == t.ts.to_string()
                })) || e.fields.iter().any(|(_, v)| matches!(v, V::Rust(r) if r.ts.to_string() == t.ts.to_string()));
                !own
            }
        };
        {
            let mut outs = self.outs.borrow_mut();
            match outs.iter_mut().find(|o| o.kind == e.kind) {
                Some(o) => o.to |= carried,
                None => outs.push(OutV { kind: e.kind, to: carried }),
            }
        }
        // every kind sent outside is a struct, the argument of its `Outputs` method
        self.structs.borrow_mut().insert(e.kind);
        let kd = &self.m.kinds[e.kind];
        let n = format_ident!("{}", kd.name);
        let method = ident(&snake(kd.name));
        let carries_to = self.outs.borrow().iter().find(|o| o.kind == e.kind).is_some_and(|o| o.to);
        let value = if kd.fields.is_empty() { quote!(#n) } else { self.event_rust(&e, &Ty::Kind(e.kind))? };
        let call = if carries_to {
            let t = match to {
                Some(t) => t.ts.clone(),
                None => return not_built("an event sent outside both to a place known and to one chosen at run time"),
            };
            quote!(out.#method(#t, #value);)
        } else {
            quote!(out.#method(#value);)
        };
        let call = if self.counts_caused() { quote!(#call caused += 1;) } else { call };
        if self.statics_on() {
            self.static_out.borrow_mut().push(call);
        } else {
            code.push(call);
        }
        Ok(())
    }

    // ------------------------------------------------------------ the arms, the looks, the start

    /// The arm of `handle` for input `i`.
    /// The arms of `handle` for input `i`: one, or for a row's input of kinds with no
    /// fields, one per kind (each kind's updates are then known when compiling).
    fn arms_of(&self, i: usize) -> R<Vec<(TokenStream, Vec<TokenStream>)>> {
        let ty = self.member_ty(i)?;
        let per_kind = |kinds: Vec<usize>| -> R<Vec<(TokenStream, Vec<TokenStream>)>> {
            let arms = kinds.into_iter().map(|k| self.arm_of(i, Some(k))).collect::<R<Vec<_>>>()?;
            Ok(self.merge_kind_arms(i, arms))
        };
        let mut kinds = None;
        if let Ty::Kinds(x) = &ty {
            let (ks, external) = {
                let ke = self.kind_enums.borrow();
                (ke[*x].kinds.clone(), ke[*x].external.is_some())
            };
            if !external {
                // a row's events: one arm per kind (what the row does with each is known there)
                if self.inputs.borrow()[i].rows.is_some() {
                    return per_kind(ks);
                }
                kinds = Some((ks, self.enum_path(*x)));
            }
        }
        let (pat, body) = match (self.arm_of(i, None), &kinds) {
            (Ok(arm), _) => arm,
            // the kinds do what one arm cannot say: one arm each
            (Err(_), Some((ks, _))) => return per_kind(ks.clone()),
            (Err(e), None) => return Err(e),
        };
        // an arm that is one `match` on the event's kind: one arm per kind (`In::Moves(
        // MovesEvent::Add(adding))`), as a Rust programmer writes it
        if let Some(split) = split_kind_match(&pat, &body) {
            return Ok(split);
        }
        Ok(vec![(pat, body)])
    }

    /// The arms of one input's kinds (`In::V(k, E::A)`, …) that start with the same statements
    /// and end with the same statements are one arm (`In::V(k, e)`): what they share around a
    /// `match` on the kind, a row found once (`let Some(row) = … else { return };`, a row an arm
    /// drops taken out in it), as a Rust programmer writes it.
    fn merge_kind_arms(&self, i: usize, arms: Vec<(TokenStream, Vec<TokenStream>)>) -> Vec<(TokenStream, Vec<TokenStream>)> {
        if arms.len() < 2 || self.cascades() {
            return arms;
        }
        // `In::V(k, K)` or `In::V(K)`
        let parts = |p: &TokenStream| -> Option<(TokenStream, Option<TokenStream>, TokenStream)> {
            let v: Vec<TokenTree> = p.clone().into_iter().collect();
            let [TokenTree::Ident(_), TokenTree::Punct(_), TokenTree::Punct(_), TokenTree::Ident(_), TokenTree::Group(g)] = v.as_slice() else { return None };
            let head: TokenStream = v[..4].iter().cloned().collect();
            match split_commas(g.stream()).as_slice() {
                [k, kind] => Some((head, Some(k.clone()), kind.clone())),
                [kind] => Some((head, None, kind.clone())),
                _ => None,
            }
        };
        let Some(ps) = arms.iter().map(|(p, _)| parts(p)).collect::<Option<Vec<_>>>() else { return arms };
        if ps.iter().any(|(h, k, _)| h.to_string() != ps[0].0.to_string() || k.is_some() != ps[0].1.is_some()) {
            return arms;
        }
        let bodies: Vec<Vec<TokenStream>> = arms.iter().map(|(_, b)| b.iter().filter(|x| !x.is_empty()).cloned().collect()).collect();
        // the statements every arm starts with
        let mut pre = 0;
        while bodies.iter().all(|b| b.len() > pre && b[pre].to_string() == bodies[0][pre].to_string()) {
            pre += 1;
        }
        // a row's arms: the rest is the row found (or dropped) and what is done with it
        let rows = self.inputs.borrow()[i].rows;
        let mut inners: Vec<Vec<TokenTree>> = Vec::new();
        let mut found = None;
        for b in &bodies {
            let rest: TokenStream = b[pre..].iter().cloned().collect();
            match rows {
                Some(r) => {
                    let map = ident(&self.rows.borrow()[r].name);
                    let v: Vec<TokenTree> = rest.clone().into_iter().collect();
                    let (Some(TokenTree::Group(g)), head) = (v.last(), v[..v.len().saturating_sub(1)].iter().cloned().collect::<TokenStream>()) else { return arms };
                    if g.delimiter() != Delimiter::Brace {
                        return arms;
                    }
                    if head.to_string() == quote!(if let Some(row) = self.#map.get_mut(&k)).to_string() {
                        found = Some(quote!(let Some(row) = self.#map.get_mut(&k) else { return };));
                        inners.push(g.stream().into_iter().collect());
                    } else if head.to_string() == quote!(if self.#map.remove(&k).is_some()).to_string() {
                        inners.push(quote!(self.#map.remove(&k);).into_iter().chain(g.stream()).collect());
                    } else {
                        return arms;
                    }
                }
                None => inners.push(rest.into_iter().collect()),
            }
        }
        if rows.is_some() && (found.is_none() || !inners.iter().any(|x| mentions(&x.iter().cloned().collect(), "row"))) {
            return arms;
        }
        // the statements every arm ends with (whole statements: after a `;` or a block)
        let mut post = 0;
        while inners.iter().all(|x| x.len() > post && x[x.len() - 1 - post].to_string() == inners[0][inners[0].len() - 1 - post].to_string()) {
            post += 1;
        }
        let ends_statement = |x: &[TokenTree], n: usize| {
            n == 0 || n == x.len() || matches!(&x[x.len() - 1 - n], TokenTree::Punct(p) if p.as_char() == ';') || matches!(&x[x.len() - 1 - n], TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)
        };
        while post > 0 && !inners.iter().all(|x| ends_statement(x, post)) {
            post -= 1;
        }
        if pre == 0 && post == 0 {
            return arms;
        }
        let tail: TokenStream = inners[0][inners[0].len() - post..].iter().cloned().collect();
        let k = ps[0].1.as_ref().map(|_| if arms.iter().any(|(p, b)| mentions(p, "k") || b.iter().any(|x| mentions(x, "k"))) { quote!(k,) } else { quote!(_,) });
        let head = &ps[0].0;
        let kinds: Vec<TokenStream> = ps
            .iter()
            .zip(&inners)
            .map(|((_, _, kind), x)| {
                let mut body: TokenStream = x[..x.len() - post].iter().cloned().collect();
                // (an arm's value that gives nothing, `self.rows.retain(…)`: a statement)
                let text = body.to_string();
                if text.ends_with(')') {
                    body = quote!(#body;);
                }
                arm_code(kind, &[body])
            })
            .collect();
        let start = &bodies[0][..pre];
        let body = vec![quote!(#(#start)* #found match e { #(#kinds)* } #tail)];
        vec![(quote!(#head(#k e)), body)]
    }

    fn arm_of(&self, i: usize, kind: Option<usize>) -> R<(TokenStream, Vec<TokenStream>)> {
        let ty = self.member_ty(i)?;
        let variant = self.inputs.borrow()[i].variant.clone();
        let mut var = self.inputs.borrow()[i].var.borrow().clone().unwrap_or_else(|| "e".into());
        // one arm of a kind: its event named as the program first names one of that kind
        if let (Ty::Kinds(_), Some(k)) = (&ty, kind) {
            if let Some(n) = self.kind_var(i, k) {
                var = n;
            }
        }
        let vid = ident(&var);
        let rows = self.inputs.borrow()[i].rows;
        let (pat, ev) = match (&ty, kind) {
            (Ty::Kinds(x), Some(k)) if self.m.kinds[k].fields.is_empty() => {
                let en = self.enum_path(*x);
                let n = format_ident!("{}", self.m.kinds[k].name);
                (quote!(#en::#n), V::Kind(k))
            }
            // one arm of a kind with fields: the event of that kind
            (Ty::Kinds(x), Some(k)) => {
                let en = self.enum_path(*x);
                let n = format_ident!("{}", self.m.kinds[k].name);
                (quote!(#en::#n(#vid)), V::ev(quote!(#vid), Ty::Kind(k)))
            }
            (Ty::Kind(k), _) if self.m.kinds[*k].fields.is_empty() => {
                let n = self.kind_path(*k);
                (quote!(In::#variant(#n)), V::Kind(*k))
            }
            _ => (quote!(In::#variant(#vid)), V::ev(quote!(#vid), ty.clone())),
        };
        let connects = self.page.borrow().as_ref().is_some_and(|p| p.connected == Some(i));
        self.arm_input.set(Some(i));
        for owned in [true, false] {
            self.owned.set(owned);
            *self.made_key.borrow_mut() = None;
            self.assigned.borrow_mut().clear();
            self.prelude.borrow_mut().clear();
            self.arm_snaps.borrow_mut().clear();
            self.stepped.borrow_mut().clear();
            *self.arm_was.borrow_mut() = None;
            self.rows_written.borrow_mut().clear();
            let mut code = Vec::new();
            let outer = self.writes.borrow_mut().replace(BTreeSet::new());
            let r = self.deliver(i, ev.clone(), &mut code);
            let written = std::mem::replace(&mut *self.writes.borrow_mut(), outer).unwrap_or_default();
            r?;
            let mut body = self.with_prelude(code);
            // a browser that connects is sent the page as it is now
            if connects {
                body.extend(self.page_connect()?);
            }
            // the values handlers watch that this arm can change, looked at after it
            let outer = self.writes.borrow_mut().replace(BTreeSet::new());
            let looked = self.watches(Some(&written));
            let mut written_all = std::mem::replace(&mut *self.writes.borrow_mut(), outer).unwrap_or_default();
            body.extend(looked?);
            // then the page's parts that the arm or the watches can change, in the page's order
            written_all.extend(written.iter().copied());
            body.extend(self.page_parts(&written_all)?);
            // (what is not `Copy` and is read as it was at the start: cloned first)
            let read: TokenStream = body.iter().cloned().collect();
            let snaps: Vec<TokenStream> = self.arm_snaps.borrow().iter().filter(|&&k| reads_local(&read, &self.kept.borrow()[k].name)).map(|&k| {
                let id = self.kept_ident(k);
                quote!(let #id = self.#id.clone();)
            }).collect();
            body.splice(0..0, snaps);
            // a kind the thing hears only when its fields pass tests (`KeyDown: { key: "Enter" }`):
            // the arm takes only those
            if let Ty::Kind(k) = &ty {
                let member = self.inputs.borrow()[i].member;
                let tests: Vec<TokenStream> = narrowing_of(member, self.m.kinds[*k].name)
                    .into_iter()
                    .map(|(f, vs)| {
                        let f = ident(&f);
                        quote!(#(#vid.#f == #vs)||*)
                    })
                    .collect();
                if !tests.is_empty() && !body.is_empty() {
                    let cond = if tests.len() == 1 { tests[0].clone() } else { quote!(#((#tests))&&*) };
                    body = vec![quote!(if #cond { #(#body)* })];
                }
            }
            let all: TokenStream = body.iter().cloned().collect();
            let ety = match (&ty, kind) {
                (Ty::Kinds(_), Some(k)) => Ty::Kind(k),
                _ => ty.clone(),
            };
            if owned && !self.copy(&ety) && !moves_once(&all, &var) {
                continue;
            }
            if body.is_empty() {
                body.push(quote!());
            }
            self.owned.set(false);
            // a row's event: to the row of its key, which may be gone (then nobody takes it);
            // where the row's flag that never goes back is set, the row is dropped
            if let Some(r) = rows {
                let map = ident(&self.rows.borrow()[r].name);
                let all: TokenStream = body.iter().cloned().collect();
                body = if self.rows_over(r).is_some() {
                    // rows made from a list's members: found by their key, in order; the list
                    // holds them, so none is dropped by its own events
                    if mentions(&all, DROP_ROW) {
                        return not_built("a row made from a list's member dropped by its own events");
                    }
                    let kf = ident(&self.row_key_field(r)?);
                    if all.is_empty() {
                        body
                    } else {
                        vec![quote!(if let Some(row) = self.#map.iter_mut().find(|row| row.#kf == k) { #(#body)* })]
                    }
                } else if mentions(&all, DROP_ROW) {
                    // (where the page shows the rows, the row leaves it too)
                    let marker = format_ident!("{}", DROP_ROW);
                    let only = all.to_string() == quote!(#marker;).to_string();
                    match self.row_removal(r)? {
                        Some(removal) => vec![quote!(if self.#map.remove(&k).is_some() { #removal })],
                        None if only => vec![quote!(self.#map.remove(&k);)],
                        // the row dropped where its flag is set, then what else the arm does
                        // (a part of the page whose nodes come and go, compared after)
                        None => {
                            let from: Vec<TokenTree> = quote!(#marker;).into_iter().collect();
                            let first = body.first().is_some_and(|b| b.to_string() == quote!(#marker;).to_string());
                            if first && !body[1..].iter().any(|b| mentions(b, "row")) {
                                let rest = &body[1..];
                                vec![quote!(if self.#map.remove(&k).is_some() { #(#rest)* })]
                            } else {
                                let removed = quote!(self.#map.remove(&k););
                                let body: Vec<TokenStream> = body.iter().map(|b| lists::replace_run(b.clone(), &from, &removed)).collect();
                                vec![quote!(if let Some(row) = self.#map.get_mut(&k) { #(#body)* })]
                            }
                        }
                    }
                } else if all.is_empty() {
                    body
                } else {
                    vec![quote!(if let Some(row) = self.#map.get_mut(&k) { #(#body)* })]
                };
            }
            let all: TokenStream = body.iter().cloned().collect();
            let inner = match (&ev, kind) {
                (V::Kind(_), Some(_)) => pat.clone(),
                (_, Some(_)) if mentions(&all, &var) => pat.clone(),
                (_, Some(_)) => strip_binding(&fill_binding_named(pat.clone(), &vid)),
                (V::Kind(k), None) => self.kind_path(*k),
                _ if mentions(&all, &var) => quote!(#vid),
                _ => quote!(_),
            };
            // (what the page's parts whose nodes come and go read, as it was: first, before a
            // row is looked up)
            if let Some(was) = self.arm_was.borrow_mut().take() {
                body.insert(0, was);
            }
            let all: TokenStream = body.iter().cloned().collect();
            let pat = match rows {
                Some(_) if mentions(&all, "k") => quote!(In::#variant(k, #inner)),
                Some(_) => quote!(In::#variant(_, #inner)),
                None => quote!(In::#variant(#inner)),
            };
            return Ok((pat, body));
        }
        unreachable!()
    }

    /// The first name the program gives an event of kind `k` in the thing that hears input `i`
    /// (`show` of `[show for show: ShowOnly in events]`, `m` of `m: Mark => …`).
    fn kind_var(&self, i: usize, k: usize) -> Option<String> {
        let owner = self.inputs.borrow()[i].owner.clone()?;
        let kind = self.m.kinds[k].name;
        let mut found = None;
        fn walk(p: &ast::Pattern, kind: &str, found: &mut Option<String>) {
            match &p.kind {
                ast::PatternKind::Within { pattern, set } => {
                    if let (ast::PatternKind::Name(n), ast::ExprKind::Name(s)) = (&pattern.kind, &set.kind) {
                        if s.name == kind && found.is_none() {
                            *found = Some(n.name.to_string());
                        }
                    }
                    walk(pattern, kind, found);
                }
                ast::PatternKind::List { items, rest } => {
                    items.iter().for_each(|x| walk(x, kind, found));
                    if let Some(r) = rest {
                        walk(r, kind, found);
                    }
                }
                ast::PatternKind::Struct { fields } => fields.iter().for_each(|f| walk(&f.pattern, kind, found)),
                _ => {}
            }
        }
        let mut look = |p: &ast::Pattern| walk(p, kind, &mut found);
        for p in owner.pieces.iter().filter(|p| !p.lib) {
            for en in p.entries {
                let ast::Entry::Statement(st) = en else { continue };
                st.right.each(&mut |x| match &x.kind {
                    ast::ExprKind::ListFor(f) | ast::ExprKind::StructFor(f) => {
                        for c in &f.clauses {
                            look(&c.pattern);
                            if let Some(m) = &c.member {
                                look(m);
                            }
                        }
                    }
                    ast::ExprKind::Match { arms, .. } => arms.iter().for_each(|a| look(&a.pattern)),
                    _ => {}
                });
            }
        }
        found
    }

    fn with_prelude(&self, code: Vec<TokenStream>) -> Vec<TokenStream> {
        let mut out = Vec::new();
        for (k, b) in self.prelude.borrow().iter() {
            let id = self.kept_ident(*k);
            out.push(quote!(let #b = self.#id;));
        }
        out.extend(code);
        out
    }

    /// The values handlers watch (`Changed: { watched: v }`), looked at once an event and all it
    /// caused are handled: each worked out now and as it was at the start of `handle` (from what
    /// is kept: nothing is stored for it), and when they differ the change goes straight into
    /// the handler, one arm per value it can now be where that is a choice of a few. At the
    /// first look (`new()`), `old` is `None`.
    ///
    /// The watches look again, as the evaluator's run does, until a look changes nothing: what
    /// the changes of one look cause may change what a watch watches (a watch's handler sends
    /// to a thing another watch reads), so the watches whose values that can change look again,
    /// in a round of their own. Every watch of a round looks before any change of it is
    /// handled.
    fn watches(&self, written: Option<&BTreeSet<usize>>) -> R<Vec<TokenStream>> {
        let Some(changed) = self.m.changed else { return Ok(Vec::new()) };
        let ws: Vec<(usize, &'a ast::Expr, Env<'a>)> =
            self.inputs.borrow().iter().enumerate().flat_map(|(i, inp)| inp.watches.iter().map(move |(x, env)| (i, *x, env.clone()))).collect();
        let mut code = Vec::new();
        self.assigned.borrow_mut().clear();
        self.prelude.borrow_mut().clear();
        let base = self.watching.borrow().len();
        let r = if self.statics_on() { self.first_looks(changed, &ws, &mut code) } else { self.looks(changed, &ws, written, &mut code) };
        self.watching.borrow_mut().truncate(base);
        r?;
        Ok(self.with_prelude(code))
    }

    /// The value watch `x` watches, now, with the kept values it reads.
    fn watched_now(&self, x: &'a ast::Expr, env: &Env<'a>) -> R<(V<'a>, BTreeSet<usize>)> {
        let outer = self.reads.borrow_mut().replace(BTreeSet::new());
        let new = self.at(Moment::Now, || self.eval(x, env));
        let read = std::mem::replace(&mut *self.reads.borrow_mut(), outer).unwrap_or_default();
        Ok((new?, read))
    }

    /// The first looks, every value known (`new()`): each watch sees its value, `old` `None`;
    /// then the watches look again, each change from what it saw last, until none changed.
    fn first_looks(&self, changed: usize, ws: &[(usize, &'a ast::Expr, Env<'a>)], code: &mut Vec<TokenStream>) -> R<()> {
        let base = self.watching.borrow().len();
        let mut seen: Vec<Option<V<'a>>> = vec![None; ws.len()];
        for _round in 0..MAX_LOOKS {
            // every watch looks before any change is handled
            let mut news = Vec::new();
            for (n, (_, x, env)) in ws.iter().enumerate() {
                self.watching.borrow_mut().truncate(base);
                self.watching.borrow_mut().push(x);
                let (new, _) = self.watched_now(x, env)?;
                let same = match &seen[n] {
                    None => false,
                    Some(old) => match static_compare(ast::Compare::Eq, old, &new) {
                        Some(b) => b,
                        None => return not_built("a value watched that is not known while the app is made"),
                    },
                };
                if !same {
                    news.push((n, new));
                }
            }
            if news.is_empty() {
                return Ok(());
            }
            for (n, new) in news {
                let (i, x, _) = &ws[n];
                self.watching.borrow_mut().truncate(base);
                self.watching.borrow_mut().push(x);
                let old = seen[n].clone().unwrap_or(V::NoneV);
                let ev = EvV { kind: changed, fields: vec![("new".into(), new.clone()), ("old".into(), old)], whole: None, to: None };
                self.deliver(*i, V::Event(Rc::new(ev)), code)?;
                seen[n] = Some(new);
            }
        }
        not_built("watches whose changes keep changing what they watch while the app is made")
    }

    /// The looks of a run (`written`: the kept values the run wrote; `None`, every watch looks):
    /// each watch whose value the run can have changed, compared with that value at the start of
    /// the run; then those whose value the changes can have changed, until a round writes
    /// nothing.
    fn looks(&self, changed: usize, ws: &[(usize, &'a ast::Expr, Env<'a>)], written: Option<&BTreeSet<usize>>, code: &mut Vec<TokenStream>) -> R<()> {
        let base = self.watching.borrow().len();
        let mut looked = vec![false; ws.len()];
        let mut changes: Option<BTreeSet<usize>> = written.cloned();
        for _round in 0..MAX_LOOKS {
            let outer = self.writes.borrow_mut().replace(BTreeSet::new());
            let r = (|| -> R<()> {
                // the watches of this round: in an arm, only those whose values it can change
                let mut round = Vec::new();
                for (n, (_, x, env)) in ws.iter().enumerate() {
                    self.watching.borrow_mut().truncate(base);
                    self.watching.borrow_mut().push(x);
                    let (new, read) = self.watched_now(x, env)?;
                    if changes.as_ref().is_some_and(|w| read.is_disjoint(w)) {
                        continue;
                    }
                    if looked[n] {
                        return not_built("a value watched that what its own change caused changes again");
                    }
                    looked[n] = true;
                    round.push((n, new, read, false));
                }
                // each looks before any change of the round is handled: a value a change
                // handled before it can change is worked out first (`let b_count_now = …;`)
                let at = code.len();
                let mut lets = 0;
                for r in 0..round.len() {
                    let (n, new, read) = (round[r].0, round[r].1.clone(), round[r].2.clone());
                    let (i, x, env) = &ws[n];
                    self.watching.borrow_mut().truncate(base);
                    self.watching.borrow_mut().push(x);
                    self.look(changed, *i, x, env, new, &read, code)?;
                    let wrote = self.writes.borrow().clone().unwrap_or_default();
                    for later in round.iter_mut().skip(r + 1) {
                        if later.3 || later.2.is_disjoint(&wrote) {
                            continue;
                        }
                        let ty = self.ty_of(&later.1)?;
                        let ts = self.to_rust(&later.1, &ty)?;
                        let name = path_name(ws[later.0].1).unwrap_or_else(|| format!("watched_{}", later.0));
                        let id = format_ident!("{}_now", name);
                        code.insert(at + lets, quote!(let #id = #ts;));
                        lets += 1;
                        later.1 = V::rust(quote!(#id), ty);
                        later.3 = true;
                    }
                }
                Ok(())
            })();
            let wrote = std::mem::replace(&mut *self.writes.borrow_mut(), outer).unwrap_or_default();
            if let Some(w) = self.writes.borrow_mut().as_mut() {
                w.extend(wrote.iter().copied());
            }
            r?;
            // (every watch looked: what is kept and sent is found, which is all a look at every
            // watch is written for)
            if wrote.is_empty() || written.is_none() {
                return Ok(());
            }
            changes = Some(wrote);
        }
        not_built("watches whose changes keep changing what they watch")
    }

    /// One watch's look in a run: its value `new` compared with what it was at the start of
    /// the run, and its change handed to its handler.
    fn look(&self, changed: usize, i: usize, x: &'a ast::Expr, env: &Env<'a>, new: V<'a>, read: &BTreeSet<usize>, code: &mut Vec<TokenStream>) -> R<()> {
        // what a change of the value does is done only when it changed
        self.on_condition(|| self.look_in(changed, i, x, env, new, read, code))
    }

    fn look_in(&self, changed: usize, i: usize, x: &'a ast::Expr, env: &Env<'a>, new: V<'a>, read: &BTreeSet<usize>, code: &mut Vec<TokenStream>) -> R<()> {
        let ty = self.ty_of(&new)?;
        let prelude_len = self.prelude.borrow().len();
        let prev = self.snapshot_mode.replace(true);
        let old = self.at(Moment::Before, || self.eval(x, &env));
        self.snapshot_mode.set(prev);
        let old = old?;
        if new.known() && old.known() {
            return Ok(());
        }
        let new_ts = self.to_rust(&new, &ty)?;
        let old_ts = self.to_rust(&old, &ty)?;
        // a count the arm stepped whatever happened changed: its change is handled with no test
        // (done as the arm's own code is, on no condition)
        if let [k] = read.iter().copied().collect::<Vec<_>>().as_slice() {
            if self.stepped.borrow().contains(k) && new_ts.to_string() == self.kept_place(*k).to_string() && !old.known() {
                let ev = EvV { kind: changed, fields: vec![("new".into(), new.clone()), ("old".into(), old.clone())], whole: None, to: None };
                let depth = self.cond_depth.replace(self.cond_depth.get() - 1);
                let from = code.len();
                let r = self.deliver(i, V::Event(Rc::new(ev)), code);
                self.cond_depth.set(depth);
                // (the value at the start of the run, unread, is not kept for it)
                let all: TokenStream = code[from..].iter().cloned().collect();
                if !mentions(&all, &old_ts.to_string()) {
                    self.prelude.borrow_mut().truncate(prelude_len);
                }
                return r;
            }
        }
        // an operand that is itself a comparison is put in parentheses
        let (new_op, old_op) = (operand_of(&new_ts), operand_of(&old_ts));
        // after the first look there was a value before: `old` is that value, of the
        // value's own type (it is `None` only at the first look, which `start` makes)
        let old_v = old.clone();
        // the change as one event, its `new` worked out at run time, where the handler can
        // take it so; else one arm per value it can be, where that is a few
        {
            let ev = EvV { kind: changed, fields: vec![("new".into(), V::rust(new_ts.clone(), ty.clone())), ("old".into(), old_v.clone())], whole: None, to: None };
            let mut sub = Vec::new();
            if self.deliver(i, V::Event(Rc::new(ev)), &mut sub).is_ok() {
                if !sub.is_empty() {
                    code.push(quote!(if #new_op != #old_op { #(#sub)* }));
                }
                return Ok(());
            }
        }
        let values: Option<Vec<(TokenStream, V<'a>)>> = match &ty {
            Ty::Bool => Some(vec![(quote!(true), V::Bool(true)), (quote!(false), V::Bool(false))]),
            Ty::Tags(set) => Some(set.iter().map(|&t| (self.tag_path(set, t), V::Tag(t))).collect()),
            _ => None,
        };
        let body = match values {
            Some(vs) => {
                let mut arms = Vec::new();
                for (pat, v) in vs {
                    // a `Bool` that changed was the other value before
                    let old_v = match (&ty, &v) {
                        (Ty::Bool, V::Bool(b)) => V::Bool(!b),
                        _ => old_v.clone(),
                    };
                    let ev = EvV { kind: changed, fields: vec![("new".into(), v), ("old".into(), old_v)], whole: None, to: None };
                    let mut sub = Vec::new();
                    self.deliver(i, V::Event(Rc::new(ev)), &mut sub)?;
                    if !sub.is_empty() {
                        arms.push((pat, sub));
                    }
                }
                if arms.is_empty() {
                    return Ok(());
                }
                // a `Bool` that matters one way: it became that
                if let (Ty::Bool, [(p, sub)]) = (&ty, arms.as_slice()) {
                    let became = if p.to_string() == "true" { quote!(#new_op && !#old_op) } else { quote!(!#new_op && #old_op) };
                    code.push(quote!(if #became { #(#sub)* }));
                    return Ok(());
                }
                if arms.len() < match &ty { Ty::Bool => 2, Ty::Tags(set) => set.len(), _ => 0 } {
                    arms.push((quote!(_), Vec::new()));
                }
                vec![match_code(&new_ts, arms)]
            }
            None => {
                let ev = EvV { kind: changed, fields: vec![("new".into(), new.clone()), ("old".into(), old_v)], whole: None, to: None };
                let mut sub = Vec::new();
                self.deliver(i, V::Event(Rc::new(ev)), &mut sub)?;
                sub
            }
        };
        if body.is_empty() {
            return Ok(());
        }
        code.push(quote!(if #new_op != #old_op { #(#body)* }));
        Ok(())
    }

    /// What each handler sends at its first look (its `event` `Init`), in the order written:
    /// sent before any watch looks, as the evaluator's first look does.
    fn init_sends(&self) -> R<()> {
        let ons: Vec<(Rc<Obj<'a>>, Option<Rc<Obj<'a>>>)> = self.ons.borrow().iter().map(|o| (o.obj.clone(), o.near.clone())).collect();
        for (o, near) in ons {
            // (a page's first look is the page whole, `page_first`; a handler with a rate takes
            // no step until its rate passes an event)
            if !self.is_handler(&o) || self.is_page(&o) || self.rate_of(&o)?.is_some() || !o.has("send") {
                continue;
            }
            let send = self.at(Moment::Init, || self.field(&o, "send"))?;
            let mut code = Vec::new();
            self.emit(send, &near, &mut code)?;
        }
        Ok(())
    }

    /// `new()`: the first look, with every value known.
    fn start(&self) -> R<()> {
        let inits: Vec<V<'a>> = self.kept.borrow().iter().map(|k| k.init.clone()).collect();
        *self.statics.borrow_mut() = Some(inits);
        self.static_out.borrow_mut().clear();
        let r = (|| -> R<()> {
            // the page's first look sends it whole; the others' first looks then change parts of it
            self.page_first(true)?;
            self.init_sends()?;
            self.watches(None)?;
            self.page_first(false)?;
            Ok(())
        })();
        let st = self.statics.borrow_mut().take().unwrap();
        r?;
        let mut kb = self.kept.borrow_mut();
        for (k, v) in kb.iter_mut().zip(st) {
            k.init = v;
        }
        Ok(())
    }

    /// After `new()`: a kept `Option` never `None` again is kept as its value, and a value of an
    /// input never empty again that reads only `Copy` and `Eq` values is not stored.
    fn settle(&self) -> R<()> {
        let n = self.kept.borrow().len();
        for k in 0..n {
            let (form, i, ty, init) = {
                let kb = self.kept.borrow();
                (kb[k].form.clone(), kb[k].input, kb[k].ty.clone(), kb[k].init.clone())
            };
            let Form::Newest(e, env) = form else { continue };
            if !self.inputs.borrow()[i].started.get() {
                continue;
            }
            let ast::ExprKind::Match { arms, .. } = &e.kind else { continue };
            let rest: Vec<&ast::Arm> = arms.iter().filter(|a| !is_empty_pattern(&a.pattern)).collect();
            // the value after any event: an arm that reads no event
            if let [arm] = rest.as_slice() {
                if matches!(arm.pattern.kind, ast::PatternKind::Any) {
                    *self.reads.borrow_mut() = Some(BTreeSet::new());
                    let v = self.at(Moment::Now, || self.eval(&arm.result, &env));
                    let read = self.reads.borrow_mut().take().unwrap_or_default();
                    if let Ok(v) = v {
                        let vt = self.ty_of(&v)?;
                        let cheap = read.iter().all(|&r| {
                            let t = self.kept.borrow()[r].ty.clone();
                            self.copy(&t) && self.eq(&t) && !self.kept.borrow()[r].derived
                        });
                        if cheap && self.copy(&vt) && self.eq(&vt) && !read.is_empty() {
                            // (a value the keep policy may choose not to store)
                            let facts = self.reader_facts(k, false, false, false, true);
                            let choice = match facts {
                                Some(f) => self.ask_kept(&[(k, f)])?.pop(),
                                None => None,
                            };
                            if choice == Some(Choice::Nothing) {
                                self.kept.borrow_mut()[k].derived = true;
                                continue;
                            }
                        }
                    }
                }
            }
            if let (Ty::Opt(inner), false) = (&ty, matches!(init, V::NoneV)) {
                let ev = V::rust(quote!(e), self.member_ty(i)?);
                let v = self.at(Moment::Arm { input: i, ev }, || self.eval(e, &env))?;
                if !matches!(self.ty_of(&v)?, Ty::Opt(_)) && !matches!(v, V::NoneV) {
                    self.kept.borrow_mut()[k].ty = (**inner).clone();
                }
            }
        }
        Ok(())
    }

    /// The rates with `quiet`, each with an arm of its own (the clock's `Tick`).
    fn quiet_rates(&self) -> Vec<usize> {
        self.rates.borrow().iter().enumerate().filter(|(_, r)| matches!(r.kind, RateKind::Quiet { .. })).map(|(n, _)| n).collect()
    }

    fn lower(&self) -> R<TokenStream> {
        let ins: Vec<usize> = (0..self.inputs.borrow().len()).filter(|&i| !self.inputs.borrow()[i].runtime).collect();
        // what the arms and the looks keep and send, found by writing them (and after the first
        // time, which counts are read only as sums)
        for pass in 0..4 {
            // (the page's functions are written again, from what is kept as it is now)
            self.page_fns.borrow_mut().clear();
            self.page_methods.borrow_mut().clear();
            self.node_fns.borrow_mut().clear();
            if pass == 1 {
                self.keep_policy()?;
                self.settled.set(true);
            }
            let n = (self.kept.borrow().len(), self.outs.borrow().len(), self.structs.borrow().len());
            for &i in &ins {
                self.arms_of(i)?;
            }
            for r in self.quiet_rates() {
                self.quiet_arm(r)?;
            }
            self.in_looks.set(true);
            let r = self.watches(None);
            self.in_looks.set(false);
            r?;
            if pass > 0 && (self.kept.borrow().len(), self.outs.borrow().len(), self.structs.borrow().len()) == n {
                break;
            }
        }
        self.page_fns.borrow_mut().clear();
        self.page_methods.borrow_mut().clear();
        self.node_fns.borrow_mut().clear();
        // (what was found after the keep policy was asked keeps what it reads as written)
        self.keep_policy_rest()?;
        self.start()?;
        self.settle()?;
        let first = self.static_out.borrow().clone();
        self.step_fns.borrow_mut().clear();
        for st in self.states.borrow_mut().iter_mut() {
            st.step = None;
        }
        // (what the arms read as it was at the start of the run, found again by writing them)
        self.snapshots.borrow_mut().clear();
        for k in self.kept.borrow_mut().iter_mut() {
            k.step = None;
        }
        let mut arms = Vec::new();
        for &i in &ins {
            arms.extend(self.arms_of(i)?);
        }
        for r in self.quiet_rates() {
            arms.push(self.quiet_arm(r)?);
        }
        // (the page's functions, with every node's `const` and function known)
        self.finish_page()?;
        self.write(arms, first)
    }

    // ------------------------------------------------------------ the items

    // ------------------------------------------------------------ the keep policy

    /// The program's postlude, made the first time a pass is asked.
    fn postlude(&self) -> R<Rc<graph_compiler::book::passes::Postlude>> {
        if let Some(p) = self.postlude.borrow().as_ref() {
            return Ok(p.clone());
        }
        let p = Rc::new(graph_compiler::book::passes::Postlude::new(self.m.program)?);
        *self.postlude.borrow_mut() = Some(p.clone());
        Ok(p)
    }

    /// The facts of reader `k` as the keep policy reads them (`ListReader`), or `None` for a
    /// value the generator made (a sum).
    fn reader_facts(&self, k: usize, summed: bool, parity: bool, started: bool, derived: bool) -> Option<String> {
        let kb = self.kept.borrow();
        let reads = match &kb[k].form {
            Form::Count(_) => "CountRead".to_string(),
            Form::Any(..) => "SearchRead".to_string(),
            Form::Window(WHOLE, _) => "WholeRead".to_string(),
            Form::Window(n, _) => format!("WindowRead: {{ newest: {n} }}"),
            Form::Newest(..) => "NewestRead".to_string(),
            Form::Sum | Form::Part => return None,
        };
        let at: Vec<String> = kb[k].at.iter().map(|p| graph_compiler::book::passes::quoted(p)).collect();
        drop(kb);
        let row_flag = self.row_flag(k);
        Some(format!(
            "{{ at: [{}], reads: {reads}, summed: {summed}, parity: {parity}, started: {started}, row_flag: {row_flag}, derived: {derived} }}",
            at.join(", ")
        ))
    }

    /// `postlude.kept`'s choice for each of `readers` (kept values, with their facts), checked
    /// against what each reads: a choice that does not keep what the reader reads, or that
    /// rests on a fact not found, is an error, never Rust that reads something else. Its
    /// warnings are kept for the host (`app_warnings`).
    fn ask_kept(&self, readers: &[(usize, String)]) -> R<Vec<Choice>> {
        if readers.is_empty() {
            return Ok(Vec::new());
        }
        let given = format!("{{ readers: [{}] }}", readers.iter().map(|(_, f)| f.as_str()).collect::<Vec<_>>().join(", "));
        let (v, ws) = self.postlude()?.ask("kept", &given)?;
        for w in ws {
            let at = graph_compiler::book::passes::span_of_path(self.m.program, &w.at).unwrap_or_else(sp);
            self.warnings.borrow_mut().push(w.error(at));
        }
        let graph_compiler::book::events::Data::List(cs) = &v else {
            return Err(Error::new("E-POSTLUDE", sp(), format!("`postlude.kept` gives `{v}`, not a list of choices")));
        };
        if cs.len() != readers.len() {
            return Err(Error::new("E-POSTLUDE", sp(), format!("`postlude.kept` gives {} choices for {} readers", cs.len(), readers.len())));
        }
        let mut out = Vec::new();
        for ((k, facts), c) in readers.iter().zip(cs) {
            let choice = match c {
                graph_compiler::book::events::Data::Id(graph_compiler::value::Value::Tag(d, None)) => match d.name.as_str() {
                    "KeptCount" => Some(Choice::Count),
                    "KeptSum" => Some(Choice::Sum),
                    "KeptParity" => Some(Choice::Parity),
                    "KeptFlag" => Some(Choice::Flag),
                    "KeptDropped" => Some(Choice::Dropped),
                    "KeptValue" => Some(Choice::Value),
                    "KeptNothing" => Some(Choice::Nothing),
                    "KeptWhole" => Some(Choice::Whole),
                    _ => None,
                },
                graph_compiler::book::events::Data::Struct(fs) => match fs.as_slice() {
                    [(f, graph_compiler::book::events::Data::Num(n))] if f == "count" => n.to_integer().try_into().ok().map(Choice::Newest),
                    _ => None,
                },
                _ => None,
            };
            let Some(choice) = choice else {
                return Err(Error::new("E-POSTLUDE", sp(), format!("`postlude.kept` gives `{c}` for `{facts}`, which is not one of `Kept`")));
            };
            // the checker: the choice keeps what the reader reads, by a fact found
            let has = |f: &str| facts.contains(&format!("{f}: true"));
            let fits = match (&self.kept.borrow()[*k].form, &choice) {
                (Form::Count(_), Choice::Count) => true,
                (Form::Count(_), Choice::Sum) => has("summed"),
                (Form::Count(_), Choice::Parity) => has("parity"),
                (Form::Count(_), Choice::Flag) => has("started"),
                (Form::Count(_), Choice::Dropped) => has("started") && has("row_flag"),
                (Form::Any(..), Choice::Flag) => true,
                (Form::Any(..), Choice::Dropped) => has("row_flag"),
                (Form::Window(WHOLE, _), Choice::Whole) => true,
                (Form::Window(n, _), Choice::Newest(m)) => *n != WHOLE && n == m,
                (Form::Newest(..), Choice::Value) => true,
                (Form::Newest(..), Choice::Nothing) => has("derived"),
                _ => false,
            };
            if !fits {
                return Err(Error::new("E-POSTLUDE", sp(), format!("`postlude.kept` chooses `{c}` for `{facts}`, which does not keep what that reader reads")));
            }
            out.push(choice);
        }
        Ok(out)
    }

    /// The keep policy, asked once what the arms and the looks read is found: the facts of each
    /// reader of an input (what it reads, and what working out the field it is read in at
    /// chosen counts shows), and what `postlude.kept` chooses to store for it, obeyed.
    fn keep_policy(&self) -> R<()> {
        let sums = self.sum_candidates()?;
        let flips = self.flip_candidates();
        let sets = self.set_candidates();
        let n = self.kept.borrow().len();
        let mut readers = Vec::new();
        for k in 0..n {
            let summed = sums.iter().any(|c| c.counts.contains(&k));
            let parity = flips.iter().any(|x| x.0 == k);
            let started = sets.iter().any(|x| x.0 == k);
            if let Some(f) = self.reader_facts(k, summed, parity, started, false) {
                readers.push((k, f));
            }
        }
        self.kept_asked.set(n);
        let choices = self.ask_kept(&readers)?;
        let chosen = |k: usize| readers.iter().position(|r| r.0 == k).map(|j| choices[j].clone());
        // a sum folds its counts only when each is chosen to be in it
        for c in &sums {
            if c.counts.iter().all(|&k| chosen(k) == Some(Choice::Sum)) {
                self.fold_sum(c);
            }
        }
        for (k, o, f, a, b) in &flips {
            if chosen(*k) == Some(Choice::Parity) {
                self.flip(*k, o, f, a, b);
            }
        }
        for (k, o, f) in &sets {
            if matches!(chosen(*k), Some(Choice::Flag | Choice::Dropped)) {
                self.set_once(*k, o, f);
            }
        }
        for (k, _) in &readers {
            if chosen(*k) == Some(Choice::Dropped) {
                self.kept.borrow_mut()[*k].drops = true;
            }
        }
        Ok(())
    }

    /// The keep policy asked about the readers found after it was first asked: each keeps
    /// what it reads as written (nothing is found of how its field reads it).
    fn keep_policy_rest(&self) -> R<()> {
        let n = self.kept.borrow().len();
        let mut readers = Vec::new();
        for k in self.kept_asked.get()..n {
            if let Some(f) = self.reader_facts(k, false, false, false, false) {
                readers.push((k, f));
            }
        }
        self.kept_asked.set(n);
        self.ask_kept(&readers).map(|_| ())
    }

    /// The fields whose value is a whole number made of counts read nowhere else, each with a
    /// coefficient, and a constant (`20 + warmer.events.len - cooler.events.len`): kept as
    /// that one number (TODO.md, "counts read only as their sum"). The coefficients are found
    /// by working the field out, as written, with the counts at chosen values.
    fn sum_candidates(&self) -> R<Vec<SumCand<'a>>> {
        let mut found = Vec::new();
        let readers = self.count_readers.borrow().iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>();
        let mut by_field: Vec<((Rc<Obj<'a>>, String), Vec<usize>)> = Vec::new();
        for (k, rs) in readers {
            if self.kept.borrow()[k].folded.is_some() || self.kept.borrow()[k].derived {
                continue;
            }
            let [(o, f)] = rs.as_slice() else { continue };
            match by_field.iter_mut().find(|((x, g), _)| Rc::ptr_eq(x, o) && g == f) {
                Some((_, ks)) => ks.push(k),
                None => by_field.push(((o.clone(), f.clone()), vec![k])),
            }
        }
        for ((o, f), mut counts) in by_field {
            counts.sort();
            // the field reads these counts and nothing else that is kept
            *self.reads.borrow_mut() = Some(BTreeSet::new());
            let v = self.at(Moment::Now, || self.field(&o, &f));
            let read = self.reads.borrow_mut().take().unwrap_or_default();
            if v.is_err() || read.iter().any(|k| !counts.contains(k)) || !matches!(v, Ok(V::Rust(ref r)) if matches!(r.ty, Ty::I64 | Ty::I32)) {
                continue;
            }
            // its value at chosen counts: a constant and one coefficient per count, the same
            // at every value tried
            let at = |values: &[i128]| -> Option<i128> {
                let mut st: Vec<V<'a>> = self.kept.borrow().iter().map(|k| k.init.clone()).collect();
                for (&k, &n) in counts.iter().zip(values) {
                    st[k] = V::Int(n, None);
                }
                *self.statics.borrow_mut() = Some(st);
                self.probing.set(true);
                let r = self.at(Moment::Now, || self.field(&o, &f));
                self.probing.set(false);
                *self.statics.borrow_mut() = None;
                match r {
                    Ok(V::Int(n, _)) => Some(n),
                    _ => None,
                }
            };
            let zeros = vec![0; counts.len()];
            let Some(start) = at(&zeros) else { continue };
            let mut coef = Vec::new();
            let mut linear = true;
            for j in 0..counts.len() {
                let mut one = zeros.clone();
                one[j] = 1;
                let mut three = zeros.clone();
                three[j] = 3;
                match (at(&one), at(&three)) {
                    (Some(a), Some(b)) if b - start == 3 * (a - start) => coef.push(a - start),
                    _ => linear = false,
                }
            }
            let ones = vec![2; counts.len()];
            if !linear || at(&ones) != Some(start + 2 * coef.iter().sum::<i128>()) {
                continue;
            }
            // (one count as it is: the count itself)
            if coef == [1] && start == 0 {
                continue;
            }
            found.push(SumCand { obj: o.clone(), field: f.clone(), counts, coef, start });
        }
        Ok(found)
    }

    /// The counts of `c` kept as one sum (the keep policy chose `KeptSum` for each).
    fn fold_sum(&self, c: &SumCand<'a>) {
        let SumCand { obj: o, field: f, counts, coef, start } = c;
        let name = match o.name() {
            n if n.is_empty() => f.clone(),
            n => format!("{n}_{f}"),
        };
        let s = self.kept.borrow().len();
        let input = self.kept.borrow()[counts[0]].input;
        self.kept.borrow_mut().push(Kept { name, at: Vec::new(), input: usize::MAX - input, form: Form::Sum, ty: Ty::I64, init: V::Int(*start, None), derived: false, len_const: None, step: None, folded: None, flip: false, drops: false, once: false, parts: None, part_of: None, fused: None });
        for (&k, &c) in counts.iter().zip(coef) {
            self.kept.borrow_mut()[k].folded = Some((s, c));
        }
        self.sums.borrow_mut().push(SumOf { obj: o.clone(), field: f.clone(), kept: s, start: V::Int(*start, None), choose: None });
    }

    /// The counts read nowhere but in one field whose value is whether the count is odd (or
    /// even): kept as that `bool`, flipped by each event (`[t for t: Toggle in events].len %
    /// 2 == 1`). Found as the sums are, by working the field out at chosen counts.
    fn flip_candidates(&self) -> Vec<(usize, Rc<Obj<'a>>, String, V<'a>, V<'a>)> {
        let mut found = Vec::new();
        let readers = self.count_readers.borrow().iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>();
        for (k, rs) in readers {
            {
                let kb = self.kept.borrow();
                if !matches!(kb[k].form, Form::Count(_)) || kb[k].folded.is_some() || kb[k].derived || kb[k].flip {
                    continue;
                }
            }
            let [(o, f)] = rs.as_slice() else { continue };
            *self.reads.borrow_mut() = Some(BTreeSet::new());
            let v = self.at(Moment::Now, || self.field(o, f));
            let read = self.reads.borrow_mut().take().unwrap_or_default();
            if read.iter().any(|&x| x != k) || !matches!(v, Ok(V::Rust(_) | V::Cases(_))) {
                continue;
            }
            let at = |n: i128| -> Option<V<'a>> {
                let mut st: Vec<V<'a>> = self.kept.borrow().iter().map(|k| k.init.clone()).collect();
                st[k] = V::Int(n, None);
                *self.statics.borrow_mut() = Some(st);
                self.probing.set(true);
                let r = self.at(Moment::Now, || self.field(o, f));
                self.probing.set(false);
                *self.statics.borrow_mut() = None;
                r.ok().filter(V::known)
            };
            // (two values, one after the other: a `Bool`, or any two known values, `"light"`
            // and `"dark"`)
            let vs: Vec<Option<V<'a>>> = (0..4).map(at).collect();
            let text = |v: &Option<V<'a>>| v.as_ref().map(|x| format!("{:?}", known_text(x)));
            let (Some(a), Some(b)) = (vs[0].clone(), vs[1].clone()) else { continue };
            if text(&vs[0]) == text(&vs[1]) || text(&vs[0]) != text(&vs[2]) || text(&vs[1]) != text(&vs[3]) {
                continue;
            }
            found.push((k, o.clone(), f.clone(), a, b));
        }
        found
    }

    /// Count `k` kept as a `bool` flipped by each event (the keep policy chose `KeptParity`).
    fn flip(&self, k: usize, o: &Rc<Obj<'a>>, f: &str, a: &V<'a>, b: &V<'a>) {
        // a `Bool` that flips is itself; two other values are chosen by a `bool` that is
        // `false` at the start (`theme`: `"light"`, then `"dark"`)
        let (start, choose) = match (a, b) {
            (V::Bool(x), V::Bool(_)) => (*x, None),
            _ => (false, Some((a.clone(), b.clone()))),
        };
        {
            let mut kb = self.kept.borrow_mut();
            kb[k].flip = true;
            kb[k].ty = Ty::Bool;
            kb[k].init = V::Bool(start);
            // named for the field it is (of the value it is a field of, where it is one of two
            // other values: `todomvc.theme`)
            if self.kept_row_of(&kb[k]).is_some() || kb[k].name.ends_with(f) {
                kb[k].name = match (&choose, o.name()) {
                    (Some(_), n) if !n.is_empty() => format!("{n}_{f}"),
                    _ => f.to_string(),
                };
            }
        }
        self.sums.borrow_mut().push(SumOf { obj: o.clone(), field: f.to_string(), kept: k, start: V::Bool(start), choose });
    }

    /// The counts read nowhere but in one field whose value is whether the count is above 0
    /// (`remove.events.len > 0`): kept as that `bool`, set by the first event, a flag that
    /// never goes back. Found as the flips are, by working the field out at chosen counts.
    fn set_candidates(&self) -> Vec<(usize, Rc<Obj<'a>>, String)> {
        let mut found = Vec::new();
        let readers = self.count_readers.borrow().iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>();
        for (k, rs) in readers {
            {
                let kb = self.kept.borrow();
                if !matches!(kb[k].form, Form::Count(_)) || kb[k].folded.is_some() || kb[k].derived || kb[k].flip || kb[k].once || kb[k].ty != Ty::I64 {
                    continue;
                }
            }
            let [(o, f)] = rs.as_slice() else { continue };
            *self.reads.borrow_mut() = Some(BTreeSet::new());
            let v = self.at(Moment::Now, || self.field(o, f));
            let read = self.reads.borrow_mut().take().unwrap_or_default();
            // (beside other flags that never go back: `events is [.., Destroy, ..] or
            // [s for s: SaveEdit in events, …].len > 0`, each false at the start)
            let others_flags = read.iter().all(|&x| x == k || matches!(self.kept.borrow()[x].form, Form::Any(..)));
            if !others_flags || !matches!(v, Ok(V::Rust(ref r)) if r.ty == Ty::Bool) {
                continue;
            }
            let at = |n: i128| -> Option<bool> {
                let mut st: Vec<V<'a>> = self.kept.borrow().iter().map(|k| k.init.clone()).collect();
                st[k] = V::Int(n, None);
                *self.statics.borrow_mut() = Some(st);
                self.probing.set(true);
                let r = self.at(Moment::Now, || self.field(o, f));
                self.probing.set(false);
                *self.statics.borrow_mut() = None;
                match r {
                    Ok(V::Bool(b)) => Some(b),
                    _ => None,
                }
            };
            let vs: Vec<Option<bool>> = (0..4).map(at).collect();
            if vs != [Some(false), Some(true), Some(true), Some(true)] {
                continue;
            }
            found.push((k, o.clone(), f.clone()));
        }
        found
    }

    /// Count `k` kept as a `bool` set by its first event (the keep policy chose `KeptFlag`).
    fn set_once(&self, k: usize, o: &Rc<Obj<'a>>, f: &str) {
        {
            let mut kb = self.kept.borrow_mut();
            kb[k].once = true;
            kb[k].ty = Ty::Bool;
            kb[k].init = V::Bool(false);
            if self.kept_row_of(&kb[k]).is_some() || kb[k].name.ends_with(f) {
                kb[k].name = f.to_string();
            }
        }
        self.sums.borrow_mut().push(SumOf { obj: o.clone(), field: f.to_string(), kept: k, start: V::Bool(false), choose: None });
    }

    /// A row's flag that never goes back (`events is [.., Delete, ..]`, a count above 0), read
    /// by nothing but the walk of the row's own fields and the tests that keep the rows it is
    /// not set on, of rows nothing reads whole: once it is set the row can no longer change
    /// anything that is read, so it is dropped (`rows`).
    fn row_flag(&self, k: usize) -> bool {
        let Some(r) = self.kept_row(k) else { return false };
        !self.read_inside.borrow().contains(&k) && !self.rows_whole.borrow().contains(&r)
    }

    fn kept_row_of(&self, k: &Kept<'a>) -> Option<usize> {
        self.inputs.borrow().get(k.input).and_then(|x| x.rows)
    }

    fn derives(&self, copy: bool, eq: bool, default: bool) -> TokenStream {
        let mut d = vec![quote!(Clone)];
        if copy {
            d.push(quote!(Copy));
        }
        d.push(quote!(Debug));
        if default {
            d.push(quote!(Default));
        }
        d.push(quote!(PartialEq));
        if eq {
            d.push(quote!(Eq));
            d.push(quote!(Hash));
        }
        quote!(#[derive(#(#d),*)])
    }

    fn write(&self, arms: Vec<(TokenStream, Vec<TokenStream>)>, first: Vec<TokenStream>) -> R<TokenStream> {
        let mut items = Vec::new();
        // what the stored values are
        let stored: Vec<usize> = (0..self.kept.borrow().len()).filter(|&k| !self.kept.borrow()[k].derived && self.kept.borrow()[k].folded.is_none() && !self.kept.borrow()[k].drops && self.kept_row(k).is_none() && self.kept.borrow()[k].parts.is_none()).collect();
        let mut fields = Vec::new();
        let mut inits = Vec::new();
        let mut all_default = true;
        let mut tag_defaults: HashMap<String, usize> = HashMap::new();
        for &k in &stored {
            let (name, ty, init, len) = {
                let kb = self.kept.borrow();
                (kb[k].name.clone(), kb[k].ty.clone(), kb[k].init.clone(), kb[k].len_const.clone())
            };
            let id = ident(&name);
            // a kept list whose members are rows' keys: the rows, in its order
            if let Some(r) = self.kept.borrow()[k].fused {
                let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
                let d = format!("`{}`, in the order of the list their keys are in.", name.replace('_', "."));
                fields.push(quote!(#[doc = #d] #id: Vec<#st>,));
                let x = self.list_rows_init(r, &init)?;
                all_default &= x.to_string() == quote!(Vec::new()).to_string();
                inits.push(quote!(#id: #x));
                continue;
            }
            let t = self.rust_ty(&ty);
            let d = format!("`{}`.", name.replace('_', "."));
            fields.push(quote!(#[doc = #d] #id: #t,));
            let x = match (&ty, &init) {
                (Ty::Deque(et), V::List(l)) => {
                    all_default = false;
                    let made = match &len {
                        Some(c) => quote!(::std::collections::VecDeque::with_capacity(#c)),
                        None => quote!(::std::collections::VecDeque::new()),
                    };
                    if l.is_empty() {
                        made
                    } else {
                        let xs = l.iter().map(|x| self.to_rust(x, et)).collect::<R<Vec<_>>>()?;
                        quote!({ let mut q = #made; #(q.push_back(#xs);)* q })
                    }
                }
                _ => {
                    let is_default = match (&init, &ty) {
                        (V::Int(0, None), _) | (V::Bool(false), _) | (V::NoneV, _) => true,
                        (V::Float(f, None), _) => *f == 0.0,
                        (V::Text(t), _) => t.is_empty(),
                        (V::Tag(t), Ty::Tags(set)) => {
                            let en = self.tag_enum(set);
                            *tag_defaults.entry(en).or_insert(*t) == *t
                        }
                        _ => false,
                    };
                    all_default &= is_default;
                    self.to_rust(&init, &ty)?
                }
            };
            inits.push(quote!(#id: #x));
        }
        // things made while running: each rows' map, and the place of the next event
        let mut rows_copy = true;
        let nrows = self.rows.borrow().len();
        for r in 0..nrows {
            // (rows made from a list's members are that list, above)
            if self.rows_over(r).is_some() {
                rows_copy = false;
                continue;
            }
            let kty = self.row_key_ty(r)?;
            let kt = self.rust_ty(&kty);
            let (name, st) = {
                let rb = self.rows.borrow();
                (rb[r].name.clone(), rb[r].ty_name.clone())
            };
            let id = ident(&name);
            let st = format_ident!("{}", st);
            let d = format!("`{}`, by key, in the order they were made.", name.replace('_', "."));
            fields.push(quote!(#[doc = #d] #id: ::std::collections::BTreeMap<#kt, #st>,));
            inits.push(quote!(#id: ::std::collections::BTreeMap::new()));
            rows_copy = false;
        }
        if self.places_used.get() {
            fields.push(quote!(#[doc = "The place the next event to arrive takes."] next_place: Place,));
            inits.push(quote!(next_place: 0));
            items.push(quote!(#[doc = "An event's place: how many events arrived before it."] pub type Place = u64;));
        }
        items.extend(self.rows_items()?);
        // the rates' state
        let mut rate_copy = true;
        let mut rate_eq = true;
        let mut buffered: BTreeSet<usize> = BTreeSet::new();
        for r in self.rates.borrow().iter() {
            let t = self.rust_ty(&r.ty);
            rate_eq &= self.eq(&r.ty);
            match &r.kind {
                RateKind::Quiet { .. } => {
                    let id = format_ident!("{}_waiting", r.name);
                    let d = format!("`{}`: the newest event, waiting for the list to be quiet.", r.name);
                    rate_copy &= self.copy(&r.ty);
                    fields.push(quote!(#[doc = #d] #id: Option<#t>,));
                    inits.push(quote!(#id: None));
                }
                RateKind::AtMost { .. } => {
                    let id = format_ident!("{}_last", r.name);
                    let d = format!("`{}`: the time of the newest event that passed.", r.name);
                    fields.push(quote!(#[doc = #d] #id: Option<i64>,));
                    inits.push(quote!(#id: None));
                }
                RateKind::Groups { n, field } => {
                    let id = format_ident!("{}", r.name);
                    let len = format_ident!("{}_len", r.name);
                    let c = self.group_const(&r.name, field);
                    let nl = Literal::usize_unsuffixed(*n);
                    let doc = format!("`{}.{field}`.", r.name);
                    items.push(quote!(#[doc = #doc] const #c: usize = #nl;));
                    let d = format!("`{}`: the group so far, oldest first, and how many it holds.", r.name);
                    rate_copy &= self.copy(&r.ty);
                    fields.push(quote!(#[doc = #d] #id: [#t; #c], #len: usize,));
                    inits.push(quote!(#id: Default::default()));
                    inits.push(quote!(#len: 0));
                    if let Ty::Kind(k) = &r.ty {
                        buffered.insert(*k);
                    }
                }
            }
        }
        // each host's trait: what the program listens to, and the routing to its things
        // (written first: the names along its paths are constants)
        let host_ids: Vec<usize> = (0..self.m.hosts.len())
            .filter(|&h| self.hosts_used.borrow().contains(&h) || self.inputs.borrow().iter().any(|i| i.owner.as_ref().is_some_and(|o| self.host_of(o) == Some(h))))
            .collect();
        let host_impls = host_ids.iter().map(|&h| self.host_impl(h, &host_ids, !first.is_empty())).collect::<R<Vec<_>>>()?;
        // the constants
        let consts = self.consts.borrow().clone();
        for (c, t, v, d) in &consts {
            items.push(quote!(#[doc = #d] const #c: #t = #v;));
        }
        // `Entity`
        if self.entity_used.get() {
            let things = self.entity_things();
            if things.is_empty() {
                items.push(quote! {
                    #[doc = "An `Entity`: a thing the host made, by the host's own number for it."]
                    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                    pub struct Entity(pub u64);
                });
            } else {
                let vs = things.iter().map(|(n, _)| format_ident!("{}", camel(n)));
                items.push(quote! {
                    #[doc = "An `Entity`: a thing the program names, or one the host made (by its own number for it)."]
                    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                    pub enum Entity { #(#vs,)* Host(u64), }
                });
            }
        }
        // the ids' `enum`s: one per name, of every id a value of it can be
        let mut merged: Vec<(Rc<BTreeSet<usize>>, String)> = Vec::new();
        for (set, name) in self.tag_enums.borrow().iter() {
            match merged.iter_mut().find(|(_, n)| n == name) {
                Some((s, _)) => *s = Rc::new(s.union(set).copied().collect()),
                None => merged.push((set.clone(), name.clone())),
            }
        }
        for (set, name) in merged.iter() {
            let n = format_ident!("{}", name);
            let def = tag_defaults.get(name).copied();
            let vs = set.iter().map(|t| {
                let v = format_ident!("{}", self.m.tags[*t]);
                if Some(*t) == def { quote!(#[default] #v) } else { quote!(#v) }
            });
            let d = self.derives(true, true, def.is_some());
            let text = format!("`{}`.", set.iter().map(|t| self.m.tags[*t]).collect::<Vec<_>>().join(" | "));
            items.push(quote!(#[doc = #text] #d pub enum #n { #(#vs,)* }));
        }
        // (the sets of texts' `enum`s go here, once every type is named)
        let texts_at = items.len();
        // the kinds' structs
        let structs: Vec<usize> = self.structs.borrow().iter().copied().collect();
        for k in structs {
            let kd = &self.m.kinds[k];
            // a host's kind is its crate's type
            if kd.rust.is_some() {
                continue;
            }
            let n = format_ident!("{}", kd.name);
            let mut fs = Vec::new();
            let mut copy = true;
            let mut eq = true;
            for (f, set) in &kd.fields {
                let t = self.set_ty(set, &Env::default(), f)?;
                copy &= self.copy(&t);
                eq &= self.eq(&t);
                let rt = self.rust_ty(&t);
                let id = ident(f);
                fs.push(quote!(pub #id: #rt,));
            }
            let text = format!("`{}`.", kd.name);
            if fs.is_empty() {
                let d = self.derives(true, true, true);
                items.push(quote!(#[doc = #text] #d pub struct #n;));
            } else {
                let d = self.derives(copy, eq, buffered.contains(&k));
                items.push(quote!(#[doc = #text] #d pub struct #n { #(#fs)* }));
            }
        }
        // the kinds' `enum`s
        for (x, en) in self.kind_enums.borrow().iter().enumerate().filter(|(_, en)| en.external.is_none() && !en.kinds.is_empty()) {
            let n = format_ident!("{}", en.name);
            let vs = en.kinds.iter().map(|&k| {
                let v = format_ident!("{}", self.m.kinds[k].name);
                // (a host's kind is the host crate's: `graph_html::FocusOut`)
                let t = self.kind_path(k);
                if self.m.kinds[k].fields.is_empty() { quote!(#v) } else { quote!(#v(#t)) }
            });
            let d = self.derives(self.copy(&Ty::Kinds(x)), self.eq(&Ty::Kinds(x)), false);
            let text = format!("`{}`: an event of one of these kinds.", en.kinds.iter().map(|&k| self.m.kinds[k].name).collect::<Vec<_>>().join(" | "));
            items.push(quote!(#[doc = #text] #d pub enum #n { #(#vs,)* }));
        }
        // the sets of lists kept in pools: the pool's type, named for the set, its length a
        // constant
        for p in self.pools.borrow().iter().filter(|p| !p.visible) {
            let n = format_ident!("{}", p.name);
            let c = format_ident!("{}_LEN", graph_compiler::book::lower::snake_case(&p.name).to_uppercase());
            let path: syn::Path = syn::parse_str(&p.path).map_err(|_| Error::new("E-UNSUPPORTED", sp(), format!("`{}` is no Rust path", p.path)))?;
            let e: syn::Type = syn::parse_str(&p.elem).map_err(|_| Error::new("E-UNSUPPORTED", sp(), format!("`{}` is no Rust type", p.elem)))?;
            let l = Literal::usize_unsuffixed(p.len);
            let doc = format!("`{}`, as the program names it.", p.name);
            let cdoc = format!("The most members `{}` holds.", p.name);
            items.push(quote! {
                #[doc = #doc]
                pub type #n = #path<#e, #c>;
                #[doc = #cdoc]
                pub const #c: usize = #l;
            });
        }
        // the rules' members kept as structs of their own: the member at `[]`, and the step
        for st in self.states.borrow().iter() {
            let n = format_ident!("{}", st.name);
            let mut fs = Vec::new();
            let mut init = Vec::new();
            let (mut copy, mut eq) = (true, true);
            for (f, t) in &st.fields {
                copy &= self.copy(t);
                eq &= self.eq(t);
                let (id, rt) = (ident(f), self.rust_ty(t));
                fs.push(quote!(#id: #rt,));
                let v = st.init.iter().find(|(g, _)| g == f).map(|(_, v)| v.clone()).unwrap_or(V::NoneV);
                let x = self.to_rust(&v, t)?;
                init.push(quote!(#id: #x));
            }
            let d = self.derives(copy, eq, false);
            let doc = format!("`{}`'s member at a list, as it is kept: what it is at the list's tail one member shorter is all its step reads.", st.rule);
            let init_doc = format!("`{}` at `[]`.", st.rule);
            let step = st.step.as_ref().map(|(param, t, body)| {
                let rt = self.rust_ty(t);
                // (a body that is one block is the `fn`'s own)
                let body = match body.clone().into_iter().collect::<Vec<_>>().as_slice() {
                    [TokenTree::Group(g)] if g.delimiter() == Delimiter::Brace => g.stream(),
                    _ => body.clone(),
                };
                let sdoc = format!("`{}` at one more member, `{param}`, from its member at the rest (`self`).", st.rule);
                quote! {
                    #[doc = #sdoc]
                    #[must_use]
                    fn step(self, #param: #rt) -> Self { #body }
                }
            });
            items.push(quote! {
                #[doc = #doc]
                #d
                struct #n { #(#fs)* }
                impl #n {
                    #[doc = #init_doc]
                    const INIT: Self = Self { #(#init),* };
                    #step
                }
            });
        }
        // the steps
        for f in self.step_fns.borrow().iter() {
            let t = self.rust_ty(&f.ty);
            let et = self.rust_ty(&f.ev_ty);
            let b = &f.tokens;
            items.push(quote! {
                impl #t {
                    #[doc = "The step: the value after `e`, from the value one step ago."]
                    const fn step(self, e: #et) -> #t { #b }
                }
            });
        }
        // `In`
        let mut in_vs = Vec::new();
        let (mut in_copy, mut in_eq) = (true, true);
        for i in self.inputs.borrow().iter().enumerate().filter(|(_, i)| !i.runtime).map(|(n, _)| n).collect::<Vec<_>>() {
            let ty = self.member_ty(i)?;
            let v = self.inputs.borrow()[i].variant.clone();
            let d = format!("Into `{}`.", self.inputs.borrow()[i].name);
            in_copy &= self.copy(&ty);
            in_eq &= self.eq(&ty);
            let t = self.rust_ty(&ty);
            match self.inputs.borrow()[i].rows {
                Some(r) => {
                    let kt = self.rust_ty(&self.row_key_ty(r)?);
                    in_vs.push(quote!(#[doc = #d] #v(#kt, #t),));
                }
                None => in_vs.push(quote!(#[doc = #d] #v(#t),)),
            }
        }
        for q in self.quiet_rates() {
            let (name, request, answer) = match &self.rates.borrow()[q] {
                RateSt { name, kind: RateKind::Quiet { request, answer, .. }, .. } => (name.clone(), *request, *answer),
                _ => continue,
            };
            let v = format_ident!("{}", camel(&name));
            let d = format!("Into `{name}`: the clock's `{}`, answering its `{}`.", self.m.kinds[answer].name, self.m.kinds[request].name);
            let t = self.answer(q);
            in_vs.push(quote!(#[doc = #d] #v(#t),));
        }
        let d = self.derives(in_copy, in_eq, false);
        items.push(quote!(#[doc = "An event handed in: one variant per input of the program."] #d pub enum In { #(#in_vs)* }));
        // `Outputs`: one method per kind sent outside; `Out`, one variant per method
        let mut out_vs = Vec::new();
        let mut methods = Vec::new();
        let mut through = Vec::new();
        let (mut out_copy, mut out_eq) = (true, true);
        for o in self.outs.borrow().iter() {
            let kd = &self.m.kinds[o.kind];
            let n = format_ident!("{}", kd.name);
            let m = ident(&snake(kd.name));
            out_copy &= self.copy(&Ty::Kind(o.kind));
            out_eq &= self.eq(&Ty::Kind(o.kind));
            let d = format!("A `{}`.", kd.name);
            if o.to {
                self.entity_used.set(true);
                out_vs.push(quote!(#n(Entity, #n),));
                methods.push(quote!(#[doc = #d] fn #m(&mut self, to: Entity, e: #n);));
                through.push(quote!(fn #m(&mut self, to: Entity, e: #n) { self(Out::#n(to, e)); }));
            } else {
                out_vs.push(quote!(#n(#n),));
                methods.push(quote!(#[doc = #d] fn #m(&mut self, e: #n);));
                through.push(quote!(fn #m(&mut self, e: #n) { self(Out::#n(e)); }));
            }
        }
        items.push(quote!(#[doc = "What the program sends to its outside things: one method per kind."] pub trait Outputs { #(#methods)* }));
        let d = self.derives(out_copy, out_eq, false);
        items.push(quote!(#[doc = "Every event sent outside, as one value."] #d pub enum Out { #(#out_vs)* }));
        items.push(quote!(impl<F: FnMut(Out)> Outputs for F { #(#through)* }));
        if methods.is_empty() {
            items.push(quote!(impl Outputs for () {}));
        }
        // `App`
        let (mut copy, mut eq) = (rate_copy && rows_copy, rate_eq);
        for &k in &stored {
            let t = self.kept.borrow()[k].ty.clone();
            copy &= self.copy(&t);
            eq &= self.eq(&t);
        }
        // a program whose events go around a cycle: how many one event handed in may cause
        if self.cascades() {
            fields.push(quote!(#[doc = "How many events one event handed in may cause before `handle` stops."] limit: usize,));
            inits.push(quote!(limit: ::graph_runtime::EVENT_LIMIT));
            all_default = false;
        }
        let d = self.derives(copy, eq, all_default);
        let app = if fields.is_empty() { quote!(pub struct App;) } else { quote!(pub struct App { #(#fields)* }) };
        items.push(quote!(#[doc = "The program running."] #d #app));
        // `new()`: the program before any event, a `const fn` where every start is a constant
        let made = if fields.is_empty() { quote!(Self) } else { quote!(Self { #(#inits),* }) };
        let constant = inits.iter().all(const_init);
        let new_fn = if constant {
            quote!(#[doc = "The program before any event."] #[must_use] pub const fn new() -> Self { #made })
        } else {
            quote!(#[doc = "The program before any event."] #[must_use] pub fn new() -> Self { #made })
        };
        // the hosts the program includes: each a command sink, before `out`
        let hosts: Vec<usize> = (0..self.m.hosts.len())
            .filter(|&h| self.hosts_used.borrow().contains(&h) || self.inputs.borrow().iter().any(|i| i.owner.as_ref().is_some_and(|o| self.host_of(o) == Some(h))))
            .collect();
        let sink_ty = |h: usize| {
            let c = syn::parse_str::<syn::Path>(&self.m.hosts[h].commands).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(()));
            quote!(&mut impl FnMut(&[::graph_runtime::host::Step], #c))
        };
        let params = |code: &TokenStream| -> Vec<TokenStream> {
            hosts
                .iter()
                .map(|&h| {
                    let n = self.m.hosts[h].name;
                    let id = if mentions(code, n) { ident(n) } else { format_ident!("_{}", n) };
                    let t = sink_ty(h);
                    quote!(#id: #t,)
                })
                .collect()
        };
        // what is sent before any event, when anything is
        let first_code: TokenStream = quote!(#(#first)*);
        let start_params = params(&first_code);
        let start_out = if mentions(&first_code, "out") { quote!(out) } else { quote!(_out) };
        let start_fn = if first.is_empty() {
            quote!()
        } else {
            quote!(#[doc = "Sends what the program sends before any event."] pub fn start(&mut self, #(#start_params)* #start_out: &mut impl Outputs) { #(#first)* })
        };
        // `handle`
        let mut snaps = Vec::new();
        if self.places_used.get() {
            snaps.push(quote!(let place = self.next_place; self.next_place += 1;));
        }
        // (a value as it was at the start of the run, where an arm reads it so)
        let read: TokenStream = arms.iter().flat_map(|(_, b)| b.iter().cloned()).collect();
        for &k in self.snapshots.borrow().iter() {
            let id = self.kept_ident(k);
            if reads_local(&read, &id.to_string()) {
                snaps.push(quote!(let #id = self.#id;));
            }
        }
        let body = if arms.len() == 1 {
            let (p, b) = &arms[0];
            if b.iter().all(|x| x.is_empty()) {
                quote!(let #p = e;)
            } else {
                quote!(let #p = e; #(#b)*)
            }
        } else {
            // arms that do the same and bind nothing are one (`In::Counter(_) | In::Panel(Press)`)
            let mut joined: Vec<(TokenStream, Vec<TokenStream>)> = Vec::new();
            for (p, b) in arms.iter() {
                let text: String = b.iter().map(|x| x.to_string()).collect();
                match joined.last_mut() {
                    Some((q, c)) if binds_nothing(p) && binds_nothing(q) && c.iter().map(|x| x.to_string()).collect::<String>() == text => *q = quote!(#q | #p),
                    _ => joined.push((p.clone(), b.clone())),
                }
            }
            let arms = joined.iter().map(|(p, b)| arm_code(p, b));
            quote!(match e { #(#arms)* })
        };
        let all_code: TokenStream = body.clone();
        let out_name = if mentions(&all_code, "out") { quote!(out) } else { quote!(_out) };
        let handle_params = params(&all_code);
        let handle_fn = if self.cascades() {
            // the run's queue: `next` when no arm adds more than one event to it, so at most
            // one waits; a `VecDeque` when one may add several
            let deque = arms.iter().any(|(_, b)| b.iter().map(|x| count_ident(x, QUEUE_PUSH)).sum::<usize>() > 1);
            let body = queue_form(body, deque);
            let handed = if in_copy { quote!(let handed = e;) } else { quote!(let handed = e.clone();) };
            let (start, take) = if deque {
                (quote!(let mut queue = ::std::collections::VecDeque::from([e]);), quote!(queue.pop_front()))
            } else {
                (quote!(let mut next = Some(e);), quote!(next.take()))
            };
            quote! {
                #[doc = "How many events one event handed in may cause before `handle` stops."]
                pub fn set_limit(&mut self, limit: usize) {
                    self.limit = limit;
                }

                #[doc = "Hands in one event and handles what it causes, in the order sent; what goes outside goes to `out`."]
                #[doc = ""]
                #[doc = "# Errors"]
                #[doc = ""]
                #[doc = "A `Cascade` when the event causes more events than the limit: a cascade that does not end."]
                pub fn handle(&mut self, e: In, #(#handle_params)* #out_name: &mut impl Outputs) -> Result<(), ::graph_runtime::Cascade> {
                    #(#snaps)*
                    #handed
                    #start
                    let mut caused: usize = 1;
                    while let Some(e) = #take {
                        if caused > self.limit {
                            return Err(::graph_runtime::Cascade { event: format!("{handed:?}"), limit: self.limit });
                        }
                        #body
                    }
                    Ok(())
                }
            }
        } else {
            quote! {
                #[doc = "Hands in one event and handles what it causes; what goes outside goes to `out`."]
                pub fn handle(&mut self, e: In, #(#handle_params)* #out_name: &mut impl Outputs) {
                    #(#snaps)*
                    #body
                }
            }
        };
        let mut methods = self.methods.borrow().clone();
        methods.extend(self.page_methods.borrow().iter().map(|(_, f)| f.clone()));
        items.extend(self.page_fns.borrow().iter().map(|(_, f)| f.clone()));
        items.push(quote! {
            impl App {
                #new_fn

                #start_fn

                #handle_fn

                #(#methods)*
            }
        });
        items.extend(host_impls);
        // the sets of texts' `enum`s: a variant per text
        let mut texts: Vec<TokenStream> = Vec::new();
        for &i in self.texts_used.borrow().iter() {
            let (name, members) = &self.m.text_sets[i];
            let n = format_ident!("{}", name);
            let vs = members.iter().map(|t| format_ident!("{}", camel(t)));
            let d = self.derives(true, true, false);
            let doc = format!("`{name}: in [{}]`.", members.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>().join(", "));
            texts.push(quote!(#[doc = #doc] #d pub enum #n { #(#vs,)* }));
        }
        items.splice(texts_at..texts_at, texts);
        Ok(quote!(#(#items)*))
    }

    /// `impl #rust<O> for App` for host `h`: `LISTEN`, and the host's method, from a thing's path
    /// and the event to the thing's `In`.
    fn host_impl(&self, h: usize, hosts: &[usize], start: bool) -> R<TokenStream> {
        if hosts.len() > 1 {
            return not_built("a program that includes two hosts");
        }
        if self.cascades() {
            return not_built("a host's program whose events go around a cycle");
        }
        let host = &self.m.hosts[h];
        let path = |p: &str| syn::parse_str::<syn::Path>(p).map(|p| quote!(#p)).unwrap_or_else(|_| quote!(()));
        let (rust, events, commands) = (path(&host.rust), path(&host.events), path(&host.commands));
        let n = ident(host.name);
        let mut listens = Vec::new();
        let mut arms = Vec::new();
        let ins: Vec<usize> = (0..self.inputs.borrow().len()).filter(|&i| !self.inputs.borrow()[i].runtime && self.inputs.borrow()[i].owner.as_ref().is_some_and(|o| self.host_of(o) == Some(h))).collect();
        for i in ins {
            let (owner, variant) = {
                let ib = self.inputs.borrow();
                (ib[i].owner.clone().unwrap(), ib[i].variant.clone())
            };
            let steps: Vec<Ident> = owner.path.iter().map(|p| self.step_const(p)).collect();
            // a thing made while running is reached through its key, after its rows' path
            let key_at = self.inputs.borrow()[i].rows.map(|r| self.rows.borrow()[r].template.path.len());
            let listen_at: Vec<TokenStream> = steps.iter().enumerate().flat_map(|(n, s)| {
                let key = (key_at == Some(n)).then(|| quote!(None));
                key.into_iter().chain(std::iter::once(quote!(Some(#s))))
            }).collect();
            let step_ty = quote!(::graph_runtime::host::Step);
            let route_at: Vec<TokenStream> = steps.iter().enumerate().flat_map(|(n, s)| {
                let key = (key_at == Some(n)).then(|| quote!(#step_ty::Key(k)));
                key.into_iter().chain(std::iter::once(quote!(#s)))
            }).collect();
            let keyed = |e: TokenStream| if key_at.is_some() { quote!(*k, #e) } else { e };
            let ty = self.member_ty(i)?;
            let kinds: Vec<usize> = match &ty {
                Ty::Kind(k) => vec![*k],
                Ty::Kinds(x) => self.kind_enums.borrow()[*x].kinds.clone(),
                _ => return not_built("a host's thing that hears this"),
            };
            // (an element that takes only the program's own kinds, `alerts: EventHandler: p: {
            // event: Init | TooHot }`, takes nothing from the host: they come from the program)
            if !kinds.iter().any(|&k| self.m.kinds[k].rust.is_some()) {
                continue;
            }
            // (one that takes the program's own kinds too, `Todos: EventHandler: Div: { events:
            // [Submit | ShowOnly; _] }`, is handed the host's here, the program's by the program)
            let member = self.inputs.borrow()[i].member;
            for &k in kinds.iter().filter(|&&k| self.m.kinds[k].rust.is_some()) {
                let kname = self.m.kinds[k].name;
                let only = narrowing_of(member, kname);
                let mut fields: Vec<String> = self.host_fields.borrow().get(&k).map(|f| f.iter().cloned().collect()).unwrap_or_default();
                // a field tested crosses too: the program's own test reads it
                for (f, _) in &only {
                    if !fields.contains(f) {
                        fields.push(f.clone());
                    }
                }
                fields.sort();
                let only = only.iter().map(|(f, vs)| quote!((#f, &[#(#vs),*])));
                listens.push(quote!(::graph_runtime::host::Listen { at: &[#(#listen_at),*], kind: #kname, only: &[#(#only),*], fields: &[#(#fields),*] }));
            }
            match &ty {
                // the thing hears every event of the host
                Ty::Kinds(x) if self.kind_enums.borrow()[*x].external.as_deref() == Some(host.events.as_str()) => {
                    let e = keyed(quote!(e));
                    arms.push(quote!(([#(#route_at),*], e) => In::#variant(#e)));
                }
                // some of the host's kinds (and perhaps the program's own), each into its variant of the
                // thing's `enum`
                Ty::Kinds(x) => {
                    let en = format_ident!("{}", self.kind_enums.borrow()[*x].name);
                    for &k in kinds.iter().filter(|&&k| self.m.kinds[k].rust.is_some()) {
                        let v = format_ident!("{}", self.m.kinds[k].name);
                        arms.push(if self.m.kinds[k].fields.is_empty() {
                            let e = keyed(quote!(#en::#v));
                            quote!(([#(#route_at),*], #events::#v) => In::#variant(#e))
                        } else {
                            let e = keyed(quote!(#en::#v(c)));
                            quote!(([#(#route_at),*], #events::#v(c)) => In::#variant(#e))
                        });
                    }
                }
                Ty::Kind(k) => {
                    let v = format_ident!("{}", self.m.kinds[*k].name);
                    arms.push(if self.m.kinds[*k].fields.is_empty() {
                        let kp = keyed(self.kind_path(*k));
                        quote!(([#(#route_at),*], #events::#v) => In::#variant(#kp))
                    } else {
                        let c = keyed(quote!(c));
                        quote!(([#(#route_at),*], #events::#v(c)) => In::#variant(#c))
                    });
                }
                _ => return not_built("a host's thing that hears some of its kinds"),
            }
        }
        // a browser that connects, into the page's `connected`
        let connected = self.page.borrow().as_ref().filter(|p| p.host == h).and_then(|p| p.connected);
        if let Some(c) = connected {
            let (name, variant) = {
                let ib = self.inputs.borrow();
                (ib[c].name.clone(), ib[c].variant.clone())
            };
            let step = self.step_const(&name);
            let kind = match self.member_ty(c)? {
                Ty::Kind(k) => self.m.kinds[k].name,
                _ => return not_built("a page's `connected` of more than one kind"),
            };
            let v = format_ident!("{}", kind);
            arms.insert(0, quote!(([#step], #events::#v(c)) => In::#variant(c)));
        }
        let step = quote!(::graph_runtime::host::Step);
        let start_fn = if start {
            quote!(fn start(&mut self, #n: &mut impl FnMut(&[#step], #commands), out: &mut O) { App::start(self, #n, out); })
        } else {
            quote!()
        };
        Ok(quote! {
            impl<O: Outputs> #rust<O> for App {
                const LISTEN: &'static [::graph_runtime::host::Listen] = &[#(#listens),*];
                #start_fn
                fn #n(&mut self, at: &[#step], event: #events, #n: &mut impl FnMut(&[#step], #commands), out: &mut O) {
                    let e = match (at, event) {
                        #(#arms,)*
                        // a thing no longer there, or an event nothing there hears
                        _ => return,
                    };
                    self.handle(e, #n, out);
                }
            }
        })
    }
}

/// Whether `ts` reads the local `name` (not `self.name`).
fn reads_local(ts: &TokenStream, name: &str) -> bool {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    for (n, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(i) if i == name => {
                let after_self = n >= 2 && matches!(&v[n - 1], TokenTree::Punct(p) if p.as_char() == '.') && matches!(&v[n - 2], TokenTree::Ident(s) if s == "self");
                if !after_self {
                    return true;
                }
            }
            TokenTree::Group(g) if reads_local(&g.stream(), name) => return true,
            _ => {}
        }
    }
    false
}

/// Whether two expressions are written the same.
fn same_expr(a: &ast::Expr, b: &ast::Expr) -> bool {
    a.to_string() == b.to_string()
}

/// The tests what a handler takes narrows the kind `kind` by (`KeyDown: { key: "Enter" |
/// "Escape" }`): each field and the texts it may be. None when the kind is also taken whole
/// (`KeyDown` in one arm), and the texts of each narrowing together when it is taken narrowed
/// in several arms (`KeyDown: { key: "Enter" }`, `KeyDown: { key: "Escape" }`) by one field.
fn narrowing_of(takes: &ast::Expr, kind: &str) -> Vec<(String, Vec<String>)> {
    let mut parts = Vec::new();
    flatten_either(takes, &mut parts);
    if parts.iter().any(|p| matches!(&p.kind, ast::ExprKind::Name(n) if n.name == kind)) {
        return Vec::new();
    }
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut narrowings = 0;
    for p in parts {
        let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &p.kind else { continue };
        if !matches!(&left.kind, ast::ExprKind::Name(n) if n.name == kind) {
            continue;
        }
        narrowings += 1;
        if narrowings > 1 {
            // (another arm's narrowing: each field's texts together, when it narrows the same
            // one field)
            let more = narrowing_of(p, kind);
            match (out.as_mut_slice(), more.as_slice()) {
                ([(f, texts)], [(g, more)]) if f == g => {
                    for t in more {
                        if !texts.contains(t) {
                            texts.push(t.clone());
                        }
                    }
                }
                _ => return Vec::new(),
            }
            continue;
        }
        let ast::ExprKind::Struct { entries } = &right.kind else { continue };
        for en in entries {
            let ast::Entry::Statement(st) = en else { continue };
            let Some(f) = st.left.as_name() else { continue };
            let mut vs = Vec::new();
            flatten_either(&st.right, &mut vs);
            let texts: Vec<String> = vs.iter().filter_map(|v| match &v.kind {
                ast::ExprKind::Text(t) => Some(t.as_str().to_string()),
                _ => None,
            }).collect();
            if texts.len() == vs.len() {
                out.push((f.name.to_string(), texts));
            }
        }
    }
    out
}

/// Whether a pattern names nothing: only `_`, paths and unit structs (`In::Panel(Press)`).
fn binds_nothing(p: &TokenStream) -> bool {
    p.clone().into_iter().all(|t| match t {
        TokenTree::Ident(i) => i.to_string().chars().next().is_some_and(char::is_uppercase),
        TokenTree::Group(g) => binds_nothing(&g.stream()),
        _ => true,
    })
}

/// `ts` as an operand of a comparison or a `!`: in parentheses when it is an operation of its
/// own (`a > b`), else as it is.
fn operand_of(ts: &TokenStream) -> TokenStream {
    let op = ts.clone().into_iter().any(|t| matches!(t, TokenTree::Punct(p) if "<>=!&|+-*/%".contains(p.as_char())));
    if op {
        quote!((#ts))
    } else {
        ts.clone()
    }
}

/// Whether a field's start, as written, can be in a `const fn`: literals, paths and struct
/// literals, and the `const` constructors of the stores (`String::new`, `BTreeMap::new`).
fn const_init(ts: &TokenStream) -> bool {
    const CONST_NEW: &[&str] = &["String", "BTreeMap", "Vec", "VecDeque"];
    let tt: Vec<TokenTree> = ts.clone().into_iter().collect();
    for (i, t) in tt.iter().enumerate() {
        match t {
            TokenTree::Group(g) => {
                if !const_init(&g.stream()) {
                    return false;
                }
                // a call: only a store's `new`
                if g.delimiter() == Delimiter::Parenthesis && i > 0 {
                    if let TokenTree::Ident(f) = &tt[i - 1] {
                        let is_new = f == "new" && i >= 4 && matches!(&tt[i - 4], TokenTree::Ident(s) if CONST_NEW.iter().any(|c| s == c));
                        let is_variant = f.to_string().chars().next().is_some_and(char::is_uppercase);
                        if !is_new && !is_variant {
                            return false;
                        }
                    }
                }
            }
            TokenTree::Punct(p) if p.as_char() == '!' => return false,
            TokenTree::Punct(p) if p.as_char() == '.' && !matches!(tt.get(i + 1), Some(TokenTree::Literal(_))) => {
                // a method call or a field read
                if matches!(tt.get(i + 1), Some(TokenTree::Ident(_))) {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// A `match` arm of `handle`: one statement written alone.
fn arm_code(p: &TokenStream, body: &[TokenStream]) -> TokenStream {
    let body: Vec<&TokenStream> = body.iter().filter(|b| !b.is_empty()).collect();
    match body.as_slice() {
        [] => quote!(#p => {}),
        [one] => {
            let s = one.to_string();
            let t: Vec<TokenTree> = (*one).clone().into_iter().collect();
            // `self.x += 1;` is `self.x += 1,` (but a method of a field, `self.rows.insert(…)`,
            // may give a value, which an arm does not)
            // (a `Vec`'s steps in place give nothing: `self.items.retain(…)` is an arm's value)
            let gives_nothing = matches!(&t[..], [TokenTree::Ident(s), TokenTree::Punct(d1), TokenTree::Ident(_), TokenTree::Punct(d2), TokenTree::Ident(m), TokenTree::Group(g), TokenTree::Punct(_)] if s == "self" && d1.as_char() == '.' && d2.as_char() == '.' && g.delimiter() == Delimiter::Parenthesis && matches!(m.to_string().as_str(), "push" | "push_front" | "push_back" | "retain" | "swap" | "clear"));
            let of_a_field = !gives_nothing && t.len() > 5 && matches!((&t[0], &t[1], &t[2], &t[3], &t[4]), (TokenTree::Ident(s), TokenTree::Punct(d1), TokenTree::Ident(_), TokenTree::Punct(d2), TokenTree::Ident(_)) if s == "self" && d1.as_char() == '.' && d2.as_char() == '.');
            if s.ends_with(';') && !of_a_field && !s.starts_with("if ") && !s.starts_with("let ") && !s.starts_with("match ") && t.iter().filter(|x| matches!(x, TokenTree::Punct(p) if p.as_char() == ';')).count() == 1 {
                let inner: TokenStream = t[..t.len() - 1].iter().cloned().collect();
                quote!(#p => #inner,)
            } else {
                quote!(#p => { #one })
            }
        }
        many => quote!(#p => { #(#many)* }),
    }
}

/// The arm `In::V(e) => match e { K::A(a) => …, K::B(b) => … }` as one arm per arm of the
/// `match` (`In::V(K::A(a)) => …`), when the arm's body is only that `match` on its event.
fn split_kind_match(pat: &TokenStream, body: &[TokenStream]) -> Option<Vec<(TokenStream, Vec<TokenStream>)>> {
    let p: Vec<TokenTree> = pat.clone().into_iter().collect();
    // `In::V(var)`
    let [TokenTree::Ident(_), TokenTree::Punct(_), TokenTree::Punct(_), TokenTree::Ident(_), TokenTree::Group(g)] = p.as_slice() else { return None };
    let inner: Vec<TokenTree> = g.stream().into_iter().collect();
    let [TokenTree::Ident(var)] = inner.as_slice() else { return None };
    let body: Vec<&TokenStream> = body.iter().filter(|b| !b.is_empty()).collect();
    let [one] = body.as_slice() else { return None };
    let syn::Expr::Match(m) = syn::parse2::<syn::Expr>((*one).clone()).ok()? else { return None };
    // (on the event, or lent: then no arm may read what its pattern binds as a reference)
    let (scrut, lent) = match &*m.expr {
        syn::Expr::Reference(r) => (&*r.expr, true),
        e => (e, false),
    };
    let syn::Expr::Path(scrut) = scrut else { return None };
    if !scrut.path.is_ident(var) || m.arms.iter().any(|a| a.guard.is_some()) {
        return None;
    }
    if lent {
        for a in &m.arms {
            let pat = &a.pat;
            let names: Vec<String> = quote!(#pat).into_iter().filter_map(|t| match t {
                TokenTree::Group(g) => Some(g.stream().to_string()),
                _ => None,
            }).collect();
            let body = &a.body;
            let b: Vec<TokenTree> = quote!(#body).into_iter().collect();
            fn derefs(ts: &[TokenTree], names: &[String]) -> bool {
                ts.windows(2).any(|w| matches!(w, [TokenTree::Punct(p), TokenTree::Ident(i)] if p.as_char() == '*' && names.contains(&i.to_string())))
                    || ts.iter().any(|t| matches!(t, TokenTree::Group(g) if derefs(&g.stream().into_iter().collect::<Vec<_>>(), names)))
            }
            if derefs(&b, &names) {
                return None;
            }
        }
    }
    let head: TokenStream = p[..4].iter().cloned().collect();
    let mut out = Vec::new();
    for a in &m.arms {
        let ap = &a.pat;
        let code = match &*a.body {
            syn::Expr::Block(b) if b.label.is_none() && b.attrs.is_empty() => {
                let stmts = &b.block.stmts;
                quote!(#(#stmts)*)
            }
            e => quote!(#e;),
        };
        out.push((quote!(#head(#ap)), vec![code]));
    }
    Some(out)
}

/// What a `match` written to send does: one arm that does something is an `if let`.
fn match_code(scrut: &TokenStream, arms: Vec<(TokenStream, Vec<TokenStream>)>) -> TokenStream {
    let doing: Vec<&(TokenStream, Vec<TokenStream>)> = arms.iter().filter(|(_, b)| !b.is_empty()).collect();
    if doing.is_empty() {
        return quote!();
    }
    if doing.len() == 1 && arms.len() >= 1 {
        let (p, b) = doing[0];
        let pos = arms.iter().position(|(q, _)| q.to_string() == p.to_string()).unwrap();
        // the arms before it do nothing: it is taken when it fits
        if arms[..pos].iter().all(|(_, b)| b.is_empty()) {
            if p.to_string() == "_" {
                if pos == 0 {
                    return quote!(#(#b)*);
                }
                let before: Vec<TokenStream> = arms[..pos].iter().map(|(q, _)| q.clone()).collect();
                // (not the empty text: a text that is not empty)
                if let [one] = before.as_slice() {
                    if one.to_string() == "\"\"" {
                        return quote!(if !#scrut.is_empty() { #(#b)* });
                    }
                }
                return quote!(if !matches!(#scrut, #(#before)|*) { #(#b)* });
            }
            if let Some(c) = bool_condition(scrut, p) {
                return if_code(c, b);
            }
            return quote!(if let #p = #scrut { #(#b)* });
        }
    }
    let arms = arms.iter().map(|(p, b)| arm_code(p, b));
    quote!(match #scrut { #(#arms)* })
}

/// `(false, true)` on `(a, b)`: `!a && b`; `true` on `a`: `a`.
fn bool_condition(scrut: &TokenStream, p: &TokenStream) -> Option<TokenStream> {
    let lit = |t: &TokenTree| match t {
        TokenTree::Ident(i) if i == "true" => Some(true),
        TokenTree::Ident(i) if i == "false" => Some(false),
        _ => None,
    };
    let one = |s: TokenStream, b: bool| {
        if b {
            s
        } else if s.clone().into_iter().count() == 1 || is_path(&s) {
            quote!(!#s)
        } else if let Some(ne) = not_equal(&s) {
            ne
        } else {
            quote!(!(#s))
        }
    };
    let pt: Vec<TokenTree> = p.clone().into_iter().collect();
    if let [t] = pt.as_slice() {
        if let Some(b) = lit(t) {
            return Some(one(scrut.clone(), b));
        }
        if let (TokenTree::Group(pg), Some(TokenTree::Group(sg))) = (t, scrut.clone().into_iter().next()) {
            if pg.delimiter() == Delimiter::Parenthesis && sg.delimiter() == Delimiter::Parenthesis && scrut.clone().into_iter().count() == 1 {
                let bits: Vec<Option<bool>> = split_commas(pg.stream()).iter().map(|x| {
                    let v: Vec<TokenTree> = x.clone().into_iter().collect();
                    if v.len() == 1 { lit(&v[0]) } else { None }
                }).collect();
                let parts = split_commas(sg.stream());
                if bits.iter().all(Option::is_some) && bits.len() == parts.len() {
                    let cs: Vec<TokenStream> = parts.into_iter().zip(bits).map(|(s, b)| one(s, b.unwrap())).collect();
                    return Some(quote!(#(#cs)&&*));
                }
            }
        }
    }
    None
}

/// Whether `ts` is a path of fields (`row.done`, `self.x.y`): `!` applies to it whole.
fn is_path(ts: &TokenStream) -> bool {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    !v.is_empty() && v.iter().enumerate().all(|(n, t)| match t {
        TokenTree::Ident(_) => n % 2 == 0,
        TokenTree::Punct(p) => n % 2 == 1 && p.as_char() == '.',
        _ => false,
    })
}

/// `if c { … }` whose body is one `if` with no `else`: one `if` of both conditions, `if c &&
/// d { … }` (an `if let P = s` inside is `matches!(s, P)`), as a Rust programmer writes it.
fn if_code(c: TokenStream, body: &[TokenStream]) -> TokenStream {
    let whole: Vec<TokenTree> = body.iter().flat_map(|t| t.clone()).collect();
    let inner = match whole.as_slice() {
        [TokenTree::Ident(i), cond @ .., TokenTree::Group(g)] if i == "if" && g.delimiter() == Delimiter::Brace && !cond.is_empty() => {
            let cond: Vec<TokenTree> = cond.to_vec();
            // (a condition holding a brace is not one we split: an `else`, a block)
            if cond.iter().any(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace) || matches!(t, TokenTree::Ident(e) if e == "else")) {
                None
            } else {
                let d = match cond.as_slice() {
                    [TokenTree::Ident(l), rest @ ..] if l == "let" => {
                        let eq = rest.iter().position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == '=' && p.spacing() == proc_macro2::Spacing::Alone));
                        eq.map(|k| {
                            let (pat, scrut): (TokenStream, TokenStream) = (rest[..k].iter().cloned().collect(), rest[k + 1..].iter().cloned().collect());
                            quote!(matches!(#scrut, #pat))
                        })
                    }
                    _ => Some(cond.iter().cloned().collect()),
                };
                d.map(|d| (d, g.stream()))
            }
        }
        _ => None,
    };
    let Some((d, inner)) = inner else { return quote!(if #c { #(#body)* }) };
    let side = |x: TokenStream| if top_level_or(&x) { quote!((#x)) } else { x };
    let (c, d) = (side(c), side(d));
    quote!(if #c && #d { #inner })
}

/// Whether `||` is written in `ts` outside brackets.
fn top_level_or(ts: &TokenStream) -> bool {
    let v: Vec<TokenTree> = ts.clone().into_iter().collect();
    v.windows(2).any(|w| matches!(w, [TokenTree::Punct(a), TokenTree::Punct(b)] if a.as_char() == '|' && b.as_char() == '|'))
}

/// `a == b` (one comparison, nothing else outside brackets) as `a != b`.
fn not_equal(s: &TokenStream) -> Option<TokenStream> {
    let v: Vec<TokenTree> = s.clone().into_iter().collect();
    let op = |t: &TokenTree| matches!(t, TokenTree::Punct(p) if matches!(p.as_char(), '=' | '!' | '<' | '>' | '&' | '|'));
    let at: Vec<usize> = (0..v.len().saturating_sub(1))
        .filter(|&k| matches!((&v[k], &v[k + 1]), (TokenTree::Punct(a), TokenTree::Punct(b)) if a.as_char() == '=' && a.spacing() == proc_macro2::Spacing::Joint && b.as_char() == '='))
        .collect();
    let [k] = at.as_slice() else { return None };
    let k = *k;
    // no other operator of these outside brackets (`&&`, `<`, a second comparison)
    if v.iter().enumerate().any(|(n, t)| n != k && n != k + 1 && op(t)) || k == 0 || k + 2 >= v.len() {
        return None;
    }
    let (a, b): (TokenStream, TokenStream) = (v[..k].iter().cloned().collect(), v[k + 2..].iter().cloned().collect());
    Some(quote!(#a != #b))
}

/// The run's queue in its form: each `__graph_queue(x)` the generator wrote is `next =
/// Some(x)`, or `queue.push_back(x)` for a `VecDeque`.
fn queue_form(ts: TokenStream, deque: bool) -> TokenStream {
    let mut out = Vec::new();
    let mut it = ts.into_iter().peekable();
    while let Some(t) = it.next() {
        match t {
            TokenTree::Ident(i) if i == QUEUE_PUSH => {
                if let Some(TokenTree::Group(g)) = it.next() {
                    let inner = queue_form(g.stream(), deque);
                    out.extend(if deque { quote!(queue.push_back(#inner)) } else { quote!(next = Some(#inner)) });
                }
            }
            TokenTree::Group(g) => {
                let mut n = Group::new(g.delimiter(), queue_form(g.stream(), deque));
                n.set_span(g.span());
                out.push(TokenTree::Group(n));
            }
            o => out.push(o),
        }
    }
    out.into_iter().collect()
}

fn split_commas(ts: TokenStream) -> Vec<TokenStream> {
    let mut out = vec![TokenStream::new()];
    for t in ts {
        match &t {
            TokenTree::Punct(p) if p.as_char() == ',' => out.push(TokenStream::new()),
            _ => out.last_mut().unwrap().extend([t]),
        }
    }
    out.retain(|x| !x.is_empty());
    out
}

/// Whether the identifier `name` is written in `ts`.
fn mentions(ts: &TokenStream, name: &str) -> bool {
    ts.clone().into_iter().any(|t| match t {
        TokenTree::Ident(i) => i == name,
        TokenTree::Group(g) => mentions(&g.stream(), name),
        _ => false,
    })
}

/// Whether every use of `var` in `ts` is a path of fields (`var.a.b`), none of them the same
/// as another or a part of it.
fn disjoint_paths(ts: &TokenStream, var: &str) -> bool {
    fn paths(ts: &TokenStream, var: &str, out: &mut Vec<Vec<String>>, ok: &mut bool) {
        let v: Vec<TokenTree> = ts.clone().into_iter().collect();
        let mut n = 0;
        while n < v.len() {
            match &v[n] {
                TokenTree::Ident(i) if i == var && !(n > 0 && matches!(&v[n - 1], TokenTree::Punct(p) if p.as_char() == '.')) => {
                    let mut path = Vec::new();
                    let mut m = n + 1;
                    while let (Some(TokenTree::Punct(p)), Some(TokenTree::Ident(f))) = (v.get(m), v.get(m + 1)) {
                        if p.as_char() != '.' {
                            break;
                        }
                        path.push(f.to_string());
                        m += 2;
                    }
                    if path.is_empty() {
                        *ok = false;
                    }
                    out.push(path);
                    n = m;
                    continue;
                }
                TokenTree::Group(g) => paths(&g.stream(), var, out, ok),
                _ => {}
            }
            n += 1;
        }
    }
    let (mut all, mut ok) = (Vec::new(), true);
    paths(ts, var, &mut all, &mut ok);
    ok && all.iter().enumerate().all(|(i, a)| all.iter().skip(i + 1).all(|b| !a.starts_with(b) && !b.starts_with(a)))
}

fn count_ident(ts: &TokenStream, name: &str) -> usize {
    ts.clone().into_iter().map(|t| match t {
        TokenTree::Ident(i) => usize::from(i == name),
        TokenTree::Group(g) => count_ident(&g.stream(), name),
        _ => 0,
    }).sum()
}

/// Whether the event `var` (and each name a pattern binds in what it holds) is read once, so it
/// can be moved rather than cloned.
fn moves_once(ts: &TokenStream, var: &str) -> bool {
    // read more than once: only as fields none of which holds another (`k.key == "Enter"`,
    // then `k.target.value` moved in), which Rust lets go apart
    if count_ident(ts, var) > 1 && !disjoint_paths(ts, var) {
        return false;
    }
    // a name bound by a variant's pattern (`Event::Load(l)`) read more than once
    let mut ok = true;
    fn walk(ts: &TokenStream, ok: &mut bool, all: &TokenStream) {
        let v: Vec<TokenTree> = ts.clone().into_iter().collect();
        for (n, t) in v.iter().enumerate() {
            if let TokenTree::Group(g) = t {
                if g.delimiter() == Delimiter::Parenthesis && n > 0 && matches!(&v[n - 1], TokenTree::Ident(_)) {
                    let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                    if let [TokenTree::Ident(b)] = inner.as_slice() {
                        if count_ident(all, &b.to_string()) > 2 {
                            *ok = false;
                        }
                    }
                }
                walk(&g.stream(), ok, all);
            }
        }
    }
    walk(ts, &mut ok, ts);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` with each whole word `from` written `to` (a word: letters, digits and `_`).
    fn renamed(text: &str, names: &[(&str, &str)]) -> String {
        let mut out = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            out.push_str(names.iter().find(|(f, _)| *f == word.as_str()).map_or(word.as_str(), |(_, t)| t));
            word.clear();
        };
        for c in text.chars() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    }

    fn app_text(program: &str, events_graph: &str) -> String {
        let lib = graph_compiler::book::library::LIBRARY_SOURCE;
        let real = include_str!("../../graph-compiler/src/book/events.graph");
        let at = lib.find(real).expect("the library holds events.graph");
        let lib = format!("{}{}{}", &lib[..at], events_graph, &lib[at + real.len()..]);
        let lib = ast::parse_program_str(&lib).expect("the library reads");
        let program = ast::parse_program_str(program).expect("the program reads");
        match app_with(&program, &lib) {
            Ok(Some(t)) => t.to_string(),
            Ok(None) => panic!("no App"),
            Err(e) => panic!("{}", e.message),
        }
    }

    /// The generator reads the library's kinds, rates and fields by what they are, not by
    /// their spelling (CLAUDE.md): with `events.graph`'s rates, their definitions, the kinds
    /// the clock is asked with and answers with, the fields they read and the clock itself
    /// spelt otherwise (and the program written with the new spellings), the `App` of the
    /// rates' target is the same, spelt otherwise.
    #[test]
    fn a_library_spelt_otherwise_gives_the_same_app() {
        let program = include_str!("../../graph/tests/programs/events/search.graph");
        let real = include_str!("../../graph-compiler/src/book/events.graph");
        let names = [
            ("TickRequest", "ClockAsk"),
            ("Tick", "ClockBeat"),
            ("clock", "ticker"),
            ("quiet", "hush"),
            ("at_most", "spaced_by"),
            ("in_groups_of", "bunch_of"),
            ("Debounced", "Hushed"),
            ("Throttled", "Spaced"),
            ("Batched", "Bunched"),
            ("settled", "calmed"),
            ("passed", "let_through"),
            ("groups", "bunches"),
            ("wake", "rouse"),
            ("time_ms", "stamp_ms"),
            ("ms", "millis"),
        ];
        let before = app_text(program, real);
        let after = app_text(&renamed(program, &names), &renamed(real, &names));
        assert_ne!(before, after, "the new spellings show in the Rust");
        // the Rust's own names, spelt back
        let back = [
            ("ClockAsk", "TickRequest"),
            ("clock_ask", "tick_request"),
            ("ClockBeat", "Tick"),
            ("ticker", "clock"),
            ("hush", "quiet"),
            ("HUSH", "QUIET"),
            ("spaced_by", "at_most"),
            ("SPACED_BY", "AT_MOST"),
            ("bunch_of", "in_groups_of"),
            ("BUNCH_OF", "IN_GROUPS_OF"),
            ("stamp_ms", "time_ms"),
            ("millis", "ms"),
        ];
        assert_eq!(renamed(&after, &back), before);
    }

    /// The library's sets of values found from their statements hold every set the generator
    /// once listed by name, and no kind of event or thing the runtime acts on.
    #[test]
    fn the_library_sets_are_found_from_their_statements() {
        let lib = ast::parse_program_str(graph_compiler::book::library::LIBRARY_SOURCE).unwrap();
        let mut order = Vec::new();
        statements(&lib.items, &mut order);
        let sets = library_sets(&order);
        for n in ["Str", "Int", "Int8", "Int16", "Int32", "Int64", "UInt8", "UInt16", "UInt32", "UInt64", "Float32", "Float64", "F64", "F32", "Number", "Bool", "List", "Rational", "Event", "Entity", "Id", "Address"] {
            assert!(sets.contains(n), "{n}");
        }
        for n in ["EventHandler", "Debounced", "Throttled", "Batched", "Host", "Changed", "Tick", "TickRequest", "newest_before", "clock", "None"] {
            assert!(!sets.contains(n), "{n}");
        }
    }
}

/// Whether `e` is an `f"…"` as the parser writes it: `Template: { template, values }`.
fn is_fstring(e: &ast::Expr) -> bool {
    matches!(&e.kind, ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. }
        if matches!(&left.kind, ast::ExprKind::Name(n) if n.name == "Template")
            && matches!(right.kind, ast::ExprKind::Struct { .. }))
}
