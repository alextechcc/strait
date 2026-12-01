//! Rust's floats, `F64` and `F32` (book, "Numbers, text and Bools"; `prelude.graph`, "Rust's
//! floats").
//!
//! `F64` is a struct of the prelude: an id, what it `holds` (a member of the set of numbers
//! `Float64`, or one of `MinusZero`, `Infinity`, `MinusInfinity`, `NotANumber`), and operators
//! written as IEEE 754's ("the exact answer, put to the nearest member"). Its setting `F64.build.rust:
//! "f64";` says Rust keeps its values as an `f64`; the evaluator keeps them so too, as its
//! fast form (`Value::F64` for a value known when compiling, a term of `Desc::F64` for one
//! that arrives while the program runs). Nothing is answered from the form:
//!
//! - a field of a known float (`holds`, `abs`, `display`, the operators) is read from the
//!   struct the prelude writes, given what the float holds (`float_view`);
//! - `F64: { holds: 0.5 }` is that struct given a value, kept in the fast form again once its
//!   `holds` is known (`float_from_view`);
//! - only a float that arrives while the program runs is answered by a run-time step, the
//!   generated Rust's own `f64` arithmetic (`ops.rs`), which a test checks agrees with what
//!   the prelude writes (`library_tests.rs`, `floats_agree`).

use super::eval::{Ev, R};
use super::val::*;
use crate::value::{f64_to_rat, rat_to_f32, rat_to_f64, Desc, Value};
use proc_macro2::Span;
use std::collections::BTreeMap;

/// Which of Rust's floats.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum FKind {
    F64,
    F32,
}

impl FKind {
    /// The Rust type a `build.rust` names (`F64.build.rust: "f64";`).
    fn rust(self) -> &'static str {
        match self {
            FKind::F64 => "f64",
            FKind::F32 => "f32",
        }
    }
    pub fn desc(self) -> Desc {
        match self {
            FKind::F64 => Desc::F64,
            FKind::F32 => Desc::F32,
        }
    }
    fn slot(self) -> usize {
        match self {
            FKind::F64 => 0,
            FKind::F32 => 1,
        }
    }
}

/// The sets of the library whose Rust type is one of Rust's floats (`F64.build.rust: "f64";`):
/// the struct named, by the float. The evaluator keeps such a value as that float, which
/// holds exactly the set's values and whose operations give what its written ones give
/// (CLAUDE.md, the Rust primitives; `floats_agree_with_rust` checks them).
fn float_stores() -> &'static BTreeMap<String, FKind> {
    static STORES: std::sync::OnceLock<BTreeMap<String, FKind>> = std::sync::OnceLock::new();
    STORES.get_or_init(|| {
        let mut out = BTreeMap::new();
        for (name, text) in super::library::rust_types() {
            for k in [FKind::F64, FKind::F32] {
                if text.replace(' ', "") == k.rust() {
                    out.insert(name.clone(), k);
                }
            }
        }
        out
    })
}

/// Which float a library definition is kept as, when its `build.rust` names one.
pub fn float_store(name: &str) -> Option<FKind> {
    float_stores().get(name).copied()
}

/// The kind of a known float.
pub fn value_fkind(v: &Value) -> Option<FKind> {
    match v {
        Value::F64(_) => Some(FKind::F64),
        Value::F32(_) => Some(FKind::F32),
        _ => None,
    }
}

/// The kind of every float a set holds, when it is a set of one kind of float.
pub fn set_fkind(v: &V) -> Option<FKind> {
    match v {
        V::Val(x) => value_fkind(x),
        V::Ty(d) => match &**d {
            Desc::F64 => Some(FKind::F64),
            Desc::F32 => Some(FKind::F32),
            _ => None,
        },
        V::Res(_, s) => set_fkind(s),
        V::Inter(ps) => ps.iter().find_map(set_fkind),
        _ => None,
    }
}

