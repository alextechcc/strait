//! A value laid out for people to read: what the notebook's hover card shows
//! (`BookProgram::inspect`), and the layout `{:#?}` writes (`BookProgram::pretty`).
//!
//! The value is printed in full: nothing is cut inside a value. What limits the size is how
//! many whole depths are printed; a depth not printed is a fold that says its size. A list
//! stops only past `members` members, saying how many are left.
//!
//! Inside each struct the given fields come first, then the computed ones, each group in the
//! order a `for` walks (names that are numbers first, then alphabetical). A field is
//! *given* when its statements give it a set or a value rather than computing it from the
//! other fields (`field_is_given`); a given field whose value is a set is an *input*. Who
//! wrote a field is the piece of the struct whose statement gives it: the program's, or a
//! library file's (the card groups those as "from the library").
//!
//! The layout: the value asked for breaks one field per line; anything nested stays on one
//! line when it fits the width, and otherwise breaks the same way; a list of plain values
//! (numbers, texts, Bools, tags) fills each line, the position of the first on each line
//! beside it.

use super::eval::{Ev, R};
use super::left::{file_of, InFile};
use super::show::{fmt_rat, fmt_value, sorted_fields};
use super::val::*;
use super::BookProgram;
use crate::cx::Term;
use crate::facts::V3;
use crate::value::Value;
use crate::Error;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The fields that back the language's notation, each with the symbol that reads it.
pub const SYMBOLS: [(&str, &str); 10] = [
    ("add", "+"),
    ("sub", "−"),
    ("mul", "*"),
    ("div", "/"),
    ("rem", "%"),
    ("neg", "−x"),
    ("eq", "=="),
    ("cmp", "<"),
    ("repr", "{:?}"),
    ("display", "{}"),
];

/// What is asked of a value.
#[derive(Clone, Debug)]
pub struct Ask {
    /// 1 given · 2 + computed · 3 + library · 4 all.
    pub level: u8,
    /// How many depths are printed; `None`: the deepest whole depth within `lines`.
    pub depth: Option<usize>,
    /// The folds opened one at a time, by path (`volts.unit`).
    pub open: Vec<String>,
    /// The lines the layout should fit in (for `depth: None`), and its width in characters.
    pub lines: usize,
    pub width: usize,
    /// The most members of a list printed.
    pub members: usize,
}

impl Default for Ask {
    fn default() -> Self {
        Ask { level: 2, depth: None, open: vec![], lines: 40, width: 60, members: 1000 }
    }
}

/// Where a statement is written: a file (`""` for the program's own, else
/// `graphlang.graph`, `events.graph`, an included file's name), its line in that file, and the
/// definition it is in (`Room`, `Cons`, `Machine`).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub file: String,
    pub line: usize,
    pub owner: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Given,
    Input,
    Computed,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Given => "given",
            Role::Input => "input",
            Role::Computed => "computed",
        }
    }
}

/// One field of a struct printed.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub role: Role,
    /// The statement that gives it, as written, when it is computed or written as a name.
    pub formula: Option<String>,
    /// The statement's place.
    pub written: Option<Place>,
    /// Whether a library file (or an included file) writes it.
    pub library: bool,
    pub value: Node,
    /// The named sets its value is written with, each with its definition.
    pub sets: Vec<(String, String)>,
}

/// A value printed.
#[derive(Clone, Debug)]
pub enum Node {
    Struct(Vec<Field>),
    /// Members `items` from position 0; `len` when it is known (`None`: no end is known);
    /// `more` members not printed.
    List { items: Vec<Node>, len: Option<usize>, more: usize },
    /// A number, Bool or tag; a float's suffix apart (`98.03`, `f64`).
    Scalar { text: String, suffix: Option<String> },
    Text(String),
    /// A set: as the language writes it, or by its name; `waits` when it is a value not known
    /// when compiling, with the inputs it waits for.
    Set { text: String, name: Option<String>, waits: Option<Vec<String>>, term: Option<crate::value::TermId> },
    /// No value, and why.
    Never(String),
    /// A depth not printed: how many fields or members it has.
    Fold { fields: usize, members: Option<usize>, endless: bool, list: bool },
    /// A value printed already, at that path.
    SameAs(String),
}

impl Node {
    fn plain(&self) -> bool {
        matches!(self, Node::Scalar { .. } | Node::Text(_))
    }
    fn folds(&self) -> bool {
        match self {
            Node::Fold { .. } => true,
            Node::Struct(fs) => fs.iter().any(|f| f.value.folds()),
            Node::List { items, .. } => items.iter().any(Node::folds),
            _ => false,
        }
    }
    fn count(&self) -> usize {
        match self {
            Node::Struct(fs) => 1 + fs.iter().map(|f| f.value.count()).sum::<usize>(),
            Node::List { items, .. } => 1 + items.iter().map(Node::count).sum::<usize>(),
            _ => 1,
        }
    }
    /// The value on one line, when it can be (no fold in it, no list cut short).
    pub fn line(&self) -> Option<String> {
        match self {
            Node::Scalar { text, suffix } => Some(format!("{text}{}", suffix.as_deref().unwrap_or_default())),
            Node::Text(t) => Some(t.clone()),
            Node::Set { text, name, .. } => Some(name.clone().unwrap_or_else(|| text.clone())),
            Node::Struct(fs) if fs.is_empty() => Some("{}".into()),
            Node::Struct(fs) => {
                let parts: Option<Vec<String>> = ordered(fs).map(|f| Some(format!("{}: {}", f.name, f.value.line()?))).collect();
                Some(format!("{{ {} }}", parts?.join(", ")))
            }
            Node::List { items, more: 0, len: Some(_) } => {
                let parts: Option<Vec<String>> = items.iter().map(Node::line).collect();
                Some(format!("[{}]", parts?.join(", ")))
            }
            _ => None,
        }
    }
}

/// The fields of a struct in the order they are printed: given, then computed (each in the
/// order `for` walks), then those a library writes.
fn ordered(fs: &[Field]) -> impl Iterator<Item = &Field> {
    let rank = |f: &Field| (f.library as u8, (f.role == Role::Computed) as u8);
    let mut v: Vec<&Field> = fs.iter().collect();
    v.sort_by_key(|f| rank(f));
    v.into_iter()
}

/// One line of the layout.
#[derive(Clone, Debug, Default)]
pub struct Row {
    /// How deep it is (the value asked for is 0, its fields 1).
    pub indent: usize,
    /// The path of the value on the line, from the value asked for (`volts.unit`,
    /// `events_out[0]`); empty for the value itself.
    pub path: String,
    /// The field's name, or the position of the member (the first on the line, for a line
    /// of plain members).
    pub key: Option<String>,
    pub pos: Option<usize>,
    /// The line's text after its key: a value on one line, `{` or `[` that opens one, the
    /// members of a line of plain values; for a closing line, `}` or `]`.
    pub text: String,
    pub close: bool,
    /// The members of a line of plain values, each padded to the column's width.
    pub members: Vec<String>,
    /// The field this line prints, when it prints one.
    pub field: Option<FieldNote>,
    /// A fold, a value printed already, a list stopped, a value with none.
    pub fold: Option<Node>,
    pub more: Option<(usize, bool)>,
    /// The group that starts at this line inside its braces: `computed` or `library`.
    pub divider: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct FieldNote {
    pub role: Role,
    pub formula: Option<String>,
    pub written: Option<Place>,
    pub library: bool,
    pub sets: Vec<(String, String)>,
    pub waits: Option<Vec<String>>,
}

/// What the card shows of a value.
#[derive(Clone, Debug)]
pub struct Inspected {
    pub value: Node,
    pub rows: Vec<Row>,
    /// The depth printed, and the deepest the value has (`None`: deeper than was looked).
    pub depth: usize,
    pub max_depth: Option<usize>,
    /// How many more lines one depth more prints.
    pub deeper_lines: Option<usize>,
    pub known: bool,
    pub waits_for: Vec<String>,
    /// The named sets its statement narrows (`hall: Thermostat: Receiver: …`).
    pub sets: Vec<String>,
    pub counts: [usize; 4],
    /// The fields a library writes for it, grouped by the library struct.
    pub library: Vec<Group>,
    /// The library's named sets the value is in, and the structures whose laws hold of it.
    pub prelude_sets: Vec<String>,
    pub laws: Vec<(String, Vec<String>, Place)>,
    /// The notation fields it has (symbol, field, where written), and those it lacks, why.
    pub works_with: Vec<(String, String, Option<Place>)>,
    pub lacks: Vec<(String, String)>,
    /// Level 4: its set, what is left, `graph`, the rules that apply.
    pub about: Vec<(String, String)>,
    /// For a set: its definition as written, and the names it narrows.
    pub definition: Option<String>,
    pub narrows: Vec<String>,
}

/// The library fields of one library struct.
#[derive(Clone, Debug)]
pub struct Group {
    pub by: Place,
    pub fields: Vec<Field>,
    /// Fields with no value, each with why.
    pub no_value: Vec<(String, String)>,
    pub rows: Vec<Row>,
}

/// A value's history, newest first; the fields that never changed, and those that changed
/// at every step (said once, not at each step).
#[derive(Clone, Debug)]
pub struct History {
    pub steps: Vec<Step>,
    pub unchanged: Vec<String>,
    pub always: Vec<String>,
}

/// A step of a value's history: the event of the step and the value after it.
#[derive(Clone, Debug)]
pub struct Step {
    pub event: String,
    pub changed: Vec<(String, String, Option<String>)>,
}

const MAX_DEPTH: usize = 10;
const MAX_NODES: usize = 6000;

/// Which line of `LIBRARY_SOURCE` begins `events.graph`.
fn graphlang_lines() -> usize {
    include_str!("graphlang.graph").lines().count()
}

/// Which line of `LIBRARY_SOURCE` begins `parse.graph`.
fn parse_graph_line() -> usize {
    graphlang_lines() + include_str!("events.graph").lines().count()
}

/// Which line of `LIBRARY_SOURCE` begins `tooling.graph`.
fn tooling_graph_line() -> usize {
    parse_graph_line() + include_str!("parse.graph").lines().count()
}

thread_local! {
    /// The top-level statements of each text a place is in (by its address): (first line,
    /// last line, name).
    static TOPS: std::cell::RefCell<HashMap<usize, Rc<Vec<(usize, usize, String)>>>> = Default::default();
}

fn tops_of(text: &str) -> Rc<Vec<(usize, usize, String)>> {
    let key = text.as_ptr() as usize ^ text.len();
    if let Some(t) = TOPS.with(|t| t.borrow().get(&key).cloned()) {
        return t;
    }
    let mut out = Vec::new();
    if let Ok(p) = ast::parse_program_str(text) {
        for it in &p.items {
            if let ast::Item::Statement(st) = it {
                if let Some(n) = st.left.as_name() {
                    out.push((st.span.start().line, st.span.end().line, n.name.clone()));
                }
            }
        }
    }
    let out = Rc::new(out);
    TOPS.with(|t| t.borrow_mut().insert(key, out.clone()));
    out
}

impl Ev {
    /// Where a statement written in `file` at `line` is, as a person names it.
    pub(crate) fn written_place(&self, file: InFile, line: usize) -> Place {
        match file {
            InFile::Program => Place { file: String::new(), line, owner: None },
            InFile::Library => {
                let src = super::library::LIBRARY_SOURCE;
                let owner = tops_of(src).iter().find(|(a, b, _)| *a <= line && line <= *b).map(|x| x.2.clone());
                let g = graphlang_lines();
                let pg = parse_graph_line();
                let tg = tooling_graph_line();
                if line > tg {
                    Place { file: "tooling.graph".into(), line: line - tg, owner }
                } else if line > pg {
                    Place { file: "parse.graph".into(), line: line - pg, owner }
                } else if line > g {
                    Place { file: "events.graph".into(), line: line - g, owner }
                } else {
                    Place { file: "graphlang.graph".into(), line, owner }
                }
            }
            InFile::Scope(k) => {
                let text = self.scope_texts.get(k).cloned().flatten();
                let owner = text.as_ref().and_then(|t| tops_of(t).iter().find(|(a, b, _)| *a <= line && line <= *b).map(|x| x.2.clone()));
                let name = self.scope_modules.get(k).cloned().flatten().map(|m| format!("{m}.graph")).unwrap_or_else(|| "an included file".into());
                Place { file: name, line, owner }
            }
        }
    }

