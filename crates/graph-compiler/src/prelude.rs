//! The prelude (spec sections 12 and 13): numbers, tests, maps, vectors and text.

use crate::cx::*;
use crate::eval::Tri;
use crate::facts::V3;
use crate::types::{any, num_kind, NumKind};
use crate::value::*;
use num_traits::{Signed, ToPrimitive, Zero};
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Prelude definitions written in the language itself.
pub const PRELUDE_SRC: &str = r#"
Int = (Rational & ((v) -> (is_whole(v))));
Nat = (Int & ((v) -> (0 <= v)));
Int8 = (Int & ((v) -> (-128 <= v & v <= 127)));
Int16 = (Int & ((v) -> (-32768 <= v & v <= 32767)));
Int32 = (Int & ((v) -> (-2147483648 <= v & v <= 2147483647)));
Int64 = (Int & ((v) -> (-9223372036854775808 <= v & v <= 9223372036854775807)));
Int128 = (Int & ((v) -> (-170141183460469231731687303715884105728 <= v & v <= 170141183460469231731687303715884105727)));
UInt8 = (Int & ((v) -> (0 <= v & v <= 255)));
UInt16 = (Int & ((v) -> (0 <= v & v <= 65535)));
UInt32 = (Int & ((v) -> (0 <= v & v <= 4294967295)));
UInt64 = (Int & ((v) -> (0 <= v & v <= 18446744073709551615)));
NonZero = (Rational & ((v) -> (v != 0)));
Index = n -> (Int & ((v) -> (0 <= v & v < n)));
Optional = T -> (Some(T) | None);
entries = m -> (map(keys(m), k -> (k, m(k))));
at = (xs, i) -> (xs(i));
__show_items = (xs) -> (
    fold(
        xs,
        "": Str,
        (acc, x) -> (if text_len(acc) == 0 then show(x) else format("{}, {}", acc, show(x)))
    )
);
__show_entries = (m) -> (
    fold_entries(
        m,
        "": Str,
        (acc, k, v) -> (
            if text_len(acc) == 0 then format("{}: {}", show(k), show(v)) else format(
                "{}, {}: {}",
                acc,
                show(k),
                show(v)
            )
        )
    )
);
// The module `list`. Its names are reached as `list.take`, so they take no names from
// programs: nothing is ever shadowed, and a prelude name is a name no program can use.
list = (
    any_of = (xs, p) -> (fold(xs, false: Bool, (acc, x) -> (acc | p(x))));
    all_of = (xs, p) -> (fold(xs, true: Bool, (acc, x) -> (acc & p(x))));
    count = (xs, p) -> (len(filter(xs, p)));
    find = (xs, p) -> (filter(xs, p) -> (() => None, (x, ..rest) => Some(x)));
    first = xs -> (xs -> (() => None, (x, ..rest) => Some(x)));
    take = (xs, n) -> (slice(xs, 0, min(n, len(xs))));
    drop = (xs, n) -> (slice(xs, min(n, len(xs)), len(xs)));
    reverse = xs -> (n = len(xs); map(range(n), i -> (xs(n - 1 - i))));
    zip = (a, b) -> (n = min(len(a), len(b)); map(range(n), i -> (a(i), b(i))));
    zip_with = (a, b, f) -> (n = min(len(a), len(b)); map(range(n), i -> (f(a(i), b(i)))));
    (
        any = any_of,
        all = all_of,
        count = count,
        find = find,
        first = first,
        take = take,
        drop = drop,
        reverse = reverse,
        zip = zip,
        zip_with = zip_with,
        sum = __list_sum,
        sort = __list_sort,
        sort_by = __list_sort_by,
        collect = __list_collect,
        try_map = (xs, f) -> (__list_collect(map(xs, f)))
    )
);
"#;

pub const BUILTINS: &[(&str, Builtin)] = &[
    ("add", Builtin::Add),
    ("sub", Builtin::Sub),
    ("mul", Builtin::Mul),
    ("div", Builtin::Div),
    ("rem", Builtin::Rem),
    ("neg", Builtin::Neg),
    ("not", Builtin::Not),
    ("eq", Builtin::Eq),
    ("lt", Builtin::Lt),
    ("le", Builtin::Le),
    ("same", Builtin::Same),
    ("quot", Builtin::Quot),
    ("min", Builtin::Min),
    ("max", Builtin::Max),
    ("abs", Builtin::Abs),
    ("is_whole", Builtin::IsWhole),
    ("check", Builtin::Check),
    ("is", Builtin::Is),
    ("wrap", Builtin::Wrap),
    ("saturate", Builtin::Saturate),
    ("to_float64", Builtin::ToFloat64),
    ("to_float32", Builtin::ToFloat32),
    ("float_to_int", Builtin::FloatToInt),
    ("floor", Builtin::Floor),
    ("ceil", Builtin::Ceil),
    ("round", Builtin::Round),
    ("len", Builtin::Len),
    ("has", Builtin::Has),
    ("get", Builtin::Get),
    ("keys", Builtin::Keys),
    ("values", Builtin::Values),
    ("dissoc", Builtin::Dissoc),
    ("concat", Builtin::Concat),
    ("push", Builtin::Push),
    ("slice", Builtin::Slice),
    ("range", Builtin::Range),
    ("map", Builtin::Map),
    ("map_values", Builtin::MapValues),
    ("filter", Builtin::Filter),
    ("fold", Builtin::Fold),
    ("fold_entries", Builtin::FoldEntries),
    ("text_len", Builtin::TextLen),
    ("text_concat", Builtin::TextConcat),
    ("format", Builtin::Format),
    ("behaviour", Builtin::Behaviour),
    ("List", Builtin::List),
    ("Map", Builtin::MapType),
    ("Set", Builtin::Set),
    ("only", Builtin::Only),
    ("__require", Builtin::Require),
    ("one_of", Builtin::OneOf),
    ("Events", Builtin::Events),
    ("Kept", Builtin::Kept),
    ("Source", Builtin::Source),
];

fn dispatch_name(b: Builtin) -> Option<&'static str> {
    Some(match b {
        Builtin::Add => "add",
        Builtin::Sub => "sub",
        Builtin::Mul => "mul",
        Builtin::Div => "div",
        Builtin::Rem => "rem",
        Builtin::Neg => "neg",
        Builtin::Not => "not",
        Builtin::Eq => "eq",
        Builtin::Lt => "lt",
        Builtin::Le => "le",
        _ => return None,
    })
}

impl Cx {
    /// The members of a run-time value's type, when it is a union of tags.
    pub(crate) fn tag_members(&self, v: &AV) -> Option<Vec<Rc<Desc>>> {
        let AV::Res(_, d) = v else { return None };
        match &**d {
            Desc::Union(ms) if *d != self.d_bool && ms.iter().all(|m| matches!(**m, Desc::Tag(..))) => Some(ms.clone()),
            _ => None,
        }
    }

    /// `f` of the value as each member it may be, chosen by a test of its tag.
    pub(crate) fn over_members(&mut self, v: &AV, ms: &[Rc<Desc>], span: Span, f: &dyn Fn(&mut Self, AV) -> R<AV>) -> R<AV> {
        let Some((m, rest)) = ms.split_first() else { return Ok(AV::Never) };
        // the test may record what it found; that holds only inside its branch
        let mark = self.mark();
        let tested = self.test_member(v, m, span);
        self.reset(mark);
        let (tri, n) = tested?;
        match tri {
            crate::eval::Tri::Yes => f(self, n),
            crate::eval::Tri::No => self.over_members(v, rest, span, f),
            crate::eval::Tri::Test(c) => {
                let ra = self.in_branch(c, true, |cx| f(cx, n))?;
                let rb = self.in_branch(c, false, |cx| cx.over_members(v, rest, span, f))?;
                self.join(c, &ra, &rb, span)
            }
        }
    }
}