impl Ev {
    /// The struct the prelude writes for a float (`F64: { id, holds: …, add: …, … }`), as it
    /// is written: not kept in the fast form.
    pub fn float_def(&mut self, k: FKind) -> R<V> {
        if let Some(v) = &self.float_defs[k.slot()] {
            return Ok(v.clone());
        }
        let name = float_stores()
            .iter()
            .find(|(_, fk)| **fk == k)
            .map(|(n, _)| n.clone());
        let Some(i) = name.and_then(|n| self.lib_by_name.get(&n).copied()) else {
            return super::eval::err(
                "E-INTERNAL",
                Span::call_site(),
                format!("the library has no struct kept as `{}`", k.rust()),
            );
        };
        let def = self.defs[i].clone();
        let before = self.float_writing.replace(def.name.clone());
        let saved = self.save();
        let r = self.compute_def(&def);
        self.restore(saved);
        self.float_writing = before;
        let v = r?;
        self.float_defs[k.slot()] = Some(v.clone());
        Ok(v)
    }

    /// What a known float holds: the exact number, or one of the four ids.
    pub fn float_holds(&mut self, x: &Value) -> V {
        let f = match x {
            Value::F64(f) => *f,
            Value::F32(f) => *f as f64,
            _ => return V::Never,
        };
        let id = |ev: &mut Ev, n: &str| V::Val(ev.lib_tag_value(n));
        if f.is_nan() {
            id(self, "NotANumber")
        } else if f == f64::INFINITY {
            id(self, "Infinity")
        } else if f == f64::NEG_INFINITY {
            id(self, "MinusInfinity")
        } else if f == 0.0 && f.is_sign_negative() {
            id(self, "MinusZero")
        } else {
            V::Val(Value::Num(std::rc::Rc::new(f64_to_rat(f).expect("a finite float"))))
        }
    }

    /// The float of kind `k` that holds `h`, when `h` is known and one it can hold.
    pub fn float_of_holds(&mut self, k: FKind, h: &V) -> Option<Value> {
        let V::Val(h) = h else { return None };
        let f: f64 = match h {
            Value::Num(r) => {
                let f = match k {
                    FKind::F64 => rat_to_f64(r),
                    FKind::F32 => rat_to_f32(r) as f64,
                };
                // only a member of the format: the fast form holds nothing else
                if !f.is_finite() || f64_to_rat(f).as_ref() != Some(r) {
                    return None;
                }
                f
            }
            Value::Tag(t, None) => match t.name.as_str() {
                n if self.lib_tag_value(n).same_tag(h) => match n {
                    "NotANumber" => f64::NAN,
                    "Infinity" => f64::INFINITY,
                    "MinusInfinity" => f64::NEG_INFINITY,
                    "MinusZero" => -0.0,
                    _ => return None,
                },
                _ => return None,
            },
            _ => return None,
        };
        Some(match k {
            FKind::F64 => Value::F64(f),
            FKind::F32 => Value::F32(f as f32),
        })
    }

    /// A known float seen as the struct the prelude writes for it: its kind's struct given
    /// what it holds. Its fields are worked out from what is written.
    pub fn float_view(&mut self, x: &Value, span: Span) -> R<V> {
        let k = value_fkind(x).expect("a float");
        if let Some(v) = self.float_views.get(&(k, x.float_bits())) {
            return Ok(V::Struct(v.clone()));
        }
        let def = self.float_def(k)?;
        let holds = self.float_holds(x);
        let given = V::Struct(StructV::new(
            vec![Piece::Given { name: "holds".into(), val: holds }],
            None,
            &self.made,
        ));
        let v = self.meet(def, given, span)?;
        if let V::Struct(sv) = &v {
            self.float_views.insert((k, x.float_bits()), sv.clone());
        }
        Ok(v)
    }