    /// The statement that gives field `f` of `sv`, and the file it is in: of the pieces that
    /// write it, the last (the one that narrows it most).
    fn writer_of(&self, sv: &StructV, f: &str) -> Option<(Rc<ast::Statement>, InFile)> {
        self.writer_in(sv, f, false).or_else(|| {
            // a field whose value is given beside a statement that writes it (a list's
            // `first`, `rest` and `len` beside `Cons`): that statement is where it is written
            if sv.pieces.iter().any(|p| matches!(p, Piece::Given { name, .. } if name == f)) {
                self.writer_in(sv, f, true)
            } else {
                None
            }
        })
    }

    fn writer_in(&self, sv: &StructV, f: &str, skipped: bool) -> Option<(Rc<ast::Statement>, InFile)> {
        let mut out = None;
        for p in sv.pieces.iter() {
            if let Piece::Lit { lit, skip, env, .. } = p {
                if (skip.contains(f) && !skipped) || !lit.written.contains(f) {
                    continue;
                }
                for st in &lit.stmts {
                    if let ast::Left::Pattern(pt) = &st.left {
                        if pt.names().iter().any(|n| n.name == f) {
                            out = Some((st.clone(), file_of(env)));
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether a piece of the library's own (not of the program, nor of a file it includes)
    /// is the one that writes `f`.
    fn provided_field(sv: &StructV, f: &str) -> bool {
        sv.pieces.iter().any(|p| matches!(p, Piece::Provided { name, .. } if name == f))
    }

    /// The name of the definition whose value is exactly this set, when one is: `Calibration`
    /// for a field written `cal: Calibration` that is not known.
    fn set_name(&mut self, v: &V) -> Option<String> {
        let V::Struct(sv) = v else { return None };
        if sv.pieces.iter().any(|p| matches!(p, Piece::Given { .. })) {
            return None;
        }
        let keys = sv.lit_keys();
        if keys.is_empty() {
            return None;
        }
        for i in 0..self.defs.len() {
            let d = self.defs[i].clone();
            let found = match &*d.state.borrow() {
                super::eval::DefState::Done(V::Struct(s)) if s.lit_keys() == keys && !s.pieces.iter().any(|p| matches!(p, Piece::Given { .. })) => Some(V::Struct(s.clone())),
                _ => None,
            };
            // a name of a set, not of one value that happens to be made the same way
            if let Some(s) = found {
                if !self.known_data(&s) {
                    return Some(d.name.clone());
                }
            }
        }
        None
    }

    /// The definition of a name as written: its statement's right side.
    pub(crate) fn definition_text(&self, name: &str) -> Option<String> {
        let i = *self.by_name.get(name).or_else(|| self.lib_by_name.get(name))?;
        self.defs[i].sources.iter().find_map(|s| match s {
            super::eval::Source::Stmt(st) => Some(one_line(&st.right)),
            _ => None,
        })
    }

    /// The names a definition's statements narrow: `Thermostat`, `Receiver` and `Component`
    /// of `hall: Thermostat: Receiver: Component: { … }`.
    pub(crate) fn narrowed_names(&self, name: &str) -> Vec<String> {
        let Some(&i) = self.by_name.get(name).or_else(|| self.lib_by_name.get(name)) else { return vec![] };
        let mut out = Vec::new();
        for s in &self.defs[i].sources {
            if let super::eval::Source::Stmt(st) = s {
                chain_names(&st.right, &mut out);
            }
        }
        out.retain(|n| n != name);
        out.dedup();
        out
    }

    /// The terms of the program's names whose value arrives while it runs, by name.
    fn input_terms(&mut self) -> HashMap<crate::value::TermId, String> {
        // the members made where a name that is a set is read as a value (`n + 1`)
        let mut out: HashMap<crate::value::TermId, String> = self.sym_names.iter().map(|(t, n)| (*t, n.clone())).collect();
        for i in 0..self.n_user {
            if let super::eval::DefState::Done(V::Res(t, _)) = &*self.defs[i].state.borrow() {
                if matches!(self.cx.terms[*t as usize], Term::Sym(_) | Term::Port(_)) {
                    out.insert(*t, self.defs[i].name.clone());
                }
            }
        }
        out
    }
}

/// An expression as written, on one line.
fn one_line(e: &ast::Expr) -> String {
    let q = super::eval::quoted(e);
    q.trim_start_matches('`').trim_end_matches('`').to_string()
}

fn chain_names(e: &ast::Expr, out: &mut Vec<String>) {
    match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
            chain_names(left, out);
            chain_names(right, out);
        }
        ast::ExprKind::Name(n) => out.push(n.name.clone()),
        _ => {}
    }
}

/// What a value is, for printing.
enum Kind {
    Scalar(String, Option<String>),
    Text(String),
    Set(V, bool),
    Struct(Rc<StructV>),
    List(V),
}

/// Building a value's nodes.
struct Build<'a> {
    ask: &'a Ask,
    nodes: usize,
    syms: HashMap<crate::value::TermId, String>,
    /// Whether library fields are printed inside nested structs (level 3 on).
    library: bool,
}

impl Ev {
    fn kind_of(&mut self, v: &V, span: Span) -> R<Kind> {
        Ok(match v {
            // a float as the language writes it, its suffix apart (`98.03`, `f64`)
            V::Val(x @ (Value::F64(_) | Value::F32(_))) => {
                let t = fmt_value(x);
                let suffix = if matches!(x, Value::F64(_)) { "f64" } else { "f32" };
                match t.strip_suffix(suffix).filter(|n| n.chars().last().is_some_and(|c| c.is_ascii_digit())) {
                    Some(n) => Kind::Scalar(n.to_string(), Some(suffix.into())),
                    None => Kind::Scalar(t, None),
                }
            }
            V::Val(Value::Str(_)) => Kind::Text(fmt_value(match v {
                V::Val(x) => x,
                _ => unreachable!(),
            })),
            V::Val(Value::Num(r)) => Kind::Scalar(fmt_rat(r), None),
            V::Val(x) => Kind::Scalar(fmt_value(x), None),
            V::Never => return super::eval::err("E-NEVER", span, "its set is empty"),
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => return self.kind_of(&x, span),
                None => return super::eval::err("E-NEVER", span, "it needs itself"),
            },
            V::Guarded(c, x) if self.cx.prove(*c) == V3::Yes => {
                let x = (**x).clone();
                return self.kind_of(&x, span);
            }
            V::List(_) | V::Gen(..) => {
                if matches!(v, V::Gen(..)) && self.list_ends(v)? == Some(false) {
                    Kind::List(v.clone())
                } else {
                    match self.list_at(v, 0, span) {
                        Ok(_) => Kind::List(v.clone()),
                        Err(_) => Kind::Set(v.clone(), true),
                    }
                }
            }
            V::Struct(sv) => {
                for (x, s, sp) in self.struct_conditions(sv)? {
                    if self.condition_fit(&x, &s, sp)? == Fit::No {
                        return super::eval::err("E-NEVER", sp, "one of its conditions does not hold");
                    }
                }
                if let Some(l) = self.written_list(v, span)? {
                    return self.kind_of(&l, span);
                }
                Kind::Struct(sv.clone())
            }
            V::Res(..) | V::Choice(..) | V::Guarded(..) => Kind::Set(v.clone(), true),
            _ => Kind::Set(v.clone(), false),
        })
    }

    fn fold_of(&mut self, k: &Kind, level: u8, span: Span) -> Node {
        match k {
            Kind::Struct(sv) => {
                let sv = sv.clone();
                let fields = data_fields(&sv)
                    .into_iter()
                    .filter(|f| level >= 3 || !self.writer_of(&sv, f).is_some_and(|(_, file)| file != InFile::Program))
                    .count();
                Node::Fold { fields, members: None, endless: false, list: false }
            }
            Kind::List(v) => {
                let v = v.clone();
                let endless = matches!(v, V::Gen(..)) && self.list_ends(&v).ok().flatten() == Some(false);
                let members = if endless { None } else { self.list_count(&v, span).ok() };
                Node::Fold { fields: 0, members, endless, list: true }
            }
            _ => Node::Fold { fields: 0, members: None, endless: false, list: false },
        }
    }

    /// The node of a value, printed `depth` levels deep (folds below), at `path`.
    fn node_of(&mut self, b: &mut Build, v: &V, path: &str, depth: usize, span: Span) -> Node {
        b.nodes += 1;
        let k = match self.deep(span, |ev| ev.kind_of(v, span)) {
            Ok(k) => k,
            Err(e) => return Node::Never(e.one_line()),
        };
        let depth = if b.ask.open.iter().any(|o| o == path) { depth.max(1) } else { depth };
        match k {
            Kind::Scalar(text, suffix) => Node::Scalar { text, suffix },
            Kind::Text(t) => Node::Text(t),
            Kind::Set(s, unknown) => {
                let name = self.set_name(&s);
                let text = self.set_text(&s, 0);
                let term = self.term_of(&s);
                Node::Set { text, name, waits: unknown.then(Vec::new), term }
            }
            Kind::Struct(sv) if !sv.fields().is_empty() && self.set_name(v).is_some() && !self.known_data(v) => {
                let name = self.set_name(v);
                let term = self.term_of(v);
                Node::Set { text: self.set_text(v, 0), name, waits: None, term }
            }
            k @ (Kind::Struct(_) | Kind::List(_)) if depth == 0 || b.nodes > MAX_NODES => self.fold_of(&k, b.ask.level, span),
            Kind::Struct(sv) => {
                let level = if b.library { b.ask.level } else { b.ask.level.min(2) };
                Node::Struct(self.fields_of_node(b, &sv, path, depth, level, false, span))
            }
            Kind::List(l) => {
                let mut items = Vec::new();
                let mut k = 0;
                let mut len = None;
                loop {
                    if k >= b.ask.members {
                        break;
                    }
                    match self.list_at(&l, k, span) {
                        Ok(Some(x)) => {
                            let p = format!("{path}[{k}]");
                            items.push(self.node_of(b, &x, &p, depth - 1, span));
                        }
                        Ok(None) => {
                            len = Some(k);
                            break;
                        }
                        Err(e) => {
                            items.push(Node::Never(e.one_line()));
                            len = Some(k + 1);
                            break;
                        }
                    }
                    k += 1;
                }
                let endless = matches!(l, V::Gen(..)) && self.list_ends(&l).ok().flatten() == Some(false);
                if len.is_none() && !endless {
                    len = self.list_count(&l, span).ok();
                }
                let more = len.map_or(0, |n| n.saturating_sub(items.len()));
                Node::List { items, len, more }
            }
        }
    }

    /// The fields of a struct printed: those of `level` (1 given, 2 and computed, 3 and those
    /// a library writes); `only_library` for the library's alone.
    #[allow(clippy::too_many_arguments)]
    fn fields_of_node(&mut self, b: &mut Build, sv: &Rc<StructV>, path: &str, depth: usize, level: u8, only_library: bool, span: Span) -> Vec<Field> {
        let mut out = Vec::new();
        for f in data_fields(sv) {
            let writer = self.writer_of(sv, &f);
            let library = match &writer {
                Some((_, file)) => *file != InFile::Program,
                None => Self::provided_field(sv, &f),
            };
            if (only_library && !library) || (!only_library && library && level < 3) {
                continue;
            }
            let given = self.field_is_given(sv, &f);
            if !given && level < 2 && !only_library {
                continue;
            }
            let p = if path.is_empty() { f.clone() } else { format!("{path}.{f}") };
            let x = self.field(sv, &f, span);
            let value = match &x {
                Ok(x) => self.node_of(b, x, &p, depth - 1, span),
                Err(e) => Node::Never(e.one_line()),
            };
            let role = if !given {
                Role::Computed
            } else if matches!(value, Node::Set { .. }) {
                Role::Input
            } else {
                Role::Given
            };
            let (formula, written) = match &writer {
                Some((st, file)) => {
                    let written = Some(self.written_place(*file, st.span.start().line));
                    // what it is computed from, or the name it was written as
                    let named = matches!(st.right.kind, ast::ExprKind::Name(_));
                    let is_set = matches!(value, Node::Set { .. });
                    let formula = match st.left.as_name() {
                        Some(_) if role == Role::Computed || (named && !is_set) => Some(one_line(&st.right)),
                        Some(_) => None,
                        // a pattern taking a value apart: what it takes apart
                        None => Some(one_line(&st.right)),
                    };
                    (formula, written)
                }
                None => (None, None),
            };
            let mut sets = Vec::new();
            collect_sets(self, &value, &mut sets);
            out.push(Field { name: f, role, formula, written, library, value, sets });
        }
        out
    }
}

fn collect_sets(ev: &Ev, n: &Node, out: &mut Vec<(String, String)>) {
    match n {
        Node::Set { name: Some(name), .. } => {
            if !out.iter().any(|(x, _)| x == name) {
                if let Some(d) = ev.definition_text(name) {
                    out.push((name.clone(), d));
                }
            }
        }
        Node::List { items, .. } => {
            for x in items.iter().take(20) {
                collect_sets(ev, x, out);
            }
        }
        _ => {}
    }
}

fn data_fields(sv: &StructV) -> Vec<String> {
    sorted_fields(sv.fields())
        .into_iter()
        .filter(|f| !super::view::NOTATION.contains(&f.as_str()) && !matches!(f.as_str(), "graph" | "fields" | "suffix"))
        .filter(|f| !super::library::library_properties().contains(f))
        .collect()
}

// ---------------------------------------------------------------------- layout

/// How a value is laid out: `width` characters; whether a value already printed is written
/// as "same as" its path (the card) or printed again (`{:#?}`).
struct Lay {
    width: usize,
    /// The card's: "same as", 2 characters a depth, a gutter of positions; else `{:#?}`'s, 4
    /// characters a depth and no gutter.
    same: bool,
    printed: HashMap<String, String>,
    rows: Vec<Row>,
}

const INDENT: usize = 2;

impl Lay {
    fn value(&mut self, n: &Node, indent: usize, path: &str, key: Option<String>, pos: Option<usize>, field: Option<FieldNote>, top: bool) {
        let unit = if self.same { INDENT } else { 4 };
        let head = key.as_ref().map_or(0, |k| k.chars().count() + 2) + if self.same { pos.map_or(0, |p| p.to_string().len() + 1) } else { 0 };
        let room = self.width.saturating_sub(indent * unit + head + 1);
        // a value printed already (the card only: `{:#?}` writes it out again)
        if self.same && matches!(n, Node::Struct(_) | Node::List { .. }) {
            if let Some(t) = n.line().filter(|t| t.chars().count() >= 16) {
                if let Some(at) = self.printed.get(&t) {
                    let at = if at.is_empty() { "the value itself".to_string() } else { at.clone() };
                    self.rows.push(Row { indent, path: path.into(), key, pos, fold: Some(Node::SameAs(at)), field, ..Row::default() });
                    return;
                }
                self.printed.entry(t).or_insert_with(|| path.to_string());
            }
        }
        match n {
            Node::Struct(fs) if !fs.is_empty() && (top || n.line().is_none_or(|t| t.chars().count() > room)) => {
                self.rows.push(Row { indent, path: path.into(), key, pos, text: "{".into(), field, ..Row::default() });
                let mut last: Option<(bool, Role)> = None;
                for f in ordered(fs) {
                    let p = if path.is_empty() { f.name.clone() } else { format!("{path}.{}", f.name) };
                    let at = self.rows.len();
                    let note = FieldNote {
                        role: f.role,
                        formula: f.formula.clone(),
                        written: f.written.clone(),
                        library: f.library,
                        sets: f.sets.clone(),
                        waits: match &f.value {
                            Node::Set { waits, .. } => waits.clone(),
                            _ => None,
                        },
                    };
                    self.value(&f.value, indent + 1, &p, Some(f.name.clone()), None, Some(note), false);
                    let group = (f.library, f.role == Role::Computed);
                    let divider = match last {
                        Some((lib, _)) if !lib && f.library => Some("library"),
                        Some((_, r)) if !f.library && f.role == Role::Computed && r != Role::Computed => Some("computed"),
                        None if f.library => Some("library"),
                        None if f.role == Role::Computed => Some("computed"),
                        _ => None,
                    };
                    if let Some(r) = self.rows.get_mut(at) {
                        r.divider = divider;
                    }
                    last = Some((group.0, f.role));
                }
                self.rows.push(Row { indent, path: path.into(), text: "}".into(), close: true, ..Row::default() });
            }
            // (the card breaks the list it is about; `{:#?}` keeps a list that fits on one line)
            Node::List { items, len, more } if !items.is_empty() && ((top && self.same) || n.line().is_none_or(|t| t.chars().count() > room)) => {
                self.rows.push(Row { indent, path: path.into(), key, pos, text: "[".into(), field, ..Row::default() });
                if items.iter().all(Node::plain) {
                    // the members fill each line, in columns as wide as the widest
                    let texts: Vec<String> = items.iter().filter_map(Node::line).collect();
                    let col = texts.iter().map(|t| t.chars().count()).max().unwrap_or(1);
                    let gutter = if self.same { (items.len().saturating_sub(1)).to_string().len() + 1 } else { 0 };
                    let avail = self.width.saturating_sub((indent + 1) * unit + gutter);
                    let per = (avail / (col + 2)).max(1);
                    for (r, chunk) in texts.chunks(per).enumerate() {
                        let members: Vec<String> = chunk.iter().map(|t| format!("{t:>col$}")).collect();
                        let text = members.iter().map(|m| format!("{m},")).collect::<Vec<_>>().join(" ");
                        let at = r * per;
                        self.rows.push(Row { indent: indent + 1, path: format!("{path}[{at}]"), pos: Some(at), text, members, ..Row::default() });
                    }
                } else {
                    for (k, x) in items.iter().enumerate() {
                        self.value(x, indent + 1, &format!("{path}[{k}]"), None, Some(k), None, false);
                    }
                }
                if *more > 0 || len.is_none() {
                    self.rows.push(Row { indent: indent + 1, path: path.into(), more: Some((*more, len.is_none())), ..Row::default() });
                }
                self.rows.push(Row { indent, path: path.into(), text: "]".into(), close: true, ..Row::default() });
            }
            _ => match n.line() {
                Some(text) => self.rows.push(Row { indent, path: path.into(), key, pos, text, field, ..Row::default() }),
                None => self.rows.push(Row { indent, path: path.into(), key, pos, fold: Some(n.clone()), field, ..Row::default() }),
            },
        }
    }
}

/// The rows of a node laid out.
pub fn layout(n: &Node, width: usize, same: bool) -> Vec<Row> {
    let mut l = Lay { width, same, printed: HashMap::new(), rows: vec![] };
    l.value(n, 0, "", None, None, None, true);
    l.rows
}

/// The rows written as the language writes them, indented four spaces a depth (`{:#?}`, and
/// what the card copies): every value in full.
pub fn rows_text(rows: &[Row]) -> String {
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let pad = "    ".repeat(r.indent);
        let key = match (&r.key, r.members.is_empty()) {
            (Some(k), _) => format!("{k}: "),
            _ => String::new(),
        };
        let next_closes = rows.get(i + 1).is_none_or(|n| n.close && n.indent < r.indent) || i + 1 == rows.len();
        let comma = if r.indent == 0 || r.text == "{" || r.text == "[" || !r.members.is_empty() { "" } else { "," };
        let _ = next_closes;
        let text = if let Some(f) = &r.fold {
            match f {
                Node::Never(why) => format!("never /* {why} */"),
                Node::Fold { .. } => "_".into(),
                Node::SameAs(p) => format!("/* same as {p} */ _"),
                _ => "_".into(),
            }
        } else if let Some((more, endless)) = r.more {
            if endless {
                "// no end is known: the members after these are left out".into()
            } else {
                format!("// {more} more")
            }
        } else if !r.members.is_empty() {
            r.members.iter().map(|m| format!("{m},")).collect::<Vec<_>>().join(" ")
        } else {
            r.text.clone()
        };
        let comma = if r.more.is_some() { "" } else { comma };
        out.push(format!("{pad}{key}{text}{comma}"));
    }
    out.join("\n")
}

// ---------------------------------------------------------------------- the program's side

impl BookProgram {
    /// The value at `path` (`name`, `name.field`, `name.list[2].field`) laid out as `{:#?}`
    /// writes it, within `width` characters: given fields before computed ones, a nested
    /// value on one line when it fits, a list of plain values filling its lines.
    pub fn pretty(&self, path: &str, width: usize) -> Result<String, Error> {
        self.request(|ev| {
            let v = read_at(ev, path)?;
            ev.pretty_text(&v, width, Span::call_site())
        })
    }

