//! Things made while running (the README's rules R1–R6; targets `events/todos.rs`,
//! `events/page.rs`): a list made one member per event of an input, each member a thing of
//! its own (`[[a.place, Row: { id: id[a.place], title: a.title }] for a in received.reversed]`,
//! the pairs of an `OrderedMap`).
//!
//! - **The rows are a `BTreeMap` from the key to a struct of each row.** The key is the
//!   event's `place`, which only grows, and the list is in the order the events came
//!   (`received.reversed`), so the map's order is the list's: a new key is the greatest. A
//!   lookup by key, an insert at the end and a removal anywhere are each `O(log n)`, and a walk
//!   is in order.
//! - **A row is its given fields (`title`, from the event that made it) and what is kept of
//!   its own events** (`done`, a flipped `bool`): the struct `Row`, named for the definition.
//! - **A row is a thing**: its input is `In::TodosRows(k, RowEvent)` by its path, the key
//!   first; an event to a key with no row (deleted, or never made) is taken by nobody.
//! - **A row whose flag that never goes back (`received is [.., Delete, ..]`) is read by
//!   nothing else is dropped once the flag is set**: it can no longer change anything that is
//!   read.
//! - **Rows keyed by their position** (`for [n, a] in received.reversed.enumerated`): `n` is
//!   the count of the input's events before this one, a `u64` read before the event steps it.
//! - **The rows read as a list** (`rows.pairs`, `V::Rows`) are lowered where they are read: a
//!   test that keeps some of them (`[pair for pair: [_, { deleted: false }] in rows.pairs]`)
//!   and the page's keyed list of them (`page`).

use super::lists::replace_run as lists_replace;
use super::*;

/// A list of things made while running.
pub(super) struct RowsOf<'a> {
    /// The input whose events make the rows, and the name its member is given (`a`).
    pub(super) input: usize,
    var: String,
    /// The name its position is given (`n` of `for [n, a] in received.reversed.enumerated`).
    index: Option<String>,
    key: &'a ast::Expr,
    /// The `for` that makes them.
    pub(super) made_by: &'a ast::Expr,
    /// The row as a thing: its given fields read from the row being looked at.
    pub(super) template: Rc<Obj<'a>>,
    /// The names of the fields the row is given (`title`), with their types (once worked out:
    /// `typed`).
    pub(super) given: RefCell<Vec<(String, Ty)>>,
    typed: Cell<bool>,
    /// What is kept of it: `todos_rows`.
    pub(super) name: String,
    /// The struct of a row: `Row`.
    pub(super) ty_name: String,
    env: Env<'a>,
    /// Rows made from the members of a list (`[[k, Item: { id: id[k], n: k }] for k in
    /// order]`), not from an input's events: the list, and the kept list it is (`lists`),
    /// stored as the rows in its order (R1's note, `events/board.rs`).
    list: Option<&'a ast::Expr>,
    over: Cell<Option<usize>>,
    /// The key of the row being made from such a list.
    making_key: RefCell<Option<V<'a>>>,
    /// The kinds of the input's events that make a row (`[k, n: NewTodo] in …`): the member's
    /// pattern; others make none.
    only: Option<&'a ast::Pattern>,
    /// The second part of the `for`, which gives the member or nothing (`keep in match
    /// n.value.trim { "" => [], _ => [n] }`): a row is made only where it gives the member.
    keep: Option<&'a ast::Clause>,
    /// The given fields read once the row is made (others are read only where it is made, as
    /// the start of what it keeps, `words` starting as `added`: not stored).
    given_read: RefCell<BTreeSet<String>>,
    /// The given fields read as the start of what the row keeps.
    given_start: RefCell<BTreeSet<String>>,
}

