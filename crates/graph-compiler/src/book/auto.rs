//! Sets of lists as automata (book section 4, "Again and again").
//!
//! A set of lists says which members come, in order: this one, then that one; this or that;
//! and a group again and again. That is a regular language whose letters are member sets,
//! and the compiler keeps it as a small automaton: states, steps labelled with the set of the
//! member read, steps that read nothing, and states where a list may end. Everything about
//! sets of lists is asked of that one form:
//!
//! - whether a known list is in a set: the automaton run over its members, in one pass
//!   (`fits_by_automaton`); a member not known gives a test for run time, as everywhere;
//! - `:` of two sets: the two automata run side by side, a step possible where both can take
//!   it, labelled with the `:` of the two labels (`product`);
//! - whether a set is empty, whether two sets share a list: whether an end can be reached
//!   (`empty_by_automaton`);
//! - whether one set lies inside another (`includes_by_automaton`).
//!
//! The automaton is built from what the program wrote: brackets (`[a, b]`, `[a, ..r]`),
//! `[group; count]`, `..s` anywhere, `|`, `:`, the library's `Empty`, `Cons` and `List`
//! narrowed by `len`, sets made by walking a set of lists, and names that mention themselves
//! last in their brackets (`Ints: [] | [Int32, ..Ints];`), which are a loop. A name that
//! mentions itself elsewhere (`S: [] | [A, ..S, B];`) is not regular: no automaton is built,
//! and a question between two sets then answers "cannot tell" (a known list is still checked,
//! by the definition).
//!
//! A count is a set of whole numbers. Between two sets, a count that is eventually periodic
//! (a number, a range, a finite set, and `:` and `|` of these) is worked through one copy at a
//! time up to where it repeats, so the answers are exact; other counts (`in powers`) answer
//! "cannot tell". Against a known list, any count is asked of each number of copies that fits
//! the list.

use super::eval::{Ev, R};
use super::val::*;
use crate::value::{is_whole, Value};
use proc_macro2::Span;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

/// The most states one automaton may have before the compiler stops building it and
/// answers "cannot tell".
const MAX_STATES: usize = 60_000;
/// The most copies of a group a count is worked through, between two sets.
const MAX_COPIES: usize = 4_096;
/// The most lists a finite set of lists is written out as (`List: { len: 3 }` is
/// `[_, _, _]`); past it the set keeps the form it was written in.
const MAX_SHAPES: usize = 8;

/// A set of whole numbers that repeats from some point on: membership below `below.len()`
/// is listed, and from there it repeats with the period `period.len()`.
#[derive(Clone, Debug, PartialEq)]
pub struct Counts {
    pub below: Vec<bool>,
    pub period: Vec<bool>,
}

impl Counts {
    pub fn none() -> Counts {
        Counts {
            below: vec![],
            period: vec![false],
        }
    }
    pub fn all() -> Counts {
        Counts {
            below: vec![],
            period: vec![true],
        }
    }
    pub fn has(&self, n: usize) -> bool {
        if n < self.below.len() {
            self.below[n]
        } else {
            self.period[(n - self.below.len()) % self.period.len()]
        }
    }
    /// Whether nothing past the listed part is in the set.
    pub fn finite(&self) -> bool {
        self.period.iter().all(|x| !x)
    }
    pub fn is_empty(&self) -> bool {
        self.finite() && self.below.iter().all(|x| !x)
    }
    /// The same set, listed up to `t` and repeating with period `p` from there.
    fn widen(&self, t: usize, p: usize) -> Counts {
        let below = (0..t).map(|n| self.has(n)).collect();
        let period = (0..p).map(|i| self.has(t + i)).collect();
        Counts { below, period }
    }
    fn combine(&self, o: &Counts, f: impl Fn(bool, bool) -> bool) -> Option<Counts> {
        let t = self.below.len().max(o.below.len());
        let p = lcm(self.period.len(), o.period.len());
        if t > MAX_COPIES || p > MAX_COPIES {
            return None;
        }
        let a = self.widen(t, p);
        let b = o.widen(t, p);
        Some(Counts {
            below: a.below.iter().zip(&b.below).map(|(x, y)| f(*x, *y)).collect(),
            period: a.period.iter().zip(&b.period).map(|(x, y)| f(*x, *y)).collect(),
        })
    }
    /// The numbers from `lo` to `hi` (no end when `None`).
    pub fn between(lo: usize, hi: Option<usize>) -> Option<Counts> {
        match hi {
            Some(h) if h < lo => Some(Counts::none()),
            Some(h) => {
                if h > MAX_COPIES {
                    return None;
                }
                Some(Counts {
                    below: (0..=h).map(|n| n >= lo).collect(),
                    period: vec![false],
                })
            }
            None => {
                if lo > MAX_COPIES {
                    return None;
                }
                Some(Counts {
                    below: vec![false; lo],
                    period: vec![true],
                })
            }
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}
fn lcm(a: usize, b: usize) -> usize {
    a / gcd(a, b) * b
}

/// How the automaton is built: for questions between two sets, or for checking one known
/// list of `n` members (counts are then asked only of the numbers of copies that can fit).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Sets,
    Known(usize),
}

#[derive(Clone, Default)]
pub struct State {
    pub accept: bool,
    /// Steps that read nothing, each with what must hold to take it (`Fit::Yes` for always).
    pub eps: Vec<(usize, Fit)>,
    /// Steps that read one member, in the set of the label.
    pub steps: Vec<(V, usize)>,
}

#[derive(Clone, Default)]
pub struct Nfa {
    pub states: Vec<State>,
    pub start: usize,
}

impl Nfa {
    fn add(&mut self) -> usize {
        self.states.push(State::default());
        self.states.len() - 1
    }
    /// The states reached from `from` by steps that read nothing, each once, whose steps
    /// may all be taken (`may`: also those taken only under a test).
    pub fn closure(&self, from: &[usize], may: bool) -> Vec<usize> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        let mut todo: Vec<usize> = from.to_vec();
        while let Some(s) = todo.pop() {
            if !seen.insert(s) {
                continue;
            }
            out.push(s);
            for (t, g) in &self.states[s].eps {
                if *g == Fit::Yes || (may && *g != Fit::No) {
                    todo.push(*t);
                }
            }
        }
        out.sort_unstable();
        out
    }
}

