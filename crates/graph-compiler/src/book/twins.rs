//! Two things with the same definition are the same thing (book section 1): a struct value
//! made again from the same definition and given the same values is the value made before,
//! with every field it has worked out already.
//!
//! A struct is needed (`need_struct`) each time a field of it is read with `.`, and a struct
//! that is needed has every field worked out (section 3, `strict.rs`). Narrowing makes a new
//! struct value each time it is written (`render: { view: card }` in two places, `replace & {
//! text: name, … }` for every name, `esc & { text: words }` for the same words again), so the
//! same fields were worked out again for each. Here a struct value, the first time it is
//! needed, is given a key: the definitions it is made of and the values it is given. When a
//! value with the same key was needed before, that value is used instead, and nothing is
//! worked out again.
//!
//! The key, piece by piece:
//!
//! - a literal that mentions no name of the place it is written (no field of a struct around
//!   it, no name an arm made): it is the same set wherever it is made, so it is known by its
//!   place in the source (as in `strict.rs`, "once per definition");
//! - a literal that does mention such names and only gives fields (`{ text: amp, this: "<" }`:
//!   statements `name: …`, no conditions, no `..`): what it says is the values of those
//!   fields, so it is known by them (the struct's own fields, which are those values met with
//!   what the other pieces say);
//! - a field given as a worked-out value, or provided by the library: by its value, or its
//!   name;
//! - a field a definition gives without mentioning the others (`len: 0`, `n: Int32`) is the
//!   definition's own, the same wherever it is made; but when it is still a set of many
//!   values (a definition not yet given its inputs) the struct is a set, not one value, and
//!   has no key: two of them are not one value;
//! - anything else (a value not known when compiling, a literal with conditions that mentions
//!   the place): no key, and the value is its own.
//!
//! Values are compared as `same_value` does for scalars, member by member for lists, and by
//! the value itself for structs (each first replaced by its own twin, so equal structs made
//! in two places count as the same).

use super::eval::{Ev, R};
use super::val::*;
use crate::value::Value;
use num_rational::BigRational;
use proc_macro2::Span;
use std::rc::Rc;

/// A value as a key: equal keys are the same value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum VKey {
    /// (shared with the value: a number is not copied to be a key)
    Num(Rc<BigRational>),
    F64(u64),
    F32(u32),
    Str(Rc<str>),
    Tag(usize),
    Struct(usize),
    List(Vec<VKey>, Option<Box<VKey>>),
    Gen(usize, usize),
    /// A set held as one value (`== S`), by where the set is kept.
    Held(usize),
    /// A struct with no key (a set, `NewTodo` waiting for its `value`), known by what it is
    /// made of: each literal and the scope it is seen from, and the values given. Two made of
    /// the same pieces are the same.
    Shape(Vec<(usize, usize, bool, Vec<String>)>, Vec<(String, VKey)>, Vec<String>),
}

impl VKey {
    /// Whether the key names a value by its address (a struct, a list worked out a member at
    /// a time), anywhere inside it.
    fn by_address(&self) -> bool {
        match self {
            VKey::Struct(_) | VKey::Gen(..) | VKey::Shape(..) | VKey::Held(_) => true,
            VKey::List(xs, tail) => xs.iter().any(VKey::by_address) || tail.as_ref().is_some_and(|t| t.by_address()),
            _ => false,
        }
    }
}

/// A struct value kept for the next with the same key. A key made only of values (texts,
/// numbers, …) may be met again at any time, so its struct is kept, with the values it
/// names. A key that names a value by its address can be met again only while that value
/// lives, and the struct holds the values it was given: so the struct is held weakly, and
/// the entry answers while it lives (when it is gone, a value made later at the same
/// address is not taken for it).
pub enum Held {
    /// (the values the key names, kept alive so that their addresses stay theirs)
    Kept(Rc<StructV>, #[allow(dead_code)] Vec<V>, std::cell::Cell<u64>),
    Weakly(std::rc::Weak<StructV>),
}

impl Held {
    pub fn get(&self) -> Option<Rc<StructV>> {
        match self {
            Held::Kept(s, ..) => Some(s.clone()),
            Held::Weakly(w) => w.upgrade(),
        }
    }