    /// A struct made from a float's struct (`F64: { holds: 0.5 }`), in the fast form once
    /// what it holds is known: the float itself. `None` when it is no such struct.
    pub fn float_from_view(&mut self, k: FKind, v: &V, span: Span) -> R<Option<Value>> {
        let V::Struct(sv) = v else { return Ok(None) };
        if !sv.has("holds") {
            return Ok(None);
        }
        let h = self.get_field(v.clone(), "holds", span)?;
        let h = self.need(h, span)?;
        Ok(self.float_of_holds(k, &h))
    }

    /// A struct made from a float's struct whose `holds` is what a float that arrives holds
    /// (its term, `res_field`): that float.
    fn float_res_from_view(&mut self, k: FKind, v: &V, span: Span) -> R<Option<V>> {
        let V::Struct(sv) = v else { return Ok(None) };
        if !sv.has("holds") {
            return Ok(None);
        }
        let h = self.get_field(v.clone(), "holds", span)?;
        Ok(match h {
            V::Res(t, _) if *self.cx.term_desc[t as usize] == k.desc() => {
                Some(V::Res(t, std::rc::Rc::new(V::Ty(std::rc::Rc::new(k.desc())))))
            }
            _ => None,
        })
    }

    /// `a: b` where one side is a float or a set of floats and the other a struct: the
    /// float seen as its struct. `None` when neither is so.
    pub fn meet_float(&mut self, a: &V, b: &V, span: Span) -> R<Option<V>> {
        for (x, y) in [(a, b), (b, a)] {
            if !matches!(y, V::Struct(_) | V::Rec(_)) {
                continue;
            }
            // a struct that names a field a float's struct has not (`{ place: 0 }`) is no
            // float: a float is kept as Rust keeps it, with only its struct's fields
            if let Some(k) = match x {
                V::Val(f) => value_fkind(f),
                V::Ty(_) => set_fkind(x),
                _ => None,
            } {
                let def = self.float_def(k)?;
                let own = match &def {
                    V::Struct(sv) => sv.fields(),
                    _ => Default::default(),
                };
                let named: Vec<String> = match y {
                    V::Struct(sv) => sv.fields().into_iter().collect(),
                    V::Rec(fs) => fs.iter().map(|(n, _)| n.clone()).collect(),
                    _ => Vec::new(),
                };
                if named.iter().any(|n| !own.contains(n)) {
                    return Ok(Some(V::Never));
                }
            }
            match x {
                V::Val(f) if value_fkind(f).is_some() => {
                    let view = self.float_view(f, span)?;
                    let m = self.meet(view, y.clone(), span)?;
                    return Ok(Some(if m.is_never() { V::Never } else { x.clone() }));
                }
                V::Ty(_) if set_fkind(x).is_some() => {
                    let k = set_fkind(x).unwrap();
                    let def = self.float_def(k)?;
                    let m = self.meet(def, y.clone(), span)?;
                    if m.is_never() {
                        return Ok(Some(V::Never));
                    }
                    if let Some(f) = self.float_from_view(k, &m, span)? {
                        return Ok(Some(V::Val(f)));
                    }
                    if let Some(r) = self.float_res_from_view(k, &m, span)? {
                        return Ok(Some(r));
                    }
                    // a set of floats narrowed by what they hold (`F64: { holds: Float64 }`)
                    return Ok(Some(V::inter(vec![x.clone(), y.clone()])));
                }
                _ => {}
            }
        }
        Ok(None)
    }