/// What the builder is in the middle of: the names being built, by name, the state after
/// them and the member set every member is narrowed to, so that a name met again in the same
/// place is a loop back to where it started.
struct Build {
    nfa: Nfa,
    mode: Mode,
    names: HashMap<(usize, usize, usize), usize>,
    /// Member sets every member read is narrowed to (a set of lists made by walking another
    /// set, `[T for _ in S]`), by number; 0 is no narrowing.
    filters: Vec<Option<V>>,
    span: Span,
}

/// The answer to a question the automaton may not be able to answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seen {
    Yes,
    No,
    CannotTell,
}

/// Whether a set's members may be lists, as far as its form shows: a set the automaton
/// handles (`list_set_form`).
fn listy(v: &V) -> bool {
    matches!(
        v,
        V::List(_) | V::Seq(_) | V::ListSet(_) | V::Lazy(_) | V::Union(_) | V::Inter(_) | V::Struct(_)
    )
}

impl Ev {
    // ------------------------------------------------------------------ building

    /// The automaton of a set of lists, or `None` when the set has a form the automaton does
    /// not cover (then the compiler "cannot tell").
    pub fn automaton(&mut self, v: &V, mode: Mode, span: Span) -> R<Option<Nfa>> {
        let mut b = Build {
            nfa: Nfa::default(),
            mode,
            names: HashMap::new(),
            filters: vec![None],
            span,
        };
        let acc = b.nfa.add();
        b.nfa.states[acc].accept = true;
        match self.compile(&mut b, v, acc, 0)? {
            Some(s) => {
                b.nfa.start = s;
                Ok(Some(b.nfa))
            }
            None => Ok(None),
        }
    }

    fn grow(&mut self, b: &mut Build) -> R<Option<usize>> {
        self.spend_step(b.span)?;
        if b.nfa.states.len() >= MAX_STATES {
            return Ok(None);
        }
        Ok(Some(b.nfa.add()))
    }

    /// A step reading one member in `label` (narrowed by the filter), from a new state to
    /// `k`. A label with nothing in it leaves a state with no step.
    fn one(&mut self, b: &mut Build, label: &V, k: usize, filt: usize) -> R<Option<usize>> {
        let Some(s) = self.grow(b)? else {
            return Ok(None);
        };
        let mut l = label.clone();
        if let Some(f) = b.filters[filt].clone() {
            l = self.meet(l, f, b.span)?;
        }
        if !l.is_never() {
            b.nfa.states[s].steps.push((l, k));
        }
        Ok(Some(s))
    }

    /// A state with nothing after it: no list.
    fn dead(&mut self, b: &mut Build) -> R<Option<usize>> {
        self.grow(b)
    }

