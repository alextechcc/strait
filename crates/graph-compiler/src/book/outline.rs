//! What each name of a program is, and what uses it: the web REPL's Docs pane groups the
//! names of the library, of the files a program includes and of the program itself by what
//! their definitions say, and lists, on each name's page, the names whose definitions use it.
//!
//! Nothing here changes what a program means. The definitions are the evaluator's own
//! (`Ev::new` reads the program, its included files and the library into one table of
//! names, each with every statement about it), and a name written in a definition is the
//! name the evaluator would find there (`Ev::meaning`, from the file the definition is
//! written in), so a name a program defines again is not mistaken for the library's. No
//! name is worked out: the outline of a program that does not build yet is still given.
//!
//! # The groups
//!
//! Each name is put in one group by what its definition says, never by how it is spelt:
//!
//! - **Tag**: `Name: id;`, a value equal only to itself.
//! - **Type**: a set of values. A definition with no struct in it that is a set (a pattern
//!   such as `Int: Rational: % 1 == 0`, a union `Bool: true | false`, `in [...]`,
//!   `[Step; _]`), and a struct that still has fields to give (`Event: { name: Str, value:
//!   Str }`) when it is used as a set (something narrows by it, copies it in, has it as a
//!   part of a union, or uses it as a field's set or in a pattern) or narrows another set.
//! - **Interface**: a type that says which operations its values have, and nothing about
//!   their data: a struct all of whose fields are operations (`text_operators`,
//!   `EqualByFields`), a union with a struct of operator fields (`Addable: Number | { add:
//!   Operator }`), a struct with a field to give that holds an operation
//!   (`Equivalence`'s `has[x: _]: _`), and a set that narrows an interface and
//!   still has fields to give (`Ring: Semiring: AbelianGroup`), unless that interface has
//!   only operators to give and the set adds data (`P: EqualByFields: { x: Int32 }` is a
//!   type).
//! - **Operation**: a struct you narrow with `:` to work something out: it has fields to
//!   give and fields worked out from them (`join`'s `text` from `parts` and `by`; `format`'s
//!   `value`, which the compiler works out), nothing uses it as a set, and it does not say
//!   how its values are written (a struct with a `display` or a `repr`, such as `Html`,
//!   is a type of values to show).
//! - **Value**: everything else: a definition that is one value (`x: 3`, `kitchen: Room:
//!   { w: 3, h: 4 }`, the library's `rationals`).
//!
//! An operation is "behind a field" when a field of some other definition is defined as its
//! answer (`List`'s `sorted` is `inserted[{ … }]`): then the field is how it is used.

use super::definition::File;
use super::eval::{Ev, Meaning, Source};
use super::include::Files;
use super::library::{provided_fields, NOTATION, OPERATOR_FIELDS};
use super::strict::free_names;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// The sets that come with the language (section 2, `Ev::builtin`): the leaves no statement
/// can write. Each with the kind of value it holds and one line about it.
pub const LANGUAGE_SETS: &[(&str, &str, &str)] = &[
    ("Number", "number", "Every number: exact, `0.1 + 0.2` is `0.3`. Every set of numbers (`Rational`, `Int`, `Float64`, …) is written from it in the library, and none rounds; Rust's floats are `F64` and `F32`."),
    ("Str", "text", "The texts. Narrow it with a regex: `Str: r\"[a-z]+\"`."),
    ("Id", "id", "Every value the expression `id` makes, of any definition: `{ id: Id }` is any struct with an id of its own."),
];

/// The fields that back the operators and comparisons (section 9): `NOTATION` but `repr`
/// and `display`, which back the holes of `format`.
pub fn is_operator_field(f: &str) -> bool {
    NOTATION.contains(&f) && !matches!(f, "repr" | "display")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Type,
    Interface,
    Tag,
    Operation,
    Value,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Type => "type",
            Group::Interface => "interface",
            Group::Tag => "id",
            Group::Operation => "operation",
            Group::Value => "value",
        }
    }
}

/// What a field of a struct is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Given a value where it is written (`content_type: "text/html"`).
    Given,
    /// Still to give: its right is a set (`text: Str`, `x: _`).
    Open,
    /// Worked out from the struct's other fields (`area: w * h`), or by the compiler.
    WorkedOut,
    /// Itself a struct with fields to give and a field worked out (`add: { left: _, right:
    /// _, value: … }`).
    Operation,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Given => "given",
            Role::Open => "to give",
            Role::WorkedOut => "worked out",
            Role::Operation => "operation",
        }
    }
}

/// A field of a name's struct.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub role: Role,
    /// The name whose statement writes it (this one, or one it narrows by or copies in).
    pub from: usize,
    pub doc: Option<String>,
}

