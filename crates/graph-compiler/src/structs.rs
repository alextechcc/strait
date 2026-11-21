//! Structs as the language has them: `{ name: pattern, ... }`.
//!
//! Every field is a set. A field narrowed to one value is known; a field that is still a
//! set of many is not known yet. A struct with fields not yet known is used by writing a
//! new struct that includes it and says more: `{ r: 2.0, ..Shape }`.
//!
//! Inside the compiler such a struct is kept the way the core notation keeps it: as
//! something waiting for those fields. This file is the bridge.

use crate::cx::*;
use crate::facts::V3;
use crate::value::*;
use graph_syntax::surface::{BOTH, FITS};
use graph_syntax::{mentioned_names, Attr, BinOp, Binder, Entry, Expr, ExprKind, ExprNode, Name, Stmt};
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

fn mk(kind: ExprKind, span: Span) -> Expr {
    Rc::new(ExprNode { kind, span })
}

fn name(n: &str, span: Span) -> Expr {
    mk(ExprKind::Name(n.to_string()), span)
}

fn group(e: Expr) -> Expr {
    let span = e.span;
    mk(ExprKind::Comp { stmts: vec![], value: e }, span)
}

fn kw(key: &str, value: Expr, span: Span) -> Entry {
    Entry::Kw { key: key.to_string(), optional: false, value, span }
}

fn stmt(binder: &str, operands: Vec<Expr>, span: Span, attrs: Vec<Attr>) -> Rc<Stmt> {
    Rc::new(Stmt { attrs, operands, binder: Binder::Name(Name { name: binder.to_string(), span }), span })
}

/// `{ ... }` as the surface notation writes it: fields by name, each once.
pub(crate) fn plain_fields(entries: &[Entry]) -> Option<Vec<(&String, &Expr, Span)>> {
    entries
        .iter()
        .map(|en| match en {
            Entry::Kw { key, optional: false, value, span } => Some((key, value, *span)),
            _ => None,
        })
        .collect()
}

fn special(e: &Expr, what: &str) -> Option<(Expr, Expr)> {
    match &e.kind {
        ExprKind::Call(f, args) if args.len() == 2 && matches!(&f.kind, ExprKind::Name(n) if n == what) => Some((args[0].clone(), args[1].clone())),
        _ => None,
    }
}

impl Cx {
    /// Is this value a set of more than it shows: a type, a struct declared with fields
    /// not yet known, or a list or struct that holds one?
    pub(crate) fn setlike(&self, v: &Value) -> bool {
        match v {
            Value::Type(_) => true,
            Value::Fn(c) => self.struct_sets.contains_key(&c.def.id) && c.def.name.is_some() || c.def.name.as_ref().is_some_and(|n| self.is_bound(&format!("__set_{n}"), &c.env)),
            Value::Map(m) => !m.is_empty() && m.values().any(|x| self.setlike(x)),
            _ => false,
        }
    }

    fn av_setlike(&self, v: &AV) -> bool {
        matches!(v, AV::Known(x) if self.setlike(x))
    }

    /// What a field's statement says, when it does not say one value: the set the field
    /// lies in. `None` when the field is given a value.
    fn open_field(&mut self, value: &Expr, own: &[&String], env: &Env) -> Option<Expr> {
        match &value.kind {
            ExprKind::Any | ExprKind::Underscore | ExprKind::Where(..) | ExprKind::Never => return Some(value.clone()),
            ExprKind::Binary(BinOp::Union | BinOp::Both, ..) => return Some(value.clone()),
            ExprKind::Num(_) | ExprKind::F64(_) | ExprKind::F32(_) | ExprKind::Str(_) | ExprKind::Keyword(_) => return None,
            ExprKind::Binary(..) | ExprKind::Unary(..) | ExprKind::If(..) | ExprKind::Cases(_) => return None,
            ExprKind::Comp { stmts, value } if stmts.is_empty() && !matches!(value.kind, ExprKind::Pipeline(_)) => {
                return self.open_field(value, own, env);
            }
            _ => {}
        }
        // said twice: a set and a value is the value; two sets are both
        if let Some((a, b)) = special(value, BOTH) {
            return match (self.open_field(&a, own, env), self.open_field(&b, own, env)) {
                (Some(x), Some(y)) => Some(mk(ExprKind::Binary(BinOp::Both, group(x), group(y)), value.span)),
                _ => None,
            };
        }
        // a value worked out from the other fields is a value
        let mut names = Vec::new();
        mentioned_names(value, &mut names);
        if names.iter().any(|n| own.contains(&n)) {
            return None;
        }
        self.quiet += 1;
        let v = self.eval(value, env);
        self.quiet -= 1;
        match v {
            Ok(v) if self.av_setlike(&v) => Some(value.clone()),
            _ => None,
        }
    }

