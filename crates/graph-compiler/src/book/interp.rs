//! The value interpreter (DESIGN_OPTIMIZER §12.8): a second, small way of working out a read of
//! a use of a definition, `(D: { a: x }).f`, for the plain way of working out known values,
//! in front of the evaluator (`eval.rs`), which stays the set reasoner.
//!
//! It works on the evaluator's own values and scopes (a use is the struct `D: { … }` makes,
//! its fields kept in its memo, read by name through the same scopes), so that anything it
//! does not do itself is given to the evaluator as it is, with the same expression and the
//! same scope, and what either worked out is what the other reads. What it leaves out is the
//! bookkeeping the set reasoner keeps around each field and each struct for what is not one
//! known value (a field asked again inside a choice made as the program runs, the event
//! runtime's rounds, twins, a chain of reads in the tail of a field, …): it is only used
//! where none of that is on (`tail_mode`), and on the structs whose every piece is a literal
//! that writes plain statements (`plain_lit`).
//!
//! The meaning is the evaluator's: the same statements, the same sets, every library field
//! worked out from what the library writes, the same operators; the interpreter only takes
//! fewer steps around them. Wherever a value is not one it knows how to take further (a set
//! of many, a choice, a field that needs itself, an error), the read is given back to the
//! evaluator, which works it out as it always did (`interp_stats`, "given back").
//!
//! `GRAPH_INTERP` switches it: `off`, `on`, or `agree`, where each outermost read is worked
//! out both ways, the evaluator's answer is the one used, and a read where the two differ
//! stops the program (the agreement runs of the tests).

use super::eval::{Ev, Meaning, R};
use super::val::FastMap;
use super::strict::State;
use super::val::*;
use graph_syntax::book as ast;
use graph_syntax::book::Sym;
use proc_macro2::Span;
use std::rc::Rc;

/// Whether the value interpreter is used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interp {
    Off,
    On,
    /// Both ways, compared: the evaluator's answer is used.
    Agree,
}

/// The way used when `GRAPH_INTERP` says none: on since branch `eval-frames`, where with a use
/// as a frame of slots it was faster than the evaluator alone on every measure
/// (DESIGN_OPTIMIZER §12.10) and every targeted test passed, on and in agreement.
const DEFAULT: Interp = Interp::On;

/// How deep the uses the interpreter works out may be nested before it gives the read back to
/// the evaluator (which keeps a chain of reads in the tail of a field flat, `tail_chain`, and
/// says where work goes too deep).
const MAX_LEVEL: u32 = 200_000;

/// The code of "not here": the interpreter gives the read back. Never told: caught at the
/// nearest read of a use.
const BACK: &str = "E-INTERP-BACK";

/// Whether `GRAPH_INTERP_WHY` asks why reads are given back (read once).
fn why_on() -> bool {
    thread_local!(static ON: bool = std::env::var_os("GRAPH_INTERP_WHY").is_some());
    ON.with(|b| *b)
}

fn back<T>(why: &str) -> R<T> {
    Err(super::Error::new(BACK, Span::call_site(), why.to_string()))
}

impl Interp {
    pub fn from_env() -> Interp {
        match std::env::var("GRAPH_INTERP").as_deref() {
            Ok("off") | Ok("0") => Interp::Off,
            Ok("on") | Ok("1") => Interp::On,
            Ok("agree") => Interp::Agree,
            _ => DEFAULT,
        }
    }
}

/// A use `D: { … }` as the interpreter made it: a value, or a frame of slots.
enum UseOut {
    Val(V),
    Frame(Rc<UseFrame>),
}

/// What a rule writes, `e`, as steps and a result: `match ({ a: x, b: y }) { { a, b } => r }`
/// (its steps, braces taken apart by one arm that names some of their fields) is the
/// braces' statements and `r`; `S: match …` the same, `r` written `S: r`. Anything else has
/// no steps. Steps named as a name of the key (`layout`) are left as written.
fn rule_steps(e: &ast::Expr, layout: &[(String, String)]) -> (Vec<ast::Entry>, ast::Expr) {
    let whole = || (Vec::new(), e.clone());
    let (set, m) = match &e.kind {
        ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, op_span } if matches!(right.kind, ast::ExprKind::Match { .. }) => {
            (Some((left, *op_span)), &**right)
        }
        ast::ExprKind::Match { .. } => (None, e),
        _ => return whole(),
    };
    let ast::ExprKind::Match { subject, arms } = &m.kind else { return whole() };
    let ast::ExprKind::Struct { entries } = &subject.kind else { return whole() };
    let [arm] = arms.as_slice() else { return whole() };
    let ast::PatternKind::Struct { fields } = &arm.pattern.kind else { return whole() };
    let mut names: Vec<&str> = Vec::new();
    for en in entries {
        let ast::Entry::Statement(st) = en else { return whole() };
        let Some(n) = st.left.as_name() else { return whole() };
        if layout.iter().any(|(_, f)| f == n.name.as_str()) || names.contains(&n.name.as_str()) {
            return whole();
        }
        names.push(n.name.as_str());
    }
    for fp in fields {
        match &fp.pattern.kind {
            ast::PatternKind::Name(n) if n.name == fp.field.name && names.contains(&n.name.as_str()) => {}
            _ => return whole(),
        }
    }
    let result = match set {
        Some((s, op_span)) => ast::Expr {
            kind: ast::ExprKind::Binary { op: ast::BinOp::Both, op_span, left: s.clone(), right: Box::new(arm.result.clone()) },
            span: e.span,
        },
        None => arm.result.clone(),
    };
    (entries.clone(), result)
}

/// Whether `e` is a use of a definition: `D: { … }`, a name met with braces.
pub fn is_use(e: &ast::Expr) -> bool {
    matches!(&e.kind, ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. }
        if matches!(left.kind, ast::ExprKind::Name(_)) && matches!(right.kind, ast::ExprKind::Struct { .. }))
}

impl Ev {
    /// Whether the interpreter may work here: the plain way of working out known values.
    fn interp_here(&self) -> bool {
        self.interp != Interp::Off && self.tail_mode() && self.unused_all == 0
    }

    /// `base.name` with `base` a use (`is_use`), from `eval`: `None` where the interpreter is
    /// not used here. In agreement mode the outermost read is worked out both ways.
    pub(crate) fn interp_read(&mut self, e: &ast::Expr, base: &ast::Expr, name: &ast::Name, env: &Env, _tail: bool) -> Option<R<V>> {
        if !self.interp_here() {
            return None;
        }
        if self.interp == Interp::Agree && self.interp_depth == 0 {
            // (the evaluator's first: what it keeps is read by the interpreter after, never
            // the other way, so that each use the interpreter makes is worked out by it alone)
            // (each on the budget the read began with: the evaluator's count is kept)
            let before = self.budget.steps;
            self.interp = Interp::Off;
            let general = self.field_read(base, name, env, false);
            self.interp = Interp::Agree;
            let (after, spent) = (self.budget.steps, self.budget.spent.clone());
            // (work that a newer request may cancel counts its steps toward the cancel: a second
            // run would move where it comes, `cancel.rs`)
            if spent.is_none() && !super::cancel::active() {
                self.budget.steps = before;
                self.interp_no_twins = true;
                let mine = self.interp_entry(base, name, env);
                self.interp_no_twins = false;
                // (a request cancelled, or a budget spent, answers nothing to compare)
                if self.budget.spent.is_none() {
                    self.interp_stats[2] += 1;
                    self.agree(e, &general, &mine);
                }
                self.budget.steps = after;
                self.budget.spent = None;
                self.budget.cancelled = false;
            }
            return Some(general);
        }
        Some(self.interp_entry(base, name, env))
    }

    /// What a rule writes, `e`, worked out in `env` (its key's names given): by the
    /// interpreter where it may work (its `match`, its arithmetic, the uses it reads), as the
    /// statement of a use's field is; given back to the evaluator, which works it out from the
    /// start, where it cannot.
    pub(crate) fn interp_expr(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        if !self.interp_here() || self.interp == Interp::Agree {
            return self.eval(e, env);
        }
        self.interp_depth += 1;
        let r = self.ieval(e, env);
        self.interp_depth -= 1;
        match r {
            Err(x) if x.code == BACK => {
                self.interp_stats[1] += 1;
                self.eval(e, env)
            }
            r => r,
        }
    }

    /// `base[index]` from `eval`, a rule read at a struct key, by the interpreter
    /// (`irule_read`): `None` where it is not used here, or gives the read back.
    pub(crate) fn interp_rule(&mut self, e: &ast::Expr, base: &ast::Expr, index: &ast::Expr, env: &Env) -> Option<R<V>> {
        if !self.interp_here() || self.interp == Interp::Agree {
            return None;
        }
        self.interp_depth += 1;
        let r = self.irule_read(e, base, index, env, false);
        self.interp_depth -= 1;
        match r {
            Ok(Some(v)) => Some(Ok(v)),
            Ok(None) => None,
            Err(x) if x.code == BACK => {
                self.interp_stats[1] += 1;
                None
            }
            Err(x) => Some(Err(x)),
        }
    }

    fn interp_entry(&mut self, base: &ast::Expr, name: &ast::Name, env: &Env) -> R<V> {
        self.interp_depth += 1;
        let r = self.iread(base, name, env);
        self.interp_depth -= 1;
        match r {
            Err(e) if e.code == BACK => {
                self.interp_stats[1] += 1;
                self.field_read(base, name, env, false)
            }
            r => r,
        }
    }

    /// Checks that the interpreter's answer is the evaluator's.
    fn agree(&mut self, e: &ast::Expr, general: &R<V>, mine: &R<V>) {
        let same = match (general, mine) {
            (Ok(a), Ok(b)) => self.same_v(a, b, 0),
            (Err(a), Err(b)) => a.code == b.code,
            _ => false,
        };
        if same {
            return;
        }
        let show = |ev: &mut Ev, r: &R<V>| match r {
            Ok(v) => ev.set_text(v, 0),
            Err(e) => format!("{}: {}", e.code, e.message),
        };
        let (a, b) = (show(self, general), show(self, mine));
        // (the same value made of other pieces, a struct made by its definition's braces or
        // by a copy: written out the same)
        if a == b {
            return;
        }
        self.interp_stats[3] += 1;
        let at = super::eval::quoted(e);
        panic!("the value interpreter disagrees with the evaluator on {at} (line {}): the evaluator gives {a}, the interpreter {b}", super::eval::line_of(e.span));
    }

    /// Whether two values are the same value (agreement).
    fn same_v(&mut self, a: &V, b: &V, depth: u32) -> bool {
        match (a, b) {
            (V::Val(x), V::Val(y)) => super::ops::same_value(x, y),
            (V::List(x), V::List(y)) => {
                Rc::ptr_eq(x, y)
                    || (x.items.len() == y.items.len()
                        && x.tail.is_some() == y.tail.is_some()
                        && x.items.iter().zip(y.items.iter()).all(|(p, q)| self.same_v(p, q, depth + 1))
                        && match (&x.tail, &y.tail) {
                            (Some(p), Some(q)) => self.same_v(p, q, depth + 1),
                            _ => true,
                        })
            }
            (V::Struct(x), V::Struct(y)) => {
                if Rc::ptr_eq(x, y) {
                    return true;
                }
                let keys = |s: &StructV| -> Vec<usize> {
                    let mut k: Vec<usize> = s.pieces.iter().filter_map(|p| match p {
                        Piece::Lit { lit, .. } => Some(lit.key),
                        _ => None,
                    }).collect();
                    k.sort_unstable();
                    k
                };
                if keys(x) != keys(y) {
                    return false;
                }
                if depth > 3 {
                    return true;
                }
                // (the fields both have worked out, for every way to read)
                let fields: Vec<(Sym, V)> = x
                    .memo
                    .borrow()
                    .iter()
                    .filter_map(|(k, s)| match s {
                        Slot::Done(v) if k.prefix == 0 => Some((k.field, v.clone())),
                        _ => None,
                    })
                    .collect();
                for (f, v) in fields {
                    let w = match y.memo.borrow().get_key(MKey::plain(f)) {
                        Some(Slot::Done(w)) => w.clone(),
                        _ => continue,
                    };
                    if !self.same_v(&v, &w, depth + 1) {
                        return false;
                    }
                }
                true
            }
            (V::Held(x), V::Held(y)) => self.same_v(x, y, depth + 1),
            (V::Gen(..), V::Gen(..)) if super::texts::as_chars(a).is_some() && super::texts::as_chars(b).is_some() => {
                let ((x, i), (y, j)) = (super::texts::as_chars(a).unwrap(), super::texts::as_chars(b).unwrap());
                x.text[x.byte(i.min(x.end))..x.byte(x.end)] == y.text[y.byte(j.min(y.end))..y.byte(y.end)]
            }
            _ => std::mem::discriminant(a) == std::mem::discriminant(b) && self.set_text(a, 0) == self.set_text(b, 0),
        }
    }