    /// The value at `path` written out in the language at every depth, as `{:#?}` lays it
    /// out (what the card copies): a set as its set, a list past `members` members cut with
    /// a comment that says so.
    pub fn copy_text(&self, path: &str, width: usize, members: usize) -> Result<String, Error> {
        self.request(|ev| {
            let v = read_at(ev, path)?;
            let ask = Ask { level: 3, depth: Some(64), lines: usize::MAX, width, members, open: vec![] };
            let mut b = Build { ask: &ask, nodes: 0, syms: HashMap::new(), library: true };
            let mut n = ev.node_of(&mut b, &v, "", 64, Span::call_site());
            fn unmark(n: &mut Node) {
                match n {
                    Node::Struct(fs) => {
                        for f in fs {
                            f.library = false;
                            unmark(&mut f.value);
                        }
                    }
                    Node::List { items, .. } => items.iter_mut().for_each(unmark),
                    _ => {}
                }
            }
            unmark(&mut n);
            Ok(rows_text(&layout(&n, width, false)))
        })
    }

    /// What the hover card shows of the value at `path`.
    pub fn inspect(&self, path: &str, ask: &Ask) -> Result<Inspected, Error> {
        let mut i = self.request(|ev| {
            let saved = ev.save();
            let r = ev.inspect_value(path, ask);
            ev.restore(saved);
            r
        })?;
        // a value that waits for names of the program whose values arrive while it runs:
        // the inputs of its steps (section 13)
        if !i.known && i.waits_for.is_empty() {
            if let Ok(steps) = self.steps(path) {
                for s in steps.iter().filter(|s| s.op == "input") {
                    let n = s.text.split(['.', '[']).next().unwrap_or(&s.text).to_string();
                    if !n.is_empty() && !i.waits_for.contains(&n) {
                        i.waits_for.push(n);
                    }
                }
            }
        }
        // else the names of the program its statements read, through those that follow from
        // others, whose value is a set: the inputs it follows from
        if !i.known && i.waits_for.is_empty() {
            let top = path.split(['.', '[']).next().unwrap_or(path).to_string();
            let found = self.request(|ev| {
                let mut out = Vec::new();
                let mut stack = vec![top.clone()];
                let mut seen = HashSet::new();
                while let Some(n) = stack.pop() {
                    if !seen.insert(n.clone()) || seen.len() > 200 {
                        continue;
                    }
                    let Some(&k) = ev.by_name.get(&n) else { continue };
                    if k >= ev.n_user {
                        continue;
                    }
                    let d = ev.defs[k].clone();
                    for s in &d.sources {
                        let (super::eval::Source::Stmt(st) | super::eval::Source::Pat(st)) = s;
                        for m in super::strict::free_names(&st.right) {
                            let Some(&j) = ev.by_name.get(&m) else { continue };
                            if j >= ev.n_user || m == n {
                                continue;
                            }
                            let v = ev.name_value(j)?;
                            if ev.known_data(&v) {
                                continue;
                            }
                            // a name written as a set is an input; one worked out is followed
                            let a_set = ev.defs[j].sources.iter().all(|s| match s {
                                super::eval::Source::Stmt(st) => super::strict::free_names(&st.right).iter().all(|x| !ev.by_name.get(x).is_some_and(|&y| y < ev.n_user)),
                                _ => false,
                            });
                            if a_set {
                                if !out.contains(&m) {
                                    out.push(m);
                                }
                            } else {
                                stack.push(m);
                            }
                        }
                    }
                }
                Ok(out)
            });
            if let Ok(w) = found {
                i.waits_for = w;
            }
        }
        // what is left of it (`:left`), for a value not known
        if ask.level >= 4 {
            let left = if i.known {
                "nothing: it is known while compiling".to_string()
            } else {
                self.what_is_left(path).unwrap_or_else(|e| e.one_line())
            };
            i.about.insert(1, ("what is left (:left)".into(), left));
        }
        // a structure's laws hold of the value when the value is among those it `has`
        let laws = std::mem::take(&mut i.laws);
        for (n, families, place) in laws {
            let holds = self
                .eval_expr(&format!("({n}.has: {{ x: {path} }}).value"), &[])
                .and_then(|h| self.literal(&h))
                .is_ok_and(|t| t == "true");
            if holds {
                i.laws.push((n, families, place));
            }
        }
        Ok(i)
    }