    /// Builds `v` so that a list in it leads from the state returned to `k`.
    fn compile(&mut self, b: &mut Build, v: &V, k: usize, filt: usize) -> R<Option<usize>> {
        match v {
            V::Never => self.dead(b),
            V::Any => {
                let Some(s) = self.grow(b)? else {
                    return Ok(None);
                };
                b.nfa.states[s].eps.push((k, Fit::Yes));
                let mut l = V::Any;
                if let Some(f) = b.filters[filt].clone() {
                    l = f;
                }
                if !l.is_never() {
                    b.nfa.states[s].steps.push((l, s));
                }
                Ok(Some(s))
            }
            V::Val(_) | V::Ty(_) | V::Num(_) | V::Regex(_) | V::Map(_) | V::Held(_) | V::Fields(_) => self.dead(b),
            V::Cmp(..) | V::Sect(_) => Ok(None),
            V::Res(_, s) => {
                let s = (**s).clone();
                self.compile(b, &s, k, filt)
            }
            V::Listed(l) => {
                let m = l.members.clone();
                self.compile(b, &m, k, filt)
            }
            V::Guarded(_, x) => {
                let x = (**x).clone();
                self.compile(b, &x, k, filt)
            }
            V::Choice(_, x, y) => {
                let alts = vec![(**x).clone(), (**y).clone()];
                self.compile_union(b, &alts, k, filt)
            }
            V::Union(xs) => {
                let xs = xs.to_vec();
                self.compile_union(b, &xs, k, filt)
            }
            V::List(l) => {
                let l = l.clone();
                let mut next = k;
                if let Some(t) = &l.tail {
                    let t = t.clone();
                    match self.compile(b, &t, k, filt)? {
                        Some(s) => next = s,
                        None => return Ok(None),
                    }
                } else if l.items.is_empty() {
                    let Some(s) = self.grow(b)? else {
                        return Ok(None);
                    };
                    b.nfa.states[s].eps.push((k, Fit::Yes));
                    return Ok(Some(s));
                }
                for it in l.items.iter().rev() {
                    match self.one(b, it, next, filt)? {
                        Some(s) => next = s,
                        None => return Ok(None),
                    }
                }
                Ok(Some(next))
            }
            V::Gen(..) => match self.list_items(v, b.span)? {
                Some(xs) => self.compile(b, &super::lists::list_of(xs), k, filt),
                None => Ok(None),
            },
            V::Lazy(i) => {
                let key = (*i, k, filt);
                if let Some(s) = b.names.get(&key) {
                    return Ok(Some(*s));
                }
                // the same name, already being built with another state after it: the name
                // mentions itself before the end of its brackets, which is not a loop
                if b.names.keys().any(|(j, k2, f2)| j == i && (*k2 != k || *f2 != filt)) {
                    return Ok(None);
                }
                let Some(x) = self.resolve_lazy(*i)? else {
                    return Ok(None);
                };
                let Some(e) = self.grow(b)? else {
                    return Ok(None);
                };
                b.names.insert(key, e);
                let r = self.compile(b, &x, k, filt)?;
                b.names.remove(&key);
                let Some(s) = r else { return Ok(None) };
                b.nfa.states[e].eps.push((s, Fit::Yes));
                Ok(Some(e))
            }
            V::ListSet(ls) => {
                let ls = ls.clone();
                let f = match b.filters[filt].clone() {
                    Some(f) => self.meet(f, ls.member.clone(), b.span)?,
                    None => ls.member.clone(),
                };
                b.filters.push(Some(f));
                let nf = b.filters.len() - 1;
                self.compile(b, &ls.source, k, nf)
            }
            V::Inter(ps) => {
                let ps = ps.to_vec();
                let mut acc: Option<Nfa> = None;
                for p in &ps {
                    let Some(n) = self.automaton(p, b.mode, b.span)? else {
                        return Ok(None);
                    };
                    acc = Some(match acc {
                        None => n,
                        Some(a) => match self.product(&a, &n, b.span)? {
                            Some(x) => x,
                            None => return Ok(None),
                        },
                    });
                }
                match acc {
                    Some(n) => self.splice(b, &n, k, filt),
                    None => self.compile(b, &V::Any, k, filt),
                }
            }
            V::Struct(sv) => {
                let sv = sv.clone();
                match self.struct_automaton(&sv, b.mode, b.span)? {
                    Some(n) => self.splice(b, &n, k, filt),
                    None => Ok(None),
                }
            }
            V::Rec(fs) => {
                let fs = fs.clone();
                self.rec_list(b, &fs[..], k, filt)
            }
            V::Seq(sq) => {
                let sq = sq.clone();
                let mut next = k;
                for p in sq.parts.iter().rev() {
                    let r = match p {
                        SeqPart::One(x) => self.one(b, x, next, filt)?,
                        SeqPart::Many(s) => self.compile(b, s, next, filt)?,
                        SeqPart::Rep { group, count } => {
                            self.compile_rep(b, group, count, next, filt)?
                        }
                    };
                    match r {
                        Some(s) => next = s,
                        None => return Ok(None),
                    }
                }
                Ok(Some(next))
            }
        }
    }

    fn compile_union(&mut self, b: &mut Build, xs: &[V], k: usize, filt: usize) -> R<Option<usize>> {
        let Some(s) = self.grow(b)? else {
            return Ok(None);
        };
        for x in xs {
            // a member of the choice that is no list adds no list
            if !listy(x) && !matches!(x, V::Any | V::Res(..) | V::Gen(..) | V::Rec(_)) {
                if matches!(x, V::Cmp(..)) {
                    return Ok(None);
                }
                continue;
            }
            match self.compile(b, x, k, filt)? {
                Some(e) => b.nfa.states[s].eps.push((e, Fit::Yes)),
                None => return Ok(None),
            }
        }
        Ok(Some(s))
    }