impl<'a> L<'a> {
    /// The rows a `for` written at field `f` of `o` makes, registered once: a `for` over an
    /// input, oldest first, whose member is a pair of a key and a thing made with `id[…]`.
    pub(super) fn rows_in(&self, o: &Rc<Obj<'a>>, f: &str, e: &'a ast::Expr, env: &Env<'a>) -> Option<usize> {
        let ast::ExprKind::ListFor(lf) = &e.kind else { return None };
        if lf.fields || !(1..=2).contains(&lf.clauses.len()) {
            return None;
        }
        let c = &lf.clauses[0];
        // a second part that gives the member or nothing (`keep in match … { "" => [], _ => [n]
        // }`): only where it gives the member is a row made
        let keep = lf.clauses.get(1);
        if keep.is_some_and(|k| k.fields || k.member.is_some() || !matches!(k.pattern.kind, ast::PatternKind::Name(_) | ast::PatternKind::Any)) {
            return None;
        }
        // `k in xs` over a list the program keeps (not an input's events): rows made from its
        // members, each its key
        if let (ast::PatternKind::Name(var), None, None) = (&c.pattern.kind, &c.member, keep) {
            if !matches!(&c.list.kind, ast::ExprKind::Field { name, .. } if name.name == "reversed") {
                return self.list_rows_in(o, f, e, env, var, &c.list);
            }
        }
        // `a in xs.reversed`, or `[n, a] in xs.reversed.enumerated` (`n` its position), the
        // member perhaps narrowed to the kinds that make a row (`[n, a: Add]`)
        let (var, index, list, only) = match &c.pattern.kind {
            ast::PatternKind::Name(var) => (var, None, &c.list, None),
            ast::PatternKind::List { items, rest: None } if items.len() == 2 => {
                let ast::PatternKind::Name(n) = &items[0].kind else { return None };
                let (var, only) = match &items[1].kind {
                    ast::PatternKind::Name(var) => (var, None),
                    ast::PatternKind::Within { pattern, .. } => match &pattern.kind {
                        ast::PatternKind::Name(var) => (var, Some(&items[1])),
                        _ => return None,
                    },
                    _ => return None,
                };
                let ast::ExprKind::Field { base, name } = &c.list.kind else { return None };
                if name.name != "enumerated" {
                    return None;
                }
                (var, Some(n.name.clone()), &**base, only)
            }
            _ => return None,
        };
        if c.member.is_some() {
            return None;
        }
        let ast::ExprKind::Field { base, name } = &list.kind else { return None };
        if name.name != "reversed" {
            return None;
        }
        let env = env.push(FrameKind::Obj(o.clone()));
        let Ok(V::Input(input)) = self.at(Moment::Now, || self.eval(base, &env)) else { return None };
        let ast::ExprKind::List { items, rest: None } = &lf.body.kind else { return None };
        let [key, row] = items.as_slice() else { return None };
        if !self.makes_obj(row, env.is_lib()) {
            return None;
        }
        if let Some(r) = self.rows.borrow().iter().position(|r| std::ptr::eq(r.key, key)) {
            return Some(r);
        }
        let r = self.rows.borrow().len();
        // (the event that makes a row is given the name the `for` gives it)
        {
            let ins = self.inputs.borrow();
            let mut v = ins[input].var.borrow_mut();
            if v.is_none() {
                *v = Some(var.name.clone());
            }
        }
        let menv = env.locals(Self::row_binds(r, &var.name, &index));
        let path = o.path.clone();
        let mut named = o.named.clone();
        if let Some(last) = named.last_mut() {
            *last = true;
        }
        let made = self.make_obj(row, &menv, path, named).ok()?;
        let template = Rc::new(Obj { pieces: made.pieces.clone(), path: made.path.clone(), named: made.named.clone(), own_id: true, sets: made.sets, memo: RefCell::new(HashMap::new()), selves: made.selves.clone() });
        // the fields the program gives the row where it is made (`title: a.title`), but its id
        let mut given = Vec::new();
        if let Some(p) = template.pieces.first() {
            for en in p.entries {
                if let ast::Entry::Statement(st) = en {
                    if let Some(n) = st.left.as_name() {
                        if n.name != "id" {
                            given.push((n.name.clone(), Ty::Bool));
                        }
                    }
                }
            }
        }
        let ty_name = template.pieces.iter().find_map(|p| self.def_name(p.lit)).unwrap_or_else(|| camel(&format!("{f}_row")));
        let name = o.name();
        self.rows.borrow_mut().push(RowsOf { input, var: var.name.clone(), index, key, made_by: e, template, given: RefCell::new(given), typed: Cell::new(false), name, ty_name, env, list: None, over: Cell::new(None), making_key: RefCell::new(None), only, keep, given_read: RefCell::new(BTreeSet::new()), given_start: RefCell::new(BTreeSet::new()) });
        Some(r)
    }

