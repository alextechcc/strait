//! From what is left for run time to the graph Rust runs: the Rust form of each set, then
//! slots, guards, nodes and levels.

use crate::cx::*;
use crate::types::{num_kind, NumKind};
use crate::value::*;
use num_traits::Signed;
use proc_macro2::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    I128,
    U8,
    U16,
    U32,
    U64,
}

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "i8",
            IntTy::I16 => "i16",
            IntTy::I32 => "i32",
            IntTy::I64 => "i64",
            IntTy::I128 => "i128",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::U32 => "u32",
            IntTy::U64 => "u64",
        }
    }
    /// A signed type that holds every value of this one.
    pub fn compute(self) -> IntTy {
        match self {
            IntTy::U8 => IntTy::I16,
            IntTy::U16 => IntTy::I32,
            IntTy::U32 => IntTy::I64,
            IntTy::U64 => IntTy::I128,
            s => s,
        }
    }
    pub fn from_sized(bits: u32, signed: bool) -> IntTy {
        match (bits, signed) {
            (8, true) => IntTy::I8,
            (16, true) => IntTy::I16,
            (32, true) => IntTy::I32,
            (64, true) => IntTy::I64,
            (128, true) => IntTy::I128,
            (8, false) => IntTy::U8,
            (16, false) => IntTy::U16,
            (32, false) => IntTy::U32,
            _ => IntTy::U64,
        }
    }
    pub fn sized_name(self) -> &'static str {
        match self {
            IntTy::I8 => "Int8",
            IntTy::I16 => "Int16",
            IntTy::I32 => "Int32",
            IntTy::I64 => "Int64",
            IntTy::I128 => "Int128",
            IntTy::U8 => "UInt8",
            IntTy::U16 => "UInt16",
            IntTy::U32 => "UInt32",
            IntTy::U64 => "UInt64",
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Repr {
    Int(IntTy),
    /// An exact number that may not be whole, its numerator and denominator bounded:
    /// `Ratio<i32>`, `Ratio<i64>` or `Ratio<i128>` (the integer type given).
    Ratio(IntTy),
    /// An exact number that may not be whole and that nothing bounds: `BigRational`.
    BigRatio,
    F64,
    F32,
    Bool,
    Str,
    /// A payload-less tag.
    Unit(usize),
    Tuple(Vec<Repr>),
    /// `[T; n]`: a Rust array.
    Array(Box<Repr>, usize),
    Vector(Box<Repr>),
    Map(Box<Repr>, Box<Repr>),
    /// A map only ever looked up in (never walked, never written out): Rust's `HashMap`.
    /// Chosen by the generator for one value, never by a set.
    HashMap(Box<Repr>, Box<Repr>),
    Extern(usize),
}

/// The sized integer type whose bounds are exactly these, where `int_for` would choose a wider
/// one (the narrow types, and the unsigned ones).
fn sized_exactly(lo: &Rat, hi: &Rat) -> Option<IntTy> {
    for (bits, signed, ty) in [
        (8, true, IntTy::I8),
        (16, true, IntTy::I16),
        (8, false, IntTy::U8),
        (16, false, IntTy::U16),
        (32, false, IntTy::U32),
        (64, false, IntTy::U64),
    ] {
        let (l, h) = if signed {
            (-pow2(bits - 1), pow2(bits - 1) - rat(1))
        } else {
            (rat(0), pow2(bits) - rat(1))
        };
        if *lo == l && *hi == h {
            return Some(ty);
        }
    }
    None
}

/// The narrowest of `i32`, `i64` and `i128` that holds every integer up to `work` in size,
/// either sign (so that negating one cannot overflow).
pub fn ratio_int_for(work: &num_bigint::BigInt) -> Option<IntTy> {
    let w = rat_big(work.clone());
    for (bits, ty) in [(32, IntTy::I32), (64, IntTy::I64), (128, IntTy::I128)] {
        if w <= pow2(bits - 1) - rat(1) {
            return Some(ty);
        }
    }
    None
}

fn int_for(lo: &Rat, hi: &Rat) -> Option<IntTy> {
    for (bits, ty) in [(32, IntTy::I32), (64, IntTy::I64), (128, IntTy::I128)] {
        if *lo >= -pow2(bits - 1) && *hi <= pow2(bits - 1) - rat(1) {
            return Some(ty);
        }
    }
    None
}

impl Cx {
    /// The Rust form of a set (book section 12's table), kept once worked out.
    pub fn repr_of(&mut self, d: &Rc<Desc>, span: Span) -> R<Repr> {
        // (codegen loop 6) a set of maps only ever looked up in: Rust's `HashMap`
        match self.repr_of_kept(d, span) {
            Ok(Repr::Map(k, v)) if self.hash_map_descs.contains(d) => Ok(Repr::HashMap(k, v)),
            r => r,
        }
    }

    fn repr_of_kept(&mut self, d: &Rc<Desc>, span: Span) -> R<Repr> {
        if let Some(r) = self.repr_memo.get(d) {
            return Ok(r.clone());
        }
        let r = self.repr_of_uncached(d, span);
        match &r {
            Ok(x) => {
                self.repr_memo.insert(d.clone(), x.clone());
            }
            Err(_) => {
                self.repr_none.insert(d.clone());
            }
        }
        r
    }

    /// Whether a type has a Rust representation, without writing out why not.
    pub fn has_repr(&mut self, d: &Rc<Desc>, span: Span) -> bool {
        if self.repr_memo.contains_key(d) {
            return true;
        }
        if self.repr_none.contains(d) {
            return false;
        }
        self.repr_of(d, span).is_ok()
    }

    fn repr_of_uncached(&mut self, d: &Rc<Desc>, span: Span) -> R<Repr> {
        if let Some(k) = num_kind(d) {
            return match k {
                NumKind::F64 => Ok(Repr::F64),
                NumKind::F32 => Ok(Repr::F32),
                NumKind::Exact => {
                    if let Some((bits, signed)) = self.sized_of(d) {
                        return Ok(Repr::Int(IntTy::from_sized(bits, signed)));
                    }
                    // a number that may not be whole: the narrowest `Ratio` that holds the
                    // integers of every term of this type and of the work making them, or
                    // a `BigRational` when nothing bounds them
                    if crate::facts::may_be_fraction(d) {
                        let work = match &**d {
                            Desc::Single(Value::Num(r)) => {
                                Some(r.numer().abs().max(r.denom().clone()))
                            }
                            _ => self.rat_work.get(d).cloned().flatten(),
                        };
                        return Ok(match work.as_ref().and_then(ratio_int_for) {
                            Some(t) => Repr::Ratio(t),
                            None => Repr::BigRatio,
                        });
                    }
                    let (iv, whole) = match &**d {
                        Desc::Union(ms) => {
                            let mut acc: Option<(crate::facts::Iv, bool)> = None;
                            for m in ms {
                                let (i, w) = self.desc_iv(m, span)?;
                                acc = Some(match acc {
                                    None => (i, w),
                                    Some((a, aw)) => (a.hull(&i), aw && w),
                                });
                            }
                            acc.unwrap()
                        }
                        _ => self.desc_iv(d, span)?,
                    };
                    match (&iv.lo, &iv.hi, whole) {
                        // a set whose bounds are exactly a sized set's is that size (`Int8 &
                        // match n { … }` that covers the whole of `Int8`)
                        (Some(l), Some(h), true) if sized_exactly(l, h).is_some() => {
                            Ok(Repr::Int(sized_exactly(l, h).unwrap()))
                        }
                        (Some(l), Some(h), true) => int_for(l, h).map(Repr::Int).ok_or(()),
                        _ => Err(()),
                    }
                    .or_else(|_| {
                        err("E-UNBOUNDED", span, format!("a run-time exact number must be proven whole and within 128 bits; this one has type `{d}`. Say a sized set such as `Int32` for it, narrow it with `match`, or use `wrap` or `saturate`"))
                    })
                }
            };
        }
        if *d == self.d_bool {
            return Ok(Repr::Bool);
        }
        match &**d {
            Desc::Str | Desc::Single(Value::Str(_)) => Ok(Repr::Str),
            // a choice among known texts is text
            Desc::Union(ms)
                if ms
                    .iter()
                    .all(|m| matches!(**m, Desc::Str | Desc::Single(Value::Str(_)))) =>
            {
                Ok(Repr::Str)
            }
            Desc::Extern(e) => Ok(Repr::Extern(e.id)),
            // a value of `Id` that is known only as the program runs has no form in Rust yet
            Desc::Tags => err(
                "E-UNSUPPORTED",
                span,
                "not built yet: a value of `Id` given only as the program runs (an id that is a set of many ids)",
            ),
            Desc::Tag(k, None) => Ok(if k.id == self.t_true.id || k.id == self.t_false.id {
                Repr::Bool
            } else {
                Repr::Unit(k.id)
            }),
            Desc::VecT(ps, None) => {
                let mut rs = Vec::new();
                for p in ps {
                    rs.push(self.repr_of(p, span)?);
                }
                Ok(Repr::Tuple(rs))
            }
            Desc::Array(e, n) => Ok(Repr::Array(Box::new(self.repr_of(e, span)?), *n)),
            Desc::VecT(ps, Some(rest)) => {
                let e = union_of(ps.iter().chain([rest]).cloned().collect());
                Ok(Repr::Vector(Box::new(self.repr_of(&e, span)?)))
            }
            Desc::MapT(mt)
                if mt.closed && mt.pairs.is_empty() && mt.entries.values().all(|e| e.0) =>
            {
                let mut rs = Vec::new();
                for (_, (_, p)) in &mt.entries {
                    rs.push(self.repr_of(p, span)?);
                }
                Ok(Repr::Tuple(rs))
            }
            Desc::MapT(mt) if mt.entries.is_empty() && mt.pairs.len() == 1 => {
                let (k, v) = (
                    self.repr_of(&mt.pairs[0].0, span)?,
                    self.repr_of(&mt.pairs[0].1, span)?,
                );
                if matches!(k, Repr::F64 | Repr::F32) {
                    return err(
                        "E-PORT-TYPE",
                        span,
                        "a map keyed by floats has no Rust type in this implementation",
                    );
                }
                Ok(Repr::Map(Box::new(k), Box::new(v)))
            }
            _ => err(
                "E-PORT-TYPE",
                span,
                format!("the type `{d}` has no Rust type"),
            ),
        }
    }

    /// The type whose members are exactly the values of a Rust representation.
    pub fn natural(&mut self, r: &Repr, span: Span) -> R<Rc<Desc>> {
        Ok(match r {
            Repr::Int(t) => self
                .sized
                .iter()
                .find(|s| s.0 == t.sized_name())
                .unwrap()
                .1
                .clone(),
            // the numbers a `Ratio` or a `BigRational` holds: every exact number (a `Ratio`'s
            // bound is what the compiler proved of the values it keeps there)
            Repr::Ratio(_) | Repr::BigRatio => Rc::new(Desc::Rational),
            Repr::F64 => Rc::new(Desc::F64),
            Repr::F32 => Rc::new(Desc::F32),
            Repr::Bool => self.d_bool.clone(),
            Repr::Str => Rc::new(Desc::Str),
            Repr::Unit(k) => Rc::new(Desc::Tag(self.tags[*k].clone(), None)),
            Repr::Tuple(rs) => {
                let mut ps = Vec::new();
                for x in rs {
                    ps.push(self.natural(x, span)?);
                }
                Rc::new(Desc::VecT(ps, None))
            }
            Repr::Vector(e) => Rc::new(Desc::VecT(vec![], Some(self.natural(e, span)?))),
            Repr::Array(e, n) => Rc::new(Desc::Array(self.natural(e, span)?, *n)),
            Repr::Map(k, v) | Repr::HashMap(k, v) => {
                let pair = (self.natural(k, span)?, self.natural(v, span)?);
                Rc::new(Desc::MapT(MapTy {
                    entries: BTreeMap::new(),
                    pairs: vec![pair],
                    closed: true,
                }))
            }
            Repr::Extern(i) => Rc::new(Desc::Extern(self.extern_tys[*i].clone())),
        })
    }
}

/// A guard in disjunctive normal form over (condition term, required truth).
pub type Guard = Vec<BTreeSet<(TermId, bool)>>;

pub fn guard_true() -> Guard {
    vec![BTreeSet::new()]
}
pub fn guard_is_true(g: &Guard) -> bool {
    g.iter().any(|c| c.is_empty())
}

/// The condition "term `c` is `truth`" as a guard, with `not`, `&&` and `||` taken apart so
/// that a guard only ever reads conditions that were themselves evaluated strictly.
fn guard_lit(cx: &Cx, c: TermId, truth: bool) -> Guard {
    if let Some(k) = cx.term_const_bool(c) {
        return if k == truth { guard_true() } else { vec![] };
    }
    match &cx.terms[c as usize] {
        Term::Prim(Op::Not, a) => guard_lit(cx, a[0], !truth),
        Term::Select(a, b, f) if cx.term_const_bool(*f) == Some(false) => {
            if truth {
                guard_product(&guard_lit(cx, *a, true), &guard_lit(cx, *b, true))
            } else {
                guard_or(
                    &guard_lit(cx, *a, false),
                    &guard_product(&guard_lit(cx, *a, true), &guard_lit(cx, *b, false)),
                )
            }
        }
        Term::Select(a, t, b) if cx.term_const_bool(*t) == Some(true) => {
            if truth {
                guard_or(
                    &guard_lit(cx, *a, true),
                    &guard_product(&guard_lit(cx, *a, false), &guard_lit(cx, *b, true)),
                )
            } else {
                guard_product(&guard_lit(cx, *a, false), &guard_lit(cx, *b, false))
            }
        }
        _ => vec![[(c, truth)].into_iter().collect()],
    }
}

fn guard_product(a: &Guard, b: &Guard) -> Guard {
    let mut out: Guard = vec![];
    for x in a {
        for y in b {
            if x.iter().any(|(c, t)| y.contains(&(*c, !*t))) {
                continue;
            }
            let conj: BTreeSet<_> = x.union(y).cloned().collect();
            out = guard_or(&out, &vec![conj]);
        }
    }
    out
}

fn guard_or(a: &Guard, b: &Guard) -> Guard {
    let mut out: Guard = a.clone();
    for c in b {
        if !out.contains(c) {
            out.push(c.clone());
        }
    }
    loop {
        let mut changed = false;
        // absorption
        let snapshot = out.clone();
        out.retain(|c| !snapshot.iter().any(|d| d != c && d.is_subset(c)));
        // X∧c ∨ X∧¬c = X
        'outer: for i in 0..out.len() {
            for j in i + 1..out.len() {
                if out[i].len() == out[j].len() {
                    let diff: Vec<_> = out[i].symmetric_difference(&out[j]).cloned().collect();
                    if diff.len() == 2 && diff[0].0 == diff[1].0 {
                        let mut merged = out[i].clone();
                        merged.remove(&diff[0]);
                        merged.remove(&diff[1]);
                        out.remove(j);
                        out[i] = merged;
                        changed = true;
                        break 'outer;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    out
}

#[derive(Clone)]
pub struct Plan {
    /// Slotted terms in evaluation order (ascending level).
    pub order: Vec<TermId>,
    pub slots: BTreeSet<TermId>,
    pub guards: BTreeMap<TermId, Guard>,
    pub reads_ports: BTreeMap<TermId, BTreeSet<usize>>,
    pub reads_slots: BTreeMap<TermId, BTreeSet<TermId>>,
    pub level: BTreeMap<TermId, u32>,
    /// A node would have to read a condition that depends on the node itself.
    pub cyclic: bool,
}

/// Projections and leaves: reading them is not a computation worth a slot.
pub fn is_trivial(cx: &Cx, t: TermId) -> bool {
    match &cx.terms[t as usize] {
        Term::Port(_) | Term::Param(..) | Term::Const(_) | Term::Sym(_) => true,
        // an input seen as one variant of a choice of values, and the length of such a
        // list: read where needed
        Term::Cast(x) => {
            matches!(cx.terms[*x as usize], Term::Port(_) | Term::Param(..))
                && cx.variant_casts.contains(&t)
        }
        Term::Prim(Op::Len, a) => {
            matches!(cx.terms[a[0] as usize], Term::Cast(_)) && is_trivial(cx, a[0])
        }
        // a value built from constants alone is a constant
        Term::MkRecord(es) => es.iter().all(|e| {
            is_trivial(cx, e.1)
                && !matches!(cx.terms[e.1 as usize], Term::Port(_) | Term::Param(..))
        }),
        _ => false,
    }
}

/// Prune, give slots, compute guards, readers and levels.
pub fn plan(cx: &Cx, roots: &[TermId], leaves: &BTreeSet<TermId>) -> Plan {
    // reachable terms, children first
    let mut post = Vec::new();
    let mut seen = BTreeSet::new();
    fn dfs(
        cx: &Cx,
        t: TermId,
        leaves: &BTreeSet<TermId>,
        seen: &mut BTreeSet<TermId>,
        post: &mut Vec<TermId>,
    ) {
        if !seen.insert(t) {
            return;
        }
        if !leaves.contains(&t) {
            for c in cx.terms[t as usize].children() {
                dfs(cx, c, leaves, seen, post);
            }
        }
        post.push(t);
    }
    for r in roots {
        dfs(cx, *r, leaves, &mut seen, &mut post);
    }
    let mut uses: BTreeMap<TermId, usize> = BTreeMap::new();
    let mut guards: BTreeMap<TermId, Guard> = BTreeMap::new();
    for r in roots {
        guards.insert(*r, guard_true());
    }
    for t in post.iter().rev() {
        if leaves.contains(t) {
            continue;
        }
        let g = guards.get(t).cloned().unwrap_or_default();
        let term = &cx.terms[*t as usize];
        for (pos, c) in term.children().into_iter().enumerate() {
            *uses.entry(c).or_default() += 1;
            let cg = match (term, pos) {
                (Term::Select(cond, ..), 1) => guard_product(&g, &guard_lit(cx, *cond, true)),
                (Term::Select(cond, ..), 2) => guard_product(&g, &guard_lit(cx, *cond, false)),
                _ => g.clone(),
            };
            let merged = guard_or(guards.get(&c).unwrap_or(&vec![]), &cg);
            guards.insert(c, merged);
        }
    }
    // `xs[i] ?? d`: the test for `None` and the value where it is not are one read of the
    // `Option` (`unwrap_or`), so a position read so is not kept for two
    for t in &post {
        if let Term::Select(c, _, v) = &cx.terms[*t as usize] {
            if let (Term::Prim(Op::Eq, a), Term::Cast(x)) = (&cx.terms[*c as usize], &cx.terms[*v as usize]) {
                let none = |k: TermId| matches!(&cx.terms[k as usize], Term::Const(Value::Tag(d, None)) if d.name == "None");
                if a.len() == 2
                    && a[0] == *x
                    && none(a[1])
                    && matches!(cx.terms[*x as usize], Term::Prim(Op::At, _))
                    && uses.get(c) == Some(&1)
                    && uses.get(v) == Some(&1)
                {
                    if let Some(u) = uses.get_mut(x) {
                        *u = u.saturating_sub(1);
                    }
                }
            }
        }
    }
    // a list a loop makes (a map or a filter) that one walk over it reads, and nothing else,
    // when that walk reads nothing the list does not: walked with it, one pass and no list
    // made (`[v for [_, v: > 2] in pairs]` is `iter().filter(…).map(…)`), where the postlude
    // says so (`postlude.inlining`'s `fused`)
    let walked_with: BTreeSet<TermId> = if cx.inlining.fused == crate::Naming::Named {
        BTreeSet::new()
    } else {
        let mut parent: BTreeMap<TermId, TermId> = BTreeMap::new();
        for t in &post {
            if leaves.contains(t) {
                continue;
            }
            for c in cx.terms[*t as usize].children() {
                parent.insert(c, *t);
            }
        }
        // what a value reads that arrives: inputs, parameters, captured values
        fn reads(cx: &Cx, t: TermId, leaves: &BTreeSet<TermId>, memo: &mut BTreeMap<TermId, BTreeSet<TermId>>) -> BTreeSet<TermId> {
            if let Some(r) = memo.get(&t) {
                return r.clone();
            }
            let mut out = BTreeSet::new();
            if leaves.contains(&t) || matches!(cx.terms[t as usize], Term::Port(_) | Term::Param(..) | Term::Sym(_)) {
                out.insert(t);
            } else {
                for c in cx.terms[t as usize].children() {
                    out.extend(reads(cx, c, leaves, memo));
                }
            }
            memo.insert(t, out.clone());
            out
        }
        let mut memo = BTreeMap::new();
        let mut out = BTreeSet::new();
        for t in &post {
            if leaves.contains(t)
                || !matches!(cx.terms[*t as usize], Term::Each(EachKind::Map | EachKind::Filter, ..))
                || uses.get(t).copied() != Some(1)
                || roots.contains(t)
            {
                continue;
            }
            let Some(p) = parent.get(t).copied() else { continue };
            let walks = match &cx.terms[p as usize] {
                Term::Each(EachKind::Map | EachKind::Filter | EachKind::All, _, a) => a[0] == *t,
                Term::Prim(Op::List(crate::value::ListOp::Sum), a) => a[0] == *t,
                Term::Prim(Op::Text(crate::value::TextOp::Join), a) => a[0] == *t,
                _ => false,
            };
            if !walks {
                continue;
            }
            let mine = reads(cx, *t, leaves, &mut memo);
            let others = cx.terms[p as usize].children().into_iter().filter(|c| c != t).all(|c| reads(cx, c, leaves, &mut memo).is_subset(&mine));
            if others {
                out.insert(*t);
            }
        }
        out
    };
    let mut slots: BTreeSet<TermId> = roots.iter().copied().collect();
    for t in &post {
        if leaves.contains(t) || is_trivial(cx, *t) || walked_with.contains(t) {
            continue;
        }
        // a list reversed is the list read from its end: each reader walks it so (or copies
        // it from there), and no reversed list is kept between
        if matches!(cx.terms[*t as usize], Term::Prim(Op::List(crate::value::ListOp::Reversed), _)) && !roots.contains(t) {
            continue;
        }
        // a walk, or a Rust function, is worked out once, where it is needed: before the
        // rest when it is always needed, else in the one place that needs it
        let forced = matches!(
            cx.terms[*t as usize],
            Term::Extern(..) | Term::Call(..) | Term::Each(..)
        ) && (uses.get(t).copied().unwrap_or(0) != 1
            || guards.get(t).is_none_or(|g| guard_is_true(g)));
        // (a step one other reads is named where the postlude says so: `postlude.inlining`'s
        // `once`)
        let named_once = cx.inlining.once == crate::Naming::Named && uses.get(t).copied().unwrap_or(0) == 1;
        if forced || named_once || uses.get(t).copied().unwrap_or(0) > 1 {
            slots.insert(*t);
        }
    }
    // the conditions a slot's guard reads need values of their own
    loop {
        let mut add = Vec::new();
        for s in &slots {
            for conj in guards.get(s).into_iter().flatten() {
                for (c, _) in conj {
                    if !slots.contains(c) && !is_trivial(cx, *c) && !leaves.contains(c) {
                        add.push(*c);
                    }
                }
            }
        }
        if add.is_empty() {
            break;
        }
        slots.extend(add);
    }
    // what each node reads
    let mut reads_ports = BTreeMap::new();
    let mut reads_slots: BTreeMap<TermId, BTreeSet<TermId>> = BTreeMap::new();
    for s in &slots {
        let mut ports = BTreeSet::new();
        let mut rs = BTreeSet::new();
        let mut stack: Vec<TermId> = Vec::new();
        if !leaves.contains(s) {
            stack.extend(cx.terms[*s as usize].children());
        }
        if let Term::Port(i) = &cx.terms[*s as usize] {
            ports.insert(*i);
        }
        for conj in guards.get(s).into_iter().flatten() {
            stack.extend(conj.iter().map(|c| c.0));
        }
        let mut visited = BTreeSet::new();
        while let Some(t) = stack.pop() {
            if !visited.insert(t) {
                continue;
            }
            if slots.contains(&t) {
                rs.insert(t);
                continue;
            }
            if leaves.contains(&t) {
                continue;
            }
            if let Term::Port(i) = &cx.terms[t as usize] {
                ports.insert(*i);
            }
            stack.extend(cx.terms[t as usize].children());
        }
        reads_ports.insert(*s, ports);
        reads_slots.insert(*s, rs);
    }
    let mut level: BTreeMap<TermId, u32> = BTreeMap::new();
    fn lv(
        t: TermId,
        rs: &BTreeMap<TermId, BTreeSet<TermId>>,
        level: &mut BTreeMap<TermId, u32>,
        busy: &mut BTreeSet<TermId>,
        cyclic: &mut bool,
    ) -> u32 {
        if let Some(l) = level.get(&t) {
            return *l;
        }
        if !busy.insert(t) {
            *cyclic = true;
            if std::env::var_os("GRAPH_DEBUG").is_some() {
                eprintln!("cycle at {t}; busy = {busy:?}");
            }
            return 0;
        }
        let l = rs[&t]
            .iter()
            .map(|r| lv(*r, rs, level, busy, cyclic) + 1)
            .max()
            .unwrap_or(0);
        busy.remove(&t);
        level.insert(t, l);
        l
    }
    let mut cyclic = false;
    for s in &slots {
        lv(
            *s,
            &reads_slots,
            &mut level,
            &mut BTreeSet::new(),
            &mut cyclic,
        );
    }
    if cyclic && std::env::var_os("GRAPH_DEBUG").is_some() {
        for s in &slots {
            eprintln!(
                "slot {s}: {:?}\n   guard {:?}\n   reads {:?}",
                cx.terms[*s as usize],
                guards.get(s),
                reads_slots[s]
            );
        }
    }
    let mut order: Vec<TermId> = slots.iter().copied().collect();
    order.sort_by_key(|t| (level[t], *t));
    Plan {
        order,
        slots,
        guards,
        reads_ports,
        reads_slots,
        level,
        cyclic,
    }
}
