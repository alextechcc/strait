//! Lists and structs kept as the program runs, stepped in place (the README's rules R7–R10;
//! target `events/board.rs`).
//!
//! - **A kept struct is kept as its fields** (R7). A value a `match` on an input's newest
//!   member gives (a rule over lists read at an input, `arranged[steps]: match steps { [] => {
//!   order: [0, 1, 2], made: 3 }, [m, ..rest] => (step: { before: arranged[rest], move: m
//!   }).after }`) that is a struct (of more than numbers: `events.rs`, `StateTy`) is
//!   one kept value per field (`board_made`, `board_items`). The arm that steps it works the
//!   step out once, then writes each field where it changes: a `match` the step chooses by is
//!   one `match` around the fields' steps, and a field the step gives as it was is not
//!   written.
//! - **A kept list is a `Vec`, stepped in place** (R8): `[..before.order, x]` is a `push`; a walk
//!   that keeps each member or none (`[k for k in before.order, keep in match k == which {
//!   true => [], false => [k] }]`) is a `retain`; and a struct that names itself to walk the
//!   list (`moved: { order, which, list: match order { [first, second, ..later] => match
//!   second == which { true => [second, first, ..later], false => [first, ..(moved: { order:
//!   [second, ..later], which }).list] }, short => short } }`) is the first place its test holds
//!   (`position`) and the members of that place put in their new order (`swap`).
//! - **A list made of known members and then one member list per event of an input**
//!   (`said: [..first_words, ..[w.value.trim for w: Add in steps.reversed for keep in …]]`) is
//!   kept only as its readers read it: read at a key that a kept whole number gives (`said[k]`
//!   with `k` the state's `made`), it is the member the event adds, where that number is
//!   proved to be the list's length before each event (R10, `proved_len`).
//! - **What is known inside an arm** (`Fact`): code written inside an arm of a `match` knows
//!   that arm was taken; a `match` on the same value met there (`said`'s own `match
//!   w.value.trim`) takes the same arm, and a kind's pattern binds the same value.

use super::*;

/// What code written inside an arm of a `match` knows: the value matched (`scrut`, as Rust
/// writes it), the patterns of the arms before (not taken) and the pattern of the arm taken,
/// each with its bindings left out, and the name the taken arm binds what it holds.
pub(super) struct Fact {
    scrut: String,
    excluded: Vec<String>,
    matched: String,
    bound: Option<Ident>,
}

/// A list made of known members, then one member list per event of `input`, oldest first:
/// `f` the `for` that makes each event's members (`None`: the events themselves).
pub(super) struct Grown<'a> {
    prefix: Vec<V<'a>>,
    input: usize,
    f: Option<&'a ast::For>,
    env: Env<'a>,
}

/// A kept list stepped in place.
pub(super) enum ListOp<'a> {
    /// `[..xs, x]`: `x` put last.
    Push(usize, V<'a>),
    /// `[k for k in xs for keep in …]`, where the second part gives each member or nothing: the
    /// members kept, in order.
    Retain { list: usize, var: String, clause: &'a ast::Clause, body: &'a ast::Expr, env: Env<'a> },
    /// A struct that names itself to walk the list: the first place whose members `window`
    /// fit `found` on `test` is put in the order `perm`; every other place is as it was.
    Walk { list: usize, window: Vec<String>, test: &'a ast::Expr, found: &'a ast::Pattern, perm: Vec<usize>, env: Env<'a> },
}

impl ListOp<'_> {
    pub(super) fn list(&self) -> usize {
        match self {
            ListOp::Push(l, _) | ListOp::Retain { list: l, .. } | ListOp::Walk { list: l, .. } => *l,
        }
    }
}

/// A pattern written by the generator with the names it binds written `_` (`Event::Load(l)`
/// is `Event::Load(_)`): a name is a word in lower case that is no path's step, no variant
/// holding something, and no `true` or `false`.
fn unbound(p: &TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = p.clone().into_iter().collect();
    let mut out = Vec::new();
    for (n, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(i) => {
                let s = i.to_string();
                let lower = s.starts_with(|c: char| c.is_lowercase() || c == '_');
                let next_path = matches!(v.get(n + 1), Some(TokenTree::Punct(q)) if q.as_char() == ':') || matches!(v.get(n + 1), Some(TokenTree::Group(_)));
                let after_path = n > 0 && matches!(&v[n - 1], TokenTree::Punct(q) if q.as_char() == ':');
                if lower && !next_path && !after_path && s != "true" && s != "false" && s != "_" {
                    out.push(TokenTree::Ident(Ident::new("_", sp())));
                } else {
                    out.push(t.clone());
                }
            }
            TokenTree::Group(g) => {
                let mut x = Group::new(g.delimiter(), unbound(&g.stream()));
                x.set_span(g.span());
                out.push(TokenTree::Group(x));
            }
            o => out.push(o.clone()),
        }
    }
    out.into_iter().collect()
}