    // ------------------------------------------------------------------ which structs

    /// Whether the interpreter works out the fields of `sv`: every piece a literal of plain
    /// statements (`plain_lit`), as written (not copied), nothing given or provided, no rule,
    /// no term standing for it, nothing kept for the event runtime, no twin.
    pub(crate) fn fast_struct(&mut self, sv: &StructV) -> bool {
        if sv.pieces.is_empty() || sv.inst.get().is_some() || sv.rare.borrow().is_some() || sv.twin.borrow().is_some() || sv.refines.borrow().len() > 1 {
            return false;
        }
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, copied: false, .. } if skip.is_empty() => {
                    if !self.plain_lit(lit) {
                        return false;
                    }
                }
                // (a field the library's provided part works out, `join`'s `text`, a
                // template's: its answer as the evaluator gives it, `fast_statements`)
                Piece::Provided { op, .. } if plain_provided(*op) => {}
                _ => return false,
            }
        }
        true
    }

    /// Whether a literal writes only statements whose left is one name, with no condition,
    /// copy, rule or statement about the struct itself, and none of the fields that the
    /// evaluator works out in more ways than its statements say (an `id` and its places, a
    /// thing's `event` and `events`, a set's `has`, `len`, `repr`, `display`, a member a
    /// statement whose path begins with a pattern gives), and that is not one of the library's
    /// lists (`List`).
    fn plain_lit(&mut self, lit: &Lit) -> bool {
        if let Some(&b) = self.interp_lits.get(&lit.key) {
            return b;
        }
        let makers = self.list_makers().ok();
        let plain = lit.conds.is_empty()
            && lit.copies.is_empty()
            && lit.rules.is_empty()
            && lit.whole.is_empty()
            && lit.stmts.iter().all(|s| matches!(&s.left, ast::Left::Pattern(p) if matches!(p.kind, ast::PatternKind::Name(_))))
            && !lit.written.iter().any(|n| {
                matches!(n.as_str(), "id" | "event" | "events" | "has" | "len" | "repr" | "display") || self.owners.names.contains(n)
            })
            && makers.is_some_and(|m| !m.contains(&lit.key));
        self.interp_lits.insert(lit.key, plain);
        plain
    }

    // ------------------------------------------------------------------ reads of a use

    /// `(D: { … }).f`: the use made as the evaluator makes it, then needed and its field read.
    fn iread(&mut self, base: &ast::Expr, name: &ast::Name, env: &Env) -> R<V> {
        let b = if self.frames_here() {
            match self.ieval_use(base, env)? {
                UseOut::Val(v) => v,
                UseOut::Frame(fr) => {
                    let r = self.read_frame(fr, name, env);
                    if let (Ok(v), false) = (&r, super::eval::in_library(env)) {
                        self.name_terms_of(v, &name.name, true);
                    }
                    return r.map_err(|e| if e.code == BACK { e } else { super::eval::read_error(e, base, name, false) });
                }
            }
        } else {
            self.ieval(base, env)?
        };
        let r = self.ifield_of(b, name, env);
        if let (Ok(v), false) = (&r, super::eval::in_library(env)) {
            self.name_terms_of(v, &name.name, true);
        }
        r.map_err(|e| if e.code == BACK { e } else { super::eval::read_error(e, base, name, false) })
    }

    /// `b.name`, `b` worked out: a struct the interpreter works out is needed and its field
    /// read here (given back to the evaluator, `read_struct_field`, where it cannot be);
    /// anything else is read as the evaluator reads it (`get_field`).
    fn ifield_of(&mut self, b: V, name: &ast::Name, env: &Env) -> R<V> {
        if !super::eval::in_library(env) {
            self.note_read(&b, &name.name);
        }
        if env.narrowed_fields {
            if let Some(v) = super::eval::narrowed_field(env, &b, &name.name) {
                self.get_field(b, &name.name, name.span)?;
                return Ok(v);
            }
        }
        if let V::Struct(sv) = &b {
            if sv.has_sym(name.name) && name.name != "len" && self.fast_struct(sv) {
                let sv = sv.clone();
                self.interp_stats[0] += 1;
                if self.interp_level >= MAX_LEVEL {
                    self.interp_stats[1] += 1;
                    return self.read_struct_field(sv, &name.name, name.span).map(V::read);
                }
                self.interp_level += 1;
                let r = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || {
                    let sv = self.fast_needed(sv.clone(), name.span)?;
                    self.fast_field(&sv, name.name, name.span)
                });
                self.interp_level -= 1;
                return match r {
                    Ok(v) => Ok(v.read()),
                    Err(e) if e.code == BACK => {
                        self.interp_stats[1] += 1;
                        if why_on() {
                            eprintln!("INTERP-BACK {} {} at line {} `{}`", e.code, e.message.chars().take(80).collect::<String>(), super::eval::line_of(name.span), name.name);
                        }
                        self.read_struct_field(sv, &name.name, name.span).map(V::read)
                    }
                    Err(e) => Err(e),
                };
            }
            if why_on() {
                let why = self.not_fast_why(sv);
                let line = sv.pieces.iter().find_map(|p| match p {
                    Piece::Lit { lit, .. } => Some(lit.line),
                    _ => None,
                });
                eprintln!("INTERP-GENERAL-READ `{}` of line {:?}: {why}", name.name, line);
            }
        }
        self.get_field(b, &name.name, name.span)
    }

    /// Why `fast_struct` refuses `sv` (`GRAPH_INTERP_WHY`).
    fn not_fast_why(&mut self, sv: &StructV) -> String {
        if sv.pieces.is_empty() {
            return "no pieces".into();
        }
        if sv.inst.get().is_some() {
            return "a term".into();
        }
        if sv.rare.borrow().is_some() {
            return "rare".into();
        }
        if sv.twin.borrow().is_some() {
            return "a twin".into();
        }
        if sv.refines.borrow().len() > 1 {
            return "refined twice".into();
        }
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, copied: false, .. } if skip.is_empty() => {
                    if !self.plain_lit(lit) {
                        return format!("literal of line {} not plain", lit.line);
                    }
                }
                Piece::Lit { copied: true, .. } => return "copied".into(),
                Piece::Lit { .. } => return "skips".into(),
                Piece::Given { name, .. } => return format!("given {name}"),
                Piece::Later { .. } => return "later".into(),
                Piece::Rule(_) => return "rule".into(),
                Piece::Provided { name, .. } => return format!("provided {name}"),
            }
        }
        "plain".into()
    }

    /// The fields a use is given (its braces' own), worked out by the interpreter before its
    /// twin's key reads them (`twin`): an error is kept in the field, as the evaluator keeps
    /// it, and told where the field is read.
    pub(crate) fn fast_given(&mut self, sv: &Rc<StructV>, span: Span) {
        if !self.interp_here() || !self.fast_struct(sv) {
            return;
        }
        // (only a use's braces are what it is given: a definition read by its name, copied,
        // has none, and working out its every field for a key was the operators' tables
        // worked out again at each read of `operators.Fixity`)
        let given = matches!(&sv.refines.borrow()[..], [r] if r.braces && r.mid + 1 == sv.pieces.len());
        if !given {
            return;
        }
        let Some(Piece::Lit { lit, .. }) = sv.pieces.last() else { return };
        let names = lit.shape.names.clone();
        for n in names {
            if matches!(self.fast_field(sv, n, span), Err(e) if e.code == BACK) {
                return;
            }
        }
    }

    /// `sv` where it is needed (`need_struct`): its twin, if one was needed before
    /// (`twins.rs`), checked to have a value (`fast_need`).
    fn fast_needed(&mut self, sv: Rc<StructV>, span: Span) -> R<Rc<StructV>> {
        let sv = self.twin(sv, span)?;
        if !self.fast_struct(&sv) {
            return back("its twin is not plain");
        }
        self.fast_need(&sv, span)?;
        Ok(sv)
    }

    /// A struct where it is needed (`need_struct`), for a struct the interpreter works out:
    /// checked once to have a value, by working out each of its fields (`struct_state`), in
    /// the same order and inside the same checks as the evaluator does. A field that is empty,
    /// or not one value, gives the read back.
    pub(crate) fn fast_need(&mut self, sv: &Rc<StructV>, span: Span) -> R<()> {
        match &*sv.state.borrow() {
            Some(Slot::Busy) | Some(Slot::Done(V::Any)) => return Ok(()),
            Some(_) => return back("found empty, or maybe"),
            None => {}
        }
        if sv.memo.borrow().values().any(|s| matches!(s, Slot::Busy)) {
            return Ok(());
        }
        let def_key = self.definition_key(sv);
        if let Some(k) = &def_key {
            if let Some(found) = self.strict_memo.get(k) {
                return if found.is_none() { Ok(()) } else { back("its definition is empty") };
            }
        }
        let mut keys: smallvec::SmallVec<[usize; 4]> = sv
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, .. } => Some(lit.key),
                _ => None,
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        if self.checking.len() >= super::strict::MAX_NEST || self.checking.contains(&keys) {
            return Ok(());
        }
        *sv.state.borrow_mut() = Some(Slot::Busy);
        self.checking.push(keys);
        self.checking_structs.push(sv.clone());
        self.choosing += 1;
        let r = self.fast_check(sv, span);
        self.choosing -= 1;
        self.checking_structs.pop();
        self.checking.pop();
        if let Err(e) = r {
            *sv.state.borrow_mut() = None;
            return Err(e);
        }
        if !self.keeps() {
            *sv.state.borrow_mut() = None;
            return Ok(());
        }
        if let Some(k) = def_key {
            self.strict_memo.insert(k, None);
        }
        *sv.state.borrow_mut() = Some(Slot::Done(V::Any));
        Ok(())
    }

    fn fast_check(&mut self, sv: &Rc<StructV>, span: Span) -> R<()> {
        let names = self.struct_fields(sv);
        let me = Rc::as_ptr(sv);
        for f in names.iter() {
            // (each field as `outer_field` works it out: one that read a field of another
            // struct being worked out is not decided here, and the evaluator decides it)
            let hits = self.busy_hits.len();
            self.outer_depth += 1;
            self.outer_stack.push((me, self.fields_working.len()));
            let r = self.fast_field(sv, Sym::of(f), span);
            self.outer_stack.pop();
            self.outer_depth -= 1;
            let outer = self.busy_hits[hits..].iter().any(|(p, _)| *p != me);
            if self.outer_depth == 0 {
                self.busy_hits.clear();
            }
            if outer {
                return back("outer");
            }
            // (a field not decided here is taken as having a value: its error is told where it
            // is read, as `struct_state_inner` takes it)
            let r = r.and_then(|v| self.value_state(&v, span));
            match r {
                Ok(State::Full) => {}
                Ok(_) => return back("empty"),
                Err(e) if e.code == BACK => return Err(e),
                Err(e) if e.code == "E-UNSUPPORTED" || e.code == "E-DEPTH" || e.code == super::inputs::PENDING || e.code == super::vol::LET_GO => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// What every statement about `f` in every piece of `sv` says, met (`field_statements`).
    fn fast_statements(&mut self, sv: &Rc<StructV>, f: Sym, span: Span) -> R<V> {
        // a field the library's provided part answers: its answer, when there is one, is the
        // field's value, as `field_statements` takes it; otherwise the written statements are
        for i in 0..sv.pieces.len() {
            if let Piece::Provided { name, op } = &sv.pieces[i] {
                if *name == f {
                    let op = *op;
                    if let Some(v) = self.provided_answer(op, sv, span)? {
                        return Ok(v);
                    }
                }
            }
        }
        let me = Rc::as_ptr(sv) as usize;
        let mut acc: Option<V> = None;
        // (what the pieces of each side of the struct's `:` say: a `:` is checked where two
        // pieces say something of the field, `check_refine`, which asks nothing more where
        // what all say has a value and the right side says one value)
        let mid = sv.refines.borrow().first().map(|r| r.mid);
        let mut saying = 0usize;
        let mut right_values = true;
        for i in 0..sv.pieces.len() {
            let Piece::Lit { lit, env, group, .. } = &sv.pieces[i] else { continue };
            let about = lit.shape.about(f);
            if about.is_empty() {
                continue;
            }
            saying += 1;
            let env2 = self.braces_scope(sv, env, group);
            let mut fg: Option<Rc<Group>> = None;
            for &si in about {
                let st = lit.stmts[si as usize].clone();
                self.working.push((me, Rc::as_ptr(&st) as usize));
                let n0 = self.cx.terms.len();
                let v = self.fast_statement(&st, &env2, &mut fg);
                if self.cx.terms.len() != n0 {
                    self.note_origin(n0, self.cx.terms.len(), &st, env);
                }
                self.working.pop();
                let v = v?;
                if mid.is_some_and(|m| i >= m) && !v.is_value() {
                    right_values = false;
                }
                acc = Some(match acc {
                    None => v,
                    Some(a) => self.meet(a, v, st.span)?,
                });
            }
        }
        let acc = acc.unwrap_or(V::Any);
        if mid.is_some() && saying >= 2 && (acc.is_never() || !right_values) {
            return back("a `:` to check");
        }
        Ok(acc)
    }

    /// One statement `name: e` of a piece, as `eval_def_in` works it out: braces written there
    /// by the evaluator, a set written with the library's names kept where it is written
    /// (`kept_set`), anything else by the interpreter.
    fn fast_statement(&mut self, st: &Rc<ast::Statement>, env: &Env, fg: &mut Option<Rc<Group>>) -> R<V> {
        self.fast_def(&st.right, env, st, fg)
    }

    /// `eval_def_in` of `e`, a part of the statement `st`: `S: e` as `S` and `e` met (`refine`),
    /// `e` read in the scope `S` makes (`refined_env`), braces made by the evaluator in the
    /// statement's group, a set written with the library's names kept where it is written.
    fn fast_def(&mut self, e: &ast::Expr, env: &Env, st: &Rc<ast::Statement>, fg: &mut Option<Rc<Group>>) -> R<V> {
        match &e.kind {
            ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => {
                let a = self.fast_def(left, env, st, fg)?;
                let env_b = self.refined_env(&a, right, env)?;
                let b = self.fast_def(right, &env_b, st, fg)?;
                self.refine(left, right, a, b, e.span)
            }
            ast::ExprKind::Struct { .. } => {
                let g = fg.get_or_insert_with(|| Rc::new(Group::default())).clone();
                self.eval_def_in(e, env, &g, Some(st))
            }
            _ if super::eval::set_form(e) => self.kept_set(e, env, st),
            _ => self.ieval(e, env),
        }
    }

    // ------------------------------------------------------------------ expressions

    /// The value of `e` in `env`: what `eval` gives, by the interpreter where it knows the
    /// expression, else by `eval`. One step of the budget each.
    pub(crate) fn ieval(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        // (in the tail of a field's one statement, `work_field`: a read left to the field's
        // loop tells its error here once it is worked out, `tail_post`)
        let tail = std::mem::take(&mut self.itail);
        // (a step, and a level deeper, as `eval` takes them: work that goes on without end
        // stops at the evaluator's depth, `E-DEPTH`, not at the interpreter's own limit)
        self.enter(e.span)?;
        let mut r = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || {
            self.itail = tail;
            self.ieval_inner(e, env)
        });
        self.leave();
        if tail {
            if let Some(req) = self.itail_req.as_mut() {
                req.spans.push(e.span);
                return r;
            }
        }
        if let Err(err) = &mut r {
            if err.code != BACK {
                self.tell_in_own_text(err, e.span);
            }
        }
        r
    }

    fn ieval_inner(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        use ast::ExprKind as K;
        let tail = std::mem::take(&mut self.itail);
        match &e.kind {
            K::Number(_) | K::Text(_) | K::Bool(_) | K::Any | K::Never | K::FieldName(_) => self.eval_inner(e, env, false),
            K::Name(n) => {
                let r = self.iname(n, env, 0);
                self.note_name(n, 0, env, &r);
                self.lint_copied_name(n, env);
                r
            }
            K::Outer { name, up } => {
                let r = self.iname(name, env, *up);
                self.note_name(name, *up, env, &r);
                r
            }
            K::Field { base, name } => {
                let b = if is_use(base) && self.frames_here() {
                    match self.ieval_use(base, env)? {
                        UseOut::Val(v) => v,
                        UseOut::Frame(fr) if tail => {
                            self.itail_req = Some(TailReq {
                                fr,
                                name: super::val::AstRef(name as *const ast::Name),
                                base: super::val::AstRef(&**base as *const ast::Expr),
                                lib: super::eval::in_library(env),
                                spans: smallvec::SmallVec::new(),
                            });
                            return Ok(V::Any);
                        }
                        UseOut::Frame(fr) => {
                            let r = self.read_frame(fr, name, env);
                            if let (Ok(v), false) = (&r, super::eval::in_library(env)) {
                                self.name_terms_of(v, &name.name, true);
                            }
                            return r.map_err(|e| if e.code == BACK { e } else { super::eval::read_error(e, base, name, false) });
                        }
                    }
                } else {
                    self.ieval(base, env)?
                };
                let is_failure = matches!(&b, V::Val(crate::value::Value::Tag(..)));
                let r = self.ifield_of(b, name, env);
                if let (Ok(v), false) = (&r, super::eval::in_library(env)) {
                    self.name_terms_of(v, &name.name, true);
                }
                r.map_err(|e| if e.code == BACK { e } else { super::eval::read_error(e, base, name, is_failure) })
            }
            K::Binary { op, left, right, .. }
                if !matches!(op, ast::BinOp::Both | ast::BinOp::Either | ast::BinOp::Or | ast::BinOp::And) =>
            {
                let a = self.ieval(left, env)?;
                let b = self.ieval(right, env)?;
                self.binary_op(e, op, left, right, a, b, env)
            }
            K::List { items, rest } => {
                let mut vs = Vec::with_capacity(items.len());
                for it in items {
                    vs.push(self.ieval(it, env)?);
                }
                let tail = match rest {
                    Some(r) => Some(self.ieval(r, env)?),
                    None => None,
                };
                Ok(self.make_list(vs, tail))
            }
            K::Neg(x) => {
                let v = self.ieval(x, env)?;
                self.negate(v, e.span)
            }
            K::Not(x) => {
                let v = self.ieval(x, env)?;
                self.not(v, e.span)
            }
            K::Match { subject, arms } if self.declare == 0 => self.imatch(subject, arms, env, e.span, tail),
            K::Index { base, index } => match self.irule_read(e, base, index, env, tail)? {
                Some(v) => Ok(v),
                None => self.eval(e, env),
            },
            K::Binary { op: ast::BinOp::Both, left, right, .. } if is_use(e) => self.iuse(e, left, right, env),
            _ => self.eval(e, env),
        }
    }

    /// `x op y` for two known values of one kind whose operator the language answers itself
    /// (two exact numbers, two texts, two ids compared for `==`), chosen by the kinds of the
    /// sides: the answer `binary_op` reaches for them (`arith_vals`, `compare_vals`), without
    /// the general path's steps (needing each side, a template's text, a written list, the
    /// side's kind asked again). Where a file adds a rule to the operator's table, or the
    /// answer is no value (a division by zero, said why), `None`: `binary_op` works it out.
    pub(crate) fn ivals_op(&mut self, op: ast::BinOp, x: &crate::value::Value, y: &crate::value::Value) -> Option<V> {
        use crate::value::Value as X;
        use ast::BinOp as B;
        let r = match (op, x, y) {
            (B::Add | B::Sub | B::Mul | B::Div | B::Rem, X::Num(_), X::Num(_)) => {
                if self.table_has_added_rules(super::opfields::arith_field(op)) {
                    return None;
                }
                self.arith_vals(op, x, y)
            }
            (B::Compare(c), X::Num(_), X::Num(_)) | (B::Compare(c), X::Str(_), X::Str(_)) => {
                if matches!(c, ast::Compare::Eq | ast::Compare::Ne) && self.table_has_added_rules("eq") {
                    return None;
                }
                self.compare_vals(c, x, y)
            }
            (B::Compare(c @ (ast::Compare::Eq | ast::Compare::Ne)), X::Tag(..), X::Tag(..)) => {
                if self.table_has_added_rules("eq") {
                    return None;
                }
                self.compare_vals(c, x, y)
            }
            _ => return None,
        };
        (!r.is_never()).then_some(r)
    }

    /// `R[{ a: x, b: y }]`, a member of a rule read at a struct key that writes each name its
    /// pattern makes (`R[{ a, b }]: …`) and nothing else: the field the rule writes of the rule
    /// as a definition (`RuleV::as_use`), narrowed with the key's braces, worked out as any use
    /// is (a frame of slots, a read in a field's tail left to its loop). The key's names are
    /// that use's fields, as the pattern makes them names of the key's fields; what the rule
    /// writes is seen from where the rule is written. `None` for any other read, which the
    /// evaluator makes (`rules.rs`).
    fn irule_read(&mut self, e: &ast::Expr, base: &ast::Expr, index: &ast::Expr, env: &Env, tail: bool) -> R<Option<V>> {
        let ast::ExprKind::Name(n) = &base.kind else { return Ok(None) };
        let ast::ExprKind::Struct { entries } = &index.kind else { return Ok(None) };
        // (the braces write plain fields, each once)
        let mut written: smallvec::SmallVec<[Sym; 8]> = smallvec::SmallVec::new();
        for en in entries {
            let ast::Entry::Statement(st) = en else { return Ok(None) };
            let Some(f) = st.left.as_name() else { return Ok(None) };
            if written.contains(&f.name) {
                return Ok(None);
            }
            written.push(f.name);
        }
        let mut narrowed = None;
        let meaning = self.meaning_narrowed(n, env, 0, &mut narrowed);
        if narrowed.is_some() || !matches!(meaning, Meaning::Def { .. }) {
            return Ok(None);
        }
        // (the name as a use's left reads it, `raw_top`: no copy of the definition)
        self.raw_top = true;
        let a = self.iname(n, env, 0);
        self.raw_top = false;
        let a = a?;
        let V::Struct(def) = &a else { return Ok(None) };
        let Some(r) = super::rules::rule_only(def) else { return Ok(None) };
        if r.provided.get().is_some() || r.whole.is_some() || r.fields || r.key_reads_braces {
            return Ok(None);
        }
        if r.key_layout.get().is_none() {
            let layout = self.key_layout(&r)?;
            let _ = r.key_layout.set(layout);
        }
        let Some(Some(layout)) = r.key_layout.get() else { return Ok(None) };
        // (each name the field it takes, and the braces write exactly those fields)
        if layout.len() != written.len()
            || !layout.iter().all(|(name, f)| name == f && written.iter().any(|w| w.as_str() == f.as_str()))
        {
            return Ok(None);
        }
        let Some((d, member)) = self.rule_as_use(&r, layout)? else { return Ok(None) };
        self.spend_step(e.span)?;
        let frame = self.frames_here();
        let out = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || self.iuse_on(&d, e, base, index, entries, env, frame))?;
        let fr = match out {
            UseOut::Val(v) => return self.ifield_of(v, &member, env).map(Some),
            UseOut::Frame(fr) => fr,
        };
        if tail {
            self.itail_req = Some(TailReq {
                fr,
                name: super::val::AstRef(&*member as *const ast::Name),
                base: super::val::AstRef(index as *const ast::Expr),
                lib: super::eval::in_library(env),
                spans: smallvec::SmallVec::new(),
            });
            return Ok(Some(V::Any));
        }
        self.read_frame(fr, &member, env).map(Some)
    }

    /// The rule `r` as a definition whose one field, named so that no program can write it, is
    /// what the rule writes, seen from where the rule is written (`RuleV::as_use`).
    fn rule_as_use(&mut self, r: &Rc<RuleV>, layout: &[(String, String)]) -> R<Option<(Rc<StructV>, Rc<ast::Name>)>> {
        if let Some(made) = r.as_use.get() {
            return Ok(made.clone());
        }
        let span = r.span;
        let member = Rc::new(ast::Name { name: Sym::from("[rule]".to_string()), span });
        let field = |name: &ast::Name, right: ast::Expr| {
            ast::Entry::statement(ast::Statement {
                left: ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(name.clone()), span }),
                right,
                span,
                doc: None,
            })
        };
        // (each name of the key a field of any value, given by the key's braces, then what
        // the rule writes; the steps a rule names, `match ({ a: …, b: … }) { { a, b } => … }`,
        // are fields beside it, read as the braces' fields read each other)
        let mut entries: Vec<ast::Entry> = layout
            .iter()
            .map(|(_, f)| field(&ast::Name { name: Sym::from(f.clone()), span }, ast::Expr { kind: ast::ExprKind::Any, span }))
            .collect();
        let (steps, result) = rule_steps(r.value.get(), layout);
        entries.extend(steps);
        entries.push(field(&member, result));
        let lit = Rc::new(ast::Expr { kind: ast::ExprKind::Struct { entries }, span });
        let ast::ExprKind::Struct { entries } = &lit.kind else { unreachable!("braces") };
        let made = match self.make_struct(&lit, entries, &r.env, None)? {
            V::Struct(d) => Some((d, member)),
            _ => None,
        };
        // (kept as long as the evaluator: its values are known by where their expressions are)
        self.rule_uses.push(lit);
        let _ = r.as_use.set(made.clone());
        Ok(made)
    }

    /// `D: { … }`, a use of a definition, made as `eval` makes it when the braces join the
    /// definition at once (`make_struct_on`, `def_with_braces`): `D`'s pieces, then the braces'
    /// piece. Anything else is made by `eval`.
    fn iuse(&mut self, e: &ast::Expr, left: &ast::Expr, right: &ast::Expr, env: &Env) -> R<V> {
        match self.iuse_or_frame(e, left, right, env, false)? {
            UseOut::Val(v) => Ok(v),
            UseOut::Frame(fr) => Ok(V::Struct(self.frame_struct(&fr))),
        }
    }

    /// `D: { … }` (`e`) as `ieval` works it out, a step spent on it, where the field `f` is
    /// read of it next (`K::Field`): a frame where it can be one (`iuse_or_frame`).
    fn ieval_use(&mut self, e: &ast::Expr, env: &Env) -> R<UseOut> {
        self.spend_step(e.span)?;
        let ast::ExprKind::Binary { left, right, .. } = &e.kind else { unreachable!("a use") };
        let mut r = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || self.iuse_or_frame(e, left, right, env, true));
        if let Err(err) = &mut r {
            if err.code != BACK {
                self.tell_in_own_text(err, e.span);
            }
        }
        r
    }

    /// `iuse`, made a frame (`UseFrame`) where `frame` asks for one and the use can be one
    /// (`frames_here`, a `Layout` for its definition and braces).
    fn iuse_or_frame(&mut self, e: &ast::Expr, left: &ast::Expr, right: &ast::Expr, env: &Env, frame: bool) -> R<UseOut> {
        let ast::ExprKind::Struct { entries } = &right.kind else { return self.eval(e, env).map(UseOut::Val) };
        let ast::ExprKind::Name(n) = &left.kind else { return self.eval(e, env).map(UseOut::Val) };
        // (the name as the left of `:` with braces on its right reads it, `raw_top`)
        self.spend_step(left.span)?;
        self.raw_top = true;
        let a = self.iname(n, env, 0);
        self.raw_top = false;
        let a = a?;
        self.note_name(n, 0, env, &Ok(a.clone()));
        self.lint_copied_name(n, env);
        let V::Struct(d) = &a else { return self.eval(e, env).map(UseOut::Val) };
        let d = d.clone();
        self.iuse_on(&d, e, left, right, entries, env, frame)
    }

    /// `iuse_or_frame` with the definition `d` found: the use of `d` with the braces `right`.
    #[allow(clippy::too_many_arguments)]
    fn iuse_on(&mut self, d: &Rc<StructV>, e: &ast::Expr, left: &ast::Expr, right: &ast::Expr, entries: &[ast::Entry], env: &Env, frame: bool) -> R<UseOut> {
        let a = V::Struct(d.clone());
        // a use of these braces with this definition made a frame before: what was found of
        // the two then (`Layout`), the rest made as below
        if frame && self.frames_here() {
            if let Some(lit) = self.lits.get(&(right as *const ast::Expr as usize)) {
                let k = (Rc::as_ptr(d) as usize, lit.key);
                if let Some((d2, Some(lay))) = self.frame_layouts.get(&k) {
                    if Rc::ptr_eq(d2, d) && lay.own_done.get() {
                        let (lit, lay, d) = (lit.clone(), lay.clone(), d.clone());
                        if self.thing_place(&d).is_none() {
                            // (as `refined_env`: the definition's fields, just around the braces)
                            let env_b = match &lay.refined {
                                Some(names) => push(env, Frame::Refined(names.clone())),
                                None => env.clone(),
                            };
                            self.rules_beside = false;
                            return self.make_frame(&d, lit, env_b, lay, left, e);
                        }
                    }
                }
            }
        }
        let env_b = self.refined_env(&a, right, env)?;
        let lit = self.lit(right, entries, &env_b)?;
        if !lit.copies.is_empty() || !lit.rules.is_empty() || !lit.whole.is_empty() {
            return self.eval(e, env).map(UseOut::Val);
        }
        let joins = match self.interp_joins.get(&lit.key) {
            Some((d2, j)) if Rc::ptr_eq(d2, d) => *j,
            _ => {
                let j = self.joins_braces(d, &lit)?;
                self.interp_joins.insert(lit.key, (d.clone(), j));
                j
            }
        };
        if !joins {
            return self.eval(e, env).map(UseOut::Val);
        }
        // (as `make_struct_on` makes the braces' one piece)
        self.rules_beside = false;
        if super::literals::file_of(&env_b) == Some(0) && self.unused.own_keys.insert(lit.key) {
            self.unused.own.push((lit.clone(), right.span));
        }
        let lay = if frame && self.frames_here() && self.thing_place(d).is_none() { self.layout(d, &lit) } else { None };
        let Some(lay) = lay else {
            let group: Rc<Group> = Rc::new(Group::default());
            group.set_names(lit.written.clone(), lit.syms.clone());
            let piece = Piece::Lit { lit, skip: Rc::new(Default::default()), env: env_b, group, copied: false };
            let d = d.clone();
            return self.def_with_braces(&d, vec![piece], left, e.span).map(UseOut::Val);
        };
        lay.own_done.set(true);
        let d = d.clone();
        self.make_frame(&d, lit, env_b, lay, left, e)
    }

    /// The use `D: { … }` (`e`) as a frame: `d` and the braces `lit` seen from `env_b`, as
    /// `def_with_braces` makes the use, its step spent here.
    fn make_frame(&mut self, d: &Rc<StructV>, lit: Rc<Lit>, env_b: Env, lay: Rc<Layout>, left: &ast::Expr, e: &ast::Expr) -> R<UseOut> {
        let braces = Piece::Lit { lit, skip: NO_SKIP.with(|s| s.clone()), env: env_b, group: lay.group.clone(), copied: false };
        self.spend_step(e.span)?;
        if !lay.noted.get() {
            let left_q = self.quoted_of(left);
            self.note_refine_pieces(&left_q, d, std::slice::from_ref(&braces));
            lay.noted.set(true);
        }
        let mut slots: Slots = Vec::with_capacity(lay.names.len());
        slots.resize_with(lay.names.len(), || FSlot::Empty);
        let fr = Rc::new(UseFrame {
            d: d.clone(),
            braces,
            lay,
            slots: std::cell::RefCell::new(slots),
            sv: std::cell::RefCell::new(None),
            scopes: Default::default(),
            state: std::cell::Cell::new(0),
            check_at: std::cell::Cell::new(0),
            keyed: std::cell::Cell::new(false),
            left: super::val::AstRef(left as *const ast::Expr),
            span: e.span,
        });
        // (kept in the record of frames made, which is cut to those alive each time it grows
        // to twice what was alive after the last cut)
        let (rec, mark) = &mut self.frames_made;
        rec.push(Rc::downgrade(&fr));
        if rec.len() >= (2 * *mark).max(1 << 14) {
            rec.retain(|w| w.strong_count() > 0);
            *mark = rec.len();
        }
        Ok(UseOut::Frame(fr))
    }

    /// A name, read: a field of a struct the interpreter works out by it, anything else as
    /// `lookup` reads it.
    fn iname(&mut self, name: &ast::Name, env: &Env, up: u32) -> R<V> {
        let raw = std::mem::take(&mut self.raw_top);
        let mut narrowed = None;
        let meaning = self.meaning_narrowed(name, env, up, &mut narrowed);
        if narrowed.is_none() {
            match &meaning {
                // (the name read is noted as `lookup_meaning` notes it: where a field read
                // while it is being worked out was asked from, `self_reads`)
                Meaning::Field(this) if self.fast_struct(this) => {
                    let this = this.clone();
                    self.note_read_of(&this, &name.name);
                    self.name_reads.push(name as *const ast::Name);
                    let r = self.fast_field(&this, name.name, name.span);
                    self.name_reads.pop();
                    return r.map(V::read);
                }
                Meaning::Slot(fr) => {
                    let fr = fr.clone();
                    self.note_read_frame(&fr, name.name);
                    self.name_reads.push(name as *const ast::Name);
                    let r = self.frame_field(&fr, name.name, name.span);
                    self.name_reads.pop();
                    return r.map(V::read);
                }
                _ => {}
            }
        }
        self.lookup_meaning(name, env, up, raw, meaning, narrowed).map(V::read)
    }

    /// `match subject { … }` (`eval_match`), for a subject that is one value: its arms tried
    /// top to bottom, the first that fits taken, as the plain way takes it. A subject that is
    /// not one value is matched by the evaluator.
    fn imatch(&mut self, subject: &ast::Expr, arms: &[ast::Arm], env: &Env, span: Span, tail: bool) -> R<V> {
        use ast::PatternKind as P;
        let sv = self.ieval(subject, env)?;
        let sv = match sv {
            V::Struct(s) if !super::templates::is_template(&s) && self.fast_struct(&s) => V::Struct(self.fast_needed(s, subject.span)?),
            v @ V::Val(_) => v,
            // (a list that is a set of many, `[Str, ..[Str; _]]`: matched by the evaluator, as
            // any set; asked before anything is worked out for its arms)
            v @ V::List(_) if !v.is_value() => return self.match_value(v, subject, arms, env, span, false),
            v @ (V::Struct(_) | V::List(_) | V::Gen(..)) if !super::templates::text_template(&v) => self.need(v, subject.span)?,
            other => return self.match_value(other, subject, arms, env, span, false),
        };
        if !matches!(sv, V::Val(_) | V::Struct(_) | V::List(_) | V::Gen(..)) {
            return back("a subject that is not one value");
        }
        // (which arms are only a new name, as the evaluator asks it of each: a name read is a
        // test)
        let mut defaults = smallvec::SmallVec::<[bool; 8]>::new();
        for a in arms {
            defaults.push(match &a.pattern.kind {
                P::Any => true,
                P::Name(n) => {
                    let new = !self.pattern_reads(&n.name, env)?;
                    if new && !self.expr_free(&a.result).contains(n.name.as_str()) {
                        self.lint_new_slip(n, env);
                    }
                    new
                }
                _ => false,
            });
        }
        let mut taken: Option<(usize, Vec<(Sym, V)>)> = None;
        for (i, a) in arms.iter().enumerate() {
            if defaults[i] {
                let binds = match &a.pattern.kind {
                    P::Name(n) => vec![(n.name, sv.clone())],
                    _ => vec![],
                };
                taken = Some((i, binds));
                break;
            }
            // (a literal against a scalar of its kind: equal or not)
            if let (V::Val(x), P::Test(t)) = (&sv, &a.pattern.kind) {
                if let Some(V::Val(y)) = self.literal_now(t, env)? {
                    if std::mem::discriminant(x) == std::mem::discriminant(&y) && !matches!(x, crate::value::Value::F64(_) | crate::value::Value::F32(_)) {
                        if super::ops::same_value(x, &y) {
                            taken = Some((i, vec![]));
                            break;
                        }
                        continue;
                    }
                }
            }
            let mut scratch = Vec::new();
            let f = self.walk(&sv, &a.pattern, env, &mut scratch, true)?;
            let f = self.repeated_names_fit(f, &scratch, a.span)?;
            match f {
                Fit::Yes => {
                    taken = Some((i, scratch));
                    break;
                }
                Fit::No => continue,
                other => {
                    if why_on() {
                        let t = self.set_text(&sv, 0);
                        eprintln!("INTERP-ARM {:?} subject {} pattern at line {}", std::mem::discriminant(&other), t.chars().take(120).collect::<String>(), super::eval::line_of(a.span));
                    }
                    return back("an arm decided as the program runs");
                }
            }
        }
        let Some((y, binds)) = taken else { return back("no arm fits") };
        // the arm taken is noted as taken where the evaluator notes it (`W-ARM-NEVER`)
        if self.in_own_file(env) {
            self.note_arm_taken(arms, span, y);
        }
        if !self.arm_known.is_empty() {
            return back("an arm with facts");
        }
        let arm = &arms[y];
        let env2 = if binds.is_empty() {
            env.clone()
        } else {
            let mut m: Locals = Locals::default();
            for (n, v) in binds {
                let v = match m.remove(&n) {
                    Some(old) => self.meet(old, v, arm.span)?,
                    None => v,
                };
                m.insert(n, v);
            }
            push(env, Frame::Local(m))
        };
        self.note_never_arm(arm);
        self.itail = tail;
        self.ieval(&arm.result, &env2)
    }

    /// The arm `y` of a `match` of the program's own file taken on one value: noted as the
    /// evaluator notes it (`eval_match`'s lint of arms never taken), every arm above it not.
    fn note_arm_taken(&mut self, arms: &[ast::Arm], span: Span, y: usize) {
        // (noted already: noting it again changes nothing)
        if !self.arm_noted.insert((arms.as_ptr() as usize, y)) {
            return;
        }
        let n = arms.len();
        let ranges = match self.arm_ranges.get(&(arms.as_ptr() as usize)) {
            Some(r) if r.len() == n => r.clone(),
            _ => {
                let start = span.byte_range().start;
                let r: Rc<[Option<(usize, usize)>]> = arms
                    .iter()
                    .map(|a| {
                        let at = a.span.byte_range();
                        (at.start != start).then_some((at.start, at.end))
                    })
                    .collect();
                self.arm_ranges.insert(arms.as_ptr() as usize, r.clone());
                r
            }
        };
        for (i, range) in ranges.iter().enumerate() {
            let Some(key) = *range else { continue };
            if self.rest_arms.get(&key).is_some_and(|e| e.1) {
                continue;
            }
            let e = self
                .rest_arms
                .entry(key)
                .or_insert_with(|| (false, false, super::Error::new("W-ARM-NEVER", arms[i].span, String::new())));
            e.1 |= i == y;
        }
    }
}

