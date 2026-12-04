//! The store's steps: where the work of one of `List`'s written fields of a list given later,
//! made a template over the list's tails (`residual.rs`, `list_field_template`), is what a
//! step of the list's store does as the program runs (a `Vec`'s or a slice's), the field is
//! read as that step (`Op::List`), which the generated Rust writes as a Rust programmer would
//! (`iter().sum()`, a `HashSet` of the members seen, …; `graph-codegen`).
//!
//! The field's meaning stays its written definition: the template is made from it first, and
//! the step is taken only where the template's own work is the step's, read from the work
//! (a fold over the list's tails, `first ⊕ rest.f`), never from the field's name. A field
//! written another way (`sum: match len { _ => first * rest.sum }`) is its template.
//! `graph`'s `list_fields_rust` checks that the Rust and the evaluator agree.
//!
//! The folds read, `P` the list (the template's given) and `f` the template read again at its
//! rest (`f(P[1..])`):
//!
//! - `match len { 0 => 0, 1 => first, _ => first + rest.f }`, of numbers: `Sum`;
//! - the same with `*` and `1`: `Product`;
//! - `match len { 1 => first, _ => match first <= rest.f { true => first, false => rest.f } }`
//!   (`>=` for `Max`), of numbers, the empty list's arm `never` or none: `Min`, `Max`;
//! - `match len { 0 => true, _ => match [m for m: == first in rest] { [] => rest.f, _ =>
//!   false } }`: `IsUnique`.

use super::eval::Ev;
use crate::cx::{EachKind, Op, Term};
use crate::value::{Desc, ListOp, TermId, Value};

impl Ev {
    /// The store's step whose work is the template `tpl`'s (a field of `List` over a list given
    /// later, its given `P` the list), if there is one.
    pub(crate) fn store_step(&self, tpl: usize) -> Option<ListOp> {
        let t = self.cx.templates.get(tpl)?;
        let body = t.body?;
        // (the list alone: a template that reads values from around it is not a step's work)
        if t.params.len() != 1 || !t.captured.is_empty() {
            return None;
        }
        let w = Work { ev: self, tpl };
        let body = w.strip(body);
        // the arm of the empty list, where there is one: what the step gives for `[]`
        let (empty, more) = match w.term(body) {
            Term::Select(c, a, b) if w.len_is(*c, 0) => (Some(w.strip(*a)), w.strip(*b)),
            _ => (None, body),
        };
        // the arm of a list of one: its first member
        let (one, step) = match w.term(more) {
            Term::Select(c, a, b) if w.len_is(*c, 1) && w.is_first(*a) => (true, w.strip(*b)),
            _ => (false, more),
        };
        let numbers = w.members_are_numbers();
        match w.term(step).clone() {
            // `first ⊕ rest.f`, from the empty list's start
            Term::Prim(op @ (Op::Add | Op::Mul), a) if a.len() == 2 && numbers && one => {
                if !(w.is_first(a[0]) && w.is_again(a[1])) {
                    return None;
                }
                // (the empty list's arm, where the template is about it: `0`, or `1`; a template
                // about lists of at least one member has none, `match xs { [] => …, qs => qs.sum }`)
                let start = if op == Op::Add { 0 } else { 1 };
                match empty {
                    Some(z) if !w.is_int(z, start) => None,
                    _ => Some(if op == Op::Add { ListOp::Sum } else { ListOp::Product }),
                }
            }
            // `match first <= rest.f { true => first, false => rest.f }`: the least, the first
            // of those that are least (`>=`: the greatest)
            Term::Select(c, a, b) if numbers && one && empty.is_none() => {
                let (Term::Prim(cmp @ (Op::Le | Op::Lt), xs), true, true) = (w.term(w.test(c)).clone(), w.is_first(a), w.is_again(b)) else {
                    return None;
                };
                if cmp != Op::Le || xs.len() != 2 {
                    return None;
                }
                // (`first <= rest.f`: `Min`; `rest.f <= first`, which is `first >= rest.f`:
                // `Max`)
                if w.is_first(xs[0]) && w.is_again(xs[1]) {
                    Some(ListOp::Min)
                } else if w.is_again(xs[0]) && w.is_first(xs[1]) {
                    Some(ListOp::Max)
                } else {
                    None
                }
            }
            // no member of the rest `==` to the first, and the rest unique
            Term::Select(c, a, b) if empty.is_some_and(|z| w.is_bool(z, true)) && !one => {
                if !(w.is_again(a) && w.is_bool(b, false)) {
                    return None;
                }
                // `[m for m: == first in rest]` is `[]`: its `len` at most 0
                let Term::Prim(Op::Le | Op::Eq, xs) = w.term(w.test(c)).clone() else { return None };
                if xs.len() != 2 || !w.is_int(xs[1], 0) {
                    return None;
                }
                let Term::Prim(Op::Len, l) = w.term(w.strip(xs[0])).clone() else { return None };
                let Term::Each(EachKind::Filter, ft, fa) = w.term(w.strip(l[0])).clone() else { return None };
                // (the walk of the rest, given the first; its test `m == first`)
                if fa.len() != 2 || !w.is_rest(fa[0]) || !w.is_first(fa[1]) {
                    return None;
                }
                let fb = self.cx.templates.get(ft)?.body?;
                let Term::Prim(Op::Eq, e) = self.cx.terms[w.strip(fb) as usize].clone() else { return None };
                // (the member walked, and the first: given to the walk, or read where it is)
                let member = |x: TermId| matches!(self.cx.terms[w.strip(x) as usize], Term::Param(y, 0) if y == ft);
                let first = |x: TermId| matches!(self.cx.terms[w.strip(x) as usize], Term::Param(y, 1) if y == ft) || w.is_first(x);
                (e.len() == 2 && ((member(e[0]) && first(e[1])) || (first(e[0]) && member(e[1])))).then_some(ListOp::IsUnique)
            }
            _ => None,
        }
    }
}

