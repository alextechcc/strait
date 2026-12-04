//! The program's text as data: the parser's tree (`ast`) as values of the prelude's syntax
//! forms (`SyntaxFile`, `SyntaxStatement`, `SyntaxOp`, …; `graphlang.graph`, DESIGN_TYPES §6),
//! and back.
//!
//! - [`file_data`] / [`text_data`]: a parsed program (or a text, parsed here) as a
//!   `SyntaxFile`, kept as [`Data`]. [`Data::text`] writes it in the language
//!   (`SyntaxFile: { path: "…", statements: [SyntaxStatement: { … }, …], … }`), so a program
//!   can hold it.
//! - [`program_of`]: the other way, the statements a `SyntaxFile`'s data says, as the
//!   parser's items, each node at the place the data says (`SyntaxFile`'s `program`, which the
//!   compiler works out from them).
//!
//! Every kind of node of the tree has a form (the `match`es here are total); [`FORMS`] lists
//! each form's fields, and a test of the compiler checks it against the prelude's forms,
//! both ways. Places are counted from their statement's `at` (decided D): a statement's `at` as
//! the places of what holds it are (in the file, at the top of a file), every place in it from
//! `at`. A position is its line and its column, each from 1, the column in chars; counted from
//! `at`, `line` is how many lines after `at` and, on `at`'s own line, `col` how many chars after
//! it (on a later line it is the column itself).
//!
//! What the tree has that is not in the data: the walk a list with a `..` before its end is
//! short for (`ExprKind::Concat`'s `walk`), made again from the parts as the parser makes it;
//! an `extern`'s Rust tokens, kept as their text; and the place of the operator of a prefix
//! (it starts where the node starts).

use super::ast::*;
use proc_macro2::{Span, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};

/// A position: line and column, each counted from 1 in a file (the column in chars), or
/// counted from a statement's `at` (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

impl Pos {
    /// This position, counted from `at` (itself counted as `at` is): counted as `at` is.
    pub fn from(self, at: Pos) -> Pos {
        if self.line == 0 {
            Pos { line: at.line, col: at.col + self.col }
        } else {
            Pos { line: at.line + self.line, col: self.col }
        }
    }
    /// This position (counted as `at` is), counted from `at`; `None` when it is before `at`.
    pub fn counted_from(self, at: Pos) -> Option<Pos> {
        if self.line == at.line {
            (self.col >= at.col).then(|| Pos { line: 0, col: self.col - at.col })
        } else {
            (self.line > at.line).then(|| Pos { line: self.line - at.line, col: self.col })
        }
    }
}

/// A value of one of the prelude's syntax forms, as the converter keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Data {
    /// A value of one of the forms (`SyntaxOp`): the form's name and its fields, in the
    /// order `FORMS` lists them.
    Node(&'static str, Vec<(&'static str, Data)>),
    /// A `SyntaxPos`.
    Pos(Pos),
    /// A `SyntaxPlace`: `lo`, `hi`.
    Place(Pos, Pos),
    Text(String),
    Count(u32),
    Bool(bool),
    /// `None`.
    None,
    List(Vec<Data>),
}

/// What a field of a form holds, where the value alone does not say it: a `SyntaxPos`, a
/// `SyntaxPlace`, or anything else (a node, a text, a number, a Bool, `None` or a list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Pos,
    Place,
    Value,
}

use Holds::{Place as P, Pos as A, Value as V};

/// Every syntax form that has an `id` (the prelude's `Syntax…` without `Syntax`) (the kinds of node, and what a file holds), each
/// with its fields but `id`, in the order the prelude writes them.
pub const FORMS: &[(&str, &[(&str, Holds)])] = &[
    ("Statement", &[("at", A), ("left", V), ("right", V), ("doc", V), ("place", P)]),
    ("Inclusion", &[("at", A), ("files", V), ("as_name", V), ("place", P)]),
    ("RustPath", &[("text", V), ("place", P)]),
    ("ExternType", &[("at", A), ("name", V), ("path", V), ("place", P)]),
    ("ExternRustFn", &[("at", A), ("name", V), ("inputs", V), ("output", V), ("path", V), ("place", P)]),
    ("Name", &[("name", V), ("place", P)]),
    ("Numeral", &[("text", V), ("suffix", V), ("place", P)]),
    ("Quoted", &[("text", V), ("place", P)]),
    ("Regex", &[("source", V), ("place", P)]),
    ("Truth", &[("holds", V), ("place", P)]),
    ("Outer", &[("name", V), ("up", V), ("place", P)]),
    ("Anything", &[("place", P)]),
    ("Nothing", &[("place", P)]),
    ("Identity", &[("shown", V), ("field", V), ("place", P)]),
    ("FieldName", &[("name", V), ("place", P)]),
    ("Field", &[("base", V), ("name", V), ("place", P)]),
    ("Index", &[("base", V), ("index", V), ("place", P)]),
    ("Slice", &[("base", V), ("from", V), ("to", V), ("place", P)]),
    ("Range", &[("from", V), ("to", V), ("place", P)]),
    ("Prefixed", &[("op", V), ("operand", V), ("place", P)]),
    ("Section", &[("test", V), ("place", P)]),
    ("Subject", &[("place", P)]),
    ("PatternTest", &[("value", V), ("pattern", V), ("place", P)]),
    ("Op", &[("op", V), ("left", V), ("right", V), ("op_place", P), ("place", P)]),
    ("List", &[("items", V), ("place", P)]),
    ("Spread", &[("list", V)]),
    ("Repeated", &[("group", V), ("count", V), ("place", P)]),
    ("Braces", &[("statements", V), ("place", P)]),
    ("Copy", &[("from", V), ("place", P)]),
    ("Rule", &[("key", V), ("value", V), ("doc", V), ("after_name", V), ("place", P)]),
    ("Walk", &[("body", V), ("braces", V), ("clauses", V), ("place", P)]),
    ("Clause", &[("pattern", V), ("list", V), ("narrows", V), ("member", V), ("place", P)]),
    ("Match", &[("subject", V), ("arms", V), ("place", P)]),
    ("Arm", &[("pattern", V), ("result", V), ("place", P)]),
    ("Unparsed", &[("text", V), ("place", P)]),
    ("Narrowed", &[("pattern", V), ("set", V), ("place", P)]),
    ("ListPattern", &[("items", V), ("place", P)]),
    ("StructPattern", &[("field_patterns", V), ("place", P)]),
    ("FieldPattern", &[("field", V), ("pattern", V), ("place", P)]),
    ("Fix", &[("place", P), ("text", V), ("insert", V), ("remove_comma", V)]),
    ("Diagnostic", &[
        ("code", V), ("message", V), ("place", P), ("severity", V), ("because", V), ("help", V), ("fixes", V),
    ]),
    ("Silence", &[("ids", V), ("line", V), ("at", P), ("alone", V)]),
    ("File", &[("path", V), ("doc", V), ("statements", V), ("silences", V), ("errors", V)]),
];

