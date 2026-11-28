//! Sets of exact numbers, kept in one canonical form (book: "Narrowing", "Patterns").
//!
//! A set of exact numbers is a sorted list of intervals (`std::ops::Bound` at each end) and
//! a *step*: either every number in the intervals (`Step::All`), or only those that leave
//! one of some remainders when divided by a modulus (`Step::Every`). The whole numbers are
//! `Every { m: 1, res: [0] }`; the even ones `Every { m: 2, res: [0] }`.
//!
//! Every set has exactly one form, so two sets are the same set when their forms are equal
//! (`==` on the data), and the forms are shared (`intern`): `Int: >= 0: <= 255`,
//! `in 0..=255` and `UInt8` are one object. The form is canonical by these rules:
//!
//! - intervals are not empty, sorted, and apart: two intervals whose gap holds no member
//!   are one;
//! - with a step, each finite end is a member of the set, and included;
//! - the step has the smallest period that gives the same members;
//! - a set with finitely many members, few enough to list (`LISTED`), is written by its
//!   points: one point is `All` over `[p, p]`; more are `Every` with the greatest step that
//!   all the differences between them are whole multiples of;
//! - the empty set is no intervals with the step `All`.
//!
//! `:` is `meet`, `|` is `join`. Each answers exactly, or says it cannot keep the answer in
//! this form (`None`: a step with too many remainders, or a union of two different steps);
//! the caller then keeps the two sets side by side as before.

use crate::value::Rat;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Bound::{self, Excluded, Included, Unbounded};
use std::rc::Rc;

/// One interval: its lower end and its upper end.
pub type Iv = (Bound<Rat>, Bound<Rat>);

/// Which numbers in the intervals are members.
#[derive(Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Step {
    /// All of them.
    All,
    /// Those `x` whose `x - m * floor(x / m)` (in `0..m`) is one of `res`: `m > 0`, `res`
    /// sorted, not empty, each in `0..m`.
    Every { m: Rat, res: Vec<Rat> },
}

/// A set of exact numbers in canonical form (see the module's text).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct NumSet {
    pub ivs: Vec<Iv>,
    pub step: Step,
}

/// A set with at most this many members, all of them in bounded intervals, is written by
/// its points (so that a set listed member by member and the same set written with a step
/// are one form).
const LISTED: usize = 64;
/// The most remainders a step may have; a meet that needs more is not kept in this form.
const MOST_RES: usize = 4096;

fn r(n: i64) -> Rat {
    Rat::from_integer(BigInt::from(n))
}

/// `x - m * floor(x / m)`: the remainder of `x` in `0..m`, for `m > 0`.
pub fn floor_mod(x: &Rat, m: &Rat) -> Rat {
    x - m * (x / m).floor()
}

/// The greatest rational that both are whole multiples of (both `> 0`).
fn gcd_rat(a: &Rat, b: &Rat) -> Rat {
    let num = (a.numer() * b.denom()).gcd(&(b.numer() * a.denom()));
    Rat::new(num, a.denom() * b.denom())
}

/// The least rational that is a whole multiple of both (both `> 0`).
fn lcm_rat(a: &Rat, b: &Rat) -> Rat {
    a * b / gcd_rat(a, b)
}

fn val(b: &Bound<Rat>) -> Option<&Rat> {
    match b {
        Included(x) | Excluded(x) => Some(x),
        Unbounded => None,
    }
}

/// The tighter of two lower ends.
fn max_lo(a: &Bound<Rat>, b: &Bound<Rat>) -> Bound<Rat> {
    match (a, b) {
        (Unbounded, x) | (x, Unbounded) => x.clone(),
        _ => {
            let (x, y) = (val(a).unwrap(), val(b).unwrap());
            if x > y || (x == y && matches!(a, Excluded(_))) {
                a.clone()
            } else {
                b.clone()
            }
        }
    }
}

/// The tighter of two upper ends.
fn min_hi(a: &Bound<Rat>, b: &Bound<Rat>) -> Bound<Rat> {
    match (a, b) {
        (Unbounded, x) | (x, Unbounded) => x.clone(),
        _ => {
            let (x, y) = (val(a).unwrap(), val(b).unwrap());
            if x < y || (x == y && matches!(a, Excluded(_))) {
                a.clone()
            } else {
                b.clone()
            }
        }
    }
}

