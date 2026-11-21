//! Lifting (spec 6.3), membership and inclusion (spec section 10).

use crate::cx::*;
use crate::facts::{Iv, V3};
use crate::value::*;
use proc_macro2::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumKind {
    Exact,
    F64,
    F32,
}

pub fn num_kind(d: &Desc) -> Option<NumKind> {
    match d {
        Desc::Rational | Desc::Range { .. } => Some(NumKind::Exact),
        Desc::F64 => Some(NumKind::F64),
        Desc::F32 => Some(NumKind::F32),
        Desc::Single(Value::Num(_)) => Some(NumKind::Exact),
        Desc::Single(Value::F64(_)) => Some(NumKind::F64),
        Desc::Single(Value::F32(_)) => Some(NumKind::F32),
        Desc::Refine(b, _) => num_kind(b),
        Desc::Union(ms) => {
            let k = num_kind(&ms[0])?;
            ms.iter().all(|m| num_kind(m) == Some(k)).then_some(k)
        }
        _ => None,
    }
}

pub fn value_tag(v: &Value) -> Option<TagKey> {
    Some(match v {
        Value::Num(_) => TagKey::Rational,
        Value::F64(_) => TagKey::F64,
        Value::F32(_) => TagKey::F32,
        Value::Str(_) => TagKey::Str,
        Value::Kw(_) | Value::OptKw(_) => TagKey::Keyword,
        Value::Map(_) => TagKey::Map,
        Value::Tag(k, _) => TagKey::User(k.id),
        Value::Ctor(_) | Value::Fn(_) | Value::Builtin(_) | Value::Extern(_) | Value::Opaque(..) | Value::Behaviour(..) => TagKey::Fn,
        Value::Type(_) => TagKey::Type,
        Value::Site(_) => TagKey::Site,
    })
}

/// The tags a member of `d` can have; `None` when any tag is possible.
pub fn tag_set(d: &Desc) -> Option<BTreeSet<TagKey>> {
    let one = |k| Some([k].into_iter().collect());
    match d {
        Desc::Rational | Desc::Range { .. } => one(TagKey::Rational),
        Desc::F64 => one(TagKey::F64),
        Desc::F32 => one(TagKey::F32),
        Desc::Str => one(TagKey::Str),
        Desc::Keyword => one(TagKey::Keyword),
        Desc::Fn | Desc::FnT { .. } => one(TagKey::Fn),
        Desc::Type => one(TagKey::Type),
        Desc::Site => one(TagKey::Site),
        Desc::Any => None,
        Desc::Never => Some(BTreeSet::new()),
        Desc::Tag(k, _) => one(TagKey::User(k.id)),
        Desc::Extern(e) => one(TagKey::Extern(e.id)),
        Desc::Single(v) => one(value_tag(v)?),
        Desc::Union(ms) => {
            let mut s = BTreeSet::new();
            for m in ms {
                s.extend(tag_set(m)?);
            }
            Some(s)
        }
        Desc::Refine(b, _) => tag_set(b),
        Desc::MapT(_) | Desc::VecT(..) => one(TagKey::Map),
        Desc::Events(_) | Desc::Kept(..) | Desc::Source(..) | Desc::Opaque(_) => None,
    }
}

fn contains_refine(d: &Desc) -> bool {
    match d {
        Desc::Refine(..) => true,
        Desc::Union(ms) => ms.iter().any(|m| contains_refine(m)),
        Desc::Tag(_, Some(p)) => contains_refine(p),
        _ => false,
    }
}

/// The one value of a type that has exactly one.
pub fn singleton_value(d: &Desc) -> Option<Value> {
    match d {
        Desc::Single(v) => Some(v.clone()),
        Desc::Tag(k, None) => Some(Value::Tag(k.clone(), None)),
        Desc::Tag(k, Some(p)) => Some(Value::Tag(k.clone(), Some(Rc::new(singleton_value(p)?)))),
        _ => None,
    }
}

/// The members of a closed set of known compound values: a union such as `=km | =mile`.
/// Sets of numbers, of booleans and of payload-less tags have representations of their own.
pub fn alt_values(d: &Desc) -> Option<Vec<Value>> {
    let Desc::Union(ms) = d else { return None };
    let vals: Option<Vec<Value>> = ms.iter().map(|m| singleton_value(m)).collect();
    let vals = vals?;
    if vals.iter().all(|v| matches!(v, Value::Tag(_, Some(_)) | Value::Map(_)) || static_only(v)) {
        Some(vals)
    } else {
        None
    }
}

