//! The language as the book (`book/src`) describes it. Its way in is `crate::Source`
//! (`Source::text(src).evaluate()` gives a `BookProgram`):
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

pub(crate) mod auto;
pub mod data;
pub mod definition;
pub mod docs;
pub(crate) mod eval;
pub(crate) mod externs;
pub(crate) mod forc;
pub mod include;
pub(crate) mod left;
pub mod library;
pub(crate) mod lists;
pub(crate) mod listsets;
pub mod lower;
pub(crate) mod maps;
pub mod numset;
pub(crate) mod matching;
pub mod opfields;
pub(crate) mod ops;
pub(crate) mod regex;
pub(crate) mod residual;
pub(crate) mod rules;
pub(crate) mod sections;
pub(crate) mod sets;
pub(crate) mod show;
pub(crate) mod strict;
pub(crate) mod twins;
pub(crate) mod val;
pub mod view;

#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod tests;

use eval::Ev;
use std::cell::RefCell;
use std::rc::Rc;
use std::collections::HashSet;
use val::V;

pub use crate::Error;
pub use left::Step;

pub struct BookProgram {
    ev: RefCell<Ev>,
    /// The program's text, when it was read from text (`left` writes given fields as written).
    pub(crate) source: String,
    /// The expressions a host asked for (`data`), by their text. The evaluator knows a
    /// struct literal by where its tree is, so a tree it has seen is kept for as long as the
    /// program lives (as the program's own statements are).
    pub(crate) asked: RefCell<std::collections::HashMap<String, Rc<graph_syntax::book::Expr>>>,
}

/// A program already parsed, its `include`s read relative to `dir` (or refused), with
/// `setup` run on the evaluator before any name is worked out (the Rust boundary registers
/// the program's `extern` items there; see `externs`).
pub(crate) fn compile_parsed(
    program: &graph_syntax::book::Program,
    dir: Option<&std::path::Path>,
    files: include::Files,
    setup: impl FnOnce(&mut Ev) -> Result<(), Error>,
) -> Result<BookProgram, Error> {
    // `include` (section 12): the files' statements, in place
    let program = include::expand_in(program, dir, files)?;
    // `export` (section 12) is what Rust sees: nothing of it changes what a name is
    let program = &graph_syntax::book::Program {
        items: program
            .items
            .into_iter()
            .filter(|i| !matches!(i, graph_syntax::book::Item::Export(_)))
            .collect(),
        doc: program.doc,
    };
    let mut ev = Ev::new(program)?;
    // the whole compile is one request of the budget (`eval::Budget`): when it is spent,
    // that is the error, whatever the work gave
    let r = check_names(&mut ev, setup);
    if let Some(e) = ev.budget_error() {
        return Err(e);
    }
    r?;
    Ok(BookProgram {
        ev: RefCell::new(ev),
        source: String::new(),
        asked: RefCell::new(Default::default()),
    })
}

/// Every name of the program worked out and checked (`compile_parsed`).
fn check_names(ev: &mut Ev, setup: impl FnOnce(&mut Ev) -> Result<(), Error>) -> Result<(), Error> {
    setup(ev)?;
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
            match ev.condition_fit(&a, &b, c.span)? {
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
            // an operator neither of whose sides has a value for its pair says which
            let why = match ev.never_why_of.get(&i) {
                Some(w) => w.clone(),
                None => "its set is empty (`never`)".to_string(),
            };
            return Err(Error::new(
                "E-NEVER",
                d.span,
                format!("`{}` has no value: {why}", d.name),
            ));
        }
        // a list described with no end is a value when each read of it ends: it has a first
        // member written down (`ones: [1, ..ones]`, `0..`). One that comes back to itself
        // with nothing written first (`xs: [..xs]`) has no value (section 8)
        if ev.list_ends(&v)? == Some(false)
            && !matches!(ev.list_at(&v, 0, ev.defs[i].span), Ok(Some(x)) if x.is_value())
        {
            let d = &ev.defs[i];
            return Err(Error::new("E-NEVER", d.span, format!(
                    "`{}` has no value: asking for its first member never ends (section 8: every read ends)",
                    d.name
                )));
        }
        // what is not built yet for values not known is not a reason in the book: it is
        // reported where such a value is used, not for the definition itself
        match ev.check(&v, 0, &mut seen) {
            Err(e) if e.code == "E-UNSUPPORTED" => {}
            // an empty field is reported at the statement of the name that holds it
            Err(mut e) if e.code == "E-NEVER" && e.message.starts_with("the field `") => {
                let d = &ev.defs[i];
                e.message = format!("in `{}`, {}", d.name, e.message);
                e.at = d.span;
                return Err(e);
            }
            other => other?,
        }
    }
    Ok(())
}

