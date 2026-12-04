//! Sets: what is in both (`:`), whether a value fits a set, and what the compiler can see
//! about two sets (one inside the other, or nothing in both).

use super::eval::{guard, structural, Ev, R};
use super::ops::same_value;
use super::val::*;
use crate::cx::{Op, TagKey, Term};
use crate::facts::V3;
use super::numset::NumSet;
use crate::value::{is_whole, range, union_of, Desc, Rat, TermId, Value};
use graph_syntax::book as ast;
use num_traits::Zero;
use proc_macro2::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

// ---------------------------------------------------------------------- number summaries

const KE: u8 = 1;
const KF64: u8 = 2;
const KF32: u8 = 4;

/// A set of numbers as one interval: which kinds, the bounds (with strictness), whether its
/// exact members are whole, and whether it may hold a float that is not a number or endless.
#[derive(Clone, Debug)]
struct NS {
    kinds: u8,
    lo: Option<(Rat, bool)>,
    hi: Option<(Rat, bool)>,
    whole: bool,
    nan: bool,
}

impl NS {
    fn all(kinds: u8, nan: bool) -> NS {
        NS {
            kinds,
            lo: None,
            hi: None,
            whole: false,
            nan,
        }
    }
    fn point(r: Rat, kinds: u8) -> NS {
        let w = is_whole(&r) && kinds == KE;
        NS {
            kinds,
            lo: Some((r.clone(), false)),
            hi: Some((r, false)),
            whole: w,
            nan: false,
        }
    }
    fn meet(&self, o: &NS) -> NS {
        let lo = match (&self.lo, &o.lo) {
            (None, x) | (x, None) => x.clone(),
            (Some(a), Some(b)) => Some(if a.0 > b.0 || (a.0 == b.0 && a.1) {
                a.clone()
            } else {
                b.clone()
            }),
        };
        let hi = match (&self.hi, &o.hi) {
            (None, x) | (x, None) => x.clone(),
            (Some(a), Some(b)) => Some(if a.0 < b.0 || (a.0 == b.0 && a.1) {
                a.clone()
            } else {
                b.clone()
            }),
        };
        NS {
            kinds: self.kinds & o.kinds,
            lo,
            hi,
            whole: self.whole || o.whole,
            nan: self.nan && o.nan,
        }
    }
    fn empty(&self) -> bool {
        if self.kinds == 0 {
            return true;
        }
        if let (Some((l, ls)), Some((h, hs))) = (&self.lo, &self.hi) {
            if l > h || (l == h && (*ls || *hs)) {
                return true;
            }
            if self.whole && self.kinds == KE {
                // no whole number between the bounds
                let lo_i = if *ls {
                    l.floor() + Rat::from_integer(1.into())
                } else {
                    l.ceil()
                };
                let hi_i = if *hs {
                    h.ceil() - Rat::from_integer(1.into())
                } else {
                    h.floor()
                };
                if lo_i > hi_i {
                    return true;
                }
            }
        }
        false
    }
    /// `self ⊆ o`
    fn within(&self, o: &NS) -> bool {
        if self.empty() {
            return true;
        }
        if self.kinds & !o.kinds != 0 {
            return false;
        }
        let lo_ok = match (&self.lo, &o.lo) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some((a, as_)), Some((b, bs))) => a > b || (a == b && (*as_ || !*bs)),
        };
        let hi_ok = match (&self.hi, &o.hi) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some((a, as_)), Some((b, bs))) => a < b || (a == b && (*as_ || !*bs)),
        };
        let whole_ok = !o.whole || self.kinds & KE == 0 || self.whole;
        let nan_ok = !self.nan || (o.nan && o.lo.is_none() && o.hi.is_none());
        lo_ok && hi_ok && whole_ok && nan_ok
    }
}

fn float_rat(v: &Value) -> Option<Rat> {
    match v {
        Value::F64(f) => crate::value::f64_to_rat(*f),
        Value::F32(f) => crate::value::f64_to_rat(*f as f64),
        _ => None,
    }
}

/// The interval of a set of numbers. With `loose`, parts that cannot be summed up are left
/// out (the summary is then a set around it, which is sound for "inside" on the left and for
/// "nothing in both").
fn ns_of(v: &V, loose: bool) -> Option<NS> {
    match v {
        V::Ty(d) => match &**d {
            Desc::Range { lo, hi, whole } => Some(NS {
                kinds: KE,
                lo: lo.clone().map(|x| (x, false)),
                hi: hi.clone().map(|x| (x, false)),
                whole: *whole,
                nan: false,
            }),
            Desc::F64 => Some(NS::all(KF64, true)),
            Desc::F32 => Some(NS::all(KF32, true)),
            _ => None,
        },
        V::Num(ns) => {
            // one interval exactly; several, or a step, only as a set around them
            let one = ns.one_interval();
            if one.is_none() && !loose {
                return None;
            }
            let end = |b: &std::ops::Bound<Rat>| match b {
                std::ops::Bound::Included(x) => Some((x.clone(), false)),
                std::ops::Bound::Excluded(x) => Some((x.clone(), true)),
                std::ops::Bound::Unbounded => None,
            };
            let lo = ns.ivs.first().and_then(|iv| end(&iv.0));
            let hi = ns.ivs.last().and_then(|iv| end(&iv.1));
            Some(NS {
                kinds: KE,
                lo,
                hi,
                whole: ns.is_whole(),
                nan: false,
            })
        }
        V::Val(Value::Num(r)) => Some(NS::point(num_rational::BigRational::clone(&r.clone()), KE)),
        V::Val(x @ Value::F64(_)) => float_rat(x).map(|r| NS::point(r, KF64)),
        V::Val(x @ Value::F32(_)) => float_rat(x).map(|r| NS::point(r, KF32)),
        V::Cmp(op, x) => {
            let r = match &**x {
                V::Val(Value::Num(r)) => r.clone(),
                V::Val(f @ (Value::F64(_) | Value::F32(_))) => std::rc::Rc::new(float_rat(f)?),
                _ => return None,
            };
            let k = KE | KF64 | KF32;
            let mut n = NS::all(k, false);
            match op {
                ast::Compare::Gt => n.lo = Some((num_rational::BigRational::clone(&r), true)),
                ast::Compare::Ge => n.lo = Some((num_rational::BigRational::clone(&r), false)),
                ast::Compare::Lt => n.hi = Some((num_rational::BigRational::clone(&r), true)),
                ast::Compare::Le => n.hi = Some((num_rational::BigRational::clone(&r), false)),
                ast::Compare::Eq => {
                    n.lo = Some((num_rational::BigRational::clone(&r.clone()), false));
                    n.hi = Some((num_rational::BigRational::clone(&r), false));
                }
                ast::Compare::Ne => return None,
            }
            Some(n)
        }
        V::Inter(ps) => {
            let mut acc: Option<NS> = None;
            for p in ps.iter() {
                match ns_of(p, loose) {
                    Some(n) => {
                        acc = Some(match acc {
                            None => n,
                            Some(a) => a.meet(&n),
                        })
                    }
                    None if loose => {}
                    None => return None,
                }
            }
            acc
        }
        V::Res(_, s) => ns_of(s, loose),
        _ => None,
    }
}

// ---------------------------------------------------------------------- kinds

const M_EXACT: u16 = 1;
const M_F64: u16 = 2;
const M_F32: u16 = 4;
const M_STR: u16 = 8;
const M_TAG: u16 = 16;
const M_STRUCT: u16 = 32;
const M_LIST: u16 = 64;
const M_NUM: u16 = M_EXACT | M_F64 | M_F32;
const M_ALL: u16 = 0xffff;

fn value_mask(v: &Value) -> u16 {
    match v {
        Value::Num(_) => M_EXACT,
        Value::F64(_) => M_F64,
        Value::F32(_) => M_F32,
        Value::Str(_) => M_STR,
        Value::Tag(..) => M_TAG,
        _ => M_ALL,
    }
}

/// Which kinds of value a set may hold.
fn kmask(v: &V) -> u16 {
    match v {
        V::Never => 0,
        V::Any | V::Lazy(_) => M_ALL,
        V::Val(x) => value_mask(x),
        V::Num(_) => M_EXACT,
        V::Sect(_) | V::Held(_) => M_ALL,
        V::Ty(d) => match &**d {
            Desc::Range { .. } => M_EXACT,
            Desc::F64 => M_F64,
            Desc::F32 => M_F32,
            Desc::Str => M_STR,
            Desc::Tags => M_TAG,
            _ => M_ALL,
        },
        V::Cmp(op, x) => {
            let m = kmask(x);
            if *op == ast::Compare::Ne {
                M_ALL
            } else if m & M_NUM != 0 {
                M_NUM
            } else {
                m
            }
        }
        V::Res(_, s) => kmask(s),
        // a struct that stands for a set (writes `has`) holds what its `has` lets in, too
        V::Struct(_) if super::setkinds::stands_for_a_set(v) => M_ALL,
        V::Struct(_) | V::Fields(_) => M_STRUCT,
        // a struct pattern that names only `first`, `rest` and `len` may be a list (a list is
        // a struct, section 4)
        V::Rec(fs) => {
            if fs
                .iter()
                .all(|(f, _)| matches!(f.as_str(), "first" | "rest" | "len"))
            {
                M_STRUCT | M_LIST
            } else {
                M_STRUCT
            }
        }
        // a list is a struct (section 4): it may be in a set of structs (`List`'s own
        // alternatives); whether it is, is decided with its fields (`disjoint`)
        V::List(_) | V::Gen(..) | V::ListSet(_) | V::Seq(_) => M_LIST | M_STRUCT,
        V::Regex(_) => M_STR,
        V::Listed(l) => kmask(&l.members),
        V::Map(_) => M_STRUCT,
        V::Union(xs) => xs.iter().fold(0, |a, x| a | kmask(x)),
        V::Inter(xs) => xs.iter().fold(M_ALL, |a, x| a & kmask(x)),
        V::Choice(_, a, b) => kmask(a) | kmask(b),
        V::Guarded(_, x) => kmask(x),
    }
}

impl Ev {
    // ------------------------------------------------------------------ Fit helpers

    pub fn fit_term(&mut self, f: Fit) -> Option<TermId> {
        match f {
            Fit::Yes => Some(self.cx.const_bool(true)),
            Fit::No => Some(self.cx.const_bool(false)),
            Fit::Test(t) => Some(t),
            Fit::Partly => None,
        }
    }
    fn from_term(&mut self, t: TermId) -> Fit {
        match self.cx.term_const_bool(t) {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None => match self.cx.prove(t) {
                V3::Yes => Fit::Yes,
                V3::No => Fit::No,
                V3::Unknown => Fit::Test(t),
            },
        }
    }
    pub fn fit_and(&mut self, a: Fit, b: Fit) -> Fit {
        match (a, b) {
            (Fit::No, _) | (_, Fit::No) => Fit::No,
            (Fit::Yes, x) | (x, Fit::Yes) => x,
            (Fit::Partly, _) | (_, Fit::Partly) => Fit::Partly,
            (Fit::Test(x), Fit::Test(y)) => {
                let t = self.cx.and_term(x, y);
                self.from_term(t)
            }
        }
    }
    pub fn fit_or(&mut self, a: Fit, b: Fit) -> Fit {
        match (a, b) {
            (Fit::Yes, _) | (_, Fit::Yes) => Fit::Yes,
            (Fit::No, x) | (x, Fit::No) => x,
            (Fit::Partly, _) | (_, Fit::Partly) => Fit::Partly,
            (Fit::Test(x), Fit::Test(y)) => {
                let t = self.cx.or_term(x, y);
                self.from_term(t)
            }
        }
    }
    pub fn fit_select(&mut self, c: TermId, a: Fit, b: Fit) -> Fit {
        if a == b {
            return a;
        }
        match (self.fit_term(a), self.fit_term(b)) {
            (Some(x), Some(y)) => {
                let d = self.cx.d_bool.clone();
                let t = self.cx.select(c, x, y, d);
                self.from_term(t)
            }
            _ => Fit::Partly,
        }
    }

    // ------------------------------------------------------------------ descriptors

