//! The prover: facts, learning, intervals and proving (what the compiler can see, book
//! section 4).

use crate::cx::*;
use crate::value::*;
use num_traits::{One, Signed, Zero};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum V3 {
    Yes,
    No,
    Unknown,
}

impl V3 {
    pub fn and(self, o: V3) -> V3 {
        match (self, o) {
            (V3::No, _) | (_, V3::No) => V3::No,
            (V3::Unknown, _) | (_, V3::Unknown) => V3::Unknown,
            _ => V3::Yes,
        }
    }
    /// `or3` never yields No.
    pub fn or(self, o: V3) -> V3 {
        if self == V3::Yes || o == V3::Yes {
            V3::Yes
        } else {
            V3::Unknown
        }
    }
    pub fn not(self) -> V3 {
        match self {
            V3::Yes => V3::No,
            V3::No => V3::Yes,
            V3::Unknown => V3::Unknown,
        }
    }
    pub fn from_bool(b: bool) -> V3 {
        if b {
            V3::Yes
        } else {
            V3::No
        }
    }
}

/// A closed interval of exact numbers; `None` is unbounded.
#[derive(Clone, Debug)]
pub struct Iv {
    pub lo: Option<Rat>,
    pub hi: Option<Rat>,
}

impl Iv {
    pub fn all() -> Iv {
        Iv { lo: None, hi: None }
    }
    pub fn point(r: &Rat) -> Iv {
        Iv {
            lo: Some(r.clone()),
            hi: Some(r.clone()),
        }
    }
    pub fn meet(&self, o: &Iv) -> Iv {
        Iv {
            lo: match (&self.lo, &o.lo) {
                (Some(a), Some(b)) => Some(a.max(b).clone()),
                (a, b) => a.clone().or(b.clone()),
            },
            hi: match (&self.hi, &o.hi) {
                (Some(a), Some(b)) => Some(a.min(b).clone()),
                (a, b) => a.clone().or(b.clone()),
            },
        }
    }
    pub fn hull(&self, o: &Iv) -> Iv {
        Iv {
            lo: match (&self.lo, &o.lo) {
                (Some(a), Some(b)) => Some(a.min(b).clone()),
                _ => None,
            },
            hi: match (&self.hi, &o.hi) {
                (Some(a), Some(b)) => Some(a.max(b).clone()),
                _ => None,
            },
        }
    }
    pub fn add(&self, o: &Iv) -> Iv {
        Iv {
            lo: self.lo.as_ref().zip(o.lo.as_ref()).map(|(a, b)| radd(a, b)),
            hi: self.hi.as_ref().zip(o.hi.as_ref()).map(|(a, b)| radd(a, b)),
        }
    }
    pub fn neg(&self) -> Iv {
        Iv {
            lo: self.hi.as_ref().map(|x| -x),
            hi: self.lo.as_ref().map(|x| -x),
        }
    }
    pub fn scale(&self, k: &Rat) -> Iv {
        if k.is_zero() {
            return Iv::point(&Rat::zero());
        }
        let s = Iv {
            lo: self.lo.as_ref().map(|x| rmul(x, k)),
            hi: self.hi.as_ref().map(|x| rmul(x, k)),
        };
        if k.is_negative() {
            Iv { lo: s.hi, hi: s.lo }
        } else {
            s
        }
    }
    pub fn excludes_zero(&self) -> bool {
        self.lo.as_ref().is_some_and(|l| l.is_positive())
            || self.hi.as_ref().is_some_and(|h| h.is_negative())
    }
    pub fn mul(&self, o: &Iv) -> Iv {
        // corners over the extended reals, with 0 * inf = 0
        #[derive(Clone, PartialEq, PartialOrd)]
        enum E {
            NegInf,
            Fin(Rat),
            PosInf,
        }
        fn ext(b: &Option<Rat>, lo: bool) -> E {
            match b {
                Some(r) => E::Fin(r.clone()),
                None if lo => E::NegInf,
                None => E::PosInf,
            }
        }
        fn sign(e: &E) -> i8 {
            match e {
                E::NegInf => -1,
                E::PosInf => 1,
                E::Fin(r) => {
                    if r.is_zero() {
                        0
                    } else if r.is_negative() {
                        -1
                    } else {
                        1
                    }
                }
            }
        }
        fn mul(a: &E, b: &E) -> E {
            match (a, b) {
                (E::Fin(x), E::Fin(y)) => E::Fin(x * y),
                _ => match sign(a) * sign(b) {
                    0 => E::Fin(Rat::zero()),
                    1 => E::PosInf,
                    _ => E::NegInf,
                },
            }
        }
        let xs = [ext(&self.lo, true), ext(&self.hi, false)];
        let ys = [ext(&o.lo, true), ext(&o.hi, false)];
        let mut lo = E::PosInf;
        let mut hi = E::NegInf;
        for x in &xs {
            for y in &ys {
                let p = mul(x, y);
                if p < lo {
                    lo = p.clone();
                }
                if p > hi {
                    hi = p;
                }
            }
        }
        Iv {
            lo: if let E::Fin(r) = lo { Some(r) } else { None },
            hi: if let E::Fin(r) = hi { Some(r) } else { None },
        }
    }
    /// The interval of `1/x` for an interval that excludes zero.
    pub fn recip(&self) -> Iv {
        let inv = |b: &Option<Rat>| match b {
            Some(r) => Some(Rat::from_integer(1.into()) / r),
            None => Some(Rat::zero()),
        };
        Iv {
            lo: inv(&self.hi),
            hi: inv(&self.lo),
        }
    }
    pub fn abs_max(&self) -> Option<Rat> {
        Some(self.lo.as_ref()?.abs().max(self.hi.as_ref()?.abs()))
    }
    pub fn contains_iv(&self, o: &Iv) -> bool {
        let lo_ok = match (&self.lo, &o.lo) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(a), Some(b)) => a <= b,
        };
        let hi_ok = match (&self.hi, &o.hi) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(a), Some(b)) => a >= b,
        };
        lo_ok && hi_ok
    }
}

// ---------------------------------------------------------------- whole numbers, without a gcd

/// `a + b`, the same number as `num-rational` gives: two whole numbers added as integers. (A
/// `Ratio`'s `+` reduces its answer by the gcd of numerator and denominator, and the gcd of a
/// sized set's bound and 1 (`2^63 - 1`) takes `num-bigint`'s binary gcd a shift and a
/// subtraction per bit: the bounds of the prover's intervals were a tenth of a lint.)
#[inline]
pub(crate) fn radd(a: &Rat, b: &Rat) -> Rat {
    if a.is_integer() && b.is_integer() {
        Rat::from_integer(a.numer() + b.numer())
    } else {
        a + b
    }
}

