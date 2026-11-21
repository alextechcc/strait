//! Lists as the language sees them (book sections 4 and 8): positions, `len`, ranges, parts
//! of a list, `in`, lists worked out a member at a time, and how a list meets a struct set.
//!
//! A list is the struct `{ len: 0 }` or `{ first, rest, len: rest.len + 1 }` (section 4). It is
//! kept as its members side by side (`ListV`), or, when it is worked out a member at a time,
//! as a `Gen` (an endless list, or a list that mentions itself). Where a list is checked
//! against a struct set, such as the library's `List` and `Finite`, it is seen as that struct:
//! its `first`, its `rest` and its `len`.

use super::eval::{err, unsupported, Ev, R};
use super::val::*;
use crate::value::{is_whole, rat, Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How many members of a list may be looked at to find one that is asked for, before the
/// compiler gives up ("Asking for something that is not there never ends", section 8).
pub const MAX_WALK: usize = 200_000;

pub fn empty_list() -> V {
    V::List(Rc::new(ListV {
        items: vec![],
        tail: None,
    }))
}

pub fn list_of(items: Vec<V>) -> V {
    V::List(Rc::new(ListV { items, tail: None }))
}

/// Whether this is a list value (one list, not a set of lists).
pub fn is_list_value(v: &V) -> bool {
    match v {
        // also a list whose rest is worked out a member at a time, or is a name being worked
        // out (the list itself, `xs: [1, ..xs]`)
        V::List(l) => {
            v.is_value()
                || l.tail.as_ref().is_some_and(|t| matches!(t, V::Gen(..)))
                || (l.tail.as_ref().is_some_and(|t| matches!(t, V::Lazy(_)))
                    && l.items.iter().all(|x| x.is_value()))
        }
        V::Gen(..) => true,
        _ => false,
    }
}

pub fn new_gen(kind: GenKind) -> Rc<Gen> {
    Rc::new(Gen {
        kind,
        memo: RefCell::new(Vec::new()),
        cursor: Cell::new(0),
        ended: Cell::new(false),
        busy: Cell::new(false),
    })
}

impl Ev {
    /// A list value, with a name of the file that is being worked out read now that it is
    /// done.
    fn settle_list(&mut self, v: &V) -> R<V> {
        match v {
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => Ok(x),
                None => Ok(v.clone()),
            },
            _ => Ok(v.clone()),
        }
    }

    /// The member at position `j`, or `None` when the list is known to end before it. An
    /// error when the list there is not known (a list that arrives while the program runs).
    pub fn list_at(&mut self, v: &V, j: usize, span: Span) -> R<Option<V>> {
        let mut v = self.settle_list(v)?;
        let mut j = j;
        // through the lists kept as members, without going one step deeper for each
        loop {
            let V::List(l) = &v else { break };
            if j < l.items.len() {
                return Ok(Some(l.items[j].clone()));
            }
            let Some(t) = l.tail.clone() else {
                return Ok(None);
            };
            if l.items.is_empty() {
                // a list that is only its own rest has no member
                let next = self.settle_list(&t)?;
                if matches!(&next, V::List(l2) if Rc::ptr_eq(l, l2)) {
                    return Ok(None);
                }
                v = next;
                continue;
            }
            j -= l.items.len();
            v = self.settle_list(&t)?;
        }
        match &v {
            V::Gen(g, off) => self.gen_member(g, off + j, span),
            V::Lazy(_) => err(
                "E-NEVER",
                span,
                "this list reads a member of itself before it is worked out",
            ),
            V::Never => {
                self.empty_needed::<()>(span, "this list has no value: its set is empty")?;
                Ok(None)
            }
            _ => unsupported(span, "a member of a list not known when compiling"),
        }
    }

    /// Whether the list ends, as far as the compiler sees from how it is written (section
    /// 10: in brackets, from Rust, or made by `for` from lists that end). `None` when it
    /// cannot see.
    pub fn list_ends(&mut self, v: &V) -> R<Option<bool>> {
        // a list whose rest is, after some members, the list itself (`xs: [1, ..xs]`) comes
        // back to where it was: it does not end
        let mut seen: Vec<usize> = Vec::new();
        let mut cur = v.clone();
        loop {
            let v = self.settle_list(&cur)?;
            match &v {
                V::List(l) => {
                    let p = Rc::as_ptr(l) as usize;
                    if seen.contains(&p) {
                        return Ok(Some(false));
                    }
                    seen.push(p);
                    match &l.tail {
                        None => return Ok(Some(true)),
                        Some(t) => cur = t.clone(),
                    }
                }
                V::Gen(g, _) => return self.gen_ends(g),
                V::Lazy(_) => return Ok(Some(false)),
                _ => return Ok(None),
            }
        }
    }

    fn gen_ends(&mut self, g: &Rc<Gen>) -> R<Option<bool>> {
        if g.ended.get() {
            return Ok(Some(true));
        }
        match &g.kind {
            GenKind::Count { .. } => Ok(Some(false)),
            GenKind::Of { list } => match &list.tail {
                None => Ok(Some(true)),
                Some(t) => {
                    let t = t.clone();
                    self.list_ends(&t)
                }
            },
            GenKind::For { f, source, .. } => {
                // a length that needs itself is no whole number: the list does not end
                if g.busy.get() {
                    return Ok(Some(false));
                }
                g.busy.set(true);
                let r = self.list_ends(source);
                g.busy.set(false);
                let r = r?;
                // members chosen from an endless list: the compiler cannot see whether as
                // many as asked for are there
                if r == Some(false) && f.get().clauses.len() > 1 {
                    return Ok(None);
                }
                if r == Some(false) && for_chooses(f.get()) {
                    return Ok(None);
                }
                Ok(r)
            }
        }
    }

    /// The member at position `k` of a list worked out a member at a time.
    pub fn gen_member(&mut self, g: &Rc<Gen>, k: usize, span: Span) -> R<Option<V>> {
        let mut steps = 0usize;
        loop {
            if let Some(x) = g.memo.borrow().get(k) {
                return Ok(Some(x.clone()));
            }
            if g.ended.get() {
                return Ok(None);
            }
            match &g.kind {
                GenKind::Of { list } => {
                    if k < list.items.len() {
                        return Ok(Some(list.items[k].clone()));
                    }
                    return match &list.tail {
                        None => Ok(None),
                        Some(t) => {
                            let t = t.clone();
                            self.list_at(&t, k - list.items.len(), span)
                        }
                    };
                }
                GenKind::Count { from } => {
                    let n = g.memo.borrow().len();
                    let x = self.arith(
                        ast::BinOp::Add,
                        from.clone(),
                        V::Val(Value::int(n as i64)),
                        span,
                    )?;
                    g.memo.borrow_mut().push(x);
                }
                GenKind::For { f, env, source } => {
                    if g.busy.get() {
                        return err(
                            "E-NEVER",
                            span,
                            "this member of the list needs itself: nothing is worked out from itself",
                        );
                    }
                    let j = g.cursor.get();
                    g.busy.set(true);
                    let x = self.list_at(source, j, span);
                    let x = match x {
                        Ok(x) => x,
                        Err(e) => {
                            g.busy.set(false);
                            return Err(e);
                        }
                    };
                    let Some(x) = x else {
                        g.busy.set(false);
                        g.ended.set(true);
                        continue;
                    };
                    let mut out = Vec::new();
                    let r = self.for_first_member(f.get(), env, x, &mut out);
                    g.busy.set(false);
                    r?;
                    g.cursor.set(j + 1);
                    g.memo.borrow_mut().extend(out);
                    steps += 1;
                    if steps > MAX_WALK {
                        return err(
                            "E-ENDLESS",
                            span,
                            "asking for this member walks the list without end: it may not be there",
                        );
                    }
                }
            }
        }
    }

    /// The whole list, when it ends and its members are worked out: its members in order.
    pub fn list_items(&mut self, v: &V, span: Span) -> R<Option<Vec<V>>> {
        let v = self.settle_list(v)?;
        match &v {
            V::List(l) => {
                let mut items = l.items.clone();
                match &l.tail {
                    None => Ok(Some(items)),
                    Some(t) => match self.list_items(t, span)? {
                        Some(more) => {
                            items.extend(more);
                            Ok(Some(items))
                        }
                        None => Ok(None),
                    },
                }
            }
            V::Gen(g, off) => {
                if self.gen_ends(g)? != Some(true) {
                    return Ok(None);
                }
                let mut k = *off;
                let mut out = Vec::new();
                while let Some(x) = self.gen_member(g, k, span)? {
                    out.push(x);
                    k += 1;
                }
                Ok(Some(out))
            }
            _ => Ok(None),
        }
    }

    /// The members of a list that must end (section 10: "need a list known to be Finite").
    pub fn finite_items(&mut self, v: &V, what: &str, span: Span) -> R<Vec<V>> {
        match self.list_ends(v)? {
            Some(false) => err(
                "E-NOT-FINITE",
                span,
                format!("{what} needs a list known to be `Finite`, and this one does not end"),
            ),
            _ => match self.list_items(v, span)? {
                Some(xs) => Ok(xs),
                None => unsupported(span, &format!("{what} of a list not known when compiling")),
            },
        }
    }

    // ------------------------------------------------------------------ the fields of a list

    /// `first`, `rest` and `len` of a list worked out a member at a time.
    pub fn gen_field(&mut self, g: &Rc<Gen>, off: usize, name: &str, span: Span) -> R<V> {
        match name {
            "first" => match self.gen_member(g, off, span)? {
                Some(x) => Ok(x),
                None => err("E-NO-FIELD", span, "the empty list has no `first`"),
            },
            "rest" => match self.gen_member(g, off, span)? {
                Some(_) => Ok(V::Gen(g.clone(), off + 1)),
                None => err("E-NO-FIELD", span, "the empty list has no `rest`"),
            },
            "len" => self.list_len(&V::Gen(g.clone(), off), span),
            _ => match self.library_list_field(&V::Gen(g.clone(), off), name, span)? {
                Some(v) => Ok(v),
                None => err(
                    "E-NO-FIELD",
                    span,
                    format!("nothing says this value has a field `{name}`"),
                ),
            },
        }
    }

    /// `len`: a whole number for a list that ends. A list that does not end has no whole
    /// number for its `len` (it would be one more than itself), so its `len` is empty
    /// (section 8).
    pub fn list_len(&mut self, v: &V, span: Span) -> R<V> {
        match self.list_ends(v)? {
            Some(false) => {
                self.empty_needed::<()>(
                    span,
                    "this list does not end, so its `len` is no whole number",
                )?;
                Ok(V::Never)
            }
            Some(true) => {
                let n = self.list_count(v, span)?;
                Ok(V::Val(Value::int(n as i64)))
            }
            None => match v {
                V::List(l) => {
                    let tl = l.tail.clone().unwrap();
                    let tlen = self.get_field(tl, "len", span)?;
                    self.arith(
                        ast::BinOp::Add,
                        tlen,
                        V::Val(Value::int(l.items.len() as i64)),
                        span,
                    )
                }
                _ => unsupported(span, "the `len` of this list"),
            },
        }
    }

    /// How many members a list that ends has, without copying them.
    pub fn list_count(&mut self, v: &V, span: Span) -> R<usize> {
        let v = self.settle_list(v)?;
        match &v {
            V::List(l) => {
                let more = match &l.tail {
                    None => 0,
                    Some(t) => self.list_count(t, span)?,
                };
                Ok(l.items.len() + more)
            }
            V::Gen(g, off) => match &g.kind {
                GenKind::Of { list } => {
                    let n = list.items.len();
                    match &list.tail {
                        None => Ok(n.saturating_sub(*off)),
                        Some(t) => {
                            let t = t.clone();
                            if *off <= n {
                                Ok(n - off + self.list_count(&t, span)?)
                            } else {
                                let rest = self.slice(
                                    t,
                                    Some(V::Val(Value::int((off - n) as i64))),
                                    None,
                                    span,
                                )?;
                                self.list_count(&rest, span)
                            }
                        }
                    }
                }
                _ => {
                    let mut k = *off;
                    while self.gen_member(g, k, span)?.is_some() {
                        k += 1;
                    }
                    Ok(k - off)
                }
            },
            _ => Ok(0),
        }
    }

    /// The view of a list kept as members, one per list value: so the list seen from each
    /// position is the same value each time it is asked for (and its fields are kept).
    pub fn of_gen(&mut self, l: &Rc<ListV>) -> Rc<Gen> {
        let k = Rc::as_ptr(l) as usize;
        if let Some((_, g)) = self.of_gens.get(&k) {
            return g.clone();
        }
        let g = new_gen(GenKind::Of { list: l.clone() });
        self.of_gens.insert(k, (l.clone(), g.clone()));
        g
    }

    /// A list seen as the struct it is (section 4): `{ len: 0 }`, or its `first`, `rest` and
    /// `len`. Used where a list is checked against a struct set.
    pub fn list_as_struct(&mut self, v: &V, span: Span) -> R<Rc<StructV>> {
        let first = self.list_at(v, 0, span)?;
        let mut pieces = Vec::new();
        self.lenient += 1;
        let len = self.list_len(v, span);
        self.lenient -= 1;
        let len = len?;
        if let Some(x) = first {
            pieces.push(Piece::Given {
                name: "first".into(),
                val: x,
            });
            // the rest is a view of the same members, one position on: nothing is copied
            let rest = match v {
                V::List(l) => V::Gen(self.of_gen(l), 1),
                V::Gen(g, off) => V::Gen(g.clone(), off + 1),
                _ => self.get_field(v.clone(), "rest", span)?,
            };
            pieces.push(Piece::Given {
                name: "rest".into(),
                val: rest,
            });
        }
        pieces.push(Piece::Given {
            name: "len".into(),
            val: len,
        });
        Ok(StructV::new(pieces, None))
    }

    // ------------------------------------------------------------------ positions and parts

    /// A whole number from 0 on, known when compiling.
    fn known_position(&mut self, v: &V, span: Span) -> R<Option<usize>> {
        match v {
            V::Val(Value::Num(r)) if is_whole(r) => {
                if num_traits::Signed::is_negative(r) {
                    return err("E-NO-FIELD", span, "a position counts from 0");
                }
                Ok(Some(
                    num_traits::ToPrimitive::to_usize(r.numer()).unwrap_or(usize::MAX),
                ))
            }
            V::Val(_) => err("E-NO-FIELD", span, "a position is a whole number"),
            _ => Ok(None),
        }
    }

    /// `xs[i]` with `i` not known when compiling: a step left for run time, choosing among
    /// the positions the list is known to have. `i` must be known to be one of them.
    pub fn index_unknown(&mut self, b: V, i: V, span: Span) -> R<V> {
        let Some(items) = self.list_items(&b, span)? else {
            return unsupported(
                span,
                "a position not known when compiling, in a list whose length is not known",
            );
        };
        let n = items.len() as i64;
        let ok = V::inter(vec![V::Ty(crate::value::range(
            Some(rat(0)),
            Some(rat(n - 1)),
            true,
        ))]);
        if n == 0 || self.fits(&i, &ok, span)? != Fit::Yes {
            return err(
                "E-NO-FIELD",
                span,
                "the list is not known to have a member at this position (narrow it with a `match`)",
            );
        }
        let mut acc = items[(n - 1) as usize].clone();
        for k in (0..n - 1).rev() {
            let c = self.compare(ast::Compare::Eq, i.clone(), V::Val(Value::int(k)), span)?;
            acc = match c.bool_val() {
                Some(true) => items[k as usize].clone(),
                Some(false) => acc,
                None => match self.term_of(&c) {
                    Some(t) => self.choice(t, items[k as usize].clone(), acc),
                    None => return unsupported(span, "this position"),
                },
            };
        }
        Ok(acc)
    }

    /// `xs[from..to]`, `xs[..to]`, `xs[from..]`: the part of the list at those positions.
    pub fn slice(&mut self, b: V, from: Option<V>, to: Option<V>, span: Span) -> R<V> {
        let a = match from {
            Some(f) => {
                let f = self.need(f, span)?;
                match self.known_position(&f, span)? {
                    Some(k) => k,
                    None => {
                        return unsupported(
                            span,
                            "a part of a list at positions not known when compiling",
                        )
                    }
                }
            }
            None => 0,
        };
        let mut cur = b;
        for _ in 0..a {
            cur = match self.get_field(cur, "rest", span) {
                Err(e) if e.code == "E-NO-FIELD" => {
                    return err(
                        "E-NO-FIELD",
                        span,
                        "the list is not known to have these positions",
                    )
                }
                other => other?,
            };
        }
        let Some(to) = to else { return Ok(cur) };
        let to = self.need(to, span)?;
        let Some(z) = self.known_position(&to, span)? else {
            return unsupported(
                span,
                "a part of a list at positions not known when compiling",
            );
        };
        let mut items = Vec::new();
        for k in 0..z.saturating_sub(a) {
            match self.list_at(&cur, k, span)? {
                Some(x) => items.push(x),
                None => {
                    return err(
                        "E-NO-FIELD",
                        span,
                        "the list is not known to have these positions",
                    )
                }
            }
        }
        Ok(list_of(items))
    }

    /// `from..to` (the numbers from `from`, one at a time, stopping before `to`) and
    /// `from..` (without end).
    pub fn range(&mut self, from: V, to: Option<V>, span: Span) -> R<V> {
        let from = self.need(from, span)?;
        let V::Val(Value::Num(a)) = &from else {
            return unsupported(
                span,
                "a range whose start is not a number known when compiling",
            );
        };
        let Some(to) = to else {
            return Ok(V::Gen(new_gen(GenKind::Count { from: from.clone() }), 0));
        };
        let to = self.need(to, span)?;
        let V::Val(Value::Num(z)) = &to else {
            return unsupported(
                span,
                "a range whose end is not a number known when compiling",
            );
        };
        let mut items = Vec::new();
        let mut x: Rat = a.clone();
        while &x < z {
            items.push(V::Val(Value::Num(x.clone())));
            x += rat(1);
            if items.len() > 10_000_000 {
                return err("E-DEPTH", span, "this range is too long to keep");
            }
        }
        Ok(list_of(items))
    }

    /// `in xs`: every member of the list (section 8). A set is never listed out: it is the
    /// union of the members of a list that ends.
    pub fn members_in(&mut self, v: V, span: Span) -> R<V> {
        let v = self.settle_list(&v)?;
        match &v {
            V::List(_) | V::Gen(..) => match self.list_ends(&v)? {
                Some(false) => Ok(V::Members(Rc::new(v.clone()))),
                _ => match self.list_items(&v, span)? {
                    Some(xs) => Ok(V::Listed(Rc::new(ListedV {
                        list: v.clone(),
                        members: V::union(xs),
                    }))),
                    None => unsupported(span, "`in` on a list whose members are not all known"),
                },
            },
            // a list that arrives from Rust, and ends: its members, a set that can be listed
            V::Res(_, set) if self.res_member_set(set).is_some() => {
                let members = self.res_member_set(set).unwrap();
                Ok(V::Listed(Rc::new(ListedV {
                    list: v.clone(),
                    members,
                })))
            }
            V::Lazy(_) => err(
                "E-NEVER",
                span,
                "`in` needs a list, and this one mentions itself",
            ),
            V::Never => self.empty_needed(span, "`in` needs a list, and this set is empty"),
            _ => unsupported(
                span,
                "`in` on something that is not a list of known members",
            ),
        }
    }

    /// What a list that does not end is, for the step-by-step check: its cycle (a list
    /// whose rest is itself) or the list worked out a member at a time behind it.
    fn endless_root(&mut self, v: &V) -> R<Option<usize>> {
        let mut cur = self.settle_list(v)?;
        for _ in 0..64 {
            match &cur {
                // a view of a list kept as members: that list
                V::Gen(g, off) if matches!(g.kind, GenKind::Of { .. }) => {
                    let GenKind::Of { list } = &g.kind else { unreachable!() };
                    let mut x = V::List(list.clone());
                    for _ in 0..*off {
                        x = self.get_field(x, "rest", Span::call_site())?;
                    }
                    cur = self.settle_list(&x)?;
                    if matches!(&cur, V::Gen(..)) {
                        continue;
                    }
                }
                V::Gen(g, _) => return Ok(Some(Rc::as_ptr(g) as usize)),
                V::List(l) if l.items.is_empty() => match &l.tail {
                    Some(t) => {
                        let t = t.clone();
                        let next = self.settle_list(&t)?;
                        if let V::List(l2) = &next {
                            if Rc::ptr_eq(l, l2) {
                                return Ok(Some(Rc::as_ptr(l) as usize));
                            }
                        }
                        cur = next;
                    }
                    None => return Ok(None),
                },
                V::List(l) => return Ok(Some(Rc::as_ptr(l) as usize)),
                _ => return Ok(None),
            }
        }
        Ok(None)
    }

    /// Every member a list that does not end may have, as how it is written says: the
    /// members written, a count's numbers, and anything for members worked out from
    /// others.
    pub fn endless_members(&mut self, v: &V) -> R<V> {
        let mut seen: Vec<usize> = Vec::new();
        let mut alts = Vec::new();
        let mut cur = v.clone();
        loop {
            let x = self.settle_list(&cur)?;
            match &x {
                V::List(l) => {
                    let p = Rc::as_ptr(l) as usize;
                    if seen.contains(&p) {
                        break;
                    }
                    seen.push(p);
                    alts.extend(l.items.iter().map(|i| self.top_ref(i.clone())));
                    match &l.tail {
                        Some(t) => cur = t.clone(),
                        None => break,
                    }
                }
                V::Gen(g, off) => {
                    match &g.kind {
                        GenKind::Count { from: V::Val(Value::Num(a)) } => {
                            let n = a + crate::value::rat(*off as i64);
                            alts.push(V::Ty(crate::value::range(Some(n), None, is_whole(a))));
                        }
                        GenKind::Of { list } => {
                            let list = list.clone();
                            alts.extend(list.items.iter().skip(*off).map(|i| self.top_ref(i.clone())));
                            match &list.tail {
                                Some(t) => {
                                    cur = t.clone();
                                    continue;
                                }
                                None => break,
                            }
                        }
                        _ => alts.push(V::Any),
                    }
                    break;
                }
                _ => {
                    alts.push(V::Any);
                    break;
                }
            }
        }
        Ok(V::union(alts))
    }

    // ------------------------------------------------------------------ sets that can be listed

    /// The members of a set made with `in` from a list that ends, each once, in the order
    /// they first come in the list (section 8). For a list not known when compiling, a list
    /// of its distinct members worked out as the program runs.
    pub fn listed_members(&mut self, l: &ListedV, span: Span) -> R<V> {
        if let V::Res(t, set) = &l.list {
            let member = self.res_member_set(set).unwrap_or(V::Any);
            let d = self.to_desc(&V::ListSet(Rc::new(ListSetV {
                source: V::Any,
                member: member.clone(),
                source_name: None,
            })));
            let t1 = self.cx.term(
                crate::cx::Term::Prim(
                    crate::cx::Op::List(crate::value::ListOp::Distinct),
                    vec![*t],
                ),
                d,
            );
            let source = match self.by_name.get("Finite").copied() {
                Some(i) => {
                    let v = self.name_value(i)?;
                    self.top_ref(v)
                }
                None => V::Any,
            };
            return Ok(V::Res(
                t1,
                Rc::new(V::ListSet(Rc::new(ListSetV {
                    source,
                    member,
                    source_name: Some("Finite".into()),
                }))),
            ));
        }
        let items = self.list_items(&l.list, span)?.unwrap_or_default();
        let mut out: Vec<V> = Vec::new();
        for x in items {
            let mut seen = false;
            for y in &out {
                match self.known_same(&x, y, span)? {
                    Some(true) => {
                        seen = true;
                        break;
                    }
                    Some(false) => {}
                    None => {
                        return unsupported(
                            span,
                            "listing a set whose members are not known when compiling to be the same or not",
                        )
                    }
                }
            }
            if !seen {
                out.push(x);
            }
        }
        Ok(list_of(out))
    }

    /// Whether `v` is in a set made with `in` from a list not known when compiling: a
    /// run-time test.
    pub fn fits_listed_res(&mut self, v: &V, l: &ListedV, span: Span) -> R<Fit> {
        let V::Res(t, _) = &l.list else {
            let m = l.members.clone();
            return self.fits(v, &m, span);
        };
        let m = l.members.clone();
        let f = self.fits(v, &m, span)?;
        if f == Fit::No {
            return Ok(Fit::No);
        }
        let Some(x) = self.term_of(v) else {
            return Ok(Fit::Partly);
        };
        let b = self.cx.d_bool.clone();
        let c = self.cx.term(
            crate::cx::Term::Prim(
                crate::cx::Op::List(crate::value::ListOp::Contains),
                vec![*t, x],
            ),
            b,
        );
        Ok(Fit::Test(c))
    }

    // ------------------------------------------------------------------ lists and sets

    /// A list shape (`[p, ..more]`, from a pattern) within a set of lists made by `for` from
    /// a set: each member written is in the member set, and the rest is again such a list.
    /// `None` when `s` is not such a set.
    pub fn meet_listset_shape(&mut self, s: &V, shape: &ListV, span: Span) -> R<Option<V>> {
        let ls = match s {
            V::ListSet(ls) => ls.clone(),
            V::Inter(ps) => match ps.iter().find_map(|p| match p {
                V::ListSet(ls) => Some(ls.clone()),
                _ => None,
            }) {
                Some(ls) => ls,
                None => return Ok(None),
            },
            _ => return Ok(None),
        };
        let mut items = Vec::new();
        for it in &shape.items {
            items.push(self.meet(it.clone(), ls.member.clone(), span)?);
        }
        let tail = match &shape.tail {
            None => None,
            Some(t) => Some(self.meet(t.clone(), V::ListSet(ls.clone()), span)?),
        };
        Ok(Some(V::List(Rc::new(ListV { items, tail }))))
    }

    /// Whether a value is in `in xs` for a list that does not end: the list is walked until
    /// the value is found (section 8). When it is not there the walk never ends; the
    /// compiler gives up after `MAX_WALK` members.
    pub fn fits_members(&mut self, v: &V, l: &V, span: Span) -> R<Fit> {
        if !matches!(v, V::Val(_)) {
            return unsupported(
                span,
                "asking whether a value not known is in a list that does not end",
            );
        }
        for k in 0..MAX_WALK {
            let Some(m) = self.list_at(l, k, span)? else {
                return Ok(Fit::No);
            };
            match self.fits(v, &m, span)? {
                Fit::Yes => return Ok(Fit::Yes),
                Fit::No => {}
                _ => {
                    return unsupported(
                        span,
                        "a member not known when compiling, in a list that does not end",
                    )
                }
            }
        }
        err(
            "E-ENDLESS",
            span,
            "asking whether this value is in a list that does not end walks it without end: it may not be there",
        )
    }

    /// Whether a list value fits a set, where the set is one this module knows how to ask:
    /// a set of lists made by `for` from a set, a struct set (the list seen as its struct),
    /// or a list shape when the value is worked out a member at a time. `None` otherwise.
    pub fn fits_list_forms(&mut self, v: &V, s: &V, span: Span) -> R<Option<Fit>> {
        let vl = is_list_value(v);
        match s {
            V::ListSet(ls) => {
                if !vl {
                    return Ok(None);
                }
                let f = self.fits(v, &ls.source, span)?;
                if f == Fit::No {
                    return Ok(Some(Fit::No));
                }
                let m = match self.list_items(v, span)? {
                    Some(xs) => {
                        let mut acc = Fit::Yes;
                        for x in xs {
                            let r = self.fits(&x, &ls.member, span)?;
                            acc = self.fit_and(acc, r);
                            if acc == Fit::No {
                                break;
                            }
                        }
                        acc
                    }
                    None if matches!(ls.member, V::Any) => Fit::Yes,
                    None => Fit::Partly,
                };
                return Ok(Some(self.fit_and(f, m)));
            }
            V::Struct(set) if vl => {
                // a list worked out a member at a time is asked step by step: when the same
                // list is asked again (one position on) about the same set, the question
                // already being asked is taken to hold (section 8)
                // a list that does not end cannot be checked member by member (section 8): it
                // is checked with its first member standing for every member, as how it is
                // written says they are, so the same question comes back one position on
                let endless = self.list_ends(v)? == Some(false);
                let key = match self.endless_root(v)? {
                    Some(r) if endless => Some((r, set.lit_keys())),
                    _ => None,
                };
                if let Some(k) = &key {
                    if self.assuming.contains(k) {
                        return Ok(Some(Fit::Yes));
                    }
                    self.assuming.push(k.clone());
                }
                let ck = match v {
                    V::List(l) if key.is_none() => {
                        Some((Rc::as_ptr(l) as usize, 0, set.lit_keys()))
                    }
                    V::Gen(g, off) if key.is_none() => {
                        Some((Rc::as_ptr(g) as usize, *off, set.lit_keys()))
                    }
                    _ => None,
                };
                if let Some(ck) = &ck {
                    if let Some((_, f)) = self.list_fits.get(ck) {
                        return Ok(Some(*f));
                    }
                }
                // the list as a struct: its own fields, and those every list has from the
                // library's `List`
                let view = match self.list_written_view(v, span) {
                    Ok(Some(w)) => Ok(w),
                    Ok(None) => self.list_as_struct(v, span),
                    Err(e) => Err(e),
                };
                let view = match (view, endless) {
                    (Ok(w), true) => match self.endless_members(v) {
                        Ok(m) => {
                            let pieces = w
                                .pieces
                                .iter()
                                .map(|p| match p {
                                    Piece::Given { name, .. } if name == "first" => Piece::Given {
                                        name: "first".into(),
                                        val: m.clone(),
                                    },
                                    other => other.clone(),
                                })
                                .collect();
                            Ok(StructV::new(pieces, None))
                        }
                        Err(e) => Err(e),
                    },
                    (other, _) => other,
                };
                let r = view.and_then(|view| self.fits(&V::Struct(view), s, span));
                if key.is_some() {
                    self.assuming.pop();
                }
                let r = r?;
                if let Some(ck) = ck {
                    self.list_fits.insert(ck, (v.clone(), r));
                }
                return Ok(Some(r));
            }
            V::List(shape)
                if matches!(v, V::Gen(..))
                    || (matches!(v, V::List(_)) && self.list_ends(v)? == Some(false)) =>
            {
                let endless = self.list_ends(v)? == Some(false);
                // every member of a list that does not end, as how it is written says
                let members = if endless {
                    Some(self.endless_members(v)?)
                } else {
                    None
                };
                let mut acc = Fit::Yes;
                for (i, want) in shape.items.iter().enumerate() {
                    let Some(x) = self.list_at(v, i, span)? else {
                        return Ok(Some(Fit::No));
                    };
                    let x = members.clone().unwrap_or(x);
                    let r = self.fits(&x, want, span)?;
                    acc = self.fit_and(acc, r);
                    if acc == Fit::No {
                        return Ok(Some(acc));
                    }
                }
                let mut rest = v.clone();
                for _ in 0..shape.items.len() {
                    rest = self.get_field(rest, "rest", span)?;
                }
                let root = self.endless_root(v)?.unwrap_or(0);
                let key = (root, vec![Rc::as_ptr(shape) as usize]);
                let r = match &shape.tail {
                    None => match self.list_ends(&rest)? {
                        Some(false) => Fit::No,
                        _ => match self.list_at(&rest, 0, span)? {
                            Some(_) => Fit::No,
                            None => Fit::Yes,
                        },
                    },
                    // asked step by step: the same list asked again about the same shape is
                    // taken to hold (section 8)
                    Some(_) if endless && self.assuming.contains(&key) => Fit::Yes,
                    Some(t) => {
                        self.assuming.push(key);
                        let r = self.fits(&rest, t, span);
                        self.assuming.pop();
                        r?
                    }
                };
                return Ok(Some(self.fit_and(acc, r)));
            }
            V::Rec(fs) if matches!(v, V::Gen(..)) => {
                let mut acc = Fit::Yes;
                for (f, want) in fs.iter() {
                    let x = match self.get_field(v.clone(), f, span) {
                        Ok(x) => x,
                        Err(e) if e.code == "E-NO-FIELD" => return Ok(Some(Fit::No)),
                        Err(e) => return Err(e),
                    };
                    let r = self.fits(&x, want, span)?;
                    acc = self.fit_and(acc, r);
                }
                return Ok(Some(acc));
            }
            _ => {}
        }
        if matches!(v, V::Gen(..)) {
            // a list is not a number, a text or a tag
            if matches!(s, V::Val(_) | V::Ty(_) | V::Cmp(..)) {
                return Ok(Some(Fit::No));
            }
        }
        Ok(None)
    }

    /// `&` where one side is a list value and the other a set of lists this module asks
    /// (`fits_list_forms`): the list when it fits, nothing when it does not.
    pub fn meet_list_forms(&mut self, a: &V, b: &V, span: Span) -> R<Option<V>> {
        let (v, s) = if is_list_value(a) && !is_list_value(b) {
            (a, b)
        } else if is_list_value(b) && !is_list_value(a) {
            (b, a)
        } else if matches!(a, V::Gen(..)) || matches!(b, V::Gen(..)) {
            // two lists, one worked out a member at a time: the same list when they agree
            if let (Some(x), Some(y)) = (self.list_items(a, span)?, self.list_items(b, span)?) {
                return Ok(Some(self.meet(list_of(x), list_of(y), span)?));
            }
            return unsupported(span, "`&` of two lists that do not end");
        } else {
            return Ok(None);
        };
        // a list value and a set of lists written with `&` (`[Int32 for _ in Finite] &
        // { len: <= 4 }`): the list when it fits every part
        if let V::Inter(ps) = s {
            if ps.iter().any(|p| matches!(p, V::ListSet(_) | V::Struct(_))) {
                let f = self.fits(v, s, span)?;
                return Ok(Some(match f {
                    Fit::Yes | Fit::Partly => v.clone(),
                    Fit::No => V::Never,
                    Fit::Test(c) => super::eval::guard(c, v.clone()),
                }));
            }
        }
        if !matches!(s, V::ListSet(_) | V::Struct(_)) && !matches!(v, V::Gen(..)) {
            return Ok(None);
        }
        if matches!(
            s,
            V::Union(_) | V::Inter(_) | V::Any | V::Never | V::Lazy(_)
        ) {
            return Ok(None);
        }
        let Some(f) = self.fits_list_forms(v, s, span)? else {
            return Ok(None);
        };
        Ok(Some(match f {
            Fit::Yes | Fit::Partly => v.clone(),
            Fit::No => V::Never,
            Fit::Test(c) => super::eval::guard(c, v.clone()),
        }))
    }
}

/// Whether a `for` may leave members out: a pattern that is not only a name or `_`, or a
/// condition.
fn for_chooses(f: &ast::For) -> bool {
    f.clauses.iter().any(|c| match c {
        ast::Clause::Walk { pattern, .. } => !matches!(
            pattern.kind,
            ast::PatternKind::Name(_) | ast::PatternKind::Any
        ),
        ast::Clause::Condition(_) => true,
    })
}

