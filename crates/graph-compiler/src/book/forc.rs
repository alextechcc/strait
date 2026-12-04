//! Walking with `for` (book section 7): a list in brackets, the members a struct is given
//! after its name.
//!
//! `[e for p in xs for …]` walks `xs`. The pattern between `for` and `in` chooses as well as
//! changes (a member that does not fit it is left out, and that is the only way to choose),
//! several `in` parts (each after its own `for`) give every combination, and a name made in
//! two `in` parts must be the same in both, which joins two walks. A bare name in the pattern
//! follows Rust's rule (section 4), as in a `match` arm: the pattern is walked by `walk` with
//! the same rule.
//!
//! Members are worked out when they are read (section 6). A list that ends, whose members can
//! all be worked out at once, is kept as its members; otherwise (a list that reads itself by
//! position, like `sums` in section 8) it is kept as a `Gen` and worked out a member at a
//! time.
//!
//! `name[k for p in xs]: v` gives a struct from `[name, value]` pairs, or the tag `NotUnique`
//! when two pairs give one name different values.

use std::cell::RefCell;
use super::eval::{err, unsupported, Ev, R};
use super::lists::{is_list_value, list_of, new_gen};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;

use std::rc::Rc;

/// What a `for` takes next: a member of a list, or a field of a struct being walked, whose
/// value is not worked out until it is read.
pub enum Member {
    One(V),
    Field(Rc<StructV>, String),
}

impl Ev {
    /// The list a walk gave: its members, and in their places the lists that arrive while
    /// the program runs (a later `in` part that walks one), joined in turn as it runs.
    pub(crate) fn walked(&mut self, out: Vec<SeqPart>, span: Span) -> R<V> {
        // a walk of `_` (only the set a field says it is in, `declare`): `_`
        if self.declare > 0 && out.iter().any(|p| matches!(p, SeqPart::Many(V::Any))) {
            return Ok(V::Any);
        }
        // a part chosen as the program runs between lists written out: the list with each
        // (each of its own known length, as the walk it is part of writes it)
        let makers = self.list_makers()?;
        if let Some(i) = out.iter().position(|p| matches!(p, SeqPart::Many(v) if is_written_choice(v) || is_choice_of_list_sets(v, &makers))) {
            let SeqPart::Many(V::Choice(c, a, b)) = &out[i] else { unreachable!() };
            let (c, a, b) = (*c, (**a).clone(), (**b).clone());
            let mut with_a = out.clone();
            with_a[i] = SeqPart::Many(a);
            let mut with_b = out;
            with_b[i] = SeqPart::Many(b);
            let x = self.walked(with_a, span)?;
            let y = self.walked(with_b, span)?;
            return Ok(self.choice(c, x, y));
        }
        // a part that is a list written out: its members in its place
        if out.iter().any(|p| matches!(p, SeqPart::Many(V::List(l)) if l.tail.is_none())) {
            let mut flat = Vec::new();
            for p in out {
                match p {
                    SeqPart::Many(V::List(l)) if l.tail.is_none() => {
                        flat.extend(l.items.iter().cloned().map(SeqPart::One))
                    }
                    other => flat.push(other),
                }
            }
            return self.walked(flat, span);
        }
        if out.iter().all(|p| matches!(p, SeqPart::One(_))) {
            return Ok(list_of(
                out.into_iter()
                    .map(|p| match p {
                        SeqPart::One(v) => v,
                        _ => unreachable!(),
                    })
                    .collect(),
            ));
        }
        // a part that is a set of lists (what walking a set of lists gives): the set of lists
        // made of the parts in turn
        if out.iter().any(|p| matches!(p, SeqPart::Many(v) if super::listsets::is_set_of_lists(v, &makers)))
            && !out.iter().any(|p| matches!(p, SeqPart::Many(V::Res(..))))
        {
            return self.seq(out, span);
        }
        match self.concat_residual(&out, span)? {
            Some(v) => Ok(v),
            None => unsupported(span, "this walk of a list that arrives while the program runs"),
        }
    }

    /// What the `in` parts from `k` on give, with part `k` walking `l`, a list chosen as the
    /// program runs between lists written out: the choice of what each gives.
    fn walk_choice(
        &mut self,
        f: &ast::For,
        k: usize,
        env: &Env,
        names: &Locals,
        l: &V,
        span: Span,
    ) -> R<V> {
        match l {
            V::Choice(c, a, b) => {
                let (c, a, b) = (*c, (**a).clone(), (**b).clone());
                let x = self.walk_choice(f, k, env, names, &a, span)?;
                let y = self.walk_choice(f, k, env, names, &b, span)?;
                Ok(self.choice(c, x, y))
            }
            V::List(lv) => {
                let mut out = Vec::new();
                for x in lv.items.clone().iter() {
                    self.for_clauses(f, k, env, names.clone(), Some(Member::One(x.clone())), None, &mut out)?;
                }
                self.walked(out, span)
            }
            _ => unreachable!("`is_written_choice`"),
        }
    }

