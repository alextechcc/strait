//! The text functions of the prelude, and `show`.
//!
//! A text function with known inputs is computed here by calling the same function of
//! the runtime that the generated code calls.

use crate::cx::*;
use crate::graph::Repr;
use crate::value::*;
use graph_runtime::text as rt;
use proc_macro2::Span;
use std::rc::Rc;

fn text_list(items: Vec<String>) -> Value {
    Value::Map(Rc::new(items.into_iter().enumerate().map(|(i, s)| (Value::int(i as i64), Value::str(&s))).collect()))
}

impl Cx {
    pub(crate) fn is_text(&self, a: &AV) -> bool {
        match a {
            AV::Known(Value::Str(_)) => true,
            AV::Res(_, d) => matches!(**d, Desc::Str | Desc::Single(Value::Str(_))),
            _ => false,
        }
    }

    fn optional(&self, d: Rc<Desc>) -> Rc<Desc> {
        union_of(vec![Rc::new(Desc::Tag(self.t_some.clone(), Some(d))), Rc::new(Desc::Tag(self.t_none.clone(), None))])
    }

    fn known_optional(&self, v: Option<Value>) -> Value {
        match v {
            Some(v) => Value::Tag(self.t_some.clone(), Some(Rc::new(v))),
            None => Value::Tag(self.t_none.clone(), None),
        }
    }

    pub(crate) fn text(&mut self, op: TextOp, args: Vec<AV>, span: Span) -> R<AV> {
        use TextOp as T;
        let d_str = Rc::new(Desc::Str);
        let d_list = Rc::new(Desc::VecT(vec![], Some(d_str.clone())));
        let d_pos = range(Some(rat(0)), Some(rat(u32::MAX as i64)), true);
        // what each input must be
        let wants: Vec<Rc<Desc>> = match op {
            T::Join => vec![d_list.clone(), d_str.clone()],
            T::Substring => vec![d_str.clone(), d_pos.clone(), d_pos.clone()],
            _ => args.iter().map(|_| d_str.clone()).collect(),
        };
        for (a, w) in args.iter().zip(&wants) {
            self.obligation(a, w, span)?;
        }
        let known: Option<Vec<&Value>> = args.iter().map(|a| if let AV::Known(v) = a { Some(v) } else { None }).collect();
        if let Some(vs) = known {
            let s = |i: usize| -> &str {
                match vs[i] {
                    Value::Str(s) => s,
                    _ => "",
                }
            };
            let n = |i: usize| vs[i].as_num().and_then(|r| num_traits::ToPrimitive::to_usize(r.numer())).unwrap_or(0);
            let v = match op {
                T::Lt => return Ok(self.known_bool(s(0) < s(1))),
                T::Le => return Ok(self.known_bool(s(0) <= s(1))),
                T::Contains => return Ok(self.known_bool(s(0).contains(s(1)))),
                T::StartsWith => return Ok(self.known_bool(s(0).starts_with(s(1)))),
                T::EndsWith => return Ok(self.known_bool(s(0).ends_with(s(1)))),
                T::Find => self.known_optional(rt::find(s(0), s(1)).map(Value::int)),
                T::Split => text_list(rt::split(s(0), s(1))),
                T::Chars => text_list(rt::chars(s(0))),
                T::Join => {
                    let parts: Vec<String> = match vs[0] {
                        Value::Map(m) => m.values().map(|v| if let Value::Str(s) = v { s.to_string() } else { String::new() }).collect(),
                        _ => vec![],
                    };
                    Value::str(&rt::join(parts.iter(), s(1)))
                }
                T::Trim => Value::str(s(0).trim()),
                T::Upper => Value::str(&s(0).to_uppercase()),
                T::Lower => Value::str(&s(0).to_lowercase()),
                T::Replace => Value::str(&s(0).replace(s(1), s(2))),
                T::Substring => Value::str(&rt::substring(s(0), n(1), n(2))),
                T::ParseInt => self.known_optional(rt::parse_int(s(0)).map(Value::int)),
                T::ParseFloat => self.known_optional(rt::parse_float(s(0)).map(Value::F64)),
                T::Matches => return Ok(self.known_bool(rt::matches(s(0), s(1)))),
            };
            return Ok(AV::Known(v));
        }
        let d = match op {
            T::Lt | T::Le | T::Contains | T::StartsWith | T::EndsWith | T::Matches => self.d_bool.clone(),
            T::Find => self.optional(d_pos),
            T::Split | T::Chars => d_list,
            T::ParseInt => self.optional(range(Some(rat(i64::MIN)), Some(rat(i64::MAX)), true)),
            T::ParseFloat => self.optional(Rc::new(Desc::F64)),
            _ => d_str,
        };
        let mut kids = Vec::new();
        for a in &args {
            kids.push(self.materialize(a, span)?);
        }
        let t = self.term(Term::Prim(Op::Text(op), kids), d.clone());
        self.mk_res(t, d, span)
    }

