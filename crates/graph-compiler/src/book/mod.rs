//! The language as the book (`Language.md`) describes it. Its entry point for tests is
//! `compile_book`.
//!
//! Test interface (fixed; tests in `crates/graph/tests/book_*.rs` rely on it):
//! - `compile_book(src)` reads a whole program in the book's notation.
//! - `BookProgram::show(path)` gives the value of a name, or a path of fields such as
//!   `"kitchen.area"`, written as the language would write it (its `show`). Asking for a
//!   value is a place where the value is needed, so a name whose set is empty, or which
//!   cannot be worked out, gives an error.
//! - `BookProgram::type_of(path)` gives the set the value is known to be in, as text.
//!
//! How it is built:
//! - `val`: what is known about a name (a set: one value, a value not known with its residual
//!   term, or a set of many values), structs kept as their pieces, lists kept as vectors.
//! - `eval`: names, statements, struct literals, copies, fields, scopes.
//! - `sets`: `&`, whether a value fits a set, and what the compiler can see about two sets.
//! - `ops`: arithmetic, comparisons and Bools; the fields numbers and texts already have.
//! - `matching`: patterns that take values apart, and `match`.
//! - `show`: writing values and sets.
//! - `definition`: where a name or field written at a place is defined.
//!
//! Values not known while compiling are terms left for run time (`Cx::term`), with the prover (`facts.rs`) deciding what can be seen, so that the code
//! generator can later consume what this evaluator leaves for run time.

pub mod definition;
pub mod eval;
pub mod externs;
pub mod forc;
pub mod include;
pub mod left;
pub mod library;
pub mod lists;
pub mod lower;
pub mod maps;
pub mod matching;
pub mod opfields;
pub mod ops;
pub mod regex;
pub mod residual;
pub mod sets;
pub mod show;
pub mod strict;
pub mod val;
pub mod view;

#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod tests;

use eval::Ev;
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;
use val::V;

#[derive(Debug, Clone, PartialEq)]
pub struct BookError {
    /// A short code such as `E-NEVER`, `E-NO-FIELD`, `E-SYNTAX`, `E-UNSUPPORTED`.
    pub code: String,
    pub message: String,
    /// 1-based line in the source, 0 if not known.
    pub line: usize,
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (line {}): {}", self.code, self.line, self.message)
    }
}

pub struct BookProgram {
    ev: RefCell<Ev>,
    /// The program's text, when it was read from text (`left` writes given fields as written).
    source: String,
}

/// What a compile leaves on its thread (the `extern` items, the statements each term came
/// from, the strictness checks) is forgotten when this is dropped: when the compile ends, by
/// an error or a panic too. Inside a procedural macro that matters: those hold the program's
/// tokens, which are handles valid only during the macro's invocation, so they must be
/// dropped before it ends, not at the start of the next one.
///
/// A compile for Rust (`lower`, `graph!`) holds one for its whole length. A compile kept for
/// a REPL does not: its `extern` items are read for as long as its values are.
#[must_use]
pub struct ProgramScope(());

impl ProgramScope {
    pub fn new() -> Self {
        ProgramScope(())
    }
}

