//! Patterns that take values apart (book section 4, "Taking apart") and `match` (section 5).

use super::eval::{err, Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{range, rat, Desc, Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

/// The range of exact numbers a value is known to be in, when it is one.
fn range_of(v: &V) -> Option<(Option<Rat>, Option<Rat>, bool)> {
    match v {
        V::Res(_, s) => range_of(s),
        V::Ty(d) => match &**d {
            Desc::Range { lo, hi, whole } => Some((lo.clone(), hi.clone(), *whole)),
            _ => None,
        },
        _ => None,
    }
}

fn any_list(n: usize, open: bool) -> V {
    V::List(Rc::new(ListV {
        items: vec![V::Any; n],
        tail: if open { Some(V::Any) } else { None },
    }))
}

impl Ev {
    /// The library's shapes a list pattern of `n` items stands for: `Empty` for `[]`,
    /// `Cons & { first: _, rest: … }` for each item, and `List` after `..`.
    fn list_pattern_shape(&mut self, n: usize, open: bool, span: Span) -> R<Option<V>> {
        let get = |ev: &mut Self, name: &str| -> R<Option<V>> {
            match ev.lib_by_name.get(name).copied() {
                Some(i) => Ok(Some(ev.name_value(i)?)),
                None => Ok(None),
            }
        };
        let (Some(cons), Some(mut tail)) = (
            get(self, "Cons")?,
            get(self, if open { "List" } else { "Empty" })?,
        ) else {
            return Ok(None);
        };
        for _ in 0..n {
            let rec = V::Rec(Rc::new(
                [("first".to_string(), V::Any), ("rest".to_string(), tail)]
                    .into_iter()
                    .collect(),
            ));
            tail = self.meet(cons.clone(), rec, span)?;
        }
        Ok(Some(tail))
    }

    /// Takes `v` apart with the pattern `p`: whether it fits, and the names the pattern makes.
    /// In an arm (`arm`), a name is known to be in the arm's set; on the left of a statement,
    /// a name and a set after `&` are statements, so the set narrows the value (section 4).
    pub fn walk(
        &mut self,
        v: &V,
        p: &ast::Pattern,
        env: &Env,
        out: &mut Vec<(String, V)>,
        arm: bool,
    ) -> R<Fit> {
        use ast::PatternKind as P;
        match &p.kind {
            P::Name(n) => {
                // Rust's rule: in an arm, a bare name that means a name of the top level
                // (or of the language or library) is that name's set, and is a test
                if arm && self.is_top_level_name(&n.name, env)? {
                    let s = self.lookup(n, env)?;
                    // a bare name that tests against one known value that is not a tag
                    // (`n: 5`) is easily meant as a new name: a warning, pointing to `^n`
                    if matches!(&s, V::Val(x) if !matches!(x, crate::value::Value::Tag(..))) {
                        let w = super::Error::new("W-PATTERN-CONSTANT", n.span, format!(
                                "`{0}` in this pattern tests against the top-level `{0}`, one value; write `^{0}` to say that is meant, or another name for a new one",
                                n.name
                            ));
                        if !self
                            .warnings
                            .iter()
                            .any(|x| x.message == w.message && x.line() == w.line())
                        {
                            self.warnings.push(w);
                        }
                    }
                    return self.fits(v, &s, n.span);
                }
                out.push((n.name.clone(), v.clone()));
                Ok(Fit::Yes)
            }
            P::Any => Ok(Fit::Yes),
            P::Test(e) => {
                let s = self.eval_pattern_set(e, env)?;
                self.fits(v, &s, e.span)
            }
            P::Within { pattern, set } => {
                // `p & A & B` asks whether the value is in `A & B`: the sets are met first
                // (so `k & Int32 & > 5` asks `> 5` only of numbers)
                let mut s = self.eval(set, env)?;
                let mut pattern = pattern;
                while let P::Within {
                    pattern: inner,
                    set: s2,
                } = &pattern.kind
                {
                    let a = self.eval(s2, env)?;
                    s = self.meet(a, s, s2.span)?;
                    pattern = inner;
                }
                let pattern: &ast::Pattern = pattern;
                // the name before `&` is a new name for the value, unless it means a set of
                // the prelude or the language (`5 is (Int8 & > 200)`): those are the
                // language's words for sets, and stay tests wherever they are written, so
                // that what an arm means does not hang on the names a program defines
                let mut pattern = pattern;
                let any = ast::Pattern {
                    kind: P::Any,
                    span: pattern.span,
                };
                if let P::Name(n) = &pattern.kind {
                    if arm && self.is_prelude_name(n, env) {
                        let named = self.lookup(n, env)?;
                        s = self.meet(named, s, n.span)?;
                        pattern = &any;
                    }
                }
                let f = self.fits(v, &s, set.span)?;
                if f == Fit::No {
                    self.walk(&V::Never, pattern, env, out, arm)?;
                    return Ok(Fit::No);
                }
                // a value wholly in the set is already narrowed (a list that arrives keeps
                // what is known of its members)
                let nv = if f == Fit::Yes {
                    v.clone()
                } else if arm {
                    self.narrow(v, &s, set.span)?
                } else {
                    self.meet(v.clone(), s, set.span)?
                };
                // `n & Set` names the value: the name before `&` is always a new name
                let f2 = match &pattern.kind {
                    P::Name(n) => {
                        out.push((n.name.clone(), nv));
                        Fit::Yes
                    }
                    _ => self.walk(&nv, pattern, env, out, arm)?,
                };
                Ok(self.fit_and(f, f2))
            }
            P::List { items, rest } => {
                // a list with no end: members written first are read one by one; a pattern
                // that asks for an end does not fit (section 8)
                if matches!(v, V::Gen(..) | V::List(_)) && self.list_ends(v)? == Some(false) {
                    let Some(r) = rest else {
                        for it in items {
                            self.walk(&V::Never, it, env, out, arm)?;
                        }
                        return Ok(Fit::No);
                    };
                    let mut acc = Fit::Yes;
                    let mut cur = v.clone();
                    for it in items {
                        let first = self.get_field(cur.clone(), "first", it.span)?;
                        let fi = self.walk(&first, it, env, out, arm)?;
                        acc = self.fit_and(acc, fi);
                        cur = self.get_field(cur, "rest", it.span)?;
                    }
                    let fr = self.walk(&cur, r, env, out, arm)?;
                    return Ok(self.fit_and(acc, fr));
                }
                let mut shape = any_list(items.len(), rest.is_some());
                let mut f = self.fits(v, &shape, p.span)?;
                if f == Fit::No && !matches!(v, V::List(_) | V::Never) {
                    // A list written out as a struct (`Cons & { first: 10, rest: Empty }`):
                    // the pattern is short for the library's shapes, `[]` for `Empty` and
                    // `[a, ..r]` for `Cons & { first: a, rest: r }` (OPEN_QUESTIONS 6).
                    if let Some(s) = self.list_pattern_shape(items.len(), rest.is_some(), p.span)? {
                        f = self.fits(v, &s, p.span)?;
                        shape = s;
                    }
                }
                if f == Fit::No {
                    for it in items {
                        self.walk(&V::Never, it, env, out, arm)?;
                    }
                    if let Some(r) = rest {
                        self.walk(&V::Never, r, env, out, arm)?;
                    }
                    return Ok(Fit::No);
                }
                // a value wholly in the shape is already narrowed
                let nv = if f == Fit::Yes {
                    v.clone()
                } else {
                    self.narrow(v, &shape, p.span)?
                };
                let mut acc = f;
                let mut cur = nv;
                for it in items {
                    let first = self.get_field(cur.clone(), "first", it.span)?;
                    let fi = self.walk(&first, it, env, out, arm)?;
                    acc = self.fit_and(acc, fi);
                    cur = self.get_field(cur, "rest", it.span)?;
                }
                if let Some(r) = rest {
                    let fr = self.walk(&cur, r, env, out, arm)?;
                    acc = self.fit_and(acc, fr);
                }
                Ok(acc)
            }
            P::Seq { parts } => {
                // members after a `..` are counted from the end, and a list with no end has
                // none (section 8)
                if matches!(v, V::Gen(..) | V::List(_)) && self.list_ends(v)? == Some(false) {
                    for q in parts {
                        self.walk(&V::Never, q.inner(), env, out, arm)?;
                    }
                    return Ok(Fit::No);
                }
                self.walk_seq(v, p, parts, env, out, arm)
            }
            P::Struct { fields } => {
                let shape = V::Rec(Rc::new(
                    fields
                        .iter()
                        .map(|f| (f.field.name.clone(), V::Any))
                        .collect(),
                ));
                let f = self.fits(v, &shape, p.span)?;
                if f == Fit::No {
                    for fp in fields {
                        self.walk(&V::Never, &fp.pattern, env, out, arm)?;
                    }
                    return Ok(Fit::No);
                }
                let nv = self.narrow(v, &shape, p.span)?;
                let mut acc = f;
                for fp in fields {
                    let x = self.get_field(nv.clone(), &fp.field.name, fp.field.span)?;
                    let fi = self.walk(&x, &fp.pattern, env, out, arm)?;
                    acc = self.fit_and(acc, fi);
                }
                Ok(acc)
            }
        }
    }

    /// `v`, known to be in `s` (inside an arm that fits): nothing is assumed beyond that.
    pub fn narrow(&mut self, v: &V, s: &V, span: Span) -> R<V> {
        match v {
            V::Never => Ok(V::Never),
            V::Res(t, vs) => {
                let m = self.meet_sets((**vs).clone(), s.clone(), span)?;
                self.res_in(*t, m)
            }
            V::Choice(c, a, b) => {
                let fa = self.fits(a, s, span)?;
                let fb = self.fits(b, s, span)?;
                if fa == Fit::No {
                    return self.narrow(b, s, span);
                }
                if fb == Fit::No {
                    return self.narrow(a, s, span);
                }
                let x = self.narrow(a, s, span)?;
                let y = self.narrow(b, s, span)?;
                Ok(V::Choice(*c, Rc::new(x), Rc::new(y)))
            }
            V::Guarded(_, x) => self.narrow(x, s, span),
            V::Struct(_) | V::List(_) if matches!(s, V::Rec(_)) => Ok(v.clone()),
            // a test with its subject left out (`.x > 2`) has been asked of the value; what
            // it says is about what is read from the value, so the value is kept as it is
            V::Struct(_) | V::List(_) if matches!(s, V::Sect(_)) => Ok(v.clone()),
            V::List(_) if matches!(s, V::List(l) if l.items.iter().all(|i| matches!(i, V::Any))) => {
                Ok(v.clone())
            }
            _ => {
                let r = self.meet(v.clone(), s.clone(), span)?;
                Ok(match r {
                    V::Guarded(_, x) => (*x).clone(),
                    other => other,
                })
            }
        }
    }

    /// The set a pattern fits, for seeing whether two arms can both fit.
    fn pat_set(&mut self, p: &ast::Pattern, env: &Env) -> R<V> {
        use ast::PatternKind as P;
        Ok(match &p.kind {
            P::Name(n) => {
                if self.is_top_level_name(&n.name, env)? {
                    self.lookup(n, env)?
                } else {
                    V::Any
                }
            }
            P::Any => V::Any,
            P::Test(e) => self.eval_pattern_set(e, env)?,
            P::Within { pattern, set } => {
                let a = match &pattern.kind {
                    P::Name(n) if !self.is_prelude_name(n, env) => V::Any,
                    _ => self.pat_set(pattern, env)?,
                };
                let b = self.eval(set, env)?;
                self.meet(a, b, set.span)?
            }
            P::List { items, rest } => {
                let mut its = Vec::new();
                for it in items {
                    its.push(self.pat_set(it, env)?);
                }
                let tail = match rest {
                    Some(r) => Some(self.pat_set(r, env)?),
                    None => None,
                };
                V::List(Rc::new(ListV { items: its, tail }))
            }
            P::Struct { fields } => {
                let mut fs = Vec::new();
                for f in fields {
                    fs.push((f.field.name.clone(), self.pat_set(&f.pattern, env)?));
                }
                V::Rec(Rc::new(fs))
            }
            P::Seq { parts } => {
                let mut ps = Vec::new();
                for x in parts {
                    match x {
                        ast::Part::One(q) => ps.push(SeqPart::One(self.pat_set(q, env)?)),
                        ast::Part::Spread(q) => ps.push(SeqPart::Many(self.pat_set(q, env)?)),
                    }
                }
                self.seq(ps, p.span)?
            }
        })
    }

    /// `[first, ..middle, last]` (section 4): a list pattern with `..` before the end. The
    /// parts take the list in turn; a part after `..` takes some members, as a list. A pattern
    /// that names things must fit a value in one way only, since a name holds one value.
    fn walk_seq(
        &mut self,
        v: &V,
        p: &ast::Pattern,
        parts: &[ast::Part<ast::Pattern>],
        env: &Env,
        out: &mut Vec<(String, V)>,
        arm: bool,
    ) -> R<Fit> {
        let names = !p.names().is_empty();
        let items = if super::lists::is_list_value(v) && self.list_ends(v)? == Some(true) {
            self.list_items(v, p.span)?
        } else {
            None
        };
        let Some(items) = items else {
            // a list made of parts from Rust, taken apart where its parts are kept
            if let V::Res(t, set) = v {
                // several parts of any length: the pattern's parts are the list's parts
                if let Some(ps) = super::listsets::parts_of(set) {
                    let aligned = ps.len() == parts.len()
                        && ps.iter().zip(parts).all(|(a, b)| {
                            matches!(a, super::listsets::LPart::Rep { .. }) == b.is_spread()
                        });
                    if aligned {
                        let t = *t;
                        let mut acc = Fit::Yes;
                        for (i, x) in parts.iter().enumerate() {
                            let val = self.parts_value(t, &ps, i)?;
                            let f = self.walk(&val, x.inner(), env, out, arm)?;
                            acc = self.fit_and(acc, f);
                        }
                        return Ok(acc);
                    }
                }
                if let Some(l) = super::listsets::layout_of(set) {
                    if let Some(vals) = self.layout_parts(*t, &l, parts)? {
                        let mut acc = Fit::Yes;
                        for (x, val) in parts.iter().zip(vals) {
                            let f = self.walk(&val, x.inner(), env, out, arm)?;
                            acc = self.fit_and(acc, f);
                        }
                        return Ok(acc);
                    }
                }
            }
            // a list from Rust kept in one `Vec`: the members before `..` read from the
            // front, those after it from the end, and the part between as a part of the list,
            // all where the list has at least as many members as the pattern names
            if let V::Res(t, set) = v {
                let spreads = parts.iter().filter(|x| x.is_spread()).count();
                if let (Some(member), 1) = (self.res_member_set(set), spreads) {
                    if super::listsets::layout_of(set).is_none() {
                        let t = *t;
                        let vals = self.from_ends(t, &member, parts)?;
                        let (c, vals) = vals;
                        let fit = self.fit_of_term(c);
                        if fit == Fit::No {
                            for x in parts {
                                self.walk(&V::Never, x.inner(), env, out, arm)?;
                            }
                            return Ok(Fit::No);
                        }
                        let mut acc = fit;
                        for (x, val) in parts.iter().zip(vals) {
                            // outside an arm, a name is empty where the list is too short
                            let val = match fit {
                                Fit::Test(c) if !arm => super::eval::guard(c, val),
                                _ => val,
                            };
                            let f = self.walk(&val, x.inner(), env, out, arm)?;
                            acc = self.fit_and(acc, f);
                        }
                        return Ok(acc);
                    }
                }
            }
            // a set, or a list whose members are not all known: asked of the pattern's set
            let s = self.pat_set(p, env)?;
            let f = self.fits(v, &s, p.span)?;
            if f == Fit::No || matches!(v, V::Never) {
                for x in parts {
                    self.walk(&V::Never, x.inner(), env, out, arm)?;
                }
                return Ok(Fit::No);
            }
            if names {
                return super::eval::unsupported(
                    p.span,
                    "taking apart with `..` before the end a list whose members are not known when compiling",
                );
            }
            return Ok(f);
        };
        // every way the parts can take the members in turn
        let n = items.len();
        let mut ways: Vec<Vec<(usize, usize)>> = Vec::new();
        let mut cur: Vec<(usize, usize)> = Vec::new();
        split_ways(parts, 0, 0, n, &mut cur, &mut ways);
        if ways.len() > 100_000 {
            return super::eval::unsupported(p.span, "a list pattern that can take this list in so many ways");
        }
        let mut fitting: Vec<(usize, Fit)> = Vec::new();
        for (w, way) in ways.iter().enumerate() {
            let mut scratch = Vec::new();
            let mut acc = Fit::Yes;
            for (x, (a, b)) in parts.iter().zip(way) {
                let piece = match x {
                    ast::Part::One(_) => items[*a].clone(),
                    ast::Part::Spread(_) => super::lists::list_of(items[*a..*b].to_vec()),
                };
                let f = self.walk(&piece, x.inner(), env, &mut scratch, arm)?;
                acc = self.fit_and(acc, f);
                if acc == Fit::No {
                    break;
                }
            }
            if acc != Fit::No {
                fitting.push((w, acc));
            }
        }
        if fitting.is_empty() {
            for x in parts {
                self.walk(&V::Never, x.inner(), env, out, arm)?;
            }
            return Ok(Fit::No);
        }
        if names && fitting.len() > 1 {
            return Err(super::Error::new(
                "E-PATTERN",
                p.span,
                format!(
                    "this pattern fits the list in {} ways, so the names it makes would each hold more than one value",
                    fitting.len()
                ),
            )
            .with_because("a pattern that names things must fit in one way only (section 4)")
            .with_help("say where one of the parts ends, as in `[first, ..rest]` or `[..front, last]`"));
        }
        if !names {
            let mut acc = Fit::No;
            for (_, f) in &fitting {
                acc = self.fit_or(acc, *f);
            }
            return Ok(acc);
        }
        let way = ways[fitting[0].0].clone();
        let mut acc = Fit::Yes;
        for (x, (a, b)) in parts.iter().zip(&way) {
            let piece = match x {
                ast::Part::One(_) => items[*a].clone(),
                ast::Part::Spread(_) => super::lists::list_of(items[*a..*b].to_vec()),
            };
            let f = self.walk(&piece, x.inner(), env, out, arm)?;
            acc = self.fit_and(acc, f);
        }
        Ok(acc)
    }

    /// `match subject { arms }` (section 5).
    pub fn eval_match(
        &mut self,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        env: &Env,
        span: Span,
    ) -> R<V> {
        let sv = self.eval(subject, env)?;
        let sv = self.need(sv, subject.span)?;
        if sv.is_never() {
            return Ok(V::Never);
        }
        let sv = match sv {
            // a value that may be empty: the arms are about the value where there is one
            V::Guarded(_, x) => (*x).clone(),
            other => other,
        };
        // a new name that hides another name and is never used fits anything, which is
        // rarely what was meant (`a is b` with `b` a field): refused (OPEN_QUESTIONS 40)
        for a in arms {
            self.check_hiding_names(a, env)?;
        }
        let mut is_default = Vec::with_capacity(arms.len());
        for a in arms {
            is_default.push(match &a.pattern.kind {
                ast::PatternKind::Any => true,
                ast::PatternKind::Name(n) => !self.is_top_level_name(&n.name, env)?,
                _ => false,
            });
        }
        let defaults: Vec<usize> = (0..arms.len()).filter(|i| is_default[*i]).collect();
        if defaults.len() > 1 {
            return Err(super::Error::new(
                "E-MATCH",
                arms[defaults[1]].span,
                format!(
                    "this arm is never taken: the arm on line {} is only a name too, and takes every value no other arm fits",
                    ast::line(arms[defaults[0]].span)
                ),
            )
            .with_because("a `match` has at most one arm that is only a name (section 5)")
            .with_help("remove one of the two arms"));
        }
        let default = defaults.first().copied();
        let others: Vec<usize> = (0..arms.len()).filter(|i| !is_default[*i]).collect();
        let mut fits = Vec::new();
        for &i in &others {
            let mut scratch = Vec::new();
            let f = self.walk(&sv, &arms[i].pattern, env, &mut scratch, true)?;
            // a name said twice in the pattern is one name: the pieces must be the same value
            // (section 4: a pattern means the same in every place)
            let f = self.repeated_names_fit(f, &scratch, arms[i].span)?;
            let f = if f == Fit::Partly { Fit::No } else { f };
            fits.push(f);
        }
        // a value must not fit two arms (section 5)
        for a in 0..others.len() {
            for b in a + 1..others.len() {
                let (fa, fb) = (fits[a], fits[b]);
                if fa == Fit::No || fb == Fit::No {
                    continue;
                }
                let (ia, ib) = (others[a], others[b]);
                if fa == Fit::Yes && fb == Fit::Yes {
                    let what = match self.short_value(&sv) {
                        Some(w) => format!("`{w}`"),
                        None => "the value".to_string(),
                    };
                    return Err(super::Error::new(
                        "E-MATCH",
                        arms[ib].span,
                        format!(
                            "{what} fits two arms of this `match`: this one and the arm on line {}",
                            ast::line(arms[ia].span)
                        ),
                    )
                    .with_because("a value must fit one arm only (section 5)")
                    .with_help("narrow one of the two patterns so that they have nothing in common"));
                }
                let pa = self.pat_set(&arms[ia].pattern, env)?;
                let pb = self.pat_set(&arms[ib].pattern, env)?;
                if self.disjoint(&pa, &pb)? {
                    continue;
                }
                if let (Some(ta), Some(tb)) = (self.fit_term(fa), self.fit_term(fb)) {
                    let m = self.cx.mark();
                    self.cx.learn(ta, true, false);
                    let apart = self.cx.contradictory() || self.cx.prove(tb) == V3::No;
                    self.cx.reset(m);
                    if apart {
                        continue;
                    }
                }
                return Err(super::Error::new("E-MATCH", arms[ib].span, format!(
                    "the compiler cannot see that no value fits both this arm and the arm on line {}",
                    ast::line(arms[ia].span)
                ))
                .with_because("a value must fit one arm only (section 5)")
                .with_help("narrow one of the two patterns so that they have nothing in common"));
            }
        }
        let yes: Vec<usize> = (0..others.len()).filter(|k| fits[*k] == Fit::Yes).collect();
        if let Some(&k) = yes.first() {
            return self.take_arm(&sv, &arms[others[k]], env);
        }
        let tests: Vec<usize> = (0..others.len())
            .filter(|k| matches!(fits[*k], Fit::Test(_)))
            .collect();
        if tests.is_empty() {
            // decided while compiling: no arm but the default fits
            return match default {
                Some(d) => {
                    let ex = self.excluded(&sv, &others, arms, env)?;
                    self.take_default(&ex, &arms[d], env)
                }
                // the arms must cover everything the value is known to be (section 5)
                None => {
                    let what = match self.short_value(&sv) {
                        Some(w) => format!(" `{w}`"),
                        None => {
                            let t = self.set_text(&sv, 0);
                            if t.len() <= 60 {
                                format!(" (in `{t}`)")
                            } else {
                                String::new()
                            }
                        }
                    };
                    let subject_text = super::eval::quoted(subject);
                    let of = if what.contains(&subject_text.trim_matches('`').to_string()) {
                        String::new()
                    } else {
                        format!(" {subject_text} is")
                    };
                    Err(super::Error::new(
                        "E-MATCH",
                        span,
                        format!("no arm of this `match` fits the value{of}{what}"),
                    )
                    .with_because("the arms must cover everything the value is known to be (section 5)")
                    .with_help("add an arm for it, or `_ => never` to give no value there"))
                }
            };
        }
        // decided as the program runs: the arms must cover everything the value is known to
        // be, counting what the structs around the `match` say about it (section 5)
        if default.is_none() {
            let mut covered = self.covered(&tests, &fits)?;
            if !covered {
                covered = self.covered_by_conditions(&tests, &fits, env)?;
            }
            if !covered {
                // arms that are sets of texts: their union must match every text the value
                // could be, decided with automata (`regex.rs`)
                let ra: Vec<&ast::Arm> = others.iter().map(|i| &arms[*i]).collect();
                covered = self.text_arms_cover(&sv, &ra, env)?;
            }
            if !covered {
                // what is left of the value's set once every arm's set is taken away: nothing
                // left means the arms cover it (`true`/`false` of a Bool, the tags of a
                // choice, `Int32`/`Str` of `Int32 | Str`)
                let left = self.excluded(&sv, &others, arms, env)?;
                covered = left.is_never();
                if !covered {
                    let ra: Vec<&ast::Arm> = others.iter().map(|i| &arms[*i]).collect();
                    let missing = self.not_covered(&sv, &left, &ra, env)?;
                    let set = self.set_text(&sv, 0);
                    let mut e = super::Error::new(
                        "E-MATCH",
                        span,
                        format!(
                            "the arms of this `match` do not cover everything {} could be{missing}",
                            super::eval::quoted(subject)
                        ),
                    );
                    if set.len() <= 60 {
                        e = e.with_because(format!("{} is in `{set}`", super::eval::quoted(subject)));
                    }
                    return Err(e.with_help(
                        "add an arm for what is left, an arm that is only a name such as `_`, or `_ => never` to give no value there",
                    ));
                }
            }
        }
        self.residual += 1;
        let r = (|| -> R<V> {
            let mut results: Vec<(Option<crate::value::TermId>, V)> = Vec::new();
            for &k in &tests {
                let Fit::Test(t) = fits[k] else {
                    unreachable!()
                };
                let r = self.take_arm(&sv, &arms[others[k]], env)?;
                results.push((Some(t), r));
            }
            if let Some(d) = default {
                let ex = self.excluded(&sv, &others, arms, env)?;
                let r = self.take_default(&ex, &arms[d], env)?;
                results.push((None, r));
            }
            let mut acc: Option<V> = None;
            for (t, r) in results.into_iter().rev() {
                // the last result needs no test: it is the default, or the arms cover
                // everything and no two fit
                acc = Some(match acc {
                    None => r,
                    Some(rest) => self.choice(t.unwrap(), r, rest),
                });
            }
            Ok(acc.unwrap_or(V::Never))
        })();
        self.residual -= 1;
        r
    }

    /// `f`, with each name the pattern made more than once asked to be one value.
    fn repeated_names_fit(&mut self, f: Fit, binds: &[(String, V)], span: Span) -> R<Fit> {
        let mut acc = f;
        for (k, (n, v)) in binds.iter().enumerate() {
            if let Some((_, first)) = binds[..k].iter().find(|(m, _)| m == n) {
                let same = self.fits(v, first, span)?;
                acc = self.fit_and(acc, same);
            }
        }
        Ok(acc)
    }

    /// Whether a bare name in an arm means a name of the top level: the nearest name of that
    /// spelling is a statement of the file, or a name the language or the library gives.
    /// Any other bare name (one an outer arm made, a field of a struct around the arm, or a
    /// name that is nowhere) makes a new name (Rust's rule for patterns).
    pub fn is_top_level_name(&mut self, name: &str, env: &Env) -> R<bool> {
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            match &e.frame {
                Frame::Struct { group, .. } => {
                    if group.names.borrow().contains(name) {
                        return Ok(false);
                    }
                }
                Frame::Local(m) => {
                    if m.contains_key(name) {
                        return Ok(false);
                    }
                }
                Frame::Member { name: n, .. } => {
                    if n == name {
                        return Ok(false);
                    }
                }
                // the file's names, then the prelude's (the scope after a file's own)
                Frame::File => {
                    if self.by_name.contains_key(name) || self.lib_by_name.contains_key(name) {
                        return Ok(true);
                    }
                }
                // an included file's own names, and those of the files it includes
                // (section 3); then the library's
                Frame::Scope(k) => {
                    if self.scope_seen[*k].contains_key(name) || self.lib_by_name.contains_key(name)
                    {
                        return Ok(true);
                    }
                }
                Frame::Library => {
                    if self.lib_by_name.contains_key(name) {
                        return Ok(true);
                    }
                }
            }
            cur = e.parent.clone();
        }
        // the prelude's names are seen everywhere a program is
        Ok(self.lib_by_name.contains_key(name) || self.builtin(name).is_some())
    }

    /// The set a test in a pattern writes. `^name` there is the set `name` already is: the
    /// nearest `name` would be the new name the pattern makes, so `^` takes the one visible
    /// where the pattern is written (OPEN_QUESTIONS 40).
    fn eval_pattern_set(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        if let ast::ExprKind::Outer { name, up } = &e.kind {
            let inner = if *up <= 1 {
                ast::Expr {
                    kind: ast::ExprKind::Name(name.clone()),
                    span: e.span,
                }
            } else {
                ast::Expr {
                    kind: ast::ExprKind::Outer {
                        name: name.clone(),
                        up: up - 1,
                    },
                    span: e.span,
                }
            };
            return self.eval(&inner, env);
        }
        self.eval(e, env)
    }

    /// Whether `name`, written where `env` is, means a set of the prelude or of the language
    /// (`Int8`, `Numeric`, `Str`), not a name of the program or of a pattern.
    pub fn is_prelude_name(&mut self, name: &ast::Name, env: &Env) -> bool {
        match self.meaning(name, env, 0) {
            super::eval::Meaning::Def { i, .. } => self.defs[i].lib,
            super::eval::Meaning::Outside => self.builtin(&name.name).is_some(),
            _ => false,
        }
    }

    /// Refuses a name an arm's pattern makes that hides another name of the same spelling
    /// and is used nowhere in the arm.
    pub(crate) fn check_hiding_names(&mut self, arm: &ast::Arm, env: &Env) -> R<()> {
        let names: Vec<ast::Name> = arm.pattern.names().into_iter().cloned().collect();
        for n in &names {
            // a bare top-level name is a test, not a new name
            let bare = matches!(&arm.pattern.kind, ast::PatternKind::Name(m) if m.name == n.name)
                || pattern_has_bare(&arm.pattern, &n.name);
            if bare && self.is_top_level_name(&n.name, env)? {
                continue;
            }
            if self.is_prelude_name(n, env) && pattern_has_within_name(&arm.pattern, &n.name) {
                continue;
            }
            if names.iter().filter(|m| m.name == n.name).count() > 1 {
                continue;
            }
            if !self.hides_a_name(&n.name, env) {
                continue;
            }
            if super::strict::expr_uses(&arm.result, &n.name) {
                continue;
            }
            return err(
                "E-PATTERN",
                n.span,
                format!(
                    "`{0}` here makes a new name, which fits anything, and hides the `{0}` around it; it is not used. To test against the `{0}` around it, write `^{0}` (or `== {0}` to compare); to fit anything, write `_`",
                    n.name
                ),
            );
        }
        Ok(())
    }

    /// Whether a name of this spelling is already there around `env`.
    fn hides_a_name(&mut self, name: &str, env: &Env) -> bool {
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            let found = match &e.frame {
                Frame::Struct { group, .. } => group.names.borrow().contains(name),
                Frame::Local(m) => m.contains_key(name),
                Frame::Member { name: n, .. } => n == name,
                Frame::File => self.by_name.contains_key(name),
                Frame::Scope(k) => {
                    self.scope_seen[*k].contains_key(name) || self.lib_by_name.contains_key(name)
                }
                Frame::Library => self.lib_by_name.contains_key(name),
            };
            if found {
                return true;
            }
            cur = e.parent.clone();
        }
        false
    }

    /// Whether the compiler can see that some arm always fits.
    fn covered(&mut self, tests: &[usize], fits: &[Fit]) -> R<bool> {
        let terms: Vec<_> = tests
            .iter()
            .map(|k| match fits[*k] {
                Fit::Test(t) => t,
                _ => unreachable!(),
            })
            .collect();
        // the last arm first: when the others leave only it, that is one try (the arms are
        // usually written so); the others only when it is not
        for last in (0..terms.len()).rev() {
            let m = self.cx.mark();
            for (j, t) in terms.iter().enumerate() {
                if j != last {
                    self.cx.learn(*t, false, false);
                }
            }
            let ok = self.cx.contradictory() || self.cx.prove(terms[last]) == V3::Yes;
            self.cx.reset(m);
            if ok {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether some arm always fits once what the structs around the `match` say holds:
    /// their conditions (`n > 0: true`) are part of what the value is known to be
    /// (section 5). A condition is used only when the fields it reads are given or already
    /// worked out, so that asking it never needs the field being worked out.
    fn covered_by_conditions(&mut self, tests: &[usize], fits: &[Fit], env: &Env) -> R<bool> {
        let mut terms = Vec::new();
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            if let Frame::Struct { this, .. } = &e.frame {
                for c in self.safe_conditions(this)? {
                    match c {
                        // the struct has no value at all: nothing here is ever asked
                        None => return Ok(true),
                        Some(t) => terms.push(t),
                    }
                }
            }
            cur = e.parent.clone();
        }
        if terms.is_empty() {
            return Ok(false);
        }
        let m = self.cx.mark();
        for t in &terms {
            self.cx.learn(*t, true, false);
        }
        let r = if self.cx.contradictory() {
            Ok(true)
        } else {
            self.covered(tests, fits)
        };
        self.cx.reset(m);
        r
    }

    /// The conditions of a struct that can be asked without working out a field not worked
    /// out yet, as Bool terms (`None`: a condition known not to hold).
    fn safe_conditions(&mut self, sv: &Rc<StructV>) -> R<Vec<Option<crate::value::TermId>>> {
        let mut out = Vec::new();
        for i in 0..sv.pieces.len() {
            let p = sv.pieces[i].clone();
            let Piece::Lit {
                lit,
                env,
                group,
                skip,
                ..
            } = p
            else {
                continue;
            };
            let env2 = push(
                &env,
                Frame::Struct {
                    group,
                    this: sv.clone(),
                },
            );
            for c in &lit.conds {
                let ast::Left::Condition(l) = &c.left else {
                    continue;
                };
                let mut names = super::strict::free_names(l);
                names.extend(super::strict::free_names(&c.right));
                let ready = names.iter().all(|n| {
                    if !sv.has(n) || skip.contains(n) {
                        return true;
                    }
                    match sv.memo.borrow().get(n) {
                        Some(Slot::Done(_)) => return true,
                        Some(_) => return false,
                        None => {}
                    }
                    self.field_is_input(sv, n)
                });
                if !ready {
                    continue;
                }
                self.lenient += 1;
                let r = (|| -> R<Fit> {
                    let a = self.eval(l, &env2)?;
                    let a = self.need(a, l.span)?;
                    let b = self.eval(&c.right, &env2)?;
                    // `n > 0: true` says the Bool `n > 0` holds: that term itself
                    if let (V::Res(t, _), Some(want)) = (&a, b.bool_val()) {
                        let t = if want { *t } else { self.cx.not_term(*t) };
                        return Ok(Fit::Test(t));
                    }
                    self.condition_fit(&a, &b, c.span)
                })();
                self.lenient -= 1;
                match r {
                    Ok(Fit::Test(t)) => out.push(Some(t)),
                    Ok(Fit::No) => out.push(None),
                    // a condition that holds, or one that cannot be asked here, says nothing
                    _ => {}
                }
            }
        }
        Ok(out)
    }

    /// What the arms leave out, for the message of a `match` that does not cover its value:
    /// a text no arm matches (found with automata), or the set left once every arm's set is
    /// taken away, when that is narrower than the value's own set.
    fn not_covered(&mut self, sv: &V, left: &V, arms: &[&ast::Arm], env: &Env) -> R<String> {
        if let Some(t) = self.text_not_covered(sv, arms, env)? {
            return Ok(format!(
                ": no arm fits the text {}",
                super::show::fmt_value(&Value::Str(Rc::from(t.as_str())))
            ));
        }
        let all = self.set_text(sv, 0);
        let rest = match (range_of(sv), range_of(left)) {
            // the part of a range left over, said by the bound the arms did not reach
            (Some((lo0, hi0, _)), Some((lo, hi, whole))) if lo != hi => {
                let one = if whole { rat(1) } else { rat(0) };
                let (lt, gt) = if whole { ("<", ">") } else { ("<=", ">=") };
                match (lo == lo0, hi == hi0, &lo, &hi) {
                    (true, false, _, Some(h)) => {
                        format!("{lt} {}", super::show::fmt_rat(&(h + &one)))
                    }
                    (false, true, Some(l), _) => {
                        format!("{gt} {}", super::show::fmt_rat(&(l - &one)))
                    }
                    _ => self.set_text(left, 0),
                }
            }
            _ => self.set_text(left, 0),
        };
        if let Some((Some(l), Some(h), _)) = range_of(left) {
            if l == h {
                return Ok(format!(
                    ": no arm fits the value {}",
                    super::show::fmt_rat(&l)
                ));
            }
        }
        let one = match left {
            V::Res(_, x) => (**x).clone(),
            other => other.clone(),
        };
        if let V::Val(x) = &one {
            return Ok(format!(
                ": no arm fits the value {}",
                super::show::fmt_value(x)
            ));
        }
        if rest != all && rest != "_" && rest.len() <= 80 {
            return Ok(format!(": no arm fits the values `{rest}`"));
        }
        Ok(String::new())
    }

    fn take_arm(&mut self, sv: &V, arm: &ast::Arm, env: &Env) -> R<V> {
        let mut binds = Vec::new();
        self.walk(sv, &arm.pattern, env, &mut binds, true)?;
        let mut m: HashMap<String, V> = HashMap::new();
        for (n, v) in binds {
            let v = match m.remove(&n) {
                Some(old) => self.meet(old, v, arm.span)?,
                None => v,
            };
            m.insert(n, v);
        }
        let env2 = push(env, Frame::Local(m));
        self.note_never_arm(arm);
        self.eval(&arm.result, &env2)
    }

    fn take_default(&mut self, sv: &V, arm: &ast::Arm, env: &Env) -> R<V> {
        let mut m = HashMap::new();
        if let ast::PatternKind::Name(n) = &arm.pattern.kind {
            m.insert(n.name.clone(), sv.clone());
        }
        let env2 = push(env, Frame::Local(m));
        self.note_never_arm(arm);
        self.eval(&arm.result, &env2)
    }

    /// An arm whose result is `never`, taken: kept for the message of an operator with no
    /// value for its pair (`opfields.rs`).
    fn note_never_arm(&mut self, arm: &ast::Arm) {
        if matches!(arm.result.kind, ast::ExprKind::Never) {
            self.reached_never = Some(arm.span);
        }
    }

    /// The value matched, known to be in none of the other arms' sets (section 5).
    fn excluded(&mut self, sv: &V, others: &[usize], arms: &[ast::Arm], env: &Env) -> R<V> {
        let mut sets = Vec::new();
        for &i in others {
            sets.push(self.pat_set(&arms[i].pattern, env)?);
        }
        self.exclude(sv, &sets)
    }


    fn exclude(&mut self, v: &V, sets: &[V]) -> R<V> {
        let span = Span::call_site();
        match v {
            V::Res(t, s) => {
                // a set of lists: the arms together may cover it where no one arm takes a
                // piece off it (`[]` and `[.._, last]` of `[Int; _]`), which the automata
                // of `auto.rs` see by comparing it with the union of the arms
                if super::listsets::is_set_of_lists(s) && !sets.is_empty() {
                    let all = V::union(sets.to_vec());
                    if let Some(true) = self.includes_list_sets(s, &all, span)? {
                        return Ok(V::Never);
                    }
                }
                let mut cur = (**s).clone();
                for _ in 0..2 {
                    for x in sets {
                        cur = self.minus(cur, x)?;
                    }
                }
                if cur.is_never() {
                    return Ok(V::Never);
                }
                self.res_in(*t, cur)
            }
            V::Choice(c, a, b) => {
                let x = self.exclude(a, sets)?;
                let y = self.exclude(b, sets)?;
                Ok(match (&x, &y) {
                    (V::Never, _) => y,
                    (_, V::Never) => x,
                    _ => V::Choice(*c, Rc::new(x), Rc::new(y)),
                })
            }
            V::Guarded(_, x) => self.exclude(x, sets),
            V::Struct(_) | V::List(_) | V::Val(_) => {
                for x in sets {
                    if self.fits(v, x, span)? == Fit::Yes {
                        return Ok(V::Never);
                    }
                }
                Ok(v.clone())
            }
            other => Ok(other.clone()),
        }
    }

    /// `s` without the members of `x`, where the compiler can write that down; `s` itself
    /// otherwise.
    fn minus(&mut self, s: V, x: &V) -> R<V> {
        // a set made with `in` is its members (`in 0..=9` is the whole numbers 0 to 9)
        if let V::Listed(l) = x {
            let m = l.members.clone();
            return self.minus(s, &m);
        }
        if let V::Listed(l) = &s {
            let m = l.members.clone();
            let left = self.minus(m.clone(), x)?;
            // nothing taken away: it is still the set it was, and can still be listed
            return Ok(if self.includes(&m, &left)? { s } else { left });
        }
        if self.includes(&s, x)? && !s.is_never() {
            // all of s is in x
            return Ok(V::Never);
        }
        match &s {
            V::Union(alts) => {
                let mut out = Vec::new();
                for a in alts.iter() {
                    let r = self.minus(a.clone(), x)?;
                    out.push(r);
                }
                Ok(V::union(out))
            }
            V::Ty(d) => {
                if let Desc::Range { lo, hi, whole } = &**d {
                    let (lo, hi, whole) = (lo.clone(), hi.clone(), *whole);
                    let one = Rat::from_integer(1.into());
                    let step = |r: &Rat, up: bool| -> Option<Rat> {
                        if whole {
                            Some(if up { r + one.clone() } else { r - one.clone() })
                        } else {
                            None
                        }
                    };
                    let mut nlo = lo.clone();
                    let mut nhi = hi.clone();
                    match x {
                        V::Cmp(op, y) => {
                            if let V::Val(Value::Num(b)) = &**y {
                                match op {
                                    ast::Compare::Gt => {
                                        nhi = Some(nhi.map_or(b.clone(), |h| h.min(b.clone())))
                                    }
                                    // whole numbers below `b`: up to `ceil(b) - 1`
                                    ast::Compare::Ge => match step(&b.ceil(), false) {
                                        Some(b2) => {
                                            nhi = Some(nhi.map_or(b2.clone(), |h| h.min(b2)))
                                        }
                                        None => return Ok(s),
                                    },
                                    ast::Compare::Lt => {
                                        nlo = Some(nlo.map_or(b.clone(), |l| l.max(b.clone())))
                                    }
                                    // whole numbers above `b`: from `floor(b) + 1`
                                    ast::Compare::Le => match step(&b.floor(), true) {
                                        Some(b2) => {
                                            nlo = Some(nlo.map_or(b2.clone(), |l| l.max(b2)))
                                        }
                                        None => return Ok(s),
                                    },
                                    ast::Compare::Eq => return self.minus(s.clone(), y),
                                    ast::Compare::Ne => return Ok(s),
                                }
                            } else {
                                return Ok(s);
                            }
                        }
                        V::Val(Value::Num(p)) => {
                            if lo.as_ref() == Some(p) {
                                match step(p, true) {
                                    Some(p2) => nlo = Some(p2),
                                    None => return Ok(s),
                                }
                            } else if hi.as_ref() == Some(p) {
                                match step(p, false) {
                                    Some(p2) => nhi = Some(p2),
                                    None => return Ok(s),
                                }
                            } else {
                                return Ok(s);
                            }
                        }
                        V::Ty(xd) => {
                            if let Desc::Range {
                                lo: xl,
                                hi: xh,
                                whole: xw,
                            } = &**xd
                            {
                                // what is left is said with whole numbers only
                                let _ = xw;
                                if !whole {
                                    return Ok(s);
                                }
                                // x covers the lower end of s, or the upper end
                                let covers_lo = xl
                                    .as_ref()
                                    .is_none_or(|a| lo.as_ref().is_some_and(|l| a <= l));
                                let covers_hi = xh
                                    .as_ref()
                                    .is_none_or(|b| hi.as_ref().is_some_and(|h| b >= h));
                                if covers_lo && !covers_hi {
                                    if let Some(b) = xh {
                                        nlo = Some(b.floor() + one.clone());
                                    }
                                } else if covers_hi && !covers_lo {
                                    if let Some(a) = xl {
                                        nhi = Some(a.ceil() - one.clone());
                                    }
                                } else {
                                    return Ok(s);
                                }
                            } else {
                                return Ok(s);
                            }
                        }
                        V::Union(xs) => {
                            let mut cur = s.clone();
                            for y in xs.iter() {
                                cur = self.minus(cur, y)?;
                            }
                            return Ok(cur);
                        }
                        _ => return Ok(s),
                    }
                    if let (Some(l), Some(h)) = (&nlo, &nhi) {
                        if l > h {
                            return Ok(V::Never);
                        }
                        if l == h {
                            return Ok(V::Val(Value::Num(l.clone())));
                        }
                    }
                    return Ok(V::Ty(range(nlo, nhi, whole)));
                }
                Ok(s)
            }
            _ => Ok(s),
        }
    }
}

/// Whether `name` stands in the pattern as a bare name (not the name before `&`).
/// Whether `name` stands before `&` somewhere in `p` (`Int8 & > 200`).
fn pattern_has_within_name(p: &ast::Pattern, name: &str) -> bool {
    use ast::PatternKind as P;
    match &p.kind {
        P::Name(_) | P::Any | P::Test(_) => false,
        P::Within { pattern, .. } => match &pattern.kind {
            P::Name(n) => n.name == name,
            _ => pattern_has_within_name(pattern, name),
        },
        P::List { items, rest } => {
            items.iter().any(|i| pattern_has_within_name(i, name))
                || rest.as_ref().is_some_and(|r| pattern_has_within_name(r, name))
        }
        P::Struct { fields } => fields.iter().any(|f| pattern_has_within_name(&f.pattern, name)),
        P::Seq { parts } => parts.iter().any(|x| pattern_has_within_name(x.inner(), name)),
    }
}

fn pattern_has_bare(p: &ast::Pattern, name: &str) -> bool {
    use ast::PatternKind as P;
    match &p.kind {
        P::Name(n) => n.name == name,
        P::Any | P::Test(_) => false,
        P::Within { set: _, pattern } => match &pattern.kind {
            P::Name(_) => false,
            _ => pattern_has_bare(pattern, name),
        },
        P::List { items, rest } => {
            items.iter().any(|i| pattern_has_bare(i, name))
                || rest.as_ref().is_some_and(|r| pattern_has_bare(r, name))
        }
        P::Struct { fields } => fields.iter().any(|f| pattern_has_bare(&f.pattern, name)),
        P::Seq { parts } => parts.iter().any(|x| pattern_has_bare(x.inner(), name)),
    }
}

/// Every way the parts of a list pattern can take `n` members in turn, from member `at`:
/// for each part, the members it takes (`a..b`; one member is `a..a + 1`).
fn split_ways(
    parts: &[ast::Part<ast::Pattern>],
    k: usize,
    at: usize,
    n: usize,
    cur: &mut Vec<(usize, usize)>,
    out: &mut Vec<Vec<(usize, usize)>>,
) {
    if out.len() > 100_000 {
        return;
    }
    if k == parts.len() {
        if at == n {
            out.push(cur.clone());
        }
        return;
    }
    // the members the parts after this one need at least
    let need: usize = parts[k + 1..].iter().filter(|p| !p.is_spread()).count();
    match &parts[k] {
        ast::Part::One(_) => {
            if at < n {
                cur.push((at, at + 1));
                split_ways(parts, k + 1, at + 1, n, cur, out);
                cur.pop();
            }
        }
        ast::Part::Spread(_) => {
            let most = n.saturating_sub(need);
            for b in at..=most.max(at) {
                if b > n {
                    break;
                }
                cur.push((at, b));
                split_ways(parts, k + 1, b, n, cur, out);
                cur.pop();
            }
        }
    }
}

impl Ev {
    /// The parts of `[a, ..m, b]` taking apart the list `t` (members in `member`) that
    /// arrives in one `Vec`: the test that it has the members the pattern names, and each
    /// part's value.
    fn from_ends(
        &mut self,
        t: crate::value::TermId,
        member: &V,
        parts: &[ast::Part<ast::Pattern>],
    ) -> R<(crate::value::TermId, Vec<V>)> {
        use crate::cx::{Op, Term};
        let at = parts.iter().position(|x| x.is_spread()).unwrap();
        let before = at;
        let after = parts.len() - at - 1;
        let len = self.cx.len_term(t);
        let need = self.cx.const_term(Value::int((before + after) as i64));
        let b = self.cx.d_bool.clone();
        let c = self.cx.term(Term::Prim(Op::Le, vec![need, len]), b);
        let md = self.to_desc(member);
        let ld = self.cx.term_desc[len as usize].clone();
        let mut out = Vec::new();
        for i in 0..parts.len() {
            if i == at {
                let from = self.cx.const_term(Value::int(before as i64));
                let back = self.cx.const_term(Value::int(after as i64));
                let to = self.cx.term(Term::Prim(Op::Sub, vec![len, back]), ld.clone());
                let d = self.cx.term_desc[t as usize].clone();
                let m = self.cx.term(
                    Term::Prim(Op::List(crate::value::ListOp::Slice), vec![t, from, to]),
                    d,
                );
                out.push(self.res_list(m, member.clone())?);
                continue;
            }
            let it = if i < at {
                self.cx.const_term(Value::int(i as i64))
            } else {
                let back = self.cx.const_term(Value::int((parts.len() - i) as i64));
                self.cx.term(Term::Prim(Op::Sub, vec![len, back]), ld.clone())
            };
            let x = self.cx.term(Term::Prim(Op::Index, vec![t, it]), md.clone());
            out.push(self.view(x, member.clone())?);
        }
        Ok((c, out))
    }

    /// A Bool term as a fit: known, or a test as the program runs.
    fn fit_of_term(&mut self, c: crate::value::TermId) -> Fit {
        match self.cx.term_const_bool(c) {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None => match self.cx.prove(c) {
                V3::Yes => Fit::Yes,
                V3::No => Fit::No,
                V3::Unknown => Fit::Test(c),
            },
        }
    }
}