    /// A struct literal, with the conditions written among its fields.
    pub(crate) fn eval_struct(&mut self, e: &Expr, conds: &[Expr], env: &Env, named: Option<Rc<Stmt>>) -> R<AV> {
        let span = e.span;
        let ExprKind::Map { entries, rest } = &e.kind else { unreachable!() };
        let Some(fields) = plain_fields(entries) else { return self.eval_map(entries, rest.as_ref(), env, span) };
        if let Some(r) = rest {
            // `{ area: Float64, .. }`: at least these fields
            if matches!(r.kind, ExprKind::Any) {
                return self.eval_map(entries, None, env, span);
            }
            if !conds.is_empty() {
                return err("E-UNSUPPORTED", conds[0].span, "a condition is written where a struct is first described, not where it is included");
            }
            return self.include_struct(&fields, r, env, span);
        }
        let own: Vec<&String> = fields.iter().map(|f| f.0).collect();
        let open: Vec<Option<Expr>> = fields.iter().map(|f| self.open_field(f.1, &own, env)).collect();
        if open.iter().all(|o| o.is_none()) {
            return self.known_struct(&fields, conds, env, span);
        }
        let this = named.as_ref().map(|s| s.binder.names()[0].clone());
        let refers_to_itself = this.as_ref().is_some_and(|n| {
            let mut ns = Vec::new();
            fields.iter().for_each(|f| mentioned_names(f.1, &mut ns));
            ns.contains(&n.name)
        });
        let waiting = self.waiting_struct(&fields, &open, conds, this.as_ref().map(|n| n.name.as_str()), refers_to_itself, env, span);
        // As a set, it is the structs with these fields.
        // The fields worked out from others follow from the rest, so they are not part of it.
        let shape: Vec<Entry> = fields.iter().zip(&open).filter_map(|(f, o)| o.clone().map(|t| kw(f.0, t, f.2))).collect();
        let shape = (mk(ExprKind::Map { entries: shape, rest: Some(mk(ExprKind::Any, span)) }, span), env.clone());
        // A named struct whose fields are all still to be said is a type of its own, and
        // a Rust struct of that name. One with fields worked out from others is kept as
        // what waits for its fields.
        let all_open = open.iter().all(|o| o.is_some());
        let (Some(st), false, true) = (&named, refers_to_itself, all_open) else {
            return match &this {
                // it names itself inside: declared under its name, so that the name is in scope
                Some(n) => {
                    let ExprKind::Pipeline(ops) = &waiting.kind else { unreachable!() };
                    let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
                    self.declare(&[stmt(&n.name, ops.clone(), n.span, vec![])], &scope)?;
                    let v = self.lookup(&n.name, &scope, span)?;
                    if let AV::Known(Value::Fn(c)) = &v {
                        self.struct_fns.insert(c.def.id);
                        self.struct_sets.insert(c.def.id, shape);
                    }
                    Ok(v)
                }
                None => {
                    let v = self.eval(&waiting, env)?;
                    if let AV::Known(Value::Fn(c)) = &v {
                        self.struct_fns.insert(c.def.id);
                        self.struct_sets.insert(c.def.id, shape);
                    }
                    Ok(v)
                }
            };
        };
        // A named struct with fields not yet known is a type: its name stands for the set
        // of its values, and a value of it is a Rust struct of that name.
        let typed: Vec<Entry> = fields
            .iter()
            .zip(&open)
            .map(|(f, o)| match o {
                Some(t) => Entry::Typed { name: Name { name: f.0.clone(), span: f.2 }, ty: t.clone() },
                None => kw(f.0, f.1.clone(), f.2),
            })
            .collect();
        let map = mk(ExprKind::Map { entries: typed, rest: None }, span);
        let operand = if conds.is_empty() { map } else { mk(ExprKind::Ascribe(map, mk(ExprKind::Vector { elems: conds.to_vec(), rest: None }, span)), span) };
        let n = this.unwrap();
        let attrs = st.attrs.iter().map(|a| Attr { name: a.name.clone(), args: a.args.clone(), span: a.span }).collect();
        let declared = stmt(&n.name, vec![operand], st.span, attrs);
        let Some(parts) = graph_syntax::as_constructor(&declared, &|_| false) else {
            return err("E-UNSUPPORTED", span, "this struct cannot be declared");
        };
        let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
        let lazies = self.declare(&parts, &scope)?;
        self.force_all(&lazies, &scope)?;
        let v = self.lookup(&n.name, &scope, span)?;
        if let AV::Known(Value::Fn(c)) = &v {
            self.struct_src.insert(c.def.id, (waiting, env.clone()));
        }
        Ok(v)
    }