/// The looser of two upper ends.
fn max_hi(a: &Bound<Rat>, b: &Bound<Rat>) -> Bound<Rat> {
    if min_hi(a, b) == *a {
        b.clone()
    } else {
        a.clone()
    }
}

/// Whether an interval holds any number.
fn iv_nonempty(lo: &Bound<Rat>, hi: &Bound<Rat>) -> bool {
    match (lo, hi) {
        (Unbounded, _) | (_, Unbounded) => true,
        (Included(a), Included(b)) => a <= b,
        _ => val(lo).unwrap() < val(hi).unwrap(),
    }
}

fn iv_contains(iv: &Iv, x: &Rat) -> bool {
    let lo_ok = match &iv.0 {
        Unbounded => true,
        Included(a) => x >= a,
        Excluded(a) => x > a,
    };
    let hi_ok = match &iv.1 {
        Unbounded => true,
        Included(b) => x <= b,
        Excluded(b) => x < b,
    };
    lo_ok && hi_ok
}

/// Lower ends in order: `Unbounded` first, and at one value `Included` first.
fn lo_key(b: &Bound<Rat>) -> (u8, Option<Rat>, u8) {
    match b {
        Unbounded => (0, None, 0),
        Included(x) => (1, Some(x.clone()), 0),
        Excluded(x) => (1, Some(x.clone()), 1),
    }
}

impl Step {
    pub fn whole() -> Step {
        Step::Every {
            m: Rat::one(),
            res: vec![Rat::zero()],
        }
    }
    fn has(&self, x: &Rat) -> bool {
        match self {
            Step::All => true,
            Step::Every { m, res } => res.binary_search(&floor_mod(x, m)).is_ok(),
        }
    }
    /// The least member `>= x` (`> x` when `strict`).
    fn next(&self, x: &Rat, strict: bool) -> Rat {
        match self {
            Step::All => x.clone(),
            Step::Every { m, res } => res
                .iter()
                .map(|r0| {
                    let k = ((x - r0) / m).ceil();
                    let mut y = r0 + m * k;
                    if strict && &y == x {
                        y += m;
                    }
                    y
                })
                .min()
                .unwrap(),
        }
    }
    /// The greatest member `<= x` (`< x` when `strict`).
    fn prev(&self, x: &Rat, strict: bool) -> Rat {
        match self {
            Step::All => x.clone(),
            Step::Every { m, res } => res
                .iter()
                .map(|r0| {
                    let k = ((x - r0) / m).floor();
                    let mut y = r0 + m * k;
                    if strict && &y == x {
                        y -= m;
                    }
                    y
                })
                .max()
                .unwrap(),
        }
    }
    /// The same members with the smallest period.
    fn reduced(self) -> Step {
        let Step::Every { m, res } = self else {
            return Step::All;
        };
        let n = res.len();
        let mut best: Option<(Rat, Vec<Rat>)> = None;
        for k in (2..=n).rev() {
            if n % k != 0 {
                continue;
            }
            let p = &m / r(k as i64);
            let shifted: HashSet<&Rat> = res.iter().collect();
            if res
                .iter()
                .all(|x| shifted.contains(&floor_mod(&(x + &p), &m)))
            {
                let mut rs: Vec<Rat> = res.iter().map(|x| floor_mod(x, &p)).collect();
                rs.sort();
                rs.dedup();
                best = Some((p, rs));
                break;
            }
        }
        match best {
            Some((m, res)) => Step::Every { m, res }.reduced(),
            None => Step::Every { m, res },
        }
    }
    /// The members of both steps, or `None` when that needs more than `MOST_RES`
    /// remainders.
    fn meet(&self, o: &Step) -> Option<Step> {
        match (self, o) {
            (Step::All, x) | (x, Step::All) => Some(x.clone()),
            (Step::Every { m: m1, res: r1 }, Step::Every { m: m2, res: r2 }) => {
                let l = lcm_rat(m1, m2);
                let k = (&l / m1).to_integer().to_usize()?;
                if k.saturating_mul(r1.len()) > MOST_RES * 4 {
                    return None;
                }
                let mut res = Vec::new();
                for a in r1 {
                    for i in 0..k {
                        let x = a + m1 * r(i as i64);
                        if r2.binary_search(&floor_mod(&x, m2)).is_ok() {
                            res.push(floor_mod(&x, &l));
                        }
                    }
                }
                if res.len() > MOST_RES {
                    return None;
                }
                res.sort();
                res.dedup();
                if res.is_empty() {
                    // no number is in both: the caller sees an empty step
                    return Some(Step::Every { m: l, res });
                }
                Some(Step::Every { m: l, res }.reduced())
            }
        }
    }
    /// Whether every member of this step is whole.
    pub fn is_whole(&self) -> bool {
        match self {
            Step::All => false,
            Step::Every { m, res } => m.is_integer() && res.iter().all(|x| x.is_integer()),
        }
    }
}