    fn alive(&self) -> bool {
        match self {
            Held::Kept(..) => true,
            Held::Weakly(w) => w.strong_count() > 0,
        }
    }
}

/// One piece of a struct as a key.
#[derive(Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
enum Part {
    /// A literal known by its place, the fields it leaves to a copy, and whether it is a copy.
    Def(usize, Rc<std::collections::BTreeSet<String>>, bool),
    /// A field known by its value (the index of the value in `values`).
    Given(Rc<str>, usize),
    Provided(String),
    /// A rule, known by the rule itself (what it says of which names, written once).
    Rule(usize),
    /// A name worked out again each round of the event runtime's log, which the definition
    /// mentions (`vol.rs`), known by its value (the index of the value in `values`).
    Name(usize, usize),
}

/// A struct's key: its pieces, and the values its given fields hold.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct SKey {
    parts: Vec<Part>,
    values: Vec<VKey>,
}


/// The longest list a key is made of member by member (longer lists are their own value: a
/// key costs as much to make as the list is long).
const KEY_LIST_MAX: usize = 4096;

/// The same, in the plain way of working out values: a list given by its members is rarely
/// met again member for member once it is long (an accumulator, `[..^toks, t]`, is a new
/// list at each step), and each step's key held all of it again (quadratic in the list).
/// A program kept for a run of events meets its long lists again each round (a page's
/// rows), and keys them up to `KEY_LIST_MAX`.
const KEY_LIST_PLAIN_MAX: usize = 16;

/// How deep structs given to structs are looked for among those needed before.
const KEY_DEPTH_MAX: u32 = 32;

impl Ev {
    /// The value to use for `sv` where it is needed: one with the same key needed before, or
    /// `sv` itself (then kept for the next).
    pub fn twin(&mut self, sv: Rc<StructV>, span: Span) -> R<Rc<StructV>> {
        if let Some(t) = sv.twin.borrow().as_ref() {
            return Ok(t.clone());
        }
        // (the value interpreter's side of an agreement run works each value out anew: a
        // twin would be the evaluator's, worked out just before, `interp.rs`)
        if self.interp_no_twins {
            return Ok(sv);
        }
        // (a program kept for a run of events looks for the twin of a value whose state was
        // worked out too: what was worked out of it is worked out of the twin, `vol.rs`)
        let worked = sv.state.borrow().is_some() && !self.vol_on();
        if sv.keyed.get() || worked || sv.inst.get().is_some() || matches!(&*sv.state.borrow(), Some(Slot::Busy)) {
            return Ok(sv);
        }
        sv.keyed.set(true);
        // (a definition whose values are rarely met again is keyed only now and then: a key
        // only saves work, and a definition met again is keyed again from its next hit,
        // `TwinCount`)
        let def = self.twin_def(&sv);
        if let Some(d) = def {
            if !self.twin_counts.entry(d).or_default().keys() {
                return Ok(sv);
            }
        }
        self.twin_keyed(sv, def, span)
    }