/// One name.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub file: File,
    /// The line (1-based) of its first statement in its file; 0 for a set of the language.
    pub line: usize,
    pub group: Group,
    /// The kind of value its members are (a key of `library::KIND_FIELDS`), when one.
    pub kind: Option<&'static str>,
    /// For a set of the language: one line about it.
    pub about: Option<&'static str>,
    /// The names it narrows by (`Nat: Int: >= 0` narrows by `Int`).
    pub narrows: Vec<usize>,
    /// The names it copies in (`{ ..Room, depth: Int32 }` copies `Room`).
    pub copies: Vec<usize>,
    /// The parts of the union it is (`Bool: true | false`).
    pub unites: Vec<usize>,
    /// Every other name its statements use.
    pub mentions: Vec<usize>,
    /// Its fields: its own, then those of what it narrows by and copies in that it does not
    /// write again.
    pub fields: Vec<Field>,
    /// For a union with a struct of one operator field (`Addable: Number | { add: Operator }`):
    /// that field. The family of the operator.
    pub family_of: Option<String>,
    /// For an operation: the fields of other names that are defined as its answer, as
    /// (name, field path): `List`'s `sorted` for `insert`.
    pub behind: Vec<(usize, String)>,
    /// The kinds of value whose operator fields it is (`text` for `text_operators`).
    pub operators_of: Vec<&'static str>,
}

#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub items: Vec<Item>,
}

impl Outline {
    pub fn find(&self, name: &str, file: &File) -> Option<usize> {
        self.items.iter().position(|it| it.name == name && &it.file == file)
    }
}

/// The outline of a program's text, its included files read as `files` says. An error when
/// the text does not read.
pub fn outline(src: &str, files: Files) -> Result<Outline, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message.clone())?;
    let program = super::include::expand_in(&program, None, files).map_err(|e| e.message.clone())?;
    // what names Rust items changes nothing a definition says
    let program = ast::Program {
        silences: program.silences,
        parts: program.parts,
        items: program
            .items
            .into_iter()
            .filter(|i| {
                !matches!(
                    i,
                    ast::Item::ExternType(_) | ast::Item::ExternRustFn(_)
                )
            })
            .collect(),
        doc: program.doc,
    };
    let mut ev = Ev::new(&program).map_err(|e| e.message.clone())?;
    Ok(Outliner::new(&mut ev).run())
}

/// The parts of a definition's statements.
#[derive(Default)]
struct Parts {
    /// Every statement's right.
    rights: Vec<Rc<ast::Statement>>,
    /// The struct literals among the operands of its `:`s.
    structs: Vec<Vec<ast::Entry>>,
    /// The struct literals among the parts of a union at its top.
    union_structs: Vec<Vec<ast::Entry>>,
    /// The other operands, each with whether it is a set.
    others: Vec<ast::Expr>,
    narrows: Vec<usize>,
    copies: Vec<usize>,
    unites: Vec<usize>,
    is_tag: bool,
    /// Made by a pattern that takes a value apart, not by `name: …`.
    by_pattern: bool,
}

struct Outliner<'a> {
    ev: &'a mut Ev,
    n: usize,
    parts: Vec<Parts>,
    fields: Vec<Option<Vec<Field>>>,
    open: Vec<Option<BTreeSet<String>>>,
    sets: Vec<Option<bool>>,
    kinds: Vec<Option<Option<&'static str>>>,
    groups: Vec<Option<Group>>,
    busy: BTreeSet<(u8, usize)>,
}

fn operands(e: &ast::Expr, op: ast::BinOp, out: &mut Vec<ast::Expr>) {
    match &e.kind {
        ast::ExprKind::Binary { op: o, left, right, .. } if *o == op => {
            operands(left, op, out);
            operands(right, op, out);
        }
        _ => out.push(e.clone()),
    }
}

/// The names a set is said with at its top: `Int` and `Nat` of `Int | Nat`, `Step` of
/// `[Step; _]` (not those a test reads, nor a list `in` takes its members from).
fn set_heads(e: &ast::Expr, out: &mut Vec<String>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(n) => out.push(n.name.to_string()),
        K::Binary { op: ast::BinOp::Both | ast::BinOp::Either, left, right, .. } => {
            set_heads(left, out);
            set_heads(right, out);
        }
        K::Repeat { group, .. } => set_heads(group, out),
        K::List { items, .. } => items.iter().for_each(|x| set_heads(x, out)),
        _ => {}
    }
}

/// The sets a pattern names (`Quantity` of `a: Quantity`), by their head names.
fn pattern_sets(p: &ast::Pattern, out: &mut Vec<String>) {
    use ast::PatternKind as P;
    match &p.kind {
        P::Name(_) | P::Any => {}
        P::Within { pattern, set } => {
            pattern_sets(pattern, out);
            set_heads(set, out);
        }
        P::List { items, rest } => {
            items.iter().for_each(|x| pattern_sets(x, out));
            if let Some(r) = rest {
                pattern_sets(r, out);
            }
        }
        P::Seq { parts } => parts.iter().for_each(|x| pattern_sets(x.inner(), out)),
        P::Struct { fields } => fields.iter().for_each(|f| pattern_sets(&f.pattern, out)),
        P::Test(e) => set_heads(e, out),
    }
}