    /// Whether a known float is in a struct set (`{ holds: NotANumber }`, `{ add: Operator
    /// }`): its struct is. `None` when the question is not that.
    pub fn fits_float(&mut self, v: &V, s: &V, span: Span) -> R<Option<Fit>> {
        match (v, s) {
            (V::Val(f), V::Struct(_) | V::Rec(_)) if value_fkind(f).is_some() => {
                let view = self.float_view(f, span)?;
                Ok(Some(self.fits(&view, s, span)?))
            }
            // a float that arrives, in a struct set that says what it holds: a run-time test
            (V::Res(t, vs), V::Struct(_) | V::Rec(_)) if set_fkind(vs).is_some() => {
                let k = set_fkind(vs).unwrap();
                let p = match s {
                    V::Rec(fs) => match fs.iter().find(|(n, _)| n == "holds") {
                        Some((_, p)) => p.clone(),
                        None => return Ok(None),
                    },
                    V::Struct(sv) if sv.has("holds") => self.get_field(s.clone(), "holds", span)?,
                    _ => return Ok(None),
                };
                let p = match p {
                    V::Res(_, set) => (*set).clone(),
                    other => other,
                };
                Ok(self.holds_test(*t, k, &p, span)?.map(|c| self.fit_of_term(c)))
            }
            // what a float that arrives holds (`f.holds`), in a set: a run-time test
            (V::Res(t, vs), _) if set_fkind(vs).is_none() && !s.is_value_struct() => {
                let k = match &*self.cx.term_desc[*t as usize] {
                    Desc::F64 => FKind::F64,
                    Desc::F32 => FKind::F32,
                    _ => return Ok(None),
                };
                Ok(self.holds_test(*t, k, s, span)?.map(|c| self.fit_of_term(c)))
            }
            _ => Ok(None),
        }
    }


