//! Patterns that take values apart (book section 4, "Taking apart") and `match` (section 5).

use super::eval::{err, Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{range, Desc, Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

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
                let f = self.fits(v, &s, set.span)?;
                if f == Fit::No {
                    self.walk(&V::Never, pattern, env, out, arm)?;
                    return Ok(Fit::No);
                }
                let nv = if arm {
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
                    P::Name(_) => V::Any,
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
        })
    }

    /// `match subject { arms }` (section 5).
    pub fn eval_match(
        &mut self,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        env: &Env,
        _span: Span,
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
            return err(
                "E-MATCH",
                arms[defaults[1]].span,
                "a `match` has at most one arm that is only a name (it is taken when no other arm fits)",
            );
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
                    return err(
                        "E-MATCH",
                        arms[ib].span,
                        format!(
                            "the value fits two arms of this `match` (the arms on lines {} and {})",
                            ast::line(arms[ia].span),
                            ast::line(arms[ib].span)
                        ),
                    );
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
                return err("E-MATCH", arms[ib].span, format!(
                    "the compiler cannot see that no value fits both the arm on line {} and this one: a value must not fit two arms",
                    ast::line(arms[ia].span)
                ));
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
                None => Ok(V::Never),
            };
        }
        // decided as the program runs
        let mut covered = default.is_some();
        if default.is_none() {
            covered = self.covered(&tests, &fits)?;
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
            } else if !covered {
                // A partial match has no value outside its arms. Keep the last arm's
                // test: dropping it would incorrectly make that arm the default.
                results.push((None, V::Never));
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
                Frame::File => {
                    if self.by_name.contains_key(name) {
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
        Ok(self.builtin(name).is_some())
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
        self.eval(&arm.result, &env2)
    }

    fn take_default(&mut self, sv: &V, arm: &ast::Arm, env: &Env) -> R<V> {
        let mut m = HashMap::new();
        if let ast::PatternKind::Name(n) = &arm.pattern.kind {
            m.insert(n.name.clone(), sv.clone());
        }
        let env2 = push(env, Frame::Local(m));
        self.eval(&arm.result, &env2)
    }

    /// The value matched, known to be in none of the other arms' sets (section 5).
    fn excluded(&mut self, sv: &V, others: &[usize], arms: &[ast::Arm], env: &Env) -> R<V> {
        let mut sets = Vec::new();
        for &i in others {
            sets.push(self.pat_set(&arms[i].pattern, env)?);
        }
        self.exclude(sv, &sets)
    }

    /// `v`, known not to be in the set `x`.
    pub fn exclude_set(&mut self, v: &V, x: &V) -> R<V> {
        self.exclude(v, std::slice::from_ref(x))
    }

    fn exclude(&mut self, v: &V, sets: &[V]) -> R<V> {
        let span = Span::call_site();
        match v {
            V::Res(t, s) => {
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
    }
}