    /// A struct whose fields are all given. The fields are one scope: each may be worked
    /// out from the others. A field written `x: x` takes the `x` outside.
    fn known_struct(&mut self, fields: &[(&String, &Expr, Span)], conds: &[Expr], env: &Env, span: Span) -> R<AV> {
        let own: Vec<&String> = fields.iter().map(|f| f.0).collect();
        let mut uses_others = !conds.is_empty();
        let mut outside = vec![false; fields.len()];
        for (i, f) in fields.iter().enumerate() {
            let mut ns = Vec::new();
            mentioned_names(f.1, &mut ns);
            outside[i] = ns.contains(f.0);
            uses_others |= ns.iter().any(|n| n != f.0 && own.contains(&n));
        }
        let entries = |value: &dyn Fn(usize) -> Expr| -> Vec<Entry> { fields.iter().enumerate().map(|(i, f)| kw(f.0, value(i), f.2)).collect() };
        if !uses_others {
            let es = entries(&|i| fields[i].1.clone());
            return self.eval_map(&es, None, env, span);
        }
        let scope = new_scope(Some(env.clone()), ScopeKind::Plain);
        let mut stmts = Vec::new();
        for (i, f) in fields.iter().enumerate() {
            if outside[i] {
                let v = self.eval(f.1, env)?;
                scope.vars.borrow_mut().insert(f.0.clone(), Slot::Val(v));
            } else {
                stmts.push(stmt(f.0, vec![f.1.clone()], f.2, vec![]));
            }
        }
        let lazies = self.declare(&stmts, &scope)?;
        lazies.iter().for_each(|l| l.used.set(true));
        for c in conds {
            let holds = match self.eval(c, &scope)? {
                AV::Known(v) => self.as_bool(&v).map(V3::from_bool).unwrap_or(V3::Unknown),
                AV::Res(t, _) => self.prove(t),
                _ => V3::Unknown,
            };
            match holds {
                V3::Yes => {}
                V3::No => return err("E-REFUTED", c.span, "this condition does not hold for these values"),
                V3::Unknown => return err("E-UNPROVEN", c.span, "this condition is not known to hold here; `match` on it first"),
            }
        }
        let es = entries(&|i| name(fields[i].0, fields[i].2));
        self.eval_map(&es, None, &scope, span)
    }