    /// The descriptor of the residual layer for a set (what a term of it is recorded as).
    pub fn to_desc(&mut self, v: &V) -> Rc<Desc> {
        // a template that is a text is the texts it is (`templates.rs`)
        if let Some(t) = self.template_text_quiet(v) {
            return self.to_desc(&t);
        }
        match v {
            V::Never => Rc::new(Desc::Never),
            V::Val(Value::Num(r)) => range(Some(num_rational::BigRational::clone(&r.clone())), Some(num_rational::BigRational::clone(&r.clone())), is_whole(r)),
            V::Val(x) => crate::value::single(x.clone()),
            V::Ty(d) => d.clone(),
            V::Num(ns) => {
                let (lo, hi, whole) = ns.hull();
                range(lo, hi, whole)
            }
            V::Res(_, s) => self.to_desc(&s.clone()),
            V::Union(xs) => {
                let ds = xs.iter().map(|x| self.to_desc(x)).collect();
                union_of(ds)
            }
            V::Choice(_, a, b) => {
                let x = self.to_desc(a);
                let y = self.to_desc(b);
                union_of(vec![x, y])
            }
            V::Guarded(_, x) => self.to_desc(x),
            V::Regex(_) => Rc::new(Desc::Str),
            V::Listed(l) => {
                let m = l.members.clone();
                self.to_desc(&m)
            }
            V::Map(m) => {
                let m = m.clone();
                self.cx.term_desc[m.term as usize].clone()
            }
            // a struct that is only a rule: its names arrive, a map (section 7, "Rules")
            V::Struct(sv) if super::rules::rule_only(sv).is_some() => {
                let sv = sv.clone();
                match self.rule_map_sets(&sv) {
                    Ok(Some((k, x))) => self.map_desc_of(&k, &x),
                    _ => crate::types::any(),
                }
            }
            // a list of a fixed length: a tuple
            V::List(l) if l.tail.is_none() && !l.items.is_empty() && !v.is_value() => {
                let l = l.clone();
                let ds = l.items.iter().map(|x| self.to_desc(x)).collect();
                Rc::new(Desc::VecT(ds, None))
            }
            // a list that ends, of members of one set: a Rust `Vec` (section 12)
            V::ListSet(ls) => {
                let ls = ls.clone();
                let m = self.to_desc(&ls.member);
                Rc::new(Desc::VecT(vec![], Some(m)))
            }
            // a list made of parts: as it is kept (`listsets::Layout`)
            V::Seq(sq) => match super::listsets::seq_layout(sq) {
                Some(l) => self.layout_desc(&l),
                None => match super::listsets::parts_of(v) {
                    Some(ps) => self.parts_desc(&ps),
                    None => crate::types::any(),
                },
            },
            V::Inter(ps) => {
                let mut acc: Option<Rc<Desc>> = None;
                for p in ps.iter() {
                    let d = self.to_desc(p);
                    if matches!(*d, Desc::Any) {
                        continue;
                    }
                    acc = Some(match acc {
                        None => d,
                        Some(a) => match (&*a, &*d) {
                            (
                                Desc::Range {
                                    lo: l1,
                                    hi: h1,
                                    whole: w1,
                                },
                                Desc::Range {
                                    lo: l2,
                                    hi: h2,
                                    whole: w2,
                                },
                            ) => {
                                let lo = match (l1, l2) {
                                    (Some(a), Some(b)) => Some(a.max(b).clone()),
                                    (a, b) => a.clone().or(b.clone()),
                                };
                                let hi = match (l1.is_some() as u8, h1, h2) {
                                    (_, Some(a), Some(b)) => Some(a.min(b).clone()),
                                    (_, a, b) => a.clone().or(b.clone()),
                                };
                                range(lo, hi, *w1 || *w2)
                            }
                            _ => a,
                        },
                    });
                }
                acc.unwrap_or_else(crate::types::any)
            }
            V::Cmp(op, x) => match (op, &**x) {
                (ast::Compare::Gt | ast::Compare::Ge, V::Val(Value::Num(r))) => {
                    range(Some(num_rational::BigRational::clone(&r.clone())), None, false)
                }
                (ast::Compare::Lt | ast::Compare::Le, V::Val(Value::Num(r))) => {
                    range(None, Some(num_rational::BigRational::clone(&r.clone())), false)
                }
                _ => crate::types::any(),
            },
            _ => crate::types::any(),
        }
    }

    /// A term for a value (a constant for one known).
    pub fn term_of(&mut self, v: &V) -> Option<TermId> {
        // a template that is a text has its text's term (`templates.rs`)
        if let Some(t) = self.template_text_quiet(v) {
            return self.term_of(&t);
        }
        match v {
            V::Val(x) => Some(self.cx.const_term(x.clone())),
            V::Res(t, _) => Some(*t),
            V::Choice(c, a, b) => {
                let x = self.term_of(a)?;
                let y = self.term_of(b)?;
                let d = self.to_desc(v);
                Some(self.cx.select(*c, x, y, d))
            }
            V::Struct(sv) => sv.inst.get(),
            V::Map(m) => {
                let m = m.clone();
                self.map_term(&m)
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------------ meet

    /// A struct that stands for a set (writes `has`, `setkinds.rs`) met with what is not a
    /// struct: the values its `has` lets in, in the canonical form when it is a set of numbers
    /// the prelude writes (`Within`, `Congruent`); `None` for every other pair. (Out of
    /// `meet_inner`, whose frame is on the stack once for every level of work that goes deep.)
    #[inline(never)]
    fn meet_scalars_with_own_set(&mut self, a: &V, b: &V, span: Span) -> R<Option<V>> {
        use V::*;
        for (x, y) in [(a, b), (b, a)] {
            if !super::setkinds::stands_for_a_set(y) {
                continue;
            }
            match x {
                Val(_) | Union(_) | Inter(_) => {}
                _ if super::setkinds::scalar_set(x) => {
                    if let Some(ns) = self.number_form(y, span)? {
                        return self.meet(x.clone(), V::nums(ns), span).map(Some);
                    }
                    if let Res(..) = x {
                        return Ok(Some(match self.fits_has(x, y, span)? {
                            Fit::No => Never,
                            Fit::Test(c) => guard(c, x.clone()),
                            Fit::Yes | Fit::Partly => x.clone(),
                        }));
                    }
                    return Ok(Some(V::inter(vec![x.clone(), y.clone()])));
                }
                _ => {}
            }
        }
        Ok(None)
    }

    /// Two structs that say more than each other, met as sets where one stands for a set
    /// (`setkinds.rs`): a type with a set made from it (narrowed or copied: `Congruent` given
    /// a value of it) is that set, as it is; else a side that writes `both` decides for the
    /// pairs its arms know; else two sets of numbers the prelude writes are what is in both,
    /// in the canonical form. `None`: met field by field. (Out of `meet_inner`, whose frame
    /// is on the stack once for every level of work that goes deep.)
    #[inline(never)]
    fn meet_own_sets(&mut self, a: &Rc<StructV>, b: &Rc<StructV>, span: Span) -> R<Option<V>> {
        use V::*;
        let (va, vb) = (Struct(a.clone()), Struct(b.clone()));
        for (x, y, vy) in [(a, b, &vb), (b, a, &va)] {
            // (the keys made only for a side that stands for a set)
            if !super::setkinds::stands_for_a_set(&Struct(x.clone())) {
                continue;
            }
            let (kx, ky) = (x.lit_keys(), y.lit_keys());
            if !kx.is_empty()
                && kx.iter().all(|k| ky.contains(k))
                && kx.len() < ky.len()
            {
                return Ok(Some(vy.clone()));
            }
        }
        if let Some(r) = self.own_answer(&va, &vb, "both", span)? {
            return Ok(Some(r));
        }
        if let (Some(x), Some(y)) = (self.number_form(&va, span)?, self.number_form(&vb, span)?) {
            if let Some(m) = x.meet(&y) {
                return Ok(Some(V::nums(m)));
            }
        }
        Ok(None)
    }

    /// `a: b`: what is in both (section 3).
    pub fn meet(&mut self, a: V, b: V, span: Span) -> R<V> {
        // what is met most, decided at once, as the long way decides it (everything goes the
        // long way while an export is read, whose values may be read from it; so does a value
        // that is a map, which is a list's)
        if self.export_reads.is_none() {
            let map = |x: &V| matches!(x, V::Val(Value::Map(_)));
            match (&a, &b) {
                // anything met with `_` is itself: every check of the long way passes `_` by,
                // and its last arm gives the other side as it is (each field's statements
                // begin from `_`)
                (V::Any, x) if !map(x) => return Ok(b),
                (x, V::Any) if !map(x) => return Ok(a),
                (V::Val(x), V::Val(y)) if !map(&a) && !map(&b) => {
                    return Ok(if same_value(x, y) { a } else { V::Never });
                }
                // a value with a set of scalars the language comes with (`n: Nat` given 5, `t:
                // Str` given a text): the value when it is in the set, as the long way's last
                // arm asks `fits`, whose first check this is
                (V::Val(x), V::Ty(d)) | (V::Ty(d), V::Val(x))
                    if !matches!(x, Value::Map(_))
                        && matches!(&**d, Desc::Str | Desc::Rational | Desc::Range { .. } | Desc::Keyword) =>
                {
                    return Ok(if value_in_desc(x, d) { V::Val(x.clone()) } else { V::Never });
                }
                _ => {}
            }
            // a list kept as its members is in `List` by how it was made (`toks: List`), as the
            // long way finds once every check before it has passed a list by
            for (x, y) in [(&a, &b), (&b, &a)] {
                if matches!(x, V::List(l) if l.tail.is_none()) && self.is_every_list(y)? {
                    return Ok(x.clone());
                }
            }
            // the chars of a text with a set of lists of any texts (`cs: [Str; _]`): the chars,
            // as the long way's first check of a set of lists finds
            for (x, y) in [(&a, &b), (&b, &a)] {
                if let (Some(_), V::ListSet(_)) = (super::texts::as_chars(x), y) {
                    if self.chars_in_any_texts(x, y)? {
                        return Ok(x.clone());
                    }
                }
            }
        }
        self.deep(span, |ev| ev.meet_inner(a, b, span))
    }

    fn meet_inner(&mut self, a: V, b: V, span: Span) -> R<V> {
        use V::*;
        // a template (`f"…"`) is a `Str` (`templates.rs`): met with a set of texts it is the
        // template still, its text narrowed; a struct set met with one narrows by what the
        // template holds (`template`, `values`), and is no template (`Html: f"…"`)
        for (x, y) in [(&a, &b), (&b, &a)] {
            let Struct(tv) = x else { continue };
            if !super::templates::is_template(tv) || matches!(y, Any) || super::templates::text_template(y) {
                continue;
            }
            // (a name of the file that is a set, as the set it names)
            let named = match y {
                Lazy(i) => self.resolve_lazy(*i).ok().flatten(),
                _ => None,
            };
            let y_set = named.as_ref().unwrap_or(y);
            if matches!(y_set, Struct(_) | Rec(_)) {
                if super::templates::template_parts(tv).is_some_and(|p| !p.is_empty()) {
                    if let Some(parts) = self.struct_of_template_parts(tv) {
                        return self.meet(y.clone(), parts, span);
                    }
                }
                continue;
            }
            let tv = tv.clone();
            if super::templates::texts_only(y_set) || !super::templates::may_hold_structs(y_set) {
                return self.narrow_template(&tv, y.clone(), span);
            }
            let m = self.narrow_template(&tv, y.clone(), span)?;
            if !m.is_never() {
                return Ok(m);
            }
        }
        // what is met most, decided at once: a number in a range of numbers it is in (`n: Nat`
        // given 5), and the chars of a text in a set of lists of texts (`cs: [Str; _]`); what
        // is not in it goes the long way, which says why
        for (x, y) in [(&a, &b), (&b, &a)] {
            if let (Val(Value::Num(n)), Ty(d)) = (x, y) {
                if let crate::value::Desc::Range { lo, hi, whole } = &**d {
                    let inside = lo.as_ref().is_none_or(|l| &**n >= l)
                        && hi.as_ref().is_none_or(|h| &**n <= h)
                        && (!*whole || n.is_integer());
                    if inside && self.export_read_of(x).is_none() {
                        return Ok(x.clone());
                    }
                }
            }
            if let (Some(_), ListSet(_)) = (super::texts::as_chars(x), y) {
                if self.fits_list_forms(x, y, span)? == Some(Fit::Yes) {
                    return Ok(x.clone());
                }
            }
        }
        // a name of the file an exported struct reads (its copy, `own_copy`) with a set that
        // holds all of it: it, as it is, so that where it is read is still seen
        // (`U: { id: sel }` with `id: Str`)
        for (x, y) in [(&a, &b), (&b, &a)] {
            if self.export_read_of(x).is_some() && !y.is_value() && self.includes(x, y)? {
                return Ok(x.clone());
            }
        }
        // a struct that stands for a set (writes `has`, `setkinds.rs`) with what is not a
        // struct
        if let Some(r) = self.meet_scalars_with_own_set(&a, &b, span)? {
            return Ok(r);
        }
        // a set that can be listed, with something else: as a set it is its members (what
        // is left is no longer made with `in`, and is not listed)
        if let Some(r) = self.meet_listed(&a, &b, span)? {
            return Ok(r);
        }
        // a list not known when compiling, kept by the list store, is in `List`: every list
        // is (section 10). So is every list of a set of lists (`List: [Inc | Reset; _]` is
        // `[Inc | Reset; _]`, whose members keep their set), and every list written out
        // member by member, which ends (`[Str]`)
        for (x, y) in [(&a, &b), (&b, &a)] {
            let lists = match x {
                Res(_, s) => matches!(&**s, ListSet(_)),
                ListSet(_) | Seq(_) => true,
                List(l) => l.tail.is_none(),
                _ => false,
            };
            if lists && self.is_every_list(y)? {
                return Ok(x.clone());
            }
            // a list written with members and then a rest (`[_, _, .._]`, a list pattern's
            // shape) is in `List` when its rest is: the members as they are, the rest met with
            // `List` (so the set `List` narrowed by `[x, ..more]` is the lists of one member
            // or more, and their `first` is there)
            if let List(l) = x {
                if let Some(t) = &l.tail {
                    if self.is_every_list(y)? {
                        let tail = self.meet(t.clone(), y.clone(), span)?;
                        if tail.is_never() {
                            return Ok(Never);
                        }
                        return Ok(List(Rc::new(ListV { items: l.items.clone(), tail: Some(tail), known: Default::default() })));
                    }
                }
            }
        }
        if let (Map(m), Struct(sv)) | (Struct(sv), Map(m)) = (&a, &b) {
            let (m, sv) = (m.clone(), sv.clone());
            return self.meet_map_struct(&m, &sv, span);
        }
        // a float with a struct: the float seen as the struct the prelude writes (`floats.rs`)
        if let Some(r) = self.meet_float(&a, &b, span)? {
            return Ok(r);
        }
        // sets of lists the automaton answers for (`listsets.rs`)
        if !matches!(a, Never | Any | Choice(..) | Guarded(..) | Res(..))
            && !matches!(b, Never | Any | Choice(..) | Guarded(..) | Res(..))
        {
            if let Some(r) = self.meet_list_sets(&a, &b, span)? {
                return Ok(r);
            }
        }
        if !matches!(a, Never | Any | Lazy(_) | Choice(..) | Guarded(..))
            && !matches!(b, Never | Any | Lazy(_) | Choice(..) | Guarded(..))
        {
            if let Some(r) = self.meet_list_forms(&a, &b, span)? {
                return Ok(r);
            }
        }
        Ok(match (a, b) {
            (Never, _) | (_, Never) => Never,
            (Any, x) | (x, Any) => x,
            (Lazy(i), x) | (x, Lazy(i)) => match self.resolve_lazy(i)? {
                Some(v) => self.meet(v, x, span)?,
                None => V::inter(vec![Lazy(i), x]),
            },
            (Choice(c, x, y), s) | (s, Choice(c, x, y)) => {
                let a = self.meet((*x).clone(), s.clone(), span)?;
                let b = self.meet((*y).clone(), s, span)?;
                self.choice(c, a, b)
            }
            (Guarded(c, x), s) | (s, Guarded(c, x)) => {
                let y = self.meet((*x).clone(), s, span)?;
                guard(c, y)
            }
            (Val(x), Val(y)) => {
                if same_value(&x, &y) {
                    Val(x)
                } else {
                    Never
                }
            }
            (Val(x), s) | (s, Val(x)) => match self.fits(&Val(x.clone()), &s, span)? {
                Fit::Yes | Fit::Partly => Val(x),
                Fit::No => Never,
                Fit::Test(c) => guard(c, Val(x)),
            },
            (Res(t, s1), Res(u, s2)) => {
                if t == u {
                    let s = self.meet_sets((*s1).clone(), (*s2).clone(), span)?;
                    Res(t, Rc::new(s))
                } else {
                    let f = self.fits(&Res(t, s1.clone()), &Res(u, s2.clone()), span)?;
                    let s = self.meet_sets((*s1).clone(), (*s2).clone(), span)?;
                    self.narrowed_res(t, s, f)?
                }
            }
            (Res(t, s1), s) | (s, Res(t, s1)) => {
                let f = self.fits(&Res(t, s1.clone()), &s, span)?;
                let s = self.meet_sets((*s1).clone(), s, span)?;
                self.narrowed_res(t, s, f)?
            }
            (Struct(a), Struct(b)) => {
                // this side says nothing the other does not (`struct: {}` given a struct): the
                // other value itself, with what it has worked out
                let nothing_new = a.pieces.iter().all(|p| match p {
                    Piece::Lit { lit, .. } => {
                        lit.stmts.is_empty() && lit.conds.is_empty() && lit.copies.is_empty()
                    }
                    Piece::Rule(r) => b
                        .pieces
                        .iter()
                        .any(|q| matches!(q, Piece::Rule(x) if Rc::ptr_eq(x, r))),
                    _ => false,
                });
                if nothing_new && (b.inst.get().is_some() || a.inst.get().is_none()) {
                    return Ok(Struct(b));
                }
                // every piece of this side is one the other has already (`lo: SyntaxPos`
                // given a value made with `SyntaxPos: { … }`): the other says all it says, and
                // is the meet as it is, with what it has worked out (no new struct to work
                // out again)
                let said_by_b = |p: &Piece| match p {
                    // (a piece a copy took, `..x`, is not the piece as written: its names are the
                    // copy's fields; one is the other only when both are copies or neither is)
                    Piece::Lit { lit, skip, env, group, copied } => b.pieces.iter().any(|q| {
                        matches!(q, Piece::Lit { lit: l2, skip: s2, env: e2, group: g2, copied: c2 }
                            if l2.key == lit.key && Rc::ptr_eq(e2, env) && Rc::ptr_eq(g2, group) && s2 == skip && c2 == copied)
                    }),
                    Piece::Rule(r) => b.pieces.iter().any(|q| matches!(q, Piece::Rule(x) if Rc::ptr_eq(x, r))),
                    _ => false,
                };
                // (not a copy, `{ ..x, … }`: what it took from `x` is worked out again where a
                // field it changes is read, and a `:` met on it checks those fields as the copy's)
                if !a.pieces.is_empty()
                    && a.pieces.iter().all(said_by_b)
                    && !b.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }))
                    && (b.inst.get().is_some() || a.inst.get().is_none())
                {
                    return Ok(Struct(b));
                }
                // (as long as it may be: the meet's pieces are kept as they are made, `StructV::new`)
                let mut pieces = Vec::with_capacity(a.pieces.len() + b.pieces.len());
                pieces.extend(a.pieces.iter().cloned());
                // where each of `b`'s pieces is kept (`None`: said once already), for the
                // `:`s each side was made by (`StructV::refines`)
                let mut kept_at: Vec<Option<usize>> = Vec::with_capacity(b.pieces.len());
                // a piece both sides have (`show_user: UserProfile` given a value of
                // `UserProfile: { … }`) is one statement, said once: two things with the
                // same definition are the same thing (section 1)
                for p in b.pieces.iter() {
                    let dup = match p {
                        // braces with nothing in them say nothing
                        Piece::Lit { lit, .. }
                            if lit.stmts.is_empty() && lit.conds.is_empty() && lit.copies.is_empty() =>
                        {
                            true
                        }
                        Piece::Lit {
                            lit,
                            skip,
                            env,
                            group,
                            ..
                        } => a.pieces.iter().any(|q| match q {
                            Piece::Lit {
                                lit: l2,
                                skip: s2,
                                env: e2,
                                group: g2,
                                ..
                            } => {
                                l2.key == lit.key
                                    && Rc::ptr_eq(e2, env)
                                    && Rc::ptr_eq(g2, group)
                                    && s2 == skip
                            }
                            _ => false,
                        }),
                        // one rule said twice is said once
                        Piece::Rule(r) => a
                            .pieces
                            .iter()
                            .any(|q| matches!(q, Piece::Rule(x) if Rc::ptr_eq(x, r))),
                        _ => false,
                    };
                    if !dup {
                        kept_at.push(Some(pieces.len()));
                        pieces.push(p.clone());
                    } else {
                        kept_at.push(None);
                    }
                }
                // the other side says nothing this one does not (`{}`, any struct): the same
                // value, with what it has worked out
                if pieces.len() == a.pieces.len() && (a.inst.get().is_some() || b.inst.get().is_none()) {
                    return Ok(Struct(a));
                }
                // a side that stands for a set and writes `both` decides for the pairs its
                // arms know (`setkinds.rs`); two sets of numbers the prelude writes that no
                // `both` answers for are what is in both, in the canonical form; else field
                // by field
                if let Some(r) = self.meet_own_sets(&a, &b, span)? {
                    return Ok(r);
                }
                // the fields each side has worked out whose statements read no field
                // (`settled_fields`): the meet has them as that side does, given, not worked
                // out again in their scopes (a value met with its definition, `t: ParseToken`
                // given a token, is a new struct of the same pieces)
                let base = pieces.len();
                if a.inst.get().is_none() && b.inst.get().is_none() && self.refining == 0 {
                    let from_b = self.settled_fields_with(&b, &|n| a.has(n), &BTreeSet::new());
                    let taken: BTreeSet<String> = from_b.iter().map(|(n, _)| n.clone()).collect();
                    let from_a = self.settled_fields_with(&a, &|n| b.has(n) && !taken.contains(n), &taken);
                    let settle = |at: &mut Piece, names: &[(String, V)]| {
                        if let (Piece::Lit { skip, env, .. }, false) = (at, names.is_empty()) {
                            if top_level(env) {
                                return;
                            }
                            let mut s2: BTreeSet<String> = (**skip).clone();
                            s2.extend(names.iter().map(|(n, _)| n.clone()));
                            *skip = Rc::new(s2);
                        }
                    };
                    for p in pieces.iter_mut().take(a.pieces.len()) {
                        settle(p, &from_a);
                    }
                    for k in kept_at.iter().flatten() {
                        settle(&mut pieces[*k], &from_b);
                    }
                    for (name, val) in from_a.into_iter().chain(from_b) {
                        pieces.push(Piece::Given { name: graph_syntax::book::Sym::from(name), val });
                    }
                }
                let inst = a.inst.get().or(b.inst.get());
                let m = StructV::new(pieces, inst, &self.made);
                // a value narrowed is that value still, at its place, and so its things are
                // its own (book, "Identity": a copy keeps its ids): a side at a value's place
                // (`room`, `room → warmer`; not a definition's) gives the meet that place,
                // when the other is at none or the same
                let place = match (self.thing_place(&a), self.thing_place(&b)) {
                    (Some(p), None) | (None, Some(p)) => Some(p),
                    (Some(p), Some(q)) if p.key == q.key => Some(p),
                    _ => None,
                };
                if place.is_some() && m.place.borrow().is_none() {
                    *m.place.borrow_mut() = place;
                }
                // each side keeps the `:`s it was made by, at its pieces' new places
                let mut refines = a.refines.borrow().clone();
                // (the given fields put after the pieces are in no `:`)
                let n = base;
                let at = |i: usize| kept_at[i..].iter().flatten().next().copied().unwrap_or(n);
                for r in b.refines.borrow().iter() {
                    let (start, mid, end) = (at(r.start), at(r.mid), at(r.end.min(kept_at.len())));
                    if start < mid && mid < end {
                        refines.push(super::val::Refine { start, mid, end, ..r.clone() });
                    }
                }
                *m.refines.borrow_mut() = refines;
                Struct(m)
            }
            (List(a), List(b)) => self.meet_lists(&a, &b, span)?,
            (a, b) => self.meet_sets(a, b, span)?,
        })
    }