    /// `{ first: p, rest: q, len: n }` as a match pattern: a list when it names no other field.
    fn rec_list(&mut self, b: &mut Build, fs: &[(String, V)], k: usize, filt: usize) -> R<Option<usize>> {
        let mut first = V::Any;
        let mut rest: Option<V> = None;
        let mut len: Option<V> = None;
        for (f, s) in fs {
            match f.as_str() {
                "first" => first = s.clone(),
                "rest" => rest = Some(s.clone()),
                "len" => len = Some(s.clone()),
                _ => return Ok(None),
            }
        }
        let shape = if fs.iter().any(|(f, _)| f == "first" || f == "rest") {
            V::List(Rc::new(ListV {
                items: vec![first],
                tail: Some(rest.unwrap_or(V::Any)), known: Default::default(),
            }))
        } else {
            V::Any
        };
        let whole = match len {
            Some(n) => V::inter(vec![shape, self.count_list(n)]),
            None => shape,
        };
        self.compile(b, &whole, k, filt)
    }

    /// `[_; n]`: every list whose `len` is in `n`.
    pub fn count_list(&mut self, n: V) -> V {
        V::Seq(Rc::new(SeqV {
            parts: vec![SeqPart::Rep {
                group: super::lists::list_of(vec![V::Any]),
                count: n,
            }],
        }))
    }

    /// `[group; count]`, then `k`.
    fn compile_rep(
        &mut self,
        b: &mut Build,
        group: &V,
        count: &V,
        k: usize,
        filt: usize,
    ) -> R<Option<usize>> {
        match b.mode {
            Mode::Sets => {
                let Some(c) = self.counts_of(count, 0)? else {
                    return Ok(None);
                };
                if c.is_empty() {
                    return self.dead(b);
                }
                let periodic = !c.finite();
                // after `m` copies, the copies repeat (or end, for a finite count)
                let m = if periodic {
                    c.below.len() + c.period.len()
                } else {
                    c.below.iter().rposition(|x| *x).unwrap_or(0)
                };
                if m > MAX_COPIES {
                    return Ok(None);
                }
                let mut q: Vec<usize> = Vec::with_capacity(m + 1);
                for _ in 0..=m {
                    match self.grow(b)? {
                        Some(s) => q.push(s),
                        None => return Ok(None),
                    }
                }
                let last = if periodic { m - 1 } else { m };
                for (i, qi) in q.iter().enumerate().take(last + 1) {
                    if c.has(i) {
                        b.nfa.states[*qi].eps.push((k, Fit::Yes));
                    }
                }
                for i in 0..m {
                    let to = if periodic && i == m - 1 {
                        q[c.below.len()]
                    } else {
                        q[i + 1]
                    };
                    let Some(e) = self.compile(b, group, to, filt)? else {
                        return Ok(None);
                    };
                    b.nfa.states[q[i]].eps.push((e, Fit::Yes));
                }
                Ok(Some(q[0]))
            }
            Mode::Known(n) => {
                // a known list of `n` members holds at most `n` copies of a group that reads
                // at least one member, and one more of a group that may read none
                let m = n + 1;
                let mut q: Vec<usize> = Vec::with_capacity(m + 1);
                for _ in 0..=m {
                    match self.grow(b)? {
                        Some(s) => q.push(s),
                        None => return Ok(None),
                    }
                }
                for (i, qi) in q.iter().enumerate() {
                    let f = self.fits(&V::Val(Value::int(i as i64)), count, b.span)?;
                    let f = if f == Fit::Partly { Fit::Yes } else { f };
                    if f != Fit::No {
                        b.nfa.states[*qi].eps.push((k, f));
                    }
                }
                for i in 0..m {
                    let Some(e) = self.compile(b, group, q[i + 1], filt)? else {
                        return Ok(None);
                    };
                    b.nfa.states[q[i]].eps.push((e, Fit::Yes));
                }
                Ok(Some(q[0]))
            }
        }
    }

    /// Copies a whole automaton in, its ends leading to `k`, every label narrowed by the filter.
    fn splice(&mut self, b: &mut Build, n: &Nfa, k: usize, filt: usize) -> R<Option<usize>> {
        let off = b.nfa.states.len();
        if off + n.states.len() > MAX_STATES {
            return Ok(None);
        }
        let f = b.filters[filt].clone();
        for st in &n.states {
            let mut s2 = State::default();
            for (t, g) in &st.eps {
                s2.eps.push((t + off, *g));
            }
            for (l, t) in &st.steps {
                let l = match &f {
                    Some(f) => self.meet(l.clone(), f.clone(), b.span)?,
                    None => l.clone(),
                };
                if !l.is_never() {
                    s2.steps.push((l, t + off));
                }
            }
            if st.accept {
                s2.eps.push((k, Fit::Yes));
            }
            b.nfa.states.push(s2);
        }
        Ok(Some(n.start + off))
    }