    /// A struct with fields not yet known, in the core notation: the fields still to be
    /// said, sent into the rest.
    #[allow(clippy::too_many_arguments)]
    fn waiting_struct(&mut self, fields: &[(&String, &Expr, Span)], open: &[Option<Expr>], conds: &[Expr], this: Option<&str>, typed_result: bool, env: &Env, span: Span) -> Expr {
        let own: Vec<&String> = fields.iter().map(|f| f.0).collect();
        let mut inputs = Vec::new();
        let mut stmts = Vec::new();
        let mut result = Vec::new();
        let mut types: Vec<Option<Expr>> = Vec::new();
        for (f, o) in fields.iter().zip(open) {
            let n = name(f.0, f.2);
            match o {
                Some(t) => {
                    inputs.push(if matches!(t.kind, ExprKind::Any | ExprKind::Underscore) { n.clone() } else { mk(ExprKind::Ascribe(n.clone(), t.clone()), f.2) });
                    types.push(Some(t.clone()));
                    result.push(kw(f.0, n, f.2));
                }
                None => {
                    // said twice, as a set and as a value: the set is what the field is known to be
                    types.push(special(f.1, BOTH).and_then(|(a, b)| self.open_field(&a, &own, env).or_else(|| self.open_field(&b, &own, env))));
                    let mut ns = Vec::new();
                    mentioned_names(f.1, &mut ns);
                    if ns.contains(f.0) {
                        result.push(kw(f.0, f.1.clone(), f.2));
                    } else {
                        stmts.push(stmt(f.0, vec![f.1.clone()], f.2, vec![]));
                        result.push(kw(f.0, n, f.2));
                    }
                }
            }
        }
        // A field that is some struct with worked-out fields: what arrives says the fields
        // that struct waits for, and the field is that struct with them said.
        let mut arrived: Vec<Rc<Stmt>> = Vec::new();
        for (f, o) in fields.iter().zip(open) {
            let Some(t) = o else { continue };
            self.quiet += 1;
            let tv = self.eval(t, env);
            self.quiet -= 1;
            let Ok(AV::Known(Value::Fn(c))) = tv else { continue };
            if !self.struct_fns.contains(&c.def.id) {
                continue;
            }
            let hidden = format!("__in_{}", f.0);
            arrived.push(stmt(&hidden, vec![name(f.0, f.2)], f.2, vec![]));
            let said: Vec<Entry> = c
                .remaining()
                .iter()
                .map(|i| {
                    let k = &c.def.params[*i].name;
                    kw(k, group(mk(ExprKind::Pipeline(vec![name(&hidden, f.2), mk(ExprKind::Keyword(k.clone()), f.2)]), f.2)), f.2)
                })
                .collect();
            stmts.push(stmt(f.0, vec![mk(ExprKind::Map { entries: said, rest: Some(t.clone()) }, f.2)], f.2, vec![]));
        }
        let mut value = mk(ExprKind::Map { entries: result, rest: None }, span);
        if !conds.is_empty() {
            let mut all = conds[0].clone();
            for c in &conds[1..] {
                all = mk(ExprKind::Binary(BinOp::And, group(all), group(c.clone())), c.span);
            }
            let said = mk(ExprKind::Str(this.unwrap_or("this struct").to_string()), span);
            let checked = mk(ExprKind::Call(name("__require", span), vec![all, said]), span);
            let then = mk(ExprKind::Pipeline(vec![name("__ok", span), group(value)]), span);
            value = mk(ExprKind::Pipeline(vec![checked, then]), span);
        }
        let mut body = mk(ExprKind::Comp { stmts, value }, span);
        if !arrived.is_empty() {
            body = mk(ExprKind::Comp { stmts: arrived, value: body }, span);
        }
        // a struct that includes itself must say what every field is, as a recursion must
        if typed_result && types.iter().all(|t| t.is_some()) {
            let es = fields.iter().zip(&types).map(|(f, t)| kw(f.0, t.clone().unwrap(), f.2)).collect();
            // exactly these fields, written as the core notation closes a struct
            let mut es: Vec<Entry> = es;
            es.push(Entry::Computed { key: mk(ExprKind::Any, span), value: mk(ExprKind::Never, span) });
            body = mk(ExprKind::Ascribe(body, mk(ExprKind::Map { entries: es, rest: None }, span)), span);
        }
        let head = group(mk(ExprKind::Vector { elems: inputs, rest: None }, span));
        mk(ExprKind::Pipeline(vec![head, body]), span)
    }

    /// `{ field: value, ..base }`: a new struct with the fields of `base`, and these said
    /// of them. What is said must lie inside what `base` already says.
    fn include_struct(&mut self, fields: &[(&String, &Expr, Span)], base: &Expr, env: &Env, span: Span) -> R<AV> {
        let bv = self.eval(base, env)?;
        let mut given: Vec<(&String, AV, Span)> = Vec::new();
        for f in fields {
            given.push((f.0, self.eval(f.1, env)?, f.2));
        }
        self.include_value(&bv, given, span)
    }