    fn narrowed_res(&mut self, t: TermId, s: V, f: Fit) -> R<V> {
        if s.is_never() {
            return Ok(V::Never);
        }
        Ok(match f {
            Fit::No => V::Never,
            Fit::Yes | Fit::Partly => self.res_in(t, s)?,
            Fit::Test(c) => {
                let v = self.res_in(t, s)?;
                guard(c, v)
            }
        })
    }

    /// A value not known, now known to be in `s`.
    pub fn res_in(&mut self, t: TermId, s: V) -> R<V> {
        // a set that has members only where a test holds: the value is in the set there, and
        // has none elsewhere (the guard is the value's, not part of its set)
        if let V::Guarded(c, x) = &s {
            let (c, x) = (*c, (**x).clone());
            let r = self.res_in(t, x)?;
            return Ok(super::eval::guard(c, r));
        }
        if let V::Listed(l) = &s {
            let m = l.members.clone();
            return self.res_in(t, m);
        }
        // a list in `List` is kept by the list store (section 10, "Stores")
        if let Some(ls) = self.every_list(&s)? {
            return self.res_in(t, ls);
        }
        if structural(&s) || matches!(&s, V::Union(xs) if xs.iter().any(structural)) {
            return self.view(t, s);
        }
        let old = self.cx.term_desc[t as usize].clone();
        let d = self.to_desc(&s);
        let t2 = if old == d {
            t
        } else {
            self.cx.term(Term::Cast(t), d)
        };
        Ok(V::Res(t2, Rc::new(s)))
    }

    fn meet_lists(&mut self, a: &ListV, b: &ListV, span: Span) -> R<V> {
        let n = a.items.len().min(b.items.len());
        let mut items = Vec::new();
        for i in 0..n {
            items.push(self.meet(a.items[i].clone(), b.items[i].clone(), span)?);
        }
        let ra = V::List(Rc::new(ListV {
            items: a.items[n..].to_vec(),
            tail: a.tail.clone(), known: Default::default(),
        }));
        let rb = V::List(Rc::new(ListV {
            items: b.items[n..].to_vec(),
            tail: b.tail.clone(), known: Default::default(),
        }));
        // The rests are narrowed as the members are. Where they have nothing in common (a
        // list that ends where the other goes on), the `rest` is empty, and so is the list:
        // a struct with an empty field is empty (OPEN_QUESTIONS 2), and the program does not
        // build at that place (section 3)
        let empty = || {
            V::List(Rc::new(ListV {
                items: vec![],
                tail: None, known: Default::default(),
            }))
        };
        let tail = match (
            a.items.len() == n && a.tail.is_none(),
            b.items.len() == n && b.tail.is_none(),
        ) {
            (true, true) => None,
            (true, false) if b.items.len() > n => return Ok(V::Never),
            (false, true) if a.items.len() > n => return Ok(V::Never),
            (true, false) | (false, true) => {
                let t = a.tail.clone().or_else(|| b.tail.clone()).unwrap();
                if self.meet(t, empty(), span)?.is_never() {
                    return Ok(V::Never);
                }
                None
            }
            (false, false) => {
                let ta = if a.items.len() > n {
                    ra
                } else {
                    a.tail.clone().unwrap()
                };
                let tb = if b.items.len() > n {
                    rb
                } else {
                    b.tail.clone().unwrap()
                };
                let t = self.meet(ta, tb, span)?;
                if t.is_never() {
                    return Ok(V::Never);
                }
                Some(t)
            }
        };
        Ok(self.make_list(items, tail))
    }

    /// `b` with the alternatives `xs` when none is left: nothing. When exactly one of them
    /// leaves `b` with its shape and empty only at a part (a member of a list, a field of a
    /// struct), that one, which is as empty, so that the program is refused at that part
    /// (section 3: "where one is empty, the program does not build, at that place"), as it is
    /// when `b` is narrowed by that alternative alone.
    fn empty_at_a_part(&mut self, xs: &[V], b: &V, span: Span) -> R<V> {
        let mut found = None;
        for x in xs.iter() {
            let saved = self.lenient;
            self.lenient += 1;
            let m = self.meet(x.clone(), b.clone(), span);
            self.lenient = saved;
            let Ok(m) = m else { continue };
            if m.is_never() {
                continue;
            }
            if found.is_some() {
                return Ok(V::Never);
            }
            if !(self.has_empty_member(&m) || self.known_empty(&m)) {
                return Ok(V::Never);
            }
            found = Some(m);
        }
        Ok(found.unwrap_or(V::Never))
    }