/// The syntax forms with no `id`, each with its fields: a position and a place.
pub const PLAIN_FORMS: &[(&str, &[&str])] = &[("Pos", &["line", "col"]), ("Place", &["lo", "hi"])];

/// The unions of the syntax forms, each with its alternatives in order (`SyntaxExpr.any_of`, …). The
/// alternatives of `Pattern` after its own are those of `Expr`.
pub const UNIONS: &[(&str, &[&str])] = &[
    ("Item", &["Statement", "Inclusion", "ExternType", "ExternRustFn"]),
    (
        "Expr",
        &[
            "Name", "Numeral", "Quoted", "Regex", "Truth", "Outer", "Anything", "Nothing", "Identity",
            "FieldName", "Field", "Index", "Slice", "Range", "Prefixed", "Section", "Subject",
            "PatternTest", "Op", "List", "Repeated", "Braces", "Walk", "Match", "Unparsed",
        ],
    ),
    ("Pattern", &["Narrowed", "ListPattern", "StructPattern"]),
];

/// The tags of the syntax forms (`severity`): `Error`, `Warning`.
pub const TAGS: &[&str] = &["Error", "Warning"];

/// The fields of a form, by its name.
pub fn form_fields(form: &str) -> Option<&'static [(&'static str, Holds)]> {
    FORMS.iter().find(|(f, _)| *f == form).map(|(_, fs)| *fs)
}

/// The form's own name, as `FORMS` keeps it.
pub fn form_name(form: &str) -> Option<&'static str> {
    FORMS.iter().find(|(f, _)| *f == form).map(|(f, _)| *f)
}

// ------------------------------------------------------------------ the tree as data

fn abs(lc: proc_macro2::LineColumn) -> Pos {
    Pos { line: lc.line as u32, col: lc.column as u32 + 1 }
}

/// The tree as data: what holds the places of the statement being written.
struct Enc {
    /// The `at` of each statement around, counted in the file.
    ats: Vec<Pos>,
}

type ER<T> = Result<T, String>;

fn node(form: &'static str, fields: Vec<(&'static str, Data)>) -> Data {
    debug_assert!(
        form_fields(form).is_some_and(|fs| fs.len() == fields.len()
            && fs.iter().zip(&fields).all(|((a, _), (b, _))| a == b)),
        "{form}: fields as FORMS lists them"
    );
    Data::Node(form, fields)
}

fn text(s: &str) -> Data {
    Data::Text(s.to_string())
}

fn opt<T>(x: Option<T>, f: impl FnOnce(T) -> ER<Data>) -> ER<Data> {
    match x {
        Some(x) => f(x),
        None => Ok(Data::None),
    }
}

fn opt_text(x: &Option<String>) -> Data {
    x.as_deref().map_or(Data::None, text)
}

impl Enc {
    /// A position of the file, counted from the `at` of the statement around (as it is, at
    /// the top of a file).
    fn pos(&self, p: Pos) -> ER<Pos> {
        match self.ats.last() {
            None => Ok(p),
            Some(at) => p
                .counted_from(*at)
                .ok_or_else(|| format!("a place at {}:{} is before its statement's start {}:{}", p.line, p.col, at.line, at.col)),
        }
    }
    fn place(&self, span: Span) -> ER<Data> {
        Ok(Data::Place(self.pos(abs(span.start()))?, self.pos(abs(span.end()))?))
    }
    /// A statement or an item: its `at` as the places around are counted, then what is in
    /// it, counted from `at`.
    fn with_at<T>(&mut self, span: Span, f: impl FnOnce(&mut Enc) -> ER<T>) -> ER<(Data, T)> {
        let at = abs(span.start());
        let rel = self.pos(at)?;
        self.ats.push(at);
        let r = f(self);
        self.ats.pop();
        Ok((Data::Pos(rel), r?))
    }

    fn name(&self, n: &Name) -> ER<Data> {
        Ok(node("Name", vec![("name", text(&n.name)), ("place", self.place(n.span)?)]))
    }