    /// The history of the value at `path`, newest first: each step's event and the fields it
    /// changed (and what they were). `None` when the value keeps no history.
    pub fn history(&self, path: &str) -> Result<Option<History>, Error> {
        self.request(|ev| {
            let v = read_at(ev, path)?;
            ev.history_of(&v)
        })
    }

    /// The value at `path` `k` steps ago (its history's `k`th), as a path the program can
    /// read: `None` when it keeps no history that long.
    pub fn step_path(&self, path: &str, k: usize) -> Result<Option<String>, Error> {
        self.request(|ev| {
            let v = read_at(ev, path)?;
            Ok(ev.history_source(&v)?.map(|h| h.path_of(path, k)).filter(|_| k < 1_000_000))
        })
    }
}

/// A value of the program that narrows a struct type: its name, the value on one line,
/// and the name it narrows the type through, when not the type itself (`hall` narrows
/// `wide`, which narrows `Room`).
#[derive(Clone, Debug)]
pub struct NarrowedBy {
    pub name: String,
    pub value: String,
    pub via: Option<String>,
    pub line: usize,
}

/// A place in the program where an operator field is read: `r: p + q`, with its two sides
/// and what it gave.
#[derive(Clone, Debug)]
pub struct UsedBy {
    pub name: String,
    pub text: String,
    pub left: String,
    pub right: String,
    pub value: String,
    pub line: usize,
}

fn op_field(op: ast::BinOp) -> Option<&'static str> {
    Some(match op {
        ast::BinOp::Add => "add",
        ast::BinOp::Sub => "sub",
        ast::BinOp::Mul => "mul",
        ast::BinOp::Div => "div",
        ast::BinOp::Rem => "rem",
        ast::BinOp::Compare(ast::Compare::Eq | ast::Compare::Ne) => "eq",
        ast::BinOp::Compare(_) => "cmp",
        _ => return None,
    })
}

impl BookProgram {
    /// The names a definition's statements narrow (`Thermostat`, `Receiver`, `Component` of
    /// `hall: Thermostat: Receiver: Component: { … }`).
    pub fn narrowed_names(&self, name: &str) -> Vec<String> {
        self.ev.borrow().narrowed_names(name)
    }