    /// `:` of two sets with no one value.
    pub fn meet_sets(&mut self, a: V, b: V, span: Span) -> R<V> {
        use V::*;
        if let Some(r) = self.meet_listed(&a, &b, span)? {
            return Ok(r);
        }
        match (&a, &b) {
            (Never, _) | (_, Never) => return Ok(Never),
            (Any, _) => return Ok(b),
            (_, Any) => return Ok(a),
            (Union(xs), _) => {
                // a struct made from one of the alternatives, each of which has an `id` of its
                // own (so no other alternative holds it), met with the union, is itself (a
                // type met with a set made from it is that set): met with each alternative in
                // turn, a value of a set that mentions itself (`SyntaxField`'s `base:
                // SyntaxExpr`) would be met again with every alternative at each level of it,
                // as many times as there are paths through the alternatives
                if let Struct(bv) = &b {
                    if bv.has("id") {
                        let bk = bv.lit_keys();
                        for x in xs.iter() {
                            let xv = match x {
                                Struct(s) => Some(s.clone()),
                                Lazy(i) => match self.resolve_lazy(*i)? {
                                    Some(Struct(s)) => Some(s),
                                    _ => None,
                                },
                                _ => None,
                            };
                            if let Some(xv) = xv {
                                let xk = xv.lit_keys();
                                if xv.has("id") && !xk.is_empty() && xk.iter().all(|k| bk.contains(k)) {
                                    return Ok(b);
                                }
                            }
                        }
                    }
                }
                // "a choice that can never be two things at once" (section 6): an alternative
                // the compiler sees has nothing in common with the other side is left out
                let mut out = Vec::new();
                for x in xs.iter() {
                    if self.disjoint(x, &b)? {
                        continue;
                    }
                    let m = self.meet(x.clone(), b.clone(), span)?;
                    // an alternative that is a struct with an empty field is empty (section
                    // 3): `(A | B): A` is `A` (`strict.rs`)
                    if self.known_empty(&m) {
                        continue;
                    }
                    out.push(m);
                }
                if out.is_empty() {
                    return self.empty_at_a_part(xs, &b, span);
                }
                return Ok(V::union(out));
            }
            (_, Union(_)) => return self.meet_sets(b, a, span),
            _ => {}
        }
        // sets kept apart, one a struct that stands for a set (`setkinds.rs`), with a struct:
        // the two structs met, and what that gives met with the others (`Int: Within: { lo:
        // 0, hi: 9 }`)
        for (x, y) in [(&a, &b), (&b, &a)] {
            if let (Inter(ps), Struct(_)) = (x, y) {
                if let Some(i) = ps.iter().position(super::setkinds::stands_for_a_set) {
                    let mut acc = self.meet(ps[i].clone(), y.clone(), span)?;
                    for (j, p) in ps.iter().enumerate() {
                        if j != i {
                            acc = self.meet(p.clone(), acc, span)?;
                        }
                    }
                    return Ok(acc);
                }
            }
        }
        // two sets of exact numbers: the canonical form of what is in both (`numset.rs`)
        if let Some((x, y)) = exact_pair(&a, &b) {
            if let Some(m) = x.meet(&y) {
                return Ok(V::nums(m));
            }
        }
        // texts and a bound on `.len`: the texts' automaton for those lengths
        for (x, y) in [(&a, &b), (&b, &a)] {
            if let Sect(s) = y {
                if let (Some(lens), M_STR) = (s.text_len, kmask(x)) {
                    let r = self.len_regex(lens, span)?;
                    return self.meet(x.clone(), r, span);
                }
            }
        }
        if self.disjoint(&a, &b)? {
            return Ok(Never);
        }
        if self.includes(&a, &b)? {
            return Ok(a);
        }
        if self.includes(&b, &a)? {
            return Ok(b);
        }
        if let (Some(x), Some(y)) = (range_of(&a), range_of(&b)) {
            // two intervals of exact numbers
            let n = x.meet(&y);
            if n.lo.as_ref().is_none_or(|l| !l.1) && n.hi.as_ref().is_none_or(|h| !h.1) || n.whole {
                return Ok(ns_to_range(&n));
            }
        }
        let range_side = if range_of(&a).is_some() && matches!(b, Cmp(..)) {
            Some((&a, &b))
        } else if range_of(&b).is_some() && matches!(a, Cmp(..)) {
            Some((&b, &a))
        } else {
            None
        };
        if let Some((r, c)) = range_side {
            if let (Some(x), Some(mut y)) = (range_of(r), ns_of(c, false)) {
                y.kinds = KE;
                let n = x.meet(&y);
                if n.whole
                    || (n.lo.as_ref().is_none_or(|l| !l.1) && n.hi.as_ref().is_none_or(|h| !h.1))
                {
                    return Ok(ns_to_range(&n));
                }
            }
        }
        for (x, y) in [(&a, &b), (&b, &a)] {
            if let List(shape) = y {
                if let Some(r) = self.meet_listset_shape(x, shape, span)? {
                    return Ok(r);
                }
            }
        }
        // two sets of lists of any length, `[A; _]` and `[B; _]`: the lists both hold are
        // those whose every member is in both, `[A: B; _]` (`:` works position by position),
        // and `[]` alone when no member is
        if let (ListSet(x), ListSet(y)) = (&a, &b) {
            if self.is_every_list(&x.source)? && self.is_every_list(&y.source)? {
                let member = self.meet(x.member.clone(), y.member.clone(), span)?;
                if member.is_never() {
                    return Ok(super::lists::empty_list());
                }
                return self.lists_of(member);
            }
        }
        match (a, b) {
            (Struct(x), Struct(y)) => self.meet(Struct(x), Struct(y), span),
            (List(x), List(y)) => self.meet_lists(&x, &y, span),
            (Rec(x), Rec(y)) => {
                let mut fs: Vec<(String, V)> = (*x).clone();
                for (f, s) in y.iter() {
                    if let Some(i) = fs.iter().position(|(g, _)| g == f) {
                        let m = self.meet(fs[i].1.clone(), s.clone(), span)?;
                        fs[i].1 = m;
                    } else {
                        fs.push((f.clone(), s.clone()));
                    }
                }
                Ok(Rec(Rc::new(fs)))
            }
            (a, b) => Ok(V::inter(vec![a, b])),
        }
    }

    // ------------------------------------------------------------------ fits

    /// Whether the value `v` is known to be in the set `s`.
    pub fn fits(&mut self, v: &V, s: &V, span: Span) -> R<Fit> {
        // (what is asked most, decided at once, as the long way decides it: a value in
        // anything, in a set of scalars the language comes with, or the same value)
        if self.export_reads.is_none() {
            match (v, s) {
                (V::Val(x), V::Any) if !matches!(x, Value::Map(_)) => return Ok(Fit::Yes),
                // anything is in `_`: the long way's first look at the set (`fits_of`) says so of
                // every value, a list that can be listed by its members (each in `_`) too
                (_, V::Any) => return Ok(Fit::Yes),
                // a known text in a regex: the long way's last arm asks the regex (`fits_regex`)
                // once no check before it has taken a text
                (V::Val(Value::Str(_)), V::Regex(r)) => {
                    let r = r.clone();
                    return self.fits_regex(v, &r, span);
                }
                (V::Val(x), V::Val(y)) if !matches!(x, Value::Map(_)) && !matches!(y, Value::Map(_)) => {
                    return Ok(if same_value(x, y) { Fit::Yes } else { Fit::No });
                }
                (V::Val(x), V::Ty(d))
                    if !matches!(x, Value::Map(_))
                        && matches!(&**d, Desc::Str | Desc::Rational | Desc::Range { .. } | Desc::Keyword) =>
                {
                    return Ok(if value_in_desc(x, d) { Fit::Yes } else { Fit::No });
                }
                // the texts that begin with a text (`f"{p}{Str}"`, a set of many) asked whether
                // they are one text (each member of a set that can be listed, `in
                // operators.symbols`): never all of them, some exactly when that text begins
                // with `p`, as the long way's last arm finds by inclusion and disjointness
                (V::Regex(r), V::Val(Value::Str(t))) => {
                    if let Some(p) = r.begins.get() {
                        return Ok(if t.starts_with(&**p) { Fit::Partly } else { Fit::No });
                    }
                }
                _ => {}
            }
        }
        // a list is checked a step at a time, one step deeper for each member
        self.deep(span, |ev| ev.fits_inner(v, s, span))
    }

    /// `fits` of a side of a choice: while a choice is narrowed by `s` (`choice_fits`), each
    /// side is asked once.
    pub(crate) fn fits_side(&mut self, x: &Rc<V>, s: &V, span: Span) -> R<Fit> {
        let at = match &self.choice_fits {
            Some((set, kept)) if *set == s as *const V as usize => {
                let at = Rc::as_ptr(x) as usize;
                if let Some((_, f)) = kept.get(&at) {
                    return Ok(*f);
                }
                Some(at)
            }
            _ => None,
        };
        let f = self.fits(x, s, span)?;
        if let (Some(at), Some((_, kept))) = (at, &mut self.choice_fits) {
            kept.insert(at, (x.clone(), f));
        }
        Ok(f)
    }

    fn fits_inner(&mut self, v: &V, s: &V, span: Span) -> R<Fit> {
        // a template is a `Str` (`templates.rs`): in a set of texts by its finished text, and
        // in a set of structs by what it holds
        if super::templates::text_template(v) && !matches!(s, V::Any | V::Struct(_) | V::Rec(_)) {
            let t = self.template_text(v, span)?.unwrap_or(V::Never);
            let as_text = self.fits(&t, s, span)?;
            if as_text == Fit::Yes {
                return Ok(as_text);
            }
            // (a name of the file that is a set, as the set it names)
            let named = match s {
                V::Lazy(i) => self.resolve_lazy(*i).ok().flatten(),
                _ => None,
            };
            if !super::templates::may_hold_structs(named.as_ref().unwrap_or(s)) {
                return Ok(as_text);
            }
            let as_struct = self.fits_of(v, s, span)?;
            return Ok(self.fit_or(as_text, as_struct));
        }
        self.fits_of(v, s, span)
    }

