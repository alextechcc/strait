//! Reading a field by a name held in a value: `s[k]` (book, Data structures: "Reading a
//! field by its name").
//!
//! `x[k]` reads the member of `x` that `k` names. A text names a field: `s[k]` with `k` the
//! text `"x"` is `s.x`, whatever `s` is (a struct, a number's `add`, a list's `len`). A whole
//! number names a position of a list (`lists.rs`), or the field of that name of a struct
//! whose names are numbers. The read must be known to be there, as `s.x` and `xs[i]` must:
//!
//! - `k` known when compiling: exactly `s.k`, with its errors;
//! - `k` one of a set of names that can be listed (`"a" | "b"`): each of those reads must
//!   build, and the value is the one `k` names, a run-time choice on `k` (in Rust a `match`);
//! - `k` any text of a set that cannot be listed (`Str`): it must be known to be one of the
//!   names `s` has (narrowed by a `match`), or the program does not build. A map's names
//!   arrive while the program runs, so no name not known when compiling is known to be
//!   there: such a read is `get`'s, which answers `Missing` (section 10).
//!
//! Nothing here is about one field name or one spelling: the names are whatever the value
//! has, and each read is `get_field`'s.

use super::eval::{guard, Ev, R};
use super::Error;
use super::val::*;
use crate::value::{Desc, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

impl Ev {
    /// `x[k]` when `k` is a name: the field it names. `None` when `k` is a position of a
    /// list (the caller reads it as one).
    pub(crate) fn read_by_name(&mut self, b: &V, k: &V, span: Span) -> R<Option<V>> {
        match k {
            V::Val(Value::Str(s)) => {
                let name = s.to_string();
                Ok(Some(self.get_field(b.clone(), &name, span)?))
            }
            // a whole number names a position of a list, and the field of that name of a
            // struct whose names are numbers
            V::Val(Value::Num(r)) if crate::value::is_whole(r) => {
                if !self.has_named_fields(b)? {
                    return Ok(None);
                }
                let Some(name) = super::forc::field_name_of(k) else {
                    return Ok(None);
                };
                // a number is no name written in the program: of a struct with rules, one that
                // no field has is the key its rules are read at, the number itself (not the
                // text that spells it, which a rule over texts would take), or `None` where no
                // rule is about it (`rules.rs`)
                if let V::Struct(sv) = b {
                    if !sv.has(&name) && sv.pieces.iter().any(|p| matches!(p, Piece::Rule(_))) {
                        return Ok(Some(self.member_by_rules(sv, k.clone(), span)?));
                    }
                }
                Ok(Some(self.get_field(b.clone(), &name, span)?))
            }
            // a name chosen as the program runs: the field of each, chosen the same way
            V::Choice(c, x, y) if self.is_name(k, span)? => {
                let (c, x, y) = (*c, (**x).clone(), (**y).clone());
                let a = self.read_by_name_or_position(b, &x, span)?;
                let e = self.read_by_name_or_position(b, &y, span)?;
                Ok(Some(self.choice(c, a, e)))
            }
            V::Guarded(c, x) if self.is_name(k, span)? => {
                let (c, x) = (*c, (**x).clone());
                let a = self.read_by_name_or_position(b, &x, span)?;
                Ok(Some(guard(c, a)))
            }
            V::Res(_, set) if self.is_name(k, span)? => {
                let set = (**set).clone();
                self.read_by_names(b, k, &set, span).map(Some)
            }
            // a whole number not known when compiling, naming a field of a struct whose
            // names are numbers: as a text does
            V::Res(_, set) if self.has_named_fields(b)? && self.is_whole(k, span)? => {
                // (one a rule gives, of a struct with a rule over numbers: `rules.rs`)
                if let V::Struct(sv) = b {
                    let fields = |ns: &Vec<String>| ns.iter().all(|n| sv.has(n));
                    if sv.pieces.iter().any(|p| matches!(p, Piece::Rule(_))) && !listed_names(set).as_ref().is_some_and(fields) {
                        return Ok(None);
                    }
                }
                let set = (**set).clone();
                self.read_by_names(b, k, &set, span).map(Some)
            }
            _ => Ok(None),
        }
    }

    fn read_by_name_or_position(&mut self, b: &V, k: &V, span: Span) -> R<V> {
        match self.read_by_name(b, k, span)? {
            Some(v) => Ok(v),
            None => self.index(b.clone(), k.clone(), span),
        }
    }

    /// Whether `k` is known to be a text: a name, not a position.
    fn is_name(&mut self, k: &V, span: Span) -> R<bool> {
        let texts = V::Ty(Rc::new(Desc::Str));
        Ok(self.fits(k, &texts, span)? == Fit::Yes)
    }

    /// Whether `k` is known to be a whole number.
    fn is_whole(&mut self, k: &V, span: Span) -> R<bool> {
        let whole = V::Ty(crate::value::range(None, None, true));
        Ok(self.fits(k, &whole, span)? == Fit::Yes)
    }

    /// Whether a value's fields are its own names rather than a list's positions: a struct
    /// that is not a list (one `Empty` or `Cons` did not make, whatever its fields are
    /// called), or a map (as `for` tells them apart, section 7).
    fn has_named_fields(&mut self, b: &V) -> R<bool> {
        Ok(match b {
            V::Struct(sv) => !self.struct_is_list(sv)?,
            V::Map(_) | V::Rec(_) => true,
            V::Res(_, set) => {
                self.res_member_set(set).is_none()
                    && super::listsets::layout_of(set).is_none()
                    && match &**set {
                        V::Struct(sv) => !self.struct_is_list(sv)?,
                        V::Rec(_) => true,
                        _ => false,
                    }
            }
            _ => false,
        })
    }

    /// `s[k]` with `k` not known when compiling, its set `set`.
    fn read_by_names(&mut self, b: &V, k: &V, set: &V, span: Span) -> R<V> {
        let names = match listed_names(set) {
            Some(names) => names,
            // a set of names that cannot be listed: `k` must be known to be one of the names
            // the value has
            None => {
                let has = self.names_of(b);
                let one_of = V::union(has.iter().map(|n| super::forc::field_name_value(n)).collect());
                if has.is_empty() || self.fits(k, &one_of, span)? != Fit::Yes {
                    return Err(self.not_known_to_name(b, &has, span));
                }
                has
            }
        };
        // each name `k` may be is read as `.name` is, and must build
        let mut reads = Vec::with_capacity(names.len());
        for n in &names {
            match self.get_field(b.clone(), n, span) {
                Ok(v) => reads.push((n.clone(), v)),
                Err(mut e) if e.code == "E-NO-FIELD" => {
                    e.because.insert(0, format!("the name may be `{}`", shown_name(n)));
                    if e.help.is_none() {
                        e.help = Some(
                            "narrow the name with a `match`, or read it with `get`, which gives `Missing` for a name that is not there".into(),
                        );
                    }
                    return Err(e);
                }
                Err(e) => return Err(e),
            }
        }
        // the one `k` names: a test for each but the last, which is what is left
        let (_, last) = reads.pop().expect("a set of names is not empty");
        let mut acc = last;
        for (n, v) in reads.into_iter().rev() {
            let c = self.compare(ast::Compare::Eq, k.clone(), super::forc::field_name_value(&n), span)?;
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

    /// The names a value is known to have, as `for [k, _] in s` walks them (a map: its
    /// fields known when compiling; its other names arrive while the program runs).
    fn names_of(&mut self, b: &V) -> Vec<String> {
        match b {
            V::Map(m) => m.known.iter().map(|(n, _)| n.clone()).collect(),
            _ => self.known_field_names(b),
        }
    }

    fn not_known_to_name(&mut self, b: &V, has: &[String], span: Span) -> Error {
        let mut e = Error::new(
            "E-NO-FIELD",
            span,
            "this name may be one this value has no field of: it is a set of many texts, and may be any of them",
        );
        if matches!(b, V::Map(_)) {
            e.because.push("a map's names arrive while the program runs, so no name is known to be there".into());
            e.help = Some("read it with `get`, which gives `Missing` for a name that is not there".into());
        } else {
            if !has.is_empty() && has.len() <= 8 {
                let fs: Vec<String> = has.iter().map(|f| format!("`{f}`")).collect();
                e.because.push(format!("its fields are {}", fs.join(", ")));
            }
            e.help = Some(
                "narrow the name with a `match` to the names it has, or read it with `get`, which gives `Missing` for a name that is not there".into(),
            );
        }
        e
    }
}

/// The names of a set of names that can be listed: one text or whole number, or a union of
/// them.
fn listed_names(set: &V) -> Option<Vec<String>> {
    let mut out = Vec::new();
    fn walk(v: &V, out: &mut Vec<String>) -> bool {
        match v {
            V::Val(_) => match super::forc::field_name_of(v) {
                Some(n) => {
                    if !out.contains(&n) {
                        out.push(n);
                    }
                    true
                }
                None => false,
            },
            V::Union(alts) => alts.iter().all(|a| walk(a, out)),
            // a few whole numbers from 0, `0..=2`: each a name
            V::Ty(d) => match &**d {
                Desc::Range {
                    lo: Some(lo),
                    hi: Some(hi),
                    whole: true,
                } if lo <= hi && hi - lo <= crate::value::rat(1000) => {
                    let mut x = lo.clone();
                    while &x <= hi {
                        if !walk(&V::Val(Value::Num(std::rc::Rc::new(x.clone()))), out) {
                            return false;
                        }
                        x += crate::value::rat(1);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
    if walk(set, &mut out) && !out.is_empty() {
        Some(out)
    } else {
        None
    }
}

fn shown_name(n: &str) -> String {
    match n.parse::<u64>() {
        Ok(_) => n.to_string(),
        Err(_) => format!("\"{n}\""),
    }
}
