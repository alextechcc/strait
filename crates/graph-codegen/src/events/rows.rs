//! Things made while running (the README's rules R1–R4; targets `events/todos.rs`,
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

use super::*;

/// A list of things made while running.
pub(super) struct RowsOf<'a> {
    /// The input whose events make the rows, and the name its member is given (`a`).
    pub(super) input: usize,
    var: String,
    key: &'a ast::Expr,
    /// The `for` that makes them.
    pub(super) made_by: &'a ast::Expr,
    /// The row as a thing: its given fields read from the row being looked at.
    pub(super) template: Rc<Obj<'a>>,
    /// The names of the fields the row is given (`title`), with their types.
    pub(super) given: RefCell<Vec<(String, Ty)>>,
    /// What is kept of it: `todos_rows`.
    pub(super) name: String,
    /// The struct of a row: `Row`.
    pub(super) ty_name: String,
    env: Env<'a>,
}

impl<'a> L<'a> {
    /// The rows a `for` written at field `f` of `o` makes, registered once: a `for` over an
    /// input, oldest first, whose member is a pair of a key and a thing made with `id[…]`.
    pub(super) fn rows_in(&self, o: &Rc<Obj<'a>>, f: &str, e: &'a ast::Expr, env: &Env<'a>) -> Option<usize> {
        let ast::ExprKind::ListFor(lf) = &e.kind else { return None };
        if lf.fields || lf.clauses.len() != 1 {
            return None;
        }
        let c = &lf.clauses[0];
        let ast::PatternKind::Name(var) = &c.pattern.kind else { return None };
        let ast::ExprKind::Field { base, name } = &c.list.kind else { return None };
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
        let menv = env.locals(vec![(var.name.clone(), V::Row(r))]);
        let path = o.path.clone();
        let mut named = o.named.clone();
        if let Some(last) = named.last_mut() {
            *last = true;
        }
        let made = self.make_obj(row, &menv, path, named).ok()?;
        let template = Rc::new(Obj { pieces: made.pieces.clone(), path: made.path.clone(), named: made.named.clone(), own_id: true, memo: RefCell::new(HashMap::new()) });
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
        self.rows.borrow_mut().push(RowsOf { input, var: var.name.clone(), key, made_by: e, template, given: RefCell::new(given), name, ty_name, env });
        Some(r)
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
        matches!(self.moment(), Moment::Arm { input, .. } if input == self.rows.borrow()[r].input)
    }

    /// A field the row is given, read outside the moment it is made: the row's own.
    pub(super) fn row_given(&self, o: &Rc<Obj<'a>>, name: &str) -> Option<R<V<'a>>> {
        let r = self.rows_of_template(o)?;
        if self.making(r) {
            return None;
        }
        let ty = self.rows.borrow()[r].given.borrow().iter().find(|(n, _)| n == name).map(|(_, t)| t.clone())?;
        let id = ident(name);
        Some(Ok(V::place(quote!(row.#id), ty)))
    }

    /// The member of the rows' `for` (`a`), where the row is made: the event.
    pub(super) fn row_member(&self, r: usize) -> R<V<'a>> {
        match self.moment() {
            Moment::Arm { input, ev } if input == self.rows.borrow()[r].input => Ok(ev),
            _ => not_built("the member a row is made from, read where no row is made"),
        }
    }

    /// The type of the rows' keys.
    pub(super) fn row_key_ty(&self, r: usize) -> R<Ty> {
        let (input, key, env) = {
            let rb = self.rows.borrow();
            (rb[r].input, rb[r].key, rb[r].env.clone())
        };
        let ev_ty = self.member_ty(input)?;
        let var = self.rows.borrow()[r].var.clone();
        let ev = V::ev(quote!(e), ev_ty);
        let v = self.at(Moment::Arm { input, ev: ev.clone() }, || self.eval(key, &env.locals(vec![(var, ev)])))?;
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
            let (key, env, var, template) = {
                let rb = self.rows.borrow();
                (rb[r].key, rb[r].env.clone(), rb[r].var.clone(), rb[r].template.clone())
            };
            let arm = Moment::Arm { input: i, ev: ev.clone() };
            let k = self.at(arm.clone(), || self.eval(key, &env.locals(vec![(var, ev.clone())])))?;
            let kty = self.ty_of(&k)?;
            let kt = self.to_rust(&k, &kty)?;
            let mut fields = Vec::new();
            let given: Vec<String> = self.rows.borrow()[r].given.borrow().iter().map(|(n, _)| n.clone()).collect();
            let mut tys = Vec::new();
            for g in &given {
                let v = self.at(arm.clone(), || self.field(&template, g))?;
                let t = self.ty_of(&v)?;
                let x = self.to_rust(&v, &t)?;
                let id = ident(g);
                fields.push(if x.to_string() == id.to_string() { quote!(#id) } else { quote!(#id: #x) });
                tys.push((g.clone(), t));
            }
            *self.rows.borrow()[r].given.borrow_mut() = tys;
            for k in self.row_kept(r) {
                let (id, ty, init) = {
                    let kb = self.kept.borrow();
                    (self.kept_ident(k), kb[k].ty.clone(), kb[k].init.clone())
                };
                let x = self.to_rust(&init, &ty)?;
                fields.push(quote!(#id: #x));
            }
            let map = ident(&self.rows.borrow()[r].name);
            let st = format_ident!("{}", self.rows.borrow()[r].ty_name);
            code.push(quote!(self.#map.insert(#kt, #st { #(#fields),* });));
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
            let given = self.rows.borrow()[r].given.borrow().clone();
            for (g, t) in &given {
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
            let doc = format!("A row of `{}` that can still change what is read.", self.rows.borrow()[r].name.replace('_', "."));
            items.push(quote!(#[doc = #doc] #d pub struct #st { #(#fs)* }));
        }
        Ok(items)
    }
}