    fn fits_of(&mut self, v: &V, s: &V, span: Span) -> R<Fit> {
        use V::*;
        // a value asked whether it is in a struct set is read at each field the set says
        // something about (`unused.rs`)
        if let Struct(_) = s {
            self.note_read_all(s);
        }
        // a set that can be listed is, as a set, its members
        if let Listed(l) = s {
            let l = l.clone();
            return self.fits_listed_res(v, &l, span);
        }
        if let Listed(l) = v {
            let m = l.members.clone();
            return self.fits(&m, s, span);
        }
        // `== S`, a set held as one value: what is in it is that set held so, and a struct
        // held so is the struct (`== origin` is the values equal to `origin`)
        if let Held(h) = s {
            return match (v, &**h) {
                (Held(x), _) => Ok(if super::twins::held_key(x).is_some() && super::twins::held_key(x) == super::twins::held_key(h) {
                    Fit::Yes
                } else {
                    Fit::No
                }),
                (_, Struct(_)) => self.fits_compare(v, ast::Compare::Eq, h, span),
                _ => Ok(Fit::No),
            };
        }
        match s {
            Any => return Ok(Fit::Yes),
            Never => return Ok(if v.is_never() { Fit::Yes } else { Fit::No }),
            Lazy(i) => {
                // the same question asked again of a set that mentions itself, about the
                // same value: nothing smaller was looked at, so nothing was built that the
                // value could be (section 8: only what is built in finitely many steps), and
                // it does not hold there. `X: Int32 | X` is `Int32`.
                let key = question_key(v).map(|k| (0u8, *i, k));
                if let Some(k) = &key {
                    if self.asking_names.contains(k) {
                        return Ok(Fit::No);
                    }
                    self.asking_names.push(k.clone());
                }
                let r = match self.resolve_lazy(*i) {
                    Ok(Some(x)) => self.fits(v, &x, span),
                    Ok(None) => Ok(Fit::Yes),
                    Err(e) => Err(e),
                };
                if key.is_some() {
                    self.asking_names.pop();
                }
                return r;
            }
            // every list that ends is in `List`: a list written out member by member, also
            // one whose rest is chosen as the program runs, without looking at its members
            Union(_) | Struct(_) if ends_written(v) && self.is_every_list(s)? => return Ok(Fit::Yes),
            Union(xs) => {
                // a value chosen as the program runs: each of the two is in the union or not
                // (where each lies in a different part, no one part holds the choice)
                if let Choice(c, a, b) = v {
                    let fa = self.fits_side(a, s, span)?;
                    let fb = self.fits_side(b, s, span)?;
                    return Ok(self.fit_select(*c, fa, fb));
                }
                // a value that may have none (`match x { n: Number => n == 1, _ => never }`)
                // is in the union where it has one: what it is there is asked, whole (a
                // `Bool` given while running is in `true | false`, though in neither alone)
                if let Guarded(_, x) = v {
                    return self.fits(x, s, span);
                }
                // a value not known (a part of one being tested as the program runs, a
                // field of a field), tested against a union of struct sets inside the test of
                // that same union: taken as holding there, as a struct set is (`test_res`).
                // Without this, a field of each alternative (`SyntaxOp`'s `left: SyntaxExpr`)
                // starts the test of every other alternative again, along every path of
                // alternatives that do not repeat: as many tests as orders of the
                // alternatives.
                let key = (2usize, vec![Rc::as_ptr(xs) as usize]);
                let nested = matches!(v, Res(..)) && xs.iter().any(structural);
                if nested && self.assuming.contains(&key) {
                    return Ok(Fit::Yes);
                }
                if nested {
                    self.assuming.push(key);
                }
                let mut acc = Fit::No;
                let mut failed = None;
                for x in xs.iter() {
                    let f = match self.fits(v, x, span) {
                        Ok(f) => f,
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    };
                    acc = self.fit_or(acc, f);
                    if acc == Fit::Yes {
                        break;
                    }
                }
                if nested {
                    self.assuming.pop();
                }
                if let Some(e) = failed {
                    return Err(e);
                }
                // a set as wide as the union may lie in it without lying in any one part, and
                // so may a value not known, whose set does
                if acc != Fit::Yes && !v.is_value() && self.includes(v, s)? {
                    return Ok(Fit::Yes);
                }
                if let (true, Res(_, vs)) = (acc != Fit::Yes, v) {
                    if self.includes(vs, s)? {
                        return Ok(Fit::Yes);
                    }
                }
                return Ok(acc);
            }
            Inter(ps) => {
                let mut acc = Fit::Yes;
                for p in ps.iter() {
                    let f = self.fits(v, p, span)?;
                    acc = self.fit_and(acc, f);
                    if acc == Fit::No {
                        break;
                    }
                }
                return Ok(acc);
            }
            Choice(..) | Guarded(..) | Res(..) if !v.is_value() => {
                // a set compared with a value not known
                return Ok(Fit::Partly);
            }
            _ => {}
        }
        match v {
            Never => return Ok(Fit::Yes),
            Choice(c, a, b) => {
                let fa = self.fits_side(a, s, span)?;
                let fb = self.fits_side(b, s, span)?;
                return Ok(self.fit_select(*c, fa, fb));
            }
            Guarded(_, x) => return self.fits(x, s, span),
            Lazy(i) => {
                return match self.resolve_lazy(*i)? {
                    Some(x) => self.fits(&x, s, span),
                    None => Ok(Fit::Partly),
                }
            }
            Union(xs) => {
                let mut all_yes = true;
                let mut all_no = true;
                for x in xs.iter() {
                    match self.fits(x, s, span)? {
                        Fit::Yes => all_no = false,
                        Fit::No => all_yes = false,
                        _ => {
                            all_yes = false;
                            all_no = false;
                        }
                    }
                }
                return Ok(if all_yes {
                    Fit::Yes
                } else if all_no {
                    Fit::No
                } else {
                    Fit::Partly
                });
            }
            _ => {}
        }
        // a struct that stands for a set (`setkinds.rs`): a value that is not a struct is in
        // it by its `has`; a struct as any struct is in a struct, and where it is not, by its
        // `has` (a `Union` written by hand holds its alternatives' values)
        if super::setkinds::stands_for_a_set(s) {
            match v {
                Val(_) => return self.fits_has(v, s, span),
                Res(_, vs) if super::setkinds::scalar_set(vs) => return self.fits_has(v, s, span),
                Struct(a) => {
                    let V::Struct(b) = s else { unreachable!() };
                    let f = self.fits_struct(a, b, span)?;
                    // (a struct that stands for a set is a set, not a value its `has` asks
                    // about)
                    if f != Fit::No || super::setkinds::stands_for_a_set(v) {
                        return Ok(f);
                    }
                    return self.fits_has(v, s, span);
                }
                _ => {}
            }
        }
        if let Some(f) = self.fits_list_forms(v, s, span)? {
            return Ok(f);
        }
        if let Regex(r) = s {
            let r = r.clone();
            return self.fits_regex(v, &r, span);
        }
        if let Sect(sec) = s {
            if !matches!(v, Res(..)) {
                let sec = sec.clone();
                return self.fits_section(v, &sec, span);
            }
        }
        if let Map(m) = v {
            let m = m.clone();
            if let Some(f) = self.fits_map(&m, s, span)? {
                return Ok(f);
            }
        }
        // a known float in a struct set: its struct is (`floats.rs`)
        if let Some(f) = self.fits_float(v, s, span)? {
            return Ok(f);
        }
        match (v, s) {
            (Val(x), Val(y)) => Ok(if same_value(x, y) { Fit::Yes } else { Fit::No }),
            (Val(x), Num(ns)) => Ok(match x {
                Value::Num(r) if ns.contains(r) => Fit::Yes,
                _ => Fit::No,
            }),
            (Val(x), Ty(d)) => Ok(if value_in_desc(x, d) {
                Fit::Yes
            } else {
                Fit::No
            }),
            // `< 0`, `== a`: read from the same fields as the comparison (opfields.rs)
            (Val(_) | Res(..) | Struct(_) | List(_), Cmp(op, y)) => {
                self.fits_compare(v, *op, y, span)
            }
            (Res(t, vs), _) => {
                if self.includes(vs, s)? {
                    return Ok(Fit::Yes);
                }
                if self.disjoint(vs, s)? {
                    return Ok(Fit::No);
                }
                self.test_res(*t, vs, s, span)
            }
            (Val(_), Res(u, _)) => {
                let x = self.term_of(v).unwrap();
                let b = self.cx.d_bool.clone();
                let t = self.cx.term(Term::Prim(Op::Eq, vec![x, *u]), b);
                Ok(self.from_term(t))
            }
            (Val(_), Choice(..) | Guarded(..)) => {
                let r = self.compare(ast::Compare::Eq, v.clone(), s.clone(), span)?;
                Ok(match self.term_of(&r) {
                    Some(t) => self.from_term(t),
                    None => Fit::No,
                })
            }
            (Val(_), _) => Ok(Fit::No),
            (Struct(a), Struct(b)) => self.fits_struct(a, b, span),
            (Struct(a), Rec(fs)) => {
                let mut acc = Fit::Yes;
                for (f, fs_) in fs.iter() {
                    if !a.has(f) {
                        return Ok(Fit::No);
                    }
                    // (a field the pattern asks nothing of, `right: r`, is not read: every
                    // value is in `_`)
                    if matches!(fs_, Any) {
                        continue;
                    }
                    let x = self.field(a, f, span)?;
                    let r = self.fits(&x, fs_, span)?;
                    acc = self.fit_and(acc, r);
                }
                Ok(acc)
            }
            (List(a), List(b)) => self.fits_list(a, b, span),
            (List(a), Rec(fs)) => {
                let mut acc = Fit::Yes;
                for (f, fs_) in fs.iter() {
                    let x = match self.get_field(List(a.clone()), f, span) {
                        Ok(x) => x,
                        Err(e) if e.code == "E-NO-FIELD" => return Ok(Fit::No),
                        Err(e) => return Err(e),
                    };
                    let r = self.fits(&x, fs_, span)?;
                    acc = self.fit_and(acc, r);
                }
                Ok(acc)
            }
            (List(_), Struct(_)) => super::eval::unsupported(
                span,
                "whether a list is in a struct set written with braces (OPEN_QUESTIONS 6)",
            ),
            (Struct(_) | List(_), Ty(_) | Num(_)) => Ok(Fit::No),
            (Struct(_), List(_)) => Ok(Fit::No),
            (Struct(_) | List(_), Res(..) | Choice(..) | Guarded(..)) => {
                super::eval::unsupported(span, "comparing a struct with a set of many values")
            }
            // the subject is a set of many values
            (a, b) => {
                if self.includes(a, b)? {
                    Ok(Fit::Yes)
                } else if self.disjoint(a, b)? {
                    Ok(Fit::No)
                } else {
                    Ok(Fit::Partly)
                }
            }
        }
    }

    /// A value not known tested against a set, as the program runs.
    fn test_res(&mut self, t: TermId, vs: &V, s: &V, span: Span) -> R<Fit> {
        use V::*;
        let b = self.cx.d_bool.clone();
        let exact_only = kmask(vs) == M_EXACT;
        let term = match s {
            Val(x) => {
                let c = self.cx.const_term(x.clone());
                self.cx.term(Term::Prim(Op::Eq, vec![t, c]), b)
            }
            Ty(d) => match &**d {
                Desc::Range { lo, hi, whole } => {
                    let w = *whole && !self.cx.whole(t, true);
                    let r = self.cx.range_test(t, lo, hi, w);
                    if exact_only {
                        r
                    } else {
                        let k = self.cx.term(Term::TagIs(t, TagKey::Rational), b);
                        self.cx.and_term(k, r)
                    }
                }
                Desc::F64 => self.cx.term(Term::TagIs(t, TagKey::F64), b),
                Desc::F32 => self.cx.term(Term::TagIs(t, TagKey::F32), b),
                Desc::Str => self.cx.term(Term::TagIs(t, TagKey::Str), b),
                // one of the tags the value may be, that `id` made
                Desc::Tags => {
                    let vd = self.to_desc(vs);
                    let Some(keys) = crate::types::tag_set(&vd) else {
                        return super::eval::unsupported(span, "this test as the program runs");
                    };
                    let mut acc = self.cx.const_bool(false);
                    for k in keys {
                        if let TagKey::User(id) = k {
                            if !self.cx.tags[id].is_bool() {
                                let is = self.cx.term(Term::TagIs(t, TagKey::User(id)), b.clone());
                                acc = self.cx.or_term(acc, is);
                            }
                        }
                    }
                    acc
                }
                _ => return super::eval::unsupported(span, "this test as the program runs"),
            },
            Sect(sec) => {
                let sec = sec.clone();
                return self.fits_section(&V::Res(t, Rc::new(vs.clone())), &sec, span);
            }
            Num(ns) => {
                let ns = ns.clone();
                let r = self.numset_test(t, &ns);
                if exact_only {
                    r
                } else {
                    let k = self.cx.term(Term::TagIs(t, TagKey::Rational), b);
                    self.cx.and_term(k, r)
                }
            }
            Res(u, _) => self.cx.term(Term::Prim(Op::Eq, vec![t, *u]), b),
            Struct(ss) => {
                // a list given later is in the library's `List` by how it is kept (a list
                // store holds a list that ends): what a narrowing of `List` says besides it is
                // tested (`NonEmpty`'s `len: > 0`), and `List`'s own fields, written from the
                // list's `len` and entries, are not worked out to be compared
                let mut ss = ss.clone();
                if kmask(vs) == M_LIST || self.res_member_set(vs).is_some() {
                    match self.besides_list(&ss)? {
                        Some(None) => return Ok(Fit::Yes),
                        Some(Some(rest)) => ss = rest,
                        None => {}
                    }
                }
                let ss = &ss;
                // a set that mentions itself (section 8): where checking a value against it
                // comes to the same set again, the check takes it as holding there
                let key = (0usize, ss.lit_keys());
                if self.assuming.contains(&key) {
                    return Ok(Fit::Yes);
                }
                self.assuming.push(key);
                // what is tested is the set each field is said to be in: a `match` that
                // works a field out stands for `_` here, as for a struct that combines with
                // itself (section 8)
                self.declare += 1;
                let r = (|| -> R<Fit> {
                    let view = StructV::new(ss.pieces.clone(), Some(t), &self.made);
                    let mut acc = Fit::Yes;
                    for f in ss.fields() {
                        let k = self.cx.term(Term::KeyIn(t, Value::kw(&f)), b.clone());
                        let sub = self
                            .cx
                            .term(Term::Field(t, Value::kw(&f)), crate::types::any());
                        let want = self.statements_for(&ss, &view, &f)?;
                        // a field the set works out from the value's other fields is not
                        // kept with the value (section 6: "A computed value is not stored"):
                        // it is what the set says, and there is nothing to test
                        if matches!(want, Res(..) | Choice(..) | Guarded(..)) {
                            continue;
                        }
                        let part = self.res_part(t, vs, sub, &Value::kw(&f), span);
                        let fit = self.fits(&part, &want, span)?;
                        let kf = self.from_term(k);
                        let both = self.fit_and(kf, fit);
                        acc = self.fit_and(acc, both);
                    }
                    Ok(acc)
                })();
                self.declare -= 1;
                self.assuming.pop();
                return r;
            }
            Rec(fs) => {
                let mut acc = Fit::Yes;
                for (f, want) in fs.iter() {
                    let k = self.cx.term(Term::KeyIn(t, Value::kw(f)), b.clone());
                    let sub = self
                        .cx
                        .term(Term::Field(t, Value::kw(f)), crate::types::any());
                    let part = self.res_part(t, vs, sub, &Value::kw(f), span);
                    let fit = self.fits(&part, want, span)?;
                    let kf = self.from_term(k);
                    let both = self.fit_and(kf, fit);
                    acc = self.fit_and(acc, both);
                }
                return Ok(acc);
            }
            List(l) => {
                // a value known to be a list needs no test of being one
                let mut acc = if kmask(vs) == M_LIST {
                    Fit::Yes
                } else {
                    let k = self.cx.term(Term::TagIs(t, TagKey::Map), b.clone());
                    self.from_term(k)
                };
                // (the one term of the list's length, which every reading of `len` shares, so
                // that what is learned of one is known of the others: a list made by a `for`
                // that keeps every member is as long as the list it walks, and a part of a
                // list as the positions it spans)
                let len_t = self.cx.len_term(t);
                let n = self.cx.const_term(Value::int(l.items.len() as i64));
                let len_ok = if l.tail.is_none() && l.items.is_empty() {
                    // `len <= 0`, which is `len == 0` for a length, and whose opposite the
                    // prover reads as `len >= 1`
                    self.cx.term(Term::Prim(Op::Le, vec![len_t, n]), b.clone())
                } else if l.tail.is_none() {
                    self.cx.term(Term::Prim(Op::Eq, vec![len_t, n]), b.clone())
                } else {
                    self.cx.term(Term::Prim(Op::Le, vec![n, len_t]), b.clone())
                };
                let lf = self.from_term(len_ok);
                acc = self.fit_and(acc, lf);
                for (i, it) in l.items.iter().enumerate() {
                    let sub = self
                        .cx
                        .term(Term::Field(t, Value::int(i as i64)), crate::types::any());
                    let part = self.res_part(t, vs, sub, &Value::int(i as i64), span);
                    let f = self.fits(&part, it, span)?;
                    acc = self.fit_and(acc, f);
                }
                return Ok(acc);
            }
            Union(..) | Inter(..) | Lazy(_) | Any | Never | Cmp(..) => {
                return self.fits(&V::Res(t, Rc::new(vs.clone())), s, span)
            }
            // a set of lists made of parts: its automaton, run over the members (`listsets`)
            Seq(_) => {
                if let Some(member) = self.res_member_set(vs) {
                    if let Some(f) = self.res_fits_by_automaton(t, &member, s, span)? {
                        return Ok(f);
                    }
                }
                return super::eval::unsupported(
                    span,
                    "testing this list as the program runs against a set made of parts (its automaton is too large, or the list is kept in parts)",
                );
            }
            _ => return super::eval::unsupported(span, "this test as the program runs"),
        };
        Ok(self.from_term(term))
    }