/// The module `text`: `text::split(s, ",")`.
pub const TEXT_MODULE: &[(&str, Builtin)] = &[
    ("len", Builtin::TextLen),
    ("concat", Builtin::TextConcat),
    ("contains", Builtin::Text(TextOp::Contains)),
    ("starts_with", Builtin::Text(TextOp::StartsWith)),
    ("ends_with", Builtin::Text(TextOp::EndsWith)),
    ("find", Builtin::Text(TextOp::Find)),
    ("split", Builtin::Text(TextOp::Split)),
    ("join", Builtin::Text(TextOp::Join)),
    ("trim", Builtin::Text(TextOp::Trim)),
    ("upper", Builtin::Text(TextOp::Upper)),
    ("lower", Builtin::Text(TextOp::Lower)),
    ("replace", Builtin::Text(TextOp::Replace)),
    ("chars", Builtin::Text(TextOp::Chars)),
    ("substring", Builtin::Text(TextOp::Substring)),
    ("parse_int", Builtin::Text(TextOp::ParseInt)),
    ("parse_float", Builtin::Text(TextOp::ParseFloat)),
];

pub fn show_behaviour() -> Value {
    Value::Behaviour("show".into(), Some(Rc::new(Value::Builtin(Builtin::Show))))
}

pub(crate) fn takes_one(b: Builtin) -> bool {
    arity(b) == 1 && !matches!(b, Builtin::Format | Builtin::Behaviour)
}

fn arity(b: Builtin) -> usize {
    use Builtin::*;
    match b {
        Neg | Not | Abs | IsWhole | ToFloat64 | ToFloat32 | FloatToInt | Floor | Ceil | Round | Len | Keys | Values
        | Range | TextLen | Events | Show | Only | List | Set => 1,
        Lists(ListOp::Sum | ListOp::Sort | ListOp::Collect) => 1,
        Text(TextOp::Trim | TextOp::Upper | TextOp::Lower | TextOp::Chars | TextOp::ParseInt | TextOp::ParseFloat) => 1,
        Slice | Fold | FoldEntries | Text(TextOp::Replace | TextOp::Substring) => 3,
        Here => 0,
        _ => 2,
    }
}

impl Cx {
    pub(crate) fn num_class(&mut self, a: &AV) -> Option<NumKind> {
        match a {
            AV::Known(Value::Num(_)) => Some(NumKind::Exact),
            AV::Known(Value::F64(_)) => Some(NumKind::F64),
            AV::Known(Value::F32(_)) => Some(NumKind::F32),
            AV::Res(_, d) => num_kind(d),
            _ => None,
        }
    }

    pub(crate) fn tag_impl(&mut self, a: &AV, name: &str, span: Span) -> R<Option<Value>> {
        let k = match a {
            AV::PTag(k, _) | AV::Known(Value::Tag(k, _)) => k.clone(),
            _ => return self.type_impl(a, name, span),
        };
        if let Some(pos) = self.pending_impls.iter().position(|p| p.0 == k.id) {
            let (_, e, env) = self.pending_impls.remove(pos);
            match self.eval(&e, &env)? {
                AV::Known(Value::Map(m)) => {
                    for (key, f) in m.iter() {
                        match key {
                            Value::Kw(n) if f.is_function() => {
                                k.impls.borrow_mut().insert(n.to_string(), f.clone());
                            }
                            _ => return err("E-SYNTAX", e.span, "an `impl` map takes keywords to functions"),
                        }
                    }
                }
                _ => return err("E-SYNTAX", e.span, "an `impl` clause must be a map of known functions"),
            }
        }
        let f = k.impls.borrow().get(name).cloned();
        match f {
            Some(f) => Ok(Some(f)),
            None => self.type_impl(a, name, span),
        }
    }

    /// The map of an `impl`: keywords to known functions.
    pub(crate) fn impl_map(&mut self, e: &graph_syntax::Expr, env: &Env) -> R<std::collections::HashMap<String, Value>> {
        let mut out = std::collections::HashMap::new();
        match self.eval(e, env)? {
            AV::Known(Value::Map(m)) => {
                for (key, f) in m.iter() {
                    match key {
                        Value::Kw(n) if f.is_function() => {
                            out.insert(n.to_string(), f.clone());
                        }
                        _ => return err("E-SYNTAX", e.span, "an `impl` map takes keywords to functions"),
                    }
                }
            }
            _ => return err("E-SYNTAX", e.span, "an `impl` clause must be a map of known functions"),
        }
        Ok(out)
    }

    /// The behaviour `name` of the first `impl Type` that provably holds the value.
    fn type_impl(&mut self, a: &AV, name: &str, span: Span) -> R<Option<Value>> {
        // an interface is functions under keywords: a value that holds a function under
        // this name has this behaviour
        let key = Value::kw(name);
        let own = match a {
            AV::Known(Value::Map(m)) => m.get(&key).cloned(),
            AV::PMap(pm) => match pm.entries.get(&key) {
                Some(AV::Known(f)) => Some(f.clone()),
                _ => None,
            },
            _ => None,
        };
        if let Some(f) = own.filter(|f| f.is_function()) {
            return Ok(Some(f));
        }
        for i in 0..self.type_impls.len() {
            let Some(f) = self.type_impls[i].1.get(name).cloned() else { continue };
            let d = self.type_impls[i].0.clone();
            self.quiet += 1;
            let h = self.holds(a, &d, span);
            self.quiet -= 1;
            if h? == V3::Yes {
                return Ok(Some(f));
            }
        }
        Ok(None)
    }

    /// An open function applied: the definition belonging to the value, or to the first
    /// of several inputs, or else the default.
    pub(crate) fn apply_behaviour(&mut self, name: &str, default: Option<&Value>, v: AV, span: Span) -> R<AV> {
        if let AV::Choice(c, x, y) = &v {
            let (c, x, y) = (*c, x.clone(), y.clone());
            let ra = self.in_branch(c, true, |cx| cx.apply_behaviour(name, default, (*x).clone(), span))?;
            let rb = self.in_branch(c, false, |cx| cx.apply_behaviour(name, default, (*y).clone(), span))?;
            return self.join(c, &ra, &rb, span);
        }
        if let Some(f) = self.tag_impl(&v, name, span)? {
            return self.apply(&AV::Known(f), v, span, None);
        }
        // a run-time value that is one of several tags: each tag's own definition
        if let Some(ms) = self.tag_members(&v) {
            return self.over_members(&v, &ms, span, &|cx, m| cx.apply_behaviour(name, default, m, span));
        }
        if let Some(args) = Self::spread(&v).filter(|a| !a.is_empty()) {
            if let Some(ms) = self.tag_members(&args[0]) {
                let args = args.clone();
                return self.over_members(&args[0].clone(), &ms, span, &|cx, m| {
                    let mut a = args.clone();
                    a[0] = m;
                    let v = cx.vector_of(a);
                    cx.apply_behaviour(name, default, v, span)
                });
            }
            if let AV::Choice(c, x, y) = &args[0] {
                let with = |cx: &mut Self, first: &AV| {
                    let mut a = args.clone();
                    a[0] = first.clone();
                    let v = cx.vector_of(a);
                    cx.apply_behaviour(name, default, v, span)
                };
                let ra = self.in_branch(*c, true, |cx| with(cx, x))?;
                let rb = self.in_branch(*c, false, |cx| with(cx, y))?;
                return self.join(*c, &ra, &rb, span);
            }
            if let Some(f) = self.tag_impl(&args[0], name, span)? {
                return self.apply(&AV::Known(f), v, span, None);
            }
        }
        // a value known only by an interface type: the function its type promises
        let first = Self::spread(&v).and_then(|a| a.first().cloned());
        for x in [Some(v.clone()), first].into_iter().flatten() {
            if let AV::Res(_, d) = &x {
                if matches!(&**d, Desc::MapT(mt) if mt.entries.get(&Value::kw(name)).is_some_and(|e| e.0 && matches!(*e.1, Desc::FnT { .. }))) {
                    self.quiet += 1;
                    let got = self.apply_kw(name, x.clone(), span);
                    self.quiet -= 1;
                    match got {
                        // only its type is known (a function is checked at its definition
                        // with an arbitrary member of the interface): any function of that type
                        Ok(AV::Res(_, fd)) if matches!(*fd, Desc::FnT { .. }) => {
                            self.next_sym += 1;
                            let f = AV::Known(Value::Opaque(fd, self.next_sym));
                            return self.apply(&f, v, span, None);
                        }
                        Ok(f) => return self.apply(&f, v, span, None),
                        Err(_) => {}
                    }
                }
            }
        }
        match default {
            Some(f) => self.apply(&AV::Known(f.clone()), v, span, None),
            None => {
                let st = self.static_type(&v);
                err("E-NO-BEHAVIOUR", span, format!("`{name}` has no definition for a value of type `{st}`; give one with `impl`"))
            }
        }
    }