/// A function or a type: a value with no form of its own at run time. One that is known
/// is not stored; one of several is stored as which of them it is.
pub fn static_only(v: &Value) -> bool {
    (v.is_function() && !matches!(v, Value::Opaque(..))) || matches!(v, Value::Type(_))
}

/// The members of a closed set, including a set of one function or type.
pub fn alt_set(d: &Desc) -> Option<Vec<Value>> {
    match d {
        Desc::Single(v) if static_only(v) => Some(vec![v.clone()]),
        _ => alt_values(d),
    }
}

pub fn any() -> Rc<Desc> {
    Rc::new(Desc::Any)
}

/// A vector type read as a map type with its positions as keys.
fn vec_as_map(ps: &[Rc<Desc>], rest: &Option<Rc<Desc>>) -> MapTy {
    MapTy {
        entries: ps.iter().enumerate().map(|(i, p)| (Value::int(i as i64), (true, p.clone()))).collect(),
        pairs: rest.iter().map(|r| (range(Some(rat(ps.len() as i64)), None, true), r.clone())).collect(),
        closed: true,
    }
}

impl Cx {
    /// Evaluate a tag's payload type if it has not been yet; declarations may come in any order.
    pub fn ensure_payload(&mut self, k: &Rc<TagDef>) -> R<()> {
        let Some(pos) = self.pending_payloads.iter().position(|p| p.0 == k.id) else { return Ok(()) };
        let (_, e, env) = self.pending_payloads.remove(pos);
        let d = self.eval_type(&e, &env)?;
        // a tagged map has exactly the keys declared (spec 13.1)
        let d = match &*d {
            Desc::MapT(mt) => Rc::new(Desc::MapT(MapTy { entries: mt.entries.clone(), pairs: mt.pairs.clone(), closed: true })),
            _ => d,
        };
        *k.payload.borrow_mut() = Some(d);
        Ok(())
    }

    /// Lift a value in type position to a descriptor (spec 6.3).
    pub fn lift(&mut self, v: &Value, span: Span) -> R<Rc<Desc>> {
        if let Value::Ctor(k) = v {
            self.ensure_payload(k)?;
        }
        // the constructor of a type declared as data stands for the set of its values
        if let Value::Fn(c) = v {
            if let Some(n) = &c.def.name {
                let set = format!("__set_{n}");
                if self.is_bound(&set, &c.env) {
                    if let AV::Known(Value::Type(d)) = self.lookup(&set, &c.env, span)? {
                        return Ok(d);
                    }
                }
            }
        }
        if let Value::Fn(c) = v {
            if let Some((shape, env)) = self.struct_sets.get(&c.def.id).cloned() {
                return self.eval_type(&shape, &env);
            }
        }
        // any other function is a predicate: the set of what it says true for
        if let Value::Fn(_) = v {
            return Ok(Rc::new(Desc::Refine(any(), v.clone())));
        }
        match v {
            Value::Type(d) => Ok(d.clone()),
            Value::Tag(k, None) => Ok(Rc::new(Desc::Tag(k.clone(), None))),
            Value::Ctor(k) => {
                let p = k.payload.borrow().clone().unwrap_or_else(any);
                Ok(Rc::new(Desc::Tag(k.clone(), Some(p))))
            }
            Value::Map(m) => {
                if let Some(vs) = as_vector(m) {
                    let mut ps = Vec::new();
                    for x in vs {
                        ps.push(self.lift(x, span)?);
                    }
                    return Ok(Rc::new(Desc::VecT(ps, None)));
                }
                let mut mt = MapTy { entries: BTreeMap::new(), pairs: Vec::new(), closed: false };
                for (k, x) in m.iter() {
                    let d = self.lift(x, span)?;
                    match k {
                        Value::OptKw(n) => {
                            if !matches!(*d, Desc::Never) {
                                mt.entries.insert(Value::Kw(n.clone()), (false, d));
                            }
                        }
                        Value::Type(kd) => {
                            if matches!(**kd, Desc::Any) && matches!(*d, Desc::Never) {
                                mt.closed = true;
                            } else {
                                mt.pairs.push((kd.clone(), d));
                            }
                        }
                        Value::Tag(..) | Value::Ctor(_) if self.lift(k, span).is_ok() && !matches!(k, Value::Tag(_, Some(_))) => {
                            let kd = self.lift(k, span)?;
                            mt.pairs.push((kd, d));
                        }
                        _ => {
                            mt.entries.insert(k.clone(), (true, d));
                        }
                    }
                }
                Ok(Rc::new(Desc::MapT(mt)))
            }
            _ => err("E-NOT-A-TYPE", span, format!("`{v}` is not a type; to mean exactly this value, write `={v}`")),
        }
    }