    /// The field or position `k` of a value given while running (`t`, in `vs`), read as the
    /// term `sub`: in the set `vs` says it is in (`{ a: UInt8 }`'s `a` is in `UInt8`), so that
    /// a test of it that its set decides is decided now. `Any` where `vs` says nothing of it.
    fn res_part(&mut self, t: TermId, vs: &V, sub: TermId, k: &Value, span: Span) -> V {
        let set = match (vs, k) {
            (V::Rec(fs), Value::Kw(f)) => fs.iter().find(|(g, _)| **g == **f).map(|(_, x)| x.clone()),
            (V::Struct(_) | V::Union(_) | V::Inter(_), Value::Kw(f)) => {
                // (a field the set says nothing of is any value: no error is told here)
                self.lenient += 1;
                let x = self.get_field(V::Res(t, Rc::new(vs.clone())), f, span);
                self.lenient -= 1;
                match x {
                    Ok(V::Res(_, x)) => Some((*x).clone()),
                    Ok(x @ V::Val(_)) => Some(x),
                    _ => None,
                }
            }
            (V::List(l), Value::Num(i)) => {
                let i = num_traits::ToPrimitive::to_usize(i.numer()).unwrap_or(usize::MAX);
                l.items.get(i).cloned().or_else(|| self.res_member_set(vs))
            }
            (_, Value::Num(_)) => self.res_member_set(vs),
            _ => None,
        };
        V::Res(sub, Rc::new(set.unwrap_or(V::Any)))
    }

    /// The test, as the program runs, that the exact number `t` is in `ns`: in one of its
    /// intervals, and one of its step's remainders.
    fn numset_test(&mut self, t: TermId, ns: &NumSet) -> TermId {
        use super::numset::Step;
        use std::ops::Bound::*;
        let b = self.cx.d_bool.clone();
        let whole = ns.step == Step::whole();
        // every number but one: `t != p`, as a Rust programmer writes it
        if let [(Unbounded, h), (l, Unbounded)] = ns.ivs.as_slice() {
            let gap = match (h, l, whole) {
                (Excluded(a), Excluded(b), false) if a == b => Some(a.clone()),
                (Included(a), Included(b), true) if b - a == Rat::from_integer(2.into()) => {
                    Some(a + Rat::from_integer(1.into()))
                }
                _ => None,
            };
            if let Some(p) = gap {
                let c = self.cx.const_term(Value::Num(std::rc::Rc::new(p)));
                let eq = self.cx.term(Term::Prim(Op::Eq, vec![t, c]), b.clone());
                let ne = self.cx.not_term(eq);
                if whole && !self.cx.whole(t, true) {
                    let w = self.cx.range_test(t, &None, &None, true);
                    return self.cx.and_term(w, ne);
                }
                return ne;
            }
        }
        let mut any = self.cx.const_bool(false);
        for (lo, hi) in &ns.ivs {
            let incl = |x: &std::ops::Bound<Rat>| match x {
                Included(v) => Some(v.clone()),
                _ => None,
            };
            let mut one = self.cx.range_test(t, &incl(lo), &incl(hi), whole && !self.cx.whole(t, true));
            if let Excluded(v) = lo {
                let c = self.cx.const_term(Value::Num(std::rc::Rc::new(v.clone())));
                let s = self.cx.term(Term::Prim(Op::Lt, vec![c, t]), b.clone());
                one = self.cx.and_term(one, s);
            }
            if let Excluded(v) = hi {
                let c = self.cx.const_term(Value::Num(std::rc::Rc::new(v.clone())));
                let s = self.cx.term(Term::Prim(Op::Lt, vec![t, c]), b.clone());
                one = self.cx.and_term(one, s);
            }
            any = self.cx.or_term(any, one);
        }
        if let Step::Every { m, res } = &ns.step {
            if !whole {
                // `t % m` is `r` (from 0 up) or `r - m` (below 0), Rust's `%` being signed
                // as `t`: for one of the remainders
                let mc = self.cx.const_term(Value::Num(std::rc::Rc::new(m.clone())));
                let w = m.is_integer() && res.iter().all(|r| r.is_integer());
                let below = m - Rat::from_integer(1.into());
                let rd = range(Some(-below.clone()), Some(below), w);
                let rem = self.cx.term(Term::Prim(Op::Rem, vec![t, mc]), rd);
                let mut step = self.cx.const_bool(false);
                for r in res {
                    let mut alts = vec![r.clone()];
                    if !r.is_zero() {
                        alts.push(r - m);
                    }
                    for a in alts {
                        let c = self.cx.const_term(Value::Num(std::rc::Rc::new(a)));
                        let eq = self.cx.term(Term::Prim(Op::Eq, vec![rem, c]), b.clone());
                        step = self.cx.or_term(step, eq);
                    }
                }
                any = self.cx.and_term(any, step);
            }
        }
        any
    }

    /// Every statement a struct set makes about `f`, worked out with `this` as the value its
    /// field names mean.
    pub fn statements_for(&mut self, set: &StructV, this: &Rc<StructV>, f: &str) -> R<V> {
        self.statements_for_pieces(&set.pieces, this, f)
    }

    /// `statements_for` over some pieces of a definition.
    pub fn statements_for_pieces(&mut self, pieces: &[Piece], this: &Rc<StructV>, f: &str) -> R<V> {
        let each = self.statements_each_pieces(pieces, this, f)?;
        let mut acc = V::Any;
        for v in each {
            acc = self.meet(acc, v, Span::call_site())?;
        }
        Ok(acc)
    }

    /// Each statement some pieces of a struct set make about `f`, worked out with `this` as
    /// the value its field names mean.
    pub fn statements_each_pieces(
        &mut self,
        pieces: &[Piece],
        this: &Rc<StructV>,
        f: &str,
    ) -> R<Vec<V>> {
        let mut acc: Vec<V> = Vec::new();
        self.lenient += 1;
        let r = (|| -> R<Vec<V>> {
            // a field the library's provided part answers: that answer alone
            for p in pieces.to_vec() {
                if let Piece::Provided { name, op } = p {
                    if name == f {
                        if let Some(v) = self.provided_answer(op, this, Span::call_site())? {
                            return Ok(vec![v]);
                        }
                    }
                }
            }
            for p in pieces.to_vec() {
                match p {
                    Piece::Lit {
                        lit,
                        skip,
                        env,
                        group,
                        copied,
                    } => {
                        // (a set written in a statement kept by where it is, `kept_set`, where
                        // the braces' names are the literal's own)
                        let keeps_sets = !copied && lit.copies.is_empty();
                        // (the statements about `f`, from the literal's shape, in order)
                        let about = lit.shape.about(Sym::of(f));
                        if about.is_empty() || (!skip.is_empty() && skip.contains(f)) {
                            continue;
                        }
                        let env2 = push_struct(&env, &group, &this);
                        let fg = Rc::new(Group::default());
                        for &i in about {
                            let st = &lit.stmts[i as usize];
                            if let ast::Left::Pattern(ast::Pattern {
                                kind: ast::PatternKind::Name(_),
                                ..
                            }) = &st.left
                            {
                                let v = self.eval_def_in(&st.right, &env2, &fg, keeps_sets.then_some(st))?;
                                acc.push(v);
                            } else if let ast::Left::Pattern(_) = &st.left {
                                let v = self.pattern_piece(st, f, &env2, false)?;
                                acc.push(v);
                            }
                        }
                    }
                    Piece::Given { name, val } => {
                        if name == f {
                            acc.push(val);
                        }
                    }
                    Piece::Later { name, expr, env, open } => {
                        if name == f {
                            acc.push(self.later_value(&expr, &env, open)?);
                        }
                    }
                    Piece::Provided { .. } => {}
                    Piece::Rule(r) => {
                        if let Some(t) = self.rule_value(&r, f, Some(this), Span::call_site())? {
                            acc.push(t);
                        }
                    }
                }
            }
            Ok(acc)
        })();
        self.lenient -= 1;
        r
    }

    /// What the pieces `rest` of the struct set `set` say of the field `f`, worked out with
    /// `v` as the value its field names mean. Where every statement about `f` reads no name
    /// of the braces it is in nor of `v` (`{ name: == wanted }`), what they say is the same for
    /// every value asked, and is kept for the next (`Ev::set_field_said`): a walk asks it of
    /// every member.
    fn set_field_statements(&mut self, set: &Rc<StructV>, rest: &[Piece], v: &Rc<StructV>, f: &str) -> R<V> {
        // (which of the set's pieces are left to ask, as a key: those `v` has hold for it)
        let mut which: u64 = 0;
        for (i, p) in set.pieces.iter().enumerate() {
            let left = match p {
                Piece::Lit { lit, .. } => rest.iter().any(|q| matches!(q, Piece::Lit { lit: l2, .. } if Rc::ptr_eq(l2, lit))),
                _ => true,
            };
            if left && i < 64 {
                which |= 1 << i;
            }
        }
        let alone = !self.vol_on() && set.pieces.len() <= 64 && self.says_alone(rest, v, f);
        if !alone {
            return self.statements_for_pieces(rest, v, f);
        }
        let mode = (self.memo_prefix(), self.lenient.min(1) as u32 | ((self.residual.min(1) as u32) << 1) | ((self.over_set.min(1) as u32) << 2));
        let key = (Rc::as_ptr(set) as usize, f.to_string(), mode.0, mode.1, which);
        if let Some((w, said)) = self.set_field_said.get(&key) {
            if w.upgrade().is_some_and(|s| Rc::ptr_eq(&s, set)) {
                return Ok(said.clone());
            }
        }
        let said = self.statements_for_pieces(rest, v, f)?;
        if self.keeps() {
            if self.set_field_said.len() > 4096 {
                self.set_field_said.retain(|_, (w, _)| w.strong_count() > 0);
                if self.set_field_said.len() > 4096 {
                    self.set_field_said.clear();
                }
            }
            self.set_field_said.insert(key, (Rc::downgrade(set), said.clone()));
        }
        Ok(said)
    }

