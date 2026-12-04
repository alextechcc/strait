//! Lists as the language sees them (book sections 4 and 8): positions, `len`, ranges, parts
//! of a list, `in`, lists worked out a member at a time, and how a list meets a struct set.
//!
//! A list is the struct `{ len: 0 }` or `{ first, rest, len: rest.len + 1 }` (section 4). It is
//! kept as its members side by side (`ListV`), or, when it is worked out a member at a time,
//! as a `Gen` (a list that reads itself by position, section 8). Every list ends (section 8:
//! a name that mentions itself holds only what is built in finitely many steps): a list
//! whose rest comes back to itself has no value. Where a list is checked
//! against a struct set, such as the library's `List`, it is seen as that struct:
//! its `first`, its `rest` and its `len`.

use super::eval::{err, unsupported, Ev, R};
use super::val::*;
use crate::value::{is_whole, rat, Rat, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A read that needs the end of a list described with no end (`0..`, `[n * n for n in 0..]`)
/// has no answer (section 8: every read ends, and everything kept ends).
pub fn endless<T>(span: Span) -> R<T> {
    err(
        "E-NO-END",
        span,
        "this list has no end, and this reads to its end, so it has no answer: take a part first, `xs[..n]` (every read ends)",
    )
}

/// The same, for a field that reads to the end (`len`, `sum`, `sorted`, …).
pub fn endless_field<T>(name: &str, span: Span) -> R<T> {
    Err(super::Error::new(
        "E-NO-END",
        span,
        format!("`{name}` reads to the end of a list, and this list has no end"),
    )
    .with_because("every read ends (section 8)")
    .with_help(format!("take a part first: `xs[..n].{name}`")))
}

pub fn empty_list() -> V {
    V::List(Rc::new(ListV {
        items: vec![],
        tail: None, known: Default::default(),
    }))
}

pub fn list_of(items: Vec<V>) -> V {
    V::List(Rc::new(ListV { items, tail: None, known: Default::default() }))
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

/// Whether two list values are the same value where they are kept: one list, or one view
/// of it at one position.
fn same_list(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::List(x), V::List(y)) => Rc::ptr_eq(x, y),
        (V::Gen(x, i), V::Gen(y, j)) => Rc::ptr_eq(x, y) && i == j,
        _ => false,
    }
}

/// The shortest list whose `rest` is a view of it rather than a copy (`list_rest`).
const VIEW_REST_MIN: usize = 16;

pub fn new_gen(kind: GenKind) -> Rc<Gen> {
    Rc::new(Gen {
        kind,
        memo: RefCell::new(Vec::new()),
        cursor: Cell::new(0),
        ended: Cell::new(false),
        busy: Cell::new(false),
        read_log: Cell::new(false),
        within: RefCell::new(None),
    })
}