    /// `{ ..., ..base }.field` where `base` is one of several structs: each is included
    /// and read on its own, so that only the field has to be one kind of value.
    pub(crate) fn include_then_read(&mut self, lit: &Expr, k: &str, env: &Env) -> R<AV> {
        let span = lit.span;
        let ExprKind::Map { entries, rest: Some(base) } = &lit.kind else { unreachable!() };
        let fields = plain_fields(entries).unwrap();
        let bv = self.eval(base, env)?;
        let mut given: Vec<(&String, AV, Span)> = Vec::new();
        for f in &fields {
            given.push((f.0, self.eval(f.1, env)?, f.2));
        }
        self.read_included(&bv, &given, k, span)
    }

    fn read_included(&mut self, bv: &AV, given: &[(&String, AV, Span)], k: &str, span: Span) -> R<AV> {
        if let AV::Choice(c, x, y) = bv {
            let (c, x, y) = (*c, x.clone(), y.clone());
            let ra = self.in_branch(c, true, |cx| cx.read_included(&x, given, k, span))?;
            let rb = self.in_branch(c, false, |cx| cx.read_included(&y, given, k, span))?;
            return self.join(c, &ra, &rb, span);
        }
        let v = self.include_value(bv, given.iter().map(|g| (g.0, g.1.clone(), g.2)).collect(), span)?;
        self.apply_kw(k, v, span)
    }

    fn include_value(&mut self, bv: &AV, given: Vec<(&String, AV, Span)>, span: Span) -> R<AV> {
        if given.is_empty() {
            return Ok(bv.clone());
        }
        match bv {
            AV::Known(Value::Fn(c)) if given.iter().all(|g| c.def.params.iter().any(|p| &p.name == g.0)) => {
                let mut supplied = c.supplied.clone();
                for (k, v, sp) in given {
                    let i = c.def.params.iter().position(|p| &p.name == k).unwrap();
                    if supplied[i].is_some() {
                        return err("E-NOT-NESTED", sp, format!("`{k}` is already said in the struct this includes; a field is said once, or narrowed"));
                    }
                    supplied[i] = Some(v);
                }
                let nc = Rc::new(Closure { def: c.def.clone(), env: c.env.clone(), supplied, key: Default::default() });
                if !nc.remaining().is_empty() {
                    return Ok(AV::Known(Value::Fn(nc)));
                }
                self.run(&nc, span)
            }
            // A library entry is a struct with `of`, what it works on, and `is`, the result.
            AV::Known(Value::Fn(_) | Value::Builtin(_) | Value::Ctor(_) | Value::Extern(_) | Value::Behaviour(..) | Value::Opaque(..) | Value::Type(_)) | AV::Source(_)
                if given.len() == 1 && given[0].0 == "of" =>
            {
                let of = given.into_iter().next().unwrap().1;
                let is = self.apply(bv, of.clone(), span, None)?;
                let mut entries = BTreeMap::new();
                entries.insert(Value::kw("of"), of);
                entries.insert(Value::kw("is"), is);
                Ok(self.struct_of(entries))
            }
            AV::Known(Value::Fn(c)) => {
                let (k, _, sp) = given.iter().find(|g| !c.def.params.iter().any(|p| &p.name == g.0)).unwrap();
                let has: Vec<&str> = c.def.params.iter().map(|p| p.name.as_str()).collect();
                err("E-UNKNOWN-FIELD", *sp, format!("the struct this includes has no field `{k}` still to be said; it has {}", has.join(", ")))
            }
            AV::Known(Value::Map(_)) | AV::PMap(_) => {
                let Some(pm) = Self::to_pmap(bv) else { return err("E-NOT-A-MAP", span, "`..` includes a struct") };
                let mut entries = pm.entries.clone();
                for (k, v, sp) in given {
                    let key = Value::kw(k);
                    match entries.get(&key) {
                        None => {}
                        Some(AV::Known(old)) if matches!(&v, AV::Known(new) if new == old) => {}
                        // a field that is itself not fully known is narrowed by a new one
                        Some(AV::Known(old)) if matches!(old, Value::Fn(_)) || self.setlike(old) => {}
                        Some(_) => {
                            return err("E-NOT-NESTED", sp, format!("`{k}` already has a value in the struct this includes, and this is not the same value"));
                        }
                    }
                    entries.insert(key, v);
                }
                if pm.rest.is_some() {
                    return Ok(AV::PMap(Rc::new(PMapV { entries, rest: pm.rest.clone() })));
                }
                Ok(self.struct_of(entries))
            }
            AV::Choice(c, x, y) => {
                let (c, x, y) = (*c, x.clone(), y.clone());
                let g2: Vec<(&String, AV, Span)> = given.iter().map(|g| (g.0, g.1.clone(), g.2)).collect();
                let ra = self.in_branch(c, true, |cx| cx.include_value(&x, given, span))?;
                let rb = self.in_branch(c, false, |cx| cx.include_value(&y, g2, span))?;
                self.join(c, &ra, &rb, span)
            }
            _ => err("E-NOT-A-MAP", span, "`..` includes a struct; this is not one"),
        }
    }