    pub fn failure_desc(&self) -> Rc<Desc> {
        union_of(
            self.tags
                .iter()
                .filter(|t| t.failure)
                .map(|t| Rc::new(Desc::Tag(t.clone(), t.payload.borrow().clone())))
                .collect(),
        )
    }

    pub fn is_failure_desc(d: &Desc) -> bool {
        matches!(d, Desc::Tag(k, _) if k.failure)
    }

    /// `member(v, D)` of spec 10.1, by evaluation.
    pub fn member(&mut self, v: &Value, d: &Rc<Desc>, span: Span) -> R<bool> {
        Ok(match &**d {
            Desc::Any => true,
            Desc::Never => false,
            Desc::Rational => matches!(v, Value::Num(_)),
            Desc::F64 => matches!(v, Value::F64(_)),
            Desc::F32 => matches!(v, Value::F32(_)),
            Desc::Str => matches!(v, Value::Str(_)),
            Desc::Keyword => matches!(v, Value::Kw(_)),
            Desc::Site => matches!(v, Value::Site(_)),
            Desc::Fn | Desc::FnT { .. } => v.is_function(),
            Desc::Type => self.lift(v, span).is_ok(),
            Desc::Range { lo, hi, whole } => match v {
                Value::Num(r) => {
                    lo.as_ref().is_none_or(|l| l <= r) && hi.as_ref().is_none_or(|h| r <= h) && (!*whole || is_whole(r))
                }
                _ => false,
            },
            Desc::Tag(k, None) => matches!(v, Value::Tag(t, None) if t.id == k.id),
            Desc::Tag(k, Some(p)) => match v {
                Value::Tag(t, Some(pv)) if t.id == k.id => self.member(pv, p, span)?,
                _ => false,
            },
            Desc::Extern(_) => false,
            Desc::Single(w) => v == w,
            Desc::Union(ms) => {
                for m in ms {
                    if self.member(v, m, span)? {
                        return Ok(true);
                    }
                }
                false
            }
            Desc::Refine(e, p) => {
                if !self.member(v, e, span)? {
                    return Ok(false);
                }
                let r = self.apply_pred(p, AV::Known(v.clone()), span)?;
                match r {
                    AV::Known(b) => self.as_bool(&b) == Some(true),
                    _ => false,
                }
            }
            Desc::MapT(mt) => match v {
                Value::Map(m) => self.member_map(m, mt, span)?,
                _ => false,
            },
            Desc::VecT(ps, rest) => match v {
                Value::Map(m) => match as_vector(m) {
                    Some(vs) => {
                        if vs.len() < ps.len() || (rest.is_none() && vs.len() != ps.len()) {
                            return Ok(false);
                        }
                        for (i, x) in vs.iter().enumerate() {
                            let t = if i < ps.len() { &ps[i] } else { rest.as_ref().unwrap() };
                            if !self.member(x, t, span)? {
                                return Ok(false);
                            }
                        }
                        true
                    }
                    None => false,
                },
                _ => false,
            },
            Desc::Events(_) | Desc::Kept(..) | Desc::Source(..) | Desc::Opaque(_) => false,
        })
    }