// ---------------------------------------------------------------------- frames of slots

/// The slots of a frame.
pub type Slots = Vec<FSlot>;

/// A field of a use worked out as a frame (`UseFrame::slots`): as a struct's memo keeps it
/// (`Slot`), for the plain way to read alone.
pub enum FSlot {
    Empty,
    /// Being worked out; its work began in the way to read `prefix` (`MKey::prefix`).
    Busy(u8),
    Done(V),
    Failed(Rc<super::Error>),
}

/// What every use `(D: { … })` of one definition with the same braces has in common: the
/// fields, each with the statements about it in each piece, worked out once (`Ev::layout`).
pub struct Layout {
    /// Every field, each once, in slot order.
    pub names: Vec<Sym>,
    /// For each field, the statements about it: (the piece, the statement in its literal).
    pub about: Vec<smallvec::SmallVec<[(u16, u32); 2]>>,
    /// The fields in the order a check works them out (`struct_fields`: by their text).
    pub sorted: Vec<Sym>,
    /// The literals, sorted, each once: what the check of a use is known by (`checking`).
    pub keys: super::eval::CheckKeys,
    /// The names of the braces: one group for every use of them (no use adds a name: no copy).
    pub group: Rc<Group>,
    /// The definition whose twins are counted (`twin_def`): its first literal, when none of
    /// them writes an `id`.
    pub twin_def: Option<usize>,
    /// Whether the braces mention their place in every use (`mentions_place`): a name they
    /// read is a field of the definition (the `Refined` scope just around them), or they
    /// write an `id`. Such a use is never the same set wherever it is made
    /// (`definition_key`).
    pub braces_mention: bool,
    /// Whether the meet of the definition with these braces is noted for the lint of fields
    /// added (`note_refine_pieces`): it notes each pair of literals once, so once is enough.
    noted: std::cell::Cell<bool>,
    /// Whether a use of these braces was made the long way once (`iuse_or_frame`): what it
    /// notes of them for the lints is noted (`own_keys`).
    own_done: std::cell::Cell<bool>,
    /// The definition's fields, the names just around the braces (`refined_env`).
    refined: Option<Rc<std::collections::BTreeSet<String>>>,
    index: Option<FastMap<Sym, u32>>,
}