/// The operations a field's answer is the answer of: `inserted` for `inserted[{ … }]` (a rule
/// read at its inputs), `join` for `(join: { … }).text`,
/// in each arm of a `match`, and, for a field that is itself an operation (`cmp: { left:
/// _, right: _, value: … }`), in its fields (with their names after the field's:
/// `cmp.value`).
fn tails(e: &ast::Expr, path: &str, out: &mut Vec<(String, String)>, top: bool) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Field { base, .. } => {
            if let K::Binary { op: ast::BinOp::Both, left, right, .. } = &base.kind {
                if let (K::Name(n), K::Struct { .. }) = (&left.kind, &right.kind) {
                    out.push((n.name.to_string(), path.to_string()));
                }
            }
        }
        K::Index { base, .. } => {
            if let K::Name(n) = &base.kind {
                out.push((n.name.to_string(), path.to_string()));
            }
        }
        K::Match { arms, .. } => arms.iter().for_each(|a| tails(&a.result, path, out, false)),
        K::Binary { op: ast::BinOp::Both, right, .. } if !matches!(right.kind, K::Struct { .. }) => {
            tails(right, path, out, false)
        }
        // an operation written as the field: a struct with a field to give, `_`
        K::Struct { entries } if top => {
            let es = entries_of(entries);
            if es.iter().any(|(_, r, _)| matches!(r.kind, K::Any)) {
                for (n, r, _) in es {
                    tails(r, &format!("{path}.{n}"), out, false);
                }
            }
        }
        _ => {}
    }
}

/// The fields a struct literal writes: (name, right, doc).
fn entries_of(entries: &[ast::Entry]) -> Vec<(String, &ast::Expr, Option<String>)> {
    entries
        .iter()
        .filter_map(|en| match en {
            ast::Entry::Statement(st) => {
                st.left.as_name().map(|n| (n.name.to_string(), &st.right, st.doc.clone()))
            }
            _ => None,
        })
        .collect()
}

impl<'a> Outliner<'a> {
    fn new(ev: &'a mut Ev) -> Self {
        let n = ev.defs.len() + LANGUAGE_SETS.len();
        Outliner {
            ev,
            n,
            parts: Vec::new(),
            fields: vec![None; n],
            open: vec![None; n],
            sets: vec![None; n],
            kinds: vec![None; n],
            groups: vec![None; n],
            busy: BTreeSet::new(),
        }
    }

    fn n_defs(&self) -> usize {
        self.ev.defs.len()
    }

    fn env_of(&self, i: usize) -> super::val::Env {
        let d = &self.ev.defs[i];
        if d.lib {
            self.ev.lib_env.clone()
        } else {
            self.ev.scope_envs[d.scope].clone()
        }
    }

    /// The name `name` written at the top of the definition `i` is: the evaluator's
    /// meaning there, or a set of the language.
    fn resolve(&self, i: usize, name: &str) -> Option<usize> {
        if i < self.n_defs() {
            let env = self.env_of(i);
            let n = ast::Name { name: graph_syntax::book::Sym::from(name.to_string()), span: Span::call_site() };
            if let Meaning::Def { i: j, .. } = self.ev.meaning(&n, &env, 0) {
                return Some(j);
            }
        }
        LANGUAGE_SETS
            .iter()
            .position(|(s, _, _)| *s == name)
            .map(|k| self.n_defs() + k)
    }

    fn read_parts(&mut self) {
        for i in 0..self.n_defs() {
            let d = self.ev.defs[i].clone();
            let mut p = Parts::default();
            for s in &d.sources {
                match s {
                    Source::Stmt(st) if st.tag_name().is_some() => p.is_tag = true,
                    Source::Pat(_) => p.by_pattern = true,
                    Source::Stmt(st) => {
                        let mut ops = Vec::new();
                        operands(&st.right, ast::BinOp::Both, &mut ops);
                        for op in ops {
                            match &op.kind {
                                ast::ExprKind::Name(n) => match self.resolve(i, &n.name) {
                                    Some(j) if j != i => p.narrows.push(j),
                                    _ => p.others.push(op.clone()),
                                },
                                ast::ExprKind::Struct { entries } => {
                                    for en in entries {
                                        if let ast::Entry::Copy { from, .. } = en {
                                            if let ast::ExprKind::Name(n) = &from.kind {
                                                if let Some(j) = self.resolve(i, &n.name) {
                                                    p.copies.push(j);
                                                }
                                            }
                                        }
                                    }
                                    p.structs.push(entries.clone());
                                }
                                ast::ExprKind::Binary { op: ast::BinOp::Either, .. } => {
                                    let mut us = Vec::new();
                                    operands(&op, ast::BinOp::Either, &mut us);
                                    for u in &us {
                                        match &u.kind {
                                            ast::ExprKind::Name(n) => {
                                                if let Some(j) = self.resolve(i, &n.name) {
                                                    p.unites.push(j);
                                                }
                                            }
                                            ast::ExprKind::Struct { entries } => {
                                                p.union_structs.push(entries.clone())
                                            }
                                            _ => {}
                                        }
                                    }
                                    p.others.push(op.clone());
                                }
                                _ => p.others.push(op.clone()),
                            }
                        }
                        p.rights.push(st.clone());
                    }
                }
            }
            for v in [&mut p.narrows, &mut p.copies, &mut p.unites] {
                let mut seen = BTreeSet::new();
                v.retain(|x| seen.insert(*x));
            }
            self.parts.push(p);
        }
        for _ in 0..LANGUAGE_SETS.len() {
            self.parts.push(Parts::default());
        }
    }

