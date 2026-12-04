//! Where a name or a field written in a program is defined (the web REPL's "show
//! definition"), answered by the compiler's own name resolution rather than by reading the
//! text.
//!
//! The program is compiled once with every name and field it reads noted at the place it is
//! written (`Ev::uses`): a name as `Ev::meaning` found it (a field of the struct whose braces
//! it is in, a name a pattern made, a name of a file or of the library, `^name` counted out),
//! a field with the value it is read from. A field's definition is then found in that value:
//! the statements of its struct that write it (the program's, or the library's in
//! `prelude.graph`), the provided part (section 10) for what the language cannot state, or
//! the library's definition of the value's kind (`Cons` for a list's `sum`).
//!
//! A place the compile did not reach (the program does not build, or an arm never worked
//! out) is answered from the syntax alone: the patterns and braces around it, the program's
//! statements, the library's, and the sets of the language.

use super::eval::{in_library, Ev, Meaning, Source};
use super::include::Files;
use super::val::{Env, Piece, Root, StructV, V};
use super::view::Bounds;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

/// What a name or a field written at a place was found to be.
pub enum Noted {
    Name { meaning: Meaning, value: Option<V> },
    Field { base: V, value: Option<V> },
}

/// Which file a place is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum File {
    /// The program compiled.
    Program,
    /// `prelude.graph`.
    Library,
    /// A file the program includes (its module's name, when it has one).
    Included(Option<String>),
}

/// Where a name or field is written as being defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub file: File,
    /// The name's line (1-based) and its columns (0-based characters, end not included).
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    /// The first and last lines of the statement it is in.
    pub first_line: usize,
    pub last_line: usize,
    /// For a place in the library, the library's definition it is in (`replace`).
    pub of: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A name of the program or of the library.
    Name,
    /// A field: read with `.`, or a name in braces that is one of the struct's fields.
    Field,
    /// A name a pattern made (a `match` arm, a `for`).
    Local,
    /// A set of the language (`Int32`, `Str`, section 2).
    Set,
    /// Something nothing defines here.
    Nothing,
}

/// A field the compiler works out itself (section 10, "the provided part").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provided {
    /// What kind of value has it: `number`, `text`, `list`, `bool`, `id`, `struct`, `set`,
    /// `map` (the keys of `library::KIND_FIELDS`).
    pub on: String,
    /// The library struct whose field it is (`replace` for `text_after`), when it is one.
    pub of: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub kind: Kind,
    /// Where it is defined; empty when nothing written defines it.
    pub places: Vec<Place>,
    /// Its value, or its set when the value is not known, as the REPL writes it.
    pub value: Option<String>,
    pub provided: Option<Provided>,
    /// The place clicked is where it is defined (the left of its statement, a pattern).
    pub here: bool,
    /// Whether the program built: when not, the answer is read from the syntax alone.
    pub built: bool,
}

/// The definition of the name or field written at `line` (1-based) and `col` (0-based, in
/// characters) of `src`: `Ok(None)` when no name is there, an error when `src` does not
/// read.
pub fn definition_at(
    src: &str,
    files: Files,
    line: usize,
    col: usize,
) -> Result<Option<Definition>, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message.clone())?;
    let mut finder = Finder {
        line,
        col,
        frames: vec![],
        found: None,
        all: None,
    };
    finder.items(&program.items);
    let Some((target, frames)) = finder.found else {
        return Ok(None);
    };
    let built = crate::Source::text(src)
        .files(files)
        .noting_uses()
        .evaluate()
        .ok();
    let mut d = match &built {
        Some(p) => {
            let mut ev = p.ev.borrow_mut();
            let saved = ev.save();
            let d = ev.definition(&target, &frames, &program);
            ev.restore(saved);
            d
        }
        None => from_syntax(&target, &frames, &program),
    };
    d.built = built.is_some();
    Ok(Some(d))
}

