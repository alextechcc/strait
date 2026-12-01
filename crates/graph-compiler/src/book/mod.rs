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
//! - `sets`: `:`, whether a value fits a set, and what the compiler can see about two sets.
//! - `ops`: arithmetic, comparisons and Bools; the fields numbers and texts already have.
//! - `matching`: patterns that take values apart, and `match`.
//! - `show`: writing values and sets.
//! - `definition`: where a name or field written at a place is defined.
//!
//! Values not known while compiling are terms left for run time (`Cx::term`), with the prover (`facts.rs`) deciding what can be seen, so that the code
//! generator can later consume what this evaluator leaves for run time.

pub(crate) mod auto;
pub mod cancel;
pub(crate) mod collect;
pub mod data;
pub mod definition;
pub mod docs;
pub(crate) mod eval;
pub mod events;
pub mod floats;
pub(crate) mod explain;
pub(crate) mod externs;
pub(crate) mod forc;
pub mod include;
pub(crate) mod inputs;
pub(crate) mod left;
pub(crate) mod lints;
pub mod library;
mod literals;
pub(crate) mod lists;
pub(crate) mod listsets;
pub mod lower;
pub(crate) mod maps;
pub mod numset;
pub(crate) mod matching;
pub(crate) mod named;
pub mod opfields;
pub mod outline;
pub mod passes;
pub(crate) mod ops;
pub(crate) mod programs;
pub(crate) mod regex;
pub(crate) mod residual;
pub(crate) mod rules;
pub(crate) mod sections;
pub(crate) mod sets;
pub(crate) mod setkinds;
pub mod settings;
pub mod silence;
pub(crate) mod show;
pub(crate) mod strict;
pub(crate) mod texts;
pub mod tooling;
pub(crate) mod textsets;
pub(crate) mod twins;
pub(crate) mod unused;
pub(crate) mod val;
pub(crate) mod vol;
pub mod view;
pub mod inspect;
/// What `GRAPH_FIELD_PROFILE` counted: the fields worked out most, and how often.
pub use eval::field_profile_take;

// TEMP-COUNTS (lexer-speed): call counts (`GRAPH_TICKS`), taken out before merging
#[allow(dead_code)]
mod _temp {}
thread_local!(pub(crate) static TICKS: std::cell::RefCell<std::collections::BTreeMap<&'static str, u64>> = Default::default());
thread_local!(pub(crate) static TICKS_ON: bool = std::env::var("GRAPH_TICKS").is_ok());
#[inline]
#[allow(dead_code)]
pub(crate) fn tick_n(what: &'static str, n: u64) {
    if !TICKS_ON.with(|o| *o) {
        return;
    }
    TICKS.with(|t| *t.borrow_mut().entry(what).or_insert(0) += n);
}
#[inline]
#[allow(dead_code)]
pub(crate) fn tick(what: &'static str) {
    tick_n(what, 1)
}
#[allow(dead_code)]
pub(crate) struct Scope(bool);
thread_local!(static COUNTS: std::cell::RefCell<std::collections::BTreeMap<&'static str, u64>> = Default::default());
pub fn scope_counts() -> Vec<(&'static str, u64)> {
    COUNTS.with(|t| std::mem::take(&mut *t.borrow_mut()).into_iter().collect())
}
thread_local!(static SCOPES: std::cell::RefCell<(Vec<&'static str>, u64)> = const { std::cell::RefCell::new((Vec::new(), 0)) });
#[inline]
#[allow(dead_code)]
fn charge() {
    let now = unsafe { core::arch::x86_64::_rdtsc() };
    SCOPES.with(|s| {
        let mut s = s.borrow_mut();
        let top = s.0.last().copied().unwrap_or("(outside)");
        let d = now - s.1;
        s.1 = now;
        if s.1 != 0 {
            TICKS.with(|t| *t.borrow_mut().entry(top).or_insert(0) += d);
        }
    });
}
#[inline]
#[allow(dead_code)]
pub(crate) fn scope(what: &'static str) -> Scope {
    if !TICKS_ON.with(|o| *o) {
        return Scope(false);
    }
    charge();
    SCOPES.with(|s| s.borrow_mut().0.push(what));
    COUNTS.with(|t| *t.borrow_mut().entry(what).or_insert(0) += 1);
    Scope(true)
}
impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            charge();
            SCOPES.with(|s| s.borrow_mut().0.pop());
        }
    }
}
pub fn ticks_take() -> Vec<(&'static str, u64)> {
    TICKS.with(|t| std::mem::take(&mut *t.borrow_mut()).into_iter().collect())
}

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
///
/// `checked_before`: an included file checked before in this thread (`CHECKED`) is not
/// checked again. Not for lowering: the terms Rust is written from would then depend on
/// what was compiled before (the names of their variables).
pub(crate) fn compile_parsed(
    program: &graph_syntax::book::Program,
    dir: Option<&std::path::Path>,
    files: include::Files,
    checked_before: bool,
    setup: impl FnOnce(&mut Ev) -> Result<(), Error>,
) -> Result<BookProgram, Error> {
    compile_parsed_checking(program, dir, files, checked_before, Checks::All, setup)
}

/// Whether a compile checks every name (that each has a value, the conditions written at the
/// top hold), or only makes the program, its names worked out when read: for a program
/// checked already that changes only in data it is given (the event runtime's log).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Checks {
    All,
    None,
}