    fn item(&mut self, it: &Item) -> ER<Data> {
        match it {
            Item::Statement(s) => self.statement(s),
            Item::Include(i) => {
                let (at, fields) = self.with_at(i.span, |e| {
                    let mut files = vec![node("Quoted", vec![("text", text(&i.file)), ("place", e.place(i.file_span)?)])];
                    for (f, sp) in &i.more {
                        files.push(node("Quoted", vec![("text", text(f)), ("place", e.place(*sp)?)]));
                    }
                    Ok(vec![
                        ("files", Data::List(files)),
                        ("as_name", opt(i.as_name.as_ref(), |n| e.name(n))?),
                        ("place", e.place(i.span)?),
                    ])
                })?;
                Ok(node("Inclusion", [vec![("at", at)], fields].concat()))
            }
            Item::ExternType(x) => {
                let (at, fields) = self.with_at(x.span, |e| {
                    Ok(vec![
                        ("name", e.name(&x.name)?),
                        ("path", opt(x.path.as_ref(), |p| e.rust_path(p))?),
                        ("place", e.place(x.span)?),
                    ])
                })?;
                Ok(node("ExternType", [vec![("at", at)], fields].concat()))
            }
            Item::ExternRustFn(x) => {
                let (at, fields) = self.with_at(x.span, |e| {
                    Ok(vec![
                        ("name", e.name(&x.name)?),
                        ("inputs", Data::List(x.inputs.iter().map(|i| e.expr(i)).collect::<ER<_>>()?)),
                        ("output", e.expr(&x.output)?),
                        ("path", opt(x.path.as_ref(), |p| e.rust_path(p))?),
                        ("place", e.place(x.span)?),
                    ])
                })?;
                Ok(node("ExternRustFn", [vec![("at", at)], fields].concat()))
            }
            // made by the compiler when it reads an included file, never written
            Item::Scope(_) => Err("an included file's scope is made by the compiler, not written: convert the program before `include` reads its files".into()),
        }
    }

    fn rust_path(&self, p: &RustPath) -> ER<Data> {
        Ok(node("RustPath", vec![("text", text(&p.text)), ("place", self.place(p.span)?)]))
    }

    fn statement(&mut self, s: &Statement) -> ER<Data> {
        let (at, fields) = self.with_at(s.span, |e| {
            Ok(vec![
                ("left", e.left(&s.left)?),
                ("right", e.expr(&s.right)?),
                ("doc", opt_text(&s.doc)),
                ("place", e.place(s.span)?),
            ])
        })?;
        Ok(node("Statement", [vec![("at", at)], fields].concat()))
    }

    fn left(&mut self, l: &Left) -> ER<Data> {
        match l {
            Left::Pattern(p) => {
                if let PatternKind::Test(_) = p.kind {
                    return Err("the left of a statement is a pattern that takes a value apart, or a condition: never a test".into());
                }
                self.pattern(p)
            }
            Left::Condition(e) => {
                if matches!(e.kind, ExprKind::Name(_) | ExprKind::Any) {
                    return Err("a condition on the left of a statement is never a name or `_`".into());
                }
                self.expr(e)
            }
        }
    }

    fn pattern(&mut self, p: &Pattern) -> ER<Data> {
        let place = self.place(p.span)?;
        Ok(match &p.kind {
            PatternKind::Name(n) => self.name(n)?,
            PatternKind::Any => node("Anything", vec![("place", place)]),
            PatternKind::Within { pattern, set } => node(
                "Narrowed",
                vec![("pattern", self.pattern(pattern)?), ("set", self.expr(set)?), ("place", place)],
            ),
            PatternKind::List { items, rest } => {
                let mut out: Vec<Data> = items.iter().map(|i| self.pattern(i)).collect::<ER<_>>()?;
                if let Some(r) = rest {
                    out.push(node("Spread", vec![("list", self.pattern(r)?)]));
                }
                node("ListPattern", vec![("items", Data::List(out)), ("place", place)])
            }
            PatternKind::Seq { parts } => {
                let out = parts
                    .iter()
                    .map(|pt| match pt {
                        Part::One(x) => self.pattern(x),
                        Part::Spread(x) => Ok(node("Spread", vec![("list", self.pattern(x)?)])),
                    })
                    .collect::<ER<_>>()?;
                node("ListPattern", vec![("items", Data::List(out)), ("place", place)])
            }
            PatternKind::Struct { fields } => {
                let fs = fields
                    .iter()
                    .map(|f| {
                        Ok(node(
                            "FieldPattern",
                            vec![("field", self.name(&f.field)?), ("pattern", self.pattern(&f.pattern)?), ("place", self.place(f.span)?)],
                        ))
                    })
                    .collect::<ER<_>>()?;
                node("StructPattern", vec![("field_patterns", Data::List(fs)), ("place", place)])
            }
            PatternKind::Test(e) => {
                if matches!(e.kind, ExprKind::Name(_) | ExprKind::Any) {
                    return Err("a test in a pattern is never a name or `_` (those take a value apart)".into());
                }
                if e.span.start() != p.span.start() || e.span.end() != p.span.end() {
                    return Err("a test's place is its pattern's".into());
                }
                self.expr(e)?
            }
        })
    }

    fn exprs(&mut self, xs: &[Expr]) -> ER<Data> {
        Ok(Data::List(xs.iter().map(|x| self.expr(x)).collect::<ER<_>>()?))
    }