    pub(crate) fn struct_of(&mut self, entries: BTreeMap<Value, AV>) -> AV {
        if entries.values().all(|v| matches!(v, AV::Known(_))) {
            return AV::Known(Value::map(
                entries
                    .into_iter()
                    .map(|(k, v)| match v {
                        AV::Known(v) => (k, v),
                        _ => unreachable!(),
                    })
                    .collect(),
            ));
        }
        AV::PMap(Rc::new(PMapV { entries, rest: None }))
    }

    /// Two statements about one name: `a: Int32; a: 3;`. One must lie inside the other,
    /// and the name is the inner one.
    pub(crate) fn eval_both(&mut self, a: &Expr, b: &Expr, env: &Env, span: Span) -> R<AV> {
        let av = self.eval(a, env)?;
        if self.av_setlike(&av) {
            let bv = self.eval(b, env)?;
            if !self.av_setlike(&bv) {
                let v = self.eval(&mk(ExprKind::Ascribe(b.clone(), a.clone()), b.span), env)?;
                let d = self.to_type(&av, a.span)?;
                return self.as_stated(v, &d, span);
            }
            let (da, db) = (self.to_type(&av, a.span)?, self.to_type(&bv, b.span)?);
            if self.include(&db, &da, span)? == V3::Yes {
                return Ok(bv);
            }
            if self.include(&da, &db, span)? == V3::Yes {
                return Ok(av);
            }
            return err("E-NOT-NESTED", span, "these two statements about one name do not nest: neither set is inside the other. To mean both, write `A & B`");
        }
        let bv = self.eval(b, env)?;
        if self.av_setlike(&bv) {
            let d = self.to_type(&bv, b.span)?;
            let av = match (&av, crate::types::num_kind(&d)) {
                (AV::Known(Value::Num(_)), Some(k @ (crate::types::NumKind::F64 | crate::types::NumKind::F32))) => self.float_const(&av, k, span)?,
                _ => av,
            };
            self.obligation(&av, &d, span)?;
            return self.as_stated(av, &d, span);
        }
        match (&av, &bv) {
            (AV::Known(x), AV::Known(y)) if x == y => Ok(av),
            _ => err("E-NOT-NESTED", span, "this name is given two values; a name has one"),
        }
    }

    /// A whole number shown to fit a sized set is from then on a number of that size.
    fn as_stated(&mut self, v: AV, d: &Rc<Desc>, span: Span) -> R<AV> {
        match &v {
            AV::Res(r, old) if self.sized_of(d).is_some() && old != d && crate::types::num_kind(old) == Some(crate::types::NumKind::Exact) => self.narrow_to(*r, old, d, span),
            _ => Ok(v),
        }
    }

    /// `left: right` asked as a question: is the left inside the right?
    pub(crate) fn eval_fits(&mut self, l: &Expr, r: &Expr, env: &Env, span: Span) -> R<AV> {
        let (lv, rv) = (self.eval(l, env)?, self.eval(r, env)?);
        if self.av_setlike(&rv) {
            let d = self.to_type(&rv, r.span)?;
            return self.apply(&AV::Known(Value::Type(d)), lv, span, None);
        }
        self.builtin(Builtin::Eq, vec![lv, rv], span)
    }

    pub(crate) fn special_call(&mut self, e: &Expr, env: &Env) -> Option<R<AV>> {
        if let Some((a, b)) = special(e, BOTH) {
            return Some(self.eval_both(&a, &b, env, e.span));
        }
        if let Some((a, b)) = special(e, FITS) {
            return Some(self.eval_fits(&a, &b, env, e.span));
        }
        None
    }
}
