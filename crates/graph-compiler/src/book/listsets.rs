//! `[items; n]` and `..s` anywhere in brackets (book section 4): making these sets of lists,
//! and where `:`, `fits`, `disjoint` and `includes` hand a question about sets of lists to
//! the automata of `auto.rs`.

use super::auto::{Mode, Seen};
use super::eval::{err, Ev, R};
use super::lists::{is_list_value, list_of};
use super::val::*;
use crate::value::{range, rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

/// The most ways a list may be taken by the parts of a set of lists (`narrow_list`).
const MAX_WAYS: usize = 1024;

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
                    let one = l.items.len() == 1 && !l.items[0].is_value();
                    let v = list_of(items);
                    // `[T; 3]`: kept in Rust as an array (section 12)
                    if let (true, V::List(nl)) = (one && k > 0, &v) {
                        self.arrays.insert(Rc::as_ptr(nl) as usize, nl.clone());
                    }
                    return Ok(v);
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
                        // a list chosen as the program runs: a list not known when compiling
                        other => match self.chosen_list(&other, e.span)? {
                            Some(l) => l,
                            None => other,
                        },
                    };
                    // (a narrowing of the library's `List` that is a set of lists, `..List`: the
                    // set of lists it is)
                    let v = match &v {
                        V::Struct(_) => self.as_list_set(v)?,
                        _ => v,
                    };
                    let makers = self.list_makers()?;
                    if is_set_of_lists(&v, &makers) {
                        a_set = true;
                    }
                    vs.push(SeqPart::Many(v));
                }
            }
        }
        if !a_set {
            // a part that arrives while the program runs (`[..was.items, new]`): the members
            // of each part in turn, as a run-time step; the same list the walk writes
            if let Some(v) = self.concat_residual(&vs, span)? {
                return Ok(v);
            }
            return self.concat_walk(vs, walk, env);
        }
        self.seq(vs, span)
    }

    /// The walk `[a, ..xs, b, ..ys]` is short for (`[m for part in [[a], xs, [b], ys], m in
    /// part]`), given the parts already worked out (`vs`, in order): its list of parts is
    /// those values (runs of single members as one list each, as the walk writes them), not
    /// the parts worked out a second time. (Worked out again, each part that holds a spread
    /// itself was worked out twice, and so on down: twice as much work for each level.)
    fn concat_walk(&mut self, vs: Vec<SeqPart>, walk: &ast::Expr, env: &Env) -> R<V> {
        let ast::ExprKind::ListFor(f) = &walk.kind else {
            return self.eval(walk, env);
        };
        if f.clauses.len() != 2 {
            return self.eval(walk, env);
        }
        // every part a list kept as its members, each member one value: the walk gives each
        // member as it is, in turn (its pattern is a bare name and its body that name), so
        // its value is those members side by side, worked out without stepping the walk
        if let Some(items) = self.members_in_turn(&vs, walk.span)? {
            return Ok(list_of(items));
        }
        // the walk with its list of parts read from a name the program cannot write, kept
        // once for each `[…]` of the source (its place is the walk's own)
        const PARTS: &str = "\u{b7}parts";
        let at = walk.span.byte_range();
        let key = (walk as *const ast::Expr as usize, at.start, at.end);
        let reads = match self.concat_walks.get(&key) {
            Some(e) => e.clone(),
            None => {
                let mut f2 = f.clone();
                f2.clauses[0].list = ast::Expr {
                    kind: ast::ExprKind::Name(ast::Name { name: graph_syntax::book::Sym::from(PARTS.to_string()), span: f2.clauses[0].list.span }),
                    span: f2.clauses[0].list.span,
                };
                let e = Rc::new(ast::Expr { kind: ast::ExprKind::ListFor(f2), span: walk.span });
                self.concat_walks.insert(key, e.clone());
                e
            }
        };
        let mut lists = Vec::new();
        let mut run = Vec::new();
        for p in vs {
            match p {
                SeqPart::One(v) => run.push(v),
                SeqPart::Many(v) => {
                    if !run.is_empty() {
                        let l = self.make_list(std::mem::take(&mut run), None);
                        lists.push(l);
                    }
                    lists.push(v);
                }
                SeqPart::Rep { .. } => return self.eval(walk, env),
            }
        }
        if !run.is_empty() {
            let l = self.make_list(run, None);
            lists.push(l);
        }
        let parts = self.make_list(lists, None);
        let mut names = super::val::Locals::default();
        names.insert(graph_syntax::book::Sym::new(&PARTS), parts);
        let env2 = push(env, Frame::Local(names));
        self.eval(&reads, &env2)
    }

    /// The members of the parts of `[a, ..xs, b]` in turn, when the walk the spread is short
    /// for would give exactly them: in the plain way of working out known values
    /// (`tail_mode`), every part one value or a list kept as its members (or a view of one),
    /// and every member one value that is not a term, a choice or a set held as a value (what
    /// the walk's bare name gives back as it is). `None` otherwise: the walk is worked out.
    ///
    /// Each member laid out is a step of the budget (`Ev::spend`), charged before the list is
    /// made, as the walk's steps were: a list that doubles at each step still stops with
    /// `E-TOO-BIG` (or at the memory guard, which the steps look at) before it is laid out.
    fn members_in_turn(&mut self, vs: &[SeqPart], span: Span) -> R<Option<Vec<V>>> {
        if !self.tail_mode() {
            return Ok(None);
        }
        fn plain(v: &V) -> bool {
            match v {
                V::Val(x) => !matches!(x, Value::Map(_)),
                V::Struct(_) => true,
                V::List(l) => l.tail.is_none() && l.items.iter().all(plain),
                _ => false,
            }
        }
        let mut n = 0;
        for p in vs {
            n += match p {
                SeqPart::One(v) if plain(v) => 1,
                SeqPart::Many(V::List(l)) if l.tail.is_none() && l.items.iter().all(plain) => l.items.len(),
                SeqPart::Many(V::Gen(g, off)) => match &g.kind {
                    GenKind::Of { list } if list.tail.is_none() && *off <= list.items.len() && list.items[*off..].iter().all(plain) => {
                        list.items.len() - off
                    }
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            };
        }
        for _ in 0..n {
            self.spend_step(span)?;
        }
        let mut out = Vec::with_capacity(n);
        for p in vs {
            match p {
                SeqPart::One(v) => out.push(v.clone()),
                SeqPart::Many(V::List(l)) => out.extend(l.items.iter().cloned()),
                SeqPart::Many(V::Gen(g, off)) => {
                    if let GenKind::Of { list } = &g.kind {
                        out.extend(list.items[*off..].iter().cloned());
                    }
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(out))
    }

    /// `[a, ..xs, b]` where some part is a list not known when compiling: the vectors of the
    /// parts joined in turn (`Op::Concat`), a list whose members are in the union of the
    /// parts' member sets. `None` when every part is known (the walk is worked out).
    pub(crate) fn concat_residual(&mut self, parts: &[SeqPart], span: Span) -> R<Option<V>> {
        let arrives = |ev: &Self, v: &V| match v {
            V::Res(_, s) => ev.res_member_set(s).is_some(),
            V::List(l) => {
                matches!(&l.tail, Some(V::Res(_, s)) if ev.res_member_set(s).is_some())
            }
            _ => false,
        };
        if !parts
            .iter()
            .any(|p| matches!(p, SeqPart::Many(v) if arrives(self, v)))
        {
            return Ok(None);
        }
        let mut members: Vec<V> = Vec::new();
        let mut run: Vec<V> = Vec::new();
        let mut terms: Vec<crate::value::TermId> = Vec::new();
        fn flush(
            ev: &mut Ev,
            run: &mut Vec<V>,
            terms: &mut Vec<crate::value::TermId>,
            span: Span,
        ) -> R<()> {
            if run.is_empty() {
                return Ok(());
            }
            let mut ts = Vec::new();
            for x in std::mem::take(run) {
                ts.push(ev.materialize(&x, span)?);
            }
            terms.push(ev.vector_term(ts));
            Ok(())
        }
        for p in parts {
            match p {
                SeqPart::One(x) => {
                    members.push(super::forc::set_of_member(x));
                    run.push(x.clone());
                }
                SeqPart::Many(V::List(l)) => {
                    for x in l.items.iter() {
                        members.push(super::forc::set_of_member(x));
                        run.push(x.clone());
                    }
                    match &l.tail {
                        None => {}
                        Some(V::Res(t, s)) => {
                            let Some(m) = self.res_member_set(s) else {
                                return Ok(None);
                            };
                            flush(self, &mut run, &mut terms, span)?;
                            members.push(m);
                            terms.push(*t);
                        }
                        Some(_) => return Ok(None),
                    }
                }
                SeqPart::Many(V::Res(t, s)) => {
                    let Some(m) = self.res_member_set(s) else {
                        return Ok(None);
                    };
                    flush(self, &mut run, &mut terms, span)?;
                    members.push(m);
                    terms.push(*t);
                }
                _ => return Ok(None),
            }
        }
        flush(self, &mut run, &mut terms, span)?;
        let member = V::union(members);
        let ed = self.to_desc(&member);
        let d = Rc::new(crate::value::Desc::VecT(vec![], Some(ed)));
        let mut acc: Option<crate::value::TermId> = None;
        for t in terms {
            acc = Some(match acc {
                None => t,
                Some(a) => self
                    .cx
                    .term(crate::cx::Term::Prim(crate::cx::Op::Concat, vec![a, t]), d.clone()),
            });
        }
        let t = acc.expect("a part arrives");
        Ok(Some(self.res_list(t, member)?))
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

    /// `a: b` of two sets of lists where the automaton is needed: a form written with `;` or
    /// `..` before the end, two names that mention themselves, or a set narrowed by `len`
    /// (`List: { len: 3 }`, `Ints: { len: <= 2 }`). `None` when the question is not one of
    /// these. The answer is `never` when no list is in both, the lists written out when they
    /// are a few (`[_, _, _]`), and otherwise both sets, kept as `a: b`.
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

    /// Whether the arms of a `match` (`b`, their sets together) hold every list of a set a
    /// walk over every list makes (`a`: `[_; _]`, the library's `List` read as one, narrowed by
    /// `len`), asked of the automata: `[]` and `[_, .._]` together hold every list. `None`
    /// when they are not such sets.
    pub fn arms_hold_walked_lists(&mut self, a: &V, b: &V, span: Span) -> R<Option<bool>> {
        if is_list_value(a) || is_list_value(b) {
            return Ok(None);
        }
        let (Some(ca), Some(cb)) = (self.list_set_class(a)?, self.list_set_class(b)?) else {
            return Ok(None);
        };
        if !ca.walked || cb.len_only {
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
                // a struct that says only what `len` is narrows lists (`List: { len: 3 }`;
                // asked of its pieces: no set of its fields is made)
                if sv.only_field("len") {
                    c.len_only = true;
                    return Ok(true);
                }
                // any other struct is a set of lists when `List` made it, whatever
                // its fields are called: its fields are not gathered otherwise
                if !self.struct_is_list(sv)? {
                    return Ok(false);
                }
                c.struct_lists = true;
                Ok(true)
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

    /// `v: s`, where `v` is a list whose members are known and `s` a set of lists that says
    /// what each position is: the lists a `for` walks (`[p; _]`), parts written with `;` or
    /// `..` (`[p, q; _]`), or such a set with others (`[p; <= 3]` is `[p; _]` with
    /// `{ len: <= 3 }`). "`:` works position by position, because it works field by field"
    /// (section 4): each member is narrowed by the set of its position, for each way the
    /// parts can take the members, and what is left is the lists so made. A list one of whose
    /// members is empty is kept, so that the program is refused at that member (section 3:
    /// "at that place"). `set_first` is whether `s` was the left of `:`. `None` when `s` is
    /// not such a set or the members are not all known.
    pub fn narrow_list(&mut self, v: &V, s: &V, set_first: bool, span: Span) -> R<Option<V>> {
        if !matches!(s, V::ListSet(_) | V::Seq(_) | V::Inter(_)) {
            return Ok(None);
        }
        // a list already in the set is what `:` leaves of it: asking (kept by the list's
        // address) is cheaper than narrowing each member
        if self.fits(v, s, span)? == Fit::Yes {
            return Ok(Some(v.clone()));
        }
        match s {
            V::ListSet(ls) => {
                let Some(items) = self.list_items(v, span)? else {
                    return Ok(None);
                };
                let ls = ls.clone();
                // the set walked holds the list as a whole
                let whole = self.fits(v, &ls.source, span)?;
                if whole == Fit::No {
                    return Ok(Some(V::Never));
                }
                let mut out = Vec::with_capacity(items.len());
                let mut same = true;
                for x in items {
                    // a member already in the member set is what `:` leaves of it: asking is
                    // cheaper than narrowing
                    if x.is_value() && self.fits(&x, &ls.member, span)? == Fit::Yes {
                        out.push(x);
                        continue;
                    }
                    same = false;
                    out.push(self.meet_in_order(x, ls.member.clone(), set_first, span)?);
                }
                // every member in it already: the list itself, so that what is known of it
                // (by its address) stays known
                let l = if same { v.clone() } else { list_of(out) };
                Ok(Some(match whole {
                    Fit::Test(c) => super::eval::guard(c, l),
                    _ => l,
                }))
            }
            V::Seq(sq) => {
                if self.list_ends(v)? == Some(false) {
                    return Ok(None);
                }
                let Some(items) = self.list_items(v, span)? else {
                    return Ok(None);
                };
                let sq = sq.clone();
                let mut alts = Vec::new();
                let mut done = Vec::new();
                if !self.parts_narrow(&items, &sq.parts, &mut done, &mut alts, set_first, span)? {
                    return Ok(None);
                }
                Ok(Some(self.pick_lists(alts)))
            }
            V::Inter(ps) if ps.iter().any(|p| matches!(p, V::ListSet(_) | V::Seq(_))) => {
                // the sets that say what each position is first, then what is said of the
                // list as a whole, asked of the narrowed list
                let (each, whole): (Vec<V>, Vec<V>) = ps
                    .iter()
                    .cloned()
                    .partition(|p| matches!(p, V::ListSet(_) | V::Seq(_)));
                let mut acc = v.clone();
                for p in each.into_iter().chain(whole) {
                    acc = self.meet_in_order(acc, p, set_first, span)?;
                    if acc.is_never() || self.has_empty_member(&acc) {
                        break;
                    }
                }
                Ok(Some(acc))
            }
            _ => Ok(None),
        }
    }

    /// `value: set`, written in the order the statements were (`set_first`), so that a
    /// message names them in that order.
    fn meet_in_order(&mut self, value: V, set: V, set_first: bool, span: Span) -> R<V> {
        if set_first {
            self.meet(set, value, span)
        } else {
            self.meet(value, set, span)
        }
    }

    /// Whether `v` is a list written out one of whose members is empty.
    pub(crate) fn has_empty_member(&mut self, v: &V) -> bool {
        let V::List(l) = v else {
            return false;
        };
        let l = l.clone();
        l.items.iter().any(|x| x.is_never() || self.known_empty(x))
    }

    /// The lists `alts` (each its members) as one set: those whose members all have values;
    /// when every one has an empty member, the first, refused at that member; `never` when
    /// there is none.
    fn pick_lists(&mut self, alts: Vec<Vec<V>>) -> V {
        let mut full = Vec::new();
        let mut first_empty = None;
        for a in alts {
            let l = list_of(a);
            if self.has_empty_member(&l) {
                first_empty.get_or_insert(l);
            } else {
                full.push(l);
            }
        }
        if full.is_empty() {
            return first_empty.unwrap_or(V::Never);
        }
        V::union(full)
    }

    /// The lists in `v` (a set of lists that is a few lists written out), each its members:
    /// none for `never`. `None` when `v` is not such a set.
    fn list_choices(&mut self, v: &V, span: Span) -> R<Option<Vec<Vec<V>>>> {
        let alts: Vec<V> = match v {
            V::Never => return Ok(Some(vec![])),
            V::Union(xs) => xs.iter().cloned().collect(),
            other => vec![other.clone()],
        };
        let mut out = Vec::new();
        for a in alts {
            if !is_list_value(&a) && !matches!(a, V::List(_)) {
                return Ok(None);
            }
            match self.list_items(&a, span)? {
                Some(xs) => out.push(xs),
                None => return Ok(None),
            }
        }
        Ok(Some(out))
    }

    /// The members `items` narrowed, in turn, by what `parts` say, for each way the parts can
    /// take them; each way found is pushed on `alts`, after the members `done` already
    /// narrowed. `false` when a part is a set whose lists cannot be written out.
    fn parts_narrow(
        &mut self,
        items: &[V],
        parts: &[SeqPart],
        done: &mut Vec<V>,
        alts: &mut Vec<Vec<V>>,
        set_first: bool,
        span: Span,
    ) -> R<bool> {
        if alts.len() > MAX_WAYS {
            return super::eval::unsupported(
                span,
                "a list that a set of lists can take in more than 1024 ways",
            );
        }
        let Some((p, more)) = parts.split_first() else {
            if items.is_empty() {
                alts.push(done.clone());
            }
            return Ok(true);
        };
        match p {
            SeqPart::One(l) => {
                let Some((x, rest)) = items.split_first() else {
                    return Ok(true);
                };
                let m = self.meet_in_order(x.clone(), l.clone(), set_first, span)?;
                done.push(m);
                let r = self.parts_narrow(rest, more, done, alts, set_first, span);
                done.pop();
                r
            }
            SeqPart::Many(s) => {
                for cut in 0..=items.len() {
                    let m = self.meet_in_order(list_of(items[..cut].to_vec()), s.clone(), set_first, span)?;
                    let Some(ways) = self.list_choices(&m, span)? else {
                        return Ok(false);
                    };
                    for w in ways {
                        let n = done.len();
                        done.extend(w);
                        let r = self.parts_narrow(&items[cut..], more, done, alts, set_first, span)?;
                        done.truncate(n);
                        if !r {
                            return Ok(false);
                        }
                    }
                }
                Ok(true)
            }
            SeqPart::Rep { group, count } => {
                for cut in 0..=items.len() {
                    let Some(ways) = self.copies_narrow(&items[..cut], group, count, 0, set_first, span)?
                    else {
                        return Ok(false);
                    };
                    for w in ways {
                        let n = done.len();
                        done.extend(w);
                        let r = self.parts_narrow(&items[cut..], more, done, alts, set_first, span)?;
                        done.truncate(n);
                        if !r {
                            return Ok(false);
                        }
                    }
                }
                Ok(true)
            }
        }
    }

    /// The ways `items` are some number of copies of `group`, each copy narrowed by it,
    /// `done` copies already read, that number in `count`. `None` when a copy's lists cannot
    /// be written out, or the count is known only when the program runs.
    fn copies_narrow(
        &mut self,
        items: &[V],
        group: &V,
        count: &V,
        done: usize,
        set_first: bool,
        span: Span,
    ) -> R<Option<Vec<Vec<V>>>> {
        let mut out = Vec::new();
        if items.is_empty() {
            match self.fits(&V::Val(Value::int(done as i64)), count, span)? {
                Fit::Yes | Fit::Partly => out.push(vec![]),
                Fit::No => {}
                Fit::Test(_) => return Ok(None),
            }
            return Ok(Some(out));
        }
        for cut in 1..=items.len() {
            let m = self.meet_in_order(list_of(items[..cut].to_vec()), group.clone(), set_first, span)?;
            let Some(ways) = self.list_choices(&m, span)? else {
                return Ok(None);
            };
            if ways.is_empty() {
                continue;
            }
            let Some(rests) = self.copies_narrow(&items[cut..], group, count, done + 1, set_first, span)?
            else {
                return Ok(None);
            };
            for w in &ways {
                for r in &rests {
                    let mut x = w.clone();
                    x.extend(r.iter().cloned());
                    out.push(x);
                }
            }
            if out.len() > MAX_WAYS {
                return super::eval::unsupported(
                    span,
                    "a list that a set of lists can take in more than 1024 ways",
                );
            }
        }
        Ok(Some(out))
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
    /// The library's `List`, or such a struct.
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
/// `makers` are the literals of the library's `List` (`Ev::list_makers`).
pub fn is_set_of_lists(v: &V, makers: &[usize]) -> bool {
    let made = |x: &V| matches!(x, V::Struct(sv) if super::forc::made_by(sv, makers));
    match v {
        V::ListSet(_) | V::Seq(_) | V::Rec(_) | V::Any => true,
        // more than one list: some alternative a list
        V::Union(xs) => xs.iter().any(|x| is_set_of_lists(x, makers) || matches!(x, V::List(_)) || made(x)),
        V::Inter(xs) => xs.iter().any(|x| is_set_of_lists(x, makers)),
        // a struct that says only what `len` is (`{ len: <= 3 }`), what narrows lists; any
        // other struct is read as the one value it is (a list when `List` made it,
        // whatever its fields are called)
        V::Struct(sv) => sv.only_field("len"),
        V::List(l) => {
            !l.items.iter().all(|x| x.is_value()) || l.tail.as_ref().is_some_and(|t| is_set_of_lists(t, makers))
        }
        _ => false,
    }
}

/// How a list made of parts is kept when it arrives from Rust (section 12): members before
/// one repeating part, the group that repeats (`count` copies of it), and members after.
/// `[Int32, Str; _]` is a `Vec` of `(i32, String)`; `[Header, ..[Int32, Str; _], Checksum]`
/// a tuple of the header, that `Vec`, and the checksum.
#[derive(Clone)]
pub struct Layout {
    pub pre: Vec<V>,
    pub group: Vec<V>,
    pub count: V,
    pub suf: Vec<V>,
}

impl Layout {
    /// Whether the list is only the repeat (kept as the `Vec` of groups itself).
    pub fn bare(&self) -> bool {
        self.pre.is_empty() && self.suf.is_empty()
    }
    /// The members of one copy of the group, as a list set (`[A, B]`), or the one member.
    pub fn member(&self) -> V {
        if self.group.len() == 1 {
            self.group[0].clone()
        } else {
            list_of(self.group.clone())
        }
    }
}

/// The layout of a set made of parts, when it has one repeating part of a group of fixed
/// length.
pub fn seq_layout(sq: &SeqV) -> Option<Layout> {
    let mut pre = Vec::new();
    let mut suf = Vec::new();
    let mut rep: Option<(Vec<V>, V)> = None;
    for p in &sq.parts {
        match p {
            SeqPart::One(x) => {
                if rep.is_some() {
                    suf.push(x.clone());
                } else {
                    pre.push(x.clone());
                }
            }
            SeqPart::Rep { group, count } if rep.is_none() => {
                let V::List(l) = group else { return None };
                if l.tail.is_some() || l.items.is_empty() {
                    return None;
                }
                rep = Some((l.items.clone(), count.clone()));
            }
            SeqPart::Many(V::ListSet(ls)) if rep.is_none() => {
                rep = Some((vec![ls.member.clone()], V::Any));
            }
            SeqPart::Many(V::Inter(ps)) if rep.is_none() => {
                // `[T; <= n]`: one member, and a count from what `len` says
                let mut member = None;
                let mut count = V::Any;
                for p in ps.iter() {
                    match p {
                        V::ListSet(ls) => member = Some(ls.member.clone()),
                        V::Struct(sv) if sv.only_field("len") => {
                            let Some(Piece::Given { val, .. }) = sv.pieces.first() else {
                                return None;
                            };
                            count = val.clone();
                        }
                        _ => return None,
                    }
                }
                rep = Some((vec![member?], count));
            }
            _ => return None,
        }
    }
    let (group, count) = rep?;
    Some(Layout {
        pre,
        group,
        count,
        suf,
    })
}

/// The layout of a set of lists, when it is a set made of parts that has one.
pub fn layout_of(s: &V) -> Option<Layout> {
    match s {
        V::Seq(sq) => seq_layout(sq),
        V::Res(_, x) => layout_of(x),
        _ => None,
    }
}

impl Ev {
    /// The type of a list made of parts as it is kept (`Layout`).
    pub fn layout_desc(&mut self, l: &Layout) -> std::rc::Rc<crate::value::Desc> {
        use crate::value::Desc;
        let m = l.member();
        let gd = self.to_desc(&m);
        let vecd = Rc::new(Desc::VecT(vec![], Some(gd)));
        if l.bare() {
            return vecd;
        }
        let mut ds = Vec::new();
        for x in &l.pre {
            ds.push(self.to_desc(x));
        }
        ds.push(vecd);
        for x in &l.suf {
            ds.push(self.to_desc(x));
        }
        Rc::new(Desc::VecT(ds, None))
    }

    /// The repeating part of a list made of parts that arrives from Rust: a list of the
    /// groups, not known when compiling.
    fn layout_groups(&mut self, t: crate::value::TermId, l: &Layout) -> R<V> {
        let member = l.member();
        let gd = self.to_desc(&member);
        let vecd = Rc::new(crate::value::Desc::VecT(vec![], Some(gd)));
        let rt = if l.bare() {
            t
        } else {
            self.cx.term(
                crate::cx::Term::Field(t, Value::int(l.pre.len() as i64)),
                vecd,
            )
        };
        self.res_list(rt, member)
    }

    /// A field of a list made of parts that arrives from Rust: its `len` (the members around
    /// the repeat and the members of every group), and a member at a known position.
    pub fn layout_field(&mut self, t: crate::value::TermId, l: &Layout, name: &str, span: Span) -> R<V> {
        match name {
            "len" => {
                let groups = self.layout_groups(t, l)?;
                let n = self.get_field(groups, "len", span)?;
                // a `Vec` holds fewer than 2^63 bytes, and each group at least one per member;
                // and the count says how many groups there may be
                // (known of every value Rust can give, so it is said, not tested)
                let mut most = (i64::MAX / l.group.len() as i64).max(0);
                if let Some(c) = self.counts_of(&l.count, 0)? {
                    if c.finite() {
                        most = most.min(c.below.iter().rposition(|x| *x).unwrap_or(0) as i64);
                    }
                }
                let n = match n {
                    V::Res(nt, _) => {
                        let d = range(Some(rat(0)), Some(rat(most)), true);
                        let nt = self.cx.term(crate::cx::Term::Cast(nt), d.clone());
                        V::Res(nt, Rc::new(V::Ty(d)))
                    }
                    other => other,
                };
                let k = V::Val(Value::int(l.group.len() as i64));
                let all = if l.group.len() == 1 {
                    n
                } else {
                    self.arith(ast::BinOp::Mul, n, k, span)?
                };
                let around = V::Val(Value::int((l.pre.len() + l.suf.len()) as i64));
                if l.bare() {
                    return Ok(all);
                }
                self.arith(ast::BinOp::Add, all, around, span)
            }
            "first" => self.layout_index(t, l, 0, span),
            _ => super::eval::unsupported(
                span,
                &format!("reading `{name}` of a list made of parts (`[A, B; _]`, `[a, ..xs, b]`) that arrives while the program runs"),
            ),
        }
    }

    /// The member at a known position `i` of a list made of parts that arrives from Rust.
    pub fn layout_index(&mut self, t: crate::value::TermId, l: &Layout, i: usize, span: Span) -> R<V> {
        if i < l.pre.len() {
            let d = self.to_desc(&l.pre[i]);
            let ti = self.cx.term(crate::cx::Term::Field(t, Value::int(i as i64)), d);
            return self.view(ti, l.pre[i].clone());
        }
        if !l.bare() {
            return super::eval::unsupported(
                span,
                "a position after the members before a repeat, in a list that arrives while the program runs (take it apart with `[a, ..xs, b]`)",
            );
        }
        let k = l.group.len();
        let groups = self.layout_groups(t, l)?;
        let g = self.index(groups, V::Val(Value::int((i / k) as i64)), span)?;
        if k == 1 {
            return Ok(g);
        }
        self.index(g, V::Val(Value::int((i % k) as i64)), span)
    }

    /// `[a, ..m, b]` taking apart a list made of parts that arrives from Rust: the pattern's
    /// members before and after its `..` are the members around the repeat, and the part
    /// after `..` the repeat. `None` when the pattern does not have that shape.
    pub fn layout_parts(
        &mut self,
        t: crate::value::TermId,
        l: &Layout,
        parts: &[ast::Part<ast::Pattern>],
    ) -> R<Option<Vec<V>>> {
        let spreads: Vec<usize> = (0..parts.len()).filter(|i| parts[*i].is_spread()).collect();
        let [at] = spreads[..] else { return Ok(None) };
        if at != l.pre.len() || parts.len() - at - 1 != l.suf.len() || l.bare() {
            return Ok(None);
        }
        let mut out = Vec::new();
        for i in 0..parts.len() {
            let d = if i == at {
                let gd = {
                    let m = l.member();
                    self.to_desc(&m)
                };
                Rc::new(crate::value::Desc::VecT(vec![], Some(gd)))
            } else {
                let x = if i < at { &l.pre[i] } else { &l.suf[i - at - 1] };
                let x = x.clone();
                self.to_desc(&x)
            };
            let ti = self.cx.term(crate::cx::Term::Field(t, Value::int(i as i64)), d);
            if i == at {
                let set = V::Seq(Rc::new(SeqV {
                    parts: vec![SeqPart::Rep {
                        group: list_of(l.group.clone()),
                        count: l.count.clone(),
                    }],
                }));
                out.push(V::Res(ti, Rc::new(set)));
            } else {
                let x = if i < at { l.pre[i].clone() } else { l.suf[i - at - 1].clone() };
                out.push(self.view(ti, x)?);
            }
        }
        Ok(Some(out))
    }
}

/// The most member sets a run-time test of a set of lists asks of each member.
const MAX_RUN_LABELS: usize = 8;
/// The most states of the automaton run as the program runs.
const MAX_RUN_STATES: usize = 512;

impl Ev {
    /// Whether a list that arrives while the program runs (`t`, its members in `member`) is
    /// in the set of lists `s`: the same automaton the compiler reasons with, made
    /// deterministic, run over the members in one pass (`EachKind::Dfa`). Each member is
    /// asked once which of the automaton's member sets it is in. `None` when the automaton
    /// cannot be built or is too large to run.
    pub fn res_fits_by_automaton(
        &mut self,
        t: crate::value::TermId,
        member: &V,
        s: &V,
        span: Span,
    ) -> R<Option<Fit>> {
        use crate::cx::{Dfa, EachKind, Template, Term};
        let Some(n) = self.automaton(s, Mode::Sets, span)? else {
            return Ok(None);
        };
        let ed = self.to_desc(member);
        let b = self.cx.d_bool.clone();
        let tpl = self.cx.templates.len();
        self.cx.templates.push(Template {
            name: "member_class".into(),
            params: vec![ed.clone()],
            body: None,
            result: b.clone(),
            captured: vec![],
        });
        let param = self.cx.term(Term::Param(tpl, 0), ed.clone());
        let mv = V::Res(param, Rc::new(member.clone()));
        // each edge's label, asked of a member: always, never, or a test (one bit of the class)
        let mut labels: Vec<(usize, usize, Fit)> = Vec::new();
        let mut tests: Vec<crate::value::TermId> = Vec::new();
        for (si, st) in n.states.iter().enumerate() {
            for (ei, (l, _)) in st.steps.iter().enumerate() {
                let f = self.fits(&mv, l, span)?;
                let f = match f {
                    Fit::Test(c) => {
                        let k = match tests.iter().position(|x| *x == c) {
                            Some(k) => k,
                            None => {
                                tests.push(c);
                                tests.len() - 1
                            }
                        };
                        if tests.len() > MAX_RUN_LABELS {
                            return Ok(None);
                        }
                        Fit::Test(k as crate::value::TermId)
                    }
                    Fit::Partly => return Ok(None),
                    other => other,
                };
                labels.push((si, ei, f));
            }
        }
        let label = |si: usize, ei: usize| -> Fit {
            labels.iter().find(|(a, b, _)| *a == si && *b == ei).unwrap().2
        };
        // the class of a member: one bit for each test that holds
        let classes = 1u32 << tests.len();
        let cd = crate::value::range(
            Some(crate::value::rat(0)),
            Some(crate::value::rat(classes as i64 - 1)),
            true,
        );
        let mut body = self.cx.const_term(Value::int(0));
        for (k, c) in tests.iter().enumerate() {
            let one = self.cx.const_term(Value::int(1 << k));
            let zero = self.cx.const_term(Value::int(0));
            let bit = self.cx.term(Term::Select(*c, one, zero), cd.clone());
            body = self.cx.term(Term::Prim(crate::cx::Op::Add, vec![body, bit]), cd.clone());
        }
        self.cx.templates[tpl].body = Some(body);
        self.cx.templates[tpl].result = cd;
        // the deterministic automaton: each state a set of the automaton's states
        let close = |set: Vec<usize>| -> Vec<usize> { n.closure(&set, true) };
        let mut sets: Vec<Vec<usize>> = vec![close(vec![n.start])];
        let mut table: Vec<u32> = Vec::new();
        let mut i = 0;
        while i < sets.len() {
            self.spend_step(span)?;
            for class in 0..classes {
                let mut next = Vec::new();
                for &q in &sets[i] {
                    for (ei, (_, to)) in n.states[q].steps.iter().enumerate() {
                        let on = match label(q, ei) {
                            Fit::Yes => true,
                            Fit::Test(k) => class & (1 << k) != 0,
                            _ => false,
                        };
                        if on {
                            next.push(*to);
                        }
                    }
                }
                next.sort_unstable();
                next.dedup();
                let next = close(next);
                let j = match sets.iter().position(|x| *x == next) {
                    Some(j) => j,
                    None => {
                        sets.push(next);
                        if sets.len() > MAX_RUN_STATES {
                            return Ok(None);
                        }
                        sets.len() - 1
                    }
                };
                table.push(j as u32);
            }
            i += 1;
        }
        let accept = sets
            .iter()
            .map(|set| set.iter().any(|q| n.states[*q].accept))
            .collect();
        let text = self.set_text(s, 0);
        let dfa = Dfa {
            start: 0,
            classes,
            table,
            accept,
            text,
        };
        // the same test made before (the same automaton, its classes worked out the same way):
        // the same step, so that a test asked again is the test already asked, and what is
        // known of it holds (a member of a list kept by it, walked again)
        let before = match self.same_template(tpl) {
            Some(j) => self.cx.dfas.iter().position(|d| *d == dfa).map(|di| (di, j)),
            None => None,
        };
        let (di, tpl) = match before {
            Some((di, j)) => {
                if self.cx.templates.len() == tpl + 1 {
                    self.cx.templates.pop();
                }
                (di, j)
            }
            None => {
                self.cx.dfas.push(dfa);
                (self.cx.dfas.len() - 1, tpl)
            }
        };
        let r = self.cx.term(Term::Each(EachKind::Dfa(di), tpl, vec![t]), b);
        Ok(Some(match self.cx.term_const_bool(r) {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None => Fit::Test(r),
        }))
    }
}

/// One part of a list made of several parts of any length, as kept when it arrives from Rust:
/// one member, or a repeat of a group of fixed length (a `Vec` of the groups).
#[derive(Clone)]
pub enum LPart {
    One(V),
    Rep { group: Vec<V>, count: V },
}

impl LPart {
    pub fn member(group: &[V]) -> V {
        if group.len() == 1 {
            group[0].clone()
        } else {
            list_of(group.to_vec())
        }
    }
}

/// The parts of a set made of parts with more than one repeat (`[..[A; _], ..[B; _]]`), each
/// a member or a repeat of a group of fixed length: kept as a tuple of the parts.
pub fn parts_of(s: &V) -> Option<Vec<LPart>> {
    let sq = match s {
        V::Seq(sq) => sq,
        V::Res(_, x) => return parts_of(x),
        _ => return None,
    };
    let mut out = Vec::new();
    for p in &sq.parts {
        out.push(match p {
            SeqPart::One(x) => LPart::One(x.clone()),
            SeqPart::Rep { group: V::List(l), count } if l.tail.is_none() && !l.items.is_empty() => {
                LPart::Rep {
                    group: l.items.clone(),
                    count: count.clone(),
                }
            }
            SeqPart::Many(V::ListSet(ls)) => LPart::Rep {
                group: vec![ls.member.clone()],
                count: V::Any,
            },
            _ => return None,
        });
    }
    if out.iter().filter(|p| matches!(p, LPart::Rep { .. })).count() < 2 {
        return None;
    }
    Some(out)
}

impl Ev {
    /// The type a list of several parts is kept as: a tuple of its members and the `Vec`s of
    /// its repeats.
    pub fn parts_desc(&mut self, ps: &[LPart]) -> std::rc::Rc<crate::value::Desc> {
        use crate::value::Desc;
        let mut ds = Vec::new();
        for p in ps {
            ds.push(match p {
                LPart::One(x) => self.to_desc(x),
                LPart::Rep { group, .. } => {
                    let m = LPart::member(group);
                    let md = self.to_desc(&m);
                    Rc::new(Desc::VecT(vec![], Some(md)))
                }
            });
        }
        Rc::new(Desc::VecT(ds, None))
    }

    /// The value of part `i` of a list of several parts that arrives from Rust.
    pub fn parts_value(&mut self, t: crate::value::TermId, ps: &[LPart], i: usize) -> R<V> {
        let d = match self.parts_desc(ps).as_ref() {
            crate::value::Desc::VecT(ds, None) => ds[i].clone(),
            _ => unreachable!(),
        };
        let ti = self.cx.term(crate::cx::Term::Field(t, Value::int(i as i64)), d);
        match &ps[i] {
            LPart::One(x) => self.view(ti, x.clone()),
            LPart::Rep { group, count } => Ok(V::Res(
                ti,
                Rc::new(V::Seq(Rc::new(SeqV {
                    parts: vec![SeqPart::Rep {
                        group: list_of(group.clone()),
                        count: count.clone(),
                    }],
                }))),
            )),
        }
    }

    /// The `len` of a list of several parts from Rust: its members, and every repeat's.
    pub fn parts_len(&mut self, t: crate::value::TermId, ps: &[LPart], span: Span) -> R<V> {
        let mut acc: Option<V> = None;
        for i in 0..ps.len() {
            let part = match &ps[i] {
                LPart::One(_) => V::Val(Value::int(1)),
                LPart::Rep { .. } => {
                    let v = self.parts_value(t, ps, i)?;
                    self.get_field(v, "len", span)?
                }
            };
            acc = Some(match acc {
                None => part,
                Some(a) => self.arith(ast::BinOp::Add, a, part, span)?,
            });
        }
        Ok(acc.unwrap_or(V::Val(Value::int(0))))
    }
}

