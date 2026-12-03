//! Types that stand for a set, and say how two of their sets combine (the book's Set
//! operations, "Either and both"; DESIGN_TYPES §2–3; OPEN_QUESTIONS 124 H and 125).
//!
//! - **`has`.** A struct that writes a field `has` stands for the set of the values its
//!   `has` lets in: `5 is Within: { lo: 0, hi: 9 }` asks `(s.has: { x: 5 }).value`. A value
//!   that is not a struct is in it, or narrowed by it with `:`, by its `has`; a struct is in
//!   it as any struct is in a struct, or else by its `has` (`fits_own`).
//! - **`both` and `either`.** Such a type's own `both` and `either` decide `:` and `|` for its
//!   sets (`own_answer`). The arms of a type's `both` say which pairs it knows; `never` hands
//!   the pair to the other side's, and then, last, to the core: field-by-field agreement for
//!   `:`, a `Union` of the two for `|`. Both sides' operators are asked, as `+` asks both
//!   sides' `add`, and one definition is asked once. They are asked only when both sides stand
//!   for a set: every other pair is data, met field by field and joined into a `Union`
//!   (`Within: { lo: 0, hi: 9 }` is the braces given to `Within`, not two sets).
//! - **Sets of numbers.** The prelude writes `Within` (the numbers between two ends) and
//!   `Congruent` (a class of remainders) so. The compiler keeps every set of numbers in one
//!   canonical form (`numset.rs`); a `Within` or `Congruent` whose fields are known, met with
//!   a set of numbers, is that form (`number_form`), as a known `F64` is a Rust `f64`
//!   (`floats.rs`). Tests check that the form and the prelude's `has`, `both` and `either`
//!   agree (`library_tests.rs`).
//! - **`Union`.** A union made with `|` is kept as its alternatives (`V::Union`); its fields
//!   are those of the prelude's `Union` given them as `any_of` (`union_view`): `id` is the
//!   kind's, so `Ev is Union`. Its other fields are read through the alternatives, which is
//!   what the prelude's rule says of every field of a union but `id`, `any_of` and `has`.
//!
//! This work is asked from `meet`, `fits`, `get_field` and the operators, whose frames are on
//! the stack once for every level of work that goes deep, so it is kept out of them
//! (`#[inline(never)]`, and `sets.rs`' `meet_own_sets`, `eval.rs`' `binary_op`): inlined, it
//! made a set that mentions itself without end take a sixth more memory before it stopped
//! with `E-DEPTH` (2.07 GB to 2.43 GB in a dev build).

use super::eval::{Ev, R};
use super::numset::{NumSet, Step};
use super::val::*;
use crate::value::Value;
use proc_macro2::Span;
use std::ops::Bound;
use std::rc::Rc;

/// Whether a struct writes a field (in braces, not a value it was given).
fn writes(sv: &StructV, f: &str) -> bool {
    super::opfields::written_field(sv, f)
}

/// Whether a set holds only values that are not structs nor lists (numbers, texts, Bools,
/// tags), so that a struct's `has` is what says whether they are in it.
pub fn scalar_set(v: &V) -> bool {
    match v {
        V::Val(_) | V::Ty(_) | V::Num(_) | V::Cmp(..) | V::Sect(_) | V::Regex(_) => true,
        V::Union(xs) | V::Inter(xs) => xs.iter().all(scalar_set),
        V::Res(_, s) => scalar_set(s),
        _ => false,
    }
}

/// Whether a struct stands for a set: it writes `has`.
pub fn stands_for_a_set(v: &V) -> bool {
    matches!(v, V::Struct(sv) if writes(sv, "has"))
}

impl Ev {
    /// A library definition, by its name in the prelude.
    fn lib_def(&mut self, name: &str) -> R<Option<V>> {
        match self.lib_by_name.get(name).copied() {
            Some(i) => Ok(Some(self.name_value(i)?)),
            None => Ok(None),
        }
    }

