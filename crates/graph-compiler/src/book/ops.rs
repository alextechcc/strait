//! Arithmetic, comparisons and Bools on numbers, texts, Bools and tags (book sections 2 and
//! 9), and the fields a number or a text already has (section 10).

use super::eval::{err, guard, unsupported, Ev, R};
use super::val::*;
use crate::cx::{Op, Term};
use crate::facts::V3;
use crate::value::{
    f64_to_rat, is_whole, range, rat, rat_to_f32, rat_to_f64, Desc, Rat, TermId, Value,
};
use graph_syntax::book as ast;
use num_traits::Zero;
use proc_macro2::Span;
use std::cmp::Ordering;
use std::rc::Rc;

/// Two known scalars that are the same value.
pub fn same_value(x: &Value, y: &Value) -> bool {
    match (x, y) {
        (Value::Num(a), Value::Num(b)) => a == b,
        (Value::F64(a), Value::F64(b)) => a.to_bits() == b.to_bits(),
        (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Tag(a, None), Value::Tag(b, None)) => a.id == b.id,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NK {
    Exact,
    F64,
    F32,
    /// Not a number.
    Not,
    /// A number of a kind not known.
    Unknown,
}

fn value_nk(v: &Value) -> NK {
    match v {
        Value::Num(_) => NK::Exact,
        Value::F64(_) => NK::F64,
        Value::F32(_) => NK::F32,
        _ => NK::Not,
    }
}

/// The kind of number every member of a set is.
pub fn set_nk(v: &V) -> NK {
    match v {
        V::Val(x) => value_nk(x),
        V::Ty(d) => match &**d {
            Desc::Range { .. } => NK::Exact,
            Desc::F64 => NK::F64,
            Desc::F32 => NK::F32,
            _ => NK::Not,
        },
        V::Res(_, s) => set_nk(s),
        V::Inter(ps) => {
            let mut k = NK::Unknown;
            for p in ps.iter() {
                let pk = set_nk(p);
                if pk != NK::Unknown {
                    k = pk;
                }
            }
            k
        }
        V::Union(xs) => {
            let ks: Vec<NK> = xs.iter().map(set_nk).collect();
            if ks.iter().all(|k| *k == ks[0]) {
                ks[0]
            } else if ks.iter().all(|k| *k == NK::Not) {
                NK::Not
            } else {
                NK::Unknown
            }
        }
        V::Cmp(..) | V::Any | V::Lazy(_) => NK::Unknown,
        _ => NK::Not,
    }
}

/// The exact value of a number of any kind, when it is a finite one.
fn exact_of(v: &Value) -> Option<Rat> {
    match v {
        Value::Num(r) => Some(r.clone()),
        Value::F64(f) => f64_to_rat(*f),
        Value::F32(f) => f64_to_rat(*f as f64),
        _ => None,
    }
}

fn float_of(v: &Value) -> Option<f64> {
    match v {
        Value::F64(f) => Some(*f),
        Value::F32(f) => Some(*f as f64),
        _ => None,
    }
}

/// How two numbers compare, exactly (section 2: "Comparing an exact number with a float
/// compares the two exactly"). `None` when either is a float that is not a number.
fn cmp_numbers(x: &Value, y: &Value) -> Option<Ordering> {
    if let (Some(a), Some(b)) = (exact_of(x), exact_of(y)) {
        return Some(a.cmp(&b));
    }
    let fx = float_of(x);
    let fy = float_of(y);
    if fx.is_some_and(f64::is_nan) || fy.is_some_and(f64::is_nan) {
        return None;
    }
    // one side is infinite
    let side = |v: &Value| -> i8 {
        match float_of(v) {
            Some(f) if f == f64::INFINITY => 1,
            Some(f) if f == f64::NEG_INFINITY => -1,
            _ => 0,
        }
    };
    Some(side(x).cmp(&side(y)))
}

/// Whether a set may hold something that is not a number.
pub fn may_be_non_number(v: &V) -> bool {
    match v {
        V::Any | V::Lazy(_) | V::Struct(_) | V::List(_) | V::Rec(_) => true,
        V::Gen(..) | V::ListSet(_) => true,
        V::Never => false,
        V::Val(x) => value_nk(x) == NK::Not,
        V::Ty(_) => set_nk(v) == NK::Not,
        V::Cmp(_, x) => set_nk(x) == NK::Not || set_nk(x) == NK::Unknown,
        V::Res(_, s) => may_be_non_number(s),
        V::Union(xs) => xs.iter().any(may_be_non_number),
        V::Inter(ps) => ps.iter().all(may_be_non_number),
        V::Choice(_, a, b) => may_be_non_number(a) || may_be_non_number(b),
        V::Guarded(_, x) => may_be_non_number(x),
        // lists and the other forms the evaluator keeps
        #[allow(unreachable_patterns)]
        _ => true,
    }
}

fn op_name(op: ast::BinOp) -> &'static str {
    op.text()
}

impl Ev {
    fn num(&self, r: Rat) -> V {
        V::Val(Value::Num(r))
    }

    /// `a op b` for `+ - * / %`: read from the fields of both sides (section 9, in
    /// `opfields.rs`). Both sides are needed.
    pub fn arith(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        self.operator(op, a, b, span)
    }

    /// The answer of a number's `add`, `sub`, `mul`, `div` or `rem` for two numbers (section
    /// 2): the compiler provides it.
    pub(super) fn number_arith(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        self.arith_v(op, a, b, span)
    }

    fn arith_v(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        match (a, b) {
            (V::Never, _) | (_, V::Never) => Ok(V::Never),
            (V::Choice(c, x, y), o) => {
                let p = self.arith_v(op, (*x).clone(), o.clone(), span)?;
                let q = self.arith_v(op, (*y).clone(), o, span)?;
                Ok(self.choice(c, p, q))
            }
            (o, V::Choice(c, x, y)) => {
                let p = self.arith_v(op, o.clone(), (*x).clone(), span)?;
                let q = self.arith_v(op, o, (*y).clone(), span)?;
                Ok(self.choice(c, p, q))
            }
            (V::Guarded(c, x), o) | (o, V::Guarded(c, x))
                if matches!(op, ast::BinOp::Add | ast::BinOp::Mul) =>
            {
                let r = self.arith_v(op, (*x).clone(), o, span)?;
                Ok(guard(c, r))
            }
            (V::Guarded(c, x), o) => {
                let r = self.arith_v(op, (*x).clone(), o, span)?;
                Ok(guard(c, r))
            }
            (o, V::Guarded(c, x)) => {
                let r = self.arith_v(op, o, (*x).clone(), span)?;
                Ok(guard(c, r))
            }
            (V::Val(x), V::Val(y)) => Ok(self.arith_vals(op, &x, &y)),
            (a, b) => self.arith_res(op, a, b, span),
        }
    }

    fn arith_vals(&mut self, op: ast::BinOp, x: &Value, y: &Value) -> V {
        use ast::BinOp::*;
        match (x, y) {
            (Value::Num(a), Value::Num(b)) => match op {
                Add => self.num(a + b),
                Sub => self.num(a - b),
                Mul => self.num(a * b),
                Div => {
                    if b.is_zero() {
                        V::Never
                    } else {
                        self.num(a / b)
                    }
                }
                Rem => {
                    if b.is_zero() || !is_whole(a) || !is_whole(b) {
                        V::Never
                    } else {
                        // as Rust does: the sign of the dividend (OPEN_QUESTIONS 11)
                        self.num(a - b * (a / b).trunc())
                    }
                }
                _ => V::Never,
            },
            (Value::F64(a), Value::F64(b)) => V::Val(Value::F64(match op {
                Add => a + b,
                Sub => a - b,
                Mul => a * b,
                Div => a / b,
                Rem => a % b,
                _ => return V::Never,
            })),
            (Value::F32(a), Value::F32(b)) => V::Val(Value::F32(match op {
                Add => a + b,
                Sub => a - b,
                Mul => a * b,
                Div => a / b,
                Rem => a % b,
                _ => return V::Never,
            })),
            // an exact number meeting a float becomes a float of that kind first
            (Value::Num(a), Value::F64(_)) => self.arith_vals(op, &Value::F64(rat_to_f64(a)), y),
            (Value::F64(_), Value::Num(b)) => self.arith_vals(op, x, &Value::F64(rat_to_f64(b))),
            (Value::Num(a), Value::F32(_)) => self.arith_vals(op, &Value::F32(rat_to_f32(a)), y),
            (Value::F32(_), Value::Num(b)) => self.arith_vals(op, x, &Value::F32(rat_to_f32(b))),
            // a Float32 and a Float64 do not meet; other values have no arithmetic
            _ => V::Never,
        }
    }

    /// A value as a number of the kind `k`, as a term.
    fn as_kind(&mut self, v: &V, k: NK) -> Option<TermId> {
        match v {
            V::Val(Value::Num(r)) if k == NK::F64 => {
                Some(self.cx.const_term(Value::F64(rat_to_f64(r))))
            }
            V::Val(Value::Num(r)) if k == NK::F32 => {
                Some(self.cx.const_term(Value::F32(rat_to_f32(r))))
            }
            V::Val(x) => Some(self.cx.const_term(x.clone())),
            V::Res(t, s) => {
                if set_nk(s) == NK::Exact && k == NK::F64 {
                    Some(
                        self.cx
                            .term(Term::Prim(Op::ToF64, vec![*t]), Rc::new(Desc::F64)),
                    )
                } else if set_nk(s) == NK::Exact && k == NK::F32 {
                    Some(
                        self.cx
                            .term(Term::Prim(Op::ToF32, vec![*t]), Rc::new(Desc::F32)),
                    )
                } else {
                    Some(*t)
                }
            }
            _ => None,
        }
    }

    fn arith_res(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        let (ka, kb) = (set_nk(&a), set_nk(&b));
        if ka == NK::Not || kb == NK::Not {
            return Ok(V::Never);
        }
        if ka == NK::Unknown || kb == NK::Unknown {
            if may_be_non_number(&a) || may_be_non_number(&b) {
                return err(
                    "E-NO-FIELD",
                    span,
                    format!("`{}` needs both sides known to be numbers (section 9: both sides must be known to have the field)", op_name(op)),
                );
            }
            return unsupported(
                span,
                "arithmetic on a value that is not known to be one kind of number",
            );
        }
        let k = match (ka, kb) {
            (NK::Exact, NK::Exact) => NK::Exact,
            (NK::F64, NK::F32) | (NK::F32, NK::F64) => return Ok(V::Never),
            (NK::F64, _) | (_, NK::F64) => NK::F64,
            _ => NK::F32,
        };
        let (Some(ta), Some(tb)) = (self.as_kind(&a, k), self.as_kind(&b, k)) else {
            return unsupported(span, "this arithmetic");
        };
        let pop = match op {
            ast::BinOp::Add => Op::Add,
            ast::BinOp::Sub => Op::Sub,
            ast::BinOp::Mul => Op::Mul,
            ast::BinOp::Div => Op::Div,
            ast::BinOp::Rem => Op::Rem,
            _ => return Ok(V::Never),
        };
        if k != NK::Exact {
            let d = Rc::new(if k == NK::F64 { Desc::F64 } else { Desc::F32 });
            let t = self.cx.term(Term::Prim(pop, vec![ta, tb]), d.clone());
            return Ok(V::Res(t, Rc::new(V::Ty(d))));
        }
        // exact: `/` and `%` need the divisor known not to be 0 (section 2)
        let mut cond: Option<TermId> = None;
        // the set the divisor is known to be in may already leave 0 out (`Rational & > 0`)
        let zero_apart = match &b {
            V::Res(_, s) => self.disjoint(s, &V::Val(Value::Num(rat(0))))?,
            _ => false,
        };
        if matches!(pop, Op::Div | Op::Rem) && !zero_apart {
            let iv = self.cx.interval(tb, true);
            if !iv.excludes_zero() {
                let z = self.cx.const_term(Value::Num(rat(0)));
                let bd = self.cx.d_bool.clone();
                let eq = self.cx.term(Term::Prim(Op::Eq, vec![tb, z]), bd);
                let ne = self.cx.not_term(eq);
                match self.cx.prove(ne) {
                    V3::Yes => {}
                    V3::No => return Ok(V::Never),
                    V3::Unknown => cond = Some(ne),
                }
            }
        }
        if pop == Op::Rem {
            for t in [ta, tb] {
                if !self.cx.whole(t, true) {
                    let bd = self.cx.d_bool.clone();
                    let w = self.cx.term(Term::Prim(Op::IsWhole, vec![t]), bd);
                    match self.cx.prove(w) {
                        V3::Yes => {}
                        V3::No => return Ok(V::Never),
                        V3::Unknown => {
                            cond = Some(match cond {
                                Some(c) => self.cx.and_term(c, w),
                                None => w,
                            })
                        }
                    }
                }
            }
        }
        let whole = matches!(pop, Op::Add | Op::Sub | Op::Mul | Op::Rem)
            && self.cx.whole(ta, true)
            && self.cx.whole(tb, true);
        let t0 = self
            .cx
            .term(Term::Prim(pop, vec![ta, tb]), range(None, None, whole));
        let iv = self.cx.interval(t0, true);
        let v = if let (Some(l), Some(h)) = (&iv.lo, &iv.hi) {
            if l == h {
                Some(self.num(l.clone()))
            } else {
                None
            }
        } else {
            None
        };
        let v = match v {
            Some(v) => v,
            None => {
                let lin = self.cx.lin(t0);
                if lin.0.is_empty() {
                    self.num(lin.1)
                } else {
                    let d = range(iv.lo.clone(), iv.hi.clone(), whole);
                    let t = self.cx.term(Term::Prim(pop, vec![ta, tb]), d.clone());
                    V::Res(t, Rc::new(V::Ty(d)))
                }
            }
        };
        Ok(match cond {
            Some(c) => guard(c, v),
            None => v,
        })
    }

    // ------------------------------------------------------------------ comparisons

    /// `a op b` (sections 2 and 9): read from `eq` or `cmp` of both sides (`opfields.rs`).
    pub fn compare(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        // comparing a list with no end reads to its end (section 8: every read ends)
        for x in [&a, &b] {
            if matches!(x, V::Gen(..) | V::List(_)) && self.list_ends(x)? == Some(false) {
                let name = if matches!(op, ast::Compare::Eq | ast::Compare::Ne) { "eq" } else { "cmp" };
                return super::lists::endless_field(name, span);
            }
        }
        self.comparison(op, a, b, span)
    }

    /// `a op b` where both sides are of one kind whose `eq` and `cmp` the compiler provides
    /// (numbers, texts, Bools and tags, lists): the two answers are one.
    pub(super) fn provided_same_kind(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        self.compare_v(op, a, b, span)
    }

    fn compare_v(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        match (a, b) {
            (V::Never, _) | (_, V::Never) => Ok(V::Never),
            (V::Choice(c, x, y), o) => {
                let p = self.compare_v(op, (*x).clone(), o.clone(), span)?;
                let q = self.compare_v(op, (*y).clone(), o, span)?;
                Ok(self.choice(c, p, q))
            }
            (o, V::Choice(c, x, y)) => {
                let p = self.compare_v(op, o.clone(), (*x).clone(), span)?;
                let q = self.compare_v(op, o, (*y).clone(), span)?;
                Ok(self.choice(c, p, q))
            }
            (V::Guarded(c, x), o) => {
                let r = self.compare_v(op, (*x).clone(), o, span)?;
                Ok(guard(c, r))
            }
            (o, V::Guarded(c, x)) => {
                let r = self.compare_v(op, o, (*x).clone(), span)?;
                Ok(guard(c, r))
            }
            (V::Val(x), V::Val(y)) => Ok(self.compare_vals(op, &x, &y)),
            (V::List(x), V::List(y)) => self.compare_lists(op, &x, &y, span),
            (V::List(_), _) | (_, V::List(_)) => {
                unsupported(span, "comparing a list with a value not known")
            }
            (a, b) => self.compare_res(op, a, b, span),
        }
    }

    fn compare_vals(&mut self, op: ast::Compare, x: &Value, y: &Value) -> V {
        use ast::Compare::*;
        let b = |ev: &Ev, k: bool| V::Val(ev.cx.bool_val(k));
        let is_tag = |v: &Value| matches!(v, Value::Tag(..));
        let nx = exact_of(x).is_some() || float_of(x).is_some();
        let ny = exact_of(y).is_some() || float_of(y).is_some();
        let ord: Option<Option<Ordering>> = if nx && ny {
            Some(cmp_numbers(x, y))
        } else {
            match (x, y) {
                (Value::Str(a), Value::Str(b)) => Some(Some(a.cmp(b))),
                (Value::Tag(a, None), Value::Tag(c, None)) => {
                    let (ba, bc) = (self.cx.as_bool(x), self.cx.as_bool(y));
                    match (ba, bc) {
                        (Some(p), Some(q)) => Some(Some(p.cmp(&q))),
                        _ => {
                            // tags have `eq` only
                            return match op {
                                Eq => b(self, a.id == c.id),
                                Ne => b(self, a.id != c.id),
                                _ => V::Never,
                            };
                        }
                    }
                }
                _ if is_tag(x) || is_tag(y) => {
                    // a tag is equal only to itself
                    return match op {
                        Eq => b(self, false),
                        Ne => b(self, true),
                        _ => V::Never,
                    };
                }
                // neither side has a value for the pair, so the operator has none (section 9)
                _ => return V::Never,
            }
        };
        let ord = ord.unwrap();
        let r = match (op, ord) {
            (Eq, o) => o == Some(Ordering::Equal),
            (Ne, o) => o != Some(Ordering::Equal),
            (_, None) => false,
            (Lt, Some(o)) => o == Ordering::Less,
            (Le, Some(o)) => o != Ordering::Greater,
            (Gt, Some(o)) => o == Ordering::Greater,
            (Ge, Some(o)) => o != Ordering::Less,
        };
        b(self, r)
    }

    fn compare_lists(&mut self, op: ast::Compare, x: &ListV, y: &ListV, span: Span) -> R<V> {
        if x.tail.is_some() || y.tail.is_some() {
            return unsupported(span, "comparing lists whose members are not all known");
        }
        // member by member
        let n = x.items.len().min(y.items.len());
        let mut eq_acc = V::Val(self.cx.bool_val(true));
        for i in 0..n {
            let e = self.compare(
                ast::Compare::Eq,
                x.items[i].clone(),
                y.items[i].clone(),
                span,
            )?;
            match op {
                ast::Compare::Eq | ast::Compare::Ne => {
                    eq_acc = self.logic(ast::BinOp::And, eq_acc, e, span)?;
                }
                _ => {
                    if e.bool_val() == Some(true) {
                        continue;
                    }
                    if e.bool_val() == Some(false) {
                        return self.compare(op, x.items[i].clone(), y.items[i].clone(), span);
                    }
                    return unsupported(span, "ordering lists whose members are not known");
                }
            }
        }
        match op {
            ast::Compare::Eq | ast::Compare::Ne => {
                if x.items.len() != y.items.len() {
                    eq_acc = V::Val(self.cx.bool_val(false));
                }
                if op == ast::Compare::Ne {
                    self.not(eq_acc, span)
                } else {
                    Ok(eq_acc)
                }
            }
            _ => {
                let (a, b) = (x.items.len() as i64, y.items.len() as i64);
                Ok(self.compare_vals(op, &Value::int(a), &Value::int(b)))
            }
        }
    }

    fn compare_res(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        let (ka, kb) = (set_nk(&a), set_nk(&b));
        let bd = self.cx.d_bool.clone();
        // values that are known to be of kinds that never compare equal
        // (two numbers of different kinds may still be equal: an exact number and a float
        // compare exactly, section 2, so kinds of number are not "apart" here)
        let numbers = |k: NK| matches!(k, NK::Exact | NK::F64 | NK::F32);
        if matches!(op, ast::Compare::Eq | ast::Compare::Ne)
            && !(numbers(ka) && numbers(kb))
            && self.disjoint(&a, &b)?
        {
            return Ok(V::Val(self.cx.bool_val(op == ast::Compare::Ne)));
        }
        if !matches!(op, ast::Compare::Eq | ast::Compare::Ne)
            && (ka == NK::Not && kb != NK::Not || kb == NK::Not && ka != NK::Not)
        {
            return Ok(V::Never);
        }
        let k = if ka == NK::Exact && kb == NK::Exact {
            NK::Exact
        } else {
            NK::Unknown
        };
        let (Some(ta), Some(tb)) = (self.as_kind(&a, k), self.as_kind(&b, k)) else {
            return unsupported(span, "this comparison");
        };
        let t = match op {
            ast::Compare::Eq => self.cx.term(Term::Prim(Op::Eq, vec![ta, tb]), bd),
            ast::Compare::Ne => {
                let e = self.cx.term(Term::Prim(Op::Eq, vec![ta, tb]), bd);
                self.cx.not_term(e)
            }
            ast::Compare::Lt => self.cx.term(Term::Prim(Op::Lt, vec![ta, tb]), bd),
            ast::Compare::Le => self.cx.term(Term::Prim(Op::Le, vec![ta, tb]), bd),
            ast::Compare::Gt => self.cx.term(Term::Prim(Op::Lt, vec![tb, ta]), bd),
            ast::Compare::Ge => self.cx.term(Term::Prim(Op::Le, vec![tb, ta]), bd),
        };
        // an exact number and a float not known: compared exactly as the program runs (the
        // prover takes numbers of different kinds as never equal, which is not so here)
        if numbers(ka) && numbers(kb) && ka != kb {
            if let Some(k) = self.cx.term_const_bool(t) {
                return Ok(V::Val(self.cx.bool_val(k)));
            }
            let b = self.builtin("Bool").unwrap();
            return Ok(V::Res(t, Rc::new(b)));
        }
        Ok(self.bool_res(t))
    }

    /// A Bool term as a value: known when the prover can tell.
    pub fn bool_res(&mut self, t: TermId) -> V {
        if let Some(k) = self.cx.term_const_bool(t) {
            return V::Val(self.cx.bool_val(k));
        }
        match self.cx.prove(t) {
            V3::Yes => V::Val(self.cx.bool_val(true)),
            V3::No => V::Val(self.cx.bool_val(false)),
            V3::Unknown => {
                let b = self.builtin("Bool").unwrap();
                V::Res(t, Rc::new(b))
            }
        }
    }

    fn bool_term(&mut self, v: &V) -> Option<TermId> {
        match v {
            V::Val(x) => self.cx.as_bool(x).map(|k| self.cx.const_bool(k)),
            V::Res(t, _) => Some(*t),
            V::Choice(..) => self.term_of(v),
            _ => None,
        }
    }

    pub fn logic(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        let a = self.need(a, span)?;
        let b = self.need(b, span)?;
        match (&a, &b) {
            (V::Never, _) | (_, V::Never) => return Ok(V::Never),
            (V::Guarded(c, x), _) => {
                let r = self.logic(op, (**x).clone(), b.clone(), span)?;
                return Ok(guard(*c, r));
            }
            (_, V::Guarded(c, x)) => {
                let r = self.logic(op, a.clone(), (**x).clone(), span)?;
                return Ok(guard(*c, r));
            }
            _ => {}
        }
        let is_bool = |ev: &Ev, v: &V| match v {
            V::Val(x) => ev.cx.as_bool(x).is_some(),
            V::Res(t, _) => *ev.cx.term_desc[*t as usize] == *ev.cx.d_bool,
            V::Choice(..) => true,
            _ => false,
        };
        if !is_bool(self, &a) || !is_bool(self, &b) {
            // `and` and `or` are for Bools
            return Ok(V::Never);
        }
        let (Some(x), Some(y)) = (self.bool_term(&a), self.bool_term(&b)) else {
            return unsupported(span, "this combination of Bools");
        };
        let t = if op == ast::BinOp::And {
            self.cx.and_term(x, y)
        } else {
            self.cx.or_term(x, y)
        };
        Ok(self.bool_res(t))
    }

    pub fn not(&mut self, a: V, span: Span) -> R<V> {
        let a = self.need(a, span)?;
        match &a {
            V::Never => return Ok(V::Never),
            V::Guarded(c, x) => {
                let r = self.not((**x).clone(), span)?;
                return Ok(guard(*c, r));
            }
            V::Val(x) => {
                return Ok(match self.cx.as_bool(x) {
                    Some(k) => V::Val(self.cx.bool_val(!k)),
                    None => V::Never,
                })
            }
            _ => {}
        }
        match self.bool_term(&a) {
            Some(t) => {
                let n = self.cx.not_term(t);
                Ok(self.bool_res(n))
            }
            None => Ok(V::Never),
        }
    }

    // ------------------------------------------------------------------ fields of scalars

    /// The fields a number or a text has already (section 10).
    pub fn scalar_field(&mut self, v: V, name: &str, span: Span) -> R<V> {
        let v = self.need(v, span)?;
        if super::opfields::OP_FIELDS.contains(&name) && matches!(v, V::Val(_) | V::Res(..)) {
            return self.provided_op_field(&v, name, span);
        }
        match v {
            V::Never => Ok(V::Never),
            V::Choice(c, a, b) => {
                let x = self.scalar_field((*a).clone(), name, span)?;
                let y = self.scalar_field((*b).clone(), name, span)?;
                Ok(self.choice(c, x, y))
            }
            V::Guarded(c, x) => {
                let y = self.scalar_field((*x).clone(), name, span)?;
                Ok(guard(c, y))
            }
            V::Val(x) => self.value_field(&x, name, span),
            V::Res(t, s) => self.res_field(t, &s, name, span),
            V::Struct(_) | V::List(_) => self.get_field(v, name, span),
            _ => err(
                "E-NO-FIELD",
                span,
                format!("nothing says this value has a field `{name}`"),
            ),
        }
    }

    fn value_field(&mut self, x: &Value, name: &str, span: Span) -> R<V> {
        match (x, name) {
            (Value::Num(r), "abs") => Ok(self.num(num_traits::Signed::abs(r))),
            (Value::Num(r), "floor") => Ok(self.num(r.floor())),
            (Value::Num(r), "ceil") => Ok(self.num(r.ceil())),
            (Value::Num(r), "round") => Ok(self.num(crate::value::rat_round(r))),
            (Value::Num(r), "float") => Ok(V::Val(Value::F64(rat_to_f64(r)))),
            (Value::Num(r), "float32") => Ok(V::Val(Value::F32(rat_to_f32(r)))),
            (Value::F64(f), _) => Ok(V::Val(match name {
                "abs" => Value::F64(f.abs()),
                "floor" => Value::F64(f.floor()),
                "ceil" => Value::F64(f.ceil()),
                "round" => Value::F64(f.round()),
                "float" => Value::F64(*f),
                "float32" => Value::F32(*f as f32),
                "trim" | "upper" | "lower" | "chars" | "int" => {
                    return err(
                        "E-NO-FIELD",
                        span,
                        format!("nothing says this value has a field `{name}`"),
                    )
                }
                _ => return self.no_scalar_field(name, span),
            })),
            (Value::F32(f), _) => Ok(V::Val(match name {
                "abs" => Value::F32(f.abs()),
                "floor" => Value::F32(f.floor()),
                "ceil" => Value::F32(f.ceil()),
                "round" => Value::F32(f.round()),
                "float" => Value::F64(*f as f64),
                "float32" => Value::F32(*f),
                "trim" | "upper" | "lower" | "chars" | "int" => {
                    return err(
                        "E-NO-FIELD",
                        span,
                        format!("nothing says this value has a field `{name}`"),
                    )
                }
                _ => return self.no_scalar_field(name, span),
            })),
            (Value::Str(s), "len") => Ok(V::Val(Value::int(s.chars().count() as i64))),
            // a text's fields are not a number's (section 10): not something still to build
            (Value::Num(_), "trim" | "upper" | "lower" | "chars" | "int") => err(
                "E-NO-FIELD",
                span,
                format!("nothing says this value has a field `{name}`"),
            ),
            _ => self.no_scalar_field(name, span),
        }
    }

    fn no_scalar_field(&mut self, name: &str, span: Span) -> R<V> {
        match name {
            "type" | "graph" | "show" | "trim" | "upper" | "lower" | "chars" | "int" | "add"
            | "sub" | "mul" | "div" | "rem" | "eq" | "cmp" => unsupported(
                span,
                &format!("the field `.{name}` of this value (sections 6, 9 and 10)"),
            ),
            _ => err(
                "E-NO-FIELD",
                span,
                format!("nothing says this value has a field `{name}`"),
            ),
        }
    }

    fn res_field(&mut self, t: TermId, s: &V, name: &str, span: Span) -> R<V> {
        let k = set_nk(s);
        match (k, name) {
            (NK::Exact, "abs") => {
                let t0 = self.cx.term(
                    Term::Prim(Op::Abs, vec![t]),
                    range(None, None, self.cx.whole(t, true)),
                );
                let iv = self.cx.interval(t0, true);
                let d = range(iv.lo, iv.hi, self.cx.whole(t, true));
                let t1 = self.cx.term(Term::Prim(Op::Abs, vec![t]), d.clone());
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            (NK::Exact, "floor" | "ceil" | "round") => {
                if self.cx.whole(t, true) {
                    return Ok(V::Res(t, Rc::new(s.clone())));
                }
                // no term of the residual layer rounds an exact number yet: what is known
                // is the set it lies in
                let iv = self.cx.interval(t, true);
                let one = rat(1);
                let d = range(
                    iv.lo.map(|l| l.floor() - one.clone()),
                    iv.hi.map(|h| h.ceil() + one.clone()),
                    true,
                );
                let n = self.fresh_sym(d.clone());
                Ok(V::Res(n, Rc::new(V::Ty(d))))
            }
            (NK::Exact, "float") => {
                let d = Rc::new(Desc::F64);
                let t1 = self.cx.term(Term::Prim(Op::ToF64, vec![t]), d.clone());
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            (NK::Exact, "float32") => {
                let d = Rc::new(Desc::F32);
                let t1 = self.cx.term(Term::Prim(Op::ToF32, vec![t]), d.clone());
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            (NK::F64 | NK::F32, "abs") => {
                let d = self.cx.term_desc[t as usize].clone();
                let t1 = self.cx.term(Term::Prim(Op::Abs, vec![t]), d.clone());
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            (NK::F64 | NK::F32, "float" | "float32" | "floor" | "ceil" | "round") => {
                let d = Rc::new(if name == "float" || (name != "float32" && k == NK::F64) {
                    Desc::F64
                } else {
                    Desc::F32
                });
                let same = (name == "float" && k == NK::F64) || (name == "float32" && k == NK::F32);
                if same {
                    return Ok(V::Res(t, Rc::new(s.clone())));
                }
                let t1 = match name {
                    "float" => self.cx.term(Term::Prim(Op::ToF64, vec![t]), d.clone()),
                    "float32" => self.cx.term(Term::Prim(Op::ToF32, vec![t]), d.clone()),
                    // `floor`, `ceil`, `round` of a float not known: Rust's, as the program runs
                    _ => {
                        let ty = if *d == Desc::F64 { "f64" } else { "f32" };
                        let i = self.library_rust_fn(
                            &format!("{ty}::{name}"),
                            vec![d.clone()],
                            d.clone(),
                            None,
                        );
                        self.cx.term(Term::Extern(i, vec![t]), d.clone())
                    }
                };
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            (NK::Not, "len") if matches!(s, V::Ty(d) if matches!(**d, Desc::Str)) => {
                let d = range(Some(rat(0)), None, true);
                let t1 = self.cx.term(Term::Prim(Op::TextLen, vec![t]), d.clone());
                Ok(V::Res(t1, Rc::new(V::Ty(d))))
            }
            _ => self.no_scalar_field(name, span),
        }
    }
}