    fn expr(&mut self, x: &Expr) -> ER<Data> {
        let place = self.place(x.span)?;
        let boxed = |e: &mut Enc, b: &Option<Box<Expr>>| opt(b.as_deref(), |b| e.expr(b));
        Ok(match &x.kind {
            ExprKind::Number(n) => node(
                "Numeral",
                vec![("text", text(&n.text)), ("suffix", opt(n.suffix.as_ref(), |s| self.name(s))?), ("place", place)],
            ),
            ExprKind::Text(t) => node("Quoted", vec![("text", text(t)), ("place", place)]),
            ExprKind::Regex(r) => node("Regex", vec![("source", text(r)), ("place", place)]),
            ExprKind::Bool(b) => node("Truth", vec![("holds", Data::Bool(*b)), ("place", place)]),
            ExprKind::Name(n) => {
                if n.span.start() != x.span.start() || n.span.end() != x.span.end() {
                    return Err(format!("the name `{}`'s place is its expression's", n.name));
                }
                self.name(n)?
            }
            ExprKind::Outer { name, up } => node(
                "Outer",
                vec![("name", self.name(name)?), ("up", Data::Count(*up)), ("place", place)],
            ),
            ExprKind::Any => node("Anything", vec![("place", place)]),
            ExprKind::Never => node("Nothing", vec![("place", place)]),
            ExprKind::Id { shown, field } => node(
                "Identity",
                vec![("shown", opt_text(shown)), ("field", opt_text(field)), ("place", place)],
            ),
            ExprKind::FieldName(n) => node("FieldName", vec![("name", self.name(n)?), ("place", place)]),
            ExprKind::Field { base, name } => node(
                "Field",
                vec![("base", self.expr(base)?), ("name", self.name(name)?), ("place", place)],
            ),
            ExprKind::Index { base, index } => node(
                "Index",
                vec![("base", self.expr(base)?), ("index", self.expr(index)?), ("place", place)],
            ),
            ExprKind::Slice { base, from, to } => node(
                "Slice",
                vec![("base", self.expr(base)?), ("from", boxed(self, from)?), ("to", boxed(self, to)?), ("place", place)],
            ),
            ExprKind::Range { from, to } => node(
                "Range",
                vec![("from", self.expr(from)?), ("to", boxed(self, to)?), ("place", place)],
            ),
            ExprKind::Neg(e) => self.prefixed("-", e, place)?,
            ExprKind::Not(e) => self.prefixed("not", e, place)?,
            ExprKind::In(e) => self.prefixed("in", e, place)?,
            ExprKind::Bound { op, op_span, value } => {
                // the operator starts the node: its place is not kept
                if op_span.start() != x.span.start() {
                    return Err(format!("the bound's `{}` is where the bound starts", op.text()));
                }
                self.prefixed(op.text(), value, place)?
            }
            ExprKind::Section(e) => node("Section", vec![("test", self.expr(e)?), ("place", place)]),
            ExprKind::Subject => node("Subject", vec![("place", place)]),
            ExprKind::Is { value, pattern } => node(
                "PatternTest",
                vec![("value", self.expr(value)?), ("pattern", self.pattern(pattern)?), ("place", place)],
            ),
            ExprKind::Binary { op, op_span, left, right } => node(
                "Op",
                vec![
                    ("op", text(op.text())),
                    ("left", self.expr(left)?),
                    ("right", self.expr(right)?),
                    ("op_place", self.place(*op_span)?),
                    ("place", place),
                ],
            ),
            ExprKind::List { items, rest } => {
                let Data::List(mut out) = self.exprs(items)? else { unreachable!() };
                if let Some(r) = rest {
                    out.push(node("Spread", vec![("list", self.expr(r)?)]));
                }
                node("List", vec![("items", Data::List(out)), ("place", place)])
            }
            ExprKind::Concat { parts, .. } => {
                let out = parts
                    .iter()
                    .map(|pt| match pt {
                        Part::One(e) => self.expr(e),
                        Part::Spread(e) => Ok(node("Spread", vec![("list", self.expr(e)?)])),
                    })
                    .collect::<ER<_>>()?;
                node("List", vec![("items", Data::List(out)), ("place", place)])
            }
            ExprKind::Repeat { group, count } => node(
                "Repeated",
                vec![("group", self.expr(group)?), ("count", self.expr(count)?), ("place", place)],
            ),
            ExprKind::Struct { entries } => {
                let es = entries
                    .iter()
                    .map(|en| match en {
                        Entry::Statement(s) => self.statement(s),
                        Entry::Copy { from, span } => {
                            Ok(node("Copy", vec![("from", self.expr(from)?), ("place", self.place(*span)?)]))
                        }
                        Entry::Rule(r) => Ok(node(
                            "Rule",
                            vec![
                                ("key", self.pattern(&r.key)?),
                                ("value", self.expr(&r.value)?),
                                ("doc", opt_text(&r.doc)),
                                ("after_name", Data::Bool(r.after_name)),
                                ("place", self.place(r.span)?),
                            ],
                        )),
                    })
                    .collect::<ER<_>>()?;
                node("Braces", vec![("statements", Data::List(es)), ("place", place)])
            }
            ExprKind::ListFor(f) | ExprKind::StructFor(f) => {
                let braces = matches!(x.kind, ExprKind::StructFor(_));
                if f.fields != braces {
                    return Err("a walk in braces writes fields, and one in brackets members".into());
                }
                let clauses = f
                    .clauses
                    .iter()
                    .map(|c| {
                        Ok(node(
                            "Clause",
                            vec![
                                ("pattern", self.pattern(&c.pattern)?),
                                ("list", self.expr(&c.list)?),
                                ("narrows", Data::Bool(c.fields)),
                                ("member", opt(c.member.as_ref(), |m| self.pattern(m))?),
                                ("place", self.place(c.span)?),
                            ],
                        ))
                    })
                    .collect::<ER<_>>()?;
                node(
                    "Walk",
                    vec![("body", self.expr(&f.body)?), ("braces", Data::Bool(braces)), ("clauses", Data::List(clauses)), ("place", place)],
                )
            }
            ExprKind::Match { subject, arms } => {
                let arms = arms
                    .iter()
                    .map(|a| {
                        Ok(node(
                            "Arm",
                            vec![("pattern", self.pattern(&a.pattern)?), ("result", self.expr(&a.result)?), ("place", self.place(a.span)?)],
                        ))
                    })
                    .collect::<ER<_>>()?;
                node("Match", vec![("subject", self.expr(subject)?), ("arms", Data::List(arms)), ("place", place)])
            }
        })
    }