    /// `twin` of a value its definition's count says is keyed (`TwinCount::keys`, asked
    /// already), `def` the definition counted (`twin_def`).
    pub(crate) fn twin_keyed(&mut self, sv: Rc<StructV>, def: Option<usize>, span: Span) -> R<Rc<StructV>> {
        // (what the key reads is what the value is; the one who needs it reads its fields
        // after, and notes then what they read: `vol.rs`)
        // (the value interpreter works out what the key reads, the fields the value is given,
        // where it works the value out: `interp.rs`)
        if self.interp != super::interp::Interp::Off && self.interp_depth > 0 {
            self.fast_given(&sv, span);
        }
        self.vol_push();
        let made = self.struct_key(&sv, span);
        self.vol_pop_alone();
        if made.is_none() {
            sv.keyless.set(true);
            super::eval::profile_struct("TW-keyless", &sv);
        }
        let Some((key, keep)) = made else {
            return Ok(sv);
        };
        sv.has_key.set(true);
        // (looked up once: a key is as long as what the struct was given)
        let found = match self.twins.get(&key) {
            Some(held) => {
                if let Held::Kept(_, _, used) = held {
                    used.set(self.round);
                }
                held.get()
            }
            None => None,
        };
        // (one the collector emptied is not used: `collect.rs`)
        if let Some(t) = found.filter(|t| !t.forgotten.get()) {
            // (a value being worked out is not used: what it is still working out would be
            // taken as needing itself)
            let busy = matches!(&*t.state.borrow(), Some(Slot::Busy))
                || t.memo.borrow().values().any(|s| matches!(s, Slot::Busy));
            let still = !busy && (!self.vol_on() || self.twin_still(&t, span));
            if still {
                if let Some(d) = def {
                    self.twin_counts.entry(d).or_default().hit();
                }
                let t = t.clone();
                *sv.twin.borrow_mut() = Some(t.clone());
                super::eval::profile_struct("TW-hit", &sv);
                return Ok(t);
            }
            if busy {
                return Ok(sv);
            }
            // (no longer the value: the one made now takes its place)
            super::eval::profile_struct("TW-stale", &sv);
        } else {
            super::eval::profile_struct("TW-new", &sv);
        }
        sv.set_kept_round(self.vol.round);
        let held = if key.values.iter().any(VKey::by_address) {
            Held::Weakly(Rc::downgrade(&sv))
        } else {
            Held::Kept(sv.clone(), keep, std::cell::Cell::new(self.round))
        };
        self.twins.insert(key, held);
        let mut mark = self.cache_marks[3];
        prune_dead(&mut self.twins, Held::alive, &mut mark);
        self.cache_marks[3] = mark;
        Ok(sv)
    }

    /// The struct `sv` is when it is one value, a key of a rule (`rules.rs`): the one made
    /// before with the same key, or `sv` itself when it has a key. `None` for a struct that has
    /// none (a set of many structs, a field given later).
    pub(crate) fn struct_as_key(&mut self, sv: &Rc<StructV>, span: Span) -> Option<Rc<StructV>> {
        if sv.keyless.get() {
            return None;
        }
        let t = self.twin(sv.clone(), span).ok()?;
        if !Rc::ptr_eq(&t, sv) || t.has_key.get() {
            return Some(t);
        }
        if t.keyless.get() {
            return None;
        }
        // (keyed only now and then, `twin_counts`: whether it has a key at all)
        self.vol_push();
        let made = self.struct_key(sv, span);
        self.vol_pop_alone();
        made.map(|_| {
            sv.has_key.set(true);
            sv.clone()
        })
    }

    /// The definition whose keys `twin_counts` counts for `sv` (its first literal), when its
    /// keys may be made only now and then: in the plain way of working out known values
    /// (`tail_mode`), and for a struct none of whose literals writes an `id` (a value used
    /// for its twin is that value's thing, `id_anchor`). `None`: always keyed.
    pub(crate) fn twin_def(&mut self, sv: &StructV) -> Option<usize> {
        if !self.tail_mode() || sv.place.borrow().is_some() {
            return None;
        }
        let mut first = None;
        for p in &sv.pieces {
            if let Piece::Lit { lit, .. } = p {
                if self.lit_writes_id(lit) {
                    return None;
                }
                first.get_or_insert(lit.key);
            }
        }
        first
    }