    pub fn sized_of(&self, d: &Rc<Desc>) -> Option<(u32, bool)> {
        let name = &self.sized.iter().find(|s| &s.1 == d)?.0;
        let signed = name.starts_with("Int");
        let bits = name.trim_start_matches("UInt").trim_start_matches("Int").parse().ok()?;
        Some((bits, signed))
    }

    pub(crate) fn mismatch(&mut self, span: Span) -> AV {
        let s = match self.call_sites.last() {
            Some(s) => *s,
            None => self.site(span),
        };
        let _ = span;
        AV::Known(Value::Tag(self.t_mismatch.clone(), Some(Rc::new(Value::Site(s)))))
    }

    pub(crate) fn nonzero(&mut self, t: TermId, span: Span) -> R<()> {
        let zero = self.const_term(Value::int(0));
        let eq = self.term(Term::Prim(Op::Eq, vec![t, zero]), self.d_bool.clone());
        let g = self.not_term(eq);
        match self.prove(g) {
            V3::Yes => Ok(()),
            V3::No => err("E-REFUTED", span, "the divisor is always zero"),
            V3::Unknown => err("E-UNPROVEN", span, "cannot establish that the divisor is not zero; compare it with 0 first"),
        }
    }

    pub(crate) fn whole_obligation(&mut self, t: TermId, span: Span) -> R<()> {
        if self.whole(t, true) || self.contradictory() {
            Ok(())
        } else {
            err("E-UNPROVEN", span, "cannot establish that this operand of `quot`/`rem` is a whole number")
        }
    }

    pub(crate) fn float_const(&mut self, a: &AV, to: NumKind, span: Span) -> R<AV> {
        match a {
            AV::Known(Value::Num(r)) => {
                let v = match to {
                    NumKind::F64 => {
                        let f = rat_to_f64(r);
                        if !f.is_finite() {
                            return err("E-LITERAL-RANGE", span, "this exact number has no finite value in Float64");
                        }
                        Value::F64(f)
                    }
                    _ => {
                        let f = rat_to_f32(r);
                        if !f.is_finite() {
                            return err("E-LITERAL-RANGE", span, "this exact number has no finite value in Float32");
                        }
                        Value::F32(f)
                    }
                };
                Ok(AV::Known(v))
            }
            _ => err("E-NUMBER-MIX", span, "a float and a run-time exact number in one operation; convert with `to_float64` or `to_float32`"),
        }
    }

    /// A residual choice among exact constants, taken apart again: where it meets a float
    /// or a division, each constant is used exactly, on its own side of the choice.
    pub(crate) fn unselect(&self, a: &AV) -> Option<AV> {
        fn go(cx: &Cx, t: TermId) -> Option<AV> {
            match &cx.terms[t as usize] {
                Term::Const(v @ Value::Num(_)) => Some(AV::Known(v.clone())),
                Term::Select(c, x, y) => Some(AV::Choice(*c, Rc::new(go(cx, *x)?), Rc::new(go(cx, *y)?))),
                _ => None,
            }
        }
        match a {
            AV::Res(t, _) if matches!(self.terms[*t as usize], Term::Select(..)) => go(self, *t),
            _ => None,
        }
    }

