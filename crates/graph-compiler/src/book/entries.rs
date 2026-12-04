//! Entries and fields (OPEN_QUESTIONS 159; book, "Members at a key", "Reading a field by its
//! name", "Walking with for").
//!
//! A value has two kinds of members, and they never meet:
//!
//! - **fields**, named in the program and read with `.`: `point.x`;
//! - **entries**, keyed by values and read with brackets: `xs[0]`, `fib[90]`, `stock["tea"]`.
//!
//! A value has only the entries it writes: a rule or a walk in a key after a name
//! (`name[k: S]: T`, `name[k for p in xs]: v`), or `self[…]: v` in braces. A list's entries are
//! its positions (`lists.rs`). A struct that writes none has none: `point["x"]` does not build,
//! and its help names `point.x`.
//!
//! The evaluator keeps a struct's entries beside its fields, each under a member name no field
//! has (`["tea"]`, `[3]`: `graph_syntax::book::entry_key`), so that the memo, copies and meets
//! of fields keep entries the same way; a rule says which kind it is about (`RuleV::fields`).
//! That spelling is bookkeeping, never a name of the language.
//!
//! `fields` is the one member the core gives every struct (CLAUDE.md, the exception for 159):
//! the struct's fields seen as entries (`V::Fields`). `s.fields[k]` reads the field `k` names,
//! `for [k, v] in s.fields` walks them, and `fields[k: S]: T` or `fields[k for …]: v` in braces
//! says what the braces' fields are (`entries_as_fields`). It leaves out what every struct has
//! (`self`, and `fields` itself), which `{}` defines, not a spelling.

use super::eval::{err, Ev, R};
use super::val::*;
use super::Error;
use crate::value::{Rat, Value};
use graph_syntax::book::{entry_key, entry_member_number, entry_member_text, is_entry_member, EntryKey};
use proc_macro2::Span;
use std::rc::Rc;

/// The name the member `fields` has: what the core gives every struct (CLAUDE.md, 159).
pub(crate) const FIELDS: &str = "fields";

/// The member name the entry at `k` is kept under, when `k` is one text or one exact number.
pub(crate) fn entry_name(k: &V) -> Option<String> {
    match k {
        V::Val(Value::Str(s)) => Some(entry_member_text(s)),
        V::Val(Value::Num(r)) => Some(entry_member_number(&rat_text(r))),
        _ => None,
    }
}

/// An exact number as an entry's member name spells it: `3`, `-2`, `1/2`.
fn rat_text(r: &Rat) -> String {
    if crate::value::is_whole(r) {
        r.numer().to_string()
    } else {
        format!("{}/{}", r.numer(), r.denom())
    }
}

/// The key of the entry kept under the member name `name`.
pub(crate) fn entry_key_value(name: &str) -> Option<V> {
    match entry_key(name)? {
        EntryKey::Text(t) => Some(V::Val(Value::Str(Rc::from(t)))),
        EntryKey::Number(n) => {
            let r: Rat = match n.split_once('/') {
                Some((a, b)) => Rat::new(a.parse().ok()?, b.parse().ok()?),
                None => Rat::from_integer(n.parse().ok()?),
            };
            Some(V::Val(Value::Num(Rc::new(r))))
        }
    }
}

/// What a walk gives as the key of a member: an entry's key, or a field's name as a value (a
/// text, or a whole number for a name that is one).
pub(crate) fn member_key_value(name: &str) -> V {
    match entry_key_value(name) {
        Some(k) => k,
        None => super::forc::field_name_value(name),
    }
}

/// The member names in the order a walk gives them: fields first, then entries by key (numbers
/// from the least, then texts in order).
pub(crate) fn walk_order(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let (entries, fields): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| is_entry_member(n));
    let mut fields = super::show::sorted_fields(fields.into_iter().collect::<std::collections::BTreeSet<_>>());
    let mut entries: Vec<(V, String)> = entries.into_iter().filter_map(|n| entry_key_value(&n).map(|k| (k, n))).collect();
    entries.sort_by(|(a, _), (b, _)| match (a, b) {
        (V::Val(Value::Num(x)), V::Val(Value::Num(y))) => x.cmp(y),
        (V::Val(Value::Num(_)), _) => std::cmp::Ordering::Less,
        (_, V::Val(Value::Num(_))) => std::cmp::Ordering::Greater,
        (V::Val(Value::Str(x)), V::Val(Value::Str(y))) => x.cmp(y),
        _ => std::cmp::Ordering::Equal,
    });
    fields.extend(entries.into_iter().map(|(_, n)| n));
    fields
}

