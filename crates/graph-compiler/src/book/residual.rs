//! What is left for run time when a list, a struct that combines with itself, or a field of
//! the library is worked out from values not known when compiling (book sections 6 to 10).
//!
//! The steps left are terms of the residual layer the code generator already reads:
//!
//! - walking a list that arrives while the program runs (`[x * 2 for x in xs]`) is a
//!   `Term::Each` (`Map`, and `Filter` for members left out) whose body is a `Template`
//!   worked out once for a member not known (`Term::Param`);
//! - `len`, `sum`, `min`, `max`, `sorted` and positions of such a list are `Op::Len`,
//!   `Op::List(Sum)`, a `Fold`, `Op::List(Sort)` and `Op::Index`;
//! - a struct that combines with itself on values not known (`(fact & { n: k }).value`) is a
//!   `Template` whose parameters are the struct's given fields, used with `Term::Call`;
//! - the library's provided fields of values not known are `Op::Text(…)`, `Op::Format`,
//!   `Op::Quot` and the like.

use super::eval::{err, unsupported, Ev, R};
use super::val::*;
use crate::cx::{EachKind, Op, Template, Term};
use crate::value::{range, rat, Desc, ListOp, TermId, TextOp, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

impl Ev {
    /// The term a value is at run time. A value that may be empty, or a set of many values,
    /// has none.
    pub fn materialize(&mut self, v: &V, span: Span) -> R<TermId> {
        match self.term_of(v) {
            Some(t) => Ok(t),
            None => match v {
                V::Guarded(..) => err(
                    "E-NEVER",
                    span,
                    "this may have no value: its set may be empty (narrow it with a `match`)",
                ),
                _ => unsupported(span, "a value of this kind as a run-time step"),
            },
        }
    }

    /// Works out a template: `build` is given a term for each parameter and gives the
    /// result, which becomes the body. Facts learned while building stay inside it.
    pub fn build_template(
        &mut self,
        name: &str,
        params: Vec<Rc<Desc>>,
        result: Option<Rc<Desc>>,
        build: impl FnOnce(&mut Ev, usize, Vec<TermId>) -> R<V>,
        span: Span,
    ) -> R<(usize, V)> {
        let tpl = self.cx.templates.len();
        self.cx.templates.push(Template {
            name: name.into(),
            params: params.clone(),
            body: None,
            result: result.clone().unwrap_or_else(crate::types::any),
            captured: vec![],
        });
        let ps: Vec<TermId> = params
            .iter()
            .enumerate()
            .map(|(i, d)| self.cx.term(Term::Param(tpl, i), d.clone()))
            .collect();
        self.cx.building.push(tpl);
        let m = self.cx.mark();
        let r = build(self, tpl, ps);
        self.cx.reset(m);
        self.cx.building.pop();
        let v = r?;
        let body = self.materialize(&v, span)?;
        if result.is_none() {
            self.cx.templates[tpl].result = self.cx.term_desc[body as usize].clone();
        }
        self.cx.templates[tpl].body = Some(body);
        let captured = self.cx.captured(tpl, body);
        self.cx.templates[tpl].captured = captured;
        Ok((tpl, v))
    }

    /// The set of the members of a list not known when compiling, when it is known.
    pub fn res_member_set(&self, s: &V) -> Option<V> {
        match s {
            V::ListSet(ls) => Some(ls.member.clone()),
            V::Inter(ps) => ps.iter().find_map(|p| self.res_member_set(p)),
            _ => None,
        }
    }

    /// `Finite`, the library's lists that end.
    fn finite_set(&mut self) -> R<V> {
        match self.by_name.get("Finite").copied() {
            Some(i) => {
                let v = self.name_value(i)?;
                Ok(self.top_ref(v))
            }
            None => Ok(V::Any),
        }
    }

    fn res_list(&mut self, t: TermId, member: V) -> R<V> {
        let source = self.finite_set()?;
        Ok(V::Res(
            t,
            Rc::new(V::ListSet(Rc::new(ListSetV {
                source,
                member,
                source_name: Some("Finite".into()),
            }))),
        ))
    }

    // ------------------------------------------------------------------ `for` at run time

    /// `[e for p in xs, conditions]` with `xs` not known when compiling: a `Filter` when the
    /// pattern or the conditions may leave members out, then a `Map` of the body.
    pub fn for_residual(
        &mut self,
        f: &ast::For,
        env: &Env,
        xs: TermId,
        member: V,
        span: Span,
    ) -> R<V> {
        if f.clauses
            .iter()
            .skip(1)
            .any(|c| matches!(c, ast::Clause::Walk { .. }))
        {
            return unsupported(
                span,
                "more than one `in` part when the first walks a list not known when compiling",
            );
        }
        let ed = self.to_desc(&member);
        // which members are kept: worked out once for a member not known
        let mut keep_fit = Fit::Yes;
        let (ftpl, _) = self.build_template(
            "keep",
            vec![ed.clone()],
            Some(self.cx.d_bool.clone()),
            |ev, _tpl, ps| {
                let (fit, _) = ev.for_member_test(f, env, ps[0], &member, span)?;
                keep_fit = fit;
                Ok(match ev.fit_term(fit) {
                    Some(t) => ev.bool_res(t),
                    None => return unsupported(span, "this test of a member as the program runs"),
                })
            },
            span,
        )?;
        let (coll, coll_member) = match keep_fit {
            Fit::No => {
                // nothing is kept
                return Ok(super::lists::empty_list());
            }
            Fit::Yes => {
                // nothing is left out: the filter is not needed
                self.cx.templates[ftpl].body = None;
                (xs, member.clone())
            }
            _ => {
                let mut args = vec![xs];
                args.extend(self.cx.templates[ftpl].captured.clone());
                let d = Rc::new(Desc::VecT(vec![], Some(ed.clone())));
                let t = self.cx.term(Term::Each(EachKind::Filter, ftpl, args), d);
                (t, member.clone())
            }
        };
        // what each member kept writes
        let (mtpl, body) = self.build_template(
            "each",
            vec![ed.clone()],
            None,
            |ev, _tpl, ps| {
                let (fit, names) = ev.for_member_test(f, env, ps[0], &coll_member, span)?;
                // the member is known to be kept here
                if let Some(t) = ev.fit_term(fit) {
                    ev.cx.learn(t, true, false);
                }
                let env2 = push(env, Frame::Local(names));
                ev.eval(&f.body, &env2)
            },
            span,
        )?;
        let rd = self.cx.templates[mtpl].result.clone();
        let mut args = vec![coll];
        args.extend(self.cx.templates[mtpl].captured.clone());
        let d = Rc::new(Desc::VecT(vec![], Some(rd)));
        let t = self.cx.term(Term::Each(EachKind::Map, mtpl, args), d);
        let m = self.top_ref(body);
        self.res_list(t, m)
    }

    /// For a member not known (the term `x`): whether it is kept (the pattern fits and the
    /// conditions hold), and the names the pattern makes.
    fn for_member_test(
        &mut self,
        f: &ast::For,
        env: &Env,
        x: TermId,
        member: &V,
        span: Span,
    ) -> R<(Fit, HashMap<String, V>)> {
        let ast::Clause::Walk { pattern, .. } = &f.clauses[0] else {
            return err("E-SYNTAX", span, "a `for` starts with an `in` part");
        };
        let xv = self.view(x, member.clone())?;
        let mut binds = Vec::new();
        let mut fit = self.walk(&xv, pattern, env, &mut binds, true)?;
        let mut names: HashMap<String, V> = HashMap::new();
        for (n, v) in binds {
            let v = match names.remove(&n) {
                Some(old) => self.meet(old, v, span)?,
                None => v,
            };
            names.insert(n, v);
        }
        for c in f.clauses.iter().skip(1) {
            let ast::Clause::Condition(st) = c else {
                continue;
            };
            let env2 = push(env, Frame::Local(names.clone()));
            let ast::Left::Condition(l) = &st.left else {
                return unsupported(
                    st.span,
                    "a statement about a name of the `for` when the list is not known when compiling",
                );
            };
            let a = self.eval(l, &env2)?;
            let a = self.need(a, l.span)?;
            let b = self.eval(&st.right, &env2)?;
            let r = self.fits(&a, &b, st.span)?;
            fit = self.fit_and(fit, r);
        }
        Ok((fit, names))
    }

    // ------------------------------------------------------------------ fields at run time

    /// The fields of a list not known when compiling (`len`, `sum`, `min`, `max`, `sorted`).
    pub fn res_list_field(&mut self, t: TermId, s: &V, name: &str, span: Span) -> R<Option<V>> {
        let Some(member) = self.res_member_set(s) else {
            return Ok(None);
        };
        let ed = self.to_desc(&member);
        Ok(Some(match name {
            "len" => {
                // a `Vec` holds fewer than 2^63 members
                let t1 = self.cx.len_term(t);
                let d = self.cx.term_desc[t1 as usize].clone();
                // and what the set says of `len` (`[Int32 for _ in Finite] & { len: <= 4 }`)
                let mut set = V::Ty(d);
                let parts: Vec<V> = match s {
                    V::Inter(ps) => ps.iter().cloned().collect(),
                    other => vec![other.clone()],
                };
                for p in parts {
                    if let V::Struct(sv) = p {
                        if sv.has("len") && self.field_is_given(&sv, "len") {
                            let probe = sv.fresh();
                            let w = self.statements_for(&sv, &probe, "len")?;
                            let w = self.top_ref(w);
                            set = self.meet(set, w, span)?;
                        }
                    }
                }
                let sd = self.to_desc(&set);
                let t2 = self.cx.term(Term::Cast(t1), sd);
                if matches!(set, V::Ty(_)) {
                    V::Res(t2, Rc::new(set))
                } else {
                    V::Res(t1, Rc::new(set))
                }
            }
            "sum" => {
                // the sum of exact numbers has no size; the members' set says what each is
                // every sum of fewer than 2^63 members of the members' set
                let sum_set = match super::ops::set_nk(&member) {
                    super::ops::NK::Exact => {
                        let md = self.to_desc(&member);
                        match &*md {
                            Desc::Range {
                                lo: Some(lo),
                                hi: Some(hi),
                                whole: true,
                            } => {
                                let n = crate::value::Rat::from_integer(num_bigint::BigInt::from(
                                    i64::MAX,
                                ));
                                let z = rat(0);
                                let a = (lo * &n).min(z.clone());
                                let b = (hi * &n).max(z);
                                V::Ty(range(Some(a), Some(b), true))
                            }
                            _ => V::Ty(range(None, None, true)),
                        }
                    }
                    _ => member.clone(),
                };
                let d = self.to_desc(&sum_set);
                let t1 = self.cx.term(Term::Prim(Op::List(ListOp::Sum), vec![t]), d);
                V::Res(t1, Rc::new(sum_set))
            }
            "sorted" => {
                let d = Rc::new(Desc::VecT(vec![], Some(ed)));
                let t1 = self.cx.term(Term::Prim(Op::List(ListOp::Sort), vec![t]), d);
                self.res_list(t1, member)?
            }
            "min" | "max" | "first" => {
                return err(
                    "E-NO-FIELD",
                    span,
                    format!(
                        "`{name}` needs a list known not to be empty (narrow it with a `match`)"
                    ),
                )
            }
            "reversed" => {
                return unsupported(span, "`reversed` of a list not known when compiling")
            }
            _ => return Ok(None),
        }))
    }

    /// `xs[i]` on a list not known when compiling: the position must be known to be there.
    pub fn res_index(&mut self, t: TermId, s: &V, i: &V, span: Span) -> R<V> {
        let Some(member) = self.res_member_set(s) else {
            return unsupported(span, "a position of this value");
        };
        let it = self.materialize(i, span)?;
        let lt = self.cx.len_term(t);
        let b = self.cx.d_bool.clone();
        let below = self.cx.term(Term::Prim(Op::Lt, vec![it, lt]), b.clone());
        let zero = self.cx.const_term(Value::int(0));
        let from0 = self.cx.term(Term::Prim(Op::Le, vec![zero, it]), b);
        let ok = self.cx.and_term(from0, below);
        if self.cx.prove(ok) != crate::facts::V3::Yes {
            return err(
                "E-NO-FIELD",
                span,
                "the list is not known to have a member at this position (narrow it with a `match`)",
            );
        }
        let d = self.to_desc(&member);
        let t1 = self.cx.term(Term::Prim(Op::Index, vec![t, it]), d);
        self.view(t1, member)
    }

    /// The fields of a number or a text not known when compiling that the library provides
    /// (`floor`, `ceil`, `trim`, `upper`, `lower`, `chars`). `None` leaves the field to the
    /// other readers.
    pub fn res_scalar_field(&mut self, t: TermId, s: &V, name: &str, span: Span) -> R<Option<V>> {
        let is_text = matches!(s, V::Ty(d) if matches!(**d, Desc::Str));
        if is_text {
            let op = match name {
                "len" => {
                    // a `String` holds fewer than 2^63 characters
                    let d = range(Some(rat(0)), Some(rat(i64::MAX)), true);
                    let t1 = self.cx.term(Term::Prim(Op::TextLen, vec![t]), d.clone());
                    return Ok(Some(V::Res(t1, Rc::new(V::Ty(d)))));
                }
                "trim" => TextOp::Trim,
                "upper" => TextOp::Upper,
                "lower" => TextOp::Lower,
                "chars" => {
                    let d = Rc::new(Desc::VecT(vec![], Some(Rc::new(Desc::Str))));
                    let t1 = self.cx.term(Term::Prim(Op::Text(TextOp::Chars), vec![t]), d);
                    return Ok(Some(self.res_list(t1, V::Ty(Rc::new(Desc::Str)))?));
                }
                "int" | "float" => {
                    return unsupported(
                        span,
                        &format!("`{name}` of a text not known when compiling (its `NotANumber` has no run-time form yet)"),
                    )
                }
                _ => return Ok(None),
            };
            let d = Rc::new(Desc::Str);
            let t1 = self.cx.term(Term::Prim(Op::Text(op), vec![t]), d.clone());
            return Ok(Some(V::Res(t1, Rc::new(V::Ty(d)))));
        }
        if !matches!(name, "floor" | "ceil") || super::ops::set_nk(s) != super::ops::NK::Exact {
            return Ok(None);
        }
        if self.cx.whole(t, true) {
            return Ok(Some(V::Res(t, Rc::new(s.clone()))));
        }
        // a quotient of whole numbers by a whole number above zero known when compiling
        let Term::Prim(Op::Div, ab) = self.cx.terms[t as usize].clone() else {
            return Ok(None);
        };
        let (a, b) = (ab[0], ab[1]);
        let bk = match &self.cx.terms[b as usize] {
            Term::Const(Value::Num(r)) if crate::value::is_whole(r) && *r > rat(0) => r.clone(),
            _ => return Ok(None),
        };
        if !self.cx.whole(a, true) {
            return Ok(None);
        }
        let iv = self.cx.interval(a, true);
        let int_d =
            |lo: Option<crate::value::Rat>, hi: Option<crate::value::Rat>| range(lo, hi, true);
        let qd = int_d(
            iv.lo.clone().map(|l| (l / bk.clone()).floor()),
            iv.hi.clone().map(|h| (h / bk.clone()).ceil()),
        );
        let q = self.cx.term(Term::Prim(Op::Quot, vec![a, b]), qd.clone());
        let bm = bk.clone() - rat(1);
        let r = self.cx.term(
            Term::Prim(Op::Rem, vec![a, b]),
            int_d(Some(-bm.clone()), Some(bm)),
        );
        let zero = self.cx.const_term(Value::int(0));
        let one = self.cx.const_term(Value::int(1));
        let bd = self.cx.d_bool.clone();
        // Rust's `/` cuts toward zero: below zero with a remainder, the floor is one less;
        // above zero with a remainder, the ceiling is one more
        let out = if name == "floor" {
            let neg = self.cx.term(Term::Prim(Op::Lt, vec![r, zero]), bd);
            let q1 = self.cx.term(Term::Prim(Op::Sub, vec![q, one]), qd.clone());
            self.cx.select(neg, q1, q, qd.clone())
        } else {
            let pos = self.cx.term(Term::Prim(Op::Lt, vec![zero, r]), bd);
            let q1 = self.cx.term(Term::Prim(Op::Add, vec![q, one]), qd.clone());
            self.cx.select(pos, q1, q, qd.clone())
        };
        let lo = iv.lo.map(|l| (l / bk.clone()).floor());
        let hi = iv.hi.map(|h| (h / bk).ceil());
        let set = V::Ty(range(lo, hi, true));
        Ok(Some(V::Res(out, Rc::new(set))))
    }

    /// A text operation of the library on texts not known when compiling.
    pub fn res_text(&mut self, op: TextOp, args: &[V], span: Span) -> R<V> {
        let mut ts = Vec::new();
        for a in args {
            if let V::Res(..) | V::Val(_) = a {
                ts.push(self.materialize(a, span)?);
            } else {
                return Ok(V::Any);
            }
        }
        let t = match op {
            TextOp::Split => {
                let d = Rc::new(Desc::VecT(vec![], Some(Rc::new(Desc::Str))));
                let t = self.cx.term(Term::Prim(Op::Text(op), ts), d);
                return self.res_list(t, V::Ty(Rc::new(Desc::Str)));
            }
            _ => self
                .cx
                .term(Term::Prim(Op::Text(op), ts), Rc::new(Desc::Str)),
        };
        Ok(V::Res(t, Rc::new(V::Ty(Rc::new(Desc::Str)))))
    }

    /// `format` with values not known when compiling: Rust's `format!` at run time. The text
    /// must be known; each hole that is not known is left to Rust with its spec.
    pub fn res_format(&mut self, text: &str, with: &[V], span: Span) -> R<V> {
        let mut lit = String::new();
        let mut holes = Vec::new();
        let cs: Vec<char> = text.chars().collect();
        let (mut i, mut next) = (0, 0usize);
        while i < cs.len() {
            let c = cs[i];
            if (c == '{' || c == '}') && cs.get(i + 1) == Some(&c) {
                lit.push(c);
                lit.push(c);
                i += 2;
                continue;
            }
            if c != '{' {
                lit.push(c);
                i += 1;
                continue;
            }
            let Some(end) = cs[i..].iter().position(|x| *x == '}') else {
                return err("E-FORMAT", span, "a `{` in the format text is not closed");
            };
            let spec: String = cs[i + 1..i + end].iter().collect();
            i += end + 1;
            let (pos, spec) = match spec.split_once(':') {
                Some((p, s)) => (p.to_string(), s.to_string()),
                None => (spec, String::new()),
            };
            let idx = if pos.is_empty() {
                next += 1;
                next - 1
            } else {
                pos.parse::<usize>().map_err(|_| super::BookError {
                    code: "E-FORMAT".into(),
                    message: "a hole is `{}`, `{n}` or `{:spec}`".into(),
                    line: super::eval::line_of(span),
                })?
            };
            let Some(v) = with.get(idx) else {
                return err(
                    "E-FORMAT",
                    span,
                    "the format text has more holes than `with` has members",
                );
            };
            if spec.ends_with('?') {
                return unsupported(span, "`{:?}` of a value not known when compiling");
            }
            let t = self.materialize(v, span)?;
            holes.push(t);
            if spec.is_empty() {
                lit.push_str("{}");
            } else {
                lit.push_str(&format!("{{:{spec}}}"));
            }
        }
        let mut kids = vec![self.cx.const_term(Value::Str(Rc::from(lit.as_str())))];
        kids.extend(holes);
        let d = Rc::new(Desc::Str);
        let t = self.cx.term(Term::Prim(Op::Format, kids), d.clone());
        Ok(V::Res(t, Rc::new(V::Ty(d))))
    }

    // ------------------------------------------------------------------ structs that combine with themselves

    /// The field `f` of a struct that combines with itself, asked again inside a choice made
    /// as the program runs (section 8): a `Term::Call` of a template worked out once, whose
    /// parameters are the struct's given fields. `declared` is the set the field's statements
    /// say it is in. `None` when the given fields have no run-time form.
    pub fn self_call(
        &mut self,
        sv: &Rc<StructV>,
        f: &str,
        keys: &[usize],
        declared: &V,
        span: Span,
    ) -> R<Option<V>> {
        // the pieces of the definition the field comes from
        let def_pieces: Vec<Piece> = sv
            .pieces
            .iter()
            .filter(|p| matches!(p, Piece::Lit { lit, .. } if keys.contains(&lit.key)))
            .cloned()
            .collect();
        let def = StructV::new(def_pieces.clone(), None);
        let given: Vec<String> = super::show::sorted_fields(sv.fields())
            .into_iter()
            .filter(|g| g != f && self.field_is_given(sv, g))
            .collect();
        // each given field's term here
        let mut args = Vec::new();
        for g in &given {
            let x = self.field(sv, g, span)?;
            match self.term_of(&x) {
                Some(t) => args.push(t),
                None => return Ok(None),
            }
        }
        let mut k = keys.to_vec();
        k.sort();
        let key = (k, f.to_string());
        let rd = self.to_desc(declared);
        let tpl = match self.self_tpls.get(&key).copied() {
            Some(t) => t,
            None => {
                // the sets the definition says the given fields are in
                let mut sets = Vec::new();
                let probe = def.fresh();
                for g in &given {
                    let s = if def.has(g) {
                        self.statements_for(&def, &probe, g)?
                    } else {
                        V::Any
                    };
                    sets.push(self.top_ref(s));
                }
                let params: Vec<Rc<Desc>> = sets.iter().map(|s| self.to_desc(s)).collect();
                let tpl_index = self.cx.templates.len();
                self.self_tpls.insert(key.clone(), tpl_index);
                let given2 = given.clone();
                let f2 = f.to_string();
                let r = self.build_template(
                    &f2.clone(),
                    params,
                    Some(rd.clone()),
                    move |ev, _tpl, ps| {
                        let mut pieces = def_pieces;
                        for ((g, s), p) in given2.iter().zip(sets).zip(ps) {
                            let v = ev.view(p, s)?;
                            pieces.push(Piece::Given {
                                name: g.clone(),
                                val: v,
                            });
                        }
                        let this = StructV::new(pieces, None);
                        let saved = ev.save();
                        let r = ev.field(&this, &f2, span);
                        ev.restore(saved);
                        r
                    },
                    span,
                );
                match r {
                    Ok((t, _)) => t,
                    Err(_) => {
                        // the body has no run-time form: what is known is the declared set
                        self.self_tpls.remove(&key);
                        return Ok(None);
                    }
                }
            }
        };
        if !self.cx.building.contains(&tpl) {
            args.extend(self.cx.templates[tpl].captured.clone());
        }
        let t = self.cx.term(Term::Call(tpl, args), rd);
        Ok(Some(self.view(t, declared.clone())?))
    }
}

impl Ev {
    /// `v.graph` (section 6): how a value follows from what is not known yet, as a list of
    /// steps `{ op, text, reads }`, each after the steps it reads; `reads` holds their
    /// positions. A struct's steps are those of its fields.
    pub fn graph_of(&mut self, v: &V, span: Span) -> R<V> {
        let mut roots = Vec::new();
        self.graph_roots(v, &mut roots, 0, span)?;
        let mut order: Vec<TermId> = Vec::new();
        let mut seen: HashMap<TermId, usize> = HashMap::new();
        let mut steps: Vec<(String, String, Vec<TermId>)> = Vec::new();
        fn visit(
            ev: &Ev,
            t: TermId,
            seen: &mut HashMap<TermId, usize>,
            order: &mut Vec<TermId>,
            steps: &mut Vec<(String, String, Vec<TermId>)>,
        ) {
            if seen.contains_key(&t) {
                return;
            }
            let term = ev.cx.terms[t as usize].clone();
            let mut reads = term.children();
            let (op, text): (String, String) = match &term {
                Term::Sym(_) => ("input".into(), String::new()),
                Term::Port(i) => (
                    "input".into(),
                    ev.cx
                        .ports
                        .get(*i)
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                ),
                Term::Param(..) => ("member".into(), String::new()),
                Term::Const(v) => ("constant".into(), super::show::fmt_value(v)),
                Term::Prim(Op::Format, a) => {
                    let text = match &ev.cx.terms[a[0] as usize] {
                        Term::Const(Value::Str(s)) => s.to_string(),
                        _ => String::new(),
                    };
                    reads.remove(0);
                    ("format".into(), text)
                }
                Term::Prim(op, _) => (format!("{op:?}").to_lowercase(), String::new()),
                Term::Select(..) => ("choose".into(), String::new()),
                Term::TagIs(_, k) => ("is".into(), format!("{k:?}").to_lowercase()),
                Term::KeyIn(_, k) => ("has".into(), super::show::fmt_value(k)),
                Term::Same(..) => ("same".into(), String::new()),
                Term::Field(_, k) => (
                    "field".into(),
                    match k {
                        Value::Kw(s) | Value::Str(s) => s.to_string(),
                        other => super::show::fmt_value(other),
                    },
                ),
                Term::Cast(_) => ("as".into(), String::new()),
                Term::Call(tpl, _) => ("again".into(), ev.cx.templates[*tpl].name.clone()),
                Term::Each(kind, ..) => (format!("{kind:?}").to_lowercase(), String::new()),
                other => (
                    format!("{other:?}").chars().take(12).collect(),
                    String::new(),
                ),
            };
            for r in &reads {
                visit(ev, *r, seen, order, steps);
            }
            seen.insert(t, order.len());
            order.push(t);
            steps.push((op, text, reads));
        }
        for t in roots {
            visit(self, t, &mut seen, &mut order, &mut steps);
        }
        let mut out = Vec::new();
        for (op, text, reads) in steps {
            let rs = reads
                .iter()
                .map(|r| V::Val(Value::int(seen[r] as i64)))
                .collect();
            let pieces = vec![
                Piece::Given {
                    name: "op".into(),
                    val: V::Val(Value::Str(Rc::from(op.as_str()))),
                },
                Piece::Given {
                    name: "reads".into(),
                    val: super::lists::list_of(rs),
                },
                Piece::Given {
                    name: "text".into(),
                    val: V::Val(Value::Str(Rc::from(text.as_str()))),
                },
            ];
            out.push(V::Struct(StructV::new(pieces, None)));
        }
        Ok(super::lists::list_of(out))
    }

    fn graph_roots(&mut self, v: &V, out: &mut Vec<TermId>, depth: u32, span: Span) -> R<()> {
        match v {
            V::Val(_) | V::Never => Ok(()),
            V::Struct(sv) if depth < 4 => {
                let sv = sv.clone();
                for f in super::show::sorted_fields(sv.fields()) {
                    self.lenient += 1;
                    let x = self.field(&sv, &f, span);
                    self.lenient -= 1;
                    let x = x?;
                    self.graph_roots(&x, out, depth + 1, span)?;
                }
                Ok(())
            }
            V::List(l) => {
                for x in l.items.clone() {
                    self.graph_roots(&x, out, depth + 1, span)?;
                }
                Ok(())
            }
            _ => {
                if let Some(t) = self.term_of(v) {
                    out.push(t);
                }
                Ok(())
            }
        }
    }
}

impl Ev {
    /// `repr` or `display` of a number, text or Bool not known when compiling: Rust's
    /// `format!` at run time.
    pub fn res_text_form(&mut self, t: TermId, s: &V, repr: bool, span: Span) -> R<V> {
        let is_bool = self.includes(
            s,
            &V::union(vec![
                V::Val(self.cx.bool_val(true)),
                V::Val(self.cx.bool_val(false)),
            ]),
        )?;
        let pat = match (super::ops::set_nk(s), repr) {
            (super::ops::NK::Exact, _) => "{}",
            (super::ops::NK::F64, false) | (super::ops::NK::F32, false) => "{}",
            (super::ops::NK::F64, true) => "{}.float",
            (super::ops::NK::F32, true) => "{}.float32",
            _ if is_bool => "{}",
            _ if matches!(s, V::Ty(d) if matches!(**d, Desc::Str)) => {
                if repr {
                    "{:?}"
                } else {
                    "{}"
                }
            }
            _ => return unsupported(span, "the text form of this value not known when compiling"),
        };
        let lit = self.cx.const_term(Value::Str(Rc::from(pat)));
        let d = Rc::new(Desc::Str);
        let t1 = self
            .cx
            .term(Term::Prim(Op::Format, vec![lit, t]), d.clone());
        Ok(V::Res(t1, Rc::new(V::Ty(d))))
    }
}