    fn text_part(s: &str) -> AV {
        AV::Known(Value::str(s))
    }

    /// The value as text, in the notation of the language: the structural default of
    /// the behaviour `show`. Parts of the value are shown by `show` itself, so a tag or
    /// type that defines `:show` is shown its own way wherever it occurs.
    pub(crate) fn show(&mut self, v: &AV, span: Span) -> R<AV> {
        let mut parts: Vec<AV> = Vec::new();
        self.show_into(v, &mut parts, span)?;
        let text = "{}".repeat(parts.len());
        let mut args = vec![Self::text_part(&text)];
        args.extend(parts);
        self.format(args, span)
    }

    fn show_child(&mut self, v: AV, out: &mut Vec<AV>, span: Span) -> R<()> {
        let r = self.apply(&AV::Known(crate::prelude::show_behaviour()), v, span, None)?;
        out.push(r);
        Ok(())
    }

    /// `[a, b]`.
    fn show_items(&mut self, open: &str, items: Vec<AV>, close: &str, out: &mut Vec<AV>, span: Span) -> R<()> {
        out.push(Self::text_part(open));
        let n = items.len();
        for (i, x) in items.into_iter().enumerate() {
            if i > 0 {
                out.push(Self::text_part(", "));
            }
            self.show_child(x, out, span)?;
        }
        let _ = n;
        out.push(Self::text_part(close));
        Ok(())
    }

    /// `name = value, ...`, or `key => value, ...` for keys that are not names.
    fn show_named(&mut self, entries: Vec<(Value, AV)>, out: &mut Vec<AV>, span: Span) -> R<()> {
        // positions 0, 1, … first, then names: `(10, 20, name = "pair")`
        let count = entries.iter().filter(|e| matches!(e.0, Value::Num(_))).count();
        let positions = count > 0
            && entries.iter().take(count).enumerate().all(|(i, e)| matches!(&e.0, Value::Num(n) if *n == rat(i as i64)))
            && entries.iter().skip(count).all(|e| matches!(e.0, Value::Kw(_)));
        for (i, (k, x)) in entries.into_iter().enumerate() {
            if i > 0 {
                out.push(Self::text_part(", "));
            }
            match &k {
                Value::Kw(n) => out.push(Self::text_part(&format!("{n}: "))),
                // a value at its position, among named ones, is written bare
                Value::Num(n) if positions && *n == rat(i as i64) => {}
                _ => {
                    self.show_child(AV::Known(k.clone()), out, span)?;
                    out.push(Self::text_part(": "));
                }
            }
            self.show_child(x, out, span)?;
        }
        Ok(())
    }

    fn show_entries(&mut self, entries: Vec<(Value, AV)>, out: &mut Vec<AV>, span: Span) -> R<()> {
        // methods and `:type` are not data; a value of a declared type is shown by its name
        let mut name = None;
        let entries: Vec<(Value, AV)> = entries
            .into_iter()
            .filter(|(k, x)| match (k, x) {
                (Value::Kw(key), AV::Known(Value::Fn(c))) => {
                    if &**key == "type" {
                        name = c.def.name.as_deref().and_then(|n| n.strip_prefix("__type_")).map(str::to_string);
                    }
                    false
                }
                (Value::Kw(_), AV::Known(f)) => !f.is_function() && !matches!(f, Value::Type(_)),
                _ => true,
            })
            .collect();
        if let Some(n) = name {
            out.push(Self::text_part("{ "));
            let any = !entries.is_empty();
            self.show_named(entries, out, span)?;
            out.push(Self::text_part(&format!("{}..{n} }}", if any { ", " } else { "" })));
            return Ok(());
        }
        if let Some(items) = as_vector(&entries.iter().cloned().collect()) {
            return self.show_items("[", items.into_iter().cloned().collect(), "]", out, span);
        }
        out.push(Self::text_part("{ "));
        self.show_named(entries, out, span)?;
        out.push(Self::text_part(" }"));
        Ok(())
    }