impl NumSet {
    /// The empty set.
    pub fn empty() -> NumSet {
        NumSet {
            ivs: vec![],
            step: Step::All,
        }
    }
    /// Every exact number: `Rational`.
    pub fn all() -> NumSet {
        NumSet {
            ivs: vec![(Unbounded, Unbounded)],
            step: Step::All,
        }
    }
    /// The whole numbers.
    pub fn whole() -> NumSet {
        NumSet::new(vec![(Unbounded, Unbounded)], Step::whole())
    }
    /// One number.
    pub fn point(x: Rat) -> NumSet {
        NumSet {
            ivs: vec![(Included(x.clone()), Included(x))],
            step: Step::All,
        }
    }
    /// The numbers between two ends.
    pub fn interval(lo: Bound<Rat>, hi: Bound<Rat>) -> NumSet {
        NumSet::new(vec![(lo, hi)], Step::All)
    }
    /// A range as the residual layer writes it: closed ends, whole numbers or not.
    pub fn range(lo: Option<Rat>, hi: Option<Rat>, whole: bool) -> NumSet {
        let b = |x: Option<Rat>| x.map(Included).unwrap_or(Unbounded);
        NumSet::new(
            vec![(b(lo), b(hi))],
            if whole { Step::whole() } else { Step::All },
        )
    }
    /// The numbers `x` with `x % m == rem` (Rust's `%`: what is left after taking whole
    /// `m`s away toward zero, signed as `x`), for `m != 0`.
    pub fn remainder(m: &Rat, rem: &Rat) -> NumSet {
        let m = m.abs();
        if m.is_zero() || rem.abs() >= m {
            return NumSet::empty();
        }
        let step = Step::Every {
            m: m.clone(),
            res: vec![floor_mod(rem, &m)],
        };
        let side = if rem.is_zero() {
            (Unbounded, Unbounded)
        } else if rem.is_positive() {
            (Excluded(Rat::zero()), Unbounded)
        } else {
            (Unbounded, Excluded(Rat::zero()))
        };
        NumSet::new(vec![side], step)
    }
    /// The numbers that compare so with `x` (`!=` is two intervals).
    pub fn compared(op: graph_syntax::book::Compare, x: Rat) -> NumSet {
        use graph_syntax::book::Compare as C;
        match op {
            C::Eq => NumSet::point(x),
            C::Ne => NumSet::new(
                vec![(Unbounded, Excluded(x.clone())), (Excluded(x), Unbounded)],
                Step::All,
            ),
            C::Lt => NumSet::interval(Unbounded, Excluded(x)),
            C::Le => NumSet::interval(Unbounded, Included(x)),
            C::Gt => NumSet::interval(Excluded(x), Unbounded),
            C::Ge => NumSet::interval(Included(x), Unbounded),
        }
    }
    /// The set of these points.
    pub fn points(mut ps: Vec<Rat>) -> NumSet {
        ps.sort();
        ps.dedup();
        match ps.len() {
            0 => NumSet::empty(),
            1 => NumSet::point(ps.pop().unwrap()),
            _ => {
                let mut g = &ps[1] - &ps[0];
                for w in ps.windows(2).skip(1) {
                    g = gcd_rat(&g, &(&w[1] - &w[0]));
                }
                let step = Step::Every {
                    m: g.clone(),
                    res: vec![floor_mod(&ps[0], &g)],
                };
                let mut ivs: Vec<Iv> = Vec::new();
                let mut start = ps[0].clone();
                for w in ps.windows(2) {
                    if &w[1] - &w[0] != g {
                        ivs.push((Included(start), Included(w[0].clone())));
                        start = w[1].clone();
                    }
                }
                ivs.push((Included(start), Included(ps.last().unwrap().clone())));
                NumSet { ivs, step }
            }
        }
    }