/// One place a name or field is written (`uses_at`): its line (1-based) and columns (0-based
/// characters, end not included), and whether it is written there as being defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    pub defines: bool,
}

/// Every place of `src` that writes the same name or field as the one at `line` and `col`:
/// the same by the compiler's resolution (each place's definition is the same), not by
/// spelling, so a field `count` of one struct is not a use of another struct's `count`.
/// `Ok(None)` when no name is there; the places come in the order written.
pub fn uses_at(
    src: &str,
    files: Files,
    line: usize,
    col: usize,
) -> Result<Option<(Definition, Vec<Use>)>, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message.clone())?;
    let mut finder = Finder {
        line,
        col,
        frames: vec![],
        found: None,
        all: None,
    };
    finder.items(&program.items);
    let Some((target, frames)) = finder.found else {
        return Ok(None);
    };
    let mut every = Finder {
        line,
        col,
        frames: vec![],
        found: None,
        all: Some(vec![]),
    };
    every.items(&program.items);
    let every = every.all.unwrap_or_default();
    let built = crate::Source::text(src)
        .files(files)
        .noting_uses()
        .evaluate()
        .ok();
    let resolve = |t: &Target, f: &[SFrame]| -> Definition {
        match &built {
            Some(p) => {
                let mut ev = p.ev.borrow_mut();
                let saved = ev.save();
                let d = ev.definition(t, f, &program);
                ev.restore(saved);
                d
            }
            None => from_syntax(t, f, &program),
        }
    };
    let mut d = resolve(&target, &frames);
    d.built = built.is_some();
    if d.kind == Kind::Nothing {
        return Ok(Some((d, vec![])));
    }
    // two places are one when they are at one name (the statements around may be read
    // wider or narrower, by the compile or by the syntax alone)
    let at = |p: &Place| (p.file.clone(), p.line, p.col);
    let same = |o: &Definition| {
        o.kind == d.kind
            && o.name == d.name
            && if d.places.is_empty() {
                o.places.is_empty() && o.provided == d.provided
            } else {
                o.places.iter().any(|p| d.places.iter().any(|q| at(p) == at(q)))
            }
    };
    let mut uses = Vec::new();
    for (t, f) in &every {
        let (name, defines) = match t {
            Target::Use { name, .. } | Target::Read { name } => (name, false),
            Target::Def { name, .. } => (name, true),
        };
        if name.name != d.name {
            continue;
        }
        // a place that defines it is one of its places
        let (s0, here) = (name.span.start(), |p: &Place| p.file == File::Program);
        let own = defines
            && d.places.iter().any(|p| here(p) && p.line == s0.line && p.col == s0.column);
        if own || same(&resolve(t, f)) {
            let (s, e) = (name.span.start(), name.span.end());
            let u = Use {
                line: s.line,
                col: s.column,
                end_col: e.column,
                defines,
            };
            if !uses.contains(&u) {
                uses.push(u);
            }
        }
    }
    uses.sort_by_key(|u| (u.line, u.col));
    Ok(Some((d, uses)))
}

/// A name read where the program writes it, as the compile found it (`noted_uses`): where it
/// is written (line from 1, column from 0 in chars), how many `^`s are before it, and its
/// definition.
#[derive(Clone, Debug)]
pub struct NotedUse {
    pub name: String,
    pub line: usize,
    pub col: usize,
    pub up: u32,
    pub definition: Definition,
}