impl Ev {
    /// A list value, with a name of the file that is being worked out read now that it is
    /// done.
    pub(crate) fn settle_list(&mut self, v: &V) -> R<V> {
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
            _ => unsupported(span, "a member of a list that is a set of many lists"),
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
            GenKind::Of { list } => match &list.tail {
                None => Ok(Some(true)),
                Some(t) => {
                    let t = t.clone();
                    self.list_ends(&t)
                }
            },
            GenKind::Count { to, .. } => Ok(Some(to.is_some())),
            GenKind::Chars(_) => Ok(Some(true)),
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
        loop {
            if let Some(x) = g.memo.borrow().get(k) {
                if g.read_log.get() {
                    self.vol_read();
                }
                return Ok(Some(x.clone()));
            }
            if g.ended.get() {
                if g.read_log.get() {
                    self.vol_read();
                }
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
                GenKind::Chars(c) => return Ok(c.char_at(k).map(super::texts::char_text)),
                GenKind::Count { from, to } => {
                    let x = from.clone() + rat(k as i64);
                    if to.as_ref().is_some_and(|t| &x >= t) {
                        return Ok(None);
                    }
                    return Ok(Some(V::Val(Value::Num(std::rc::Rc::new(x)))));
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
                    self.vol_push();
                    let x = self.list_at(source, j, span);
                    let x = match x {
                        Ok(x) => x,
                        Err(e) => {
                            g.busy.set(false);
                            if self.vol_pop() {
                                g.read_log.set(true);
                            }
                            return Err(e);
                        }
                    };
                    let Some(x) = x else {
                        g.busy.set(false);
                        if self.vol_pop() {
                            g.read_log.set(true);
                        }
                        g.ended.set(true);
                        continue;
                    };
                    let mut out = Vec::new();
                    // (the set of the pattern kept for the next member, as the program is
                    // worked out once: a run of events works it out again each round)
                    let within = (!self.vol_on()).then_some(&g.within);
                    let r = self.for_first_member(f.get(), env, x, within, &mut out);
                    g.busy.set(false);
                    let (read, root) = self.vol_pop2();
                    if read {
                        g.read_log.set(true);
                    }
                    if root {
                        self.vol_read_root();
                    }
                    r?;
                    let out = members_only(out, span)?;
                    // (a request cancelled keeps no member it found after: `cancel.rs`)
                    if let (false, Some(e)) = (self.keeps(), &self.budget.spent) {
                        return Err(e.clone());
                    }
                    g.cursor.set(j + 1);
                    g.memo.borrow_mut().extend(out);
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

    // ------------------------------------------------------------------ the fields of a list

    /// A field of a list worked out a member at a time: its `len`, and those the library's
    /// `List` writes.
    pub fn gen_field(&mut self, g: &Rc<Gen>, off: usize, name: &str, span: Span) -> R<V> {
        match name {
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
            Some(false) => endless_field("len", span),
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
                GenKind::Chars(c) => Ok(c.end.saturating_sub(*off)),
                GenKind::Count { from, to: Some(to) } => {
                    let n = (to.clone() - from.clone()).max(rat(0));
                    let n = num_traits::ToPrimitive::to_usize(&n.to_integer()).unwrap_or(usize::MAX);
                    Ok(n.saturating_sub(*off))
                }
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

    /// The rest of a list with a member written out: the list after its first member, made
    /// once per list value (or the `r` of `[a, ..r]`, `make_list`), so the same rest is the
    /// same value each time it is read and what is worked out about it is kept.
    pub fn list_rest(&mut self, l: &Rc<ListV>) -> V {
        // the rest of `[x, ..xs]` is `xs` itself (also a list that arrives while the program
        // runs, which has no members written out to keep)
        if let (1, Some(t)) = (l.items.len(), &l.tail) {
            if matches!(t, V::Res(..)) {
                return t.clone();
            }
        }
        // the members after the first of a long list, seen where they are (one view for each
        // list, so the rest is the same value each time it is read): taking a list apart a
        // member at a time copies nothing. (A short one is copied: as cheap, and a list kept as
        // members is what lowering for Rust reads best.)
        if l.tail.is_none() && l.items.len() > VIEW_REST_MIN {
            return V::Gen(self.of_gen(l), 1);
        }
        let k = Rc::as_ptr(l) as usize;
        if let Some((held, r)) = self.rests.get(&k) {
            if held.alive() {
                return V::List(r.clone());
            }
        }
        let r = Rc::new(ListV {
            items: l.items[1..].to_vec(),
            tail: l.tail.clone(), known: Default::default(),
        });
        self.rests.insert(k, (Weakly::List(Rc::downgrade(l)), r.clone()));
        let mut mark = self.cache_marks[2];
        prune_dead(&mut self.rests, |(k, _)| k.alive(), &mut mark);
        self.cache_marks[2] = mark;
        V::List(r)
    }

    /// `xs[a..]` of a list kept as members or worked out a member at a time: the members from
    /// position `a` on, seen where they are (a view, so that a field that reads itself at
    /// `rest`, `self[1..]`, walks the list once), or the empty list when it has fewer. The
    /// part from 1 is the list's `rest`, the same value each time it is read (`list_rest`).
    /// `None` for any other value.
    pub fn list_skip(&mut self, v: &V, a: usize, span: Span) -> R<Option<V>> {
        let v = self.settle_list(v)?;
        if a == 0 {
            return Ok(Some(v));
        }
        Ok(match &v {
            V::List(l) if l.items.is_empty() => match l.tail.clone() {
                None => Some(empty_list()),
                Some(t) => {
                    // (a list that is only its own rest has no member)
                    let next = self.settle_list(&t)?;
                    if matches!(&next, V::List(l2) if Rc::ptr_eq(l, l2)) {
                        return Ok(Some(empty_list()));
                    }
                    self.list_skip(&next, a, span)?
                }
            },
            V::List(l) if a == 1 => Some(self.list_rest(l)),
            V::List(l) if a <= l.items.len() => {
                if l.tail.is_none() && l.items.len() > VIEW_REST_MIN {
                    Some(V::Gen(self.of_gen(l), a))
                } else {
                    Some(V::List(Rc::new(ListV {
                        items: l.items[a..].to_vec(),
                        tail: l.tail.clone(),
                        known: Default::default(),
                    })))
                }
            }
            V::List(l) => match l.tail.clone() {
                None => Some(empty_list()),
                Some(t) => {
                    let n = l.items.len();
                    self.list_skip(&t, a - n, span)?
                }
            },
            V::Gen(g, off) => match self.gen_member(g, off + a - 1, span)? {
                Some(_) => Some(V::Gen(g.clone(), off + a)),
                None => Some(empty_list()),
            },
            _ => None,
        })
    }

    /// The members of a record the library's `List` made (`List: { len: 2, self[0]: a,
    /// self[1]: b }`, what `[a, b]` is short for), as a list kept as its members: when its
    /// `len` is a whole number and its entries are each one value. A list has an entry at
    /// every position below its `len` and at no other key (no holes), so a record with an
    /// entry at another key has no value. `None` for a struct no `List` made, or a set of
    /// lists (`List: { len: 3 }`, whose members may be anything).
    pub(crate) fn struct_list_value(&mut self, sv: &Rc<StructV>, span: Span) -> R<Option<V>> {
        if !self.struct_is_list(sv)? {
            return Ok(None);
        }
        // the record a list value is seen as (`list_as_struct`) holds the list as `self`
        for p in &sv.pieces {
            if let Piece::Given { name, val } = p {
                if name.as_str() == "self" && is_list_value(val) {
                    return Ok(Some(val.clone()));
                }
            }
        }
        let len = match self.field(sv, "len", span) {
            Ok(x) => x,
            Err(_) => return Ok(None),
        };
        let V::Val(Value::Num(n)) = &len else { return Ok(None) };
        if !is_whole(n) || num_traits::Signed::is_negative(&**n) {
            return Ok(None);
        }
        let Some(n) = num_traits::ToPrimitive::to_usize(n.numer()) else { return Ok(None) };
        // an entry at a key that is no position below `len`: no such list
        for f in sv.fields() {
            if !graph_syntax::book::is_entry_member(&f) {
                continue;
            }
            let at = match super::entries::entry_key_value(&f) {
                Some(V::Val(Value::Num(k))) if is_whole(&k) && !num_traits::Signed::is_negative(&*k) => {
                    num_traits::ToPrimitive::to_usize(k.numer())
                }
                _ => None,
            };
            if !at.is_some_and(|k| k < n) {
                return Ok(Some(V::Never));
            }
        }
        let mut items = Vec::with_capacity(n);
        for i in 0..n {
            let x = self.entry_at(sv, &V::Val(Value::int(i as i64)), span)?;
            if !x.is_value() {
                return Ok(None);
            }
            items.push(x);
        }
        Ok(Some(list_of(items)))
    }

    /// A struct set that narrows the library's `List` (`NonEmpty`, `List: { len: 3 }`) without
    /// `List`'s own pieces: `Some(None)` when it says nothing else (every list that ends is in
    /// it), `Some(Some(rest))` when it says more, `None` when it is no narrowing of `List`.
    pub(crate) fn besides_list(&mut self, set: &Rc<StructV>) -> R<Option<Option<Rc<StructV>>>> {
        let Some(i) = self.lib_by_name.get("List").copied() else { return Ok(None) };
        if matches!(*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
            return Ok(None);
        }
        let V::Struct(list) = self.name_value(i)? else { return Ok(None) };
        let of_list = |p: &Piece| {
            list.pieces.iter().any(|q| match (p, q) {
                (Piece::Lit { lit: a, .. }, Piece::Lit { lit: b, .. }) => a.key == b.key,
                // (a copy of `List` read by its name has its rules made again: the same rules)
                (Piece::Rule(a), Piece::Rule(b)) => Rc::ptr_eq(a, b) || std::ptr::eq(a.key.get(), b.key.get()),
                _ => false,
            })
        };
        if !set.pieces.iter().any(|p| matches!(p, Piece::Lit { .. }) && of_list(p)) {
            return Ok(None);
        }
        let rest: Vec<Piece> = set.pieces.iter().filter(|p| !of_list(p)).cloned().collect();
        if rest.is_empty() {
            return Ok(Some(None));
        }
        Ok(Some(Some(StructV::new(rest, None, &self.made))))
    }

    /// A narrowing of the library's `List` that is a set of lists (`List`, `NonEmpty`, `List:
    /// { len: 3 }`), as the set a walk over every list makes (`[_; _]`) with what it says
    /// besides `List`: one set in the form the evaluator keeps sets of lists in (the list
    /// store's), which patterns take apart (`walk`, `minus_records` in `matching.rs`) and the
    /// automata of `auto.rs` read. `List` and `[_; _]` are one set (OPEN_QUESTIONS 159); this
    /// only changes how it is kept. Any other value as it is.
    pub(crate) fn as_list_set(&mut self, v: V) -> R<V> {
        // (a value that arrives in such a set: in the set of lists it is)
        if let V::Res(t, s) = &v {
            if matches!(**s, V::Struct(_)) {
                let ls = self.as_list_set((**s).clone())?;
                if !matches!(ls, V::Struct(_)) {
                    return Ok(V::Res(*t, Rc::new(ls)));
                }
            }
            return Ok(v);
        }
        let V::Struct(st) = &v else { return Ok(v) };
        if !self.struct_is_list(st)? || self.struct_list_value(st, proc_macro2::Span::call_site())?.is_some() {
            return Ok(v);
        }
        let Some(r) = self.besides_list(st)? else { return Ok(v) };
        let every = self.lists_of(V::Any)?;
        Ok(match r {
            None => every,
            Some(rest) => self.meet(every, V::Struct(rest), proc_macro2::Span::call_site())?,
        })
    }

    /// A narrowing of the library's `List` that is a set of lists, read where a value is
    /// walked or taken apart (`done: List` where nobody narrows it): one list of that set, as
    /// a field whose set is a set of lists is (`make_member`, kept by the list store). Any
    /// other value as it is.
    pub(crate) fn member_of_list_set(&mut self, v: V) -> R<V> {
        if !matches!(v, V::Struct(_)) {
            return Ok(v);
        }
        let ls = self.as_list_set(v.clone())?;
        if matches!(ls, V::Struct(_)) {
            return Ok(v);
        }
        self.make_member(ls, super::eval::Origin::Sym)
    }

    /// Whether a record the library's `List` made says nothing but what a list holds (its `len`
    /// and its entries): it is then the list it is, every field of it the list's
    /// (`struct_list_value`). A record that says more (`List: { len: 1, self[0]: 2, sum: 5 }`)
    /// meets the library's fields with what it says, as any struct does.
    pub(crate) fn struct_is_plain_list(&mut self, sv: &StructV) -> R<bool> {
        let makers = self.list_makers()?;
        let holds = |n: &str| n == "len" || n == "self" || graph_syntax::book::is_entry_member(n);
        Ok(sv.pieces.iter().all(|p| match p {
            Piece::Lit { lit, skip, .. } => {
                makers.contains(&lit.key) || lit.written.iter().all(|n| skip.contains(n) || holds(n))
            }
            Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => holds(name),
            Piece::Rule(r) => !r.fields,
        }))
    }

    /// The view of a list kept as members, one per list value while it lives: so the list
    /// seen from each position is the same value each time it is asked for (and its fields
    /// are kept).
    pub fn of_gen(&mut self, l: &Rc<ListV>) -> Rc<Gen> {
        let k = Rc::as_ptr(l) as usize;
        if let Some(g) = self.of_gens.get(&k).and_then(std::rc::Weak::upgrade) {
            // (a view alive holds its list, so the address is still this list's)
            return g;
        }
        let g = new_gen(GenKind::Of { list: l.clone() });
        self.of_gens.insert(k, Rc::downgrade(&g));
        let mut mark = self.cache_marks[4];
        prune_dead(&mut self.of_gens, |w| w.strong_count() > 0, &mut mark);
        self.cache_marks[4] = mark;
        g
    }

    /// A list seen as the record it is (OPEN_QUESTIONS 159): what it holds, its `len`, and
    /// itself as `self`, whose entries are its members at `0..len` (read where the list keeps
    /// them, never copied into the record). `first` and `rest` are written from them by the
    /// library's `List` (`list_written_view`). A list with no end has no whole number for its
    /// `len` (section 8), so it holds none: a field that reads its `len` has no value.
    pub fn list_as_struct(&mut self, v: &V, _span: Span) -> R<Rc<StructV>> {
        let mut pieces = Vec::new();
        // (counted where it is read: `first` reads no further than position 0)
        pieces.push(Piece::Provided {
            name: "len".into(),
            op: super::library::ProvidedOp::ListLen,
        });
        pieces.push(Piece::Given {
            name: "self".into(),
            val: v.clone(),
        });
        Ok(StructV::new(pieces, None, &self.made))
    }

    // ------------------------------------------------------------------ positions and parts

    /// A whole number from 0 on, known when compiling.
    fn known_position(&mut self, v: &V, span: Span) -> R<Option<usize>> {
        match v {
            V::Val(Value::Num(r)) if is_whole(r) => {
                if num_traits::Signed::is_negative(&**r) {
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
    /// the positions the list has, counted from the end for `i` below 0, and `None` for any
    /// other `i` (section 4, Lists).
    pub fn index_unknown(&mut self, b: V, i: V, span: Span) -> R<V> {
        let Some(items) = self.list_items(&b, span)? else {
            return unsupported(
                span,
                "a position that is a set of many positions, in a list whose length is a set of many lengths",
            );
        };
        let n = items.len() as i64;
        // tested in the order 0, 1, …, n - 1, then -1, …, -n (built from the last test out),
        // leaving out the positions `i` cannot be
        let mut positions: Vec<i64> = Vec::new();
        for k in (0..n).chain((-n..0).rev()) {
            let c = self.compare(ast::Compare::Eq, i.clone(), V::Val(Value::int(k)), span)?;
            if c.bool_val() != Some(false) {
                positions.push(k);
            }
        }
        // a position known to be one of the list's: the last one tested is the one left
        let mut there = Vec::new();
        if n > 0 {
            there.push(V::Ty(crate::value::range(Some(rat(0)), Some(rat(n - 1)), true)));
            there.push(V::Ty(crate::value::range(Some(rat(-n)), Some(rat(-1)), true)));
        }
        let mut acc = match positions.last() {
            Some(&k) if self.fits(&i, &V::union(there), span)? == Fit::Yes => {
                positions.pop();
                items[if k < 0 { (n + k) as usize } else { k as usize }].clone()
            }
            _ => self.none_value(),
        };
        for &k in positions.iter().rev() {
            let at = if k < 0 { (n + k) as usize } else { k as usize };
            let c = self.compare(ast::Compare::Eq, i.clone(), V::Val(Value::int(k)), span)?;
            acc = match c.bool_val() {
                Some(true) => items[at].clone(),
                Some(false) => acc,
                None => match self.term_of(&c) {
                    Some(t) => self.choice(t, items[at].clone(), acc),
                    None => return unsupported(span, "this position"),
                },
            };
        }
        Ok(acc)
    }

    /// `xs[from..to]` of a list that arrives while the program runs (kept in one `Vec`), with
    /// ends that may be worked out as it runs too (`None` for an end not written: the start,
    /// or the list's end): the part at those positions, as many as the list has (section 4,
    /// Lists), a part of the list as the program runs. An end past the list's end is its end,
    /// and a part whose end comes before its start has no members. A position is a whole
    /// number from 0 on, as one known when compiling is; an end not known to be is not built.
    /// An end known to be within the list is taken as it is (`k` of `for k in 0..xs.len + 1`,
    /// the slice Rust writes `&xs[k..]`), any other is cut at the list's end as it runs.
    /// `None` when the list is not one that arrives in one `Vec`.
    fn part_as_it_runs(&mut self, b: &V, from: Option<&V>, to: Option<&V>, span: Span) -> R<Option<V>> {
        use crate::cx::{Op, Term};
        use crate::facts::V3;
        let b = self.settle_list(b)?;
        let V::Res(t, set) = &b else { return Ok(None) };
        let Some(member) = self.res_member_set(set) else { return Ok(None) };
        let mut t = *t;
        // a part to the end of a part to the end is one part of the list it is a part of:
        // `xs[a..][k..]` is `xs[a + k..]` for every list (the rest of a list's own `rest`, the
        // part after the first member a list pattern took off (`[x, ..rest]`), is the part
        // from 2), so a rule over lists reading itself at `rest.rest` reads two keys back
        let mut shifted = None;
        if let (Some(V::Val(Value::Num(k))), None) = (from, to) {
            if k.is_integer() && !num_traits::Signed::is_negative(&**k) {
                let mut base = t;
                while let Term::Cast(x) = self.cx.terms[base as usize] {
                    base = x;
                }
                let before = match &self.cx.terms[base as usize] {
                    Term::Field(y, Value::Kw(f)) if &**f == "rest" => Some((*y, crate::value::rat(1))),
                    Term::Prim(Op::List(crate::value::ListOp::Slice), a) if a.len() == 3 => {
                        let to_end = matches!(&self.cx.terms[a[2] as usize], Term::Prim(Op::Len, l) if l.len() == 1 && l[0] == a[0]);
                        match &self.cx.terms[a[1] as usize] {
                            Term::Const(Value::Num(c)) if to_end && c.is_integer() => Some((a[0], (**c).clone())),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some((y, c)) = before {
                    t = y;
                    shifted = Some(V::Val(Value::Num(Rc::new(c + &**k))));
                }
            }
        }
        let from = match &shifted {
            Some(f) => Some(f),
            None => from,
        };
        let len = self.cx.len_term(t);
        let ld = self.cx.term_desc[len as usize].clone();
        let d = self.cx.d_bool.clone();
        let zero = self.cx.const_term(Value::int(0));
        // an end, as a whole number from 0 on, cut at the list's end
        let end = |ev: &mut Self, v: Option<&V>, default: crate::value::TermId| -> R<crate::value::TermId> {
            let Some(v) = v else { return Ok(default) };
            let x = ev.materialize(v, span)?;
            // (where an end is not a whole number from 0 on the part has no value, as for an
            // end known when compiling; a part that may have none is not built)
            if !ev.cx.whole(x, true) {
                return unsupported(span, "a part of a list at an end whose set holds more than whole numbers");
            }
            let from_0 = ev.cx.term(Term::Prim(Op::Le, vec![zero, x]), d.clone());
            if ev.prove_in_arm(from_0) != V3::Yes {
                return unsupported(span, "a part of a list at an end whose set holds numbers below 0");
            }
            let within = ev.cx.term(Term::Prim(Op::Le, vec![x, len]), d.clone());
            // (a whole number below `len + 1` is at most `len`)
            let one = ev.cx.const_term(Value::int(1));
            let after = ev.cx.term(Term::Prim(Op::Add, vec![len, one]), ld.clone());
            let below = ev.cx.term(Term::Prim(Op::Lt, vec![x, after]), d.clone());
            if ev.prove_in_arm(within) == V3::Yes || ev.prove_in_arm(below) == V3::Yes {
                return Ok(x);
            }
            Ok(ev.cx.select(within, x, len, ld.clone()))
        };
        let lo = end(self, from, zero)?;
        let hi = end(self, to, len)?;
        // a part whose end is before its start: none of its positions (a start is at most
        // the list's end, as it was cut there)
        let ordered = self.cx.term(Term::Prim(Op::Le, vec![lo, hi]), d.clone());
        let hi = if hi == len || self.prove_in_arm(ordered) == V3::Yes {
            hi
        } else {
            self.cx.select(ordered, hi, lo, ld.clone())
        };
        let whole_list = lo == zero && hi == len;
        if whole_list {
            return Ok(Some(b.clone()));
        }
        let td = self.cx.term_desc[t as usize].clone();
        let m = self.cx.term(Term::Prim(Op::List(crate::value::ListOp::Slice), vec![t, lo, hi]), td);
        Ok(Some(self.res_list(m, member)?))
    }

    /// `xs[from..to]`, `xs[..to]`, `xs[from..]`: the part of the list at those positions, as
    /// many of them as it has (`notices[0..100]` of a shorter list is all of it), as a position
    /// past the end is `None`.
    pub fn slice(&mut self, b: V, from: Option<V>, to: Option<V>, span: Span) -> R<V> {
        let from = match from {
            Some(f) => Some(self.need(f, span)?),
            None => None,
        };
        let to = match to {
            Some(z) => Some(self.need(z, span)?),
            None => None,
        };
        // a part of a view of a text's chars at known positions: a view of the same text
        // (`texts.rs`)
        if let Some((c, off)) = super::texts::as_chars(&b) {
            let a = match &from {
                Some(f) => self.known_position(f, span)?,
                None => Some(0),
            };
            let z = match &to {
                Some(t) => self.known_position(t, span)?.map(Some),
                None => Some(None),
            };
            if let (Some(a), Some(z)) = (a, z) {
                return Ok(super::texts::chars_part(c, off, a, z));
            }
        }
        // a part of a set of lists (`cs[..n]` of `[Str; _]`, the chars of a text in `Str`) is
        // a list of that set's members: the set of such lists, as long as any of them (at
        // most as long as the list, which a part of each one is)
        if let Some(member) = self.set_of_lists_member(&b)? {
            let parts = self.len_parts(&b);
            let every = self.lists_of(member)?;
            return Ok(if parts.is_empty() { every } else {
                let mut all = vec![every];
                for p in parts {
                    if let V::Struct(sv) = &p {
                        let probe = sv.fresh(&self.made);
                        let n = self.statements_for(sv, &probe, "len")?;
                        let n = self.top_ref(n);
                        // as long as it, or shorter: from 0 up to the most it may be
                        if let Some(hi) = self.most_of(&n) {
                            let at_most = V::Ty(crate::value::range(Some(crate::value::rat(0)), Some(hi), true));
                            all.push(self.len_set(at_most));
                        }
                    }
                }
                V::Inter(Rc::new(all))
            });
        }
        // an end worked out as the program runs, of a list that arrives: the part as it runs;
        // and any part of a list given while running (`cs[..1]` of `cs: [Str; _]`), whose
        // members are not there to read one by one
        let runs = |v: &Option<V>| matches!(v, Some(x) if !matches!(x, V::Val(_)));
        let given = matches!(self.settle_list(&b)?, V::Res(..));
        if runs(&from) || runs(&to) || given {
            if let Some(part) = self.part_as_it_runs(&b, from.as_ref(), to.as_ref(), span)? {
                return Ok(part);
            }
        }
        let a = match &from {
            Some(f) => match self.known_position(f, span)? {
                Some(k) => k,
                None => {
                    return unsupported(
                        span,
                        "a part of a list at positions that are sets of many positions",
                    );
                }
            },
            None => 0,
        };
        // a list kept as members, or worked out a member at a time, is cut at position `a`
        // at once and seen where its members are (`list_skip`), not by walking `rest` a step
        // at a time
        let b = self.settle_list(&b)?;
        let b = match &b {
            V::Struct(sv) if self.struct_is_list(sv)? => match self.struct_list_value(sv, span)? {
                Some(l) => l,
                // a part of a set of lists written as a record (`List: { len: > 0 }`, the
                // `rest` of the library's `List` read of the set itself): a list, any list
                None => return self.lists_of(V::Any),
            },
            _ => b,
        };
        let skipped = self.list_skip(&b, a, span)?;
        let b_len_of = b.clone();
        let mut cur = b;
        for _ in 0..if skipped.is_some() { 0 } else { a } {
            cur = match self.get_field(cur, "rest", span) {
                // past the end: none of these positions is there
                Err(e) if e.code == "E-NO-FIELD" && matches!(self.get_field(b_len_of.clone(), "len", span), Ok(V::Val(_))) => {
                    return Ok(list_of(Vec::new()));
                }
                Err(e) if e.code == "E-NO-FIELD" => {
                    // a list not known when compiling: the part as the program runs
                    if let Some(part) = self.part_as_it_runs(&b_len_of, from.as_ref(), to.as_ref(), span)? {
                        return Ok(part);
                    }
                    return err(
                        "E-NO-FIELD",
                        span,
                        "the list may not have these positions",
                    );
                }
                other => other?,
            };
        }
        if let Some(s) = skipped {
            cur = s;
        }
        let Some(to) = to else { return Ok(cur) };
        // the first members of a list with no end, as many as a value that arrives says:
        // worked out as the program runs from the description (section 8)
        if !matches!(to, V::Val(_)) && matches!(cur, V::Gen(..)) && self.list_ends(&cur)? == Some(false) {
            let k = if a == 0 {
                to
            } else {
                self.arith(ast::BinOp::Sub, to, V::Val(Value::int(a as i64)), span)?
            };
            return self.endless_prefix(&cur, k, span);
        }
        let Some(z) = self.known_position(&to, span)? else {
            return unsupported(
                span,
                "a part of a list at positions that are sets of many positions",
            );
        };
        let mut items = Vec::new();
        for k in 0..z.saturating_sub(a) {
            match self.list_at(&cur, k, span)? {
                Some(x) => items.push(x),
                // a list whose length is not known when compiling may have them as it runs
                None if !matches!(self.get_field(cur.clone(), "len", span), Ok(V::Val(_))) => {
                    let to = Some(to.clone());
                    if let Some(part) = self.part_as_it_runs(&b_len_of, from.as_ref(), to.as_ref(), span)? {
                        return Ok(part);
                    }
                    return unsupported(span, "a part of a list whose length is a set of many lengths");
                }
                // past the end: the positions there are
                None => break,
            }
        }
        Ok(list_of(items))
    }

    /// The members' set of a set of lists that is not one list (`[Str; _]`, `[Int32; <= 4]`),
    /// with no term of its own: `None` for a list, a list given while running, or another set.
    fn set_of_lists_member(&mut self, b: &V) -> R<Option<V>> {
        let b = self.settle_list(b)?;
        if !matches!(b, V::ListSet(_) | V::Inter(_) | V::Union(_)) {
            return Ok(None);
        }
        Ok(self.res_member_set(&b))
    }

    /// The greatest number of a set of numbers, where it has one.
    fn most_of(&mut self, n: &V) -> Option<crate::value::Rat> {
        match &*self.to_desc(n) {
            crate::value::Desc::Range { hi, .. } => hi.clone(),
            crate::value::Desc::Single(Value::Num(x)) => Some(num_rational::BigRational::clone(&x.clone())),
            _ => None,
        }
    }

    /// The library's `List`, as the set of lists made by `for`
    /// that it is: `[_ for _ in List]`, every list with any members. A value not known that is
    /// in it is kept by the list store, which answers its `len` (section 10, "Stores"), so
    /// its fields are not unfolded one `rest` at a time. `None` for any other set.
    pub fn every_list(&mut self, s: &V) -> R<Option<V>> {
        if !self.is_every_list(s)? {
            return Ok(None);
        }
        Ok(Some(V::ListSet(Rc::new(ListSetV {
            source: s.clone(),
            member: V::Any,
            source_name: Some("List".into()),
        }))))
    }

    /// Whether `s` is the library's `List` (`every_list`), asked without making the set of
    /// lists.
    pub fn is_every_list(&mut self, s: &V) -> R<bool> {
        let V::Struct(sv) = s else { return Ok(false) };
        let Some(i) = self.lib_by_name.get("List").copied() else {
            return Ok(false);
        };
        // (one being worked out has no value yet: what asks is part of it)
        if matches!(*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
            return Ok(false);
        }
        let list = self.name_value(i)?;
        if matches!(&list, V::Struct(l) if Rc::ptr_eq(l, sv)) {
            return Ok(true);
        }
        // (a copy of it read by its name, `top_ref`: the same pieces)
        Ok(matches!(self.besides_list(sv)?, Some(None)))
    }

    /// `from..to`: the set of the whole numbers from `from` up to before `to`, and `from..`
    /// those from `from` up (section 4, "Ranges"). A set of whole numbers has an order, so
    /// it is walked from its least member up: it keeps that walk as its list, worked out a
    /// member at a time (`GenKind::Count`), never laid out.
    pub fn range(&mut self, from: V, to: Option<V>, span: Span) -> R<V> {
        let from = self.need(from, span)?;
        let V::Val(Value::Num(a)) = &from else {
            return unsupported(
                span,
                "a range whose start is a set of many numbers (a range from one number is built)",
            );
        };
        if !is_whole(a) {
            return err(
                "E-NEVER",
                span,
                "a range is a set of whole numbers, and its start is not one",
            );
        }
        let Some(to) = to else {
            let list = V::Gen(new_gen(GenKind::Count { from: num_rational::BigRational::clone(&a.clone()), to: None }), 0);
            return Ok(V::Listed(Rc::new(ListedV {
                list,
                members: V::range(Some(num_rational::BigRational::clone(&a.clone())), None, true),
            })));
        };
        let to = self.need(to, span)?;
        let V::Val(Value::Num(z)) = &to else {
            let list = self.range_residual(num_rational::BigRational::clone(&a.clone()), &to, span)?;
            let members = match &list {
                V::Res(_, s) => self.res_member_set(s).unwrap_or(V::Any),
                _ => V::Any,
            };
            return Ok(V::Listed(Rc::new(ListedV { list, members })));
        };
        // the end, rounded up to a whole number: `0..2.5` is 0, 1 and 2
        let z = z.ceil();
        let list = V::Gen(
            new_gen(GenKind::Count { from: num_rational::BigRational::clone(&a.clone()), to: Some(z.clone()) }),
            0,
        );
        let members = if &z <= a {
            V::Never
        } else {
            V::range(Some(num_rational::BigRational::clone(&a.clone())), Some(z - rat(1)), true)
        };
        Ok(V::Listed(Rc::new(ListedV { list, members })))
    }

    /// `from..to` where `to` arrives while the program runs: a list worked out then. Each
    /// member is known to be at least `from` and below `to` (a `for` over it learns both).
    fn range_residual(&mut self, a: Rat, to: &V, span: Span) -> R<V> {
        use crate::value::ListOp;
        use crate::{Desc, Op, Term};
        if !crate::value::is_whole(&a) {
            return unsupported(span, "a range whose start is not a whole number");
        }
        let z = self.materialize(to, span)?;
        let zd = self.cx.term_desc[z as usize].clone();
        let hi = match &*zd {
            Desc::Range {
                hi: Some(h),
                whole: true,
                ..
            } => h.clone() - rat(1),
            _ => {
                return unsupported(
                    span,
                    "a range whose end is in no set of whole numbers with an upper bound",
                )
            }
        };
        let at = self.cx.const_term(Value::Num(std::rc::Rc::new(a.clone())));
        let md = crate::value::range(Some(a.clone()), Some(hi.clone()), true);
        let d = Rc::new(Desc::VecT(vec![], Some(md.clone())));
        let t = self
            .cx
            .term(Term::Prim(Op::List(ListOp::Range), vec![at, z]), d);
        let made = self.res_list(t, V::Ty(md))?;
        // as many members as from `from` up to `to` (`0..xs.len` of `xs: [Int32; <= 4]` has at
        // most 4): said where it is less than every list may have
        let lo = match &*zd {
            Desc::Range { lo: Some(l), .. } => (l.clone() - a.clone()).max(rat(0)),
            _ => rat(0),
        };
        let most = (hi.clone() + rat(1) - a.clone()).max(rat(0));
        if most >= crate::value::pow2(63) - rat(1) {
            return Ok(made);
        }
        let V::Res(_, every) = &made else { return Ok(made) };
        let len = self.len_set(V::Ty(crate::value::range(Some(lo), Some(most), true)));
        Ok(V::Res(t, Rc::new(V::Inter(Rc::new(vec![(**every).clone(), len])))))
    }

    /// `in xs`: every member of the list (section 8). A set is never listed out: it is the
    /// union of the members of a list that ends.
    pub fn members_in(&mut self, v: V, span: Span) -> R<V> {
        // a narrowing of the library's `List` that is a set of lists (`out: List` where nobody
        // narrows it): the set of lists it is
        let v = match &v {
            V::Struct(_) => self.as_list_set(v)?,
            _ => v,
        };
        let v = self.settle_list(&v)?;
        match &v {
            // `in` of a set is the set (`in 0..10` is `0..10`)
            V::Listed(_) => Ok(v.clone()),
            V::List(_) | V::Gen(..) => match self.list_ends(&v)? {
                Some(false) => endless(span),
                _ => match self.list_items(&v, span)? {
                    Some(xs) => Ok(V::Listed(Rc::new(ListedV {
                        list: v.clone(),
                        members: whole_run(&xs).unwrap_or_else(|| V::union(xs)),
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
            // a set of lists where a list is needed (`ids: [Str; _]` written as a set, given
            // later): some member of it, a list not known yet, as anything a set is used as
            // where a value is needed (`make_member`)
            _ if self.res_member_set(&v).is_some() => {
                let m = self.make_member(v.clone(), super::eval::Origin::Sym)?;
                match &m {
                    V::Res(..) => self.members_in(m, span),
                    _ => unsupported(span, "`in` on a set of lists whose member is not a list Rust gives"),
                }
            }
            // a struct is not a list: its names are walked out of it
            V::Struct(_) | V::Map(_) => err(
                "E-NOT-LIST",
                span,
                "`in` takes a list, and this is a struct: the set of its keys is `in [k for [k, _] in s]`, of its field names `in [k for [k, _] in s.fields]`",
            ),
            _ => unsupported(
                span,
                "`in` on something that is not a list of known members",
            ),
        }
    }

    // ------------------------------------------------------------------ sets that can be listed

    /// The members of a set made with `in` from a list that ends, each once, in the order
    /// they first come in the list (section 8). For a list not known when compiling, a list
    /// of its distinct members worked out as the program runs.
    pub fn listed_members(&mut self, l: &ListedV, span: Span) -> R<V> {
        // a range: its walk holds each member once already, from the least up
        if is_range_walk(self, &l.list) {
            // a list kept is laid out when it ends; one with no end stays a description
            if matches!(l.list, V::Gen(..)) && self.list_ends(&l.list)? == Some(true) {
                let items = self.list_items(&l.list, span)?.unwrap_or_default();
                return Ok(list_of(items));
            }
            return Ok(l.list.clone());
        }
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
            let source = match self.lib_by_name.get("List").copied() {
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
                    source_name: Some("List".into()),
                }))),
            ));
        }
        let items = self.list_items(&l.list, span)?.unwrap_or_default();
        // a run of whole numbers (`whole_run`) holds each of them once already
        if matches!(&l.members, V::Ty(d) if matches!(**d, crate::Desc::Range { whole: true, .. })) {
            return Ok(list_of(items));
        }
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
                            "listing a set whose members are sets that may or may not be the same",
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
        // the set of a range whose end arrives (`in a..n`): a whole number is in it when it
        // is at least `a` and below `n`, so the two ends are compared and no list is made
        if let crate::cx::Term::Prim(crate::cx::Op::List(crate::value::ListOp::Range), r) =
            self.cx.terms[*t as usize].clone()
        {
            let whole = matches!(
                &*self.cx.term_desc[x as usize],
                crate::Desc::Range { whole: true, .. }
            );
            if let ([from, to], true) = (r.as_slice(), whole) {
                let lo = self
                    .cx
                    .term(crate::cx::Term::Prim(crate::cx::Op::Le, vec![*from, x]), b.clone());
                let hi = self
                    .cx
                    .term(crate::cx::Term::Prim(crate::cx::Op::Lt, vec![x, *to]), b);
                return Ok(Fit::Test(self.cx.and_term(lo, hi)));
            }
        }
        // the names of a map, walked out of it (`in [k for [k, _] in m]`): whether the map has
        // the name, which is what the walk gives, asked of the map (`m` has `k` exactly when
        // `k` is one of the names the walk lists)
        if let Some(m) = names_walked(&self.cx, *t) {
            let has = self.cx.term(crate::cx::Term::Prim(crate::cx::Op::Has, vec![m, x]), b);
            return Ok(Fit::Test(has));
        }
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
            // (of several, one that says its members)
            V::Inter(ps) => {
                let all: Vec<Rc<ListSetV>> = ps.iter().filter_map(|p| match p {
                    V::ListSet(ls) => Some(ls.clone()),
                    _ => None,
                }).collect();
                match all.iter().find(|ls| !matches!(ls.member, V::Any)).or(all.first()) {
                    Some(ls) => ls.clone(),
                    None => return Ok(None),
                }
            }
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
        Ok(Some(V::List(Rc::new(ListV { items, tail, known: Default::default() }))))
    }

    /// Checks each rest of a long list in the struct set `s` (`NonEmpty`, `List: { len: 3 }`)
    /// before the list itself, from the end up, so that the check of the list finds the
    /// answer for its rest kept (`list_fits`) and goes no deeper for a longer list. Checked
    /// the other way, the list first, each member was a few steps deeper than the one before:
    /// near 800 members a check made where a struct's fields are decided passed
    /// `STRICT_DEPTH`, was given up undecided, kept nothing, and was made again at every step
    /// (`parse.graph` reading a long statement: three times the steps). Only what is checked
    /// changes order; each answer is the one the list's own check would find. A check that
    /// fails stops the walk, and the list's own check goes on as before.
    fn fits_rests_first(&mut self, v: &V, s: &V, span: Span) {
        const LONG: usize = 64;
        let mut rests: Vec<V> = Vec::new();
        let mut cur = v.clone();
        loop {
            let next = match &cur {
                V::List(l) if l.tail.is_none() && !l.items.is_empty() => self.list_rest(l),
                V::Gen(g, off) => match &g.kind {
                    GenKind::Of { list } if list.tail.is_none() && *off < list.items.len() => V::Gen(g.clone(), off + 1),
                    _ => break,
                },
                _ => break,
            };
            rests.push(next.clone());
            cur = next;
        }
        if rests.len() < LONG {
            return;
        }
        self.checking_rests = true;
        for r in rests.iter().rev() {
            if self.fits(r, s, span).is_err() {
                break;
            }
        }
        self.checking_rests = false;
    }

    /// Whether `v` is the chars of a text and `s` a set of lists of any length whose members
    /// may be any text (`[Str; _]`): every member is a one-char text, so it is in it, without
    /// a member looked at (`texts.rs`).
    pub fn chars_in_any_texts(&mut self, v: &V, s: &V) -> R<bool> {
        if let (Some(_), V::ListSet(ls)) = (super::texts::as_chars(v), s) {
            let member_any = match &ls.member {
                V::Any => true,
                V::Ty(d) => matches!(**d, crate::value::Desc::Str | crate::value::Desc::Any),
                _ => false,
            };
            return Ok(member_any && (matches!(ls.source, V::Any) || self.is_every_list(&ls.source)?));
        }
        Ok(false)
    }

    /// Whether a list value fits a set, where the set is one this module knows how to ask:
    /// a set of lists made by `for` from a set, a struct set (the list seen as its struct),
    /// or a list shape when the value is worked out a member at a time. `None` otherwise.
    pub fn fits_list_forms(&mut self, v: &V, s: &V, span: Span) -> R<Option<Fit>> {
        // the chars of a text in a set of lists of any length whose members may be any text
        // (`[Str; _]`): every member is a one-char text, so it is in it, without a member
        // looked at (`texts.rs`)
        if self.chars_in_any_texts(v, s)? {
            return Ok(Some(Fit::Yes));
        }
        if let Some(f) = self.fits_seq(v, s, span)? {
            return Ok(Some(f));
        }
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
                // a list is the record it is seen as (`list_as_struct`, whose `self` it is: the
                // library's `self` of that record, `(s: {}).self: s`, meets the list itself)
                if set.pieces.iter().any(|p| matches!(p, Piece::Given { name, val } if name.as_str() == "self" && same_list(val, v))) {
                    return Ok(Some(Fit::Yes));
                }
                // every set of lists holds lists that end: whether a list with no end is in
                // one is never answered (section 8: every read ends)
                if self.list_ends(v)? == Some(false) {
                    return endless(span);
                }
                let ck = match v {
                    V::List(l) => Some((Rc::as_ptr(l) as usize, 0, set.lit_keys())),
                    V::Gen(g, off) => Some((Rc::as_ptr(g) as usize, *off, set.lit_keys())),
                    _ => None,
                };
                if let Some(ck) = &ck {
                    if let Some((held, f)) = self.list_fits.get(ck) {
                        if held.alive() {
                            return Ok(Some(*f));
                        }
                    }
                }
                // every list that ends is in the library's `List` by how it is made: what the
                // set says besides `List` is asked of it (`NonEmpty`, `List: { len: 3 }`), of
                // the list alone (`List` says nothing of its rest)
                let (set, of_list) = match self.besides_list(set)? {
                    Some(None) => return Ok(Some(Fit::Yes)),
                    Some(Some(rest)) => (rest, true),
                    None => (set.clone(), false),
                };
                // a long list in another struct set: its rests checked first, from the end up
                if !of_list && ck.is_some() && self.keeps() && !self.checking_rests {
                    self.fits_rests_first(v, s, span);
                }
                let s = &V::Struct(set.clone());
                // the list as a struct: its own fields, and those every list has from the
                // library's `List`
                let view = match self.list_written_view(v, span) {
                    Ok(Some(w)) => Ok(w),
                    Ok(None) => self.list_as_struct(v, span),
                    Err(e) => Err(e),
                };
                let r = view.and_then(|view| self.fits(&V::Struct(view), s, span))?;
                if let (Some(ck), true) = (ck, self.keeps()) {
                    self.list_fits.insert(ck, (Weakly::of(v), r));
                    let mut mark = self.cache_marks[0];
                    prune_dead(&mut self.list_fits, |(k, _)| k.alive(), &mut mark);
                    self.cache_marks[0] = mark;
                }
                return Ok(Some(r));
            }
            V::List(shape)
                if matches!(v, V::Gen(..))
                    || (matches!(v, V::List(_)) && self.list_ends(v)? == Some(false)) =>
            {
                // a list with no end is in no set of lists that is asked about (section 8)
                if self.list_ends(v)? == Some(false) {
                    return endless(span);
                }
                let mut acc = Fit::Yes;
                for (i, want) in shape.items.iter().enumerate() {
                    let Some(x) = self.list_at(v, i, span)? else {
                        return Ok(Some(Fit::No));
                    };
                    let r = self.fits(&x, want, span)?;
                    acc = self.fit_and(acc, r);
                    if acc == Fit::No {
                        return Ok(Some(acc));
                    }
                }
                // the part after the members the shape writes, seen where it is
                let rest = match self.list_skip(v, shape.items.len(), span)? {
                    Some(r) => r,
                    None => {
                        let mut rest = v.clone();
                        for _ in 0..shape.items.len() {
                            rest = self.get_field(rest, "rest", span)?;
                        }
                        rest
                    }
                };
                let r = match &shape.tail {
                    None => match self.list_at(&rest, 0, span)? {
                        Some(_) => Fit::No,
                        None => Fit::Yes,
                    },
                    Some(t) => self.fits(&rest, t, span)?,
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

    /// `:` where one side is a list value and the other a set of lists: "`:` works position by
    /// position, because it works field by field" (section 4), so each member is narrowed by
    /// what the set says of its position (`narrow_list`), as `[p, p]: [x, y]` is
    /// `[p: x, p: y]`. What the set says of the list as a whole (`{ len: <= 3 }`) is asked of
    /// it (`fits_list_forms`): the list when it fits, nothing when it does not.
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
            return unsupported(span, "`:` of two lists that do not end");
        } else {
            return Ok(None);
        };
        if let Some(r) = self.narrow_list(v, s, std::ptr::eq(s, a), span)? {
            return Ok(Some(r));
        }
        // a list value and a set of lists written with `:` (`List: { len: <= 4 }`): the list
        // when it fits every part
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

/// Whether a `for` may leave members out: a pattern that is not only a name or `_`.
pub(crate) fn for_chooses(f: &ast::For) -> bool {
    f.clauses.iter().any(|c| {
        !matches!(
            c.pattern.kind,
            ast::PatternKind::Name(_) | ast::PatternKind::Any
        )
    })
}

/// The set of a run of whole numbers, each one more than the one before (what `a..b` lists):
/// the whole numbers from the first to the last, kept as its two ends. `in 0..65536` is then
/// the same set as `Int: >= 0: < 65536`, and costs as little to keep and to ask.
fn whole_run(xs: &[V]) -> Option<V> {
    let num = |v: &V| match v {
        V::Val(Value::Num(n)) if crate::value::is_whole(n) => Some(crate::value::Rat::clone(n)),
        _ => None,
    };
    if xs.len() < 2 {
        return None;
    }
    let lo = num(&xs[0])?;
    let mut at = lo.clone();
    for x in &xs[1..] {
        at += rat(1);
        if num(x)? != at {
            return None;
        }
    }
    Some(V::Ty(crate::value::range(Some(num_rational::BigRational::clone(&lo)), Some(num_rational::BigRational::clone(&at)), true)))
}

/// Whether `v` is the walk of a range: the whole numbers from one up, known (`0..5`, `0..`)
/// or ending where a value that arrives says (`0..n`).
pub fn is_range_walk(ev: &Ev, v: &V) -> bool {
    match v {
        V::Gen(g, _) => matches!(g.kind, GenKind::Count { .. }),
        V::Res(t, _) => matches!(
            ev.cx.terms[*t as usize],
            crate::cx::Term::Prim(crate::cx::Op::List(crate::value::ListOp::Range), _)
        ),
        _ => false,
    }
}

impl Ev {
    /// The member at position `i` (a value that arrives) of a list described with no end:
    /// the description worked out at that position, with no list made. A range's member is
    /// its start plus `i`; a `for` that keeps every member gives its body for the member of
    /// what it walks at the same position.
    pub fn endless_at(&mut self, v: &V, i: V, span: Span) -> R<V> {
        let V::Gen(g, off) = v else {
            return unsupported(span, "a position that is a set of many positions, in this list");
        };
        let i = if *off == 0 {
            i
        } else {
            self.arith(ast::BinOp::Add, i, V::Val(Value::int(*off as i64)), span)?
        };
        match &g.kind {
            GenKind::Count { from, .. } => {
                self.arith(ast::BinOp::Add, V::Val(Value::Num(std::rc::Rc::new(from.clone()))), i, span)
            }
            GenKind::For { f, env, source } if f.get().clauses.len() == 1 && !for_chooses(f.get()) => {
                let (f, env, source) = (f.clone(), env.clone(), source.clone());
                let x = self.endless_at(&source, i, span)?;
                let mut out = Vec::new();
                self.for_first_member(f.get(), &env, x, None, &mut out)?;
                let mut out = members_only(out, span)?;
                match out.pop() {
                    Some(m) if out.is_empty() => Ok(m),
                    _ => unsupported(span, "a position that is a set of many positions, in this list"),
                }
            }
            _ => unsupported(
                span,
                "a position that is a set of many positions, in a list with no end made this way",
            ),
        }
    }

    /// The first `k` members (`k` a value that arrives) of a list described with no end: a
    /// list worked out as the program runs (a range's members, then each `for` over them).
    pub fn endless_prefix(&mut self, v: &V, k: V, span: Span) -> R<V> {
        let V::Gen(g, off) = v else {
            return unsupported(span, "a part of this list at positions that are sets of many positions");
        };
        match &g.kind {
            GenKind::Count { from, .. } => {
                let a = from.clone() + rat(*off as i64);
                let z = self.arith(ast::BinOp::Add, k, V::Val(Value::Num(std::rc::Rc::new(a.clone()))), span)?;
                self.range_residual(a, &z, span)
            }
            GenKind::For { f, env, source } if f.get().clauses.len() == 1 && !for_chooses(f.get()) => {
                let (f, env, source) = (f.clone(), env.clone(), source.clone());
                let k = if *off == 0 {
                    k
                } else {
                    self.arith(ast::BinOp::Add, k, V::Val(Value::int(*off as i64)), span)?
                };
                let src = self.endless_prefix(&source, k, span)?;
                let V::Res(t, set) = &src else {
                    return unsupported(span, "a part of this list at positions that are sets of many positions");
                };
                let member = self.res_member_set(set).unwrap_or(V::Any);
                let r = self.for_residual(f.get(), &env, *t, member, None, span)?;
                if *off == 0 {
                    return Ok(r);
                }
                // the members before `off` were walked too: cut them off
                self.slice(r, Some(V::Val(Value::int(*off as i64))), None, span)
            }
            _ => unsupported(
                span,
                "a part at positions that are sets of many positions, of a list with no end made this way",
            ),
        }
    }
}

/// The members a walk gave a member at a time: a list that arrives while the program runs
/// in their place is not built in a list worked out a member at a time.
fn members_only(out: Vec<SeqPart>, span: Span) -> R<Vec<V>> {
    out.into_iter()
        .map(|p| match p {
            SeqPart::One(v) => Ok(v),
            _ => unsupported(span, "a list that arrives while the program runs, in a list worked out a member at a time"),
        })
        .collect()
}

/// The map whose names the list `t` is, when `t` is those names walked out of it
/// (`[k for [k, _] in m]`: each name with its value, `[k, m[k]]`, then the first of each).
fn names_walked(cx: &crate::Cx, t: crate::value::TermId) -> Option<crate::value::TermId> {
    use crate::cx::{EachKind, Op, Term};
    let zero = |v: &Value| v.as_num().is_some_and(|n| n == &rat(0));
    let Term::Each(EachKind::Map, first, args) = &cx.terms[t as usize] else { return None };
    let fb = cx.templates[*first].body?;
    let Term::Field(p, k) = &cx.terms[fb as usize] else { return None };
    if !(matches!(cx.terms[*p as usize], Term::Param(q, 0) if q == *first) && zero(k)) {
        return None;
    }
    let Term::Each(EachKind::Map, made, margs) = &cx.terms[*args.first()? as usize] else { return None };
    let Term::MkRecord(es) = &cx.terms[cx.templates[*made].body? as usize] else { return None };
    let (k0, e0) = es.first()?;
    if !(zero(k0) && matches!(cx.terms[*e0 as usize], Term::Param(q, 0) if q == *made)) {
        return None;
    }
    match &cx.terms[*margs.first()? as usize] {
        Term::Prim(Op::Keys, m) => Some(m[0]),
        _ => None,
    }
}