    fn member_map(&mut self, m: &BTreeMap<Value, Value>, mt: &MapTy, span: Span) -> R<bool> {
        for (k, (req, t)) in &mt.entries {
            match m.get(k) {
                Some(x) => {
                    if !self.member(x, t, span)? {
                        return Ok(false);
                    }
                }
                None if *req => return Ok(false),
                None => {}
            }
        }
        for (k, x) in m.iter() {
            if mt.entries.contains_key(k) {
                continue;
            }
            let mut covered = false;
            for (kt, vt) in &mt.pairs {
                if self.member(k, kt, span)? {
                    covered = true;
                    if !self.member(x, vt, span)? {
                        return Ok(false);
                    }
                }
            }
            // what a value of a declared struct carries to say which struct it is
            let own_type = matches!((k, x), (Value::Kw(n), Value::Fn(_)) if &**n == "type");
            if mt.closed && !covered && !own_type {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn prove_av(&mut self, a: &AV) -> V3 {
        match a {
            AV::Known(v) => match self.as_bool(v) {
                Some(b) => V3::from_bool(b),
                None => V3::Unknown,
            },
            AV::Res(t, _) => self.prove(*t),
            _ => V3::Unknown,
        }
    }

    /// A boolean term saying `t` lies in the range.
    pub fn range_test(&mut self, t: TermId, lo: &Option<Rat>, hi: &Option<Rat>, whole: bool) -> TermId {
        let b = self.d_bool.clone();
        let mut acc = self.const_bool(true);
        if whole {
            let w = self.term(Term::Prim(Op::IsWhole, vec![t]), b.clone());
            acc = self.and_term(acc, w);
        }
        if let Some(l) = lo {
            let c = self.const_term(Value::Num(l.clone()));
            let x = self.term(Term::Prim(Op::Le, vec![c, t]), b.clone());
            acc = self.and_term(acc, x);
        }
        if let Some(h) = hi {
            let c = self.const_term(Value::Num(h.clone()));
            let x = self.term(Term::Prim(Op::Le, vec![t, c]), b.clone());
            acc = self.and_term(acc, x);
        }
        acc
    }

    /// Verdict on a refinement or range of `T` for an arbitrary member of `S` (inclusion rule 6).
    fn include_pred(&mut self, s: &Rc<Desc>, t: &Rc<Desc>, span: Span) -> R<V3> {
        let m = self.mark();
        self.next_sym += 1;
        let sym = self.term(Term::Sym(self.next_sym), s.clone());
        let saved = std::mem::replace(&mut self.local_type_facts, true);
        let x = self.mk_res(sym, s.clone(), span);
        self.local_type_facts = saved;
        let x = x?;
        let v = match &**t {
            Desc::Refine(_, q) => {
                let r = self.apply_pred(q, x, span)?;
                self.prove_av(&r)
            }
            Desc::Range { lo, hi, whole } => match &x {
                AV::Res(r, _) if self.is_exact(*r) => {
                    let g = self.range_test(*r, lo, hi, *whole);
                    self.prove(g)
                }
                AV::Known(Value::Num(_)) => V3::Unknown,
                _ => V3::Unknown,
            },
            _ => V3::Unknown,
        };
        self.reset(m);
        Ok(v)
    }

    /// `include(Γ, S, T)` of spec 10.2.
    pub fn include(&mut self, s: &Rc<Desc>, t: &Rc<Desc>, span: Span) -> R<V3> {
        // 1, 2
        if s == t || matches!(**t, Desc::Any) || matches!(**s, Desc::Never) {
            return Ok(V3::Yes);
        }
        // nothing is known about an arbitrary type but itself
        if matches!(**t, Desc::Opaque(_)) || matches!(**s, Desc::Opaque(_)) {
            return Ok(V3::Unknown);
        }
        // 3
        match &**s {
            Desc::Single(v) => return Ok(V3::from_bool(self.member(v, t, span)?)),
            Desc::Tag(k, None) => {
                let v = Value::Tag(k.clone(), None);
                return Ok(V3::from_bool(self.member(&v, t, span)?));
            }
            _ => {}
        }
        // 4
        if let Desc::Union(ms) = &**s {
            let mut all_no = true;
            let mut acc = V3::Yes;
            for m in ms {
                let v = self.include(m, t, span)?;
                all_no &= v == V3::No;
                acc = acc.and(v);
            }
            return Ok(if acc == V3::No && !all_no { V3::Unknown } else { acc });
        }
        // 5
        if let Desc::Union(ms) = &**t {
            let mut acc = V3::Unknown;
            for m in ms {
                acc = acc.or(self.include(s, m, span)?);
            }
            if acc == V3::Unknown && self.rule12(s, t) {
                return Ok(V3::No);
            }
            return Ok(acc);
        }
        // ranges
        if let (Desc::Range { lo: a, hi: b, whole: w }, Desc::Range { lo: c, hi: d, whole: x }) = (&**s, &**t) {
            let (si, ti) = (Iv { lo: a.clone(), hi: b.clone() }, Iv { lo: c.clone(), hi: d.clone() });
            if ti.contains_iv(&si) && (*w || !*x) {
                return Ok(V3::Yes);
            }
            let m = si.meet(&ti);
            if let (Some(l), Some(h)) = (&m.lo, &m.hi) {
                if l > h {
                    return Ok(V3::No);
                }
            }
            return Ok(V3::Unknown);
        }
        if matches!(**t, Desc::Rational) && num_kind(s) == Some(NumKind::Exact) {
            return Ok(V3::Yes);
        }
        // 6
        match &**t {
            Desc::Refine(e, _) => {
                let a = self.include(s, e, span)?;
                return Ok(match a {
                    V3::Yes => self.include_pred(s, t, span)?,
                    V3::No => V3::No,
                    V3::Unknown => V3::Unknown,
                });
            }
            Desc::Range { .. } => {
                if num_kind(s) == Some(NumKind::Exact) {
                    return self.include_pred(s, t, span);
                }
            }
            _ => {}
        }
        // 7
        if let Desc::Refine(e, _) = &**s {
            return Ok(match self.include(e, t, span)? {
                V3::Yes => V3::Yes,
                V3::No => V3::No,
                V3::Unknown => V3::Unknown,
            });
        }
        match (&**s, &**t) {
            // 8
            (Desc::Tag(k, Some(p)), Desc::Tag(l, Some(q))) if k.id == l.id => return self.include(p, q, span),
            // 9
            (Desc::VecT(sp, sr), Desc::VecT(tp, tr)) => {
                let (m, n) = (sp.len(), tp.len());
                let len_ok = match (sr, tr) {
                    (None, None) => m == n,
                    (_, Some(_)) => m >= n,
                    (Some(_), None) => return Ok(V3::Unknown),
                };
                if !len_ok {
                    return Ok(if sr.is_none() { V3::No } else { V3::Unknown });
                }
                let mut acc = V3::Yes;
                for (i, p) in sp.iter().enumerate() {
                    let target = if i < n { &tp[i] } else { tr.as_ref().unwrap() };
                    acc = acc.and(self.include(p, target, span)?);
                }
                if let (Some(q), Some(r)) = (sr, tr) {
                    acc = acc.and(self.include(q, r, span)?);
                }
                return Ok(acc);
            }
            // 10
            (Desc::MapT(_) | Desc::VecT(..), Desc::MapT(tm)) => {
                let converted;
                let sm = match &**s {
                    Desc::MapT(m) => m,
                    Desc::VecT(ps, rest) => {
                        converted = vec_as_map(ps, rest);
                        &converted
                    }
                    _ => unreachable!(),
                };
                let v = self.include_map(sm, tm, span)?;
                return Ok(if v == V3::No { V3::Unknown } else { v });
            }
            // 11
            (
                Desc::FnT { shape: s1, inputs: i1, result: r1 },
                Desc::FnT { shape: s2, inputs: i2, result: r2 },
            ) => {
                if s1 != s2 || i1.len() != i2.len() {
                    return Ok(V3::Unknown);
                }
                if *s1 == Shape::Named && i1.iter().zip(i2).any(|(a, b)| a.0 != b.0) {
                    return Ok(V3::Unknown);
                }
                let mut acc = self.include(r1, r2, span)?;
                for (a, b) in i1.iter().zip(i2) {
                    acc = acc.and(self.include(&b.1, &a.1, span)?);
                }
                return Ok(if acc == V3::No { V3::Unknown } else { acc });
            }
            (Desc::FnT { .. }, Desc::Fn) => return Ok(V3::Yes),
            _ => {}
        }
        // 12, 13
        Ok(if self.rule12(s, t) { V3::No } else { V3::Unknown })
    }

    fn rule12(&self, s: &Desc, t: &Desc) -> bool {
        match (tag_set(s), tag_set(t)) {
            (Some(a), Some(b)) => a.is_disjoint(&b) && !contains_refine(s),
            _ => false,
        }
    }

    fn include_map(&mut self, s: &MapTy, t: &MapTy, span: Span) -> R<V3> {
        let mut acc = V3::Yes;
        for (k, (req, tk)) in &t.entries {
            match s.entries.get(k) {
                Some((sreq, sk)) => {
                    if *req && !*sreq {
                        acc = acc.and(V3::Unknown);
                    }
                    acc = acc.and(self.include(sk, tk, span)?);
                }
                None => {
                    // covered by a pair of S?
                    let mut pair_ty = None;
                    for (kt, vt) in &s.pairs {
                        if self.member(k, kt, span)? {
                            pair_ty = Some(vt.clone());
                        }
                    }
                    if *req {
                        acc = acc.and(V3::Unknown);
                    } else if let Some(vt) = pair_ty {
                        acc = acc.and(self.include(&vt, tk, span)?);
                    } else if !s.closed && !matches!(**tk, Desc::Any) {
                        acc = acc.and(V3::Unknown);
                    }
                }
            }
        }
        for (kt, vt) in &t.pairs {
            for (k, (_, sk)) in &s.entries {
                if t.entries.contains_key(k) {
                    continue;
                }
                if self.member(k, kt, span)? {
                    acc = acc.and(self.include(sk, vt, span)?);
                }
            }
            for (skt, svt) in &s.pairs {
                if !self.rule12(skt, kt) {
                    acc = acc.and(self.include(svt, vt, span)?);
                }
            }
            if !s.closed && !matches!(**vt, Desc::Any) {
                acc = acc.and(V3::Unknown);
            }
        }
        if t.closed {
            if !s.closed {
                acc = acc.and(V3::Unknown);
            } else {
                for k in s.entries.keys() {
                    if t.entries.contains_key(k) {
                        continue;
                    }
                    let mut ok = false;
                    for (kt, _) in &t.pairs {
                        ok |= self.member(k, kt, span)?;
                    }
                    if !ok {
                        acc = acc.and(V3::Unknown);
                    }
                }
                for (skt, _) in &s.pairs {
                    let mut ok = V3::Unknown;
                    for (kt, _) in &t.pairs {
                        ok = ok.or(self.include(skt, kt, span)?);
                    }
                    acc = acc.and(ok);
                }
            }
        }
        Ok(acc)
    }

    /// Sharpen the type of a residual term by the facts about it (spec 10.3).
    pub fn sharpen(&mut self, r: TermId, d: &Rc<Desc>) -> Rc<Desc> {
        match &**d {
            Desc::Rational | Desc::Range { .. } if self.is_exact(r) => {
                let iv = self.interval(r, true);
                range(iv.lo, iv.hi, self.whole(r, true))
            }
            Desc::VecT(ps, Some(rest)) => {
                let len = self.term(Term::Prim(Op::Len, vec![r]), range(Some(rat(0)), Some(pow2(63) - rat(1)), true));
                let iv = self.interval(len, true);
                match (&iv.lo, &iv.hi) {
                    (Some(a), Some(b)) if a == b => {
                        use num_traits::ToPrimitive;
                        let n = a.to_integer().to_usize().unwrap_or(0);
                        let mut out = ps.clone();
                        while out.len() < n {
                            out.push(rest.clone());
                        }
                        Rc::new(Desc::VecT(out, None))
                    }
                    _ => d.clone(),
                }
            }
            Desc::MapT(mt) => {
                let present: Vec<Value> = self
                    .gfacts
                    .iter()
                    .chain(self.lfacts.iter())
                    .filter_map(|f| match f {
                        Fact::Key(x, k, true) if *x == r => Some(k.clone()),
                        _ => None,
                    })
                    .collect();
                if present.is_empty() {
                    return d.clone();
                }
                let mut entries = mt.entries.clone();
                for k in present {
                    let ty = match entries.get(&k) {
                        Some((_, t)) => t.clone(),
                        None => {
                            let mut found = any();
                            for (kt, vt) in &mt.pairs {
                                if self.member(&k, kt, Span::call_site()).unwrap_or(false) {
                                    found = vt.clone();
                                }
                            }
                            found
                        }
                    };
                    entries.insert(k, (true, ty));
                }
                Rc::new(Desc::MapT(MapTy { entries, pairs: mt.pairs.clone(), closed: mt.closed }))
            }
            Desc::Union(ms) => {
                let excluded = self.excluded_tags(r);
                let mut only = None;
                for m in ms {
                    if let Some(ts) = tag_set(m) {
                        for k in ts {
                            if self.tag_fact(r, k) == Some(true) {
                                only = Some(k);
                            }
                        }
                    }
                }
                let keep: Vec<_> = ms
                    .iter()
                    .filter(|m| match tag_set(m) {
                        Some(ts) => match only {
                            Some(k) => ts.contains(&k),
                            None => !ts.iter().all(|k| excluded.contains(k)),
                        },
                        None => true,
                    })
                    .cloned()
                    .collect();
                union_of(keep)
            }
            _ => d.clone(),
        }
    }

    pub fn static_type(&mut self, a: &AV) -> Rc<Desc> {
        match a {
            AV::Known(v) => single(v.clone()),
            AV::Res(r, d) => self.sharpen(*r, d),
            AV::PMap(pm) => {
                if pm.rest.is_none() {
                    if let Some(vs) = as_vector(&pm.entries) {
                        let ps = vs.into_iter().map(|x| self.static_type(x)).collect();
                        return Rc::new(Desc::VecT(ps, None));
                    }
                }
                let mut entries = BTreeMap::new();
                for (k, v) in &pm.entries {
                    entries.insert(k.clone(), (true, self.static_type(v)));
                }
                let (pairs, closed) = match &pm.rest {
                    None => (vec![], true),
                    Some((_, d)) => match &**d {
                        Desc::MapT(mt) => {
                            for (k, e) in &mt.entries {
                                entries.entry(k.clone()).or_insert_with(|| e.clone());
                            }
                            (mt.pairs.clone(), mt.closed)
                        }
                        _ => (vec![], false),
                    },
                };
                Rc::new(Desc::MapT(MapTy { entries, pairs, closed }))
            }
            AV::PTag(k, p) => {
                let pt = self.static_type(p);
                Rc::new(Desc::Tag(k.clone(), Some(pt)))
            }
            AV::Choice(_, x, y) => {
                let (a, b) = (self.static_type(x), self.static_type(y));
                union_of(vec![a, b])
            }
            AV::Source(i) => {
                let (k, v) = self.ports[*i].source.clone().unwrap();
                Rc::new(Desc::Source(k, v))
            }
            AV::Never => Rc::new(Desc::Never),
        }
    }

    /// `holds(Γ, a, T)` of spec 10.4.
    /// The value without what is not data: against a record type, a function or a type
    /// held under a keyword the type does not name (a method, `:type`) is not looked at.
    pub(crate) fn data_only(&self, a: &AV, t: &Rc<Desc>) -> Option<AV> {
        let mut base = t;
        while let Desc::Refine(b, _) = &**base {
            base = b;
        }
        let Desc::MapT(mt) = &**base else { return None };
        let extra = |k: &Value, known: Option<&Value>| {
            matches!(k, Value::Kw(_)) && !mt.entries.contains_key(k) && known.is_some_and(|x| x.is_function() || matches!(x, Value::Type(_)))
        };
        match a {
            AV::Known(Value::Map(m)) if m.iter().any(|(k, v)| extra(k, Some(v))) => {
                Some(AV::Known(Value::Map(Rc::new(m.iter().filter(|(k, v)| !extra(k, Some(v))).map(|(k, v)| (k.clone(), v.clone())).collect()))))
            }
            AV::PMap(pm) if pm.entries.iter().any(|(k, v)| extra(k, if let AV::Known(x) = v { Some(x) } else { None })) => {
                let entries = pm.entries.iter().filter(|(k, v)| !extra(k, if let AV::Known(x) = v { Some(x) } else { None })).map(|(k, v)| (k.clone(), v.clone())).collect();
                Some(AV::PMap(Rc::new(PMapV { entries, rest: pm.rest.clone() })))
            }
            _ => None,
        }
    }

    pub fn holds(&mut self, a: &AV, t: &Rc<Desc>, span: Span) -> R<V3> {
        if matches!(**t, Desc::Any) {
            return Ok(V3::Yes);
        }
        if let Some(b) = self.data_only(a, t) {
            return self.holds(&b, t, span);
        }
        // a run-time condition against `=true` or `=false` is a question for the prover
        if let (AV::Res(c, _), Desc::Tag(k, None)) = (a, &**t) {
            if k.id == self.t_true.id || k.id == self.t_false.id {
                let goal = if k.id == self.t_true.id { *c } else { self.not_term(*c) };
                return Ok(self.prove(goal));
            }
        }
        if self.contradictory() {
            return Ok(V3::Yes);
        }
        match a {
            AV::Never => Ok(V3::Yes),
            AV::Known(_) if matches!(**t, Desc::Opaque(_)) => Ok(V3::Unknown),
            AV::Known(v) => Ok(V3::from_bool(self.member(v, t, span)?)),
            AV::Choice(c, x, y) => {
                let m = self.mark();
                self.learn(*c, true, false);
                let hx = self.holds(x, t, span)?;
                self.reset(m);
                self.learn(*c, false, false);
                let hy = self.holds(y, t, span)?;
                self.reset(m);
                Ok(hx.and(hy))
            }
            AV::Source(_) => {
                let s = self.static_type(a);
                self.include(&s, t, span)
            }
            AV::PMap(_) | AV::PTag(..) | AV::Res(..) => {
              if let AV::Res(r, d) = a {
                  let s = self.sharpen(*r, d);
                  if &s == t || matches!((&*s, &**t), (Desc::Union(_), Desc::Union(_))) && self.include(&s, t, span)? == V3::Yes {
                      return Ok(V3::Yes);
                  }
              }
              match &**t {
                Desc::Refine(e, q) => {
                    // the predicate is only meaningful on a member of the base type
                    let he = self.holds(a, e, span)?;
                    if he != V3::Yes {
                        return Ok(he);
                    }
                    let r = self.apply_pred(q, a.clone(), span)?;
                    Ok(he.and(self.prove_av(&r)))
                }
                Desc::Union(ms) => {
                    let mut acc = V3::Unknown;
                    let mut all_no = true;
                    for m in ms.clone() {
                        let v = self.holds(a, &m, span)?;
                        all_no &= v == V3::No;
                        acc = acc.or(v);
                    }
                    Ok(if all_no { V3::No } else { acc })
                }
                _ => self.holds_structural(a, t, span),
              }
            }
        }
    }

    fn holds_structural(&mut self, a: &AV, t: &Rc<Desc>, span: Span) -> R<V3> {
        match (a, &**t) {
            (AV::PTag(k, p), Desc::Tag(l, Some(q))) => {
                if k.id != l.id {
                    return Ok(V3::No);
                }
                self.holds(p, q, span)
            }
            (AV::PTag(..), _) => {
                let s = self.static_type(a);
                Ok(if self.rule12(&s, t) { V3::No } else { self.include(&s, t, span)? })
            }
            (AV::PMap(pm), Desc::VecT(ps, rest)) => {
                if pm.rest.is_some() {
                    return Ok(V3::Unknown);
                }
                let Some(vs) = as_vector(&pm.entries) else { return Ok(V3::No) };
                if vs.len() < ps.len() || (rest.is_none() && vs.len() != ps.len()) {
                    return Ok(V3::No);
                }
                let mut acc = V3::Yes;
                for (i, x) in vs.into_iter().enumerate() {
                    let target = if i < ps.len() { &ps[i] } else { rest.as_ref().unwrap() };
                    acc = acc.and(self.holds(x, target, span)?);
                }
                Ok(acc)
            }
            (AV::PMap(pm), Desc::MapT(mt)) => {
                let mut acc = V3::Yes;
                for (k, (req, tk)) in &mt.entries {
                    match pm.entries.get(k) {
                        Some(x) => acc = acc.and(self.holds(x, tk, span)?),
                        None if *req => {
                            acc = acc.and(if pm.rest.is_none() { V3::No } else { V3::Unknown });
                        }
                        None => {
                            if pm.rest.is_some() {
                                acc = acc.and(V3::Unknown);
                            }
                        }
                    }
                }
                for (k, x) in &pm.entries {
                    if mt.entries.contains_key(k) {
                        continue;
                    }
                    let mut covered = false;
                    for (kt, vt) in &mt.pairs {
                        if self.member(k, kt, span)? {
                            covered = true;
                            acc = acc.and(self.holds(x, vt, span)?);
                        }
                    }
                    if mt.closed && !covered {
                        acc = acc.and(V3::No);
                    }
                }
                if pm.rest.is_some() && (mt.closed || !mt.pairs.is_empty()) {
                    acc = acc.and(V3::Unknown);
                }
                Ok(acc)
            }
            (AV::PMap(_), _) => {
                let s = self.static_type(a);
                self.include(&s, t, span)
            }
            (AV::Res(r, d), tt) => match tt {
                Desc::Range { lo, hi, whole } if num_kind(d) == Some(NumKind::Exact) => {
                    let g = self.range_test(*r, lo, hi, *whole);
                    Ok(self.prove(g))
                }
                Desc::Single(v) => {
                    if let (Value::Num(_), true) = (v, num_kind(d) == Some(NumKind::Exact)) {
                        let c = self.const_term(v.clone());
                        let g = self.term(Term::Prim(Op::Eq, vec![*r, c]), self.d_bool.clone());
                        return Ok(self.prove(g));
                    }
                    let s = self.sharpen(*r, d);
                    if self.rule12(&s, t) {
                        return Ok(V3::No);
                    }
                    let c = self.const_term(v.clone());
                    let g = self.term(Term::Same(*r, c), self.d_bool.clone());
                    Ok(self.prove(g))
                }
                Desc::Tag(k, payload) => {
                    let tv = self.prove_tag(*r, TagKey::User(k.id));
                    if tv != V3::Yes || payload.is_none() {
                        return Ok(tv);
                    }
                    let s = self.sharpen(*r, d);
                    self.include(&s, t, span)
                }
                _ => {
                    let s = self.sharpen(*r, d);
                    self.include(&s, t, span)
                }
            },
            _ => Ok(V3::Unknown),
        }
    }
}