    /// Whether a literal writes `id` anywhere in it (kept by the literal).
    pub(crate) fn lit_writes_id(&mut self, lit: &Lit) -> bool {
        if let Some(&b) = self.lit_ids.get(&lit.key) {
            return b;
        }
        let mut any = false;
        let mut see = |e: &graph_syntax::book::Expr| any |= matches!(e.kind, graph_syntax::book::ExprKind::Id { .. });
        for st in lit.stmts.iter().chain(lit.conds.iter()).chain(lit.whole.iter()) {
            st.each_expr(&mut see);
        }
        for c in &lit.copies {
            c.each(&mut see);
        }
        for r in &lit.rules {
            r.each_expr(&mut see);
        }
        self.lit_ids.insert(lit.key, any);
        any
    }

    fn struct_key(&mut self, sv: &Rc<StructV>, span: Span) -> Option<(SKey, Vec<V>)> {
        // (made as long as they will be: a key is made for most structs needed)
        let mut parts = Vec::with_capacity(sv.pieces.len() + 4);
        let mut names: smallvec::SmallVec<[usize; 4]> = smallvec::SmallVec::new();
        // (the names shared, `memo_key_of`)
        let mut given: smallvec::SmallVec<[Rc<str>; 8]> = smallvec::SmallVec::new();
        for p in &sv.pieces {
            match p {
                Piece::Lit {
                    lit,
                    skip,
                    env,
                    copied,
                    ..
                } => {
                    if !self.mentions_place(lit, env) {
                        parts.push(Part::Def(lit.key, skip.clone(), *copied));
                        // (a topic it reads is not part of the key: a value found by it in a
                        // later round has what it read of the topic worked out again,
                        // `vol.rs`, `twin_still`)
                        for &i in self.reset_mentioned(lit, skip, env).iter() {
                            if self.vol.roots.binary_search(&i).is_err() {
                                names.push(i);
                            }
                        }
                    } else if lit.conds.is_empty()
                        // (a copy, `{ ..m, steps: s }`, is the pieces it copied, each a piece
                        // of this value, and the fields it gives: kept so for a log's rounds)
                        && (lit.copies.is_empty() || self.vol_on())
                        // (a piece a copy took from a value, `{ ..row, key }`: its fields are
                        // the copy's, worked out where the piece was written, and known by
                        // their values as the value's are)
                        && (!*copied || self.vol_on())
                        && lit.stmts.iter().all(|st| {
                            matches!(
                                &st.left,
                                graph_syntax::book::Left::Pattern(graph_syntax::book::Pattern {
                                    kind: graph_syntax::book::PatternKind::Name(_),
                                    ..
                                })
                            )
                        })
                    {
                        for n in lit.written.iter().filter(|n| !skip.contains(*n)) {
                            given.push(self.key_of(None, n));
                        }
                    } else {
                        return None;
                    }
                }
                Piece::Given { name, .. } => given.push(self.key_of(None, name)),
                // (a field not worked out yet: its value is not known to be one)
                Piece::Later { .. } => return None,
                Piece::Provided { name, .. } => parts.push(Part::Provided(name.to_string())),
                // a rule says the same of the same names in every struct that holds it
                Piece::Rule(r) => parts.push(Part::Rule(Rc::as_ptr(r) as usize)),
            }
        }
        // a field a definition gives (`n: Int32`, `len: 0`, `add: { … }`: written without
        // the other fields) is the same in every value of the definition when it is one
        // value. A struct whose such field is still a set of many values (`f` before it is
        // given its `n`) is a set, not one value, and has no key. (A struct there, such as an
        // operator field with open `left` and `right`, is the definition's own, the same
        // wherever it is made: it is not part of the key, and not looked into.)
        // (a struct made only of literals written where the file's names are, mentioning no
        // place: a definition, or a copy of one read by its name, `top_ref`. Its fields are
        // the same in every copy, so whether each it gives is one value is found once: a large
        // table read by its name, `html_attributes[k]`, worked out each of its fields again
        // for the key of every copy)
        let top_lits = given.is_empty()
            && names.is_empty()
            && !self.vol_on()
            && self.ins.is_none()
            && self.export_reads.is_none()
            && !self.for_rust
            && self.declare == 0
            && sv.pieces.iter().all(|p| matches!(p, Piece::Lit { env, .. } if env.parent.is_none() || matches!(env.frame, Frame::File | Frame::Library | Frame::Scope(_))));
        let fixed_key: Option<smallvec::SmallVec<[(usize, usize, usize, bool); 2]>> = top_lits.then(|| {
            sv.pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Lit { lit, env, skip, copied, .. } => Some((Rc::as_ptr(lit) as usize, Rc::as_ptr(env) as usize, Rc::as_ptr(skip) as usize, *copied)),
                    _ => None,
                })
                .collect()
        });
        let known_values = fixed_key.as_ref().is_some_and(|k| self.fixed_values.contains_key(k));
        let mut fixed: smallvec::SmallVec<[&String; 8]> = smallvec::SmallVec::new();
        for p in sv.pieces.iter().filter(|_| !known_values) {
            if let Piece::Lit { lit, skip, .. } = p {
                for n in lit.written.iter().filter(|n| !skip.contains(*n)) {
                    if !given.iter().any(|g| **g == **n) && !fixed.contains(&n) && self.field_is_given(sv, n) {
                        fixed.push(n);
                    }
                }
            }
        }
        // (a field that reads a field of another struct being worked out has no key yet:
        // `outer_field`)
        for n in &fixed {
            match self.outer_field(sv, n, span)?.ok()? {
                V::Val(_) | V::Struct(_) => {}
                V::List(l) if l.items.iter().all(|x| matches!(x, V::Val(_))) && l.tail.is_none() => {}
                // (a program kept for a run of events: a field the definition gives that is a
                // value, such as a list of elements, is part of the key, `vol.rs`)
                V::List(_) if self.vol_on() => given.push(memo_key_of(n)),
                _ => return None,
            }
        }
        // (held: the literals, scopes and skips the key names by address stay theirs)
        if let (Some(k), false) = (fixed_key, known_values) {
            let held: Vec<Piece> = sv.pieces.clone();
            self.fixed_values.insert(k, held);
        }
        given.sort();
        given.dedup();
        let mut values = Vec::with_capacity(given.len() + names.len());
        let mut keep = Vec::with_capacity(given.len() + names.len());
        // (kept for the event runtime only, `vol.rs`: nothing else reads it)
        if self.vol_on() || self.ins.is_some() {
            sv.rare_mut().key_given = given.iter().map(|g| g.to_string()).collect();
        }
        for (i, name) in given.into_iter().enumerate() {
            let v = self.outer_field(sv, &name, span)?.ok()?;
            values.push(self.value_key(&v, span)?);
            keep.push(v);
            parts.push(Part::Given(name, i));
        }
        names.sort_unstable();
        names.dedup();
        for i in names {
            let vk = self.name_key(i, span)?;
            let v = self.name_value(i).ok()?;
            let k = values.len();
            values.push(vk);
            keep.push(v);
            parts.push(Part::Name(i, k));
        }
        parts.sort();
        Some((SKey { parts, values }, keep))
    }

    /// A struct with no key as a key: what it is made of (`VKey::Shape`): its literals and
    /// the scopes they are seen from, the values it was given, and the values of the names
    /// worked out again each round that its literals mention (a definition that mentions
    /// `runs`, `Watch`, is another value when `runs` grew). Worked out once a round for each
    /// struct; a struct met again while its key is being made (a definition that mentions
    /// itself) is known by its address.
    fn shape_key(&mut self, s: &Rc<StructV>, span: Span) -> Option<VKey> {
        let at = Rc::as_ptr(s) as usize;
        if let Some(k) = self.vol.shapes.get(&at) {
            return k.clone().or(Some(VKey::Struct(at)));
        }
        self.vol.shapes.insert(at, None);
        let k = self.shape_key_now(s, span);
        match &k {
            Some(k) => {
                self.vol.shapes.insert(at, Some(k.clone()));
                self.vol.shaped.push(s.clone());
            }
            None => {
                self.vol.shapes.remove(&at);
            }
        }
        k
    }

    fn shape_key_now(&mut self, s: &Rc<StructV>, span: Span) -> Option<VKey> {
        let mut lits = Vec::new();
        let mut given = Vec::new();
        let mut other = Vec::new();
        let mut names: Vec<usize> = Vec::new();
        for p in &s.pieces {
            match p {
                Piece::Lit { lit, skip, env, copied, .. } => {
                    lits.push((lit.key, Rc::as_ptr(env) as usize, *copied, skip.iter().cloned().collect()));
                    names.extend(self.reset_mentioned(lit, skip, env).iter());
                }
                Piece::Given { name, val } => {
                    self.key_depth += 1;
                    let k = self.value_key(val, span);
                    self.key_depth -= 1;
                    given.push((name.to_string(), k?));
                }
                Piece::Provided { name, .. } => other.push(name.to_string()),
                // (a field given as written: what is written, and where)
                Piece::Later { name, expr, env, .. } => other.push(format!("later {name} {:p} {:p}", expr.0, Rc::as_ptr(env))),
                Piece::Rule(r) => other.push(format!("rule {:p}", Rc::as_ptr(r))),
            }
        }
        names.sort_unstable();
        names.dedup();
        for i in names {
            let k = self.name_key(i, span)?;
            given.push((format!("\u{0}name {i}"), k));
        }
        Some(VKey::Shape(lits, given, other))
    }

    /// The value of the name `i` (one worked out again each round) as a key. (A topic only
    /// grows, the runtime putting each event first: its length tells its values apart.)
    fn name_key(&mut self, i: usize, span: Span) -> Option<VKey> {
        let v = self.name_value(i).ok()?;
        match &v {
            V::List(l) if self.vol.roots.binary_search(&i).is_ok() => Some(VKey::Num(Rc::new(BigRational::from_integer(l.items.len().into())))),
            _ => {
                self.key_depth += 1;
                let k = self.value_key(&v, span);
                self.key_depth -= 1;
                k
            }
        }
    }

    /// A value as a key, or `None` when it has none (a value not known when compiling, a
    /// set of many values).
    pub fn value_key(&mut self, v: &V, span: Span) -> Option<VKey> {
        Some(match v {
            V::Val(Value::Num(r)) => VKey::Num(r.clone()),
            V::Val(Value::F64(f)) => VKey::F64(f.to_bits()),
            V::Val(Value::F32(f)) => VKey::F32(f.to_bits()),
            V::Val(Value::Str(s)) => VKey::Str(s.clone()),
            V::Val(Value::Tag(t, None)) => VKey::Tag(t.id),
            // (a struct deep inside others, such as the end of a long chain of them, is known
            // as itself: looking for its twin would go as deep as the chain)
            V::Struct(s) if self.key_depth >= KEY_DEPTH_MAX => VKey::Struct(Rc::as_ptr(s) as usize),
            V::Struct(s) => {
                self.key_depth += 1;
                let t = self.twin(s.clone(), span);
                self.key_depth -= 1;
                let t = t.ok()?;
                // (a program kept for a run of events: one with no key is known by its pieces,
                // so a new value of the same definition read again is the same, `vol.rs`)
                if t.keyless.get() && self.vol_on() {
                    return self.shape_key(&t, span);
                }
                VKey::Struct(Rc::as_ptr(&t) as usize)
            }
            V::List(l) => {
                let most = if self.vol_on() { KEY_LIST_MAX } else { KEY_LIST_PLAIN_MAX };
                if l.items.len() > most {
                    return None;
                }
                let mut items = Vec::with_capacity(l.items.len());
                for x in &l.items {
                    items.push(self.value_key(x, span)?);
                }
                let tail = match &l.tail {
                    None => None,
                    Some(t) => Some(Box::new(self.value_key(t, span)?)),
                };
                VKey::List(items, tail)
            }
            V::Gen(g, off) => VKey::Gen(Rc::as_ptr(g) as usize, *off),
            // a set held as one value: known by where the set is (a regex by its text, a
            // name's set by its definition's)
            V::Held(s) => VKey::Held(held_key(s)?),
            _ => return None,
        })
    }
}