    pub(crate) fn arith(&mut self, b: Builtin, mut args: Vec<AV>, span: Span) -> R<AV> {
        if args.len() == 2 {
            let floaty = args.iter().any(|a| matches!(self.num_class(a), Some(NumKind::F64 | NumKind::F32)));
            if floaty || matches!(b, Builtin::Div) {
                if let Some(i) = args.iter().position(|a| self.unselect(a).is_some()) {
                    args[i] = self.unselect(&args[i]).unwrap();
                    let v = self.vector_of(args);
                    return self.apply(&AV::Known(Value::Builtin(b)), v, span, None);
                }
            }
        }
        let name = dispatch_name(b);
        let k0 = self.num_class(&args[0]);
        if k0.is_none() {
            if let Some(n) = name {
                if let Some(f) = self.tag_impl(&args[0], n, span)? {
                    let v = if args.len() == 1 { args.pop().unwrap() } else { self.vector_of(args) };
                    return self.apply(&AV::Known(f), v, span, None);
                }
            }
            if matches!(b, Builtin::Lt | Builtin::Le) && args.iter().all(|a| self.is_text(a)) {
                return self.text(if b == Builtin::Lt { TextOp::Lt } else { TextOp::Le }, args, span);
            }
            if b == Builtin::Eq {
                return self.eq_other(&args[0], &args[1], span);
            }
            let st = self.static_type(&args[0]);
            return err("E-NO-BEHAVIOUR", span, format!("`{}` is not defined for a value of `{st}`", name.unwrap_or("this")));
        }
        let mut kind = k0.unwrap();
        if args.len() == 2 {
            let k1 = match self.num_class(&args[1]) {
                Some(k) => k,
                None => {
                    let st = self.static_type(&args[1]);
                    return err("E-NO-BEHAVIOUR", span, format!("the second operand has type `{st}`, which is not a number"));
                }
            };
            if kind != k1 {
                match (kind, k1) {
                    (NumKind::Exact, f) => {
                        args[0] = self.float_const(&args[0], f, span)?;
                        kind = f;
                    }
                    (f, NumKind::Exact) => args[1] = self.float_const(&args[1], f, span)?,
                    _ => return err("E-NUMBER-MIX", span, "Float32 and Float64 in one operation"),
                }
            }
        }
        let cmp = matches!(b, Builtin::Lt | Builtin::Le | Builtin::Eq);
        // known operands
        if args.iter().all(|a| matches!(a, AV::Known(_))) {
            let vals: Vec<&Value> = args.iter().map(|a| if let AV::Known(v) = a { v } else { unreachable!() }).collect();
            return match kind {
                NumKind::Exact => {
                    let x = vals[0].as_num().unwrap();
                    let y = vals.get(1).map(|v| v.as_num().unwrap());
                    let r = match b {
                        Builtin::Add => x + y.unwrap(),
                        Builtin::Sub => x - y.unwrap(),
                        Builtin::Mul => x * y.unwrap(),
                        Builtin::Neg => -x,
                        Builtin::Abs => x.abs(),
                        Builtin::Min => x.min(y.unwrap()).clone(),
                        Builtin::Max => x.max(y.unwrap()).clone(),
                        Builtin::Div | Builtin::Quot | Builtin::Rem => {
                            let y = y.unwrap();
                            if y.is_zero() {
                                return err("E-REFUTED", span, "division by zero");
                            }
                            if b == Builtin::Div {
                                x / y
                            } else {
                                if !is_whole(x) || !is_whole(y) {
                                    return err("E-REFUTED", span, "`quot` and `rem` need whole numbers");
                                }
                                let q = rat_trunc(&(x / y));
                                if b == Builtin::Quot {
                                    q
                                } else {
                                    x - q * y
                                }
                            }
                        }
                        Builtin::Lt => return Ok(self.known_bool(x < y.unwrap())),
                        Builtin::Le => return Ok(self.known_bool(x <= y.unwrap())),
                        Builtin::Eq => return Ok(self.known_bool(x == y.unwrap())),
                        _ => unreachable!(),
                    };
                    Ok(AV::Known(Value::Num(r)))
                }
                NumKind::F64 => {
                    let f = |v: &Value| if let Value::F64(x) = v { *x } else { unreachable!() };
                    let x = f(vals[0]);
                    let y = vals.get(1).map(|v| f(v)).unwrap_or(0.0);
                    Ok(match b {
                        Builtin::Lt => self.known_bool(x < y),
                        Builtin::Le => self.known_bool(x <= y),
                        Builtin::Eq => self.known_bool(x == y),
                        _ => AV::Known(Value::F64(match b {
                            Builtin::Add => x + y,
                            Builtin::Sub => x - y,
                            Builtin::Mul => x * y,
                            Builtin::Div => x / y,
                            Builtin::Rem => x % y,
                            Builtin::Neg => -x,
                            Builtin::Abs => x.abs(),
                            Builtin::Min => x.min(y),
                            Builtin::Max => x.max(y),
                            _ => return err("E-NO-BEHAVIOUR", span, "this is not defined on floats"),
                        })),
                    })
                }
                NumKind::F32 => {
                    let f = |v: &Value| if let Value::F32(x) = v { *x } else { unreachable!() };
                    let x = f(vals[0]);
                    let y = vals.get(1).map(|v| f(v)).unwrap_or(0.0);
                    Ok(match b {
                        Builtin::Lt => self.known_bool(x < y),
                        Builtin::Le => self.known_bool(x <= y),
                        Builtin::Eq => self.known_bool(x == y),
                        _ => AV::Known(Value::F32(match b {
                            Builtin::Add => x + y,
                            Builtin::Sub => x - y,
                            Builtin::Mul => x * y,
                            Builtin::Div => x / y,
                            Builtin::Rem => x % y,
                            Builtin::Neg => -x,
                            Builtin::Abs => x.abs(),
                            Builtin::Min => x.min(y),
                            Builtin::Max => x.max(y),
                            _ => return err("E-NO-BEHAVIOUR", span, "this is not defined on floats"),
                        })),
                    })
                }
            };
        }
        // residual
        let mut ts = Vec::new();
        for a in &args {
            ts.push(self.materialize(a, span)?);
        }
        let op = match b {
            Builtin::Add => Op::Add,
            Builtin::Sub => Op::Sub,
            Builtin::Mul => Op::Mul,
            Builtin::Div => Op::Div,
            Builtin::Quot => Op::Quot,
            Builtin::Rem => Op::Rem,
            Builtin::Neg => Op::Neg,
            Builtin::Abs => Op::Abs,
            Builtin::Min => Op::Min,
            Builtin::Max => Op::Max,
            Builtin::Lt => Op::Lt,
            Builtin::Le => Op::Le,
            Builtin::Eq => Op::Eq,
            _ => unreachable!(),
        };
        if cmp {
            let t = self.term(Term::Prim(op, ts), self.d_bool.clone());
            return Ok(AV::Res(t, self.d_bool.clone()));
        }
        match kind {
            NumKind::Exact => {
                if matches!(b, Builtin::Div | Builtin::Quot | Builtin::Rem) {
                    self.nonzero(ts[1], span)?;
                }
                if matches!(b, Builtin::Quot | Builtin::Rem) {
                    self.whole_obligation(ts[0], span)?;
                    self.whole_obligation(ts[1], span)?;
                }
                let (x, y) = (ts[0], ts.get(1).copied());
                let t = self.exact_prim(op, ts);
                // what `min` and `max` mean, for the prover
                if let (Op::Min | Op::Max, Some(y)) = (op, y) {
                    for o in [x, y] {
                        let pair = if op == Op::Min { vec![t, o] } else { vec![o, t] };
                        let g = self.term(Term::Prim(Op::Le, pair), self.d_bool.clone());
                        self.learn(g, true, true);
                    }
                }
                Ok(AV::Res(t, self.term_desc[t as usize].clone()))
            }
            NumKind::F64 | NumKind::F32 => {
                if b == Builtin::Quot {
                    return err("E-NO-BEHAVIOUR", span, "`quot` is defined on whole numbers");
                }
                let d = Rc::new(if kind == NumKind::F64 { Desc::F64 } else { Desc::F32 });
                let t = self.term(Term::Prim(op, ts), d.clone());
                Ok(AV::Res(t, d))
            }
        }
    }

    /// `eq` on text, keywords and booleans is `same`.
    pub(crate) fn eq_other(&mut self, a: &AV, b: &AV, span: Span) -> R<AV> {
        let ok = |cx: &mut Cx, v: &AV| {
            let st = cx.static_type(v);
            match crate::types::tag_set(&st) {
                Some(ts) => ts.iter().all(|k| match k {
                    TagKey::Str | TagKey::Keyword => true,
                    TagKey::User(id) => *id == cx.t_true.id || *id == cx.t_false.id,
                    _ => false,
                }),
                None => false,
            }
        };
        if !ok(self, a) {
            let st = self.static_type(a);
            return err("E-NO-BEHAVIOUR", span, format!("`==` is not defined for a value of `{st}`; use `same`"));
        }
        self.same(a, b, span)
    }

    pub(crate) fn same(&mut self, a: &AV, b: &AV, span: Span) -> R<AV> {
        if let (AV::Known(x), AV::Known(y)) = (a, b) {
            return Ok(self.known_bool(x == y));
        }
        let (ta, tb) = (self.materialize(a, span)?, self.materialize(b, span)?);
        let t = self.term(Term::Same(ta, tb), self.d_bool.clone());
        Ok(AV::Res(t, self.d_bool.clone()))
    }

    pub(crate) fn known_vec(a: &AV) -> Option<Vec<AV>> {
        match a {
            AV::Known(Value::Map(m)) => as_vector(m).map(|v| v.into_iter().map(|x| AV::Known(x.clone())).collect()),
            AV::PMap(pm) if pm.rest.is_none() => as_vector(&pm.entries).map(|v| v.into_iter().cloned().collect()),
            _ => None,
        }
    }

    pub(crate) fn elem_desc(&mut self, d: &Rc<Desc>, span: Span) -> R<Rc<Desc>> {
        match &**d {
            Desc::VecT(ps, rest) => Ok(union_of(ps.iter().chain(rest.iter()).cloned().collect())),
            _ => err("E-NOT-APPLICABLE", span, format!("expected a list, found `{d}`")),
        }
    }