    /// The canonical form of intervals with a step.
    pub fn new(ivs: Vec<Iv>, step: Step) -> NumSet {
        if let Step::Every { res, .. } = &step {
            if res.is_empty() {
                return NumSet::empty();
            }
        }
        let step = step.reduced();
        // each end a member, included
        let mut ivs: Vec<Iv> = ivs
            .into_iter()
            .filter_map(|(lo, hi)| {
                if !iv_nonempty(&lo, &hi) {
                    return None;
                }
                if step == Step::All {
                    return Some((lo, hi));
                }
                let lo = match lo {
                    Unbounded => Unbounded,
                    Included(x) => Included(step.next(&x, false)),
                    Excluded(x) => Included(step.next(&x, true)),
                };
                let hi = match hi {
                    Unbounded => Unbounded,
                    Included(x) => Included(step.prev(&x, false)),
                    Excluded(x) => Included(step.prev(&x, true)),
                };
                iv_nonempty(&lo, &hi).then_some((lo, hi))
            })
            .collect();
        ivs.sort_by_key(|a| lo_key(&a.0));
        // merge where no member lies between
        let mut out: Vec<Iv> = Vec::new();
        for iv in ivs {
            if let Some(cur) = out.last_mut() {
                let joins = match (&cur.1, &iv.0) {
                    (Unbounded, _) | (_, Unbounded) => true,
                    (h, l) => {
                        let (hv, lv) = (val(h).unwrap(), val(l).unwrap());
                        if step == Step::All {
                            lv < hv
                                || (lv == hv
                                    && (matches!(h, Included(_)) || matches!(l, Included(_))))
                        } else {
                            step.next(hv, true) >= *lv
                        }
                    }
                };
                if joins {
                    cur.1 = max_hi(&cur.1, &iv.1);
                    continue;
                }
            }
            out.push(iv);
        }
        let set = NumSet { ivs: out, step };
        // few enough members to list: written by its points
        if let Some(ps) = set.members(LISTED) {
            let all_points = set.step == Step::All
                && set
                    .ivs
                    .iter()
                    .all(|(l, h)| matches!((l, h), (Included(a), Included(b)) if a == b));
            if set.step != Step::All || all_points {
                let p = NumSet::points(ps);
                if p != set {
                    return p;
                }
            }
        }
        set
    }

    /// The members, when there are at most `most` (and the set is not continuous).
    pub fn members(&self, most: usize) -> Option<Vec<Rat>> {
        let mut out = Vec::new();
        for (lo, hi) in &self.ivs {
            let (Some(a), Some(b)) = (val(lo), val(hi)) else {
                return None;
            };
            match &self.step {
                Step::All => {
                    if a != b {
                        return None;
                    }
                    out.push(a.clone());
                }
                Step::Every { m, res } => {
                    // Counted before they are listed: the members of `[a, b]` leaving the
                    // remainder `r0` are `r0 + m * k` for the whole `k` from `k_lo` to
                    // `k_hi`. (Listing up to `most + 1` members one `next` at a time, to
                    // find there were too many, took a seventh of the compiler's time.)
                    let start = out.len();
                    for r0 in res {
                        let k_lo = ((a - r0) / m).ceil().to_integer();
                        let k_hi = ((b - r0) / m).floor().to_integer();
                        if k_hi < k_lo {
                            continue;
                        }
                        let n = (&k_hi - &k_lo + 1u32).to_usize()?;
                        if n > most || out.len() + n > most {
                            return None;
                        }
                        let mut y = r0 + m * Rat::from_integer(k_lo);
                        for _ in 0..n {
                            let next = &y + m;
                            out.push(y);
                            y = next;
                        }
                    }
                    out[start..].sort();
                }
            }
            if out.len() > most {
                return None;
            }
        }
        Some(out)
    }