    fn is_lang(&self, i: usize) -> Option<&'static (&'static str, &'static str, &'static str)> {
        i.checked_sub(self.n_defs()).and_then(|k| LANGUAGE_SETS.get(k))
    }

    /// Whether an expression written in the definition `i` is a set of many values.
    fn is_set_expr(&mut self, i: usize, e: &ast::Expr) -> bool {
        use ast::ExprKind as K;
        match &e.kind {
            K::Any | K::Never | K::Section(_) | K::Bound { .. } | K::In(_) | K::Regex(_) => true,
            K::Binary { op: ast::BinOp::Either, .. } => true,
            K::Binary { op: ast::BinOp::Both, left, right, .. } => {
                self.is_set_expr(i, left) || self.is_set_expr(i, right)
            }
            K::Name(n) => match self.resolve(i, &n.name) {
                Some(j) => self.is_set(j),
                None => false,
            },
            K::Struct { entries } => {
                let es = entries_of(entries);
                es.is_empty() || es.iter().any(|(_, r, _)| self.is_set_expr(i, r))
            }
            K::Repeat { group, count } => self.is_set_expr(i, group) || self.is_set_expr(i, count),
            K::List { items, rest } => {
                items.iter().any(|x| self.is_set_expr(i, x))
                    || rest.as_ref().is_some_and(|r| self.is_set_expr(i, r))
            }
            _ => false,
        }
    }

    /// Whether the name `i` is a set of many values (a type), not one value.
    fn is_set(&mut self, i: usize) -> bool {
        if self.is_lang(i).is_some() {
            return true;
        }
        if let Some(s) = self.sets[i] {
            return s;
        }
        if !self.busy.insert((0, i)) {
            return false;
        }
        // a struct that writes `has` stands for the set of the values it lets in
        // (`Int32: Int: Within: { … }`, `setkinds.rs`)
        let has = !self.parts[i].is_tag && self.fields(i).iter().any(|f| f.name == "has");
        let p = &self.parts[i];
        let s = if p.is_tag || p.by_pattern {
            false
        } else if has {
            true
        } else if !p.structs.is_empty() {
            !self.open(i).is_empty()
        } else {
            let others = p.others.clone();
            let parents: Vec<usize> = p.narrows.clone();
            others.iter().any(|e| self.is_set_expr(i, e))
                || parents.into_iter().any(|j| self.is_set(j))
        };
        self.busy.remove(&(0, i));
        self.sets[i] = Some(s);
        s
    }

    /// The role of a field written `name: right` in the definition `i`, among `siblings`.
    fn role(&mut self, i: usize, name: &str, right: &ast::Expr, siblings: &BTreeSet<String>) -> Role {
        if self.ev.defs[i].lib && provided_fields(&self.ev.defs[i].name).iter().any(|(f, _)| *f == name) {
            return Role::WorkedOut;
        }
        if let ast::ExprKind::Struct { entries } = &right.kind {
            let inner = entries_of(entries);
            let names: BTreeSet<String> = inner.iter().map(|(n, _, _)| n.clone()).collect();
            // a rule (`has[x: _]: x is Int`): an operation, read at its key; one that says only
            // that its members are any value (`has[x: _]: _`) is one to give
            let rules: Vec<&ast::Rule> = entries
                .iter()
                .filter_map(|en| match en {
                    ast::Entry::Rule(r) => Some(&**r),
                    _ => None,
                })
                .collect();
            if inner.is_empty() && !rules.is_empty() {
                return if rules.iter().all(|r| matches!(r.value.kind, ast::ExprKind::Any)) { Role::Open } else { Role::Operation };
            }
            if inner.is_empty() {
                return Role::Open;
            }
            let roles: Vec<Role> = inner
                .iter()
                .map(|(n, r, _)| self.role(i, n, r, &names))
                .collect();
            let open = roles.iter().any(|r| *r == Role::Open);
            let worked = roles.iter().any(|r| *r == Role::WorkedOut);
            return match (open, worked) {
                (true, true) => Role::Operation,
                (true, false) => Role::Open,
                _ => Role::Given,
            };
        }
        let free = free_names(right);
        if free.iter().any(|f| f != name && siblings.contains(f)) {
            return Role::WorkedOut;
        }
        if self.is_set_expr(i, right) {
            return Role::Open;
        }
        Role::Given
    }

    /// The fields of `i`: its own, then those of what it narrows by and copies in.
    fn fields(&mut self, i: usize) -> Vec<Field> {
        if let Some(f) = &self.fields[i] {
            return f.clone();
        }
        if !self.busy.insert((1, i)) {
            return vec![];
        }
        let structs = self.parts[i].structs.clone();
        let parents: Vec<usize> =
            self.parts[i].narrows.iter().chain(&self.parts[i].copies).copied().collect();
        let mut inherited: Vec<Field> = Vec::new();
        for j in parents {
            for f in self.fields(j) {
                if !inherited.iter().any(|g| g.name == f.name) {
                    inherited.push(f);
                }
            }
        }
        let mut siblings: BTreeSet<String> = inherited.iter().map(|f| f.name.to_string()).collect();
        for s in &structs {
            siblings.extend(entries_of(s).into_iter().map(|(n, _, _)| n));
        }
        let mut own: Vec<Field> = Vec::new();
        for s in &structs {
            for (n, r, doc) in entries_of(s) {
                let role = self.role(i, &n, r, &siblings);
                match own.iter_mut().find(|f| f.name == n) {
                    // a field said in two pieces: worked out in either is worked out
                    Some(f) => {
                        if f.role == Role::Open {
                            f.role = role;
                        }
                        if f.doc.is_none() {
                            f.doc = doc;
                        }
                    }
                    None => own.push(Field { name: n, role, from: i, doc }),
                }
            }
        }
        for f in inherited {
            if !own.iter().any(|g| g.name == f.name) {
                own.push(f);
            }
        }
        self.busy.remove(&(1, i));
        self.fields[i] = Some(own.clone());
        own
    }

    /// The fields of `i` still to give.
    fn open(&mut self, i: usize) -> BTreeSet<String> {
        if let Some(o) = &self.open[i] {
            return o.clone();
        }
        let o: BTreeSet<String> = self
            .fields(i)
            .into_iter()
            .filter(|f| f.role == Role::Open)
            .map(|f| f.name)
            .collect();
        self.open[i] = Some(o.clone());
        o
    }

    /// The kind of value the members of `i` are.
    fn kind(&mut self, i: usize) -> Option<&'static str> {
        if let Some((_, k, _)) = self.is_lang(i) {
            return Some(k);
        }
        if let Some(k) = self.kinds[i] {
            return k;
        }
        if !self.busy.insert((2, i)) {
            return None;
        }
        // the library's `List` makes every list; a struct is a list when it made it, whatever
        // its fields are called
        let list_maker = ["List"].iter().any(|n| self.ev.lib_by_name.get(*n) == Some(&i));
        let k = if list_maker {
            Some("list")
        } else if self.parts[i].is_tag {
            Some("id")
        } else {
            let others = self.parts[i].others.clone();
            let narrows = self.parts[i].narrows.clone();
            let mut found = None;
            for e in &others {
                found = found.or(self.kind_expr(i, e));
            }
            for j in narrows {
                found = found.or(self.kind(j));
            }
            found
        };
        self.busy.remove(&(2, i));
        self.kinds[i] = Some(k);
        k
    }

    fn kind_expr(&mut self, i: usize, e: &ast::Expr) -> Option<&'static str> {
        use ast::ExprKind as K;
        match &e.kind {
            K::Number(n) if n.suffix.is_none() => Some("number"),
            K::Number(_) => None,
            K::Text(_) | K::Regex(_) => Some("text"),
            K::Bool(_) => Some("bool"),
            K::List { .. } | K::Repeat { .. } | K::ListFor(_) | K::Range { .. } | K::Concat { .. } => {
                Some("list")
            }
            K::In(x) => match &x.kind {
                K::List { items, .. } => {
                    let ks: Vec<Option<&str>> = items.iter().map(|m| self.kind_expr(i, m)).collect();
                    let first = ks.first().copied().flatten();
                    (first.is_some() && ks.iter().all(|k| *k == first)).then_some(first).flatten()
                }
                _ => None,
            },
            K::Name(n) => self.resolve(i, &n.name).and_then(|j| self.kind(j)),
            K::Binary { op: ast::BinOp::Either, .. } => {
                let mut us = Vec::new();
                operands(e, ast::BinOp::Either, &mut us);
                let ks: Vec<&'static str> = us.iter().filter_map(|u| self.kind_expr(i, u)).collect();
                let first = ks.first().copied()?;
                ks.iter().all(|k| *k == first).then_some(first)
            }
            K::Binary { op: ast::BinOp::Both, left, right, .. } => {
                self.kind_expr(i, left).or_else(|| self.kind_expr(i, right))
            }
            _ => None,
        }
    }

    /// Every name some definition uses as a set: narrows by, copies in, has as a part of a
    /// union, gives as a field's set, or names in a pattern.
    fn set_used(&mut self) -> Vec<BTreeSet<usize>> {
        let mut by: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); self.n];
        for i in 0..self.n_defs() {
            let p = &self.parts[i];
            for j in p.narrows.iter().chain(&p.copies).chain(&p.unites) {
                by[*j].insert(i);
            }
            let rights = p.rights.clone();
            let mut heads: Vec<String> = Vec::new();
            for st in &rights {
                st.right.each(&mut |e| match &e.kind {
                    ast::ExprKind::Is { pattern, .. } => pattern_sets(pattern, &mut heads),
                    ast::ExprKind::Match { arms, .. } => {
                        arms.iter().for_each(|a| pattern_sets(&a.pattern, &mut heads))
                    }
                    ast::ExprKind::ListFor(f) | ast::ExprKind::StructFor(f) => {
                        for c in &f.clauses {
                            pattern_sets(&c.pattern, &mut heads);
                            if let Some(m) = &c.member {
                                pattern_sets(m, &mut heads);
                            }
                        }
                    }
                    _ => {}
                });
            }
            // the sets fields are given in (`rest: List`, `unit: Unit`), at any depth
            let mut field_sets: Vec<ast::Expr> = Vec::new();
            for st in &rights {
                st.right.each(&mut |e| {
                    if let ast::ExprKind::Struct { entries } = &e.kind {
                        for (_, r, _) in entries_of(entries) {
                            field_sets.push(r.clone());
                        }
                    }
                });
            }
            for r in field_sets {
                if self.is_set_expr(i, &r) {
                    set_heads(&r, &mut heads);
                }
            }
            for h in heads {
                if let Some(j) = self.resolve(i, &h) {
                    if j != i {
                        by[j].insert(i);
                    }
                }
            }
        }
        by
    }

    fn own_fields(&self, i: usize) -> Vec<Field> {
        self.fields[i]
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.from == i)
            .collect()
    }

    fn group(&mut self, i: usize, used: &[BTreeSet<usize>]) -> Group {
        if let Some(g) = self.groups[i] {
            return g;
        }
        if self.is_lang(i).is_some() {
            return Group::Type;
        }
        if !self.busy.insert((3, i)) {
            return Group::Type;
        }
        let g = self.group_of(i, used);
        self.busy.remove(&(3, i));
        self.groups[i] = Some(g);
        g
    }

    fn group_of(&mut self, i: usize, used: &[BTreeSet<usize>]) -> Group {
        let p = &self.parts[i];
        if p.is_tag {
            return Group::Tag;
        }
        if p.by_pattern && p.rights.is_empty() {
            return Group::Value;
        }
        // a rule and nothing else (`inserted[{ x, into }]: …`): a computation, read at its
        // inputs (OPEN_QUESTIONS 139)
        if p.narrows.is_empty()
            && p.unites.is_empty()
            && !p.structs.is_empty()
            && p.structs.iter().all(|s| !s.is_empty() && s.iter().all(|en| matches!(en, ast::Entry::Rule(_))))
        {
            return Group::Operation;
        }
        let parents: Vec<usize> = p.narrows.iter().chain(&p.unites).copied().collect();
        let has_structs = !p.structs.is_empty();
        let union_structs = p.union_structs.clone();
        let structs = p.structs.clone();
        let parent_groups: Vec<Group> = parents.iter().map(|j| self.group(*j, used)).collect();
        let narrows_interface = parent_groups.contains(&Group::Interface);
        let narrows_set = parent_groups.iter().any(|g| matches!(g, Group::Type | Group::Interface));
        let set_used = !used[i].is_empty();
        if !has_structs {
            // a union with a struct of operator fields
            let ops_union = union_structs.iter().any(|s| {
                let es = entries_of(s);
                !es.is_empty() && es.iter().all(|(n, _, _)| is_operator_field(n))
            });
            if ops_union || (narrows_interface && self.is_set(i)) {
                return Group::Interface;
            }
            return if self.is_set(i) { Group::Type } else { Group::Value };
        }
        let fields = self.fields(i);
        let own = self.own_fields(i);
        let open = self.open(i);
        // every own field an operation (or an operator field): it says only what its
        // values can do
        let all_ops = !own.is_empty()
            && own.iter().all(|f| f.role == Role::Operation || is_operator_field(&f.name))
            && !own.iter().any(|f| f.role == Role::Open && !is_operator_field(&f.name));
        if all_ops && open.iter().all(|f| is_operator_field(f)) {
            return Group::Interface;
        }
        // (every field given: a value, unless it narrows a type and stands for a set by its
        // `has`, a narrower set of that type: `Small: Int: Within: { … }`; a structure that
        // describes a set, `rationals: OrderedField: { has: … }`, is a value)
        if open.is_empty() {
            let narrower_set = parent_groups.contains(&Group::Type) && self.is_set(i);
            return if set_used || narrower_set { Group::Type } else { Group::Value };
        }
        let worked = fields.iter().any(|f| f.role == Role::WorkedOut);
        // a struct that says how its values are written (`display`, `repr`) is a type of
        // values to show, not a question to ask
        let shown = fields.iter().any(|f| matches!(f.name.as_str(), "display" | "repr"));
        if worked && !set_used && !narrows_set && !shown {
            return Group::Operation;
        }
        // a field to give that holds an operation: a struct of fields to give only
        // (`has[x: _]: _`), or an operator field to give (`add: Operator`)
        let mut slot = false;
        for s in &structs {
            for (n, r, _) in entries_of(s) {
                // (a statement about the struct itself, `self[i: Nat: < len]: _`, says what its
                // entries are, not a field to give)
                if self.ev.owners.every_has(&n) {
                    continue;
                }
                let is_slot = match &r.kind {
                    // a rule that says only that its members are any value (`has[x: _]: _`)
                    ast::ExprKind::Struct { entries }
                        if !entries.is_empty()
                            && entries.iter().all(|en| matches!(en, ast::Entry::Rule(r) if matches!(r.value.kind, ast::ExprKind::Any))) =>
                    {
                        true
                    }
                    ast::ExprKind::Struct { entries } => {
                        let inner = entries_of(entries);
                        let names: BTreeSet<String> = inner.iter().map(|(n, _, _)| n.clone()).collect();
                        !inner.is_empty()
                            && inner.iter().all(|(m, x, _)| self.role(i, m, x, &names) == Role::Open)
                    }
                    _ => is_operator_field(&n) && self.is_set_expr(i, r),
                };
                slot |= is_slot;
            }
        }
        // narrowing an interface keeps a struct one, unless the interface has nothing to
        // give but operators and the struct adds data to give: then it is a type of values
        // that have those operators (`P: EqualByFields: { x: Int32 }`), where a structure
        // (`AddMonoid: AddSemigroup: { zero: _ }`) stays one
        let own_data = own.iter().any(|f| f.role == Role::Open && !is_operator_field(&f.name));
        let only_operators = parents
            .iter()
            .zip(&parent_groups)
            .filter(|(_, g)| **g == Group::Interface)
            .all(|(j, _)| self.open(*j).iter().all(|f| is_operator_field(f)));
        if slot || (narrows_interface && !(own_data && only_operators)) {
            return Group::Interface;
        }
        Group::Type
    }

    fn run(mut self) -> Outline {
        self.read_parts();
        for i in 0..self.n {
            self.fields(i);
        }
        let used = self.set_used();
        let groups: Vec<Group> = (0..self.n).map(|i| self.group(i, &used)).collect();
        let mut items: Vec<Item> = Vec::with_capacity(self.n);
        for i in 0..self.n {
            let kind = self.kind(i);
            if let Some((name, _, about)) = self.is_lang(i) {
                items.push(Item {
                    name: name.to_string(),
                    file: File::Library,
                    line: 0,
                    group: Group::Type,
                    kind,
                    about: Some(about),
                    narrows: vec![],
                    copies: vec![],
                    unites: vec![],
                    mentions: vec![],
                    fields: vec![],
                    family_of: None,
                    behind: vec![],
                    operators_of: vec![],
                });
                continue;
            }
            let d = self.ev.defs[i].clone();
            let file = if d.lib {
                File::Library
            } else if d.scope == 0 {
                File::Program
            } else {
                File::Included(self.ev.scope_modules.get(d.scope).cloned().flatten())
            };
            let line = d
                .sources
                .iter()
                .map(|s| match s {
                    Source::Stmt(st) | Source::Pat(st) => st.span.start().line,
                })
                .min()
                .unwrap_or(0);
            let fields = self.fields(i);
            let p = &self.parts[i];
            let (narrows, copies, unites) = (p.narrows.clone(), p.copies.clone(), p.unites.clone());
            let field_names: BTreeSet<String> = fields.iter().map(|f| f.name.to_string()).collect();
            let mut mentions: Vec<usize> = Vec::new();
            let rights = p.rights.clone();
            for st in &rights {
                for n in free_names(&st.right) {
                    if field_names.contains(&n) || self.ev.owners.every_has(&n) || n == d.name {
                        continue;
                    }
                    if let Some(j) = self.resolve(i, &n) {
                        if j != i
                            && !narrows.contains(&j)
                            && !copies.contains(&j)
                            && !unites.contains(&j)
                            && !mentions.contains(&j)
                        {
                            mentions.push(j);
                        }
                    }
                }
            }
            let family_of = p.union_structs.iter().find_map(|s| {
                let es = entries_of(s);
                match es.as_slice() {
                    [(n, _, _)] if is_operator_field(n) => Some(n.clone()),
                    _ => None,
                }
            });
            let operators_of = if d.lib {
                OPERATOR_FIELDS
                    .iter()
                    .filter(|(_, home, _)| *home == d.name)
                    .map(|(k, _, _)| *k)
                    .collect()
            } else {
                vec![]
            };
            items.push(Item {
                name: d.name.to_string(),
                file,
                line,
                group: groups[i],
                kind,
                about: None,
                narrows,
                copies,
                unites,
                mentions,
                fields,
                family_of,
                behind: vec![],
                operators_of,
            });
        }
        // the operations behind the fields of every name that is not itself an operation
        for i in 0..self.n_defs() {
            if groups[i] == Group::Operation {
                continue;
            }
            let structs = self.parts[i].structs.clone();
            for s in &structs {
                for (n, r, _) in entries_of(s) {
                    let mut out = Vec::new();
                    tails(r, &n, &mut out, true);
                    for (o, path) in out {
                        if let Some(j) = self.resolve(i, &o) {
                            if groups[j] == Group::Operation && !items[j].behind.contains(&(i, path.clone())) {
                                items[j].behind.push((i, path));
                            }
                        }
                    }
                }
            }
        }
        Outline { items }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(o: &'a Outline, name: &str) -> &'a Item {
        o.items
            .iter()
            .find(|it| it.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }

    fn names(o: &Outline, ids: &[usize]) -> Vec<String> {
        ids.iter().map(|i| o.items[*i].name.clone()).collect()
    }

    #[test]
    fn the_librarys_groups() {
        let o = outline("", Files::Refused).unwrap();
        let g = |n: &str| item(&o, n).group;
        for t in ["Int", "Nat", "Int32", "Rational", "Bool", "List", "NonEmpty", "Str", "NumberPair"] {
            assert_eq!(g(t), Group::Type, "{t}");
        }
        for t in ["Equivalence", "Ring", "OrderedField"] {
            assert_eq!(g(t), Group::Interface, "{t}");
        }
        for t in ["join", "split", "format", "same", "order", "inserted", "run", "replace"] {
            assert_eq!(g(t), Group::Operation, "{t}");
        }
        for t in ["None", "Less", "Missing"] {
            assert_eq!(g(t), Group::Tag, "{t}");
        }
        assert_eq!(g("rationals"), Group::Value);
        assert_eq!(item(&o, "Int").kind, Some("number"));
        assert_eq!(item(&o, "Int8").kind, Some("number"));
        assert_eq!(item(&o, "List").kind, Some("list"));
        assert_eq!(item(&o, "Bool").kind, Some("bool"));
    }

    #[test]
    fn what_narrows_what() {
        let o = outline("", Files::Refused).unwrap();
        let nat = item(&o, "Nat");
        assert_eq!(names(&o, &nat.narrows), ["Int"]);
        assert_eq!(names(&o, &item(&o, "NonEmpty").narrows), ["List"]);
        let fmt = o.items.iter().position(|it| it.name == "format").unwrap();
        // `format` is used in `Html`'s `html` and is behind it
        let html = o.items.iter().position(|it| it.name == "Html").unwrap();
        assert!(o.items[html].mentions.contains(&fmt));
        let insert = item(&o, "inserted");
        assert!(insert.behind.iter().any(|(t, f)| o.items[*t].name == "List" && f == "sorted"), "{:?}", insert.behind);
    }

    // a list is what the library's `List` made, whatever the fields are called
    #[test]
    fn a_struct_with_fields_called_first_and_rest_is_no_list() {
        let src = "p: { first: 1, rest: 2, len: 2 };\nq: List: { len: 1, self[0]: 1 };\n";
        let o = outline(src, Files::Refused).unwrap();
        assert_eq!(item(&o, "p").kind, None);
        assert_eq!(item(&o, "q").kind, Some("list"));
        assert_eq!(item(&o, "List").kind, Some("list"));
        assert_eq!(item(&o, "NonEmpty").kind, Some("list"));
    }

    #[test]
    fn a_programs_names_among_the_librarys() {
        let src = "P: Checked: { x: Int32, y: Int32, valid_if: x < y };\nRoom: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\nBox: { ..Room, d: Int32 };\nT: Span: { };\nlen_of: { text: Str, n: text.len };\n";
        let o = outline(src, Files::Refused).unwrap();
        let p = o.find("P", &File::Program).unwrap();
        let by = o.find("Checked", &File::Library).unwrap();
        assert_eq!(o.items[p].narrows, vec![by]);
        assert_eq!(o.items[p].group, Group::Type);
        let room = o.find("Room", &File::Program).unwrap();
        assert_eq!(item(&o, "Box").copies, vec![room]);
        assert_eq!(item(&o, "Room").group, Group::Type, "kitchen narrows by it");
        assert_eq!(item(&o, "kitchen").group, Group::Value);
        // every field given, and a set by its `has`: a narrower set of numbers, not a value
        let small = outline("Small: Int: Within: { lo: 0, hi: 9 };\n", Files::Refused).unwrap();
        assert_eq!(item(&small, "Small").group, Group::Type);
        assert_eq!(item(&o, "len_of").group, Group::Operation);
        let room = item(&o, "Room");
        assert!(room.fields.iter().any(|f| f.name == "area" && f.role == Role::WorkedOut));
        let t = o.find("T", &File::Program).unwrap();
        let to = o.find("Span", &File::Library).unwrap();
        assert_eq!(o.items[t].narrows, vec![to]);
        // a name the program defines again is the program's
        let o = outline("join: 3;\nx: join + 1;", Files::Refused).unwrap();
        let x = o.find("x", &File::Program).unwrap();
        let j = o.find("join", &File::Program).unwrap();
        assert_eq!(o.items[x].mentions, vec![j]);
    }
}