    /// `map`, `filter`, `fold`, `map_values` and `fold_entries` over a residual collection:
    /// a template node (spec 14.5).
    pub(crate) fn each(&mut self, kind: EachKind, coll: &AV, f: &AV, init: Option<AV>, span: Span) -> R<AV> {
        let ct = self.materialize(coll, span)?;
        let cd = match coll {
            AV::Res(_, d) => d.clone(),
            _ => self.static_type(coll),
        };
        let over_map = matches!(kind, EachKind::MapValues | EachKind::FoldEntries);
        let (kd, ed) = match &*cd {
            Desc::MapT(mt) if over_map && mt.entries.is_empty() && mt.pairs.len() == 1 => (Some(mt.pairs[0].0.clone()), mt.pairs[0].1.clone()),
            _ if over_map => return err("E-NOT-APPLICABLE", span, format!("expected a map of one key type, found `{cd}`")),
            _ => (None, self.elem_desc(&cd, span)?),
        };
        let folding = matches!(kind, EachKind::Fold | EachKind::FoldEntries);
        let acc_d = match (&init, self.fold_acc_ty.take()) {
            (Some(_), Some(d)) => Some(d),
            // the step says what set its first field is in: `{ acc: Int64, x: _, is: ... }`
            (Some(i), None) => {
                let said = match f {
                    AV::Known(Value::Fn(c)) if self.struct_fns.contains(&c.def.id) => c.def.params.first().and_then(|p| p.ty.clone()).map(|t| (t, c.env.clone())),
                    _ => None,
                };
                match said {
                    Some((t, env)) => {
                        let d = self.eval_type(&t, &env)?;
                        self.obligation(i, &d, span)?;
                        Some(d)
                    }
                    None => Some(self.static_type(i)),
                }
            }
            _ => None,
        };
        let tpl = self.templates.len();
        let mut params: Vec<Rc<Desc>> = acc_d.iter().cloned().collect();
        if kind == EachKind::FoldEntries {
            params.push(kd.clone().unwrap());
        }
        params.push(ed.clone());
        self.templates.push(Template { name: format!("{kind:?}").to_lowercase(), params: params.clone(), body: None, result: any(), captured: vec![] });
        let mut args = Vec::new();
        for (i, d) in params.iter().enumerate() {
            let t = self.term(Term::Param(tpl, i), d.clone());
            args.push(self.mk_res(t, d.clone(), span)?);
        }
        self.building.push(tpl);
        let arg = if args.len() == 1 { args.pop().unwrap() } else { self.vector_of(args) };
        // a lone vector would be spread over the inputs; wrap it (spec 7.3)
        let arg = if Self::known_vec(&arg).is_some() && !folding { self.vector_of(vec![arg]) } else { arg };
        // an element of `range(n)` is below `n`: what makes `xs(i)` provable in
        // `map(range(len(xs)), i -> (xs(i)))`
        let m = self.mark();
        if let (Term::Prim(Op::Range, n), false) = (self.terms[ct as usize].clone(), over_map) {
            let elem = self.term(Term::Param(tpl, params.len() - 1), ed.clone());
            let g = self.term(Term::Prim(Op::Lt, vec![elem, n[0]]), self.d_bool.clone());
            self.learn(g, true, false);
        }
        let r = self.apply(f, arg, span, None).map(|v| self.settle(&v));
        self.reset(m);
        self.building.pop();
        let r = r?;
        if kind == EachKind::Filter {
            self.obligation(&r, &self.d_bool.clone(), span)?;
        }
        if folding {
            self.obligation(&r, acc_d.as_ref().unwrap(), span)?;
        }
        let body = self.materialize(&r, span)?;
        let rd = if folding {
            acc_d.clone().unwrap()
        } else {
            match &r {
                AV::Res(_, d) => d.clone(),
                _ => self.term_desc[body as usize].clone(),
            }
        };
        self.templates[tpl].body = Some(body);
        self.templates[tpl].result = rd.clone();
        let captured = self.captured(tpl, body);
        self.templates[tpl].captured = captured.clone();
        let mut ts = vec![ct];
        if let Some(i) = &init {
            self.obligation(i, acc_d.as_ref().unwrap(), span)?;
            ts.push(self.materialize(i, span)?);
        }
        ts.extend(captured);
        let d = match kind {
            EachKind::Map => Rc::new(Desc::VecT(vec![], Some(rd))),
            EachKind::FlatMap => rd,
            EachKind::Filter => Rc::new(Desc::VecT(vec![], Some(ed))),
            EachKind::MapValues => Rc::new(Desc::MapT(MapTy { entries: BTreeMap::new(), pairs: vec![(kd.unwrap(), rd)], closed: true })),
            EachKind::Fold | EachKind::FoldEntries | EachKind::All => rd,
        };
        let t = self.term(Term::Each(kind, tpl, ts), d.clone());
        match kind {
            EachKind::Map | EachKind::MapValues => {
                let l = self.len_term(ct);
                self.len_fact(t, Op::Eq, l, 0)
            }
            EachKind::Filter => {
                let l = self.len_term(ct);
                self.len_fact(t, Op::Le, l, 0)
            }
            _ => {}
        }
        self.mk_res(t, d, span)
    }

    /// A residual map of one key type: (term, key type, value type).
    pub(crate) fn res_map(&mut self, a: &AV, what: &str, span: Span) -> R<(TermId, Rc<Desc>, Rc<Desc>, Rc<Desc>)> {
        let t = self.materialize(a, span)?;
        let d = self.term_desc[t as usize].clone();
        match &*d {
            Desc::MapT(mt) if mt.entries.is_empty() && mt.pairs.len() == 1 => Ok((t, mt.pairs[0].0.clone(), mt.pairs[0].1.clone(), d.clone())),
            _ => err("E-NOT-APPLICABLE", span, format!("`{what}` at run time needs a map of one key type, found `{d}`")),
        }
    }

    pub(crate) fn call2(&mut self, f: &AV, a: AV, b: AV, span: Span) -> R<AV> {
        let v = self.vector_of(vec![a, b]);
        self.apply(f, v, span, None)
    }

    pub(crate) fn call1(&mut self, f: &AV, a: AV, span: Span) -> R<AV> {
        let v = if Self::known_vec(&a).is_some() { self.vector_of(vec![a]) } else { a };
        self.apply(f, v, span, None)
    }

