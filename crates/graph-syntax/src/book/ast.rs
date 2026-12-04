//! The syntax tree of the book's notation (`book/src`, the chapters from Getting started to Seeing what is left).
//!
//! The tree follows what is written: statements stay in source order and are never merged,
//! every node carries the span of the text it was read from, and nothing is rewritten into
//! another construct. Joining the statements about one name, looking names up and working
//! things out are left to the evaluator.

use proc_macro2::{Span, TokenStream};

/// The 1-based line a span starts on.
pub fn line(span: Span) -> usize {
    span.start().line
}

/// The 1-based line and 1-based column a span starts at.
pub fn line_col(span: Span) -> (usize, usize) {
    let s = span.start();
    (s.line, s.column + 1)
}

/// A whole program, or the text of one file: its items in source order.
#[derive(Debug, Clone)]
pub struct Program {
    pub items: Vec<Item>,
    /// The file's doc comment: its `//!` lines (section 2, "Doc comments"), Markdown.
    pub doc: Option<String>,
    /// The `// silence: W-…` comments of its text and of the files it includes (book: When a
    /// program does not build, "Silencing a warning").
    pub silences: Vec<Silence>,
    /// The files read as more statements of this program's own file (the root's
    /// `include ["main.graph", "tuning.graph"] as main;`: the program's tuning file), once
    /// `include` has read them (their statements are then among `items`).
    pub parts: Vec<ProgramPart>,
}

/// A file read as more statements of the program's own file: the root names it after
/// `"main.graph"` (`include ["main.graph", "tuning.graph"] as main;`), and the host says
/// where it is (`include::Files`).
#[derive(Debug, Clone)]
pub struct ProgramPart {
    /// Its name in the root (`tuning.graph`).
    pub name: String,
    /// Where it was read, as errors name it (`app.tuning.graph`, a tab's name).
    pub path: String,
    /// Its text.
    pub text: std::rc::Rc<str>,
    /// A place in its text (its first token), which joins every other place of that text.
    pub place: Span,
}

/// A `// silence: W-…` comment: the warnings the compiler is not to give for the line it
/// ends.
#[derive(Debug, Clone)]
pub struct Silence {
    /// The ids it names, as written.
    pub ids: Vec<String>,
    /// The line it is on (1-based), in the text `at` is in.
    pub line: usize,
    /// The last token of the line, the place told of the comment: a warning is silenced when
    /// its place starts on this line of this token's text. For a comment on a line of its own
    /// (`alone`), the next token.
    pub at: Span,
    /// Whether it is on a line with no code: it then silences nothing.
    pub alone: bool,
}

impl Program {
    /// The statements of the program, in source order.
    pub fn statements(&self) -> impl Iterator<Item = &Statement> {
        self.items.iter().filter_map(|i| match i {
            Item::Statement(s) => Some(s),
            _ => None,
        })
    }
}

#[derive(Debug, Clone)]
pub enum Item {
    /// `left: right;`
    Statement(Statement),
    /// `include "file";` or `include "file" as name;` (section 12).
    Include(Include),
    /// `extern Name = rust::Path;` or `extern Name;`: a Rust type the program does not define
    /// (section 12); its values are carried, not looked inside.
    ExternType(ExternType),
    /// `extern name: fn (A, B) => C = rust::path;`, or without `= path` (section 12).
    ExternRustFn(ExternRustFn),
    /// The statements of a file included with `include` (section 3: a file is a scope of its
    /// own). Made by the compiler when it reads the file, never written: its names are looked
    /// for in itself, in the files it includes and in the library, never in the file that
    /// includes it. A file included again is the same scope, with no items.
    Scope(Scope),
}

/// The statements of one included file (`Item::Scope`).
#[derive(Debug, Clone)]
pub struct Scope {
    /// The same for every `include` of one file.
    pub id: usize,
    pub items: Vec<Item>,
    /// The `include` that made it.
    pub span: Span,
    /// The Rust module its items are written in: the file's name (`units` for
    /// `"units.graph"`); `None` for a file included `as` a name (a struct, not items).
    pub module: Option<String>,
    /// The file's text, when this is where it is read (its statements are written from it).
    pub text: Option<std::rc::Rc<str>>,
}