/// Every name `src` reads that its compile reached, each with the definition the compiler's
/// own lookup found for it (`Ev::meaning`, noted while compiling): what the names and scopes
/// written in the language (`tooling.graph`) are checked against. A name the compile did not
/// reach (an arm never worked out) is not in the list. An error when `src` does not read or
/// does not build.
pub fn noted_uses(src: &str, files: Files) -> Result<Vec<NotedUse>, String> {
    let program = ast::parse_program_str(src).map_err(|e| e.message.clone())?;
    let mut every = Finder { line: 0, col: 0, frames: vec![], found: None, all: Some(vec![]) };
    every.items(&program.items);
    let every = every.all.unwrap_or_default();
    let built = crate::Source::text(src).files(files).noting_uses().evaluate().map_err(|e| e.to_string())?;
    let mut ev = built.ev.borrow_mut();
    let saved = ev.save();
    let mut out = Vec::new();
    for (t, f) in &every {
        let Target::Use { name, up } = t else { continue };
        let reached = ev.uses.as_ref().is_some_and(|u| matches!(u.get(&key(name)), Some(Noted::Name { .. })));
        if !reached {
            continue;
        }
        let s = name.span.start();
        let definition = ev.definition(t, f, &program);
        out.push(NotedUse { name: name.name.to_string(), line: s.line, col: s.column, up: *up, definition });
    }
    ev.restore(saved);
    out.sort_by_key(|u| (u.line, u.col));
    out.dedup_by_key(|u| (u.line, u.col));
    Ok(out)
}

// ---------------------------------------------------------------- what is at the place

/// What the place holds.
#[derive(Clone)]
enum Target {
    /// A name read (`up`: the `^`s written before it).
    Use { name: ast::Name, up: u32 },
    /// A field read with `.`.
    Read { name: ast::Name },
    /// A name being defined: at the top of the file (`top`), or in braces or a pattern.
    Def {
        name: ast::Name,
        top: bool,
        field: bool,
    },
}

/// The names around a place, from the syntax: those a pattern made (`local`) or the
/// statements of the braces it is in.
#[derive(Clone)]
struct SFrame {
    local: bool,
    names: Vec<(ast::Name, Span)>,
}

struct Finder {
    line: usize,
    col: usize,
    frames: Vec<SFrame>,
    found: Option<(Target, Vec<SFrame>)>,
    /// When every name and field is wanted (`uses_at`), not the one at the place: each with
    /// the names around it.
    all: Option<Vec<(Target, Vec<SFrame>)>>,
}