    fn prefixed(&mut self, op: &str, operand: &Expr, place: Data) -> ER<Data> {
        Ok(node("Prefixed", vec![("op", text(op)), ("operand", self.expr(operand)?), ("place", place)]))
    }

    fn diagnostic(&self, e: &crate::Error) -> ER<Data> {
        let fixes = match &e.fix {
            Some(f) => vec![node(
                "Fix",
                vec![
                    ("place", self.place(f.at)?),
                    ("text", text(&f.text)),
                    ("insert", Data::Bool(f.insert)),
                    ("remove_comma", Data::Bool(f.remove_comma)),
                ],
            )],
            None => vec![],
        };
        let severity = if e.code.starts_with("W-") { "Warning" } else { "Error" };
        Ok(node(
            "Diagnostic",
            vec![
                ("code", text(e.code)),
                ("message", text(&e.message)),
                ("place", self.place(e.at)?),
                ("severity", Data::Node(severity, vec![])),
                ("because", Data::List(e.because.iter().map(|b| text(b)).collect())),
                ("help", opt_text(&e.help)),
                ("fixes", Data::List(fixes)),
            ],
        ))
    }
}

/// A parsed program as a `SyntaxFile` at `path`, with no errors. `Err` says what of the
/// tree has no place in the data (an included file's scope, which the compiler makes; a
/// place before its statement's start).
pub fn file_data(program: &Program, path: &str) -> Result<Data, String> {
    let mut e = Enc { ats: vec![] };
    let statements = program.items.iter().map(|i| e.item(i)).collect::<ER<_>>()?;
    let silences = program
        .silences
        .iter()
        .map(|s| {
            Ok(node(
                "Silence",
                vec![
                    ("ids", Data::List(s.ids.iter().map(|i| text(i)).collect())),
                    ("line", Data::Count(s.line as u32)),
                    ("at", e.place(s.at)?),
                    ("alone", Data::Bool(s.alone)),
                ],
            ))
        })
        .collect::<ER<_>>()?;
    Ok(node(
        "File",
        vec![
            ("path", text(path)),
            ("doc", opt_text(&program.doc)),
            ("statements", Data::List(statements)),
            ("silences", Data::List(silences)),
            ("errors", Data::List(vec![])),
        ],
    ))
}

/// A text as a `SyntaxFile` at `path`: its statements, or, when the parser refuses it, no
/// statements and the parser's error.
pub fn text_data(text: &str, path: &str) -> Result<Data, String> {
    match super::parse_program_str(text) {
        Ok(p) => file_data(&p, path),
        Err(err) => {
            let e = Enc { ats: vec![] };
            Ok(node(
                "File",
                vec![
                    ("path", self::text(path)),
                    ("doc", Data::None),
                    ("statements", Data::List(vec![])),
                    ("silences", Data::List(vec![])),
                    ("errors", Data::List(vec![e.diagnostic(&err)?])),
                ],
            ))
        }
    }
}

impl Data {
    /// The value written in the language: a node as its form narrowed with its fields
    /// (`SyntaxName: { name: "a", place: … }`), a place and a position as plain braces (the
    /// form's field says which they are), `None`, texts quoted as Rust quotes them.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }

