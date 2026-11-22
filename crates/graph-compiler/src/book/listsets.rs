//! `[items; n]` and `..s` anywhere in brackets (book section 4): making these sets of lists,
//! and where `&`, `fits`, `disjoint` and `includes` hand a question about sets of lists to
//! the automata of `auto.rs`.

use super::auto::{Mode, Seen};
use super::eval::{err, Ev, R};
use super::lists::{is_list_value, list_of};
use super::val::*;
use crate::value::{range, rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

/// The most members `[items; n]` with a known `n` is written out to.
const MAX_WRITTEN: usize = 10_000_000;

impl Ev {
    /// The library's `List`, every list.
    pub fn every_list_set(&mut self) -> R<V> {
        match self.lib_by_name.get("List").copied() {
            Some(i) => self.name_value(i),
            None => Ok(V::Any),
        }
    }

    /// `[T; _]`: every list whose members are each in `member`. Kept as the set a walk over
    /// every list makes (`ListSetV`), the form a Rust `Vec` keeps (section 12).
    pub fn lists_of(&mut self, member: V) -> R<V> {
        let source = self.every_list_set()?;
        Ok(V::ListSet(Rc::new(ListSetV {
            source,
            member,
            source_name: Some("List".into()),
        })))
    }

    /// A struct set saying only that `len` is in `n` (what `{ len: n }` says).
    pub fn len_set(&mut self, n: V) -> V {
        V::Struct(StructV::new(
            vec![Piece::Given {
                name: "len".into(),
                val: n,
            }],
            None,
            &self.made,
        ))
    }

    /// `[items; n]` (section 4): the members of `group` written out `n` times over.
    pub fn eval_repeat(&mut self, group: &ast::Expr, count: &ast::Expr, env: &Env, span: Span) -> R<V> {
        let raw = self.eval(count, env)?;
        let any_count = matches!(raw, V::Any);
        // the count is a whole number from 0 on
        let nat = V::Ty(range(Some(rat(0)), None, true));
        let n = if any_count {
            nat
        } else {
            let r = self.need_count(raw, count.span)?;
            match &r {
                // a number written out: one of the whole numbers, or no count at all
                V::Val(_) => self.meet(r, nat, count.span)?,
                _ => {
                    if self.disjoint(&r, &nat)? {
                        V::Never
                    } else {
                        r
                    }
                }
            }
        };
        if n.is_never() {
            return Ok(V::Never);
        }
        let g = self.eval(group, env)?;
        if g.is_never() {
            // no copy can be written; none is the empty list
            let zero = self.fits(&V::Val(Value::int(0)), &n, span)?;
            return Ok(match zero {
                Fit::No => V::Never,
                _ => super::lists::empty_list(),
            });
        }
        // a known count: the members written out
        if let V::Val(Value::Num(r)) = &n {
            let k = num_traits::ToPrimitive::to_usize(r.numer()).unwrap_or(usize::MAX);
            if let V::List(l) = &g {
                if l.tail.is_none() {
                    if l.items.len().saturating_mul(k) > MAX_WRITTEN {
                        return err("E-DEPTH", span, "this list is too long to keep");
                    }
                    let mut items = Vec::with_capacity(l.items.len() * k);
                    for _ in 0..k {
                        items.extend(l.items.iter().cloned());
                    }
                    return Ok(list_of(items));
                }
            }
            if k > 4096 {
                return super::eval::unsupported(
                    span,
                    "writing out a list with `..` inside more than 4096 times",
                );
            }
            let parts = (0..k).map(|_| SeqPart::Many(g.clone())).collect();
            return self.seq(parts, span);
        }
        // one member, any number of times: the set a Rust `Vec` keeps; with a count, also
        // what `{ len: n }` says
        if let V::List(l) = &g {
            if l.tail.is_none() && l.items.len() == 1 {
                let each = self.lists_of(l.items[0].clone())?;
                if any_count {
                    return Ok(each);
                }
                let len = self.len_set(n);
                return Ok(V::inter(vec![each, len]));
            }
        }
        self.seq(
            vec![SeqPart::Rep {
                group: g,
                count: n,
            }],
            span,
        )
    }

    /// A count where it is needed: a number, a set of numbers, or a value not known.
    fn need_count(&mut self, v: V, span: Span) -> R<V> {
        match &v {
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => Ok(x),
                None => err(
                    "E-NEVER",
                    span,
                    "the count of `[items; n]` needs itself",
                ),
            },
            V::List(_) | V::Struct(_) | V::Seq(_) | V::ListSet(_) | V::Gen(..) => err(
                "E-NEVER",
                span,
                "the count of `[items; n]` is a whole number, and this is not one",
            ),
            _ => Ok(v),
        }
    }

    /// `[a, ..xs, b]` (section 4): when every part written with `..` is one list, the walk
    /// it is short for; when one is a set of lists, the set of lists made of the parts.
    pub fn eval_concat(
        &mut self,
        parts: &[ast::Part<ast::Expr>],
        walk: &ast::Expr,
        env: &Env,
        span: Span,
    ) -> R<V> {
        let mut vs: Vec<SeqPart> = Vec::new();
        let mut a_set = false;
        for p in parts {
            match p {
                ast::Part::One(e) => {
                    let v = self.eval(e, env)?;
                    vs.push(SeqPart::One(v));
                }
                ast::Part::Spread(e) => {
                    let v = self.eval(e, env)?;
                    let v = match v {
                        V::Lazy(i) => match self.resolve_lazy(i)? {
                            Some(x) => x,
                            // a name being worked out, put between other parts: a set that
                            // mentions itself (`S: [] | [0, ..S, 1];`); a list that is its
                            // own part would never end
                            None => {
                                a_set = true;
                                V::Lazy(i)
                            }
                        },
                        other => other,
                    };
                    if is_set_of_lists(&v) {
                        a_set = true;
                    }
                    vs.push(SeqPart::Many(v));
                }
            }
        }
        if !a_set {
            return self.eval(walk, env);
        }
        self.seq(vs, span)
    }

    /// The parts as a set of lists, in the simplest form that says it: brackets when only the
    /// last part has more than one member's worth of choice.
    pub fn seq(&mut self, parts: Vec<SeqPart>, span: Span) -> R<V> {
        // a list written out in a part is its members, one by one
        let mut flat: Vec<SeqPart> = Vec::new();
        for p in parts {
            match p {
                SeqPart::Many(V::List(l)) => {
                    for x in l.items.iter() {
                        flat.push(SeqPart::One(x.clone()));
                    }
                    if let Some(t) = &l.tail {
                        flat.push(SeqPart::Many(t.clone()));
                    }
                }
                SeqPart::Many(V::Seq(s)) => {
                    for q in s.parts.iter() {
                        flat.push(match q {
                            SeqPart::One(x) => SeqPart::One(x.clone()),
                            SeqPart::Many(x) => SeqPart::Many(x.clone()),
                            SeqPart::Rep { group, count } => SeqPart::Rep {
                                group: group.clone(),
                                count: count.clone(),
                            },
                        });
                    }
                }
                SeqPart::One(V::Never) | SeqPart::Many(V::Never) => return Ok(V::Never),
                other => flat.push(other),
            }
        }
        let inner = flat.len().saturating_sub(1);
        if flat[..inner].iter().all(|p| matches!(p, SeqPart::One(_)))
            && !flat.iter().any(|p| matches!(p, SeqPart::Rep { .. }))
        {
            let mut items = Vec::new();
            let mut tail = None;
            for p in flat {
                match p {
                    SeqPart::One(x) => items.push(x),
                    SeqPart::Many(t) => tail = Some(t),
                    SeqPart::Rep { .. } => unreachable!(),
                }
            }
            return Ok(self.make_list(items, tail));
        }
        let v = V::Seq(Rc::new(SeqV { parts: flat }));
        // a set with no list in it is `never`
        if self.empty_by_automaton(&v, span)? == Seen::Yes {
            return Ok(V::Never);
        }
        Ok(v)
    }

    // ------------------------------------------------------------------ questions handed over

    /// `a & b` of two sets of lists where the automaton is needed: a form written with `;` or
    /// `..` before the end, two names that mention themselves, or a set narrowed by `len`
    /// (`List & { len: 3 }`, `Ints & { len: <= 2 }`). `None` when the question is not one of
    /// these. The answer is `never` when no list is in both, the lists written out when they
    /// are a few (`[_, _, _]`), and otherwise both sets, kept as `a & b`.
    pub fn meet_list_sets(&mut self, a: &V, b: &V, span: Span) -> R<Option<V>> {
        if is_list_value(a) || is_list_value(b) {
            return Ok(None);
        }
        let ca = self.list_set_class(a)?;
        let cb = self.list_set_class(b)?;
        let (Some(ca), Some(cb)) = (ca, cb) else {
            return Ok(None);
        };
        let needs = ca.seq
            || cb.seq
            || (ca.recursive && cb.recursive)
            || (ca.recursive && cb.len_only)
            || (cb.recursive && ca.len_only)
            || (ca.len_only && cb.struct_lists && !cb.walked)
            || (cb.len_only && ca.struct_lists && !ca.walked);
        if !needs {
            return Ok(None);
        }
        let both = V::inter(vec![a.clone(), b.clone()]);
        let Some(n) = self.automaton(&both, Mode::Sets, span)? else {
            // the automaton cannot be built (a name that mentions itself before the end of
            // its brackets): kept as written, unless the old way can see further
            if ca.seq || cb.seq || (ca.recursive && cb.recursive) {
                return Ok(Some(both));
            }
            return Ok(None);
        };
        match self.nfa_empty(&n, span)? {
            Seen::Yes => return Ok(Some(V::Never)),
            Seen::No | Seen::CannotTell => {}
        }
        // a few lists of a fixed length: written out, so that their positions can be read
        if !ca.walked && !cb.walked {
            if let Some(shapes) = self.nfa_shapes(&n, span)? {
                let alts: Vec<V> = shapes.into_iter().map(list_of).collect();
                return Ok(Some(V::union(alts)));
            }
        }
        if ca.seq || cb.seq || ca.recursive || cb.recursive {
            return Ok(Some(both));
        }
        Ok(None)
    }

    /// Whether two sets of lists the automaton answers for (as for `meet_list_sets`) share no
    /// list. `None` when they are not such sets.
    pub fn disjoint_list_sets(&mut self, a: &V, b: &V, span: Span) -> R<Option<bool>> {
        if is_list_value(a) || is_list_value(b) {
            return Ok(None);
        }
        let (Some(ca), Some(cb)) = (self.list_set_class(a)?, self.list_set_class(b)?) else {
            return Ok(None);
        };
        if !(ca.seq || cb.seq || (ca.recursive && cb.recursive)) {
            return Ok(None);
        }
        let both = V::inter(vec![a.clone(), b.clone()]);
        Ok(Some(self.empty_by_automaton(&both, span)? == Seen::Yes))
    }

    /// Whether every list of `a` is in `b`, for sets the automaton answers for. `None` when
    /// they are not such sets.
    pub fn includes_list_sets(&mut self, a: &V, b: &V, span: Span) -> R<Option<bool>> {
        if is_list_value(a) || is_list_value(b) {
            return Ok(None);
        }
        let (Some(ca), Some(cb)) = (self.list_set_class(a)?, self.list_set_class(b)?) else {
            return Ok(None);
        };
        if !(ca.seq || cb.seq || ca.recursive || cb.recursive) {
            return Ok(None);
        }
        Ok(Some(self.includes_by_automaton(a, b, span)? == Seen::Yes))
    }

    /// What kind of set of lists `v` is, for `meet_list_sets`: `None` when it is not one.
    fn list_set_class(&mut self, v: &V) -> R<Option<Class>> {
        let mut c = Class::default();
        if !self.classify(v, &mut c, 0)? {
            return Ok(None);
        }
        Ok(Some(c))
    }

    fn classify(&mut self, v: &V, c: &mut Class, depth: u32) -> R<bool> {
        if depth > 16 {
            return Ok(false);
        }
        match v {
            V::Seq(_) => {
                c.seq = true;
                Ok(true)
            }
            V::ListSet(_) => {
                c.walked = true;
                Ok(true)
            }
            V::Lazy(i) => {
                let Some(x) = self.resolve_lazy(*i)? else {
                    return Ok(false);
                };
                let mut inner = Class::default();
                if !self.classify(&x, &mut inner, depth + 1)? {
                    return Ok(false);
                }
                // a name whose brackets end with a name: a set that repeats
                if mentions_name_last(&x) {
                    c.recursive = true;
                }
                c.merge(&inner);
                Ok(true)
            }
            V::Union(xs) | V::Inter(xs) => {
                let xs = xs.clone();
                let mut any = false;
                for x in xs.iter() {
                    if self.classify(x, c, depth + 1)? {
                        any = true;
                    } else if matches!(v, V::Union(_)) {
                        return Ok(false);
                    }
                }
                Ok(any)
            }
            V::List(l) => {
                if matches!(&l.tail, Some(V::Lazy(_))) {
                    c.recursive = true;
                }
                if let Some(t) = &l.tail {
                    let t = t.clone();
                    let mut inner = Class::default();
                    if self.classify(&t, &mut inner, depth + 1)? {
                        c.merge(&inner);
                    }
                }
                Ok(true)
            }
            V::Struct(sv) => {
                let fs = sv.fields();
                if fs.len() == 1 && fs.contains("len") {
                    c.len_only = true;
                    return Ok(true);
                }
                if fs.contains("len") && (fs.contains("first") || fs.len() > 3) {
                    c.struct_lists = true;
                    return Ok(true);
                }
                if fs.contains("len") {
                    c.struct_lists = true;
                    return Ok(true);
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    /// Whether the known list `v` fits the set `s` written with `;` or `..` before the end:
    /// `None` when it is not such a set, or `v`'s members are not all known.
    pub fn fits_seq(&mut self, v: &V, s: &V, span: Span) -> R<Option<Fit>> {
        if !matches!(s, V::Seq(_)) || !is_list_value(v) {
            return Ok(None);
        }
        if self.list_ends(v)? == Some(false) {
            return Ok(Some(Fit::No));
        }
        let Some(items) = self.list_items(v, span)? else {
            return Ok(None);
        };
        if let Some(f) = self.fits_by_automaton(&items, s, span)? {
            return Ok(Some(f));
        }
        // no automaton (a name that mentions itself before the end of its brackets): the
        // parts tried at each place they can take the members, each a smaller list
        let V::Seq(sq) = s else { unreachable!() };
        let sq = sq.clone();
        Ok(Some(self.parts_fit(&items, &sq.parts, span)?))
    }

    /// Whether the members `items` are, in turn, what `parts` say.
    fn parts_fit(&mut self, items: &[V], parts: &[SeqPart], span: Span) -> R<Fit> {
        let Some((p, more)) = parts.split_first() else {
            return Ok(if items.is_empty() { Fit::Yes } else { Fit::No });
        };
        match p {
            SeqPart::One(l) => {
                let Some((x, rest)) = items.split_first() else {
                    return Ok(Fit::No);
                };
                let f = self.fits(x, l, span)?;
                if f == Fit::No {
                    return Ok(f);
                }
                let r = self.parts_fit(rest, more, span)?;
                Ok(self.fit_and(f, r))
            }
            SeqPart::Many(s) => {
                let mut acc = Fit::No;
                for cut in 0..=items.len() {
                    let r = self.parts_fit(&items[cut..], more, span)?;
                    if r == Fit::No {
                        continue;
                    }
                    let f = self.fits(&list_of(items[..cut].to_vec()), s, span)?;
                    let both = self.fit_and(f, r);
                    acc = self.fit_or(acc, both);
                    if acc == Fit::Yes {
                        break;
                    }
                }
                Ok(acc)
            }
            SeqPart::Rep { group, count } => {
                let mut acc = Fit::No;
                for cut in 0..=items.len() {
                    let r = self.parts_fit(&items[cut..], more, span)?;
                    if r == Fit::No {
                        continue;
                    }
                    let f = self.copies_fit(&items[..cut], group, count, 0, span)?;
                    let both = self.fit_and(f, r);
                    acc = self.fit_or(acc, both);
                    if acc == Fit::Yes {
                        break;
                    }
                }
                Ok(acc)
            }
        }
    }

    /// Whether `items` are some number of copies of `group`, `done` copies already read, that
    /// number in `count`.
    fn copies_fit(&mut self, items: &[V], group: &V, count: &V, done: usize, span: Span) -> R<Fit> {
        let here = if items.is_empty() {
            self.fits(&V::Val(Value::int(done as i64)), count, span)?
        } else {
            Fit::No
        };
        if items.is_empty() || here == Fit::Yes {
            return Ok(here);
        }
        let mut acc = here;
        for cut in 1..=items.len() {
            let f = self.fits(&list_of(items[..cut].to_vec()), group, span)?;
            if f == Fit::No {
                continue;
            }
            let r = self.copies_fit(&items[cut..], group, count, done + 1, span)?;
            let both = self.fit_and(f, r);
            acc = self.fit_or(acc, both);
            if acc == Fit::Yes {
                break;
            }
        }
        Ok(acc)
    }
}

/// What `meet_list_sets` needs to know of a set of lists.
#[derive(Default, Clone, Copy)]
struct Class {
    /// Written with `;` or `..` before the end.
    seq: bool,
    /// A name that mentions itself at the end of its brackets.
    recursive: bool,
    /// Only `{ len: n }`.
    len_only: bool,
    /// The library's `List`, `Empty` or `Cons`, or such a struct.
    struct_lists: bool,
    /// Made by walking a set of lists (`[T; _]`): kept so for its Rust form.
    walked: bool,
}

impl Class {
    fn merge(&mut self, o: &Class) {
        self.seq |= o.seq;
        self.recursive |= o.recursive;
        self.len_only |= o.len_only;
        self.struct_lists |= o.struct_lists;
        self.walked |= o.walked;
    }
}

/// Whether some alternative is brackets whose last part is a name (`[Int32, ..Ints]`).
fn mentions_name_last(v: &V) -> bool {
    match v {
        V::Union(xs) => xs.iter().any(mentions_name_last),
        V::List(l) => matches!(&l.tail, Some(V::Lazy(_))),
        _ => false,
    }
}

/// Whether `v`, written after `..` in brackets, is a set of lists rather than one list.
pub fn is_set_of_lists(v: &V) -> bool {
    match v {
        V::ListSet(_) | V::Seq(_) | V::Rec(_) | V::Any => true,
        V::Union(xs) => xs.iter().any(|x| is_set_of_lists(x) || matches!(x, V::List(_))),
        V::Inter(xs) => xs.iter().any(is_set_of_lists),
        V::Struct(sv) => sv.has("len") && !sv.fields().iter().any(|f| f == "first"),
        V::List(l) => !l.items.iter().all(|x| x.is_value()) || l.tail.as_ref().is_some_and(is_set_of_lists),
        _ => false,
    }
}