    /// `a: b` (`both`) or `a | b` (`either`) for two structs, by the operator of a side that
    /// stands for a set (writes `has`) and writes it: `None` when no such side has an answer
    /// for the pair, and the core decides.
    #[inline(never)]
    pub fn own_answer(&mut self, a: &V, b: &V, op: &str, span: Span) -> R<Option<V>> {
        // only two sets meet or join by their own operators: a side that does not stand for
        // a set (the braces that give a `Within` its ends, or that write the type itself) is
        // data, met field by field
        if !stands_for_a_set(a) || !stands_for_a_set(b) {
            return Ok(None);
        }
        let sides: Vec<V> = [a, b]
            .into_iter()
            .filter(|s| matches!(s, V::Struct(sv) if writes(sv, "has") && writes(sv, op)))
            .cloned()
            .collect();
        if sides.is_empty() {
            return Ok(None);
        }
        let key = |v: &V| match v {
            V::Struct(sv) => Rc::as_ptr(sv) as usize,
            _ => 0,
        };
        let k = (key(a), key(b), op == "both");
        // asked again of the same pair while it is worked out: no answer there (the arms of
        // the type's operator meet the pair with a pattern of its own type)
        if self.asking_own.contains(&k) {
            return Ok(None);
        }
        self.asking_own.push(k);
        self.lenient += 1;
        let reasons = self.why_none.len();
        let r = (|| -> R<V> {
            if sides.len() == 2 && self.same_field_definition(&sides[0], &sides[1], op, span)? {
                return self.field_answer(&sides[0], op, a, b, span);
            }
            let mut acc = V::Never;
            for s in &sides {
                let x = self.field_answer(s, op, a, b, span)?;
                acc = self.combine_answers(acc, x, op, a, b);
            }
            Ok(acc)
        })();
        self.why_none.truncate(reasons);
        self.lenient -= 1;
        self.asking_own.pop();
        let r = r?;
        Ok(if r.is_never() { None } else { Some(r) })
    }

    /// `a | b` (section "Either and both"): a side's own `either`, else what is in either.
    pub fn either_of(&mut self, a: V, b: V, span: Span) -> R<V> {
        if let (V::Struct(_), V::Struct(_)) = (&a, &b) {
            if let Some(r) = self.own_answer(&a, &b, "either", span)? {
                return Ok(r);
            }
        }
        Ok(V::union(vec![a, b]))
    }

    /// Whether `v` is in the set a struct that writes `has` stands for: its `has` given `v`.
    #[inline(never)]
    pub fn fits_has(&mut self, v: &V, s: &V, span: Span) -> R<Fit> {
        if let Some(ns) = self.number_form(s, span)? {
            if !matches!(v, V::Struct(_)) {
                return self.fits(v, &V::nums(ns), span);
            }
        }
        let has = self.get_field(s.clone(), "has", span)?;
        let given = V::Struct(StructV::new(
            vec![Piece::Given { name: "x".into(), val: v.clone() }],
            None,
            &self.made,
        ));
        self.lenient += 1;
        let r = (|| -> R<V> {
            let q = self.meet(has, given, span)?;
            if q.is_never() {
                return Ok(V::Never);
            }
            self.get_field(q, "value", span)
        })();
        self.lenient -= 1;
        // a `has` that cannot be worked out for this value while compiling does not say
        let r = match r {
            Err(e) if e.code == "E-UNSUPPORTED" || e.code == "E-MANY-VALUES" => return Ok(Fit::Partly),
            other => other?,
        };
        Ok(match r.bool_val() {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None if r.is_never() => Fit::No,
            None => match self.term_of(&r) {
                Some(t) if matches!(r, V::Res(..)) => self.fit_of_term(t),
                _ => Fit::Partly,
            },
        })
    }

    /// The canonical form (`numset.rs`) of a struct that is the prelude's `Within` or
    /// `Congruent` with its fields known: the numbers its `has` lets in. `None` for any other
    /// value.
    #[inline(never)]
    pub fn number_form(&mut self, v: &V, span: Span) -> R<Option<NumSet>> {
        let V::Struct(sv) = v else { return Ok(None) };
        if !writes(sv, "has") {
            return Ok(None);
        }
        for kind in ["Within", "Congruent"] {
            let Some(V::Struct(def)) = self.lib_def(kind)? else { continue };
            // its `has` is the one the prelude's definition writes: the definition's pieces
            // are among its own, and no other piece of it writes `has`
            let own = def.lit_keys();
            let keys = sv.lit_keys();
            if own.is_empty() || !own.iter().all(|k| keys.contains(k)) {
                continue;
            }
            let other_has = sv.pieces.iter().any(|p| match p {
                Piece::Lit { lit, skip, .. } => {
                    lit.written.contains("has") && !skip.contains("has") && !own.contains(&lit.key)
                }
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => name == "has",
                Piece::Rule(_) => false,
            });
            if other_has {
                continue;
            }
            self.lenient += 1;
            let r = if kind == "Within" {
                self.within_form(v, span)
            } else {
                self.congruent_form(v, span)
            };
            self.lenient -= 1;
            return r;
        }
        Ok(None)
    }