pub(crate) fn compile_parsed_checking(
    program: &graph_syntax::book::Program,
    dir: Option<&std::path::Path>,
    files: include::Files,
    checked_before: bool,
    checks: Checks,
    setup: impl FnOnce(&mut Ev) -> Result<(), Error>,
) -> Result<BookProgram, Error> {
    // `include` (section 12): the files' statements, in place
    let program = include::expand_in(program, dir, files)?;

    let program = &program;
    let mut ev = Ev::new(program)?;
    ev.silences = program.silences.clone();
    ev.warnings.extend(lints::lint(&program.items));
    // the whole compile is one request of the budget (`eval::Budget`): when it is spent,
    // that is the error, whatever the work gave
    let r = match checks {
        Checks::All => check_names(&mut ev, checked_before, setup),
        Checks::None => setup(&mut ev),
    };
    if let Some(e) = ev.budget_error() {
        return Err(e);
    }
    // a name that reads another than it seems (a field reading itself, a copied field hiding
    // an outer name) often gives an error far from it: the warnings are steps of why
    let r = r.map_err(|mut e| {
        // a field read while it was being worked out is most often a name that finds the
        // field being written rather than the one meant further out
        if e.code == "E-NEVER" {
            for (at, n, f) in &ev.self_reads {
                let what = if n == f { format!("is read while it is being worked out") } else { format!("needs `{f}`, which is being worked out") };
                e.because.push(format!(
                    "perhaps line {}, column {}: `{n}` here {what}, so it needs itself: a name finds the nearest field of its spelling, the one being written included, among the fields of the braces it is in and, in `(x: {{ … }})`, those of `x`; `^{n}` is the next one out",
                    at.start().line,
                    at.start().column + 1
                ));
            }
        }
        for w in &ev.warnings {
            if matches!(w.code, "W-READS-ITSELF" | "W-COPY-HIDES") && w.line() != e.line() {
                e.because.push(format!("perhaps line {}: {} ({})", w.line(), w.message, w.code));
            }
            // an error inside `[e..]` (`e` not defined, say) is most likely the comma left out
            if w.code == "W-RANGE-MEMBER" && within(e.at, w.at) {
                e.because.push(format!("{} ({})", w.message, w.code));
                e.help = w.help.clone();
                e.fix = w.fix.clone();
            }
        }
        tell_in_part(&ev, &mut e);
        e
    });
    r?;
    if checks == Checks::All && !ev.parts.is_empty() {
        tuning_lint(&mut ev, &program.items);
    }
    Ok(BookProgram {
        ev: RefCell::new(ev),
        source: String::new(),
        asked: RefCell::new(Default::default()),
    })
}

/// An error or warning whose place is in a part of the program (`tuning.graph`, the root's
/// `include ["main.graph", "tuning.graph"] as main;`) told where the program's own text shows
/// it: at the program's own definition of the name its statement is about (`App` of
/// `App.build.memoize: Memoized;`), or with no place when the program writes none. Where it is
/// written is one more step of why, naming the file.
pub(crate) fn tell_in_part(ev: &Ev, e: &mut Error) {
    let Some(part) = ev.part_of(e.at) else { return };
    let line = e.line();
    let text = part.text.lines().nth(line.saturating_sub(1)).unwrap_or("").trim();
    e.because.push(format!("at line {line} of `{}`, read as part of the program: `{text}`", part.path));
    let about = part_statement_name(ev, e.at);
    e.at = about.and_then(|n| own_definition(ev, &n)).unwrap_or_else(proc_macro2::Span::call_site);
    e.fix = None;
}

/// The name the statement of a part holding `at` is about: the name it defines, or the one
/// its condition's path starts at.
fn part_statement_name(ev: &Ev, at: proc_macro2::Span) -> Option<String> {
    let about = |s: &graph_syntax::book::Statement| -> Option<String> {
        if let Some((root, _)) = s.condition_path() {
            return Some(root.name.clone());
        }
        s.left.as_name().map(|n| n.name.clone())
    };
    for c in &ev.conds {
        if within(at, c.span) {
            return about(c);
        }
    }
    for d in &ev.defs[..ev.n_user] {
        for src in &d.sources {
            let (eval::Source::Stmt(s) | eval::Source::Pat(s)) = src;
            if within(at, s.span) {
                return about(s).or_else(|| Some(d.name.clone()));
            }
        }
    }
    None
}

/// Where the program's own text defines `name` (the name, in its first statement there).
fn own_definition(ev: &Ev, name: &str) -> Option<proc_macro2::Span> {
    let i = *ev.by_name.get(name)?;
    ev.defs[i].sources.iter().find_map(|src| match src {
        eval::Source::Stmt(s) if ev.in_own_text(s.span) => {
            Some(s.left.as_name().map(|n| n.span).unwrap_or(s.span))
        }
        _ => None,
    })
}