impl Layout {
    #[inline]
    pub fn slot(&self, f: Sym) -> Option<usize> {
        match &self.index {
            Some(m) => m.get(&f).map(|k| *k as usize),
            None => self.names.iter().position(|x| *x == f),
        }
    }
}

/// A use of a definition, `(D: { a: x }).f`, as the value interpreter works it out (DESIGN_OPTIMIZER
/// §12.8): `D`'s pieces and the braces', each field a slot, read through the scopes of its
/// pieces (`Frame::Slots`). It is the value `D: { … }` makes, kept so until something needs it
/// as a struct (`Ev::frame_struct`): then the struct is made with the same pieces, its memo
/// given what the slots hold, and from then on the struct is where its fields are kept.
pub struct UseFrame {
    pub d: Rc<StructV>,
    /// The braces' piece (`Piece::Lit`), seen from the scope around them.
    pub braces: Piece,
    pub lay: Rc<Layout>,
    pub slots: std::cell::RefCell<Slots>,
    /// The use as a struct, once made.
    pub sv: std::cell::RefCell<Option<Rc<StructV>>>,
    /// The scope each piece's statements are read in (`Frame::Slots`), once made: not held
    /// (the scope holds the frame).
    scopes: std::cell::RefCell<smallvec::SmallVec<[std::rc::Weak<EnvNode>; 3]>>,
    /// Whether it is checked to have a value (`struct_state`): 0 not yet, 1 being checked, 2 yes.
    pub state: std::cell::Cell<u8>,
    /// Where it is in `checking_structs` while it is being checked.
    check_at: std::cell::Cell<usize>,
    /// Whether it was looked for among the values needed before (`twins.rs`).
    keyed: std::cell::Cell<bool>,
    /// `D` as written, and where the use is (the struct made of it says so, `Refine`).
    left: super::val::AstRef<ast::Expr>,
    span: Span,
}