    /// Whether every statement the pieces make about `f` is a plain `f: …` whose right side
    /// reads no name of the braces it is in, nor of `v` (so not the value asked about).
    fn says_alone(&mut self, pieces: &[Piece], v: &Rc<StructV>, f: &str) -> bool {
        for p in pieces {
            match p {
                Piece::Lit { lit, skip, group, .. } => {
                    let about = lit.shape.about(Sym::of(f));
                    if about.is_empty() || (!skip.is_empty() && skip.contains(f)) {
                        continue;
                    }
                    for &i in about {
                        let st = &lit.stmts[i as usize];
                        match &st.left {
                            ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(_), .. }) => {
                                let free = self.expr_free(&st.right);
                                let names = group.names.borrow();
                                if free.iter().any(|x| names.contains(x) || lit.written.contains(x) || v.has(x)) {
                                    return false;
                                }
                            }
                            _ => return false,
                        }
                    }
                }
                Piece::Given { .. } => {}
                Piece::Provided { name, .. } if name == f => return false,
                Piece::Provided { .. } => {}
                Piece::Later { .. } | Piece::Rule(_) => return false,
            }
        }
        true
    }

    /// A struct value is in a struct set when it has every field the set names, each in
    /// the set's statement about it (worked out with this value's fields), and the set's
    /// conditions hold for it.
    fn fits_struct(&mut self, v: &Rc<StructV>, set: &Rc<StructV>, span: Span) -> R<Fit> {
        // a record the library's `List` made is in `List` by how it is made: what a narrowing
        // of `List` says besides it is asked (`List: { len: > 0 }` of a set of lists, a list
        // written out), and `List`'s own fields are not worked out to be compared
        if self.struct_is_list(v)? {
            match self.besides_list(set)? {
                Some(None) => return Ok(Fit::Yes),
                Some(Some(rest)) => return self.fits_struct_inner(v, &rest, span),
                None => {}
            }
        }
        self.fits_struct_inner(v, set, span)
    }

    fn fits_struct_inner(&mut self, v: &Rc<StructV>, set: &Rc<StructV>, span: Span) -> R<Fit> {
        // a value made with every piece of the set (`t: ParseToken` given a value made with
        // `ParseToken: { … }`) is in it by how it was made: below, each field's statements,
        // each rule and each condition of the set is one of its own, and holds for it
        // (`pieces_not_in`, `has_condition_piece`), so nothing is worked out
        if !set.pieces.is_empty() && set.pieces.iter().all(|p| own_piece(v, p)) {
            return Ok(Fit::Yes);
        }
        // (a value missing a field of the set is not in it: asked first, before the key is
        // made; a value being asked about already has every field, so the order is the same)
        let fields = self.struct_fields(set);
        for f in fields.iter() {
            if !v.has(f) {
                return Ok(Fit::No);
            }
        }
        let key = (Rc::as_ptr(v) as usize, set.lit_keys());
        if self.assuming.contains(&key) {
            return Ok(Fit::Yes);
        }
        // The fields the value already holds (given to it, or worked out before) are
        // compared first: one that does not fit answers the question without the others
        // being worked out (a list is told from `Empty` by its `len`, before its
        // `enumerated` is worked out).
        let held = |f: &&String| {
            matches!(v.memo.borrow().get(f.as_str()), Some(Slot::Done(_)))
                || v.pieces
                    .iter()
                    .any(|p| matches!(p, Piece::Given { name, .. } if name == *f))
        };
        // (the names as the set keeps them, not copied)
        let (mut fields, later): (Vec<&String>, Vec<&String>) = fields.iter().partition(held);
        fields.extend(later);
        self.assuming.push(key);
        // (whether it is in the set is asked of its narrowings, as whether it has a value
        // is: `choosing`)
        self.choosing += 1;
        let r = (|| -> R<Fit> {
            let mut acc = Fit::Yes;
            for f in &fields {
                // a statement of the set that is one of v's own pieces holds for v
                let Some(rest) = super::opfields::pieces_not_in(v, set, f) else {
                    continue;
                };
                let have = self.field(v, f, span)?;
                // a field with no value: the struct has none, so it is in no set (section 3)
                let r = if have.is_never() {
                    Fit::No
                } else {
                    let want = self.set_field_statements(set, &rest, v, f)?;
                    self.fits(&have, &want, span)?
                };
                acc = self.fit_and(acc, r);
                if acc == Fit::No {
                    return Ok(acc);
                }
            }
            // the set's rules, about the fields the value has (section 7, "Rules"); a rule
            // that is one of the value's own pieces holds for it
            for p in set.pieces.clone() {
                let Piece::Rule(r) = p else { continue };
                if v.pieces.iter().any(|q| matches!(q, Piece::Rule(r2) if Rc::ptr_eq(&r, r2))) {
                    continue;
                }
                for g in v.fields() {
                    let Some(want) = self.rule_value(&r, &g, Some(v), span)? else {
                        continue;
                    };
                    let have = self.field(v, &g, span)?;
                    let r = if have.is_never() {
                        Fit::No
                    } else {
                        self.fits(&have, &want, span)?
                    };
                    acc = self.fit_and(acc, r);
                    if acc == Fit::No {
                        return Ok(acc);
                    }
                }
            }
            // the set's conditions, worked out with this value's fields
            for p in set.pieces.clone() {
                if super::opfields::has_condition_piece(v, &p) {
                    continue;
                }
                if let Piece::Lit {
                    lit, env, group, ..
                } = p
                {
                    for c in &lit.conds {
                        if let ast::Left::Condition(l) = &c.left {
                            let env2 = push_struct(&env, &group, &v);
                            self.lenient += 1;
                            let a = self.eval(l, &env2).and_then(|a| self.need(a, l.span));
                            let b = a.and_then(|a| self.eval(&c.right, &env2).map(|b| (a, b)));
                            self.lenient -= 1;
                            let (a, b) = b?;
                            let r = self.condition_fit(&a, &b, span)?;
                            acc = self.fit_and(acc, r);
                        }
                    }
                }
            }
            Ok(acc)
        })();
        self.choosing -= 1;
        self.assuming.pop();
        r
    }

    fn fits_list(&mut self, a: &Rc<ListV>, b: &Rc<ListV>, span: Span) -> R<Fit> {
        let mut acc = Fit::Yes;
        let n = a.items.len().min(b.items.len());
        for i in 0..n {
            let f = self.fits(&a.items[i], &b.items[i], span)?;
            acc = self.fit_and(acc, f);
            if acc == Fit::No {
                return Ok(acc);
            }
        }
        let ra = V::List(Rc::new(ListV {
            items: a.items[n..].to_vec(),
            tail: a.tail.clone(), known: Default::default(),
        }));
        let rb = V::List(Rc::new(ListV {
            items: b.items[n..].to_vec(),
            tail: b.tail.clone(), known: Default::default(),
        }));
        let a_done = a.items.len() == n && a.tail.is_none();
        let b_done = b.items.len() == n && b.tail.is_none();
        let rest = match (a_done, b_done) {
            (true, true) => Fit::Yes,
            (true, false) => {
                if b.items.len() > n {
                    Fit::No
                } else {
                    let e = V::List(Rc::new(ListV {
                        items: vec![],
                        tail: None, known: Default::default(),
                    }));
                    self.fits(&e, b.tail.as_ref().unwrap(), span)?
                }
            }
            (false, true) => {
                if a.items.len() > n {
                    Fit::No
                } else {
                    let tl = a.tail.clone().unwrap();
                    let e = V::List(Rc::new(ListV {
                        items: vec![],
                        tail: None, known: Default::default(),
                    }));
                    self.fits(&tl, &e, span)?
                }
            }
            (false, false) => {
                let ta = if a.items.len() > n {
                    ra
                } else {
                    a.tail.clone().unwrap()
                };
                let tb = if b.items.len() > n {
                    rb
                } else {
                    b.tail.clone().unwrap()
                };
                self.fits(&ta, &tb, span)?
            }
        };
        Ok(self.fit_and(acc, rest))
    }

    // ------------------------------------------------------------------ what the compiler sees

    /// Whether the compiler can see that nothing is in both sets.
    pub fn disjoint(&mut self, a: &V, b: &V) -> R<bool> {
        // the same question asked again inside its own answer (two sets that mention
        // themselves, `SyntaxExpr` and `SyntaxPattern`, compared field by field): nothing
        // seen there sets them apart, so the answer there is the one that claims nothing,
        // that they may share members. Without this, each pair of alternatives compares its
        // fields' sets again, without end.
        let key = |v: &V| -> Option<Vec<usize>> {
            match v {
                V::Union(xs) => Some(vec![1, Rc::as_ptr(xs) as usize]),
                V::Struct(sv) if !sv.lit_keys().is_empty() => Some([vec![2], sv.lit_keys()].concat()),
                _ => None,
            }
        };
        let k = match (key(a), key(b)) {
            (Some(x), Some(y)) => Some((4usize, [x, vec![usize::MAX], y].concat())),
            _ => None,
        };
        if let Some(k) = &k {
            if self.assuming.contains(k) {
                self.assume_hits += 1;
                return Ok(false);
            }
        }
        // two sets of structs of definitions the same wherever they are made (`Empty` and
        // a tree, two kinds of node): the same question, the same answer, kept
        let defs = match (a, b) {
            (V::Struct(x), V::Struct(y)) if self.keeps() => match (self.definition_key(x), self.definition_key(y)) {
                (Some(p), Some(q)) => Some((p, q, self.memo_prefix())),
                _ => None,
            },
            _ => None,
        };
        if let Some(d) = defs.as_ref().and_then(|d| self.disjoint_memo.get(d)) {
            return Ok(*d);
        }
        if let Some(k) = &k {
            self.assuming.push(k.clone());
        }
        let hits = self.assume_hits;
        let r = self.deep(Span::call_site(), |ev| ev.disjoint_inner(a, b));
        if k.is_some() {
            self.assuming.pop();
        }
        if let (Some(d), Ok(found), true) = (defs, &r, self.assume_hits == hits) {
            if self.keeps() {
                self.disjoint_memo.insert(d, *found);
            }
        }
        r
    }

    fn disjoint_inner(&mut self, a: &V, b: &V) -> R<bool> {
        use V::*;
        if let Listed(l) = a {
            let m = l.members.clone();
            return self.disjoint(&m, b);
        }
        if let Listed(l) = b {
            let m = l.members.clone();
            return self.disjoint(a, &m);
        }
        // sets of texts with a regex: decided with automata
        if let Some(d) = self.regex_disjoint(a, b) {
            return Ok(d);
        }
        // sets of lists the automaton answers for (`listsets.rs`)
        if let Some(d) = self.disjoint_list_sets(a, b, Span::call_site())? {
            return Ok(d);
        }
        // a list is a struct (section 4): a list value and a struct set or a set of lists are
        // apart when the list does not fit
        for (x, y) in [(a, b), (b, a)] {
            if super::lists::is_list_value(x)
                && matches!(y, Struct(_) | ListSet(_) | Rec(_) | Seq(_))
            {
                return Ok(self.fits(x, y, Span::call_site())? == Fit::No);
            }
            // a list is a struct: a set of lists and a struct set may share members
            if matches!(x, ListSet(_)) && matches!(y, Struct(_) | Rec(_)) {
                return Ok(false);
            }
        }
        if kmask(a) & kmask(b) == 0 {
            return Ok(true);
        }
        if let Some((x, y)) = exact_pair(a, b) {
            if let Some(d) = x.disjoint(&y) {
                return Ok(d);
            }
        }
        let span = Span::call_site();
        match (a, b) {
            (Never, _) | (_, Never) => return Ok(true),
            (Any, _) | (_, Any) => return Ok(false),
            (Lazy(i), x) | (x, Lazy(i)) => {
                return match self.resolve_lazy(*i)? {
                    Some(v) => self.disjoint(&v, x),
                    None => Ok(false),
                }
            }
            (Union(xs), y) | (y, Union(xs)) => {
                for x in xs.iter() {
                    if !self.disjoint(x, y)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            (Choice(_, p, q), y) | (y, Choice(_, p, q)) => {
                return Ok(self.disjoint(p, y)? && self.disjoint(q, y)?)
            }
            (Guarded(_, x), y) | (y, Guarded(_, x)) => return self.disjoint(x, y),
            (Res(_, x), y) | (y, Res(_, x)) => return self.disjoint(x, y),
            (Inter(ps), y) | (y, Inter(ps)) => {
                for p in ps.iter() {
                    if self.disjoint(p, y)? {
                        return Ok(true);
                    }
                }
                if let (Some(x), Some(z)) = (ns_of(a, true), ns_of(b, true)) {
                    return Ok(x.meet(&z).empty());
                }
                return Ok(false);
            }
            (Val(x), Val(y)) => return Ok(!same_value(x, y)),
            (Val(_), y) => return Ok(self.fits(a, y, span)? == Fit::No),
            (x, Val(_)) => return Ok(self.fits(b, x, span)? == Fit::No),
            _ => {}
        }
        if let (Some(x), Some(y)) = (ns_of(a, true), ns_of(b, true)) {
            return Ok(x.meet(&y).empty());
        }
        match (a, b) {
            (List(x), List(y)) => {
                let (lx, ly) = (x.items.len(), y.items.len());
                if (x.tail.is_none() && y.tail.is_none() && lx != ly)
                    || (x.tail.is_none() && lx < ly)
                    || (y.tail.is_none() && ly < lx)
                {
                    return Ok(true);
                }
                for i in 0..lx.min(ly) {
                    if self.disjoint(&x.items[i], &y.items[i])? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Struct(x), Struct(y)) => {
                let fx = x.fields();
                let fy = y.fields();
                let (vx, vy) = (x.fresh(&self.made), y.fresh(&self.made));
                // every value of a struct set has each of its fields: a field of one that a
                // rule of the other says is `never` (no member of that name) is in no value
                // of both (`Closed`)
                for (a, va, b) in [(&fx, &vy, &fy), (&fy, &vx, &fx)] {
                    for f in a.difference(b) {
                        self.lenient += 1;
                        let t = self.rules_for(va, f, span);
                        self.lenient -= 1;
                        if matches!(t, Ok(Some(ref t)) if t.is_never()) {
                            return Ok(true);
                        }
                    }
                }
                for f in fx.intersection(&fy) {
                    // a computed field follows from the others: only given fields are
                    // compared (a set that mentions itself, like `List`, would otherwise
                    // work out its computed fields without end)
                    if !self.field_is_given(&vx, f) || !self.field_is_given(&vy, f) {
                        continue;
                    }
                    self.lenient += 1;
                    let p = self.field(&vx, f, span);
                    let q = p.and_then(|p| self.field(&vy, f, span).map(|q| (p, q)));
                    self.lenient -= 1;
                    let (p, q) = q?;
                    let p = self.top_ref(p);
                    let q = self.top_ref(q);
                    if self.disjoint(&p, &q)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Struct(x), Rec(fs)) | (Rec(fs), Struct(x)) => {
                let vx = x.fresh(&self.made);
                for (f, s) in fs.iter() {
                    if vx.has(f) && self.field_is_given(&vx, f) {
                        self.lenient += 1;
                        let p = self.field(&vx, f, span);
                        self.lenient -= 1;
                        let p = self.top_ref(p?);
                        if self.disjoint(&p, s)? {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            (Rec(x), Rec(y)) => {
                for (f, s) in x.iter() {
                    if let Some((_, t)) = y.iter().find(|(g, _)| g == f) {
                        if self.disjoint(s, t)? {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            (Cmp(op1, x), Cmp(op2, y)) => {
                // `== a` and `== b` with a and b apart
                if *op1 == ast::Compare::Eq && *op2 == ast::Compare::Eq {
                    return self.disjoint(x, y);
                }
                Ok(false)
            }
            (Cmp(ast::Compare::Eq, x), y) | (y, Cmp(ast::Compare::Eq, x)) => {
                if matches!(**x, Val(Value::Tag(..))) {
                    return self.disjoint(x, y);
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    /// Whether the compiler can see that every member of `s` is in `c`.
    pub fn includes(&mut self, s: &V, c: &V) -> R<bool> {
        self.deep(Span::call_site(), |ev| ev.includes_inner(s, c))
    }

    fn includes_inner(&mut self, s: &V, c: &V) -> R<bool> {
        use V::*;
        // A value not known yet is one value, not its whole set: a set lies inside it only
        // when the set is empty or is that same value (review 1, #1)
        if matches!(c, Res(..) | Choice(..) | Guarded(..)) {
            return Ok(match (s, c) {
                (Never, _) => true,
                (Res(t, _), Res(u, _)) => t == u,
                _ => false,
            });
        }
        if let Listed(l) = s {
            let m = l.members.clone();
            return self.includes(&m, c);
        }
        if let Listed(l) = c {
            // the members of a list not known when compiling are fewer than its set
            if matches!(l.list, Res(..)) {
                return Ok(matches!(s, Never));
            }
            let m = l.members.clone();
            return self.includes(s, &m);
        }
        if let Some(d) = self.regex_includes(s, c) {
            return Ok(d);
        }
        // sets of lists the automaton answers for (`listsets.rs`)
        if let Some(d) = self.includes_list_sets(s, c, Span::call_site())? {
            return Ok(d);
        }
        let span = Span::call_site();
        match (s, c) {
            (_, Any) | (Never, _) => return Ok(true),
            (_, Never) => return Ok(false),
            (Lazy(i), Lazy(j)) if i == j => return Ok(true),
            (Lazy(i), _) | (_, Lazy(i)) => {
                // asked again while being answered: what the compiler sees does not go
                // round in circles, so it does not see it
                let left = matches!(s, Lazy(k) if k == i);
                let other = if left { c } else { s };
                let key = (
                    if left { 1u8 } else { 2u8 },
                    *i,
                    question_key(other).unwrap_or_else(|| format!("{:p}", other)),
                );
                if self.asking_names.contains(&key) {
                    return Ok(false);
                }
                self.asking_names.push(key);
                let r = match self.resolve_lazy(*i) {
                    Ok(Some(v)) => {
                        if left {
                            self.includes(&v, c)
                        } else {
                            self.includes(s, &v)
                        }
                    }
                    Ok(None) => Ok(false),
                    Err(e) => Err(e),
                };
                self.asking_names.pop();
                return r;
            }
            (Union(xs), _) => {
                for x in xs.iter() {
                    if !self.includes(x, c)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            (Choice(_, p, q), _) => return Ok(self.includes(p, c)? && self.includes(q, c)?),
            (Guarded(_, x), _) => return self.includes(x, c),
            (Res(_, x), _) => return self.includes(x, c),
            (_, Inter(ps)) => {
                for p in ps.iter() {
                    if !self.includes(s, p)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            (Val(_), _) => return Ok(self.fits(s, c, span)? == Fit::Yes),
            (Gen(..), _) => return Ok(self.fits(s, c, span)? == Fit::Yes),
            (List(_), Struct(_) | ListSet(_) | Seq(_)) if super::lists::is_list_value(s) => {
                return Ok(self.fits(s, c, span)? == Fit::Yes)
            }
            (ListSet(x), ListSet(y)) => {
                let (x, y) = (x.clone(), y.clone());
                return Ok(
                    self.includes(&x.source, &y.source)? && self.includes(&x.member, &y.member)?
                );
            }
            (ListSet(x), _) => {
                let x = x.clone();
                if self.includes(&x.source, c)? {
                    return Ok(true);
                }
            }
            _ => {}
        }
        // a set of exact numbers inside another set: a question about exact numbers
        if kmask(s) == M_EXACT {
            if let (Some(x), Some(y)) = (exact_part(s), exact_part(c)) {
                if let Some(r) = x.subset(&y) {
                    return Ok(r);
                }
            }
        }
        if let (Some(x), Some(y)) = (ns_of(s, true), ns_of(c, false)) {
            if x.within(&y) {
                return Ok(true);
            }
        }
        match (s, c) {
            (_, Union(xs)) => {
                for x in xs.iter() {
                    if self.includes(s, x)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Inter(ps), _) => {
                for p in ps.iter() {
                    if self.includes(p, c)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Ty(a), Ty(b)) => Ok(a == b || desc_in_desc(a, b)),
            (Cmp(o1, x), Cmp(o2, y)) => {
                Ok(o1 == o2 && matches!((&**x, &**y), (Val(p), Val(q)) if same_value(p, q)))
            }
            (Struct(a), Struct(b)) => {
                let ka = a.lit_keys();
                Ok(b.lit_keys().iter().all(|k| ka.contains(k))
                    && b.pieces.iter().all(|p| !matches!(p, Piece::Given { .. })))
            }
            (List(a), List(b)) => {
                if a.items.len() != b.items.len() || a.tail.is_some() || b.tail.is_some() {
                    return Ok(false);
                }
                for i in 0..a.items.len() {
                    if !self.includes(&a.items[i], &b.items[i])? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Rec(x), Rec(y)) => {
                for (f, t) in y.iter() {
                    match x.iter().find(|(g, _)| g == f) {
                        Some((_, s2)) => {
                            if !self.includes(s2, t)? {
                                return Ok(false);
                            }
                        }
                        None => return Ok(false),
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}


/// The exact numbers a set holds, in canonical form (`numset.rs`), when that can be said:
/// all of them for a set of exact numbers, none for a set of texts or structs, the bound for
/// `> 3`. `None` for what has to be worked out first (a value not known, a name not yet
/// worked out) or cannot be kept in the form.
pub fn exact_part(v: &V) -> Option<NumSet> {
    match v {
        V::Never => Some(NumSet::empty()),
        V::Any => Some(NumSet::all()),
        V::Val(Value::Num(r)) => Some(NumSet::point(num_rational::BigRational::clone(&r.clone()))),
        V::Val(_) => Some(NumSet::empty()),
        V::Num(ns) => Some((**ns).clone()),
        V::Ty(d) => match &**d {
            Desc::Range { lo, hi, whole } => Some(NumSet::range(lo.clone(), hi.clone(), *whole)),
            Desc::Rational => Some(NumSet::all()),
            Desc::F64 | Desc::F32 | Desc::Str | Desc::Tags => Some(NumSet::empty()),
            _ => None,
        },
        V::Cmp(op, x) => match &**x {
            V::Val(Value::Num(r)) => Some(NumSet::compared(*op, num_rational::BigRational::clone(&r.clone()))),
            _ => None,
        },
        V::Union(xs) => {
            let mut acc = NumSet::empty();
            for x in xs.iter() {
                acc = acc.join(&exact_part(x)?)?;
            }
            Some(acc)
        }
        V::Inter(xs) => {
            let mut acc = NumSet::all();
            for x in xs.iter() {
                // a part that cannot be said leaves a set around the answer: not exact
                acc = acc.meet(&exact_part(x)?)?;
            }
            Some(acc)
        }
        // a struct that stands for a set (writes `has`) may hold numbers: worked out by the
        // evaluator (`setkinds.rs`)
        V::Struct(_) if super::setkinds::stands_for_a_set(v) => None,
        V::Struct(_) | V::List(_) | V::Rec(_) | V::Regex(_) | V::Map(_) | V::Seq(_)
        | V::ListSet(_) | V::Gen(..) => Some(NumSet::empty()),
        V::Listed(l) => exact_part(&l.members),
        // a test the compiler reasons about holds exactly these exact numbers
        V::Sect(s) => s.num.clone(),
        _ => None,
    }
}

/// The exact parts of two sets, when one of them holds nothing but exact numbers (so what
/// is in both, and whether one is inside the other, is a question about exact numbers).
fn exact_pair(a: &V, b: &V) -> Option<(NumSet, NumSet)> {
    if kmask(a) != M_EXACT && kmask(b) != M_EXACT {
        return None;
    }
    Some((exact_part(a)?, exact_part(b)?))
}

/// An interval of exact numbers, when the set is one.
fn range_of(v: &V) -> Option<NS> {
    match v {
        V::Ty(d) if matches!(**d, Desc::Range { .. }) => ns_of(v, false),
        _ => None,
    }
}

fn ns_to_range(n: &NS) -> V {
    if n.empty() {
        return V::Never;
    }
    let one = Rat::from_integer(1.into());
    let lo = n.lo.clone().map(|(x, s)| {
        if n.whole {
            if s {
                x.floor() + one.clone()
            } else {
                x.ceil()
            }
        } else {
            x
        }
    });
    let hi = n.hi.clone().map(|(x, s)| {
        if n.whole {
            if s {
                x.ceil() - one.clone()
            } else {
                x.floor()
            }
        } else {
            x
        }
    });
    if let (Some(l), Some(h)) = (&lo, &hi) {
        if l == h {
            return V::Val(Value::Num(std::rc::Rc::new(l.clone())));
        }
    }
    V::Ty(range(lo, hi, n.whole))
}

/// Whether every member of `inner` is in `outer`, where that is seen without working
/// anything out: the ids of a definition are in `Id`.
fn desc_in_desc(inner: &Desc, outer: &Desc) -> bool {
    match inner {
        Desc::Single(x) => value_in_desc(x, outer),
        Desc::Tag(k, None) => value_in_desc(&Value::Tag(k.clone(), None), outer),
        Desc::Union(ms) => ms.iter().all(|m| desc_in_desc(m, outer)),
        _ => false,
    }
}

/// Whether a known scalar is in a set written by a descriptor.
pub fn value_in_desc(x: &Value, d: &Desc) -> bool {
    match (x, d) {
        (_, Desc::Any) => true,
        (Value::Num(r), Desc::Range { lo, hi, whole }) => {
            (!*whole || is_whole(r))
                && lo.as_ref().is_none_or(|l| &**r >= l)
                && hi.as_ref().is_none_or(|h| &**r <= h)
        }
        (Value::F64(_), Desc::F64) => true,
        (Value::F32(_), Desc::F32) => true,
        (Value::Str(_), Desc::Str) => true,
        (Value::Tag(k, None), Desc::Tags) => !k.is_bool(),
        _ => false,
    }
}

impl Ev {
    /// `:` with a set made with `in` from a list (`V::Listed`) on one side.
    fn meet_listed(&mut self, a: &V, b: &V, span: Span) -> R<Option<V>> {
        let (l, other) = match (a, b) {
            (V::Listed(l), o) | (o, V::Listed(l)) => (l.clone(), o.clone()),
            _ => return Ok(None),
        };
        match &other {
            V::Any | V::Lazy(_) => return Ok(Some(V::Listed(l))),
            V::Never => return Ok(Some(V::Never)),
            V::Listed(l2) if Rc::ptr_eq(&l, l2) => return Ok(Some(V::Listed(l))),
            _ => {}
        }
        if other.is_value() {
            return Ok(Some(
                match self.fits(&other, &V::Listed(l.clone()), span)? {
                    Fit::Yes | Fit::Partly => other,
                    Fit::No => V::Never,
                    Fit::Test(c) => guard(c, other),
                },
            ));
        }
        let m = l.members.clone();
        Ok(Some(self.meet(m, other, span)?))
    }
}

/// Whether a set may hold something that is neither a list nor a struct (so `for` cannot
/// walk it as a set of lists).
pub fn may_hold_non_list(v: &V) -> bool {
    kmask(v) & !(M_LIST | M_STRUCT) != 0
}

/// What a membership question is about, to see the same question asked again: a value
/// known, a value not known (its term), or a struct or list value (its place in memory).
pub fn question_key(v: &V) -> Option<String> {
    match v {
        V::Val(x) => Some(format!("v{}", super::show::fmt_value(x))),
        V::Res(t, _) => Some(format!("t{t}")),
        V::Struct(sv) => Some(format!("s{:p}", Rc::as_ptr(sv))),
        V::List(l) => Some(format!("l{:p}", Rc::as_ptr(l))),
        V::Gen(g, o) => Some(format!("g{:p}/{o}", Rc::as_ptr(g))),
        V::Lazy(i) => Some(format!("n{i}")),
        V::Ty(d) => Some(format!("d{d}")),
        V::Num(ns) => Some(format!("n{:p}", Rc::as_ptr(ns))),
        _ => None,
    }
}

/// Whether `v` is a list written out member by member that ends: no rest, or a rest that is
/// such a list, or a choice made as the program runs between such lists.
fn ends_written(v: &V) -> bool {
    match v {
        // the chars of a text end where the text does
        V::Gen(g, _) if matches!(g.kind, GenKind::Chars(_)) => true,
        V::List(l) => match &l.tail {
            None => true,
            Some(t) => ends_written(t),
        },
        V::Choice(_, a, b) => ends_written(a) && ends_written(b),
        _ => false,
    }
}

/// Whether `p`, a piece of a struct set, is one of `v`'s own: a literal `v` has from the same
/// scope, leaving to a copy no field `p` does not (so that `opfields::has_piece_for` holds for
/// each field `p` writes), or the same rule.
fn own_piece(v: &StructV, p: &Piece) -> bool {
    match p {
        Piece::Lit { lit, skip, env, group, .. } => v.pieces.iter().any(|q| {
            matches!(q, Piece::Lit { lit: l2, skip: s2, env: e2, group: g2, .. }
                if l2.key == lit.key && Rc::ptr_eq(e2, env) && Rc::ptr_eq(g2, group) && (s2.is_empty() || s2.iter().all(|n| skip.contains(n))))
        }),
        Piece::Rule(r) => v.pieces.iter().any(|q| matches!(q, Piece::Rule(r2) if Rc::ptr_eq(r, r2))),
        Piece::Given { .. } | Piece::Later { .. } | Piece::Provided { .. } => false,
    }
}