impl Default for ProgramScope {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ProgramScope {
    fn drop(&mut self) {
        externs::clear();
        left::clear_origins();
        strict::forget();
    }
}

/// Reads a program written in the book's notation.
///
/// Every name of the file is worked out, so that an empty set where a value is needed, a
/// field read that nothing says is there, a name that is nowhere, or a `match` that is not
/// sound, is found while building. A struct with fields not known is checked too: each of
/// its fields is worked out for a value not known yet.
pub fn compile_book(src: &str) -> Result<BookProgram, BookError> {
    let program = graph_syntax::book::parse_program_str(src).map_err(|e| BookError {
        code: e.code.to_string(),
        message: e.msg,
        line: graph_syntax::book::line(e.span),
    })?;
    let mut bp = compile_parsed(&program)?;
    bp.source = src.to_string();
    Ok(bp)
}

/// `compile_book` on a program already parsed (the Rust boundary reads it from tokens).
pub fn compile_parsed(program: &graph_syntax::book::Program) -> Result<BookProgram, BookError> {
    compile_parsed_with(program, |_| Ok(()))
}

/// `compile_parsed`, with `setup` run on the evaluator before any name is worked out (the
/// Rust boundary registers the program's `extern` items there; see `externs`).
pub fn compile_parsed_with(
    program: &graph_syntax::book::Program,
    setup: impl FnOnce(&mut Ev) -> Result<(), BookError>,
) -> Result<BookProgram, BookError> {
    compile_parsed_in(program, include::Files::Read, setup)
}

/// `compile_parsed_with`, with `include` reading files or refused (`include::Files`).
pub fn compile_parsed_in(
    program: &graph_syntax::book::Program,
    files: include::Files,
    setup: impl FnOnce(&mut Ev) -> Result<(), BookError>,
) -> Result<BookProgram, BookError> {
    left::clear_origins();
    // `include` (section 12): the files' statements, in place
    let program = include::expand_in(program, None, files)?;
    // `export` (section 12) is what Rust sees: nothing of it changes what a name is
    let program = &graph_syntax::book::Program {
        items: program
            .items
            .into_iter()
            .filter(|i| !matches!(i, graph_syntax::book::Item::Export(_)))
            .collect(),
    };
    let mut ev = Ev::new(program)?;
    setup(&mut ev)?;
    for i in 0..ev.n_user {
        ev.name_value(i)?;
    }
    // conditions written at the top of the file
    for (ci, c) in ev.conds.clone().into_iter().enumerate() {
        if let graph_syntax::book::Left::Condition(l) = &c.left {
            let file = ev.scope_envs[ev.cond_scopes[ci]].clone();
            let a = ev.eval(l, &file)?;
            let a = ev.need(a, l.span)?;
            let b = ev.eval(&c.right, &file)?;
            match ev.fits(&a, &b, c.span)? {
                val::Fit::Yes => {}
                val::Fit::No => {
                    return eval::err("E-NEVER", c.span, "this condition does not hold")
                }
                _ => {
                    return eval::err(
                        "E-NEVER",
                        c.span,
                        "the compiler cannot see that this condition holds",
                    )
                }
            }
        }
    }
    let mut seen = HashSet::new();
    for i in 0..ev.n_user {
        let v = ev.name_value(i)?;
        // a name holds a value, so it may not be empty, whether or not anything reads it
        // (section 3)
        if v.is_never() {
            let d = &ev.defs[i];
            return Err(BookError {
                code: "E-NEVER".into(),
                message: format!("`{}` has no value: its set is empty (`never`)", d.name),
                line: d.line,
            });
        }
        // every list ends (section 8): a list that comes back to itself has no value
        if ev.list_ends(&v)? == Some(false) {
            let d = &ev.defs[i];
            return Err(BookError {
                code: "E-NEVER".into(),
                message: format!(
                    "`{}` never reaches the empty list, so it has no value (section 8: a name that mentions itself holds only what is built in finitely many steps)",
                    d.name
                ),
                line: d.line,
            });
        }
        // what is not built yet for values not known is not a reason in the book: it is
        // reported where such a value is used, not for the definition itself
        match ev.check(&v, 0, &mut seen) {
            Err(e) if e.code == "E-UNSUPPORTED" => {}
            // an empty field is reported at the statement of the name that holds it
            Err(mut e) if e.code == "E-NEVER" && e.message.starts_with("the field `") => {
                let d = &ev.defs[i];
                e.message = format!("in `{}`, {}", d.name, e.message);
                e.line = d.line;
                return Err(e);
            }
            other => other?,
        }
    }
    Ok(BookProgram {
        ev: RefCell::new(ev),
        source: String::new(),
    })
}

impl Ev {
    /// Works out every field of a struct definition, for values not known yet, to find what
    /// cannot build whatever the struct is given (section 6: "Checks are made where values are
    /// needed, not when they are reached").
    fn check(
        &mut self,
        v: &V,
        depth: u32,
        seen: &mut HashSet<Vec<usize>>,
    ) -> Result<(), BookError> {
        // each definition is checked once (`seen`, by its literals), so this ends without a
        // depth limit
        let _ = depth;
        match v {
            V::Struct(sv) => {
                if !seen.insert(sv.lit_keys()) {
                    return Ok(());
                }
                // the library's own definitions (`List`'s alternatives, …) are not the
                // program's: a name that is one of them is checked as that set, not field by
                // field
                if sv.pieces.iter().all(|p| match p {
                    val::Piece::Lit { env, .. } => eval::in_library(env),
                    _ => false,
                }) {
                    return Ok(());
                }
                let sv = sv.clone();
                // a list written as a struct (`Cons & { … }`) is checked on its own fields;
                // the others are the library's, read only where needed
                let derived = self.list_derived_fields(&sv)?;
                for f in sv.fields() {
                    if derived.contains(&f) {
                        continue;
                    }
                    let x = self.field(&sv, &f, proc_macro2::Span::call_site())?;
                    // a field holds a value, so it may not be empty (section 3). A field
                    // found empty only because it needs itself, and that has somewhere to
                    // start (`lo: Int32 & <= hi`), is one the compiler cannot work out for a
                    // value not known yet, not one that is empty
                    // a list with no value: one that comes back to itself, or whose rest is
                    // empty
                    let endless = self.list_ends(&x)? == Some(false) || empty_rest(&x);
                    if (x.is_never() || endless) && !self.cannot_work_out(&sv, &f) {
                        return eval::err(
                            "E-NEVER",
                            proc_macro2::Span::call_site(),
                            format!("the field `{f}` has no value: its set is empty (`never`)"),
                        );
                    }
                    self.check(&x, depth + 1, seen)?;
                }
                // a condition that does not hold leaves the struct with no value (section 3)
                for (a, b, sp) in self.struct_conditions(&sv)? {
                    if self.fits(&a, &b, sp)? == val::Fit::No {
                        return eval::err(
                            "E-NEVER",
                            sp,
                            "this struct has no value: one of its conditions does not hold",
                        );
                    }
                }
                Ok(())
            }
            V::Union(xs) => {
                for x in xs.iter() {
                    self.check(x, depth, seen)?;
                }
                Ok(())
            }
            V::List(l) => {
                for x in l.items.iter() {
                    self.check(x, depth + 1, seen)?;
                }
                Ok(())
            }
            V::Choice(_, a, b) => {
                self.check(a, depth, seen)?;
                self.check(b, depth, seen)
            }
            V::Guarded(_, x) => self.check(x, depth, seen),
            _ => Ok(()),
        }
    }