    /// What the `in` parts from `k` on give where part `k` walks `l`, a set of lists rather
    /// than one list (section 7: walking a set of lists walks every list in it): the set of
    /// what each list in it gives.
    ///
    /// - A union of sets of lists that is one set of lists, members in one set and lengths in
    ///   a set of lengths, is walked as that set: `[] | [Str]` is `[Str; 0..=1]`
    ///   (`merged_lists`), so the texts of a page do not multiply the cases.
    /// - Any other union: each alternative walked, and the union of what each gives.
    /// - A list written member by member (its members may be sets, its rest a set of lists):
    ///   each member in turn, then its rest.
    /// - Any other set of lists (`[Str; _]`, `_`): some member of it, in the set its members
    ///   are in; the lists made are lists of what that member gives, as long as those walked
    ///   when each member gives one.
    fn walk_lists(
        &mut self,
        f: &ast::For,
        k: usize,
        env: &Env,
        names: &Locals,
        l: V,
        span: Span,
    ) -> R<V> {
        // a list chosen as the program runs: what each gives, chosen the same way
        if let V::Choice(c, a, b) = &l {
            let (c, a, b) = (*c, (**a).clone(), (**b).clone());
            let x = self.walk_lists(f, k, env, names, a, span)?;
            let y = self.walk_lists(f, k, env, names, b, span)?;
            return Ok(self.choice(c, x, y));
        }
        if let V::Union(alts) = &l {
            let alts: Vec<V> = alts.iter().cloned().collect();
            if let Some(m) = self.merged_lists(&alts)? {
                return self.walk_lists(f, k, env, names, m, span);
            }
            let mut each = Vec::with_capacity(alts.len());
            for a in alts {
                each.push(self.walk_lists(f, k, env, names, a, span)?);
            }
            return Ok(V::union(each));
        }
        if let V::List(lv) = &l {
            let lv = lv.clone();
            let mut out = Vec::new();
            for x in lv.items.iter() {
                self.walk_member(f, k, env, names, x, &mut out)?;
            }
            if let Some(t) = &lv.tail {
                out.push(SeqPart::Many(self.walk_lists(f, k, env, names, t.clone(), span)?));
            }
            return self.walked(out, span);
        }
        if is_list_value(&l) {
            let mut out = Vec::new();
            match self.list_ends(&l)? {
                Some(true) => {
                    for x in self.list_items(&l, span)?.unwrap_or_default() {
                        self.for_clauses(f, k, env, names.clone(), Some(Member::One(x)), None, &mut out)?;
                    }
                }
                Some(false) => return super::lists::endless(span),
                None => return unsupported(span, "walking this list"),
            }
            return self.walked(out, span);
        }
        if !self.maybe_lists(&l)? {
            return err("E-NOT-LIST", span, "`for` walks a list, and this is not one");
        }
        // one `in` part: what `walk_set` gives, which keeps the lengths of those walked
        if k == 0 && f.clauses.len() == 1 {
            let pattern = self.clause_pattern(&f.clauses[0]);
            // a value not known among sets of lists, in a set that holds other values too
            // (`_`, a field asked again inside itself): walked as the lists of its set, as a
            // later `in` part walks it (below, some member of it) and as `_` is walked
            let l = match &l {
                V::Res(_, s)
                    if self.res_member_set(s).is_none() && super::sets::may_hold_non_list(s) =>
                {
                    let every = self.every_list_set()?;
                    self.meet((**s).clone(), every, span)?
                }
                _ => l,
            };
            return self.walk_set(f, pattern, env, l, span);
        }
        let member_set = match &l {
            V::Res(_, s) => self.res_member_set(s),
            other => self.res_member_set(other),
        };
        let member = self.some_member(member_set.unwrap_or(V::Any))?;
        let mut out = Vec::new();
        self.for_clauses(f, k, env, names.clone(), Some(Member::One(member)), None, &mut out)?;
        let mut members = Vec::new();
        for p in &out {
            match p {
                SeqPart::One(v) => members.push(set_of_member(v)),
                SeqPart::Many(v) => match self.lists_member_set(v) {
                    Some(m) => members.push(m),
                    None => members.push(V::Any),
                },
                SeqPart::Rep { .. } => members.push(V::Any),
            }
        }
        if members.is_empty() {
            return Ok(super::lists::empty_list());
        }
        let each = self.lists_of(V::union(members))?;
        // one member made for each member walked: as long as those walked
        if matches!(out.as_slice(), [SeqPart::One(_)]) {
            let mut parts = vec![each];
            parts.extend(self.len_parts(&l));
            return Ok(V::inter(parts));
        }
        Ok(each)
    }

    /// One member of a list walked by `walk_lists`: a value as it is, a set as some member of
    /// it (whose fields can be read); what a set gives is a set.
    fn walk_member(
        &mut self,
        f: &ast::For,
        k: usize,
        env: &Env,
        names: &Locals,
        x: &V,
        out: &mut Vec<SeqPart>,
    ) -> R<()> {
        if x.is_value() {
            return self.for_clauses(f, k, env, names.clone(), Some(Member::One(x.clone())), None, out);
        }
        let m = self.some_member(x.clone())?;
        let start = out.len();
        self.for_clauses(f, k, env, names.clone(), Some(Member::One(m)), None, out)?;
        for p in &mut out[start..] {
            if let SeqPart::One(v) = p {
                *p = SeqPart::One(set_of_member(v));
            }
        }
        Ok(())
    }

    /// Some member of the set `s`: a symbol in it, whose fields can be read (`_` stays `_`).
    fn some_member(&mut self, s: V) -> R<V> {
        if matches!(s, V::Any) {
            return Ok(V::Any);
        }
        let d = self.to_desc(&s);
        let t = self.fresh_sym(d);
        self.res_in(t, s)
    }

    /// The set the members of every list in `v` are in, when it can be said.
    fn lists_member_set(&mut self, v: &V) -> Option<V> {
        match v {
            V::List(l) => {
                let mut ms: Vec<V> = l.items.iter().map(set_of_member).collect();
                if let Some(t) = &l.tail {
                    ms.push(self.lists_member_set(t)?);
                }
                Some(V::union(ms))
            }
            V::Union(xs) => {
                let ms: Option<Vec<V>> = xs.iter().map(|x| self.lists_member_set(x)).collect();
                ms.map(V::union)
            }
            V::Res(_, s) => self.res_member_set(s),
            other => self.res_member_set(other),
        }
    }

    /// A union of sets of lists as one set of lists, when it is the same set: lists whose
    /// members are each in one set, of the lengths of the alternatives. `[] | [Str]` is
    /// `[Str; 0..=1]`, and `[A] | [B]` is `[A | B]`; `[A, A] | [B, B]` is not `[A | B; 2]` (it
    /// has no `[A, B]`), so the members must be one set unless no list is longer than one.
    /// `None` when the union is not one such set.
    fn merged_lists(&mut self, alts: &[V]) -> R<Option<V>> {
        // each alternative as the sets of its members and its length (`None`: any length)
        let mut shapes: Vec<(Vec<V>, Option<usize>)> = Vec::new();
        for a in alts {
            match a {
                V::List(l) if l.tail.is_none() => {
                    shapes.push((l.items.iter().map(set_of_member).collect(), Some(l.items.len())))
                }
                V::ListSet(ls) if ls.source_name.as_deref() == Some("List") => {
                    shapes.push((vec![ls.member.clone()], None))
                }
                _ => return Ok(None),
            }
        }
        let members: Vec<V> = shapes.iter().flat_map(|(ms, _)| ms.iter().cloned()).collect();
        let short = shapes.iter().all(|(_, n)| matches!(n, Some(0 | 1)));
        if !short {
            // every member in one set: each the same set as the first
            if let Some(first) = members.first().cloned() {
                for m in &members[1..] {
                    if !(self.includes(m, &first)? && self.includes(&first, m)?) {
                        return Ok(None);
                    }
                }
            }
        }
        let member = if members.is_empty() { V::Never } else { V::union(members) };
        if member.is_never() {
            // only empty lists
            return Ok(Some(super::lists::empty_list()));
        }
        let each = self.lists_of(member)?;
        if shapes.iter().any(|(_, n)| n.is_none()) {
            return Ok(Some(each));
        }
        let lens: Vec<crate::value::Rat> = shapes
            .iter()
            .map(|(_, n)| crate::value::rat(n.unwrap() as i64))
            .collect();
        let n = V::nums(super::numset::NumSet::points(lens));
        let len = self.len_set(n);
        Ok(Some(V::inter(vec![each, len])))
    }