impl Finder {
    fn hit(&self, n: &ast::Name) -> bool {
        if self.all.is_some() {
            return true;
        }
        let (s, e) = (n.span.start(), n.span.end());
        s.line == self.line && s.column <= self.col && self.col <= e.column
    }
    fn found(&mut self, t: Target) {
        if let Some(all) = &mut self.all {
            all.push((t, self.frames.clone()));
            return;
        }
        if self.found.is_none() {
            self.found = Some((t, self.frames.clone()));
        }
    }
    fn items(&mut self, items: &[ast::Item]) {
        for it in items {
            match it {
                ast::Item::Statement(st) => self.statement(st, true),
                // an included file's statements carry the places of that file
                _ => {}
            }
        }
    }
    fn statement(&mut self, st: &ast::Statement, top: bool) {
        // `{ x }` is `x: ^x`, both written at one place: it reads the `x` outside
        if let (Some(n), ast::ExprKind::Outer { name, .. }) = (st.left.as_name(), &st.right.kind) {
            if n.span.start() == name.span.start() {
                self.expr(&st.right);
                return;
            }
        }
        match &st.left {
            ast::Left::Pattern(p) => self.pattern(p, Some(top)),
            ast::Left::Condition(e) => self.expr(e),
        }
        self.expr(&st.right);
    }
    /// `def`: the names are defined here (at the top, or as fields), else made by a pattern.
    fn pattern(&mut self, p: &ast::Pattern, def: Option<bool>) {
        match &p.kind {
            ast::PatternKind::Name(n) if self.hit(n) => self.found(Target::Def {
                name: n.clone(),
                top: def == Some(true),
                field: def == Some(false),
            }),
            ast::PatternKind::Name(_) | ast::PatternKind::Any => {}
            ast::PatternKind::Within { pattern, set } => {
                self.pattern(pattern, def);
                self.expr(set);
            }
            ast::PatternKind::List { items, rest } => {
                for x in items {
                    self.pattern(x, def);
                }
                if let Some(r) = rest {
                    self.pattern(r, def);
                }
            }
            ast::PatternKind::Struct { fields } => {
                for f in fields {
                    self.pattern(&f.pattern, def);
                }
            }
            ast::PatternKind::Seq { parts } => {
                for x in parts {
                    self.pattern(x.inner(), def);
                }
            }
            ast::PatternKind::Test(e) => self.expr(e),
        }
    }
    fn with_local<T>(&mut self, p: &ast::Pattern, f: impl FnOnce(&mut Finder) -> T) -> T {
        let names = p.names().into_iter().map(|n| (n.clone(), p.span)).collect();
        self.frames.push(SFrame { local: true, names });
        let r = f(self);
        self.frames.pop();
        r
    }
    fn expr(&mut self, e: &ast::Expr) {
        use ast::ExprKind as K;
        if self.found.is_some() {
            return;
        }
        match &e.kind {
            K::Name(n) if self.hit(n) => self.found(Target::Use {
                name: n.clone(),
                up: 0,
            }),
            K::Outer { name, up } if self.hit(name) => self.found(Target::Use {
                name: name.clone(),
                up: *up,
            }),
            K::Field { base, name } => {
                self.expr(base);
                if self.hit(name) {
                    self.found(Target::Read { name: name.clone() });
                }
            }
            K::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            K::Slice { base, from, to } => {
                self.expr(base);
                for x in [from, to].into_iter().flatten() {
                    self.expr(x);
                }
            }
            K::Range { from, to } => {
                self.expr(from);
                if let Some(t) = to {
                    self.expr(t);
                }
            }
            K::Neg(x) | K::Not(x) | K::In(x) => self.expr(x),
            K::Bound { value, .. } => self.expr(value),
            K::Is { value, pattern } => {
                self.expr(value);
                self.pattern(pattern, None);
            }
            K::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            K::List { items, rest } => {
                for x in items {
                    self.expr(x);
                }
                if let Some(r) = rest {
                    self.expr(r);
                }
            }
            K::Concat { parts, .. } => {
                for x in parts {
                    self.expr(x.inner());
                }
            }
            K::Repeat { group, count } => {
                self.expr(group);
                self.expr(count);
            }
            K::Struct { entries } => {
                let mut names = Vec::new();
                for en in entries {
                    if let ast::Entry::Statement(st) = en {
                        if let ast::Left::Pattern(p) = &st.left {
                            names.extend(p.names().into_iter().map(|n| (n.clone(), st.span)));
                        }
                    }
                }
                self.frames.push(SFrame {
                    local: false,
                    names,
                });
                for en in entries {
                    match en {
                        ast::Entry::Statement(st) => self.statement(st, false),
                        ast::Entry::Copy { from, .. } => self.expr(from),
                        ast::Entry::Rule(r) => {
                            self.pattern(&r.key, None);
                            self.with_local(&r.key, |f| f.expr(&r.value));
                        }
                    }
                }
                self.frames.pop();
            }
            K::ListFor(f) | K::StructFor(f) => {
                let depth = self.frames.len();
                for ast::Clause { pattern, list, .. } in &f.clauses {
                    self.expr(list);
                    self.pattern(pattern, None);
                    // a `for` is one scope: a name an earlier part made, said again here, is
                    // the same name, with the places of both
                    let mut names: Vec<(ast::Name, Span)> = Vec::new();
                    for n in pattern.names() {
                        for f in &self.frames[depth..] {
                            names.extend(f.names.iter().filter(|(m, _)| m.name == n.name).cloned());
                        }
                        names.push((n.clone(), pattern.span));
                    }
                    self.frames.push(SFrame { local: true, names });
                }
                self.expr(&f.body);
                self.frames.truncate(depth);
            }
            K::Match { subject, arms } => {
                self.expr(subject);
                for a in arms {
                    self.pattern(&a.pattern, None);
                    self.with_local(&a.pattern, |f| f.expr(&a.result));
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- places

fn place(file: File, name: &ast::Name, statement: Span, of: Option<String>) -> Place {
    let (s, e) = (name.span.start(), name.span.end());
    Place {
        file,
        line: s.line,
        col: s.column,
        end_col: e.column,
        first_line: statement.start().line,
        last_line: statement.end().line.max(s.line),
        of,
    }
}

/// The names a statement's left makes that are spelled `name`.
fn left_names<'a>(st: &'a ast::Statement, name: &str) -> Vec<&'a ast::Name> {
    match &st.left {
        ast::Left::Pattern(p) => p.names().into_iter().filter(|n| n.name == name).collect(),
        ast::Left::Condition(_) => vec![],
    }
}

/// The sets of the language (section 2), which no statement writes (the generator reads
/// them too: every other set is a statement of the library).
pub const SETS: &[&str] = &["Number", "Str", "Id"];

/// The library's statements (`library::library_program`, read once).
fn library_program() -> std::rc::Rc<ast::Program> {
    super::library::library_program().unwrap_or_else(|_| std::rc::Rc::new(ast::Program { items: vec![], doc: None, silences: vec![], parts: vec![] }))
}

/// The places the library defines a name at (its statements, or its `id`).
fn library_places(items: &[ast::Item], name: &str) -> Vec<Place> {
    let mut out = Vec::new();
    for it in items {
        match it {
            ast::Item::Statement(st) => {
                for n in left_names(st, name) {
                    out.push(place(File::Library, n, st.span, Some(name.to_string())));
                }
            }
            _ => {}
        }
    }
    out
}

/// The statements in the braces of the library's definition `of` that write `field`.
fn library_field_places(items: &[ast::Item], of: &str, field: &str) -> Vec<Place> {
    fn braces(e: &ast::Expr, field: &str, of: &str, out: &mut Vec<Place>) {
        match &e.kind {
            ast::ExprKind::Struct { entries } => {
                for en in entries {
                    if let ast::Entry::Statement(st) = en {
                        for n in left_names(st, field) {
                            out.push(place(File::Library, n, st.span, Some(of.to_string())));
                        }
                    }
                }
            }
            ast::ExprKind::Binary { left, right, .. } => {
                braces(left, field, of, out);
                braces(right, field, of, out);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for it in items {
        if let ast::Item::Statement(st) = it {
            if st.left.as_name().is_some_and(|n| n.name == of) {
                braces(&st.right, field, of, &mut out);
            }
        }
    }
    out
}

/// The program's own statements about `name`, at the top of the file.
fn program_places(program: &ast::Program, name: &str) -> Vec<Place> {
    let mut out = Vec::new();
    for it in &program.items {
        match it {
            ast::Item::Statement(st) => {
                for n in left_names(st, name) {
                    out.push(place(File::Program, n, st.span, None));
                }
            }
            _ => {}
        }
    }
    out
}

/// The nearest name `up` out spelled `name` that the syntax around the place makes:
/// whether a pattern made it, and its places.
fn nearest(frames: &[SFrame], name: &str, up: u32) -> Option<(bool, Vec<Place>)> {
    let mut skip = up;
    for f in frames.iter().rev() {
        let ps: Vec<Place> = f
            .names
            .iter()
            .filter(|(n, _)| n.name == name)
            .map(|(n, sp)| place(File::Program, n, *sp, None))
            .collect();
        if ps.is_empty() {
            continue;
        }
        if skip == 0 {
            return Some((f.local, ps));
        }
        skip -= 1;
    }
    None
}

fn definition(name: &str, kind: Kind, places: Vec<Place>) -> Definition {
    Definition {
        name: name.to_string(),
        kind,
        places,
        value: None,
        provided: None,
        here: false,
        built: false,
    }
}

/// The answer from the syntax alone (the program did not build).
fn from_syntax(target: &Target, frames: &[SFrame], program: &ast::Program) -> Definition {
    match target {
        Target::Def { name, top, field } => {
            let places = if *top {
                program_places(program, &name.name)
            } else {
                vec![place(File::Program, name, name.span, None)]
            };
            let kind = match (top, field) {
                (true, _) => Kind::Name,
                (_, true) => Kind::Field,
                _ => Kind::Local,
            };
            Definition {
                here: true,
                ..definition(&name.name, kind, places)
            }
        }
        Target::Use { name, up } => {
            if let Some((local, ps)) = nearest(frames, &name.name, *up) {
                let kind = if local { Kind::Local } else { Kind::Field };
                return definition(&name.name, kind, ps);
            }
            let own = program_places(program, &name.name);
            if !own.is_empty() && *up == 0 {
                return definition(&name.name, Kind::Name, own);
            }
            let lib = library_places(&library_program().items, &name.name);
            if !lib.is_empty() {
                return definition(&name.name, Kind::Name, lib);
            }
            if SETS.contains(&name.name.as_str()) {
                return definition(&name.name, Kind::Set, vec![]);
            }
            definition(&name.name, Kind::Nothing, vec![])
        }
        // which field it is depends on the value it is read from, known only from a compile
        Target::Read { name } => definition(&name.name, Kind::Field, vec![]),
    }
}

// ---------------------------------------------------------------- the evaluator's answer

fn key(n: &ast::Name) -> (usize, usize) {
    let s = n.span.start();
    (s.line, s.column)
}

/// Which file a scope is in.
fn file_of(env: &Env, ev: &Ev) -> File {
    match env.root {
        Root::Library => File::Library,
        Root::Scope(k) => File::Included(ev.scope_modules.get(k as usize).cloned().flatten()),
        Root::File | Root::Other => File::Program,
    }
}

impl Ev {
    /// Notes what a name written in `env` was found to be (only while recording, and only
    /// for names the program writes, not the library's).
    pub(crate) fn note_name(
        &mut self,
        n: &ast::Name,
        up: u32,
        env: &Env,
        r: &Result<V, super::Error>,
    ) {
        if self.uses.is_none() || in_library(env) {
            return;
        }
        let meaning = self.meaning(n, env, up);
        let value = r.as_ref().ok().cloned();
        let k = key(n);
        let uses = self.uses.as_mut().expect("checked above");
        let better = match uses.get(&k) {
            Some(Noted::Name { value: old, .. }) => old.is_none() || matches!(old, Some(V::Any)),
            Some(_) => false,
            None => true,
        };
        if better {
            uses.insert(k, Noted::Name { meaning, value });
        }
    }

    /// Notes the value a field written in `env` is read from.
    pub(crate) fn note_field(
        &mut self,
        n: &ast::Name,
        env: &Env,
        base: V,
        r: &Result<V, super::Error>,
    ) {
        if in_library(env) {
            return;
        }
        let value = r.as_ref().ok().cloned();
        let k = key(n);
        let Some(uses) = self.uses.as_mut() else {
            return;
        };
        let better = match uses.get(&k) {
            Some(Noted::Field { value: old, .. }) => old.is_none() || matches!(old, Some(V::Any)),
            Some(_) => false,
            None => true,
        };
        if better {
            uses.insert(k, Noted::Field { base, value });
        }
    }

    /// A value as the REPL writes it: its view, or its set when it is not known.
    fn value_text(&mut self, v: &V) -> String {
        let sp = Span::call_site();
        let b = Bounds {
            bounded: true,
            known: false,
        };
        let s = match self.view_text(v, b, sp) {
            Ok(s) => s,
            Err(_) => self.set_text(v, 0),
        };
        cut(&s, 300)
    }

    /// The library's definition a line of `prelude.graph` is in.
    fn library_def_at(&self, line: usize) -> Option<String> {
        self.defs[self.n_user..].iter().find_map(|d| {
            d.sources.iter().find_map(|s| match s {
                Source::Stmt(st) | Source::Pat(st) => {
                    let (a, b) = (st.span.start().line, st.span.end().line);
                    (a <= line && line <= b).then(|| d.name.clone())
                }
            })
        })
    }

    /// Where `defs[i]` is defined: every statement about it.
    fn def_places(&self, i: usize) -> Vec<Place> {
        let d = &self.defs[i];
        let file = if d.lib {
            File::Library
        } else if d.scope == 0 {
            File::Program
        } else {
            File::Included(self.scope_modules.get(d.scope).cloned().flatten())
        };
        let of = d.lib.then(|| d.name.clone());
        let mut out = Vec::new();
        for s in &d.sources {
            match s {
                Source::Stmt(st) | Source::Pat(st) => {
                    for n in left_names(st, &d.name) {
                        out.push(place(file.clone(), n, st.span, of.clone()));
                    }
                }
            }
        }
        out
    }

    /// Where a struct value's field is written: the statements of its pieces that write it,
    /// and whether the provided part works it out.
    fn field_places(&self, sv: &StructV, f: &str) -> (Vec<Place>, Option<Provided>) {
        let mut places = Vec::new();
        let mut provided = None;
        // the library's definition the value is made from, when it is one
        let lib_of = sv.pieces.iter().find_map(|p| match p {
            Piece::Lit { lit, env, .. } if in_library(env) => self.library_def_at(lit.line),
            _ => None,
        });
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, env, .. } => {
                    if skip.contains(f) || !lit.written.contains(f) {
                        continue;
                    }
                    let file = file_of(env, self);
                    let of = (file == File::Library)
                        .then(|| self.library_def_at(lit.line))
                        .flatten();
                    for st in &lit.stmts {
                        for n in left_names(st, f) {
                            let pl = place(file.clone(), n, st.span, of.clone());
                            if !places.contains(&pl) {
                                places.push(pl);
                            }
                        }
                    }
                }
                Piece::Provided { name, .. } if name == f => {
                    provided = Some(Provided {
                        on: "struct".into(),
                        of: lib_of.clone(),
                    });
                }
                _ => {}
            }
        }
        (places, provided)
    }

    /// The structs a value may be, looked through what is not known about it.
    fn structs_in(&mut self, v: &V, out: &mut Vec<Rc<StructV>>, depth: u32) {
        if depth > 8 {
            return;
        }
        match v {
            V::Struct(sv) => out.push(sv.clone()),
            V::Lazy(i) => {
                if let Ok(Some(x)) = self.resolve_lazy(*i) {
                    self.structs_in(&x, out, depth + 1);
                }
            }
            V::Res(_, s) | V::Guarded(_, s) => self.structs_in(s, out, depth + 1),
            V::Choice(_, a, b) => {
                self.structs_in(a, out, depth + 1);
                self.structs_in(b, out, depth + 1);
            }
            V::Union(xs) | V::Inter(xs) => {
                for x in xs.iter() {
                    self.structs_in(x, out, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// Where the field `f` of the value `base` is defined.
    fn field_of(&mut self, base: &V, f: &str) -> (Vec<Place>, Option<Provided>) {
        let mut svs = Vec::new();
        self.structs_in(base, &mut svs, 0);
        let mut places: Vec<Place> = Vec::new();
        let mut provided = None;
        for sv in svs.iter().filter(|sv| sv.has(f)) {
            let (ps, pr) = self.field_places(sv, f);
            for p in ps {
                if !places.contains(&p) {
                    places.push(p);
                }
            }
            provided = provided.or(pr);
        }
        if !places.is_empty() || provided.is_some() {
            return (places, provided);
        }
        // a field every value of its kind has (section 10): written in the library, or
        // provided
        let (kind, _) = self.value_shape(base);
        let homes: Vec<&str> = match (kind, super::library::operator_home(kind, f)) {
            (_, Some(h)) => vec![h],
            ("list", None) => vec!["Empty", "Cons"],
            _ => vec![],
        };
        let lib = library_program();
        let items = &lib.items;
        for h in homes {
            places.extend(library_field_places(&items, h, f));
            if super::library::provided_fields(h)
                .iter()
                .any(|(n, _)| *n == f)
            {
                provided = Some(Provided {
                    on: kind.to_string(),
                    of: Some(h.to_string()),
                });
            }
        }
        let of_kind = super::library::KIND_FIELDS
            .iter()
            .any(|(k, fs)| *k == kind && fs.contains(&f));
        if places.is_empty() && of_kind {
            provided = Some(Provided {
                on: kind.to_string(),
                of: None,
            });
        }
        (places, provided)
    }

    fn definition(
        &mut self,
        target: &Target,
        frames: &[SFrame],
        program: &ast::Program,
    ) -> Definition {
        match target {
            Target::Def {
                name, top: true, ..
            } => {
                let mut d = from_syntax(target, frames, program);
                if let Some(i) = self.by_name.get(name.name.as_str()).copied() {
                    if !self.defs[i].lib {
                        d.places = self.def_places(i);
                    }
                    if let Ok(v) = self.name_value(i) {
                        d.value = Some(self.value_text(&v));
                    }
                }
                d
            }
            Target::Def { .. } => from_syntax(target, frames, program),
            Target::Use { name, up } => {
                let noted = self.uses.as_ref().and_then(|u| match u.get(&key(name)) {
                    Some(Noted::Name { meaning, value }) => Some((meaning.clone(), value.clone())),
                    _ => None,
                });
                let Some((meaning, value)) = noted else {
                    return from_syntax(target, frames, program);
                };
                let mut d = match meaning {
                    Meaning::Field(this) => {
                        let (places, provided) = self.field_places(&this, &name.name);
                        Definition {
                            provided,
                            ..definition(&name.name, Kind::Field, places)
                        }
                    }
                    // (a use worked out as a frame of slots: only in the plain way, never
                    // while the tooling notes names)
                    Meaning::Slot(fr) if fr.made().is_some() => {
                        let this = fr.made().expect("made");
                        let (places, provided) = self.field_places(&this, &name.name);
                        Definition {
                            provided,
                            ..definition(&name.name, Kind::Field, places)
                        }
                    }
                    Meaning::Slot(_) | Meaning::Member(..) | Meaning::Local(_) => {
                        let places = nearest(frames, &name.name, *up)
                            .map(|(_, ps)| ps)
                            .unwrap_or_default();
                        definition(&name.name, Kind::Local, places)
                    }
                    Meaning::Def { i, .. } => {
                        definition(&name.name, Kind::Name, self.def_places(i))
                    }
                    Meaning::Outside if SETS.contains(&name.name.as_str()) => {
                        definition(&name.name, Kind::Set, vec![])
                    }
                    Meaning::Outside => definition(&name.name, Kind::Nothing, vec![]),
                };
                d.value = value.map(|v| self.value_text(&v));
                d
            }
            Target::Read { name } => {
                let noted = self.uses.as_ref().and_then(|u| match u.get(&key(name)) {
                    Some(Noted::Field { base, value }) => Some((base.clone(), value.clone())),
                    _ => None,
                });
                let Some((base, value)) = noted else {
                    return from_syntax(target, frames, program);
                };
                let (places, provided) = self.field_of(&base, &name.name);
                let mut d = Definition {
                    provided,
                    ..definition(&name.name, Kind::Field, places)
                };
                d.value = value.map(|v| self.value_text(&v));
                d
            }
        }
    }
}

/// A text on one line, cut at `n` characters.
fn cut(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n {
        s
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}