    /// Whether a float that arrives while the program runs (the term `t`, of kind `k`) holds
    /// a member of `p`, the set a struct pattern says of `holds` (`F64: { holds: (Float64: >=
    /// -273.15) | MinusZero }`), as a run-time test: NaN is the float not equal to itself,
    /// `MinusZero` the zero whose reciprocal is below 0, the infinities the floats equal to
    /// them, and a number of a set a float that is none of those, compared exactly with the
    /// set's bounds. `None` for a set this cannot test as the program runs.
    pub fn holds_test(&mut self, t: crate::value::TermId, k: FKind, p: &V, span: Span) -> R<Option<crate::value::TermId>> {
        use crate::cx::{Op, Term};
        let fd = std::rc::Rc::new(k.desc());
        let bd = self.cx.d_bool.clone();
        let fv = |x: f64| match k {
            FKind::F64 => Value::F64(x),
            FKind::F32 => Value::F32(x as f32),
        };
        let prim = |ev: &mut Ev, op: Op, a, b| ev.cx.term(Term::Prim(op, vec![a, b]), bd.clone());
        let zero = self.cx.const_term(fv(0.0));
        let one = self.cx.const_term(fv(1.0));
        let inf = self.cx.const_term(fv(f64::INFINITY));
        let ninf = self.cx.const_term(fv(f64::NEG_INFINITY));
        let recip = self.cx.term(Term::Prim(Op::Div, vec![one, t]), fd.clone());
        let is_zero = prim(self, Op::Eq, t, zero);
        let neg_recip = prim(self, Op::Lt, recip, zero);
        let neg_zero = self.cx.and_term(is_zero, neg_recip);
        let above = prim(self, Op::Lt, ninf, t);
        let below = prim(self, Op::Lt, t, inf);
        let finite = self.cx.and_term(above, below);
        let not_neg_zero = self.cx.not_term(neg_zero);
        let a_number = self.cx.and_term(finite, not_neg_zero);
        // the number sets of the float's own `holds`: every finite float is in them
        let own: Vec<usize> = {
            let def = self.float_def(k)?;
            let h = self.get_field(def, "holds", span)?;
            let h = match h {
                V::Res(_, s) => (*s).clone(),
                other => other,
            };
            let mut out = Vec::new();
            fn sects(v: &V, out: &mut Vec<usize>) {
                match v {
                    V::Sect(s) => out.push(std::rc::Rc::as_ptr(s) as usize),
                    V::Union(xs) | V::Inter(xs) => xs.iter().for_each(|x| sects(x, out)),
                    _ => {}
                }
            }
            sects(&h, &mut out);
            out
        };
        // the test that a float that is a number is in `p`
        fn number_test(ev: &mut Ev, t: crate::value::TermId, p: &V, own: &[usize]) -> Option<crate::value::TermId> {
            use crate::cx::{Op, Term};
            let bd = ev.cx.d_bool.clone();
            let cmp = |ev: &mut Ev, op: Op, a, b| ev.cx.term(Term::Prim(op, vec![a, b]), bd.clone());
            match p {
                V::Sect(s) if own.contains(&(std::rc::Rc::as_ptr(s) as usize)) => Some(ev.cx.const_bool(true)),
                V::Inter(xs) => {
                    let mut acc = ev.cx.const_bool(true);
                    for x in xs.iter() {
                        let c = number_test(ev, t, x, own)?;
                        acc = ev.cx.and_term(acc, c);
                    }
                    Some(acc)
                }
                V::Ty(d) => match &**d {
                    Desc::Range { lo, hi, whole: false } => {
                        let mut acc = ev.cx.const_bool(true);
                        if let Some(l) = lo {
                            let c = ev.cx.const_term(Value::Num(std::rc::Rc::new(l.clone())));
                            let x = cmp(ev, Op::Le, c, t);
                            acc = ev.cx.and_term(acc, x);
                        }
                        if let Some(h) = hi {
                            let c = ev.cx.const_term(Value::Num(std::rc::Rc::new(h.clone())));
                            let x = cmp(ev, Op::Le, t, c);
                            acc = ev.cx.and_term(acc, x);
                        }
                        Some(acc)
                    }
                    _ => None,
                },
                V::Val(Value::Num(r)) => {
                    let c = ev.cx.const_term(Value::Num(r.clone()));
                    Some(cmp(ev, Op::Eq, t, c))
                }
                V::Cmp(op, y) => {
                    let V::Val(Value::Num(r)) = &**y else { return None };
                    let c = ev.cx.const_term(Value::Num(r.clone()));
                    use graph_syntax::book::Compare as C;
                    Some(match op {
                        C::Eq => cmp(ev, Op::Eq, t, c),
                        C::Ne => {
                            let e = cmp(ev, Op::Eq, t, c);
                            ev.cx.not_term(e)
                        }
                        C::Lt => cmp(ev, Op::Lt, t, c),
                        C::Le => cmp(ev, Op::Le, t, c),
                        C::Gt => cmp(ev, Op::Lt, c, t),
                        C::Ge => cmp(ev, Op::Le, c, t),
                    })
                }
                V::Num(ns) => {
                    // intervals only (no step): each a pair of bounds
                    if ns.one_interval().is_none() {
                        return None;
                    }
                    let (l, h, whole) = ns.one_interval().unwrap();
                    if whole {
                        return None;
                    }
                    use std::ops::Bound::*;
                    let mut acc = ev.cx.const_bool(true);
                    for (b, below) in [(l, true), (h, false)] {
                        let (r, strict) = match b {
                            Included(r) => (r.clone(), false),
                            Excluded(r) => (r.clone(), true),
                            Unbounded => continue,
                        };
                        let c = ev.cx.const_term(Value::Num(std::rc::Rc::new(r)));
                        let x = match (below, strict) {
                            (true, false) => cmp(ev, Op::Le, c, t),
                            (true, true) => cmp(ev, Op::Lt, c, t),
                            (false, false) => cmp(ev, Op::Le, t, c),
                            (false, true) => cmp(ev, Op::Lt, t, c),
                        };
                        acc = ev.cx.and_term(acc, x);
                    }
                    Some(acc)
                }
                _ => None,
            }
        }
        let parts: Vec<V> = match p {
            V::Union(xs) => xs.to_vec(),
            other => vec![other.clone()],
        };
        let mut acc = self.cx.const_bool(false);
        for part in parts {
            let c = match &part {
                V::Val(x @ Value::Tag(_, None)) => {
                    let name = match x {
                        Value::Tag(d, _) => d.name.clone(),
                        _ => unreachable!(),
                    };
                    if !self.lib_tag_value(&name).same_tag(x) {
                        return Ok(None);
                    }
                    match name.as_str() {
                        "NotANumber" => {
                            let e = prim(self, Op::Eq, t, t);
                            self.cx.not_term(e)
                        }
                        "Infinity" => prim(self, Op::Eq, t, inf),
                        "MinusInfinity" => prim(self, Op::Eq, t, ninf),
                        "MinusZero" => neg_zero,
                        _ => return Ok(None),
                    }
                }
                other => match number_test(self, t, other, &own) {
                    Some(c) => self.cx.and_term(a_number, c),
                    None => return Ok(None),
                },
            };
            acc = self.cx.or_term(acc, c);
        }
        Ok(Some(acc))
    }