    /// The definition of a name as the card writes it: its first statement's right, on one
    /// line (`tooling.graph`'s `tool_hover` is checked against it).
    pub fn definition_text(&self, name: &str) -> Option<String> {
        self.ev.borrow().definition_text(name)
    }

    /// The values of the program that narrow the definition `name`, directly or through
    /// another that does.
    pub fn narrowed_by(&self, name: &str) -> Vec<NarrowedBy> {
        let found: Vec<(String, Option<String>, usize)> = {
            let ev = self.ev.borrow();
            let chains: Vec<(String, Vec<String>, usize)> = (0..ev.n_user)
                .map(|i| (ev.defs[i].name.clone(), ev.narrowed_names(&ev.defs[i].name), ev.defs[i].span.start().line))
                .collect();
            let mut found: Vec<(String, Option<String>, usize)> = Vec::new();
            loop {
                let mut more = false;
                for (n, chain, line) in &chains {
                    if n == name || found.iter().any(|(f, _, _)| f == n) {
                        continue;
                    }
                    if chain.iter().any(|c| c == name) {
                        found.push((n.clone(), None, *line));
                        more = true;
                    } else if let Some(via) = chain.iter().find(|c| found.iter().any(|(f, _, _)| f == *c)) {
                        found.push((n.clone(), Some(via.clone()), *line));
                        more = true;
                    }
                }
                if !more {
                    break;
                }
            }
            found
        };
        found
            .into_iter()
            .map(|(n, via, line)| {
                let value = self.view(&n).or_else(|_| self.type_of(&n)).unwrap_or_else(|e| e.one_line());
                NarrowedBy { name: n, value, via, line }
            })
            .collect()
    }