    fn show_into(&mut self, v: &AV, out: &mut Vec<AV>, span: Span) -> R<()> {
        let no = |cx: &mut Self, v: &AV| {
            let st = cx.static_type(v);
            err("E-NO-BEHAVIOUR", span, format!("a value of `{st}` has no text form"))
        };
        match v {
            AV::Never => Ok(()),
            AV::Known(val) => {
                if let Some(b) = self.as_bool(val) {
                    out.push(Self::text_part(if b { "true" } else { "false" }));
                    return Ok(());
                }
                match val {
                    Value::Str(s) => out.push(Self::text_part(&format!("{:?}", &**s))),
                    Value::Type(d) => {
                        let t = self.type_text(d);
                        out.push(Self::text_part(&t))
                    }
                    // a declared type is shown by its name
                    Value::Fn(c) if c.def.name.as_deref().is_some_and(|n| n.starts_with("__type_")) => {
                        out.push(Self::text_part(c.def.name.as_deref().unwrap_or("").trim_start_matches("__type_")))
                    }
                    Value::F64(x) => out.push(Self::text_part(&format!("{x}"))),
                    Value::F32(x) => out.push(Self::text_part(&format!("{x}"))),
                    Value::Tag(k, None) => out.push(Self::text_part(&k.name)),
                    Value::Tag(k, Some(p)) => {
                        out.push(Self::text_part("{ of: "));
                        self.show_child(AV::Known((**p).clone()), out, span)?;
                        out.push(Self::text_part(&format!(", ..{} }}", k.name)));
                    }
                    Value::Map(m) => {
                        let entries = m.iter().map(|(k, x)| (k.clone(), AV::Known(x.clone()))).collect();
                        self.show_entries(entries, out, span)?;
                    }
                    other => out.push(Self::text_part(&other.to_string())),
                }
                Ok(())
            }
            AV::PTag(k, p) => {
                out.push(Self::text_part("{ of: "));
                self.show_child((**p).clone(), out, span)?;
                out.push(Self::text_part(&format!(", ..{} }}", k.name)));
                Ok(())
            }
            AV::PMap(pm) if pm.rest.is_none() => {
                let entries = pm.entries.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
                self.show_entries(entries, out, span)
            }
            AV::Choice(c, x, y) => {
                let ra = self.in_branch(*c, true, |cx| cx.show(x, span))?;
                let rb = self.in_branch(*c, false, |cx| cx.show(y, span))?;
                out.push(self.join(*c, &ra, &rb, span)?);
                Ok(())
            }
            AV::Res(..) if self.tag_members(v).is_some() => {
                let ms = self.tag_members(v).unwrap();
                out.push(self.over_members(v, &ms, span, &|cx, m| cx.apply(&AV::Known(crate::prelude::show_behaviour()), m, span, None))?);
                Ok(())
            }
            _ => {
                let t = self.materialize(v, span)?;
                let d = self.term_desc[t as usize].clone();
                let helper = match self.repr_of(&d, span) {
                    Ok(Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Bool) => {
                        let text = Self::text_part("{}");
                        out.push(self.format(vec![text, AV::Res(t, d)], span)?);
                        return Ok(());
                    }
                    Ok(Repr::Str) => {
                        let text = self.const_term(Value::str("{:?}"));
                        let sd = Rc::new(Desc::Str);
                        out.push(AV::Res(self.term(Term::Prim(Op::Format, vec![text, t]), sd.clone()), sd));
                        return Ok(());
                    }
                    Ok(Repr::Vector(_) | Repr::Tuple(_)) => ("__show_items", "[", "]"),
                    Ok(Repr::Map(..)) => ("__show_entries", "{ ", " }"),
                    _ => return no(self, v),
                };
                let env = self.prelude_env.clone().expect("the prelude is loaded");
                let f = self.lookup(helper.0, &env, span)?;
                out.push(Self::text_part(helper.1));
                out.push(self.apply(&f, AV::Res(t, d), span, None)?);
                out.push(Self::text_part(helper.2));
                Ok(())
            }
        }
    }
}