    /// IEEE 754's `op` of what two floats hold, where one of them arrives while the program
    /// runs: Rust's own `f64` (or `f32`) operator on the two, which `library_tests.rs`
    /// checks agrees with the written `ieee`. What a float that arrives holds is kept as the
    /// float's own term (`res_field`), so the answer is a term of the same kind.
    pub fn ieee_step(&mut self, op: &V, a: &V, b: &V, to: &V, span: Span) -> R<V> {
        use crate::cx::{Op, Term};
        let Some(op) = (match op {
            V::Val(Value::Str(s)) => Some(s.to_string()),
            _ => None,
        }) else {
            return super::eval::unsupported(span, "IEEE's operation of floats that arrive, with an operation that is a set of many operations");
        };
        let digits = match to {
            V::Struct(_) => {
                let d = self.get_field(to.clone(), "digits", span)?;
                self.need(d, span)?
            }
            _ => V::Never,
        };
        let k = match digits {
            V::Val(Value::Num(r)) if r == std::rc::Rc::new(crate::value::rat(53)) => FKind::F64,
            V::Val(Value::Num(r)) if r == std::rc::Rc::new(crate::value::rat(24)) => FKind::F32,
            _ => return super::eval::unsupported(span, "IEEE's operation, as the program runs, in a format other than binary64 or binary32"),
        };
        let pop = match op.as_str() {
            "add" => Op::Add,
            "sub" => Op::Sub,
            "mul" => Op::Mul,
            "div" => Op::Div,
            "rem" => Op::Rem,
            _ => return Ok(V::Never),
        };
        let term_of = |ev: &mut Ev, v: &V| -> Option<crate::value::TermId> {
            match v {
                V::Res(t, _) if *ev.cx.term_desc[*t as usize] == k.desc() => Some(*t),
                V::Val(_) => ev.float_of_holds(k, v).map(|f| ev.cx.const_term(f)),
                _ => None,
            }
        };
        let (Some(ta), Some(tb)) = (term_of(self, a), term_of(self, b)) else {
            return super::eval::unsupported(span, "IEEE's operation of what two floats hold, one of them neither known nor a float that arrives");
        };
        let d = std::rc::Rc::new(k.desc());
        let t = self.cx.term(Term::Prim(pop, vec![ta, tb]), d);
        let holds = self.holds_set(k, span)?;
        Ok(V::Res(t, std::rc::Rc::new(holds)))
    }