/// The name a pattern written by the generator binds (`Event::Load(l)`: `l`), if any.
fn bound_ident(p: &TokenStream) -> Option<Ident> {
    fn walk(a: TokenStream, b: TokenStream) -> Option<Ident> {
        for (x, y) in a.into_iter().zip(b) {
            match (x, y) {
                (TokenTree::Ident(i), TokenTree::Ident(j)) if j == "_" && i != "_" => return Some(i),
                (TokenTree::Group(g), TokenTree::Group(h)) => {
                    if let Some(i) = walk(g.stream(), h.stream()) {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }
    walk(p.clone(), unbound(p))
}

/// A pattern no value fits together with another one of its kind: a literal, or a variant
/// with nothing but `_` inside.
fn simple_pattern(p: &str) -> bool {
    p != "_" && (p.starts_with('"') || p == "true" || p == "false" || p.chars().all(|c| c.is_ascii_digit() || c == '-') || !p.contains('(') || p.ends_with("(_)"))
}

/// `ts` with every run of the tokens `from` written as `to`.
pub(super) fn replace_run(ts: TokenStream, from: &[TokenTree], to: &TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let same = |a: &TokenTree, b: &TokenTree| a.to_string() == b.to_string();
    let mut out: Vec<TokenTree> = Vec::new();
    let mut n = 0;
    while n < v.len() {
        if !from.is_empty() && n + from.len() <= v.len() && v[n..n + from.len()].iter().zip(from).all(|(a, b)| same(a, b)) {
            // (not a field of something longer: `x.a.trim()` is no run of `a.trim()`)
            let after_dot = n > 0 && matches!(&v[n - 1], TokenTree::Punct(p) if p.as_char() == '.');
            if !after_dot {
                out.extend(to.clone());
                n += from.len();
                continue;
            }
        }
        match &v[n] {
            TokenTree::Group(g) => {
                let mut x = Group::new(g.delimiter(), replace_run(g.stream(), from, to));
                x.set_span(g.span());
                out.push(TokenTree::Group(x));
            }
            t => out.push(t.clone()),
        }
        n += 1;
    }
    out.into_iter().collect()
}

/// Whether the run of tokens `from` is written in `ts`.
fn has_run(ts: &TokenStream, from: &[TokenTree]) -> bool {
    let marker = quote!(__graph_run);
    replace_run(ts.clone(), from, &marker).to_string() != ts.to_string()
}

impl<'a> L<'a> {
    // ------------------------------------------------------------ what is known in an arm

    /// Whether the arm of pattern `p` on `scrut` is taken where code is being written: `Some(true)`
    /// where the arm taken around it had that pattern, `Some(false)` where it had another that no
    /// value fits together with it (or the pattern is of an arm not taken), `None` when not known.
    pub(super) fn fact_says(&self, scrut: &TokenStream, p: &TokenStream) -> Option<(bool, Option<Ident>)> {
        let s = scrut.to_string();
        let ps = unbound(p).to_string();
        let facts = self.facts.borrow();
        let f = facts.iter().rev().find(|f| f.scrut == s)?;
        if f.matched == ps {
            return Some((true, f.bound.clone()));
        }
        if f.excluded.contains(&ps) || (simple_pattern(&f.matched) && simple_pattern(&ps)) {
            return Some((false, None));
        }
        None
    }

    /// Code for each arm of `c` (`arm`), each written knowing its arm was taken, as one `match`.
    pub(super) fn in_arms(&self, c: &Cases<'a>, mut arm: impl FnMut(&V<'a>, &mut Vec<TokenStream>) -> R<()>) -> R<TokenStream> {
        let mut arms = Vec::new();
        let mut excluded = Vec::new();
        let mut written = Vec::new();
        for (p, x) in &c.arms {
            let ps = unbound(p).to_string();
            self.facts.borrow_mut().push(Fact { scrut: c.scrut.to_string(), excluded: excluded.clone(), matched: ps.clone(), bound: bound_ident(p) });
            let mut sub = Vec::new();
            // (what one arm writes, the others do not)
            let assigned = self.assigned.borrow().clone();
            let r = arm(x, &mut sub);
            let mut now = std::mem::replace(&mut *self.assigned.borrow_mut(), assigned);
            self.facts.borrow_mut().pop();
            r?;
            written.append(&mut now);
            arms.push((p.clone(), sub));
            excluded.push(ps);
        }
        // (after the `match`, what some arm wrote may have changed)
        for k in written {
            if !self.assigned.borrow().contains(&k) {
                self.assigned.borrow_mut().push(k);
            }
        }
        Ok(self.cases_code(c, arms))
    }

    /// A `match` written as statements: the value matched named first where an arm reads it
    /// again and it is worked out (`let typed = adding.value.trim();`), then `match_code`.
    fn cases_code(&self, c: &Cases<'a>, arms: Vec<(TokenStream, Vec<TokenStream>)>) -> TokenStream {
        let run: Vec<TokenTree> = c.scrut.clone().into_iter().collect();
        let worked = run.iter().any(|t| matches!(t, TokenTree::Group(_)));
        let reread = arms.iter().any(|(_, b)| b.iter().any(|x| has_run(x, &run)));
        match (&c.bind, worked && reread) {
            (Some(name), true) => {
                let id = ident(name);
                let named = quote!(#id);
                let arms = arms.into_iter().map(|(p, b)| (p, b.into_iter().map(|x| replace_run(x, &run, &named)).collect())).collect();
                let scrut = &c.scrut;
                let m = match_code(&named, arms);
                quote!(let #id = #scrut; #m)
            }
            _ => match_code(&c.scrut, arms),
        }
    }

    // ------------------------------------------------------------ kept structs (R7)

    /// Whether a value a kept `match` gives is a struct the program writes (kept as its fields).
    pub(super) fn plain_struct(&self, v: &V<'a>) -> bool {
        match v {
            V::Obj(o) => !o.own_id && o.pieces.iter().all(|p| !p.lib) && !self.is_handler(o) && !self.holds_rows(o),
            _ => false,
        }
    }

    /// The kept value `k` (a `match` on input `i`'s newest member, `e`) whose value is the struct
    /// `init` at the start: kept as one value per field, each typed by its start and by what the
    /// arms give it.
    pub(super) fn keep_struct(&self, k: usize, i: usize, e: &'a ast::Expr, env: &Env<'a>, init: V<'a>) -> R<()> {
        let V::Obj(o) = &init else { unreachable!() };
        let (name, at) = {
            let kb = self.kept.borrow();
            (kb[k].name.clone(), kb[k].at.clone())
        };
        let mut parts = Vec::new();
        let mut inits = Vec::new();
        for f in o.names() {
            let v0 = self.at(Moment::Init, || self.field(o, f))?;
            if !v0.known() {
                return not_built(format!("a kept struct whose `{f}` starts as a value worked out at run time"));
            }
            // a whole number written at the start is an `Int32` where it fits, as a kept value's is
            let fits = |v: &V<'a>| matches!(v, V::Int(n, _) if i32::try_from(*n).is_ok());
            let ty = match &v0 {
                V::Int(..) if fits(&v0) => Ty::I32,
                V::List(l) if !l.is_empty() && l.iter().all(fits) => Ty::Vec(Box::new(Ty::I32)),
                other => self.ty_of(other)?,
            };
            let c = self.kept.borrow().len();
            let mut at_f = at.clone();
            at_f.push(f.to_string());
            self.kept.borrow_mut().push(Kept { name: format!("{name}_{f}"), at: at_f, input: i, form: Form::Part, ty, init: v0.clone(), derived: false, len_const: None, step: None, folded: None, flip: false, drops: false, once: false, parts: None, part_of: Some(k), fused: None });
            parts.push((f.to_string(), c));
            inits.push((f.to_string(), v0));
        }
        {
            let mut kb = self.kept.borrow_mut();
            kb[k].parts = Some(parts.clone());
            kb[k].init = V::Rec(Rc::new(inits));
        }
        // the types the arms give each field, until they are the same as those assumed
        let ev_ty = self.member_ty(i)?;
        for _ in 0..4 {
            let ev = V::rust(quote!(e), ev_ty.clone());
            let v = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.eval(e, env))?;
            let mut same = true;
            for (f, c) in &parts {
                let x = self.at(Moment::Arm { input: i, ev: ev.clone() }, || self.project(&v, f))?;
                let old = self.kept.borrow()[*c].ty.clone();
                let t = self.join(&old, &self.ty_of(&x)?);
                if t != old {
                    self.kept.borrow_mut()[*c].ty = t;
                    same = false;
                }
            }
            if same {
                break;
            }
        }
        Ok(())
    }

    /// The field `f` of a struct value (one the arms of a `match` choose: of each).
    pub(super) fn project(&self, v: &V<'a>, f: &str) -> R<V<'a>> {
        match v {
            V::Cases(c) => {
                let arms = c.arms.iter().map(|(p, x)| Ok((p.clone(), self.project(x, f)?))).collect::<R<Vec<_>>>()?;
                Ok(V::Cases(Rc::new(Cases { scrut: c.scrut.clone(), arms, bind: c.bind.clone() })))
            }
            V::Obj(o) => self.field(o, f),
            V::Rec(fs) => fs.iter().find(|(n, _)| n == f).map(|(_, x)| x.clone()).ok_or(()).or_else(|_| not_built(format!("a struct with no field `{f}`"))),
            // (a rule's member kept as a struct of its own, as it is kept)
            V::Rust(r) if matches!(r.ty, Ty::State(_)) => self.get_field(v.clone(), f),
            other => not_built(format!("the field `{f}` of {}", other.describe())),
        }
    }

    /// A kept struct, read: each field as it is read.
    pub(super) fn read_struct(&self, parts: &[(String, usize)]) -> R<V<'a>> {
        let fs = parts.iter().map(|(f, c)| Ok((f.clone(), self.read_kept(*c)?))).collect::<R<Vec<_>>>()?;
        Ok(V::Rec(Rc::new(fs)))
    }

    /// While `new()` is worked out: the kept struct `k` steps to `v`, known.
    pub(super) fn step_struct_static(&self, k: usize, v: &V<'a>) -> R<()> {
        let parts = self.kept.borrow()[k].parts.clone().unwrap_or_default();
        for (f, c) in &parts {
            let x = self.project(v, f)?;
            if !x.known() {
                return not_built("a kept struct stepped to a value worked out at run time while the app is made");
            }
            self.statics.borrow_mut().as_mut().unwrap()[*c] = x;
        }
        Ok(())
    }

    /// The arm's step of the kept struct `k` to `v`: each field written where it changes, in
    /// the arms of each `match` the step chooses by.
    pub(super) fn assign_struct(&self, k: usize, v: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let parts = self.kept.borrow()[k].parts.clone().unwrap_or_default();
        match v {
            V::Cases(c) => {
                let m = self.in_arms(c, |x, sub| self.assign_struct(k, x, sub))?;
                if !m.is_empty() {
                    code.push(m);
                }
                Ok(())
            }
            V::Obj(_) | V::Rec(_) => {
                // (each field's new value is worked out before any is written)
                let xs = parts.iter().map(|(f, c)| Ok((*c, self.project(v, f)?))).collect::<R<Vec<_>>>()?;
                let mut written: Vec<TokenStream> = Vec::new();
                for (c, x) in xs {
                    let mut sub = Vec::new();
                    self.assign_part(c, &x, &mut sub)?;
                    // (a field read after an earlier one is written would read the new value)
                    let reads: TokenStream = sub.iter().cloned().collect();
                    if written.iter().any(|w| has_run(&reads, &w.clone().into_iter().collect::<Vec<_>>())) {
                        return not_built("a kept struct whose field reads another written before it in the same step");
                    }
                    if !sub.is_empty() {
                        written.push(self.kept_place(c));
                    }
                    code.extend(sub);
                }
                Ok(())
            }
            other => not_built(format!("a kept struct stepped to {}", other.describe())),
        }
    }

    /// The arm's step of the kept field `c` to `x`: nothing where it is as it was, `+=` where it
    /// grows by a constant, a step in place of a list, else the new value.
    fn assign_part(&self, c: usize, x: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let ty = self.kept.borrow()[c].ty.clone();
        let place = self.kept_place(c);
        let before = code.len();
        match x {
            V::Cases(cs) => {
                let m = self.in_arms(cs, |y, sub| self.assign_part(c, y, sub))?;
                if !m.is_empty() {
                    code.push(m);
                }
            }
            V::KList(l) if *l == c => {}
            V::ListOp(op) if op.list() == c => self.list_step(c, op, code)?,
            _ if matches!(ty, Ty::Vec(_)) => return not_built("a kept list given a list made anew"),
            V::Rust(r) if r.ts.to_string() == place.to_string() => {}
            V::Rust(r) => {
                let t: Vec<TokenTree> = r.ts.clone().into_iter().collect();
                let p: Vec<TokenTree> = place.clone().into_iter().collect();
                let n = p.len();
                let same = t.len() == n + 2 && t[..n].iter().zip(&p).all(|(a, b)| a.to_string() == b.to_string());
                match (same, t.get(n), t.get(n + 1)) {
                    (true, Some(TokenTree::Punct(o)), Some(TokenTree::Literal(l))) if matches!(o.as_char(), '+' | '-') => {
                        let op: TokenStream = if o.as_char() == '+' { quote!(+=) } else { quote!(-=) };
                        code.push(quote!(#place #op #l;));
                    }
                    _ => {
                        let v = self.to_rust(x, &ty)?;
                        code.push(quote!(#place = #v;));
                    }
                }
            }
            _ => {
                let v = self.to_rust(x, &ty)?;
                code.push(quote!(#place = #v;));
            }
        }
        if code.len() > before {
            self.assigned.borrow_mut().push(c);
        }
        Ok(())
    }

    // ------------------------------------------------------------ kept lists (R8)

    /// Where kept list `c` is stored (`self.board_items`), and how a member is read from what
    /// the walk gives (`row.n` of the rows made from it; `*x` of a plain list).
    pub(super) fn list_store(&self, c: usize) -> (TokenStream, Option<usize>) {
        let fused = self.kept.borrow()[c].fused;
        match fused {
            Some(r) => {
                let id = ident(&self.rows.borrow()[r].name);
                (quote!(self.#id), Some(r))
            }
            None => (self.kept_place(c), None),
        }
    }

    /// A member of kept list `c`, read from `at` (a member of what it is stored as: `row`).
    fn member_at(&self, c: usize, at: &TokenStream) -> R<V<'a>> {
        let (_, fused) = self.list_store(c);
        let Ty::Vec(et) = self.kept.borrow()[c].ty.clone() else { return not_built("a member of a kept value that is no list") };
        match fused {
            Some(r) => {
                let k = self.row_key_field(r)?;
                let k = ident(&k);
                Ok(V::place(quote!(#at.#k), *et))
            }
            None => Ok(V::rust(quote!(*#at), *et)),
        }
    }

    /// The step in place of kept list `c`.
    fn list_step(&self, c: usize, op: &ListOp<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let (store, fused) = self.list_store(c);
        let et = match self.kept.borrow()[c].ty.clone() {
            Ty::Vec(t) => *t,
            _ => return not_built("a step of a kept value that is no list"),
        };
        match op {
            ListOp::Push(_, x) => match fused {
                Some(r) => self.push_row(r, x, code)?,
                None => {
                    let v = self.to_rust(x, &et)?;
                    code.push(quote!(#store.push(#v);));
                }
            },
            ListOp::Retain { var, clause, body, env, .. } => {
                let row = quote!(row);
                let m = self.member_at(c, &row)?;
                let keep = self.kept_test(var, &m, clause, body, env)?;
                match keep {
                    None => {}
                    Some(test) => code.push(quote!(#store.retain(|row| #test);)),
                }
            }
            ListOp::Walk { window, test, found, perm, env, .. } => {
                let w = window.len();
                // the members of the window the test reads
                let probe: Vec<(String, V<'a>)> = window.iter().enumerate().map(|(j, n)| {
                    let id = format_ident!("__graph_w{j}");
                    (n.clone(), V::rust(quote!(#id), et.clone()))
                }).collect();
                let t = self.walk_test(&probe, test, found, env)?;
                let read: Vec<usize> = (0..w).filter(|j| mentions(&t, &format!("__graph_w{j}"))).collect();
                let at = |j: usize| -> TokenStream {
                    if j == 0 {
                        quote!(i)
                    } else {
                        let l = Literal::usize_unsuffixed(j);
                        quote!(i + #l)
                    }
                };
                // the window put in its new order: one swap per member out of place
                let mut now: Vec<usize> = (0..w).collect();
                let mut swaps = Vec::new();
                for p in 0..w {
                    let want = perm[p];
                    let q = now.iter().position(|&x| x == want).unwrap();
                    if q != p {
                        now.swap(p, q);
                        let (a, b) = (at(p), at(q));
                        swaps.push(quote!(#store.swap(#a, #b);));
                    }
                }
                if swaps.is_empty() {
                    return Ok(());
                }
                let row = quote!(row);
                let find = match read.as_slice() {
                    // the last member of the window alone: the first place after the first `w - 1`
                    [j] if *j == w - 1 => {
                        let m = self.member_at(c, &row)?;
                        let binds: Vec<(String, V<'a>)> = window.iter().enumerate().map(|(k, n)| (n.clone(), if k == *j { m.clone() } else { V::Set })).collect();
                        let t = self.walk_test(&binds, test, found, env)?;
                        if *j == 0 {
                            quote!(#store.iter().position(|row| #t))
                        } else {
                            let l = Literal::usize_unsuffixed(*j);
                            quote!(#store.iter().skip(#l).position(|row| #t))
                        }
                    }
                    _ => {
                        let mut binds = Vec::new();
                        for (k, n) in window.iter().enumerate() {
                            let l = Literal::usize_unsuffixed(k);
                            binds.push((n.clone(), self.member_at(c, &quote!(w[#l]))?));
                        }
                        let t = self.walk_test(&binds, test, found, env)?;
                        let l = Literal::usize_unsuffixed(w);
                        quote!(#store.windows(#l).position(|w| #t))
                    }
                };
                code.push(quote!(if let Some(i) = #find { #(#swaps)* }));
            }
        }
        Ok(())
    }

    /// The test a walk that keeps each member or none keeps a member by (`m` the member, as
    /// what it is stored as reads it), or `None` where it keeps every one.
    fn kept_test(&self, var: &str, m: &V<'a>, clause: &'a ast::Clause, body: &'a ast::Expr, env: &Env<'a>) -> R<Option<TokenStream>> {
        let env = env.locals(vec![(var.to_string(), m.clone())]);
        let list = self.eval(&clause.list, &env)?;
        // each choice of the second part gives the member or nothing
        let ok = |l: &V<'a>| -> R<Option<bool>> {
            let V::List(xs) = l else { return Ok(None) };
            match xs.as_slice() {
                [] => Ok(Some(false)),
                [x] => {
                    let binds = match self.fit(x, &clause.pattern, &env)? {
                        Fit::Yes(b) => b,
                        _ => return Ok(None),
                    };
                    let v = self.eval(body, &env.locals(binds))?;
                    let same = match (&v, m) {
                        (V::Rust(a), V::Rust(b)) => a.ts.to_string() == b.ts.to_string(),
                        _ => false,
                    };
                    Ok(same.then_some(true))
                }
                _ => Ok(None),
            }
        };
        match &list {
            V::List(_) => match ok(&list)? {
                Some(true) => Ok(None),
                Some(false) => Ok(Some(quote!(false))),
                None => not_built("a walk of a kept list whose members are made anew"),
            },
            V::Cases(c) => {
                let mut keep = Vec::new();
                let mut drop = Vec::new();
                for (p, x) in &c.arms {
                    match ok(x)? {
                        Some(true) => keep.push(p.clone()),
                        Some(false) => drop.push(p.clone()),
                        None => return not_built("a walk of a kept list whose members are made anew"),
                    }
                }
                let s = &c.scrut;
                Ok(Some(match (keep.as_slice(), drop.as_slice()) {
                    (_, []) => return Ok(None),
                    ([], _) => quote!(false),
                    ([p], _) if bool_condition(s, p).is_some() => bool_condition(s, p).unwrap(),
                    _ => {
                        let arms = c.arms.iter().map(|(p, _)| {
                            let k = keep.iter().any(|q| q.to_string() == p.to_string());
                            quote!(#p => #k,)
                        });
                        quote!(match #s { #(#arms)* })
                    }
                }))
            }
            other => not_built(format!("a walk of a kept list by {}", other.describe())),
        }
    }

    /// The test a walk's place is found by, with the window's members `binds`.
    fn walk_test(&self, binds: &[(String, V<'a>)], test: &'a ast::Expr, found: &'a ast::Pattern, env: &Env<'a>) -> R<TokenStream> {
        let env = env.locals(binds.to_vec());
        let s = self.eval(test, &env)?;
        match self.fit(&s, found, &env)? {
            Fit::Yes(_) => Ok(quote!(true)),
            Fit::No => Ok(quote!(false)),
            Fit::Rust(p, _) => {
                let sc = self.scrut(&s)?;
                let p = strip_binding(&p);
                Ok(bool_condition(&sc, &p).unwrap_or_else(|| quote!(matches!(#sc, #p))))
            }
        }
    }

    /// `[..xs, x]` (`items` the parts of a list with a `..` before the end): a kept list with a
    /// member put last, a list that grows with an input after known members, or a list known
    /// when compiling.
    pub(super) fn concat(&self, parts: &'a [ast::Part<ast::Expr>], env: &Env<'a>) -> R<V<'a>> {
        let mut vs = Vec::new();
        for p in parts {
            vs.push(match p {
                ast::Part::One(x) => (false, self.eval(x, env)?),
                ast::Part::Spread(x) => (true, self.eval(x, env)?),
            });
        }
        match vs.as_slice() {
            [(true, V::KList(c)), (false, x)] => return Ok(V::ListOp(Rc::new(ListOp::Push(*c, x.clone())))),
            [(true, V::KList(_)), ..] => return not_built("a kept list with more than one member put last"),
            _ => {}
        }
        let mut known = Vec::new();
        for (n, (spread, v)) in vs.iter().enumerate() {
            match (spread, v) {
                (false, x) => known.push(x.clone()),
                (true, V::List(l)) => known.extend(l.iter().cloned()),
                (true, V::Grown(g)) if n + 1 == vs.len() => {
                    let mut prefix = known;
                    prefix.extend(g.prefix.iter().cloned());
                    return Ok(V::Grown(Rc::new(Grown { prefix, input: g.input, f: g.f, env: g.env.clone() })));
                }
                // a part a `match` chooses at run time between lists (a page's body): kept as one
                // member, the lists it chooses between (what a page's nodes read)
                (true, c @ V::Cases(cs)) if cs.arms.iter().all(|(_, x)| matches!(x, V::List(_))) => known.push(c.clone()),
                (true, other) => return not_built(format!("a list made of {}", other.describe())),
            }
        }
        Ok(V::List(Rc::new(known)))
    }

    /// An input, oldest first (`steps.reversed`).
    pub(super) fn oldest_first(&self, i: usize, env: &Env<'a>) -> V<'a> {
        V::Grown(Rc::new(Grown { prefix: Vec::new(), input: i, f: None, env: env.clone() }))
    }

    /// A `for` over a list that grows with an input (one member list per event), or over a
    /// kept list walked to keep each member or none (`retain`).
    pub(super) fn for_over(&self, list: &V<'a>, f: &'a ast::For, env: &Env<'a>) -> R<Option<V<'a>>> {
        match list {
            V::Grown(g) if g.f.is_none() && g.prefix.is_empty() => Ok(Some(V::Grown(Rc::new(Grown { prefix: Vec::new(), input: g.input, f: Some(f), env: env.clone() })))),
            V::KList(c) if f.clauses.len() == 2 && !f.fields => {
                let ast::PatternKind::Name(var) = &f.clauses[0].pattern.kind else { return Ok(None) };
                if f.clauses[0].member.is_some() {
                    return Ok(None);
                }
                Ok(Some(V::ListOp(Rc::new(ListOp::Retain { list: *c, var: var.name.to_string(), clause: &f.clauses[1], body: &f.body, env: env.clone() }))))
            }
            _ => Ok(None),
        }
    }

    /// The members the newest event adds to a list that grows with an input, where the event
    /// has just arrived (what is known in the arm decides the choices made on it).
    fn added(&self, g: &Grown<'a>) -> R<Option<Vec<V<'a>>>> {
        let ev = match self.moment() {
            Moment::Arm { input, ev } if input == g.input => ev,
            Moment::Init => return Ok(Some(Vec::new())),
            _ => return Ok(None),
        };
        let Some(f) = g.f else { return Ok(Some(vec![ev])) };
        let c0 = &f.clauses[0];
        // the first part's member: the event (narrowed to a kind, `w: Add`)
        let (var, member) = match (&c0.pattern.kind, &c0.member) {
            (ast::PatternKind::List { items, rest: None }, Some(m)) if c0.fields && items.len() == 2 => match &items[0].kind {
                ast::PatternKind::Name(n) => (n.name.to_string(), Some(m)),
                _ => return not_built("a walk of an input whose member is a pattern"),
            },
            (ast::PatternKind::Name(n), m) => (n.name.to_string(), m.as_ref()),
            _ => return not_built("a walk of an input whose member is a pattern"),
        };
        let mut env = g.env.clone();
        let mine = match member {
            None => ev.clone(),
            Some(m) => match self.fit(&ev, m, &env)? {
                Fit::No => return Ok(Some(Vec::new())),
                Fit::Yes(b) => {
                    env = env.locals(b);
                    ev.clone()
                }
                Fit::Rust(p, b) => {
                    // the event's kind, known in the arm: what the arm taken binds
                    let s = self.scrut(&ev)?;
                    match self.fact_says(&s, &p) {
                        Some((false, _)) => return Ok(Some(Vec::new())),
                        Some((true, Some(id))) => {
                            let b: Vec<(String, V<'a>)> = b.into_iter().map(|(n, v)| match v {
                                V::Rust(r) => (n, V::place(quote!(#id), r.ty.clone())),
                                v => (n, v),
                            }).collect();
                            let mine = match b.iter().find(|(n, _)| *n == var) {
                                Some((_, v)) => v.clone(),
                                None => match self.eval_set_of(m, &env)? {
                                    Some(t) => V::place(quote!(#id), t),
                                    None => return Ok(None),
                                },
                            };
                            env = env.locals(b);
                            mine
                        }
                        _ => return Ok(None),
                    }
                }
            },
        };
        let env = env.locals(vec![(var.to_string(), mine)]);
        let mut out = Vec::new();
        match &f.clauses[1..] {
            [] => out.push(self.eval(&f.body, &env)?),
            [c1] => {
                let list = self.eval(&c1.list, &env)?;
                let V::List(xs) = list else { return Ok(None) };
                for x in xs.iter() {
                    match self.fit(x, &c1.pattern, &env)? {
                        Fit::Yes(b) => out.push(self.eval(&f.body, &env.locals(b))?),
                        Fit::No => {}
                        Fit::Rust(..) => return Ok(None),
                    }
                }
            }
            _ => return not_built("a walk of an input with more than two parts"),
        }
        Ok(Some(out))
    }

    /// The type of what a kind's pattern (`Add`) narrows an event to.
    fn eval_set_of(&self, p: &'a ast::Pattern, env: &Env<'a>) -> R<Option<Ty>> {
        let e = match &p.kind {
            ast::PatternKind::Test(e) => e,
            ast::PatternKind::Within { set, .. } => set,
            ast::PatternKind::Name(n) => return Ok(match self.lookup(&n.name, 0, env)? {
                V::Kind(k) => Some(Ty::Kind(k)),
                _ => None,
            }),
            _ => return Ok(None),
        };
        Ok(match self.eval(e, env)? {
            V::Kind(k) => Some(Ty::Kind(k)),
            _ => None,
        })
    }

    /// `g[k]`: a member known when compiling, or, at a key `k` a kept whole number gives that is
    /// proved to be the list's length before each event, the member the event adds.
    pub(super) fn grown_at(&self, g: &Rc<Grown<'a>>, k: &V<'a>) -> R<V<'a>> {
        match k {
            V::Int(n, _) if (0..g.prefix.len() as i128).contains(n) => Ok(g.prefix[*n as usize].clone()),
            V::Int(..) if matches!(self.moment(), Moment::Init) => Ok(V::NoneV),
            V::Rust(r) => {
                let ts = r.ts.to_string();
                let n = self.kept.borrow().len();
                let c = (0..n).find(|&c| self.kept_row(c).is_none() && self.kept.borrow()[c].part_of.is_some() && self.kept_place(c).to_string() == ts);
                let Some(c) = c else { return not_built("a member of a growing list at a key worked out at run time") };
                if !self.proved_len(g, c)? {
                    return not_built(format!("a member of a growing list at `{}`, not proved to be the list's length", self.kept.borrow()[c].name.replace('_', ".")));
                }
                match self.added(g)? {
                    Some(xs) => match xs.as_slice() {
                        [] => Ok(V::NoneV),
                        [x] => Ok(x.clone()),
                        _ => not_built("a growing list that one event adds more than one member to, read at a key"),
                    },
                    None => not_built("a member of a growing list where what the event adds is not known"),
                }
            }
            _ => not_built("a member of a growing list at this key"),
        }
    }

    /// Whether kept whole number `c` (a field of a kept struct) is the length of `g` before every
    /// event: so at the start, and each event of `g`'s input adds as many members to `g` as it
    /// adds to `c`, in every arm of every `match` its step chooses by (no other input steps
    /// either). Proved once.
    fn proved_len(&self, g: &Rc<Grown<'a>>, c: usize) -> R<bool> {
        let gk = (g.f.map_or(0, |f| f as *const _ as usize), c);
        if let Some(&b) = self.proofs.borrow().get(&gk) {
            return Ok(b);
        }
        let r = self.prove_len(g, c);
        if super::trace_on() {
            eprintln!("PROVED `{} == len`: {:?}", self.kept.borrow()[c].name, r.as_ref().map_err(|e| e.to_string()));
        }
        let b = matches!(r, Ok(true));
        self.proofs.borrow_mut().insert(gk, b);
        Ok(b)
    }

    fn prove_len(&self, g: &Rc<Grown<'a>>, c: usize) -> R<bool> {
        let (input, part_of, init) = {
            let kb = self.kept.borrow();
            (kb[c].input, kb[c].part_of, kb[c].init.clone())
        };
        let Some(p) = part_of else { return Ok(false) };
        if input != g.input {
            return Ok(false);
        }
        // at the start
        if !matches!(init, V::Int(n, _) if n == g.prefix.len() as i128) {
            return Ok(false);
        }
        // each event
        let (form, field) = {
            let kb = self.kept.borrow();
            let f = kb[p].parts.as_ref().and_then(|ps| ps.iter().find(|(_, x)| *x == c).map(|(f, _)| f.clone()));
            (kb[p].form.clone(), f)
        };
        let (Form::Newest(e, env), Some(field)) = (form, field) else { return Ok(false) };
        let var = self.inputs.borrow()[input].var.borrow().clone().unwrap_or_else(|| "e".into());
        let vid = ident(&var);
        let ev = V::ev(quote!(#vid), self.member_ty(input)?);
        let arm = Moment::Arm { input, ev };
        let place = self.kept_place(c).to_string();
        // (every arm, whatever is known where the proof is asked for)
        let assigned = std::mem::take(&mut *self.assigned.borrow_mut());
        let facts = std::mem::take(&mut *self.facts.borrow_mut());
        let r = self.at(arm, || {
            let v = self.eval(e, &env)?;
            let x = self.project(&v, &field)?;
            self.leaves_add_as_g(&x, g, &place)
        });
        *self.facts.borrow_mut() = facts;
        *self.assigned.borrow_mut() = assigned;
        r
    }

    /// Whether every value `x` may take (each arm known as it is taken) is `place` plus the
    /// number of members the event adds to `g`.
    fn leaves_add_as_g(&self, x: &V<'a>, g: &Rc<Grown<'a>>, place: &str) -> R<bool> {
        match x {
            V::Cases(c) => {
                let mut excluded = Vec::new();
                for (p, y) in &c.arms {
                    let ps = unbound(p).to_string();
                    self.facts.borrow_mut().push(Fact { scrut: c.scrut.to_string(), excluded: excluded.clone(), matched: ps.clone(), bound: bound_ident(p) });
                    let r = self.leaves_add_as_g(y, g, place);
                    self.facts.borrow_mut().pop();
                    if !r? {
                        return Ok(false);
                    }
                    excluded.push(ps);
                }
                Ok(true)
            }
            V::Rust(r) => {
                let t: Vec<TokenTree> = r.ts.clone().into_iter().collect();
                let p: Vec<TokenTree> = place.parse::<TokenStream>().unwrap_or_default().into_iter().collect();
                let n = p.len();
                let starts = t.len() >= n && t[..n].iter().zip(&p).all(|(a, b)| a.to_string() == b.to_string());
                let by = match (starts, &t[n.min(t.len())..]) {
                    (true, []) => 0,
                    (true, [TokenTree::Punct(o), TokenTree::Literal(l)]) if matches!(o.as_char(), '+' | '-') => match l.to_string().parse::<i128>() {
                        Ok(v) if o.as_char() == '+' => v,
                        Ok(v) => -v,
                        Err(_) => return Ok(false),
                    },
                    _ => return Ok(false),
                };
                Ok(matches!(self.added(g)?, Some(xs) if xs.len() as i128 == by))
            }
            _ => Ok(false),
        }
    }

    // ------------------------------------------------------------ a struct that names itself

    /// A field of `o` that walks one of its kept lists by naming `o`'s definition again on the
    /// list's rest (a prefix kept, then itself), lowered as a walk done in place (R9): `None`
    /// where the field is not of that shape.
    pub(super) fn self_walk(&self, o: &Rc<Obj<'a>>, name: &str, e: &'a ast::Expr, env: &Env<'a>) -> R<Option<V<'a>>> {
        // the value written, its sets left out (`list: [Int32; _]: match …`)
        let mut parts = Vec::new();
        flatten_both(e, &mut parts);
        let core: Vec<&ast::Expr> = parts.into_iter().filter(|p| !is_set(p, &self.m.sets)).collect();
        let [core] = core.as_slice() else { return Ok(None) };
        let ast::ExprKind::Match { subject, arms } = &core.kind else { return Ok(None) };
        let ast::ExprKind::Name(lf) = &subject.kind else { return Ok(None) };
        if !o.has(&lf.name) || arms.len() != 2 {
            return Ok(None);
        }
        // `[x0, x1, ..rest] => …` and `short => short`
        let (a, b) = (&arms[0], &arms[1]);
        let ast::PatternKind::List { items, rest: Some(rest) } = &a.pattern.kind else { return Ok(None) };
        let ast::PatternKind::Name(rest) = &rest.kind else { return Ok(None) };
        let window: Vec<String> = items.iter().filter_map(|p| match &p.kind {
            ast::PatternKind::Name(n) => Some(n.name.to_string()),
            _ => None,
        }).collect();
        if window.len() != items.len() || window.len() < 2 {
            return Ok(None);
        }
        let unchanged = match (&b.pattern.kind, &b.result.kind) {
            (ast::PatternKind::Name(s), ast::ExprKind::Name(r)) => s.name == r.name,
            (ast::PatternKind::Any, ast::ExprKind::Name(r)) => r.name == lf.name,
            _ => false,
        };
        if !unchanged {
            return Ok(None);
        }
        // `match test { found => [the window in a new order, ..rest], _ => [x0, ..(D: { lf: [x1, …,
        // ..rest], … }).name] }`
        let ast::ExprKind::Match { subject: test, arms: inner } = &a.result.kind else { return Ok(None) };
        if inner.len() != 2 {
            return Ok(None);
        }
        let names = |e: &ast::Expr| -> Option<Vec<String>> {
            let ast::ExprKind::List { items, rest: Some(r) } = &e.kind else { return None };
            if !matches!(&r.kind, ast::ExprKind::Name(n) if n.name == rest.name) {
                return None;
            }
            items.iter().map(|x| match &x.kind {
                ast::ExprKind::Name(n) => Some(n.name.to_string()),
                _ => None,
            }).collect()
        };
        let perm_of = |e: &ast::Expr| -> Option<Vec<usize>> {
            let ns = names(e)?;
            if ns.len() != window.len() {
                return None;
            }
            let perm: Vec<usize> = ns.iter().map(|n| window.iter().position(|w| w == n)).collect::<Option<_>>()?;
            let mut seen = perm.clone();
            seen.sort();
            seen.dedup();
            (seen.len() == perm.len()).then_some(perm)
        };
        let again = |e: &ast::Expr| -> bool {
            // `[x0, ..(D: { lf: [x1, …, ..rest], g: ^g, … }).name]`
            let ast::ExprKind::List { items, rest: Some(r) } = &e.kind else { return false };
            if !matches!(items.as_slice(), [x] if matches!(&x.kind, ast::ExprKind::Name(n) if n.name == window[0])) {
                return false;
            }
            let ast::ExprKind::Field { base, name: field } = &r.kind else { return false };
            if field.name != name {
                return false;
            }
            let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &base.kind else { return false };
            let ast::ExprKind::Name(d) = &left.kind else { return false };
            // (the definition `o` is made from)
            let Some((sts, _)) = self.m.defs(&d.name, false) else { return false };
            if !sts.iter().any(|st| first_literal(&st.right).is_some_and(|l| o.lits().any(|x| x == key(l)))) {
                return false;
            }
            let ast::ExprKind::Struct { entries } = &right.kind else { return false };
            let mut gave_list = false;
            for en in entries {
                let ast::Entry::Statement(st) = en else { return false };
                let Some(g) = st.left.as_name() else { return false };
                if g.name == lf.name {
                    match names(&st.right) {
                        Some(ns) if ns == window[1..] => gave_list = true,
                        _ => return false,
                    }
                    continue;
                }
                // every other field given as it is here
                let same = match &st.right.kind {
                    ast::ExprKind::Outer { name: n, up } => n.name == g.name && *up == 1,
                    _ => false,
                };
                if !same {
                    return false;
                }
            }
            // (and the fields the walk was given are the ones it gives itself)
            let given: Vec<&str> = o.pieces.first().map(|p| p.entries.iter().filter_map(|en| match en {
                ast::Entry::Statement(s) => s.left.as_name().map(|n| n.name.as_str()),
                _ => None,
            }).collect()).unwrap_or_default();
            gave_list && given.len() == entries.len()
        };
        let (found, perm) = match (perm_of(&inner[0].result), perm_of(&inner[1].result)) {
            (Some(p), None) if again(&inner[1].result) => (&inner[0].pattern, p),
            (None, Some(p)) if again(&inner[0].result) => (&inner[1].pattern, p),
            _ => return Ok(None),
        };
        let V::KList(c) = self.field(o, &lf.name)? else { return Ok(None) };
        let env = env.locals(vec![(rest.name.to_string(), V::Set)]);
        Ok(Some(V::ListOp(Rc::new(ListOp::Walk { list: c, window, test, found, perm, env }))))
    }
}