/// `W-TUNING-MEANING`: a statement of a part of the program (`tuning.graph`) that narrows
/// something other than the settings the postlude names (`postlude.properties`: a struct's
/// `build`). A part is more of the program, so it may narrow anything; but a tuning file is
/// read as saying how the program is made, and narrowing anything else may change what it
/// means.
fn tuning_lint(ev: &mut Ev, items: &[graph_syntax::book::Item]) {
    use graph_syntax::book as ast;
    let Ok(settings) = lower::postlude_properties(ev) else { return };
    let is_setting = |n: &str| settings.iter().any(|s| s == n);
    // (`mode: Release;`, `passes: { … }`: how the program is compiled, `postlude.compiling`)
    let compiling = lower::postlude_texts(ev, "postlude.compiling").unwrap_or_default();
    let mut found = Vec::new();
    for item in items {
        let ast::Item::Statement(s) = item else { continue };
        let Some(part) = ev.part_of(s.span) else { continue };
        let what = if let Some((root, fields)) = s.condition_path() {
            // `App.build.memoize: Memoized;` narrows a setting of a name the program writes
            let program_name = ev.by_name.get(&root.name).is_some_and(|i| *i < ev.n_user);
            if program_name && is_setting(&fields[0].name) {
                continue;
            }
            let path: Vec<&str> = std::iter::once(root.name.as_str()).chain(fields.iter().map(|f| f.name.as_str())).collect();
            format!("`{}`", path.join("."))
        } else if let ast::Left::Condition(_) = &s.left {
            // a condition that is not a path only checks: it narrows nothing
            continue;
        } else {
            let Some(n) = s.left.as_name() else {
                found.push((s.span, part.path.clone(), format!("`{}`", s.left)));
                continue;
            };
            if compiling.contains(&n.name) {
                continue;
            }
            // `App: { build: { … } };` gives settings only
            let only_settings = match &s.right.kind {
                ast::ExprKind::Struct { entries } => entries.iter().all(|e| match e {
                    ast::Entry::Statement(f) => f.left.as_name().is_some_and(|f| is_setting(&f.name)),
                    _ => false,
                }),
                _ => false,
            };
            let program_name = ev.by_name.get(&n.name).is_some_and(|i| *i < ev.n_user)
                && own_definition(ev, &n.name).is_some();
            if only_settings && program_name {
                continue;
            }
            format!("`{}`", n.name)
        };
        found.push((s.span, part.path.clone(), what));
    }
    let names = settings.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ");
    for (at, path, what) in found {
        ev.warnings.push(
            Error::new(
                "W-TUNING-MEANING",
                at,
                format!("`{path}` narrows {what}, which is not a setting of how the program is made: it may change what the program means"),
            )
            .with_because(format!("a tuning file is read as more of the program, so it may narrow anything; the settings, which change only how it is made, are the fields the postlude names ({names}, `postlude.properties`)"))
            .with_help(format!("narrow a setting (`App.build.memoize: Memoized;`), move this to the program's own file, or write `// silence: W-TUNING-MEANING` at the end of the line")),
        );
    }
}

/// Whether the place `inner` is inside `outer`, in the same text.
fn within(inner: proc_macro2::Span, outer: proc_macro2::Span) -> bool {
    let (i, o) = (inner.byte_range(), outer.byte_range());
    outer.join(inner).is_some() && o.start <= i.start && i.end <= o.end && i.end > 0
}

/// What `check_names` asks of each name: that it has a value, that a list it holds ends, and
/// that nothing in it is empty.
fn check_one(ev: &mut Ev, i: usize, seen: &mut HashSet<Vec<usize>>) -> Result<(), Error> {
    // an error met in another file is told at the statement of the program that led there
    // (when no expression of the program was being worked out)
    check_one_here(ev, i, seen).map_err(|mut e| {
        // (a name of an included file: at the `include` that brought it in)
        let mut at = ev.defs[i].span;
        let mut k = ev.defs[i].scope;
        while k != 0 && !ev.in_own_text(at) {
            let Some(inc) = ev.scope_includes.get(&k).copied() else { break };
            at = inc;
            k = (0..ev.scope_uses.len()).find(|&j| ev.scope_uses[j].contains(&k)).unwrap_or(0);
        }
        ev.tell_in_own_text(&mut e, at);
        e
    })
}

fn check_one_here(ev: &mut Ev, i: usize, seen: &mut HashSet<Vec<usize>>) -> Result<(), Error> {
    let v = ev.name_value(i)?;
    // a name holds a value, so it may not be empty, whether or not anything reads it
    // (section 3)
    if v.is_never() {
        return Err(never_error(ev, i));
    }
    // a list described with no end is a value when each read of it ends: it has a first
    // member written down (`ones: [1, ..ones]`, `0..`). One that comes back to itself
    // with nothing written first (`xs: [..xs]`) has no value (section 8)
    if ev.list_ends(&v)? == Some(false)
        && !matches!(ev.list_at(&v, 0, ev.defs[i].span), Ok(Some(x)) if x.is_value())
    {
        let d = &ev.defs[i];
        return Err(Error::new("E-NEVER", d.span, format!(
                "`{}` has no value: asking for its first member never ends, since the list starts with itself",
                d.name
            ))
            .with_because("every read of a list ends (section 8)")
            .with_help("write its first member before the rest: `ones: [1, ..ones]`"));
    }
    // what is not built yet for values not known is not a reason in the book: it is
    // reported where such a value is used, not for the definition itself
    let name = ev.defs[i].name.clone();
    let needs_before = ev.needs_itself.len();
    // what an export holds is read by Rust: every field worked out while checking it is read
    let root = ev.unused.exported.contains(&name) as u32;
    ev.unused_all += root;
    // (whether it has a value is whether some narrowing of its sets leaves one: `choosing`)
    ev.choosing += 1;
    let checked = ev.check(&v, &name, seen);
    ev.choosing -= 1;
    ev.unused_all -= root;
    for x in &mut ev.needs_itself[needs_before..] {
        x.2.get_or_insert(i);
    }
    match checked {
        Err(e) if e.code == "E-UNSUPPORTED" => {}
        // an empty field, or a struct whose condition does not hold, is reported at the
        // statement of the name that holds it
        Err(mut e) if e.code == "E-NEVER" && !e.has_place() => {
            e.at = ev.defs[i].span;
            return Err(e);
        }
        other => other?,
    }
    Ok(())
}