    /// Rows made from the members of a list (`[[k, Item: { id: id[k], n: k }] for k in
    /// order]`), each its key: registered once. Which kept list it is is found once what is
    /// kept is (`resolve_list_rows`).
    fn list_rows_in(&self, o: &Rc<Obj<'a>>, f: &str, e: &'a ast::Expr, env: &Env<'a>, var: &ast::Name, list: &'a ast::Expr) -> Option<usize> {
        let ast::ExprKind::ListFor(lf) = &e.kind else { return None };
        let ast::ExprKind::List { items, rest: None } = &lf.body.kind else { return None };
        let [key, row] = items.as_slice() else { return None };
        if !matches!(&key.kind, ast::ExprKind::Name(n) if n.name == var.name) {
            return None;
        }
        let env = env.push(FrameKind::Obj(o.clone()));
        if !self.makes_obj(row, env.is_lib()) {
            return None;
        }
        if let Some(r) = self.rows.borrow().iter().position(|r| std::ptr::eq(r.key, key)) {
            return Some(r);
        }
        let r = self.rows.borrow().len();
        let menv = env.locals(Self::row_binds(r, &var.name, &None));
        let mut named = o.named.clone();
        if let Some(last) = named.last_mut() {
            *last = true;
        }
        let made = self.make_obj(row, &menv, o.path.clone(), named).ok()?;
        let template = Rc::new(Obj { pieces: made.pieces.clone(), path: made.path.clone(), named: made.named.clone(), own_id: true, sets: made.sets, memo: RefCell::new(HashMap::new()), selves: made.selves.clone() });
        let mut given = Vec::new();
        if let Some(p) = template.pieces.first() {
            for en in p.entries {
                if let ast::Entry::Statement(st) = en {
                    if let Some(n) = st.left.as_name() {
                        if n.name != "id" {
                            given.push((n.name.clone(), Ty::Bool));
                        }
                    }
                }
            }
        }
        let ty_name = template.pieces.iter().find_map(|p| self.def_name(p.lit)).unwrap_or_else(|| camel(&format!("{f}_row")));
        let name = o.name();
        self.rows.borrow_mut().push(RowsOf { input: usize::MAX, var: var.name.clone(), index: None, key, made_by: e, template, given: RefCell::new(given), typed: Cell::new(false), name, ty_name, env, list: Some(list), over: Cell::new(None), making_key: RefCell::new(None), only: None, keep: None, given_read: RefCell::new(BTreeSet::new()), given_start: RefCell::new(BTreeSet::new()) });
        Some(r)
    }

    /// Rows made from the members of a list: the kept list each is, stored as the rows (in its
    /// order, each row holding its key).
    pub(super) fn resolve_list_rows(&self) -> R<()> {
        let n = self.rows.borrow().len();
        for r in 0..n {
            let (list, env, done) = {
                let rb = self.rows.borrow();
                (rb[r].list, rb[r].env.clone(), rb[r].over.get().is_some())
            };
            let Some(list) = list else { continue };
            if done {
                continue;
            }
            let V::KList(c) = self.at(Moment::Now, || self.eval(list, &env))? else {
                return not_built("rows made from the members of a list the program does not keep");
            };
            self.row_key_field(r)?;
            let name = self.rows.borrow()[r].name.clone();
            self.rows.borrow()[r].over.set(Some(c));
            let mut kb = self.kept.borrow_mut();
            kb[c].fused = Some(r);
            kb[c].name = name;
        }
        Ok(())
    }

    /// The kept list rows of `r` are made from, if they are.
    pub(super) fn rows_over(&self, r: usize) -> Option<usize> {
        self.rows.borrow()[r].over.get()
    }

    /// The field a row made from a list's member holds its key in (`n: k`).
    pub(super) fn row_key_field(&self, r: usize) -> R<String> {
        let rb = self.rows.borrow();
        let var = rb[r].var.clone();
        let found = rb[r].template.pieces.first().and_then(|p| {
            p.entries.iter().find_map(|en| match en {
                ast::Entry::Statement(st) if matches!(&st.right.kind, ast::ExprKind::Name(n) if n.name == var) => st.left.as_name().map(|n| n.name.clone()),
                _ => None,
            })
        });
        match found {
            Some(f) => Ok(f),
            None => not_built("a row made from a list's member that holds no field of its key"),
        }
    }