impl Cx {
    /// A type as it would be written: by its name if it has one, and otherwise by what
    /// it is made of.
    pub(crate) fn type_text(&self, d: &Rc<Desc>) -> String {
        if let Some((name, _)) = self.sized.iter().find(|s| &s.1 == d) {
            return name.clone();
        }
        if *d == self.d_bool {
            return "Bool".into();
        }
        if let Some(e) = self.alt_enums.iter().find(|e| &e.desc == d) {
            return e.name.clone();
        }
        if let Some(r) = self.records.iter().find(|r| &r.desc == d) {
            return r.name.clone();
        }
        if let Some(u) = self.named_unions.iter().find(|u| &u.1 == d) {
            return u.0.clone();
        }
        // a known value, as it would be written
        fn value(v: &Value) -> String {
            match v {
                Value::Str(s) => format!("{:?}", &**s),
                Value::Map(m) => match as_vector(m) {
                    Some(items) => format!("[{}]", items.iter().map(|x| value(x)).collect::<Vec<_>>().join(", ")),
                    None => {
                        let parts: Vec<String> = m
                            .iter()
                            .filter(|(_, x)| !x.is_function() && !matches!(x, Value::Type(_)))
                            .map(|(k, x)| match k {
                                Value::Kw(n) => format!("{n}: {}", value(x)),
                                other => format!("{} => {}", value(other), value(x)),
                            })
                            .collect();
                        format!("{{ {} }}", parts.join(", "))
                    }
                },
                other => other.to_string(),
            }
        }
        match &**d {
            Desc::Single(v) => value(v),
            Desc::Union(ms) => ms.iter().map(|m| self.type_text(m)).collect::<Vec<_>>().join(" | "),
            Desc::Refine(b, Value::Fn(c)) => match c.def.name.as_deref().and_then(|n| n.strip_prefix("__type_")) {
                Some(n) => n.to_string(),
                None => format!("{} & <a condition>", self.type_text(b)),
            },
            Desc::Refine(b, _) => format!("{} & <a condition>", self.type_text(b)),
            Desc::VecT(ps, None) => {
                let parts: Vec<String> = ps.iter().map(|p| self.type_text(p)).collect();
                format!("[{}]", parts.join(", "))
            }
            Desc::VecT(ps, Some(r)) if ps.is_empty() => format!("[..{}]", self.type_text(r)),
            Desc::MapT(mt) if mt.pairs.is_empty() && !mt.entries.is_empty() => {
                let parts: Vec<String> = mt.entries.iter().map(|(k, e)| format!("{}: {}", k.to_string().trim_start_matches('.'), self.type_text(&e.1))).collect();
                format!("{{ {} }}", parts.join(", "))
            }
            Desc::MapT(mt) if mt.entries.is_empty() && mt.pairs.len() == 1 => format!("Map({}, {})", self.type_text(&mt.pairs[0].0), self.type_text(&mt.pairs[0].1)),
            Desc::Tag(k, None) => k.name.clone(),
            Desc::Tag(k, Some(p)) => format!("{{ of: {}, ..{} }}", self.type_text(p), k.name),
            Desc::F64 => "Float64".into(),
            Desc::F32 => "Float32".into(),
            Desc::Str => "Str".into(),
            Desc::Any => "any".into(),
            Desc::Never => "never".into(),
            other => other.to_string(),
        }
    }