    pub fn is_empty(&self) -> bool {
        self.ivs.is_empty()
    }
    /// The one member, when there is exactly one.
    pub fn single(&self) -> Option<&Rat> {
        match self.ivs.as_slice() {
            [(Included(a), Included(b))] if a == b => Some(a),
            _ => None,
        }
    }
    pub fn contains(&self, x: &Rat) -> bool {
        self.step.has(x) && self.ivs.iter().any(|iv| iv_contains(iv, x))
    }
    /// Whether every member is a whole number.
    pub fn is_whole(&self) -> bool {
        self.step.is_whole()
            || (self.step == Step::All
                && self.ivs.iter().all(|(l, h)| {
                    matches!((l, h), (Included(a), Included(b)) if a == b && a.is_integer())
                }))
    }
    /// The least and greatest member, when there are ones (the hull's ends, for an open
    /// end the number it does not reach), and whether every member is whole: what the
    /// residual layer keeps (`Desc::Range`).
    pub fn hull(&self) -> (Option<Rat>, Option<Rat>, bool) {
        let lo = self.ivs.first().and_then(|iv| val(&iv.0).cloned());
        let hi = self.ivs.last().and_then(|iv| val(&iv.1).cloned());
        (lo, hi, self.is_whole())
    }
    /// The ends of the one interval, when the set is one interval with nothing left out
    /// inside it (every number, or every whole number, between them).
    pub fn one_interval(&self) -> Option<(&Bound<Rat>, &Bound<Rat>, bool)> {
        match (self.ivs.as_slice(), &self.step) {
            ([(l, h)], Step::All) => Some((l, h, false)),
            ([(l, h)], s) if *s == Step::whole() => Some((l, h, true)),
            _ => None,
        }
    }

    /// `self: o`: what is in both, or `None` when the step it needs has too many
    /// remainders.
    pub fn meet(&self, o: &NumSet) -> Option<NumSet> {
        if self.is_empty() || o.is_empty() {
            return Some(NumSet::empty());
        }
        let step = self.step.meet(&o.step)?;
        let mut ivs = Vec::new();
        for a in &self.ivs {
            for b in &o.ivs {
                let lo = max_lo(&a.0, &b.0);
                let hi = min_hi(&a.1, &b.1);
                if iv_nonempty(&lo, &hi) {
                    ivs.push((lo, hi));
                }
            }
        }
        Some(NumSet::new(ivs, step))
    }

    /// `self | o`: what is in either, or `None` when it cannot be written with one step.
    pub fn join(&self, o: &NumSet) -> Option<NumSet> {
        if self.is_empty() {
            return Some(o.clone());
        }
        if o.is_empty() || self == o {
            return Some(self.clone());
        }
        if self.step == o.step {
            let mut ivs = self.ivs.clone();
            ivs.extend(o.ivs.iter().cloned());
            return Some(NumSet::new(ivs, self.step.clone()));
        }
        // one inside the other
        if self.subset(o) == Some(true) {
            return Some(o.clone());
        }
        if o.subset(self) == Some(true) {
            return Some(self.clone());
        }
        // a few points with a set of every number: the points are intervals of their own
        for (a, b) in [(self, o), (o, self)] {
            if a.step == Step::All {
                if let Some(ps) = b.members(LISTED) {
                    let mut ivs = a.ivs.clone();
                    ivs.extend(ps.into_iter().map(|p| (Included(p.clone()), Included(p))));
                    return Some(NumSet::new(ivs, Step::All));
                }
            }
        }
        // two sets of few members: their points
        if let (Some(mut x), Some(y)) = (self.members(LISTED), o.members(LISTED)) {
            x.extend(y);
            return Some(NumSet::points(x));
        }
        // two steps whose intervals are the same: the remainders of both
        if self.ivs == o.ivs {
            if let (Step::Every { m: m1, res: r1 }, Step::Every { m: m2, res: r2 }) =
                (&self.step, &o.step)
            {
                let l = lcm_rat(m1, m2);
                let mut res = Vec::new();
                for (m, rs) in [(m1, r1), (m2, r2)] {
                    let k = (&l / m).to_integer().to_usize()?;
                    if k.saturating_mul(rs.len()) > MOST_RES {
                        return None;
                    }
                    for a in rs {
                        for i in 0..k {
                            res.push(floor_mod(&(a + m * r(i as i64)), &l));
                        }
                    }
                }
                res.sort();
                res.dedup();
                return Some(NumSet::new(self.ivs.clone(), Step::Every { m: l, res }));
            }
        }
        None
    }

    /// Whether every member of `self` is in `o` (`None`: cannot be worked out in this form).
    pub fn subset(&self, o: &NumSet) -> Option<bool> {
        if self.is_empty() {
            return Some(true);
        }
        if let Some(ps) = self.members(LISTED) {
            return Some(ps.iter().all(|p| o.contains(p)));
        }
        self.meet(o).map(|m| &m == self)
    }

    /// Whether nothing is in both (`None`: cannot be worked out in this form).
    pub fn disjoint(&self, o: &NumSet) -> Option<bool> {
        self.meet(o).map(|m| m.is_empty())
    }
}