impl Drop for UseFrame {
    /// (a chain of uses each read in the braces of the one before, a count down of 100,000,
    /// is let go of in a loop, as a chain of structs is: `val.rs`, `let_go_of`)
    fn drop(&mut self) {
        let none = NO_NAME.with(|n| *n);
        let braces = std::mem::replace(&mut self.braces, Piece::Given { name: none, val: V::Never });
        let values: Vec<V> = std::mem::take(self.slots.get_mut())
            .into_iter()
            .filter_map(|s| match s {
                FSlot::Done(v) => Some(v),
                _ => None,
            })
            .collect();
        super::val::let_go_of(vec![braces], values);
    }
}

impl UseFrame {
    /// The use as a struct, when it was made one.
    pub fn made(&self) -> Option<Rc<StructV>> {
        self.sv.borrow().clone()
    }
    /// What it holds that the event runtime's walk follows (`vol.rs`).
    pub fn held(&self) -> Vec<V> {
        let mut out = vec![V::Struct(self.d.clone())];
        if let Some(sv) = self.made() {
            out.push(V::Struct(sv));
        }
        for s in self.slots.borrow().iter() {
            if let FSlot::Done(v) = s {
                out.push(v.clone());
            }
        }
        out
    }
    /// What it is known by in the evaluator's stacks of fields being worked out: its struct,
    /// once made, else itself.
    fn ident(&self) -> *const StructV {
        match &*self.sv.borrow() {
            Some(s) => Rc::as_ptr(s),
            None => self as *const UseFrame as *const StructV,
        }
    }
    fn piece(&self, i: usize) -> &Piece {
        let n = self.d.pieces.len();
        if i < n { &self.d.pieces[i] } else { &self.braces }
    }
    /// What the evaluator does when it is let go of: its slots let go of, busy or not.
    pub fn forget_all(&self) {
        if let Ok(mut slots) = self.slots.try_borrow_mut() {
            let values: Vec<V> = slots
                .iter_mut()
                .filter_map(|s| match std::mem::replace(s, FSlot::Empty) {
                    FSlot::Done(v) => Some(v),
                    _ => None,
                })
                .collect();
            drop(slots);
            super::val::let_go_of(Vec::new(), values);
        }
    }
    /// What a collector that found it reached by nothing in use does (`collect.rs`): its
    /// slots let go of, as a struct's memo is (worked out again if read).
    pub fn forget(&self) {
        if let Ok(mut slots) = self.slots.try_borrow_mut() {
            if slots.iter().any(|s| matches!(s, FSlot::Busy(_))) || self.state.get() == 1 {
                return;
            }
            // (a slot that is plain data is kept, as a struct's memo keeps it: `collect.rs`)
            let taken: Vec<FSlot> = slots
                .iter_mut()
                .filter(|s| !matches!(s, FSlot::Done(v) if super::collect::plain_data(v)))
                .map(|s| std::mem::replace(s, FSlot::Empty))
                .collect();
            drop(slots);
            drop(taken);
        }
    }
}