/// Where a set held as one value is kept: the same set read from the same definition (or a
/// regex of the same text, kept once) is at the same place.
pub(crate) fn held_key(s: &V) -> Option<usize> {
    Some(match s {
        V::Ty(d) => Rc::as_ptr(d) as *const u8 as usize,
        V::Union(xs) => Rc::as_ptr(xs) as *const u8 as usize,
        V::Inter(xs) => Rc::as_ptr(xs) as *const u8 as usize,
        V::Regex(r) => Rc::as_ptr(r) as *const u8 as usize,
        V::Listed(l) => Rc::as_ptr(l) as *const u8 as usize,
        V::Num(n) => Rc::as_ptr(n) as *const u8 as usize,
        V::ListSet(l) => Rc::as_ptr(l) as *const u8 as usize,
        V::Rec(fs) => Rc::as_ptr(fs) as *const u8 as usize,
        V::Seq(q) => Rc::as_ptr(q) as *const u8 as usize,
        V::Cmp(_, x) => Rc::as_ptr(x) as *const u8 as usize,
        V::Struct(sv) => Rc::as_ptr(sv) as *const u8 as usize,
        _ => return None,
    })
}

impl VKey {
    /// How many keys this one is made of, itself included (`GRAPH_ALIVE_REPORT`).
    pub fn weight(&self) -> usize {
        match self {
            VKey::List(xs, tail) => 1 + xs.iter().map(VKey::weight).sum::<usize>() + tail.as_ref().map_or(0, |t| t.weight()),
            VKey::Shape(_, given, _) => 1 + given.iter().map(|(_, k)| k.weight()).sum::<usize>(),
            _ => 1,
        }
    }
}