/// `a - b` (`radd`).
#[inline]
pub(crate) fn rsub(a: &Rat, b: &Rat) -> Rat {
    if a.is_integer() && b.is_integer() {
        Rat::from_integer(a.numer() - b.numer())
    } else {
        a - b
    }
}

/// `a / b` (`radd`): a whole number divided by 1 or -1 as itself.
#[inline]
pub(crate) fn rdiv(a: &Rat, b: &Rat) -> Rat {
    if a.is_integer() && b.is_integer() && b.numer().magnitude().is_one() {
        return if b.is_negative() { -a } else { a.clone() };
    }
    a / b
}

/// `a * b` (`radd`).
#[inline]
pub(crate) fn rmul(a: &Rat, b: &Rat) -> Rat {
    if a.is_integer() && b.is_integer() {
        Rat::from_integer(a.numer() * b.numer())
    } else {
        a * b
    }
}

pub type Lin = (BTreeMap<TermId, Rat>, Rat);

fn lin_add(a: &Lin, b: &Lin, k: &Rat) -> Lin {
    let mut m = a.0.clone();
    for (t, c) in &b.0 {
        let e = m.entry(*t).or_insert_with(Rat::zero);
        *e = radd(e, &rmul(c, k));
        if e.is_zero() {
            m.remove(t);
        }
    }
    (m, radd(&a.1, &rmul(&b.1, k)))
}

type Atom = Option<TermId>;

impl Cx {
    pub fn mark(&self) -> usize {
        self.lfacts.len()
    }
    pub fn reset(&mut self, m: usize) {
        self.lfacts.truncate(m);
        while let Some(&(i, t)) = self.ltruth_log.last() {
            if i < m {
                break;
            }
            self.ltruth_log.pop();
            self.ltruth.remove(&t);
        }
        if self.lcontra.is_some_and(|i| i >= m) {
            self.lcontra = None;
        }
    }
    fn facts(&self, local: bool) -> impl Iterator<Item = &Fact> {
        self.gfacts
            .iter()
            .chain(if local { self.lfacts.iter() } else { [].iter() })
    }
    pub fn contradictory(&self) -> bool {
        self.gcontra || self.lcontra.is_some()
    }
    fn push_fact(&mut self, f: Fact, global: bool) {
        match (&f, global) {
            (Fact::Contra, true) => self.gcontra = true,
            (Fact::Contra, false) => {
                self.lcontra.get_or_insert(self.lfacts.len());
            }
            (Fact::Truth(t, b), true) => {
                self.gtruth.entry(*t).or_insert(*b);
            }
            (Fact::Truth(t, b), false) => {
                if !self.ltruth.contains_key(t) {
                    self.ltruth.insert(*t, *b);
                    self.ltruth_log.push((self.lfacts.len(), *t));
                }
            }
            _ => {}
        }
        if global {
            self.gfacts.push(f)
        } else {
            self.lfacts.push(f)
        }
    }

    pub fn is_exact(&self, t: TermId) -> bool {
        crate::types::num_kind(&self.term_desc[t as usize]) == Some(crate::types::NumKind::Exact)
    }

    /// A sum of constant multiples of atoms plus a constant (difference form).
    pub fn lin(&self, t: TermId) -> Lin {
        // a term never changes, so neither does its sum: worked out once
        if let Some(l) = self.lin_memo.borrow().get(&t) {
            return l.clone();
        }
        let l = self.lin_uncached(t);
        self.lin_memo.borrow_mut().insert(t, l.clone());
        l
    }

    /// The exact number a cast of an exact number views (`Cast(x)`, the same number in a
    /// narrower set), through casts of casts.
    fn exact_cast(&self, t: TermId) -> Option<TermId> {
        let mut x = t;
        while let Term::Cast(y) = &self.terms[x as usize] {
            if !self.is_exact(*y) {
                break;
            }
            x = *y;
        }
        (x != t).then_some(x)
    }

    /// `l` with each cast of an exact number (`exact_cast`) read as that number, when it
    /// has one.
    fn uncast_lin(&self, l: &Lin) -> Option<Lin> {
        if !l.0.keys().any(|t| self.exact_cast(*t).is_some()) {
            return None;
        }
        let mut plain: Lin = (BTreeMap::new(), l.1.clone());
        for (t, c) in &l.0 {
            let one: Lin = match self.exact_cast(*t) {
                Some(x) => self.lin(x),
                None => ([(*t, rat(1))].into_iter().collect(), Rat::zero()),
            };
            plain = lin_add(&plain, &one, c);
        }
        Some(plain)
    }

    fn lin_uncached(&self, t: TermId) -> Lin {
        match &self.terms[t as usize] {
            Term::Const(Value::Num(r)) => (BTreeMap::new(), num_rational::BigRational::clone(&r.clone())),
            Term::Prim(Op::Add, a) => lin_add(&self.lin(a[0]), &self.lin(a[1]), &rat(1)),
            Term::Prim(Op::Sub, a) => lin_add(&self.lin(a[0]), &self.lin(a[1]), &rat(-1)),
            Term::Prim(Op::Neg, a) => {
                lin_add(&(BTreeMap::new(), Rat::zero()), &self.lin(a[0]), &rat(-1))
            }
            Term::Prim(Op::Mul, a) if self.is_exact(t) => {
                let (x, y) = (self.lin(a[0]), self.lin(a[1]));
                if x.0.is_empty() {
                    lin_add(&(BTreeMap::new(), Rat::zero()), &y, &x.1)
                } else if y.0.is_empty() {
                    lin_add(&(BTreeMap::new(), Rat::zero()), &x, &y.1)
                } else {
                    ([(t, rat(1))].into_iter().collect(), Rat::zero())
                }
            }
            _ => ([(t, rat(1))].into_iter().collect(), Rat::zero()),
        }
    }