    /// The statements of the program that read the operator field `field` of the struct
    /// type `owner` (`r: p + q`, with `p` a `Vec2`): each with its sides and what it gave.
    pub fn used_by(&self, owner: &str, field: &str) -> Vec<UsedBy> {
        let found: Vec<(String, String, String, String, usize)> = {
            let ev = self.ev.borrow();
            let mut out = Vec::new();
            for i in 0..ev.n_user {
                for s in &ev.defs[i].sources {
                    let super::eval::Source::Stmt(st) = s else { continue };
                    if let ast::ExprKind::Binary { op, left, right, .. } = &st.right.kind {
                        if op_field(*op) == Some(field) {
                            out.push((ev.defs[i].name.clone(), format!("{}: {}", ev.defs[i].name, one_line(&st.right)), left.to_string(), right.to_string(), st.span.start().line));
                        }
                    }
                }
            }
            out
        };
        let mut out = Vec::new();
        for (name, text, left, right, line) in found {
            let is = |e: &str| {
                self.eval_expr(&format!("({e}) is {owner}"), &[]).and_then(|h| self.literal(&h)).is_ok_and(|t| t == "true")
            };
            if !is(&left) && !is(&right) {
                continue;
            }
            let shown = |e: &str| self.view(e).or_else(|_| self.eval_expr(e, &[]).and_then(|h| self.literal(&h))).unwrap_or_else(|e| e.one_line());
            out.push(UsedBy { value: self.view(&name).unwrap_or_else(|e| e.one_line()), left: shown(&left), right: shown(&right), name, text, line });
        }
        out
    }
}

/// Reads a path: a name, then fields (`.f`) and positions (`[k]`).
pub(crate) fn read_at(ev: &mut Ev, path: &str) -> R<V> {
    let sp = Span::call_site();
    let mut parts: Vec<(bool, String)> = Vec::new();
    let mut cur = String::new();
    let mut chars = path.chars().peekable();
    let mut index = false;
    while let Some(c) = chars.next() {
        match c {
            '.' if !index => {
                parts.push((false, std::mem::take(&mut cur)));
            }
            '[' => {
                parts.push((false, std::mem::take(&mut cur)));
                index = true;
            }
            ']' => {
                parts.push((true, std::mem::take(&mut cur)));
                index = false;
                if chars.peek() == Some(&'.') {
                    chars.next();
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        parts.push((false, cur));
    }
    parts.retain(|(i, p)| *i || !p.is_empty());
    let Some((_, first)) = parts.first().cloned() else {
        return super::eval::err("E-NAME", sp, "no name");
    };
    // a name of the program, else of the library (`Int32`)
    let mut v = match ev.read_path(&first) {
        Ok(v) => v,
        Err(e) => match ev.lib_by_name.get(&first).copied() {
            Some(i) => ev.name_value(i)?,
            None => return Err(e),
        },
    };
    for (i, p) in parts.into_iter().skip(1) {
        v = if i {
            let k: i64 = p.trim().parse().map_err(|_| Error::new("E-NAME", sp, format!("`{p}` is not a position")))?;
            // a position from the end, as `xs[-1]` is
            let k = if k < 0 { (ev.list_count(&v, sp)? as i64 + k).max(0) as usize } else { k as usize };
            match ev.list_at(&v, k, sp)? {
                Some(x) => x,
                None => return super::eval::err("E-NAME", sp, format!("the list has no member {k}")),
            }
        } else {
            ev.get_field(v, &p, sp)?
        };
    }
    Ok(v)
}

/// Where a value's history comes from: a `Series` (its `history`, newest first, and its
/// `steps`, newest first) or a `Machine` (its `states` and `steps`, oldest first). One place,
/// so that `Series` replaces `Machine` here alone.
enum HistorySource {
    Series,
    Machine,
}

impl HistorySource {
    fn path_of(&self, path: &str, k: usize) -> String {
        match self {
            HistorySource::Series => format!("{path}.history[{k}]"),
            // `states` oldest first: the `k`th from the end
            HistorySource::Machine => format!("{path}.states[-{}]", k + 1),
        }
    }
}

impl Ev {
    fn fits_library(&mut self, v: &V, name: &str) -> bool {
        let Some(&i) = self.lib_by_name.get(name) else { return false };
        let Ok(s) = self.name_value(i) else { return false };
        matches!(self.fits(v, &s, Span::call_site()), Ok(Fit::Yes))
    }

    fn history_source(&mut self, v: &V) -> R<Option<HistorySource>> {
        let V::Struct(sv) = v else { return Ok(None) };
        // made with the library's `Recurrence` or `EventHandler`: `steps` and `history`, newest
        // first, `history` one longer (the value before any step)
        for name in ["Recurrence", "EventHandler"] {
            if let Some(k) = super::events::library_literal(self, name) {
                if sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == k)) {
                    return Ok(Some(HistorySource::Series));
                }
            }
        }
        if self.lib_by_name.contains_key("Series") && self.fits_library(v, "Series") {
            return Ok(Some(HistorySource::Series));
        }
        if self.fits_library(v, "Machine") {
            return Ok(Some(HistorySource::Machine));
        }
        Ok(None)
    }

    /// The steps of a value's history, newest first, each with its event and the value after
    /// it.
    fn history_values(&mut self, v: &V) -> R<Option<Vec<(V, V)>>> {
        let sp = Span::call_site();
        let Some(src) = self.history_source(v)? else { return Ok(None) };
        let steps = self.get_field(v.clone(), "steps", sp)?;
        let (values, newest_first) = match src {
            HistorySource::Series => (self.get_field(v.clone(), "history", sp)?, true),
            HistorySource::Machine => (self.get_field(v.clone(), "states", sp)?, false),
        };
        let (Some(mut steps), Some(mut values)) = (self.list_items(&steps, sp)?, self.list_items(&values, sp)?) else {
            return Ok(None);
        };
        if !newest_first {
            steps.reverse();
            values.reverse();
        }
        // (the value before any step has no event: `None`)
        if values.len() == steps.len() + 1 {
            steps.push(self.none_value());
        }
        Ok(Some(steps.into_iter().zip(values).collect()))
    }

    fn history_of(&mut self, v: &V) -> R<Option<History>> {
        let sp = Span::call_site();
        let Some(h) = self.history_values(v)? else { return Ok(None) };
        let ask = Ask { level: 2, depth: Some(3), lines: 1000, ..Ask::default() };
        let mut b = Build { ask: &ask, nodes: 0, syms: HashMap::new(), library: false };
        // each step's own fields, written on one line
        let mut texts: Vec<Vec<(String, String)>> = Vec::new();
        for (_, s) in &h {
            let mut fs = Vec::new();
            if let V::Struct(sv) = s {
                let sv = sv.clone();
                for f in self.fields_of_node(&mut b, &sv, "", 3, 2, false, sp) {
                    // whether it changed is decided on the whole value; it is shown as the
                    // view writes it
                    let whole = self
                        .field(&sv, &f.name, sp)
                        .and_then(|x| self.view_text(&x, super::view::Bounds { bounded: false, known: false }, sp))
                        .unwrap_or_default();
                    let t = f.value.line().unwrap_or_else(|| {
                        self.field(&sv, &f.name, sp)
                            .and_then(|x| self.view_text(&x, super::view::Bounds { bounded: true, known: false }, sp))
                            .unwrap_or_else(|_| "…".into())
                    });
                    fs.push((f.name, format!("{t}\u{0}{whole}")));
                }
            }
            texts.push(fs);
        }
        let mut out = Vec::new();
        // how many of the steps after the first changed each field
        let mut changes: HashMap<String, usize> = HashMap::new();
        let mut every: HashSet<String> = HashSet::new();
        for (k, (e, _)) in h.iter().enumerate() {
            let event = self.view_text(e, super::view::Bounds { bounded: true, known: false }, sp).unwrap_or_else(|_| "…".into());
            let older = texts.get(k + 1);
            let mut changed = Vec::new();
            for (f, t) in &texts[k] {
                every.insert(f.clone());
                let was = older.and_then(|o| o.iter().find(|(g, _)| g == f)).map(|(_, w)| w.clone());
                if was.as_ref() != Some(t) {
                    if older.is_some() {
                        *changes.entry(f.clone()).or_default() += 1;
                    }
                    changed.push((f.clone(), t.clone(), was));
                }
            }
            let shown = |t: &String| t.split('\u{0}').next().unwrap_or("").to_string();
            let changed = changed.into_iter().map(|(f, t, w)| (f, shown(&t), w.as_ref().map(shown))).collect();
            out.push(Step { event, changed });
        }
        let steps = h.len().saturating_sub(1);
        let mut unchanged: Vec<String> = every.iter().filter(|f| !changes.contains_key(*f)).cloned().collect();
        let mut always: Vec<String> = every.iter().filter(|f| steps > 1 && changes.get(*f) == Some(&steps)).cloned().collect();
        unchanged.sort();
        always.sort();
        // a field that never changed, or changed at every step, is said once
        for s in &mut out {
            s.changed.retain(|(f, _, _)| !unchanged.contains(f) && !always.contains(f));
        }
        Ok(Some(History { steps: out, unchanged, always }))
    }

    /// `{:#?}` of a value.
    pub(crate) fn pretty_text(&mut self, v: &V, width: usize, span: Span) -> R<String> {
        // every field the view writes is data: nothing is left out for being the library's,
        // and each is printed by its role among the others
        let ask = Ask { level: 3, depth: Some(64), lines: usize::MAX, width, members: usize::MAX, open: vec![] };
        let mut b = Build { ask: &ask, nodes: 0, syms: HashMap::new(), library: true };
        let mut n = self.node_of(&mut b, v, "", 64, span);
        fn unmark(n: &mut Node) {
            match n {
                Node::Struct(fs) => {
                    for f in fs {
                        f.library = false;
                        unmark(&mut f.value);
                    }
                }
                Node::List { items, .. } => items.iter_mut().for_each(unmark),
                _ => {}
            }
        }
        unmark(&mut n);
        fn first_unknown(n: &Node) -> Option<&Node> {
            match n {
                Node::Set { .. } => Some(n),
                Node::Struct(fs) => fs.iter().find_map(|f| first_unknown(&f.value)),
                Node::List { items, .. } => items.iter().find_map(first_unknown),
                _ => None,
            }
        }
        if let Some(Node::Set { waits, .. }) = first_unknown(&n) {
            let m = if waits.is_some() {
                "this is a set of many values when compiling: it follows from a value that arrives while the program runs"
            } else {
                "this is a set of many values, not one value"
            };
            return super::eval::err("E-MANY-VALUES", span, m);
        }
        fn first_never(n: &Node) -> Option<String> {
            match n {
                Node::Never(w) => Some(w.clone()),
                Node::Struct(fs) => fs.iter().find_map(|f| first_never(&f.value)),
                Node::List { items, .. } => items.iter().find_map(first_never),
                _ => None,
            }
        }
        if let Some(w) = first_never(&n) {
            return super::eval::err("E-NEVER", span, format!("this has no value: {w}"));
        }
        Ok(rows_text(&layout(&n, width, false)))
    }

    fn inspect_value(&mut self, path: &str, ask: &Ask) -> R<Inspected> {
        let sp = Span::call_site();
        let v = read_at(self, path)?;
        let syms = self.input_terms();
        let top = path.split(['.', '[']).next().unwrap_or(path).to_string();
        let mut b = Build { ask, nodes: 0, syms, library: ask.level >= 3 };
        // the value's own fields: a list's members, a struct's given and computed fields
        let build_at = |ev: &mut Ev, b: &mut Build, d: usize| -> Node {
            b.nodes = 0;
            let k = ev.kind_of(&v, sp);
            match k {
                Ok(Kind::Struct(sv)) if d > 0 => {
                    let lvl = ask.level.min(2);
                    Node::Struct(ev.fields_of_node(b, &sv, "", d, lvl, false, sp))
                }
                _ => ev.node_of(b, &v, "", d, sp),
            }
        };
        let fits = |n: &Node| layout(n, ask.width, true).len();
        let (node, depth, max_depth, deeper) = match ask.depth {
            Some(d) => {
                let n = build_at(self, &mut b, d.max(1));
                let deeper = (d < MAX_DEPTH && n.folds()).then(|| {
                    let m = build_at(self, &mut b, d + 1);
                    fits(&m).saturating_sub(fits(&n))
                });
                let max = if n.folds() { None } else { Some(d) };
                (n, d.max(1), max, deeper)
            }
            None => {
                let mut best = build_at(self, &mut b, 1);
                let mut d = 1;
                let mut max = None;
                let mut deeper = None;
                loop {
                    if !best.folds() {
                        max = Some(d);
                        break;
                    }
                    if d >= MAX_DEPTH {
                        break;
                    }
                    let next = build_at(self, &mut b, d + 1);
                    let (lines, before) = (fits(&next), fits(&best));
                    if lines > ask.lines || next.count() > MAX_NODES {
                        deeper = Some(lines.saturating_sub(before));
                        break;
                    }
                    best = next;
                    d += 1;
                }
                (best, d, max, deeper)
            }
        };
        let mut node = node;
        let syms = std::mem::take(&mut b.syms);
        let waited = fill_waits(self, &mut node, &syms);
        let rows = layout(&node, ask.width, true);
        // whether it is known: no set and no value waiting anywhere printed
        fn unknown(n: &Node, out: &mut Vec<String>) -> bool {
            match n {
                Node::Set { waits: Some(waits), .. } => {
                    for w in waits.iter() {
                        if !out.contains(w) {
                            out.push(w.clone());
                        }
                    }
                    true
                }
                Node::Struct(fs) => fs.iter().fold(false, |a, f| unknown(&f.value, out) | a),
                Node::List { items, .. } => items.iter().fold(false, |a, x| unknown(x, out) | a),
                _ => false,
            }
        }
        let mut waits_for = Vec::new();
        let known = !unknown(&node, &mut waits_for) && !matches!(node, Node::Set { .. });
        // the header names the inputs of its own that it waits for, else whatever it waits for
        let inputs: Vec<String> = match &node {
            Node::Struct(fs) => fs.iter().filter(|f| f.role == Role::Input).map(|f| f.name.clone()).collect(),
            _ => vec![],
        };
        let own: Vec<String> = waited.iter().filter(|w| inputs.contains(w)).cloned().collect();
        waits_for = if own.is_empty() { waited } else { own };
        let sets = if path == top { self.narrowed_names(&top) } else { vec![] };
        // the counts of each level
        let (kind, _) = self.value_shape(&v);
        let mut counts = [0usize; 4];
        let mut library = Vec::new();
        let lib_struct = match self.kind_of(&v, sp) {
            Ok(Kind::Struct(sv)) => Some(sv),
            Ok(Kind::List(l)) => self.list_written_view(&l, sp).ok().flatten(),
            _ => None,
        };
        match self.kind_of(&v, sp) {
            Ok(Kind::Struct(sv)) => {
                for f in data_fields(&sv) {
                    let lib = self.writer_of(&sv, &f).map_or(Self::provided_field(&sv, &f), |(_, file)| file != InFile::Program);
                    if lib {
                        counts[2] += 1;
                    } else if self.field_is_given(&sv, &f) {
                        counts[0] += 1;
                    } else {
                        counts[1] += 1;
                    }
                }
            }
            Ok(Kind::List(_)) => {
                counts[0] = match &node {
                    Node::List { items, len, .. } => len.unwrap_or(items.len()),
                    _ => 0,
                };
            }
            _ => {}
        }
        if let (Some(sv), true) = (&lib_struct, matches!(self.kind_of(&v, sp), Ok(Kind::List(_)))) {
            counts[2] = data_fields(sv).iter().filter(|f| self.writer_of(sv, f).is_some_and(|(_, file)| file != InFile::Program)).count();
        }
        // the library's fields, by the library struct that writes them (level 3)
        if ask.level >= 3 {
            if let Some(sv) = &lib_struct {
                let mut lb = Build { ask, nodes: 0, syms: HashMap::new(), library: true };
                let fs = self.fields_of_node(&mut lb, sv, "", depth.max(1), 3, true, sp);
                for f in fs {
                    let by = f.written.clone().unwrap_or(Place { file: "the compiler".into(), line: 0, owner: None });
                    let at = match library.iter().position(|g: &Group| g.by.owner == by.owner && g.by.file == by.file) {
                        Some(i) => i,
                        None => {
                            // the group's place is its struct's first line
                            let line = tops_line(&by);
                            library.push(Group { by: Place { line, ..by.clone() }, fields: vec![], no_value: vec![], rows: vec![] });
                            library.len() - 1
                        }
                    };
                    match &f.value {
                        Node::Never(why) => library[at].no_value.push((f.name.clone(), why.clone())),
                        _ => library[at].fields.push(f),
                    }
                }
            }
            // a number's, a text's, a Bool's fields: the operators' struct, and those no file
            // of the library writes yet
            if lib_struct.is_none() {
                if let Some((_, fs)) = super::library::KIND_FIELDS.iter().find(|(k, _)| *k == kind) {
                    let mut given = Group { by: Place { file: "the compiler".into(), line: 0, owner: None }, fields: vec![], no_value: vec![], rows: vec![] };
                    let mut ops: Option<Group> = None;
                    for f in fs.iter() {
                        if let Some(home) = super::library::operator_home(kind, f) {
                            let g = ops.get_or_insert_with(|| {
                                let line = lib_line(home);
                                Group { by: self.written_place(InFile::Library, line), fields: vec![], no_value: vec![], rows: vec![] }
                            });
                            g.no_value.push((f.to_string(), String::new()));
                            continue;
                        }
                        if super::view::NOTATION.contains(f) {
                            given.no_value.push((f.to_string(), "not written in the library yet: the compiler gives it".into()));
                            continue;
                        }
                        match self.get_field(v.clone(), f, sp) {
                            Ok(x) if !matches!(v, V::Ty(_) | V::Num(_) | V::Res(..)) => {
                                let value = self.node_of(&mut b, &x, f, 1, sp);
                                given.fields.push(Field { name: f.to_string(), role: Role::Computed, formula: None, written: None, library: true, value, sets: vec![] });
                            }
                            _ => given.no_value.push((f.to_string(), "not written in the library yet: the compiler gives it".into())),
                        }
                    }
                    counts[2] = given.fields.len() + given.no_value.len() + ops.as_ref().map_or(0, |g| g.no_value.len());
                    if let Some(g) = ops {
                        library.push(g);
                    }
                    given.by.owner = Some("not written in the library yet".into());
                    library.push(given);
                }
            }
            for g in &mut library {
                if g.fields.is_empty() {
                    continue;
                }
                let n = Node::Struct(g.fields.clone());
                let mut rows = layout(&n, ask.width, true);
                // (the braces are the card's group, not a value)
                if rows.len() >= 2 {
                    rows.remove(0);
                    rows.pop();
                }
                for r in &mut rows {
                    r.indent = r.indent.saturating_sub(1);
                    r.divider = None;
                }
                g.rows = rows;
            }
        } else if lib_struct.is_none() {
            if let Some((_, fs)) = super::library::KIND_FIELDS.iter().find(|(k, _)| *k == kind) {
                counts[2] = fs.len();
            }
        }
        // the library's named sets the value is in, and the structures whose laws hold of it
        let mut prelude_sets = Vec::new();
        let mut laws = Vec::new();
        if ask.level >= 3 {
            self.prelude_sets(&v, &mut prelude_sets, &mut laws);
        }
        // works with: the notation fields it has, and those it lacks
        let (works_with, lacks) = self.works_with(&v, kind);
        // all: what the compiler knows about the value
        let mut about = Vec::new();
        if ask.level >= 4 {
            about.push(("set (:type)".into(), self.set_text(&v, 0)));
            about.push(("graph".into(), self.get_field(v.clone(), "graph", sp).ok().and_then(|g| self.view_text(&g, super::view::Bounds { bounded: true, known: false }, sp).ok()).unwrap_or_else(|| "—".into())));
            let rules: Vec<String> = match &v {
                V::Struct(sv) => sv
                    .pieces
                    .iter()
                    .filter_map(|p| match p {
                        Piece::Rule(r) => Some(format!("{} (line {})", r.owner.clone().unwrap_or_else(|| "a rule".into()), r.span.start().line)),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            };
            about.push(("rules".into(), if rules.is_empty() { "none apply".into() } else { rules.join(", ") }));
        }
        counts[3] = 4;
        let definition = match (&v, path == top) {
            (_, true) if !known => self.definition_text(&top),
            _ => None,
        };
        let narrows = if path == top { self.narrowed_names(&top) } else { vec![] };
        Ok(Inspected {
            value: node,
            rows,
            depth,
            max_depth,
            deeper_lines: deeper,
            known,
            waits_for,
            sets,
            counts,
            library,
            prelude_sets,
            laws,
            works_with,
            lacks,
            about,
            definition,
            narrows,
        })
    }

    /// The library's named sets `v` is in, of those written as a choice of sets (`Addable:
    /// Numeric | { add: Operator }`, `List: Empty | Cons`); and the library's structures (the
    /// definitions that narrow `Equivalence` and that nothing narrows: `integers`), each with
    /// the families it names, to ask whether the value is among those it `has`.
    fn prelude_sets(&mut self, v: &V, out: &mut Vec<String>, laws: &mut Vec<(String, Vec<String>, Place)>) {
        let sp = Span::call_site();
        let mut names: Vec<(usize, String)> = self.lib_by_name.iter().map(|(n, &i)| (i, n.clone())).collect();
        names.sort();
        let g = graphlang_lines();
        // what each of the library's definitions narrows, and what is narrowed by another
        let mut narrows: HashMap<String, Vec<String>> = HashMap::new();
        for (_, n) in &names {
            narrows.insert(n.clone(), self.narrowed_names(n));
        }
        let narrowed: HashSet<&String> = narrows.values().flatten().collect();
        let reaches = |from: &str, to: &str| -> bool {
            let mut stack = vec![from.to_string()];
            let mut seen = HashSet::new();
            while let Some(n) = stack.pop() {
                if n == to {
                    return true;
                }
                if seen.insert(n.clone()) {
                    stack.extend(narrows.get(&n).cloned().unwrap_or_default());
                }
            }
            false
        };
        let mut structures = Vec::new();
        let mut choices = Vec::new();
        for (i, n) in &names {
            let d = self.defs[*i].clone();
            // the library's own file (`graphlang.graph`), not the event system's
            if d.span.start().line > g {
                continue;
            }
            let Some(super::eval::Source::Stmt(st)) = d.sources.first() else { continue };
            if matches!(st.right.kind, ast::ExprKind::Binary { op: ast::BinOp::Either, .. }) {
                choices.push(*i);
            } else if n != "Equivalence" && !narrowed.contains(n) && reaches(n, "Equivalence") {
                structures.push((*i, n.clone()));
            }
        }
        for i in choices {
            let Ok(s) = self.name_value(i) else { continue };
            if matches!(self.fits(v, &s, sp), Ok(Fit::Yes)) {
                out.push(self.defs[i].name.clone());
            }
        }
        for (i, n) in structures {
            let families = narrows.get(&n).cloned().unwrap_or_default();
            let _ = i;
            laws.push((n.clone(), families, self.written_place(InFile::Library, lib_line(&n))));
        }
    }

    /// The notation fields a value has (symbol, field, where written: `None` for what the
    /// compiler gives), and the symbols it lacks with why.
    fn works_with(&mut self, v: &V, kind: &str) -> (Vec<(String, String, Option<Place>)>, Vec<(String, String)>) {
        let sp = Span::call_site();
        let mut has = Vec::new();
        let mut lacks = Vec::new();
        let names = self.known_field_names(v);
        for (f, sym) in SYMBOLS {
            let place = match v {
                V::Struct(sv) => self.writer_of(sv, f).map(|(st, file)| self.written_place(file, st.span.start().line)),
                _ => super::library::operator_home(kind, f).map(|home| self.written_place(InFile::Library, lib_line(home))),
            };
            // every value is written by `{:?}`: the view, when it gives no `repr`
            let present = f == "repr" || names.iter().any(|n| n == f);
            if present {
                // a list compares member by member: only when its members have the field
                if kind == "list" && matches!(f, "eq" | "cmp") {
                    if let Ok(Some(first)) = self.list_at(v, 0, sp) {
                        let mk = self.value_shape(&first).0;
                        let member_has = mk != "struct" || self.known_field_names(&first).iter().any(|n| n == f);
                        if !member_has {
                            lacks.push((sym.to_string(), format!("{sym} compares member by member: these members have no {f}")));
                            continue;
                        }
                    }
                }
                has.push((sym.to_string(), f.to_string(), place));
            } else if matches!(f, "add" | "eq") && kind == "struct" {
                lacks.push((sym.to_string(), format!("it has no {f}")));
            }
        }
        (has, lacks)
    }
}

/// The first line of the top-level statement a place is in: its owner's.
fn tops_line(p: &Place) -> usize {
    let g = graphlang_lines();
    let (text, off) = match p.file.as_str() {
        "graphlang.graph" => (super::library::LIBRARY_SOURCE, 0),
        "events.graph" => (super::library::LIBRARY_SOURCE, g),
        "parse.graph" => (super::library::LIBRARY_SOURCE, parse_graph_line()),
        "tooling.graph" => (super::library::LIBRARY_SOURCE, tooling_graph_line()),
        _ => return p.line,
    };
    tops_of(text)
        .iter()
        .find(|(a, b, n)| Some(n) == p.owner.as_ref() && *a <= p.line + off && p.line + off <= *b)
        .map_or(p.line, |(a, _, _)| a - off)
}

/// The line of the library where a name is defined.
fn lib_line(name: &str) -> usize {
    tops_of(super::library::LIBRARY_SOURCE).iter().find(|(_, _, n)| n == name).map_or(0, |(a, _, _)| *a)
}

/// The inputs each value not known waits for, filled in on the tree printed: what its term
/// is made from, as far as the values printed beside it (`volts`, `cal`), or the program's
/// names whose value arrives while it runs.
fn fill_waits(ev: &mut Ev, n: &mut Node, syms: &HashMap<crate::value::TermId, String>) -> Vec<String> {
    fn terms(n: &Node, path: &str, out: &mut HashMap<crate::value::TermId, String>) {
        match n {
            Node::Set { term: Some(t), .. } => {
                out.entry(*t).or_insert_with(|| path.to_string());
            }
            Node::Struct(fs) => {
                for f in fs {
                    let p = if path.is_empty() { f.name.clone() } else { format!("{path}.{}", f.name) };
                    terms(&f.value, &p, out);
                }
            }
            Node::List { items, .. } => {
                for (k, x) in items.iter().enumerate() {
                    terms(x, &format!("{path}[{k}]"), out);
                }
            }
            _ => {}
        }
    }
    let mut named = HashMap::new();
    terms(n, "", &mut named);
    let mut all = Vec::new();
    fn fill(ev: &mut Ev, n: &mut Node, path: &str, named: &HashMap<crate::value::TermId, String>, syms: &HashMap<crate::value::TermId, String>, all: &mut Vec<String>) {
        match n {
            Node::Set { waits: Some(w), term: Some(t), .. } => {
                let mut stack = vec![*t];
                let mut seen = HashSet::new();
                while let Some(x) = stack.pop() {
                    if !seen.insert(x) || seen.len() > 4000 {
                        continue;
                    }
                    if x != *t {
                        if let Some(p) = named.get(&x) {
                            if p != path {
                                let first = p.split(['.', '[']).next().unwrap_or(p).to_string();
                                let own = path.split(['.', '[']).next().unwrap_or(path);
                                // a value beside it in the same struct is named by its field
                                let name = if first == own { p.rsplit('.').next().unwrap_or(p).to_string() } else { first };
                                if !w.contains(&name) {
                                    w.push(name);
                                }
                                continue;
                            }
                        }
                    }
                    if let Some(name) = syms.get(&x) {
                        if !w.contains(name) {
                            w.push(name.clone());
                        }
                        continue;
                    }
                    stack.extend(ev.cx.terms[x as usize].children());
                }
                for x in w.iter() {
                    if !all.contains(x) {
                        all.push(x.clone());
                    }
                }
            }
            Node::Struct(fs) => {
                for f in fs.iter_mut() {
                    let p = if path.is_empty() { f.name.clone() } else { format!("{path}.{}", f.name) };
                    fill(ev, &mut f.value, &p, named, syms, all);
                }
            }
            Node::List { items, .. } => {
                for (k, x) in items.iter_mut().enumerate() {
                    fill(ev, x, &format!("{path}[{k}]"), named, syms, all);
                }
            }
            _ => {}
        }
    }
    fill(ev, n, "", &named, syms, &mut all);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compile(src: &str) -> BookProgram {
        crate::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn given_then_computed() {
        let p = compile("Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\n");
        let i = p.inspect("kitchen", &Ask::default()).unwrap();
        let rows: Vec<String> = i.rows.iter().map(|r| format!("{}{}", r.key.clone().map(|k| k + ": ").unwrap_or_default(), r.text)).collect();
        assert_eq!(rows, vec!["{", "h: 4", "w: 3", "area: 12", "}"], "{:#?}", i.rows);
        let area = i.rows[3].field.as_ref().unwrap();
        assert_eq!(area.role, Role::Computed);
        assert_eq!(area.formula.as_deref(), Some("w * h"));
        assert_eq!(i.rows[3].divider, Some("computed"));
        assert!(i.known);
        assert_eq!(i.counts[..3], [2, 1, 0]);
        assert_eq!(p.pretty("kitchen", 80).unwrap(), "{\n    h: 4,\n    w: 3,\n    area: 12,\n}");
    }
}

#[cfg(test)]
mod look {
    use super::*;

    fn show(src: &str, path: &str, ask: &Ask) {
        let p = crate::Source::text(src).evaluate().unwrap_or_else(|e| panic!("{e}"));
        match p.inspect(path, ask) {
            Ok(i) => {
                eprintln!("== {path}: depth {} of {:?} (+{:?}) known {} waits {:?} sets {:?} counts {:?}", i.depth, i.max_depth, i.deeper_lines, i.known, i.waits_for, i.sets, i.counts);
                for r in &i.rows {
                    eprintln!("{}{}{}{}{}  {}", "  ".repeat(r.indent), r.pos.map(|p| format!("[{p}] ")).unwrap_or_default(), r.key.clone().map(|k| k + ": ").unwrap_or_default(), r.text, r.fold.as_ref().map(|f| format!("{f:?}")).unwrap_or_default(),
                        r.field.as_ref().map(|f| format!("<{} {:?} {:?} lib={} sets={:?} waits={:?}> {}", f.role.name(), f.formula, f.written, f.library, f.sets, f.waits, r.divider.unwrap_or(""))).unwrap_or_default());
                }
                for g in &i.library {
                    eprintln!("-- library {:?}: no value {:?}", g.by, g.no_value);
                    for r in &g.rows {
                        eprintln!("   {}{}{}{}", "  ".repeat(r.indent), r.key.clone().map(|k| k + ": ").unwrap_or_default(), r.text, r.fold.as_ref().map(|f| format!("{f:?}")).unwrap_or_default());
                    }
                }
                eprintln!("prelude sets {:?} laws {:?}", i.prelude_sets, i.laws);
                eprintln!("works with {:?} lacks {:?}", i.works_with.iter().map(|w| (&w.0, &w.2)).collect::<Vec<_>>(), i.lacks);
                eprintln!("about {:?} def {:?} narrows {:?}", i.about, i.definition, i.narrows);
                if let Ok(Some(h)) = p.history(path) {
                    eprintln!("history {:#?}", h);
                }
            }
            Err(e) => eprintln!("== {path}: ERR {e}"),
        }
    }

    #[test]
    #[ignore = "a look at what the card prints"]
    fn look() {
        let tour = "Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\nwide: Room: { w: 10 };\nhall: wide: { h: 2 };\npx: 3;\nsquares: [n * n for n in 0..];\nfirst100: squares[..100];\n";
        let l3 = Ask { level: 3, ..Ask::default() };
        let l4 = Ask { level: 4, ..Ask::default() };
        {
            let p = crate::Source::text("n: Int32;\nm: n + 1;\n").evaluate().unwrap();
            eprintln!("STEPS {:?}", p.steps("m"));
            let i = p.inspect("m", &Ask::default()).unwrap();
            eprintln!("M {:?} {:?} {:?}", i.waits_for, i.known, i.value);
        }
        show(tour, "kitchen", &l4);
        show(tour, "Room", &Ask::default());
        show(tour, "wide", &Ask::default());
        show(tour, "px", &l3);
        show(tour, "first100", &l3);
        show(tour, "squares", &Ask { members: 30, ..Ask::default() });
        let cal = "Calibration: { offset: Int, gain: Rational };\ncalibration: [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }];\nchannel: { cal: Calibration, count: Float64, volts: (count - cal.offset) * cal.gain, half: volts / 2.0.float };\n";
        show(cal, "calibration", &l3);
        show(cal, "channel", &Ask::default());
        let th = "SetTarget: { id, value: Int32 };\nMeasured:  { id, value: Int32 };\nThermostat: Machine: {\n    on: [SetTarget, Measured],\n    { target: Int32, temperature: Int32 }: match event {\n        Init         => { target: 20, temperature: 18 },\n        t: SetTarget => { ..before, target: t.value },\n        m: Measured  => { ..before, temperature: m.value },\n    },\n    heating: temperature < target,\n};\ncheck: Thermostat: { events_in: [SetTarget: { value: 22 }, Measured:  { value: 23 }] };\n";
        show(th, "check", &Ask::default());
        show(th, "check", &l3);
        show("Vec2: { x: Rational, y: Rational, add: { left: Vec2, right: Vec2, value: Vec2: { x: left.x + right.x, y: left.y + right.y } } };\np: Vec2: { x: 1, y: 2 };\n", "p", &l3);
        eprintln!("{}", crate::Source::text(cal).evaluate().unwrap().pretty("calibration", 80).unwrap());
        eprintln!("{}", crate::Source::text(tour).evaluate().unwrap().pretty("first100", 80).unwrap());
    }
}