    fn write(&self, out: &mut String, depth: usize) {
        use std::fmt::Write;
        match self {
            Data::Node(form, fields) if fields.is_empty() && TAGS.contains(form) => {
                let _ = write!(out, "Syntax{form}");
            }
            Data::Node(form, fields) => {
                let _ = write!(out, "Syntax{form}: {{ ");
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let _ = write!(out, "{k}: ");
                    v.write(out, depth + 1);
                }
                out.push_str(" }");
            }
            Data::Pos(p) => {
                let _ = write!(out, "{{ line: {}, col: {} }}", p.line, p.col);
            }
            Data::Place(lo, hi) => {
                let _ = write!(
                    out,
                    "{{ lo: {{ line: {}, col: {} }}, hi: {{ line: {}, col: {} }} }}",
                    lo.line, lo.col, hi.line, hi.col
                );
            }
            Data::Text(s) => {
                let _ = write!(out, "{s:?}");
            }
            Data::Count(n) => {
                let _ = write!(out, "{n}");
            }
            Data::Bool(b) => {
                let _ = write!(out, "{b}");
            }
            Data::None => out.push_str("None"),
            Data::List(xs) => {
                // the statements of a file one to a line
                let lines = depth <= 1 && !xs.is_empty();
                out.push('[');
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                        if !lines {
                            out.push(' ');
                        }
                    }
                    if lines {
                        out.push_str("\n    ");
                    }
                    x.write(out, depth + 1);
                }
                if lines {
                    out.push('\n');
                }
                out.push(']');
            }
        }
    }

    /// The field `name` of a node.
    pub fn get(&self, name: &str) -> Option<&Data> {
        match self {
            Data::Node(_, fs) => fs.iter().find(|(k, _)| *k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The form of a node.
    pub fn form(&self) -> Option<&'static str> {
        match self {
            Data::Node(f, _) => Some(f),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------ data as the tree

/// Where each place of the data is, as a span: a text with a one-char token at every column
/// a place starts or ends at, read once, so that each node of the tree made from the data is
/// at the place the data says (the evaluator tells ids and errors apart by their places).
struct Spans {
    at: BTreeMap<(u32, u32), Span>,
}

impl Spans {
    /// The spans of the places `cells` (line, column counted from 0) of a text of their own.
    fn of(cells: &BTreeSet<(u32, u32)>) -> Spans {
        let mut text = String::new();
        let (mut line, mut col) = (1u32, 0u32);
        for (l, c) in cells {
            while line < *l {
                text.push('\n');
                line += 1;
                col = 0;
            }
            while col < *c {
                text.push(' ');
                col += 1;
            }
            text.push(';');
            col += 1;
        }
        let mut at = BTreeMap::new();
        if let Ok(ts) = crate::tokens(&text) {
            for t in ts {
                if let TokenTree::Punct(p) = &t {
                    let s = p.span().start();
                    at.insert((s.line as u32, s.column as u32), p.span());
                }
            }
        }
        Spans { at }
    }
    fn span(&self, lo: Pos, hi: Pos) -> Span {
        let first = self.at.get(&(lo.line, lo.col.saturating_sub(1)));
        let last = (hi.col >= 2).then(|| self.at.get(&(hi.line, hi.col - 2))).flatten();
        match (first, last) {
            (Some(a), Some(b)) if (hi.line, hi.col) > (lo.line, lo.col) => a.join(*b).unwrap_or(*a),
            (Some(a), _) => *a,
            _ => Span::call_site(),
        }
    }
}

/// Data back as the tree: the places asked for are kept in `cells` on a first reading, and
/// given their spans (`spans`) on the second.
struct Dec<'a> {
    ats: Vec<Pos>,
    cells: BTreeSet<(u32, u32)>,
    spans: Option<&'a Spans>,
}

type DR<T> = Result<T, String>;

fn field<'d>(d: &'d Data, name: &str) -> DR<&'d Data> {
    d.get(name).ok_or_else(|| format!("a `{}` has no field `{name}`", d.form().unwrap_or("value")))
}

fn as_text(d: &Data) -> DR<String> {
    match d {
        Data::Text(s) => Ok(s.clone()),
        _ => Err(format!("a text was expected, not {}", d.text())),
    }
}

fn as_opt_text(d: &Data) -> DR<Option<String>> {
    match d {
        Data::None => Ok(None),
        d => as_text(d).map(Some),
    }
}

fn as_bool(d: &Data) -> DR<bool> {
    match d {
        Data::Bool(b) => Ok(*b),
        _ => Err(format!("a Bool was expected, not {}", d.text())),
    }
}

fn as_list(d: &Data) -> DR<&[Data]> {
    match d {
        Data::List(xs) => Ok(xs),
        _ => Err(format!("a list was expected, not {}", d.text())),
    }
}

fn spread_of(d: &Data) -> Option<&Data> {
    match d {
        Data::Node("Spread", _) => d.get("list"),
        _ => None,
    }
}

impl Dec<'_> {
    fn pos(&self, d: &Data) -> DR<Pos> {
        match d {
            Data::Pos(p) => Ok(match self.ats.last() {
                Some(at) => p.from(*at),
                None => *p,
            }),
            _ => Err(format!("a position was expected, not {}", d.text())),
        }
    }
    fn span(&mut self, d: &Data) -> DR<Span> {
        let Data::Place(lo, hi) = d else {
            return Err(format!("a place was expected, not {}", d.text()));
        };
        let (lo, hi) = (self.pos(&Data::Pos(*lo))?, self.pos(&Data::Pos(*hi))?);
        Ok(match self.spans {
            Some(s) => s.span(lo, hi),
            None => {
                self.cells.insert((lo.line, lo.col.saturating_sub(1)));
                if hi.col >= 2 {
                    self.cells.insert((hi.line, hi.col - 2));
                }
                Span::call_site()
            }
        })
    }
    fn place_of(&mut self, d: &Data) -> DR<Span> {
        self.span(field(d, "place")?)
    }
    fn with_at<T>(&mut self, d: &Data, f: impl FnOnce(&mut Self) -> DR<T>) -> DR<T> {
        let at = self.pos(field(d, "at")?)?;
        self.ats.push(at);
        let r = f(self);
        self.ats.pop();
        r
    }

    fn name(&mut self, d: &Data) -> DR<Name> {
        if d.form() != Some("Name") {
            return Err(format!("a `Name` was expected, not {}", d.text()));
        }
        Ok(Name { name: crate::book::Sym::from(as_text(field(d, "name")?)?), span: self.place_of(d)? })
    }
    fn opt_name(&mut self, d: &Data) -> DR<Option<Name>> {
        match d {
            Data::None => Ok(None),
            d => self.name(d).map(Some),
        }
    }
    fn rust_path(&mut self, d: &Data) -> DR<Option<RustPath>> {
        if let Data::None = d {
            return Ok(None);
        }
        let text = as_text(field(d, "text")?)?;
        let tokens: TokenStream = crate::tokens(&text).map_err(|_| format!("`{text}` is not Rust tokens"))?;
        Ok(Some(RustPath { tokens, text, span: self.place_of(d)? }))
    }

    fn item(&mut self, d: &Data) -> DR<Item> {
        match d.form() {
            Some("Statement") => Ok(Item::Statement(self.statement(d)?)),
            Some("Inclusion") => self.with_at(d, |s| {
                let files = as_list(field(d, "files")?)?;
                let mut fs = Vec::new();
                for f in files {
                    fs.push((as_text(field(f, "text")?)?, s.place_of(f)?));
                }
                if fs.is_empty() {
                    return Err("an `include` names a file".into());
                }
                let (file, file_span) = fs.remove(0);
                Ok(Item::Include(Include {
                    file,
                    file_span,
                    more: fs,
                    as_name: s.opt_name(field(d, "as_name")?)?,
                    span: s.place_of(d)?,
                }))
            }),
            Some("ExternType") => self.with_at(d, |s| {
                Ok(Item::ExternType(ExternType {
                    name: s.name(field(d, "name")?)?,
                    path: s.rust_path(field(d, "path")?)?,
                    span: s.place_of(d)?,
                }))
            }),
            Some("ExternRustFn") => self.with_at(d, |s| {
                Ok(Item::ExternRustFn(ExternRustFn {
                    name: s.name(field(d, "name")?)?,
                    inputs: as_list(field(d, "inputs")?)?.iter().map(|x| s.expr(x)).collect::<DR<_>>()?,
                    output: s.expr(field(d, "output")?)?,
                    path: s.rust_path(field(d, "path")?)?,
                    span: s.place_of(d)?,
                }))
            }),
            _ => Err(format!("a file holds statements, `include`s and `extern`s, not {}", d.text())),
        }
    }

    fn statement(&mut self, d: &Data) -> DR<Statement> {
        self.with_at(d, |s| {
            let l = field(d, "left")?;
            let left = match l.form() {
                Some("Name" | "Anything" | "Narrowed" | "ListPattern" | "StructPattern") => Left::Pattern(s.pattern(l)?),
                _ => Left::Condition(s.expr(l)?),
            };
            Ok(Statement {
                left,
                right: s.expr(field(d, "right")?)?,
                span: s.place_of(d)?,
                doc: as_opt_text(field(d, "doc")?)?,
            })
        })
    }

    fn pattern(&mut self, d: &Data) -> DR<Pattern> {
        let span = self.place_of(d)?;
        let kind = match d.form() {
            Some("Name") => PatternKind::Name(self.name(d)?),
            Some("Anything") => PatternKind::Any,
            Some("Narrowed") => PatternKind::Within {
                pattern: Box::new(self.pattern(field(d, "pattern")?)?),
                set: Box::new(self.expr(field(d, "set")?)?),
            },
            Some("ListPattern") => {
                let items = as_list(field(d, "items")?)?;
                let mut parts = Vec::new();
                for it in items {
                    parts.push(match spread_of(it) {
                        Some(of) => Part::Spread(self.pattern(of)?),
                        None => Part::One(self.pattern(it)?),
                    });
                }
                // as the parser reads brackets (`list_of_parts`): members, then perhaps a rest
                let inner = parts.len().saturating_sub(1);
                if parts[..inner].iter().any(|p| p.is_spread()) {
                    PatternKind::Seq { parts }
                } else {
                    let mut items = Vec::new();
                    let mut rest = None;
                    for p in parts {
                        match p {
                            Part::One(x) => items.push(x),
                            Part::Spread(x) => rest = Some(Box::new(x)),
                        }
                    }
                    PatternKind::List { items, rest }
                }
            }
            Some("StructPattern") => {
                let mut fields = Vec::new();
                for f in as_list(field(d, "field_patterns")?)? {
                    fields.push(FieldPattern {
                        field: self.name(field(f, "field")?)?,
                        pattern: self.pattern(field(f, "pattern")?)?,
                        span: self.place_of(f)?,
                    });
                }
                PatternKind::Struct { fields }
            }
            _ => PatternKind::Test(self.expr(d)?),
        };
        Ok(Pattern { kind, span })
    }

    fn opt_expr(&mut self, d: &Data) -> DR<Option<Box<Expr>>> {
        match d {
            Data::None => Ok(None),
            d => Ok(Some(Box::new(self.expr(d)?))),
        }
    }

    fn expr(&mut self, d: &Data) -> DR<Expr> {
        let span = self.place_of(d)?;
        let bx = |s: &mut Self, f: &str| -> DR<Box<Expr>> { Ok(Box::new(s.expr(field(d, f)?)?)) };
        let kind = match d.form().unwrap_or("") {
            "Name" => ExprKind::Name(self.name(d)?),
            "Numeral" => ExprKind::Number(NumberLit {
                text: as_text(field(d, "text")?)?,
                suffix: self.opt_name(field(d, "suffix")?)?,
            }),
            "Quoted" => ExprKind::Text(as_text(field(d, "text")?)?),
            "Regex" => ExprKind::Regex(as_text(field(d, "source")?)?),
            "Truth" => ExprKind::Bool(as_bool(field(d, "holds")?)?),
            "Outer" => ExprKind::Outer {
                name: self.name(field(d, "name")?)?,
                up: match field(d, "up")? {
                    Data::Count(n) => *n,
                    other => return Err(format!("`up` is a whole number, not {}", other.text())),
                },
            },
            "Anything" => ExprKind::Any,
            "Nothing" => ExprKind::Never,
            "Identity" => ExprKind::Id {
                shown: as_opt_text(field(d, "shown")?)?,
                field: as_opt_text(field(d, "field")?)?,
            },
            "FieldName" => ExprKind::FieldName(self.name(field(d, "name")?)?),
            "Field" => ExprKind::Field { base: bx(self, "base")?, name: self.name(field(d, "name")?)? },
            "Index" => ExprKind::Index { base: bx(self, "base")?, index: bx(self, "index")? },
            "Slice" => ExprKind::Slice {
                base: bx(self, "base")?,
                from: self.opt_expr(field(d, "from")?)?,
                to: self.opt_expr(field(d, "to")?)?,
            },
            "Range" => ExprKind::Range { from: bx(self, "from")?, to: self.opt_expr(field(d, "to")?)? },
            "Prefixed" => {
                let op = as_text(field(d, "op")?)?;
                let operand = bx(self, "operand")?;
                match op.as_str() {
                    "-" => ExprKind::Neg(operand),
                    "not" => ExprKind::Not(operand),
                    "in" => ExprKind::In(operand),
                    "==" | "!=" | "<" | "<=" | ">" | ">=" => ExprKind::Bound {
                        op: super::parse::compare_of(&op),
                        // the operator starts the bound
                        op_span: span,
                        value: operand,
                    },
                    other => return Err(format!("`{other}` is not an operator written before a value")),
                }
            }
            "Section" => ExprKind::Section(bx(self, "test")?),
            "Subject" => ExprKind::Subject,
            "PatternTest" => ExprKind::Is {
                value: bx(self, "value")?,
                pattern: Box::new(self.pattern(field(d, "pattern")?)?),
            },
            "Op" => {
                let op = as_text(field(d, "op")?)?;
                if !super::operators::BINARY.iter().any(|f| f.text == op) || matches!(op.as_str(), "is" | ".." | "..=") {
                    return Err(format!("`{op}` is not an operator written between two values"));
                }
                ExprKind::Binary {
                    op: super::parse::binop_of(&op),
                    op_span: self.span(field(d, "op_place")?)?,
                    left: bx(self, "left")?,
                    right: bx(self, "right")?,
                }
            }
            "List" => {
                let mut parts = Vec::new();
                for it in as_list(field(d, "items")?)? {
                    parts.push(match spread_of(it) {
                        Some(of) => Part::Spread(self.expr(of)?),
                        None => Part::One(self.expr(it)?),
                    });
                }
                if parts.is_empty() {
                    ExprKind::List { items: vec![], rest: None }
                } else {
                    return Ok(super::parse::list_of_parts(parts, span));
                }
            }
            "Repeated" => ExprKind::Repeat { group: bx(self, "group")?, count: bx(self, "count")? },
            "Braces" => {
                let mut entries = Vec::new();
                for en in as_list(field(d, "statements")?)? {
                    entries.push(match en.form() {
                        Some("Copy") => Entry::Copy { from: self.expr(field(en, "from")?)?, span: self.place_of(en)? },
                        Some("Rule") => Entry::Rule(std::rc::Rc::new(Rule {
                            key: self.pattern(field(en, "key")?)?,
                            value: self.expr(field(en, "value")?)?,
                            span: self.place_of(en)?,
                            doc: as_opt_text(field(en, "doc")?)?,
                            after_name: as_bool(field(en, "after_name")?)?,
                        })),
                        _ => Entry::statement(self.statement(en)?),
                    });
                }
                ExprKind::Struct { entries }
            }
            "Walk" => {
                let braces = as_bool(field(d, "braces")?)?;
                let mut clauses = Vec::new();
                for c in as_list(field(d, "clauses")?)? {
                    let member = match field(c, "member")? {
                        Data::None => None,
                        m => Some(self.pattern(m)?),
                    };
                    clauses.push(Clause {
                        pattern: self.pattern(field(c, "pattern")?)?,
                        list: self.expr(field(c, "list")?)?,
                        span: self.place_of(c)?,
                        fields: as_bool(field(c, "narrows")?)?,
                        member,
                    });
                }
                let f = For { body: bx(self, "body")?, fields: braces, clauses };
                if braces {
                    ExprKind::StructFor(f)
                } else {
                    ExprKind::ListFor(f)
                }
            }
            "Match" => {
                let subject = bx(self, "subject")?;
                let mut arms = Vec::new();
                for a in as_list(field(d, "arms")?)? {
                    arms.push(Arm {
                        pattern: self.pattern(field(a, "pattern")?)?,
                        result: self.expr(field(a, "result")?)?,
                        span: self.place_of(a)?,
                    });
                }
                ExprKind::Match { subject, arms }
            }
            "Unparsed" => {
                return Err(format!(
                    "the text {:?} could not be read as an expression: a file with an `Unparsed` node means no program",
                    as_text(field(d, "text")?)?
                ))
            }
            _ => return Err(format!("an expression was expected, not {}", d.text())),
        };
        Ok(Expr { kind, span })
    }

    fn items(&mut self, statements: &Data) -> DR<Vec<Item>> {
        as_list(statements)?.iter().map(|i| self.item(i)).collect()
    }
}