    /// `list::sum`, `list::sort`, `list::sort_by` and `list::collect`.
    pub(crate) fn list_op(&mut self, op: ListOp, mut args: Vec<AV>, span: Span) -> R<AV> {
        use crate::types::{num_kind, NumKind};
        if op == ListOp::SortBy {
            // the keys, then the list ordered by them
            if args.len() != 2 {
                return err("E-ARITY", span, "`list.sort_by` takes a list, and a struct whose `is` is the key of each member");
            }
            let keys = self.builtin(Builtin::Map, vec![args[0].clone(), args[1].clone()], span)?;
            args[1] = keys;
        }
        let items = Self::known_vec(&args[0]);
        let all_known = |xs: &[AV]| xs.iter().map(|x| if let AV::Known(v) = x { Some(v.clone()) } else { None }).collect::<Option<Vec<Value>>>();
        let sortable = |vs: &[Value]| vs.iter().all(|v| matches!(v, Value::Num(_))) || vs.iter().all(|v| matches!(v, Value::Str(_)));
        match (op, &items) {
            (ListOp::Sum, Some(xs)) => {
                let mut acc = AV::Known(Value::int(0));
                for (i, x) in xs.iter().enumerate() {
                    acc = if i == 0 { x.clone() } else { self.builtin(Builtin::Add, vec![acc, x.clone()], span)? };
                }
                return Ok(acc);
            }
            (ListOp::Sort, Some(xs)) => {
                if let Some(mut vs) = all_known(xs).filter(|vs| sortable(vs)) {
                    vs.sort();
                    return Ok(AV::Known(Value::vector(vs)));
                }
            }
            (ListOp::SortBy, Some(xs)) => {
                if let (Some(vs), Some(ks)) = (all_known(xs), Self::known_vec(&args[1]).and_then(|k| all_known(&k)).filter(|k| sortable(k))) {
                    let mut pairs: Vec<(Value, Value)> = ks.into_iter().zip(vs).collect();
                    pairs.sort_by(|a, b| a.0.cmp(&b.0));
                    return Ok(AV::Known(Value::vector(pairs.into_iter().map(|p| p.1).collect())));
                }
            }
            (ListOp::Collect, Some(xs)) => {
                let failed = |x: &AV| matches!(x, AV::Known(Value::Tag(k, _)) | AV::PTag(k, _) if k.failure);
                if let Some(f) = xs.iter().find(|x| failed(x)) {
                    if xs.iter().take_while(|x| !failed(x)).all(|x| matches!(x, AV::Known(_) | AV::PTag(..) | AV::PMap(_))) {
                        return Ok(f.clone());
                    }
                }
                if xs.iter().all(|x| matches!(x, AV::Known(_))) {
                    return Ok(args[0].clone());
                }
            }
            _ => {}
        }
        let t = self.materialize(&args[0], span)?;
        let cd = self.term_desc[t as usize].clone();
        let ed = self.elem_desc(&cd, span)?;
        let list_of = |d: Rc<Desc>| Rc::new(Desc::VecT(vec![], Some(d)));
        let (d, kids) = match op {
            ListOp::Sum => match num_kind(&ed) {
                Some(NumKind::F64) => (Rc::new(Desc::F64), vec![t]),
                Some(NumKind::F32) => (Rc::new(Desc::F32), vec![t]),
                Some(NumKind::Exact) => {
                    // every sum of up to 2^63 - 1 elements of this type
                    let (iv, whole) = self.desc_iv(&ed, span)?;
                    let n = pow2(63) - rat(1);
                    match (iv.lo, iv.hi, whole) {
                        (Some(lo), Some(hi), true) => (range(Some((lo * n.clone()).min(rat(0))), Some((hi * n).max(rat(0))), true), vec![t]),
                        _ => return err("E-UNBOUNDED", span, format!("`list::sum` needs elements of a sized whole type; these have type `{ed}`")),
                    }
                }
                None => return err("E-NO-BEHAVIOUR", span, format!("`list::sum` of a run-time list needs numbers; these have type `{ed}`. Use `fold`")),
            },
            ListOp::Sort | ListOp::SortBy => {
                let kt = if op == ListOp::SortBy { self.materialize(&args[1], span)? } else { t };
                let kd = self.term_desc[kt as usize].clone();
                let ked = self.elem_desc(&kd, span)?;
                if !matches!(self.repr_of(&ked, span)?, Repr::Int(_) | Repr::F64 | Repr::F32 | Repr::Str | Repr::Bool) {
                    return err("E-NO-BEHAVIOUR", span, format!("sorting needs numbers or text to order by, not `{ked}`"));
                }
                (list_of(ed), if op == ListOp::SortBy { vec![t, kt] } else { vec![t] })
            }
            ListOp::Distinct => (list_of(ed), vec![t]),
            ListOp::ToMap | ListOp::UniqueKeys => return err("E-NOT-APPLICABLE", span, "not a list function of this notation"),
            ListOp::Contains => return err("E-NOT-APPLICABLE", span, "`contains` is not a list function of this notation"),
            ListOp::Collect => {
                let ms = match &*ed {
                    Desc::Union(ms) => ms.clone(),
                    _ => vec![ed.clone()],
                };
                let (fails, rest): (Vec<_>, Vec<_>) = ms.into_iter().partition(|m| Cx::is_failure_desc(m));
                if fails.is_empty() {
                    return Ok(args[0].clone());
                }
                let mut out = vec![list_of(union_of(rest))];
                out.extend(fails);
                (union_of(out), vec![t])
            }
        };
        let r = self.term(Term::Prim(Op::List(op), kids), d.clone());
        if matches!(op, ListOp::Sort | ListOp::SortBy) {
            let l = self.len_term(t);
            self.len_fact(r, Op::Eq, l, 0);
        }
        self.mk_res(r, d, span)
    }
}