impl Ev {
    /// The field an empty field `f` of `sv` is empty because of, and why that one is empty.
    /// A field written from another field that is empty is empty too, so the statements are
    /// followed back to a field none of whose own fields is the reason; when that field has
    /// several statements (one in each side of `&`, or in each piece), they are what leave
    /// nothing in common, and are named with their lines.
    fn empty_field_cause(&mut self, sv: &Rc<val::StructV>, f: &str) -> (String, String) {
        let statements = |name: &str| -> Vec<Rc<graph_syntax::book::Statement>> {
            let mut out = Vec::new();
            for p in &sv.pieces {
                if let val::Piece::Lit { lit, skip, .. } = p {
                    if skip.contains(name) {
                        continue;
                    }
                    for st in &lit.stmts {
                        if st.left.as_name().is_some_and(|n| n.name == name) {
                            out.push(st.clone());
                        }
                    }
                }
            }
            out
        };
        let fields = sv.fields();
        let mut cur = f.to_string();
        let mut seen = vec![cur.clone()];
        loop {
            // the names the statements about `cur` mention that are fields of this struct
            let mut mentioned: Vec<String> = Vec::new();
            for st in statements(&cur) {
                let text = st.right.to_string();
                for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                    if fields.contains(word) && !seen.iter().any(|s| s == word) && !mentioned.iter().any(|m| m == word) {
                        mentioned.push(word.to_string());
                    }
                }
            }
            let saved = self.lenient;
            self.lenient += 1;
            let next = mentioned.into_iter().find(|g| {
                matches!(self.field(sv, g, proc_macro2::Span::call_site()), Ok(v) if v.is_never())
            });
            self.lenient = saved;
            match next {
                Some(g) => {
                    seen.push(g.clone());
                    cur = g;
                }
                None => break,
            }
        }
        let sts = statements(&cur);
        for p in &sv.pieces {
            if let val::Piece::Rule(r) = p {
                if let Some(m) = self.rule_refusals.get(&(Rc::as_ptr(r) as usize, cur.clone())) {
                    return (cur, m.clone());
                }
            }
        }
        let why = if sts.len() >= 2 {
            let parts: Vec<String> = sts
                .iter()
                .map(|st| format!("{} (line {})", eval::quoted(&st.right), st.span.start().line))
                .collect();
            format!(
                "its statements have nothing in common: {} and {}",
                parts[..parts.len() - 1].join(", "),
                parts[parts.len() - 1]
            )
        } else {
            "its set is empty (`never`)".to_string()
        };
        (cur, why)
    }

    /// Works out every field of a struct definition, for values not known yet, to find what
    /// cannot build whatever the struct is given (section 6: "Checks are made where values are
    /// needed, not when they are reached").
    fn check(&mut self, v: &V, depth: u32, seen: &mut HashSet<Vec<usize>>) -> Result<(), Error> {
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
                        // the field to name is the one the emptiness starts at: `area: w * h`
                        // is empty because `w` is
                        let (f, why) = if endless && !x.is_never() {
                            (f.clone(), "it is a list with no end, and a field is kept: everything kept ends (take a part, `xs[..n]`)".to_string())
                        } else {
                            self.empty_field_cause(&sv, &f)
                        };
                        return eval::err(
                            "E-NEVER",
                            proc_macro2::Span::call_site(),
                            format!("the field `{f}` has no value: {why}"),
                        );
                    }
                    self.check(&x, depth + 1, seen)?;
                }
                // a condition that does not hold leaves the struct with no value (section 3)
                for (a, b, sp) in self.struct_conditions(&sv)? {
                    if self.condition_fit(&a, &b, sp)? == val::Fit::No {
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
        let fresh = sv.fresh(&self.made);
        let _ = self.field(&fresh, f, proc_macro2::Span::call_site());
        self.field_cycles != before
    }

    fn read_path(&mut self, path: &str) -> Result<V, Error> {
        let mut parts = path.split('.');
        let first = parts.next().unwrap_or("");
        let sp = proc_macro2::Span::call_site();
        let Some(i) = self.by_name.get(first).copied() else {
            return Err(Error::new(
                "E-NAME",
                proc_macro2::Span::call_site(),
                format!("nothing called `{first}` is here"),
            ));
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
    /// One request of the program (a value asked of it), with the whole budget
    /// (`eval::Budget`): when it is spent, that is the error, whatever the work gave.
    fn request<T>(&self, f: impl FnOnce(&mut Ev) -> Result<T, Error>) -> Result<T, Error> {
        let mut ev = self.ev.borrow_mut();
        ev.new_request();
        let r = f(&mut ev);
        match ev.budget_error() {
            Some(e) => Err(e),
            None => r,
        }
    }

    /// A value in Template, rendered as plain text, or in its Html subtype, rendered as HTML.
    pub fn preview(&self, path: &str) -> Result<Option<view::TemplatePreview>, Error> {
        self.request(|ev| {
            let saved = ev.save();
            let result = ev
                .read_path(path)
                .map(|v| ev.template_preview(&v, proc_macro2::Span::call_site()));
            ev.restore(saved);
            result
        })
    }

    /// The evaluator with every name worked out (for the Rust boundary, `lower`).
    pub(crate) fn into_ev(self) -> Ev {
        self.ev.into_inner()
    }
    /// The value at `path` (`"name"` or `"name.field.field"`), as the language writes it.
    pub fn show(&self, path: &str) -> Result<String, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            ev.show_value(&v, proc_macro2::Span::call_site())
        })
    }
    /// The library's view of the value at `path` (section 10): its data fields, breadth
    /// first within a budget. A value not known is an error, as for [`show`](Self::show).
    pub fn view(&self, path: &str) -> Result<String, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            let b = view::Bounds {
                bounded: true,
                known: true,
            };
            ev.view_text(&v, b, proc_macro2::Span::call_site())
        })
    }
    /// The value at `path` as a tree of entries (the web REPL's Runtime pane): opened as the
    /// view opens it, and further, closed, down to `depth` levels with up to `members`
    /// members of a list; each struct in the library's `Html` with its page.
    pub fn tree(&self, path: &str, depth: usize, members: usize) -> Result<view::TreeNode, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            let sp = proc_macro2::Span::call_site();
            let saved = ev.save();
            let r = ev.view_tree(&v, depth, members, sp);
            ev.restore(saved);
            r
        })
    }
    /// The view of the value at `path` with no bounds (`{:#?}`).
    pub fn view_full(&self, path: &str) -> Result<String, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            let b = view::Bounds {
                bounded: false,
                known: true,
            };
            ev.view_text(&v, b, proc_macro2::Span::call_site())
        })
    }
    /// Every field name the value at `path` is known to have (its own, then those its kind
    /// has, section 10; the names that back notation last): for completion.
    pub fn field_names(&self, path: &str) -> Result<Vec<String>, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            Ok(ev.known_field_names(&v))
        })
    }
    /// The given fields of the struct at `path` whose values are not known yet: what is still
    /// to give it with `&`.
    pub fn fields_to_give(&self, path: &str) -> Result<Vec<String>, Error> {
        self.request(|ev| {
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
        })
    }
    /// The set the value at `path` is known to be in, as text.
    pub fn type_of(&self, path: &str) -> Result<String, Error> {
        self.request(|ev| {
            let v = ev.read_path(path)?;
            Ok(ev.set_text(&v, 0))
        })
    }
    /// Notes that do not stop the program building, such as an empty set nothing uses.
    pub fn warnings(&self) -> Vec<Error> {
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