    /// A float step of `library::FloatStep` where what a float holds arrives while the
    /// program runs (kept as the float's own term, `res_field`): Rust's own `==`, `<`, `-x`
    /// and `format!`, which `library_tests.rs` checks agree with what the prelude writes.
    pub fn float_step(&mut self, which: super::library::FloatStep, vals: &[V], span: Span) -> R<V> {
        use super::library::FloatStep as S;
        use crate::cx::{Op, Term};
        // the term of a value that arrives, and its kind; a known side as a constant
        let mut kind = None;
        for v in vals {
            if let V::Res(t, _) = v {
                match &*self.cx.term_desc[*t as usize] {
                    Desc::F64 => kind = Some(FKind::F64),
                    Desc::F32 => kind = kind.or(Some(FKind::F32)),
                    _ => {}
                }
            }
        }
        let Some(k) = kind else {
            // what values not known at all (an operator's open `left` and `right`) give: the
            // set of its answers
            return Ok(match which {
                S::Eq => self.bool_set(),
                S::Cmp => V::union(
                    ["Less", "Greater", "Same", "Unordered"]
                        .iter()
                        .map(|n| V::Val(self.lib_tag_value(n)))
                        .collect(),
                ),
                S::Neg => self.holds_set(FKind::F64, span)?,
                S::Display | S::Repr => V::Ty(std::rc::Rc::new(Desc::Str)),
            });
        };
        let mut terms = Vec::new();
        for v in vals {
            let t = match v {
                V::Res(t, _) => *t,
                V::Val(Value::Num(_)) => match self.float_of_holds(k, v) {
                    Some(f) => self.cx.const_term(f),
                    // an exact number compared with a float: as it is, exactly
                    None => self.cx.const_term(match v { V::Val(x) => x.clone(), _ => unreachable!() }),
                },
                V::Val(_) => match self.float_of_holds(k, v) {
                    Some(f) => self.cx.const_term(f),
                    None => return super::eval::unsupported(span, "a float step on this value"),
                },
                _ => return super::eval::unsupported(span, "a float step on this value"),
            };
            terms.push(t);
        }
        let bd = self.cx.d_bool.clone();
        let fd = std::rc::Rc::new(k.desc());
        Ok(match which {
            S::Eq => {
                let t = self.cx.term(Term::Prim(Op::Eq, vec![terms[0], terms[1]]), bd);
                self.bool_res(t)
            }
            S::Cmp => {
                let lt = self.cx.term(Term::Prim(Op::Lt, vec![terms[0], terms[1]]), bd.clone());
                let gt = self.cx.term(Term::Prim(Op::Lt, vec![terms[1], terms[0]]), bd.clone());
                let eq = self.cx.term(Term::Prim(Op::Eq, vec![terms[0], terms[1]]), bd);
                let (less, greater, same, unordered) = (
                    V::Val(self.lib_tag_value("Less")),
                    V::Val(self.lib_tag_value("Greater")),
                    V::Val(self.lib_tag_value("Same")),
                    V::Val(self.lib_tag_value("Unordered")),
                );
                let rest = self.choice(eq, same, unordered);
                let rest = self.choice(gt, greater, rest);
                self.choice(lt, less, rest)
            }
            S::Neg => {
                let m1 = self.cx.const_term(match k {
                    FKind::F64 => Value::F64(-1.0),
                    FKind::F32 => Value::F32(-1.0),
                });
                let t = self.cx.term(Term::Prim(Op::Mul, vec![terms[0], m1]), fd);
                let holds = self.holds_set(k, span)?;
                V::Res(t, std::rc::Rc::new(holds))
            }
            S::Display | S::Repr => {
                let pat = match (which, k) {
                    (S::Display, _) => "{}",
                    (_, FKind::F64) => "{}f64",
                    (_, FKind::F32) => "{}f32",
                };
                let lit = self.cx.const_term(Value::Str(std::rc::Rc::from(pat)));
                let d = std::rc::Rc::new(Desc::Str);
                let t = self.cx.term(Term::Prim(Op::Format, vec![lit, terms[0]]), d.clone());
                V::Res(t, std::rc::Rc::new(V::Ty(d)))
            }
        })
    }

    /// What the struct of a float of kind `k` says it holds (`Float64 | MinusZero | …`).
    pub fn holds_set(&mut self, k: FKind, span: Span) -> R<V> {
        let def = self.float_def(k)?;
        let h = self.get_field(def, "holds", span)?;
        Ok(match h {
            V::Res(_, set) => (*set).clone(),
            other => other,
        })
    }