impl SKey {
    /// How many value keys this key is made of (`GRAPH_ALIVE_REPORT`).
    pub fn weight(&self) -> usize {
        self.parts.len() + self.values.iter().map(VKey::weight).sum::<usize>()
    }
}

/// How often the values of one definition were keyed and found again (`Ev::twin_counts`): a
/// definition is keyed every time for its first `TWIN_TRIAL` keys and while at least one key
/// in `TWIN_RATE` is found again; below that, one value in `TWIN_EVERY` is keyed, so that a
/// definition whose values begin to be met again is found to be at its next hit.
#[derive(Default)]
pub struct TwinCount {
    made: u32,
    hits: u32,
    skipped: u32,
}

const TWIN_TRIAL: u32 = 64;
const TWIN_RATE: u32 = 32;
const TWIN_EVERY: u32 = 16;

impl TwinCount {
    /// Whether the next value is keyed (counted when it is).
    pub(crate) fn keys(&mut self) -> bool {
        let keyed = self.made < TWIN_TRIAL || self.hits.saturating_mul(TWIN_RATE) >= self.made || self.skipped + 1 >= TWIN_EVERY;
        if keyed {
            self.made = self.made.saturating_add(1);
            self.skipped = 0;
        } else {
            self.skipped += 1;
        }
        keyed
    }
    /// A value was found again: every value is keyed again until the rate falls.
    fn hit(&mut self) {
        self.hits = self.hits.saturating_add(1);
        // (a definition found again after a long time without: counted from here, with room
        // for as many keys again before its rate falls below `TWIN_RATE`)
        self.made = self.made.min(self.hits.saturating_mul(TWIN_RATE / 2));
    }
}