impl Item {
    pub fn span(&self) -> Span {
        match self {
            Item::Statement(s) => s.span,
            Item::Include(i) => i.span,
            Item::ExternType(e) => e.span,
            Item::ExternRustFn(e) => e.span,
            Item::Scope(s) => s.span,
        }
    }
}

pub use super::sym::Sym;

/// A name as written. Raw identifiers (`r#x`) are stored without the `r#`.
#[derive(Debug, Clone)]
pub struct Name {
    /// (kept once: `sym.rs`)
    pub name: super::sym::Sym,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Include {
    /// The file name, as the text between the quotes says it.
    pub file: String,
    pub file_span: Span,
    /// The further files of `include ["a.graph", "b.graph"];`, read with the first as one
    /// file: their statements are statements of one file, so those about one name are pieces
    /// of one definition.
    pub more: Vec<(String, Span)>,
    /// `as name`: the file's statements become one struct of that name.
    pub as_name: Option<Name>,
    pub span: Span,
}

/// A Rust path or type after `=` in an `extern` item, kept as the tokens written
/// (it may have generic arguments: `firmware::PoolVec<Reading, 64>`).
#[derive(Debug, Clone)]
pub struct RustPath {
    pub tokens: TokenStream,
    /// The tokens as text, for messages.
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternType {
    pub name: Name,
    /// `None` for `extern Name;`: the Rust item of the same name is meant.
    pub path: Option<RustPath>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternRustFn {
    pub name: Name,
    /// The sets in the parentheses after `fn`.
    pub inputs: Vec<Expr>,
    /// The set after `=>`.
    pub output: Expr,
    /// `None` when no `= path` is written: the Rust item of the same name is meant.
    pub path: Option<RustPath>,
    pub span: Span,
}

/// A statement `left: right`. Several statements
/// about one name stay separate.
#[derive(Debug, Clone)]
pub struct Statement {
    pub left: Left,
    pub right: Expr,
    /// Written the other way round, as `right -> left`.
    pub span: Span,
    /// The `///` lines just before it (section 2, "Doc comments"), Markdown: what it is
    /// for. A comment: it changes nothing the statement means.
    pub doc: Option<String>,
}

/// What stands on the left of `:`.
#[derive(Debug, Clone)]
pub enum Left {
    /// A pattern that takes the value on the right apart (section 4, "Taking apart"):
    /// a name, `_`, `p: set`, or a list or struct of patterns. `name: …` is the simplest
    /// case.
    Pattern(Pattern),
    /// Any other expression: a condition the value meets (section 3, "Conditions"), such as
    /// `lo <= hi: true` or `b + 1: 10`.
    Condition(Expr),
}

impl Left {
    pub fn span(&self) -> Span {
        match self {
            Left::Pattern(p) => p.span,
            Left::Condition(e) => e.span,
        }
    }
    /// The name, when the left is one plain name.
    pub fn as_name(&self) -> Option<&Name> {
        match self {
            Left::Pattern(Pattern {
                kind: PatternKind::Name(n),
                ..
            }) => Some(n),
            _ => None,
        }
    }
}

/// A pattern that takes a value apart: the left of a statement, a `match` arm, and what
/// stands between `for` and `in` (section 4, "Taking apart").
#[derive(Debug, Clone)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum PatternKind {
    /// A name: fits anything and names the value.
    Name(Name),
    /// `_`: fits anything, names nothing.
    Any,
    /// `p: set`: fits what `p` fits and what is in `set`; names what `p` names.
    /// `set` is an ordinary expression: names in it are looked up, not made.
    Within {
        pattern: Box<Pattern>,
        set: Box<Expr>,
    },
    /// `[p, q]`, `[p, ..more]`: a list of exactly these members, or of these and a rest.
    List {
        items: Vec<Pattern>,
        rest: Option<Box<Pattern>>,
    },
    /// `[first, ..middle, last]`: a list pattern with a `..` before the end. Each part is one
    /// member, or (`..p`) some members in turn, which `p` takes as a list.
    Seq { parts: Vec<Part<Pattern>> },
    /// `{ x: p, y: q }`: a struct that has these fields.
    Struct { fields: Vec<FieldPattern> },
    /// Any other expression (`0`, `> 0`, `== a`, `0 | 1`, `in xs`): fits what is in the set
    /// it writes, names nothing. Names in it are looked up.
    Test(Expr),
}

#[derive(Debug, Clone)]
pub struct FieldPattern {
    pub field: Name,
    pub pattern: Pattern,
    pub span: Span,
}

impl Pattern {
    /// The names this pattern makes, in the order written.
    pub fn names(&self) -> Vec<&Name> {
        let mut out = Vec::new();
        self.collect_names(&mut out);
        out
    }
    /// Whether this pattern makes the name `f` (`names` without making the list).
    pub fn makes(&self, f: &str) -> bool {
        match &self.kind {
            PatternKind::Name(n) => n.name == f,
            PatternKind::Any | PatternKind::Test(_) => false,
            PatternKind::Within { pattern, .. } => pattern.makes(f),
            PatternKind::List { items, rest } => {
                items.iter().any(|p| p.makes(f)) || rest.as_ref().is_some_and(|r| r.makes(f))
            }
            PatternKind::Struct { fields } => fields.iter().any(|x| x.pattern.makes(f)),
            PatternKind::Seq { parts } => parts.iter().any(|p| p.inner().makes(f)),
        }
    }
    fn collect_names<'a>(&'a self, out: &mut Vec<&'a Name>) {
        match &self.kind {
            PatternKind::Name(n) => out.push(n),
            PatternKind::Any | PatternKind::Test(_) => {}
            PatternKind::Within { pattern, .. } => pattern.collect_names(out),
            PatternKind::List { items, rest } => {
                for p in items {
                    p.collect_names(out);
                }
                if let Some(r) = rest {
                    r.collect_names(out);
                }
            }
            PatternKind::Struct { fields } => {
                for f in fields {
                    f.pattern.collect_names(out);
                }
            }
            PatternKind::Seq { parts } => {
                for p in parts {
                    p.inner().collect_names(out);
                }
            }
        }
    }
}

/// One part of a list written in brackets: one member, or (`..x`) the members of a list in turn.
#[derive(Debug, Clone)]
pub enum Part<T> {
    One(T),
    Spread(T),
}

impl<T> Part<T> {
    pub fn inner(&self) -> &T {
        match self {
            Part::One(x) | Part::Spread(x) => x,
        }
    }
    pub fn inner_mut(&mut self) -> &mut T {
        match self {
            Part::One(x) | Part::Spread(x) => x,
        }
    }
    pub fn is_spread(&self) -> bool {
        matches!(self, Part::Spread(_))
    }
}

/// A number as written (book, "Literals"): `-1_609.344` is the text `-1_609.344` and no
/// suffix; `5.2km` is the text `5.2` and the suffix `km`. The minus sign written straight
/// before the digits is part of the text.
#[derive(Debug, Clone)]
pub struct NumberLit {
    pub text: String,
    /// The word written straight after the digits, naming the literal maker; `None` for a
    /// plain number, which the prelude's `numeral` makes.
    pub suffix: Option<Name>,
}

impl NumberLit {
    /// The literal as written: its text, then its suffix.
    pub fn written(&self) -> String {
        match &self.suffix {
            Some(s) => format!("{}{}", self.text, s.name),
            None => self.text.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    /// A number written out: `42`, `1609.344`, `-128`, `5km`. Its value is made by a literal
    /// maker narrowed with what was written (book, "Literals"): the parser only recognises
    /// the shape and keeps the text.
    Number(NumberLit),
    /// Text in double quotes.
    Text(String),
    /// `r"[a-z]+"`: the texts the regex matches, the whole text (Rust's regex syntax).
    Regex(String),
    /// `true` or `false`.
    Bool(bool),
    /// A name.
    Name(Name),
    /// `^name`: the `name` that the nearest `name` hides (section 3). `up` is how many `^`
    /// are written: `^^name` skips two. In braces, `{ name }` is `name: ^name`.
    Outer { name: Name, up: u32 },
    /// `_`: anything.
    Any,
    /// `never`: the set with nothing in it.
    Never,
    /// `id`: a value unique to where it is written (book, "Identity"). `shown` is the name of
    /// the outermost statement it is written in (`OnClick` in `OnClick: { id, … }`), by which
    /// it is shown; `field` is the field of that statement it is written in, when it is in one
    /// (`rows` in `Todos: { rows: [Row: { id: id[n] } for n in …] }`), for showing `id[k]`.
    /// `id[k]` is an `Index` whose base is this.
    Id { shown: Option<String>, field: Option<String> },
    /// `.x` on its own: a field name as a value.
    FieldName(Name),
    /// `base.name`. The field name may be any word, `type` included.
    Field { base: Box<Expr>, name: Name },
    /// `base[index]`: the member at a position.
    Index { base: Box<Expr>, index: Box<Expr> },
    /// `base[from..to]`, `base[..to]`, `base[from..]`: the part of a list at those positions.
    Slice {
        base: Box<Expr>,
        from: Option<Box<Expr>>,
        to: Option<Box<Expr>>,
    },
    /// `from..to`, or `from..` with no end.
    Range {
        from: Box<Expr>,
        to: Option<Box<Expr>>,
    },
    /// `-x`, before something that is not a number written out.
    Neg(Box<Expr>),
    /// `not x`.
    Not(Box<Expr>),
    /// `> 0`, `<= hi`, `== a`, `!= b`: everything that compares so.
    Bound {
        op: Compare,
        op_span: Span,
        value: Box<Expr>,
    },
    /// `in xs`: every member of the list `xs`.
    In(Box<Expr>),
    /// A test with its subject left out, starting with an operator or a field read:
    /// `% 2 == 0`, `.len <= 80`, `* 2 > 10`. It is the set of values for which the test,
    /// with the value put where `Subject` is, is `true`. The test is a comparison or an
    /// `is` at its top.
    Section(Box<Expr>),
    /// Where the value goes in a `Section`: its leftmost operand.
    Subject,
    /// `x is P`: whether `x` fits the pattern `P`, a Bool (short for
    /// `match x { P => true, _ => false }`).
    Is {
        value: Box<Expr>,
        pattern: Box<Pattern>,
    },
    /// `left op right`.
    Binary {
        op: BinOp,
        op_span: Span,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `[a, b, ..rest]`. `rest` is the list after the members written.
    List {
        items: Vec<Expr>,
        rest: Option<Box<Expr>>,
    },
    /// `[a, ..xs, b]`, with a `..` before the end: the members of each part in turn (section
    /// 4). `walk` is what it is short for, `[m for part in [[a], xs, [b]] for m in part]`
    /// (section 7); `Expr::each` visits the parts only.
    Concat {
        parts: Vec<Part<Expr>>,
        walk: Box<Expr>,
    },
    /// `[items; n]`: the members of `group` (a list written in brackets) written out `n`
    /// times over (section 4). `n` is a pattern for a whole number.
    Repeat { group: Box<Expr>, count: Box<Expr> },
    /// `{ … }`: statements and copies (`..x`), in the order written.
    Struct { entries: Vec<Entry> },
    /// `[e for p in xs for …]`. With `fields` set, the keys of `name[k for p in xs]` as the
    /// parser reads them, before the statement makes them a `StructFor`.
    ListFor(For),
    /// The members a walk gives a struct, `name[k for p in xs]: v` (OPEN_QUESTIONS 145): the
    /// struct `name` is, its body the pair `[k, v]`.
    StructFor(For),
    /// `match subject { pattern => result, … }`.
    Match { subject: Box<Expr>, arms: Vec<Arm> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Compare {
    pub fn text(self) -> &'static str {
        match self {
            Compare::Eq => "==",
            Compare::Ne => "!=",
            Compare::Lt => "<",
            Compare::Le => "<=",
            Compare::Gt => ">",
            Compare::Ge => ">=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Compare(Compare),
    And,
    Or,
    /// `:`: what is in both.
    Both,
    /// `|`: what is in either.
    Either,
}

impl BinOp {
    pub fn text(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Compare(c) => c.text(),
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Both => ":",
            BinOp::Either => "|",
        }
    }
}

/// One entry of the braces of a struct.
#[derive(Debug, Clone)]
pub enum Entry {
    /// A field statement or a condition: exactly like a statement of a program.
    /// (Shared: the evaluator keeps the statements of braces as they are written, and a
    /// statement holds every braces written inside it.)
    Statement(std::rc::Rc<Statement>),
    /// `..from`: copies the fields of `from` into the braces.
    Copy { from: Expr, span: Span },
    /// `[key]: value`: a rule, the member at every key the pattern `key` fits (book, "Rules";
    /// OPEN_QUESTIONS 143 (d)).
    Rule(std::rc::Rc<Rule>),
}

impl Entry {
    /// The entry of the statement `st`.
    pub fn statement(st: Statement) -> Entry {
        Entry::Statement(std::rc::Rc::new(st))
    }
}

/// `[key]: value` in braces: what the member at each key the pattern `key` fits is, `value`
/// worked out with the names `key` makes standing for the parts of that key (book, "Rules").
/// `key` is a pattern as in a `match` arm. `name[key]: value`, a statement about `name`, is
/// short for `name: { [key]: value }`: the parser writes it so, with `after_name` set, the
/// braces' place that of `[key]: value`.
#[derive(Debug, Clone)]
pub struct Rule {
    pub key: Pattern,
    pub value: Expr,
    /// From `[` to the end of `value`.
    pub span: Span,
    /// The `///` lines just before it, in braces.
    pub doc: Option<String>,
    /// Written straight after the name it gives members to (`fib[n: Nat]: …`), not in braces.
    pub after_name: bool,
}

impl Rule {
    /// Every expression written in the rule, its key first (`Expr::each`).
    pub fn each_expr(&self, f: &mut dyn FnMut(&Expr)) {
        self.key.each_expr(f);
        self.value.each(f);
    }
}

/// A walk: what follows the opening bracket in `[e for …]`, or the key and value of
/// `name[k for …]: v`.
#[derive(Debug, Clone)]
pub struct For {
    /// What each member kept writes. For a struct (`name[k for …]: v`) it is the member
    /// written, kept as the pair `[k, v]`, and `fields` is set.
    pub body: Box<Expr>,
    pub fields: bool,
    /// The `in` parts, in order: two or more give every combination. Which members are kept
    /// is said by their patterns; there is no other way to choose them.
    pub clauses: Vec<Clause>,
}

/// `pattern in list`: one `in` part of a `for`. A struct is walked as its `[name, value]`
/// pairs, `[k, v] in s` (OPEN_QUESTIONS 145). `x: P in xs` is the member `x` narrowed by `P`,
/// kept in `member`, with `fields` set and `pattern` the two patterns `[x, P]`: over a struct
/// it is the walk of fields question 145 replaced, which the evaluator refuses with the pair
/// to write.
#[derive(Debug, Clone)]
pub struct Clause {
    pub pattern: Pattern,
    pub list: Expr,
    pub span: Span,
    pub fields: bool,
    pub member: Option<Pattern>,
}

impl Clause {
    /// The patterns of a pair, `[k, v]`, the walk of a struct's fields: the name's and the
    /// value's.
    pub fn field_patterns(&self) -> Option<(&Pattern, &Pattern)> {
        match &self.pattern.kind {
            PatternKind::List { items, rest: None } if items.len() == 2 => Some((&items[0], &items[1])),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub pattern: Pattern,
    pub result: Expr,
    pub span: Span,
}

impl Expr {
    /// The name a path starts at: `a` of `a`, `a.b`, `a[0]` and `^a`. Inside `{ ..from, … }`
    /// this name keeps the meaning it has outside the braces (OPEN_QUESTIONS 101): a copied
    /// field of the same spelling is not a name there.
    pub fn root_name(&self) -> Option<&Name> {
        match &self.kind {
            ExprKind::Name(n) | ExprKind::Outer { name: n, .. } => Some(n),
            ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => base.root_name(),
            _ => None,
        }
    }

    /// Every expression written in this one, itself first, then those inside it in order
    /// (in patterns too: a set a pattern names is an expression).
    pub fn each(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        match &self.kind {
            ExprKind::Number(_)
            | ExprKind::Text(_)
            | ExprKind::Regex(_)
            | ExprKind::Bool(_)
            | ExprKind::Name(_)
            | ExprKind::Outer { .. }
            | ExprKind::Any
            | ExprKind::Never
            | ExprKind::Id { .. }
            | ExprKind::Subject
            | ExprKind::FieldName(_) => {}
            ExprKind::Section(e) => e.each(f),
            ExprKind::Field { base, .. } => base.each(f),
            ExprKind::Index { base, index } => {
                base.each(f);
                index.each(f);
            }
            ExprKind::Slice { base, from, to } => {
                base.each(f);
                for e in [from, to].into_iter().flatten() {
                    e.each(f);
                }
            }
            ExprKind::Range { from, to } => {
                from.each(f);
                if let Some(t) = to {
                    t.each(f);
                }
            }
            ExprKind::Neg(e) | ExprKind::Not(e) | ExprKind::In(e) => e.each(f),
            ExprKind::Bound { value, .. } => value.each(f),
            ExprKind::Is { value, pattern } => {
                value.each(f);
                pattern.each_expr(f);
            }
            ExprKind::Binary { left, right, .. } => {
                left.each(f);
                right.each(f);
            }
            ExprKind::List { items, rest } => {
                for e in items {
                    e.each(f);
                }
                if let Some(r) = rest {
                    r.each(f);
                }
            }
            ExprKind::Concat { parts, .. } => {
                for p in parts {
                    p.inner().each(f);
                }
            }
            ExprKind::Repeat { group, count } => {
                group.each(f);
                count.each(f);
            }
            ExprKind::Struct { entries } => {
                for en in entries {
                    match en {
                        Entry::Statement(st) => st.each_expr(f),
                        Entry::Copy { from, .. } => from.each(f),
                        Entry::Rule(r) => r.each_expr(f),
                    }
                }
            }
            ExprKind::ListFor(fo) | ExprKind::StructFor(fo) => {
                fo.body.each(f);
                for Clause { pattern, list, .. } in &fo.clauses {
                    pattern.each_expr(f);
                    list.each(f);
                }
            }
            ExprKind::Match { subject, arms } => {
                subject.each(f);
                for a in arms {
                    a.pattern.each_expr(f);
                    a.result.each(f);
                }
            }
        }
    }
}

impl Statement {
    /// Every expression written in the statement (`Expr::each`), its left first.
    pub fn each_expr(&self, f: &mut dyn FnMut(&Expr)) {
        match &self.left {
            Left::Pattern(p) => p.each_expr(f),
            Left::Condition(e) => e.each(f),
        }
        self.right.each(f);
    }

    /// A condition whose left is a path from a name (`a.b.c: x`): the name, and the fields
    /// read from it in order. Such a condition narrows the name (book, "Conditions").
    pub fn condition_path(&self) -> Option<(&Name, Vec<&Name>)> {
        let Left::Condition(e) = &self.left else {
            return None;
        };
        let mut fields = Vec::new();
        let mut at = e;
        loop {
            match &at.kind {
                ExprKind::Field { base, name } => {
                    fields.push(name);
                    at = base;
                }
                ExprKind::Name(n) if !fields.is_empty() => {
                    fields.reverse();
                    return Some((n, fields));
                }
                _ => return None,
            }
        }
    }

    /// A condition whose left is a path that begins with a pattern (`(s: {}).self: s;`,
    /// OPEN_QUESTIONS 149): the pattern, and the fields read after it in order. The names
    /// the pattern makes stand for each value of its set, as a rule key's do, so the
    /// statement gives the member at that path of every value the pattern fits.
    pub fn owner_path(&self) -> Option<(Pattern, Vec<&Name>)> {
        let Left::Condition(e) = &self.left else {
            return None;
        };
        let mut fields = Vec::new();
        let mut at = e;
        loop {
            match &at.kind {
                ExprKind::Field { base, name } => {
                    fields.push(name);
                    at = base;
                }
                _ if !fields.is_empty() && super::parse::path_pattern(at) => {
                    fields.reverse();
                    return Some((super::parse::to_pattern(at.clone()), fields));
                }
                _ => return None,
            }
        }
    }

    /// The name, when the statement is `Name: id`: it makes a value unique to that place,
    /// known by that name.
    pub fn tag_name(&self) -> Option<&Name> {
        match self.right.kind {
            ExprKind::Id { .. } => self.left.as_name(),
            _ => None,
        }
    }
}

impl Pattern {
    /// Every expression written in the pattern (`Expr::each`).
    pub fn each_expr(&self, f: &mut dyn FnMut(&Expr)) {
        match &self.kind {
            PatternKind::Name(_) | PatternKind::Any => {}
            PatternKind::Within { pattern, set } => {
                pattern.each_expr(f);
                set.each(f);
            }
            PatternKind::List { items, rest } => {
                for p in items {
                    p.each_expr(f);
                }
                if let Some(r) = rest {
                    r.each_expr(f);
                }
            }
            PatternKind::Struct { fields } => {
                for fp in fields {
                    fp.pattern.each_expr(f);
                }
            }
            PatternKind::Seq { parts } => {
                for p in parts {
                    p.inner().each_expr(f);
                }
            }
            PatternKind::Test(e) => e.each(f),
        }
    }
}

/// The key of an entry (OPEN_QUESTIONS 159: `x[k]` reads an entry, `x.name` a field, and the
/// two never meet). The evaluator keeps a value's entries beside its fields, each under a member
/// name no field has: `["title"]` for the entry at the text `"title"`, `[3]` for the one at the
/// number 3 (`entry_member_text`, `entry_member_number`). That spelling is the evaluator's own
/// bookkeeping, never a name of the language: a program reads an entry only with brackets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKey<'a> {
    Text(&'a str),
    /// An exact number, as the evaluator writes it (`3`, `-2`, `1/2`).
    Number(&'a str),
}

impl EntryKey<'_> {
    /// The key as the language writes it: `"title"`, `3`.
    pub fn text(&self) -> String {
        match self {
            EntryKey::Text(t) => format!("{t:?}"),
            EntryKey::Number(n) => n.to_string(),
        }
    }
}

/// The member name the evaluator keeps the entry at the text `key` under.
pub fn entry_member_text(key: &str) -> String {
    format!("[\"{key}\"]")
}

/// The member name the evaluator keeps the entry at the number `key` (its exact text) under.
pub fn entry_member_number(key: &str) -> String {
    format!("[{key}]")
}

/// The key of the entry kept under the member name `name`, when it is one.
pub fn entry_key(name: &str) -> Option<EntryKey<'_>> {
    let inner = name.strip_prefix('[')?.strip_suffix(']')?;
    if inner.len() >= 2 && inner.starts_with('"') && inner.ends_with('"') {
        return Some(EntryKey::Text(&inner[1..inner.len() - 1]));
    }
    let num = !inner.is_empty()
        && inner.chars().enumerate().all(|(i, c)| c.is_ascii_digit() || (c == '-' && i == 0) || c == '/');
    num.then_some(EntryKey::Number(inner))
}

/// Whether the member name `name` is that of an entry (`entry_key`).
pub fn is_entry_member(name: &str) -> bool {
    name.starts_with('[') && entry_key(name).is_some()
}

/// A name as a program writes it: plain where it reads as a word (no digit first, and no
/// symbol, space or control character of ASCII but `_`) or as a whole number (a struct keyed
/// by numbers, `{ 0: "zero" }`), else quoted, `"data-row"` (book, "Basic syntax": a quoted
/// name is the plain name with the same text). An entry is written `self[key]`.
pub fn name_text(name: &str) -> std::borrow::Cow<'_, str> {
    if let Some(k) = entry_key(name) {
        return std::borrow::Cow::Owned(format!("self[{}]", k.text()));
    }
    let number = !name.is_empty() && name.chars().all(|c| c.is_ascii_digit());
    let word = number
        || name.chars().next().is_some_and(|c| !c.is_ascii_digit())
            && name.chars().all(|c| !c.is_ascii() || c.is_ascii_alphanumeric() || c == '_');
    match word {
        true => std::borrow::Cow::Borrowed(name),
        false => std::borrow::Cow::Owned(format!("{name:?}")),
    }
}
