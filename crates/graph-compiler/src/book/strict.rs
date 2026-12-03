//! A struct with an empty field is empty (book section 3, "A struct with an empty field is
//! empty"; OPEN_QUESTIONS #2).
//!
//! A struct is a set of values, and each value of it holds one value in every field. So
//! wherever a struct value is needed (a field read with `.`, the value a `match` or an
//! operator is given, a value given to Rust), every data field, given or computed,
//! must be known not to be empty, and its conditions must hold:
//!
//! - a field that is `never`, or a condition that does not hold, makes the struct `never`;
//! - a field that may be empty for some inputs (a value not known yet), or a condition that
//!   may not hold, makes the struct "may be empty": wherever it is needed it does not build;
//! - while another field is being worked out, such a struct makes that field empty (or may
//!   be empty) instead, and the error comes where that is needed, as for any empty value.
//!
//! A field may hold a struct whose own fields are still open, like an operator's `left` and
//! `right` (section 3). Such a field holds a set of structs, and it is empty only when no
//! choice of those fields leaves a value: what it says about its own open fields narrows it,
//! not the struct that holds it. So `{ v: Int32, scale_by: { k: Int32, value: Int8: k } }`
//! has a value (`k: 1` gives one), and an operator whose last arm is `_ => never` does not
//! make its owner empty. What the inner struct says about the owner's fields (`match x`
//! with `x` the owner's) narrows the owner, as any field does. A condition that mixes both
//! is kept on the owner (it may be empty), which is never wrong, only cautious.
//!
//! Fields are still worked out only when asked for; asking for the struct asks for all of
//! them (each once: a field's value is kept). A field that holds a struct is empty when that
//! struct is, at any depth, and a list is empty when a member or its rest is.
//!
//! Made fast by "two things with the same definition are the same thing" (section 1): a struct
//! whose pieces do not depend on the place they are written (no name in them is a field of
//! a struct around them or a name an arm made), and that has no field given as a value, is
//! the same set wherever it is made, so whether it has a value is worked out once per
//! definition. The operator fields of every quantity of section 11, `{ left: _, right: _,
//! value: … }`, are such structs: they are checked once, not once per quantity.
//!
//! How the check ends for structs that mention themselves (section 8): while a struct is
//! being checked, a struct of the same definition met inside it is taken as not empty, as a
//! set that mentions itself takes the question being asked as holding there. A struct being
//! checked that is met again (its own field reads it) is likewise taken as not empty.
//!
//! A field the compiler cannot work out yet (not built, or worked out without end: a struct
//! that combines with itself on values not known, such as a list's `sorted` for a list of no
//! known length) cannot be decided: it is taken as having a value, and its own error comes
//! where it is read. While a field is worked out for this question, the evaluator may go
//! `STRICT_DEPTH` deeper than where it is, so such a field is given up early.
//!
//! Everything here is reached from two places in `eval.rs`: `need` and `get_field`.