thread_local! {
    static SHARED: RefCell<HashSet<Rc<NumSet>>> = RefCell::new(HashSet::new());
}

/// The one shared object of a set: equal sets are one `Rc`, so asking whether two are the
/// same is comparing two addresses.
pub fn intern(s: NumSet) -> Rc<NumSet> {
    SHARED.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(x) = t.get(&s) {
            return x.clone();
        }
        // a program makes few sets; a table grown very large is let go of
        if t.len() > 100_000 {
            t.clear();
        }
        let x = Rc::new(s);
        t.insert(x.clone());
        x
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph_syntax::book::Compare;

    fn q(n: i64, d: i64) -> Rat {
        Rat::new(BigInt::from(n), BigInt::from(d))
    }

    /// The points every set below is tested at: every quarter from -6 to 6.
    fn grid() -> Vec<Rat> {
        (-24..=24).map(|i| q(i, 4)).collect()
    }

    /// A set, and the test of its members it is meant to be.
    type Case = (NumSet, Box<dyn Fn(&Rat) -> bool>);

    fn cases() -> Vec<Case> {
        let mut v: Vec<Case> = Vec::new();
        v.push((NumSet::empty(), Box::new(|_| false)));
        v.push((NumSet::all(), Box::new(|_| true)));
        v.push((NumSet::whole(), Box::new(|x: &Rat| x.is_integer())));
        for op in [Compare::Lt, Compare::Le, Compare::Gt, Compare::Ge, Compare::Eq, Compare::Ne] {
            for k in [r(-2), q(1, 2), r(0), r(3)] {
                let kk = k.clone();
                let f: Box<dyn Fn(&Rat) -> bool> = Box::new(move |x: &Rat| match op {
                    Compare::Lt => *x < kk,
                    Compare::Le => *x <= kk,
                    Compare::Gt => *x > kk,
                    Compare::Ge => *x >= kk,
                    Compare::Eq => *x == kk,
                    Compare::Ne => *x != kk,
                });
                v.push((NumSet::compared(op, k), f));
            }
        }
        for (m, rem) in [(r(2), r(0)), (r(2), r(1)), (r(2), r(-1)), (r(3), r(1)), (r(1), r(0)), (q(1, 2), r(0)), (q(3, 2), q(1, 2))] {
            let (mm, rr) = (m.clone(), rem.clone());
            v.push((
                NumSet::remainder(&m, &rem),
                Box::new(move |x: &Rat| x - &mm * (x / &mm).trunc() == rr),
            ));
        }
        v.push((NumSet::range(Some(r(-3)), Some(r(4)), true), Box::new(|x: &Rat| x.is_integer() && *x >= r(-3) && *x <= r(4))));
        v.push((NumSet::range(Some(r(0)), None, true), Box::new(|x: &Rat| x.is_integer() && *x >= r(0))));
        v.push((NumSet::points(vec![r(1), r(3), r(5), q(1, 2)]), Box::new(|x: &Rat| [r(1), r(3), r(5), q(1, 2)].contains(x))));
        v.push((
            NumSet::new(vec![(Excluded(r(-1)), Excluded(r(1))), (Included(r(2)), Unbounded)], Step::All),
            Box::new(|x: &Rat| (*x > r(-1) && *x < r(1)) || *x >= r(2)),
        ));
        v
    }

    fn agrees(s: &NumSet, f: &dyn Fn(&Rat) -> bool, what: &str) {
        for x in grid() {
            assert_eq!(s.contains(&x), f(&x), "{what}: {x} in {s:?}");
        }
    }

    #[test]
    fn each_set_holds_what_it_says() {
        for (s, f) in cases() {
            agrees(&s, &*f, "set");
        }
    }

    #[test]
    fn meet_is_what_is_in_both() {
        let cs = cases();
        for (a, fa) in &cs {
            for (b, fb) in &cs {
                let m = a.meet(b).expect("small steps meet");
                agrees(&m, &|x| fa(x) && fb(x), "meet");
                // the same set either way round, and canonical: met again it is itself
                assert_eq!(Some(m.clone()), b.meet(a));
                assert_eq!(Some(m.clone()), m.meet(&m));
                assert_eq!(m.is_empty(), a.disjoint(b) == Some(true));
            }
        }
    }

    #[test]
    fn join_is_what_is_in_either_when_it_is_kept() {
        let cs = cases();
        let mut kept = 0;
        for (a, fa) in &cs {
            for (b, fb) in &cs {
                if let Some(j) = a.join(b) {
                    kept += 1;
                    agrees(&j, &|x| fa(x) || fb(x), "join");
                    assert_eq!(Some(j.clone()), b.join(a).or(Some(j.clone())));
                }
            }
        }
        assert!(kept > cs.len() * cs.len() / 2, "{kept}");
    }

    #[test]
    fn subset_agrees_with_the_members() {
        let cs = cases();
        for (a, fa) in &cs {
            for (b, fb) in &cs {
                if let Some(s) = a.subset(b) {
                    // on the grid, a subset holds no point outside
                    if s {
                        for x in grid() {
                            assert!(!fa(&x) || fb(&x), "{a:?} within {b:?} at {x}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn one_set_has_one_form() {
        let byte = NumSet::range(Some(r(0)), Some(r(255)), true);
        let int = NumSet::whole();
        let ge = NumSet::compared(Compare::Ge, r(0));
        let le = NumSet::compared(Compare::Le, r(255));
        let a = int.meet(&ge).unwrap().meet(&le).unwrap();
        assert_eq!(a, byte);
        let listed = NumSet::points((0..=255).map(r).collect());
        assert_eq!(listed, byte);
        // `> 2` and `>= 3` of whole numbers
        let gt = int.meet(&NumSet::compared(Compare::Gt, r(2))).unwrap();
        let ge3 = int.meet(&NumSet::compared(Compare::Ge, r(3))).unwrap();
        assert_eq!(gt, ge3);
        // `% 1 == 0` is the whole numbers
        assert_eq!(NumSet::all().meet(&NumSet::remainder(&r(1), &r(0))).unwrap(), int);
        // the even numbers twice over, and a step written as its points
        let even = NumSet::remainder(&r(2), &r(0));
        assert_eq!(even.meet(&int).unwrap(), even);
        let small_even = even.meet(&NumSet::range(Some(r(0)), Some(r(10)), true)).unwrap();
        assert_eq!(small_even, NumSet::points(vec![r(0), r(2), r(4), r(6), r(8), r(10)]));
        // runs of whole numbers merge: [0, 3] | [4, 6] is [0, 6]
        let j = NumSet::range(Some(r(0)), Some(r(3)), true)
            .join(&NumSet::range(Some(r(4)), Some(r(6)), true))
            .unwrap();
        assert_eq!(j, NumSet::range(Some(r(0)), Some(r(6)), true));
        // [0, 1) | [1, 2] is [0, 2]; (0, 1) | (1, 2) stays two
        let a = NumSet::interval(Included(r(0)), Excluded(r(1)));
        let b = NumSet::interval(Included(r(1)), Included(r(2)));
        assert_eq!(a.join(&b).unwrap(), NumSet::interval(Included(r(0)), Included(r(2))));
        let a = NumSet::interval(Excluded(r(0)), Excluded(r(1)));
        let b = NumSet::interval(Excluded(r(1)), Excluded(r(2)));
        assert_eq!(a.join(&b).unwrap().ivs.len(), 2);
        // odd and even together are the whole numbers
        let odd = NumSet::remainder(&r(2), &r(1)).join(&NumSet::remainder(&r(2), &r(-1)));
        let odd = odd.unwrap();
        assert_eq!(even.join(&odd).unwrap(), int);
        // the empty set has one form
        assert_eq!(even.meet(&odd).unwrap(), NumSet::empty());
        assert_eq!(NumSet::compared(Compare::Gt, r(1)).meet(&NumSet::compared(Compare::Lt, r(1))).unwrap(), NumSet::empty());
    }

    #[test]
    fn shared_sets_are_one_object() {
        let a = intern(NumSet::range(Some(r(0)), Some(r(255)), true));
        let b = intern(NumSet::whole().meet(&NumSet::compared(Compare::Ge, r(0))).unwrap().meet(&NumSet::compared(Compare::Lt, r(256))).unwrap());
        assert!(Rc::ptr_eq(&a, &b));
    }

    #[test]
    fn steps_with_many_remainders_are_not_kept() {
        let a = NumSet::remainder(&r(99991), &r(0));
        let b = NumSet::remainder(&r(99989), &r(1));
        assert_eq!(a.meet(&b), None);
    }
}
