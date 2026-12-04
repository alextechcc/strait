//! What is left for run time when a list, a struct that combines with itself, or a field of
//! the library is worked out from values not known when compiling (book sections 6 to 10).
//!
//! The steps left are terms of the residual layer the code generator already reads:
//!
//! - walking a list that arrives while the program runs (`[x * 2 for x in xs]`) is a
//!   `Term::Each` (`Map`, and `Filter` for members left out) whose body is a `Template`
//!   worked out once for a member not known (`Term::Param`);
//! - `len` and positions of such a list are `Op::Len` and `Op::Index`; any other field of
//!   `List` (`lists.graph`) is worked out from its written definition, one that reads itself a
//!   `Template` over the list's tails, read as a step of the list's store (`Op::List(Sum)`, …)
//!   where its work is that step's (`steps.rs`);
//! - a struct that combines with itself on values not known (`(fact: { n: k }).value`) is a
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

/// (`list_field_template_over`: a tail the template is read again at may be shorter than the
/// lists it was made for)
const NOT_EVERY_TAIL: &str = "a tail shorter than the lists the template is about";

/// A walk of a list that arrives while the program runs, `[e for p in xs]`, whose members
/// are structs with no run-time form: what is needed to work a member out where the list is
/// walked again (`[g for q in that]` is one walk of `xs`, each member `g` of `e`).
#[derive(Clone)]
pub struct DeferredMap {
    f: AstRef<ast::For>,
    env: Env,
    /// The list walked (its members kept by the walk's pattern), and the set of a member.
    coll: TermId,
    member: V,
}

/// A walk of a range whose end arrives while the program runs, `[e for k in from..to]` with
/// one `in` part: what is needed to work out one member by itself (`Ev::range_walks`).
#[derive(Clone)]
pub struct RangeWalk {
    f: AstRef<ast::For>,
    env: Env,
    from: TermId,
    to: TermId,
}

impl DeferredMap {
    pub(crate) fn env(&self) -> &Env {
        &self.env
    }
    pub(crate) fn member(&self) -> &V {
        &self.member
    }
}

impl Ev {
    /// Why a value had only where the test `c` holds may have none, when the test is of a
    /// value that may be a `Failure` (`said[k]`, a member read at a position not known, given
    /// to a field of `Str`: the value is had only where it is a text, and it may be `None`):
    /// `E-MAY-FAIL`, as a read into it is, rather than that a set may be empty.
    pub(crate) fn guard_may_fail(&mut self, c: TermId, span: Span) -> R<Option<super::Error>> {
        let Term::TagIs(t, _) = self.cx.terms[c as usize] else { return Ok(None) };
        let d = self.cx.term_desc[t as usize].clone();
        let alts: Vec<Rc<Desc>> = match &*d {
            Desc::Union(ds) => ds.clone(),
            _ => vec![d.clone()],
        };
        let mut failure = None;
        for a in &alts {
            let x = match &**a {
                Desc::Single(x @ Value::Tag(..)) => x.clone(),
                Desc::Tag(def, None) => Value::Tag(def.clone(), None),
                _ => continue,
            };
            if self.is_failure_tag(&x, span)? {
                let Value::Tag(def, _) = &x else { unreachable!() };
                failure = Some(def.name.to_string());
                break;
            }
        }
        let Some(failure) = failure else { return Ok(None) };
        // the value tested, as the program reads it where that can be said (`said[…]`)
        fn shown(cx: &crate::Cx, t: TermId) -> Option<String> {
            match &cx.terms[t as usize] {
                Term::Field(_, Value::Kw(n)) => Some(n.to_string()),
                Term::Prim(Op::At | Op::Index | Op::MapAt, a) if a.len() == 2 => Some(format!("{}[…]", shown(cx, a[0])?)),
                Term::Cast(x) => shown(cx, *x),
                _ => None,
            }
        }
        let what = shown(&self.cx, t).map(|n| format!("`{n}`")).unwrap_or_else(|| "a value read from it".to_string());
        Ok(Some(
            super::Error::new(
                "E-MAY-FAIL",
                span,
                format!("this has a value only where {what} is no `{failure}`, and {what} may be `{failure}`"),
            )
            .with_because("nothing reads into a value that may be a `Failure` (`None`, `Missing`, `Err`, …) before a `match` takes it apart: no silent absence")
            .with_help(format!("match {what} where it is given (`{failure} => …`), or give a default in its place with `or`")),
        ))
    }

    /// The term a value is at run time. A value that may be empty, or a set of many values,
    /// has none.
    pub fn materialize(&mut self, v: &V, span: Span) -> R<TermId> {
        // a template that is a text is given to Rust as its text (`templates.rs`)
        if super::templates::text_template(v) {
            let t = self.template_text(v, span)?.unwrap_or(V::Never);
            return self.materialize(&t, span);
        }
        match v {
            // a struct value: a record of its fields (`record_defs` says which definition)
            V::Struct(sv) if sv.inst.get().is_none() => return self.record_term(sv, span),
            // a run-time choice of values that are records or lists: the choice of their terms
            V::Choice(c, a, b) if !matches!(self.term_of(v), Some(_)) => {
                let (c, a, b) = (*c, (**a).clone(), (**b).clone());
                let x = self.materialize(&a, span)?;
                let y = self.materialize(&b, span)?;
                let d = crate::value::union_of(vec![
                    self.cx.term_desc[x as usize].clone(),
                    self.cx.term_desc[y as usize].clone(),
                ]);
                return Ok(self.cx.select(c, x, y, d));
            }
            _ => {}
        }
        // a list of a fixed length, each member with a term: a record of positions (the
        // empty list, a record of none)
        if let V::List(l) = v {
            if l.items.is_empty() && l.tail.is_none() {
                return Ok(self.cx.term(Term::MkRecord(vec![]), Rc::new(Desc::VecT(vec![], None))));
            }
            if l.tail.is_none() {
                let l = l.clone();
                let mut es = Vec::new();
                for (i, x) in l.items.iter().enumerate() {
                    es.push((Value::int(i as i64), self.materialize(x, span)?));
                }
                let ds = es
                    .iter()
                    .map(|(_, t)| self.cx.term_desc[*t as usize].clone())
                    .collect();
                let d = Rc::new(Desc::VecT(ds, None));
                return Ok(self.cx.term(Term::MkRecord(es), d));
            }
        }
        match self.term_of(v) {
            Some(t) => Ok(t),
            None => match v {
                // a value that has one where a test holds, and the test is known to hold here
                V::Guarded(c, x) if self.cx.prove(*c) == crate::facts::V3::Yes => {
                    let x = (**x).clone();
                    self.materialize(&x, span)
                }
                V::Guarded(c, _) => {
                    if let Some(e) = self.guard_may_fail(*c, span)? {
                        return Err(e);
                    }
                    err("E-NEVER", span, "this may have no value: its set may be empty (narrow it with a `match`)")
                }
                _ => {
                    // (said without writing the value out: `set_text` works out every field
                    // of a struct, and this error is often caught and passed over, so writing
                    // it made the units library some 400 times slower to compile)
                    let k = match v {
                        V::Struct(_) => "a struct",
                        V::List(_) | V::Gen(..) | V::ListSet(_) => "a list",
                        V::Any => "a value that may be anything",
                        _ => "a set of many values",
                    };
                    unsupported(
                        span,
                        &format!("a value of this kind as a run-time step ({k})"),
                    )
                }
            },
        }
    }