/// The keys of a set that can be listed: one value, a union of values, a few whole numbers.
fn listed_keys(set: &V) -> Option<Vec<V>> {
    match set {
        V::Never => Some(vec![]),
        V::Val(_) => Some(vec![set.clone()]),
        V::Union(xs) => {
            let mut out = Vec::new();
            for x in xs.iter() {
                out.extend(listed_keys(x)?);
            }
            Some(out)
        }
        V::Num(ns) => ns.members(1000).map(|ms| ms.into_iter().map(|n| V::Val(Value::Num(Rc::new(n)))).collect()),
        V::Ty(d) => match &**d {
            crate::value::Desc::Range { lo: Some(lo), hi: Some(hi), whole: true } if lo <= hi && hi - lo <= crate::value::rat(1000) => {
                let mut out = Vec::new();
                let mut x = lo.clone();
                while &x <= hi {
                    out.push(V::Val(Value::Num(Rc::new(x.clone()))));
                    x += crate::value::rat(1);
                }
                Some(out)
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether a struct writes entries: an entry kept by name, or a rule about entries.
pub(crate) fn has_entries(sv: &StructV) -> bool {
    sv.pieces.iter().any(|p| match p {
        Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => is_entry_member(name),
        Piece::Rule(r) => !r.fields,
        Piece::Lit { lit, skip, .. } => lit.written.iter().any(|n| is_entry_member(n) && !skip.contains(n)),
    })
}

/// The member name of the one entry a rule written in braces gives, when its key is a text or
/// a number written out (`["u1"]: …`) and its value reads no name (so the scope it is worked
/// out in does not matter): such a rule is that entry.
pub(crate) fn literal_entry(r: &graph_syntax::book::Rule) -> Option<String> {
    use graph_syntax::book::{ExprKind, PatternKind};
    let PatternKind::Test(e) = &r.key.kind else { return None };
    let key = match &e.kind {
        ExprKind::Text(t) => entry_member_text(t),
        ExprKind::Number(n) if n.suffix.is_none() && n.text.chars().all(|c| c.is_ascii_digit()) => entry_member_number(&n.text),
        _ => return None,
    };
    let mut reads = false;
    r.value.each(&mut |x| reads |= matches!(x.kind, ExprKind::Name(_) | ExprKind::Outer { .. } | ExprKind::Id { .. } | ExprKind::FieldName(_) | ExprKind::Struct { .. } | ExprKind::Subject));
    (!reads).then_some(key)
}

/// A rule about entries over no key: what braces that write entries and give none have
/// (`m[k for [k, v] in []]: v`), so that they are a value with entries, all of them none.
pub(crate) fn no_entry_rule(key: &graph_syntax::book::Pattern, value: &graph_syntax::book::Expr, env: &Env, span: Span) -> Piece {
    Piece::Rule(Rc::new(RuleV {
        names: V::Never,
        key: AstRef(key as *const _),
        name: String::new(),
        value: AstRef(value as *const _),
        env: env.clone(),
        fields: false,
        span,
        owner: None,
        whole: None,
        kept: Default::default(),
        kept_structs: Default::default(),
        keys_of_names: Default::default(),
        fold: Default::default(),
        key_reads_braces: false,
        provided: Default::default(),
            key_layout: Default::default(),
            as_use: Default::default(),
    }))
}

impl Ev {
    /// The member names of `sv`'s entries, in the order a walk gives them: those kept by name
    /// and those of its rules over keys that can be listed. A rule over keys that cannot be
    /// listed (`double[n: Int]`) lists none of them, so such a value is not walked.
    pub(crate) fn entry_names(&mut self, sv: &Rc<StructV>, span: Span) -> R<Vec<String>> {
        let mut names: std::collections::BTreeSet<String> = sv.fields().into_iter().filter(|n| is_entry_member(n)).collect();
        // (a rule over keys that cannot be listed beside entries written out, `users[who:
        // Str]: Str` given `{ self["u1"]: "Ann" }`, says what those entries are: the walk lists
        // them; with nothing else it lists nothing it could give, and is refused)
        let written = !names.is_empty()
            || sv.pieces.iter().any(|p| matches!(p, Piece::Rule(r) if !r.fields && listed_keys(&r.names).is_some()));
        for p in &sv.pieces {
            let Piece::Rule(r) = p else { continue };
            if r.fields {
                continue;
            }
            match listed_keys(&r.names) {
                Some(keys) => names.extend(keys.iter().filter_map(entry_name)),
                None if written => {}
                None => {
                    return Err(Error::new(
                        "E-WALK",
                        span,
                        "`for` walks a value's entries, and a rule over a set of keys lists none of them",
                    )
                    .with_because(format!("its rule is about every key in `{}`", self.set_text(&r.names.clone(), 1)))
                    .with_help("walk a list of the keys you want, and read each: `[name[k] for k in keys]`"))
                }
            }
        }
        Ok(walk_order(names))
    }

    /// What `for` walks of a struct that is no list: its entries, each a `[key, value]` pair in
    /// key order.
    pub(crate) fn entries_of(&mut self, sv: &Rc<StructV>, span: Span) -> R<V> {
        if !has_entries(sv) {
            return Err(self.walk_no_entries(span));
        }
        let names = self.entry_names(sv, span)?;
        let mut out = Vec::with_capacity(names.len());
        for n in names {
            let k = member_key_value(&n);
            let x = self.field(sv, &n, span)?;
            out.push(super::lists::list_of(vec![k, x]));
        }
        Ok(super::lists::list_of(out))
    }

    /// The error of a walk of a struct that writes no entries.
    pub(crate) fn walk_no_entries(&mut self, span: Span) -> Error {
        Error::new("E-NO-ENTRIES", span, "`for` walks a value's entries, and this struct has none")
            .with_because("a struct has only the entries it writes, with `name[k …]: v` or `self[…]: v`; its fields are not entries")
            .with_help("walk its fields with `.fields`: `for [k, v] in s.fields`")
    }

    /// The field names of `sv` that `s.fields` has, in walk order: every field, given or
    /// computed, and the members statements whose path begins with a pattern give it, but what
    /// every struct has.
    pub(crate) fn field_names(&mut self, sv: &Rc<StructV>, span: Span) -> R<Vec<String>> {
        let fs = self.walked_fields(sv, span)?;
        Ok(super::show::sorted_fields(fs.into_iter().filter(|n| !is_entry_member(n)).collect()))
    }

    /// Whether `s.fields` has the field `f`.
    fn has_field_named(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<bool> {
        if is_entry_member(f) || f == FIELDS || self.owners.every_has(f) {
            return Ok(false);
        }
        if sv.has(f) {
            return Ok(true);
        }
        self.owner_gives(sv, f, span)
    }

    /// `x[k]` where `x` is read by its entries, not by position: a struct that is no list, a
    /// map, `s.fields`. `None` (the Rust `Option`) for a list, read by position by the caller.
    pub(crate) fn read_entry(&mut self, b: &V, k: &V, span: Span) -> R<Option<V>> {
        match b {
            V::Fields(sv) => self.field_at(sv, k, span).map(Some),
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(v) => self.read_entry(&v, k, span),
                None => Ok(None),
            },
            V::Struct(sv) => {
                if self.struct_is_list(sv)? {
                    // a record `List` made: as the list it is, when it is one, read by position;
                    // else (a set of lists) its entries, what its rules say of them
                    self.list_key(b, k, span)?;
                    let sv = sv.clone();
                    if let Some(l) = self.struct_list_value(&sv, span)? {
                        return self.index(l, k.clone(), span).map(Some);
                    }
                    return self.entry_at(&sv, k, span).map(Some);
                }
                let sv = sv.clone();
                self.entry_at(&sv, k, span).map(Some)
            }
            V::Map(m) => {
                let m = m.clone();
                self.map_at(&V::Map(m), k, span).map(Some)
            }
            V::Res(t, set) => {
                let set = (**set).clone();
                let a_struct = match &set {
                    V::Struct(s) => !self.struct_is_list(s)?,
                    _ => false,
                };
                if a_struct && self.res_member_set(&set).is_none() && super::listsets::layout_of(&set).is_none() {
                    let w = self.view(*t, set.clone())?;
                    if !matches!(w, V::Res(..)) {
                        return self.read_entry(&w, k, span);
                    }
                }
                if self.res_member_set(&set).is_some() || super::listsets::layout_of(&set).is_some() {
                    self.list_key(b, k, span)?;
                }
                Ok(None)
            }
            V::Choice(c, x, y) if self.read_by_entries(x)? && self.read_by_entries(y)? => {
                let (c, x, y) = (*c, (**x).clone(), (**y).clone());
                let a = self.index(x, k.clone(), span)?;
                let e = self.index(y, k.clone(), span)?;
                Ok(Some(self.choice(c, a, e)))
            }
            V::Guarded(c, x) if self.read_by_entries(x)? => {
                let (c, x) = (*c, (**x).clone());
                let a = self.index(x, k.clone(), span)?;
                Ok(Some(super::eval::guard(c, a)))
            }
            V::Union(alts) if !alts.is_empty() => {
                let alts = alts.clone();
                for a in alts.iter() {
                    if !self.read_by_entries(a)? {
                        return Ok(None);
                    }
                }
                let mut out = Vec::with_capacity(alts.len());
                for a in alts.iter() {
                    // (a tag among maps, `NotUnique`, has no entries to give)
                    if matches!(a, V::Val(_)) {
                        continue;
                    }
                    out.push(self.index(a.clone(), k.clone(), span)?);
                }
                Ok(Some(V::union(out)))
            }
            V::List(_) | V::Gen(..) => self.list_key(b, k, span).map(|_| None),
            V::Val(Value::Str(_)) | V::Val(Value::Num(_)) | V::Ty(_) | V::Num(_) | V::Regex(_) => {
                if let V::Val(Value::Str(name)) = k {
                    let what = self.kind_word(b);
                    return Err(Error::new("E-NO-ENTRIES", span, format!("brackets read a value's entries, and this {what} has none"))
                        .with_help(format!("read the field with `.`: `x.{}`", graph_syntax::book::name_text(name))));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Whether `v` is read by its entries (a struct that is no list, a map, `s.fields`), or is
    /// a tag beside such values.
    fn read_by_entries(&mut self, v: &V) -> R<bool> {
        Ok(match v {
            V::Struct(sv) => !self.struct_is_list(sv)?,
            V::Map(_) | V::Fields(_) => true,
            V::Val(Value::Tag(..)) => true,
            V::Guarded(_, x) => self.read_by_entries(x)?,
            V::Choice(_, a, b) => self.read_by_entries(a)? && self.read_by_entries(b)?,
            _ => false,
        })
    }

    /// A key that is no position, read from a list: refused, with the field it may have meant.
    fn list_key(&mut self, _b: &V, k: &V, span: Span) -> R<()> {
        if let V::Val(Value::Str(name)) = k {
            return Err(Error::new("E-NO-ENTRIES", span, format!("a list's entries are at its positions, and `\"{name}\"` is no position"))
                .with_because("brackets read a value's entries, and `.` its fields: the two never meet")
                .with_help(format!("read the field with `.`: `xs.{}`", graph_syntax::book::name_text(name))));
        }
        Ok(())
    }

    /// `x[k]` of a struct that is no list: the entry at `k`, or `None` where it has none. A key
    /// that is a set, or arrives while the program runs, gives the entry at each, chosen by
    /// which it is.
    pub(crate) fn entry_at(&mut self, sv: &Rc<StructV>, k: &V, span: Span) -> R<V> {
        if matches!(k, V::Never) {
            return Ok(V::Never);
        }
        if !has_entries(sv) {
            // braces that say nothing, `{}`, have no entry at any key, and no field a key could
            // have been meant for: `None`, as any key with no entry (OPEN_QUESTIONS 162)
            if sv.fields().is_empty() && !sv.pieces.iter().any(|p| matches!(p, Piece::Rule(_))) {
                return Ok(self.none_value());
            }
            return Err(self.no_entries_error(sv, k, span));
        }
        let b = V::Struct(sv.clone());
        if let Some(n) = entry_name(k) {
            if sv.has(&n) {
                return self.get_field(b, &n, span);
            }
            // its rules, or `None` where no rule is about the key
            return Ok(self.member_of_named(&b, k, span)?.unwrap_or_else(|| self.none_value()));
        }
        // a key of a few values: the entry at each, chosen by which it is (a set of keys: the
        // set of the entries at them)
        let few: Option<Vec<V>> = match k {
            V::Union(xs) if xs.iter().all(|x| matches!(x, V::Val(_))) => Some(xs.to_vec()),
            V::Res(_, set) => listed_keys(set).filter(|xs| !xs.is_empty() && xs.len() <= 64),
            _ => None,
        };
        if let Some(xs) = few {
            let mut it = xs.into_iter().rev();
            let last = it.next().expect("a set of keys is not empty");
            let mut acc = self.entry_at(sv, &last, span)?;
            for x in it {
                let v = self.entry_at(sv, &x, span)?;
                let c = self.compare(graph_syntax::book::Compare::Eq, k.clone(), x, span)?;
                acc = match c.bool_val() {
                    Some(true) => v,
                    Some(false) => acc,
                    None => match self.term_of(&c) {
                        Some(t) => self.choice(t, v, acc),
                        None => V::union(vec![v, acc]),
                    },
                };
            }
            return Ok(acc);
        }
        let kept: Vec<String> = sv.fields().into_iter().filter(|n| is_entry_member(n)).collect();
        // a key of a set that cannot be listed (`Str`): each entry kept by name where the key is
        // its key, else what the rules say (or `None`)
        let mut acc = self.member_of_named(&b, k, span)?.unwrap_or_else(|| self.none_value());
        for n in walk_order(kept).into_iter().rev() {
            let key = member_key_value(&n);
            let v = self.get_field(b.clone(), &n, span)?;
            let c = self.compare(graph_syntax::book::Compare::Eq, k.clone(), key, span)?;
            acc = match c.bool_val() {
                Some(true) => v,
                Some(false) => acc,
                None => match self.term_of(&c) {
                    Some(t) => self.choice(t, v, acc),
                    None => V::union(vec![v, acc]),
                },
            };
        }
        Ok(acc)
    }

    /// `point["x"]`, `point[k]` of a struct that writes no entries: refused, with the field it
    /// may have meant.
    fn no_entries_error(&mut self, sv: &Rc<StructV>, k: &V, span: Span) -> Error {
        let mut e = Error::new("E-NO-ENTRIES", span, "brackets read a value's entries, and this struct has none")
            .with_because("a struct has only the entries it writes, with `name[k …]: v` or `self[…]: v`; its fields are not entries");
        e.help = Some(match k {
            V::Val(Value::Str(name)) if sv.has(name) || self.owner_gives(sv, name, span).unwrap_or(false) => {
                format!("read the field with `.`: `x.{}`", graph_syntax::book::name_text(name))
            }
            _ => "read a field by a name worked out with `.fields`: `x.fields[k]`, or `x.fields[k] or d` where it may be none".to_string(),
        });
        e
    }

    /// `s.fields[k]`: the field of `sv` that `k` names, or `None` where it has none. A name
    /// that is a set, or arrives while the program runs, gives the field each names, chosen by
    /// which it is (in Rust a `match`), and `None` for a name that may be none of them.
    fn field_at(&mut self, sv: &Rc<StructV>, k: &V, span: Span) -> R<V> {
        let b = V::Struct(sv.clone());
        match k {
            V::Never => return Ok(V::Never),
            V::Val(_) => {
                let Some(name) = super::forc::field_name_of(k) else {
                    return Ok(self.none_value());
                };
                if self.has_field_named(sv, &name, span)? {
                    return self.get_field(b, &name, span);
                }
                return Ok(self.none_value());
            }
            _ => {}
        }
        // a name of a few values: the field each names, chosen by which it is
        let few: Option<Vec<V>> = match k {
            V::Union(xs) if xs.iter().all(|x| matches!(x, V::Val(_))) => Some(xs.to_vec()),
            V::Res(_, set) => listed_keys(set),
            _ => None,
        };
        let (names, none_left): (Vec<V>, bool) = match few {
            Some(xs) => (xs, false),
            None => {
                let fs = self.field_names(sv, span)?;
                let names: Vec<V> = fs.iter().map(|f| super::forc::field_name_value(f)).collect();
                // a name known to be one of them leaves no `None`
                let one_of = V::union(names.clone());
                let within = !names.is_empty() && self.fits(k, &one_of, span)? == Fit::Yes;
                (names, !within)
            }
        };
        let mut reads = Vec::with_capacity(names.len());
        for x in &names {
            let v = self.field_at(sv, x, span)?;
            reads.push((x.clone(), v));
        }
        let mut acc = match (none_left, reads.pop()) {
            (false, Some((_, v))) => v,
            (true, last) => {
                if let Some(l) = last {
                    reads.push(l);
                }
                self.none_value()
            }
            (false, None) => self.none_value(),
        };
        for (x, v) in reads.into_iter().rev() {
            let c = self.compare(graph_syntax::book::Compare::Eq, k.clone(), x, span)?;
            acc = match c.bool_val() {
                Some(true) => v,
                Some(false) => acc,
                None => match self.term_of(&c) {
                    Some(t) => self.choice(t, v, acc),
                    None => V::union(vec![v, acc]),
                },
            };
        }
        Ok(acc)
    }

    /// `fields: E` in braces (`fields[k: S]: T`, `fields[k for …]: v`): `E`'s entries as the
    /// braces' fields, each at the name its key is, and its rules about entries as rules over
    /// field names.
    pub(crate) fn entries_as_fields(&mut self, v: V, span: Span) -> R<V> {
        let sv = match v {
            V::Struct(sv) => sv,
            // (a walk that gave a key two values is that failure, `NotUnique`)
            V::Val(Value::Tag(..)) => return Ok(v),
            _ => {
                return Err(Error::new(
                    "E-FIELDS",
                    span,
                    "`fields` in braces says what the braces' fields are, as entries keyed by their names",
                )
                .with_help("write `fields[k: S]: T` for a rule over field names, or `fields[k for …]: v` for fields written by a walk"))
            }
        };
        let mut pieces = Vec::with_capacity(sv.pieces.len());
        for p in &sv.pieces {
            match p {
                Piece::Given { name, val } if is_entry_member(name) => {
                    let Some(key) = entry_key_value(name) else { unreachable!("an entry's name") };
                    let Some(field) = super::forc::field_name_of(&key) else {
                        return err("E-NOT-PAIR", span, "a field's name is a text or a whole number from 0");
                    };
                    if is_entry_member(&field) {
                        return super::eval::unsupported(span, "a field whose name is spelt as the evaluator keeps an entry (`[\"…\"]`)");
                    }
                    pieces.push(Piece::Given { name: graph_syntax::book::Sym::from(field), val: val.clone() });
                }
                Piece::Rule(r) if !r.fields => pieces.push(Piece::Rule(Rc::new(RuleV {
                    names: r.names.clone(),
                    key: r.key.clone(),
                    name: r.name.clone(),
                    value: r.value.clone(),
                    env: r.env.clone(),
                    fields: true,
                    span: r.span,
                    owner: r.owner.clone(),
                    whole: r.whole.clone(),
                    kept: Default::default(),
                    kept_structs: Default::default(),
                    keys_of_names: Default::default(),
                    fold: Default::default(),
                    key_reads_braces: r.key_reads_braces,
                    provided: std::cell::Cell::new(r.provided.get()),
                    key_layout: Default::default(),
            as_use: Default::default(),
                }))),
                _ => {
                    return Err(Error::new(
                        "E-FIELDS",
                        span,
                        "`fields` in braces says what the braces' fields are, as entries keyed by their names",
                    )
                    .with_help("write `fields[k: S]: T` for a rule over field names, or `fields[k for …]: v` for fields written by a walk"))
                }
            }
        }
        Ok(V::Struct(StructV::new(pieces, None, &self.made)))
    }
}