    /// Whether a field found empty was only one the compiler cannot work out: it needs
    /// itself (worked out again, afresh) and starts from a set, not from a value.
    fn cannot_work_out(&mut self, sv: &std::rc::Rc<val::StructV>, f: &str) -> bool {
        if !self.field_starts_from_a_set(sv, f) {
            return false;
        }
        let before = self.field_cycles;
        let fresh = sv.fresh();
        let _ = self.field(&fresh, f, proc_macro2::Span::call_site());
        self.field_cycles != before
    }

    fn read_path(&mut self, path: &str) -> Result<V, BookError> {
        let mut parts = path.split('.');
        let first = parts.next().unwrap_or("");
        let sp = proc_macro2::Span::call_site();
        let Some(i) = self.by_name.get(first).copied() else {
            return Err(BookError {
                code: "E-NAME".into(),
                message: format!("nothing called `{first}` is here"),
                line: 0,
            });
        };
        let saved = self.save();
        let r = (|| {
            let mut v = self.name_value(i)?;
            for p in parts {
                v = self.get_field(v, p, sp)?;
            }
            Ok(v)
        })();
        self.restore(saved);
        r
    }
}

impl BookProgram {
    /// A value in Template, rendered as plain text, or in its Html subtype, rendered as HTML.
    pub fn preview(&self, path: &str) -> Result<Option<view::TemplatePreview>, BookError> {
        let mut ev = self.ev.borrow_mut();
        let saved = ev.save();
        let result = ev
            .read_path(path)
            .map(|v| ev.template_preview(&v, proc_macro2::Span::call_site()));
        ev.restore(saved);
        result
    }