    /// A struct value as a run-time record: each field it has, by name. Fields known to one
    /// value are in it as constants (a store leaves them out). The definition it comes from
    /// is kept in `record_defs`, for the Rust boundary to find the struct's store.
    pub fn record_term(&mut self, sv: &Rc<StructV>, span: Span) -> R<TermId> {
        // A struct value of a definition one of whose fields is being worked out, given values
        // not known when compiling (`{ ..s, steps: steps[k..] }` while a field of `s` is
        // worked out): the value combining with itself (section 8). Its record would hold
        // records of itself without end, so it has no run-time form of its own: the walk that
        // makes it is kept, and its fields are worked out where they are read.
        if self.combines_with_itself(sv) && !self.given_known(sv, span) {
            return unsupported(span, "a struct that combines with itself on sets of many values, as a run-time step");
        }
        // A copy of a value whose record is being made, inside that record (`history` of a
        // value step by step holds copies of it, each holding copies again): the same, with no
        // end, so it has no run-time form of its own either.
        let keys = sv.lit_keys();
        let copy = sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }));
        if copy && self.recording.contains(&keys) {
            return unsupported(span, "a copy of a value inside that value's record, as a run-time step");
        }
        self.recording.push(keys);
        let r = self.record_fields(sv, span);
        self.recording.pop();
        r
    }

    fn record_fields(&mut self, sv: &Rc<StructV>, span: Span) -> R<TermId> {
        let mut es = Vec::new();
        let mut entries = std::collections::BTreeMap::new();
        for f in super::show::sorted_fields(sv.fields()) {
            let x = self.field(sv, &f, span)?;
            let x = self.need(x, span)?;
            let t = match &x {
                // a list in a struct is a vector
                V::List(l) if l.tail.is_none() => {
                    let items = l.items.clone();
                    let mut ts = Vec::new();
                    for it in &items {
                        ts.push(self.materialize(it, span)?);
                    }
                    self.vector_term(ts)
                }
                _ => self.materialize(&x, span)?,
            };
            entries.insert(Value::kw(&f), (true, self.cx.term_desc[t as usize].clone()));
            es.push((Value::kw(&f), t));
        }
        let d = Rc::new(Desc::MapT(crate::value::MapTy {
            entries,
            pairs: vec![],
            closed: true,
        }));
        let t = self.cx.term(Term::MkRecord(es), d);
        self.record_defs.insert(t, sv.lit_keys());
        Ok(t)
    }

    /// A vector of these terms, in order (`Push` onto the empty vector).
    pub fn vector_term(&mut self, ts: Vec<TermId>) -> TermId {
        let ed = crate::value::union_of(
            ts.iter()
                .map(|t| self.cx.term_desc[*t as usize].clone())
                .collect(),
        );
        let d = Rc::new(Desc::VecT(vec![], Some(ed)));
        let mut acc = self.cx.term(Term::Const(Value::vector(vec![])), d.clone());
        for t in ts {
            acc = self.cx.term(Term::Prim(Op::Push, vec![acc, t]), d.clone());
        }
        acc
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
        // (the value's fields are worked out as it is made into the body, so the facts the
        // body learned, `k < xs.len + 1` of a member of a range, hold there too)
        let r = build(self, tpl, ps).and_then(|v| {
            let body = self.materialize(&v, span)?;
            Ok((v, body))
        });
        self.cx.reset(m);
        self.cx.building.pop();
        let (v, body) = r?;
        if result.is_none() {
            self.cx.templates[tpl].result = self.cx.term_desc[body as usize].clone();
        }
        self.cx.templates[tpl].body = Some(body);
        let captured = self.cx.captured(tpl, body);
        self.cx.templates[tpl].captured = captured;
        // the same template worked out again (the same walk, read from another struct
        // value): the earlier one, so the run-time step is shared and done once
        if let Some(j) = self.same_template(tpl) {
            return Ok((j, v));
        }
        Ok((tpl, v))
    }

    /// An earlier template with the same parameters, result, captured values and body (its
    /// own parameters in place of this one's).
    pub(crate) fn same_template(&mut self, tpl: usize) -> Option<usize> {
        let body = self.cx.templates[tpl].body?;
        for j in 0..tpl {
            let (a, b) = (&self.cx.templates[j], &self.cx.templates[tpl]);
            if a.body.is_none()
                || a.name != b.name
                || a.params != b.params
                || a.result != b.result
                || a.captured != b.captured
            {
                continue;
            }
            let mut memo = HashMap::new();
            let moved = self.retarget(body, tpl, j, &mut memo);
            if Some(moved) == self.cx.templates[j].body {
                return Some(j);
            }
        }
        None
    }

    /// `t` with the parameters (and uses) of template `from` made those of `to`.
    fn retarget(
        &mut self,
        t: TermId,
        from: usize,
        to: usize,
        memo: &mut HashMap<TermId, TermId>,
    ) -> TermId {
        if let Some(r) = memo.get(&t) {
            return *r;
        }
        let term = self.cx.terms[t as usize].clone();
        let d = self.cx.term_desc[t as usize].clone();
        let r = match &term {
            Term::Param(p, i) if *p == from => self.cx.term(Term::Param(to, *i), d),
            _ => {
                let kids = term.children();
                if kids.is_empty() && !matches!(term, Term::Call(..)) {
                    t
                } else {
                    let nk: Vec<TermId> = kids
                        .iter()
                        .map(|k| self.retarget(*k, from, to, memo))
                        .collect();
                    let nt = match &term {
                        Term::Call(p, _) if *p == from => Term::Call(to, nk),
                        _ => term.with_children(&nk),
                    };
                    self.cx.term(nt, d)
                }
            }
        };
        memo.insert(t, r);
        r
    }

    /// The set of the members of a list not known when compiling, when it is known.
    pub fn res_member_set(&self, s: &V) -> Option<V> {
        match s {
            V::ListSet(ls) => Some(ls.member.clone()),
            // (a list set as a type: one whose members are all of one, `[Nat; _]` seen as such)
            V::Ty(d) => match &**d {
                crate::value::Desc::VecT(fixed, Some(m)) if fixed.is_empty() => Some(V::Ty(m.clone())),
                _ => None,
            },
            // (of the sets it is in, one that says its members: `Window & [_, ..]`, a window
            // matched by a pattern that says nothing of them)
            V::Inter(ps) => {
                let ms: Vec<V> = ps.iter().filter_map(|p| self.res_member_set(p)).collect();
                ms.iter().find(|m| !matches!(m, V::Any)).or(ms.first()).cloned()
            }
            // (one of two sets of lists, chosen as the program runs: a member of either)
            V::Choice(_, a, b) => {
                let (x, y) = (self.res_member_set(a)?, self.res_member_set(b)?);
                Some(V::union(vec![x, y]))
            }
            // (a list known when compiling, as the set of lists it is: one of its members)
            V::List(l) => {
                let mut ms: Vec<V> = l.items.clone();
                if let Some(t) = &l.tail {
                    ms.push(self.res_member_set(t)?);
                }
                (!ms.is_empty()).then(|| V::union(ms))
            }
            // (a list worked out a member at a time, known whole when compiling)
            V::Gen(g, off) if g.ended.get() => {
                let ms: Vec<V> = g.memo.borrow().iter().skip(*off).cloned().collect();
                (!ms.is_empty()).then(|| V::union(ms))
            }
            // a list narrowed by `List` (`many: List`): empty, or a first member and the rest,
            // each the same list set
            // (the empty list among them holds no member)
            V::Union(ps) => {
                let empty = |p: &V| matches!(p, V::List(l) if l.items.is_empty() && l.tail.is_none());
                let ms: Option<Vec<V>> = ps.iter().filter(|p| !empty(p)).map(|p| self.res_member_set(p)).collect();
                ms.filter(|m| !m.is_empty()).map(V::union)
            }
            _ => None,
        }
    }

    /// `List`, the library's lists (every list ends).
    fn finite_set(&mut self) -> R<V> {
        match self.lib_by_name.get("List").copied() {
            Some(i) => {
                let v = self.name_value(i)?;
                Ok(self.top_ref(v))
            }
            None => Ok(V::Any),
        }
    }

    /// A list chosen as the program runs (`match n { 0 => [], _ => [x] }` on a value not
    /// known): a list not known when compiling, the vector of the list chosen, whose members
    /// are in the union of the two lists' members. `None` when `v` is not a run-time choice
    /// between two lists that end.
    pub fn chosen_list(&mut self, v: &V, span: Span) -> R<Option<V>> {
        // `[x, ..xs]` with `xs` chosen as the program runs: `[x, ..a]` or `[x, ..b]`
        if let V::List(l) = v {
            if let Some(V::Choice(c, a, b)) = &l.tail {
                let (c, a, b) = (*c, (**a).clone(), (**b).clone());
                let x = self.make_list(l.items.clone(), Some(a));
                let y = self.make_list(l.items.clone(), Some(b));
                let both = self.choice(c, x, y);
                return self.chosen_list(&both, span);
            }
            return Ok(None);
        }
        let V::Choice(c, a, b) = v else {
            return Ok(None);
        };
        let (c, a, b) = (*c, (**a).clone(), (**b).clone());
        let Some((x, ma)) = self.list_vector(&a, span)? else {
            return Ok(None);
        };
        let Some((y, mb)) = self.list_vector(&b, span)? else {
            return Ok(None);
        };
        let member = V::union(vec![ma, mb]);
        let ed = self.to_desc(&member);
        let d = Rc::new(Desc::VecT(vec![], Some(ed)));
        // (an empty list is a vector of the members of the other)
        let empty = |ev: &mut Self, t: Option<TermId>| {
            t.unwrap_or_else(|| ev.cx.term(Term::Const(Value::vector(vec![])), d.clone()))
        };
        let (x, y) = (empty(self, x), empty(self, y));
        let t = self.cx.select(c, x, y, d);
        Ok(Some(self.res_list(t, member)?))
    }

    /// A list that ends as a run-time vector, and the set its members are in: a list
    /// written out (each member's term), one not known when compiling, or one chosen as the
    /// program runs. `None` for anything else.
    /// (`None` for the term of an empty list, whose members are any set.)
    fn list_vector(&mut self, v: &V, span: Span) -> R<Option<(Option<TermId>, V)>> {
        let v = match v {
            V::Choice(..) => match self.chosen_list(v, span)? {
                Some(l) => l,
                None => return Ok(None),
            },
            other => other.clone(),
        };
        match &v {
            V::List(l) if l.tail.is_none() => {
                let items = l.items.clone();
                let mut ts = Vec::new();
                let mut members = Vec::new();
                for x in items.iter() {
                    ts.push(self.materialize(x, span)?);
                    members.push(super::forc::set_of_member(x));
                }
                let member = V::union(members);
                let t = if ts.is_empty() { None } else { Some(self.vector_term(ts)) };
                Ok(Some((t, member)))
            }
            V::Res(t, s) => Ok(self.res_member_set(s).map(|m| (Some(*t), m))),
            _ => Ok(None),
        }
    }

    pub(crate) fn res_list(&mut self, t: TermId, member: V) -> R<V> {
        let source = self.finite_set()?;
        Ok(V::Res(
            t,
            Rc::new(V::ListSet(Rc::new(ListSetV {
                source,
                member,
                source_name: Some("List".into()),
            }))),
        ))
    }

    // ------------------------------------------------------------------ `for` at run time

    /// `[e for p in xs]` with `xs` not known when compiling: a `Filter` when the pattern may
    /// leave members out, then a `Map` of the body.
    pub fn for_residual(
        &mut self,
        f: &ast::For,
        env: &Env,
        xs: TermId,
        member: V,
        list_set: Option<V>,
        span: Span,
    ) -> R<V> {
        if let Some(d) = self.deferred_maps.get(&xs).cloned() {
            return self.for_deferred(f, env, d, span);
        }
        let me = f as *const ast::For as usize;
        if self.residual_fors.iter().filter(|x| **x == me).count() >= 2 {
            return super::eval::unsupported(span, "a walk of a list known only as the program runs, met again inside its own walks of members of members: a list whose members may be lists, without end");
        }
        self.residual_fors.push(me);
        let r = self.for_residual_in(f, env, xs, member, list_set, span);
        self.residual_fors.pop();
        r
    }

    fn for_residual_in(
        &mut self,
        f: &ast::For,
        env: &Env,
        xs: TermId,
        member: V,
        list_set: Option<V>,
        span: Span,
    ) -> R<V> {
        if f.clauses.len() > 1 {
            return self.for_flat(f, env, xs, member, span);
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
                let _ = ftpl;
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
        // what each member kept writes: named after the struct it makes, if it makes one
        // (`[(comment: { … }).html for [a, w] in items]` is `comment`)
        let made = made_name(&f.body).unwrap_or("each");
        let mark = self.cx.templates.len();
        let built = self.build_template(
            made,
            vec![ed.clone()],
            None,
            |ev, _tpl, ps| {
                // (what is known of a member of the list walked, before it is taken apart; the
                // walk's own test is learned once it is taken apart, below)
                ev.learn_kept_member(xs, ps[0]);
                let (fit, names) = ev.for_member_test(f, env, ps[0], &coll_member, span)?;
                // the member is known to be kept here
                if let Some(t) = ev.fit_term(fit) {
                    ev.cx.learn(t, true, false);
                }
                ev.learn_range_member(coll, ps[0]);
                let env2 = push(env, Frame::Local(names));
                ev.eval(&f.body, &env2)
            },
            span,
        );
        let (mtpl, body) = match built {
            Ok(b) => b,
            // each member a struct with no run-time form (a component for each row): the walk
            // is kept, and worked out where the list it makes is walked in its turn, each
            // member then read for what that walk needs of it
            Err(e) if e.code == "E-UNSUPPORTED" && e.message.contains("as a run-time step") => {
                self.cx.templates.truncate(mark);
                let d = Rc::new(Desc::VecT(vec![], None));
                let t = self.fresh_sym(d);
                self.keep_range_walk(t, f, env, coll);
                let member = self.deferred_member(f, env, coll, &coll_member, span)?;
                self.deferred_maps.insert(
                    t,
                    DeferredMap { f: AstRef(f as *const _), env: env.clone(), coll, member: coll_member.clone() },
                );
                let m = self.top_ref(member);
                return self.res_list(t, m);
            }
            Err(e) => return Err(e),
        };
        let rd = self.cx.templates[mtpl].result.clone();
        let mut args = vec![coll];
        args.extend(self.cx.templates[mtpl].captured.clone());
        let d = Rc::new(Desc::VecT(vec![], Some(rd)));
        let t = self.cx.term(Term::Each(EachKind::Map, mtpl, args), d);
        self.keep_range_walk(t, f, env, coll);
        let m = self.walk_member_set(body);
        let made = self.res_list(t, m)?;
        // (round 5) a walk that keeps every member is as long as its list: what the list's
        // set says of `len` (`[Item; <= 4]`) holds of it too (a sum of it is bounded so)
        let lens = match (&keep_fit, &list_set) {
            (Fit::Yes, Some(s)) => self.len_parts(s),
            _ => vec![],
        };
        if lens.is_empty() {
            return Ok(made);
        }
        let V::Res(_, every) = &made else { return Ok(made) };
        let mut parts = vec![(**every).clone()];
        parts.extend(lens);
        Ok(V::Res(t, Rc::new(V::Inter(Rc::new(parts)))))
    }

    /// What a member `x` of a list a walk kept members of is known of: the walk's test holds
    /// of it (`[p for p: [_, { deleted: false }] in rows]` keeps only members whose `deleted`
    /// is `false`, so a member of it, walked again, is seen to be in that set). Through a
    /// walk that gives each member back as it is (`[p for p: … in xs]`, after its test), and
    /// through each test the list's members passed on the way.
    fn learn_kept_member(&mut self, coll: TermId, member: TermId) {
        let mut c = coll;
        for _ in 0..16 {
            while let Term::Cast(u) = self.cx.terms[c as usize] {
                c = u;
            }
            match self.cx.terms[c as usize].clone() {
                // a walk whose step gives the member back: the members are those of its list
                Term::Each(EachKind::Map, tpl, a) if self.gives_member_back(tpl) => c = a[0],
                // a walk that keeps the members its test holds of
                Term::Each(EachKind::Filter, tpl, a) => {
                    if let Some(body) = self.cx.templates[tpl].body {
                        let mut memo = HashMap::new();
                        let test = self.with_param(body, tpl, member, &mut memo);
                        self.cx.learn(test, true, false);
                    }
                    c = a[0];
                }
                _ => return,
            }
        }
    }

    /// Whether the step of the walk `tpl` gives its member back as it is (the member itself,
    /// or a record of its own parts, `[k, v]` of a pair taken apart and put back).
    fn gives_member_back(&self, tpl: usize) -> bool {
        let Some(b) = self.cx.templates[tpl].body else { return false };
        self.copy_of_member(b, tpl, &mut Vec::new())
    }

    /// Whether `t` is the part of the walk `tpl`'s member at `path`, or a record of its parts.
    fn copy_of_member(&self, mut t: TermId, tpl: usize, path: &mut Vec<Value>) -> bool {
        while let Term::Cast(u) = self.cx.terms[t as usize] {
            t = u;
        }
        if let Term::MkRecord(es) = &self.cx.terms[t as usize] {
            // (as many parts as the part has, each its own)
            let whole = match &*self.cx.term_desc[t as usize] {
                Desc::VecT(ds, None) => ds.len() == es.len(),
                Desc::MapT(m) => m.closed && m.entries.len() == es.len(),
                _ => false,
            };
            return whole
                && !es.is_empty()
                && es.iter().all(|(k, e)| {
                    path.push(k.clone());
                    let ok = self.copy_of_member(*e, tpl, path);
                    path.pop();
                    ok
                });
        }
        // the parts read, last to first
        let mut at = t;
        for k in path.iter().rev() {
            loop {
                match &self.cx.terms[at as usize] {
                    Term::Cast(u) => at = *u,
                    _ => break,
                }
            }
            match &self.cx.terms[at as usize] {
                Term::Field(x, k2) if k2 == k => at = *x,
                _ => return false,
            }
        }
        while let Term::Cast(u) = self.cx.terms[at as usize] {
            at = u;
        }
        matches!(self.cx.terms[at as usize], Term::Param(p, 0) if p == tpl)
    }

    /// `t` with the member of the walk `tpl` (its parameter) the term `x`.
    fn with_param(&mut self, t: TermId, tpl: usize, x: TermId, memo: &mut HashMap<TermId, TermId>) -> TermId {
        if let Some(r) = memo.get(&t) {
            return *r;
        }
        let term = self.cx.terms[t as usize].clone();
        let r = match &term {
            Term::Param(p, 0) if *p == tpl => {
                // (seen at the parameter's set)
                let d = self.cx.term_desc[t as usize].clone();
                if self.cx.term_desc[x as usize] == d { x } else { self.cx.term(Term::Cast(x), d) }
            }
            _ => {
                let kids = term.children();
                if kids.is_empty() {
                    t
                } else {
                    let nk: Vec<TermId> = kids.iter().map(|k| self.with_param(*k, tpl, x, memo)).collect();
                    if nk == kids {
                        t
                    } else {
                        let d = self.cx.term_desc[t as usize].clone();
                        let nt = term.with_children(&nk);
                        self.cx.term(nt, d)
                    }
                }
            }
        };
        memo.insert(t, r);
        r
    }

    /// What a member `x` of the list `coll` is known to be, where `coll` is a range that ends
    /// while the program runs (`from..to`): at least `from` and below `to`; or a list's
    /// `enumerated`: its position below the list's length (a `for` over it learns them,
    /// wherever its members are worked out).
    fn learn_range_member(&mut self, coll: TermId, member: TermId) {
        self.learn_kept_member(coll, member);
        let ev = self;
        let ps = [member];
        // a member `[i, m]` of `xs.enumerated` (or of a list that is as long, `xs.reversed`):
        // its position is below the list's length
        if let Term::Prim(Op::List(ListOp::Enumerated), a) = ev.cx.terms[coll as usize].clone() {
            if let Desc::VecT(_, Some(pair)) = &*ev.cx.term_desc[coll as usize].clone() {
                if let Desc::VecT(ds, _) = &**pair {
                    if let Some(first) = ds.first() {
                        let i = ev.cx.term(Term::Field(member, Value::int(0)), first.clone());
                        let len = ev.cx.len_term(a[0]);
                        // (and below it seen at its set, as `xs.len` is read: `res_len`)
                        let ld = ev.cx.term_desc[len as usize].clone();
                        let seen = ev.cx.term(Term::Cast(len), ld);
                        let b = ev.cx.d_bool.clone();
                        for l in [len, seen] {
                            let below = ev.cx.term(Term::Prim(Op::Lt, vec![i, l]), b.clone());
                            ev.cx.learn(below, true, false);
                        }
                    }
                }
            }
            return;
        }
        if let Term::Prim(Op::List(ListOp::Range), r) = ev.cx.terms[coll as usize].clone() {
            let b = ev.cx.d_bool.clone();
            let from = ev.cx.term(Term::Prim(Op::Le, vec![r[0], ps[0]]), b.clone());
            ev.cx.learn(from, true, false);
            // below the end, and below what the end is at most (the smaller of two
            // numbers is at most each)
            let mut ends = vec![r[1]];
            if let Term::Select(c, x, y) = ev.cx.terms[r[1] as usize].clone() {
                // `c` (or `c == true`) is `x <= y`, `x < y`: the end is the smaller
                let strip = |ev: &Self, mut t: TermId| {
                    while let Term::Cast(u) = ev.cx.terms[t as usize] {
                        t = u;
                    }
                    t
                };
                let mut c = c;
                if let Term::Prim(Op::Eq, v) = ev.cx.terms[c as usize].clone() {
                    if v.len() == 2 && ev.cx.term_const_bool(v[1]) == Some(true) {
                        c = v[0];
                    }
                }
                if let Term::Prim(Op::Le | Op::Lt, v) = ev.cx.terms[c as usize].clone() {
                    if v.len() == 2
                        && strip(ev, v[0]) == strip(ev, x)
                        && strip(ev, v[1]) == strip(ev, y)
                    {
                        ends.extend([x, y]);
                    }
                }
            }
            // (a number seen at a narrower set is the same number)
            let mut all = Vec::new();
            for mut e in ends {
                all.push(e);
                while let Term::Cast(y) = ev.cx.terms[e as usize] {
                    e = y;
                    all.push(e);
                }
            }
            // (and inside a sum: `xs.len + 1` with `xs.len` seen at a narrower set)
            let mut all2 = all.clone();
            for &e in &all {
                let u = ev.uncast(e);
                if !all2.contains(&u) {
                    all2.push(u);
                }
            }
            for e in all2 {
                let below = ev.cx.term(Term::Prim(Op::Lt, vec![ps[0], e]), b.clone());
                ev.cx.learn(below, true, false);
            }
        }
    }

    /// Keeps a walk of a range whose end arrives while the program runs (`RangeWalk`), by the
    /// term of the list it makes.
    fn keep_range_walk(&mut self, t: TermId, f: &ast::For, env: &Env, coll: TermId) {
        if f.clauses.len() != 1 {
            return;
        }
        if let Term::Prim(Op::List(ListOp::Range), r) = &self.cx.terms[coll as usize] {
            let (from, to) = (r[0], r[1]);
            self.range_walks.insert(t, RangeWalk { f: AstRef(f as *const _), env: env.clone(), from, to });
        }
    }

    /// `xs[i]` of a walk of a range whose end arrives while the program runs, at a position
    /// known to be one of the walk's (`from + i < to`): the member worked out by itself, the
    /// walk's body for `k` = `from + i` (as a member of a list is worked out where it is
    /// read). `None` when `xs` is no such walk or the position is not known to be there.
    pub fn range_member(&mut self, t: TermId, i: &V, _span: Span) -> R<Option<V>> {
        use crate::facts::V3;
        let Some(w) = self.range_walks.get(&t).cloned() else { return Ok(None) };
        let V::Val(Value::Num(i)) = i else { return Ok(None) };
        if !crate::value::is_whole(i) || num_traits::Signed::is_negative(&**i) {
            return Ok(None);
        }
        let k = match &self.cx.terms[w.from as usize] {
            Term::Const(Value::Num(a)) => &**a + &**i,
            _ => return Ok(None),
        };
        let kt = self.cx.const_term(Value::Num(std::rc::Rc::new(k.clone())));
        let to = self.uncast(w.to);
        let b = self.cx.d_bool.clone();
        let there = self.cx.term(Term::Prim(Op::Lt, vec![kt, to]), b);
        if self.prove_in_arm(there) != V3::Yes {
            return Ok(None);
        }
        self.range_member_at(&w, k)
    }

    /// The body of a kept walk of a range (`RangeWalk`) for the number `k`.
    fn range_member_at(&mut self, w: &RangeWalk, k: num_rational::BigRational) -> R<Option<V>> {
        let f = w.f.get();
        let pattern = self.clause_pattern(&f.clauses[0]);
        let mut binds = Vec::new();
        if self.walk(&V::Val(Value::Num(std::rc::Rc::new(k))), pattern, &w.env, &mut binds, true)? != Fit::Yes {
            return Ok(None);
        }
        let names: Locals = binds.into_iter().collect();
        let env2 = push(&w.env, Frame::Local(names));
        self.eval(&f.body, &env2).map(Some)
    }

    /// A sum of numbers with each number seen at a narrower set (`Cast`) replaced by the number
    /// itself: the same number, which the prover sees as the same.
    fn uncast(&mut self, t: TermId) -> TermId {
        match self.cx.terms[t as usize].clone() {
            Term::Cast(u) => self.uncast(u),
            Term::Prim(op @ (Op::Add | Op::Sub | Op::Neg), a) => {
                let k: Vec<TermId> = a.iter().map(|x| self.uncast(*x)).collect();
                if k == a {
                    return t;
                }
                let d = self.cx.term_desc[t as usize].clone();
                self.cx.term(Term::Prim(op, k), d)
            }
            _ => t,
        }
    }

    /// What a kept walk (`DeferredMap`) makes of a member not known: its body, for a member
    /// that is a parameter of no template (the set the list's members are in).
    fn deferred_member(&mut self, f: &ast::For, env: &Env, coll: TermId, member: &V, span: Span) -> R<V> {
        let ed = self.to_desc(member);
        let mut out = V::Any;
        // worked out inside a template that is dropped: only the value's shape is kept
        let mark = self.cx.templates.len();
        let _ = self.build_template(
            "member",
            vec![ed],
            Some(crate::types::any()),
            |ev, _tpl, ps| {
                let (_, names) = ev.for_member_test(f, env, ps[0], member, span)?;
                let env2 = push(env, Frame::Local(names));
                out = ev.eval(&f.body, &env2)?;
                Ok(V::Val(Value::int(0)))
            },
            span,
        );
        self.cx.templates.truncate(mark);
        let _ = coll;
        Ok(out)
    }

    /// `[g for q in ys]` where `ys` is a kept walk `[e for p in xs]`: one walk of `xs`, each
    /// member `g` with `q` taking apart that member's `e`. Where `q` may leave a member out
    /// (`h: { passes: true }`), the members of `xs` whose `e` fits are kept first (a `Filter`,
    /// as for any walk as the program runs), then each kept one is written.
    fn for_deferred(&mut self, f: &ast::For, env: &Env, d: DeferredMap, span: Span) -> R<V> {
        if f.clauses.len() != 1 {
            return unsupported(span, "a `for` with two `in` parts over a walk whose members are structs");
        }
        let pattern = self.clause_pattern(&f.clauses[0]);
        let inner = d.f.get();
        let ed = self.to_desc(&d.member);
        // what the kept walk makes of the member `x` of `xs`, and whether `q` fits it, with
        // the names `q` makes
        let make = |ev: &mut Self, x: TermId| -> R<V> {
            ev.learn_range_member(d.coll, x);
            let (fit, names) = ev.for_member_test(inner, &d.env, x, &d.member, span)?;
            if let Some(t) = ev.fit_term(fit) {
                ev.cx.learn(t, true, false);
            }
            ev.eval(&inner.body, &push(&d.env, Frame::Local(names)))
        };
        let take = |ev: &mut Self, made: &V| -> R<(Fit, Locals)> {
            let mut binds = Vec::new();
            let fit = ev.walk(made, pattern, env, &mut binds, true)?;
            let mut names: Locals = Locals::default();
            for (n, v) in binds {
                let v = match names.remove(&n) {
                    Some(old) => ev.meet(old, v, span)?,
                    None => v,
                };
                names.insert(n, v);
            }
            Ok((fit, names))
        };
        // which members are kept: worked out once for a member not known
        let mut keep_fit = Fit::Yes;
        let (ftpl, _) = self.build_template(
            "keep",
            vec![ed.clone()],
            Some(self.cx.d_bool.clone()),
            |ev, _tpl, ps| {
                let made = make(ev, ps[0])?;
                let (fit, _) = take(ev, &made)?;
                keep_fit = fit;
                Ok(match ev.fit_term(fit) {
                    Some(t) => ev.bool_res(t),
                    None => return unsupported(span, "this test of a member as the program runs"),
                })
            },
            span,
        )?;
        let coll = match keep_fit {
            Fit::No => return Ok(super::lists::empty_list()),
            Fit::Yes => d.coll,
            _ => {
                let mut args = vec![d.coll];
                args.extend(self.cx.templates[ftpl].captured.clone());
                let desc = Rc::new(Desc::VecT(vec![], Some(ed.clone())));
                self.cx.term(Term::Each(EachKind::Filter, ftpl, args), desc)
            }
        };
        let made = made_name(&f.body).unwrap_or("each");
        let (mtpl, body) = self.build_template(
            made,
            vec![ed],
            None,
            |ev, _tpl, ps| {
                // the member is known to be kept here, so the pattern fits it wholly: its
                // names are taken apart knowing that (not narrowed by a test that holds)
                let made = make(ev, ps[0])?;
                let (fit, _) = take(ev, &made)?;
                if let Some(t) = ev.fit_term(fit) {
                    ev.cx.learn(t, true, false);
                }
                let (_, names) = take(ev, &made)?;
                ev.eval(&f.body, &push(env, Frame::Local(names)))
            },
            span,
        )?;
        let rd = self.cx.templates[mtpl].result.clone();
        let mut args = vec![coll];
        args.extend(self.cx.templates[mtpl].captured.clone());
        let desc = Rc::new(Desc::VecT(vec![], Some(rd)));
        let t = self.cx.term(Term::Each(EachKind::Map, mtpl, args), desc);
        let m = self.walk_member_set(body);
        self.res_list(t, m)
    }

    /// For a member not known (the term `x`): whether it is kept (the pattern fits), and the
    /// names the pattern makes.
    fn for_member_test(
        &mut self,
        f: &ast::For,
        env: &Env,
        x: TermId,
        member: &V,
        span: Span,
    ) -> R<(Fit, Locals)> {
        let pattern = self.clause_pattern(&f.clauses[0]);
        let xv = self.view(x, member.clone())?;
        let mut binds = Vec::new();
        let fit = self.walk(&xv, pattern, env, &mut binds, true)?;
        let mut names: Locals = Locals::default();
        for (n, v) in binds {
            let v = match names.remove(&n) {
                Some(old) => self.meet(old, v, span)?,
                None => v,
            };
            names.insert(n, v);
        }
        Ok((fit, names))
    }

    // ------------------------------------------------------------------ fields at run time

    /// A field of a list given later: its `len`, what it holds; any other field `List`
    /// writes (`lists.graph`), worked out over the list as the set it is in
    /// (`list_field_set`). `None` for a field `List` does not write.
    pub fn res_list_field(&mut self, t: TermId, s: &V, name: &str, span: Span) -> R<Option<V>> {
        let Some(member) = self.res_member_set(s) else {
            // a list made of parts (`[Int32, Str; _]`): its `len` is a whole number
            let seq = |v: &V| matches!(v, V::Seq(_));
            if let Some(l) = super::listsets::layout_of(s) {
                return Ok(Some(self.layout_field(t, &l, name, span)?));
            }
            if let (Some(ps), "len") = (super::listsets::parts_of(s), name) {
                return Ok(Some(self.parts_len(t, &ps, span)?));
            }
            if seq(s) || matches!(s, V::Inter(ps) if ps.iter().any(seq)) {
                if name == "len" {
                    let t1 = self.cx.len_term(t);
                    let d = self.cx.term_desc[t1 as usize].clone();
                    return Ok(Some(V::Res(t1, Rc::new(V::Ty(d)))));
                }
                return super::eval::unsupported(
                    span,
                    &format!("reading `{name}` of a list made of parts (`[A, B; _]`, `[a, ..xs, b]`) that arrives while the program runs"),
                );
            }
            return Ok(None);
        };
        // what it holds: its `len`, and its entries (`xs[i]`, read by the index)
        if name == "len" {
            return Ok(Some(self.res_len(t, s, span)?));
        }
        // every other field is the library's `List`'s (`lists.graph`), worked out over the
        // list as the set it is in
        let list = V::Res(t, Rc::new(s.clone()));
        let Some(view) = self.list_written_view(&list, span)? else {
            return Ok(None);
        };
        if !view.has(name) {
            return Ok(None);
        }
        // a member with rules (`take[n]`, `count[x]`): what the view gives, its rules read
        // at their keys as any rule is
        if !plain_field(&view, name) {
            return self.field(&view, name, span).map(Some);
        }
        // (worked out once for a list and a set, and what the arms around know, where nothing
        // else around it says more of the list: no field or rule being found, no template
        // being made)
        let alone = self.cx.mark() == 0
            && self.list_field_frames.is_empty()
            && self.rule_frames.is_empty()
            && self.cx.building.is_empty()
            && self.declare == 0;
        if !alone {
            return self.res_list_field_worked(t, s, &member, name, view, span);
        }
        let said = self.set_text(s, 0);
        let key = (t, name.to_string(), self.arm_lengths.clone());
        if let Some((was, at, r)) = self.list_field_memo.get(&key) {
            if *was == said {
                // (an error said where it was read first is said where it is read now)
                let at = *at;
                return r.clone().map_err(|mut e| {
                    if e.at.start() == at.start() && e.at.end() == at.end() {
                        e.at = span;
                    }
                    e
                });
            }
        }
        let r = self.res_list_field_worked(t, s, &member, name, view, span);
        // (kept while it is small: a run that reads many lists starts it again)
        if self.list_field_memo.len() > 1 << 16 {
            self.list_field_memo.clear();
        }
        self.list_field_memo.insert(key, (said, span, r.clone()));
        r
    }

    /// `res_list_field` of a field `List` writes, worked out.
    fn res_list_field_worked(&mut self, t: TermId, s: &V, member: &V, name: &str, _view: Rc<StructV>, span: Span) -> R<Option<V>> {
        let member = member.clone();
        let md = self.to_desc(&member);
        // read again while it is worked out (`first + rest.sum`), of a list whose members are
        // in the same set: what has been found so far, or the template's own answer
        if let Some(i) = self.list_field_frames.iter().rposition(|f| f.name == name && f.member == md) {
            if !self.term_is_tail_of(t, self.list_field_frames[i].list) {
                self.list_field_frames[i].shorter = false;
            }
            self.list_field_frames[i].read_again = true;
            return match self.list_field_frames[i].stand_in.clone() {
                StandIn::SoFar(so_far) => self.built_so_far(so_far).map(Some),
                StandIn::Answer(tpl, set) => {
                    // (a tail that may be shorter than the template's list is taken to be is
                    // no list the template is about)
                    if let Some(least) = self.list_field_frames[i].least.clone() {
                        // (`least <= len`, with what the arms around know: `rest` in `min`'s
                        // last arm, where `len` is neither 0 nor 1)
                        let lt = self.cx.len_term(t);
                        let c = self.cx.const_term(Value::Num(Rc::new(least)));
                        let b = self.cx.d_bool.clone();
                        let goal = self.cx.term(Term::Prim(Op::Le, vec![c, lt]), b);
                        if !matches!(self.prove_in_arm(goal), crate::facts::V3::Yes) {
                            self.list_field_frames[i].fits = false;
                        }
                    }
                    let mut args = vec![t];
                    if !self.cx.building.contains(&tpl) {
                        args.extend(self.cx.templates[tpl].captured.clone());
                    }
                    let d = self.to_desc(&set);
                    let c = self.cx.term(Term::Call(tpl, args), d);
                    self.view(c, set).map(Some)
                }
            };
        }
        // (TODO, "Lists given later": four fields whose written work no store step is read
        // from yet, the template of `sorted` not being made and the others not read as a walk
        // of the list: their set is the written definition's, their step the store's)
        let named = match name {
            "sorted" => Some(ListOp::Sort),
            "reversed" => Some(ListOp::Reversed),
            "enumerated" => Some(ListOp::Enumerated),
            "pairs" => Some(ListOp::Pairs),
            _ => None,
        };
        // (the set and the store's step of a field of a list of a set, where nothing around
        // says more of it: found once for the set, whichever list of it is read)
        let op_key = (self.arm_lengths.is_empty() && self.cx.mark() == 0)
            .then(|| (name.to_string(), format!("{md}"), self.set_text(s, 0)));
        if let Some(k) = &op_key {
            if let Some((set, op)) = self.list_op_sets.get(k).cloned() {
                let d = self.to_desc(&set);
                let t1 = self.cx.term(Term::Prim(Op::List(op), vec![t]), d);
                return self.view(t1, set).map(Some);
            }
        }
        let (set, once) = self.list_field_set(t, s, &member, name, span)?;
        let set = self.absorbed(set)?;
        // a list known only by its set, `[M; _]`, that is empty sums to `M`'s `zero`
        // (OPEN_QUESTIONS 130 (a), the book's "What a value already has"): `List`'s `0` for a
        // `len` of 0 is the empty list's written alone, which knows no members
        let set = if name == "sum" { self.sum_from_members_zero(set, &member, span)? } else { set };
        // what it may be: a field that has no value for some of the lists the set holds
        // (`min` of a list that may be empty) is refused where it is read
        if set.is_never() {
            return err("E-NO-FIELD", span, format!("`{name}` has no value for any list this list may be"));
        }
        if let Some(op) = named {
            if let Some(k) = op_key {
                self.list_op_sets.insert(k, (set.clone(), op));
            }
            let d = self.to_desc(&set);
            let t1 = self.cx.term(Term::Prim(Op::List(op), vec![t]), d);
            return self.view(t1, set).map(Some);
        }
        // a field that does not read itself (`first`, `rest`, `counts`): what its statements
        // gave, worked out here
        if let Some(v) = once {
            return Ok(Some(v));
        }
        // any other field: a template of the written definition over a list of these members,
        // asked again at the list's tails
        let v = self.list_field_template(t, s, &member, name, set.clone(), span)?;
        // whose work may be a step the list's store has as the program runs, which the Rust
        // made writes as a Rust programmer would (`steps.rs`; `graph`'s `list_fields_rust`
        // checks that the two agree). (A list of structs is not unique by Rust's `==`, which
        // is not known to be their `eq`.)
        let step = match &v {
            V::Res(c, _) => match self.cx.terms[*c as usize] {
                Term::Call(tpl, _) => self.store_step(tpl).filter(|op| *op != ListOp::IsUnique || plain_desc_of_members(&md)),
                _ => None,
            },
            _ => None,
        };
        // (TODO, "Lists given later": `is_unique` of a list of lists, whose written work the
        // evaluator gets wrong, `[m for m: == first in rest]` of pairs given later taken to keep
        // nothing, takes the store's step by name, as before)
        let step = step.or_else(|| (name == "is_unique" && plain_desc_of_members(&md)).then_some(ListOp::IsUnique));
        let Some(op) = step else { return Ok(Some(v)) };
        if let Some(k) = op_key {
            self.list_op_sets.insert(k, (set.clone(), op));
        }
        let d = self.to_desc(&set);
        let t1 = self.cx.term(Term::Prim(Op::List(op), vec![t]), d);
        self.view(t1, set).map(Some)
    }

    /// The set of `sum` of a list known only by its set, whose members are in `member`: the
    /// `0` of the empty list is their `zero` (`-(0f64)` for `F64`s; OPEN_QUESTIONS 130 (a)).
    fn sum_from_members_zero(&mut self, set: V, member: &V, span: Span) -> R<V> {
        let zero = self.members_zero(member, span)?;
        let exact_zero = |v: &V| matches!(v, V::Val(Value::Num(n)) if num_traits::Zero::is_zero(&**n));
        if exact_zero(&zero) {
            return Ok(set);
        }
        let alts: Vec<V> = match &set {
            V::Union(xs) => xs.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        if !alts.iter().any(exact_zero) {
            return Ok(set);
        }
        let mut kept: Vec<V> = alts.into_iter().filter(|a| !exact_zero(a)).collect();
        kept.push(zero);
        self.absorbed(V::union(kept))
    }

    /// The set a value is in, as a set: a choice made as the program runs is either of its
    /// sides (`0` or the product of `x * (p[k] or 0)`), a value given later its set.
    pub(crate) fn plain_set(&mut self, v: V) -> V {
        match v {
            // (a list with a member or a rest that has no value has none)
            V::List(l) if l.items.iter().any(|x| x.is_never()) || l.tail.as_ref().is_some_and(|t| t.is_never()) => V::Never,
            V::Res(_, s) => self.plain_set((*s).clone()),
            V::Choice(_, a, b) => {
                let (a, b) = (self.plain_set((*a).clone()), self.plain_set((*b).clone()));
                V::union(vec![a, b])
            }
            V::Guarded(_, x) => self.plain_set((*x).clone()),
            V::Union(xs) => {
                let xs: Vec<V> = xs.iter().map(|x| self.plain_set(x.clone())).collect();
                V::union(xs)
            }
            other => self.top_ref(other),
        }
    }

    /// A union of exact numbers (`0 | Int: >= 2: <= 9`) as the range from its least to its
    /// greatest, whole where each part is. Any other set as it is.
    fn numbers_hull(&mut self, set: V) -> V {
        if !matches!(set, V::Union(_)) {
            return set;
        }
        let d = self.to_desc(&set);
        if !matches!(&*d, Desc::Union(_)) {
            return set;
        }
        match hull(&d) {
            Some((lo, hi)) => V::Ty(range(lo, hi, is_whole_set(&d))),
            None => set,
        }
    }

    /// A union of lists of different lengths (`[] | [Int32] | [Int32, Int32]`) as one set of
    /// lists: every list of their members, as long as the shortest to the longest of them, at
    /// most `most` long (unbounded where one of them is). Any other set as it is.
    pub(crate) fn widened_lists(&mut self, set: V, most: Option<&crate::value::Rat>, parts: &[V]) -> R<V> {
        let V::Union(alts) = &set else { return Ok(set) };
        let mut members = Vec::new();
        let (mut lo, mut hi): (Option<crate::value::Rat>, Option<crate::value::Rat>) = (None, Some(rat(0)));
        for a in alts.iter() {
            let (n_lo, n_hi) = match a {
                V::List(l) if l.tail.is_none() => {
                    members.extend(l.items.iter().cloned());
                    let n = rat(l.items.len() as i64);
                    (n.clone(), Some(n))
                }
                V::List(l) => {
                    members.extend(l.items.iter().cloned());
                    let Some(m) = self.res_member_set(&V::List(l.clone())) else { return Ok(set) };
                    members.push(m);
                    (rat(l.items.len() as i64), None)
                }
                other => {
                    let inner = match other {
                        V::Res(_, x) => (**x).clone(),
                        x => x.clone(),
                    };
                    let Some(m) = self.res_member_set(&inner) else { return Ok(set) };
                    members.push(m);
                    (rat(0), None)
                }
            };
            lo = Some(match lo {
                None => n_lo,
                Some(l) => l.min(n_lo),
            });
            hi = match (hi, n_hi) {
                (Some(a), Some(b)) => Some(a.max(b)),
                _ => None,
            };
        }
        let members: Vec<V> = members.into_iter().map(|m| self.plain_set(m)).collect();
        let every = self.lists_of(V::union(members))?;
        let hi = match (hi, most) {
            (Some(h), Some(m)) => Some(h.min(m.clone())),
            (None, Some(m)) => Some(m.clone()),
            (h, None) => h,
        };
        let lo = lo.unwrap_or_else(|| rat(0));
        if lo == rat(0) && hi.is_none() {
            return Ok(every);
        }
        // (as long as the list may be: what its set says of that, as it says it)
        if lo == rat(0) && hi.as_ref() == most && !parts.is_empty() {
            let mut all = vec![every];
            all.extend(parts.iter().cloned());
            return Ok(V::Inter(Rc::new(all)));
        }
        let n = V::Ty(range(Some(lo), hi, true));
        let len = self.len_set(n);
        Ok(V::Inter(Rc::new(vec![every, len])))
    }

    /// A union without the alternatives another of them holds (`[] | [[Int32, Int32]; _]` is
    /// `[[Int32, Int32]; _]`): the same set, kept as a store keeps it.
    fn absorbed(&mut self, set: V) -> R<V> {
        let V::Union(alts) = &set else { return Ok(set) };
        if alts.len() > 8 {
            return Ok(set);
        }
        let alts: Vec<V> = alts.iter().cloned().collect();
        let mut keep: Vec<V> = Vec::new();
        for (i, a) in alts.iter().enumerate() {
            let mut held = false;
            for (j, b) in alts.iter().enumerate() {
                // (of two that hold each other, the first is kept)
                if i != j && self.includes(a, b)? && (j < i || !self.includes(b, a)?) {
                    held = true;
                    break;
                }
            }
            if !held {
                keep.push(a.clone());
            }
        }
        Ok(V::union(keep))
    }

    /// Whether the list `t` is a part of the list `whole` after one member or more (`rest`,
    /// `xs[k..]` with `k` from 1), so shorter than it.
    pub(crate) fn term_is_tail_of(&self, t: TermId, whole: TermId) -> bool {
        match (self.list_at_offset(t), self.list_at_offset(whole)) {
            ((r1, a), (r2, b)) => r1 == r2 && a > b,
        }
    }

    /// The list `t` is a part of, read to its end from a position: the list it is a part of
    /// at the end of a chain of `rest`s and parts to the end (`xs.rest[1..]` is `xs` from 2),
    /// and the position. (A part from 1 that may be past the end, `select(1 <= len, 1, len)`,
    /// counts as from 1: it is shorter or empty either way.)
    fn list_at_offset(&self, t: TermId) -> (TermId, i64) {
        let strip = |mut x: TermId| {
            while let Term::Cast(y) = self.cx.terms[x as usize] {
                x = y;
            }
            x
        };
        let (mut cur, mut off) = (strip(t), 0i64);
        loop {
            match &self.cx.terms[cur as usize] {
                Term::Field(y, Value::Kw(f)) if &**f == "rest" => {
                    cur = strip(*y);
                    off += 1;
                }
                Term::Prim(Op::List(ListOp::Slice), a) if a.len() == 3 => {
                    let from = strip(a[1]);
                    let k = match &self.cx.terms[from as usize] {
                        Term::Const(Value::Num(c)) => num_traits::ToPrimitive::to_i64(&c.to_integer()),
                        Term::Select(_, x, _) => match &self.cx.terms[strip(*x) as usize] {
                            Term::Const(Value::Num(c)) => num_traits::ToPrimitive::to_i64(&c.to_integer()),
                            _ => None,
                        },
                        _ => None,
                    };
                    let Some(k) = k.filter(|k| *k >= 0) else { return (cur, off) };
                    cur = strip(a[0]);
                    off += k;
                }
                _ => return (cur, off),
            }
        }
    }

    /// The set the field `name` of `List` is in, for the list `t` whose set is `s`: its
    /// statements worked out over the list as the set it is in. Where the field reads itself
    /// at the list's tails (`first + rest.sum`), the read stands for the field of every tail:
    /// found first over every list of the members as long as the list may be, the read
    /// standing for what has been found so far, from nothing, until nothing new is found (as
    /// a name that mentions itself, section 8). Read again only at tails, each one member
    /// shorter, the field of a list of at most `n` members is found in `n` rounds; a bound
    /// that moves by the same step each round moves so until then; lists of more and more
    /// members are every list of them.
    ///
    /// With the set, the value its statements give when the field does not read itself.
    /// (The template of a field that reads itself is made after, standing for this set at the
    /// tails: made standing for any value, `first + rest.sum` has no `+`.)
    fn list_field_set(&mut self, t: TermId, s: &V, member: &V, name: &str, span: Span) -> R<(V, Option<V>)> {
        const ROUNDS: usize = 12;
        // (the round after which a bound that still moves, by no one step, is let go)
        const WIDEN: usize = 5;
        let md = self.to_desc(member);
        // the most members the list may have (its store's `len`, and what its set says)
        let len = self.res_len(t, s, span)?;
        let len_set = match &len {
            V::Res(_, x) => (**x).clone(),
            other => other.clone(),
        };
        let most = match &*self.to_desc(&len_set) {
            Desc::Range { hi: Some(h), .. } => Some(h.clone()),
            Desc::Single(Value::Num(x)) => Some((**x).clone()),
            _ => None,
        };
        // (what the list's set says of its length, which lists made from it may keep; a
        // `Vec`'s own bound holds of every list and is not said again)
        let parts = self.len_parts(s);
        let said_most = if parts.is_empty() { None } else { most.clone() };
        let list = V::Res(t, Rc::new(s.clone()));
        // every tail of the list: every list of its members, as long as it may be
        let every = self.lists_of(member.clone())?;
        let tails = match &said_most {
            Some(n) => {
                let len = self.len_set(V::Ty(range(Some(rat(0)), Some(n.clone()), true)));
                V::Inter(Rc::new(vec![every, len]))
            }
            None => every,
        };
        let tails_text = self.set_text(&tails, 0);
        // (whether the field of a list of this set reads itself, and only at tails, found once;
        // and what the field of every tail is, which depends on the field and the tails' set
        // alone: found once for them, whichever list they are the tails of)
        let reads_key = (name.to_string(), format!("{md}"), self.set_text(s, 0));
        let mut found_before = None;
        if let Some(sh) = self.list_reads_itself.get(&reads_key).copied() {
            let k = (name.to_string(), format!("{md}"), tails_text.clone(), sh);
            if let Some(found) = self.list_tails_found.get(&k).cloned() {
                found_before = Some((sh, found));
            }
        }
        let again_shorter = match &found_before {
            Some((sh, _)) => *sh,
            None => {
                // the field over the list itself, once: what it gives, if it does not read
                // itself
                let reached = self.reached_never.take();
                let first = self.list_field_round(t, &list, &md, name, V::Never, span);
                let never = std::mem::replace(&mut self.reached_never, reached);
                let (v, again) = first?;
                if let Some(at) = never {
                    return Err(self.no_value_for_some(name, at, span));
                }
                if !again.read_again {
                    let set = self.top_ref(v.clone());
                    return Ok((set, Some(v)));
                }
                self.list_reads_itself.insert(reads_key, again.shorter);
                again.shorter
            }
        };
        let tails_key = (name.to_string(), format!("{md}"), tails_text, again_shorter);
        let tail_list = V::Res(t, Rc::new(tails));
        let mut so_far = V::Never;
        let mut moves: Vec<Option<(Option<crate::value::Rat>, Option<crate::value::Rat>)>> = Vec::new();
        let mut shorter = again_shorter;
        let mut settled = false;
        if let Some((_, found)) = found_before {
            so_far = found;
            settled = true;
        } else if let Some(found) = self.list_tails_found.get(&tails_key).cloned() {
            so_far = found;
            settled = true;
        }
        for round in 0..ROUNDS {
            if settled {
                break;
            }
            // (round `k` has found the field of every list of at most `k + 1` members: the
            // tails of a list of at most `n` have at most `n - 1`)
            if shorter && round > 0 && most.as_ref().is_some_and(|n| rat(round as i64 + 1) >= *n) {
                settled = true;
                break;
            }
            let (v, frame) = self.list_field_round(t, &tail_list, &md, name, so_far.clone(), span)?;
            shorter = shorter && frame.shorter;
            let got = self.plain_set(v);
            if self.includes(&got, &so_far)? {
                settled = true;
                break;
            }
            let mut next = V::union(vec![so_far.clone(), got]);
            // (the same set as found so far, written the same: nothing new, where `includes`
            // cannot tell, as of a list whose rest is a set of structs)
            if round >= 1 && self.set_text(&next, 0) == self.set_text(&so_far, 0) {
                settled = true;
                break;
            }
            // numbers apart (`0 | Int: >= 2: <= 9`): the whole numbers between, which the
            // read standing for them adds to as one range
            next = self.numbers_hull(next);
            // lists of more and more members (`sorted`: `[] | [x] | [x, y] | …`): every list of
            // those members, as long as they may be (each round one more member)
            if round >= 1 {
                next = self.widened_lists(next, said_most.as_ref(), &parts)?;
                // (nothing new once taken as every list of those members)
                if self.includes(&next, &so_far)? {
                    so_far = next;
                    settled = true;
                    break;
                }
            }
            // a bound that moved by the same step twice: it moves so for every list up to
            // the longest (each round one member more)
            let before = hull(&self.to_desc(&so_far));
            let after = hull(&self.to_desc(&next));
            let step = match (&before, &after) {
                (Some((l0, h0)), Some((l1, h1))) => Some((
                    match (l0, l1) { (Some(a), Some(b)) => Some(b - a), _ => None },
                    match (h0, h1) { (Some(a), Some(b)) => Some(b - a), _ => None },
                )),
                _ => None,
            };
            moves.push(step.clone());
            so_far = next;
            // a bound that still moves after a few rounds, by no one step (`product`, `hi^n`):
            // it moves without end over lists as long as they may be, so the numbers past it
            // are taken in (each round after that one member more finds nothing new)
            if round >= WIDEN && shorter {
                if let (Some((l0, h0)), Some((l1, h1))) = (&before, &after) {
                    let moved = |a: &Option<crate::value::Rat>, b: &Option<crate::value::Rat>| a != b;
                    let fixed = matches!(&step, Some((dl, dh)) if moves.len() >= 2 && moves[moves.len() - 2].as_ref() == Some(&(dl.clone(), dh.clone())));
                    if !fixed && (moved(l0, l1) || moved(h0, h1)) {
                        let lo = if moved(l0, l1) { None } else { l1.clone() };
                        let hi = if moved(h0, h1) { None } else { h1.clone() };
                        let whole = is_whole_set(&self.to_desc(&so_far));
                        so_far = V::Ty(range(lo, hi, whole));
                        continue;
                    }
                }
            }
            let k = moves.len();
            if let (true, Some(n), Some((dl, dh)), Some(Some(prev))) = (shorter, &most, &step, k.checked_sub(2).and_then(|i| moves.get(i))) {
                if (dl.is_some() || dh.is_some()) && (dl, dh) == (&prev.0, &prev.1) {
                    let Some((Some(lo), Some(hi))) = after.clone() else { continue };
                    // the rounds left: one member more each, up to `n - 1`, the longest tail
                    let left = n - rat(round as i64 + 2);
                    if left <= rat(0) {
                        continue;
                    }
                    let lo = match dl { Some(d) => lo + d * &left, None => lo };
                    let hi = match dh { Some(d) => hi + d * &left, None => hi };
                    let whole = is_whole_set(&self.to_desc(&so_far));
                    so_far = V::Ty(range(Some(lo), Some(hi), whole));
                    settled = true;
                    break;
                }
            }
        }
        if !settled {
            return unsupported(
                span,
                &format!("`{name}` of a list given later: the set it is in, found from the list's tails, does not settle"),
            );
        }
        self.list_tails_found.insert(tails_key, so_far.clone());
        let tails_set = self.widened_lists(so_far, said_most.as_ref(), &parts)?;
        // the field of the list itself, its tails' standing for what was found of them; an
        // arm that gives `never` taken (`0 => never` of `min`, two members `Unordered` in
        // `sorted`) leaves it no value for some of the lists it may be
        let reached = self.reached_never.take();
        let (v, _) = self.list_field_round(t, &list, &md, name, tails_set, span)?;
        let never = std::mem::replace(&mut self.reached_never, reached);
        if let Some(at) = never {
            return Err(self.no_value_for_some(name, at, span));
        }
        let set = self.plain_set(v);
        let set = self.widened_lists(set, said_most.as_ref(), &parts)?;
        Ok((set, None))
    }

    /// The field `name` reached an arm that gives `never` (at `at`) for some of the lists
    /// the list may be: it has no value for them.
    fn no_value_for_some(&self, name: &str, at: Span, span: Span) -> super::Error {
        let line = super::eval::line_of(at);
        super::Error::new(
            "E-NO-FIELD",
            span,
            format!("`{name}` has no value for some of the lists this list may be"),
        )
        .with_because(format!("`List`'s `{name}` reaches an arm that gives `never` (line {line} of the library) for some of them"))
        .with_help(format!("narrow the list with a `match` first, to the lists `{name}` has a value for"))
    }

    /// One round of `list_field_set`: the field over `list` (the list `t` seen in some set of
    /// lists), its reads of itself standing for `so_far`; and how it was read again.
    fn list_field_round(&mut self, t: TermId, list: &V, md: &Rc<Desc>, name: &str, so_far: V, span: Span) -> R<(V, ListFieldFrame)> {
        let Some(view) = self.list_written_view(list, span)? else {
            return unsupported(span, "this field of a list as the program runs");
        };
        self.list_field_frames.push(ListFieldFrame {
            name: name.to_string(),
            member: md.clone(),
            list: t,
            stand_in: StandIn::SoFar(so_far),
            shorter: true,
            read_again: false,
            least: None,
            fits: true,
        });
        // (worked out as the field of this list alone: a field of `List` being worked out for
        // another list around it, `sum` of a list written out whose rest is given later, is
        // not this one asked again, and a `match` here is decided by this list)
        let active = std::mem::take(&mut self.active);
        let declare = std::mem::take(&mut self.declare);
        let r = self.forgetting_after(|ev| ev.field(&view, name, span));
        self.active = active;
        self.declare = declare;
        let frame = self.list_field_frames.pop().expect("pushed above");
        Ok((r?, frame))
    }

    /// A template of the field `name` of `List` over a list whose members are in `member`,
    /// read again at the list's tails (`Term::Call`), and its answer for the list `t`.
    fn list_field_template(&mut self, t: TermId, s: &V, member: &V, name: &str, set: V, span: Span) -> R<V> {
        let md = self.to_desc(member);
        // (one template for a field, a set of members and an answer's set, whichever list of
        // them it is read of: made once, or found not to be made once)
        // (and the least `len` the list is said to have: `list_field_template_made`)
        let len = self.res_len(t, s, span)?;
        let len = self.plain_set(len);
        let least = match &*self.to_desc(&len) {
            Desc::Range { lo: Some(l), .. } if *l > rat(0) => Some(l.clone()),
            _ => None,
        };
        let key = (name.to_string(), format!("{md}"), format!("{} {least:?}", self.set_text(&set, 0)));
        if let Some(made) = self.list_field_tpls.get(&key).cloned() {
            match made {
                Ok(tpl) if tpl < self.cx.templates.len() && self.cx.templates[tpl].body.is_some() => {
                    let rd = self.to_desc(&set);
                    let mut args = vec![t];
                    if !self.cx.building.contains(&tpl) {
                        args.extend(self.cx.templates[tpl].captured.clone());
                    }
                    let c = self.cx.term(Term::Call(tpl, args), rd);
                    return self.view(c, set);
                }
                Err(mut e) => {
                    e.at = span;
                    return Err(e);
                }
                Ok(_) => {}
            }
        }
        let r = self.list_field_template_made(t, member, name, set, least, span);
        let made = match &r {
            Ok(V::Res(c, _)) => match &self.cx.terms[*c as usize] {
                Term::Call(tpl, _) => Some(Ok(*tpl)),
                _ => None,
            },
            Err(e) => Some(Err(e.clone())),
            _ => None,
        };
        if let Some(m) = made {
            self.list_field_tpls.insert(key, m);
        }
        r
    }

    /// The template is about the lists at least `least` long, as long as this one is said to
    /// be (`NonEmpty`'s `min`, whose arm for `[]` gives `never`), where every tail it is read
    /// again at is one; else about every list of the members.
    fn list_field_template_made(&mut self, t: TermId, member: &V, name: &str, set: V, least: Option<crate::value::Rat>, span: Span) -> R<V> {
        if least.is_some() {
            match self.list_field_template_over(t, member, name, set.clone(), least, span) {
                Ok(v) => return Ok(v),
                Err(e) if e.message == NOT_EVERY_TAIL => {}
                Err(e) => return Err(e),
            }
        }
        self.list_field_template_over(t, member, name, set, None, span)
    }

    fn list_field_template_over(&mut self, t: TermId, member: &V, name: &str, set: V, least: Option<crate::value::Rat>, span: Span) -> R<V> {
        let md = self.to_desc(member);
        let ld = self.cx.term_desc[t as usize].clone();
        let rd = self.to_desc(&set);
        let every = self.lists_of(member.clone())?;
        let lists = match &least {
            Some(l) => {
                let len = self.len_set(V::Ty(range(Some(l.clone()), None, true)));
                V::Inter(Rc::new(vec![every, len]))
            }
            None => every,
        };
        let name2 = name.to_string();
        let set2 = set.clone();
        let built = self.build_template(
            name,
            vec![ld],
            Some(rd.clone()),
            move |ev, tpl, ps| {
                let list = V::Res(ps[0], Rc::new(lists));
                let Some(view) = ev.list_written_view(&list, span)? else {
                    return unsupported(span, "this field of a list as the program runs");
                };
                // (what the lists it is about say of their `len`, known as an arm's facts are:
                // `rest` of a list of at least 1 member is cut at 1)
                let arms = ev.arm_lengths.len();
                if let Some(l) = &least {
                    let lt = ev.cx.len_term(ps[0]);
                    let c = ev.cx.const_term(Value::Num(Rc::new(l.clone())));
                    let b = ev.cx.d_bool.clone();
                    let at_least = ev.cx.term(Term::Prim(Op::Le, vec![c, lt]), b);
                    ev.arm_lengths.push((at_least, true));
                }
                ev.list_field_frames.push(ListFieldFrame {
                    name: name2.clone(),
                    member: md,
                    list: ps[0],
                    stand_in: StandIn::Answer(tpl, set2),
                    shorter: true,
                    read_again: false,
                    least,
                    fits: true,
                });
                let r = ev.field(&view, &name2, span);
                let frame = ev.list_field_frames.pop().expect("pushed above");
                ev.arm_lengths.truncate(arms);
                if !frame.fits {
                    return Err(super::Error::new("E-UNSUPPORTED", span, NOT_EVERY_TAIL));
                }
                r
            },
            span,
        );
        if let Err(e) = &built {
            if e.message == NOT_EVERY_TAIL {
                return Err(e.clone());
            }
        }
        // (worked out over any list of the members, the empty one too, as the template is
        // asked at each tail: where that has no run-time form, not built)
        let (tpl, _) = match built {
            Ok(b) => b,
            Err(e) => {
                return unsupported(
                    span,
                    &format!("`{name}` of a list given later, worked out as the program runs over its tails ({})", e.message),
                )
            }
        };
        let mut args = vec![t];
        if !self.cx.building.contains(&tpl) {
            args.extend(self.cx.templates[tpl].captured.clone());
        }
        let c = self.cx.term(Term::Call(tpl, args), rd);
        self.view(c, set)
    }

    /// `sorted` needs members no two of which may be `Unordered` (section 10): a list of
    /// floats, which may hold one that is not a number, is matched first.
    fn check_ordered(&mut self, member: &V, span: Span) -> R<()> {
        if matches!(
            super::ops::set_nk(member),
            super::ops::NK::F64 | super::ops::NK::F32 | super::ops::NK::Unknown
        ) {
            let zero = V::Val(Value::int(0));
            let ordered = V::union(vec![
                V::Cmp(graph_syntax::book::Compare::Le, Rc::new(zero.clone())),
                V::Cmp(graph_syntax::book::Compare::Gt, Rc::new(zero)),
            ]);
            if !self.includes(member, &ordered)? {
                return err(
                    "E-UNORDERED",
                    span,
                    "`sorted` needs members no two of which may be `Unordered`: a float may not be a number, so narrow the members with a `match` first",
                );
            }
        }
        Ok(())
    }

    /// `is_unique` of the list `t` whose members (each in `member`) are not known when
    /// compiling: whether no two are `==`, worked out as the program runs. The written
    /// definition (`lists.graph`, `List`) compares each member with those after it with
    /// `==`; Rust's `==` is that comparison for numbers, texts, Bools, tags and lists of them,
    /// so the Rust made may use a `HashSet` or a sort (`graph-codegen`; tests check that the
    /// two agree). Members that are structs compare by their own `eq`, which Rust's derived
    /// `==` is not known to agree with: not built yet.
    fn unique_as_it_runs(&mut self, t: TermId, member: &V, span: Span) -> R<V> {
        let ed = self.to_desc(member);
        fn plain(d: &Desc) -> bool {
            match d {
                Desc::Rational
                | Desc::F64
                | Desc::F32
                | Desc::Str
                | Desc::Keyword
                | Desc::Tags
                | Desc::Range { .. }
                | Desc::Never => true,
                Desc::Single(v) => !matches!(v, Value::Map(_)),
                Desc::Tag(_, p) => p.as_deref().is_none_or(plain),
                Desc::Union(ds) => ds.iter().all(|d| plain(d)),
                Desc::VecT(ds, rest) => {
                    ds.iter().all(|d| plain(d)) && rest.as_deref().is_none_or(plain)
                }
                Desc::Array(d, _) => plain(d),
                Desc::Any | Desc::Site | Desc::Extern(_) | Desc::MapT(_) => false,
            }
        }
        if !plain(&ed) {
            return unsupported(
                span,
                "`is_unique` of a list of structs that arrives while the program runs (each pair is compared by the members' own `eq`)",
            );
        }
        let b = self.cx.d_bool.clone();
        let t1 = self.cx.term(Term::Prim(Op::List(ListOp::IsUnique), vec![t]), b);
        Ok(self.bool_res(t1))
    }

    /// `is_unique` of a list of known length whose members are not all known when compiling:
    /// the members put in a list as the program runs, and that list asked
    /// (`unique_as_it_runs`). `None` for members that are not single values (a choice), left
    /// to the written `is_unique`.
    pub fn unique_of_members_as_it_runs(&mut self, items: &[V], span: Span) -> R<Option<V>> {
        let mut sets = Vec::new();
        for x in items {
            match x {
                V::Res(_, s) => sets.push((**s).clone()),
                V::Val(_) => sets.push(x.clone()),
                _ => return Ok(None),
            }
        }
        let member = V::union(sets);
        let mut ts = Vec::new();
        for x in items {
            ts.push(self.materialize(x, span)?);
        }
        let v = self.vector_term(ts);
        Ok(Some(self.unique_as_it_runs(v, &member, span)?))
    }

    /// `sorted` of a list of known length whose members' order is not known when compiling:
    /// sorted as the program runs, as long as the list, each position in the members' set.
    /// `None` for members that are not single values (a choice), left to the written `sorted`.
    pub fn sorted_as_it_runs(&mut self, items: &[V], span: Span) -> R<Option<V>> {
        let mut sets = Vec::new();
        for x in items {
            match x {
                V::Res(_, s) => sets.push((**s).clone()),
                V::Val(_) => sets.push(x.clone()),
                _ => return Ok(None),
            }
        }
        let member = V::union(sets);
        self.check_ordered(&member, span)?;
        let mut ts = Vec::new();
        for x in items {
            ts.push(self.materialize(x, span)?);
        }
        let v = self.vector_term(ts);
        let ed = self.to_desc(&member);
        let d = Rc::new(Desc::VecT(vec![], Some(ed.clone())));
        let sorted = self.cx.term(Term::Prim(Op::List(ListOp::Sort), vec![v]), d);
        let mut out = Vec::new();
        for i in 0..items.len() {
            let it = self.cx.const_term(Value::int(i as i64));
            let ti = self.cx.term(Term::Prim(Op::Index, vec![sorted, it]), ed.clone());
            out.push(self.view(ti, member.clone())?);
        }
        Ok(Some(super::lists::list_of(out)))
    }

    /// The parts of a set of lists that say what its `len` is (`{ len: <= 4 }` of
    /// `[Int32; <= 4]`).
    pub(crate) fn len_parts(&mut self, s: &V) -> Vec<V> {
        let parts: Vec<V> = match s {
            V::Inter(ps) => ps.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        parts
            .into_iter()
            .filter(|p| {
                matches!(p, V::Struct(sv) if sv.has("len") && self.field_is_given(sv, "len")
                    && sv.fields().iter().all(|f| f == "len"))
            })
            .collect()
    }

    /// `len` of a list not known when compiling: below 2^63 (a `Vec`), and in what the set
    /// says of `len` (`[Int32; <= 4]`).
    pub(crate) fn res_len(&mut self, t: TermId, s: &V, span: Span) -> R<V> {
        // a part of a list from Rust (`m` of `[a, ..m, b]`): as long as the positions it
        // spans, read without making it
        // (the one term of its length, which the reads of its members share: what an arm
        // learns of it holds at each, `len_term`)
        if matches!(&self.cx.terms[t as usize], Term::Prim(Op::List(ListOp::Slice), _)) {
            let t1 = self.cx.len_term(t);
            let ld = self.cx.term_desc[t1 as usize].clone();
            return Ok(V::Res(t1, Rc::new(V::Ty(ld))));
        }
        // a `Vec` holds fewer than 2^63 members
        let t1 = self.cx.len_term(t);
        let d = self.cx.term_desc[t1 as usize].clone();
        let mut set = V::Ty(d);
        let parts: Vec<V> = match s {
            V::Inter(ps) => ps.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        for p in parts {
            if let V::Struct(sv) = p {
                if sv.has("len") && self.field_is_given(&sv, "len") {
                    let probe = sv.fresh(&self.made);
                    let w = self.statements_for(&sv, &probe, "len")?;
                    let w = self.top_ref(w);
                    set = self.meet(set, w, span)?;
                }
            }
        }
        let sd = self.to_desc(&set);
        let t2 = self.cx.term(Term::Cast(t1), sd);
        Ok(if matches!(set, V::Ty(_)) {
            V::Res(t2, Rc::new(set))
        } else {
            V::Res(t1, Rc::new(set))
        })
    }

    /// `xs[i]` on a list not known when compiling: the member at `i`, counted from the end
    /// when `i` is below 0, or `None` where the list has no member there (section 4, Lists).
    /// Where the position is proven to be there it is read as it is (`Op::Index`); where it
    /// is proven not to be, it is `None`; otherwise it is the step `Op::At`, a value or `None`.
    pub fn res_index(&mut self, t: TermId, s: &V, i: &V, span: Span) -> R<V> {
        let Some(member) = self.res_member_set(s) else {
            return unsupported(span, "a position of this value");
        };
        // (the set a member is in, as a set: a member a walk made by a choice, `x * (p[k] or
        // 0)`, is in either side's set)
        let member = self.plain_set(member);
        let zero = V::Val(Value::int(0));
        // (the term of its `len` the program's reads of `len` are, so that what an arm learned
        // of it, `match xs.len { 0 => …, _ => xs[0] }`, holds here)
        let len = self.res_len(t, s, span)?;
        let Some(lt) = self.term_of(&len) else {
            return unsupported(span, "a position of this list");
        };
        let neg = self.compare(ast::Compare::Lt, i.clone(), zero, span)?;
        // (what the arms around know: `k - 1` of `match n { 0 => …, k => xs[k - 1] }` with
        // `n` from 0 on is from 0 on)
        let neg_known = match (neg.bool_val(), self.term_of(&neg)) {
            (Some(b), _) => Some(b),
            (None, Some(c)) => match self.prove_in_arm(c) {
                crate::facts::V3::Yes => Some(true),
                crate::facts::V3::No => Some(false),
                _ => None,
            },
            _ => None,
        };
        // the position counted from the start, where it is known which way `i` counts
        let j = match neg_known {
            Some(false) => Some(i.clone()),
            Some(true) => Some(self.arith(ast::BinOp::Add, len, i.clone(), span)?),
            None => None,
        };
        if let Some(j) = &j {
            let jt = self.materialize(j, span)?;
            let b = self.cx.d_bool.clone();
            let below = self.cx.term(Term::Prim(Op::Lt, vec![jt, lt]), b.clone());
            let z = self.cx.const_term(Value::int(0));
            let from0 = self.cx.term(Term::Prim(Op::Le, vec![z, jt]), b);
            let ok = self.cx.and_term(from0, below);
            let mut there = self.with_cut_ends(lt, |ev| ev.prove_in_arm(ok));
            // a position from 0 below every `len` the set says the list may have (`first` of
            // `xs: NonEmpty`, whose `len` is `> 0`): the list has a member there
            if there != crate::facts::V3::Yes && there != crate::facts::V3::No {
                if let V::Val(Value::Num(k)) = j {
                    if k.is_integer() && !num_traits::Signed::is_negative(&**k) {
                        let len = self.res_len(t, s, span)?;
                        let above = V::Cmp(ast::Compare::Gt, Rc::new(j.clone()));
                        if self.fits(&len, &above, span)? == Fit::Yes {
                            there = crate::facts::V3::Yes;
                        }
                    }
                }
            }
            match there {
                crate::facts::V3::No => return Ok(self.none_value()),
                crate::facts::V3::Yes => {
                    let d = self.to_desc(&member);
                    let t1 = self.cx.index_term(t, jt, d);
                    return self.view(t1, member);
                }
                _ => {}
            }
        }
        let it = self.materialize(i, span)?;
        let set = V::union(vec![member, self.none_value()]);
        let d = self.to_desc(&set);
        let t1 = self.cx.term(Term::Prim(Op::At, vec![t, it]), d);
        Ok(V::Res(t1, Rc::new(set)))
    }

    /// `f` knowing that each end of a part of a list that `t` reads, cut at the list's end
    /// (`select(x <= len, x, len)`, `part_as_it_runs`), is at most that end: a part from it
    /// is as long as the list less the end, from 0 on (`xs.rest`'s `len - min(1, len)`).
    /// Known here alone, where a position in such a part is asked.
    fn with_cut_ends<T>(&mut self, t: TermId, f: impl FnOnce(&mut Self) -> T) -> T {
        let m = self.cx.mark();
        let mut stack = vec![t];
        let mut seen = 0;
        while let Some(x) = stack.pop() {
            seen += 1;
            if seen > 64 {
                break;
            }
            let term = self.cx.terms[x as usize].clone();
            if let Term::Select(c, a, b) = &term {
                if matches!(&self.cx.terms[*c as usize], Term::Prim(Op::Le, l) if l.len() == 2 && l[0] == *a && l[1] == *b) {
                    let d = self.cx.d_bool.clone();
                    let at_most = self.cx.term(Term::Prim(Op::Le, vec![x, *b]), d);
                    self.cx.learn(at_most, true, false);
                }
            }
            stack.extend(term.children());
        }
        let r = f(self);
        self.cx.reset(m);
        r
    }

    /// The fields of a number or a text not known when compiling that the library provides
    /// (`floor`, `ceil`, `trim`, `upper`, `lower`, `chars`). `None` leaves the field to the
    /// other readers.
    pub fn res_scalar_field(&mut self, t: TermId, s: &V, name: &str, _span: Span) -> R<Option<V>> {
        // a value whose set lies inside `Str` is a text, however the set is written
        // (`Str: r"[a-z]+"`, a union of texts)
        let is_text = matches!(s, V::Ty(d) if matches!(**d, Desc::Str))
            || (!matches!(s, V::Any) && self.includes(s, &V::Ty(Rc::new(Desc::Str)))?);
        if is_text {
            let op = match name {
                "len" => {
                    // a `String` holds fewer than 2^63 characters, and as many as the texts of
                    // its set have (`f"<{s}>"` at least 2)
                    let set = self.text_len_set(s, _span)?;
                    let d = self.to_desc(&set);
                    let t1 = self.cx.term(Term::Prim(Op::TextLen, vec![t]), d);
                    return Ok(Some(V::Res(t1, Rc::new(set))));
                }
                "trim" => TextOp::Trim,
                "upper" => TextOp::Upper,
                "lower" => TextOp::Lower,
                "chars" => {
                    let d = Rc::new(Desc::VecT(vec![], Some(Rc::new(Desc::Str))));
                    let t1 = self
                        .cx
                        .term(Term::Prim(Op::Text(TextOp::Chars), vec![t]), d);
                    return Ok(Some(self.res_list(t1, V::Ty(Rc::new(Desc::Str)))?));
                }
                // the number a text spells, or `NotANumber` (section 10), as the program runs
                "int" | "f64" => {
                    let nan = self.library_tag("NotANumber").expect("a library tag");
                    let num = if name == "f64" {
                        Rc::new(Desc::F64)
                    } else {
                        let iv = crate::facts::sized_iv(64, true);
                        range(iv.lo, iv.hi, true)
                    };
                    let set = V::Union(Rc::new(vec![V::Ty(num.clone()), V::Val(nan)]));
                    let d = self.to_desc(&set);
                    // Rust gives `None` for `NotANumber`
                    let edge = crate::cx::Edge::Option {
                        inner: num.clone(),
                        rust: if name == "f64" { "f64" } else { "i64" },
                    };
                    let i = self.library_rust_fn(
                        if name == "f64" { "::graph_std::text::parse_float" } else { "::graph_std::text::parse_int" },
                        vec![Rc::new(Desc::Str)],
                        d.clone(),
                        Some(edge),
                    );
                    let t1 = self.cx.term(Term::Extern(i, vec![t]), d);
                    return Ok(Some(V::Res(t1, Rc::new(set))));
                }
                _ => return Ok(None),
            };
            let d = Rc::new(Desc::Str);
            let t1 = self.cx.term(Term::Prim(Op::Text(op), vec![t]), d.clone());
            // in the set of what the step gives each text of a few (`"ab" | "cd"`'s `upper`
            // is in `"AB" | "CD"`), or of a regex (`r"[a-z]+"`'s in `r"[A-Z]+"`,
            // `textsets.rs`), else in `Str`
            let set = match text_step_set(op, std::slice::from_ref(s)) {
                Some(x) => x,
                None => self.text_step_regex(op, s, _span)?.unwrap_or(V::Ty(d)),
            };
            return Ok(Some(V::Res(t1, Rc::new(set))));
        }
        if !matches!(name, "floor" | "ceil" | "f64")
            || super::ops::set_nk(s) != super::ops::NK::Exact
        {
            return Ok(None);
        }
        if self.cx.whole(t, true) && name != "f64" {
            return Ok(Some(V::Res(t, Rc::new(s.clone()))));
        }
        // a quotient of a whole number by a whole number known to be above zero
        let Term::Prim(Op::Div, ab) = self.cx.terms[t as usize].clone() else {
            return Ok(None);
        };
        let (a, b) = (ab[0], ab[1]);
        if !self.cx.whole(a, true) || !self.cx.whole(b, true) {
            return Ok(None);
        }
        let ia = self.cx.interval(a, true);
        let ib = self.cx.interval(b, true);
        if name == "f64" {
            // the nearest `F64`: both fit in 53 bits, so one float division is the
            // correctly rounded quotient (IEEE 754)
            let lim = crate::value::Rat::from_integer(num_bigint::BigInt::from(1i64 << 53));
            let fits = |iv: &crate::facts::Iv| {
                iv.lo.as_ref().is_some_and(|l| *l >= -lim.clone())
                    && iv.hi.as_ref().is_some_and(|h| *h <= lim.clone())
            };
            if !fits(&ia) || !fits(&ib) {
                return Ok(None);
            }
            let f = Rc::new(Desc::F64);
            let fa = self.cx.term(Term::Prim(Op::ToF64, vec![a]), f.clone());
            let fb = self.cx.term(Term::Prim(Op::ToF64, vec![b]), f.clone());
            let q = self.cx.term(Term::Prim(Op::Div, vec![fa, fb]), f.clone());
            return Ok(Some(V::Res(q, Rc::new(V::Ty(f)))));
        }
        if !ib.lo.as_ref().is_some_and(|l| *l >= rat(1)) {
            return Ok(None);
        }
        let int_d =
            |lo: Option<crate::value::Rat>, hi: Option<crate::value::Rat>| range(lo, hi, true);
        let bk = match &self.cx.terms[b as usize] {
            Term::Const(Value::Num(r)) => Some(crate::value::Rat::clone(r)),
            _ => None,
        };
        // the quotient lies between a / b's bounds; with b not known, between 0 and a
        let (qlo, qhi) = match &bk {
            Some(bk) => (
                ia.lo.clone().map(|l| (l / bk.clone()).floor()),
                ia.hi.clone().map(|h| (h / bk.clone()).ceil()),
            ),
            None => (
                ia.lo.clone().map(|l| l.min(rat(0)) - rat(1)),
                ia.hi.clone().map(|h| h.max(rat(0)) + rat(1)),
            ),
        };
        let qd = int_d(qlo.clone(), qhi.clone());
        let q = self.cx.term(Term::Prim(Op::Quot, vec![a, b]), qd.clone());
        // the remainder is smaller than b, and than a
        let rd = match (&ib.hi, &ia.lo, &ia.hi) {
            (Some(bh), _, _) => {
                let m = bh.clone() - rat(1);
                int_d(Some(-m.clone()), Some(m))
            }
            (None, Some(l), Some(h)) => {
                int_d(Some(l.clone().min(rat(0))), Some(h.clone().max(rat(0))))
            }
            _ => int_d(None, None),
        };
        let r = self.cx.term(Term::Prim(Op::Rem, vec![a, b]), rd);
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
        let set = V::Ty(range(qlo, qhi, true));
        Ok(Some(V::Res(out, Rc::new(set))))
    }

    /// The set of the lengths of the texts in `s` (in characters): each length of a few
    /// texts, the fewest to the most characters of a regex's texts (`textsets.rs`), at least
    /// 1 for texts other than `""`, and what each set of an intersection says; below 2^63.
    fn text_len_set(&mut self, s: &V, span: Span) -> R<V> {
        let all = V::Ty(range(Some(rat(0)), Some(rat(i64::MAX)), true));
        let set = match s {
            V::Res(_, x) => return self.text_len_set(x, span),
            V::Val(Value::Str(x)) => V::Val(Value::int(x.chars().count() as i64)),
            V::Union(xs) if xs.len() <= 64 => {
                let mut out = Vec::new();
                for x in xs.iter() {
                    out.push(self.text_len_set(x, span)?);
                }
                return Ok(V::union(out));
            }
            V::Inter(ps) => {
                let mut acc = all;
                for p in ps.iter() {
                    let l = self.text_len_set(p, span)?;
                    acc = self.meet(acc, l, span)?;
                }
                return Ok(acc);
            }
            // every text but `""` has a character
            V::Cmp(ast::Compare::Ne, x) if matches!(&**x, V::Val(Value::Str(e)) if e.is_empty()) => {
                V::Ty(range(Some(rat(1)), Some(rat(i64::MAX)), true))
            }
            other => match super::regex::text_pattern(other).and_then(|p| super::textsets::char_len_bounds(&p)) {
                Some((lo, hi)) => {
                    let hi = hi.map_or(i64::MAX, |h| h.min(i64::MAX as u64) as i64);
                    V::Ty(range(Some(rat(lo.min(i64::MAX as u64) as i64)), Some(rat(hi)), true))
                }
                None => return Ok(all),
            },
        };
        self.meet(set, all, span)
    }

    /// The set of the texts `upper`, `lower` or `trim` gives of the texts of a regex
    /// (`textsets.rs`): `None` where it is not worked out (the value is then in `Str`).
    fn text_step_regex(&mut self, op: TextOp, s: &V, span: Span) -> R<Option<V>> {
        let Some(p) = super::regex::text_pattern(s) else {
            return Ok(None);
        };
        let image = match op {
            TextOp::Upper => super::textsets::case_image(&p, true),
            TextOp::Lower => super::textsets::case_image(&p, false),
            TextOp::Trim => super::textsets::trim_image(&p, super::regex::patterns_meet),
            _ => None,
        };
        match image {
            Some(i) => Ok(Some(self.regex_value(&i, span)?)),
            None => Ok(None),
        }
    }

    /// The `zero` of the members' set `member`, which the sum of a list of them starts from
    /// (`[F64; _]`'s is `0f64`): written in the library for numbers (`number_zero`) and floats
    /// (`float_zero`); a struct gives its own. Members with none (a struct that gives no
    /// `zero`, a set of members of several kinds): the empty list's own `sum`, `0`.
    pub(crate) fn members_zero(&mut self, member: &V, span: Span) -> R<V> {
        let kind = match super::ops::set_nk(member) {
            super::ops::NK::F64 | super::ops::NK::F32 => Some("float"),
            super::ops::NK::Exact => Some("number"),
            _ => None,
        };
        if let Some(kind) = kind {
            if let Some(z) = self.own_written_field_of(kind, member.clone(), "zero", span)? {
                return Ok(z);
            }
        }
        let saved = self.lenient;
        self.lenient += 1;
        let z = self.get_field(member.clone(), "zero", span);
        self.lenient = saved;
        match z {
            Ok(z) if !z.is_never() && !matches!(z, V::Any) => Ok(z),
            _ => Ok(V::Val(Value::int(0))),
        }
    }

    /// A text operation of the library on texts not known when compiling.
    pub fn res_text(&mut self, op: TextOp, args: &[V], span: Span) -> R<V> {
        // a run-time choice between texts: the step on each, so that the known ones are
        // worked out now (`replace` of `"user"` or `"user missing"` is two constants)
        if let Some(i) = args.iter().position(|a| matches!(a, V::Choice(..))) {
            let V::Choice(c, x, y) = &args[i] else {
                unreachable!()
            };
            let (c, x, y) = (*c, (**x).clone(), (**y).clone());
            let mut ax = args.to_vec();
            ax[i] = x;
            let mut ay = args.to_vec();
            ay[i] = y;
            let rx = self.res_text(op, &ax, span)?;
            let ry = self.res_text(op, &ay, span)?;
            return Ok(self.choice(c, rx, ry));
        }
        // everything known: worked out now (the store's answer, which agrees with the
        // written definition, `library_tests.rs`)
        let known: Option<Vec<String>> = args
            .iter()
            .map(|a| match a {
                V::Val(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            })
            .collect();
        if let Some(k) = known {
            let text = |s: String| V::Val(Value::Str(Rc::from(s.as_str())));
            match (op, k.as_slice()) {
                (TextOp::Replace, [t, a, w]) if !a.is_empty() => {
                    return Ok(text(t.replace(a.as_str(), w)))
                }
                (TextOp::Trim, [t]) => return Ok(text(t.trim().to_string())),
                (TextOp::Upper, [t]) => return Ok(text(t.to_uppercase())),
                (TextOp::Lower, [t]) => return Ok(text(t.to_lowercase())),
                _ => {}
            }
        }
        let mut ts = Vec::new();
        for a in args {
            match a {
                V::Res(..) | V::Val(_) | V::Choice(..) => ts.push(self.materialize(a, span)?),
                // a set where a text is needed (an arm of a choice that reads a name of the
                // file anew, `match name { "" => "World", _ => name }` with `name: Str`): one
                // of its members, as anywhere a value is needed
                _ if !a.is_value() => match self.need(a.clone(), span)? {
                    m @ (V::Res(..) | V::Val(_)) => ts.push(self.materialize(&m, span)?),
                    _ => return unsupported(span, "a text step on a value of this kind"),
                },
                _ => return unsupported(span, "a text step on a value of this kind"),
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
        // the answer is in the set of what the step gives each text its inputs may be
        // (`upper` of a text in `"ab" | "cd"` is in `"AB" | "CD"`), when each input is in a set
        // of a few texts; else in `Str`
        let set = text_step_set(op, args).unwrap_or(V::Ty(Rc::new(Desc::Str)));
        Ok(V::Res(t, Rc::new(set)))
    }

    /// `format` of holes whose values are sets of more than one member: Rust's `format!` at
    /// run time. The text must be one text; each hole whose value is a set is left to Rust
    /// with its spec. The result is in the set of texts the template writes: its written
    /// pieces in turn with each hole's texts between them (`f"{n} points"` is in the texts
    /// ending in " points", never ""), kept as a regex (`template_set`).
    pub fn res_format(&mut self, text: &str, with: &[V], span: Span) -> R<V> {
        use graph_syntax::fmtspec::{self, Kind, Piece};
        // a template built only from sets (and known values) is the set of texts it writes,
        // with no term: a term is made only where a part's value arrives while the program
        // runs (DESIGN_TYPES §7). (A struct the library works out a field of keeps the sets it
        // is given as they are, `field_end`; lowered for Rust, or for a host, each is one value
        // given later, a term.)
        if !self.for_rust
            && self.export_reads.is_none()
            && self.ins.is_none()
            && !self.vol_on()
            && with.iter().all(|v| matches!(v, V::Val(_)) || set_without_term(v))
        {
            if let Some(set) = self.format_of_sets(text, with, span)? {
                return Ok(set);
            }
        }
        let pieces = fmtspec::split(text).map_err(|m| super::library::format_error(m, span))?;
        let mut lit = String::new();
        let mut holes = Vec::new();
        let mut next = 0usize;
        // the set of texts written, as regex pieces: a written piece as itself, a hole as the
        // texts its value writes
        let mut shape: Vec<TemplatePiece> = Vec::new();
        for p in pieces {
            let (arg, spec) = match p {
                Piece::Lit(s) => {
                    lit.push_str(&fmtspec::escape(&s));
                    shape.push(TemplatePiece::Written(s));
                    continue;
                }
                Piece::Hole { arg, spec } => (arg, spec),
            };
            let Some((v, mut spec)) = self.format_hole(arg, spec, with, &mut next, span)? else {
                return unsupported(
                    span,
                    "a width or precision of `format` that is a set of many numbers",
                );
            };
            // `{}` of a struct writes the text it gives as its `display` (section 10)
            let v = match &v {
                V::Struct(sv) if !spec.kind.is_debug() => {
                    if !sv.has("display") {
                        return err(
                            "E-NO-FIELD",
                            span,
                            "this struct gives no `display`, so it cannot be written that way (section 10)",
                        );
                    }
                    let x = self.field(&sv.clone(), "display", span)?;
                    let x = self.need(x, span)?;
                    self.as_text(x, span)?
                }
                _ => v,
            };
            let v = &v;
            // a known value is written in when compiling: no run-time step for it
            if matches!(v, V::Val(_)) {
                if let Some(k) = self.format_one(v, &spec, span)? {
                    lit.push_str(&fmtspec::escape(&k));
                    shape.push(TemplatePiece::Written(k));
                    continue;
                }
            }
            // a hole `{}` of a text writes the text itself, so it writes the texts of its set;
            // any other hole writes some text
            shape.push(match super::regex::text_pattern(v) {
                Some(p) if spec.is_plain() && super::opfields::all_texts(match v { V::Res(_, s) => s, other => other }) => TemplatePiece::Texts(p.to_string()),
                _ => TemplatePiece::Texts(ANY_TEXT.into()),
            });
            if matches!(spec.kind, Kind::DebugLowerHex | Kind::DebugUpperHex) {
                return unsupported(span, "`{:x?}` of a set of many values");
            }
            // `{:?}` writes the value as the language writes it (its `repr`), as the program runs
            let t = if spec.kind.is_debug() {
                let t = self.materialize(v, span)?;
                let d = self.cx.term_desc[t as usize].clone();
                let kind = match super::ops::set_nk(v) {
                    super::ops::NK::F64 => "f64",
                    super::ops::NK::F32 => "f32",
                    super::ops::NK::Exact if self.cx.whole(t, true) => "int",
                    _ if matches!(&*d, Desc::Str) => "str",
                    _ if d == self.cx.d_bool => "bool",
                    _ => return unsupported(span, "`{:?}` of a set of many values that are not numbers, texts or Bools"),
                };
                let input = match kind {
                    "int" => {
                        let iv = crate::facts::sized_iv(64, true);
                        range(iv.lo, iv.hi, true)
                    }
                    _ => d,
                };
                let i = self.library_rust_fn(
                    &format!("::graph_std::text::repr_{kind}"),
                    vec![input],
                    Rc::new(Desc::Str),
                    None,
                );
                self.cx.term(Term::Extern(i, vec![t]), Rc::new(Desc::Str))
            } else {
                let t = self.materialize(v, span)?;
                let exp = matches!(spec.kind, Kind::LowerExp | Kind::UpperExp);
                if spec.kind.radix().is_some() || exp {
                    let ok = match super::ops::set_nk(v) {
                        super::ops::NK::F64 | super::ops::NK::F32 => exp,
                        super::ops::NK::Exact => self.cx.whole(t, true),
                        _ => false,
                    };
                    if !ok {
                        return err(
                            "E-FORMAT",
                            span,
                            format!(
                                "`{{:{}}}` writes {}",
                                spec.kind.text(),
                                if exp { "a number" } else { "a whole number" }
                            ),
                        );
                    }
                }
                t
            };
            if spec.kind.is_debug() {
                // the `repr` is a text, written as one
                spec.kind = Kind::Display;
                spec.alt = false;
            }
            // a hole whose value is itself written by `format!`: its text goes in here, so
            // one `format!` writes both
            if spec.is_plain() {
                if let Term::Prim(Op::Format, inner) = self.cx.terms[t as usize].clone() {
                    if let Term::Const(Value::Str(l2)) = &self.cx.terms[inner[0] as usize] {
                        lit.push_str(l2);
                        holes.extend(inner[1..].iter().copied());
                        continue;
                    }
                }
            }
            holes.push(t);
            if spec.is_plain() {
                lit.push_str("{}");
            } else {
                lit.push_str(&format!("{{:{spec}}}"));
            }
        }
        if holes.is_empty() {
            // every hole was known: the text itself (`{{` written back as `{`)
            return Ok(V::Val(Value::Str(Rc::from(
                lit.replace("{{", "{").replace("}}", "}").as_str(),
            ))));
        }
        let set = self.template_set(&shape, span)?;
        // `"{}"` of one value that is a text: that value
        if lit == "{}"
            && holes.len() == 1
            && matches!(&*self.cx.term_desc[holes[0] as usize], Desc::Str)
        {
            return Ok(V::Res(holes[0], Rc::new(set)));
        }
        let mut kids = vec![self.cx.const_term(Value::Str(Rc::from(lit.as_str())))];
        kids.extend(holes);
        let d = Rc::new(Desc::Str);
        let t = self.cx.term(Term::Prim(Op::Format, kids), d);
        Ok(V::Res(t, Rc::new(set)))
    }

    /// `format` whose holes are each a known value or a set held as a set (no term): the set
    /// of texts it writes (`template_set`), with no term. `None` when a hole is something
    /// else (a struct, a value arriving while the program runs), when a set's hole is written
    /// other than plainly (`{:?}`, `{:x}`, `{:e}`: their checks are the run-time way's), or
    /// when every hole is known (one text, written by the caller's way).
    fn format_of_sets(&mut self, text: &str, with: &[V], span: Span) -> R<Option<V>> {
        use graph_syntax::fmtspec::{self, Kind, Piece};
        let pieces = fmtspec::split(text).map_err(|m| super::library::format_error(m, span))?;
        let mut shape: Vec<TemplatePiece> = Vec::new();
        let mut next = 0usize;
        let mut sets = 0usize;
        for p in pieces {
            let (arg, spec) = match p {
                Piece::Lit(s) => {
                    shape.push(TemplatePiece::Written(s));
                    continue;
                }
                Piece::Hole { arg, spec } => (arg, spec),
            };
            // (a width or precision read from `with` goes the run-time way's road, which
            // checks it; and the hole's value is taken as it is: a set needed would be made one
            // member of it)
            let counted = |c: &Option<fmtspec::Count>| c.is_none() || matches!(c, Some(fmtspec::Count::Lit(_)));
            if !counted(&spec.width) || !counted(&spec.precision) {
                return Ok(None);
            }
            let idx = match arg {
                Some(n) => n,
                None => {
                    next += 1;
                    next - 1
                }
            };
            let Some(v) = with.get(idx).cloned() else {
                return Ok(None);
            };
            if matches!(v, V::Val(_)) {
                match self.format_one(&v, &spec, span)? {
                    Some(k) => {
                        shape.push(TemplatePiece::Written(k));
                        continue;
                    }
                    None => return Ok(None),
                }
            }
            if !set_without_term(&v) || spec.kind != Kind::Display {
                return Ok(None);
            }
            sets += 1;
            shape.push(match super::regex::text_pattern(&v) {
                Some(p) if spec.is_plain() && super::opfields::all_texts(&v) => TemplatePiece::Texts(p.to_string()),
                _ => TemplatePiece::Texts(ANY_TEXT.into()),
            });
        }
        if sets == 0 {
            return Ok(None);
        }
        self.template_set(&shape, span).map(Some)
    }

    /// The set of texts a template writes, from its pieces in turn: `Str` when that is every
    /// text, else a regex. A regex longer than `MAX_TEMPLATE_PATTERN` (a page's HTML, written
    /// by templates inside templates) is kept as the texts that begin and end with its first
    /// and last written characters (or, with none at either end, the texts that are not
    /// empty): a wider set, still one the value is in, so that the cost of building it does
    /// not grow with the page.
    fn template_set(&mut self, shape: &[TemplatePiece], span: Span) -> R<V> {
        let mut pat = String::new();
        for p in shape {
            match p {
                TemplatePiece::Written(s) => pat.push_str(&regex::escape(s)),
                // texts of any kind side by side are texts of any kind
                TemplatePiece::Texts(t) if t == ANY_TEXT && pat.ends_with(ANY_TEXT) => {}
                TemplatePiece::Texts(t) => pat.push_str(t),
            }
        }
        if pat.len() > MAX_TEMPLATE_PATTERN {
            // the template's first written characters, some text, its last ones
            let keep = MAX_TEMPLATE_PATTERN / 8;
            let first: String = match shape.first() {
                Some(TemplatePiece::Written(s)) => s.chars().take(keep).collect(),
                _ => String::new(),
            };
            let last: String = match shape.last() {
                Some(TemplatePiece::Written(s)) if shape.len() > 1 => {
                    let n = s.chars().count();
                    s.chars().skip(n.saturating_sub(keep)).collect()
                }
                _ => String::new(),
            };
            let written = shape.iter().any(|p| matches!(p, TemplatePiece::Written(s) if !s.is_empty()));
            let middle = if first.is_empty() && last.is_empty() && written { "(?s:.+)" } else { ANY_TEXT };
            pat = format!("{}{middle}{}", regex::escape(&first), regex::escape(&last));
        }
        if pat == ANY_TEXT {
            return Ok(V::Ty(Rc::new(Desc::Str)));
        }
        // the texts that begin with a text written (`f"{p}{Str}"`): asked about with the other
        // side's automaton stepped over `p` (`regex::begun`), not an automaton of its own
        if let [TemplatePiece::Written(p), TemplatePiece::Texts(t)] = shape {
            if t == ANY_TEXT {
                super::regex::note_begun(&pat, p);
            }
        }
        // (written here from texts escaped and patterns already read: not read again)
        self.writing_pattern = true;
        let v = self.regex_value(&pat, span);
        self.writing_pattern = false;
        if let (Ok(V::Regex(r)), [TemplatePiece::Written(p), TemplatePiece::Texts(t)]) = (&v, shape) {
            // (not a pattern cut short for its length: that is a wider set)
            if t == ANY_TEXT && pat.len() == regex::escape(p).len() + ANY_TEXT.len() {
                let _ = r.begins.set(Rc::from(p.as_str()));
            }
        }
        v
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
        let def = StructV::new(def_pieces.clone(), None, &self.made);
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
        // everything it is given is known: worked out now, no run-time step is left
        if args
            .iter()
            .all(|t| matches!(self.cx.terms[*t as usize], Term::Const(_)))
        {
            let fresh = sv.fresh(&self.made);
            let saved = self.save();
            let r = self.field(&fresh, f, span);
            self.restore(saved);
            return r.map(Some);
        }
        let mut k = keys.to_vec();
        k.sort();
        let key = (k, f.to_string());
        let rd = self.to_desc(declared);
        let tpl = match self.self_tpls.get(&key).copied() {
            // worked out before, and it has no run-time form
            Some(usize::MAX) => return Ok(None),
            // (made inside a template since dropped: made again)
            Some(t) if t < self.cx.templates.len() => t,
            Some(_) | None => {
                // the sets the definition says the given fields are in
                let mut sets = Vec::new();
                let probe = def.fresh(&self.made);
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
                                name: graph_syntax::book::Sym::new(&g),
                                val: v,
                            });
                        }
                        let this = StructV::new(pieces, None, &ev.made);
                        let saved = ev.save();
                        let r = ev.field(&this, &f2, span);
                        ev.restore(saved);
                        r
                    },
                    span,
                );
                match r {
                    Ok((t, _)) => {
                        let lits = def.lit_keys();
                        self.call_texts.insert(t, (lits, given.clone()));
                        t
                    }
                    Err(_) => {
                        // the body has no run-time form: what is known is the declared set
                        // (kept, so it is not worked out again)
                        self.self_tpls.insert(key, usize::MAX);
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
            // (a value that is no number, NaN or an infinity, is written by its `holds`: not
            // built as the program runs)
            (super::ops::NK::F64, true) => "{}f64",
            (super::ops::NK::F32, true) => "{}f32",
            _ if is_bool => "{}",
            _ if matches!(s, V::Ty(d) if matches!(**d, Desc::Str))
                || matches!(&*self.cx.term_desc[t as usize], Desc::Str) =>
            {
                if repr {
                    "{:?}"
                } else {
                    "{}"
                }
            }
            _ => return unsupported(span, "the text form of this set of many values"),
        };
        let lit = self.cx.const_term(Value::Str(Rc::from(pat)));
        let d = Rc::new(Desc::Str);
        let t1 = self
            .cx
            .term(Term::Prim(Op::Format, vec![lit, t]), d.clone());
        Ok(V::Res(t1, Rc::new(V::Ty(d))))
    }
}

impl Ev {
    /// `[e for p in xs for q in ys …]` with `xs` not known when compiling: for each member of
    /// `xs`, the list the other parts give, one after another (`EachKind::FlatMap`).
    fn for_flat(&mut self, f: &ast::For, env: &Env, xs: TermId, member: V, span: Span) -> R<V> {
        let pattern = self.clause_pattern(&f.clauses[0]);
        let ed = self.to_desc(&member);
        let mut body_set = V::Any;
        let (tpl, _) = self.build_template(
            "flat",
            vec![ed],
            None,
            |ev, _tpl, ps| {
                ev.learn_range_member(xs, ps[0]);
                let x = ev.view(ps[0], member.clone())?;
                let mut binds = Vec::new();
                let fit = ev.walk(&x, pattern, env, &mut binds, true)?;
                let names: Locals = binds.into_iter().collect();
                let (t, s) = ev.for_rest_vec(f, 1, env, names, span)?;
                body_set = s;
                let t = ev.kept_if(fit, t, span)?;
                let d = ev.cx.term_desc[t as usize].clone();
                Ok(V::Res(t, Rc::new(V::Ty(d))))
            },
            span,
        )?;
        let rd = self.cx.templates[tpl].result.clone();
        let mut args = vec![xs];
        args.extend(self.cx.templates[tpl].captured.clone());
        let t = self.cx.term(Term::Each(EachKind::FlatMap, tpl, args), rd);
        self.res_list(t, body_set)
    }

    /// The vector `t` when the pattern fit (`fit`), and the empty vector when it did not: a
    /// test as the program runs chooses between them.
    fn kept_if(&mut self, fit: Fit, t: TermId, span: Span) -> R<TermId> {
        let d = self.cx.term_desc[t as usize].clone();
        Ok(match fit {
            Fit::Yes => t,
            Fit::No => self.cx.term(Term::Const(Value::vector(vec![])), d),
            Fit::Test(c) => {
                let empty = self.cx.term(Term::Const(Value::vector(vec![])), d.clone());
                self.cx.select(c, t, empty, d)
            }
            _ => return unsupported(span, "this `for` pattern as the program runs"),
        })
    }

    /// The list the `in` parts from `k` on give, as a vector term, and the
    /// set its members are in.
    pub(crate) fn for_rest_vec(
        &mut self,
        f: &ast::For,
        k: usize,
        env: &Env,
        names: Locals,
        span: Span,
    ) -> R<(TermId, V)> {
        if k == f.clauses.len() {
            let env2 = push(env, Frame::Local(names));
            let v = self.eval(&f.body, &env2)?;
            let t = self.materialize(&v, span)?;
            let s = self.top_ref(v);
            return Ok((self.vector_term(vec![t]), s));
        }
        let env2 = push(env, Frame::Local(names.clone()));
        match &f.clauses[k] {
            clause @ ast::Clause { list, span: ws, .. } => {
                let pattern = self.clause_pattern(clause);
                let l = self.eval(list, &env2)?;
                let l = match self.chosen_list(&l, *ws)? {
                    Some(c) => c,
                    None => l,
                };
                if let V::Res(t, set) = &l {
                    let Some(member) = self.res_member_set(set) else {
                        return unsupported(*ws, "walking this value");
                    };
                    let (t, member) = (*t, member);
                    let ed = self.to_desc(&member);
                    let mut body_set = V::Any;
                    let pattern = pattern.clone();
                    let (tpl, _) = self.build_template(
                        "flat",
                        vec![ed],
                        None,
                        |ev, _tpl, ps| {
                            ev.learn_range_member(t, ps[0]);
                            let x = ev.view(ps[0], member.clone())?;
                            let mut binds = Vec::new();
                            let env3 = push(env, Frame::Local(names.clone()));
                            let fit = ev.walk(&x, &pattern, &env3, &mut binds, true)?;
                            if !matches!(fit, Fit::Yes | Fit::Test(_)) {
                                return unsupported(span, "this `for` pattern as the program runs");
                            }
                            let mut n2 = names.clone();
                            for (n, v) in binds {
                                n2.insert(n, v);
                            }
                            let (t, s) = ev.for_rest_vec(f, k + 1, env, n2, span)?;
                            body_set = s;
                            let t = ev.kept_if(fit, t, span)?;
                            let d = ev.cx.term_desc[t as usize].clone();
                            Ok(V::Res(t, Rc::new(V::Ty(d))))
                        },
                        span,
                    )?;
                    let rd = self.cx.templates[tpl].result.clone();
                    let mut args = vec![t];
                    args.extend(self.cx.templates[tpl].captured.clone());
                    let t = self.cx.term(Term::Each(EachKind::FlatMap, tpl, args), rd);
                    return Ok((t, body_set));
                }
                // a list known when compiling: each member in turn, the vectors one after another
                let Some(items) = self.list_items(&l, *ws)? else {
                    return unsupported(*ws, "walking this list");
                };
                let mut parts: Vec<TermId> = Vec::new();
                let mut set = V::Never;
                for x in items {
                    let mut binds = Vec::new();
                    let fit = self.walk(&x, pattern, &env2, &mut binds, true)?;
                    if fit == Fit::No {
                        continue;
                    }
                    let mut n2 = names.clone();
                    for (n, v) in binds {
                        n2.insert(n, v);
                    }
                    let (t, s) = self.for_rest_vec(f, k + 1, env, n2, span)?;
                    set = V::union(vec![set, s]);
                    parts.push(self.kept_if(fit, t, *ws)?);
                }
                if parts.is_empty() {
                    let d = Rc::new(Desc::VecT(vec![], Some(crate::types::any())));
                    return Ok((self.cx.term(Term::Const(Value::vector(vec![])), d), set));
                }
                // one vector of the members of all of them
                let mut elems = Vec::new();
                for t in &parts {
                    if let Desc::VecT(ps, rest) = &*self.cx.term_desc[*t as usize] {
                        elems.extend(ps.iter().cloned());
                        elems.extend(rest.iter().cloned());
                    }
                }
                let d = Rc::new(Desc::VecT(vec![], Some(crate::value::union_of(elems))));
                let mut acc = parts[0];
                for t in parts.into_iter().skip(1) {
                    acc = self
                        .cx
                        .term(Term::Prim(Op::Concat, vec![acc, t]), d.clone());
                }
                Ok((acc, set))
            }
        }
    }
}

/// The definition an expression makes a value of: `name: { … }`, read through a field or
/// not (`(name: { … }).field`).
fn made_name(e: &ast::Expr) -> Option<&str> {
    match &e.kind {
        ast::ExprKind::Field { base, .. } => made_name(base),
        ast::ExprKind::Binary {
            op: ast::BinOp::Both,
            left,
            ..
        } => match &left.kind {
            ast::ExprKind::Name(n)
                if n.name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') =>
            {
                Some(n.name.as_str())
            }
            _ => made_name(left),
        },
        _ => None,
    }
}

/// A piece of a template as a set of texts (`res_format`).
enum TemplatePiece {
    /// Written as it is.
    Written(String),
    /// Some text of this set, as a regex.
    Texts(String),
}

/// Every text, as a regex (`Str`).
const ANY_TEXT: &str = "(?s:.*)";

/// A set held as a set with no term (`set_without_term`), or a list written out of such sets
/// and known values (`[p, Str]`).
pub(crate) fn sets_without_term(v: &V) -> bool {
    match v {
        V::List(l) => {
            l.items.iter().all(|x| matches!(x, V::Val(_)) || sets_without_term(x))
                && l.tail.as_ref().is_none_or(|t| matches!(t, V::Val(_)) || sets_without_term(t))
                && !v.is_value()
        }
        other => set_without_term(other),
    }
}

/// A set held as a set, with no term anywhere in it (`Str`, a regex, a range of numbers, a
/// union of such): what a hole of a template built only from sets is (`format_of_sets`).
pub(crate) fn set_without_term(v: &V) -> bool {
    match v {
        V::Ty(_) | V::Regex(_) | V::Num(_) | V::Any => true,
        V::Union(xs) => xs.iter().all(|x| matches!(x, V::Val(_)) || set_without_term(x)),
        V::Cmp(_, x) => matches!(**x, V::Val(_)),
        _ => false,
    }
}

/// The longest regex a template's set of texts is kept as (`template_set`).
const MAX_TEMPLATE_PATTERN: usize = 400;

/// The set of what a text step (`replace`, `trim`, `upper`, `lower`) gives, when each input
/// is in a set of a few texts (one text, a union of texts, or a value given while running
/// whose set is such a union): the step on every choice of them. `None` for any other input,
/// or more than 64 choices.
fn text_step_set(op: TextOp, args: &[V]) -> Option<V> {
    fn texts(v: &V) -> Option<Vec<String>> {
        match v {
            V::Val(Value::Str(s)) => Some(vec![s.to_string()]),
            V::Union(xs) => xs.iter().map(|x| texts(x).filter(|t| t.len() == 1).map(|mut t| t.remove(0))).collect(),
            V::Res(_, set) => texts(set),
            _ => None,
        }
    }
    let mut choices: Vec<Vec<String>> = vec![Vec::new()];
    for a in args {
        let ts = texts(a)?;
        choices = choices
            .iter()
            .flat_map(|c| ts.iter().map(move |t| [c.clone(), vec![t.clone()]].concat()))
            .collect();
        if choices.len() > 64 {
            return None;
        }
    }
    let mut out = Vec::new();
    for c in choices {
        let r = match (op, c.as_slice()) {
            (TextOp::Replace, [t, a, w]) if !a.is_empty() => t.replace(a.as_str(), w),
            (TextOp::Trim, [t]) => t.trim().to_string(),
            (TextOp::Upper, [t]) => t.to_uppercase(),
            (TextOp::Lower, [t]) => t.to_lowercase(),
            _ => return None,
        };
        out.push(V::Val(Value::Str(Rc::from(r.as_str()))));
    }
    Some(V::union(out))
}

/// A field of `List` being worked out over a list given later (`list_field_set`,
/// `list_field_template`): what the field read again at the list's tails stands for.
#[derive(Clone)]
pub struct ListFieldFrame {
    pub name: String,
    /// The set of the list's members.
    pub member: Rc<Desc>,
    /// The list it is worked out over.
    pub list: TermId,
    pub stand_in: StandIn,
    /// Whether every read again was at a tail of the list (one member shorter, or more).
    pub shorter: bool,
    /// Whether it was read again at all.
    pub read_again: bool,
    /// The least `len` the template's list is taken to have (`NonEmpty`'s 1), which every
    /// tail it is read again at must have too (`fits`).
    pub least: Option<crate::value::Rat>,
    pub fits: bool,
}

#[derive(Clone)]
pub enum StandIn {
    /// What has been found so far of the set the field is in.
    SoFar(V),
    /// The template's own answer at the tail (`Term::Call`), in this set.
    Answer(usize, V),
}

/// The least and greatest exact number of a set of exact numbers.
fn hull(d: &Desc) -> Option<(Option<crate::value::Rat>, Option<crate::value::Rat>)> {
    match d {
        Desc::Range { lo, hi, .. } => Some((lo.clone(), hi.clone())),
        Desc::Single(Value::Num(x)) => Some((Some((**x).clone()), Some((**x).clone()))),
        Desc::Union(ds) => {
            let mut acc: Option<(Option<crate::value::Rat>, Option<crate::value::Rat>)> = None;
            for d in ds {
                let (l, h) = hull(d)?;
                acc = Some(match acc {
                    None => (l, h),
                    Some((al, ah)) => (
                        match (al, l) { (Some(a), Some(b)) => Some(a.min(b)), _ => None },
                        match (ah, h) { (Some(a), Some(b)) => Some(a.max(b)), _ => None },
                    ),
                });
            }
            acc
        }
        _ => None,
    }
}

/// Whether every number of a set of exact numbers is whole.
fn is_whole_set(d: &Desc) -> bool {
    match d {
        Desc::Range { whole, .. } => *whole,
        Desc::Single(Value::Num(x)) => x.is_integer(),
        Desc::Union(ds) => ds.iter().all(|d| is_whole_set(d)),
        _ => false,
    }
}

/// Members Rust's `==` compares as the language's `==` does: numbers, texts, Bools, tags and
/// lists of them (the `is_unique` the store has as the program runs).
fn plain_desc_of_members(d: &Desc) -> bool {
    match d {
        Desc::Rational
        | Desc::F64
        | Desc::F32
        | Desc::Str
        | Desc::Keyword
        | Desc::Tags
        | Desc::Range { .. }
        | Desc::Never => true,
        Desc::Single(v) => !matches!(v, Value::Map(_)),
        Desc::Tag(_, p) => p.as_deref().is_none_or(plain_desc_of_members),
        Desc::Union(ds) => ds.iter().all(|d| plain_desc_of_members(d)),
        Desc::VecT(ds, rest) => ds.iter().all(|d| plain_desc_of_members(d)) && rest.as_deref().is_none_or(plain_desc_of_members),
        Desc::Array(d, _) => plain_desc_of_members(d),
        Desc::Any | Desc::Site | Desc::Extern(_) | Desc::MapT(_) => false,
    }
}

/// Whether `List`'s statements write `name` as a field (`sum: …`), not as a member read with
/// brackets (`take[n]: …`).
fn plain_field(view: &StructV, name: &str) -> bool {
    view.pieces.iter().any(|p| match p {
        Piece::Lit { lit, skip, .. } if !skip.contains(name) => lit.stmts.iter().any(|st| {
            matches!(&st.left, ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(n), .. }) if n.name == name)
        }),
        _ => false,
    })
}