/// `name` has no value, and why.
fn never_error(ev: &Ev, i: usize) -> Error {
    let d = &ev.defs[i];
    // an operator neither of whose sides has a value for its pair says which
    let why = match ev.never_why_of.get(&i) {
        Some(w) => w.clone(),
        None => "its set is empty (`never`)".to_string(),
    };
    because_lines(Error::new("E-NEVER", d.span, format!("`{}` has no value: {why}", d.name)))
}

/// Every name of the program worked out and checked (`compile_parsed`).
fn check_names(ev: &mut Ev, checked_before: bool, setup: impl FnOnce(&mut Ev) -> Result<(), Error>) -> Result<(), Error> {
    setup(ev)?;
    for i in 0..ev.n_user {
        if let Err(e) = ev.name_value(i) {
            // a name written before this one that has no value is the reason to give: what
            // reads it fails because of it (`page` reading a `selected` outside its set)
            let mut seen = HashSet::new();
            for j in 0..i {
                check_one(ev, j, &mut seen)?;
            }
            return Err(e);
        }
    }
    // the names Rust sees (each one's `build.visible`, `settings.rs`): what an export holds
    // is read by Rust, so every field of it is read
    let visible = ev.visible_names()?;
    ev.note_exports(&visible);
    ev.visible = visible;
    // conditions written at the top of the file; one that says a setting (`X.build.…: v`)
    // says how `X` is made, not what its values are: it narrowed `X` where `X` is a struct of
    // its file, and is read as `X`'s setting where it is not (`settings.rs`)
    for (ci, c) in ev.conds.clone().into_iter().enumerate() {
        if ev.setting_said(ci).is_some() {
            continue;
        }
        if let graph_syntax::book::Left::Condition(l) = &c.left {
            let file = ev.scope_envs[ev.cond_scopes[ci]].clone();
            let a = ev.eval(l, &file)?;
            let a = ev.need(a, l.span)?;
            let b = ev.eval(&c.right, &file)?;
            match ev.condition_fit(&a, &b, c.span)? {
                val::Fit::Yes => {}
                val::Fit::No => {
                    let why = ev.condition_why(l, &c.right, &file);
                    return eval::err(
                        "E-NEVER",
                        c.span,
                        format!("the condition `{}` does not hold{why}", condition_text(&c)),
                    );
                }
                _ => {
                    let mut e = Error::new(
                        "E-NEVER",
                        c.span,
                        format!(
                            "the compiler cannot see that the condition `{}` holds",
                            condition_text(&c)
                        ),
                    );
                    // a path from a name this file does not write is checked, not a piece of
                    // that name (book, "Conditions")
                    let scope = ev.cond_scopes[ci];
                    if let Some((root, _)) = c.condition_path() {
                        let own = if scope == 0 {
                            ev.by_name.contains_key(&root.name)
                        } else {
                            ev.scope_names[scope].contains_key(&root.name)
                        };
                        if !own {
                            e = e
                                .with_because(format!(
                                    "`{}` is not written in this file, and a file cannot add a piece to a definition it includes",
                                    root.name
                                ))
                                .with_help(format!(
                                    "narrow it in the file that writes it, or make a new name: `my_{0}: {0}: {{ … }}`",
                                    root.name
                                ));
                        }
                    }
                    return Err(e);
                }
            }
        }
    }
    // an included file's names are checked once for each text of it (`CHECKED`): they mean
    // the same in any program that includes it (book: names, "A file's scope … never in the
    // file that includes it")
    let keys: Vec<Option<u64>> = (0..ev.scope_names.len()).map(|k| ev.scope_key(k)).collect();
    let mut unclean: HashSet<usize> = HashSet::new();
    let mut seen = HashSet::new();
    for i in 0..ev.n_user {
        let scope = ev.defs[i].scope;
        let key = keys.get(scope).copied().flatten().filter(|_| scope != 0 && !ev.unused.exported.contains(&ev.defs[i].name));
        if checked_before && key.is_some_and(|k| CHECKED.with(|c| c.borrow().contains(&k))) {
            continue;
        }
        let (warnings, needs) = (ev.warnings.len(), ev.needs_itself.len());
        check_one(ev, i, &mut seen)?;
        if key.is_none() || ev.warnings.len() != warnings || ev.needs_itself.len() != needs {
            unclean.insert(scope);
        }
    }
    // (a file whose check said anything is checked again each time, to say it again; a
    // check cancelled said nothing: `cancel.rs`)
    if !ev.keeps() {
        return Ok(());
    }
    CHECKED.with(|c| {
        let mut c = c.borrow_mut();
        for (k, key) in keys.iter().enumerate() {
            if let (Some(key), false, true) = (key, unclean.contains(&k), k != 0) {
                c.insert(*key);
            }
        }
    });
    Ok(())
}