    /// A field of a known float: read from its struct (`float_view`), or from
    /// the struct of its own for those written so (`float_abs`, `float_f32`, …).
    pub fn float_field(&mut self, x: &Value, name: &str, span: Span) -> R<V> {
        if let Some(v) = self.own_written_field("float", x, name, span)? {
            return Ok(v);
        }
        let view = self.float_view(x, span)?;
        let v = self.get_field(view, name, span)?;
        self.float_answer(v, span)
    }

    /// An answer worked out from a float's struct, in the fast form when it is a float.
    pub fn float_answer(&mut self, v: V, span: Span) -> R<V> {
        if let V::Struct(sv) = &v {
            if sv.has("holds") {
                for k in [FKind::F64, FKind::F32] {
                    if self.is_float_struct(k, &v, span)? {
                        if let Some(f) = self.float_from_view(k, &v, span)? {
                            return Ok(V::Val(f));
                        }
                    }
                }
            }
        }
        Ok(v)
    }

    /// Whether a struct is one of a float's kind: it has that kind's id.
    fn is_float_struct(&mut self, k: FKind, v: &V, span: Span) -> R<bool> {
        let def = self.float_def(k)?;
        let (V::Struct(_), V::Struct(_)) = (v, &def) else { return Ok(false) };
        let mine = match self.get_field(def, "id", span) {
            Ok(x) => self.need(x, span)?,
            Err(_) => return Ok(false),
        };
        let theirs = match self.get_field(v.clone(), "id", span) {
            Ok(x) => self.need(x, span)?,
            Err(_) => return Ok(false),
        };
        Ok(match (mine, theirs) {
            (V::Val(a), V::Val(b)) => super::ops::same_value(&a, &b),
            _ => false,
        })
    }

    /// A known exact number's field written in the library (`binary_of`, `number_f64`, …): `binary`,
    /// `decimal`, `f64`, `f32`. `None` when the library writes no such field.
    pub fn number_written_field(&mut self, x: &Value, name: &str, span: Span) -> R<Option<V>> {
        self.own_written_field("number", x, name, span)
    }

    /// A field of a known value of a kind (`"number"`, `"float"`) written in the library's
    /// struct for that kind (`library::OWN_FIELDS`), given the value as `of`.
    fn own_written_field(&mut self, kind: &str, x: &Value, name: &str, span: Span) -> R<Option<V>> {
        self.own_written_field_of(kind, V::Val(x.clone()), name, span)
    }

    /// The same, of a value not narrowed to one member: its set (`[F64; _]`'s members, whose
    /// `zero` a sum starts from).
    pub(crate) fn own_written_field_of(&mut self, kind: &str, of: V, name: &str, span: Span) -> R<Option<V>> {
        let Some(home) = super::library::OWN_FIELDS
            .iter()
            .find(|(k, f, _)| *k == kind && *f == name)
            .map(|(_, _, h)| *h)
        else {
            return Ok(None);
        };
        let Some(i) = self.lib_by_name.get(home).copied() else {
            return Ok(None);
        };
        let set = self.name_value(i)?;
        let given = V::Struct(StructV::new(
            vec![Piece::Given { name: "of".into(), val: of }],
            None,
            &self.made,
        ));
        let s = self.meet(set, given, span)?;
        let v = self.get_field(s, "value", span)?;
        self.float_answer(v, span).map(Some)
    }
}

impl V {
    /// Whether this is a struct set (a pattern for the whole float, not what it holds).
    fn is_value_struct(&self) -> bool {
        matches!(self, V::Struct(_) | V::Rec(_))
    }
}

impl Value {
    /// The bits of a float, for keeping its struct once worked out.
    pub fn float_bits(&self) -> u64 {
        match self {
            Value::F64(f) => f.to_bits(),
            Value::F32(f) => f.to_bits() as u64,
            _ => 0,
        }
    }
    /// Whether this is the same id as `o`.
    pub fn same_tag(&self, o: &Value) -> bool {
        matches!((self, o), (Value::Tag(a, None), Value::Tag(b, None)) if a.id == b.id)
    }
}
