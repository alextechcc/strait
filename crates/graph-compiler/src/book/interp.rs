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

/// The way used when `GRAPH_INTERP` says none.
const DEFAULT: Interp = Interp::Off;

/// How deep the uses the interpreter works out may be nested before it gives the read back to
/// the evaluator (which keeps a chain of reads in the tail of a field flat, `tail_chain`, and
/// says where work goes too deep).
const MAX_LEVEL: u32 = 200_000;

/// The code of "not here": the interpreter gives the read back. Never told: caught at the
/// nearest read of a use.
const BACK: &str = "E-INTERP-BACK";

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
    /// lists (`Cons`, `Empty`).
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
        let b = self.ieval(base, env)?;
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
                        if std::env::var_os("GRAPH_INTERP_WHY").is_some() {
                            eprintln!("INTERP-BACK {} {} at line {} `{}`", e.code, e.message.chars().take(80).collect::<String>(), super::eval::line_of(name.span), name.name);
                        }
                        self.read_struct_field(sv, &name.name, name.span).map(V::read)
                    }
                    Err(e) => Err(e),
                };
            }
        }
        self.get_field(b, &name.name, name.span)
    }

    /// The fields a use is given (its braces' own), worked out by the interpreter before its
    /// twin's key reads them (`twin`): an error is kept in the field, as the evaluator keeps
    /// it, and told where the field is read.
    pub(crate) fn fast_given(&mut self, sv: &Rc<StructV>, span: Span) {
        if !self.interp_here() || !self.fast_struct(sv) {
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

    /// The field `f` of a struct the interpreter works out (`fast_struct`): kept in its memo
    /// as `field_begin` and `field_end` keep it, worked out from its statements in each piece
    /// (`field_statements`) with the interpreter.
    pub(crate) fn fast_field(&mut self, sv: &Rc<StructV>, f: Sym, span: Span) -> R<V> {
        let r = self.fast_field_in(sv, f, span);
        // (a field worked out apart from the arm it is read in is, inside the arm, what the
        // arm's facts leave of it, as `field` gives it)
        match r {
            Ok(v @ (V::Choice(..) | V::Guarded(..))) if !self.arm_lengths.is_empty() => Ok(self.known_in_arm(v)),
            other => other,
        }
    }

    fn fast_field_in(&mut self, sv: &Rc<StructV>, f: Sym, span: Span) -> R<V> {
        {
            let memo = sv.memo.borrow();
            match memo.get_first_spelt(self.memo_prefix(), self.rust_prefix(), f) {
                Some((Slot::Done(v), i)) => {
                    match i {
                        0 => self.mode_tests += 1,
                        1 => self.rust_tests += 1,
                        _ => {}
                    }
                    return Ok(v.clone());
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
        let mk = MKey::new(self.memo_prefix(), f);
        let (tests_before, rust_before, hits) = (self.mode_tests, self.rust_tests, self.busy_hits.len());
        let me = Rc::as_ptr(sv);
        sv.memo.borrow_mut().insert(mk, Slot::Busy);
        self.fields_working.push((me, f));
        self.lenient += 1;
        let mut keys = 0usize;
        for p in &sv.pieces {
            if let Piece::Lit { lit, .. } = p {
                if lit.shape.slot(f).is_some() {
                    self.active.push((lit.key, f));
                    keys += 1;
                }
            }
        }
        let r = self.fast_statements(sv, f, span);
        // (as `field_end`)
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
        for _ in 0..keys {
            self.active.pop();
        }
        self.lenient -= 1;
        let r = r.and_then(|v| self.field_value_of(sv, f.as_str(), v));
        let v = match r {
            Ok(v) => v,
            Err(e) if e.code == BACK => {
                sv.memo.borrow_mut().remove_key(mk);
                return Err(e);
            }
            Err(e) => {
                self.field_failed(sv, mk, &e, tests_before, rust_before);
                return Err(e);
            }
        };
        self.field_named(sv, f.as_str(), &v, span);
        let key = if self.mode_tests != tests_before || self.declare > 0 {
            mk
        } else if self.rust_tests != rust_before {
            MKey::new(self.rust_prefix(), f)
        } else {
            MKey::plain(f)
        };
        let provisional = self.busy_hits.get(hits..).is_some_and(|h| h.iter().any(|(p, _)| *p != me));
        {
            let mut memo = sv.memo.borrow_mut();
            memo.remove_key(mk);
            if !provisional && self.keeps() {
                memo.insert(key, Slot::Done(v.clone()));
            }
        }
        if self.outer_depth == 0 && hits == 0 {
            self.busy_hits.clear();
        }
        if self.arm_scopes > 0 {
            self.arm_memo.push((Rc::downgrade(sv), key));
        }
        Ok(v)
    }

    /// What every statement about `f` in every piece of `sv` says, met (`field_statements`).
    fn fast_statements(&mut self, sv: &Rc<StructV>, f: Sym, span: Span) -> R<V> {
        let _ = span;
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
        self.spend_step(e.span)?;
        let mut r = stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || self.ieval_inner(e, env));
        if let Err(err) = &mut r {
            if err.code != BACK {
                self.tell_in_own_text(err, e.span);
            }
        }
        r
    }

    fn ieval_inner(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        use ast::ExprKind as K;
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
                let b = self.ieval(base, env)?;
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
            K::Match { subject, arms } if self.declare == 0 => self.imatch(subject, arms, env, e.span),
            K::Binary { op: ast::BinOp::Both, left, right, .. } if is_use(e) => self.iuse(e, left, right, env),
            _ => self.eval(e, env),
        }
    }

    /// `D: { … }`, a use of a definition, made as `eval` makes it when the braces join the
    /// definition at once (`make_struct_on`, `def_with_braces`): `D`'s pieces, then the braces'
    /// piece. Anything else is made by `eval`.
    fn iuse(&mut self, e: &ast::Expr, left: &ast::Expr, right: &ast::Expr, env: &Env) -> R<V> {
        let ast::ExprKind::Struct { entries } = &right.kind else { return self.eval(e, env) };
        let ast::ExprKind::Name(n) = &left.kind else { return self.eval(e, env) };
        // (the name as the left of `:` with braces on its right reads it, `raw_top`)
        self.spend_step(left.span)?;
        self.raw_top = true;
        let a = self.iname(n, env, 0);
        self.raw_top = false;
        let a = a?;
        self.note_name(n, 0, env, &Ok(a.clone()));
        self.lint_copied_name(n, env);
        let V::Struct(d) = &a else { return self.eval(e, env) };
        let env_b = self.refined_env(&a, right, env)?;
        let lit = self.lit(right, entries, &env_b)?;
        if !lit.copies.is_empty() || !lit.rules.is_empty() || !lit.whole.is_empty() {
            return self.eval(e, env);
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
            return self.eval(e, env);
        }
        // (as `make_struct_on` makes the braces' one piece)
        self.rules_beside = false;
        let group: Rc<Group> = Rc::new(Group::default());
        group.set_names(lit.written.clone(), lit.syms.clone());
        if super::literals::file_of(&env_b) == Some(0) && self.unused.own_keys.insert(lit.key) {
            self.unused.own.push((lit.clone(), right.span));
        }
        let piece = Piece::Lit { lit, skip: Rc::new(Default::default()), env: env_b, group, copied: false };
        let d = d.clone();
        self.def_with_braces(&d, vec![piece], left, e.span)
    }

    /// A name, read: a field of a struct the interpreter works out by it, anything else as
    /// `lookup` reads it.
    fn iname(&mut self, name: &ast::Name, env: &Env, up: u32) -> R<V> {
        let raw = std::mem::take(&mut self.raw_top);
        let mut narrowed = None;
        let meaning = self.meaning_narrowed(name, env, up, &mut narrowed);
        if narrowed.is_none() {
            if let Meaning::Field(this) = &meaning {
                if self.fast_struct(this) {
                    let this = this.clone();
                    self.note_read_of(&this, &name.name);
                    return self.fast_field(&this, name.name, name.span).map(V::read);
                }
            }
        }
        self.lookup_meaning(name, env, up, raw, meaning, narrowed).map(V::read)
    }

    /// `match subject { … }` (`eval_match`), for a subject that is one value: its arms tried
    /// top to bottom, the first that fits taken, as the plain way takes it. A subject that is
    /// not one value is matched by the evaluator.
    fn imatch(&mut self, subject: &ast::Expr, arms: &[ast::Arm], env: &Env, span: Span) -> R<V> {
        use ast::PatternKind as P;
        let sv = self.ieval(subject, env)?;
        let sv = match sv {
            V::Struct(s) if !super::templates::is_template(&s) && self.fast_struct(&s) => V::Struct(self.fast_needed(s, subject.span)?),
            v @ V::Val(_) => v,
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
                _ => return back("an arm decided as the program runs"),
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
        self.ieval(&arm.result, &env2)
    }

    /// The arm `y` of a `match` of the program's own file taken on one value: noted as the
    /// evaluator notes it (`eval_match`'s lint of arms never taken), every arm above it not.
    fn note_arm_taken(&mut self, arms: &[ast::Arm], span: Span, y: usize) {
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