    /// Best upper bound on `x - y` from the closed Bound facts: (bound, strict).
    fn upper(&self, x: Atom, y: Atom, local: bool) -> Option<(Rat, bool)> {
        if x == y {
            return Some((Rat::zero(), false));
        }
        // Bellman-Ford from y: an edge y -> x of weight c for each fact x - y <= c.
        let edges: Vec<(Atom, Atom, &Rat, bool)> = self
            .facts(local)
            .filter_map(|f| match f {
                Fact::Bound { x, y, c, strict } => Some((*y, *x, c, *strict)),
                _ => None,
            })
            .collect();
        let mut dist: BTreeMap<Atom, (Rat, bool)> = BTreeMap::new();
        dist.insert(y, (Rat::zero(), false));
        for _ in 0..edges.len().min(64) + 1 {
            let mut changed = false;
            for (from, to, c, s) in &edges {
                if let Some((d, ds)) = dist.get(from).cloned() {
                    let nd = (radd(&d, c), ds || *s);
                    let better = match dist.get(to) {
                        None => true,
                        Some((od, os)) => nd.0 < *od || (nd.0 == *od && nd.1 && !*os),
                    };
                    if better {
                        dist.insert(*to, nd);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        dist.get(&x).cloned()
    }

    pub fn has_whole_fact(&self, t: TermId, local: bool) -> bool {
        self.facts(local)
            .any(|f| matches!(f, Fact::Whole(x) if *x == t))
    }

    pub fn whole(&self, t: TermId, local: bool) -> bool {
        if let Desc::Range { whole: true, .. } = &*self.term_desc[t as usize] {
            return true;
        }
        if self.has_whole_fact(t, local) {
            return true;
        }
        match &self.terms[t as usize] {
            Term::Const(Value::Num(r)) => is_whole(r),
            Term::Prim(op, a) => match op {
                Op::Add | Op::Sub | Op::Neg | Op::Mul | Op::Abs | Op::Rem => {
                    a.iter().all(|x| self.whole(*x, local))
                }
                Op::Quot | Op::Len | Op::TextLen => true,
                // a whole number of `b`s divided by `b`
                Op::Div => self.is_exact(t) && self.multiple_of(a[0], a[1], local),
                _ => false,
            },
            Term::Select(_, a, b) => self.whole(*a, local) && self.whole(*b, local),
            Term::Cast(r) => self.is_exact(*r) && self.whole(*r, local),
            _ => false,
        }
    }

    /// Whether the exact number `t` is known to be a whole number of `m`s (so `t / m` is
    /// whole, for `m` not 0). The exact numbers are a `EuclideanDomain` by `%` (the prelude's
    /// `rationals`, law `rem_divides`: `a` less `a % b` is whole `b`s), so in the sum `t` is
    /// (`lin`), each `a % m` counts as `a`, and what is left must be whole `m`s: a constant
    /// that is (or 0, for an `m` not known), and each other part a whole number times a
    /// whole number of `m`s (`len - len % n` is whole `n`s, as `3 * k` is whole 3s).
    pub fn multiple_of(&self, t: TermId, m: TermId, local: bool) -> bool {
        let mc = match &self.terms[m as usize] {
            Term::Const(Value::Num(r)) if !r.is_zero() => Some(crate::value::Rat::clone(r)),
            Term::Const(_) => return false,
            _ => None,
        };
        // `n`, as a modulus, gives remainders that count as what they are taken of modulo
        // `m`: the same term, or a constant that is whole `m`s
        let same_modulus = |cx: &Self, n: TermId| {
            n == m
                || match (&cx.terms[n as usize], &mc) {
                    (Term::Const(Value::Num(nc)), Some(mc)) => is_whole(&(&**nc / mc)),
                    _ => false,
                }
        };
        let mut l = self.lin(t);
        // each `a % n` counts as `a` (a few rounds: `a` may hold remainders again)
        for _ in 0..4 {
            let mut changed = false;
            let mut next: Lin = (BTreeMap::new(), l.1.clone());
            for (a, c) in &l.0 {
                match &self.terms[*a as usize] {
                    Term::Prim(Op::Rem, x) if same_modulus(self, x[1]) => {
                        next = lin_add(&next, &self.lin(x[0]), c);
                        changed = true;
                    }
                    _ => next = lin_add(&next, &([(*a, rat(1))].into_iter().collect(), Rat::zero()), c),
                }
            }
            l = next;
            if !changed {
                break;
            }
        }
        let whole_ms = |k: &Rat| match &mc {
            Some(mc) => is_whole(&(k / mc)),
            None => k.is_zero(),
        };
        if !whole_ms(&l.1) {
            return false;
        }
        l.0.iter().all(|(a, c)| {
            // `c * a` with `a` whole and `c` whole `m`s
            (self.whole(*a, local) && whole_ms(c))
                // `c * (m * y)` with `c` and `y` whole
                || (is_whole(c)
                    && matches!(&self.terms[*a as usize], Term::Prim(Op::Mul, xy)
                        if (xy[0] == m && self.whole(xy[1], local))
                            || (xy[1] == m && self.whole(xy[0], local))))
        })
    }

    fn atom_iv(&self, t: TermId, local: bool) -> Iv {
        let w = self.whole(t, local);
        let tighten_hi = |b: Option<(Rat, bool)>| {
            b.map(|(c, strict)| {
                if w {
                    if strict {
                        rsub(&rat_ceil(&c), &rat(1))
                    } else {
                        rat_floor(&c)
                    }
                } else {
                    c
                }
            })
        };
        let hi = tighten_hi(self.upper(Some(t), None, local));
        let lo = tighten_hi(self.upper(None, Some(t), local)).map(|c| -c);
        Iv { lo, hi }
    }

    /// The interval of an exact-number term.
    pub fn interval(&self, t: TermId, local: bool) -> Iv {
        let structural = match &self.terms[t as usize] {
            Term::Const(Value::Num(r)) => return Iv::point(r),
            Term::Prim(op, a) => match op {
                Op::Add => self.interval(a[0], local).add(&self.interval(a[1], local)),
                Op::Sub => self
                    .interval(a[0], local)
                    .add(&self.interval(a[1], local).neg()),
                Op::Neg => self.interval(a[0], local).neg(),
                Op::Mul => self.interval(a[0], local).mul(&self.interval(a[1], local)),
                Op::Div => {
                    let d = self.interval(a[1], local);
                    if d.excludes_zero() {
                        self.interval(a[0], local).mul(&d.recip())
                    } else {
                        Iv::all()
                    }
                }
                Op::Quot => {
                    let n = self.interval(a[0], local);
                    let d = self.interval(a[1], local);
                    if d.excludes_zero() {
                        let q = n.mul(&d.recip());
                        Iv {
                            lo: q.lo.map(|x| rat_trunc(&x)),
                            hi: q.hi.map(|x| rat_trunc(&x)),
                        }
                    } else {
                        match n.abs_max() {
                            Some(m) => Iv {
                                lo: Some(-m.clone()),
                                hi: Some(m),
                            },
                            None => Iv::all(),
                        }
                    }
                }
                Op::Rem => {
                    let n = self.interval(a[0], local);
                    let d = self.interval(a[1], local);
                    // |rem| < |divisor| and |rem| <= |dividend|, signed as the dividend (for
                    // whole numbers, |rem| <= |divisor| - 1)
                    let whole = self.whole(a[0], local) && self.whole(a[1], local);
                    let below = |m: Rat| if whole { rsub(&m, &rat(1)) } else { m };
                    let m = match (n.abs_max(), d.abs_max().map(below)) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                    let nonneg = n.lo.as_ref().is_some_and(|l| !l.is_negative());
                    let nonpos = n.hi.as_ref().is_some_and(|h| !h.is_positive());
                    Iv {
                        lo: if nonneg {
                            Some(Rat::zero())
                        } else {
                            m.clone().map(|x| -x)
                        },
                        hi: if nonpos { Some(Rat::zero()) } else { m },
                    }
                }
                Op::Abs => {
                    let x = self.interval(a[0], local);
                    let lo = if x.excludes_zero() {
                        x.lo.as_ref()
                            .map(|l| l.abs())
                            .into_iter()
                            .chain(x.hi.as_ref().map(|h| h.abs()))
                            .min()
                    } else {
                        Some(Rat::zero())
                    };
                    Iv {
                        lo,
                        hi: x.abs_max(),
                    }
                }
                Op::Len => match &*self.term_desc[a[0] as usize] {
                    Desc::VecT(ps, None) => Iv::point(&rat(ps.len() as i64)),
                    Desc::MapT(mt)
                        if mt.closed && mt.pairs.is_empty() && mt.entries.values().all(|e| e.0) =>
                    {
                        Iv::point(&rat(mt.entries.len() as i64))
                    }
                    _ => Iv {
                        lo: Some(Rat::zero()),
                        hi: Some(rsub(&pow2(63), &rat(1))),
                    },
                },
                Op::TextLen => Iv {
                    lo: Some(Rat::zero()),
                    hi: Some(rsub(&pow2(63), &rat(1))),
                },
                _ => Iv::all(),
            },
            Term::Select(_, a, b) => self.interval(*a, local).hull(&self.interval(*b, local)),
            Term::Cast(r) if self.is_exact(*r) => self.interval(*r, local),
            _ => Iv::all(),
        };
        let mut iv = structural;
        if let Desc::Range { lo, hi, .. } = &*self.term_desc[t as usize] {
            iv = iv.meet(&Iv {
                lo: lo.clone(),
                hi: hi.clone(),
            });
        }
        let l = self.lin(t);
        if l.1.is_zero() && l.0.len() == 1 && l.0.get(&t) == Some(&rat(1)) {
            iv = iv.meet(&self.atom_iv(t, local));
        }
        if self.whole(t, local) {
            iv = Iv {
                lo: iv.lo.map(|x| rat_ceil(&x)),
                hi: iv.hi.map(|x| rat_floor(&x)),
            };
        }
        iv
    }

    fn lin_iv(&self, l: &Lin, local: bool) -> Iv {
        let mut iv = Iv::point(&l.1);
        for (t, c) in &l.0 {
            iv = iv.add(&self.interval(*t, local).scale(c));
        }
        iv
    }

    /// `x - y + k` after dividing by a positive constant, if the form is a difference.
    fn diff_form(l: &Lin) -> Option<(Atom, Atom, Rat)> {
        let mut it = l.0.iter();
        match (it.next(), it.next(), it.next()) {
            (Some((t, c)), None, _) => {
                if c.is_positive() {
                    Some((Some(*t), None, rdiv(&l.1, c)))
                } else {
                    Some((None, Some(*t), rdiv(&l.1, &-c)))
                }
            }
            (Some((t1, c1)), Some((t2, c2)), None) if radd(c1, c2).is_zero() => {
                if c1.is_positive() {
                    Some((Some(*t1), Some(*t2), rdiv(&l.1, c1)))
                } else {
                    Some((Some(*t2), Some(*t1), rdiv(&l.1, c2)))
                }
            }
            _ => None,
        }
    }

    fn atom_whole(&self, a: Atom, local: bool) -> bool {
        a.is_none_or(|t| self.whole(t, local))
    }

    /// Record `l <= 0` (or `< 0`).
    fn add_bound(&mut self, l: &Lin, strict: bool, global: bool) {
        let Some((x, y, k)) = Self::diff_form(l) else {
            return;
        };
        // x - y + k <= 0  ⇒  x - y <= -k
        let mut c = -k;
        let mut strict = strict;
        if self.atom_whole(x, true) && self.atom_whole(y, true) {
            c = if strict {
                rsub(&rat_ceil(&c), &rat(1))
            } else {
                rat_floor(&c)
            };
            strict = false;
        }
        // contradiction: a path x -> y (bounding y - x) that closes a negative cycle
        if let Some((d, ds)) = self.upper(y, x, true) {
            let total = radd(&d, &c);
            if total.is_negative() || (total.is_zero() && (ds || strict)) {
                self.push_fact(Fact::Contra, global);
            }
        }
        self.push_fact(Fact::Bound { x, y, c, strict }, global);
    }

    pub fn truth_fact(&self, t: TermId) -> Option<bool> {
        self.gtruth.get(&t).or_else(|| self.ltruth.get(&t)).copied()
    }

    /// What the prover reads of the term `t`, without copying its operands (a `Prim`'s are a
    /// vector: copying the term made one at each step of a proof).
    fn shape(&self, t: TermId) -> Shape {
        match &self.terms[t as usize] {
            Term::Select(a, b, c) => Shape::Select(*a, *b, *c),
            Term::Prim(op, a) => Shape::Prim(*op, [a.first().copied().unwrap_or(TermId::MAX), a.get(1).copied().unwrap_or(TermId::MAX)]),
            Term::Same(a, b) => Shape::Same(*a, *b),
            Term::KeyIn(m, k) => Shape::KeyIn(*m, k.clone()),
            Term::TagIs(r, k) => Shape::TagIs(*r, *k),
            _ => Shape::Other,
        }
    }

    /// Learns that `c` has this truth.
    pub fn learn(&mut self, c: TermId, truth: bool, global: bool) {
        if let Some(k) = self.term_const_bool(c) {
            if k != truth {
                self.push_fact(Fact::Contra, global);
            }
            return;
        }
        if let Some(prev) = self.truth_fact(c) {
            if prev != truth {
                self.push_fact(Fact::Contra, global);
            }
        }
        self.push_fact(Fact::Truth(c, truth), global);
        match self.shape(c) {
            // `a` itself, or its opposite, chosen as a Bool (`match a { true => false, _ => true }`)
            Shape::Select(a, t, f)
                if self.term_const_bool(t).is_some()
                    && self.term_const_bool(f).is_some()
                    && self.term_const_bool(t) != self.term_const_bool(f) =>
            {
                let same = self.term_const_bool(t) == Some(true);
                self.learn(a, if same { truth } else { !truth }, global);
            }
            Shape::Select(a, b, f) if self.term_const_bool(f) == Some(false) => {
                if truth {
                    self.learn(a, true, global);
                    self.learn(b, true, global);
                }
            }
            Shape::Select(a, t, b) if self.term_const_bool(t) == Some(true) => {
                if !truth {
                    self.learn(a, false, global);
                    self.learn(b, false, global);
                }
            }
            Shape::Prim(Op::Not, a) => self.learn(a[0], !truth, global),
            Shape::Prim(op @ (Op::Lt | Op::Le | Op::Eq), a)
                if self.is_exact(a[0]) && self.is_exact(a[1]) =>
            {
                let d = lin_add(&self.lin(a[0]), &self.lin(a[1]), &rat(-1));
                // (and of the numbers its casts view, the same numbers: what `match xs.len { 0
                // => …, _ => … }` learns of a cast of `xs.len` holds of `xs.len` itself)
                let plain = self.uncast_lin(&d);
                for (i, d) in std::iter::once(d).chain(plain).enumerate() {
                    let nd = lin_add(&(BTreeMap::new(), Rat::zero()), &d, &rat(-1));
                    match (op, truth) {
                        (Op::Lt, true) => self.add_bound(&d, true, global),
                        (Op::Lt, false) => self.add_bound(&nd, false, global),
                        (Op::Le, true) => self.add_bound(&d, false, global),
                        (Op::Le, false) => self.add_bound(&nd, true, global),
                        (_, true) => {
                            self.add_bound(&d, false, global);
                            self.add_bound(&nd, false, global);
                            if i == 0 {
                                self.push_fact(Fact::Same(a[0], a[1]), global);
                            }
                        }
                        (_, false) => {
                            if let Some((x, y, k)) = Self::diff_form(&d) {
                                self.push_fact(Fact::Apart(x, y, -k), global);
                            }
                        }
                    }
                }
            }
            // a Bool compared with `true` or `false` (`match x <= y { true => …, … }`): the Bool
            Shape::Prim(Op::Eq, a) if a.len() == 2 && self.term_const_bool(a[1]).is_some() => {
                let b = self.term_const_bool(a[1]).expect("just seen");
                if truth {
                    self.push_fact(Fact::Same(a[0], a[1]), global);
                }
                self.learn(a[0], b == truth, global);
            }
            Shape::Prim(Op::Eq, a) => {
                if truth {
                    self.push_fact(Fact::Same(a[0], a[1]), global);
                }
            }
            Shape::Same(a, b) => {
                if truth {
                    self.push_fact(Fact::Same(a, b), global);
                }
            }
            Shape::Prim(Op::IsWhole, a) => {
                if truth {
                    self.push_fact(Fact::Whole(a[0]), global);
                }
            }
            Shape::Prim(Op::Has, a) => {
                if let Term::Const(k) = self.terms[a[1] as usize].clone() {
                    self.push_fact(Fact::Key(a[0], k, truth), global);
                }
            }
            Shape::KeyIn(m, k) => self.push_fact(Fact::Key(m, k, truth), global),
            Shape::TagIs(r, k) => self.push_fact(Fact::Tag(r, k, truth), global),
            _ => {}
        }
    }

    pub fn tag_fact(&self, r: TermId, k: TagKey) -> Option<bool> {
        self.facts(true).find_map(|f| match f {
            Fact::Tag(x, kk, b) if *x == r && *kk == k => Some(*b),
            _ => None,
        })
    }
    /// Tags the facts say `r` does not have.
    pub fn excluded_tags(&self, r: TermId) -> Vec<TagKey> {
        self.facts(true)
            .filter_map(|f| match f {
                Fact::Tag(x, k, false) if *x == r => Some(*k),
                _ => None,
            })
            .collect()
    }
    pub fn key_fact(&self, r: TermId, k: &Value) -> Option<bool> {
        self.facts(true).find_map(|f| match f {
            Fact::Key(x, kk, b) if *x == r && kk == k => Some(*b),
            _ => None,
        })
    }

    fn same_class(&self, a: TermId, b: TermId) -> bool {
        if a == b {
            return true;
        }
        // (no fact says two terms are the same: most often so, and nothing is made)
        if !self.facts(true).any(|f| matches!(f, Fact::Same(..))) {
            return false;
        }
        let mut class: smallvec::SmallVec<[TermId; 8]> = smallvec::smallvec![a];
        let mut i = 0;
        while i < class.len() {
            let cur = class[i];
            for f in self.facts(true) {
                if let Fact::Same(x, y) = f {
                    let other = if *x == cur {
                        *y
                    } else if *y == cur {
                        *x
                    } else {
                        continue;
                    };
                    if other == b {
                        return true;
                    }
                    if !class.contains(&other) {
                        class.push(other);
                    }
                }
            }
            i += 1;
        }
        false
    }

    /// Verdict on `l <= 0`, `l < 0` or `l = 0`.
    fn prove_lin(&self, l: &Lin, goal: Op) -> V3 {
        let iv = self.lin_iv(l, true);
        let mut u: Option<(Rat, bool)> = iv.hi.map(|h| (h, false));
        let mut lo: Option<(Rat, bool)> = iv.lo.map(|x| (x, false));
        let better_u = |cur: &Option<(Rat, bool)>, new: (Rat, bool)| match cur {
            None => true,
            Some((c, s)) => new.0 < *c || (new.0 == *c && new.1 && !*s),
        };
        let mut apart = false;
        if let Some((x, y, k)) = Self::diff_form(l) {
            // l / pos = x - y + k
            if let Some((b, s)) = self.upper(x, y, true) {
                let cand = (radd(&b, &k), s);
                if better_u(&u, cand.clone()) {
                    u = Some(cand);
                }
            }
            if let Some((b, s)) = self.upper(y, x, true) {
                // y - x <= b  ⇒  x - y + k >= k - b
                let cand = (rsub(&k, &b), s);
                let better = match &lo {
                    None => true,
                    Some((c, cs)) => cand.0 > *c || (cand.0 == *c && cand.1 && !*cs),
                };
                if better {
                    lo = Some(cand);
                }
            }
            apart = self.facts(true).any(|f| match f {
                Fact::Apart(ax, ay, c) => {
                    (*ax == x && *ay == y && *c == -k.clone()) || (*ax == y && *ay == x && *c == k)
                }
                _ => false,
            });
            // note: diff_form divided by a positive constant, which preserves the sign of l
        } else if l.0.len() > 2 && l.0.len() <= 6 {
            // a difference of two of its atoms (`c * (x - y)`) bounded by the facts, and the
            // rest by its interval: `start + len - 1 - i` with `i < len` and `start >= 0`
            let atoms: Vec<(TermId, Rat)> = l.0.iter().map(|(t, c)| (*t, c.clone())).collect();
            for (i, (x, cx)) in atoms.iter().enumerate() {
                if !cx.is_positive() {
                    continue;
                }
                for (j, (y, cy)) in atoms.iter().enumerate() {
                    if i == j || !radd(cx, cy).is_zero() {
                        continue;
                    }
                    let mut rest = l.clone();
                    rest.0.remove(x);
                    rest.0.remove(y);
                    let riv = self.lin_iv(&rest, true);
                    if let (Some((b, s)), Some(rh)) = (self.upper(Some(*x), Some(*y), true), riv.hi.clone()) {
                        let cand = (radd(&rmul(cx, &b), &rh), s);
                        if better_u(&u, cand.clone()) {
                            u = Some(cand);
                        }
                    }
                    if let (Some((b, s)), Some(rl)) = (self.upper(Some(*y), Some(*x), true), riv.lo.clone()) {
                        // y - x <= b  ⇒  c * (x - y) >= -c * b
                        let cand = (rsub(&rl, &rmul(cx, &b)), s);
                        let better = match &lo {
                            None => true,
                            Some((c, cs)) => cand.0 > *c || (cand.0 == *c && cand.1 && !*cs),
                        };
                        if better {
                            lo = Some(cand);
                        }
                    }
                }
            }
        }
        let whole = is_whole(&l.1) && l.0.iter().all(|(t, c)| is_whole(c) && self.whole(*t, true));
        if whole {
            u = u.map(|(c, s)| {
                (
                    if s {
                        rsub(&rat_ceil(&c), &rat(1))
                    } else {
                        rat_floor(&c)
                    },
                    false,
                )
            });
            lo = lo.map(|(c, s)| {
                (
                    if s {
                        radd(&rat_floor(&c), &rat(1))
                    } else {
                        rat_ceil(&c)
                    },
                    false,
                )
            });
        }
        // a whole difference that is apart from its own bound moves one step inward
        if whole {
            if let Some((x, y, k)) = Self::diff_form(l) {
                let forbidden: Vec<Rat> = self
                    .facts(true)
                    .filter_map(|f| match f {
                        Fact::Apart(ax, ay, c) if *ax == x && *ay == y => Some(radd(c, &k)),
                        Fact::Apart(ax, ay, c) if *ax == y && *ay == x => Some(rsub(&k, c)),
                        _ => None,
                    })
                    .collect();
                for _ in 0..forbidden.len() {
                    if let Some((c, _)) = &mut u {
                        if forbidden.contains(c) {
                            *c -= rat(1);
                        }
                    }
                    if let Some((c, _)) = &mut lo {
                        if forbidden.contains(c) {
                            *c += rat(1);
                        }
                    }
                }
            }
        }
        let u_le0 = u.as_ref().is_some_and(|(c, _)| !c.is_positive());
        let u_lt0 = u
            .as_ref()
            .is_some_and(|(c, s)| c.is_negative() || (c.is_zero() && *s));
        let l_ge0 = lo.as_ref().is_some_and(|(c, _)| !c.is_negative());
        let l_gt0 = lo
            .as_ref()
            .is_some_and(|(c, s)| c.is_positive() || (c.is_zero() && *s));
        match goal {
            Op::Le => {
                if u_le0 {
                    V3::Yes
                } else if l_gt0 {
                    V3::No
                } else {
                    V3::Unknown
                }
            }
            Op::Lt => {
                if u_lt0 {
                    V3::Yes
                } else if l_ge0 {
                    V3::No
                } else {
                    V3::Unknown
                }
            }
            _ => {
                if u_le0 && l_ge0 && !u_lt0 && !l_gt0 {
                    V3::Yes
                } else if u_lt0 || l_gt0 || apart {
                    V3::No
                } else {
                    V3::Unknown
                }
            }
        }
    }

    /// Whether `g` holds, given the facts.
    pub fn prove(&mut self, g: TermId) -> V3 {
        // with no local facts, an answer depends only on the global facts, which only grow;
        // so does it with local facts the proof of `g` never reads (`facts_apart_from`): a
        // chain of choices proved one link at a time (`fit_select`), each link proved under
        // what the link before it chose, finds the links before it proved
        if self.lfacts.is_empty() || self.facts_apart_from(g) {
            if self.prove_memo_at != self.gfacts.len() {
                self.prove_memo.clear();
                self.prove_memo_at = self.gfacts.len();
            }
            if let Some(v) = self.prove_memo.get(&g) {
                return *v;
            }
            let v = self.prove_inner(g);
            if self.prove_memo_at == self.gfacts.len() {
                self.prove_memo.insert(g, v);
            }
            return v;
        }
        self.prove_inner(g)
    }

    /// Whether the proof of `g` reads none of the local facts, so that it proves what it
    /// proves with none: each is that some term holds (or does not), and that term is not
    /// a part of `g`. (The proof reads the facts other than truths by walking them all, a
    /// contradiction by its flag, and a truth by its term, looked up only for `g` and its
    /// parts, `truth_fact`; a term's parts are made before it, so a term made after `g` is
    /// none of them, and a walk down `g` need not go below the oldest term asked about.)
    fn facts_apart_from(&mut self, g: TermId) -> bool {
        if self.lcontra.is_some() {
            return false;
        }
        let mut asked = std::mem::take(&mut self.apart_asked);
        asked.clear();
        let mut apart = true;
        for f in &self.lfacts {
            match f {
                Fact::Truth(t, _) if *t > g => {}
                Fact::Truth(t, _) if *t < g => asked.push(*t),
                _ => {
                    apart = false;
                    break;
                }
            }
        }
        if apart && !asked.is_empty() {
            let oldest = *asked.iter().min().expect("one");
            let mut stack = std::mem::take(&mut self.apart_stack);
            let mut seen = std::mem::take(&mut self.apart_seen);
            stack.clear();
            seen.clear();
            stack.push(g);
            // (a walk that goes on long is taken as finding one: the proof then reads the
            // facts as it always has)
            let mut left = 256usize;
            'walk: while let Some(x) = stack.pop() {
                for k in self.parts_of(x) {
                    if k < oldest || !seen.insert(k) {
                        continue;
                    }
                    if asked.contains(&k) || left == 0 {
                        apart = false;
                        break 'walk;
                    }
                    left -= 1;
                    stack.push(k);
                }
            }
            self.apart_stack = stack;
            self.apart_seen = seen;
        }
        self.apart_asked = asked;
        apart
    }

    /// The terms `t` is made of, without making a vector.
    fn parts_of(&self, t: TermId) -> smallvec::SmallVec<[TermId; 4]> {
        match &self.terms[t as usize] {
            Term::Port(_) | Term::Param(..) | Term::Sym(_) | Term::Const(_) => smallvec::SmallVec::new(),
            Term::Prim(_, a) | Term::Extern(_, a) | Term::Call(_, a) | Term::Each(_, _, a) => a.iter().copied().collect(),
            Term::Select(a, b, c) => smallvec::smallvec![*a, *b, *c],
            Term::Same(a, b) => smallvec::smallvec![*a, *b],
            Term::TagIs(a, _) | Term::KeyIn(a, _) | Term::Field(a, _) | Term::Cast(a) => smallvec::smallvec![*a],
            Term::MkRecord(es) => es.iter().map(|e| e.1).collect(),
        }
    }

    fn prove_inner(&mut self, g: TermId) -> V3 {
        if self.contradictory() {
            return V3::Yes;
        }
        if let Some(b) = self.term_const_bool(g) {
            return V3::from_bool(b);
        }
        if let Some(b) = self.truth_fact(g) {
            return V3::from_bool(b);
        }
        match self.shape(g) {
            Shape::Select(a, b, f) if self.term_const_bool(f) == Some(false) => {
                let pa = self.prove(a);
                if pa == V3::No {
                    return V3::No;
                }
                let m = self.mark();
                self.learn(a, true, false);
                let pb = self.prove(b);
                self.reset(m);
                pa.and(pb)
            }
            Shape::Select(a, t, b) if self.term_const_bool(t) == Some(true) => {
                let (pa, pb) = (self.prove(a), self.prove(b));
                if pa == V3::Yes || pb == V3::Yes {
                    V3::Yes
                } else if pa == V3::No && pb == V3::No {
                    V3::No
                } else {
                    V3::Unknown
                }
            }
            Shape::Select(c, a, b) => match self.prove(c) {
                V3::Yes => self.prove(a),
                V3::No => self.prove(b),
                V3::Unknown => {
                    let m = self.mark();
                    self.learn(c, true, false);
                    let pa = self.prove(a);
                    self.reset(m);
                    self.learn(c, false, false);
                    let pb = self.prove(b);
                    self.reset(m);
                    if pa == pb {
                        pa
                    } else {
                        V3::Unknown
                    }
                }
            },
            Shape::Prim(Op::Not, a) => self.prove(a[0]).not(),
            Shape::Prim(op @ (Op::Lt | Op::Le | Op::Eq), a)
                if self.is_exact(a[0]) && self.is_exact(a[1]) =>
            {
                let d = lin_add(&self.lin(a[0]), &self.lin(a[1]), &rat(-1));
                let r = self.prove_lin(&d, op);
                // a number seen through a narrower set (`k` of `match i { 0 => …, k => … }`, a
                // cast of `i`) is that number: where the facts are about the number, asked of it
                if r == V3::Unknown {
                    if let Some(plain) = self.uncast_lin(&d) {
                        return self.prove_lin(&plain, op);
                    }
                }
                r
            }
            Shape::Prim(Op::Eq, a) => self.prove_same(a[0], a[1], true),
            Shape::Same(a, b) => self.prove_same(a, b, false),
            Shape::Prim(Op::IsWhole, a) => {
                if self.whole(a[0], true) {
                    V3::Yes
                } else if matches!(&self.terms[a[0] as usize], Term::Const(Value::Num(r)) if !is_whole(r))
                {
                    V3::No
                } else {
                    V3::Unknown
                }
            }
            Shape::Prim(Op::Has, a) => match self.terms[a[1] as usize].clone() {
                Term::Const(k) => self.prove_key(a[0], &k),
                _ => V3::Unknown,
            },
            Shape::KeyIn(m, k) => self.prove_key(m, &k),
            Shape::TagIs(r, k) => self.prove_tag(r, k),
            _ => V3::Unknown,
        }
    }

    fn prove_same(&mut self, a: TermId, b: TermId, float_eq: bool) -> V3 {
        use crate::types::{num_kind, tag_set, NumKind};
        let (da, db) = (
            self.term_desc[a as usize].clone(),
            self.term_desc[b as usize].clone(),
        );
        if float_eq && matches!(num_kind(&da), Some(NumKind::F64 | NumKind::F32)) {
            return V3::Unknown;
        }
        if self.same_class(a, b) {
            return V3::Yes;
        }
        if let (Term::Const(x), Term::Const(y)) = (&self.terms[a as usize], &self.terms[b as usize])
        {
            return V3::from_bool(x == y);
        }
        if self.is_exact(a) && self.is_exact(b) {
            let d = lin_add(&self.lin(a), &self.lin(b), &rat(-1));
            return self.prove_lin(&d, Op::Eq);
        }
        if let (Some(x), Some(y)) = (tag_set(&da), tag_set(&db)) {
            if x.is_disjoint(&y) {
                return V3::No;
            }
        }
        // a constant compared with a term whose tags the facts exclude
        for (t, c) in [(a, b), (b, a)] {
            if let Term::Const(v) = &self.terms[c as usize] {
                if let Some(k) = crate::types::value_tag(v) {
                    if self.tag_fact(t, k) == Some(false) {
                        return V3::No;
                    }
                }
            }
        }
        V3::Unknown
    }

    pub fn prove_key(&mut self, m: TermId, k: &Value) -> V3 {
        if let Some(b) = self.key_fact(m, k) {
            return V3::from_bool(b);
        }
        match &*self.term_desc[m as usize] {
            Desc::MapT(mt) => match mt.entries.get(k) {
                Some((true, _)) => V3::Yes,
                Some((false, _)) => V3::Unknown,
                None => {
                    if mt.closed && mt.pairs.is_empty() {
                        V3::No
                    } else {
                        V3::Unknown
                    }
                }
            },
            _ => V3::Unknown,
        }
    }

    pub fn prove_tag(&mut self, r: TermId, k: TagKey) -> V3 {
        if let Some(b) = self.tag_fact(r, k) {
            return V3::from_bool(b);
        }
        if matches!(k, TagKey::Alt(_)) {
            return V3::Unknown;
        }
        match crate::types::tag_set(&self.term_desc[r as usize]) {
            Some(set) => {
                let excluded = self.excluded_tags(r);
                let left: Vec<_> = set.iter().filter(|t| !excluded.contains(t)).collect();
                if !set.contains(&k) {
                    V3::No
                } else if left.len() == 1 && *left[0] == k {
                    V3::Yes
                } else {
                    V3::Unknown
                }
            }
            None => V3::Unknown,
        }
    }
}

/// A term as the prover reads it (`shape`): a `Prim` by its first two operands, all it reads.
enum Shape {
    Select(TermId, TermId, TermId),
    Prim(Op, [TermId; 2]),
    Same(TermId, TermId),
    KeyIn(TermId, Value),
    TagIs(TermId, TagKey),
    Other,
}

pub fn sized_iv(bits: u32, signed: bool) -> Iv {
    if signed {
        Iv {
            lo: Some(-pow2(bits - 1)),
            hi: Some(rsub(&pow2(bits - 1), &rat(1))),
        }
    } else {
        Iv {
            lo: Some(rat(0)),
            hi: Some(rsub(&pow2(bits), &rat(1))),
        }
    }
}

// ---------------------------------------------------------------- exact numbers that are not whole

/// How large the integers of an exact number that may not be whole can be: the numerator and
/// the denominator in lowest terms, and every integer the work that makes it reaches
/// (`num-rational`'s `+` goes through the least common multiple of the denominators, `*` and
/// `/` through the products of the parts). A `Ratio` whose integers hold `work` makes the
/// value without overflowing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RatBound {
    pub num: num_bigint::BigInt,
    pub den: num_bigint::BigInt,
    pub work: num_bigint::BigInt,
}

/// Whether a term of this type may be an exact number that is not whole.
pub fn may_be_fraction(d: &Desc) -> bool {
    match d {
        Desc::Rational => true,
        Desc::Range { whole, .. } => !whole,
        Desc::Single(Value::Num(r)) => !is_whole(r),
        Desc::Union(ms) => {
            crate::types::num_kind(d) == Some(crate::types::NumKind::Exact)
                && ms.iter().any(|m| may_be_fraction(m))
        }
        _ => false,
    }
}

impl Cx {
    /// The bound of an exact term (`None`: nothing bounds it), kept.
    pub fn rat_bound(&mut self, t: TermId) -> Option<RatBound> {
        if let Some(b) = self.rat_bounds.get(&t) {
            return b.clone();
        }
        let b = self.rat_bound_uncached(t);
        self.rat_bounds.insert(t, b.clone());
        b
    }

    fn rat_bound_uncached(&mut self, t: TermId) -> Option<RatBound> {
        use num_bigint::BigInt;
        let abs_ceil = |r: &Rat| -> BigInt { rat_ceil(&r.abs()).to_integer() };
        let iv = self.interval(t, false);
        let value_max = iv.abs_max();
        if self.whole(t, false) {
            let n = abs_ceil(&value_max?);
            return Some(RatBound {
                num: n.clone(),
                den: BigInt::from(1),
                work: n,
            });
        }
        let max = |xs: &[&BigInt]| -> BigInt { xs.iter().map(|x| (*x).clone()).max().unwrap() };
        match self.terms[t as usize].clone() {
            Term::Const(Value::Num(r)) => {
                let (n, d) = (r.numer().abs(), r.denom().clone());
                Some(RatBound {
                    work: max(&[&n, &d]),
                    num: n,
                    den: d,
                })
            }
            Term::Prim(op, a) => match op {
                Op::Add | Op::Sub => {
                    let (x, y) = (self.rat_bound(a[0])?, self.rat_bound(a[1])?);
                    let den = &x.den * &y.den;
                    // |a| <= its numerator, since its denominator is at least 1
                    let vx = self.interval(a[0], false).abs_max().map(|v| abs_ceil(&v));
                    let vy = self.interval(a[1], false).abs_max().map(|v| abs_ceil(&v));
                    let (vx, vy) = (vx.unwrap_or(x.num.clone()), vy.unwrap_or(y.num.clone()));
                    let sum = (&vx + &vy) * &den;
                    let num = match &value_max {
                        Some(v) => abs_ceil(v) * &den,
                        None => sum.clone(),
                    };
                    Some(RatBound {
                        work: max(&[&x.work, &y.work, &sum, &den, &num]),
                        num,
                        den,
                    })
                }
                Op::Mul => {
                    let (x, y) = (self.rat_bound(a[0])?, self.rat_bound(a[1])?);
                    let (num, den) = (&x.num * &y.num, &x.den * &y.den);
                    Some(RatBound {
                        work: max(&[&x.work, &y.work, &num, &den]),
                        num,
                        den,
                    })
                }
                Op::Div => {
                    let (x, y) = (self.rat_bound(a[0])?, self.rat_bound(a[1])?);
                    let (num, den) = (&x.num * &y.den, &x.den * &y.num);
                    Some(RatBound {
                        work: max(&[&x.work, &y.work, &num, &den]),
                        num,
                        den,
                    })
                }
                Op::Neg | Op::Abs => self.rat_bound(a[0]),
                _ => None,
            },
            Term::Select(_, x, y) => {
                let (x, y) = (self.rat_bound(x)?, self.rat_bound(y)?);
                Some(RatBound {
                    num: x.num.max(y.num),
                    den: x.den.max(y.den),
                    work: x.work.max(y.work),
                })
            }
            Term::Cast(r) if self.is_exact(r) => self.rat_bound(r),
            _ => match &*self.term_desc[t as usize] {
                Desc::Single(Value::Num(r)) => {
                    let (n, d) = (r.numer().abs(), r.denom().clone());
                    Some(RatBound {
                        work: max(&[&n, &d]),
                        num: n,
                        den: d,
                    })
                }
                _ => None,
            },
        }
    }

    /// Notes a new term that may be an exact number that is not whole: its type needs integers
    /// as large as its bound's `work`.
    pub fn note_fraction(&mut self, t: TermId) {
        let need = self.rat_bound(t).map(|b| b.work);
        let d = self.term_desc[t as usize].clone();
        let merged = match self.rat_work.get(&d) {
            None => need,
            Some(None) => None,
            Some(Some(old)) => need.map(|n| n.max(old.clone())),
        };
        if self.rat_work.get(&d) != Some(&merged) {
            self.rat_work.insert(d.clone(), merged);
            // the Rust forms are worked out again (a choice that holds this type may change too)
            self.repr_memo.clear();
            self.repr_none.clear();
        }
    }
}