use super::eval::{guard, CheckKeys, Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{TermId, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// What is known about whether a struct has a value.
enum State {
    Full,
    Empty(String),
    /// Not empty exactly when this Bool term holds.
    Maybe(TermId),
}

/// How deep structs inside structs are checked before the rest is taken as not empty.
const MAX_NEST: usize = 64;

/// What the check of a struct a chain reads would do (`Ev::chain_check`).
pub(crate) enum ChainCheck {
    /// Decided already, as a struct that may be empty.
    MayBeEmpty,
    /// Not begun.
    Not,
    /// Begun, under these keys.
    Begins(CheckKeys),
}

/// How much deeper the evaluator may go while one field is worked out to decide whether a
/// struct has a value.
const STRICT_DEPTH: u32 = 4000;

/// The code of a field that stopped because it met a field of another struct that is being
/// worked out around the `outer_field` it is in (`Ev::outer_stack`): it cannot be decided there,
/// whatever else it would work out. Never kept and never told: the `outer_field` takes it.
pub const OUTER_BUSY: &str = "E-OUTER-BUSY";

impl Ev {
    /// A struct value where it is needed: known not to be empty (see the module comment).
    pub fn need_struct(&mut self, sv: Rc<StructV>, span: Span) -> R<V> {
        let sv = self.twin(sv, span)?;
        match self.struct_state(&sv, span)? {
            State::Full => Ok(V::Struct(sv)),
            State::Empty(why) => {
                self.empty_needed::<()>(span, format!("this struct has no value: {why}"))?;
                Ok(V::Never)
            }
            State::Maybe(c) => {
                if self.cx.prove(c) == V3::Yes {
                    return Ok(V::Struct(sv));
                }
                // whether it is empty depends only on sets (fields nobody narrows, no input,
                // OPEN_QUESTIONS 95): it has a value when some narrowing of them leaves one
                if self.depends_on_reading(c) {
                    self.mode_tests += 1;
                }
                if !self.reads_input(c) {
                    if self.cx.prove(c) == V3::No {
                        self.empty_needed::<()>(span, "this struct has no value: no narrowing of its sets leaves one")?;
                        return Ok(V::Never);
                    }
                    return Ok(V::Struct(sv));
                }
                if self.lenient > 0 {
                    return Ok(guard(c, V::Struct(sv)));
                }
                let why = self.maybe.clone();
                if std::env::var("STRICT_DEBUG").is_ok() {
                    let lines: Vec<usize> = sv
                        .pieces
                        .iter()
                        .filter_map(|p| match p {
                            Piece::Lit { lit, .. } => Some(lit.line),
                            _ => None,
                        })
                        .collect();
                    eprintln!(
                        "DEBUG maybe-empty struct of lines {lines:?} inst {:?} cond {:?}",
                        sv.inst.get(),
                        self.cx.terms[c as usize]
                    );
                }
                super::eval::err(
                    "E-NEVER",
                    span,
                    format!("this struct may have no value: {why} (narrow it with a `match`)"),
                )
            }
        }
    }

    /// Why a value is a struct known to be empty, when it is one (as `known_empty`).
    pub fn empty_reason(&mut self, v: &V) -> Option<String> {
        match v {
            V::Struct(sv) => {
                let saved = self.lenient;
                self.lenient += 1;
                let r = self.struct_state(sv, Span::call_site());
                self.lenient = saved;
                match r {
                    Ok(State::Empty(why)) => Some(why),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether a value is a struct known to be empty (for every value of its fields not
    /// known yet). A question that cannot be decided counts as not empty.
    pub fn known_empty(&mut self, v: &V) -> bool {
        match v {
            V::Struct(sv) => {
                let saved = self.lenient;
                self.lenient += 1;
                let r = self.struct_state(sv, Span::call_site());
                self.lenient = saved;
                matches!(r, Ok(State::Empty(_)))
            }
            _ => false,
        }
    }

    /// Whether a set of lists says its lists are not empty: a struct among its parts that
    /// leaves nothing when combined with the library's `Empty` (`Cons`, `{ len: > 0 }`).
    pub fn known_not_empty(&mut self, s: &V, span: Span) -> R<bool> {
        let Some(i) = self.lib_by_name.get("Empty").copied() else {
            return Ok(false);
        };
        let empty = self.name_value(i)?;
        let parts: Vec<V> = match s {
            V::Inter(ps) => ps.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        for p in parts {
            if let V::Struct(_) = p {
                let m = self.meet(p, empty.clone(), span)?;
                if m.is_never() || self.known_empty(&m) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// `sv.name` (a field read with `.`): the struct is needed, so it must be known not to
    /// be empty first.
    pub fn read_struct_field(&mut self, sv: Rc<StructV>, name: &str, span: Span) -> R<V> {
        match self.need_struct(sv, span)? {
            V::Struct(sv) => self.field(&sv, name, span),
            V::Guarded(c, x) => match &*x {
                V::Struct(sv) => {
                    let v = self.field(sv, name, span)?;
                    Ok(guard(c, v))
                }
                _ => Ok(V::Never),
            },
            _ => Ok(V::Never),
        }
    }

    /// A list value where it is needed: a list with an empty member or an empty rest is empty
    /// (a list is a struct, section 4).
    pub fn need_list(&mut self, v: V, span: Span) -> R<V> {
        match self.value_state(&v, span)? {
            State::Full => Ok(v),
            State::Empty(why) => {
                self.empty_needed::<()>(span, format!("this list has no value: {why}"))?;
                Ok(V::Never)
            }
            State::Maybe(c) => {
                if self.lenient > 0 {
                    return Ok(guard(c, v));
                }
                super::eval::err(
                    "E-NEVER",
                    span,
                    "this list may have no value: one of its members may be empty (narrow it with a `match`)",
                )
            }
        }
    }

    /// What `struct_state` would do with `sv` asked now, inside the checks being made and
    /// those in `around` (`tail_chain`, which asks it of each struct a chain reads, where a
    /// read one level deeper would need it), in the order `struct_state` asks: decided already
    /// as one that may be empty (its state, or its definition's, `strict_memo`); not begun (a
    /// struct decided to have a value, one met from inside its own field being worked out, of
    /// a definition being checked around it, or past `MAX_NEST`); or begun, with its keys.
    pub(crate) fn chain_check(&self, sv: &StructV, around: &[(CheckKeys, Rc<StructV>, usize)]) -> ChainCheck {
        match &*sv.state.borrow() {
            Some(Slot::Busy) | Some(Slot::Done(V::Any)) => return ChainCheck::Not,
            Some(Slot::Done(V::Val(Value::Str(_)))) | Some(Slot::Done(V::Guarded(..))) => return ChainCheck::MayBeEmpty,
            _ => {}
        }
        if sv.memo.borrow().values().any(|s| matches!(s, Slot::Busy)) {
            return ChainCheck::Not;
        }
        if let Some(k) = self.definition_key(sv) {
            match self.strict_memo.get(&k) {
                Some(None) => return ChainCheck::Not,
                Some(Some(_)) => return ChainCheck::MayBeEmpty,
                None => {}
            }
        }
        let mut keys: CheckKeys = sv
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, .. } => Some(lit.key),
                _ => None,
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        if self.checking.len() + around.len() >= MAX_NEST || self.checking.contains(&keys) || around.iter().any(|(k, _, _)| *k == keys) {
            return ChainCheck::Not;
        }
        ChainCheck::Begins(keys)
    }

    /// Whether a field the pieces of `sv` that do not write `f` give (`{ n: ^n - 1 }`, where it
    /// is made) is `never` or fails, worked out as `struct_state` works them out when it
    /// begins the check of `sv` under `keys`: inside that check, each read as `outer_field`
    /// reads it, cut short as deep, and a field it does not decide (not built yet, worked out
    /// without end, an input not found yet) taken as having a value (`tail_chain`). Whether a
    /// value there is empty deeper down (`value_state`) is asked where the struct is needed,
    /// once the chain is worked out: asked here too, it was the whole of `cs` again at each
    /// token of the lexer.
    pub(crate) fn given_fields_fail(&mut self, sv: &Rc<StructV>, keys: &[usize], f: &str, span: Span) -> bool {
        let mut names: Vec<String> = Vec::new();
        for p in sv.pieces.iter() {
            let Piece::Lit { lit, skip, .. } = p else { continue };
            if lit.written.contains(f) {
                continue;
            }
            for n in lit.written.iter() {
                if !skip.contains(n) && !names.contains(n) {
                    names.push(n.clone());
                }
            }
        }
        if names.is_empty() {
            return false;
        }
        self.checking.push(keys.iter().copied().collect());
        self.checking_structs.push(sv.clone());
        self.vol_push();
        self.choosing += 1;
        let mut fails = false;
        for n in &names {
            let saved = self.depth_limit;
            self.depth_limit = self.depth_limit.min(self.depth.saturating_add(STRICT_DEPTH));
            let Some(r) = self.outer_field(sv, n, span) else {
                self.depth_limit = saved;
                continue;
            };
            self.depth_limit = saved;
            match r {
                Ok(v) if v.is_never() => fails = true,
                Ok(_) => {}
                Err(e) if e.code == "E-UNSUPPORTED" || e.code == "E-DEPTH" || e.code == super::inputs::PENDING => {}
                Err(_) => fails = true,
            }
            if fails {
                break;
            }
        }
        self.choosing -= 1;
        let _ = self.vol_pop();
        self.checking_structs.pop();
        self.checking.pop();
        fails
    }

    fn struct_state(&mut self, sv: &Rc<StructV>, span: Span) -> R<State> {
        if sv.state_read_log() {
            self.vol_read();
        }
        match &*sv.state.borrow() {
            Some(Slot::Busy) => return Ok(State::Full),
            Some(Slot::Done(V::Any)) => return Ok(State::Full),
            Some(Slot::Done(V::Val(Value::Str(why)))) => return Ok(State::Empty(why.to_string())),
            Some(Slot::Done(V::Guarded(c, _))) => return Ok(State::Maybe(*c)),
            _ => {}
        }
        // a struct one of whose fields is being worked out, met again from inside that field
        // (the field reads the whole value, `self`):
        // taken as not empty here, as one being checked is; whether it has a value is
        // decided where the field's work began, once the field is worked out
        if sv.memo.borrow().values().any(|s| matches!(s, Slot::Busy)) {
            return Ok(State::Full);
        }
        // a definition that is the same wherever it is made: once per definition
        let def_key = self.definition_key(sv);
        if let Some(k) = &def_key {
            if let Some(found) = self.strict_memo.get(k) {
                return Ok(match found {
                    None => State::Full,
                    Some(why) => State::Empty(why.clone()),
                });
            }
        }
        // (the definition's literals, sorted, without a vector made: `lit_keys`)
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
        let skip = self.checking.len() >= MAX_NEST || self.checking.contains(&keys);
        if skip {
            return Ok(State::Full);
        }
        *sv.state.borrow_mut() = Some(Slot::Busy);
        self.checking.push(keys);
        self.checking_structs.push(sv.clone());
        self.vol_push();
        // (whether some narrowing of its sets leaves a value: `choosing`)
        self.choosing += 1;
        let r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || {
            self.struct_state_inner(sv, span)
        });
        self.choosing -= 1;
        if self.vol_pop() {
            sv.rare_mut().state_read_log = true;
        }
        self.checking_structs.pop();
        self.checking.pop();
        let st = match r {
            Ok(st) => st,
            Err(e) => {
                *sv.state.borrow_mut() = None;
                return Err(e);
            }
        };
        // (a request cancelled keeps nothing it found after: `cancel.rs`)
        if !self.keeps() {
            *sv.state.borrow_mut() = None;
            return Ok(st);
        }
        // (a struct that may be empty is not kept by definition: what it waits for is this
        // struct's own values)
        if let Some(k) = def_key {
            match &st {
                State::Full => {
                    self.strict_memo.insert(k, None);
                }
                State::Empty(why) => {
                    self.strict_memo.insert(k, Some(why.clone()));
                }
                State::Maybe(_) => {}
            }
        }
        let kept = match &st {
            State::Full => V::Any,
            State::Empty(why) => V::Val(Value::Str(Rc::from(why.as_str()))),
            State::Maybe(c) => V::Guarded(*c, Rc::new(V::Any)),
        };
        *sv.state.borrow_mut() = Some(Slot::Done(kept));
        Ok(st)
    }

    /// A field of `sv`, or `None` when working it out read a field of another struct that is
    /// being worked out (an element's `body: f"{count}"`, where `count` reads the element's
    /// `events`, and needing the element is how `count` began). Such a field cannot be
    /// decided here, as a struct met again from inside its own field is not: its value is
    /// forgotten, so that it is worked out again once that field has its value, and whether it
    /// has one is asked where it is read.
    pub fn outer_field(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> Option<R<V>> {
        let hits = self.busy_hits.len();
        let me = Rc::as_ptr(sv);
        self.outer_depth += 1;
        self.outer_stack.push((me, self.fields_working.len()));
        let r = self.field(sv, f, span);
        self.outer_stack.pop();
        self.outer_depth -= 1;
        // (stopped as soon as it met such a field, `OUTER_BUSY`)
        let stopped = matches!(&r, Err(e) if e.code == OUTER_BUSY);
        let outer = stopped || self.busy_hits[hits..].iter().any(|(p, _)| *p != me);
        // (what was met is kept for the fields around, which read this one, until the
        // outermost)
        if self.outer_depth == 0 {
            self.busy_hits.clear();
        }
        if outer {
            sv.memo.borrow_mut().retain(|k, _| !(k.prefix <= 4 && k.field == f));
            return None;
        }
        Some(r)
    }

    fn struct_state_inner(&mut self, sv: &Rc<StructV>, span: Span) -> R<State> {
        let mut cond: Option<TermId> = None;
        // A list written out with `Cons` or `Empty` (section 10) is checked as a list in
        // brackets is: by its own fields, `first`, `rest` and `len`. The library's other fields
        // of a list (`sum`, `sorted`, …) are written from those; whether they have a value is
        // asked where they are read (a list of texts has no `sum`, and is still a list).
        let derived = self.list_derived_fields(sv)?;
        // A template (`templates.rs`) is checked by its parts: its `text` is worked out from
        // them where it is read.
        let template = super::templates::is_template(sv);
        let names = self.struct_fields(sv);
        for f in names.iter() {
            if derived.contains(f) || (template && f == "text") {
                continue;
            }
            // A field the compiler cannot work out yet ("not built", or a struct that combines
            // with itself on values not known, worked out without end) cannot be decided: it
            // is taken as having a value here, and the error comes where the field itself is
            // read. (Otherwise one such field, deep in a struct nobody reads, would stop every
            // program that needs the struct around it.)
            // (a field worked out without end is cut short here: going as deep as the
            // evaluator allows leaves a chain of values so long that letting go of it overflows
            // the stack)
            if super::eval::step_prof_on() {
                let kept = matches!(sv.memo.borrow().get_first_spelt(self.memo_prefix(), 0, Sym::of(f)), Some((Slot::Done(_), _)));
                let line = sv.pieces.iter().find_map(|p| match p { Piece::Lit { lit, .. } => Some(lit.line), _ => None }).unwrap_or(0);
                super::eval::STEP_SRC.with(|m| *m.borrow_mut().entry(format!("CHECK {} L{line}:{f}", if kept { "kept" } else { "WORK" })).or_insert(0) += 1);
            }
            let saved = self.depth_limit;
            self.depth_limit = self
                .depth_limit
                .min(self.depth.saturating_add(STRICT_DEPTH));
            // (a field that reads a field of another struct being worked out is not decided
            // here: `outer_field`)
            let Some(r) = self.outer_field(sv, &f, span) else {
                self.depth_limit = saved;
                continue;
            };
            let r = r.and_then(|v| self.value_state(&v, span).map(|st| (v, st)));
            self.depth_limit = saved;
            let st = match r {
                Ok(x) => x,
                // not built yet, worked out without end (a struct that combines with
                // itself on values not known, section 8), or a value the runtime has not
                // found yet (`inputs.rs`), or one an earlier round worked out and let go of
                // (`vol.rs`, what a handler takes read on its parts as they were): not
                // decided here
                Err(e) if e.code == "E-UNSUPPORTED" || e.code == "E-DEPTH" || e.code == super::inputs::PENDING || e.code == super::vol::LET_GO => continue,
                Err(e) => return Err(e),
            };
            let (v, st) = st;
            match st {
                State::Full => {}
                State::Empty(why) => {
                    // (why a field it read is empty, when that was said)
                    let said = self.field_said(sv, &f, true);
                    return Ok(State::Empty(if let Some((g, said)) = said {
                        format!("its field `{g}` is empty: {said}")
                    } else if why.starts_with("its field") {
                        format!("its field `{f}` is empty ({why})")
                    } else {
                        format!("its field `{f}` is empty")
                    }))
                }
                State::Maybe(c) => {
                    cond = Some(self.and_cond(cond, c));
                    // the innermost reason first, then the fields around it
                    let inner = &self.maybe;
                    self.maybe = if inner.starts_with("its field")
                        && matches!(v, V::Struct(_) | V::List(_))
                    {
                        format!(
                            "its field `{f}`, whose {}",
                            inner.trim_start_matches("its ")
                        )
                    } else {
                        format!("its field `{f}` may be empty")
                    };
                }
            }
        }
        // (a condition that reads a field of another struct being worked out is not decided
        // here, as a field is not: `outer_field`)
        let hits = self.busy_hits.len();
        let me = Rc::as_ptr(sv);
        self.outer_depth += 1;
        self.outer_stack.push((me, self.fields_working.len()));
        let conds = self.struct_conditions(sv);
        self.outer_stack.pop();
        self.outer_depth -= 1;
        let conds = match conds {
            Err(e) if e.code == OUTER_BUSY => Vec::new(),
            c => c?,
        };
        for (a, b, sp) in conds {
            let at = self.busy_hits.len();
            self.outer_depth += 1;
            self.outer_stack.push((me, self.fields_working.len()));
            let fit = self.condition_fit(&a, &b, sp);
            self.outer_stack.pop();
            self.outer_depth -= 1;
            if matches!(&fit, Err(e) if e.code == OUTER_BUSY) || self.busy_hits[hits.min(at)..].iter().any(|(p, _)| *p != me) {
                continue;
            }
            match fit? {
                Fit::No => return Ok(State::Empty("one of its conditions does not hold".into())),
                Fit::Test(t) => {
                    cond = Some(self.and_cond(cond, t));
                    self.maybe = "one of its conditions may not hold".into();
                }
                Fit::Yes | Fit::Partly => {}
            }
        }
        Ok(match cond {
            None => State::Full,
            Some(c) => match self.cx.term_const_bool(c) {
                Some(true) => State::Full,
                Some(false) => State::Empty("one of its fields is empty".into()),
                None => State::Maybe(c),
            },
        })
    }

    /// The pieces of a struct as a key, when the struct is the same set wherever it is made:
    /// every piece is a literal (or a field the library provides) that mentions no field of a
    /// struct around it and no name an arm made, and no field is given as a worked-out value.
    pub(crate) fn definition_key(&self, sv: &StructV) -> Option<Vec<(usize, Vec<String>)>> {
        // (whether it has one, asked first: most structs mention their place, and the key is
        // made only for those that do not)
        let keyed = sv.pieces.iter().all(|p| match p {
            Piece::Lit { lit, env, .. } => !self.mentions_place(lit, env),
            Piece::Provided { .. } | Piece::Rule(_) => true,
            _ => false,
        });
        if !keyed {
            return None;
        }
        let mut key = Vec::with_capacity(sv.pieces.len());
        for p in &sv.pieces {
            match p {
                Piece::Lit {
                    lit,
                    skip,
                    env,
                    copied,
                    ..
                } => {
                    let mut k: Vec<String> = skip.iter().cloned().collect();
                    if *copied {
                        k.push("\u{0}copied".into());
                    }
                    // a definition that reads the event runtime's log is of its round (`vol.rs`)
                    if !self.reset_mentioned(lit, skip, env).is_empty() {
                        k.push(format!("\u{0}round {}", self.vol.round));
                    }
                    key.push((lit.key, k));
                }
                Piece::Provided { name, .. } => key.push((0, vec![name.to_string()])),
                // a rule, the same object wherever it is held (the module's rule)
                Piece::Rule(r) => key.push((Rc::as_ptr(r) as usize, vec!["\u{0}rule".into()])),
                _ => return None,
            }
        }
        Some(key)
    }

    /// The fields of a struct that the library's `Cons` or `Empty` writes from a list's own
    /// fields, when the struct is one of them; empty otherwise.
    pub(crate) fn list_derived_fields(&mut self, sv: &StructV) -> R<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        let shape_keys = self.list_makers()?;
        if !sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if shape_keys.contains(&lit.key))) {
            return Ok(out);
        }
        for p in &sv.pieces {
            if let Piece::Lit { lit, skip, .. } = p {
                if shape_keys.contains(&lit.key) {
                    for f in lit.written.iter() {
                        if !skip.contains(f) && !matches!(f.as_str(), "first" | "rest" | "len") {
                            out.insert(f.clone());
                        }
                    }
                }
            }
        }
        // a field another piece also says something about is checked as usual
        for p in &sv.pieces {
            if let Piece::Lit { lit, skip, .. } = p {
                if !shape_keys.contains(&lit.key) {
                    for f in lit.written.iter() {
                        if !skip.contains(f) {
                            out.remove(f);
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn and_cond(&mut self, acc: Option<TermId>, c: TermId) -> TermId {
        match acc {
            None => c,
            Some(a) => self.cx.and_term(a, c),
        }
    }

    /// Whether a value (a field's, or a list's member) is known to have a value.
    fn value_state(&mut self, v: &V, span: Span) -> R<State> {
        Ok(match v {
            V::Never => State::Empty("it is `never`".into()),
            V::Guarded(c, x) => match self.value_state(x, span)? {
                State::Full => State::Maybe(*c),
                State::Empty(why) => State::Empty(why),
                State::Maybe(d) => State::Maybe(self.cx.and_term(*c, d)),
            },
            // a field that holds a struct is empty when that struct is (at any depth); what
            // it says only about its own open fields narrows it, not its owner
            // a copy of a struct being checked, at another of its steps (a handler's `state`,
            // `{ ..h, steps: … }`): whether it has a value is that struct's own question, asked
            // here already; its fields are asked where they are read, as a member of its
            // `states` is
            V::Struct(inner) if self.copy_of_checked(inner) => State::Full,
            V::Struct(inner) => {
                // (one found to have a value already, as most members of a list are: what
                // `struct_state` would say, without making the definition's key)
                if matches!(&*inner.state.borrow(), Some(Slot::Done(V::Any))) && !inner.state_read_log() {
                    return Ok(State::Full);
                }
                // (not looked for among the values needed before, `twins.rs`: making a key
                // works out the fields it is given, which costs more than the state does for
                // a member of a list needed whole, a `Series`' `history` each round)
                let key = self.definition_key(inner);
                if let Some(found) = key.as_ref().and_then(|k| self.open_memo.get(k)) {
                    return Ok(match found {
                        None => State::Full,
                        Some(why) => State::Empty(why.clone()),
                    });
                }
                let st = match self.struct_state(inner, span)? {
                    State::Maybe(c) => {
                        let st = self.open_fields_state(inner, c);
                        // as a set of structs it has a value, or none, whatever its open
                        // fields will be: so it is wherever it is needed
                        match &st {
                            State::Full => *inner.state.borrow_mut() = Some(Slot::Done(V::Any)),
                            State::Empty(why) => {
                                *inner.state.borrow_mut() =
                                    Some(Slot::Done(V::Val(Value::Str(Rc::from(why.as_str())))))
                            }
                            State::Maybe(_) => {}
                        }
                        st
                    }
                    other => other,
                };
                if let (Some(k), true) = (key, self.keeps()) {
                    match &st {
                        State::Full => {
                            self.open_memo.insert(k, None);
                        }
                        State::Empty(why) => {
                            self.open_memo.insert(k, Some(why.clone()));
                        }
                        State::Maybe(_) => {}
                    }
                }
                st
            }
            // a value chosen as the program runs: there is a value when the one chosen has one
            V::Choice(c, a, b) => {
                let (c, a, b) = (*c, a.clone(), b.clone());
                let sa = self.value_state(&a, span)?;
                let sb = self.value_state(&b, span)?;
                match (sa, sb) {
                    (State::Full, State::Full) => State::Full,
                    (State::Empty(why), State::Empty(_)) => State::Empty(why),
                    (sa, sb) => {
                        let ta = self.state_term(&sa);
                        let tb = self.state_term(&sb);
                        let nc = self.cx.not_term(c);
                        let x = self.cx.and_term(c, ta);
                        let y = self.cx.and_term(nc, tb);
                        self.maybe = "the value chosen may be empty".into();
                        State::Maybe(self.cx.or_term(x, y))
                    }
                }
            }
            V::List(l) => {
                // (a list found to have a value for good: so it is still)
                if l.known.get() & 4 != 0 {
                    return Ok(State::Full);
                }
                let mut cond: Option<TermId> = None;
                let mut lasting = true;
                let l = l.clone();
                for x in l.items.iter().chain(l.tail.iter()) {
                    // a set of lists after `..` (`[Int32, ..Ints]`) is not a value to ask
                    if !x.is_value() {
                        continue;
                    }
                    match self.value_state(&x, span)? {
                        State::Full => lasting = lasting && has_value_for_good(x),
                        State::Empty(_) => {
                            return Ok(State::Empty("a member, or its rest, is empty".into()))
                        }
                        State::Maybe(c) => cond = Some(self.and_cond(cond, c)),
                    }
                }
                match cond {
                    None => {
                        if lasting {
                            l.known.set(l.known.get() | 4);
                        }
                        State::Full
                    }
                    Some(c) => State::Maybe(c),
                }
            }
            _ => State::Full,
        })
    }
}

impl Ev {
    /// Whether `inner` is a copy (`{ ..s, … }`) of a struct being checked: made of that
    /// struct's literals.
    fn copy_of_checked(&self, inner: &Rc<StructV>) -> bool {
        let copied: Vec<usize> = inner
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, copied: true, .. } => Some(lit.key),
                _ => None,
            })
            .collect();
        !copied.is_empty()
            && self.checking_structs.iter().any(|s| {
                copied.iter().all(|k| s.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == *k)))
            })
    }

    /// A state as the Bool term that holds exactly when there is a value.
    fn state_term(&mut self, st: &State) -> TermId {
        match st {
            State::Full => self.cx.const_bool(true),
            State::Empty(_) => self.cx.const_bool(false),
            State::Maybe(c) => *c,
        }
    }

    /// A struct held in a field that has a value exactly when `c` holds. When `c` is only
    /// about the struct's own open fields (its `left` and `right`, say), it does not narrow
    /// the struct that holds it: the field holds a set of structs, which is empty only when
    /// no choice of those open fields gives a value (section 3).
    fn open_fields_state(&mut self, inner: &StructV, c: TermId) -> State {
        // A struct whose pieces mention nothing of the place it is written (no field of a
        // struct around it, no name an arm made: `definition_key`) can only be narrowed by
        // its own open fields, and the values its own patterns make of them. Otherwise `c`
        // is its own unless it reads a value from Rust or a field of a struct around it
        // (one being asked about now): values its own open fields make, and the values not
        // known its arms make of them, are its own.
        if self.definition_key(inner).is_none() {
            let mut roots = BTreeSet::new();
            let mut outside = false;
            let mut seen = BTreeSet::new();
            self.term_roots(c, &mut roots, &mut outside, &mut seen);
            let own = inner.inst.get();
            let owners: Vec<TermId> = self
                .checking_structs
                .iter()
                .filter_map(|sv| sv.inst.get())
                .filter(|t| Some(*t) != own)
                .collect();
            if outside || roots.iter().any(|r| owners.contains(r)) {
                return State::Maybe(c);
            }
        }
        if self.cx.prove(c) == V3::No {
            State::Empty("no choice of its open fields gives a value".into())
        } else {
            State::Full
        }
    }

    /// The values not known that a term is made from: the structs whose open fields it reads
    /// (`roots`), and whether it reads anything else not known (a value from Rust, a value a
    /// pattern or a walk made).
    fn term_roots(
        &self,
        t: TermId,
        roots: &mut BTreeSet<TermId>,
        outside: &mut bool,
        seen: &mut BTreeSet<TermId>,
    ) {
        if !seen.insert(t) {
            return;
        }
        match &self.cx.terms[t as usize] {
            crate::cx::Term::Sym(_) => {
                roots.insert(t);
            }
            crate::cx::Term::Const(_) => {}
            crate::cx::Term::Port(_) | crate::cx::Term::Param(..) => *outside = true,
            crate::cx::Term::Field(x, _) => {
                let x = *x;
                self.term_roots(x, roots, outside, seen)
            }
            other => {
                for k in other.children() {
                    self.term_roots(k, roots, outside, seen);
                }
            }
        }
    }
}

/// The names a place gives that are not the file's or the library's: the fields of the structs
/// around it and the names arms made.
impl Ev {
    /// Whether a field is one nothing decides: given (written with a set or a value), and
    /// not computed from a field of its struct or of any struct or pattern around it
    /// (`twice: per_km * 2.0` inside `pace` is computed; `km: Float64` is given). What the
    /// web REPL lets a person edit.
    pub fn field_is_input(&self, sv: &StructV, f: &str) -> bool {
        if !self.field_is_given(sv, f) {
            return false;
        }
        for p in &sv.pieces {
            if let Piece::Lit {
                lit,
                skip,
                env,
                group,
                ..
            } = p
            {
                if skip.contains(f) || !lit.written.contains(f) {
                    continue;
                }
                let mut names = place_names(env);
                names.extend(group.names.borrow().iter().cloned());
                // (a member every struct has, `self`, is a name of the braces: `owners.rs`)
                names.extend(self.owners.every.iter().cloned());
                names.extend(lit.written.iter().cloned());
                for st in &lit.stmts {
                    if let ast::Left::Pattern(ast::Pattern {
                        kind: ast::PatternKind::Name(n),
                        ..
                    }) = &st.left
                    {
                        if n.name == f && super::library::mentions(&st.right, &names) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    /// Whether a field's value is a computation rather than data: a struct still waiting for
    /// a field it is given that may be anything (`_`), as an operator's `left` and `right`
    /// are (section 9). Such a field has nothing to keep, give or show; it is used where
    /// something gives it what it waits for. Told by what the field holds, never by its
    /// name: an input called `add` is data like any other.
    pub fn is_computation(&mut self, v: &V, span: proc_macro2::Span) -> bool {
        let V::Struct(s2) = v else {
            return false;
        };
        let s2 = s2.clone();
        for g in s2.fields() {
            if !self.field_is_given(&s2, &g) {
                continue;
            }
            // (`_`, or a value not known yet that may be anything)
            let anything = match self.field(&s2, &g, span) {
                Ok(V::Any) => true,
                Ok(V::Res(_, s)) => matches!(*s, V::Any),
                _ => false,
            };
            if anything {
                return true;
            }
        }
        false
    }

    /// [`is_computation`](Self::is_computation) of the field `f` of `sv`.
    pub fn field_is_computation(&mut self, sv: &Rc<StructV>, f: &str, span: proc_macro2::Span) -> bool {
        match self.field(sv, f, span) {
            Ok(v) => self.is_computation(&v, span),
            Err(_) => false,
        }
    }
}

/// The names a place gives: the fields of the structs around it and the names arms made.
fn place_names(env: &Env) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cur = Some(env.clone());
    while let Some(e) = cur {
        match &e.frame {
            Frame::Struct { group, .. } => {
                out.extend(group.names.borrow().iter().cloned());
                out.extend(every_struct().iter().cloned());
            }
            Frame::Refined(r) => out.extend(r.iter().cloned()),
            Frame::Local(m) => out.extend(m.keys().map(|k| k.to_string())),
            Frame::Member { name, .. } => {
                out.insert(name.clone());
            }
            _ => {}
        }
        cur = e.parent.clone();
    }
    out
}

/// Whether a place (`env`) has a name of `names`: a field of a struct around it, or a name
/// an arm made.
fn place_has_any(env: &Env, names: &BTreeSet<String>, own_refined: bool) -> bool {
    let mut cur = Some(env);
    let mut first = true;
    while let Some(e) = cur {
        let found = match &e.frame {
            Frame::Struct { group, .. } => {
                let g = group.names.borrow();
                let every = every_struct();
                names.iter().any(|n| g.contains(n) || every.contains(n))
            }
            // (the fields of `A` in `A: { … }`, just around the braces, are the value's own:
            // with `own_refined`, a name of them is not of the place. Further out, they are
            // the fields of a value around, which is a place)
            Frame::Refined(_) if own_refined && first => false,
            Frame::Refined(r) => names.iter().any(|n| r.contains(n)),
            Frame::Local(m) => names.iter().any(|n| m.contains_key(&graph_syntax::book::Sym::of(n))),
            Frame::Member { name, .. } => names.contains(name),
            _ => false,
        };
        if found {
            return true;
        }
        // (`A: B: { … }` puts one such frame for each, side by side)
        first = first && matches!(e.frame, Frame::Refined(_));
        cur = e.parent.as_ref();
    }
    false
}

impl Ev {
    /// Whether a literal mentions a name of the place it is written: a field of a struct
    /// around it, or a name an arm made.
    pub(crate) fn mentions_place(&self, lit: &Lit, env: &Env) -> bool {
        // (an `id` in the braces of a field is the thing at that field of the struct's place:
        // a struct of such a literal is a thing of its own wherever it is made, `id_at_place`)
        if self.writes_place_id(lit) {
            return true;
        }
        let free = self.lit_free(lit);
        if free.is_empty() {
            return false;
        }
        // (a program kept for a run of events: `A: { … }` reading `A`'s fields is a
        // definition still, known by its place in the source, `vol.rs`)
        let vol = self.vol_on();
        // (asked again for each struct made of the literal in that scope: kept while the scope
        // lives, by the literal and the scope; only when it does, since the names of a scope
        // only grow while its definition is read, `eval_def`)
        let k = (lit.key, Rc::as_ptr(env) as usize, vol);
        if let Some((w, _)) = self.mentions.borrow().get(&k) {
            if w.strong_count() > 0 {
                return true;
            }
        }
        let found = place_has_any(env, &free, vol);
        if !found {
            return false;
        }
        let mut m = self.mentions.borrow_mut();
        if m.len() > 2 * self.mentions_mark.get() + 1024 {
            m.retain(|_, (w, _)| w.strong_count() > 0);
            self.mentions_mark.set(m.len());
        }
        m.insert(k, (Rc::downgrade(env), found));
        found
    }

    /// Whether the literal writes an `id` in the braces of a field of its statement (`Counter:
    /// { plus: button: { id, … } }`): kept in the literal.
    fn writes_place_id(&self, lit: &Lit) -> bool {
        match lit.place_id.get() {
            1 => return false,
            2 => return true,
            _ => {}
        }
        // (a bare `id`: `id[k]` is keyed by its key and the place of the struct it is made
        // in, not by the place of a field, `keyed_id`)
        let mut keyed = std::collections::HashSet::new();
        let mut ids = Vec::new();
        for st in lit.stmts.iter().chain(lit.conds.iter()) {
            st.each_expr(&mut |e| match &e.kind {
                ast::ExprKind::Index { base, .. } if matches!(base.kind, ast::ExprKind::Id { .. }) => {
                    keyed.insert(&**base as *const ast::Expr);
                }
                ast::ExprKind::Id { field: Some(f), .. } if f != "id" => ids.push(e as *const ast::Expr),
                _ => {}
            });
        }
        let found = ids.iter().any(|e| !keyed.contains(e));
        lit.place_id.set(if found { 2 } else { 1 });
        found
    }

    /// The names a literal mentions freely: not counting names made inside it (its own
    /// fields, and the names its patterns make). Worked out once for each literal (`lits`
    /// holds one `Lit` for each literal of the source, by `key`).
    fn lit_free(&self, lit: &Lit) -> Rc<BTreeSet<String>> {
        if let Some(f) = self.lit_free.borrow().get(&lit.key) {
            return f.clone();
        }
        let mut free = BTreeSet::new();
        let bound: BTreeSet<String> = lit.written.iter().cloned().collect();
        // (inside the literal's own braces: a member every struct has, `self`, is its own,
        // unless it is copied, `{ ..self, … }`)
        let braces = u32::from(!copies_every(&lit.copies));
        for st in lit.stmts.iter().chain(lit.conds.iter()).chain(lit.whole.iter()) {
            let mut levels = Levels::of(&bound);
            levels.braces = braces;
            free_in_stmt_at(st, &mut levels, &mut free);
        }
        for c in &lit.copies {
            let mut levels = Levels::of(&bound);
            levels.braces = braces;
            free_at(c, &mut levels, &mut free);
        }
        let free = Rc::new(free);
        self.lit_free.borrow_mut().insert(lit.key, free.clone());
        free
    }
}

pub(crate) fn free_in_stmt(st: &ast::Statement, bound: &BTreeSet<String>, free: &mut BTreeSet<String>) {
    let mut levels = Levels::of(bound);
    free_in_stmt_at(st, &mut levels, free);
}

/// The names an expression mentions that are not made inside it or in `bound`.
pub(crate) fn free_in(e: &ast::Expr, bound: &BTreeSet<String>, free: &mut BTreeSet<String>) {
    let mut levels = Levels::of(bound);
    free_at(e, &mut levels, free);
}

/// The names made around a place, each with how many scopes around it make it (one scope,
/// `bound`, to begin with): `^name` skips as many of them as it has `^`s (section 3).
/// (One table, counted up as a scope is entered and down as it is left: a walk of a long
/// text of nested braces does not copy what is around at each level.)
struct Levels<'a> {
    counts: FastMap<&'a str, u32>,
    /// The names of the scopes entered, one after another, and where each scope's begin.
    entered: Vec<&'a str>,
    /// The members every struct has (`self`, `owners.rs`), which every braces make, and how
    /// many braces are around.
    every: Rc<BTreeSet<String>>,
    braces: u32,
}

thread_local! {
    /// The members every struct has, as the evaluator of this thread read them from the
    /// statements whose path begins with a pattern (`Ev::settle_owners`): names every braces
    /// make, for the names a text reads freely.
    static EVERY_STRUCT: std::cell::RefCell<Rc<BTreeSet<String>>> = Default::default();
}

/// The members every struct has (`self`), for the names a text reads freely (`Levels`) and the
/// names a place gives (`place_names`).
pub(crate) fn set_every_struct(names: &BTreeSet<String>) {
    EVERY_STRUCT.with(|e| *e.borrow_mut() = Rc::new(names.clone()));
}

pub(crate) fn every_struct() -> Rc<BTreeSet<String>> {
    EVERY_STRUCT.with(|e| e.borrow().clone())
}

/// Whether braces with these copies copy a member every struct has (`{ ..self, … }`): the
/// member then keeps its outer meaning in them.
fn copies_every<'a>(copies: impl IntoIterator<Item = &'a ast::Expr>) -> bool {
    let every = every_struct();
    !every.is_empty() && copies.into_iter().any(|c| c.root_name().is_some_and(|n| every.contains(n.name.as_str())))
}

impl<'a> Levels<'a> {
    fn of(bound: &'a BTreeSet<String>) -> Levels<'a> {
        Levels { counts: bound.iter().map(|n| (n.as_str(), 1)).collect(), entered: Vec::new(), every: every_struct(), braces: 0 }
    }
    fn get(&self, n: &str) -> u32 {
        let own = self.counts.get(n).copied().unwrap_or(0);
        if self.braces > 0 && self.every.contains(n) {
            own + self.braces
        } else {
            own
        }
    }
    /// A scope more, which makes `names` (each once); `leave` with what this gives.
    fn enter(&mut self, names: impl IntoIterator<Item = &'a str>) -> usize {
        let mark = self.entered.len();
        for n in names {
            if !self.entered[mark..].contains(&n) {
                self.entered.push(n);
                *self.counts.entry(n).or_default() += 1;
            }
        }
        mark
    }
    fn leave(&mut self, mark: usize) {
        for n in self.entered.drain(mark..) {
            if let Some(c) = self.counts.get_mut(n) {
                *c -= 1;
            }
        }
    }
}

/// `n` noted as read freely (a text made only the first time).
fn note_free(free: &mut BTreeSet<String>, n: &str) {
    if !free.contains(n) {
        free.insert(n.to_string());
    }
}

fn free_in_stmt_at<'a>(st: &'a ast::Statement, levels: &mut Levels<'a>, free: &mut BTreeSet<String>) {
    free_at(&st.right, levels, free);
    match &st.left {
        ast::Left::Condition(c) => free_at(c, levels, free),
        ast::Left::Pattern(p) => free_in_pat(p, levels, free),
    }
}

/// The names a pattern makes, each once.
fn pattern_names<'a>(p: &'a ast::Pattern, out: &mut Vec<&'a str>) {
    out.extend(p.names().into_iter().map(|n| n.name.as_str()));
}

fn free_at<'a>(e: &'a ast::Expr, bound: &mut Levels<'a>, free: &mut BTreeSet<String>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(n) => {
            if bound.get(&n.name) == 0 {
                note_free(free, &n.name);
            }
        }
        K::Number(_)
        | K::Text(_)
        | K::Regex(_)
        | K::Bool(_)
        | K::Any
        | K::Never
        | K::Id { .. }
        | K::Subject
        | K::FieldName(_) => {}
        K::Section(x) => free_at(x, bound, free),
        // `^name`: the `name` past the `up` nearest scopes that make it: made here when more
        // scopes around make it than that (`{ start }` in braces inside braces that make
        // `start` is the outer braces' `start`), else a name from outside
        K::Outer { name, up } => {
            if bound.get(&name.name) <= *up {
                note_free(free, &name.name);
            }
        }
        K::Is { value, pattern } => {
            free_at(value, bound, free);
            free_in_pat(pattern, bound, free);
        }
        K::Field { base, .. } => free_at(base, bound, free),
        K::Index { base, index } => {
            free_at(base, bound, free);
            free_at(index, bound, free);
        }
        K::Slice { base, from, to } => {
            free_at(base, bound, free);
            if let Some(x) = from {
                free_at(x, bound, free);
            }
            if let Some(x) = to {
                free_at(x, bound, free);
            }
        }
        K::Range { from, to } => {
            free_at(from, bound, free);
            if let Some(x) = to {
                free_at(x, bound, free);
            }
        }
        K::Neg(x) | K::Not(x) | K::In(x) => free_at(x, bound, free),
        K::Bound { value, .. } => free_at(value, bound, free),
        K::Binary { left, right, .. } => {
            free_at(left, bound, free);
            free_at(right, bound, free);
        }
        K::List { items, rest } => {
            for i in items {
                free_at(i, bound, free);
            }
            if let Some(r) = rest {
                free_at(r, bound, free);
            }
        }
        K::Concat { parts, .. } => {
            for p in parts {
                free_at(p.inner(), bound, free);
            }
        }
        K::Repeat { group, count } => {
            free_at(group, bound, free);
            free_at(count, bound, free);
        }
        K::Struct { entries } => {
            // the braces make their fields
            let mut names: Vec<&'a str> = Vec::new();
            for en in entries {
                if let ast::Entry::Statement(s) = en {
                    if let ast::Left::Pattern(p) = &s.left {
                        pattern_names(p, &mut names);
                    }
                }
            }
            let mark = bound.enter(names);
            let own_every = !copies_every(entries.iter().filter_map(|en| match en {
                ast::Entry::Copy { from, .. } => Some(from),
                _ => None,
            }));
            bound.braces += u32::from(own_every);
            for en in entries {
                match en {
                    ast::Entry::Statement(s) => free_in_stmt_at(s, bound, free),
                    ast::Entry::Copy { from, .. } => free_at(from, bound, free),
                    ast::Entry::Rule(r) => {
                        let mut names: Vec<&'a str> = Vec::new();
                        pattern_names(&r.key, &mut names);
                        let mark = bound.enter(names);
                        free_in_pat(&r.key, bound, free);
                        free_at(&r.value, bound, free);
                        bound.leave(mark);
                    }
                }
            }
            bound.braces -= u32::from(own_every);
            bound.leave(mark);
        }
        K::ListFor(fo) | K::StructFor(fo) => {
            // a `for` is one scope: the names its patterns make
            let mut names: Vec<&'a str> = Vec::new();
            for c in &fo.clauses {
                pattern_names(&c.pattern, &mut names);
            }
            let mark = bound.enter(names);
            for ast::Clause { pattern, list, .. } in &fo.clauses {
                free_at(list, bound, free);
                free_in_pat(pattern, bound, free);
            }
            free_at(&fo.body, bound, free);
            bound.leave(mark);
        }
        K::Match { subject, arms } => {
            free_at(subject, bound, free);
            for a in arms {
                let mut names: Vec<&'a str> = Vec::new();
                pattern_names(&a.pattern, &mut names);
                let mark = bound.enter(names);
                free_in_pat(&a.pattern, bound, free);
                free_at(&a.result, bound, free);
                bound.leave(mark);
            }
        }
    }
}

/// The names a pattern looks up (in its sets and tests; a bare name is made, or is a
/// top-level name, which is no name of the place).
fn free_in_pat<'a>(p: &'a ast::Pattern, bound: &mut Levels<'a>, free: &mut BTreeSet<String>) {
    use ast::PatternKind as P;
    match &p.kind {
        P::Name(_) | P::Any => {}
        P::Test(e) => free_at(e, bound, free),
        P::Within { pattern, set } => {
            free_in_pat(pattern, bound, free);
            free_at(set, bound, free);
        }
        P::List { items, rest } => {
            for i in items {
                free_in_pat(i, bound, free);
            }
            if let Some(r) = rest {
                free_in_pat(r, bound, free);
            }
        }
        P::Struct { fields } => {
            for fp in fields {
                free_in_pat(&fp.pattern, bound, free);
            }
        }
        P::Seq { parts } => {
            for x in parts {
                free_in_pat(x.inner(), bound, free);
            }
        }
    }
}

/// The names a statement uses (not counting those made inside it: the fields of its braces,
/// the names a `for` or an arm makes).
pub(crate) fn stmt_free_names(st: &ast::Statement) -> BTreeSet<String> {
    let mut free = BTreeSet::new();
    free_in_stmt(st, &BTreeSet::new(), &mut free);
    free
}

/// The names an expression uses (not counting those made inside it).
pub(crate) fn free_names(e: &ast::Expr) -> BTreeSet<String> {
    let mut free = BTreeSet::new();
    free_in(e, &BTreeSet::new(), &mut free);
    free
}

/// Whether an expression uses `name` (not counting a `name` made inside it).
pub(crate) fn expr_uses(e: &ast::Expr, name: &str) -> bool {
    let mut free = BTreeSet::new();
    free_in(e, &BTreeSet::new(), &mut free);
    free.contains(name)
}


/// Whether a value found to have one (`value_state` gave `Full`) has one whatever is asked
/// later: a value that is no struct, list or choice; a struct found to have a value
/// (`struct_state`, kept, read from no log); a list found so (`ListV::known`). Not a struct
/// taken as having one only while it is being checked.
fn has_value_for_good(x: &V) -> bool {
    match x {
        V::Never | V::Guarded(..) | V::Choice(..) => false,
        V::Struct(s) => matches!(&*s.state.borrow(), Some(Slot::Done(V::Any))) && !s.state_read_log(),
        V::List(l) => l.known.get() & 4 != 0,
        _ => true,
    }
}