thread_local! {
    /// The included files whose names were all checked and said nothing (`Ev::scope_key`):
    /// in another program that includes them, they are not checked again. A name's value
    /// is still worked out where it is read; only the check, whose answer is known, is not
    /// done again.
    static CHECKED: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

impl Ev {
    /// Why the empty field `f` of `sv`, a struct the program names `path`, has no value: the
    /// error to give, with no place yet (`check_names` puts it at the name's statement).
    ///
    /// A field written from another field that is empty is empty too, so the statements are
    /// followed back to a field none of whose own fields is the reason, and that field is the
    /// one named. When a rule of the program left it empty, the
    /// rule is named, with the field's expression and its values; when it has several
    /// statements (one in each side of `:`, or in each piece), they are what leave nothing in
    /// common, and are named with their lines.
    fn empty_field_error(&mut self, sv: &Rc<val::StructV>, f: &str, path: &str) -> Error {
        // the statements about a field, each with the scope it is seen from
        let statements = |name: &str| -> Vec<(Rc<graph_syntax::book::Statement>, val::Env)> {
            let mut out = Vec::new();
            for p in &sv.pieces {
                if let val::Piece::Lit { lit, skip, env, group, .. } = p {
                    if skip.contains(name) {
                        continue;
                    }
                    for st in &lit.stmts {
                        if st.left.as_name().is_some_and(|n| n.name == name) {
                            let env2 = val::push(
                                env,
                                val::Frame::Struct { group: group.clone(), this: sv.clone() },
                            );
                            out.push((st.clone(), env2));
                        }
                    }
                }
            }
            out
        };
        let fields = sv.fields();
        let mut cur = f.to_string();
        let mut seen = vec![cur.clone()];
        let mut mentions_itself = false;
        loop {
            // the names the statements about `cur` mention that are fields of this struct
            let mut mentioned: Vec<String> = Vec::new();
            for (st, _) in statements(&cur) {
                let text = st.right.to_string();
                for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                    if word == cur {
                        mentions_itself = true;
                    }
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
                    mentions_itself = false;
                }
                None => break,
            }
        }
        let sts = statements(&cur);
        let at = proc_macro2::Span::call_site();
        // the fields that are empty because this one is, from the one first found
        let chain = |e: Error| -> Error {
            if seen.len() < 2 {
                return e;
            }
            let names: Vec<String> = seen.iter().map(|s| format!("`{path}.{s}`")).collect();
            let mut e = e;
            e.because.insert(
                0,
                format!("{} has no value because {} has none", names[0], names[1..].join(", which needs ")),
            );
            e
        };
        // a rule that left it empty
        for p in &sv.pieces {
            if let val::Piece::Rule(r) = p {
                if let Some(m) = self.rule_refusals.get(&(Rc::as_ptr(r) as usize, cur.clone())).cloned() {
                    if m.none {
                        return chain(self.no_such_member_error(sv, r, &cur, path, &m, &sts));
                    }
                    let parts = match sts.as_slice() {
                        [(st, env)] => {
                            let st = st.clone();
                            self.explain_parts(&st.right, env)
                        }
                        _ => None,
                    };
                    let is = match (parts, &m.was) {
                        (Some((w, Some(with), r)), _) => format!("its `{cur}`, `{w}`, is `{with}`, which is {r}"),
                        (Some((w, None, r)), _) if w != r => format!("its `{cur}`, `{w}`, is {r}"),
                        (Some((_, None, r)), _) => format!("its `{cur}` is {r}"),
                        (None, Some(w)) => format!("its `{cur}` is {w}"),
                        (None, None) => format!("its `{cur}` is not in it"),
                    };
                    let e = Error::new(
                        "E-NEVER",
                        at,
                        format!("`{path}` is not {}: {is}, but it needs to be in the set {}", m.rule, m.what),
                    )
                    .with_because(m.says.clone());
                    return chain(e);
                }
            }
        }
        // why it is empty, said where that was found (a thing's `receive` before its first
        // event, when it does not hear `None`)
        if let Some((_, why)) = self.field_said(sv, &cur, false) {
            return chain(Error::new("E-NEVER", at, format!("`{path}.{cur}` has no value: {why}")));
        }
        let e = match sts.len() {
            0 => Error::new("E-NEVER", at, format!("`{path}.{cur}` has no value: its set is empty (`never`)")),
            1 => {
                let (st, env) = sts[0].clone();
                if mentions_itself {
                    Error::new(
                        "E-NEVER",
                        at,
                        format!(
                            "`{path}.{cur}` has no value: it is worked out from itself, {}, with nothing to start from",
                            eval::quoted(&st.right)
                        ),
                    )
                    .with_help(format!("give `{cur}` a value that does not need `{cur}`, or a struct input it is worked out from"))
                } else {
                    match self.why_empty(&st.right, &env) {
                        Some(why) => because_lines(Error::new("E-NEVER", at, format!("`{path}.{cur}` has no value: {why}"))),
                        None => Error::new(
                            "E-NEVER",
                            at,
                            format!("`{path}.{cur}` has no value: {} has none", eval::quoted(&st.right)),
                        ),
                    }
                }
            }
            _ => match self.check_not_met(&sts, &cur, path, at) {
                Some(e) => e,
                None => {
                    let mut parts = Vec::new();
                    for (st, env) in &sts {
                        let st = st.clone();
                        let v = self.quiet_value(&st.right, env);
                        parts.push((st, v));
                    }
                    self.disagreeing_statements(&format!("`{path}.{cur}`"), &parts, at)
                }
            },
        };
        chain(e)
    }

    /// Two statements about a field, one an expression that works out to one value and the
    /// other the set it must be in (`valid_if: lo <= hi`, and `Checked`'s `valid_if: true`):
    /// the condition that does not hold, with its values put in, and the definition that
    /// says the set (`` `t` is not `Checked`: its `valid_if`, `lo <= hi`, is `9 <= 2`, which is
    /// false, but it needs to be in the set `true` ``). `None` for any other pair.
    fn check_not_met(
        &mut self,
        sts: &[(Rc<graph_syntax::book::Statement>, val::Env)],
        cur: &str,
        path: &str,
        at: proc_macro2::Span,
    ) -> Option<Error> {
        let [a, b] = sts else { return None };
        for (expr, set) in [(a, b), (b, a)] {
            let Some((w, Some(with), r)) = self.explain_parts(&expr.0.right, &expr.1) else {
                continue;
            };
            let what = eval::quoted(&set.0.right);
            let (Some(ve), Some(vs)) = (self.quiet_value(&expr.0.right, &expr.1), self.quiet_value(&set.0.right, &set.1)) else {
                continue;
            };
            let saved = self.lenient;
            self.lenient += 1;
            let m = self.meet(ve, vs, proc_macro2::Span::call_site());
            self.lenient = saved;
            if !matches!(m, Ok(x) if x.is_never()) {
                continue;
            }
            // the definition whose braces say the set, and where
            let lib = eval::in_library(&set.1);
            let sp = set.0.span;
            let inside = |st: &graph_syntax::book::Statement| {
                let (s0, s1, t0, t1) = (st.span.start(), st.span.end(), sp.start(), sp.end());
                (s0.line, s0.column) <= (t0.line, t0.column) && (t1.line, t1.column) <= (s1.line, s1.column)
            };
            let owner = self.defs.iter().find(|d| {
                d.lib == lib
                    && d.sources.iter().any(|src| matches!(src, eval::Source::Stmt(st) if inside(st)))
            });
            let place = match lib {
                true => "prelude".to_string(),
                false => format!("line {}", sp.start().line),
            };
            let is = format!("its `{cur}`, `{w}`, is `{with}`, which is {r}, but it needs to be in the set {what}");
            return Some(match owner {
                Some(d) => Error::new("E-NEVER", at, format!("`{path}` is not `{}`: {is}", d.name))
                    .with_because(format!("`{}` ({place}) says `{cur}` is in the set {what}", d.name)),
                None => Error::new("E-NEVER", at, format!("`{path}` has no value: {is} ({place})")),
            });
        }
        None
    }

    /// A field given to a struct whose rule says there is no member of its name (what the
    /// rule says of it is `never`, as `Closed`'s does of every name but its own): the error
    /// names the field where it is given, the definition of the program that holds the rule,
    /// the fields the struct may have, and the nearest of them.
    fn no_such_member_error(
        &mut self,
        sv: &Rc<val::StructV>,
        r: &Rc<val::RuleV>,
        cur: &str,
        path: &str,
        m: &rules::RuleRefusal,
        sts: &[(Rc<graph_syntax::book::Statement>, val::Env)],
    ) -> Error {
        let at = match sts {
            [(st, _), ..] => match &st.left {
                graph_syntax::book::Left::Pattern(p) => p.span,
                _ => st.span,
            },
            [] => proc_macro2::Span::call_site(),
        };
        // the fields it may have: those the rule says something other than `never` of
        let saved = self.lenient;
        self.lenient += 1;
        let mut allowed: Vec<String> = Vec::new();
        for g in sv.fields() {
            if g == cur {
                continue;
            }
            match self.rule_value(r, &g, Some(sv), proc_macro2::Span::call_site()) {
                Ok(Some(t)) if t.is_never() => {}
                Ok(_) => allowed.push(g),
                Err(_) => {}
            }
        }
        self.lenient = saved;
        allowed.sort();
        // the program's own definition whose value holds the rule (`Point`), other than the
        // value being looked at; else the rule's own name
        let root = path.split(['.', '[']).next().unwrap_or(path).to_string();
        let mut holder = None;
        for d in &self.defs {
            if d.name == root || d.lib {
                continue;
            }
            if let eval::DefState::Done(val::V::Struct(x)) = &*d.state.borrow() {
                if x.pieces.iter().any(|p| matches!(p, val::Piece::Rule(q) if Rc::ptr_eq(q, r))) {
                    holder = Some(d.name.clone());
                    break;
                }
            }
        }
        let whose = match &holder {
            Some(h) => format!("`{h}` has no field of that name"),
            None => format!("{} allows no member of that name", m.rule),
        };
        let mut e = Error::new("E-NEVER", at, format!("`{path}` is given a field `{cur}`, and {whose}"))
            .with_because(m.says.clone());
        if !allowed.is_empty() && allowed.len() <= 12 {
            let names: Vec<String> = allowed.iter().map(|f| format!("`{f}`")).collect();
            e = e.with_because(format!("its fields are {}", names.join(", ")));
        }
        if let Some(n) = library::closest(cur, &allowed) {
            e = e.with_help(format!("did you mean `{n}`?"));
        }
        e
    }

    /// A struct whose condition does not hold: the error, with the condition's values put in.
    fn condition_error(&mut self, sv: &Rc<val::StructV>, sp: proc_macro2::Span, path: &str) -> Error {
        for i in 0..sv.pieces.len() {
            let val::Piece::Lit { lit, env, group, .. } = sv.pieces[i].clone() else {
                continue;
            };
            for c in &lit.conds {
                if c.span.start() != sp.start() {
                    continue;
                }
                if let graph_syntax::book::Left::Condition(l) = &c.left {
                    let env2 = val::push(&env, val::Frame::Struct { group: group.clone(), this: sv.clone() });
                    let why = self.condition_why(l, &c.right, &env2);
                    return Error::new(
                        "E-NEVER",
                        proc_macro2::Span::call_site(),
                        format!("`{path}` has no value: its condition `{}` does not hold{why}", condition_text(c)),
                    )
                    .with_because(format!("the condition is written on line {}", sp.start().line));
                }
            }
        }
        Error::new(
            "E-NEVER",
            proc_macro2::Span::call_site(),
            format!("`{path}` has no value: one of its conditions does not hold (line {})", sp.start().line),
        )
    }

    /// Works out every field of a struct definition, for values not known yet, to find what
    /// cannot build whatever the struct is given (section 6: "Checks are made where values are
    /// needed, not when they are reached"). `path` is how the program names the value
    /// (`k`, `w.inner.s`, `xs[1]`), for the error.
    fn check(&mut self, v: &V, path: &str, seen: &mut HashSet<Vec<usize>>) -> Result<(), Error> {
        // each definition is checked once (`seen`, by its literals), so this ends without a
        // depth limit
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
                // a list written as a struct (`Cons: { … }`) is checked on its own fields;
                // the others are the library's, read only where needed
                let derived = self.list_derived_fields(&sv)?;
                let handles_events = self.handles_events_pub(&sv);
                for f in sv.fields() {
                    if derived.contains(&f) {
                        continue;
                    }
                    let x = self.field(&sv, &f, proc_macro2::Span::call_site())?;
                    // what a thing sends is read by the runtime, which reads where it goes
                    if handles_events && f == "send" {
                        self.note_sent(&x);
                    }
                    // a field holds a value, so it may not be empty (section 3). A field
                    // found empty only because it needs itself, and that has somewhere to
                    // start (`lo: Int32: <= hi`), is one the compiler cannot work out for a
                    // value not known yet, not one that is empty
                    // a list with no value: one that comes back to itself, or whose rest is
                    // empty
                    let endless = self.list_ends(&x)? == Some(false) || empty_rest(&x);
                    if (x.is_never() || endless) && !self.cannot_work_out(&sv, &f) {
                        if endless && !x.is_never() {
                            return Err(Error::new(
                                "E-NEVER",
                                proc_macro2::Span::call_site(),
                                format!("`{path}.{f}` has no value: it is a list with no end, and a field is kept"),
                            )
                            .with_because("everything kept ends (section 8)")
                            .with_help(format!("keep a part of it: `{f}[..n]`")));
                        }
                        // the field to name is the one the emptiness starts at: `area: w * h`
                        // is empty because `w` is
                        return Err(self.empty_field_error(&sv, &f, path));
                    }
                    self.check(&x, &format!("{path}.{f}"), seen)?;
                }
                // a condition that does not hold leaves the struct with no value (section 3)
                for (a, b, sp) in self.struct_conditions(&sv)? {
                    if self.condition_fit(&a, &b, sp)? == val::Fit::No {
                        return Err(self.condition_error(&sv, sp, path));
                    }
                }
                Ok(())
            }
            V::Union(xs) => {
                for x in xs.iter() {
                    self.check(x, path, seen)?;
                }
                Ok(())
            }
            V::List(l) => {
                // a member of a list holds a value, so it may not be empty (section 3)
                for (k, x) in l.items.iter().enumerate() {
                    if x.is_never() {
                        return Err(Error::new(
                            "E-NEVER",
                            proc_macro2::Span::call_site(),
                            format!("`{path}[{k}]` has no value: its set is empty (`never`)"),
                        ));
                    }
                    self.check(x, &format!("{path}[{k}]"), seen)?;
                }
                Ok(())
            }
            V::Choice(_, a, b) => {
                self.check(a, path, seen)?;
                self.check(b, path, seen)
            }
            V::Guarded(_, x) => self.check(x, path, seen),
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
    /// The settings of the program's name `name` (its `build`, `settings.rs`): what its own
    /// braces write and what the paths at the top of a file say of it, as a struct
    /// (`{ memoize: Memoized, visible: true }`, or `{}`).
    pub fn settings(&self, name: &str) -> Result<String, Error> {
        self.request(|ev| {
            let sp = proc_macro2::Span::call_site();
            let Some(i) = ev.by_name.get(name).copied() else {
                return eval::err("E-NAME", sp, format!("the program has no name `{name}`"));
            };
            let field = ev.setting_fields().first().cloned().unwrap_or_else(|| "build".to_string());
            let v = ev.settings_of(i, &field)?;
            ev.show_value(&v, sp)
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
    /// to give it with `:`.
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
    /// Whether the compiler proves that two inferred sets contain exactly the same values.
    /// This inspects their bounds without narrowing either value. A relationship the
    /// compiler cannot prove is false, rather than an assumption about a run-time value.
    pub fn same_type(&self, left: &str, right: &str) -> Result<bool, Error> {
        self.request(|ev| {
            // Inspect payloads by their inferred field bounds, as `type_of` displays
            // them, rather than by the particular residual value a field currently holds.
            fn bounds(ev: &mut Ev, v: &V) -> Result<V, Error> {
                ev.deep(proc_macro2::Span::call_site(), |ev| match v {
                    V::Res(_, set) | V::Guarded(_, set) => bounds(ev, set),
                    V::Choice(_, a, b) => Ok(V::union(vec![bounds(ev, a)?, bounds(ev, b)?])),
                    V::Union(xs) => Ok(V::union(xs.iter().map(|x| bounds(ev, x)).collect::<Result<_, _>>()?)),
                    V::Struct(sv) => {
                        // Keep dependencies and conditions intact. Projecting independent
                        // payload fields must not erase a relation between sibling fields.
                        if sv.fields().iter().any(|name| !ev.field_is_given(sv, name))
                            || sv.pieces.iter().any(|piece| matches!(piece,
                                val::Piece::Lit { lit, .. } if !lit.conds.is_empty()))
                        {
                            return Ok(v.clone());
                        }
                        let mut fields = Vec::new();
                        for name in show::sorted_fields(sv.fields()) {
                            let value = ev.field(sv, &name, proc_macro2::Span::call_site())?;
                            fields.push(val::Piece::Given { name, val: bounds(ev, &value)? });
                        }
                        fields.extend(sv.pieces.iter().filter(|piece| matches!(piece, val::Piece::Rule(_))).cloned());
                        Ok(V::Struct(val::StructV::new(fields, None, &ev.made)))
                    }
                    V::List(list) => Ok(V::List(Rc::new(val::ListV {
                        items: list.items.iter().map(|x| bounds(ev, x)).collect::<Result<_, _>>()?,
                        tail: list.tail.as_ref().map(|x| bounds(ev, x)).transpose()?,
                    }))),
                    other => Ok(other.clone()),
                })
            }
            fn alternatives(v: &V, out: &mut Vec<V>) {
                match v {
                    V::Res(_, set) | V::Guarded(_, set) => alternatives(set, out),
                    V::Choice(_, a, b) => {
                        alternatives(a, out);
                        alternatives(b, out);
                    }
                    V::Union(xs) => {
                        for x in xs.iter() {
                            alternatives(x, out);
                        }
                    }
                    V::Never => {}
                    other => out.push(other.clone()),
                }
            }
            fn within(ev: &mut Ev, from: &[V], into: &[V]) -> Result<bool, Error> {
                for a in from {
                    let mut covered = false;
                    for b in into {
                        if ev.fits(a, b, proc_macro2::Span::call_site())? == val::Fit::Yes {
                            covered = true;
                            break;
                        }
                    }
                    if !covered {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            let mut a = Vec::new();
            let mut b = Vec::new();
            let left = ev.read_path(left)?;
            let right = ev.read_path(right)?;
            alternatives(&bounds(ev, &left)?, &mut a);
            alternatives(&bounds(ev, &right)?, &mut b);
            Ok(within(ev, &a, &b)? && within(ev, &b, &a)?)
        })
    }
    /// How many programs of text as data (`program_of`, `SyntaxFile`'s `program`) the
    /// evaluator has worked out: the same statements are one program, worked out once.
    pub fn programs_worked_out(&self) -> usize {
        self.ev.borrow().programs.worked_out()
    }

    /// Notes that do not stop the program building, such as an empty set nothing uses.
    pub fn warnings(&self) -> Vec<Error> {
        let ev = self.ev.borrow();
        let mut out = ev.warnings.clone();
        out.extend(ev.unused_warnings());
        let mut never: Vec<&Error> = ev
            .rest_arms
            .values()
            .filter(|(never, taken, _)| *never && !*taken)
            .map(|(_, _, w)| w)
            .collect();
        never.sort_by_key(|w| (w.line(), w.column()));
        out.extend(never.into_iter().cloned());
        let mut out = silence::silenced(out, &ev.silences);
        // a warning about a line of `tuning.graph` is told where the program's text shows it
        for w in &mut out {
            tell_in_part(&ev, w);
        }
        out
    }

    /// The warnings whose place is in the program's own text (not in a file it includes, nor
    /// in the library): what the REPL and the notebook tell under a line.
    pub fn own_warnings(&self) -> Vec<Error> {
        let ws = self.warnings();
        let ev = self.ev.borrow();
        ws.into_iter().filter(|w| ev.in_own_text(w.at)).collect()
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

/// A condition as written: `lo <= hi: true`.
pub(crate) fn condition_text(c: &graph_syntax::book::Statement) -> String {
    let bare = |e: &graph_syntax::book::Expr| {
        let q = eval::quoted(e);
        q.trim_start_matches('`').trim_end_matches('`').to_string()
    };
    match &c.left {
        graph_syntax::book::Left::Condition(l) => format!("{}: {}", bare(l), bare(&c.right)),
        other => format!("{other}: {}", bare(&c.right)),
    }
}

/// An error whose message holds its steps of why after its first line (the evaluator keeps
/// why a name is empty as one text: `never_why`), with each step moved to `because`.
pub(crate) fn because_lines(mut e: Error) -> Error {
    if e.message.contains('\n') {
        let mut lines: Vec<String> = e.message.lines().map(str::to_string).collect();
        e.message = lines.remove(0);
        for l in lines {
            match l.strip_prefix("help: ") {
                Some(h) => e.help = Some(h.to_string()),
                None => e.because.push(l),
            }
        }
    }
    e
}