    /// The evaluator with every name worked out (for the Rust boundary, `lower`).
    pub(crate) fn into_ev(self) -> Ev {
        self.ev.into_inner()
    }
    /// The value at `path` (`"name"` or `"name.field.field"`), as the language writes it.
    pub fn show(&self, path: &str) -> Result<String, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        ev.show_value(&v, proc_macro2::Span::call_site())
    }
    /// The library's view of the value at `path` (section 10): its data fields, breadth
    /// first within a budget. A value not known is an error, as for [`show`](Self::show).
    pub fn view(&self, path: &str) -> Result<String, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        let b = view::Bounds { bounded: true, known: true };
        ev.view_text(&v, b, proc_macro2::Span::call_site())
    }
    /// The value at `path` as a tree of entries (the web REPL's Runtime pane): opened as the
    /// view opens it, and further, closed, down to `depth` levels with up to `members`
    /// members of a list; each struct in the library's `Html` with its page.
    pub fn tree(&self, path: &str, depth: usize, members: usize) -> Result<view::TreeNode, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        let sp = proc_macro2::Span::call_site();
        let saved = ev.save();
        let r = ev.view_tree(&v, depth, members, sp);
        ev.restore(saved);
        r
    }
    /// The view of the value at `path` with no bounds (`{:#?}`).
    pub fn view_full(&self, path: &str) -> Result<String, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        let b = view::Bounds { bounded: false, known: true };
        ev.view_text(&v, b, proc_macro2::Span::call_site())
    }
    /// Every field name the value at `path` is known to have (its own, then those its kind
    /// has, section 10; the names that back notation last): for completion.
    pub fn field_names(&self, path: &str) -> Result<Vec<String>, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        Ok(ev.known_field_names(&v))
    }
    /// The given fields of the struct at `path` whose values are not known yet: what is still
    /// to give it with `&`.
    pub fn fields_to_give(&self, path: &str) -> Result<Vec<String>, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        let V::Struct(sv) = v else { return Ok(vec![]) };
        let mut out = Vec::new();
        for f in show::sorted_fields(sv.fields()) {
            if !ev.field_is_given(&sv, &f) {
                continue;
            }
            let x = ev.field(&sv, &f, proc_macro2::Span::call_site());
            if !matches!(x, Ok(V::Val(_))) {
                out.push(f);
            }
        }
        Ok(out)
    }
    /// The set the value at `path` is known to be in, as text.
    pub fn type_of(&self, path: &str) -> Result<String, BookError> {
        let mut ev = self.ev.borrow_mut();
        let v = ev.read_path(path)?;
        Ok(ev.set_text(&v, 0))
    }
    /// Notes that do not stop the program building, such as an empty set nothing uses.
    pub fn warnings(&self) -> Vec<BookError> {
        self.ev.borrow().warnings.clone()
    }
}

/// Whether a list written in brackets has a rest that is empty (`[1, ..xs]` where `xs` has
/// no value): such a list has no value either.
fn empty_rest(v: &V) -> bool {
    let mut cur = v;
    for _ in 0..1_000_000 {
        match cur {
            V::List(l) => match &l.tail {
                Some(t) => cur = t,
                None => return false,
            },
            V::Never => return true,
            _ => return false,
        }
    }
    false
}