/// What `read` gives, read twice: first for the places it asks for, then with each of them
/// a span of a text of their own (`Spans`).
fn two_readings<T>(read: impl Fn(&mut Dec) -> DR<T>) -> DR<T> {
    let mut first = Dec { ats: vec![], cells: BTreeSet::new(), spans: None };
    read(&mut first)?;
    let spans = Spans::of(&first.cells);
    let mut second = Dec { ats: vec![], cells: BTreeSet::new(), spans: Some(&spans) };
    read(&mut second)
}

/// The items a file's statements (a `SyntaxFile`'s `statements`, as data) say, each node at
/// the place the data says, in a text of its own: what `SyntaxFile`'s `program` is worked
/// out from. `Err` says why the data is no program (a node that is not of a form, an
/// `Unparsed` node).
pub fn program_of(statements: &Data) -> Result<Vec<Item>, String> {
    two_readings(|d| d.items(statements))
}

/// A whole `SyntaxFile` (as data) back as a program: its items, doc and silences.
pub fn file_program(file: &Data) -> Result<Program, String> {
    two_readings(|dec| {
        let items = dec.items(field(file, "statements")?)?;
        let mut silences = Vec::new();
        for s in as_list(field(file, "silences")?)? {
            silences.push(Silence {
                ids: as_list(field(s, "ids")?)?.iter().map(as_text).collect::<DR<_>>()?,
                line: match field(s, "line")? {
                    Data::Count(n) => *n as usize,
                    other => return Err(format!("a line is a whole number, not {}", other.text())),
                },
                at: dec.span(field(s, "at")?)?,
                alone: as_bool(field(s, "alone")?)?,
            });
        }
        Ok(Program { items, doc: as_opt_text(field(file, "doc")?)?, silences, parts: vec![] })
    })
}
