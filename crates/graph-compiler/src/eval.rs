//! The abstract evaluator (spec sections 4, 7, 8 and 9): one evaluation that yields
//! values, obligations and the residual program.

use crate::cx::*;
use crate::facts::V3;
use crate::types::{any, num_kind, NumKind};
use crate::value::*;
use graph_syntax::{mentioned_names, Arm, BinOp, Entry, Expr, ExprKind, MapPatEntry, Pat, PatKind, Stmt, UnOp};
use proc_macro2::Span;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Arguments as the one value sent to a prelude function.
fn cx_vec(mut items: Vec<AV>) -> AV {
    if items.len() == 1 {
        // a lone vector would be spread again
        let one = items.pop().unwrap();
        return match &one {
            AV::Known(Value::Map(_)) | AV::PMap(_) => AV::PMap(Rc::new(PMapV { entries: [(Value::int(0), one)].into_iter().collect(), rest: None })),
            _ => one,
        };
    }
    AV::PMap(Rc::new(PMapV { entries: items.into_iter().enumerate().map(|(i, a)| (Value::int(i as i64), a)).collect(), rest: None }))
}

/// The names a function type gives its inputs (spec 6.5), in order.
pub fn fn_type_names(input: &Expr) -> Vec<Option<String>> {
    match &input.kind {
        ExprKind::Vector { elems, rest: None } => elems
            .iter()
            .map(|el| match &el.kind {
                ExprKind::Ascribe(n, _) => match &n.kind {
                    ExprKind::Name(x) => Some(x.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        ExprKind::Map { entries, rest: None } => entries
            .iter()
            .map(|e| match e {
                Entry::Typed { name, .. } => Some(name.name.clone()),
                _ => None,
            })
            .collect(),
        _ => vec![None],
    }
}

/// Whether something fits: proven, refuted, or a run-time test.
#[derive(Clone, Copy, Debug)]
pub enum Tri {
    Yes,
    No,
    Test(TermId),
}

impl Cx {
    pub fn tri_and(&mut self, a: Tri, b: Tri) -> Tri {
        match (a, b) {
            (Tri::No, _) | (_, Tri::No) => Tri::No,
            (Tri::Yes, x) | (x, Tri::Yes) => x,
            (Tri::Test(x), Tri::Test(y)) => Tri::Test(self.and_term(x, y)),
        }
    }
    pub(crate) fn tri_of(&mut self, t: TermId) -> Tri {
        match self.prove(t) {
            V3::Yes => Tri::Yes,
            V3::No => Tri::No,
            V3::Unknown => Tri::Test(t),
        }
    }

    // ------------------------------------------------------------ residual values

    pub fn payload_term(&mut self, t: TermId, p: Rc<Desc>) -> TermId {
        match &self.terms[t as usize] {
            Term::MkTag(_, x) => *x,
            _ => self.term(Term::Payload(t), p),
        }
    }
    pub fn field_term(&mut self, t: TermId, k: &Value, d: Rc<Desc>) -> TermId {
        if let Term::MkRecord(es) = &self.terms[t as usize] {
            if let Some(e) = es.iter().find(|e| &e.0 == k) {
                return e.1;
            }
        }
        self.term(Term::Field(t, k.clone()), d)
    }

    pub(crate) fn learn_type_facts(&mut self, t: TermId, d: &Rc<Desc>, span: Span) -> R<()> {
        match &**d {
            Desc::Refine(e, p) => {
                self.learn_type_facts(t, e, span)?;
                // the predicate sees the value as the program will: a record as its fields
                let seen = self.mk_res(t, e.clone(), span)?;
                let r = self.apply_pred(p, seen, span)?;
                if let AV::Res(b, _) = r {
                    self.learn(b, true, !self.local_type_facts);
                }
            }
            Desc::Range { lo, hi, whole } => {
                let g = self.range_test(t, lo, hi, *whole);
                self.learn(g, true, !self.local_type_facts);
            }
            _ => {}
        }
        Ok(())
    }

    /// A residual term of the given type, flattened where its structure is known (spec 8.1).
    pub fn mk_res(&mut self, t: TermId, d: Rc<Desc>, span: Span) -> R<AV> {
        match &*d {
            Desc::Single(v) => return Ok(AV::Known(v.clone())),
            Desc::Tag(k, None) => return Ok(AV::Known(Value::Tag(k.clone(), None))),
            Desc::Tag(k, Some(p)) => {
                let pt = self.payload_term(t, p.clone());
                let pav = self.mk_res(pt, p.clone(), span)?;
                return Ok(AV::PTag(k.clone(), Rc::new(pav)));
            }
            Desc::VecT(ps, None) => {
                let mut entries = BTreeMap::new();
                for (i, p) in ps.iter().enumerate() {
                    let k = Value::int(i as i64);
                    let ft = self.field_term(t, &k, p.clone());
                    entries.insert(k, self.mk_res(ft, p.clone(), span)?);
                }
                return Ok(AV::PMap(Rc::new(PMapV { entries, rest: None })));
            }
            Desc::MapT(mt) if mt.closed && mt.pairs.is_empty() && mt.entries.values().all(|e| e.0) => {
                let mut entries = BTreeMap::new();
                for (k, (_, p)) in &mt.entries {
                    let ft = self.field_term(t, k, p.clone());
                    entries.insert(k.clone(), self.mk_res(ft, p.clone(), span)?);
                }
                return Ok(AV::PMap(Rc::new(PMapV { entries, rest: None })));
            }
            _ => {}
        }
        // a member of a closed set of known values is a choice among them: everything
        // downstream is evaluated once per alternative, with that alternative known
        if let Some(vals) = crate::types::alt_values(&d) {
            let mut acc = AV::Known(vals.last().unwrap().clone());
            for i in (0..vals.len() - 1).rev() {
                let c = self.term(Term::TagIs(t, TagKey::Alt(i)), self.d_bool.clone());
                acc = AV::Choice(c, Rc::new(AV::Known(vals[i].clone())), Rc::new(acc));
            }
            return Ok(acc);
        }
        let own = self.term_desc[t as usize] == d;
        if own && (self.local_type_facts || self.typed_terms.insert(t)) {
            self.learn_type_facts(t, &d, span)?;
        }
        // a refined collection or tagged value is used at its base type; what the
        // refinement says is now a fact about the term
        if let Desc::Refine(base, pred) = &*d {
            if num_kind(&d).is_none() {
                let r = self.mk_res(t, base.clone(), span)?;
                // a value of a type declared as data: its fields, as that data
                if let (Value::Fn(c), AV::PMap(_)) = (pred, &r) {
                    if let Some(n) = c.def.name.as_deref().and_then(|n| n.strip_prefix("__type_")) {
                        let make = format!("__make_{n}");
                        if self.is_bound(&make, &c.env) {
                            // what the type says, about the fields as they are read here
                            let f = self.lookup(&make, &c.env, span)?;
                            return self.apply(&f, r, span, None);
                        }
                    }
                }
                return Ok(r);
            }
        }
        Ok(AV::Res(t, d))
    }

    /// Give an exact-number operation its interval as its type.
    pub(crate) fn exact_prim(&mut self, op: Op, args: Vec<TermId>) -> TermId {
        let before = self.terms.len();
        let t = self.term(Term::Prim(op, args), Rc::new(Desc::Rational));
        if self.terms.len() > before {
            let iv = self.interval(t, false);
            let w = self.whole(t, false);
            self.term_desc[t as usize] = range(iv.lo, iv.hi, w);
        }
        t
    }

    pub fn is_scalar(v: &Value) -> bool {
        matches!(
            v,
            Value::Num(_) | Value::F64(_) | Value::F32(_) | Value::Str(_) | Value::Kw(_) | Value::Tag(_, None) | Value::Site(_)
        )
    }

    /// One residual term for an abstract value (spec 8.3).
    pub fn materialize(&mut self, a: &AV, span: Span) -> R<TermId> {
        match a {
            AV::Known(v) => match v {
                _ if Self::is_scalar(v) => Ok(self.const_term(v.clone())),
                _ if self.alt_enums.iter().any(|e| e.alts.iter().any(|a| &a.1 == v)) => {
                    let d = self.alt_enums.iter().find(|e| e.alts.iter().any(|a| &a.1 == v)).unwrap().desc.clone();
                    Ok(self.term(Term::Const(v.clone()), d))
                }
                // a function is a value: this one, alone, is a set of one and stores nothing
                _ if crate::types::static_only(v) => Ok(self.term(Term::Const(v.clone()), single(v.clone()))),
                Value::Tag(k, Some(p)) => {
                    let pt = self.materialize(&AV::Known((**p).clone()), span)?;
                    let pd = self.term_desc[pt as usize].clone();
                    Ok(self.term(Term::MkTag(k.id, pt), Rc::new(Desc::Tag(k.clone(), Some(pd)))))
                }
                Value::Map(m) => {
                    let entries = m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect();
                    self.materialize(&AV::PMap(Rc::new(PMapV { entries, rest: None })), span)
                }
                _ => err("E-NOT-STRUCTURED", span, format!("`{v}` would have to exist when the program runs; a set, or a struct with fields not yet known, can only be there as one of a closed set of them")),
            },
            AV::Res(t, _) => Ok(*t),
            AV::PMap(pm) => {
                let mut es = Vec::new();
                // the declared type this value is of, if it carries one
                let mut declared: Option<Rc<Closure>> = None;
                for (k, v) in &pm.entries {
                    if matches!(k, Value::Fn(_) | Value::Type(_) | Value::OptKw(_)) {
                        return err("E-NOT-STRUCTURED", span, "a struct of sets cannot exist when the program runs");
                    }
                    // what is known when the program is compiled is not stored: a function
                    // or a type under a keyword (a method, `:type`) costs nothing at run time
                    if matches!(k, Value::Kw(_)) && matches!(v, AV::Known(x) if x.is_function() || matches!(x, Value::Type(_))) {
                        if let (Value::Kw(n), AV::Known(Value::Fn(c))) = (k, v) {
                            if &**n == "type" && c.def.name.as_deref().is_some_and(|n| n.starts_with("__type_")) {
                                declared = Some(c.clone());
                            }
                        }
                        continue;
                    }
                    es.push((k.clone(), self.materialize(v, span)?));
                }
                match &pm.rest {
                    None => {
                        // rebuilding a record from all of its own fields is the record
                        if let Some(Term::Field(r0, _)) = es.first().map(|e| self.terms[e.1 as usize].clone()) {
                            let whole = es.iter().all(|(k, t)| matches!(&self.terms[*t as usize], Term::Field(r, kk) if *r == r0 && kk == k));
                            let n = match &*self.term_desc[r0 as usize] {
                                Desc::VecT(ps, None) => ps.len(),
                                Desc::MapT(mt) => mt.entries.len(),
                                _ => usize::MAX,
                            };
                            if whole && n == es.len() {
                                return Ok(r0);
                            }
                        }
                        // the record's type is that of its parts as materialized
                        let d = if as_vector(&pm.entries).is_some() {
                            Rc::new(Desc::VecT(es.iter().map(|e| self.term_desc[e.1 as usize].clone()).collect(), None))
                        } else {
                            Rc::new(Desc::MapT(MapTy {
                                entries: es.iter().map(|(k, t)| (k.clone(), (true, self.term_desc[*t as usize].clone()))).collect(),
                                pairs: vec![],
                                closed: true,
                            }))
                        };
                        let built = self.term(Term::MkRecord(es), d);
                        // a value of a declared type is that type's struct, not a bare tuple
                        if let Some(c) = declared {
                            let set = format!("__set_{}", c.def.name.as_deref().unwrap_or("").trim_start_matches("__type_"));
                            if self.is_bound(&set, &c.env) {
                                if let Ok(AV::Known(Value::Type(sd))) = self.lookup(&set, &c.env, span) {
                                    self.quiet += 1;
                                    let named = matches!(self.repr_of(&sd, span), Ok(crate::graph::Repr::Record(_)));
                                    self.quiet -= 1;
                                    if named {
                                        return Ok(self.term(Term::Cast(built), sd));
                                    }
                                }
                            }
                        }
                        Ok(built)
                    }
                    Some((rest, rd)) => {
                        let mut acc = *rest;
                        for (k, t) in es {
                            let kt = self.const_term(k);
                            acc = self.term(Term::Prim(Op::Assoc, vec![acc, kt, t]), rd.clone());
                        }
                        Ok(acc)
                    }
                }
            }
            AV::PTag(k, p) => {
                let pt = self.materialize(p, span)?;
                if let Term::Payload(r) = &self.terms[pt as usize] {
                    if matches!(&*self.term_desc[*r as usize], Desc::Tag(l, _) if l.id == k.id) {
                        return Ok(*r);
                    }
                }
                let pd = self.term_desc[pt as usize].clone();
                Ok(self.term(Term::MkTag(k.id, pt), Rc::new(Desc::Tag(k.clone(), Some(pd)))))
            }
            AV::Choice(c, x, y) => {
                // A value of a closed set, taken apart into "if it is this member, this
                // member; if that one, that one; ..." and put back together, is the value.
                fn whole(cx: &Cx, a: &AV, of: &mut Option<TermId>, seen: &mut Vec<Value>) -> bool {
                    match a {
                        AV::Choice(c, x, y) => {
                            let Term::TagIs(t, TagKey::Alt(i)) = &cx.terms[*c as usize] else { return false };
                            if of.is_some_and(|o| o != *t) {
                                return false;
                            }
                            *of = Some(*t);
                            let vals = crate::types::alt_values(&cx.term_desc[*t as usize]).unwrap_or_default();
                            match (&**x, vals.get(*i)) {
                                (AV::Known(v), Some(m)) if v == m => {
                                    seen.push(v.clone());
                                    whole(cx, y, of, seen)
                                }
                                _ => false,
                            }
                        }
                        // the last member: the one not asked about
                        AV::Known(v) => {
                            let Some(t) = of else { return false };
                            let vals = crate::types::alt_values(&cx.term_desc[*t as usize]).unwrap_or_default();
                            seen.len() + 1 == vals.len() && vals.contains(v) && !seen.contains(v)
                        }
                        _ => false,
                    }
                }
                let (mut of, mut seen) = (None, Vec::new());
                if whole(self, a, &mut of, &mut seen) {
                    return Ok(of.unwrap());
                }
                // a choice among functions or types that no named set holds: one set of
                // exactly these, and each of them a member of it
                fn leaves(a: &AV, out: &mut Vec<Value>) -> bool {
                    match a {
                        AV::Known(v) if crate::types::static_only(v) => {
                            out.push(v.clone());
                            true
                        }
                        AV::Choice(_, x, y) => leaves(x, out) && leaves(y, out),
                        _ => false,
                    }
                }
                let mut vs = Vec::new();
                if leaves(a, &mut vs) && !vs.iter().any(|v| self.alt_enums.iter().any(|e| e.alts.iter().any(|al| &al.1 == v))) {
                    let set = union_of(vs.into_iter().map(single).collect());
                    fn build(cx: &mut Cx, a: &AV, set: &Rc<Desc>) -> TermId {
                        match a {
                            AV::Choice(c, x, y) => {
                                let (tx, ty) = (build(cx, x, set), build(cx, y, set));
                                cx.select(*c, tx, ty, set.clone())
                            }
                            AV::Known(v) => cx.term(Term::Const(v.clone()), set.clone()),
                            _ => unreachable!("only choices among known values reach here"),
                        }
                    }
                    return Ok(build(self, a, &set));
                }
                let (tx, ty) = (self.materialize(x, span)?, self.materialize(y, span)?);
                let d = union_of(vec![self.term_desc[tx as usize].clone(), self.term_desc[ty as usize].clone()]);
                Ok(self.select(*c, tx, ty, d))
            }
            AV::Source(_) => err("E-NOT-STRUCTURED", span, "a source can only be applied to a key"),
            AV::Never => Ok(self.term(Term::Const(Value::kw("unreachable")), Rc::new(Desc::Never))),
        }
    }

    pub fn len_term(&mut self, t: TermId) -> TermId {
        let lo = match &*self.term_desc[t as usize] {
            Desc::VecT(ps, _) => ps.len() as i64,
            _ => 0,
        };
        self.term(Term::Prim(Op::Len, vec![t]), range(Some(rat(lo)), Some(pow2(63) - rat(1)), true))
    }

    /// Record how the length of a new collection relates to another length (spec 13.4).
    pub fn len_fact(&mut self, result: TermId, op: Op, other: TermId, plus: i64) {
        let l = self.len_term(result);
        let rhs = if plus == 0 {
            other
        } else {
            let c = self.const_term(Value::int(plus));
            self.exact_prim(Op::Add, vec![other, c])
        };
        let g = self.term(Term::Prim(op, vec![l, rhs]), self.d_bool.clone());
        self.learn(g, true, true);
    }

    /// A template whose body says whether one element is a member of `want`.
    pub(crate) fn all_members(&mut self, coll: TermId, elem: &Rc<Desc>, want: &Rc<Desc>, span: Span) -> R<Tri> {
        let tpl = self.templates.len();
        self.templates.push(Template { name: "all".into(), params: vec![elem.clone()], body: None, result: self.d_bool.clone(), captured: vec![] });
        let p = self.term(Term::Param(tpl, 0), elem.clone());
        let av = self.mk_res(p, elem.clone(), span)?;
        self.building.push(tpl);
        let m = self.mark();
        let r = self.test_member(&av, want, span);
        self.reset(m);
        self.building.pop();
        match r?.0 {
            Tri::Yes => Ok(Tri::Yes),
            Tri::No => {
                // no element can be one: only the empty rest fits
                let (l, n) = (self.len_term(coll), self.const_term(Value::int(0)));
                Ok(Tri::Test(self.term(Term::Prim(Op::Eq, vec![l, n]), self.d_bool.clone())))
            }
            Tri::Test(t) => {
                self.templates[tpl].body = Some(t);
                let captured = self.captured(tpl, t);
                self.templates[tpl].captured = captured.clone();
                let mut ts = vec![coll];
                ts.extend(captured);
                Ok(Tri::Test(self.term(Term::Each(EachKind::All, tpl, ts), self.d_bool.clone())))
            }
        }
    }

    /// Fix what the facts of the current branch say about a value, before leaving the branch.
    pub fn settle(&mut self, a: &AV) -> AV {
        match a {
            AV::Res(r, d) if matches!(**d, Desc::Rational | Desc::Range { .. }) => AV::Res(*r, self.sharpen(*r, d)),
            AV::PMap(pm) => {
                let entries = pm.entries.iter().map(|(k, v)| (k.clone(), self.settle(v))).collect();
                AV::PMap(Rc::new(PMapV { entries, rest: pm.rest.clone() }))
            }
            AV::PTag(k, p) => AV::PTag(k.clone(), Rc::new(self.settle(p))),
            _ => a.clone(),
        }
    }

    pub(crate) fn to_pmap(a: &AV) -> Option<Rc<PMapV>> {
        match a {
            AV::PMap(p) => Some(p.clone()),
            AV::Known(Value::Map(m)) => Some(Rc::new(PMapV {
                entries: m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect(),
                rest: None,
            })),
            _ => None,
        }
    }
    pub(crate) fn to_ptag(a: &AV) -> Option<(Rc<TagDef>, AV)> {
        match a {
            AV::PTag(k, p) => Some((k.clone(), (**p).clone())),
            AV::Known(Value::Tag(k, Some(p))) => Some((k.clone(), AV::Known((**p).clone()))),
            _ => None,
        }
    }

    /// The interval and wholeness of an exact value of type `d`.
    pub fn desc_iv(&mut self, d: &Rc<Desc>, span: Span) -> R<(crate::facts::Iv, bool)> {
        if let Desc::Range { lo, hi, whole } = &**d {
            return Ok((crate::facts::Iv { lo: lo.clone(), hi: hi.clone() }, *whole));
        }
        let m = self.mark();
        self.next_sym += 1;
        let sym = self.term(Term::Sym(self.next_sym), d.clone());
        let saved = std::mem::replace(&mut self.local_type_facts, true);
        let r = self.mk_res(sym, d.clone(), span);
        self.local_type_facts = saved;
        let out = match r? {
            AV::Known(Value::Num(n)) => (crate::facts::Iv::point(&n), is_whole(&n)),
            _ => (self.interval(sym, true), self.whole(sym, true)),
        };
        self.reset(m);
        Ok(out)
    }

    pub(crate) fn join_desc(&mut self, a: &AV, b: &AV, span: Span) -> R<Rc<Desc>> {
        let (da, db) = (self.static_type_plain(a), self.static_type_plain(b));
        self.join_descs(da, db, span)
    }

    pub(crate) fn join_descs(&mut self, da: Rc<Desc>, db: Rc<Desc>, span: Span) -> R<Rc<Desc>> {
        if da == db {
            return Ok(da);
        }
        if num_kind(&da) == Some(NumKind::Exact) && num_kind(&db) == Some(NumKind::Exact) {
            let (ia, wa) = self.desc_iv(&da, span)?;
            let (ib, wb) = self.desc_iv(&db, span)?;
            let h = ia.hull(&ib);
            return Ok(range(h.lo, h.hi, wa && wb));
        }
        Ok(union_of(vec![da, db]))
    }
    /// The type an abstract value carries, without consulting facts.
    pub(crate) fn static_type_plain(&mut self, a: &AV) -> Rc<Desc> {
        match a {
            AV::Res(_, d) => d.clone(),
            AV::Known(Value::Num(n)) => range(Some(n.clone()), Some(n.clone()), is_whole(n)),
            _ => self.static_type(a),
        }
    }

    /// `join(r, a1, a2)` of spec 8.2. Both sides are already settled.
    pub fn join(&mut self, c: TermId, a: &AV, b: &AV, span: Span) -> R<AV> {
        if let Some(k) = self.term_const_bool(c) {
            return Ok(if k { a.clone() } else { b.clone() });
        }
        // a number written plainly, beside a float, is that float
        let float_of = |cx: &mut Self, v: &AV| match v {
            AV::Known(Value::F64(_)) => Some(NumKind::F64),
            AV::Known(Value::F32(_)) => Some(NumKind::F32),
            AV::Res(_, d) => num_kind(d).filter(|k| matches!(k, NumKind::F64 | NumKind::F32)),
            _ => {
                let _ = cx;
                None
            }
        };
        let (a, b) = match (float_of(self, a), float_of(self, b)) {
            (Some(k), None) if matches!(b, AV::Known(Value::Num(_))) => (a.clone(), self.float_const(b, k, span)?),
            (None, Some(k)) if matches!(a, AV::Known(Value::Num(_))) => (self.float_const(a, k, span)?, b.clone()),
            _ => (a.clone(), b.clone()),
        };
        let (a, b) = (&a, &b);
        match (a, b) {
            (AV::Never, _) => return Ok(b.clone()),
            (_, AV::Never) => return Ok(a.clone()),
            (AV::Known(x), AV::Known(y)) if x == y => return Ok(a.clone()),
            (AV::Res(x, dx), AV::Res(y, dy)) if x == y => {
                return Ok(if dx == dy { a.clone() } else { AV::Res(*x, self.join_desc(a, b, span)?) })
            }
            _ => {}
        }
        // a known value with no run-time form (an exact fraction, a unit, a type, a function)
        // cannot be selected at run time: the two sides stay a choice, and whatever uses
        // the value is evaluated once per side
        let formless = |cx: &mut Cx, v: &AV| match v {
            AV::Known(Value::Num(n)) => !is_whole(n),
            AV::Known(x) if !Cx::is_scalar(x) => {
                if cx.alt_enums.iter().any(|e| e.alts.iter().any(|al| &al.1 == x)) {
                    return false;
                }
                // a function or a type that no named set holds stays a choice: it is
                // stored only if something has to keep it
                if crate::types::static_only(x) {
                    return true;
                }
                cx.quiet += 1;
                let bad = match cx.materialize(v, span) {
                    Ok(t) => {
                        let d = cx.term_desc[t as usize].clone();
                        cx.repr_of(&d, span).is_err()
                    }
                    Err(_) => true,
                };
                cx.quiet -= 1;
                bad
            }
            _ => false,
        };
        if formless(self, a) || formless(self, b) {
            return Ok(AV::Choice(c, Rc::new(a.clone()), Rc::new(b.clone())));
        }
        // Both sides are members of one named closed set, however they were chosen: the
        // result is one value of that set. What follows is then worked out once per
        // member, whichever conditions led to it, instead of once per path through them.
        fn members(cx: &Cx, v: &AV) -> bool {
            match v {
                AV::Known(x) => !Cx::is_scalar(x) && cx.alt_enums.iter().any(|e| e.alts.iter().any(|al| &al.1 == x)),
                AV::Choice(_, x, y) => members(cx, x) && members(cx, y),
                _ => false,
            }
        }
        if members(self, a) && members(self, b) {
            if let (Ok(ta), Ok(tb)) = (self.materialize(a, span), self.materialize(b, span)) {
                if self.term_desc[ta as usize] == self.term_desc[tb as usize] {
                    let d = self.term_desc[ta as usize].clone();
                    let s = self.select(c, ta, tb, d.clone());
                    return self.mk_res(s, d, span);
                }
            }
        }
        if let (Some(p), Some(q)) = (Self::to_pmap(a), Self::to_pmap(b)) {
            if p.rest.is_none() && q.rest.is_none() && p.entries.keys().eq(q.entries.keys()) {
                let mut entries = BTreeMap::new();
                for ((k, x), (_, y)) in p.entries.iter().zip(q.entries.iter()) {
                    entries.insert(k.clone(), self.join(c, x, y, span)?);
                }
                return Ok(AV::PMap(Rc::new(PMapV { entries, rest: None })));
            }
        }
        if let (Some((k, x)), Some((l, y))) = (Self::to_ptag(a), Self::to_ptag(b)) {
            if k.id == l.id {
                return Ok(AV::PTag(k, Rc::new(self.join(c, &x, &y, span)?)));
            }
        }
        let scalarish = |v: &AV| matches!(v, AV::Res(..)) || matches!(v, AV::Known(x) if Cx::is_scalar(x));
        // tagged values of different tags, and tags mixed with scalars, join as one union-typed term
        let taggy = |v: &AV| scalarish(v) || Self::to_ptag(v).is_some();
        // a tagged value that has no run-time form (it holds something compile-time only)
        // stays a choice between the two sides
        let has_form = |cx: &mut Cx, v: &AV| Self::to_ptag(v).is_none() || {
            let st = cx.static_type(v);
            cx.quiet += 1;
            let ok = cx.repr_of(&st, span).is_ok();
            cx.quiet -= 1;
            ok
        };
        if taggy(a) && taggy(b) && has_form(self, a) && has_form(self, b) {
            if let (Ok(ta), Ok(tb)) = (self.materialize(a, span), self.materialize(b, span)) {
                // a built value has the type it was materialized at
                let side = |cx: &mut Cx, v: &AV, t: TermId| match v {
                    AV::Res(..) | AV::Known(Value::Num(_)) => cx.static_type_plain(v),
                    _ => cx.term_desc[t as usize].clone(),
                };
                let (da, db) = (side(self, a, ta), side(self, b, tb));
                let d = self.join_descs(da, db, span)?;
                let s = self.select(c, ta, tb, d.clone());
                return if matches!(*d, Desc::Union(_) | Desc::Range { .. }) || !matches!(*d, Desc::Tag(..)) {
                    Ok(AV::Res(s, d))
                } else {
                    self.mk_res(s, d, span)
                };
            }
        }
        Ok(AV::Choice(c, Rc::new(a.clone()), Rc::new(b.clone())))
    }

    // ------------------------------------------------------------ obligations

    pub fn obligation(&mut self, a: &AV, d: &Rc<Desc>, span: Span) -> R<()> {
        let target = match &**d {
            Desc::Events(_) | Desc::Kept(..) | Desc::Source(..) if !self.in_export_head => {
                return err("E-PORT-TYPE", span, "`Events`, `Kept` and `Source` may only be the set of a field of an exported struct");
            }
            Desc::Events(t) => Rc::new(Desc::VecT(vec![], Some(t.clone()))),
            Desc::Kept(t, _) => t.clone(),
            Desc::Source(..) => {
                return if matches!(a, AV::Source(_)) { Ok(()) } else { err("E-UNPROVEN", span, "expected a source") }
            }
            _ => d.clone(),
        };
        match self.holds(a, &target, span)? {
            V3::Yes => Ok(()),
            V3::No => {
                let st = self.static_type(a);
                let (st, target) = (self.type_text(&st), self.type_text(&target));
                err("E-REFUTED", span, format!("this does not fit: it is `{st}`, and nothing of that is in `{target}`"))
            }
            V3::Unknown => {
                let st = self.static_type(a);
                let facts = self.describe_facts(a);
                let (st, target) = (self.type_text(&st), self.type_text(&target));
                err(
                    "E-UNPROVEN",
                    span,
                    format!("this does not fit: it is known to be in `{st}`, which is not inside `{target}`{facts}. Narrow it with `match` first"),
                )
            }
        }
    }

    pub(crate) fn describe_facts(&self, a: &AV) -> String {
        let AV::Res(t, _) = a else { return String::new() };
        let l = self.lin(*t);
        let mut out = Vec::new();
        for atom in l.0.keys() {
            let iv = self.interval(*atom, true);
            let s = |b: &Option<Rat>| b.as_ref().map(|r| Value::Num(r.clone()).to_string());
            if iv.lo.is_some() || iv.hi.is_some() {
                out.push(format!(
                    "{} in [{}, {}]",
                    self.describe_term(*atom),
                    s(&iv.lo).unwrap_or("-inf".into()),
                    s(&iv.hi).unwrap_or("+inf".into())
                ));
            }
        }
        let name = self.describe_term(*t);
        for f in self.gfacts.iter().chain(self.lfacts.iter()) {
            match f {
                Fact::Tag(x, k, b) if x == t => {
                    let k = match k {
                        TagKey::User(id) => self.tags[*id].name.clone(),
                        other => format!("{other:?}"),
                    };
                    out.push(format!("{name} {} tagged {k}", if *b { "is" } else { "is not" }));
                }
                Fact::Key(x, k, b) if x == t => out.push(format!("{name} {} the key {k}", if *b { "has" } else { "lacks" })),
                Fact::Whole(x) if x == t => out.push(format!("{name} is whole")),
                Fact::Apart(Some(x), None, c) if x == t => out.push(format!("{name} != {}", Value::Num(c.clone()))),
                Fact::Truth(x, b) if x == t => out.push(format!("{name} is {b}")),
                _ => {}
            }
        }
        if out.is_empty() {
            String::new()
        } else {
            format!("; facts in scope: {}", out.join(", "))
        }
    }

    pub fn describe_term(&self, t: TermId) -> String {
        match &self.terms[t as usize] {
            Term::Port(i) => self.ports.get(*i).map(|p| p.name.clone()).unwrap_or_else(|| format!("port{i}")),
            Term::Param(_, i) => format!("input {i}"),
            Term::Const(v) => v.to_string(),
            Term::Prim(op, a) => {
                format!("{:?}({})", op, a.iter().map(|x| self.describe_term(*x)).collect::<Vec<_>>().join(", ")).to_lowercase()
            }
            Term::Field(r, k) => format!("{} -> {}", self.describe_term(*r), k),
            Term::Payload(r) | Term::Cast(r) => self.describe_term(*r),
            other => format!("{other:?}").chars().take(40).collect(),
        }
    }

    // ------------------------------------------------------------ names

    pub fn is_bound(&self, name: &str, env: &Env) -> bool {
        let mut cur = Some(env.clone());
        while let Some(s) = cur {
            if s.vars.borrow().contains_key(name) {
                return true;
            }
            if let ScopeKind::Opened(v) = &s.kind {
                if Self::has_static_key(v, name) {
                    return true;
                }
            }
            cur = s.parent.clone();
        }
        matches!(name, "Failure" | "here")
    }

    pub(crate) fn has_static_key(v: &AV, name: &str) -> bool {
        let k = Value::kw(name);
        match v {
            AV::Known(Value::Map(m)) => m.contains_key(&k),
            AV::Known(Value::Tag(_, Some(p))) => matches!(&**p, Value::Map(m) if m.contains_key(&k)),
            AV::PMap(pm) => pm.entries.contains_key(&k),
            AV::PTag(_, p) => Self::has_static_key(p, name),
            AV::Res(_, d) => matches!(&**d, Desc::MapT(mt) if matches!(mt.entries.get(&k), Some((true, _)))),
            _ => false,
        }
    }

    pub fn lookup(&mut self, name: &str, env: &Env, span: Span) -> R<AV> {
        let mut opened: Option<AV> = None;
        let mut bound: Option<AV> = None;
        let mut cur = Some(env.clone());
        while let Some(s) = cur {
            if bound.is_none() {
                let slot = s.vars.borrow().get(name).cloned();
                match slot {
                    Some(Slot::Val(v)) => bound = Some(v),
                    Some(Slot::Lazy(l, idx)) => {
                        l.used.set(true);
                        bound = Some(self.force(&l, idx, &s, span)?)
                    }
                    None => {}
                }
            }
            if bound.is_some() {
                break;
            }
            // the nearest meaning wins: a name of the value sent to a body, before
            // anything outside the body
            if let ScopeKind::Opened(v) = &s.kind {
                if Self::has_static_key(v, name) {
                    opened = Some(self.apply_kw(name, v.clone(), span)?);
                    break;
                }
            }
            cur = s.parent.clone();
        }
        match (opened, bound) {
            (Some(o), _) => Ok(o),
            (None, Some(b)) => Ok(b),
            (None, None) => match name {
                "Failure" => Ok(AV::Known(Value::Type(self.failure_desc()))),
                "here" => {
                    let s = match self.call_sites.last() {
                        Some(s) => *s,
                        None => self.site(span),
                    };
                    Ok(AV::Known(Value::Site(s)))
                }
                _ => err("E-UNKNOWN-NAME", span, format!("unknown name `{name}`")),
            },
        }
    }

    pub(crate) fn force(&mut self, l: &Rc<LazyStmt>, idx: Option<usize>, scope: &Env, span: Span) -> R<AV> {
        let done = match &*l.state.borrow() {
            LazyState::Done(v) => Some(v.clone()),
            LazyState::Busy => return err("E-CYCLE", span, "this value depends on itself"),
            LazyState::Todo => None,
        };
        let av = match done {
            Some(v) => v,
            None => {
                *l.state.borrow_mut() = LazyState::Busy;
                let def = l.fn_def.borrow().clone();
                let av = match &def {
                    Some(def) => AV::Known(Value::Fn(Rc::new(Closure {
                        def: def.clone(),
                        env: scope.clone(),
                        supplied: vec![None; def.params.len()],
                        key: Default::default(),
                    }))),
                    None => {
                        let ops = &l.stmt.operands;
                        let mut v = match Self::struct_literal(&ops[0]) {
                            Some((m, conds)) if ops.len() == 1 => self.eval_struct(m, conds, scope, Some(l.stmt.clone()))?,
                            _ => self.eval(&ops[0], scope)?,
                        };
                        for (i, s) in ops[1..].iter().enumerate() {
                            v = self.eval_step(s, v, scope, Some(&ops[i]))?;
                        }
                        v
                    }
                };
                *l.state.borrow_mut() = LazyState::Done(av.clone());
                if let (Some(_), AV::Known(Value::Fn(c))) = (&def, &av) {
                    self.check_def(c)?;
                }
                av
            }
        };
        match idx {
            None => Ok(av),
            Some(i) => self.index_known(&av, i, l.stmt.span),
        }
    }

    pub(crate) fn index_known(&mut self, av: &AV, i: usize, span: Span) -> R<AV> {
        let k = Value::int(i as i64);
        match av {
            AV::Known(Value::Map(m)) => m.get(&k).cloned().map(AV::Known),
            AV::PMap(pm) => pm.entries.get(&k).cloned(),
            _ => None,
        }
        .ok_or_else(|| Stop::Diag(Diag { code: "E-INDEX-UNPROVEN", msg: format!("the value has no position {i} to name"), span }))
    }

    /// Inputs a head introduces (spec 4.3).
    pub(crate) fn introduced(&self, head: &Expr, env: &Env) -> Option<(Shape, Vec<Param>)> {
        // Names written in parentheses before `->` are inputs, whatever else has that name:
        // `(a, b) -> ...`. A bare name is an input only if nothing binds it, so that
        // `value -> f` sends a value on.
        let mut head = head;
        let mut listed = false;
        while let ExprKind::Comp { stmts, value } = &head.kind {
            if !stmts.is_empty() {
                break;
            }
            head = value;
            listed = true;
        }
        let unbound = |n: &str| (listed || !self.is_bound(n, env)) && !graph_syntax::RESERVED.contains(&n);
        let one = |e: &Expr| -> Option<Param> {
            match &e.kind {
                ExprKind::Name(n) if unbound(n) => Some(Param { name: n.clone(), ty: None, span: e.span }),
                ExprKind::Ascribe(x, t) => match &x.kind {
                    ExprKind::Name(n) if unbound(n) => Some(Param { name: n.clone(), ty: Some(t.clone()), span: x.span }),
                    _ => None,
                },
                _ => None,
            }
        };
        match &head.kind {
            ExprKind::Name(_) | ExprKind::Ascribe(..) => one(head).map(|p| (Shape::Single, vec![p])),
            ExprKind::Vector { elems, rest: None } => {
                let ps: Vec<Param> = elems.iter().filter_map(one).collect();
                // a tuple that holds anything but names is a value being sent on
                (!ps.is_empty() && (!listed || ps.len() == elems.len())).then_some((Shape::Positional, ps))
            }
            ExprKind::Map { entries, rest: None } => {
                let ps: Vec<Param> = entries
                    .iter()
                    .filter_map(|e| match e {
                        Entry::Typed { name, ty } if unbound(&name.name) => {
                            Some(Param { name: name.name.clone(), ty: Some(ty.clone()), span: name.span })
                        }
                        _ => None,
                    })
                    .collect();
                (!ps.is_empty()).then_some((Shape::Named, ps))
            }
            _ => None,
        }
    }

    pub(crate) fn make_def(&mut self, head: &Expr, steps: &[Expr], env: &Env, name: Option<String>, memo: bool) -> Option<Rc<FnDef>> {
        // a function is inputs sent into something; names alone are a value
        if steps.is_empty() {
            return None;
        }
        let (shape, params) = self.introduced(head, env)?;
        self.next_fn += 1;
        Some(Rc::new(FnDef {
            id: self.next_fn,
            name,
            shape,
            params,
            kind: FnKind::Pipeline { head: head.clone(), steps: steps.to_vec() },
            recursive: Cell::new(false),
            memo,
            span: head.span,
            template: Cell::new(None),
            applied: Cell::new(false),
        }))
    }

    /// Declare the statements of a scope: binders, functions and the cycle rule (spec 4.2).
    pub fn declare(&mut self, stmts: &[Rc<Stmt>], scope: &Env) -> R<Vec<Rc<LazyStmt>>> {
        // a map with placeholders bound to a name declares a type (see `as_constructor`)
        let siblings: Vec<String> = stmts.iter().flat_map(|s| s.binder.names().into_iter().map(|n| n.name.clone())).collect();
        let unbound = |n: &str| {
            !self.is_bound(n, scope) && !siblings.iter().any(|s| s == n) && !graph_syntax::RESERVED.contains(&n) && !n.starts_with(graph_syntax::HOLE_PREFIX)
        };
        let mut expanded: Vec<Rc<Stmt>> = Vec::new();
        for st in stmts {
            match graph_syntax::as_constructor(st, &unbound) {
                Some(more) => expanded.extend(more),
                None => expanded.push(st.clone()),
            }
        }
        let stmts = &expanded[..];
        let mut lazies = Vec::new();
        for st in stmts {
            let lazy = Rc::new(LazyStmt { stmt: st.clone(), state: RefCell::new(LazyState::Todo), fn_def: RefCell::new(None), used: Cell::new(false), key: Default::default() });
            let names = st.binder.names();
            for (i, n) in names.iter().enumerate() {
                if graph_syntax::RESERVED.contains(&n.name.as_str()) {
                    return err("E-SYNTAX", n.span, format!("`{}` is a reserved word", n.name));
                }
                if scope.vars.borrow().contains_key(&n.name) {
                    return err("E-REBOUND", n.span, format!("`{}` is already bound here; a name is bound once in a scope", n.name));
                }
                let idx = matches!(st.binder, graph_syntax::Binder::Vec(_)).then_some(i);
                scope.vars.borrow_mut().insert(n.name.clone(), Slot::Lazy(lazy.clone(), idx));
            }
            lazies.push(lazy);
        }
        for l in &lazies {
            if let graph_syntax::Binder::Name(n) = &l.stmt.binder {
                let memo = l.stmt.attrs.iter().any(|a| a.name == "memo");
                let def = self.make_def(&l.stmt.operands[0], &l.stmt.operands[1..], scope, Some(n.name.clone()), memo);
                *l.fn_def.borrow_mut() = def;
            }
        }
        // dependency graph among the statements of this scope
        let n = lazies.len();
        let mut deps: Vec<Vec<usize>> = vec![vec![]; n];
        for (i, l) in lazies.iter().enumerate() {
            let mut names = Vec::new();
            l.stmt.operands.iter().for_each(|e| mentioned_names(e, &mut names));
            // Names the statement binds inside itself (inputs, names in a block, names in a
            // pattern) are not the statements of this scope that share those names.
            let mut inner = Vec::new();
            l.stmt.operands.iter().for_each(|e| graph_syntax::inner_names(e, &mut inner));
            names.retain(|n| !inner.contains(n));
            // A name that a record inside the statement gives to a field is that field
            // where the record is opened, not the statement's own binding of the same
            // name: `(x, y) = (x = 1, y = 2) -> (x * 2, y * 2)` does not depend on itself.
            // (A real dependence on itself is still found when the value is computed.)
            let mut keys = Vec::new();
            l.stmt.operands.iter().for_each(|e| graph_syntax::record_keys(e, &mut keys));
            let own: Vec<&str> = l.stmt.binder.names().iter().map(|n| n.name.as_str()).collect();
            names.retain(|n| !(own.contains(&n.as_str()) && keys.contains(n)));
            // What a declared type holds under its keywords is stored there, not called:
            // a type whose functions build values of the type is not a recursion.
            if l.stmt.binder.names()[0].name.starts_with("__make_") {
                if let Some(ExprKind::Comp { value, .. }) = l.stmt.operands.get(1).map(|e| &e.kind) {
                    if let ExprKind::Map { entries, .. } = &value.kind {
                        for en in entries {
                            if let Entry::Kw { value, .. } = en {
                                if let ExprKind::Name(held) = &value.kind {
                                    if let Some(at) = names.iter().position(|x| x == held) {
                                        names.remove(at);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (j, m) in lazies.iter().enumerate() {
                if m.stmt.binder.names().iter().any(|b| names.contains(&b.name)) {
                    deps[i].push(j);
                }
            }
        }
        for i in 0..n {
            let mut seen = vec![false; n];
            let mut stack = deps[i].clone();
            let mut on_cycle = false;
            while let Some(j) = stack.pop() {
                if j == i {
                    on_cycle = true;
                    break;
                }
                if !std::mem::replace(&mut seen[j], true) {
                    stack.extend(deps[j].iter().copied());
                }
            }
            if on_cycle {
                match &*lazies[i].fn_def.borrow() {
                    Some(d) => d.recursive.set(true),
                    // a struct may include itself; it is declared when it is first read
                    None if lazies[i].stmt.operands.len() == 1 && Self::struct_literal(&lazies[i].stmt.operands[0]).is_some() => {}
                    None => return err("E-CYCLE", lazies[i].stmt.span, "this value depends on itself; only a struct with fields not yet known may include itself"),
                }
            }
        }
        Ok(lazies)
    }

    pub fn force_all(&mut self, lazies: &[Rc<LazyStmt>], scope: &Env) -> R<()> {
        for l in lazies {
            self.force(l, None, scope, l.stmt.span)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ terms

    pub(crate) fn is_boolean(&mut self, v: &AV) -> bool {
        match v {
            AV::Known(x) => self.as_bool(x).is_some(),
            AV::Res(_, d) => *d == self.d_bool,
            _ => false,
        }
    }

    /// One side of `|` or `&` as a set: a set is itself, any other value is the set of
    /// just that value.
    pub fn set_of(&mut self, v: AV, span: Span) -> R<Rc<Desc>> {
        match (self.to_type(&v, span), &v) {
            (Ok(d), _) => Ok(d),
            (Err(Stop::Diag(d)), AV::Known(x)) if d.code == "E-NOT-A-TYPE" => Ok(single(x.clone())),
            (Err(other), _) => Err(other),
        }
    }

    pub fn eval_type(&mut self, e: &Expr, env: &Env) -> R<Rc<Desc>> {
        let v = self.eval(e, env)?;
        self.to_type(&v, e.span)
    }

    pub fn to_type(&mut self, v: &AV, span: Span) -> R<Rc<Desc>> {
        match v {
            AV::Known(v) => self.lift(v, span),
            AV::PTag(..) | AV::PMap(_) | AV::Res(..) | AV::Choice(..) | AV::Source(_) | AV::Never => {
                err("E-NOT-A-TYPE", span, "this is a run-time value, not a type")
            }
        }
    }

    pub(crate) fn builtin(&mut self, b: Builtin, args: Vec<AV>, span: Span) -> R<AV> {
        if crate::prelude::takes_one(b) && args.len() == 1 {
            let v = args.into_iter().next().unwrap();
            return self.apply(&AV::Known(Value::Builtin(b)), v, span, None);
        }
        let v = self.vector_of(args);
        self.apply(&AV::Known(Value::Builtin(b)), v, span, None)
    }

    pub fn vector_of(&mut self, items: Vec<AV>) -> AV {
        if items.iter().all(|a| matches!(a, AV::Known(_))) {
            AV::Known(Value::vector(
                items
                    .into_iter()
                    .map(|a| match a {
                        AV::Known(v) => v,
                        _ => unreachable!(),
                    })
                    .collect(),
            ))
        } else {
            AV::PMap(Rc::new(PMapV {
                entries: items.into_iter().enumerate().map(|(i, a)| (Value::int(i as i64), a)).collect(),
                rest: None,
            }))
        }
    }

    pub fn eval(&mut self, e: &Expr, env: &Env) -> R<AV> {
        let span = e.span;
        match &e.kind {
            ExprKind::Name(n) => self.lookup(n, env, span),
            ExprKind::Num(r) => Ok(AV::Known(Value::Num(r.clone()))),
            ExprKind::F64(f) => Ok(AV::Known(Value::F64(*f))),
            ExprKind::F32(f) => Ok(AV::Known(Value::F32(*f))),
            ExprKind::Str(s) => Ok(AV::Known(Value::str(s))),
            ExprKind::Keyword(k) => Ok(AV::Known(Value::kw(k))),
            ExprKind::Vector { elems, rest } => self.eval_vector(elems, rest.as_ref(), env, span),
            ExprKind::Map { entries, rest } => {
                if crate::structs::plain_fields(entries).is_some() {
                    return self.eval_struct(e, &[], env, None);
                }
                self.eval_map(entries, rest.as_ref(), env, span)
            }
            ExprKind::Comp { stmts, value } => {
                if stmts.is_empty() {
                    return self.eval(value, env);
                }
                let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
                self.eval_comp(stmts, value, &scope)
            }
            ExprKind::Cases(arms) => {
                self.next_fn += 1;
                let def = Rc::new(FnDef {
                    id: self.next_fn,
                    name: None,
                    shape: Shape::Single,
                    params: vec![Param { name: "_".into(), ty: None, span }],
                    kind: FnKind::Cases(arms.clone()),
                    recursive: Cell::new(false),
                    memo: false,
                    span,
                    template: Cell::new(None),
                    applied: Cell::new(false),
                });
                Ok(AV::Known(Value::Fn(Rc::new(Closure { def, env: env.clone(), supplied: vec![None], key: Default::default() }))))
            }
            ExprKind::Pipeline(ops) => {
                // `{ ..., ..base }.field`
                if let [lit, key] = ops.as_slice() {
                    if let (ExprKind::Map { entries, rest: Some(r) }, ExprKind::Keyword(k)) = (&lit.kind, &key.kind) {
                        if !matches!(r.kind, ExprKind::Any) && crate::structs::plain_fields(entries).is_some() {
                            return self.include_then_read(lit, k, env);
                        }
                    }
                }
                if let Some(def) = self.make_def(&ops[0], &ops[1..], env, None, false) {
                    let n = def.params.len();
                    return Ok(AV::Known(Value::Fn(Rc::new(Closure { def, env: env.clone(), supplied: vec![None; n], key: Default::default() }))));
                }
                let mut v = self.eval(&ops[0], env)?;
                for (i, s) in ops[1..].iter().enumerate() {
                    v = self.eval_step(s, v, env, Some(&ops[i]))?;
                }
                Ok(v)
            }
            ExprKind::If(c, a, b) => {
                let cv = self.eval(c, env)?;
                self.eval_if(cv, c.span, |cx| cx.eval(a, env), |cx| cx.eval(b, env), span)
            }
            ExprKind::Unary(op, x) => {
                let v = self.eval(x, env)?;
                match op {
                    UnOp::Neg => self.builtin(Builtin::Neg, vec![v], span),
                    UnOp::Not => self.builtin(Builtin::Not, vec![v], span),
                    UnOp::Static => match v {
                        AV::Known(_) => Ok(v),
                        _ => err("E-NOT-STATIC", span, "`static` requires a value known at compile time"),
                    },
                }
            }
            ExprKind::Binary(op, a, b) => {
                match op {
                    BinOp::And => {
                        let av = self.eval(a, env)?;
                        let f = self.known_bool(false);
                        return self.eval_if(av, a.span, |cx| cx.eval(b, env), |_| Ok(f), span);
                    }
                    BinOp::Or => {
                        let av = self.eval(a, env)?;
                        let t = self.known_bool(true);
                        return self.eval_if(av, a.span, |_| Ok(t), |cx| cx.eval(b, env), span);
                    }
                    BinOp::Both => {
                        // `a & b` of two Bools is "and"
                        let av = self.eval(a, env)?;
                        if self.is_boolean(&av) {
                            let f = self.known_bool(false);
                            return self.eval_if(av, a.span, |cx| cx.eval(b, env), |_| Ok(f), span);
                        }
                        // `A & B` of predicates: what passes both. `B` is a set, or any
                        // function to `Bool`.
                        let da = self.set_of(av, a.span)?;
                        let pv = self.eval(b, env)?;
                        return match pv {
                            AV::Known(p) if p.is_function() || matches!(p, Value::Type(_)) => {
                                Ok(AV::Known(Value::Type(Rc::new(Desc::Refine(da, p)))))
                            }
                            AV::Known(v) => {
                                let inside = self.member(&v, &da, span)?;
                                Ok(AV::Known(Value::Type(if inside { single(v) } else { Rc::new(Desc::Never) })))
                            }
                            _ => err("E-NOT-A-TYPE", b.span, "the right of `&` is a predicate known when the program is compiled"),
                        };
                    }
                    BinOp::Union => {
                        // `a | b` is the set of both. A side that is a set is that set; a
                        // side that is any other value is the set of just that value.
                        // of two Bools it is "or"
                        let av = self.eval(a, env)?;
                        if self.is_boolean(&av) {
                            let t = self.known_bool(true);
                            return self.eval_if(av, a.span, |_| Ok(t), |cx| cx.eval(b, env), span);
                        }
                        let bv = self.eval(b, env)?;
                        let (da, db) = (self.set_of(av, a.span)?, self.set_of(bv, b.span)?);
                        return Ok(AV::Known(Value::Type(union_of(vec![da, db]))));
                    }
                    _ => {}
                }
                let (av, bv) = (self.eval(a, env)?, self.eval(b, env)?);
                match op {
                    BinOp::Add => self.builtin(Builtin::Add, vec![av, bv], span),
                    BinOp::Sub => self.builtin(Builtin::Sub, vec![av, bv], span),
                    BinOp::Mul => self.builtin(Builtin::Mul, vec![av, bv], span),
                    BinOp::Div => self.builtin(Builtin::Div, vec![av, bv], span),
                    BinOp::Rem => self.builtin(Builtin::Rem, vec![av, bv], span),
                    BinOp::Eq => self.builtin(Builtin::Eq, vec![av, bv], span),
                    BinOp::Ne => {
                        let r = self.builtin(Builtin::Eq, vec![av, bv], span)?;
                        self.builtin(Builtin::Not, vec![r], span)
                    }
                    BinOp::Lt => self.builtin(Builtin::Lt, vec![av, bv], span),
                    BinOp::Le => self.builtin(Builtin::Le, vec![av, bv], span),
                    BinOp::Gt => self.builtin(Builtin::Lt, vec![bv, av], span),
                    BinOp::Ge => self.builtin(Builtin::Le, vec![bv, av], span),
                    _ => unreachable!(),
                }
            }
            ExprKind::Question(x) => {
                let v = self.eval(x, env)?;
                self.question(v, span)
            }
            ExprKind::Bang(x) => {
                let v = self.eval(x, env)?;
                self.bang(v, span)
            }
            ExprKind::Ascribe(x, t) => {
                if let Some((m, conds)) = Self::struct_literal(e) {
                    return self.eval_struct(m, conds, env, None);
                }
                let v = self.eval(x, env)?;
                let d = self.eval_type(t, env)?;
                // a plain number where a float is asked for is that float
                let v = match (&v, crate::types::num_kind(&d)) {
                    (AV::Known(Value::Num(_)), Some(k @ (crate::types::NumKind::F64 | crate::types::NumKind::F32))) => {
                        let f = self.float_const(&v, k, span)?;
                        // an input checked in the head keeps the float under its name
                        if let ExprKind::Name(n) = &x.kind {
                            let mut vars = env.vars.borrow_mut();
                            if matches!(vars.get(n), Some(Slot::Val(_))) {
                                vars.insert(n.clone(), Slot::Val(f.clone()));
                            }
                        }
                        f
                    }
                    _ => v,
                };
                self.obligation(&v, &d, span)?;
                // A vector with run-time parts, stated to be a list: from here it is that
                // list, with elements of the list's type, and no longer a fixed tuple of
                // differently shaped parts. Its length stays known.
                if let (AV::PMap(pm), Desc::VecT(ps, Some(_))) = (&v, &*d) {
                    if ps.is_empty() && pm.rest.is_none() && as_vector(&pm.entries).is_some() {
                        let n = pm.entries.len() as i64;
                        let mt = self.materialize(&v, span)?;
                        let t = self.term(Term::Cast(mt), d.clone());
                        let (l, c) = (self.len_term(t), self.const_term(Value::int(n)));
                        let g = self.term(Term::Prim(Op::Eq, vec![l, c]), self.d_bool.clone());
                        self.learn(g, true, true);
                        return Ok(AV::Res(t, d));
                    }
                }
                Ok(v)
            }
            ExprKind::Call(f, args) => {
                if let Some(r) = self.special_call(e, env) {
                    return r;
                }
                let fv = self.eval(f, env)?;
                let open = matches!(&f.kind, ExprKind::Name(n) if n == "__open");
                if matches!(fv, AV::Known(Value::Builtin(Builtin::Fold | Builtin::FoldEntries))) && args.len() == 3 {
                    if let ExprKind::Ascribe(_, t) = &args[1].kind {
                        self.fold_acc_ty = Some(self.eval_type(t, env)?);
                    }
                }
                let mut avs = Vec::new();
                for a in args {
                    avs.push(self.eval(a, env)?);
                }
                let (v, lit) = if avs.len() == 1 { (avs.pop().unwrap(), Some(&args[0])) } else { (self.vector_of(avs), None) };
                if let ExprKind::Keyword(k) = &f.kind {
                    self.note_field(k, &v, f.span);
                }
                self.whole_once = open;
                self.apply(&fv, v, span, lit)
            }
            ExprKind::Singleton(x) => match self.eval(x, env)? {
                AV::Known(v) => Ok(AV::Known(Value::Type(single(v)))),
                _ => err("E-NOT-STRUCTURED", span, "a singleton type of a run-time value is not supported"),
            },
            ExprKind::FnType(input, result) => {
                let mut inputs = Vec::new();
                let shape = match &input.kind {
                    ExprKind::Vector { elems, rest: None } => {
                        for el in elems {
                            match &el.kind {
                                ExprKind::Ascribe(n, t) if matches!(n.kind, ExprKind::Name(_)) => {
                                    inputs.push((None, self.eval_type(t, env)?))
                                }
                                _ => inputs.push((None, self.eval_type(el, env)?)),
                            }
                        }
                        Shape::Positional
                    }
                    ExprKind::Map { entries, rest: None } if entries.iter().all(|e| matches!(e, Entry::Typed { .. })) && !entries.is_empty() => {
                        for en in entries {
                            if let Entry::Typed { name, ty } = en {
                                inputs.push((Some(name.name.clone()), self.eval_type(ty, env)?));
                            }
                        }
                        Shape::Named
                    }
                    _ => {
                        inputs.push((None, self.eval_type(input, env)?));
                        Shape::Single
                    }
                };
                // the names of the inputs are in scope in the result (spec 6.5); each stands
                // for an arbitrary member of its type
                let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
                for (name, (_, d)) in fn_type_names(input).into_iter().zip(&inputs) {
                    if let Some(n) = name {
                        if !self.is_bound(&n, env) && Self::residual_ok(d) {
                            self.next_sym += 1;
                            let t = self.term(Term::Sym(self.next_sym), d.clone());
                            let av = self.mk_res(t, d.clone(), span)?;
                            scope.vars.borrow_mut().insert(n, Slot::Val(av));
                        }
                    }
                }
                let result = self.eval_type(result, &scope)?;
                Ok(AV::Known(Value::Type(Rc::new(Desc::FnT { shape, inputs, result }))))
            }
            ExprKind::Where(base, pred) => {
                let b = self.eval_type(base, env)?;
                match self.eval(pred, env)? {
                    AV::Known(p) if p.is_function() => Ok(AV::Known(Value::Type(Rc::new(Desc::Refine(b, p))))),
                    _ => err("E-NOT-APPLICABLE", pred.span, "the predicate of `where` must be a function"),
                }
            }
            ExprKind::TypeKw => Ok(AV::Known(Value::Type(Rc::new(Desc::Type)))),
            ExprKind::Any => Ok(AV::Known(Value::Type(any()))),
            ExprKind::Never => Ok(AV::Known(Value::Type(Rc::new(Desc::Never)))),
            ExprKind::Underscore => err("E-SYNTAX", span, "`_` is only allowed in patterns"),
        }
    }

    /// `{ fields }`, or `{ fields, condition: true }` as the surface notation builds it.
    pub(crate) fn struct_literal(e: &Expr) -> Option<(&Expr, &[Expr])> {
        match &e.kind {
            ExprKind::Map { entries, .. } if crate::structs::plain_fields(entries).is_some() => Some((e, &[])),
            ExprKind::Ascribe(m, c) => match (&m.kind, &c.kind) {
                (ExprKind::Map { entries, rest: None }, ExprKind::Vector { elems, rest: None }) if crate::structs::plain_fields(entries).is_some() => Some((m, elems)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn eval_comp(&mut self, stmts: &[Rc<Stmt>], value: &Expr, scope: &Env) -> R<AV> {
        let lazies = self.declare(stmts, scope)?;
        self.force_all(&lazies, scope)?;
        let r = self.eval(value, scope)?;
        self.unused_bindings(&lazies);
        Ok(r)
    }

    pub fn unused_bindings(&mut self, lazies: &[Rc<LazyStmt>]) {
        for l in lazies {
            if !l.used.get() {
                let n = l.stmt.binder.names()[0];
                if n.name.starts_with("__") {
                    continue;
                }
                self.lint("unused_binding", n.span, format!("`{}` is never used", n.name));
            }
        }
    }

    /// Apply a refinement predicate; nothing inside it is linted.
    pub fn apply_pred(&mut self, p: &Value, v: AV, span: Span) -> R<AV> {
        self.quiet += 1;
        let r = self.apply(&AV::Known(p.clone()), v, span, None);
        self.quiet -= 1;
        r
    }

    pub(crate) fn eval_vector(&mut self, elems: &[Expr], rest: Option<&Expr>, env: &Env, span: Span) -> R<AV> {
        let mut items = Vec::new();
        for e in elems {
            items.push(self.eval(e, env)?);
        }
        let Some(rest) = rest else { return Ok(self.vector_of(items)) };
        let rv = self.eval(rest, env)?;
        match &rv {
            AV::Known(Value::Map(m)) => match as_vector(m) {
                Some(vs) => {
                    items.extend(vs.into_iter().map(|v| AV::Known(v.clone())));
                    Ok(self.vector_of(items))
                }
                None => err("E-NOT-A-MAP", rest.span, "`..` in a list includes a list"),
            },
            AV::PMap(pm) if pm.rest.is_none() && as_vector(&pm.entries).is_some() => {
                items.extend(as_vector(&pm.entries).unwrap().into_iter().cloned());
                Ok(self.vector_of(items))
            }
            AV::Res(r, d) if matches!(**d, Desc::VecT(..)) => {
                let head = self.vector_of(items);
                self.builtin(Builtin::Concat, vec![head, AV::Res(*r, d.clone())], span)
            }
            AV::Known(_) => {
                let rd = self.to_type(&rv, rest.span).map_err(|_| {
                    Stop::Diag(Diag { code: "E-NOT-A-MAP", msg: "`..` needs a vector to spread, or a type".into(), span: rest.span })
                })?;
                let mut ps = Vec::new();
                for (i, it) in items.iter().enumerate() {
                    ps.push(self.to_type(it, elems[i].span)?);
                }
                Ok(AV::Known(Value::Type(Rc::new(Desc::VecT(ps, Some(rd))))))
            }
            _ => err("E-NOT-A-MAP", rest.span, "`..` in a list includes a list"),
        }
    }

    pub(crate) fn eval_map(&mut self, entries: &[Entry], rest: Option<&Expr>, env: &Env, span: Span) -> R<AV> {
        let mut out: BTreeMap<Value, AV> = BTreeMap::new();
        let mut residual: Vec<(AV, AV)> = Vec::new();
        let mut put = |k: Value, v: AV, span: Span| -> R<()> {
            if out.insert(k.clone(), v).is_some() {
                return err("E-DUPLICATE-KEY", span, format!("the key `{k}` is written twice"));
            }
            Ok(())
        };
        for en in entries {
            match en {
                Entry::Kw { key, optional, value, span } => {
                    let v = self.eval(value, env)?;
                    let k = if *optional { Value::OptKw(Rc::from(key.as_str())) } else { Value::kw(key) };
                    put(k, v, *span)?;
                }
                Entry::Typed { name, ty } => {
                    let v = self.lookup(&name.name, env, name.span)?;
                    let d = self.eval_type(ty, env)?;
                    self.obligation(&v, &d, name.span)?;
                    put(Value::kw(&name.name), v, name.span)?;
                }
                Entry::Computed { key, value } => {
                    let k = self.eval(key, env)?;
                    let v = self.eval(value, env)?;
                    match k {
                        AV::Known(kv) => {
                            if matches!(kv, Value::Fn(_)) {
                                return err("E-NOT-APPLICABLE", key.span, "a function cannot be a key");
                            }
                            put(kv, v, key.span)?
                        }
                        other => residual.push((other, v)),
                    }
                }
            }
        }
        if out.keys().any(|k| matches!(k, Value::F64(_) | Value::F32(_))) {
            self.lint("float_key", span, "a float is used as a map key");
        }
        let mut rest_res = None;
        if let Some(r) = rest {
            let mut rv = self.eval(r, env)?;
            // `..` sees through a tag to a map payload (spec 13.1)
            loop {
                rv = match rv {
                    AV::PTag(_, p) => (*p).clone(),
                    AV::Known(Value::Tag(_, Some(p))) => AV::Known((*p).clone()),
                    other => {
                        rv = other;
                        break;
                    }
                };
            }
            match rv {
                AV::Known(Value::Map(m)) => {
                    for (k, v) in m.iter() {
                        out.entry(k.clone()).or_insert_with(|| AV::Known(v.clone()));
                    }
                }
                AV::PMap(pm) => {
                    for (k, v) in &pm.entries {
                        out.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                    rest_res = pm.rest.clone();
                }
                AV::Res(t, d) if matches!(*d, Desc::MapT(_)) => rest_res = Some((t, d)),
                _ => return err("E-NOT-A-MAP", r.span, "`..` includes a struct"),
            }
        }
        if !residual.is_empty() {
            let Some((mut acc, d)) = rest_res.clone() else {
                return err("E-UNSUPPORTED", span, "a key computed at run time needs a run-time map to extend: write `{(k) v ..m}`");
            };
            for (k, v) in out {
                let (kt, vt) = (self.const_term(k), self.materialize(&v, span)?);
                acc = self.term(Term::Prim(Op::Assoc, vec![acc, kt, vt]), d.clone());
            }
            for (k, v) in residual {
                let (kt, vt) = (self.materialize(&k, span)?, self.materialize(&v, span)?);
                acc = self.term(Term::Prim(Op::Assoc, vec![acc, kt, vt]), d.clone());
            }
            return Ok(AV::Res(acc, d));
        }
        if rest_res.is_none() && out.values().all(|v| matches!(v, AV::Known(_))) {
            return Ok(AV::Known(Value::map(
                out.into_iter()
                    .map(|(k, v)| match v {
                        AV::Known(v) => (k, v),
                        _ => unreachable!(),
                    })
                    .collect(),
            )));
        }
        Ok(AV::PMap(Rc::new(PMapV { entries: out, rest: rest_res })))
    }

    pub(crate) fn eval_if(
        &mut self,
        cv: AV,
        cspan: Span,
        a: impl FnOnce(&mut Self) -> R<AV>,
        b: impl FnOnce(&mut Self) -> R<AV>,
        span: Span,
    ) -> R<AV> {
        match cv {
            AV::Known(v) => match self.as_bool(&v) {
                Some(true) => a(self),
                Some(false) => b(self),
                None => err("E-REFUTED", cspan, format!("a condition must be `true` or `false`, not `{v}`")),
            },
            AV::Res(c, d) => {
                if self.include(&d, &self.d_bool.clone(), cspan)? != V3::Yes {
                    return err("E-UNPROVEN", cspan, format!("a condition must be a `Bool`; its type is `{d}`"));
                }
                match self.prove(c) {
                    V3::Yes if !self.contradictory() => {
                        self.lint("constant_condition", cspan, "this condition is always true");
                        return a(self);
                    }
                    V3::No => {
                        self.lint("constant_condition", cspan, "this condition is always false");
                        return b(self);
                    }
                    _ => {}
                }
                let ra = self.in_branch(c, true, a)?;
                let rb = self.in_branch(c, false, b)?;
                self.join(c, &ra, &rb, span)
            }
            _ => err("E-UNPROVEN", cspan, "a condition must be a `Bool`"),
        }
    }

    pub(crate) fn in_branch(&mut self, c: TermId, truth: bool, f: impl FnOnce(&mut Self) -> R<AV>) -> R<AV> {
        let m = self.mark();
        self.learn(c, truth, false);
        if self.contradictory() {
            self.lint("unreachable_code", Span::call_site(), "the facts of this branch are contradictory");
        }
        let pc = if truth { c } else { self.not_term(c) };
        let depth = self.path.len();
        self.path.push(pc);
        let r = f(self).map(|v| self.settle(&v));
        self.path.truncate(depth);
        self.reset(m);
        r
    }

    pub(crate) fn path_cond(&mut self) -> TermId {
        let base = self.frames.last().map(|f| f.path_base).unwrap_or(0);
        let mut acc = self.const_bool(true);
        for c in self.path[base..].to_vec() {
            acc = self.and_term(acc, c);
        }
        acc
    }

    // ------------------------------------------------------------ steps and application

    pub fn eval_step(&mut self, step: &Expr, v: AV, env: &Env, prev: Option<&Expr>) -> R<AV> {
        let span = step.span;
        match &step.kind {
            ExprKind::Question(inner) => {
                let r = self.eval_step(inner, v, env, prev)?;
                self.question(r, span)
            }
            ExprKind::Bang(inner) => {
                let r = self.eval_step(inner, v, env, prev)?;
                self.bang(r, span)
            }
            ExprKind::Ascribe(inner, t) => {
                let r = self.eval_step(inner, v, env, prev)?;
                let d = self.eval_type(t, env)?;
                self.obligation(&r, &d, span)?;
                Ok(r)
            }
            ExprKind::Cases(arms) => {
                // `match n { Int8 => ... n ... }`: inside the arm, `n` is known to fit
                if let (Some(ExprKind::Name(n)), true) = (prev.map(|p| &p.kind), arms.first().is_some_and(|a| a.strict)) {
                    self.subject = Some(n.clone());
                }
                self.eval_cases(arms, env, v, span)
            }
            ExprKind::Comp { stmts, value } => {
                // a body that uses nothing of what flows into it (spec 7.2)
                if let Some(prev) = prev {
                    let (mut left, mut body) = (Vec::new(), Vec::new());
                    mentioned_names(prev, &mut left);
                    mentioned_names(step, &mut body);
                    if !body.iter().any(|n| left.contains(n) || Self::has_static_key(&v, n)) {
                        self.lint("unused_flow", span, "this body uses nothing of the value sent to it");
                    }
                }
                let scope = new_scope(Some(env.clone()), ScopeKind::Opened(v));
                self.eval_comp(stmts, value, &scope)
            }
            _ => {
                if let ExprKind::Keyword(k) = &step.kind {
                    self.note_field(k, &v, step.span);
                }
                let f = self.eval(step, env)?;
                self.apply(&f, v, span, prev)
            }
        }
    }

    pub(crate) fn spread(v: &AV) -> Option<Vec<AV>> {
        match v {
            AV::Known(Value::Map(m)) => as_vector(m).map(|vs| vs.into_iter().map(|x| AV::Known(x.clone())).collect()),
            AV::PMap(pm) if pm.rest.is_none() => as_vector(&pm.entries).map(|vs| vs.into_iter().cloned().collect()),
            _ => None,
        }
    }

    /// `apply(w, V)` of spec 7.3.
    pub fn apply(&mut self, f: &AV, v: AV, span: Span, lit: Option<&Expr>) -> R<AV> {
        match f {
            AV::Known(Value::Fn(c)) => self.apply_closure(c, v, span, lit),
            AV::Known(Value::Ctor(k)) => self.apply_ctor(k, v, span),
            AV::Known(Value::Kw(k)) => self.apply_kw(k, v, span),
            AV::Known(Value::Behaviour(n, d)) => self.apply_behaviour(n, d.as_deref(), v, span),
            // `show` takes one value, whatever its shape
            AV::Known(Value::Builtin(Builtin::Show)) => self.show(&v, span),
            AV::Known(Value::Builtin(b)) => {
                // a function of one input takes the value whole: `len(xs)` of a known vector
                // is not `len` of its elements
                let args = if crate::prelude::takes_one(*b) { vec![v] } else { Self::spread(&v).unwrap_or_else(|| vec![v]) };
                self.step(span)?;
                if let Some(i) = args.iter().position(|a| matches!(a, AV::Choice(..))) {
                    let AV::Choice(c, x, y) = args[i].clone() else { unreachable!() };
                    let (mut ax, mut ay) = (args.clone(), args);
                    ax[i] = (*x).clone();
                    ay[i] = (*y).clone();
                    let b = *b;
                    let ra = self.in_branch(c, true, |cx| cx.apply(&AV::Known(Value::Builtin(b)), cx_vec(ax), span, None))?;
                    let rb = self.in_branch(c, false, |cx| cx.apply(&AV::Known(Value::Builtin(b)), cx_vec(ay), span, None))?;
                    return self.join(c, &ra, &rb, span);
                }
                self.apply_builtin(*b, args, span)
            }
            AV::Known(Value::Extern(i)) => {
                let n = self.extern_fns[*i].inputs.len();
                let args = if n == 1 && Self::spread(&v).is_none_or(|s| s.len() != 1) { vec![v] } else { Self::spread(&v).unwrap_or_else(|| vec![v]) };
                if args.len() != n {
                    return err("E-ARITY", span, format!("`{}` takes {} inputs, {} supplied", self.extern_fns[*i].name, n, args.len()));
                }
                let mut ts = Vec::new();
                for (j, a) in args.iter().enumerate() {
                    let d = self.extern_fns[*i].inputs[j].clone();
                    self.obligation(a, &d, span)?;
                    ts.push(self.materialize(a, span)?);
                }
                // a result type that mentions the inputs is read with the arguments in place
                let rd = match self.extern_fns[*i].dependent.clone() {
                    Some((res, env, names)) => {
                        let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
                        for (n, a) in names.iter().zip(&args) {
                            if let Some(n) = n {
                                if !self.is_bound(n, &env) {
                                    scope.vars.borrow_mut().insert(n.clone(), Slot::Val(a.clone()));
                                }
                            }
                        }
                        self.eval_type(&res, &scope)?
                    }
                    None => self.extern_fns[*i].result.clone(),
                };
                let t = self.term(Term::Extern(*i, ts), rd.clone());
                self.mk_res(t, rd, span)
            }
            AV::Known(Value::Opaque(d, _)) => {
                let Desc::FnT { inputs, result, .. } = &**d else { return err("E-NOT-APPLICABLE", span, "this cannot be used this way") };
                let args = if inputs.len() == 1 { vec![v] } else { Self::spread(&v).unwrap_or_else(|| vec![v]) };
                if args.len() != inputs.len() {
                    return err("E-ARITY", span, format!("this function takes {} inputs, {} supplied", inputs.len(), args.len()));
                }
                for (a, (_, d)) in args.iter().zip(inputs) {
                    self.obligation(a, d, span)?;
                }
                self.next_sym += 1;
                let t = self.term(Term::Sym(self.next_sym), result.clone());
                self.mk_res(t, result.clone(), span)
            }
            // a type is a function from a value to a `Bool`: is the value a member
            AV::Known(Value::Type(d)) => {
                let mark = self.mark();
                let tested = self.test_member(&v, d, span);
                self.reset(mark);
                Ok(match tested?.0 {
                    Tri::Yes => self.known_bool(true),
                    Tri::No => self.known_bool(false),
                    Tri::Test(c) => AV::Res(c, self.d_bool.clone()),
                })
            }
            // A value that holds a function under `call` can be applied: the function is
            // given the value itself, then the inputs. Being callable is an interface like
            // any other.
            AV::Known(Value::Map(_)) | AV::PMap(_) if Self::has_static_key(f, "call") => {
                let call = self.apply_kw("call", f.clone(), span)?;
                let mut inputs = vec![f.clone()];
                match Self::spread(&v) {
                    Some(more) if !more.is_empty() => inputs.extend(more),
                    _ => inputs.push(v),
                }
                let all = self.vector_of(inputs);
                self.apply(&call, all, span, None)
            }
            AV::Known(Value::Map(_)) | AV::PMap(_) | AV::Res(..) => self.apply_map(f, v, span),
            AV::Source(i) => {
                let (kd, vd) = self.ports[*i].source.clone().unwrap();
                self.obligation(&v, &kd, span)?;
                let kt = self.materialize(&v, span)?;
                let d = union_of(vec![vd, Rc::new(Desc::Tag(self.t_pending.clone(), None))]);
                let t = self.term(Term::SourceGet(*i, kt), d.clone());
                self.mk_res(t, d, span)
            }
            AV::Choice(c, x, y) => {
                let (c, x, y) = (*c, x.clone(), y.clone());
                let v2 = v.clone();
                let ra = self.in_branch(c, true, |cx| cx.apply(&x, v, span, None))?;
                let rb = self.in_branch(c, false, |cx| cx.apply(&y, v2, span, None))?;
                self.join(c, &ra, &rb, span)
            }
            _ => err("E-NOT-APPLICABLE", span, "this cannot be used this way"),
        }
    }

    pub(crate) fn apply_ctor(&mut self, k: &Rc<TagDef>, v: AV, span: Span) -> R<AV> {
        if let AV::Known(Value::Type(d)) = &v {
            return Ok(AV::Known(Value::Type(Rc::new(Desc::Tag(k.clone(), Some(d.clone()))))));
        }
        self.ensure_payload(k)?;
        let pd = k.payload.borrow().clone().unwrap_or_else(any);
        self.obligation(&v, &pd, span)?;
        Ok(match v {
            AV::Known(x) => AV::Known(Value::Tag(k.clone(), Some(Rc::new(x)))),
            other => AV::PTag(k.clone(), Rc::new(other)),
        })
    }

    fn field_of_function(&mut self, c: &Rc<Closure>, k: &str, span: Span) -> R<AV> {
        use graph_syntax::ExprNode;
        let mk = |kind: ExprKind| Rc::new(ExprNode { kind, span });
        let remaining = c.remaining();
        // the inputs still to be given, with what was said of them
        let inputs: Vec<Expr> = remaining
            .iter()
            .map(|i| {
                let p = &c.def.params[*i];
                let name = mk(ExprKind::Name(p.name.clone()));
                match &p.ty {
                    Some(t) => mk(ExprKind::Ascribe(name, t.clone())),
                    None => name,
                }
            })
            .collect();
        let names: Vec<Expr> = remaining.iter().map(|i| mk(ExprKind::Name(c.def.params[*i].name.clone()))).collect();
        let given = mk(ExprKind::Call(mk(ExprKind::Name("__open".into())), names));
        let body = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Pipeline(vec![given, mk(ExprKind::Keyword(k.to_string()))])) });
        let head = mk(ExprKind::Comp { stmts: vec![], value: mk(ExprKind::Vector { elems: inputs, rest: None }) });
        let env = new_scope(Some(c.env.clone()), ScopeKind::Plain);
        env.vars.borrow_mut().insert("__open".into(), Slot::Val(AV::Known(Value::Fn(c.clone()))));
        let Some(def) = self.make_def(&head, &[body], &env, None, false) else {
            return err("E-NOT-APPLICABLE", span, format!("`.{k}` of a struct that has no fields left to say"));
        };
        let n = def.params.len();
        Ok(AV::Known(Value::Fn(Rc::new(Closure { def, env, supplied: vec![None; n], key: Default::default() }))))
    }

    /// For editors: a keyword at `span` reads the field `k` of a tagged value.
    fn note_field(&mut self, k: &str, v: &AV, span: Span) {
        match v {
            AV::Known(Value::Tag(t, Some(_))) | AV::PTag(t, _) => {
                if self.nav_seen.insert((format!("{span:?}"), t.id)) {
                    self.nav_fields.push((span, t.name.clone(), k.to_string()));
                }
            }
            AV::Choice(_, x, y) => {
                self.note_field(k, x, span);
                self.note_field(k, y, span);
            }
            _ => {}
        }
    }

    pub fn apply_kw(&mut self, k: &str, v: AV, span: Span) -> R<AV> {
        let key = Value::kw(k);
        // everything has a type: a value that does not hold one under `:type` has the
        // type the compiler knows for it
        // what the compiler knows, as data (see `reflect`): a function's inputs, and how
        // a value is computed
        // A function is a value that depends on values not known yet. Its graph is the
        // graph of that value: nothing has to be sent into it first.
        if k == "graph" {
            if let AV::Known(Value::Fn(c)) = &v {
                let c = c.clone();
                let stand_ins = self.fn_inputs(&c, span)?;
                self.whole_once = true;
                let result = self.apply_closure(&c, stand_ins, span, None)?;
                return self.graph_of_value(&result, span);
            }
        }
        // A function is a map whose fields are not all given yet. Reading a field of it is
        // reading that field of what it gives: still a function of the same inputs.
        if !matches!(k, "type" | "graph") {
            if let AV::Known(Value::Fn(c)) = &v {
                return self.field_of_function(&c.clone(), k, span);
            }
        }
        if k == "graph" && !Self::has_static_key(&v, "graph") {
            return self.graph_of_value(&v, span);
        }
        if k == "type" {
            let own = match &v {
                AV::Known(Value::Map(m)) => m.contains_key(&key),
                AV::PMap(pm) => pm.entries.contains_key(&key),
                AV::Choice(..) => true,
                _ => false,
            };
            if !own {
                let d = self.static_type(&v);
                return Ok(AV::Known(Value::Type(d)));
            }
        }
        let absent = |span| err("E-KEY-MAYBE-ABSENT", span, format!("the field `{k}` is not known to be there; `match` on the struct first, or use `get`"));
        match v {
            AV::Known(Value::Map(m)) => m.get(&key).cloned().map(AV::Known).map_or_else(|| absent(span), Ok),
            AV::Known(Value::Tag(_, Some(p))) => self.apply_kw(k, AV::Known((*p).clone()), span),
            AV::PTag(_, p) => self.apply_kw(k, (*p).clone(), span),
            AV::PMap(pm) => match pm.entries.get(&key) {
                Some(x) => Ok(x.clone()),
                None => match &pm.rest {
                    Some((r, d)) => self.apply_kw(k, AV::Res(*r, d.clone()), span),
                    None => absent(span),
                },
            },
            AV::Res(r, d) => {
                if !matches!(*d, Desc::MapT(_)) || self.prove_key(r, &key) != V3::Yes {
                    return absent(span);
                }
                let vd = match &*self.sharpen(r, &d) {
                    Desc::MapT(mt) => mt.entries.get(&key).map(|e| e.1.clone()).unwrap_or_else(any),
                    _ => any(),
                };
                let kt = self.const_term(key);
                let t = self.term(Term::Prim(Op::MapAt, vec![r, kt]), vd.clone());
                self.mk_res(t, vd, span)
            }
            AV::Choice(c, x, y) => {
                let ra = self.in_branch(c, true, |cx| cx.apply_kw(k, (*x).clone(), span))?;
                let rb = self.in_branch(c, false, |cx| cx.apply_kw(k, (*y).clone(), span))?;
                self.join(c, &ra, &rb, span)
            }
            _ => err("E-NOT-APPLICABLE", span, format!("`.{k}` reads a field of a struct, and this is not a struct")),
        }
    }

    /// A map or vector applied to one of its keys.
    pub(crate) fn apply_map(&mut self, m: &AV, key: AV, span: Span) -> R<AV> {
        let items = Self::to_pmap(m);
        match (&items, &key) {
            (Some(pm), AV::Known(k)) if pm.rest.is_none() => {
                return match pm.entries.get(k) {
                    Some(x) => Ok(x.clone()),
                    None if as_vector(&pm.entries).is_some() => err("E-INDEX-UNPROVEN", span, format!("`{k}` is not a position of this list")),
                    None => err("E-KEY-MAYBE-ABSENT", span, format!("the field `{k}` is not in this struct")),
                };
            }
            _ => {}
        }
        // a residual position of a vector, or a key of a residual map
        let mt = self.materialize(m, span)?;
        let md = match m {
            AV::Res(_, d) => d.clone(),
            // a known collection, as it is stored
            _ => self.term_desc[mt as usize].clone(),
        };
        match &*md {
            Desc::VecT(ps, rest) => {
                let kt = self.materialize(&key, span)?;
                if !self.is_exact(kt) {
                    return err("E-INDEX-UNPROVEN", span, "a position must be a whole number");
                }
                let len = self.builtin(Builtin::Len, vec![m.clone()], span)?;
                let lt = self.materialize(&len, span)?;
                let b = self.d_bool.clone();
                let zero = self.const_term(Value::int(0));
                let g1 = self.term(Term::Prim(Op::Le, vec![zero, kt]), b.clone());
                let g2 = self.term(Term::Prim(Op::Lt, vec![kt, lt]), b.clone());
                let g3 = self.term(Term::Prim(Op::IsWhole, vec![kt]), b);
                let g = self.and_term(g1, g2);
                let g = self.and_term(g, g3);
                if self.prove(g) != V3::Yes {
                    return err("E-INDEX-UNPROVEN", span, "this position is not known to be in range; `match` it against the length first, or use `get`");
                }
                let mut ed: Option<Rc<Desc>> = None;
                for p in ps.iter().chain(rest.iter()) {
                    ed = Some(match ed {
                        None => p.clone(),
                        Some(e) if &e == p => e,
                        Some(e) => {
                            if num_kind(&e) == Some(NumKind::Exact) && num_kind(p) == Some(NumKind::Exact) {
                                let (a, wa) = self.desc_iv(&e, span)?;
                                let (b2, wb) = self.desc_iv(p, span)?;
                                let h = a.hull(&b2);
                                range(h.lo, h.hi, wa && wb)
                            } else {
                                union_of(vec![e, p.clone()])
                            }
                        }
                    });
                }
                let ed = ed.unwrap_or_else(|| Rc::new(Desc::Never));
                let t = self.term(Term::Prim(Op::Index, vec![mt, kt]), ed.clone());
                self.mk_res(t, ed, span)
            }
            Desc::MapT(mty) => {
                let AV::Known(k) = &key else {
                    return err("E-KEY-MAYBE-ABSENT", span, "a field worked out when the program runs is not known to be there; use `get`");
                };
                if self.prove_key(mt, k) != V3::Yes {
                    return err("E-KEY-MAYBE-ABSENT", span, format!("the field `{k}` is not known to be there; test with `has`, or use `get`"));
                }
                let mut vd = mty.entries.get(k).map(|e| e.1.clone());
                if vd.is_none() {
                    for (kt, vt) in &mty.pairs {
                        if self.member(k, kt, span)? {
                            vd = Some(vt.clone());
                        }
                    }
                }
                let vd = vd.unwrap_or_else(any);
                let kt = self.const_term(k.clone());
                let t = self.term(Term::Prim(Op::MapAt, vec![mt, kt]), vd.clone());
                self.mk_res(t, vd, span)
            }
            _ => err("E-NOT-APPLICABLE", span, "this cannot be used this way"),
        }
    }

    pub(crate) fn apply_closure(&mut self, c: &Rc<Closure>, v: AV, span: Span, lit: Option<&Expr>) -> R<AV> {
        let whole = std::mem::take(&mut self.whole_once);
        let def = &c.def;
        let remaining = c.remaining();
        let n = remaining.len();
        let mut supplied = c.supplied.clone();
        let mut count = 0;
        // `f(hi = 5)`: inputs written by name, even when one is all that remains
        let by_name = matches!(lit.map(|e| &e.kind), Some(ExprKind::Map { entries, rest: None })
            if !entries.is_empty() && entries.iter().all(|en| matches!(en, Entry::Kw { key, .. } if def.params.iter().any(|p| &p.name == key))));
        // `f(1, y = 2)`: some inputs by position, some by name
        let mixed = matches!(lit.map(|e| &e.kind), Some(ExprKind::Map { entries, rest: None })
            if entries.iter().any(|en| matches!(en, Entry::Computed { key, .. } if matches!(key.kind, ExprKind::Num(_)))) && entries.iter().any(|en| matches!(en, Entry::Kw { .. })));
        if mixed {
            let parts: Vec<(Value, AV)> = match &v {
                AV::Known(Value::Map(m)) => m.iter().map(|(k, x)| (k.clone(), AV::Known(x.clone()))).collect(),
                AV::PMap(pm) => pm.entries.iter().map(|(k, x)| (k.clone(), x.clone())).collect(),
                _ => vec![],
            };
            let mut next = 0;
            for (k, x) in parts {
                let at = match &k {
                    Value::Kw(name) => match def.params.iter().position(|p| p.name == **name) {
                        Some(i) if supplied[i].is_none() => i,
                        Some(_) => return err("E-ARITY", span, format!("the input `{name}` is given twice")),
                        None => return err("E-UNKNOWN-INPUT", span, format!("this struct has no field `{name}` still to be said")),
                    },
                    _ => {
                        let Some(i) = remaining.get(next).copied() else {
                            return err("E-ARITY", span, format!("more inputs are given by position than the {n} that remain"));
                        };
                        next += 1;
                        i
                    }
                };
                if supplied[at].is_some() {
                    return err("E-ARITY", span, format!("the input `{}` is given both by position and by name", def.params[at].name));
                }
                supplied[at] = Some(x);
                count += 1;
            }
        } else if def.shape == Shape::Single {
            // one input: the value sent, or a map that names it, as in `f(x = 2)`
            let named = match &v {
                AV::Known(Value::Map(m)) if m.len() == 1 => m.get(&Value::kw(&def.params[0].name)).cloned().map(AV::Known),
                AV::PMap(pm) if pm.rest.is_none() && pm.entries.len() == 1 => pm.entries.get(&Value::kw(&def.params[0].name)).cloned(),
                _ => None,
            };
            supplied[0] = Some(named.unwrap_or(v));
            count = 1;
        } else if let Some(items) = Self::spread(&v) {
            if items.len() > n {
                return err("E-ARITY", span, format!("{} inputs supplied, but only {} remain", items.len(), n));
            }
            for (i, it) in items.into_iter().enumerate() {
                supplied[remaining[i]] = Some(it);
                count += 1;
            }
        // inputs by name: a function of named inputs, or one of several positional
        // inputs given a map of them
        } else if (def.shape == Shape::Named || (def.shape == Shape::Positional && (n > 1 || by_name))) && self.is_map_like(&v) {
            if let Some(ExprKind::Map { entries, .. }) = lit.map(|e| &e.kind) {
                for en in entries {
                    let (k, sp) = match en {
                        Entry::Kw { key, span, .. } => (key.clone(), *span),
                        Entry::Typed { name, .. } => (name.name.clone(), name.span),
                        _ => continue,
                    };
                    if !def.params.iter().any(|p| p.name == k) {
                        return err("E-UNKNOWN-INPUT", sp, format!("this struct has no field `{k}` still to be said"));
                    }
                }
            }
            for i in remaining.iter().copied() {
                let name = def.params[i].name.clone();
                match self.key_presence(&v, &name) {
                    V3::Yes => {
                        supplied[i] = Some(self.apply_kw(&name, v.clone(), span)?);
                        count += 1;
                    }
                    V3::No => {}
                    V3::Unknown => {
                        return err("E-KEY-UNDECIDED", span, format!("the input `{name}` is neither proven supplied nor proven absent"));
                    }
                }
            }
        } else if n == 1 {
            supplied[remaining[0]] = Some(v);
            count = 1;
        } else {
            return err("E-ARITY", span, format!("{n} fields are still to be said here; give a list of them"));
        }
        if count == 0 {
            return err("E-NO-INPUT", span, "this application supplies no input");
        }
        let nc = Rc::new(Closure { def: def.clone(), env: c.env.clone(), supplied, key: Default::default() });
        if !nc.remaining().is_empty() {
            return Ok(AV::Known(Value::Fn(nc)));
        }
        let r = self.run(&nc, span)?;
        // A struct handed to the library to be used (the step of a fold, the test of a
        // filter) is used for its `is`.
        if !whole && (self.struct_fns.contains(&def.id) || self.struct_src.contains_key(&def.id)) && Self::has_static_key(&r, "is") {
            return self.apply_kw("is", r, span);
        }
        Ok(r)
    }

    pub(crate) fn is_map_like(&self, v: &AV) -> bool {
        match v {
            AV::Known(Value::Map(_)) | AV::PMap(_) | AV::PTag(..) | AV::Known(Value::Tag(_, Some(_))) => true,
            AV::Res(_, d) => matches!(**d, Desc::MapT(_)),
            _ => false,
        }
    }

    pub(crate) fn key_presence(&mut self, v: &AV, name: &str) -> V3 {
        let k = Value::kw(name);
        match v {
            AV::Known(Value::Map(m)) => V3::from_bool(m.contains_key(&k)),
            AV::Known(Value::Tag(_, Some(p))) => self.key_presence(&AV::Known((**p).clone()), name),
            AV::PTag(_, p) => self.key_presence(p, name),
            AV::PMap(pm) => {
                if pm.entries.contains_key(&k) {
                    V3::Yes
                } else {
                    match &pm.rest {
                        None => V3::No,
                        Some((r, _)) => self.prove_key(*r, &k),
                    }
                }
            }
            AV::Res(r, _) => self.prove_key(*r, &k),
            _ => V3::Unknown,
        }
    }

    pub(crate) fn result_type_expr(def: &FnDef) -> Option<&Expr> {
        match &def.kind {
            FnKind::Pipeline { steps, .. } => match steps.last().map(|s| &s.kind) {
                Some(ExprKind::Ascribe(_, t)) => Some(t),
                _ => None,
            },
            _ => None,
        }
    }

    /// Run a function whose inputs are all supplied.
    pub(crate) fn run(&mut self, c: &Rc<Closure>, span: Span) -> R<AV> {
        let def = &c.def;
        def.applied.set(true);
        let args: Vec<AV> = c.supplied.iter().map(|a| a.clone().unwrap()).collect();
        let all_known = args.iter().all(|a| matches!(a, AV::Known(_)));
        if def.recursive.get() && !all_known {
            return self.residual_call(c, &args, span);
        }
        let memo_key = (def.name.is_some() && all_known).then(|| {
            let mut key: Vec<Value> = args
                .iter()
                .map(|a| match a {
                    AV::Known(v) => v.clone(),
                    _ => unreachable!(),
                })
                .collect();
            key.push(Value::Fn(Rc::new(Closure { def: def.clone(), env: c.env.clone(), supplied: vec![], key: Default::default() })));
            (def.id, key)
        });
        if let Some(k) = &memo_key {
            if let Some(r) = self.memo.get(k).cloned() {
                self.step(span)?;
                return Ok(r);
            }
        }
        let (steps_before, frames_before, path_before, mark_before, depth_before, sites_before) =
            (self.steps, self.frames.len(), self.path.len(), self.mark(), self.depth, self.call_sites.len());
        self.step(span)?;
        self.depth += 1;
        if self.depth > 20_000 {
            return err("E-BUDGET", span, "evaluation nested too deeply");
        }
        let named = def.name.is_some();
        if named {
            let s = self.site(span);
            self.call_sites.push(s);
        }
        // a function with untyped inputs is checked per use; what is constant for one use
        // is not a finding about the function
        let generic = def.params.iter().any(|p| p.ty.is_none()) && matches!(def.kind, FnKind::Pipeline { .. });
        self.quiet += generic as u32;
        let r = stacker::maybe_grow(256 * 1024, 8 * 1024 * 1024, || self.run_body(c, &args));
        self.quiet -= generic as u32;
        if named {
            self.call_sites.pop();
        }
        self.depth -= 1;
        let r = match r {
            // a known computation that exceeds its budget is left for run time (spec 8.6)
            Err(Stop::Diag(d))
                if d.code == "E-BUDGET"
                    && (self.deferrable || !self.building.is_empty())
                    && def.recursive.get()
                    && def.params.iter().all(|p| p.ty.is_some())
                    && Self::result_type_expr(def).is_some() =>
            {
                self.steps = steps_before;
                self.frames.truncate(frames_before);
                self.path.truncate(path_before);
                self.reset(mark_before);
                self.depth = depth_before;
                self.call_sites.truncate(sites_before);
                let r = self.residual_call(c, &args, span)?;
                self.lint("deferred", span, "this known computation exceeded its budget and is left for run time");
                return Ok(r);
            }
            other => other?,
        };
        if def.memo {
            if let AV::Res(t, _) = &r {
                self.memo_slots.insert(*t);
            }
        }
        if let Some(k) = memo_key {
            self.memo.insert(k, r.clone());
        }
        Ok(r)
    }

    pub(crate) fn run_body(&mut self, c: &Rc<Closure>, args: &[AV]) -> R<AV> {
        let def = &c.def;
        match &def.kind {
            FnKind::Cases(arms) => self.eval_cases(arms, &c.env, args[0].clone(), def.span),
            FnKind::Pipeline { head, steps } => {
                let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
                for (p, a) in def.params.iter().zip(args) {
                    scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(a.clone()));
                }
                self.frames.push(Frame { path_base: self.path.len(), exits: Vec::new() });
                let m = self.mark();
                let r = (|| {
                    let mut v = self.eval(head, &scope)?;
                    for (i, s) in steps.iter().enumerate() {
                        v = self.eval_step(s, v, &scope, if i == 0 { Some(head) } else { Some(&steps[i - 1]) })?;
                    }
                    Ok(self.settle(&v))
                })();
                self.reset(m);
                let frame = self.frames.pop().unwrap();
                self.path.truncate(frame.path_base);
                let mut acc = match r {
                    Ok(v) => v,
                    Err(Stop::Exit(f)) => f,
                    Err(e) => return Err(e),
                };
                for (cond, f) in frame.exits.into_iter().rev() {
                    acc = self.join(cond, &f, &acc, def.span)?;
                }
                Ok(acc)
            }
        }
    }

    /// The stated type of each input, evaluated with earlier inputs bound to `args`.
    pub(crate) fn param_types(&mut self, c: &Rc<Closure>, args: &[AV]) -> R<Option<Vec<Rc<Desc>>>> {
        let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
        let mut out = Vec::new();
        for (i, p) in c.def.params.iter().enumerate() {
            let Some(t) = &p.ty else { return Ok(None) };
            let d = self.eval_type(t, &scope)?;
            // with no argument yet, a later type may still mention this input: it stands
            // for an arbitrary type, or an arbitrary member of its type
            let stand_in = match args.get(i) {
                Some(a) => Some(a.clone()),
                None => {
                    self.next_sym += 1;
                    match &*d {
                        Desc::Type => Some(AV::Known(Value::Type(Rc::new(Desc::Opaque(self.next_sym))))),
                        _ if Self::residual_ok(&d) => {
                            let t = self.term(Term::Sym(self.next_sym), d.clone());
                            Some(self.mk_res(t, d.clone(), p.span)?)
                        }
                        _ => None,
                    }
                }
            };
            if let Some(a) = stand_in {
                scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(a));
            }
            out.push(d);
        }
        Ok(Some(out))
    }

    pub(crate) fn residual_ok(d: &Desc) -> bool {
        match d {
            Desc::Type | Desc::Fn | Desc::FnT { .. } | Desc::Any | Desc::Events(_) | Desc::Kept(..) | Desc::Source(..) => false,
            Desc::Union(ms) => ms.iter().all(|m| Self::residual_ok(m)),
            Desc::Refine(b, _) => Self::residual_ok(b),
            Desc::Tag(_, Some(p)) => Self::residual_ok(p),
            Desc::VecT(ps, r) => ps.iter().chain(r.iter()).all(|m| Self::residual_ok(m)),
            Desc::MapT(mt) => mt.entries.values().all(|e| Self::residual_ok(&e.1)) && mt.pairs.iter().all(|p| Self::residual_ok(&p.1)),
            _ => true,
        }
    }

    /// Evaluate a function body once with fresh residual inputs: the check of spec 8.8 and,
    /// for a recursive function, its template (spec 8.6).
    pub(crate) fn build_template(&mut self, c: &Rc<Closure>, span: Span) -> R<Option<usize>> {
        if let Some(t) = c.def.template.get() {
            return Ok(Some(t));
        }
        let Some(ptys) = self.param_types(c, &[])? else { return Ok(None) };
        if !ptys.iter().all(|d| Self::residual_ok(d)) {
            self.check_only(c, span)?;
            return Ok(None);
        }
        let tpl = self.templates.len();
        let name = c.def.name.clone().unwrap_or_else(|| "anon".into());
        self.templates.push(Template { name, params: ptys.clone(), body: None, result: any(), captured: vec![] });
        c.def.template.set(Some(tpl));
        // each input is a parameter of the template; a later type may mention an earlier input
        let mut args = Vec::new();
        {
            let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
            for (i, p) in c.def.params.iter().enumerate() {
                let d = self.eval_type(p.ty.as_ref().unwrap(), &scope)?;
                self.templates[tpl].params[i] = d.clone();
                let t = self.term(Term::Param(tpl, i), d.clone());
                let av = self.mk_res(t, d, span)?;
                scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(av.clone()));
                args.push(av);
            }
        }
        if c.def.recursive.get() {
            // the stated result type is assumed for the function's own calls
            let Some(rt) = Self::result_type_expr(&c.def) else {
                c.def.template.set(None);
                self.templates.pop();
                return Ok(None);
            };
            let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
            for (p, a) in c.def.params.iter().zip(&args) {
                scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(a.clone()));
            }
            self.templates[tpl].result = self.eval_type(rt, &scope)?;
        }
        self.building.push(tpl);
        let saved_steps = self.steps;
        let r = self.run_body(c, &args);
        self.steps = saved_steps;
        self.building.pop();
        let r = r?;
        if c.def.recursive.get() {
            // the body exists at run time only if it can be materialized; a function used
            // only at compile time is allowed to fail here (spec 8.8)
            if let Ok(body) = self.materialize(&r, span) {
                self.templates[tpl].body = Some(body);
                self.templates[tpl].captured = self.captured(tpl, body);
            }
        } else {
            c.def.template.set(None);
        }
        Ok(Some(tpl))
    }

    /// The check of spec 8.8 for a function with an input that cannot be a run-time value:
    /// a type stands as an arbitrary type, a function as an arbitrary function of its type,
    /// anything else as an arbitrary member.
    pub(crate) fn check_only(&mut self, c: &Rc<Closure>, span: Span) -> R<()> {
        if !self.checking.insert(c.def.id) {
            return Ok(());
        }
        let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
        let mut args = Vec::new();
        let mut ok = true;
        for p in &c.def.params {
            let d = self.eval_type(p.ty.as_ref().unwrap(), &scope)?;
            self.next_sym += 1;
            let n = self.next_sym;
            let av = match &*d {
                Desc::Type => AV::Known(Value::Type(Rc::new(Desc::Opaque(n)))),
                Desc::FnT { .. } => AV::Known(Value::Opaque(d.clone(), n)),
                Desc::Fn | Desc::Events(_) | Desc::Kept(..) | Desc::Source(..) => {
                    ok = false;
                    break;
                }
                // an interface-like refinement of `type` cannot be instantiated arbitrarily
                Desc::Refine(b, _) if matches!(**b, Desc::Type) => {
                    ok = false;
                    break;
                }
                _ => {
                    let t = self.term(Term::Sym(n), d.clone());
                    self.mk_res(t, d.clone(), span)?
                }
            };
            scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(av.clone()));
            args.push(av);
        }
        let r = if ok {
            let saved = self.steps;
            let tpl = self.templates.len();
            self.templates.push(Template { name: "check".into(), params: vec![], body: None, result: any(), captured: vec![] });
            self.building.push(tpl);
            let r = self.run_body(c, &args).map(|_| ());
            self.building.pop();
            self.steps = saved;
            r
        } else {
            Ok(())
        };
        self.checking.remove(&c.def.id);
        r
    }

    /// Maximal sub-terms of a template body that do not depend on its parameters.
    pub fn captured(&self, tpl: usize, body: TermId) -> Vec<TermId> {
        fn depends(cx: &Cx, tpl: usize, t: TermId, memo: &mut BTreeMap<TermId, bool>) -> bool {
            if let Some(b) = memo.get(&t) {
                return *b;
            }
            let b = match &cx.terms[t as usize] {
                Term::Param(p, _) => *p == tpl,
                Term::Call(p, a) if *p == tpl => {
                    a.iter().for_each(|x| {
                        depends(cx, tpl, *x, memo);
                    });
                    true
                }
                other => other.children().into_iter().fold(false, |acc, x| depends(cx, tpl, x, memo) || acc),
            };
            memo.insert(t, b);
            b
        }
        let mut memo = BTreeMap::new();
        depends(self, tpl, body, &mut memo);
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut stack = vec![body];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            if !memo[&t] {
                if !matches!(self.terms[t as usize], Term::Const(_)) && !out.contains(&t) {
                    out.push(t);
                }
                continue;
            }
            stack.extend(self.terms[t as usize].children());
        }
        out.sort();
        out
    }

    pub(crate) fn check_def(&mut self, c: &Rc<Closure>) -> R<()> {
        if c.def.params.iter().any(|p| p.ty.is_none()) {
            return Ok(());
        }
        self.build_template(c, c.def.span)?;
        Ok(())
    }

    pub(crate) fn residual_call(&mut self, c: &Rc<Closure>, args: &[AV], span: Span) -> R<AV> {
        let def = &c.def;
        if def.params.iter().any(|p| p.ty.is_none()) || Self::result_type_expr(def).is_none() {
            return err(
                "E-RECURSIVE-NEEDS-TYPES",
                span,
                "a recursive function applied to run-time values must state a type for every input and for its result",
            );
        }
        let ptys = self.param_types(c, args)?.unwrap();
        let mut ts = Vec::new();
        for (a, d) in args.iter().zip(&ptys) {
            self.obligation(a, d, span)?;
            ts.push(self.materialize(a, span)?);
        }
        if self.checking.contains(&def.id) {
            // inside the check of its own definition the stated result type is assumed
            let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
            for (p, a) in def.params.iter().zip(args) {
                scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(a.clone()));
            }
            let rd = self.eval_type(Self::result_type_expr(def).unwrap(), &scope)?;
            self.next_sym += 1;
            let t = self.term(Term::Sym(self.next_sym), rd.clone());
            return self.mk_res(t, rd, span);
        }
        let Some(tpl) = self.build_template(c, span)? else {
            return err("E-NOT-STRUCTURED", span, "this struct includes itself and cannot be worked out when the program runs: what it is given cannot exist then");
        };
        let scope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
        for (p, a) in def.params.iter().zip(args) {
            scope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(a.clone()));
        }
        let rd = self.eval_type(Self::result_type_expr(def).unwrap(), &scope)?;
        if !self.building.contains(&tpl) {
            if self.templates[tpl].body.is_none() {
                return err("E-NOT-STRUCTURED", span, "what this struct, which includes itself, works out cannot exist when the program runs");
            }
            ts.extend(self.templates[tpl].captured.clone());
        }
        let t = self.term(Term::Call(tpl, ts), rd.clone());
        self.mk_res(t, rd, span)
    }

    // ------------------------------------------------------------ failures

    pub(crate) fn without_failures(d: &Rc<Desc>) -> Rc<Desc> {
        match &**d {
            Desc::Union(ms) => union_of(ms.iter().filter(|m| !Cx::is_failure_desc(m)).cloned().collect()),
            x if Cx::is_failure_desc(x) => Rc::new(Desc::Never),
            _ => d.clone(),
        }
    }

    /// Split a value into "is a failure", the failure, and the rest.
    pub(crate) fn split_failure(&mut self, v: &AV, span: Span) -> R<(Tri, AV, AV)> {
        let fd = self.failure_desc();
        let m = self.mark();
        let (tri, fav) = self.test_member(v, &fd, span)?;
        self.reset(m);
        let rest = match &tri {
            Tri::Test(_) => self.strip_failure(v, span)?,
            _ => v.clone(),
        };
        Ok((tri, fav, rest))
    }

    /// The value with its failure alternatives removed.
    pub(crate) fn strip_failure(&mut self, v: &AV, span: Span) -> R<AV> {
        match v {
            AV::Res(r, d) => {
                let nd = Self::without_failures(d);
                if matches!(*nd, Desc::Never) {
                    return Ok(AV::Never);
                }
                self.narrow_res(*r, d, nd, span)
            }
            AV::Choice(c, x, y) => {
                let (sx, sy) = (self.strip_failure(x, span)?, self.strip_failure(y, span)?);
                self.join(*c, &sx, &sy, span)
            }
            AV::Known(Value::Tag(k, _)) | AV::PTag(k, _) if k.failure => Ok(AV::Never),
            other => Ok(other.clone()),
        }
    }

    pub(crate) fn question(&mut self, v: AV, span: Span) -> R<AV> {
        if self.frames.is_empty() {
            return err("E-QUESTION-OUTSIDE", span, "`?` occurs outside any function");
        }
        let (tri, fav, rest) = self.split_failure(&v, span)?;
        let base = self.frames.last().unwrap().path_base;
        match tri {
            Tri::No => {
                self.lint("redundant_failure_op", span, "`?` on a value that cannot be a failure");
                Ok(v)
            }
            Tri::Yes => {
                if self.path.len() == base {
                    Err(Stop::Exit(fav))
                } else {
                    let c = self.path_cond();
                    self.frames.last_mut().unwrap().exits.push((c, fav));
                    Ok(AV::Never)
                }
            }
            Tri::Test(t) => {
                let pc = self.path_cond();
                let c = self.and_term(pc, t);
                let m = self.mark();
                self.learn(t, true, false);
                let fav = self.settle(&fav);
                self.reset(m);
                self.frames.last_mut().unwrap().exits.push((c, fav));
                self.learn(t, false, false);
                let nt = self.not_term(t);
                self.path.push(nt);
                Ok(rest)
            }
        }
    }

    pub(crate) fn bang(&mut self, v: AV, span: Span) -> R<AV> {
        let (tri, fav, rest) = self.split_failure(&v, span)?;
        match tri {
            Tri::No => {
                self.lint("redundant_failure_op", span, "`!` on a value that cannot be a failure");
                Ok(v)
            }
            Tri::Yes => {
                if matches!(v, AV::Known(_)) {
                    return err("E-TRAP", span, format!("`!` is applied to a known failure: {}", self.static_type(&v)));
                }
                let ft = self.materialize(&fav, span)?;
                let t = self.term(Term::Trap(ft), Rc::new(Desc::Never));
                Ok(AV::Res(t, Rc::new(Desc::Never)))
            }
            Tri::Test(t) => {
                let ft = self.materialize(&fav, span)?;
                let trap = self.term(Term::Trap(ft), Rc::new(Desc::Never));
                self.learn(t, false, false);
                let rt = self.materialize(&rest, span)?;
                let d = self.static_type_plain(&rest);
                let s = self.select(t, trap, rt, d.clone());
                self.mk_res(s, d, span)
            }
        }
    }

    // ------------------------------------------------------------ tests and cases

    /// The value viewed at a narrower type, valid where the test for that type succeeded.
    pub fn narrow_res(&mut self, r: TermId, old: &Rc<Desc>, new: Rc<Desc>, span: Span) -> R<AV> {
        if &new == old {
            return Ok(AV::Res(r, new));
        }
        let cast = matches!(**old, Desc::Union(_) | Desc::Any) && num_kind(old).is_none();
        if cast {
            let t = self.term(Term::Cast(r), new.clone());
            self.mk_res(t, new, span)
        } else {
            Ok(AV::Res(r, new))
        }
    }

    /// Test membership of an abstract value, emitting only the parts not already proven
    /// (spec 9.3). Facts for a run-time test are left learned; the caller resets them.
    pub fn test_member(&mut self, a: &AV, d: &Rc<Desc>, span: Span) -> R<(Tri, AV)> {
        match self.holds(a, d, span)? {
            V3::Yes => {
                // keep the narrower view when the type says more than the value's own
                let n = match a {
                    AV::Res(r, old) if !matches!(**d, Desc::Any) && self.include(old, d, span)? != V3::Yes => {
                        self.narrow_to(*r, old, d, span)?
                    }
                    _ => a.clone(),
                };
                return Ok((Tri::Yes, n));
            }
            V3::No => return Ok((Tri::No, AV::Never)),
            V3::Unknown => {}
        }
        match a {
            AV::Known(_) => err("E-BUDGET", span, "membership of a known value could not be decided"),
            AV::Choice(c, x, y) => {
                let m = self.mark();
                self.learn(*c, true, false);
                let (tx, nx) = self.test_member(x, d, span)?;
                let nx = self.settle(&nx);
                self.reset(m);
                self.learn(*c, false, false);
                let (ty, ny) = self.test_member(y, d, span)?;
                let ny = self.settle(&ny);
                self.reset(m);
                let (bx, by) = (self.tri_term(tx), self.tri_term(ty));
                let t = self.select(*c, bx, by, self.d_bool.clone());
                self.learn(t, true, false);
                Ok((Tri::Test(t), self.join(*c, &nx, &ny, span)?))
            }
            _ => self.test_structural(a, d, span),
        }
    }

    pub(crate) fn tri_term(&mut self, t: Tri) -> TermId {
        match t {
            Tri::Yes => self.const_bool(true),
            Tri::No => self.const_bool(false),
            Tri::Test(t) => t,
        }
    }

    /// Narrow a union-typed residual to the members of its type that lie within `d`.
    pub(crate) fn narrow_to(&mut self, r: TermId, old: &Rc<Desc>, d: &Rc<Desc>, span: Span) -> R<AV> {
        let new = match &**old {
            Desc::Union(ms) => {
                let mut keep = Vec::new();
                for m in ms {
                    if self.include(m, d, span)? == V3::Yes {
                        keep.push(m.clone());
                    }
                }
                if keep.is_empty() {
                    d.clone()
                } else {
                    union_of(keep)
                }
            }
            _ => d.clone(),
        };
        self.narrow_res(r, old, new, span)
    }

    pub(crate) fn test_structural(&mut self, a: &AV, d: &Rc<Desc>, span: Span) -> R<(Tri, AV)> {
        match &**d {
            Desc::Union(ms) => {
                let m = self.mark();
                let mut acc: Option<TermId> = None;
                let mut live = Vec::new();
                for alt in ms {
                    let (t, n) = self.test_member(a, alt, span)?;
                    let n = self.settle(&n);
                    self.reset(m);
                    match t {
                        Tri::Yes => return Ok((Tri::Yes, n)),
                        Tri::No => {}
                        Tri::Test(x) => {
                            acc = Some(match acc {
                                None => x,
                                Some(y) => self.or_term(y, x),
                            });
                            live.push((alt.clone(), n));
                        }
                    }
                }
                let Some(t) = acc else { return Ok((Tri::No, AV::Never)) };
                self.learn(t, true, false);
                let n = if live.len() == 1 {
                    live.pop().unwrap().1
                } else {
                    match a {
                        AV::Res(r, old) => {
                            let nd = union_of(live.iter().map(|l| l.0.clone()).collect());
                            self.narrow_res(*r, old, nd, span)?
                        }
                        _ => a.clone(),
                    }
                };
                Ok((Tri::Test(t), n))
            }
            Desc::Refine(e, p) => {
                let (t1, n1) = self.test_member(a, e, span)?;
                if matches!(t1, Tri::No) {
                    return Ok((Tri::No, AV::Never));
                }
                let r = self.apply_pred(p, n1.clone(), span)?;
                let t2 = match &r {
                    AV::Known(v) => match self.as_bool(v) {
                        Some(true) => Tri::Yes,
                        _ => Tri::No,
                    },
                    AV::Res(b, _) => {
                        let t = self.tri_of(*b);
                        if let Tri::Test(x) = t {
                            self.learn(x, true, false);
                        }
                        t
                    }
                    _ => return err("E-UNTESTABLE", span, "this refinement cannot be tested at run time"),
                };
                let n = match n1 {
                    AV::Res(r, _) => AV::Res(r, d.clone()),
                    other => other,
                };
                Ok((self.tri_and(t1, t2), n))
            }
            Desc::Range { lo, hi, whole } => match a {
                AV::Res(r, old) => {
                    let (r, _) = self.as_exact(*r, old, span)?;
                    let Some(r) = r else { return Ok((Tri::No, AV::Never)) };
                    let g = self.range_test(r.1, lo, hi, *whole);
                    let t = self.tri_and(r.0, Tri::Test(g));
                    let t = match t {
                        Tri::Test(x) => {
                            let y = self.tri_of(x);
                            if let Tri::Test(z) = y {
                                self.learn(z, true, false);
                            }
                            y
                        }
                        o => o,
                    };
                    Ok((t, AV::Res(r.1, d.clone())))
                }
                _ => Ok((Tri::No, AV::Never)),
            },
            Desc::Rational | Desc::F64 | Desc::F32 | Desc::Str | Desc::Keyword | Desc::Extern(_) | Desc::Site => match a {
                AV::Res(r, old) => {
                    let key = *crate::types::tag_set(d).unwrap().iter().next().unwrap();
                    let t = self.tag_test(*r, key);
                    let n = self.narrow_to(*r, old, d, span)?;
                    Ok((t, n))
                }
                _ => Ok((Tri::No, AV::Never)),
            },
            Desc::Single(v) => match a {
                AV::Res(r, old) => {
                    let c = self.const_term(v.clone());
                    let g = if matches!(v, Value::Num(_)) {
                        let (ex, _) = self.as_exact(*r, old, span)?;
                        let Some((t0, r2)) = ex else { return Ok((Tri::No, AV::Never)) };
                        let eq = self.term(Term::Prim(Op::Eq, vec![r2, c]), self.d_bool.clone());
                        self.tri_and(t0, Tri::Test(eq))
                    } else {
                        Tri::Test(self.term(Term::Same(*r, c), self.d_bool.clone()))
                    };
                    if let Tri::Test(x) = g {
                        self.learn(x, true, false);
                    }
                    Ok((g, AV::Known(v.clone())))
                }
                _ => Ok((Tri::No, AV::Never)),
            },
            Desc::Tag(k, payload) => match a {
                AV::Res(r, old) => {
                    let t = self.tag_test(*r, TagKey::User(k.id));
                    if matches!(t, Tri::No) {
                        return Ok((Tri::No, AV::Never));
                    }
                    // the value as a K: its own payload type, from the union it came from
                    let own = match &**old {
                        Desc::Union(ms) => ms.iter().find(|m| matches!(&***m, Desc::Tag(l, _) if l.id == k.id)).cloned(),
                        _ => None,
                    }
                    .unwrap_or_else(|| d.clone());
                    let n = self.narrow_res(*r, old, own, span)?;
                    match (payload, &n) {
                        (Some(pd), AV::PTag(_, pav)) => {
                            let (t2, pn) = self.test_member(pav, pd, span)?;
                            Ok((self.tri_and(t, t2), AV::PTag(k.clone(), Rc::new(pn))))
                        }
                        _ => Ok((t, n)),
                    }
                }
                AV::PTag(l, pav) => {
                    if l.id != k.id {
                        return Ok((Tri::No, AV::Never));
                    }
                    match payload {
                        Some(pd) => {
                            let (t, pn) = self.test_member(pav, pd, span)?;
                            Ok((t, AV::PTag(k.clone(), Rc::new(pn))))
                        }
                        None => Ok((Tri::No, AV::Never)),
                    }
                }
                _ => Ok((Tri::No, AV::Never)),
            },
            Desc::VecT(ps, rest) => self.test_vec(a, ps, rest.as_ref(), d, span),
            Desc::MapT(mt) => self.test_map(a, mt, d, span),
            Desc::Opaque(_) => {
                self.next_sym += 1;
                let t = self.term(Term::Sym(self.next_sym), self.d_bool.clone());
                let n = match a {
                    AV::Res(r, _) => AV::Res(*r, d.clone()),
                    other => other.clone(),
                };
                Ok((Tri::Test(t), n))
            }
            Desc::FnT { .. } | Desc::Fn | Desc::Type => err("E-UNTESTABLE", span, "a pattern cannot test against this set"),
            _ => err("E-UNSUPPORTED", span, format!("a run-time test against `{d}` is not supported")),
        }
    }

    /// A residual viewed as an exact number: (tag test, term), or `None` if it cannot be one.
    pub(crate) fn as_exact(&mut self, r: TermId, old: &Rc<Desc>, span: Span) -> R<(Option<(Tri, TermId)>, ())> {
        if num_kind(old) == Some(NumKind::Exact) {
            return Ok((Some((Tri::Yes, r)), ()));
        }
        let t = self.tag_test(r, TagKey::Rational);
        if matches!(t, Tri::No) {
            return Ok((None, ()));
        }
        let n = self.narrow_to(r, old, &Rc::new(Desc::Rational), span)?;
        match n {
            AV::Res(r2, _) => Ok((Some((t, r2)), ())),
            _ => Ok((None, ())),
        }
    }

    pub(crate) fn tag_test(&mut self, r: TermId, key: TagKey) -> Tri {
        let g = self.term(Term::TagIs(r, key), self.d_bool.clone());
        match self.prove_tag(r, key) {
            V3::Yes => Tri::Yes,
            V3::No => Tri::No,
            V3::Unknown => {
                self.learn(g, true, false);
                Tri::Test(g)
            }
        }
    }

    pub(crate) fn test_vec(&mut self, a: &AV, ps: &[Rc<Desc>], rest: Option<&Rc<Desc>>, d: &Rc<Desc>, span: Span) -> R<(Tri, AV)> {
        match a {
            AV::PMap(pm) if pm.rest.is_none() => {
                let Some(vs) = as_vector(&pm.entries) else { return Ok((Tri::No, AV::Never)) };
                if vs.len() < ps.len() || (rest.is_none() && vs.len() != ps.len()) {
                    return Ok((Tri::No, AV::Never));
                }
                let mut acc = Tri::Yes;
                let mut out = Vec::new();
                for (i, x) in vs.into_iter().enumerate() {
                    let target = if i < ps.len() { &ps[i] } else { rest.unwrap() };
                    let (t, n) = self.test_member(x, target, span)?;
                    acc = self.tri_and(acc, t);
                    out.push(n);
                }
                Ok((acc, self.vector_of(out)))
            }
            AV::Res(r, old) => {
                let Desc::VecT(ops, Some(orest)) = &**old else {
                    return err("E-UNSUPPORTED", span, format!("a run-time test of `{old}` against `{d}` is not supported"));
                };
                // length, then each position against its type
                let len = self.term(Term::Prim(Op::Len, vec![*r]), range(Some(rat(ops.len() as i64)), Some(pow2(63) - rat(1)), true));
                let n = self.const_term(Value::int(ps.len() as i64));
                let g = if rest.is_some() {
                    self.term(Term::Prim(Op::Le, vec![n, len]), self.d_bool.clone())
                } else {
                    self.term(Term::Prim(Op::Eq, vec![len, n]), self.d_bool.clone())
                };
                let mut acc = self.tri_of(g);
                if let Tri::Test(x) = acc {
                    self.learn(x, true, false);
                }
                if matches!(acc, Tri::No) {
                    return Ok((Tri::No, AV::Never));
                }
                let mut items = Vec::new();
                for (i, p) in ps.iter().enumerate() {
                    let ed = if i < ops.len() { ops[i].clone() } else { orest.clone() };
                    let it = self.const_term(Value::int(i as i64));
                    let et = self.term(Term::Prim(Op::Index, vec![*r, it]), ed.clone());
                    let ev = self.mk_res(et, ed, span)?;
                    let (t, nv) = self.test_member(&ev, p, span)?;
                    acc = self.tri_and(acc, t);
                    items.push(nv);
                }
                if let Some(rt) = rest {
                    if self.include(orest, rt, span)? == V3::Yes {
                        return Ok((acc, AV::Res(*r, old.clone())));
                    }
                    // every remaining element is tested, O(n), by a template (design 7.2)
                    let tail = if ps.is_empty() {
                        *r
                    } else {
                        let (lo, hi) = (self.const_term(Value::int(ps.len() as i64)), self.len_term(*r));
                        self.term(Term::Prim(Op::Slice, vec![*r, lo, hi]), Rc::new(Desc::VecT(vec![], Some(orest.clone()))))
                    };
                    let t = self.all_members(tail, orest, rt, span)?;
                    let t = match t {
                        Tri::Test(x) => {
                            let y = self.tri_of(x);
                            if let Tri::Test(z) = y {
                                self.learn(z, true, false);
                            }
                            y
                        }
                        o => o,
                    };
                    acc = self.tri_and(acc, t);
                    if matches!(acc, Tri::No) {
                        return Ok((Tri::No, AV::Never));
                    }
                    let nd = Rc::new(Desc::VecT(ops.iter().take(0).cloned().collect(), Some(union_of(ps.iter().chain([rt]).cloned().collect()))));
                    let cast = self.term(Term::Cast(*r), nd.clone());
                    return Ok((acc, AV::Res(cast, nd)));
                }
                Ok((acc, self.vector_of(items)))
            }
            _ => Ok((Tri::No, AV::Never)),
        }
    }

    pub(crate) fn test_map(&mut self, a: &AV, mt: &MapTy, d: &Rc<Desc>, span: Span) -> R<(Tri, AV)> {
        match a {
            AV::PMap(pm) if pm.rest.is_none() => {
                let mut acc = Tri::Yes;
                let mut out = pm.entries.clone();
                for (k, (req, t)) in &mt.entries {
                    match pm.entries.get(k) {
                        Some(x) => {
                            let (t1, n) = self.test_member(x, t, span)?;
                            acc = self.tri_and(acc, t1);
                            out.insert(k.clone(), n);
                        }
                        None if *req => return Ok((Tri::No, AV::Never)),
                        None => {}
                    }
                }
                if mt.closed || !mt.pairs.is_empty() {
                    // remaining constraints were not proven by `holds`; they are static here
                    if self.holds(a, d, span)? == V3::No {
                        return Ok((Tri::No, AV::Never));
                    }
                }
                Ok((acc, AV::PMap(Rc::new(PMapV { entries: out, rest: None }))))
            }
            AV::Res(r, old) => {
                let Desc::MapT(omt) = &**old else {
                    return err("E-UNSUPPORTED", span, format!("a run-time test of `{old}` against `{d}` is not supported"));
                };
                if mt.closed || !mt.pairs.is_empty() {
                    return err("E-UNSUPPORTED", span, "a run-time test against a closed or dictionary map type is not supported");
                }
                let mut acc = Tri::Yes;
                for (k, (req, t)) in &mt.entries {
                    if !*req {
                        continue;
                    }
                    let g = self.term(Term::KeyIn(*r, k.clone()), self.d_bool.clone());
                    let t1 = self.tri_of(g);
                    if let Tri::Test(x) = t1 {
                        self.learn(x, true, false);
                    }
                    acc = self.tri_and(acc, t1);
                    if matches!(acc, Tri::No) {
                        return Ok((Tri::No, AV::Never));
                    }
                    let mut vd = omt.entries.get(k).map(|e| e.1.clone());
                    for (kt, vt) in &omt.pairs {
                        if vd.is_none() && self.member(k, kt, span)? {
                            vd = Some(vt.clone());
                        }
                    }
                    let vd = vd.unwrap_or_else(any);
                    let kt = self.const_term(k.clone());
                    let vt = self.term(Term::Prim(Op::MapAt, vec![*r, kt]), vd.clone());
                    let ev = self.mk_res(vt, vd, span)?;
                    let (t2, _) = self.test_member(&ev, t, span)?;
                    acc = self.tri_and(acc, t2);
                }
                Ok((acc, AV::Res(*r, old.clone())))
            }
            _ => Ok((Tri::No, AV::Never)),
        }
    }

    pub(crate) fn untestable(d: &Desc) -> bool {
        match d {
            Desc::Type | Desc::Fn | Desc::FnT { .. } => true,
            Desc::Union(ms) => ms.iter().any(|m| Self::untestable(m)),
            Desc::Refine(b, _) => Self::untestable(b),
            Desc::Tag(_, Some(p)) => Self::untestable(p),
            Desc::VecT(ps, r) => ps.iter().chain(r.iter()).any(|m| Self::untestable(m)),
            Desc::MapT(mt) => mt.entries.values().any(|e| Self::untestable(&e.1)),
            _ => false,
        }
    }

    pub(crate) fn match_pat(&mut self, p: &Pat, v: &AV, env: &Env, binds: &mut Vec<(String, AV)>) -> R<Tri> {
        let span = p.span;
        match &p.kind {
            PatKind::Wild => Ok(Tri::Yes),
            PatKind::Name(n) => {
                if !self.is_bound(n, env) {
                    if binds.iter().any(|b| &b.0 == n) {
                        return err("E-REBOUND", span, format!("`{n}` is bound twice in this pattern"));
                    }
                    // the name sees the value as the earlier cases left it
                    let bound = match v {
                        AV::Res(r, d) if matches!(**d, Desc::Union(_)) => {
                            let nd = self.sharpen(*r, d);
                            self.narrow_res(*r, d, nd, span)?
                        }
                        _ => v.clone(),
                    };
                    binds.push((n.clone(), bound));
                    return Ok(Tri::Yes);
                }
                match self.lookup(n, env, span)? {
                    AV::Known(Value::Tag(k, None)) => Ok(self.test_member(v, &Rc::new(Desc::Tag(k, None)), span)?.0),
                    AV::Known(Value::Ctor(k)) => Ok(self.test_member(v, &Rc::new(Desc::Tag(k, Some(any()))), span)?.0),
                    // a name that already means something is the set it stands for
                    other => self.fits_pat(v, &other, span),
                }
            }
            PatKind::TagApp(name, inner) => {
                let k = match self.lookup(&name.name, env, name.span)? {
                    AV::Known(Value::Ctor(k)) => k,
                    _ => return err("E-PATTERN-NAME", name.span, format!("`{}` is not a tag with a payload", name.name)),
                };
                let (t, n) = self.test_member(v, &Rc::new(Desc::Tag(k, Some(any()))), span)?;
                if matches!(t, Tri::No) {
                    return Ok(Tri::No);
                }
                let payload = match Self::to_ptag(&n) {
                    Some((_, p)) => p,
                    None => return err("E-UNSUPPORTED", span, "cannot take the payload of this value"),
                };
                let t2 = self.match_pat(inner, &payload, env, binds)?;
                Ok(self.tri_and(t, t2))
            }
            PatKind::Same(e) | PatKind::Lit(e) => match self.eval(e, env)? {
                AV::Known(x) => Ok(self.test_member(v, &single(x), span)?.0),
                other => {
                    let (a, b) = (self.materialize(v, span)?, self.materialize(&other, span)?);
                    let g = self.term(Term::Same(a, b), self.d_bool.clone());
                    let t = self.tri_of(g);
                    if let Tri::Test(x) = t {
                        self.learn(x, true, false);
                    }
                    Ok(t)
                }
            },
            PatKind::Vec { elems, rest } => {
                let d = Rc::new(Desc::VecT(vec![any(); elems.len()], rest.as_ref().map(|_| any())));
                let (t, n) = self.test_member(v, &d, span)?;
                if matches!(t, Tri::No) {
                    return Ok(Tri::No);
                }
                let mut acc = t;
                match Self::spread(&n) {
                    Some(items) => {
                        for (i, pe) in elems.iter().enumerate() {
                            let t2 = self.match_pat(pe, &items[i], env, binds)?;
                            acc = self.tri_and(acc, t2);
                        }
                        if let Some(Some(rn)) = rest {
                            let tail = self.vector_of(items[elems.len()..].to_vec());
                            binds.push((rn.name.clone(), tail));
                        }
                    }
                    None => {
                        let AV::Res(r, old) = &n else { return err("E-UNSUPPORTED", span, "this value cannot be matched by a list pattern") };
                        let Desc::VecT(ops, orest) = &**old else { return err("E-UNSUPPORTED", span, "this value cannot be matched by a list pattern") };
                        for (i, pe) in elems.iter().enumerate() {
                            let ed = if i < ops.len() { ops[i].clone() } else { orest.clone().unwrap_or_else(any) };
                            let it = self.const_term(Value::int(i as i64));
                            let et = self.term(Term::Prim(Op::Index, vec![*r, it]), ed.clone());
                            let ev = self.mk_res(et, ed, span)?;
                            let t2 = self.match_pat(pe, &ev, env, binds)?;
                            acc = self.tri_and(acc, t2);
                        }
                        if let Some(Some(rn)) = rest {
                            let (lo, hi) = (self.const_term(Value::int(elems.len() as i64)), self.len_term(*r));
                            let rd = Rc::new(Desc::VecT(vec![], Some(orest.clone().unwrap_or_else(any))));
                            let tail = self.term(Term::Prim(Op::Slice, vec![*r, lo, hi]), rd.clone());
                            binds.push((rn.name.clone(), AV::Res(tail, rd)));
                        }
                    }
                }
                Ok(acc)
            }
            PatKind::Map(entries) => {
                let mut mt = MapTy { entries: BTreeMap::new(), pairs: vec![], closed: false };
                let mut typed = Vec::new();
                for en in entries {
                    match en {
                        MapPatEntry::Kw(k, _, _) => {
                            mt.entries.insert(Value::kw(k), (true, any()));
                        }
                        MapPatEntry::Typed(n, t) => {
                            let d = self.eval_type(t, env)?;
                            mt.entries.insert(Value::kw(&n.name), (true, d.clone()));
                            typed.push(d);
                        }
                    }
                }
                if matches!(v, AV::PTag(..) | AV::Known(Value::Tag(..))) {
                    return Ok(Tri::No);
                }
                let d = Rc::new(Desc::MapT(mt));
                let (t, n) = self.test_member(v, &d, span)?;
                if matches!(t, Tri::No) {
                    return Ok(Tri::No);
                }
                let mut acc = t;
                for en in entries {
                    match en {
                        MapPatEntry::Kw(k, pe, _) => {
                            let x = self.apply_kw(k, n.clone(), span)?;
                            let t2 = self.match_pat(pe, &x, env, binds)?;
                            acc = self.tri_and(acc, t2);
                        }
                        MapPatEntry::Typed(nm, _) => {
                            if self.is_bound(&nm.name, env) {
                                return err("E-REBOUND", nm.span, format!("`{}` is already bound", nm.name));
                            }
                            let x = self.apply_kw(&nm.name, n.clone(), span)?;
                            binds.push((nm.name.clone(), x));
                        }
                    }
                }
                Ok(acc)
            }
            PatKind::Typed(inner, t) => {
                let tv = self.eval(t, env)?;
                let d = match &tv {
                    AV::Known(x) if self.setlike(x) || matches!(x, Value::Fn(_) | Value::Tag(..) | Value::Ctor(_)) => self.to_type(&tv, t.span)?,
                    AV::Known(x) => single(x.clone()),
                    // a value only known when the program runs: the same value fits
                    _ => {
                        let t1 = self.fits_pat(v, &tv, span)?;
                        let t2 = self.match_pat(inner, v, env, binds)?;
                        return Ok(self.tri_and(t1, t2));
                    }
                };
                if Self::untestable(&d) {
                    return err("E-UNTESTABLE", t.span, "a pattern cannot test against this set");
                }
                let d = Self::within(&d, v);
                let (t1, n) = self.test_member(v, &d, span)?;
                if matches!(t1, Tri::No) {
                    return Ok(Tri::No);
                }
                let t2 = self.match_pat(inner, &n, env, binds)?;
                Ok(self.tri_and(t1, t2))
            }
        }
    }

    /// A bound such as `> 0` says nothing about what kind of value it bounds. Asked of a
    /// value already known to be in some set, it is that set with the bound.
    pub(crate) fn within(d: &Rc<Desc>, v: &AV) -> Rc<Desc> {
        let AV::Res(_, old) = v else { return d.clone() };
        if matches!(**old, Desc::Union(_) | Desc::Any) {
            return d.clone();
        }
        // several bounds, as in `> 3 & <= 10`, are one inside another
        fn put(d: &Rc<Desc>, old: &Rc<Desc>) -> Option<Rc<Desc>> {
            match &**d {
                Desc::Refine(base, p) if matches!(**base, Desc::Any) => Some(Rc::new(Desc::Refine(old.clone(), p.clone()))),
                Desc::Refine(base, p) => put(base, old).map(|b| Rc::new(Desc::Refine(b, p.clone()))),
                _ => None,
            }
        }
        put(d, old).unwrap_or_else(|| d.clone())
    }

    /// Does the value fit what a pattern stands for: a set, or one value?
    pub(crate) fn fits_pat(&mut self, v: &AV, what: &AV, span: Span) -> R<Tri> {
        match what {
            AV::Known(x) if self.setlike(x) || matches!(x, Value::Fn(_)) => {
                let d = self.to_type(what, span)?;
                Ok(self.test_member(v, &d, span)?.0)
            }
            AV::Known(x) => Ok(self.test_member(v, &single(x.clone()), span)?.0),
            other => {
                let (a, b) = (self.materialize(v, span)?, self.materialize(other, span)?);
                let g = self.term(Term::Same(a, b), self.d_bool.clone());
                let t = self.tri_of(g);
                if let Tri::Test(x) = t {
                    self.learn(x, true, false);
                }
                Ok(t)
            }
        }
    }

    /// The arms of a `match` are not tried in order, so no two may fit the same value.
    /// Returns the order to read them in: the default, if any, last.
    fn match_order(&mut self, arms: &Rc<Vec<Arm>>, env: &Env, v: &AV) -> R<Vec<usize>> {
        let is_default = |cx: &Self, p: &Pat| match &p.kind {
            PatKind::Wild => true,
            PatKind::Name(n) => !cx.is_bound(n, env),
            _ => false,
        };
        let (rest, apart): (Vec<usize>, Vec<usize>) = (0..arms.len()).partition(|i| is_default(self, &arms[*i].pat));
        if rest.len() > 1 {
            return err("E-OVERLAP", arms[rest[1]].pat.span, "two arms of this match fit everything; one default is enough");
        }
        let literal = |p: &Pat| matches!(p.kind, PatKind::Lit(_));
        // which tag an arm asks for, if that is what it does
        let mut tags: Vec<Option<usize>> = Vec::new();
        for p in arms.iter().map(|a| &a.pat) {
            let n = match &p.kind {
                PatKind::Name(n) => Some(n.clone()),
                PatKind::TagApp(n, _) => Some(n.name.clone()),
                _ => None,
            };
            tags.push(match n {
                Some(n) if self.is_bound(&n, env) => match self.lookup(&n, env, p.span) {
                    Ok(AV::Known(Value::Tag(k, None))) | Ok(AV::Known(Value::Ctor(k))) => Some(k.id),
                    _ => None,
                },
                _ => None,
            });
        }
        for (i, a) in apart.iter().enumerate() {
            let m = self.mark();
            let t = self.match_pat(&arms[*a].pat, v, env, &mut Vec::new())?;
            if matches!(t, Tri::No) {
                self.reset(m);
                continue;
            }
            if let Tri::Test(x) = t {
                self.learn(x, true, false);
            }
            for b in &apart[i + 1..] {
                // two different literals never fit the same value
                if literal(&arms[*a].pat) && literal(&arms[*b].pat) {
                    continue;
                }
                // two different tags never fit the same value
                if matches!((tags[*a], tags[*b]), (Some(x), Some(y)) if x != y) {
                    continue;
                }
                let m2 = self.mark();
                let u = self.match_pat(&arms[*b].pat, v, env, &mut Vec::new())?;
                let both = match u {
                    Tri::No => false,
                    Tri::Yes => true,
                    Tri::Test(y) => {
                        self.learn(y, true, false);
                        !self.contradictory()
                    }
                };
                self.reset(m2);
                if both {
                    self.reset(m);
                    return err(
                        "E-OVERLAP",
                        arms[*b].pat.span,
                        "this arm and an earlier one may fit the same value. The arms of a match are not tried in order: make them apart, or use `_` for the rest",
                    );
                }
            }
            self.reset(m);
        }
        Ok(apart.into_iter().chain(rest).collect())
    }

    /// A list of cases applied to a value (spec 9.3).
    pub fn eval_cases(&mut self, arms: &Rc<Vec<Arm>>, env: &Env, v: AV, span: Span) -> R<AV> {
        let subject = self.subject.take();
        if let AV::Choice(c, x, y) = &v {
            let (c, x, y) = (*c, x.clone(), y.clone());
            let (s1, s2) = (subject.clone(), subject);
            // the cases are read once per alternative: one that is unreachable for this
            // alternative may be the one taken for another, so it is not worth a lint
            self.quiet += 1;
            let ra = self.in_branch(c, true, |cx| {
                cx.subject = s1;
                cx.eval_cases(arms, env, (*x).clone(), span)
            });
            let rb = self.in_branch(c, false, |cx| {
                cx.subject = s2;
                cx.eval_cases(arms, env, (*y).clone(), span)
            });
            self.quiet -= 1;
            let (ra, rb) = (ra?, rb?);
            return self.join(c, &ra, &rb, span);
        }
        let strict = arms.first().is_some_and(|a| a.strict);
        let order: Vec<usize> = if strict { self.match_order(arms, env, &v)? } else { (0..arms.len()).collect() };
        let m0 = self.mark();
        let path0 = self.path.len();
        let mut results: Vec<(Option<TermId>, AV)> = Vec::new();
        let mut closed = false;
        for (i, arm) in order.iter().map(|i| (*i, &arms[*i])) {
            self.step(arm.pat.span)?;
            let m = self.mark();
            let mut binds = Vec::new();
            // an arm that is a set: what was matched is, inside the arm, known to be in it
            let set_of_arm = match (&subject, &arm.pat.kind) {
                (Some(_), PatKind::Typed(inner, t)) if matches!(inner.kind, PatKind::Wild) => Some(t.clone()),
                (Some(_), PatKind::Name(n)) if self.is_bound(n, env) => Some(Rc::new(graph_syntax::ExprNode { kind: ExprKind::Name(n.clone()), span: arm.pat.span })),
                _ => None,
            };
            let tri = match set_of_arm {
                Some(t) => {
                    let tv = self.eval(&t, env)?;
                    let d = match &tv {
                        AV::Known(Value::Tag(..) | Value::Ctor(_)) => None,
                        AV::Known(x) if self.setlike(x) || matches!(x, Value::Fn(_)) => Some(self.to_type(&tv, t.span)?),
                        _ => None,
                    };
                    match d {
                        Some(d) if !Self::untestable(&d) => {
                            let d = Self::within(&d, &v);
                            let (t1, n) = self.test_member(&v, &d, arm.pat.span)?;
                            if !matches!(t1, Tri::No) {
                                binds.push((subject.clone().unwrap(), n));
                            }
                            t1
                        }
                        _ => self.match_pat(&arm.pat, &v, env, &mut binds)?,
                    }
                }
                None => self.match_pat(&arm.pat, &v, env, &mut binds)?,
            };
            if matches!(tri, Tri::No) {
                self.reset(m);
                if !matches!(v, AV::Known(_)) && !strict {
                    self.lint("always_fails", arm.pat.span, "this arm never fits");
                }
                continue;
            }
            let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
            for (n, a) in binds {
                scope.vars.borrow_mut().insert(n, Slot::Val(a));
            }
            // a guard: the case is taken only when its condition also holds
            let mut tri = tri;
            if let Some(g) = &arm.guard {
                if let Tri::Test(t) = tri {
                    self.learn(t, true, false);
                }
                match self.eval(g, &scope)? {
                    AV::Known(c) => match self.as_bool(&c) {
                        Some(true) => {}
                        Some(false) => {
                            self.reset(m);
                            continue;
                        }
                        None => return err("E-TYPE", g.span, "the condition of a case must be a `Bool`"),
                    },
                    AV::Res(c, d) if self.include(&d, &self.d_bool.clone(), g.span)? == V3::Yes => {
                        self.learn(c, true, false);
                        tri = match tri {
                            Tri::Test(t) => Tri::Test(self.and_term(t, c)),
                            _ => Tri::Test(c),
                        };
                    }
                    _ => return err("E-TYPE", g.span, "the condition of a case must be a `Bool`"),
                }
            }
            let depth = self.path.len();
            if let Tri::Test(t) = tri {
                self.path.push(t);
            }
            let r = self.eval(&arm.body, &scope).map(|x| self.settle(&x));
            self.path.truncate(depth);
            self.reset(m);
            let r = r?;
            match tri {
                Tri::Yes => {
                    results.push((None, r));
                    closed = true;
                    if i + 1 < arms.len() && !matches!(v, AV::Known(_)) && !strict {
                        self.lint("unreachable_arm", arms[i + 1].pat.span, "this arm is unreachable: an earlier one always fits");
                    }
                    break;
                }
                Tri::Test(t) => {
                    results.push((Some(t), r));
                    self.learn(t, false, false);
                    let nt = self.not_term(t);
                    self.path.push(nt);
                }
                Tri::No => unreachable!(),
            }
        }
        let exhausted = closed || self.contradictory();
        self.path.truncate(path0);
        self.reset(m0);
        if !exhausted {
            let st = self.static_type(&v);
            return err("E-NONEXHAUSTIVE", span, format!("these arms do not cover every value of `{st}`; add a `_` arm"));
        }
        let mut acc = AV::Never;
        for (t, r) in results.into_iter().rev() {
            acc = match t {
                None => r,
                Some(t) => self.join(t, &r, &acc, span)?,
            };
        }
        Ok(acc)
    }
}