thread_local! {
    /// The struct `checking_structs` holds for a use being checked as a frame, until it is
    /// made a struct: none of its pieces is a copy and it stands for no term, as a frame.
    static NO_STRUCT: Rc<StructV> = Rc::new(StructV {
        pieces: Vec::new(),
        inst: std::cell::Cell::new(None),
        memo: std::cell::RefCell::new(Memo::default()),
        state: std::cell::RefCell::new(None),
        twin: std::cell::RefCell::new(None),
        keyed: std::cell::Cell::new(false),
        keyless: std::cell::Cell::new(false),
        has_key: std::cell::Cell::new(false),
        forgotten: std::cell::Cell::new(false),
        refines: std::cell::RefCell::new(Vec::new()),
        place: std::cell::RefCell::new(None),
        rare: std::cell::RefCell::new(None),
    });
    /// The name of nothing, for a frame being let go of.
    static NO_NAME: Sym = Sym::new("");
    /// No field left to a copy (every frame's braces).
    static NO_SKIP: Rc<std::collections::BTreeSet<String>> = Rc::new(Default::default());
}

impl Ev {
    /// Whether a use read here may be worked out as a frame: the plain way, nothing forgotten
    /// after an arm (`forgetting_after`).
    fn frames_here(&self) -> bool {
        self.interp_here() && self.arm_scopes == 0 && self.frames_on
    }

    /// The layout of the uses of `d` with the braces `lit`, kept by the two; `None` when such a
    /// use is not worked out as a frame: a piece that is not a literal of plain statements, a
    /// piece written inside the braces of a member that is the struct itself.
    fn layout(&mut self, d: &Rc<StructV>, lit: &Rc<Lit>) -> Option<Rc<Layout>> {
        let k = (Rc::as_ptr(d) as usize, lit.key);
        if let Some((d2, l)) = self.frame_layouts.get(&k) {
            if Rc::ptr_eq(d2, d) {
                return l.clone();
            }
        }
        let l = self.make_layout(d, lit).map(Rc::new);
        self.frame_layouts.insert(k, (d.clone(), l.clone()));
        l
    }

    fn make_layout(&mut self, d: &Rc<StructV>, lit: &Rc<Lit>) -> Option<Layout> {
        if !self.plain_lit(lit) || d.pieces.len() >= u16::MAX as usize {
            return None;
        }
        let mut lits: Vec<Rc<Lit>> = Vec::new();
        for p in &d.pieces {
            match p {
                Piece::Lit { lit, skip, copied: false, group, .. } if skip.is_empty() && group.around.borrow().is_none() => {
                    if !self.plain_lit(lit) {
                        return None;
                    }
                    lits.push(lit.clone());
                }
                _ => return None,
            }
        }
        lits.push(lit.clone());
        let mut names: Vec<Sym> = Vec::new();
        let mut about: Vec<smallvec::SmallVec<[(u16, u32); 2]>> = Vec::new();
        for (pi, l) in lits.iter().enumerate() {
            for (ni, n) in l.shape.names.iter().enumerate() {
                let k = match names.iter().position(|x| x == n) {
                    Some(k) => k,
                    None => {
                        names.push(*n);
                        about.push(smallvec::SmallVec::new());
                        names.len() - 1
                    }
                };
                for &si in &l.shape.about[ni] {
                    about[k].push((pi as u16, si));
                }
            }
        }
        let mut sorted = names.clone();
        sorted.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        let mut keys: super::eval::CheckKeys = lits.iter().map(|l| l.key).collect();
        keys.sort_unstable();
        keys.dedup();
        let group: Rc<Group> = Rc::new(Group::default());
        group.set_names(lit.written.clone(), lit.syms.clone());
        let twin_def = if lits.iter().any(|l| self.lit_writes_id(l)) { None } else { lits.first().map(|l| l.key) };
        let index = (names.len() > 12).then(|| names.iter().enumerate().map(|(k, n)| (*n, k as u32)).collect());
        let braces_mention = self.writes_place_id(lit) || {
            let free = self.lit_free(lit);
            let d_names = d.fields();
            free.iter().any(|n| d_names.contains(n))
        };
        let refined = Some(Rc::new(d.fields())).filter(|n| !n.is_empty());
        Some(Layout {
            names,
            about,
            sorted,
            keys,
            group,
            twin_def,
            braces_mention,
            noted: std::cell::Cell::new(false),
            own_done: std::cell::Cell::new(false),
            refined,
            index,
        })
    }

    /// The program read the field `f` of the use `fr` (`note_read_of`).
    pub(crate) fn note_read_frame(&mut self, fr: &UseFrame, f: Sym) {
        self.note_read_pieces(&fr.d.pieces, std::slice::from_ref(&fr.braces), f);
    }

    /// The use as a struct: made the first time it is asked (as `def_with_braces` makes it,
    /// its step spent where the use was made), its memo given what its slots hold, its check
    /// and its place among the fields being worked out its own. From then on its fields are
    /// kept in the struct.
    pub(crate) fn frame_struct(&mut self, fr: &Rc<UseFrame>) -> Rc<StructV> {
        if let Some(sv) = fr.made() {
            return sv;
        }
        let d = &fr.d;
        let mid = d.pieces.len();
        let mut pieces = Vec::with_capacity(mid + 1);
        pieces.extend(d.pieces.iter().cloned());
        pieces.push(fr.braces.clone());
        let end = pieces.len();
        let m = StructV::new(pieces, None, &self.made);
        let left_q = self.quoted_of(fr.left.get());
        let right = self.key_of(None, "`{ … }`");
        m.refines.borrow_mut().push(super::val::Refine { start: 0, mid, end, left: left_q, at: fr.span, braces: true, right });
        {
            let slots = fr.slots.borrow();
            let mut memo = m.memo.borrow_mut();
            for (k, s) in slots.iter().enumerate() {
                let f = fr.lay.names[k];
                match s {
                    FSlot::Empty => {}
                    FSlot::Busy(p) => {
                        memo.insert(MKey::new(*p, f), Slot::Busy);
                    }
                    FSlot::Done(v) => {
                        memo.insert(MKey::plain(f), Slot::Done(v.clone()));
                    }
                    FSlot::Failed(e) => {
                        memo.insert(MKey::plain(f), Slot::Failed(Box::new((**e).clone())));
                    }
                }
            }
        }
        match fr.state.get() {
            1 => {
                *m.state.borrow_mut() = Some(Slot::Busy);
                if let Some(s) = self.checking_structs.get_mut(fr.check_at.get()) {
                    *s = m.clone();
                }
            }
            2 => *m.state.borrow_mut() = Some(Slot::Done(V::Any)),
            _ => {}
        }
        m.keyed.set(fr.keyed.get());
        // (what it was known by in the stacks of work under way is now the struct: only a use
        // some of whose work is under way is in them)
        let (old, new) = (fr.ident(), Rc::as_ptr(&m));
        let under_way = fr.state.get() == 1 || fr.slots.borrow().iter().any(|s| matches!(s, FSlot::Busy(_)));
        for x in self.fields_working.iter_mut().filter(|_| under_way) {
            if x.0 == old {
                x.0 = new;
            }
        }
        for x in self.outer_stack.iter_mut().filter(|_| under_way) {
            if x.0 == old {
                x.0 = new;
            }
        }
        for x in self.busy_hits.iter_mut().filter(|_| under_way) {
            if x.0 == old {
                x.0 = new;
            }
        }
        for x in self.working.iter_mut().filter(|_| under_way) {
            if x.0 == old as usize {
                x.0 = new as usize;
            }
        }
        *fr.sv.borrow_mut() = Some(m.clone());
        m
    }

    /// The scope the statements of the piece `i` of `fr` are read in.
    fn frame_scope(&mut self, fr: &Rc<UseFrame>, i: usize) -> Env {
        if let Some(w) = fr.scopes.borrow().get(i) {
            if let Some(e) = w.upgrade() {
                return e;
            }
        }
        let Piece::Lit { env, group, .. } = fr.piece(i) else { unreachable!("a frame's pieces are literals") };
        let e = push(env, Frame::Slots { group: group.clone(), fr: fr.clone() });
        let mut sc = fr.scopes.borrow_mut();
        while sc.len() <= i {
            sc.push(std::rc::Weak::new());
        }
        sc[i] = Rc::downgrade(&e);
        e
    }

    /// `fr` where it is needed, its twin first (`twin`): `Some` the struct to read where the
    /// use was made a struct to look for one (its definition is keyed now, `TwinCount`).
    fn frame_twin(&mut self, fr: &Rc<UseFrame>, span: Span) -> R<Option<Rc<StructV>>> {
        if let Some(sv) = fr.made() {
            return self.twin(sv, span).map(Some);
        }
        if self.interp_no_twins || fr.keyed.get() || fr.state.get() != 0 {
            return Ok(None);
        }
        fr.keyed.set(true);
        // (as `twin_def`: in the plain way, and the use has no place)
        let def = if self.tail_mode() { fr.lay.twin_def } else { None };
        if let Some(d) = def {
            if !self.twin_counts.entry(d).or_default().keys() {
                return Ok(None);
            }
        }
        let sv = self.frame_struct(fr);
        self.twin_keyed(sv, def, span).map(Some)
    }

    /// `fast_need` of a use worked out as a frame.
    fn frame_need(&mut self, fr: &Rc<UseFrame>, span: Span) -> R<()> {
        if let Some(sv) = fr.made() {
            return self.fast_need(&sv, span);
        }
        if fr.state.get() != 0 {
            return Ok(());
        }
        if fr.slots.borrow().iter().any(|s| matches!(s, FSlot::Busy(_))) {
            return Ok(());
        }
        // (braces that read a field of the definition mention their place in every use)
        let def_key = if fr.lay.braces_mention { None } else { self.definition_key_of(&fr.d.pieces, std::slice::from_ref(&fr.braces)) };
        if let Some(k) = &def_key {
            if let Some(found) = self.strict_memo.get(k) {
                return if found.is_none() { Ok(()) } else { back("its definition is empty") };
            }
        }
        let keys = fr.lay.keys.clone();
        if self.checking.len() >= super::strict::MAX_NEST || self.checking.contains(&keys) {
            return Ok(());
        }
        fr.state.set(1);
        fr.check_at.set(self.checking_structs.len());
        self.checking.push(keys);
        self.checking_structs.push(NO_STRUCT.with(|s| s.clone()));
        self.choosing += 1;
        let r = self.frame_check(fr, span);
        self.choosing -= 1;
        self.checking_structs.pop();
        self.checking.pop();
        // (made a struct meanwhile: its state is the struct's)
        let made = fr.made();
        let reset = |fr: &UseFrame| {
            fr.state.set(0);
            if let Some(sv) = &made {
                *sv.state.borrow_mut() = None;
            }
        };
        if let Err(e) = r {
            reset(fr);
            return Err(e);
        }
        if !self.keeps() {
            reset(fr);
            return Ok(());
        }
        if let Some(k) = def_key {
            self.strict_memo.insert(k, None);
        }
        fr.state.set(2);
        if let Some(sv) = &made {
            *sv.state.borrow_mut() = Some(Slot::Done(V::Any));
        }
        Ok(())
    }