    /// A struct set read as a set of lists: the library's `Empty` and `Cons` (`List` is the
    /// two), with what other pieces say of `first`, `rest` and `len`. `None` when a piece
    /// says something of another field, which the automaton cannot keep.
    fn struct_automaton(&mut self, sv: &Rc<StructV>, mode: Mode, span: Span) -> R<Option<Nfa>> {
        let lib_keys = |ev: &mut Ev, name: &str| -> R<Vec<usize>> {
            match ev.lib_by_name.get(name).copied() {
                Some(i) => match ev.name_value(i)? {
                    V::Struct(s) => Ok(s.lit_keys()),
                    _ => Ok(vec![]),
                },
                None => Ok(vec![]),
            }
        };
        let empty_keys = lib_keys(self, "Empty")?;
        let cons_keys = lib_keys(self, "Cons")?;
        // the fields a list has: its own, and those the library gives every list
        let mut list_fields: HashSet<String> = HashSet::new();
        for name in ["Empty", "Cons"] {
            if let Some(i) = self.lib_by_name.get(name).copied() {
                if let V::Struct(s) = self.name_value(i)? {
                    list_fields.extend(s.fields());
                }
            }
        }
        let mut has_empty = false;
        let mut has_cons = false;
        let mut others: Vec<Piece> = Vec::new();
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, .. } => {
                    if empty_keys.contains(&lit.key) {
                        has_empty = true;
                    } else if cons_keys.contains(&lit.key) {
                        has_cons = true;
                    } else {
                        let said: Vec<&String> =
                            lit.written.iter().filter(|f| !skip.contains(*f)).collect();
                        // a field no list has: no list is in the set
                        if said.iter().any(|f| !list_fields.contains(*f)) {
                            return Ok(Some(dead_nfa()));
                        }
                        // a field every list has, worked out from its members: not kept
                        if said
                            .iter()
                            .any(|f| !matches!(f.as_str(), "first" | "rest" | "len"))
                        {
                            return Ok(None);
                        }
                        if !lit.conds.is_empty() {
                            return Ok(None);
                        }
                        others.push(p.clone());
                    }
                }
                Piece::Given { name, .. } => {
                    if !list_fields.contains(name.as_str()) {
                        return Ok(Some(dead_nfa()));
                    }
                    if !matches!(name.as_str(), "first" | "rest" | "len") {
                        return Ok(None);
                    }
                    others.push(p.clone());
                }
                // a rule about none of a list's own fields says nothing a list must be (the
                // module's rule is about `type`)
                Piece::Rule(r) => {
                    let sp = proc_macro2::Span::call_site();
                    for f in ["first", "rest", "len"] {
                        if self.rule_value(r, f, None, sp)?.is_some() {
                            return Ok(None);
                        }
                    }
                }
                Piece::Provided { .. } | Piece::Later { .. } => return Ok(None),
            }
        }
        if has_empty && has_cons {
            return Ok(Some(dead_nfa()));
        }
        let view = sv.fresh(&self.made);
        let said = |ev: &mut Ev, f: &str| -> R<Option<V>> {
            if !others.iter().any(|p| match p {
                Piece::Lit { lit, skip, .. } => lit.written.contains(f) && !skip.contains(f),
                Piece::Given { name, .. } => name == f,
                _ => false,
            }) {
                return Ok(None);
            }
            let each = ev.statements_each_pieces(&others, &view, f)?;
            let mut acc = V::Any;
            for x in each {
                acc = ev.meet(acc, x, span)?;
            }
            Ok(Some(acc))
        };
        let first = said(self, "first")?;
        let rest = said(self, "rest")?;
        let len = said(self, "len")?;
        if let Some(l) = &len {
            // a `len` worked out from the other fields is no narrowing the automaton keeps
            if !matches!(
                l,
                V::Val(_) | V::Ty(_) | V::Cmp(..) | V::Union(_) | V::Inter(_) | V::Any | V::Never | V::Listed(_)
            ) {
                return Ok(None);
            }
        }
        let shape = if has_empty {
            super::lists::empty_list()
        } else if has_cons || first.is_some() || rest.is_some() {
            let rest = match rest {
                Some(r) => r,
                None => V::Any,
            };
            V::List(Rc::new(ListV {
                items: vec![first.unwrap_or(V::Any)],
                tail: Some(rest), known: Default::default(),
            }))
        } else {
            V::Any
        };
        let whole = match len {
            Some(n) => V::inter(vec![shape, self.count_list(n)]),
            None => shape,
        };
        self.automaton(&whole, mode, span)
    }

    /// The set of whole numbers `v` is, when it repeats from some point on.
    pub fn counts_of(&mut self, v: &V, depth: u32) -> R<Option<Counts>> {
        if depth > 32 {
            return Ok(None);
        }
        use crate::value::Desc;
        let whole_at_least = |r: &crate::value::Rat| -> usize {
            let c = r.ceil();
            if num_traits::Signed::is_negative(&c) {
                0
            } else {
                num_traits::ToPrimitive::to_usize(c.numer()).unwrap_or(usize::MAX)
            }
        };
        let whole_at_most = |r: &crate::value::Rat| -> Option<i128> {
            num_traits::ToPrimitive::to_i128(r.floor().numer())
        };
        Ok(match v {
            V::Any => Some(Counts::all()),
            V::Never => Some(Counts::none()),
            V::Val(Value::Num(r)) => {
                if !is_whole(r) || num_traits::Signed::is_negative(&**r) {
                    Some(Counts::none())
                } else {
                    match num_traits::ToPrimitive::to_usize(r.numer()) {
                        Some(n) => Counts::between(n, Some(n)),
                        None => None,
                    }
                }
            }
            V::Val(_) | V::Regex(_) | V::Map(_) | V::List(_) | V::Struct(_) => Some(Counts::none()),
            V::Ty(d) => match &**d {
                Desc::Range { lo, hi, .. } => {
                    let l = lo.as_ref().map(whole_at_least).unwrap_or(0);
                    match hi {
                        None => Counts::between(l, None),
                        Some(h) => match whole_at_most(h) {
                            Some(h) if h < 0 => Some(Counts::none()),
                            Some(h) => Counts::between(l, Some(h as usize)),
                            None => None,
                        },
                    }
                }
                _ => Some(Counts::none()),
            },
            V::Cmp(op, x) => match &**x {
                V::Val(Value::Num(r)) => {
                    use graph_syntax::book::Compare as C;
                    let one = crate::value::rat(1);
                    match op {
                        C::Ge => Counts::between(whole_at_least(r), None),
                        C::Gt => {
                            let f = r.floor() + one;
                            Counts::between(whole_at_least(&f), None)
                        }
                        C::Le | C::Lt => {
                            let h = if *op == C::Le {
                                r.floor()
                            } else {
                                r.ceil() - one
                            };
                            match whole_at_most(&h) {
                                Some(h) if h < 0 => Some(Counts::none()),
                                Some(h) => Counts::between(0, Some(h as usize)),
                                None => None,
                            }
                        }
                        C::Eq => self.counts_of(x, depth + 1)?,
                        C::Ne => {
                            let one = self.counts_of(x, depth + 1)?;
                            one.and_then(|c| c.combine(&Counts::all(), |a, b| b && !a))
                        }
                    }
                }
                _ => None,
            },
            V::Union(xs) => {
                let mut acc = Counts::none();
                for x in xs.iter() {
                    let Some(c) = self.counts_of(x, depth + 1)? else {
                        return Ok(None);
                    };
                    match acc.combine(&c, |a, b| a || b) {
                        Some(n) => acc = n,
                        None => return Ok(None),
                    }
                }
                Some(acc)
            }
            V::Inter(xs) => {
                let mut acc = Counts::all();
                for x in xs.iter() {
                    let Some(c) = self.counts_of(x, depth + 1)? else {
                        return Ok(None);
                    };
                    match acc.combine(&c, |a, b| a && b) {
                        Some(n) => acc = n,
                        None => return Ok(None),
                    }
                }
                Some(acc)
            }
            V::Listed(l) => {
                let m = l.members.clone();
                self.counts_of(&m, depth + 1)?
            }
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => self.counts_of(&x, depth + 1)?,
                None => None,
            },
            _ => None,
        })
    }

    // ------------------------------------------------------------------ questions

    /// `a: b` as automata: a step where both can take one, labelled with the `:` of the two.
    pub fn product(&mut self, a: &Nfa, b: &Nfa, span: Span) -> R<Option<Nfa>> {
        let mut out = Nfa::default();
        let mut ids: HashMap<(usize, usize), usize> = HashMap::new();
        let mut todo: VecDeque<(usize, usize)> = VecDeque::new();
        ids.insert((a.start, b.start), out.add());
        todo.push_back((a.start, b.start));
        // the `:` of two labels, worked out once per pair of labels
        let mut labels: HashMap<(usize, usize, usize, usize), V> = HashMap::new();
        while let Some((p, q)) = todo.pop_front() {
            self.spend_step(span)?;
            if out.states.len() > MAX_STATES {
                return Ok(None);
            }
            let me = ids[&(p, q)];
            let sp = &a.states[p];
            let sq = &b.states[q];
            out.states[me].accept = sp.accept && sq.accept;
            let mut moves: Vec<((usize, usize), Option<V>, Fit)> = Vec::new();
            for (t, g) in &sp.eps {
                moves.push(((*t, q), None, *g));
            }
            for (t, g) in &sq.eps {
                moves.push(((p, *t), None, *g));
            }
            for (i, (l, t)) in sp.steps.iter().enumerate() {
                for (j, (m, u)) in sq.steps.iter().enumerate() {
                    let key = (p, i, q, j);
                    let lab = match labels.get(&key) {
                        Some(x) => x.clone(),
                        None => {
                            let x = if self.disjoint(l, m)? {
                                V::Never
                            } else {
                                self.meet(l.clone(), m.clone(), span)?
                            };
                            labels.insert(key, x.clone());
                            x
                        }
                    };
                    if lab.is_never() {
                        continue;
                    }
                    moves.push(((*t, *u), Some(lab), Fit::Yes));
                }
            }
            for (to, lab, g) in moves {
                let id = match ids.get(&to) {
                    Some(x) => *x,
                    None => {
                        let x = out.add();
                        ids.insert(to, x);
                        todo.push_back(to);
                        x
                    }
                };
                match lab {
                    None => out.states[me].eps.push((id, g)),
                    Some(l) => out.states[me].steps.push((l, id)),
                }
            }
        }
        out.start = 0;
        Ok(Some(out))
    }

    /// Whether no list is in the automaton's set (`Seen::Yes`), some surely is (`No`), or an
    /// end is reached only past a test for run time (`CannotTell`).
    pub fn nfa_empty(&mut self, n: &Nfa, span: Span) -> R<Seen> {
        let mut seen = vec![false; n.states.len()];
        let mut todo = vec![(n.start, true)];
        let mut maybe = false;
        let mut sure_seen = vec![false; n.states.len()];
        while let Some((s, sure)) = todo.pop() {
            self.spend_step(span)?;
            if sure {
                if sure_seen[s] {
                    continue;
                }
                sure_seen[s] = true;
                seen[s] = true;
            } else {
                if seen[s] {
                    continue;
                }
                seen[s] = true;
            }
            if n.states[s].accept {
                if sure {
                    return Ok(Seen::No);
                }
                maybe = true;
            }
            for (t, g) in &n.states[s].eps {
                match g {
                    Fit::No => {}
                    Fit::Yes => todo.push((*t, sure)),
                    _ => todo.push((*t, false)),
                }
            }
            for (_, t) in &n.states[s].steps {
                todo.push((*t, sure));
            }
        }
        Ok(if maybe { Seen::CannotTell } else { Seen::Yes })
    }

    /// Whether the set of lists `v` is empty, as its automaton shows.
    pub fn empty_by_automaton(&mut self, v: &V, span: Span) -> R<Seen> {
        match self.automaton(v, Mode::Sets, span)? {
            Some(n) => self.nfa_empty(&n, span),
            None => Ok(Seen::CannotTell),
        }
    }

    /// Whether the known list `v` (its members `items`) is in the set `s`: the automaton run
    /// over the members, each member asked of each label it may be read by.
    pub fn fits_by_automaton(&mut self, items: &[V], s: &V, span: Span) -> R<Option<Fit>> {
        let Some(n) = self.automaton(s, Mode::Known(items.len()), span)? else {
            return Ok(None);
        };
        let mut reach: HashMap<usize, Fit> = HashMap::new();
        reach.insert(n.start, Fit::Yes);
        self.close_fits(&n, &mut reach, span)?;
        for x in items {
            let mut next: HashMap<usize, Fit> = HashMap::new();
            let mut from: Vec<(usize, Fit)> = reach.into_iter().collect();
            from.sort_by_key(|(s, _)| *s);
            for (s, f) in from {
                if f == Fit::No {
                    continue;
                }
                for (l, t) in n.states[s].steps.clone() {
                    self.spend_step(span)?;
                    let g = self.fits(x, &l, span)?;
                    let h = self.fit_and(f, g);
                    if h == Fit::No {
                        continue;
                    }
                    let cur = next.remove(&t).unwrap_or(Fit::No);
                    let m = self.fit_or(cur, h);
                    next.insert(t, m);
                }
            }
            reach = next;
            self.close_fits(&n, &mut reach, span)?;
            if reach.is_empty() {
                return Ok(Some(Fit::No));
            }
        }
        let mut acc = Fit::No;
        let mut ends: Vec<(usize, Fit)> = reach.into_iter().collect();
        ends.sort_by_key(|(s, _)| *s);
        for (s, f) in ends {
            if n.states[s].accept {
                acc = self.fit_or(acc, f);
            }
        }
        Ok(Some(acc))
    }

    /// Follows the steps that read nothing from what is reached, each state's answer the
    /// `|` of the ways into it.
    fn close_fits(&mut self, n: &Nfa, reach: &mut HashMap<usize, Fit>, span: Span) -> R<()> {
        let mut todo: Vec<usize> = reach.keys().copied().collect();
        todo.sort_unstable();
        let mut rounds = 0usize;
        while let Some(s) = todo.pop() {
            rounds += 1;
            if rounds > 8 * n.states.len() + 64 {
                break;
            }
            self.spend_step(span)?;
            let f = reach[&s];
            for (t, g) in &n.states[s].eps {
                let h = self.fit_and(f, *g);
                if h == Fit::No {
                    continue;
                }
                let cur = reach.get(t).copied().unwrap_or(Fit::No);
                let m = self.fit_or(cur, h);
                if m != cur {
                    reach.insert(*t, m);
                    todo.push(*t);
                }
            }
        }
        Ok(())
    }

    /// Whether every list in `a` is in `b`: `Seen::Yes`, `No`, or `CannotTell` when a member
    /// set of one is neither inside nor apart from one of the other.
    pub fn includes_by_automaton(&mut self, a: &V, b: &V, span: Span) -> R<Seen> {
        let (Some(na), Some(nb)) = (
            self.automaton(a, Mode::Sets, span)?,
            self.automaton(b, Mode::Sets, span)?,
        ) else {
            return Ok(Seen::CannotTell);
        };
        let start_b = nb.closure(&[nb.start], false);
        let mut seen: HashSet<(usize, Vec<usize>)> = HashSet::new();
        let mut todo: Vec<(usize, Vec<usize>)> = na
            .closure(&[na.start], true)
            .into_iter()
            .map(|q| (q, start_b.clone()))
            .collect();
        let mut sure = true;
        while let Some((q, ps)) = todo.pop() {
            self.spend_step(span)?;
            if !seen.insert((q, ps.clone())) {
                continue;
            }
            if seen.len() > MAX_STATES {
                return Ok(Seen::CannotTell);
            }
            if na.states[q].accept && !ps.iter().any(|p| nb.states[*p].accept) {
                return Ok(if sure { Seen::No } else { Seen::CannotTell });
            }
            for (l, q2) in na.states[q].steps.clone() {
                let mut next: Vec<usize> = Vec::new();
                for p in &ps {
                    for (m, p2) in nb.states[*p].steps.clone() {
                        if self.includes(&l, &m)? {
                            next.push(p2);
                        } else if !self.disjoint(&l, &m)? {
                            // part of the label is in `m` and part may not be
                            sure = false;
                        }
                    }
                }
                next.sort_unstable();
                next.dedup();
                let next = nb.closure(&next, false);
                for q3 in na.closure(&[q2], true) {
                    todo.push((q3, next.clone()));
                }
            }
        }
        Ok(if sure { Seen::Yes } else { Seen::CannotTell })
    }

    /// A finite set of lists written out: the lists of members (each a member set) the
    /// automaton reads from start to end, when there are no loops and at most a few.
    pub fn nfa_shapes(&mut self, n: &Nfa, span: Span) -> R<Option<Vec<Vec<V>>>> {
        // the states from which an end can be reached
        let m = n.states.len();
        let mut back: Vec<Vec<usize>> = vec![vec![]; m];
        for (s, st) in n.states.iter().enumerate() {
            for (t, g) in &st.eps {
                if *g != Fit::Yes {
                    return Ok(None);
                }
                back[*t].push(s);
            }
            for (_, t) in &st.steps {
                back[*t].push(s);
            }
        }
        let mut live = vec![false; m];
        let mut todo: Vec<usize> = (0..m).filter(|s| n.states[*s].accept).collect();
        while let Some(s) = todo.pop() {
            if live[s] {
                continue;
            }
            live[s] = true;
            todo.extend(back[s].iter().copied());
        }
        let mut out: Vec<Vec<V>> = Vec::new();
        let mut path: Vec<V> = Vec::new();
        let mut on: Vec<Vec<usize>> = Vec::new();
        if !live[n.start] {
            return Ok(Some(out));
        }
        let start: Vec<usize> = n
            .closure(&[n.start], false)
            .into_iter()
            .filter(|s| live[*s])
            .collect();
        if !self.shapes_from(n, start, &live, &mut on, &mut path, &mut out, span)? {
            return Ok(None);
        }
        // the same members reached two ways are one list
        let mut seen: HashSet<String> = HashSet::new();
        let mut kept = Vec::new();
        for p in out {
            let t = self.set_text(&super::lists::list_of(p.clone()), 0);
            if seen.insert(t) {
                kept.push(p);
            }
        }
        if kept.len() > MAX_SHAPES {
            return Ok(None);
        }
        Ok(Some(kept))
    }

    /// The lists read from the states `set` (each with those its steps that read nothing
    /// reach) on: `false` when there is a loop, or too many.
    #[allow(clippy::too_many_arguments)]
    fn shapes_from(
        &mut self,
        n: &Nfa,
        set: Vec<usize>,
        live: &[bool],
        on: &mut Vec<Vec<usize>>,
        path: &mut Vec<V>,
        out: &mut Vec<Vec<V>>,
        span: Span,
    ) -> R<bool> {
        self.spend_step(span)?;
        // a loop among states an end can be reached from: no end to the lists
        if on.contains(&set) || path.len() > 64 {
            return Ok(false);
        }
        if set.iter().any(|s| n.states[*s].accept) {
            out.push(path.clone());
            if out.len() > 4 * MAX_SHAPES {
                return Ok(false);
            }
        }
        on.push(set.clone());
        for s in &set {
            for (l, t) in &n.states[*s].steps {
                if !live[*t] {
                    continue;
                }
                let next: Vec<usize> = n
                    .closure(&[*t], false)
                    .into_iter()
                    .filter(|x| live[*x])
                    .collect();
                path.push(l.clone());
                let ok = self.shapes_from(n, next, live, on, path, out, span)?;
                path.pop();
                if !ok {
                    on.pop();
                    return Ok(false);
                }
            }
        }
        on.pop();
        Ok(true)
    }
}

fn dead_nfa() -> Nfa {
    let mut n = Nfa::default();
    n.add();
    n.start = 0;
    n
}
