//! Patterns that take values apart (book section 4, "Taking apart") and `match` (section 5).

use super::eval::{Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{range, rat, Desc, Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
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

/// A set kept as a set: not one value, and no symbol stands for it (a field nobody narrows
/// is a symbol in its set, `V::Res`).
fn is_plain_set(v: &V) -> bool {
    !v.is_value() && !matches!(v, V::Lazy(_))
}

fn any_list(n: usize, open: bool) -> V {
    V::List(Rc::new(ListV {
        items: vec![V::Any; n],
        tail: if open { Some(V::Any) } else { None }, known: Default::default(),
    }))
}

/// The key a lint notes a name it looked at under (`slips_checked`): where it is written and
/// what is written there, and which lint (`tag`).
fn slip_key(n: &ast::Name, tag: u64) -> (usize, usize, u64) {
    use std::hash::{Hash, Hasher};
    let mut h = super::val::FxHasher::default();
    n.name.hash(&mut h);
    let at = n.span.byte_range();
    (at.start, at.end, h.finish() ^ tag)
}

impl Ev {
    /// What `[x, ..rest]` takes from a list it fits (OPEN_QUESTIONS 159): the entry at 0, and
    /// the part after it, `xs[1..]`. A list kept as its members, or worked out a member at a
    /// time, gives them where they are (`list_at`, `list_skip`), so that matching reads no
    /// field (the library's own numbers are read by such patterns, `numeral`); any other
    /// value, by its `first` and `rest`.
    pub(crate) fn pattern_first_rest(&mut self, cur: V, span: Span) -> R<(V, V)> {
        if matches!(cur, V::List(_) | V::Gen(..)) {
            if let Some(rest) = self.list_skip(&cur, 1, span)? {
                let first = match self.list_at(&cur, 0, span)? {
                    Some(x) => x,
                    None => V::Never,
                };
                return Ok((first, rest));
            }
        }
        // a set of lists made by a walk over every list, read as a set (`parts: List` where
        // nobody narrows it): its first is any of its members, its rest any such list
        // (of several, one that says its members: `Window & List: { len: >= 1 }`, a window a
        // pattern `[_, ..]` took apart, whose second says nothing of them)
        let walked = match &cur {
            V::ListSet(ls) => Some(ls.clone()),
            V::Inter(xs) => {
                let all: Vec<Rc<ListSetV>> = xs.iter().filter_map(|x| match x {
                    V::ListSet(ls) => Some(ls.clone()),
                    _ => None,
                }).collect();
                all.iter().find(|ls| !matches!(ls.member, V::Any)).or(all.first()).cloned()
            }
            _ => None,
        };
        // (each one member of its set, as the members of a list of such a set are where nobody
        // narrows it: `make_member`)
        if let Some(ls) = walked {
            let first = self.make_member(ls.member.clone(), super::eval::Origin::Sym)?;
            let rest = self.make_member(V::ListSet(ls), super::eval::Origin::Sym)?;
            return Ok((first, rest));
        }
        // a list that arrives while the program runs: its entry at 0 and the part after it,
        // read where it is kept (the arm has said it is long enough)
        if let V::Res(t, set) = &cur {
            if let Some(member) = self.res_member_set(set) {
                // (the member at 0, which the arm's fit says is there: no `None`)
                let first = self.make_member(member, super::eval::Origin::Field(*t, Value::int(0)))?;
                let rest = self.slice(cur, Some(V::Val(Value::int(1))), None, span)?;
                return Ok((first, rest));
            }
        }
        let first = self.get_field(cur.clone(), "first", span)?;
        let rest = self.get_field(cur, "rest", span)?;
        Ok((first, rest))
    }

    /// The lists a list pattern of `n` items stands for, as the library's `List` narrowed
    /// by its `len`: `List: { len: 0 }` for `[]`, `List: { len: n }` for `n` items, and `List:
    /// { len: >= n }` with `..` after them.
    pub(crate) fn list_pattern_shape(&mut self, n: usize, open: bool, span: Span) -> R<Option<V>> {
        let Some(i) = self.lib_by_name.get("List").copied() else {
            return Ok(None);
        };
        let list = self.name_value(i)?;
        let n = crate::value::rat(n as i64);
        let len = if open {
            V::Ty(crate::value::range(Some(n), None, true))
        } else {
            V::Val(crate::value::Value::Num(Rc::new(n)))
        };
        let shape = self.len_set(len);
        Ok(Some(self.meet(list, shape, span)?))
    }

    /// The set a pattern `p: A: B` asks a value to be in (`A: B`, the sets met first, so
    /// `k: Int32: > 5` asks `> 5` only of numbers), checked to be one some value fits, and
    /// the pattern before the sets. It is worked out where the pattern is, not from the
    /// value: a `for` works it out once for every member it walks (`for_clauses`).
    pub(crate) fn within_set<'p>(&mut self, p: &'p ast::Pattern, env: &Env, arm: bool) -> R<(V, &'p ast::Pattern)> {
        use ast::PatternKind as P;
        let P::Within { pattern, set } = &p.kind else {
            unreachable!("`within_set` is asked of a pattern `p: set`")
        };
        let s = self.eval(set, env)?;
        let mut s = self.as_pattern(s);
        let mut pattern: &ast::Pattern = pattern;
        let mut sets: Vec<&ast::Expr> = vec![set];
        while let P::Within {
            pattern: inner,
            set: s2,
        } = &pattern.kind
        {
            let a = self.eval(s2, env)?;
            s = self.meet(a, s, s2.span)?;
            sets.push(s2);
            pattern = inner;
        }
        self.never_matches(pattern, &s, &sets, p, env, arm)?;
        // a watch (`Changed: { watched: too_hot }`): the changes of that value, `watched` naming which
        let reads_changed = match &pattern.kind {
            P::Name(n) => may_be_watch(&s) && self.lib_by_name.get("Changed").is_some() && self.pattern_reads(&n.name, env)? && self.names_changed(n, env),
            _ => false,
        };
        if let Some(w) = self.watches_in_pattern(&s, reads_changed)? {
            s = w;
        }
        Ok((s, pattern))
    }

    /// The watches a pattern's set names, as the changes each arm takes
    /// (`events::watch_in_pattern`): one watch, or a set made of a list of them (`in parts`, a
    /// page's), each member so. `None` when it names no watch.
    fn watches_in_pattern(&mut self, s: &V, changed: bool) -> R<Option<V>> {
        if !may_be_watch(s) {
            return Ok(None);
        }
        match s {
            V::Struct(_) => super::events::watch_in_pattern(self, s, changed),
            V::Listed(l) => {
                let ms = self.listed_members(l, Span::call_site())?;
                let Some(items) = self.list_items(&ms, Span::call_site())? else { return Ok(None) };
                let mut out = Vec::with_capacity(items.len());
                let mut any = false;
                for x in items {
                    match super::events::watch_in_pattern(self, &x, changed)? {
                        Some(w) => {
                            any = true;
                            out.push(w);
                        }
                        None => out.push(x),
                    }
                }
                Ok(any.then(|| V::union(out)))
            }
            _ => Ok(None),
        }
    }

    /// Whether the name `n`, read in a pattern, is the library's `Changed` (the kind a watch
    /// is made of: `Changed: { watched: too_hot }`).
    fn names_changed(&mut self, n: &ast::Name, env: &Env) -> bool {
        let Some(&i) = self.lib_by_name.get("Changed") else { return false };
        let (Ok(a), Ok(b)) = (self.lookup(n, env), self.name_value(i)) else { return false };
        match (&a, &b) {
            (V::Struct(x), V::Struct(y)) => Rc::ptr_eq(x, y),
            _ => false,
        }
    }

    /// Takes `v` apart with the pattern `p: set` (`p` the pattern before the sets, `s` what
    /// `within_set` worked out of them).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn walk_within(
        &mut self,
        v: &V,
        p: &ast::Pattern,
        pattern: &ast::Pattern,
        s: &V,
        env: &Env,
        out: &mut Vec<(Sym, V)>,
        arm: bool,
    ) -> R<Fit> {
        use ast::PatternKind as P;
        let P::Within { set, .. } = &p.kind else {
            unreachable!("`walk_within` is asked of a pattern `p: set`")
        };
        let s = s.clone();
        let f = self.fits(v, &s, set.span)?;
        // a test the facts of the arm around already decide (a member of a walk known
        // to be kept): the value is wholly in the set, or not at all
        let f = match f {
            Fit::Test(c) if arm => match self.prove_in_arm(c) {
                V3::Yes => Fit::Yes,
                V3::No => Fit::No,
                V3::Unknown => f,
            },
            _ => f,
        };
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
        // what is before `:` is a pattern like any other: a name is read or new by
        // the one rule, and a new one names the value narrowed
        if let P::Name(n) = &pattern.kind {
            if arm && !self.made_here(pattern) && self.pattern_reads(&n.name, env)? {
                self.lint_read_before_set(n, env);
            }
        }
        let f2 = self.walk(&nv, pattern, env, out, arm)?;
        Ok(self.fit_and(f, f2))
    }

    /// Takes `v` apart with the pattern `p`: whether it fits, and the names the pattern makes.
    /// In an arm (`arm`), a name is known to be in the arm's set; on the left of a statement,
    /// a name and a set after `:` are statements, so the set narrows the value (section 4).
    pub fn walk(
        &mut self,
        v: &V,
        p: &ast::Pattern,
        env: &Env,
        out: &mut Vec<(Sym, V)>,
        arm: bool,
    ) -> R<Fit> {
        use ast::PatternKind as P;
        match &p.kind {
            P::Name(n) => {
                // a name something in scope says something about is read: the part must be
                // in its value (`Missing`, `Int`, an outer `x`)
                if arm && !self.made_here(p) && self.pattern_reads(&n.name, env)? {
                    let s = self.lookup(n, env)?;
                    let s = self.as_pattern(s);
                    self.lint_read_from_elsewhere(n, env);
                    return self.fits(v, &s, n.span);
                }
                // a name the same pattern made already: the two parts must be equal
                if arm {
                    if let Some((_, first)) = out.iter().find(|(m, _)| *m == n.name) {
                        let first = first.clone();
                        return self.fits(v, &first, n.span);
                    }
                }
                out.push((n.name, v.clone()));
                Ok(Fit::Yes)
            }
            P::Any => Ok(Fit::Yes),
            P::Test(e) => {
                let s = self.eval_pattern_set(e, env)?;
                let s = self.as_pattern_expr(s);
                // a set written empty fits nothing anywhere: a mistake (section 4)
                if s.is_never() && self.same_everywhere(e, env) {
                    return Err(super::Error::new(
                        "E-PATTERN-NEVER",
                        p.span,
                        format!("this pattern can never match: {} has nothing in it", super::eval::quoted(e)),
                    )
                    .with_help("remove the arm, or change what it asks for"));
                }
                self.fits(v, &s, e.span)
            }
            P::Within { .. } => {
                let (s, inner) = self.within_set(p, env, arm)?;
                self.walk_within(v, p, inner, &s, env, out, arm)
            }
            P::List { items, rest } => {
                // a record the library's `List` made is the list it is
                // (and a set of lists written as a narrowing of `List`, the set of lists it is)
                let converted = match v {
                    V::Struct(sv) => match self.struct_list_value(sv, p.span)? {
                        Some(l) => Some(l),
                        None => Some(self.as_list_set(v.clone())?),
                    },
                    _ => None,
                };
                let v = converted.as_ref().unwrap_or(v);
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
                        let (first, rest) = self.pattern_first_rest(cur, it.span)?;
                        let fi = self.walk(&first, it, env, out, arm)?;
                        acc = self.fit_and(acc, fi);
                        cur = rest;
                    }
                    let fr = self.walk(&cur, r, env, out, arm)?;
                    return Ok(self.fit_and(acc, fr));
                }
                let mut shape = any_list(items.len(), rest.is_some());
                let mut f = self.fits(v, &shape, p.span)?;
                // (a list worked out a member at a time, or the chars of a text, is a list
                // value: what does not fit the list shape does not fit the struct either)
                if f == Fit::No && !matches!(v, V::List(_) | V::Gen(..) | V::Never) {
                    // A set of lists written as a record (`List: { len: > 2 }`): the pattern
                    // is short for the lists of its length, `[]` for `List: { len: 0 }` and
                    // `[a, ..r]` for `List: { len: >= 1 }` (OPEN_QUESTIONS 159).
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
                    let (first, rest) = self.pattern_first_rest(cur, it.span)?;
                    let fi = self.walk(&first, it, env, out, arm)?;
                    acc = self.fit_and(acc, fi);
                    cur = rest;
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
                        .map(|f| (f.field.name.to_string(), V::Any))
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
                // (a rule's key is the left of a statement, walked as an arm is)
                let left = arm && self.left_structs.contains(&(p as *const ast::Pattern as usize));
                for fp in fields {
                    self.note_read(&nv, &fp.field.name);
                    let x = self.get_field(nv.clone(), &fp.field.name, fp.field.span)?;
                    // in an arm, a field whose pattern names nothing is named as the field,
                    // when that name is new; on the left of a statement it is always named,
                    // hiding the name outside (`resolve_left` has said so already, or, for a
                    // rule's key, `left_field_named`)
                    let (named, made) = if left {
                        self.left_field_named(fp, env)?
                    } else if arm {
                        (self.arm_field_named(fp, env)?, false)
                    } else {
                        (None, false)
                    };
                    let q = named.as_ref().unwrap_or(&fp.pattern);
                    if made {
                        self.made_names.push(within_inner(q) as *const ast::Pattern as usize);
                    }
                    let fi = self.walk(&x, q, env, out, arm);
                    if made {
                        self.made_names.pop();
                    }
                    acc = self.fit_and(acc, fi?);
                }
                Ok(acc)
            }
        }
    }

    /// An error when the pattern `pattern: sets` (`s`, the sets met) can never match,
    /// whatever value it is given (section 4, "Taking apart"): what is before `:` is read
    /// (a name something in scope says something about, or a value written), and what it
    /// reads is not in the set. Asked only of what is the same in every place the pattern
    /// is worked out: the names of a file, of the library and of the language, and values
    /// written; a field of a struct around, or a name an arm made, may differ from place to
    /// place, and an arm that does not fit there is only not taken there.
    fn never_matches(
        &mut self,
        pattern: &ast::Pattern,
        s: &V,
        sets: &[&ast::Expr],
        whole: &ast::Pattern,
        env: &Env,
        arm: bool,
    ) -> R<()> {
        use ast::PatternKind as P;
        // (asked once for each pattern written: what it reads is where it is written)
        let key = whole as *const ast::Pattern as usize;
        if !self.never_checked.insert(key) {
            return Ok(());
        }
        if s.is_never() || !sets.iter().all(|e| self.same_everywhere(e, env)) {
            return Ok(());
        }
        // what is before `:`, and how the message says what it is
        let (read, what) = match &pattern.kind {
            P::Name(n) if arm && !self.made_here(pattern) && self.pattern_reads(&n.name, env)? => {
                if !self.name_same_everywhere(n, env) {
                    return Ok(());
                }
                let v = self.lookup(n, env)?;
                let from = self.name_home(n, env);
                let kind = self.what_it_is(&v);
                (v, format!("`{0}` here is read: it is {from} `{0}` ({kind})", n.name))
            }
            P::Test(e) if self.same_everywhere(e, env) => {
                let v = self.eval_pattern_set(e, env)?;
                let kind = self.what_it_is(&v);
                (v, format!("{} is {kind}", super::eval::quoted(e)))
            }
            _ => return Ok(()),
        };
        if read.is_never() || matches!(read, V::Lazy(_)) {
            return Ok(());
        }
        // (a meet the compiler cannot write down says nothing here)
        self.lenient += 1;
        let m = self.meet(read, s.clone(), whole.span);
        self.lenient -= 1;
        let Ok(m) = m else {
            return Ok(());
        };
        if !m.is_never() {
            return Ok(());
        }
        let set = match sets {
            [one] => super::eval::quoted(one),
            _ => {
                let t = self.set_text(s, 0);
                if t.len() <= 60 {
                    format!("`{t}`")
                } else {
                    "the set after `:`".to_string()
                }
            }
        };
        let mut e = super::Error::new(
            "E-PATTERN-NEVER",
            whole.span,
            format!("this pattern can never match: {what}, which is not in {set}"),
        )
        .with_because("a name something in scope says something about is read in a pattern, not made (section 4)");
        if let P::Name(n) = &pattern.kind {
            e = e.with_help(format!(
                "to name the part, choose a name nothing else has (`{0}_`, say): `{0}_: …`",
                n.name
            ));
        } else {
            e = e.with_help("remove the arm, or change what it asks for");
        }
        Err(e)
    }

    /// Whether `e` means the same in every place it is worked out: every name it reads is a
    /// name of a file, of the library or of the language.
    fn same_everywhere(&self, e: &ast::Expr, env: &Env) -> bool {
        super::strict::free_names(e).iter().all(|n| {
            let name = ast::Name {
                name: graph_syntax::book::Sym::from(n.clone()),
                span: e.span,
            };
            self.name_same_everywhere(&name, env)
        })
    }

    fn name_same_everywhere(&self, n: &ast::Name, env: &Env) -> bool {
        // (a name a `match` arm narrows is less there than elsewhere)
        let mut narrowed = None;
        let m = self.meaning_narrowed(n, env, 0, &mut narrowed);
        narrowed.is_none() && matches!(m, super::eval::Meaning::Def { .. } | super::eval::Meaning::Outside)
    }

    /// Where the name read is defined, said for a message: "the library's", "this file's",
    /// "`html.graph`'s", "the language's".
    fn name_home(&self, n: &ast::Name, env: &Env) -> String {
        match self.meaning(n, env, 0) {
            super::eval::Meaning::Def { i, .. } => {
                let d = &self.defs[i];
                if d.lib {
                    "the library's".to_string()
                } else if d.scope == self.scope_here(env).unwrap_or(0) {
                    "this file's".to_string()
                } else {
                    match &self.scope_modules[d.scope] {
                        Some(m) => format!("`{m}.graph`'s"),
                        None => "an included file's".to_string(),
                    }
                }
            }
            _ => "the language's".to_string(),
        }
    }

    /// The scope a place is in: the program's file (0), an included one, or `None` for the
    /// library's.
    fn scope_here(&self, env: &Env) -> Option<usize> {
        match env.root {
            Root::File => Some(0),
            Root::Scope(k) => Some(k as usize),
            Root::Library | Root::Other => None,
        }
    }

    /// What a value read in a pattern is, for a message: `5`, a struct, `Int32 | Str`.
    pub(crate) fn what_it_is(&mut self, v: &V) -> String {
        if let Some(t) = self.short_value(v) {
            if t.len() <= 40 && !matches!(v, V::Struct(_)) {
                return format!("`{t}`");
            }
        }
        match v {
            V::Val(Value::Tag(..)) => "an id".to_string(),
            V::Struct(_) => "a struct".to_string(),
            V::List(_) | V::Gen(..) => "a list".to_string(),
            _ => {
                let t = self.set_text(v, 0);
                if t.len() <= 40 {
                    format!("the set `{t}`")
                } else {
                    "a set".to_string()
                }
            }
        }
    }

    /// `v`, known to be in `s` (inside an arm that fits): nothing is assumed beyond that.
    pub fn narrow(&mut self, v: &V, s: &V, span: Span) -> R<V> {
        match v {
            V::Never => Ok(V::Never),
            V::Res(t, vs) => {
                let m = self.meet_sets((**vs).clone(), s.clone(), span)?;
                // (inside the arm the value has one: a set met with a condition that may not
                // hold, `Excluded`'s, is that set there, as for a value below)
                let m = match m {
                    V::Guarded(_, x) => (*x).clone(),
                    other => other,
                };
                self.res_in(*t, m)
            }
            V::Choice(c, a, b) => {
                // (each side's fit kept while the choice is narrowed: a chain of choices asks
                // each of its sides once, not once for each choice around it)
                let mine = self.choice_fits.is_none();
                if mine {
                    self.choice_fits = Some((s as *const V as usize, Default::default()));
                }
                let r = (|| {
                    let fa = self.fits_side(a, s, span)?;
                    let fb = self.fits_side(b, s, span)?;
                    if fa == Fit::No {
                        return self.narrow(b, s, span);
                    }
                    if fb == Fit::No {
                        return self.narrow(a, s, span);
                    }
                    let x = self.narrow(a, s, span)?;
                    let y = self.narrow(b, s, span)?;
                    Ok(V::Choice(*c, Rc::new(x), Rc::new(y)))
                })();
                if mine {
                    self.choice_fits = None;
                }
                r
            }
            V::Guarded(_, x) => self.narrow(x, s, span),
            V::Struct(_) | V::List(_) if matches!(s, V::Rec(_)) => Ok(v.clone()),
            // a test with its subject left out (`.x > 2`) has been asked of the value; what
            // it says is about what is read from the value, so the value is kept as it is
            V::Struct(_) | V::List(_) if matches!(s, V::Sect(_)) => Ok(v.clone()),
            V::List(l) if matches!(s, V::List(sh) if sh.items.iter().all(|i| matches!(i, V::Any))) => {
                // a list pattern's shape (`[_, _, .._]`): the members written are there; where
                // the shape asks for more members than are written before the list's rest, the
                // rest is narrowed by what is left of the shape (`["a", ..xs]` by `[_, _, .._]`
                // is `["a", ..(xs: [_, .._])]`), position by position as `:` is
                let V::List(sh) = s else { unreachable!() };
                match &l.tail {
                    Some(t) if sh.items.len() > l.items.len() => {
                        let left = V::List(Rc::new(ListV {
                            items: sh.items[l.items.len()..].to_vec(),
                            tail: sh.tail.clone(), known: Default::default(),
                        }));
                        let t = self.narrow(t, &left, span)?;
                        if t.is_never() {
                            return Ok(V::Never);
                        }
                        Ok(V::List(Rc::new(ListV { items: l.items.clone(), tail: Some(t), known: Default::default() })))
                    }
                    _ => Ok(v.clone()),
                }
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
    pub(crate) fn pat_set(&mut self, p: &ast::Pattern, env: &Env) -> R<V> {
        use ast::PatternKind as P;
        Ok(match &p.kind {
            P::Name(n) => {
                if self.pattern_reads(&n.name, env)? {
                    let s = self.lookup(n, env)?;
                    self.as_pattern(s)
                } else {
                    V::Any
                }
            }
            P::Any => V::Any,
            P::Test(e) => {
                let s = self.eval_pattern_set(e, env)?;
                self.as_pattern_expr(s)
            }
            P::Within { pattern, set } => {
                let a = self.pat_set(pattern, env)?;
                let b = self.eval(set, env)?;
                let b = self.as_pattern(b);
                let m = self.meet(a, b, set.span)?;
                // a watch: the changes of that value (`within_set`), where it is tested; what a
                // value takes reads it as written (`inputs.rs`, `kinds_named`)
                match self.raw_watches {
                    0 => self.watches_in_pattern(&m, false)?.unwrap_or(m),
                    _ => m,
                }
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
                V::List(Rc::new(ListV { items: its, tail, known: Default::default() }))
            }
            P::Struct { fields } => {
                let left = self.left_structs.contains(&(p as *const ast::Pattern as usize));
                let mut fs = Vec::new();
                for f in fields {
                    // (`{ y }` on the left of a statement names the field, whatever is around)
                    let s = if left && is_pun(f) { V::Any } else { self.pat_set(&f.pattern, env)? };
                    fs.push((f.field.name.to_string(), s));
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
        out: &mut Vec<(Sym, V)>,
        arm: bool,
    ) -> R<Fit> {
        // whether the pattern makes names: a name it reads (`Delete`, `Str`, an outer `x`) is
        // a test and makes none, and a field whose pattern names nothing may name the field,
        // so the walk itself says (a part given no value is named `never`)
        let names = {
            let mut made = Vec::new();
            for x in parts {
                self.walk(&V::Never, x.inner(), env, &mut made, arm)?;
            }
            !made.is_empty()
        };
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
                    "taking apart with `..` before the end a list that is a set of many lists",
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
        tail: bool,
    ) -> R<V> {
        // (the arms' answers in vectors used again, `match_bufs`: a `match` is worked out
        // very often, and each would make three)
        let mut bufs = self.match_bufs.pop().unwrap_or_default();
        bufs.0.clear();
        bufs.1.clear();
        bufs.2.clear();
        let r = self.eval_match_in(subject, arms, env, span, tail, &mut bufs);
        if self.match_bufs.len() < 64 {
            self.match_bufs.push(bufs);
        }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_match_in(
        &mut self,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        env: &Env,
        span: Span,
        tail: bool,
        bufs: &mut (Vec<bool>, Vec<Fit>, Vec<bool>),
    ) -> R<V> {
        let sv = self.eval(subject, env)?;
        self.match_value_in(sv, subject, arms, env, span, tail, bufs)
    }

    /// `eval_match` of a `match` whose subject's value is `sv`, worked out already (the value
    /// interpreter's, `interp.rs`).
    pub(crate) fn match_value(&mut self, sv: V, subject: &ast::Expr, arms: &[ast::Arm], env: &Env, span: Span, tail: bool) -> R<V> {
        let mut bufs = self.match_bufs.pop().unwrap_or_default();
        bufs.0.clear();
        bufs.1.clear();
        bufs.2.clear();
        let r = self.match_value_in(sv, subject, arms, env, span, tail, &mut bufs);
        if self.match_bufs.len() < 64 {
            self.match_bufs.push(bufs);
        }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn match_value_in(
        &mut self,
        sv: V,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        env: &Env,
        span: Span,
        tail: bool,
        bufs: &mut (Vec<bool>, Vec<Fit>, Vec<bool>),
    ) -> R<V> {
        let (is_default, fits, partly) = (&mut bufs.0, &mut bufs.1, &mut bufs.2);
        // a template (`templates.rs`) whose text is such a set (`f"{p}{Str}"`) is that set of
        // texts: no one member to narrow, so it goes through the arms as the set (below)
        let sv = match super::templates::text_template(&sv) && !self.for_rust {
            true => match self.template_text(&sv, subject.span)? {
                Some(t) if super::residual::set_without_term(&t) => t,
                _ => sv,
            },
            false => sv,
        };
        // a set of texts held as a set, with no term (a text with holes each a set,
        // `f"{p}{Str}"`, DESIGN_TYPES §7): it flows through the arms as the set it is
        // (`split_set`), each arm's part decided with automata; needing it would make it one
        // member to be given later, a term (lowered for Rust, or for a host, it is that)
        let as_set = super::residual::set_without_term(&sv)
            && super::regex::text_pattern(&sv).is_some()
            && !self.for_rust
            && self.export_reads.is_none()
            && self.ins.is_none()
            && !self.vol_on();
        let sv = if as_set { sv } else { self.need(sv, subject.span)? };
        if sv.is_never() {
            return Ok(V::Never);
        }
        let sv = match sv {
            // a value that may be empty: the arms are about the value where there is one
            V::Guarded(_, x) => (*x).clone(),
            other => other,
        };
        // a narrowing of the library's `List` that is a set of lists (`parts: List`, read
        // where nobody narrows it): the set of lists it is, which list patterns take apart
        let sv = self.member_of_list_set(sv)?;
        // (and so are the members of a list of them, `match [cur, want]`)
        // (a short list written in the `match`, `[cur, want]`; a list of values, such as a
        // program's tokens, is as it is: the same value, whose rests and views are kept)
        let sv = match &sv {
            V::List(l) if l.items.len() <= 8 && l.items.iter().any(|x| matches!(x, V::Struct(_))) => {
                let mut items = Vec::with_capacity(l.items.len());
                let mut changed = false;
                for x in l.items.iter() {
                    let y = self.member_of_list_set(x.clone())?;
                    changed |= !matches!((&y, x), (V::Struct(a), V::Struct(b)) if Rc::ptr_eq(a, b));
                    items.push(y);
                }
                if changed {
                    V::List(Rc::new(ListV { items, tail: l.tail.clone(), known: Default::default() }))
                } else {
                    sv
                }
            }
            _ => sv,
        };
        for a in arms {
            is_default.push(match &a.pattern.kind {
                ast::PatternKind::Any => true,
                ast::PatternKind::Name(n) => {
                    let new = !self.pattern_reads(&n.name, env)?;
                    // a new name the arm never reads names nothing: beside a tag or a set of
                    // that spelling, it is most likely that one misspelt
                    if new && !self.expr_free(&a.result).contains(n.name.as_str()) {
                        self.lint_new_slip(n, env);
                    }
                    new
                }
                _ => false,
            });
        }
        // the arms are tried top to bottom, and the first the value fits is taken (section 5)
        let n = arms.len();
        // the arms that hold part of a set kept as a set, with no symbol of its own
        // (in the plain way, the arms below the first the value fits are not asked: nothing
        // reads whether they fit, `take_nth` and the lint read only the arms above it; and the
        // names the first such arm makes are kept for it, `kept_binds`, as walking its pattern
        // again would make them)
        let plain = self.tail_mode();
        let mut first_binds: Option<Vec<(Sym, V)>> = None;
        for i in 0..n {
            if plain && fits.contains(&Fit::Yes) {
                fits.push(Fit::No);
                partly.push(false);
                continue;
            }
            if is_default[i] {
                fits.push(Fit::Yes);
                partly.push(false);
                continue;
            }
            let mut scratch = Vec::new();
            let f = self.walk(&sv, &arms[i].pattern, env, &mut scratch, true)?;
            // a name said twice in the pattern is one name: the pieces must be the same value
            // (section 4: a pattern means the same in every place)
            let f = self.repeated_names_fit(f, &scratch, arms[i].span)?;
            partly.push(f == Fit::Partly && is_plain_set(&sv));
            let f = if f == Fit::Partly { Fit::No } else { f };
            if plain && f == Fit::Yes && first_binds.is_none() {
                first_binds = Some(scratch);
            }
            fits.push(f);
        }
        let first_yes = (0..n).find(|&i| fits[i] == Fit::Yes);
        let reached = first_yes.map_or(n, |y| y + 1);
        // the arms above `i` that a value may fit, and those of them that are not only a name
        let above = |i: usize, fits: &[Fit]| -> Vec<usize> { (0..i).filter(|&j| fits[j] != Fit::No).collect() };
        // lint: an arm that, in every place this `match` was worked out on a set, is covered
        // by the arms above it is never taken. Only the arms of the program's own file are
        // judged: a library's `match` serves programs that use it otherwise. (`x is P` is a
        // `match` whose arms are written at its own place.)
        let a_set = matches!(sv, V::Ty(_) | V::Res(..) | V::Union(_) | V::Any | V::Num(_));
        if self.in_own_file(env) {
            // (where each arm is in the text, `None` for one not written at its own place:
            // worked out once for the arms of a `match`, which live as long as the program,
            // and kept by where they are kept; a place in the text is a search each time)
            let ranges = match self.arm_ranges.get(&(arms.as_ptr() as usize)) {
                Some(r) if r.len() == n => r.clone(),
                _ => {
                    let start = span.byte_range().start;
                    let r: Rc<[Option<(usize, usize)>]> = arms
                        .iter()
                        .map(|a| {
                            let at = a.span.byte_range();
                            (at.start != start).then_some((at.start, at.end))
                        })
                        .collect();
                    self.arm_ranges.insert(arms.as_ptr() as usize, r.clone());
                    r
                }
            };
            for i in 0..n {
                // (places compared by where they are in the text: a line and a column are worked
                // out from the text each time they are asked)
                let Some(key) = ranges[i] else {
                    continue;
                };
                // (an arm taken somewhere is never warned about: nothing more to find)
                if self.rest_arms.get(&key).is_some_and(|e| e.1) {
                    continue;
                }
                let up = above(i, &fits);
                let never_here = a_set
                    && match first_yes {
                        Some(y) if y < i => true,
                        _ if up.is_empty() || fits[i] == Fit::No => false,
                        _ => {
                            let plain: Vec<usize> = up.iter().copied().filter(|&j| !is_default[j]).collect();
                            let ex = self.excluded(&sv, &plain, arms, env).unwrap_or(sv.clone());
                            ex.is_never()
                                || (!is_default[i]
                                    && matches!(self.walk(&ex, &arms[i].pattern, env, &mut Vec::new(), true), Ok(Fit::No)))
                        }
                    };
                let taken_here = i < reached && fits[i] != Fit::No && !never_here;
                let e = self
                    .rest_arms
                    .entry(key)
                    .or_insert_with(|| (false, false, super::Error::new("W-ARM-NEVER", arms[i].span, String::new())));
                if never_here && !e.0 {
                    // the arms that cover it: the first above it that fits every value, else
                    // every arm above it that a value may fit
                    let covering: Vec<usize> = match first_yes {
                        Some(y) if y < i => vec![y],
                        _ => up.clone(),
                    };
                    let written_as: Vec<String> = covering
                        .iter()
                        .map(|&j| {
                            let p = &arms[j].pattern;
                            let t = p.span.source_text().unwrap_or_else(|| "_".to_string());
                            format!("`{}` (line {})", t.split_whitespace().collect::<Vec<_>>().join(" "), ast::line(p.span))
                        })
                        .collect();
                    let by = match written_as.as_slice() {
                        [one] => format!("the arm {one} above it fits"),
                        more => format!("the arms {} above it fit", more.join(", ")),
                    };
                    e.2 = super::Error::new(
                        "W-ARM-NEVER",
                        arms[i].span,
                        format!("this arm is never taken: {by} every value it would"),
                    )
                    .with_because("the arms are tried top to bottom, and the first that fits is taken (section 5)")
                    .with_help("remove the arm, move it above, or narrow the arms above it");
                }
                e.0 |= never_here;
                e.1 |= taken_here;
            }
        }
        // A field nobody narrows is its set (OPEN_QUESTIONS 95), and a set flows through the
        // arms in order (OPEN_QUESTIONS 123): each arm takes the part of what is still left
        // that its pattern holds, a name it makes is that part, and the `match` is the union
        // of what each arm gives for its part. A field nobody narrows is kept as a symbol in
        // its set, so the arms' tests over it are the same tests as over an input, one value
        // given later: the value is the choice made by those tests, which read as a set is
        // that union (each arm worked out knowing its test holds and those above do not). A
        // set held as a set, with no symbol, is split here (`split_set`).
        let tests: Vec<usize> = (0..reached).filter(|&k| matches!(fits[k], Fit::Test(_))).collect();
        // a set with no term of its own (`match Int32 { … }`) that an arm holds part of
        if partly[..reached].iter().any(|p| *p) {
            return self.split_set(&sv, subject, arms, &is_default, env, span);
        }
        // decided while compiling: the first arm that fits, with none above it to ask
        if tests.is_empty() {
            return match first_yes {
                Some(y) => {
                    // (no arm above it may fit: it takes the value as it is, in `env`, and the
                    // names its pattern made are those `take_arm` would make again)
                    if let Some(b) = first_binds {
                        self.kept_binds = Some((&arms[y] as *const ast::Arm as usize, b));
                    }
                    let r = self.take_nth(&sv, subject, arms, y, &is_default, &fits, env, tail);
                    self.kept_binds = None;
                    r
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
        if first_yes.is_none() {
            let mut covered = self.covered(&tests, &fits)?;
            if !covered {
                covered = self.covered_by_conditions(&tests, &fits, env)?;
            }
            if !covered {
                // arms that are sets of texts: their union must match every text the value
                // could be, decided with automata (`regex.rs`)
                let ra: Vec<&ast::Arm> = tests.iter().map(|i| &arms[*i]).collect();
                covered = self.text_arms_cover(&sv, &ra, env)?;
            }
            if !covered {
                // what is left of the value's set once every arm's set is taken away: nothing
                // left means the arms cover it (`true`/`false` of a Bool, the tags of a
                // choice, `Int32`/`Str` of `Int32 | Str`)
                let left = self.excluded(&sv, &tests, arms, env)?;
                covered = left.is_never();
                if !covered {
                    let ra: Vec<&ast::Arm> = tests.iter().map(|i| &arms[*i]).collect();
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
            // each arm asked in turn: `if t1 then r1 else if t2 then r2 … else` the first arm
            // that fits every value left, or the last arm asked when the arms cover the value
            let mut results: Vec<(Option<crate::value::TermId>, V)> = Vec::new();
            // inside an arm, its test holds and the tests of the arms above it do not
            // (section 5): known there, as the facts the arm is worked out with
            let mut above: Vec<(crate::value::TermId, bool)> = Vec::new();
            for &k in &tests {
                let Fit::Test(t) = fits[k] else {
                    unreachable!()
                };
                // an arm the arms above leave nothing gives nothing (OPEN_QUESTIONS 123): its
                // test never holds where it is asked
                if self.left_nothing(&above, t) {
                    continue;
                }
                let mut known = above.clone();
                known.push((t, true));
                self.arm_known = known;
                let r = self.take_nth(&sv, subject, arms, k, &is_default, &fits, env, false);
                self.arm_known.clear();
                let r = r?;
                results.push((Some(t), r));
                above.push((t, false));
            }
            if let Some(y) = first_yes {
                self.arm_known = above.clone();
                let r = self.take_nth(&sv, subject, arms, y, &is_default, &fits, env, false);
                self.arm_known.clear();
                let r = r?;
                results.push((None, r));
            }
            let mut acc: Option<V> = None;
            for (t, r) in results.into_iter().rev() {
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

    /// Whether the test `t` never holds once the facts `above` (the tests of the arms above,
    /// none of which held) are known: the arm is left nothing.
    fn left_nothing(&mut self, above: &[(crate::value::TermId, bool)], t: crate::value::TermId) -> bool {
        if above.is_empty() {
            return false;
        }
        let m = self.cx.mark();
        for &(a, truth) in above {
            self.cx.learn(a, truth, false);
        }
        // (with what the arms around it know: `match into.first < x { …, false => never }`
        // inside the arm where `x <= into.first` does not hold)
        for (a, truth) in self.arm_lengths.clone() {
            self.cx.learn(a, truth, false);
        }
        let r = self.cx.contradictory() || self.cx.prove(t) == V3::No;
        self.cx.reset(m);
        r
    }

    /// A set kept as a set, with no symbol of its own (`match Int32 { … }`), flowing through
    /// the arms in order (OPEN_QUESTIONS 123): each arm takes the part of what is still left
    /// that its pattern holds, a name it makes is that part, an arm left nothing gives
    /// nothing, and the value is the union of what the arms give. What is left after the last
    /// arm must be empty (section 5). A field of a definition asked again inside an arm is
    /// asked of sets again (`over_set`, `again`), as inside a choice made as the program runs.
    fn split_set(
        &mut self,
        sv: &V,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        is_default: &[bool],
        env: &Env,
        span: Span,
    ) -> R<V> {
        self.over_set += 1;
        let r = (|| -> R<V> {
            let mut left = sv.clone();
            let mut taken: Vec<V> = Vec::new();
            let mut out: Vec<V> = Vec::new();
            for (i, arm) in arms.iter().enumerate() {
                if left.is_never() {
                    break;
                }
                if is_default[i] {
                    let around = self.arm_env(subject, arm, &left, env)?;
                    out.push(self.take_default(&left, arm, &around, false)?);
                    left = V::Never;
                    break;
                }
                let f = self.walk(&left, &arm.pattern, env, &mut Vec::new(), true)?;
                if f == Fit::No {
                    continue;
                }
                let s = self.pat_set(&arm.pattern, env)?;
                let part = if f == Fit::Yes { left.clone() } else { self.narrow(&left, &s, arm.span)? };
                if !part.is_never() {
                    let around = self.arm_env(subject, arm, &part, env)?;
                    out.push(self.take_arm(&part, arm, env, &around, false)?);
                }
                left = if f == Fit::Yes { V::Never } else { self.minus(left, &s)? };
                taken.push(s);
            }
            // (a part taken from the middle of a set can be taken away once an arm below has
            // taken one of its ends)
            if !left.is_never() {
                for s in &taken {
                    left = self.minus(left, s)?;
                }
            }
            let all = V::union(taken.clone());
            if !left.is_never() && !self.includes(&left, &all)? {
                let ra: Vec<&ast::Arm> = arms.iter().collect();
                let missing = self.not_covered(sv, &left, &ra, env)?;
                let set = self.set_text(sv, 0);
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
            Ok(V::union(out))
        })();
        self.over_set -= 1;
        r
    }

    /// `f` worked out inside an arm: its test holds there and those of the arms above it do
    /// not (section 5). What that says of the lengths of lists is known there to the reads of
    /// a member by its position (`arm_lengths`, `prove_in_arm`); a field worked out meanwhile
    /// may hold what only that makes so (a member known to be there), so it is worked out
    /// again where it is read after.
    pub(crate) fn with_arm_facts(&mut self, known: &[(crate::value::TermId, bool)], f: impl FnOnce(&mut Self) -> R<V>) -> R<V> {
        if known.is_empty() {
            return f(self);
        }
        let start = self.arm_lengths.len();
        for &(t, truth) in known {
            self.note_lengths(t, truth);
        }
        let r = self.forgetting_after(f);
        self.arm_lengths.truncate(start);
        r
    }

    /// The result of an arm. In an arm of a `match` decided as the program runs, a text with
    /// holes it gives has its holes worked out here too (`templates.rs`, `settle_templates`),
    /// where what the arm knows is known (`with_arm_facts`: `state` is no `None` after
    /// `Init`) and a field being worked out that a hole reads is asked again (a fold,
    /// `f"{state.shown}{c.text}"`, built from itself as `state.count + 1` is). When a read of
    /// the holes was decided so (`arm_reads`), the text is that text: worked out later, as a
    /// field of the template is, the holes would know neither. Otherwise the template is kept
    /// as it is, its parts for what reads them (the HTML library's markup).
    fn arm_result(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        let v = self.eval(e, env)?;
        if self.residual == 0 || !super::templates::holds_template(&v) {
            return Ok(v);
        }
        let before = self.arm_reads;
        let settled = self.settle_templates(v.clone());
        Ok(if self.arm_reads != before { settled } else { v })
    }

    /// Notes what a test's holding (or not) says of numbers: its comparisons of exact numbers
    /// (a list pattern's `len`), each part of an `and` that holds. What it says of kinds and
    /// fields is in the values the arm's pattern names.
    fn note_lengths(&mut self, t: crate::value::TermId, truth: bool) {
        use crate::cx::{Op, Term};
        match self.cx.terms[t as usize].clone() {
            Term::Select(a, b, f) if truth && self.cx.term_const_bool(f) == Some(false) => {
                self.note_lengths(a, true);
                self.note_lengths(b, true);
            }
            Term::Select(a, tt, b) if !truth && self.cx.term_const_bool(tt) == Some(true) => {
                self.note_lengths(a, false);
                self.note_lengths(b, false);
            }
            // (`if a then false else true` is `not a`; `if a then true else false` is `a`)
            Term::Select(a, x, y) if self.cx.term_const_bool(x) == Some(false) && self.cx.term_const_bool(y) == Some(true) => {
                self.note_lengths(a, !truth)
            }
            Term::Select(a, x, y) if self.cx.term_const_bool(x) == Some(true) && self.cx.term_const_bool(y) == Some(false) => {
                self.note_lengths(a, truth)
            }
            Term::Prim(Op::Not, a) => self.note_lengths(a[0], !truth),
            // (a Bool matched as `true` or `false`: `match x <= y { true => …, false => … }`)
            Term::Prim(Op::Eq, a) if a.len() == 2 && self.cx.term_const_bool(a[1]).is_some() => {
                let b = self.cx.term_const_bool(a[1]).expect("just seen");
                self.note_lengths(a[0], if b { truth } else { !truth })
            }
            Term::Prim(Op::Lt | Op::Le | Op::Eq, a) if self.cx.is_exact(a[0]) && self.cx.is_exact(a[1]) => {
                self.arm_lengths.push((t, truth));
            }
            _ => {}
        }
    }

    /// Whether `goal` holds, with what the arms being worked out say of lengths known.
    pub(crate) fn prove_in_arm(&mut self, goal: crate::value::TermId) -> V3 {
        let m = self.cx.mark();
        // (with no other local fact, the answer depends only on the global facts, which only
        // grow, and on the arms' facts: kept while the global facts are the same, as the
        // proofs `Cx::prove` keeps)
        let kept = m == 0 && !self.arm_lengths.is_empty();
        if kept {
            if self.arm_proofs_at != self.cx.gfacts.len() {
                self.arm_proofs.clear();
                self.arm_proofs_at = self.cx.gfacts.len();
            }
            if let Some(&r) = self.arm_proofs.get(&(goal, self.arm_lengths.clone())) {
                return r;
            }
        }
        for (t, truth) in self.arm_lengths.clone() {
            self.cx.learn(t, truth, false);
        }
        let r = self.cx.prove(goal);
        self.cx.reset(m);
        if kept && self.arm_proofs_at == self.cx.gfacts.len() {
            self.arm_proofs.insert((goal, self.arm_lengths.clone()), r);
        }
        r
    }

    /// `f`, with the fields worked out meanwhile forgotten after (worked out again where they
    /// are read next).
    pub(crate) fn forgetting_after<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let start = self.arm_memo.len();
        self.arm_scopes += 1;
        let r = f(self);
        self.arm_scopes -= 1;
        for (sv, name) in self.arm_memo.drain(start..).collect::<Vec<_>>() {
            if let Some(sv) = sv.upgrade() {
                let done = matches!(sv.memo.borrow().get_key(name), Some(Slot::Done(_)));
                if done {
                    sv.memo.borrow_mut().remove_key(name);
                }
            }
        }
        r
    }

    /// The arm `k` taken: inside it, the value is known to be in the arm's set and in none
    /// of the sets of the arms above it (section 5), and so is the name or field matched.
    #[allow(clippy::too_many_arguments)]
    fn take_nth(
        &mut self,
        sv: &V,
        subject: &ast::Expr,
        arms: &[ast::Arm],
        k: usize,
        is_default: &[bool],
        fits: &[Fit],
        env: &Env,
        tail: bool,
    ) -> R<V> {
        let above: Vec<usize> = (0..k).filter(|&j| fits[j] != Fit::No && !is_default[j]).collect();
        let v = if above.is_empty() {
            sv.clone()
        } else {
            match self.excluded(sv, &above, arms, env)? {
                V::Never => sv.clone(),
                ex => ex,
            }
        };
        // the part of the value the arm takes: what the arms above left, in the arm's set
        let narrowed = (!above.is_empty() || matches!(fits[k], Fit::Test(_))) && !one_value(sv);
        let around = if narrowed && self.reads_subject(subject, &arms[k]) {
            let part = if is_default[k] { v.clone() } else { self.own_part(&v, &arms[k], env)? };
            self.arm_env(subject, &arms[k], &part, env)?
        } else {
            env.clone()
        };
        if is_default[k] {
            self.take_default(&v, &arms[k], &around, tail)
        } else {
            self.take_arm(&v, &arms[k], env, &around, tail)
        }
    }

    /// Whether the value matched is written as a name or a field read (`n`, `x.y`) that the
    /// arm's result reads: there it is narrowed to the arm's part (`arm_env`).
    fn reads_subject(&self, subject: &ast::Expr, arm: &ast::Arm) -> bool {
        let mut root = subject;
        while let ast::ExprKind::Field { base, .. } = &root.kind {
            root = base;
        }
        match &root.kind {
            ast::ExprKind::Name(n) => self.expr_free(&arm.result).contains(n.name.as_str()),
            _ => false,
        }
    }

    /// `v`, a value given later, narrowed to the set of the arm's pattern where that is a set
    /// (`> 0`, `Int8`, `m: Int8`); `v` itself otherwise (a pattern that takes it apart names
    /// its pieces).
    fn own_part(&mut self, v: &V, arm: &ast::Arm, env: &Env) -> R<V> {
        use ast::PatternKind as P;
        if !matches!(v, V::Res(..)) || !matches!(arm.pattern.kind, P::Test(_) | P::Name(_) | P::Within { .. }) {
            return Ok(v.clone());
        }
        let s = self.pat_set(&arm.pattern, env)?;
        Ok(match self.narrow(v, &s, arm.span)? {
            V::Never => v.clone(),
            part => part,
        })
    }

    /// The scope an arm's result is worked out in: `env`, where the value matched is written
    /// as a name or a field read that the result reads, with that name or field narrowed to
    /// `part`, the part of the value the arm takes (section 5). This is not a new name: the
    /// same name, known there to be in less.
    fn arm_env(&mut self, subject: &ast::Expr, arm: &ast::Arm, part: &V, env: &Env) -> R<Env> {
        if one_value(part) || !self.reads_subject(subject, arm) {
            return Ok(env.clone());
        }
        let frame = match &subject.kind {
            ast::ExprKind::Name(n) => Frame::Narrowed(Rc::new(Narrowing { name: n.name.to_string(), of: None, value: part.clone() })),
            ast::ExprKind::Field { base, name } => {
                // (the same field of the same value: a struct, or a value given later)
                let b = self.eval(base, env)?;
                if !matches!(b, V::Struct(_) | V::Res(..)) {
                    return Ok(env.clone());
                }
                Frame::Narrowed(Rc::new(Narrowing { name: name.name.to_string(), of: Some(b), value: part.clone() }))
            }
            _ => return Ok(env.clone()),
        };
        Ok(push(env, frame))
    }

    /// `f`, with each name the pattern made more than once asked to be one value.
    pub(crate) fn repeated_names_fit(&mut self, f: Fit, binds: &[(Sym, V)], span: Span) -> R<Fit> {
        let mut acc = f;
        for (k, (n, v)) in binds.iter().enumerate() {
            if let Some((_, first)) = binds[..k].iter().find(|(m, _)| m == n) {
                let same = self.fits(v, first, span)?;
                acc = self.fit_and(acc, same);
            }
        }
        Ok(acc)
    }

    /// Whether a name written in a pattern is read (section 4, "Taking apart"): when anything
    /// in scope says something about it (a field of the braces around, a name an outer
    /// pattern made, a member walked, a name of the file, of an included file, of the
    /// library or of the language), the pattern means that name's value, and the part
    /// looked at must be in it. Otherwise the name is new: the part, narrowed by whatever
    /// else the pattern says about it. That is the one rule for every name of a pattern.
    pub fn pattern_reads(&mut self, name: &str, env: &Env) -> R<bool> {
        // (the scopes looked through without holding them, the name as kept once)
        let sym = graph_syntax::book::Sym::of(name);
        let mut cur: Option<&Env> = Some(env);
        while let Some(e) = cur {
            let said = match &e.frame {
                Frame::Struct { group, .. } | Frame::Slots { group, .. } => group.has_name(sym) || self.owners.every_has_sym(sym),
                Frame::Refined(r) => r.contains(name),
                Frame::Local(m) => m.contains_key(&sym),
                Frame::Member { name: n, .. } => n == name,
                Frame::File => self.index_of(0, sym).is_some(),
                Frame::Scope(k) => self.index_of(*k + 2, sym).is_some(),
                Frame::Library => self.index_of(1, sym).is_some(),
                // (a name narrowed is said further out too)
                Frame::Narrowed(_) => false,
            };
            if said {
                return Ok(true);
            }
            cur = e.parent.as_ref();
        }
        // the library's names are seen everywhere a program is, and so are the language's
        Ok(self.index_of(1, sym).is_some()
            || self.builtin(name).is_some()
            || !matches!(self.extern_name(name, proc_macro2::Span::call_site()), Ok(None)))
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
        // (a literal is its value wherever it is written: no step to work it out)
        if let Some(v) = self.literal_now(e, env)? {
            return Ok(v);
        }
        self.eval(e, env)
    }

    /// Whether `env` is a place in the program's own file (not an included file's, nor the
    /// library's).
    pub(crate) fn in_own_file(&self, env: &Env) -> bool {
        match env.root {
            Root::File => true,
            Root::Scope(k) => k == 0,
            Root::Library | Root::Other => false,
        }
    }

    /// A warning, kept once for its place and text.
    pub(crate) fn warn(&mut self, w: super::Error) {
        if !self
            .warnings
            .iter()
            .any(|x| x.message == w.message && x.line() == w.line() && x.column() == w.column())
        {
            self.warnings.push(w);
        }
    }

    /// Lint: an arm that is only a new name, which the arm never reads, one slip from a tag
    /// or a set in scope (`Missign => 0` beside `Missing`): it fits anything, where the name
    /// it is near would have tested.
    /// Whether it is a slip is told by the names around and what they are, never by how a
    /// name is spelt.
    pub(crate) fn lint_new_slip(&mut self, n: &ast::Name, env: &Env) {
        if n.name.chars().count() < 4 {
            return;
        }
        // once for each place, and only in the program's own file (the library's and an
        // included file's patterns are not the program's to fix)
        if !self.slips_checked.insert(slip_key(n, 0)) || !self.in_own_file(env) {
            return;
        }
        let Some(near) = self.near_name(&n.name, env) else {
            return;
        };
        // only a name that would have tested is a slip: a tag or a set (`Missing`, `Int32`),
        // not one value (`words`, beside a new `word`)
        let near_name = ast::Name { name: graph_syntax::book::Sym::from(near.clone()), span: n.span };
        let tests = match self.lookup(&near_name, env) {
            Ok(V::Val(crate::value::Value::Tag(..))) => true,
            Ok(V::Ty(_) | V::Num(_) | V::Cmp(..) | V::Sect(_) | V::Union(_) | V::Inter(_) | V::Rec(_)) => true,
            _ => false,
        };
        if !tests {
            return;
        }
        self.warn(
            super::Error::new(
                "W-PATTERN-NEW-NAME",
                n.span,
                format!(
                    "this makes a new name `{0}`, which fits anything: nothing in scope is called `{0}`",
                    n.name
                ),
            )
            .with_help(format!("did you mean `{near}`? To name the part, choose a name further from it")),
        );
    }

    /// The name in scope one slip from `name`, if there is one.
    pub(crate) fn near_name(&mut self, name: &str, env: &Env) -> Option<String> {
        let hint = self.name_hint(name, env)?;
        let start = hint.find("did you mean `")? + "did you mean `".len();
        let rest = &hint[start..];
        Some(rest[..rest.find('`')?].to_string())
    }

    /// Lint: a name of a pattern that is read where the program may well have meant a new
    /// name (section 4, "Choosing a name"):
    ///
    /// - one an included file says something about (`item` from `html.graph`), but a kind of
    ///   event (`Click`), which a `match event` names;
    /// - one of the file's own names whose value is one ordinary value (a number, a text, a
    ///   list, a struct with nothing left to give, a value not known yet, or a name still
    ///   being worked out): `xs: [name for name in [1, 2]]; name: xs.len;`. A set, a tag or
    ///   a struct with an id of its own (`None`, `Int32`, `Small: Int: < 10`, `Point: { x:
    ///   Int32 }`, a kind of event `Push: { id }`) is what a pattern is for testing against,
    ///   and is meant.
    ///
    /// Told by where the name is defined and what its value is, never by how it is spelt.
    /// (The library's names are the language's words, and are meant.) To test against one
    /// value on purpose, write `== name`.
    fn lint_read_from_elsewhere(&mut self, n: &ast::Name, env: &Env) {
        if !self.slips_checked.insert(slip_key(n, 1)) {
            return;
        }
        // the scope the pattern is written in: the program's file, an included one, or the
        // library's
        let Some(here) = self.scope_here(env) else {
            return;
        };
        let super::eval::Meaning::Def { i, .. } = self.meaning(n, env, 0) else {
            return;
        };
        let (lib, scope) = (self.defs[i].lib, self.defs[i].scope);
        if lib {
            return;
        }
        let what = if scope != here {
            // (a kind of event of an included file, `Click` from `html.graph`, is what a
            // `match event` names: meant, as one of the file's own is)
            if self.is_kind(i) {
                return;
            }
            match &self.scope_modules[scope] {
                Some(m) => format!("`{0}` from `{m}.graph`", n.name),
                None => format!("`{0}` from an included file", n.name),
            }
        } else {
            if matches!(&*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
                format!("`{0}` of this file, the name being worked out", n.name)
            } else if self.is_one_value(i) {
                format!("`{0}` of this file, which is one value, not a set or an id", n.name)
            } else {
                return;
            }
        };
        self.warn(
            super::Error::new(
                "W-PATTERN-READS",
                n.span,
                format!("`{}` here tests against {what}", n.name),
            )
            .with_help(format!(
                "a name something says something about is read in a pattern; to name the part, choose a name nothing else has (`{0}_`, say); to test against the value on purpose, write `== {0}`",
                n.name
            )),
        );
    }

    /// Lint: a name before `:` in a pattern (`a: AttributeChanged`) that is read because a
    /// name of a file has it (the HTML library's element `a`). Written so, the name looks as if
    /// it names the part, and instead the part must be in that name's value and in the set
    /// after `:`, and nothing is named: an arm that silently is never taken when the two have
    /// no member the value is. Told by where the name is defined, never by how it is spelt.
    /// (The library's names are the language's words, and are meant.)
    fn lint_read_before_set(&mut self, n: &ast::Name, env: &Env) {
        // (the same key as `lint_read_from_elsewhere`'s, so one place is warned about once)
        let key = slip_key(n, 1);
        if self.slips_checked.contains(&key) {
            return;
        }
        let Some(here) = self.scope_here(env) else {
            return;
        };
        let super::eval::Meaning::Def { i, .. } = self.meaning(n, env, 0) else {
            return;
        };
        let (lib, scope) = (self.defs[i].lib, self.defs[i].scope);
        if lib {
            return;
        }
        self.slips_checked.insert(key);
        let what = if scope != here {
            match &self.scope_modules[scope] {
                Some(m) => format!("`{0}` from `{m}.graph`", n.name),
                None => format!("`{0}` from an included file", n.name),
            }
        } else {
            format!("`{0}` of this file", n.name)
        };
        self.warn(
            super::Error::new(
                "W-PATTERN-READS",
                n.span,
                format!(
                    "`{}` here tests against {what}: before `:` it is read, so the part must be in it and in the set after `:`, and is not named",
                    n.name
                ),
            )
            .with_help(format!(
                "to name the part, choose a name nothing else has (`{0}_`, say); to test against both on purpose, write `_: {0}: …`",
                n.name
            )),
        );
    }

    /// Whether the name of the file `defs[i]` is one ordinary value rather than a set or a
    /// tag: a number, a text, a Bool, a list of values, a struct with no field left to give,
    /// a value not known yet, or a name still being worked out (read inside its own
    /// definition).
    /// Whether the name `i` is a kind: a struct with an id of its own (`Click: { id, … }`).
    fn is_kind(&mut self, i: usize) -> bool {
        if matches!(&*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
            return false;
        }
        self.lenient += 1;
        let r = match self.name_value(i) {
            Ok(V::Struct(sv)) if sv.has("id") => matches!(self.field(&sv, "id", Span::call_site()), Ok(V::Val(Value::Tag(..)))),
            _ => false,
        };
        self.lenient -= 1;
        r
    }

    fn is_one_value(&mut self, i: usize) -> bool {
        if matches!(&*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
            return true;
        }
        self.lenient += 1;
        let v = self.name_value(i);
        let r = match v {
            Ok(v) => self.value_not_set(&v),
            Err(_) => false,
        };
        self.lenient -= 1;
        r
    }

    fn value_not_set(&mut self, v: &V) -> bool {
        match v {
            V::Val(Value::Tag(..)) => false,
            V::Val(_) | V::Res(..) | V::Choice(..) | V::Guarded(..) | V::Lazy(_) => true,
            V::List(_) => v.is_value(),
            // a struct with an id of its own is a kind (`Push: { id }`) or a thing: a pattern
            // that names it tests for that identity, as one that names a tag does
            V::Struct(sv) if sv.has("id") && {
                let sv = sv.clone();
                matches!(self.field(&sv, "id", Span::call_site()), Ok(V::Val(Value::Tag(..))))
            } => false,
            V::Struct(_) => self.known_struct(v, 0),
            _ => false,
        }
    }

    /// Whether a struct is one value: every field it is given holds a value known when
    /// compiling (a struct with an input left to give, `Point: { x: Int32 }`, is a set).
    fn known_struct(&mut self, v: &V, depth: u32) -> bool {
        match v {
            V::Val(_) => true,
            V::List(l) => {
                depth < 8
                    && l.tail.is_none()
                    && l.items.clone().iter().all(|x| self.known_struct(x, depth + 1))
            }
            V::Struct(sv) if depth < 8 => {
                let sv = sv.clone();
                for f in sv.fields() {
                    if !self.field_is_given(&sv, &f) {
                        continue;
                    }
                    match self.field(&sv, &f, Span::call_site()) {
                        Ok(x) if self.known_struct(&x, depth + 1) => {}
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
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
            // (what the arms around say of lengths holds here too, as it does for the tests:
            // `walk_within`, `prove_in_arm`)
            for (t, truth) in self.arm_lengths.clone() {
                self.cx.learn(t, truth, false);
            }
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
            let env2 = push_struct(&env, &group, &sv);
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
                    match sv.memo.borrow().get(n.as_str()) {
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

    /// The arm taken for `sv`. `tail`: the `match` is the tail of a field being worked out,
    /// and so is the arm's result (`Ev::tail_here`).
    /// The arm taken for `sv`: its pattern is asked in `env`, and its result worked out in
    /// `around` (`arm_env`) with the names the pattern makes.
    fn take_arm(&mut self, sv: &V, arm: &ast::Arm, env: &Env, around: &Env, tail: bool) -> R<V> {
        let known = std::mem::take(&mut self.arm_known);
        let binds = match self.kept_binds.take() {
            Some((at, b)) if at == arm as *const ast::Arm as usize => b,
            _ => {
                let mut binds = Vec::new();
                self.walk(sv, &arm.pattern, env, &mut binds, true)?;
                binds
            }
        };
        let mut m: Locals = Locals::default();
        for (n, v) in binds {
            let v = match m.remove(&n) {
                Some(old) => self.meet(old, v, arm.span)?,
                None => v,
            };
            m.insert(n, v);
        }
        let env2 = push(around, Frame::Local(m));
        self.note_never_arm(arm);
        self.tail_here = tail && known.is_empty();
        self.with_arm_facts(&known, |ev| ev.arm_result(&arm.result, &env2))
    }

    fn take_default(&mut self, sv: &V, arm: &ast::Arm, around: &Env, tail: bool) -> R<V> {
        let known = std::mem::take(&mut self.arm_known);
        let mut m = Locals::default();
        if let ast::PatternKind::Name(n) = &arm.pattern.kind {
            m.insert(graph_syntax::book::Sym::new(&n.name), sv.clone());
        }
        let env2 = push(around, Frame::Local(m));
        self.note_never_arm(arm);
        self.tail_here = tail && known.is_empty();
        self.with_arm_facts(&known, |ev| ev.arm_result(&arm.result, &env2))
    }

    /// An arm whose result is `never`, taken: kept for the message of an operator with no
    /// value for its pair (`opfields.rs`).
    pub(crate) fn note_never_arm(&mut self, arm: &ast::Arm) {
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
                let makers = self.list_makers()?;
                if super::listsets::is_set_of_lists(s, &makers) && !sets.is_empty() {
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
                // a struct set left is still a value not known: seen through the set (a view),
                // it would be a struct with only the fields the set names, though a struct set
                // is open (OPEN_QUESTIONS 49), and an arm below asking for a kind with more
                // fields would be said not to fit (`r: ReadCompleted` after `None`)
                let of_structs = |x: &V| matches!(x, V::Struct(_));
                if of_structs(&cur) || matches!(&cur, V::Union(xs) if xs.iter().any(of_structs)) {
                    return Ok(V::Res(*t, Rc::new(cur)));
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
            // a list of members of sets nobody narrows (`[cur, want]`), seen through the sets
            // they are in: a record whose entries are those sets, which the arms' sets take
            // apart as they take apart any set of lists (`minus_records`)
            V::List(l) if l.items.iter().chain(l.tail.iter()).any(|x| matches!(x, V::Res(..))) => {
                let through = |x: &V| match x {
                    V::Res(_, s) => (**s).clone(),
                    other => other.clone(),
                };
                let mut cur = V::List(Rc::new(ListV {
                    items: l.items.iter().map(through).collect(),
                    tail: l.tail.as_ref().map(through),
                    known: Default::default(),
                }));
                for _ in 0..2 {
                    for x in sets {
                        cur = self.minus(cur, x)?;
                    }
                }
                if cur.is_never() {
                    return Ok(V::Never);
                }
                for x in sets {
                    if self.fits(v, x, span)? == Fit::Yes {
                        return Ok(V::Never);
                    }
                }
                Ok(v.clone())
            }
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

    /// `s` without the members of `x`, both sets of records with entries (OPEN_QUESTIONS 159: a
    /// list is `{ len, self[i: Nat: < len]: _ }`; `ListRecord`): what `x` does not hold of `s`.
    /// A record is in `x` when each of its parts is in `x`'s set for that part (its `len`, and
    /// each entry it has), so where `x` holds all of `s` at every part but one, what is left is
    /// `s` with that part less `x`'s: `[]` takes the length 0 from a set of lists, `[_, []]` the
    /// empty list at position 1 from `[cur, want]`, `[true, .._]` the lists of booleans that
    /// begin with `true` from those of length 1 or more. At an entry, the records too short to
    /// have it are in `x` already (its `len` holds theirs), so they go too. Where `x` holds all
    /// of every part, nothing is left. `None` when `s` or `x` is not such a set, or `x` leaves
    /// more than one part of `s` that cannot be written as one set of records (`minus` keeps
    /// `s`). A union `x` takes its members away one after another.
    fn minus_records(&mut self, s: &V, x: &V) -> R<Option<V>> {
        if let V::Union(xs) = x {
            if !xs.iter().any(|y| matches!(y, V::List(_) | V::ListSet(_) | V::Inter(_))) {
                return Ok(None);
            }
            let mut cur = s.clone();
            for y in xs.iter() {
                if cur.is_never() {
                    break;
                }
                cur = self.minus(cur, y)?;
            }
            return Ok(Some(cur));
        }
        let Some(b) = self.list_record(x, false)? else { return Ok(None) };
        let Some(a) = self.list_record(s, true)? else { return Ok(None) };
        // the parts of `s` that `x` does not hold all of: its `len`, an entry at a position
        // a record of `s` may have, or every entry after those written
        let longest = longest_len(&a.len);
        let written = a.items.len().max(b.items.len());
        let mut differ: Option<Option<usize>> = None;
        let mut two = false;
        if !self.includes(&a.len, &b.len)? {
            differ = Some(None);
        }
        for i in 0..written.min(longest.unwrap_or(usize::MAX)) {
            let (ai, bi) = (a.entry(i).clone(), b.entry(i).clone());
            if !self.includes_records(&ai, &bi)? {
                two |= differ.is_some();
                differ = Some(Some(i));
                if two {
                    break;
                }
            }
        }
        let after = longest.is_none_or(|n| n > written);
        if !two && after && !self.includes_records(&a.tail, &b.tail)? {
            // (each entry after those written: not one part)
            return Ok(None);
        }
        if two {
            return Ok(None);
        }
        let span = Span::call_site();
        Ok(Some(match differ {
            None => V::Never,
            Some(None) => {
                let len = self.minus(a.len.clone(), &b.len)?;
                if len.is_never() {
                    V::Never
                } else if self.includes(&a.len, &len)? {
                    // (no length that can be written is taken away: `[_, _]` from every list)
                    return Ok(None);
                } else {
                    self.list_record_set(ListRecord { len, ..a }, s)?
                }
            }
            Some(Some(i)) => {
                let at = self.minus(a.entry(i).clone(), b.entry(i))?;
                // (the records with no entry at `i` are in `x`)
                let longer = V::Ty(range(Some(rat(i as i64 + 1)), None, true));
                let len = self.meet(a.len.clone(), longer, span)?;
                if len.is_never() || at.is_never() {
                    V::Never
                } else if self.includes_records(a.entry(i), &at)? && self.includes(&a.len, &len)? {
                    // (nothing that can be written is taken away)
                    return Ok(None);
                } else {
                    let mut items = a.items.clone();
                    while items.len() <= i {
                        items.push(a.tail.clone());
                    }
                    items[i] = at;
                    self.list_record_set(ListRecord { len, items, tail: a.tail }, s)?
                }
            }
        }))
    }

    /// Whether every member of `s` is in `x` (`includes`), where both may be sets of records
    /// with entries: a record of `s` is in `x` when each of its parts is in `x`'s set for that
    /// part (its `len`, and the entry at each position it may have).
    fn includes_records(&mut self, s: &V, x: &V) -> R<bool> {
        if self.includes(s, x)? {
            return Ok(true);
        }
        if !matches!(x, V::List(_) | V::ListSet(_) | V::Inter(_)) || !matches!(s, V::List(_) | V::ListSet(_) | V::Inter(_) | V::Struct(_)) {
            return Ok(false);
        }
        let Some(b) = self.list_record(x, false)? else { return Ok(false) };
        let Some(a) = self.list_record(s, true)? else { return Ok(false) };
        if !self.includes(&a.len, &b.len)? {
            return Ok(false);
        }
        let longest = longest_len(&a.len);
        let written = a.items.len().max(b.items.len());
        for i in 0..written.min(longest.unwrap_or(usize::MAX)) {
            let (ai, bi) = (a.entry(i).clone(), b.entry(i).clone());
            if !self.includes_records(&ai, &bi)? {
                return Ok(false);
            }
        }
        if longest.is_none_or(|n| n > written) && !self.includes_records(&a.tail, &b.tail)? {
            return Ok(false);
        }
        Ok(true)
    }

    /// A set of lists seen as the record each list is (OPEN_QUESTIONS 159, `ListRecord`): a list
    /// of sets (`[cur, want]`), a list pattern (`[a, ..r]`, its entries after `a` anything), a
    /// walk over every list (`[T; _]`, the library's `List` read as a set), such a walk narrowed
    /// by `len`, or a list of sets ending in one (`[false, ..[Bool; _]]`). `None` for any other
    /// set. A narrowing of the library's `List` is the set of lists it is (`as_list_set`).
    /// `whole`: `v` is a set taken apart (a subject), not the rest of a pattern, where `_` is
    /// every list.
    fn list_record(&mut self, v: &V, whole: bool) -> R<Option<ListRecord>> {
        let nat = || V::Ty(range(Some(rat(0)), None, true));
        Ok(match v {
            V::List(l) => {
                let n = l.items.len() as i64;
                match &l.tail {
                    None => Some(ListRecord { len: V::Val(Value::int(n)), items: l.items.clone(), tail: V::Any }),
                    Some(t) => {
                        let Some(rest) = self.list_record(t, false)? else { return Ok(None) };
                        let Some(len) = shifted(&rest.len, n) else { return Ok(None) };
                        let mut items = l.items.clone();
                        items.extend(rest.items);
                        Some(ListRecord { len, items, tail: rest.tail })
                    }
                }
            }
            // (after `..` in a pattern, a name or `_`: any list)
            V::Any if !whole => Some(ListRecord { len: nat(), items: vec![], tail: V::Any }),
            V::ListSet(ls) => Some(ListRecord { len: nat(), items: vec![], tail: ls.member.clone() }),
            V::Inter(ps) => {
                let mut rec: Option<ListRecord> = None;
                let mut lens = Vec::new();
                for p in ps.iter() {
                    match p {
                        V::Struct(sv) if sv.only_field("len") => lens.push(sv.clone()),
                        _ if rec.is_none() => match self.list_record(p, whole)? {
                            Some(r) => rec = Some(r),
                            None => return Ok(None),
                        },
                        _ => return Ok(None),
                    }
                }
                let Some(mut rec) = rec else { return Ok(None) };
                for sv in lens {
                    let view = sv.fresh(&self.made);
                    for n in self.statements_each_pieces(&sv.pieces, &view, "len")? {
                        rec.len = self.meet(rec.len, n, Span::call_site())?;
                    }
                }
                Some(rec)
            }
            V::Struct(_) => match self.as_list_set(v.clone())? {
                V::Struct(_) => None,
                ls => self.list_record(&ls, whole)?,
            },
            _ => None,
        })
    }

    /// The set of lists a `ListRecord` is, in the forms `list_record` reads: a list of sets
    /// where its `len` is one number, else the entries written first and a walk over every
    /// list after them, narrowed by the `len` left for it. `was`: the set it was made from,
    /// kept when nothing changed.
    fn list_record_set(&mut self, r: ListRecord, was: &V) -> R<V> {
        let k = r.items.len();
        if let V::Val(Value::Num(n)) = &r.len {
            if let Some(n) = num_traits::ToPrimitive::to_usize(&n.to_integer()) {
                let mut items = r.items;
                items.truncate(n);
                while items.len() < n {
                    items.push(r.tail.clone());
                }
                return Ok(V::List(Rc::new(ListV { items, tail: None, known: Default::default() })));
            }
        }
        let Some(rest_len) = shifted(&r.len, -(k as i64)) else { return Ok(was.clone()) };
        let rest_len = self.meet(rest_len, V::Ty(range(Some(rat(0)), None, true)), Span::call_site())?;
        if rest_len.is_never() {
            return Ok(V::Never);
        }
        let mut rest = self.lists_of(r.tail)?;
        if !matches!(&rest_len, V::Ty(d) if matches!(&**d, Desc::Range { lo: Some(l), hi: None, whole: true } if num_traits::Zero::is_zero(l))) {
            let len = self.len_set(rest_len);
            rest = V::inter(vec![rest, len]);
        }
        if k == 0 {
            return Ok(rest);
        }
        Ok(V::List(Rc::new(ListV { items: r.items, tail: Some(rest), known: Default::default() })))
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
        // a set of lists, and what a list pattern takes from it: records with entries
        if !matches!(s, V::Union(_)) {
            if let Some(left) = self.minus_records(&s, x)? {
                return Ok(left);
            }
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
                                        nhi = Some(nhi.map_or(num_rational::BigRational::clone(&b.clone()), |h| h.min(num_rational::BigRational::clone(&b.clone()))))
                                    }
                                    // whole numbers below `b`: up to `ceil(b) - 1`
                                    ast::Compare::Ge => match step(&b.ceil(), false) {
                                        Some(b2) => {
                                            nhi = Some(nhi.map_or(b2.clone(), |h| h.min(b2)))
                                        }
                                        None => return Ok(s),
                                    },
                                    ast::Compare::Lt => {
                                        nlo = Some(nlo.map_or(num_rational::BigRational::clone(&b.clone()), |l| l.max(num_rational::BigRational::clone(&b.clone()))))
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
                            return Ok(V::Val(Value::Num(std::rc::Rc::new(l.clone()))));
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

/// Whether a set a pattern writes may be a watch (`Changed: { watched: too_hot }`), or a list of
/// them (`in parts`): a struct that has `watched`. (Asked first, so that the patterns that are not
/// pay nothing.)
fn may_be_watch(v: &V) -> bool {
    match v {
        V::Struct(sv) => sv.has("watched"),
        V::Union(xs) => xs.iter().any(may_be_watch),
        V::Listed(l) => may_be_watch(&l.members) || matches!(l.members, V::Any),
        _ => false,
    }
}

/// Whether `v` is one value (a struct, a list, a scalar): a `match` gives it whole to the
/// first arm it fits, and there is no part of it to narrow a name to (section 5).
fn one_value(v: &V) -> bool {
    matches!(v, V::Val(_) | V::Struct(_) | V::List(_) | V::Gen(..) | V::Map(_) | V::Lazy(_) | V::Never)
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
            let x = self.cx.index_term(t, it, md.clone());
            out.push(self.view(x, member.clone())?);
        }
        Ok((c, out))
    }

    /// A Bool term as a fit: known, or a test as the program runs.
    pub(super) fn fit_of_term(&mut self, c: crate::value::TermId) -> Fit {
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


// ------------------------------------------------------------------ the left of a statement

/// Where the names around the left of a statement are looked for, to tell a name the left
/// reads from one it makes: the scope around some braces, or (for a statement of a file) the
/// library's names and the language's.
pub(crate) enum Around<'a> {
    Env(&'a Env),
    File,
}

thread_local! {
    /// The names the library writes, and the sets of the language: what a statement of a
    /// file sees around it.
    static LIBRARY_NAMES: std::collections::BTreeSet<String> = {
        let mut out: std::collections::BTreeSet<String> =
            ["Number", "Str", "Id"].iter().map(|s| s.to_string()).collect();
        if let Ok(p) = super::library::library_program() {
            for it in &p.items {
                if let ast::Item::Statement(s) = it {
                    if let Some(n) = s.left.as_name() {
                        out.insert(n.name.to_string());
                    }
                }
            }
        }
        out
    };
}

impl Ev {
    /// The left of a statement as the scope it is a statement of reads it (section 4,
    /// "Taking apart"). Its names are statements about that scope's own names, with two
    /// readings that need the names around:
    ///
    /// - a name inside the pattern that something outside the scope says something about
    ///   (`Int32`, a name of the file seen from braces), and that no statement of the scope
    ///   writes on its own, is read, as in an arm: the part must be in its value;
    /// - a field of a struct pattern whose own pattern names nothing names the field, as
    ///   `{ y }` does: `{ target: Int32 }: e` says `target` is `e.target`, and an `Int32`.
    ///   (`{ x: left }` with `left` a new name names `left`.)
    ///
    /// `own` are the names the scope's statements write on their own (`name: …`).
    pub(crate) fn resolve_left(
        &mut self,
        p: &ast::Pattern,
        own: &std::collections::BTreeSet<String>,
        around: &Around,
    ) -> R<ast::Pattern> {
        use ast::PatternKind as P;
        // the whole left being one name is the plain statement `name: …`
        if matches!(p.kind, P::Name(_)) {
            return Ok(p.clone());
        }
        self.resolve_part(p, own, around)
    }

    fn resolve_part(
        &mut self,
        p: &ast::Pattern,
        own: &std::collections::BTreeSet<String>,
        around: &Around,
    ) -> R<ast::Pattern> {
        use ast::PatternKind as P;
        let kind = match &p.kind {
            P::Name(n) => {
                if !own.contains(n.name.as_str()) && self.said_around(&n.name, around)? {
                    P::Test(ast::Expr {
                        kind: ast::ExprKind::Name(n.clone()),
                        span: n.span,
                    })
                } else {
                    P::Name(n.clone())
                }
            }
            P::Any | P::Test(_) => p.kind.clone(),
            P::Within { pattern, set } => P::Within {
                pattern: Box::new(self.resolve_part(pattern, own, around)?),
                set: set.clone(),
            },
            P::List { items, rest } => P::List {
                items: items.iter().map(|x| self.resolve_part(x, own, around)).collect::<R<Vec<_>>>()?,
                rest: match rest {
                    Some(r) => Some(Box::new(self.resolve_part(r, own, around)?)),
                    None => None,
                },
            },
            P::Seq { parts } => P::Seq {
                parts: parts
                    .iter()
                    .map(|x| {
                        Ok(match x {
                            ast::Part::One(q) => ast::Part::One(self.resolve_part(q, own, around)?),
                            ast::Part::Spread(q) => ast::Part::Spread(self.resolve_part(q, own, around)?),
                        })
                    })
                    .collect::<R<Vec<_>>>()?,
            },
            P::Struct { fields } => {
                let mut out = Vec::with_capacity(fields.len());
                for fp in fields {
                    // `{ y }`: the field `y` named `y`
                    let q = if is_pun(fp) {
                        fp.pattern.clone()
                    } else {
                        let q = self.resolve_part(&fp.pattern, own, around)?;
                        if q.names().is_empty() {
                            named_field(&fp.field, &q).unwrap_or(q)
                        } else {
                            q
                        }
                    };
                    out.push(ast::FieldPattern {
                        field: fp.field.clone(),
                        pattern: q,
                        span: fp.span,
                    });
                }
                P::Struct { fields: out }
            }
        };
        Ok(ast::Pattern { kind, span: p.span })
    }

    /// In an arm, the pattern of the field `fp` that also names the field, as `{ y }` does,
    /// when its own pattern names nothing and nothing in scope says something about the
    /// field's name: `{ x: Int32 } => x + 1`. `None` leaves the pattern as written.
    pub(crate) fn arm_field_named(&mut self, fp: &ast::FieldPattern, env: &Env) -> R<Option<ast::Pattern>> {
        use ast::PatternKind as P;
        if matches!(&fp.pattern.kind, P::Name(n) if n.name == fp.field.name) {
            return Ok(None);
        }
        if self.pattern_reads(&fp.field.name, env)? {
            return Ok(None);
        }
        let own = std::collections::BTreeSet::new();
        let q = self.resolve_part(&fp.pattern, &own, &Around::Env(env))?;
        if !q.names().is_empty() {
            return Ok(None);
        }
        Ok(named_field(&fp.field, &q))
    }

    /// A field of a struct pattern on the left of a statement that an arm's walk takes apart
    /// (a rule's key): a field whose pattern names nothing names the field, whatever is around,
    /// as `resolve_left` has it (`{ order }`, `{ order: [Int; _] }`). The pattern to walk
    /// (`None`: as written), and whether its name (`within_inner`) is the field's, made
    /// whatever is around (`made_names`).
    fn left_field_named(&mut self, fp: &ast::FieldPattern, env: &Env) -> R<(Option<ast::Pattern>, bool)> {
        if is_pun(fp) {
            return Ok((None, true));
        }
        let own = std::collections::BTreeSet::new();
        let q = self.resolve_part(&fp.pattern, &own, &Around::Env(env))?;
        if !q.names().is_empty() {
            return Ok((None, false));
        }
        Ok(match named_field(&fp.field, &q) {
            Some(n) => (Some(n), true),
            None => (None, false),
        })
    }

    /// Whether the name pattern `p` makes a name whatever is around (`made_names`).
    pub(crate) fn made_here(&self, p: &ast::Pattern) -> bool {
        !self.made_names.is_empty() && self.made_names.contains(&(p as *const ast::Pattern as usize))
    }

    /// The struct patterns of a rule's key, which is the left of a statement: their fields
    /// are names of the rule's scope (`left_structs`).
    pub(crate) fn note_left_structs(&mut self, p: &ast::Pattern) {
        use ast::PatternKind as P;
        match &p.kind {
            P::Name(_) | P::Any | P::Test(_) => {}
            P::Within { pattern, .. } => self.note_left_structs(pattern),
            P::List { items, rest } => {
                for x in items {
                    self.note_left_structs(x);
                }
                if let Some(r) = rest {
                    self.note_left_structs(r);
                }
            }
            P::Seq { parts } => {
                for x in parts {
                    self.note_left_structs(x.inner());
                }
            }
            P::Struct { fields } => {
                self.left_structs.insert(p as *const ast::Pattern as usize);
                for f in fields {
                    self.note_left_structs(&f.pattern);
                }
            }
        }
    }

    /// Whether something outside the scope says something about `name`.
    fn said_around(&mut self, name: &str, around: &Around) -> R<bool> {
        match around {
            Around::Env(env) => self.pattern_reads(name, env),
            Around::File => Ok(LIBRARY_NAMES.with(|l| l.contains(name))),
        }
    }
}

/// Whether the field pattern is `{ y }`: the field `y` named `y`.
fn is_pun(fp: &ast::FieldPattern) -> bool {
    matches!(&fp.pattern.kind, ast::PatternKind::Name(n) if n.name == fp.field.name && n.span.start() == fp.field.span.start())
}

/// `q`, a pattern that names nothing, as the pattern of the field `f` that names it `f`:
/// `Int32` is `f: Int32`, `_` is `f`, `> 0` is `f: > 0`. `None` for a list or struct
/// pattern, which is left as it is.
fn named_field(f: &ast::Name, q: &ast::Pattern) -> Option<ast::Pattern> {
    use ast::PatternKind as P;
    let kind = match &q.kind {
        P::Any => P::Name(f.clone()),
        P::Test(e) => P::Within {
            pattern: Box::new(ast::Pattern {
                kind: P::Name(f.clone()),
                span: f.span,
            }),
            set: Box::new(e.clone()),
        },
        P::Within { pattern, set } => P::Within {
            pattern: Box::new(named_field(f, pattern)?),
            set: set.clone(),
        },
        _ => return None,
    };
    Some(ast::Pattern { kind, span: q.span })
}

/// The pattern before the sets of a pattern `p: A: B` (`p`).
pub(crate) fn within_inner(p: &ast::Pattern) -> &ast::Pattern {
    let mut q = p;
    while let ast::PatternKind::Within { pattern, .. } = &q.kind {
        q = pattern;
    }
    q
}

/// A set of lists seen as records (OPEN_QUESTIONS 159, `List: { len: Nat, self[i: Nat: < len]:
/// _ }`): the set its `len` is in, and the set of the entry at each position, `items` from 0
/// and `tail` at every position after them. A position at or past a record's `len` has no
/// entry, whatever the set there says.
struct ListRecord {
    len: V,
    items: Vec<V>,
    tail: V,
}

impl ListRecord {
    fn entry(&self, i: usize) -> &V {
        self.items.get(i).unwrap_or(&self.tail)
    }
}

/// The most entries a record whose `len` is in `len` has, when there is a most.
fn longest_len(len: &V) -> Option<usize> {
    super::sets::exact_part(len).and_then(|n| match n.hull() {
        (_, Some(h), _) => num_traits::ToPrimitive::to_usize(&h.floor().to_integer()),
        _ => None,
    })
}

/// A set of whole numbers moved by `by` (`n + by` for each `n` in it), when it is a set of exact
/// numbers.
fn shifted(len: &V, by: i64) -> Option<V> {
    use std::ops::Bound;
    let ns = super::sets::exact_part(len)?;
    let by = rat(by);
    let mv = |b: &Bound<Rat>| match b {
        Bound::Included(x) => Bound::Included(x + by.clone()),
        Bound::Excluded(x) => Bound::Excluded(x + by.clone()),
        Bound::Unbounded => Bound::Unbounded,
    };
    let ivs = ns.ivs.iter().map(|(l, h)| (mv(l), mv(h))).collect();
    let step = match &ns.step {
        super::numset::Step::All => super::numset::Step::All,
        super::numset::Step::Every { m, res } => {
            let mut res: Vec<Rat> = res.iter().map(|r| super::numset::floor_mod(&(r + by.clone()), m)).collect();
            res.sort();
            super::numset::Step::Every { m: m.clone(), res }
        }
    };
    Some(V::nums(super::numset::NumSet::new(ivs, step)))
}