    fn frame_check(&mut self, fr: &Rc<UseFrame>, span: Span) -> R<()> {
        let lay = fr.lay.clone();
        for &f in lay.sorted.iter() {
            let hits = self.busy_hits.len();
            self.outer_depth += 1;
            let at = self.outer_stack.len();
            self.outer_stack.push((fr.ident(), self.fields_working.len()));
            let r = self.frame_field(fr, f, span);
            self.outer_stack.truncate(at);
            self.outer_depth -= 1;
            let me = fr.ident();
            let outer = self.busy_hits[hits.min(self.busy_hits.len())..].iter().any(|(p, _)| *p != me);
            if self.outer_depth == 0 {
                self.busy_hits.clear();
            }
            if outer {
                return back("outer");
            }
            let r = r.and_then(|v| self.value_state(&v, span));
            match r {
                Ok(State::Full) => {}
                Ok(_) => return back("empty"),
                Err(e) if e.code == BACK => return Err(e),
                Err(e) if e.code == "E-UNSUPPORTED" || e.code == "E-DEPTH" || e.code == super::inputs::PENDING || e.code == super::vol::LET_GO => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The field `f` of a use read by the evaluator (a name in its braces, `lookup_meaning`):
    /// by the interpreter where it may work, else (or where it gives the field back) as the
    /// evaluator reads the field of the use made a struct. Never gives back.
    pub(crate) fn frame_field_general(&mut self, fr: &Rc<UseFrame>, f: Sym, span: Span) -> R<V> {
        if self.interp_here() {
            match self.frame_field(fr, f, span) {
                Err(e) if e.code == BACK => {}
                r => return r,
            }
        }
        let sv = self.frame_struct(fr);
        self.field(&sv, f.as_str(), span)
    }

    /// What every statement about the field in slot `k` of `fr` says, met (`fast_statements`).
    fn frame_statements(&mut self, fr: &Rc<UseFrame>, k: usize, span: Span) -> R<V> {
        let _ = span;
        let mut acc: Option<V> = None;
        let mid = fr.d.pieces.len();
        let mut saying = 0usize;
        let mut right_values = true;
        let lay = fr.lay.clone();
        let mut last = usize::MAX;
        let mut fg: Option<Rc<Group>> = None;
        let mut env2: Option<Env> = None;
        for &(pi, si) in lay.about[k].iter() {
            let i = pi as usize;
            if i != last {
                last = i;
                saying += 1;
                fg = None;
                env2 = Some(self.frame_scope(fr, i));
            }
            let Piece::Lit { lit, env, .. } = fr.piece(i) else { continue };
            let (lit, env) = (lit.clone(), env.clone());
            let st = lit.stmts[si as usize].clone();
            let me = fr.ident() as usize;
            self.working.push((me, Rc::as_ptr(&st) as usize));
            let n0 = self.cx.terms.len();
            let v = self.fast_statement(&st, env2.as_ref().expect("a scope"), &mut fg);
            if self.cx.terms.len() != n0 {
                self.note_origin(n0, self.cx.terms.len(), &st, &env);
            }
            self.working.pop();
            let v = v?;
            if i >= mid && !v.is_value() {
                right_values = false;
            }
            acc = Some(match acc {
                None => v,
                Some(a) => self.meet(a, v, st.span)?,
            });
        }
        let acc = acc.unwrap_or(V::Any);
        if saying >= 2 && (acc.is_never() || !right_values) {
            return back("a `:` to check");
        }
        Ok(acc)
    }
}

// ---------------------------------------------------------------------- a field's work, in a loop

/// What a field's work is about: a use worked out as a frame, or a struct.
#[derive(Clone)]
enum Unit {
    F(Rc<UseFrame>),
    S(Rc<StructV>),
}

/// A field whose work was begun (`unit_begin`): what its end (`unit_end`) needs.
struct Begun {
    /// its slot (a frame's)
    k: usize,
    f: Sym,
    /// the way to read its work began in (`memo_prefix`)
    prefix: u8,
    tests_before: u64,
    rust_before: u64,
    hits: usize,
    /// how many `active` it pushed
    pushed: usize,
}

/// A read left in the tail of the one statement of a field (`(D: { … }).f`, in an arm), for the
/// field's work to go on with in its loop (`work_field`), not one level deeper on the Rust
/// stack: the use, made a frame, the name read, and what the read's expression and the
/// expressions around it in the statement do with its value once it is worked out.
pub(crate) struct TailReq {
    fr: Rc<UseFrame>,
    name: super::val::AstRef<ast::Name>,
    base: super::val::AstRef<ast::Expr>,
    /// Whether the read is written in the library.
    lib: bool,
    /// Where each expression the read is in the tail of is written, innermost first: each
    /// tells an error in the program's own text (`ieval`).
    spans: smallvec::SmallVec<[Span; 4]>,
}

/// One field of a chain of reads in the tail of a field (`work_field`), waiting for the value
/// of the read its statement left.
struct Level {
    u: Unit,
    b: Begun,
    st: Rc<ast::Statement>,
    /// the terms there were when the statement's work began, and the scope of its piece
    n0: usize,
    penv: Env,
    req: TailReq,
    /// `S` of a statement `name: S: e` whose `e` left the read: met with its value after.
    set: Option<(V, super::val::AstRef<ast::Expr>)>,
}

/// What `read_pre` found: the field to work out next, or the read's value.
enum Pre {
    Go(Unit, Sym),
    Done(R<V>),
}

impl Ev {
    /// The field `f` of a struct the interpreter works out (`fast_struct`): kept in its memo
    /// as `field_begin` and `field_end` keep it, worked out from its statements in each piece
    /// (`field_statements`) with the interpreter.
    pub(crate) fn fast_field(&mut self, sv: &Rc<StructV>, f: Sym, span: Span) -> R<V> {
        self.work_field(Unit::S(sv.clone()), f, span)
    }

    /// The field `f` of a use worked out as a frame (`fast_field`).
    pub(crate) fn frame_field(&mut self, fr: &Rc<UseFrame>, f: Sym, span: Span) -> R<V> {
        self.work_field(Unit::F(fr.clone()), f, span)
    }

    /// `fr.f`, read where the use was written: needed (its twin, its check), then its field.
    fn read_frame(&mut self, fr: Rc<UseFrame>, name: &ast::Name, env: &Env) -> R<V> {
        match self.read_pre(&fr, name, super::eval::in_library(env)) {
            Pre::Done(r) => r,
            Pre::Go(u, f) => {
                let r = self.work_field(u, f, name.span);
                self.read_post(&fr, name, r)
            }
        }
    }

    /// The start of the read `fr.name` (`read_frame`): the use needed, its twin looked for
    /// first; `Go` the field to work out (then `read_post`), or the read's value.
    fn read_pre(&mut self, fr: &Rc<UseFrame>, name: &ast::Name, lib: bool) -> Pre {
        if !lib {
            self.note_read_frame(fr, name.name);
        }
        let f = name.name;
        if fr.lay.slot(f).is_none() || f == "len" {
            let sv = self.frame_struct(fr);
            return Pre::Done(self.get_field(V::Struct(sv), &name.name, name.span));
        }
        self.interp_stats[0] += 1;
        if self.interp_level >= MAX_LEVEL {
            self.interp_stats[1] += 1;
            let sv = self.frame_struct(fr);
            return Pre::Done(self.read_struct_field(sv, &name.name, name.span).map(V::read));
        }
        self.interp_level += 1;
        let r = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || -> R<Unit> {
            match self.frame_twin(fr, name.span)? {
                Some(t) => {
                    if !self.fast_struct(&t) {
                        return back("its twin is not plain");
                    }
                    self.fast_need(&t, name.span)?;
                    Ok(Unit::S(t))
                }
                None => {
                    self.frame_need(fr, name.span)?;
                    Ok(Unit::F(fr.clone()))
                }
            }
        });
        match r {
            Ok(u) => Pre::Go(u, f),
            Err(e) => Pre::Done(self.read_post(fr, name, Err(e))),
        }
    }

    /// The end of the read `fr.name` begun by `read_pre`, `r` the field's value: given back to
    /// the evaluator where the interpreter could not finish it.
    fn read_post(&mut self, fr: &Rc<UseFrame>, name: &ast::Name, r: R<V>) -> R<V> {
        self.interp_level -= 1;
        match r {
            Ok(v) => Ok(v.read()),
            Err(e) if e.code == BACK => {
                self.interp_stats[1] += 1;
                if why_on() {
                    eprintln!("INTERP-BACK {} {} at line {} `{}`", e.code, e.message.chars().take(80).collect::<String>(), super::eval::line_of(name.span), name.name);
                }
                let sv = self.frame_struct(fr);
                let twin = sv.twin.borrow().clone();
                let sv = twin.unwrap_or(sv);
                self.read_struct_field(sv, &name.name, name.span).map(V::read)
            }
            Err(e) => Err(e),
        }
    }

    /// What the read's expression (`K::Field`) and the expressions it is in the tail of
    /// (`ieval`) do with the value of a read left to the loop.
    fn tail_post(&mut self, req: &TailReq, r: R<V>) -> R<V> {
        let name = req.name.get();
        if let (Ok(v), false) = (&r, req.lib) {
            self.name_terms_of(v, &name.name, true);
        }
        let mut r = r.map_err(|e| if e.code == BACK { e } else { super::eval::read_error(e, req.base.get(), name, false) });
        if let Err(err) = &mut r {
            if err.code != BACK {
                for &at in req.spans.iter() {
                    self.tell_in_own_text(err, at);
                }
            }
        }
        r
    }

    /// The field `f` of `u`, worked out; a chain of reads each in the tail of the one statement
    /// of the field before (`(Lex: { … }).value` in an arm of `Lex`'s `value`) is worked out
    /// in a loop, one field after the other, and each finished after, innermost first, as
    /// the reads would have finished them: the Rust stack stays as deep however long the chain
    /// (as the evaluator's `tail_chain`).
    fn work_field(&mut self, u: Unit, f: Sym, span: Span) -> R<V> {
        let mut levels: Vec<Level> = Vec::new();
        let (mut u, mut f) = (u, f);
        // (the last read's value, when `read_pre` found it without a field's work)
        let mut read_done = false;
        let mut r: R<V>;
        loop {
            if let Unit::F(fr) = &u {
                if let Some(sv) = fr.made() {
                    u = Unit::S(sv);
                }
            }
            let b = match self.unit_begin(&u, f) {
                Ok(Ok(v)) => {
                    r = Ok(v);
                    break;
                }
                Err(e) => {
                    r = Err(e);
                    break;
                }
                Ok(Err(b)) => b,
            };
            let Some((st, scope, penv)) = self.tail_statement(&u, &b) else {
                let w = self.unit_statements(&u, &b, span);
                r = self.unit_end(&u, b, w, span);
                break;
            };
            self.working.push((unit_ident(&u) as usize, Rc::as_ptr(&st) as usize));
            let n0 = self.cx.terms.len();
            // (`S: e`: `S` first, as `fast_def` works it out, then `e` in the tail)
            let (expr, set_at) = match &st.right.kind {
                ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } => (&**right, Some(&**left)),
                _ => (&st.right, None),
            };
            let mut set: Option<V> = None;
            if let Some(left) = set_at {
                let mut fg: Option<Rc<Group>> = None;
                match self.fast_def(left, &scope, &st, &mut fg) {
                    Ok(a) => set = Some(a),
                    Err(e) => {
                        let v = self.statement_post(&st, n0, &penv, Err(e));
                        r = self.unit_end(&u, b, v, span);
                        break;
                    }
                }
            }
            self.itail = true;
            let v = self.ieval(expr, &scope);
            self.itail = false;
            let req = self.itail_req.take();
            match (v, req) {
                (Ok(_), Some(req)) => {
                    let pre = self.read_pre(&req.fr, req.name.get(), req.lib);
                    let set = set.map(|a| (a, super::val::AstRef(&st.right as *const ast::Expr)));
                    levels.push(Level { u, b, st, n0, penv, req, set });
                    match pre {
                        Pre::Go(u2, f2) => {
                            u = u2;
                            f = f2;
                        }
                        Pre::Done(r2) => {
                            r = r2;
                            read_done = true;
                            break;
                        }
                    }
                }
                (v, _) => {
                    let v = match set {
                        Some(a) => v.and_then(|x| self.refine_tail(&st.right, a, x)),
                        None => v,
                    };
                    let v = self.statement_post(&st, n0, &penv, v);
                    r = self.unit_end(&u, b, v, span);
                    break;
                }
            }
        }
        if !read_done {
            r = self.known_in_arm_r(r);
        }
        while let Some(l) = levels.pop() {
            if !std::mem::take(&mut read_done) {
                r = self.read_post(&l.req.fr, l.req.name.get(), r);
            }
            r = self.tail_post(&l.req, r);
            if let Some((a, whole)) = l.set {
                r = r.and_then(|x| self.refine_tail(whole.get(), a, x));
            }
            r = self.statement_post(&l.st, l.n0, &l.penv, r);
            r = self.unit_end(&l.u, l.b, r, span);
            r = self.known_in_arm_r(r);
        }
        r
    }

    /// `S: e` (`whole`) given `S` and the value of `e`, as `fast_def` meets them (`refine`).
    fn refine_tail(&mut self, whole: &ast::Expr, a: V, b: V) -> R<V> {
        let ast::ExprKind::Binary { left, right, .. } = &whole.kind else { unreachable!("`S: e`") };
        self.refine(left, right, a, b, whole.span)
    }

    /// A field worked out apart from the arm it is read in is, inside the arm, what the arm's
    /// facts leave of it, as `field` gives it.
    fn known_in_arm_r(&mut self, r: R<V>) -> R<V> {
        match r {
            Ok(v @ (V::Choice(..) | V::Guarded(..))) if !self.arm_lengths.is_empty() => Ok(self.known_in_arm(v)),
            other => other,
        }
    }

    /// The end of the work of a field's one statement (`fast_statements`).
    fn statement_post(&mut self, st: &Rc<ast::Statement>, n0: usize, penv: &Env, v: R<V>) -> R<V> {
        if self.cx.terms.len() != n0 {
            self.note_origin(n0, self.cx.terms.len(), st, penv);
        }
        self.working.pop();
        v
    }

    /// The one statement about the field `b` of `u`, when it is all that says anything of it
    /// and its value is an expression the interpreter works out (not `S: e`, braces or a set
    /// kept where it is written): with the scope it is read in and the scope of its piece.
    fn tail_statement(&mut self, u: &Unit, b: &Begun) -> Option<(Rc<ast::Statement>, Env, Env)> {
        // (an expression the interpreter works out, or `S: e` with `e` one: `fast_def`)
        let plain = |e: &ast::Expr| {
            !matches!(&e.kind, ast::ExprKind::Binary { op: ast::BinOp::Both, .. } | ast::ExprKind::Struct { .. }) && !super::eval::set_form(e)
        };
        let tailable = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Binary { op: ast::BinOp::Both, right, .. } => plain(right),
            _ => plain(e),
        };
        match u {
            Unit::F(fr) => {
                let about = &fr.lay.about[b.k];
                if about.len() != 1 {
                    return None;
                }
                let (pi, si) = (about[0].0 as usize, about[0].1 as usize);
                let Piece::Lit { lit, env, .. } = fr.piece(pi) else { return None };
                let st = lit.stmts[si].clone();
                if !tailable(&st.right) {
                    return None;
                }
                let penv = env.clone();
                let scope = self.frame_scope(fr, pi);
                Some((st, scope, penv))
            }
            Unit::S(sv) => {
                // (a field the provided part answers is asked of it first: `fast_statements`)
                if sv.pieces.iter().any(|p| matches!(p, Piece::Provided { name, .. } if *name == b.f)) {
                    return None;
                }
                let mut found: Option<(usize, u32)> = None;
                for (i, p) in sv.pieces.iter().enumerate() {
                    let Piece::Lit { lit, .. } = p else { continue };
                    let about = lit.shape.about(b.f);
                    if about.is_empty() {
                        continue;
                    }
                    if found.is_some() || about.len() != 1 {
                        return None;
                    }
                    found = Some((i, about[0]));
                }
                let (i, si) = found?;
                let Piece::Lit { lit, env, group, .. } = &sv.pieces[i] else { return None };
                let st = lit.stmts[si as usize].clone();
                if !tailable(&st.right) {
                    return None;
                }
                let (env, group) = (env.clone(), group.clone());
                let scope = self.braces_scope(sv, &env, &group);
                Some((st, scope, env))
            }
        }
    }