    pub fn apply_builtin(&mut self, b: Builtin, args: Vec<AV>, span: Span) -> R<AV> {
        use Builtin as B;
        if b == B::Format {
            return self.format(args, span);
        }
        if b == B::Behaviour {
            return match args.as_slice() {
                [AV::Known(Value::Kw(n))] => Ok(AV::Known(Value::Behaviour(n.clone(), None))),
                [AV::Known(Value::Kw(n)), AV::Known(f)] if f.is_function() => Ok(AV::Known(Value::Behaviour(n.clone(), Some(Rc::new(f.clone()))))),
                _ => err("E-ARITY", span, "`behaviour` takes a keyword, and optionally a default function"),
            };
        }
        if b == B::OneOf {
            // the members of a tuple, or the inputs themselves, as a set: each member that
            // is a set is that set, and any other value is the set of just that value
            let mut ms = Vec::new();
            for a in &args {
                let AV::Known(v) = a else {
                    return err("E-NOT-STATIC", span, "`one_of` needs values known when the program is compiled");
                };
                // a struct still waiting for fields is a member as it is
                if matches!(v, Value::Fn(c) if self.struct_fns.contains(&c.def.id)) {
                    ms.push(single(v.clone()));
                    continue;
                }
                ms.push(match self.lift(v, span) {
                    Ok(d) => d,
                    Err(Stop::Diag(d)) if d.code == "E-NOT-A-TYPE" => single(v.clone()),
                    Err(other) => return Err(other),
                });
            }
            return Ok(AV::Known(Value::Type(union_of(ms))));
        }
        if let B::Text(op) = b {
            return self.text(op, args, span);
        }
        if let B::Lists(op) = b {
            return self.list_op(op, args, span);
        }
        if args.len() != arity(b) {
            return err("E-ARITY", span, format!("this library entry works on {} things, and `of` gives {}", arity(b), args.len()));
        }
        match b {
            B::Add | B::Sub | B::Mul | B::Div | B::Rem | B::Neg | B::Eq | B::Lt | B::Le | B::Quot | B::Min | B::Max | B::Abs => {
                self.arith(b, args, span)
            }
            B::Not => match &args[0] {
                AV::Known(v) => match self.as_bool(v) {
                    Some(x) => Ok(self.known_bool(!x)),
                    None => match self.tag_impl(&args[0], "not", span)? {
                        Some(f) => self.apply(&AV::Known(f), args[0].clone(), span, None),
                        None => err("E-NO-BEHAVIOUR", span, format!("`not` has no definition for `{v}`")),
                    },
                },
                AV::Res(t, d) if self.include(d, &self.d_bool.clone(), span)? == V3::Yes => {
                    let n = self.not_term(*t);
                    Ok(AV::Res(n, self.d_bool.clone()))
                }
                other => match self.tag_impl(other, "not", span)? {
                    Some(f) => self.apply(&AV::Known(f), other.clone(), span, None),
                    None => err("E-NO-BEHAVIOUR", span, "`not` needs a `Bool`"),
                },
            },
            B::Same => self.same(&args[0], &args[1], span),
            B::IsWhole => match &args[0] {
                AV::Known(Value::Num(r)) => Ok(self.known_bool(is_whole(r))),
                AV::Res(t, d) if num_kind(d) == Some(NumKind::Exact) => {
                    let g = self.term(Term::Prim(Op::IsWhole, vec![*t]), self.d_bool.clone());
                    Ok(AV::Res(g, self.d_bool.clone()))
                }
                _ => err("E-NO-BEHAVIOUR", span, "`is_whole` needs an exact number"),
            },
            B::Check | B::Is => {
                let d = self.to_type(&args[0], span)?;
                let m = self.mark();
                let (tri, n) = self.test_member(&args[1], &d, span)?;
                let n = self.settle(&n);
                self.reset(m);
                if b == B::Is {
                    return Ok(match tri {
                        Tri::Yes => self.known_bool(true),
                        Tri::No => self.known_bool(false),
                        Tri::Test(t) => AV::Res(t, self.d_bool.clone()),
                    });
                }
                let mm = self.mismatch(span);
                match tri {
                    Tri::Yes => Ok(n),
                    Tri::No => Ok(mm),
                    Tri::Test(t) => self.join(t, &n, &mm, span),
                }
            }
            B::Wrap | B::Saturate => {
                let d = self.to_type(&args[0], span)?;
                let Some((bits, signed)) = self.sized_of(&d) else {
                    return err("E-NOT-A-TYPE", span, "the first of the two must be one of the sized integer sets (Int8 … Int128, UInt8 … UInt64)");
                };
                let iv = crate::facts::sized_iv(bits, signed);
                let (lo, hi) = (iv.lo.unwrap(), iv.hi.unwrap());
                match &args[1] {
                    AV::Known(Value::Num(x)) if is_whole(x) => {
                        let r = if b == B::Saturate {
                            x.clone().max(lo).min(hi)
                        } else {
                            let m = pow2(bits);
                            let mut r = (x - &lo) % &m;
                            if r.is_negative() {
                                r += &m;
                            }
                            r + lo
                        };
                        Ok(AV::Known(Value::Num(r)))
                    }
                    AV::Res(t, xd) if num_kind(xd) == Some(NumKind::Exact) => {
                        if !self.whole(*t, true) {
                            return err("E-UNPROVEN", span, "cannot establish that the value is a whole number");
                        }
                        let op = if b == B::Wrap { Op::Wrap { bits, signed } } else { Op::Saturate { bits, signed } };
                        let r = self.term(Term::Prim(op, vec![*t]), d.clone());
                        self.mk_res(r, d, span)
                    }
                    _ => err("E-REFUTED", span, "`wrap` and `saturate` need a whole number"),
                }
            }
            B::ToFloat64 | B::ToFloat32 => {
                let k = if b == B::ToFloat64 { NumKind::F64 } else { NumKind::F32 };
                match &args[0] {
                    AV::Known(Value::Num(_)) => self.float_const(&args[0], k, span),
                    AV::Res(t, xd) if num_kind(xd) == Some(NumKind::Exact) => {
                        let d = Rc::new(if k == NumKind::F64 { Desc::F64 } else { Desc::F32 });
                        let r = self.term(Term::Prim(if k == NumKind::F64 { Op::ToF64 } else { Op::ToF32 }, vec![*t]), d.clone());
                        Ok(AV::Res(r, d))
                    }
                    _ => err("E-NO-BEHAVIOUR", span, "this conversion needs an exact number"),
                }
            }
            B::FloatToInt => {
                let i64d = self.sized.iter().find(|s| s.0 == "Int64").unwrap().1.clone();
                match &args[0] {
                    AV::Known(Value::F64(_) | Value::F32(_)) => {
                        let x = match &args[0] {
                            AV::Known(Value::F64(x)) => *x,
                            AV::Known(Value::F32(x)) => *x as f64,
                            _ => unreachable!(),
                        };
                        let t = x.trunc();
                        if t.is_finite() && t >= -9223372036854775808.0 && t < 9223372036854775808.0 {
                            Ok(AV::Known(Value::Num(f64_to_rat(t).unwrap())))
                        } else {
                            Ok(self.mismatch(span))
                        }
                    }
                    AV::Res(t, xd) if matches!(num_kind(xd), Some(NumKind::F64 | NumKind::F32)) => {
                        let mm = self.mismatch(span);
                        let md = self.static_type(&mm);
                        let d = union_of(vec![i64d, md]);
                        let r = self.term(Term::Prim(Op::FloatToInt, vec![*t]), d.clone());
                        self.mk_res(r, d, span)
                    }
                    _ => err("E-NO-BEHAVIOUR", span, "`float_to_int` needs a float"),
                }
            }
            B::Floor | B::Ceil | B::Round => match &args[0] {
                AV::Known(Value::Num(x)) => Ok(AV::Known(Value::Num(match b {
                    B::Floor => rat_floor(x),
                    B::Ceil => rat_ceil(x),
                    _ => rat_round(x),
                }))),
                AV::Res(t, d) if num_kind(d) == Some(NumKind::Exact) => {
                    if self.whole(*t, true) {
                        Ok(args[0].clone())
                    } else {
                        err("E-UNBOUNDED", span, "a run-time exact number must be proven whole (spec 12.4), so rounding it is not available")
                    }
                }
                _ => err("E-NO-BEHAVIOUR", span, "this needs an exact number"),
            },
            B::Len => match &args[0] {
                AV::Known(Value::Map(m)) => Ok(AV::Known(Value::int(m.len() as i64))),
                AV::PMap(pm) if pm.rest.is_none() => Ok(AV::Known(Value::int(pm.entries.len() as i64))),
                AV::Res(t, d) => match &**d {
                    Desc::VecT(ps, _) => {
                        let ld = range(Some(rat(ps.len() as i64)), Some(pow2(63) - rat(1)), true);
                        let r = self.term(Term::Prim(Op::Len, vec![*t]), ld.clone());
                        Ok(AV::Res(r, ld))
                    }
                    Desc::MapT(_) => {
                        let ld = range(Some(rat(0)), Some(pow2(63) - rat(1)), true);
                        let r = self.term(Term::Prim(Op::Len, vec![*t]), ld.clone());
                        Ok(AV::Res(r, ld))
                    }
                    _ => err("E-NOT-APPLICABLE", span, format!("`len` needs a list or a struct, found `{d}`")),
                },
                AV::Source(_) => err("E-NOT-APPLICABLE", span, "a source cannot be passed to map functions"),
                _ => err("E-NOT-APPLICABLE", span, "`len` needs a list or a struct"),
            },
            B::Has | B::Get => {
                let known_map = match &args[0] {
                    AV::Known(Value::Map(m)) => Some(m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect::<BTreeMap<_, _>>()),
                    AV::PMap(pm) if pm.rest.is_none() => Some(pm.entries.clone()),
                    _ => None,
                };
                match (&known_map, &args[1]) {
                    (Some(m), AV::Known(k)) => {
                        if b == B::Has {
                            Ok(self.known_bool(m.contains_key(k)))
                        } else {
                            Ok(m.get(k).cloned().unwrap_or_else(|| AV::Known(Value::Tag(self.t_missing.clone(), Some(Rc::new(k.clone()))))))
                        }
                    }
                    _ => {
                        let mt = self.materialize(&args[0], span)?;
                        let kt = self.materialize(&args[1], span)?;
                        let md = self.term_desc[mt as usize].clone();
                        if !matches!(*md, Desc::MapT(_) | Desc::VecT(..)) {
                            return err("E-NOT-APPLICABLE", span, "`has` and `get` need a list or a struct");
                        }
                        if b == B::Has {
                            let r = self.term(Term::Prim(Op::Has, vec![mt, kt]), self.d_bool.clone());
                            return Ok(AV::Res(r, self.d_bool.clone()));
                        }
                        let vd = match &*md {
                            Desc::VecT(ps, rest) => union_of(ps.iter().chain(rest.iter()).cloned().collect()),
                            Desc::MapT(m) => union_of(m.entries.values().map(|e| e.1.clone()).chain(m.pairs.iter().map(|p| p.1.clone())).collect()),
                            _ => any(),
                        };
                        let kd = self.term_desc[kt as usize].clone();
                        let d = union_of(vec![vd, Rc::new(Desc::Tag(self.t_missing.clone(), Some(kd)))]);
                        let r = self.term(Term::Prim(Op::Get, vec![mt, kt]), d.clone());
                        Ok(AV::Res(r, d))
                    }
                }
            }
            B::Keys | B::Values => match &args[0] {
                AV::Known(Value::Map(m)) => Ok(AV::Known(Value::vector(if b == B::Keys { m.keys().cloned().collect() } else { m.values().cloned().collect() }))),
                AV::PMap(pm) if pm.rest.is_none() => {
                    let items = if b == B::Keys { pm.entries.keys().map(|k| AV::Known(k.clone())).collect() } else { pm.entries.values().cloned().collect() };
                    Ok(self.vector_of(items))
                }
                other => {
                    let (t, kd, vd, _) = self.res_map(other, "keys", span)?;
                    let (op, ed) = if b == B::Keys { (Op::Keys, kd) } else { (Op::Values, vd) };
                    let d = Rc::new(Desc::VecT(vec![], Some(ed)));
                    let r = self.term(Term::Prim(op, vec![t]), d.clone());
                    let l = self.len_term(t);
                    self.len_fact(r, Op::Eq, l, 0);
                    Ok(AV::Res(r, d))
                }
            },
            B::Dissoc => match (&args[0], &args[1]) {
                (AV::Known(Value::Map(m)), AV::Known(k)) => {
                    let was_vec = as_vector(m).is_some();
                    let mut n = (**m).clone();
                    n.remove(k);
                    if was_vec && as_vector(&n).is_none() {
                        return err("E-INDEX-UNPROVEN", span, "on a vector, `dissoc` may only remove the last position");
                    }
                    Ok(AV::Known(Value::map(n)))
                }
                (AV::PMap(pm), AV::Known(k)) if pm.rest.is_none() => {
                    let mut n = pm.entries.clone();
                    n.remove(k);
                    Ok(AV::PMap(Rc::new(PMapV { entries: n, rest: None })))
                }
                (m, k) => {
                    let (t, kd, _, d) = self.res_map(m, "dissoc", span)?;
                    self.obligation(k, &kd, span)?;
                    let kt = self.materialize(k, span)?;
                    let r = self.term(Term::Prim(Op::Dissoc, vec![t, kt]), d.clone());
                    Ok(AV::Res(r, d))
                }
            },
            B::Concat => match (Self::known_vec(&args[0]), Self::known_vec(&args[1])) {
                (Some(mut x), Some(y)) => {
                    x.extend(y);
                    Ok(self.vector_of(x))
                }
                _ => {
                    let (ta, tb) = (self.materialize(&args[0], span)?, self.materialize(&args[1], span)?);
                    let (da, db) = (self.term_desc[ta as usize].clone(), self.term_desc[tb as usize].clone());
                    let (ea, eb) = (self.elem_desc(&da, span)?, self.elem_desc(&db, span)?);
                    let d = Rc::new(Desc::VecT(vec![], Some(union_of(vec![ea, eb]))));
                    let r = self.term(Term::Prim(Op::Concat, vec![ta, tb]), d.clone());
                    let (la, lb) = (self.len_term(ta), self.len_term(tb));
                    let sum = self.exact_prim(Op::Add, vec![la, lb]);
                    self.len_fact(r, Op::Eq, sum, 0);
                    self.len_fact(r, Op::Le, la, 0);
                    Ok(AV::Res(r, d))
                }
            },
            B::Push => match Self::known_vec(&args[0]) {
                Some(mut x) => {
                    x.push(args[1].clone());
                    Ok(self.vector_of(x))
                }
                None => {
                    let ta = self.materialize(&args[0], span)?;
                    let da = self.term_desc[ta as usize].clone();
                    let ea = self.elem_desc(&da, span)?;
                    self.obligation(&args[1], &ea, span)?;
                    let tb = self.materialize(&args[1], span)?;
                    let r = self.term(Term::Prim(Op::Push, vec![ta, tb]), da.clone());
                    let la = self.len_term(ta);
                    self.len_fact(r, Op::Eq, la, 1);
                    Ok(AV::Res(r, da))
                }
            },
            B::Slice => match (Self::known_vec(&args[0]), &args[1], &args[2]) {
                (Some(x), AV::Known(Value::Num(i)), AV::Known(Value::Num(j))) => {
                    let (i, j) = (i.to_integer().to_usize(), j.to_integer().to_usize());
                    match (i, j) {
                        (Some(i), Some(j)) if i <= j && j <= x.len() => Ok(self.vector_of(x[i..j].to_vec())),
                        _ => err("E-REFUTED", span, "`slice` needs 0 <= i <= j <= len(v)"),
                    }
                }
                _ => {
                    let vt = self.materialize(&args[0], span)?;
                    let vd = self.term_desc[vt as usize].clone();
                    let ed = self.elem_desc(&vd, span)?;
                    let (it, jt) = (self.materialize(&args[1], span)?, self.materialize(&args[2], span)?);
                    let len = self.builtin(B::Len, vec![args[0].clone()], span)?;
                    let lt = self.materialize(&len, span)?;
                    let (bd, zero) = (self.d_bool.clone(), self.const_term(Value::int(0)));
                    for (x, y) in [(zero, it), (it, jt), (jt, lt)] {
                        if !self.is_exact(x) || !self.is_exact(y) {
                            return err("E-UNPROVEN", span, "`slice` needs whole-number positions");
                        }
                        let g = self.term(Term::Prim(Op::Le, vec![x, y]), bd.clone());
                        if self.prove(g) != V3::Yes || !self.whole(y, true) {
                            return err("E-UNPROVEN", span, "`slice` needs 0 <= i <= j <= len(v) proven");
                        }
                    }
                    let d = Rc::new(Desc::VecT(vec![], Some(ed)));
                    let r = self.term(Term::Prim(Op::Slice, vec![vt, it, jt]), d.clone());
                    let n = self.exact_prim(Op::Sub, vec![jt, it]);
                    self.len_fact(r, Op::Eq, n, 0);
                    Ok(AV::Res(r, d))
                }
            },
            B::Range => match &args[0] {
                AV::Known(Value::Num(n)) if is_whole(n) && !n.is_negative() => {
                    let n = n.to_integer().to_usize().unwrap_or(usize::MAX);
                    if n > 10_000_000 {
                        return err("E-BUDGET", span, "`range` of this size exceeds the budget");
                    }
                    Ok(AV::Known(Value::vector((0..n as i64).map(Value::int).collect())))
                }
                AV::Known(_) => err("E-REFUTED", span, "`range` needs a `Nat`"),
                AV::Res(t, d) if num_kind(d) == Some(NumKind::Exact) => {
                    let iv = self.interval(*t, true);
                    if !self.whole(*t, true) || !iv.lo.as_ref().is_some_and(|l| !l.is_negative()) {
                        return err("E-UNPROVEN", span, "cannot establish that what `range` is given is a `Nat`");
                    }
                    let ed = range(Some(rat(0)), iv.hi.map(|h| (h - rat(1)).max(rat(0))), true);
                    let d = Rc::new(Desc::VecT(vec![], Some(ed)));
                    let r = self.term(Term::Prim(Op::Range, vec![*t]), d.clone());
                    self.len_fact(r, Op::Eq, *t, 0);
                    Ok(AV::Res(r, d))
                }
                _ => err("E-REFUTED", span, "`range` needs a `Nat`"),
            },
            B::Map => match Self::known_vec(&args[0]) {
                Some(xs) => {
                    let mut out = Vec::new();
                    for x in xs {
                        out.push(self.call1(&args[1], x, span)?);
                    }
                    Ok(self.vector_of(out))
                }
                None => self.each(EachKind::Map, &args[0], &args[1], None, span),
            },
            B::MapValues => {
                let entries = match &args[0] {
                    AV::Known(Value::Map(m)) => m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect::<Vec<_>>(),
                    AV::PMap(pm) if pm.rest.is_none() => pm.entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    _ => return self.each(EachKind::MapValues, &args[0], &args[1], None, span),
                };
                let mut out = BTreeMap::new();
                for (k, v) in entries {
                    out.insert(k, self.call1(&args[1], v, span)?);
                }
                Ok(if out.values().all(|v| matches!(v, AV::Known(_))) {
                    AV::Known(Value::map(out.into_iter().map(|(k, v)| if let AV::Known(v) = v { (k, v) } else { unreachable!() }).collect()))
                } else {
                    AV::PMap(Rc::new(PMapV { entries: out, rest: None }))
                })
            }
            B::Filter => {
                if let Some(xs) = Self::known_vec(&args[0]) {
                    let mut out = Vec::new();
                    let mut all_known = true;
                    for x in &xs {
                        match self.call1(&args[1], x.clone(), span)? {
                            AV::Known(v) => match self.as_bool(&v) {
                                Some(true) => out.push(x.clone()),
                                Some(false) => {}
                                None => return err("E-REFUTED", span, "the predicate of `filter` must yield a `Bool`"),
                            },
                            _ => {
                                all_known = false;
                                break;
                            }
                        }
                    }
                    if all_known {
                        return Ok(self.vector_of(out));
                    }
                    // a predicate decided at run time: the result's length is not known
                    let ed = {
                        let st = self.static_type(&args[0]);
                        self.elem_desc(&st, span)?
                    };
                    let t = self.materialize(&args[0], span)?;
                    let d = Rc::new(Desc::VecT(vec![], Some(ed)));
                    let cast = self.term(Term::Cast(t), d.clone());
                    return self.each(EachKind::Filter, &AV::Res(cast, d), &args[1], None, span);
                }
                self.each(EachKind::Filter, &args[0], &args[1], None, span)
            }
            B::Fold => match Self::known_vec(&args[0]) {
                Some(xs) => {
                    self.fold_acc_ty = None;
                    let mut acc = args[1].clone();
                    for x in xs {
                        acc = self.call2(&args[2], acc, x, span)?;
                    }
                    Ok(acc)
                }
                None => self.each(EachKind::Fold, &args[0], &args[2], Some(args[1].clone()), span),
            },
            B::FoldEntries => {
                let entries = match &args[0] {
                    AV::Known(Value::Map(m)) => m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect::<Vec<_>>(),
                    AV::PMap(pm) if pm.rest.is_none() => pm.entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    _ => return self.each(EachKind::FoldEntries, &args[0], &args[2], Some(args[1].clone()), span),
                };
                let mut acc = args[1].clone();
                for (k, v) in entries {
                    let a = self.vector_of(vec![acc, AV::Known(k), v]);
                    acc = self.apply(&args[2], a, span, None)?;
                }
                Ok(acc)
            }
            B::Format => self.format(args, span),
            B::Behaviour | B::Text(_) | B::Lists(_) | B::OneOf => unreachable!(),
            B::Show => self.show(&args[0], span),
            B::Require => {
                let name = match &args[1] {
                    AV::Known(Value::Str(s)) => s.to_string(),
                    _ => "its type".to_string(),
                };
                let holds = match &args[0] {
                    AV::Known(v) => match self.as_bool(v) {
                        Some(b) => V3::from_bool(b),
                        None => return err("E-TYPE", span, format!("the condition of `{name}` is not a `Bool`")),
                    },
                    AV::Res(c, _) => self.prove(*c),
                    _ => V3::Unknown,
                };
                match holds {
                    V3::Yes => Ok(self.known_bool(true)),
                    V3::No => err("E-REFUTED", span, format!("this is not a `{name}`: the condition `{name}` requires does not hold for these values")),
                    V3::Unknown => err(
                        "E-UNPROVEN",
                        span,
                        format!("this may not be a `{name}`: what `{name}` requires is not known to hold here. `match` on the condition first"),
                    ),
                }
            }
            B::Only => match &args[0] {
                AV::Known(v) => Ok(AV::Known(Value::Type(single(v.clone())))),
                _ => err("E-NOT-STATIC", span, "`only` needs a value known when the program is compiled"),
            },
            B::TextLen => match &args[0] {
                AV::Known(Value::Str(s)) => Ok(AV::Known(Value::int(s.chars().count() as i64))),
                AV::Res(t, d) if matches!(**d, Desc::Str) => {
                    let ld = range(Some(rat(0)), Some(rat(u32::MAX as i64)), true);
                    let r = self.term(Term::Prim(Op::TextLen, vec![*t]), ld.clone());
                    Ok(AV::Res(r, ld))
                }
                _ => err("E-NO-BEHAVIOUR", span, "`text_len` needs text"),
            },
            B::TextConcat => match (&args[0], &args[1]) {
                (AV::Known(Value::Str(a)), AV::Known(Value::Str(b))) => Ok(AV::Known(Value::str(&format!("{a}{b}")))),
                _ => {
                    for a in &args {
                        self.obligation(a, &Rc::new(Desc::Str), span)?;
                    }
                    let (ta, tb) = (self.materialize(&args[0], span)?, self.materialize(&args[1], span)?);
                    let d = Rc::new(Desc::Str);
                    let r = self.term(Term::Prim(Op::TextConcat, vec![ta, tb]), d.clone());
                    Ok(AV::Res(r, d))
                }
            },
            B::Events => {
                let t = self.to_type(&args[0], span)?;
                Ok(AV::Known(Value::Type(Rc::new(Desc::Events(t)))))
            }
            B::Kept => {
                let t = self.to_type(&args[0], span)?;
                match &args[1] {
                    AV::Known(v) => {
                        if !self.member(v, &t, span)? {
                            return err("E-REFUTED", span, format!("the start value `{v}` is not a member of `{t}`"));
                        }
                        Ok(AV::Known(Value::Type(Rc::new(Desc::Kept(t, v.clone())))))
                    }
                    _ => err("E-NOT-STATIC", span, "the start value of a kept port must be known"),
                }
            }
            B::Source => {
                let (k, v) = (self.to_type(&args[0], span)?, self.to_type(&args[1], span)?);
                Ok(AV::Known(Value::Type(Rc::new(Desc::Source(k, v)))))
            }
            // the collection types: a list of `T`, a map from `K` to `V`, a set of `T`
            B::List => {
                let t = self.to_type(&args[0], span)?;
                Ok(AV::Known(Value::Type(Rc::new(Desc::VecT(vec![], Some(t))))))
            }
            B::MapType => {
                let (k, v) = (self.to_type(&args[0], span)?, self.to_type(&args[1], span)?);
                Ok(AV::Known(Value::Type(Rc::new(Desc::MapT(MapTy { entries: BTreeMap::new(), pairs: vec![(k, v)], closed: true })))))
            }
            B::Set => {
                let k = self.to_type(&args[0], span)?;
                let unit = Rc::new(Desc::VecT(vec![], None));
                Ok(AV::Known(Value::Type(Rc::new(Desc::MapT(MapTy { entries: BTreeMap::new(), pairs: vec![(k, unit)], closed: true })))))
            }
            B::Optional | B::Index | B::Here => err("E-NOT-APPLICABLE", span, "not applicable"),
        }
    }
}
