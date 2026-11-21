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
//!
//! Values not known while compiling are terms left for run time (`Cx::term`), with the prover (`facts.rs`) deciding what can be seen, so that the code
//! generator can later consume what this evaluator leaves for run time.

pub mod eval;
pub mod externs;
pub mod forc;
pub mod include;
pub mod left;
pub mod library;
pub mod lists;
pub mod maps;
pub mod regex;
pub mod residual;
pub mod lower;
pub mod matching;
pub mod ops;
pub mod opfields;
pub mod sets;
pub mod strict;
pub mod show;
pub mod val;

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
    let program = &include::expand_in(program, None, files)?;
    let mut ev = Ev::new(program)?;
    setup(&mut ev)?;
    for i in 0..ev.n_user {
        ev.name_value(i)?;
    }
    // conditions written at the top of the file
    for c in ev.conds.clone() {
        if let graph_syntax::book::Left::Condition(l) = &c.left {
            let file = ev.file.clone();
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
        // what is not built yet for values not known is not a reason in the book: it is
        // reported where such a value is used, not for the definition itself
        match ev.check(&v, 0, &mut seen) {
            Err(e) if e.code == "E-UNSUPPORTED" => {}
            other => other?,
        }
    }
    for d in ev.defs[..ev.n_user].to_vec() {
        let st = d.state.borrow();
        if let eval::DefState::Done(V::Never) = &*st {
            if !d.used.get() {
                ev.warnings.push(BookError {
                    code: "W-EMPTY".into(),
                    message: format!(
                        "`{}` is an empty set (`never`), and nothing uses it",
                        d.name
                    ),
                    line: d.line,
                });
            }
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
                let sv = sv.clone();
                for f in sv.fields() {
                    let x = self.field(&sv, &f, proc_macro2::Span::call_site())?;
                    self.check(&x, depth + 1, seen)?;
                }
                self.struct_conditions(&sv)?;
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