    /// `[e for p in xs for …]`
    pub fn eval_list_for(&mut self, f: &ast::For, env: &Env, span: Span) -> R<V> {
        let clause = &f.clauses[0];
        let ast::Clause { list, .. } = clause;
        let in_braces = std::mem::take(&mut self.walk_in_braces);
        let src = self.eval(list, env)?;
        let src = match src {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        // working out only the set a field says it is in (`declare`), where a `match` gives
        // `_`: a walk of `_` gives `_` too
        if self.declare > 0 && matches!(src, V::Any) {
            return Ok(V::Any);
        }
        // a name of the file that the exported struct being lowered reads, walked: the walk
        // reads its members, so it is one value, the struct's field of that name (`need`)
        let src = match self.export_read_of(&src) {
            Some(_) => self.need(src, list.span)?,
            None => src,
        };
        // a struct walked as `[name, value]` pairs: each value is worked out when its name is
        // read, so a walk that keeps some members by their names reads only their values
        self.walk_kind(&src, clause)?;
        if let Some((sv, fields)) = self.struct_walk(&src, clause, env, &Locals::default(), list.span)? {
            // (a value that needs the field being worked out is empty, as `a: a + 1` is,
            // and the list that holds it has no value where it is needed)
            let mut out = Vec::new();
            for field in fields {
                let m = Member::Field(sv.clone(), field);
                self.for_clauses(f, 0, env, Locals::default(), Some(m), None, &mut out)?;
            }
            return self.walked(out, span);
        }
        let src = self.walk_order(src, in_braces, list.span)?;
        self.walk_list(f, env, src, span)
    }

    /// `[e for p in xs for …]` with `xs` worked out (in its order).
    fn walk_list(&mut self, f: &ast::For, env: &Env, src: V, span: Span) -> R<V> {
        let clause = &f.clauses[0];
        let ast::Clause { list, .. } = clause;
        // a list chosen as the program runs: the walk of the list chosen, each worked out
        // as it is (`[x, ..xs]` with `xs` chosen is `[x, ..a]` or `[x, ..b]`)
        let src = match &src {
            V::List(l) if matches!(&l.tail, Some(V::Choice(..))) => {
                let Some(V::Choice(c, a, b)) = l.tail.clone() else { unreachable!() };
                let x = self.make_list(l.items.clone(), Some((*a).clone()));
                let y = self.make_list(l.items.clone(), Some((*b).clone()));
                self.choice(c, x, y)
            }
            _ => src,
        };
        if let V::Choice(c, a, b) = &src {
            let lists = |x: &V| matches!(x, V::List(_) | V::Choice(..));
            if lists(a) && lists(b) {
                let (c, a, b) = (*c, (**a).clone(), (**b).clone());
                let x = self.walk_list(f, env, a, span)?;
                let y = self.walk_list(f, env, b, span)?;
                return Ok(self.choice(c, x, y));
            }
        }
        // a choice of lists that are not written out: a list not known when compiling
        let src = match self.chosen_list(&src, list.span)? {
            Some(l) => l,
            None => src,
        };
        match &src {
            V::Never => {
                return self.empty_needed(span, "`for` walks a list, and this set is empty");
            }
            V::Lazy(_) => {
                // the list walked is the one being worked out: its members are read later
                return Ok(self.lazy_for(f, env, src));
            }
            _ => {}
        }
        // `for` walks lists only, and says which (section 7)
        self.walks_a_list(&src, list.span)?;
        // a list that arrives while the program runs: walked as the program runs
        if let V::Res(t, set) = &src {
            if let Some(member) = self.res_member_set(set) {
                let t = *t;
                let set = (**set).clone();
                return self.for_residual(f, env, t, member, Some(set), span);
            }
        }
        // a union of sets of lists (`[] | [Str]`, what a `match` on a set gives): one set of
        // lists where it is the same set, else every alternative walked; a choice between
        // sets of lists: each walked; a set of lists walked with more `in` parts after it
        if matches!(src, V::Union(_) | V::Choice(..)) || (!is_list_value(&src) && f.clauses.len() > 1) {
            if self.maybe_lists(&src)? {
                return self.walk_lists(f, 0, env, &Locals::default(), src, list.span);
            }
        }
        if !is_list_value(&src) {
            let pattern = self.clause_pattern(clause);
            return self.walk_set(f, pattern, env, src, list.span);
        }
        if self.list_ends(&src)? != Some(true) {
            // keeping only some members of a list with no end: the next member kept may
            // never come, so a read of it might not end (section 8: every read ends)
            if self.list_ends(&src)? == Some(false) && super::lists::for_chooses(f) {
                return Err(super::Error::new(
                    "E-NO-END",
                    span,
                    "this `for` keeps only some members of a list that has no end, so its next member may never come",
                )
                .with_because("every read ends (section 8)")
                .with_help("take a part of the list first: `xs[..n]`"));
            }
            return Ok(self.lazy_for(f, env, src));
        }
        // a long range is not laid out: its walk is worked out a member at a time, as read
        if matches!(&src, V::Gen(g, _) if matches!(g.kind, GenKind::Count { .. }))
            && self.list_count(&src, span)? > 100_000
        {
            return Ok(self.lazy_for(f, env, src));
        }
        // nor is a walk of a range whose members are copies of a value (`{ ..s, steps: ^steps[k..]
        // }`, a value at each of its steps): each is worked out as it is read, so reading one
        // step back is one copy, not one for every step
        let copies = matches!(&f.body.kind, ast::ExprKind::Struct { entries } if entries.iter().any(|e| matches!(e, ast::Entry::Copy { .. })));
        if copies && f.clauses.len() == 1 && matches!(&src, V::Gen(g, _) if matches!(g.kind, GenKind::Count { .. })) {
            return Ok(self.lazy_for(f, env, src));
        }
        // Try to work every member out now. A member that reads a name being worked out (a
        // list that reads itself), or that cannot be worked out, waits until it is read.
        let before = self.busy_seen;
        let saved_lenient = self.lenient;
        let attempt = (|| -> R<Vec<SeqPart>> {
            let items = self.list_items(&src, span)?.unwrap_or_default();
            // the same walk in the same place as the last one, of a list that only grew:
            // its members go on from that one's (`vol.rs`, `walk_again`)
            let (from, mut out) = self.walk_again(f, env, &items);
            self.vol_push();
            let within = RefCell::new(None);
            let r = (|| {
                for x in &items[from..] {
                    self.for_first_member(f, env, x.clone(), Some(&within), &mut out)?;
                }
                Ok(())
            })();
            let (read_log, root) = self.vol_pop2();
            if root {
                self.vol_read_root();
            }
            self.walked_now(f, env, items, &out, read_log || r.is_err());
            r?;
            Ok(out)
        })();
        self.lenient = saved_lenient;
        match attempt {
            Ok(out) if self.busy_seen == before => self.walked(out, span),
            // a name that is nowhere, or a pattern that can never match, is wrong however
            // the members are read
            Err(e) if e.code == "E-NAME" || e.code == "E-PATTERN-NEVER" => Err(e),
            Ok(_) | Err(_) => Ok(self.lazy_for(f, env, src)),
        }
    }

    /// What a `for` walks, in its order. A list is walked as it is. A set of whole numbers
    /// with a least member is walked from it up (a range, `0..5` and `0..`; `Nat`; `in [3,
    /// 1]` walks 1 then 3): whole numbers have an order. In braces a set that can be listed
    /// is walked through its members, since a struct's fields have no order. Anything else
    /// is left for `walks_a_list` to refuse.
    /// A struct is walked as its `[name, value]` pairs, `for [k, v] in s`, and anything else
    /// as its members, `for x in xs` (section 7).
    pub(crate) fn walk_kind(&mut self, src: &V, clause: &ast::Clause) -> R<()> {
        let is_struct = match src {
            V::Struct(sv) => !self.struct_is_list(sv)?,
            V::Map(_) | V::Fields(_) => true,
            // a value that arrives: a struct or a map when it is not a list (a record the
            // library's `List` made is one)
            V::Res(_, set) => {
                // (and a value that may be anything, `_`, may be a list)
                !matches!(&**set, V::Any)
                    && self.res_member_set(set).is_none()
                    && !matches!(&**set, V::Struct(s) if self.struct_is_list(s)?)
            }
            _ => false,
        };
        let known_struct = is_struct && !matches!(src, V::Res(..));
        // (`[k, v] in s`: a struct walked as its `[name, value]` pairs, OPEN_QUESTIONS 145)
        let pairs = matches!(&clause.pattern.kind, ast::PatternKind::List { items, rest: None } if items.len() == 2);
        if known_struct && !clause.fields && !pairs {
            return err(
                "E-WALK",
                clause.span,
                "a struct is walked as its entries, each a key and a value: `for [k, v] in s`",
            );
        }
        // `k: v in s` over a struct, the walk of fields question 145 replaced: a struct is
        // walked as its pairs, and `x: P` is a member narrowed, which over a struct would
        // narrow the pair, so the old reading is refused, with the pair to write
        if clause.fields && is_struct {
            let help = match clause.field_patterns() {
                Some((k, v)) => format!("write the pair: `for [{k}, {v}] in …`"),
                None => "write the pair: `for [k, v] in s`".to_string(),
            };
            return Err(super::Error::new(
                "E-WALK",
                clause.span,
                "a struct is walked as its `[name, value]` pairs, and `k: v` is a member narrowed, not a pair",
            )
            .with_help(help));
        }
        if clause.fields {
            self.walks_struct.insert(clause as *const ast::Clause as usize, is_struct);
        }
        Ok(())
    }

    /// Whether a struct value is a list: made with the library's `List` (a record whose
    /// entries are at `0..len`, OPEN_QUESTIONS 159), what a list is. What its fields are called
    /// says nothing: a program may name its own `first` or `len`, and `main`, the struct of
    /// its names, is then still walked as its entries.
    pub(crate) fn struct_is_list(&mut self, sv: &StructV) -> R<bool> {
        let makers = self.list_makers()?;
        Ok(made_by(sv, &makers))
    }

    /// The literal of the library's `List`, what every list is made with: found once it has a
    /// value, and kept (`list_shape_keys`).
    pub(crate) fn list_makers(&mut self) -> R<Rc<Vec<usize>>> {
        if let Some(k) = &self.list_shape_keys {
            return Ok(k.clone());
        }
        let mut keys = Vec::new();
        let mut all = true;
        for name in ["List"] {
            let Some(i) = self.lib_by_name.get(name).copied() else { continue };
            // (one being worked out has made no value yet: asking would count as reading a
            // name being worked out, and leave a walk around it waiting; a struct made with
            // it is then not among those asked about yet, and the keys are not kept)
            if matches!(*self.defs[i].state.borrow(), super::eval::DefState::Busy) {
                all = false;
                continue;
            }
            if let V::Struct(s) = self.name_value(i)? {
                keys.extend(s.lit_keys());
            }
        }
        let keys = Rc::new(keys);
        if all {
            self.list_shape_keys = Some(keys.clone());
        }
        Ok(keys)
    }

    /// Whether `v` may be a set of lists: not a value or set known to be something else (a
    /// number, a text, a struct not made with `List`). `_` may be.
    pub(crate) fn maybe_lists(&mut self, v: &V) -> R<bool> {
        Ok(match v {
            V::Val(_) | V::Ty(_) | V::Cmp(..) | V::Num(_) | V::Regex(_) => false,
            V::Struct(sv) => self.struct_is_list(sv)?,
            V::Union(xs) => {
                for x in xs.iter() {
                    if !self.maybe_lists(x)? {
                        return Ok(false);
                    }
                }
                true
            }
            V::Any | V::Lazy(_) => true,
            // a symbol: by the set it is in
            V::Res(_, s) => self.maybe_lists(s)?,
            V::Choice(_, a, b) => self.maybe_lists(a)? && self.maybe_lists(b)?,
            other => !super::sets::may_hold_non_list(other),
        })
    }

    /// The pattern an `in` part walks with: `k: v` over a struct is its fields' `[k, v]`;
    /// over anything else the member `k` narrowed by `v` (`walk_kind` says which).
    pub(crate) fn clause_pattern<'a>(&self, clause: &'a ast::Clause) -> &'a ast::Pattern {
        let key = clause as *const ast::Clause as usize;
        match (&clause.member, self.walks_struct.get(&key)) {
            (Some(m), None | Some(false)) => m,
            _ => &clause.pattern,
        }
    }

    pub(crate) fn walk_order(&mut self, src: V, in_braces: bool, span: Span) -> R<V> {
        match &src {
            // a struct is walked as its entries, each a `[key, value]` pair in key order
            // (numbers first, then texts), never its fields (OPEN_QUESTIONS 159, `entries.rs`)
            V::Struct(sv) if !self.struct_is_list(sv)? => {
                let sv = sv.clone();
                self.entries_of(&sv, span)
            }
            // a record `List` made is walked as the list it is: its members, in position order
            V::Struct(sv) => {
                let sv = sv.clone();
                match self.struct_list_value(&sv, span)? {
                    Some(l) => Ok(l),
                    // (a set of lists, `done: List` where nobody narrows it: the set of lists
                    // it is, walked as one)
                    None => self.member_of_list_set(src.clone()),
                }
            }
            // `s.fields`: its fields, each a `[name, value]` pair, names in order (numbers
            // first, then the others alphabetically)
            V::Fields(sv) => {
                let sv = sv.clone();
                self.fields_of(&sv, span)
            }
            // a map whose names arrive while the program runs: its entries, as the program runs
            V::Map(m) => {
                let m = m.clone();
                self.map_pairs(&m, span)
            }
            V::Listed(l) => {
                if super::lists::is_range_walk(self, &l.list) {
                    return Ok(l.list.clone());
                }
                let l = l.clone();
                let ms = self.listed_members(&l, span)?;
                if in_braces {
                    return Ok(ms);
                }
                // whole numbers, known: from the least up
                if let Some(items) = self.list_items(&ms, span)? {
                    let mut nums = Vec::new();
                    for x in &items {
                        match x {
                            V::Val(Value::Num(n)) if crate::value::is_whole(n) => {
                                nums.push(n.clone())
                            }
                            _ => return Ok(src),
                        }
                    }
                    nums.sort();
                    return Ok(list_of(
                        nums.into_iter().map(|n| V::Val(Value::Num(n))).collect(),
                    ));
                }
                Ok(src)
            }
            V::Ty(d) => match &**d {
                crate::value::Desc::Range {
                    lo: Some(lo),
                    hi,
                    whole: true,
                } => {
                    let lo = lo.ceil();
                    let to = hi.as_ref().map(|h| h.floor() + crate::value::rat(1));
                    Ok(V::Gen(
                        new_gen(GenKind::Count { from: lo, to }),
                        0,
                    ))
                }
                _ => Ok(src),
            },
            // whole numbers in several runs (`Int: % 2 == 0: >= 0: < 10`): from the least
            // up, when they are not too many to lay out
            V::Num(ns) if ns.is_whole() => match ns.members(100_000) {
                Some(mut ms) => {
                    ms.sort();
                    Ok(list_of(ms.into_iter().map(|n| V::Val(Value::Num(std::rc::Rc::new(n)))).collect()))
                }
                None => Ok(src),
            },
            _ => Ok(src),
        }
    }

    /// `for` walks lists and structs (a struct as its `[name, value]` pairs), and nothing else
    /// (section 7). A set made from a list keeps its members in its field `members`, and a
    /// text its characters in `chars`; the program says which it walks.
    fn walks_a_list(&mut self, src: &V, span: Span) -> R<()> {
        let why = match src {
            V::Listed(_) => "a set whose members have no order: walk the list of its members, `s.members`, or walk it in braces, where order does not matter",
            V::Val(Value::Str(_)) => "a text: walk its characters, `t.chars`",
            _ => return Ok(()),
        };
        err(
            "E-NOT-LIST",
            span,
            format!("`for` walks a list, and this is {why}"),
        )
    }

    fn lazy_for(&mut self, f: &ast::For, env: &Env, source: V) -> V {
        let g = new_gen(GenKind::For {
            f: AstRef(f as *const ast::For),
            env: env.clone(),
            source,
        });
        V::Gen(g, 0)
    }

    /// Walking a set of lists, not one list (section 7, "Walking a set of lists"): a set of
    /// lists as long as those walked. `[Int32; _]` is every list of `Int32`s
    /// that ends.
    fn walk_set(
        &mut self,
        f: &ast::For,
        pattern: &ast::Pattern,
        env: &Env,
        src: V,
        span: Span,
    ) -> R<V> {
        // (a struct is a list when `List` made it, not by what its fields are called)
        let not_list = |ev: &mut Self, a: &V| -> R<bool> {
            Ok(match a {
                V::Val(_) | V::Ty(_) | V::Cmp(..) => true,
                V::Struct(sv) => !ev.struct_is_list(sv)?,
                _ => false,
            })
        };
        if not_list(self, &src)?
            || (!matches!(src, V::Lazy(_) | V::Any) && super::sets::may_hold_non_list(&src))
        {
            return err(
                "E-NOT-LIST",
                span,
                "`for` walks a list, and this is not one",
            );
        }
        if let V::Union(alts) = &src {
            for a in alts.iter() {
                if not_list(self, a)? {
                    return err(
                        "E-NOT-LIST",
                        span,
                        "`for` walks a list, and this is not one",
                    );
                }
            }
        }
        if f.clauses.len() > 1 {
            return unsupported(
                span,
                "more `in` parts when walking a set of lists",
            );
        }
        let mut m = Locals::default();
        // a member, as a value not known yet in the members' set: its fields can be read
        // (`[m.upper for m in [Str; _]]`)
        let member_set = self.res_member_set(&src).unwrap_or(V::Any);
        let member_value = if matches!(member_set, V::Any) {
            V::Any
        } else {
            let d = self.to_desc(&member_set);
            let t = self.fresh_sym(d);
            self.res_in(t, member_set.clone())?
        };
        // whether every member fits the pattern: then the lists made are as long as those
        // walked; otherwise they may be shorter, and are any lists that end
        let mut all_fit = true;
        match &pattern.kind {
            ast::PatternKind::Any => {}
            // the name is some member: in the set the members are in
            ast::PatternKind::Name(n) if !self.pattern_reads(&n.name, env)? => {
                m.insert(graph_syntax::book::Sym::new(&n.name), member_value.clone());
            }
            _ => {
                // the pattern taken over the set of the members (`[k, v]` over `[Str, Str]`):
                // each name is the set of what it names in a member
                let mut binds = Vec::new();
                let fit = match self.walk(&member_value, pattern, env, &mut binds, true) {
                    // `e: on`, with a set the compiler cannot compare a member with yet (a
                    // struct set narrowed by what arrives): some members may fit, and `e` is
                    // some member
                    Err(e) if e.code == "E-UNSUPPORTED" => match &pattern.kind {
                        ast::PatternKind::Within { pattern: inner, .. } => match &inner.kind {
                            ast::PatternKind::Name(n) => {
                                binds = vec![(graph_syntax::book::Sym::new(&n.name), member_value.clone())];
                                Fit::Partly
                            }
                            _ => return Err(e),
                        },
                        _ => return Err(e),
                    },
                    other => other?,
                };
                if fit == Fit::No {
                    return Ok(super::lists::empty_list());
                }
                all_fit = fit == Fit::Yes;
                for (k, v) in binds {
                    m.insert(graph_syntax::book::Sym::from(k), v);
                }
            }
        }
        let env2 = push(env, Frame::Local(m));
        let member = self.eval(&f.body, &env2)?;
        // what each member gives, as a set: a value not known is in its set
        let member = set_of_member(&member);
        if matches!(src, V::Res(..)) {
            return unsupported(span, "walking a list that is a set of many lists");
        }
        let source_name = match &f.clauses[0].list.kind {
            ast::ExprKind::Name(n) => Some(n.name.to_string()),
            _ => None,
        };
        let (source, source_name) = if all_fit {
            (src, source_name)
        } else {
            match self.lib_by_name.get("List").copied() {
                Some(i) => {
                    let v = self.name_value(i)?;
                    (self.top_ref(v), Some("List".to_string()))
                }
                None => (V::Any, None),
            }
        };
        Ok(V::ListSet(Rc::new(ListSetV {
            source_name,
            source,
            member,
        })))
    }

    /// What one member of the first `in` part gives: every combination with the other `in`
    /// parts whose patterns fit, each written by the body.
    /// The members the first `in` part's member `x` gives. `within` keeps the set of the
    /// part's pattern `x: set` for the next member of the same walk, once worked out (it is
    /// worked out where the pattern is, not from the member).
    pub fn for_first_member(
        &mut self,
        f: &ast::For,
        env: &Env,
        x: V,
        within: Option<&RefCell<Option<V>>>,
        out: &mut Vec<SeqPart>,
    ) -> R<()> {
        let names = Locals::default();
        self.for_clauses(f, 0, env, names, Some(Member::One(x)), within, out)
    }

    /// A struct walked by a pattern `[k, v]` whose second part is a new name or `_`: the
    /// struct (as it is used where a struct is needed) and its field names in the walk's
    /// order (numbers first, in order, then the others alphabetically). Each member's value
    /// is then the field itself, worked out when `v` is read (`Frame::Member`). `None` for
    /// anything else, which is walked as a list of pairs (`walk_order`).
    fn struct_walk(
        &mut self,
        src: &V,
        clause: &ast::Clause,
        env: &Env,
        names: &Locals,
        _span: Span,
    ) -> R<Option<(Rc<StructV>, Vec<String>)>> {
        let (sv, fields) = match src {
            V::Struct(sv) => (sv, false),
            V::Fields(sv) => (sv, true),
            _ => return Ok(None),
        };
        self.note_read_all(&V::Struct(sv.clone()));
        if !fields && self.struct_is_list(sv)? {
            return Ok(None);
        }
        let Some((_, value)) = clause.field_patterns() else {
            return Ok(None);
        };
        match &value.kind {
            ast::PatternKind::Any => {}
            ast::PatternKind::Name(n) => {
                if names.contains_key(&n.name) || self.pattern_reads(&n.name, env)? {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
        // (whether the struct has a value is asked where it is held, and of each value
        // where the walk reads it: the names are known without working anything out)
        let sv = sv.clone();
        // its fields (`s.fields`, with the members statements whose path begins with a pattern
        // give it), or its entries (OPEN_QUESTIONS 159)
        let names = if fields {
            self.field_names(&sv, _span)?
        } else {
            if !super::entries::has_entries(&sv) {
                return Err(self.walk_no_entries(_span));
            }
            self.entry_names(&sv, _span)?
        };
        Ok(Some((sv, names)))
    }

    #[allow(clippy::too_many_arguments)]
    fn for_clauses(
        &mut self,
        f: &ast::For,
        k: usize,
        env: &Env,
        names: Locals,
        first: Option<Member>,
        within: Option<&RefCell<Option<V>>>,
        out: &mut Vec<SeqPart>,
    ) -> R<()> {
        if k == f.clauses.len() {
            let env2 = push(env, Frame::Local(names));
            let v = self.eval(&f.body, &env2)?;
            out.push(SeqPart::One(v));
            return Ok(());
        }
        match &f.clauses[k] {
            ast::Clause { list, span, .. } => {
                let members = match first {
                    Some(x) => vec![x],
                    None => {
                        let env2 = push(env, Frame::Local(names.clone()));
                        let l = self.eval(list, &env2)?;
                        // (only the set a field says it is in, `declare`: a walk of `_` is `_`)
                        if self.declare > 0 && matches!(l, V::Any) {
                            out.push(SeqPart::Many(V::Any));
                            return Ok(());
                        }
                        self.walk_kind(&l, &f.clauses[k])?;
                        if let Some((sv, fields)) = self.struct_walk(&l, &f.clauses[k], &env2, &names, *span)? {
                            for field in fields {
                                let m = Some(Member::Field(sv.clone(), field));
                                self.for_clauses(f, k, env, names.clone(), m, None, out)?;
                            }
                            return Ok(());
                        }
                        let l = self.walk_order(l, false, *span)?;
                        // a list chosen as the program runs between lists written out: what
                        // this part and those after it give for each, chosen in its place
                        if k > 0 && is_written_choice(&l) {
                            let part = self.walk_choice(f, k, env, &names, &l, *span)?;
                            out.push(SeqPart::Many(part));
                            return Ok(());
                        }
                        let l = match self.chosen_list(&l, *span)? {
                            Some(l) => l,
                            None => l,
                        };
                        // a list that arrives while the program runs: what this part and
                        // those after it give, as the program runs, in its place
                        if let V::Res(_, set) = &l {
                            if k > 0 && self.res_member_set(set).is_some() {
                                let (t, member) = self.for_rest_vec(f, k, env, names, *span)?;
                                out.push(SeqPart::Many(self.res_list(t, member)?));
                                return Ok(());
                            }
                        }
                        self.walks_a_list(&l, *span)?;
                        // a set of lists, not one list: every list in it is walked, and this
                        // part and those after it give the set of what each gives
                        if !is_list_value(&l) && k > 0 && self.maybe_lists(&l)? {
                            let part = self.walk_lists(f, k, env, &names, l, *span)?;
                            out.push(SeqPart::Many(part));
                            return Ok(());
                        }
                        if !is_list_value(&l) {
                            return err(
                                "E-NOT-LIST",
                                *span,
                                "`for` walks a list, and this is not one",
                            );
                        }
                        match self.list_ends(&l)? {
                            Some(true) => self
                                .list_items(&l, *span)?
                                .unwrap_or_default()
                                .into_iter()
                                .map(Member::One)
                                .collect(),
                            Some(false) => return super::lists::endless(*span),
                            None => {
                                return unsupported(
                                    *span,
                                    "walking a list that is a set of many lists",
                                )
                            }
                        }
                    }
                };
                let pattern = self.clause_pattern(&f.clauses[k]);
                // the set of a pattern `x: set` is worked out where the pattern is, so it is
                // the same for every member: worked out once, at the first (and kept for the
                // next member of the walk, `within`)
                let here = RefCell::new(None);
                let within = within.unwrap_or(&here);
                // (the names so far, the same for every member: one scope for them all)
                let env2 = push(env, Frame::Local(names.clone()));
                for x in members {
                    let env2 = &env2;
                    let mut binds = Vec::new();
                    // a struct's member: its name is taken apart now, and its value is the
                    // field, read when the name the pattern gives it is
                    let mut env_in = env.clone();
                    let fit = match (&x, &pattern.kind) {
                        (Member::Field(of, field), ast::PatternKind::List { items, .. }) => {
                            if let ast::PatternKind::Name(n) = &items[1].kind {
                                env_in = push(
                                    env,
                                    Frame::Member {
                                        name: n.name.to_string(),
                                        of: of.clone(),
                                        field: field.clone(),
                                    },
                                );
                            }
                            let name = super::entries::member_key_value(field);
                            self.walk(&name, &items[0], &env2, &mut binds, true)?
                        }
                        (Member::Field(..), _) => unreachable!("`struct_walk` gives these to a pattern of two parts"),
                        (Member::One(x), ast::PatternKind::Within { .. }) => {
                            let kept = within.borrow().clone();
                            let set = match kept {
                                Some(s) => s,
                                None => {
                                    let (s, _) = self.within_set(pattern, &env2, true)?;
                                    *within.borrow_mut() = Some(s.clone());
                                    s
                                }
                            };
                            let inner = super::matching::within_inner(pattern);
                            self.walk_within(x, pattern, inner, &set, &env2, &mut binds, true)?
                        }
                        (Member::One(x), _) => self.walk(x, pattern, &env2, &mut binds, true)?,
                    };
                    let env = &env_in;
                    match fit {
                        Fit::No => continue,
                        Fit::Yes => {}
                        _ => {
                            return unsupported(
                                *span,
                                "a `for` pattern whose fit is decided as the program runs",
                            )
                        }
                    }
                    let Some(n2) = self.for_join(&names, binds, *span)? else {
                        continue;
                    };
                    self.for_clauses(f, k + 1, env, n2, None, None, out)?;
                }
                Ok(())
            }
        }
    }

    /// The names of the `for` with those a pattern made added. A name said twice must be the
    /// same in both: when nothing is in both, the combination is left out (`None`).
    fn for_join(
        &mut self,
        names: &Locals,
        binds: Vec<(Sym, V)>,
        span: Span,
    ) -> R<Option<Locals>> {
        let mut n2 = names.clone();
        for (n, v) in binds {
            let v = match n2.remove(&n) {
                Some(old) => self.meet(old, v, span)?,
                None => v,
            };
            match &v {
                V::Never => return Ok(None),
                V::Guarded(..) => {
                    return unsupported(
                        span,
                        "joining two walks on sets of many values",
                    )
                }
                _ => {}
            }
            n2.insert(graph_syntax::book::Sym::from(n), v);
        }
        Ok(Some(n2))
    }

    /// `name[k for p in xs]: v`: the struct the `[name, value]` pairs give, or `NotUnique`.
    pub fn eval_struct_for(&mut self, f: &ast::For, env: &Env, span: Span) -> R<V> {
        // over a set of names that cannot be listed: a rule, not fields (`rules.rs`)
        if let Some(r) = self.struct_rule(f, env, span)? {
            return Ok(r);
        }
        self.walk_in_braces = true;
        let pairs = self.eval_list_for(f, env, span);
        self.walk_in_braces = false;
        let pairs = pairs?;
        // pairs that arrive while the program runs: a map, or `NotUnique` (section 10)
        if let V::Res(t, set) = &pairs {
            if let Some(member) = self.res_member_set(set) {
                let t = *t;
                return self.map_of_pairs(t, &member, span);
            }
        }
        // pairs of a set of lists (a definition, `Rates[k for [k, v] in [[Str, F64]; _]]: v`):
        // the maps they may give, a value not known yet
        if let V::ListSet(ls) = &pairs {
            let member = ls.member.clone();
            let d = self.to_desc(&pairs);
            let t = self.fresh_sym(d);
            // as a set: every map the pairs give (a map not known yet, a symbol of its own,
            // read where a field holds it), and `NotUnique`
            let set_of = |ev: &mut Ev, v: V| -> V {
                match v {
                    V::Map(m) => {
                        let d = ev.cx.term_desc[m.term as usize].clone();
                        let t = ev.fresh_sym(d);
                        V::Map(Rc::new(super::maps::MapV {
                            term: t,
                            key: m.key.clone(),
                            value: m.value.clone(),
                            known: m.known.clone(),
                        }))
                    }
                    other => other,
                }
            };
            // every pair gives one value (`[m, None]`): a name given twice gives it the same
            // value, so the pairs always make a map
            let one_value = matches!(&member, V::List(l) if l.items.len() == 2 && matches!(l.items[1], V::Val(_)));
            return Ok(match self.map_of_pairs(t, &member, span)? {
                V::Choice(_, a, _) if one_value => set_of(self, (*a).clone()),
                V::Choice(_, a, b) => {
                    let a = set_of(self, (*a).clone());
                    let b = set_of(self, (*b).clone());
                    V::union(vec![a, b])
                }
                other => set_of(self, other),
            });
        }
        let Some(items) = self.list_items(&pairs, span)? else {
            return match self.list_ends(&pairs)? {
                Some(false) => super::lists::endless(span),
                _ => unsupported(span, "a map from pairs that arrive while the program runs"),
            };
        };
        let mut fields: Vec<(String, V)> = Vec::new();
        for p in items {
            let name = self.get_field(p.clone(), "first", span)?;
            let rest = self.get_field(p.clone(), "rest", span)?;
            let value = self.get_field(rest.clone(), "first", span)?;
            let more = self.get_field(rest, "rest", span)?;
            if self.list_at(&more, 0, span)?.is_some() {
                return err(
                    "E-NOT-PAIR",
                    span,
                    "each member a walk gives a struct is a `[name, value]` pair",
                );
            }
            let name = self.need(name, span)?;
            // a name written as a template is the text it is (`templates.rs`)
            let name = self.as_text(name, span)?;
            // an entry at the key (OPEN_QUESTIONS 159): a text or a number
            let key = match super::entries::entry_name(&name) {
                Some(k) => k,
                None if matches!(name, V::Val(_)) => {
                    return unsupported(span, "an entry written by a walk at a key that is no text or number (a tag, a struct)")
                }
                None if matches!(name, V::Struct(_)) => {
                    return unsupported(span, "an entry written by a walk at a key that is a struct")
                }
                None => {
                    return unsupported(span, "a map whose names arrive while the program runs")
                }
            };
            match fields.iter().position(|(k, _)| *k == key) {
                None => fields.push((key, value)),
                Some(i) => match self.known_same(&fields[i].1, &value, span)? {
                    Some(true) => {}
                    Some(false) => {
                        let t = self.library_tag("NotUnique").expect("a library tag");
                        return Ok(V::Val(t));
                    }
                    None => {
                        return unsupported(
                            span,
                            "a name given twice, with sets of many values",
                        )
                    }
                },
            }
        }
        // (braces that write entries and give none are a value with entries, all of them
        // none: a walk of them gives `[]`)
        if fields.is_empty() {
            let piece = super::entries::no_entry_rule(&f.clauses[0].pattern, &f.body, env, span);
            return Ok(V::Struct(StructV::new(vec![piece], None, &self.made)));
        }
        let pieces = fields
            .into_iter()
            .map(|(name, val)| Piece::Given { name: graph_syntax::book::Sym::from(name), val })
            .collect();
        Ok(V::Struct(StructV::new(pieces, None, &self.made)))
    }
}

/// The field name a value stands for: a text (as `.x` is, OPEN_QUESTIONS 8) or a whole number
/// from 0.
pub fn field_name_of(v: &V) -> Option<String> {
    match v {
        V::Val(Value::Str(s)) => Some(s.to_string()),
        V::Val(Value::Num(r))
            if crate::value::is_whole(r) && !num_traits::Signed::is_negative(&**r) =>
        {
            Some(r.numer().to_string())
        }
        _ => None,
    }
}

/// A field name as a value: a whole number for a name that is one, a text otherwise.
pub fn field_name_value(name: &str) -> V {
    match name.parse::<u64>() {
        Ok(n) => V::Val(Value::int(n as i64)),
        Err(_) => V::Val(Value::Str(Rc::from(name))),
    }
}

/// What a walk of a set of lists gives for one member, as a set: a value not known yet (read
/// from the member) is any of its set, in a list written in brackets too.
pub(crate) fn set_of_member(v: &V) -> V {
    match v {
        V::Res(_, s) => (**s).clone(),
        V::List(l) => V::List(Rc::new(ListV {
            items: l.items.iter().map(set_of_member).collect(),
            tail: l.tail.as_ref().map(set_of_member), known: Default::default(),
        })),
        other => other.clone(),
    }
}

/// Whether a struct is made with one of the literals `makers` (`Ev::list_makers`).
pub(crate) fn made_by(sv: &StructV, makers: &[usize]) -> bool {
    sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if makers.contains(&lit.key)))
}

/// A choice made as the program runs between sets of lists (or lists), at least one of them
/// a set of lists: what walking a list chosen so gives when a side is a set.
fn is_choice_of_list_sets(v: &V, makers: &[usize]) -> bool {
    fn listish(v: &V, m: &[usize]) -> bool {
        match v {
            V::Choice(_, a, b) => listish(a, m) && listish(b, m),
            other => is_list_value(other) || super::listsets::is_set_of_lists(other, m),
        }
    }
    fn any_set(v: &V, m: &[usize]) -> bool {
        match v {
            V::Choice(_, a, b) => any_set(a, m) || any_set(b, m),
            other => super::listsets::is_set_of_lists(other, m),
        }
    }
    matches!(v, V::Choice(..)) && listish(v, makers) && any_set(v, makers)
}

/// A choice made as the program runs between lists written out that end (or such choices).
fn is_written_choice(v: &V) -> bool {
    fn written(v: &V) -> bool {
        match v {
            V::List(l) => l.tail.is_none(),
            V::Choice(_, a, b) => written(a) && written(b),
            _ => false,
        }
    }
    matches!(v, V::Choice(..)) && written(v)
}