    fn unit_statements(&mut self, u: &Unit, b: &Begun, span: Span) -> R<V> {
        match u {
            Unit::F(fr) => self.frame_statements(fr, b.k, span),
            Unit::S(sv) => self.fast_statements(sv, b.f, span),
        }
    }

    /// The start of working out the field `f` of `u` (`field_begin`): its value when it is kept,
    /// or else the field marked as being worked out.
    fn unit_begin(&mut self, u: &Unit, f: Sym) -> R<Result<V, Begun>> {
        match u {
            Unit::F(fr) => {
                let Some(k) = fr.lay.slot(f) else { return back("not plain") };
                match &fr.slots.borrow()[k] {
                    FSlot::Done(v) => return Ok(Ok(v.clone())),
                    FSlot::Failed(e) => return Err((**e).clone()),
                    FSlot::Busy(_) => return back("busy"),
                    FSlot::Empty => {}
                }
                let prefix = self.memo_prefix();
                let (tests_before, rust_before, hits) = (self.mode_tests, self.rust_tests, self.busy_hits.len());
                fr.slots.borrow_mut()[k] = FSlot::Busy(prefix);
                self.fields_working.push((fr.ident(), f));
                self.lenient += 1;
                let mut pushed = 0usize;
                let mut last = usize::MAX;
                for &(pi, _) in fr.lay.about[k].iter() {
                    if pi as usize != last {
                        last = pi as usize;
                        let Piece::Lit { lit, .. } = fr.piece(last) else { continue };
                        self.active.push((lit.key, f));
                        pushed += 1;
                    }
                }
                Ok(Err(Begun { k, f, prefix, tests_before, rust_before, hits, pushed }))
            }
            Unit::S(sv) => {
                {
                    let memo = sv.memo.borrow();
                    match memo.get_first_spelt(self.memo_prefix(), self.rust_prefix(), f) {
                        Some((Slot::Done(v), i)) => {
                            match i {
                                0 => self.mode_tests += 1,
                                1 => self.rust_tests += 1,
                                _ => {}
                            }
                            return Ok(Ok(v.clone()));
                        }
                        Some((Slot::Failed(e), i)) => {
                            match i {
                                0 => self.mode_tests += 1,
                                1 => self.rust_tests += 1,
                                _ => {}
                            }
                            return Err((**e).clone());
                        }
                        // (a field that needs itself: the evaluator says what it is)
                        Some((Slot::Busy, _)) => return back("busy"),
                        None => {}
                    }
                }
                if !sv.has_sym(f) || f == "event" || f == "events" || self.owners.names.contains(f.as_str()) {
                    return back("not plain");
                }
                let prefix = self.memo_prefix();
                let (tests_before, rust_before, hits) = (self.mode_tests, self.rust_tests, self.busy_hits.len());
                sv.memo.borrow_mut().insert(MKey::new(prefix, f), Slot::Busy);
                self.fields_working.push((Rc::as_ptr(sv), f));
                self.lenient += 1;
                let mut pushed = 0usize;
                for p in &sv.pieces {
                    if let Piece::Lit { lit, .. } = p {
                        if lit.shape.slot(f).is_some() {
                            self.active.push((lit.key, f));
                            pushed += 1;
                        }
                    }
                }
                Ok(Err(Begun { k: 0, f, prefix, tests_before, rust_before, hits, pushed }))
            }
        }
    }

    /// The end of working out a field begun by `unit_begin` (`field_end`), `r` what its
    /// statements gave: kept as `field_end` keeps it.
    fn unit_end(&mut self, u: &Unit, b: Begun, r: R<V>, span: Span) -> R<V> {
        let Begun { k, f, prefix, tests_before, rust_before, hits, pushed } = b;
        let me = unit_ident(u);
        match self.fields_working.last() {
            Some((p, g)) if *p == me && *g == f => {
                self.fields_working.pop();
            }
            _ => {
                if let Some(i) = self.fields_working.iter().rposition(|(p, g)| *p == me && *g == f) {
                    self.fields_working.truncate(i);
                }
            }
        }
        if self.busy_hits.len() > hits {
            let mut i = hits;
            while i < self.busy_hits.len() {
                if self.busy_hits[i].0 == me && self.busy_hits[i].1 == f.as_str() {
                    self.busy_hits.remove(i);
                } else {
                    i += 1;
                }
            }
        }
        for _ in 0..pushed {
            self.active.pop();
        }
        self.lenient -= 1;
        let mk = MKey::new(prefix, f);
        // the struct its fields are kept in, when there is one (a frame made a struct while
        // the field was worked out keeps it there)
        let made = match u {
            Unit::S(sv) => Some(sv.clone()),
            Unit::F(fr) => fr.made(),
        };
        let r = match (&made, u) {
            (Some(sv), Unit::S(_)) => r.and_then(|v| self.field_value_of(sv, f.as_str(), v)),
            // (a frame's value is one value: `field_value_of` gives it as it is)
            _ => r.and_then(|v| {
                if v.is_value() && !matches!(&v, V::Struct(x) if super::rules::rule_only(x).is_some()) {
                    Ok(v)
                } else {
                    back("not one value")
                }
            }),
        };
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                match &made {
                    Some(sv) if e.code == BACK => {
                        sv.memo.borrow_mut().remove_key(mk);
                    }
                    Some(sv) => self.field_failed(sv, mk, &e, tests_before, rust_before),
                    None => {
                        let Unit::F(fr) = u else { unreachable!("a struct is made") };
                        let keep = e.code != BACK && e.code != "E-DEPTH" && e.code != super::strict::OUTER_BUSY && self.keeps();
                        let plain = self.mode_tests == tests_before && self.declare == 0 && self.rust_tests == rust_before;
                        fr.slots.borrow_mut()[k] = FSlot::Empty;
                        if keep {
                            if plain {
                                fr.slots.borrow_mut()[k] = FSlot::Failed(Rc::new(e.clone()));
                            } else {
                                // (kept for one way to read: in the struct's memo)
                                let sv = self.frame_struct(fr);
                                self.field_failed(&sv, mk, &e, tests_before, rust_before);
                            }
                        }
                    }
                }
                return Err(e);
            }
        };
        if let Some(sv) = &made {
            self.field_named(sv, f.as_str(), &v, span);
        }
        let key = if self.mode_tests != tests_before || self.declare > 0 {
            mk
        } else if self.rust_tests != rust_before {
            MKey::new(self.rust_prefix(), f)
        } else {
            MKey::plain(f)
        };
        let me = unit_ident(u);
        let provisional = self.busy_hits.get(hits..).is_some_and(|h| h.iter().any(|(p, _)| *p != me));
        let keep = !provisional && self.keeps();
        match &made {
            Some(sv) => {
                {
                    let mut memo = sv.memo.borrow_mut();
                    memo.remove_key(mk);
                    if keep {
                        memo.insert(key, Slot::Done(v.clone()));
                    }
                }
                if self.arm_scopes > 0 {
                    self.arm_memo.push((Rc::downgrade(sv), key));
                }
            }
            None => {
                let Unit::F(fr) = u else { unreachable!("a struct is made") };
                fr.slots.borrow_mut()[k] = FSlot::Empty;
                if keep && self.arm_scopes == 0 {
                    if key.prefix == 0 {
                        fr.slots.borrow_mut()[k] = FSlot::Done(v.clone());
                    } else {
                        // (kept for one way to read: in the struct's memo)
                        let sv = self.frame_struct(fr);
                        sv.memo.borrow_mut().insert(key, Slot::Done(v.clone()));
                    }
                }
            }
        }
        if self.outer_depth == 0 && hits == 0 {
            self.busy_hits.clear();
        }
        Ok(v)
    }
}

/// What a unit is known by in the stacks of fields being worked out.
fn unit_ident(u: &Unit) -> *const StructV {
    match u {
        Unit::F(fr) => fr.ident(),
        Unit::S(sv) => Rc::as_ptr(sv),
    }
}

/// Whether a provided field is one the interpreter asks the provided part for, as the
/// evaluator does in the plain way: the texts' (`join`, `split`, `replace`, a template's and
/// `format`'s text, `starts_with` and the others), not the event runtime's, an extern's or a
/// program's.
fn plain_provided(op: super::library::ProvidedOp) -> bool {
    use super::library::ProvidedOp as P;
    matches!(op, P::Split | P::Join | P::Replace | P::Format | P::TextTest(_))
}