    fn within_form(&mut self, v: &V, span: Span) -> R<Option<NumSet>> {
        let lo = self.get_field(v.clone(), "lo", span)?;
        let hi = self.get_field(v.clone(), "hi", span)?;
        let (Some(lo), Some(hi)) = (self.end_bound(&lo, span)?, self.end_bound(&hi, span)?) else {
            return Ok(None);
        };
        Ok(Some(NumSet::interval(lo, hi)))
    }

    /// An end of a `Within` as a bound: a number is in the set, an `Excluded` is not, `None`
    /// is no end.
    fn end_bound(&mut self, e: &V, span: Span) -> R<Option<Bound<crate::value::Rat>>> {
        Ok(match e {
            V::Val(Value::Num(x)) => Some(Bound::Included(num_rational::BigRational::clone(&x.clone()))),
            V::Val(t @ Value::Tag(..)) => match self.library_tag("None") {
                Some(none) if super::ops::same_value(t, &none) => Some(Bound::Unbounded),
                _ => None,
            },
            V::Struct(sv) => {
                let Some(V::Struct(ex)) = self.lib_def("Excluded")? else { return Ok(None) };
                let own = ex.lit_keys();
                if own.is_empty() || !own.iter().all(|k| sv.lit_keys().contains(k)) {
                    return Ok(None);
                }
                match self.get_field(e.clone(), "at", span)? {
                    V::Val(Value::Num(x)) => Some(Bound::Excluded(num_rational::BigRational::clone(&x))),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    fn congruent_form(&mut self, v: &V, span: Span) -> R<Option<NumSet>> {
        let m = self.get_field(v.clone(), "m", span)?;
        let r = self.get_field(v.clone(), "r", span)?;
        let (V::Val(Value::Num(m)), V::Val(Value::Num(r))) = (m, r) else { return Ok(None) };
        use num_traits::Signed;
        if !m.is_positive() || r.is_negative() || r >= m {
            return Ok(None);
        }
        Ok(Some(NumSet::new(
            vec![(Bound::Unbounded, Bound::Unbounded)],
            Step::Every { m: num_rational::BigRational::clone(&m), res: vec![num_rational::BigRational::clone(&r)] },
        )))
    }

    /// The prelude's `Union` given a union's alternatives as its `any_of`: what a union made
    /// with `|` is, as a struct.
    #[inline(never)]
    pub fn union_view(&mut self, alts: &[V], span: Span) -> R<Option<V>> {
        let Some(def) = self.lib_def("Union")? else { return Ok(None) };
        let list = self.make_list(alts.iter().map(|a| a.clone().held()).collect(), None);
        let given = V::Struct(StructV::new(
            vec![Piece::Given { name: "any_of".into(), val: list }],
            None,
            &self.made,
        ));
        Ok(Some(self.meet(def, given, span)?))
    }

    /// A field of a union made with `|` that the prelude's `Union` writes itself (`id`,
    /// `has`), read from its struct; `None` for the others (`any_of` is the alternatives, the
    /// rest are read through them).
    #[inline(never)]
    pub fn union_own_field(&mut self, alts: &[V], name: &str, span: Span) -> R<Option<V>> {
        if name == "any_of" {
            return Ok(None);
        }
        let Some(V::Struct(def)) = self.lib_def("Union")? else { return Ok(None) };
        if !writes(&def, name) {
            return Ok(None);
        }
        match self.union_view(alts, span)? {
            Some(view) => Ok(Some(self.get_field(view, name, span)?)),
            None => Ok(None),
        }
    }
}