    /// The row of key `k` (a value of the list's member's type), as Rust: its given fields
    /// worked out at the moment, and what is kept of it as it starts.
    pub(super) fn list_row(&self, r: usize, k: &V<'a>, rename: Option<(&[TokenTree], &TokenStream)>) -> R<TokenStream> {
        let template = self.rows.borrow()[r].template.clone();
        let given: Vec<String> = self.rows.borrow()[r].given.borrow().iter().map(|(n, _)| n.clone()).collect();
        let prev = self.rows.borrow()[r].making_key.replace(Some(k.clone()));
        let r2 = (|| -> R<(Vec<TokenStream>, Vec<(String, Ty)>)> {
            let mut fields = Vec::new();
            let mut tys = Vec::new();
            for g in &given {
                let v = self.field(&template, g)?;
                let t = self.given_ty(r, g, &v)?;
                let mut x = self.to_rust(&v, &t)?;
                if let Some((from, to)) = rename {
                    x = lists_replace(x, from, to);
                }
                let id = ident(g);
                fields.push(if x.to_string() == id.to_string() { quote!(#id) } else { quote!(#id: #x) });
                tys.push((g.clone(), t));
            }
            Ok((fields, tys))
        })();
        *self.rows.borrow()[r].making_key.borrow_mut() = prev;
        let (mut fields, tys) = r2?;
        *self.rows.borrow()[r].given.borrow_mut() = tys;
        self.rows.borrow()[r].typed.set(true);
        for k in self.row_kept(r) {
            let (id, ty, init) = {
                let kb = self.kept.borrow();
                (self.kept_ident(k), kb[k].ty.clone(), kb[k].init.clone())
            };
            let x = self.to_rust(&init, &ty)?;
            fields.push(quote!(#id: #x));
        }
        let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
        Ok(quote!(#st { #(#fields),* }))
    }

    /// The type of the given field `g` of a row made from a list's member, worked out as `v`:
    /// the member's own type where it is the key.
    fn given_ty(&self, r: usize, g: &str, v: &V<'a>) -> R<Ty> {
        if self.row_key_field(r)? == g {
            return self.row_key_ty(r);
        }
        let t = self.ty_of(v)?;
        let old = self.rows.borrow()[r].given.borrow().iter().find(|(n, _)| n == g).map(|(_, t)| t.clone());
        Ok(match (old, self.rows.borrow()[r].typed.get()) {
            (Some(o), true) => self.join(&o, &t),
            _ => match t {
                Ty::StrRef => Ty::Str,
                t => t,
            },
        })
    }

    /// A row made from the member `x` put last in its list, in the arm: `let n = …;` where the
    /// key is read from what is kept, then the row put last.
    pub(super) fn push_row(&self, r: usize, x: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let kty = self.row_key_ty(r)?;
        let kt = self.to_rust(x, &kty)?;
        let kf = ident(&self.row_key_field(r)?);
        let row = if mentions(&kt, "self") {
            code.push(quote!(let #kf = #kt;));
            let from: Vec<TokenTree> = kt.into_iter().collect();
            self.list_row(r, x, Some((&from, &quote!(#kf))))?
        } else {
            self.list_row(r, x, None)?
        };
        let id = ident(&self.rows.borrow()[r].name);
        code.push(quote!(self.#id.push(#row);));
        Ok(())
    }

    /// The rows before any event, made from the list's members at the start.
    pub(super) fn list_rows_init(&self, r: usize, init: &V<'a>) -> R<TokenStream> {
        let V::List(l) = init else { return not_built("rows made from a list that starts as a value worked out at run time") };
        let rows = self.at(Moment::Init, || l.iter().map(|k| self.list_row(r, k, None)).collect::<R<Vec<_>>>())?;
        Ok(if rows.is_empty() { quote!(Vec::new()) } else { quote!(vec![#(#rows),*]) })
    }

    /// How many rows there are (`rows.values.len`), or how many fit a test (`[one for one: {
    /// done: false } in rows.values].len`).
    pub(super) fn rows_count(&self, r: usize, test: Option<(&'a ast::Pattern, Env<'a>)>) -> R<V<'a>> {
        // (no row is made before any event)
        if matches!(self.moment(), Moment::Init) && self.rows.borrow()[r].list.is_none() {
            return Ok(V::Int(0, None));
        }
        let id = ident(&self.rows.borrow()[r].name);
        let all = if self.rows.borrow()[r].list.is_some() { quote!(self.#id.iter()) } else { quote!(self.#id.values()) };
        let n = match test {
            None => quote!(self.#id.len()),
            Some((p, env)) => {
                let t = self.row_test(r, p, &env)?;
                quote!(#all.filter(|row| #t).count())
            }
        };
        Ok(V::rust(quote!((#n as i64)), Ty::I64))
    }

    /// The test a row fits by, its fields read from `row`, where the pattern is on the pair of
    /// its key and the row (`[_, { done: false }]`) or on the row.
    pub(super) fn row_pair_test(&self, r: usize, p: &'a ast::Pattern, env: &Env<'a>) -> R<TokenStream> {
        match &p.kind {
            ast::PatternKind::List { items, rest: None } if items.len() == 2 && matches!(items[0].kind, ast::PatternKind::Any) => self.row_test(r, &items[1], env),
            // (written as a set: `[_, { done: false }]`)
            ast::PatternKind::Test(ast::Expr { kind: ast::ExprKind::List { items, rest: None }, .. }) if items.len() == 2 && matches!(items[0].kind, ast::ExprKind::Any) => self.row_test_set(r, &items[1], env),
            ast::PatternKind::Within { set, .. } if matches!(&set.kind, ast::ExprKind::List { items, rest: None } if items.len() == 2 && matches!(items[0].kind, ast::ExprKind::Any)) => {
                let ast::ExprKind::List { items, .. } = &set.kind else { unreachable!() };
                self.row_test_set(r, &items[1], env)
            }
            _ => self.row_test(r, p, env),
        }
    }

    /// The test a row is in the set `set` writes by (`{ done: false }`), its fields read from
    /// `row`.
    fn row_test_set(&self, r: usize, set: &'a ast::Expr, env: &Env<'a>) -> R<TokenStream> {
        let ast::ExprKind::Struct { entries } = &set.kind else { return not_built("a test of rows that is no struct") };
        let template = self.rows.borrow()[r].template.clone();
        let mut tests = Vec::new();
        for en in entries {
            let ast::Entry::Statement(st) = en else { return not_built("a test of rows with a copy in it") };
            let Some(f) = st.left.as_name() else { return not_built("a test of rows with a condition in it") };
            let x = self.field(&template, &f.name)?;
            let want = self.eval(&st.right, env)?;
            match self.fit_set(&x, &want)? {
                SetFit::No => return Ok(quote!(false)),
                SetFit::Yes => {}
                SetFit::Rust(p, _) => {
                    let s = self.scrut(&x)?;
                    let p = strip_binding(&p);
                    tests.push(bool_condition(&s, &p).unwrap_or_else(|| quote!(matches!(#s, #p))));
                }
            }
        }
        Ok(if tests.is_empty() { quote!(true) } else { quote!(#(#tests)&&*) })
    }

    /// The test a row fits pattern `p` by, its fields read from `row`.
    fn row_test(&self, r: usize, p: &'a ast::Pattern, env: &Env<'a>) -> R<TokenStream> {
        let template = self.rows.borrow()[r].template.clone();
        let mut tests = Vec::new();
        let mut one = |x: V<'a>, fit: Fit<'a>| -> R<bool> {
            match fit {
                Fit::Yes(_) => Ok(true),
                Fit::No => Ok(false),
                Fit::Rust(pt, _) => {
                    let s = self.scrut(&x)?;
                    let pt = strip_binding(&pt);
                    tests.push(bool_condition(&s, &pt).unwrap_or_else(|| quote!(matches!(#s, #pt))));
                    Ok(true)
                }
            }
        };
        // `{ done: false }` written as a pattern, or as a set of structs (`one: { done: false }`)
        let set = match &p.kind {
            ast::PatternKind::Test(e) => Some(e),
            ast::PatternKind::Within { pattern, set } if matches!(pattern.kind, ast::PatternKind::Any | ast::PatternKind::Name(_)) => Some(&**set),
            _ => None,
        };
        match (&p.kind, set) {
            (ast::PatternKind::Struct { fields }, _) => {
                for fp in fields {
                    let x = self.field(&template, &fp.field.name)?;
                    let fit = self.fit(&x, &fp.pattern, env)?;
                    if !one(x, fit)? {
                        return Ok(quote!(false));
                    }
                }
            }
            (_, Some(ast::Expr { kind: ast::ExprKind::Struct { entries }, .. })) => {
                for en in entries {
                    let ast::Entry::Statement(st) = en else { return not_built("a test of rows with a copy in it") };
                    let Some(f) = st.left.as_name() else { return not_built("a test of rows with a condition in it") };
                    let x = self.field(&template, &f.name)?;
                    let want = self.eval(&st.right, env)?;
                    let fit = match self.fit_set(&x, &want)? {
                        SetFit::No => Fit::No,
                        SetFit::Yes => Fit::Yes(Vec::new()),
                        SetFit::Rust(p, _) => Fit::Rust(p, Vec::new()),
                    };
                    if !one(x, fit)? {
                        return Ok(quote!(false));
                    }
                }
            }
            _ => return not_built(format!("a test of rows that is no struct pattern: {:?}", p.kind).chars().take(400).collect::<String>()),
        }
        Ok(if tests.is_empty() { quote!(true) } else { quote!(#(#tests)&&*) })
    }

    /// What the rows' `for` names, where a row is made: the member (`a`), and its position.
    fn row_binds(r: usize, var: &str, index: &Option<String>) -> Vec<(String, V<'a>)> {
        let mut binds = vec![(var.to_string(), V::Row(r))];
        if let Some(n) = index {
            binds.push((n.clone(), V::RowIndex(r)));
        }
        binds
    }

    /// The position of the member a row of `r` is made from, where it is made: how many events
    /// of its input came before it, the count of them before this one (kept as a `u64`, the
    /// key the next row takes).
    pub(super) fn row_index(&self, r: usize) -> R<V<'a>> {
        let (input, name) = {
            let rb = self.rows.borrow();
            (rb[r].input, rb[r].name.clone())
        };
        if !self.making(r) {
            return not_built("the position of the member a row is made from, read where no row is made");
        }
        let fresh = !self.kept_of.borrow().contains_key(&(input, usize::MAX - input));
        let k = self.keep(input, input, Form::Count(None))?;
        if fresh {
            // (the key the next row takes: how many rows were made, or, where some events of
            // the input make none, how many events it heard)
            let heard = self.rows.borrow()[r].only.is_some() || self.rows.borrow()[r].keep.is_some();
            let input_name = self.inputs.borrow()[input].name.replace(" → ", "_");
            let mut kb = self.kept.borrow_mut();
            kb[k].ty = Ty::Index;
            kb[k].name = if heard { format!("{input_name}_heard") } else { format!("{name}_made") };
        }
        self.read_kept(k)
    }

    /// Whether `o` holds things made while running (an `OrderedMap` of rows): lowered by
    /// `rows`, not walked.
    pub(super) fn holds_rows(&self, o: &Obj<'a>) -> bool {
        o.names().iter().any(|f| matches!(o.entry(f), Some((e, _, false)) if self.rows.borrow().iter().any(|r| std::ptr::eq(r.made_by, e))))
    }

    pub(super) fn rows_of_template(&self, o: &Obj<'a>) -> Option<usize> {
        self.rows.borrow().iter().position(|r| std::ptr::eq(&*r.template, o))
    }

    /// Whether the moment is the one a row of `r` is made in: its input's event.
    pub(super) fn making(&self, r: usize) -> bool {
        if self.rows.borrow()[r].list.is_some() {
            return self.rows.borrow()[r].making_key.borrow().is_some();
        }
        matches!(self.moment(), Moment::Arm { input, .. } if input == self.rows.borrow()[r].input)
    }

    /// A field the row is given, read outside the moment it is made: the row's own.
    pub(super) fn row_given(&self, o: &Rc<Obj<'a>>, name: &str) -> Option<R<V<'a>>> {
        let r = self.rows_of_template(o)?;
        if self.making(r) {
            return None;
        }
        if !self.rows.borrow()[r].given.borrow().iter().any(|(n, _)| n == name) {
            return None;
        }
        // the start of what the row keeps, worked out where it is made: the given value
        let making = self.making_start.borrow().clone();
        if let Some((x, arm)) = making.filter(|(x, _)| *x == r) {
            self.rows.borrow()[x].given_start.borrow_mut().insert(name.to_string());
            let prev = self.making_start.replace(None);
            let v = self.at(arm, || self.field(o, name));
            *self.making_start.borrow_mut() = prev;
            return Some(v);
        }
        // (read as a row is before any of its events, the start of what it keeps: worked out
        // where it is made, above)
        if !matches!(self.moment(), Moment::Init) {
            if std::env::var_os("GRAPH_APP_TRACE").is_some() {
                eprintln!("GIVENREAD {name} {}", std::backtrace::Backtrace::force_capture());
            }
            self.rows.borrow()[r].given_read.borrow_mut().insert(name.to_string());
        }
        if let Err(e) = self.given_types(r) {
            return Some(Err(e));
        }
        let ty = self.rows.borrow()[r].given.borrow().iter().find(|(n, _)| n == name).map(|(_, t)| t.clone())?;
        let id = ident(name);
        Some(Ok(V::place(quote!(row.#id), ty)))
    }

    /// The types of the fields a row of `r` is given: each worked out where a row is made.
    pub(super) fn given_types(&self, r: usize) -> R<()> {
        if self.rows.borrow()[r].typed.get() {
            return Ok(());
        }
        // rows made from a list's members: typed where the first is made, at the start
        if self.rows.borrow()[r].list.is_some() {
            let c = self.rows_over(r).ok_or(()).or_else(|_| not_built("rows made from a list not yet found"))?;
            let init = self.kept.borrow()[c].init.clone();
            let V::List(l) = init else { return not_built("rows made from a list that starts as a value worked out at run time") };
            let Some(k) = l.first() else { return not_built("the types of rows made from a list that starts empty") };
            self.at(Moment::Init, || self.list_row(r, k, None))?;
            return Ok(());
        }
        self.rows.borrow()[r].typed.set(true);
        let r2 = self.given_types_of(r);
        if r2.is_err() {
            self.rows.borrow()[r].typed.set(false);
        }
        r2
    }

    /// The event a row of `r` is made from, as a value of the kind its `for` narrows it to
    /// (`[k, n: NewTodo] in …`): the input's member, narrowed.
    fn row_event(&self, r: usize) -> R<V<'a>> {
        let (input, only, env, var) = {
            let rb = self.rows.borrow();
            (rb[r].input, rb[r].only, rb[r].env.clone(), rb[r].var.clone())
        };
        let ev = V::ev(quote!(e), self.member_ty(input)?);
        let Some(p) = only else { return Ok(ev) };
        Ok(match self.fit(&ev, p, &env)? {
            Fit::Rust(_, binds) => binds.into_iter().find(|(n, _)| *n == var).map_or(ev, |(_, v)| v),
            _ => ev,
        })
    }

    fn given_types_of(&self, r: usize) -> R<()> {
        let (input, template) = {
            let rb = self.rows.borrow();
            (rb[r].input, rb[r].template.clone())
        };
        let ev = self.row_event(r)?;
        let names: Vec<String> = self.rows.borrow()[r].given.borrow().iter().map(|(n, _)| n.clone()).collect();
        let mut tys = Vec::new();
        for g in names {
            let v = self.at(Moment::Arm { input, ev: ev.clone() }, || self.field(&template, &g))?;
            // (a text lent where the row is made, `n.value.trim`: the row's own)
            let t = match self.ty_of(&v)? {
                Ty::StrRef => Ty::Str,
                t => t,
            };
            tys.push((g, t));
        }
        if std::env::var_os("GRAPH_APP_TRACE").is_some() {
            eprintln!("GIVEN {r} {tys:?}");
        }
        *self.rows.borrow()[r].given.borrow_mut() = tys;
        Ok(())
    }

    /// The member of the rows' `for` (`a`), where the row is made: the event.
    pub(super) fn row_member(&self, r: usize) -> R<V<'a>> {
        if self.rows.borrow()[r].list.is_some() {
            let k = self.rows.borrow()[r].making_key.borrow().clone();
            return k.ok_or(()).or_else(|_| not_built("the member a row is made from, read where no row is made"));
        }
        match self.moment() {
            Moment::Arm { input, ev } if input == self.rows.borrow()[r].input => Ok(ev),
            _ => not_built("the member a row is made from, read where no row is made"),
        }
    }

    /// The type of the rows' keys.
    pub(super) fn row_key_ty(&self, r: usize) -> R<Ty> {
        if self.rows.borrow()[r].list.is_some() {
            let c = self.rows_over(r).ok_or(()).or_else(|_| not_built("rows made from a list not yet found"))?;
            return match self.kept.borrow()[c].ty.clone() {
                Ty::Vec(t) => Ok(*t),
                _ => not_built("rows made from a kept value that is no list"),
            };
        }
        let (input, key, env, index) = {
            let rb = self.rows.borrow();
            (rb[r].input, rb[r].key, rb[r].env.clone(), rb[r].index.clone())
        };
        let var = self.rows.borrow()[r].var.clone();
        let ev = self.row_event(r)?;
        let mut binds = Self::row_binds(r, &var, &index);
        binds[0].1 = ev.clone();
        let v = self.at(Moment::Arm { input, ev: ev.clone() }, || self.eval(key, &env.locals(binds)))?;
        self.ty_of(&v)
    }

    /// Where a row is made: put in its map at its key, with its given fields and what is
    /// kept of it as it starts.
    pub(super) fn make_row(&self, i: usize, ev: &V<'a>, code: &mut Vec<TokenStream>) -> R<()> {
        let rs: Vec<usize> = (0..self.rows.borrow().len()).filter(|&r| self.rows.borrow()[r].input == i).collect();
        for r in rs {
            if self.statics_on() {
                return not_built("a row made before any event");
            }
            let (key, env, var, index, template, only, keep) = {
                let rb = self.rows.borrow();
                (rb[r].key, rb[r].env.clone(), rb[r].var.clone(), rb[r].index.clone(), rb[r].template.clone(), rb[r].only, rb[r].keep)
            };
            let arm = Moment::Arm { input: i, ev: ev.clone() };
            // only the kinds the member is narrowed to make a row
            if let Some(p) = only {
                match self.fit(ev, p, &env)? {
                    Fit::No => continue,
                    Fit::Yes(_) => {}
                    Fit::Rust(..) => return not_built("rows made by some kinds of an input's events, in an arm of every kind"),
                }
            }
            let mut binds = Self::row_binds(r, &var, &index);
            binds[0].1 = ev.clone();
            // where the second part of the `for` gives nothing, no row is made
            let keep_cases = match keep {
                None => None,
                Some(c) => match self.at(arm.clone(), || self.eval(&c.list, &env.locals(binds.clone())))? {
                    V::List(l) if l.is_empty() => continue,
                    V::List(l) if l.len() == 1 => None,
                    V::Cases(cs) if cs.arms.iter().all(|(_, v)| matches!(v, V::List(l) if l.len() <= 1)) => Some(cs),
                    _ => return not_built("rows made where the second part of their `for` gives more than the member"),
                },
            };
            let outer = std::mem::take(code);
            let k = self.at(arm.clone(), || self.eval(key, &env.locals(binds)))?;
            let kty = self.ty_of(&k)?;
            let mut kt = self.to_rust(&k, &kty)?;
            // a key read from what is kept (which this event then steps) is taken first
            if mentions(&kt, "self") {
                let n = ident(index.as_deref().unwrap_or("key"));
                code.push(quote!(let #n = #kt;));
                kt = quote!(#n);
            }
            *self.made_key.borrow_mut() = Some(kt.clone());
            let mut fields = Vec::new();
            let given: Vec<String> = self.rows.borrow()[r].given.borrow().iter().map(|(n, _)| n.clone()).collect();
            let mut tys = Vec::new();
            for g in &given {
                let v = self.at(arm.clone(), || self.field(&template, g))?;
                let t = match self.ty_of(&v)? {
                    Ty::StrRef => Ty::Str,
                    t => t,
                };
                let x = self.to_rust(&v, &t)?;
                let id = ident(g);
                fields.push(if x.to_string() == id.to_string() { quote!(#id) } else { quote!(#id: #x) });
                tys.push((g.clone(), t));
            }
            *self.rows.borrow()[r].given.borrow_mut() = tys;
            // (a given field read only as the start of what the row keeps is not stored)
            let read = self.rows.borrow()[r].given_read.borrow().clone();
            let start = self.rows.borrow()[r].given_start.borrow().clone();
            fields.retain(|f| {
                let name = f.clone().into_iter().next().map(|t| t.to_string()).unwrap_or_default();
                !given.contains(&name) || read.contains(&name) || !start.contains(&name)
            });
            for k in self.row_kept(r) {
                let (id, ty, init, form) = {
                    let kb = self.kept.borrow();
                    (self.kept_ident(k), kb[k].ty.clone(), kb[k].init.clone(), kb[k].form.clone())
                };
                // (a start that reads what the row is given: worked out where it is made)
                let init = match form {
                    Form::Newest(e, env) if !init.known() => {
                        let prev = self.making_start.replace(Some((r, arm.clone())));
                        let v = self.at(Moment::Init, || self.eval(e, &env));
                        *self.making_start.borrow_mut() = prev;
                        v?
                    }
                    _ => init,
                };
                let x = self.to_rust(&init, &ty)?;
                fields.push(quote!(#id: #x));
            }
            let map = ident(&self.rows.borrow()[r].name);
            let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
            code.push(quote!(self.#map.insert(#kt, #st { #(#fields),* });));
            self.rows_written.borrow_mut().insert(self.rows.borrow()[r].name.clone());
            let made = std::mem::replace(code, outer);
            match keep_cases {
                None => code.extend(made),
                // made in the arms that give the member (`if !typed.is_empty() { … }`)
                Some(cs) => {
                    let arms = cs.arms.iter().map(|(p, v)| (strip_binding(p), if matches!(v, V::List(l) if l.is_empty()) { Vec::new() } else { made.clone() })).collect();
                    code.push(match_code(&cs.scrut, arms));
                }
            }
        }
        Ok(())
    }

    /// What is kept of each row of `r`, stored in the row.
    pub(super) fn row_kept(&self, r: usize) -> Vec<usize> {
        let ins: Vec<usize> = (0..self.inputs.borrow().len()).filter(|&i| self.inputs.borrow()[i].rows == Some(r)).collect();
        (0..self.kept.borrow().len())
            .filter(|&k| {
                let kb = self.kept.borrow();
                ins.contains(&kb[k].input) && !kb[k].derived && kb[k].folded.is_none() && !kb[k].drops
            })
            .collect()
    }

    /// The rows' items: `pub type Place = u64` where it is a key, each rows' struct.
    pub(super) fn rows_items(&self) -> R<Vec<TokenStream>> {
        let mut items = Vec::new();
        let n = self.rows.borrow().len();
        for r in 0..n {
            let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
            let mut fs = Vec::new();
            let (mut copy, mut eq) = (true, true);
            self.given_types(r)?;
            let given = self.rows.borrow()[r].given.borrow().clone();
            let read = self.rows.borrow()[r].given_read.borrow().clone();
            let start = self.rows.borrow()[r].given_start.borrow().clone();
            for (g, t) in &given {
                // (read only as the start of what the row keeps, where it is made: not stored)
                if start.contains(g) && !read.contains(g) {
                    continue;
                }
                let id = ident(g);
                let rt = self.rust_ty(t);
                copy &= self.copy(t);
                eq &= self.eq(t);
                fs.push(quote!(pub #id: #rt,));
            }
            for k in self.row_kept(r) {
                let id = self.kept_ident(k);
                let t = self.kept.borrow()[k].ty.clone();
                copy &= self.copy(&t);
                eq &= self.eq(&t);
                let rt = self.rust_ty(&t);
                fs.push(quote!(pub #id: #rt,));
            }
            let d = self.derives(copy, eq, false);
            let doc = if self.rows.borrow()[r].list.is_some() {
                format!("A row of `{}`: its key, what it is given, and what it keeps of its events.", self.rows.borrow()[r].name.replace('_', "."))
            } else {
                format!("A row of `{}` that can still change what is read.", self.rows.borrow()[r].name.replace('_', "."))
            };
            items.push(quote!(#[doc = #doc] #d pub struct #st { #(#fs)* }));
        }
        Ok(items)
    }
}