/// The work of one template, read.
struct Work<'a> {
    ev: &'a Ev,
    tpl: usize,
}

impl Work<'_> {
    fn term(&self, t: TermId) -> &Term {
        &self.ev.cx.terms[t as usize]
    }

    /// The term under the views of it at other sets.
    fn strip(&self, mut t: TermId) -> TermId {
        while let Term::Cast(x) = self.term(t) {
            t = *x;
        }
        t
    }

    /// A test, as a `match` on a Bool reads it (`x == true` is `x`).
    fn test(&self, c: TermId) -> TermId {
        let c = self.strip(c);
        match self.term(c) {
            Term::Prim(Op::Eq, a) if a.len() == 2 && self.is_bool(a[1], true) => self.test(a[0]),
            _ => c,
        }
    }

    fn is_list(&self, t: TermId) -> bool {
        matches!(self.term(self.strip(t)), Term::Param(y, 0) if *y == self.tpl)
    }

    fn is_int(&self, t: TermId, n: i64) -> bool {
        matches!(self.term(self.strip(t)), Term::Const(Value::Num(r)) if **r == crate::value::rat(n))
    }

    fn is_bool(&self, t: TermId, b: bool) -> bool {
        self.ev.cx.term_const_bool(self.strip(t)) == Some(b)
    }

    fn is_len(&self, t: TermId) -> bool {
        matches!(self.term(self.strip(t)), Term::Prim(Op::Len, a) if a.len() == 1 && self.is_list(a[0]))
    }

    /// `len == n` (`len <= 0` and `len < 1` for 0).
    fn len_is(&self, c: TermId, n: i64) -> bool {
        match self.term(self.strip(c)) {
            Term::Prim(Op::Eq, a) if a.len() == 2 => self.is_len(a[0]) && self.is_int(a[1], n),
            Term::Prim(Op::Le, a) if a.len() == 2 && n == 0 => self.is_len(a[0]) && self.is_int(a[1], 0),
            Term::Prim(Op::Lt, a) if a.len() == 2 && n == 0 => self.is_len(a[0]) && self.is_int(a[1], 1),
            _ => false,
        }
    }

    /// The list's member at 0.
    fn is_first(&self, t: TermId) -> bool {
        match self.term(self.strip(t)) {
            Term::Prim(Op::Index, a) if a.len() == 2 => self.is_list(a[0]) && self.is_int(a[1], 0),
            Term::Field(x, k) => self.is_list(*x) && k.as_num().is_some_and(num_traits::Zero::is_zero),
            _ => false,
        }
    }

    /// The list after its first member, `P[1..]`.
    fn is_rest(&self, t: TermId) -> bool {
        matches!(self.term(self.strip(t)), Term::Prim(Op::List(ListOp::Slice), a)
            if a.len() == 3 && self.is_list(a[0]) && self.is_int(a[1], 1) && self.is_len(a[2]))
    }

    /// The template read again at the list's rest.
    fn is_again(&self, t: TermId) -> bool {
        matches!(self.term(self.strip(t)), Term::Call(y, a) if *y == self.tpl && a.len() == 1 && self.is_rest(a[0]))
    }

    /// Whether the list's members are numbers (exact ones, or floats), whose `+`, `*` and `<=`
    /// the store's steps have.
    fn members_are_numbers(&self) -> bool {
        fn number(d: &Desc) -> bool {
            match d {
                Desc::Rational | Desc::F64 | Desc::F32 | Desc::Range { .. } | Desc::Never => true,
                Desc::Single(v) => matches!(v, Value::Num(_) | Value::F64(_) | Value::F32(_)),
                Desc::Union(ds) => {
                    // (exact numbers and floats together are not one Rust type)
                    let float = ds.iter().any(|d| matches!(**d, Desc::F64 | Desc::F32 | Desc::Single(Value::F64(_) | Value::F32(_))));
                    let exact = ds.iter().any(|d| matches!(**d, Desc::Rational | Desc::Range { .. } | Desc::Single(Value::Num(_))));
                    !(float && exact) && ds.iter().all(|d| number(d))
                }
                _ => false,
            }
        }
        match &*self.ev.cx.templates[self.tpl].params[0] {
            Desc::VecT(ds, rest) => ds.iter().all(|d| number(d)) && rest.as_deref().is_none_or(number),
            Desc::Array(d, _) => number(d),
            _ => false,
        }
    }
}
