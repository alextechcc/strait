//! Operators read from fields (book section 9): `+ - * / %` read `add sub mul div rem` of the
//! values on both sides, `==` reads `eq`, and `< <= > >=` read `cmp`. Each side is asked with
//! `{ left: a, right: b }` and answers a result or the tag `NotMine`; the two answers are
//! combined as the nested `match` of section 9 says:
//!
//! - both `NotMine`: `never`;
//! - one answer: that answer;
//! - two answers: the two combined with `&` (answers that disagree leave nothing).
//!
//! Numbers, texts, Bools, lists and tags have some of these fields already (sections 9 and
//! 10): the compiler provides them. A number's `mul` knows two numbers and answers `NotMine`
//! for any other pair, and so on. Their answers are worked out here directly, so arithmetic
//! on numbers known while compiling is folded then. When both sides are values whose field
//! is the same provided one (two numbers, two texts, two lists), the two answers have the
//! same definition and the same `left` and `right`, so they are the same thing (section 1)
//! and are worked out once. Reading such a field by name (`2.mul`) gives a struct that
//! answers in the same way.

use super::eval::{err, unsupported, Ev, R};
use super::ops::{may_be_non_number, set_nk, NK};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

/// Whether a name is one of the library's tags (`tag None;` … in `library.graph`).
pub fn is_library_tag(name: &str) -> bool {
    thread_local! {
        static NAMES: Vec<String> = match graph_syntax::book::parse_program_str(super::library::LIBRARY_SOURCE) {
            Ok(p) => p
                .items
                .iter()
                .filter_map(|i| match i {
                    graph_syntax::book::Item::Tag(t) => Some(t.name.name.clone()),
                    _ => None,
                })
                .collect(),
            Err(_) => Vec::new(),
        };
    }
    NAMES.with(|n| n.iter().any(|x| x == name))
}

/// The operator fields (section 10: "the exception that is not one").
pub const OP_FIELDS: [&str; 7] = ["add", "sub", "mul", "div", "rem", "eq", "cmp"];

/// What kind of value a side of an operator is, for which fields it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// A number: has `add sub mul div rem eq cmp`, provided.
    Number,
    /// A text: has `eq cmp`, provided.
    Text,
    /// A Bool: has `eq cmp`, provided.
    Bool,
    /// A tag: has `eq`, provided.
    Tag,
    /// A list: has `eq cmp`, provided.
    List,
    /// A struct: has the operator fields it gives, read like any field.
    Fields,
    /// Not known to be any of these: not known to have any field.
    Unknown,
}

fn arith_field(op: ast::BinOp) -> &'static str {
    match op {
        ast::BinOp::Add => "add",
        ast::BinOp::Sub => "sub",
        ast::BinOp::Mul => "mul",
        ast::BinOp::Div => "div",
        _ => "rem",
    }
}

impl Ev {
    // ------------------------------------------------------------------ library tags

    /// One of the library's tags (`tag None;` … in `library.graph`), by name.
    pub fn library_tag(&mut self, name: &str) -> Option<Value> {
        let i = *self.lib_by_name.get(name)?;
        match self.name_value(i) {
            Ok(V::Val(v @ Value::Tag(..))) => Some(v),
            _ => None,
        }
    }

    /// The value of a tag written in the library: made once, and kept under a key no place of
    /// a program's text has, so that a tag of the program at the same line and column of its
    /// own text is a different tag.
    pub fn lib_tag_value(&mut self, name: &str) -> Value {
        let named = name
            .bytes()
            .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
        let key = (usize::MAX, named);
        if let Some(v) = self.here.get(&key) {
            return v.clone();
        }
        let t = self
            .cx
            .new_tag(name, false, false, false, Span::call_site());
        let v = Value::Tag(t, None);
        self.here.insert(key, v.clone());
        v
    }

    fn tag_v(&mut self, name: &str) -> V {
        V::Val(self.library_tag(name).expect("a library tag"))
    }

    // ------------------------------------------------------------------ sides

    /// Which fields a side has (see `Side`).
    pub fn side(&mut self, v: &V) -> Side {
        match v {
            V::Val(Value::Num(_) | Value::F64(_) | Value::F32(_)) => Side::Number,
            V::Val(Value::Str(_)) => Side::Text,
            V::Val(x @ Value::Tag(..)) => {
                if self.cx.as_bool(x).is_some() {
                    Side::Bool
                } else {
                    Side::Tag
                }
            }
            V::Struct(_) => Side::Fields,
            V::List(_) | V::Gen(..) | V::ListSet(_) => Side::List,
            // a list not known when compiling, kept by the list store
            V::Res(_, s) if matches!(&**s, V::ListSet(_)) => Side::List,
            V::Res(t, s) => {
                if *self.cx.term_desc[*t as usize] == *self.cx.d_bool {
                    return Side::Bool;
                }
                match set_nk(s) {
                    NK::Exact | NK::F64 | NK::F32 => Side::Number,
                    NK::Unknown if !may_be_non_number(s) => Side::Number,
                    _ => {
                        // a text, also one known to match a regex (`Str & r"…"`)
                        if matches!(&**s, V::Ty(d) if matches!(**d, crate::value::Desc::Str))
                            || matches!(&**s, V::Regex(_))
                            || matches!(&*self.cx.term_desc[*t as usize], crate::value::Desc::Str)
                        {
                            Side::Text
                        } else if all_tags(s) {
                            Side::Tag
                        } else {
                            Side::Unknown
                        }
                    }
                }
            }
            _ => Side::Unknown,
        }
    }

    fn no_op_field(&mut self, v: &V, side: Side, name: &str, span: Span) -> R<V> {
        let what = match side {
            Side::Number => "a number",
            Side::Text => "a text",
            Side::Bool => "a Bool",
            Side::Tag => "a tag",
            Side::List => "a list",
            Side::Fields => "this struct",
            Side::Unknown => {
                let _ = v;
                "this value"
            }
        };
        err(
            "E-NO-FIELD",
            span,
            format!(
                "{what} is not known to have the field `{name}`, so it cannot be a side of this operator (section 9: both sides must be known to have the field)"
            ),
        )
    }

    /// `{ left: a, right: b }`
    fn left_right(&self, a: &V, b: &V) -> V {
        V::Struct(StructV::new(
            vec![
                Piece::Given {
                    name: "left".into(),
                    val: a.clone(),
                },
                Piece::Given {
                    name: "right".into(),
                    val: b.clone(),
                },
            ],
            None,
            &self.made,
        ))
    }

    /// `(side.name & { left: a, right: b }).value`, for a side that gives the field itself.
    fn field_answer(&mut self, side: &V, name: &str, a: &V, b: &V, span: Span) -> R<V> {
        // notation is read from what the program writes, never from data: a field that is
        // only a value given to the struct (an entry of a `for` in braces, a map's name) is
        // data, so `+` does not read an `add` that came as a pair (section 10)
        if let V::Struct(sv) = side {
            if sv.has(name) && !written_field(sv, name) {
                return err(
                    "E-NO-FIELD",
                    span,
                    format!("this struct's `{name}` is data, a value it was given (a pair of a `for` in braces), so it is no operator: operators are read only from fields written in braces (section 10)"),
                );
            }
        }
        let f = match self.get_field(side.clone(), name, span) {
            Err(e) if e.code == "E-NO-FIELD" => {
                return self.no_op_field(side, Side::Fields, name, span)
            }
            other => other?,
        };
        let lr = self.left_right(a, b);
        let q = self.meet(f, lr, span)?;
        self.get_field(q, "value", span)
    }

    /// Whether the two sides' field `name` is one definition, the same wherever it is made
    /// (`strict.rs`, `definition_key`).
    fn same_field_definition(&mut self, a: &V, b: &V, name: &str, span: Span) -> R<bool> {
        let fa = match self.get_field(a.clone(), name, span) {
            Ok(V::Struct(s)) => s,
            _ => return Ok(false),
        };
        let fb = match self.get_field(b.clone(), name, span) {
            Ok(V::Struct(s)) => s,
            _ => return Ok(false),
        };
        Ok(match (self.definition_key(&fa), self.definition_key(&fb)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        })
    }

    /// Whether an answer is the tag `NotMine`.
    fn is_not_mine(&mut self, x: &V, span: Span) -> R<Fit> {
        let nm = self.tag_v("NotMine");
        self.fits(x, &nm, span)
    }

    /// The two answers combined, as the nested `match` of section 9.
    pub fn combine_answers(&mut self, x: V, y: V, span: Span) -> R<V> {
        // An empty implementation is an impossible result, not a declined answer.
        // In particular, `never` must not fit the NotMine tag and enable fallback.
        if x.is_never() || y.is_never() {
            return Ok(V::Never);
        }
        let nm = self.tag_v("NotMine");
        match self.is_not_mine(&x, span)? {
            Fit::Yes => self.when_left_not_mine(y, span),
            Fit::No => self.when_left_answers(x, y, span),
            Fit::Test(t) => {
                let p = self.when_left_not_mine(y.clone(), span)?;
                let x2 = self.exclude_set(&x, &nm)?;
                let q = self.when_left_answers(x2, y, span)?;
                Ok(self.choice(t, p, q))
            }
            Fit::Partly => unsupported(
                span,
                "an answer of an operator field that is a set of many values",
            ),
        }
    }

    /// `NotMine => match y { NotMine => never, y => y }`
    fn when_left_not_mine(&mut self, y: V, span: Span) -> R<V> {
        let nm = self.tag_v("NotMine");
        match self.is_not_mine(&y, span)? {
            Fit::Yes => Ok(V::Never),
            Fit::No => Ok(y),
            Fit::Test(t) => {
                let n = self.cx.not_term(t);
                let y2 = self.exclude_set(&y, &nm)?;
                Ok(super::eval::guard(n, y2))
            }
            Fit::Partly => unsupported(
                span,
                "an answer of an operator field that is a set of many values",
            ),
        }
    }

    /// `x => match y { NotMine => x, y => x & y }`
    fn when_left_answers(&mut self, x: V, y: V, span: Span) -> R<V> {
        let nm = self.tag_v("NotMine");
        match self.is_not_mine(&y, span)? {
            Fit::Yes => Ok(x),
            Fit::No => self.agree(x, y, span),
            Fit::Test(t) => {
                let y2 = self.exclude_set(&y, &nm)?;
                let both = self.agree(x.clone(), y2, span)?;
                Ok(self.choice(t, x, both))
            }
            Fit::Partly => unsupported(
                span,
                "an answer of an operator field that is a set of many values",
            ),
        }
    }

    /// Two answers given by both sides: what is in both (section 9, "Two answers must agree").
    fn agree(&mut self, x: V, y: V, span: Span) -> R<V> {
        match (&x, &y) {
            // the pieces of both, each piece once
            (V::Struct(a), V::Struct(b)) => {
                let mut pieces = a.pieces.clone();
                for p in b.pieces.iter() {
                    if !pieces.iter().any(|q| same_piece(p, q)) {
                        pieces.push(p.clone());
                    }
                }
                let inst = a.inst.get().or(b.inst.get());
                Ok(V::Struct(StructV::new(pieces, inst, &self.made)))
            }
            _ => self.meet(x, y, span),
        }
    }

    // ------------------------------------------------------------------ + - * / %

    /// `a op b` for `+ - * / %` (section 9). Both sides are worked out where the operator is
    /// written, and needed.
    pub fn operator(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        let a = self.need(a, span)?;
        let b = self.need(b, span)?;
        self.operator_v(op, a, b, span)
    }

    fn operator_v(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        match (a, b) {
            (V::Never, _) | (_, V::Never) => Ok(V::Never),
            (V::Choice(c, x, y), o) => {
                let p = self.operator_v(op, (*x).clone(), o.clone(), span)?;
                let q = self.operator_v(op, (*y).clone(), o, span)?;
                Ok(self.choice(c, p, q))
            }
            (o, V::Choice(c, x, y)) => {
                let p = self.operator_v(op, o.clone(), (*x).clone(), span)?;
                let q = self.operator_v(op, o, (*y).clone(), span)?;
                Ok(self.choice(c, p, q))
            }
            (V::Guarded(c, x), o) => {
                let r = self.operator_v(op, (*x).clone(), o, span)?;
                Ok(super::eval::guard(c, r))
            }
            (o, V::Guarded(c, x)) => {
                let r = self.operator_v(op, o, (*x).clone(), span)?;
                Ok(super::eval::guard(c, r))
            }
            (V::Res(t, s), o) if structural_set(&s) => {
                let w = self.view(t, (*s).clone())?;
                if matches!(w, V::Res(..)) {
                    self.operator_sides(op, w, o, span)
                } else {
                    self.operator_v(op, w, o, span)
                }
            }
            (o, V::Res(t, s)) if structural_set(&s) => {
                let w = self.view(t, (*s).clone())?;
                if matches!(w, V::Res(..)) {
                    self.operator_sides(op, o, w, span)
                } else {
                    self.operator_v(op, o, w, span)
                }
            }
            (a, b) => self.operator_sides(op, a, b, span),
        }
    }

    fn operator_sides(&mut self, op: ast::BinOp, a: V, b: V, span: Span) -> R<V> {
        let name = arith_field(op);
        let (sa, sb) = (self.side(&a), self.side(&b));
        // two numbers: both answers are a number's field with the same left and right
        if sa == Side::Number && sb == Side::Number {
            // a number whose kind is not known: which kind it is is found as the program runs
            for (i, v) in [&a, &b].into_iter().enumerate() {
                if let Some((c, x, y)) = self.split_kind(v)? {
                    let (p, q) = if i == 0 {
                        (
                            self.operator_v(op, x, b.clone(), span)?,
                            self.operator_v(op, y, b.clone(), span)?,
                        )
                    } else {
                        (
                            self.operator_v(op, a.clone(), x, span)?,
                            self.operator_v(op, a.clone(), y, span)?,
                        )
                    };
                    return Ok(self.choice(c, p, q));
                }
            }
            return self.number_arith(op, a, b, span);
        }
        // both sides give the field with one definition (two quantities' `div`): the two
        // answers have the same definition and the same `left` and `right`, so they are the
        // same thing (section 1) and are worked out once, as for two numbers
        if sa == Side::Fields
            && sb == Side::Fields
            && self.same_field_definition(&a, &b, name, span)?
        {
            // (one answer standing for both: `NotMine` from both sides is still `never`)
            let x = self.field_answer(&a, name, &a, &b, span)?;
            return self.combine_answers(x.clone(), x, span);
        }
        let x = self.arith_answer(&a, sa, name, &a, &b, span)?;
        let y = self.arith_answer(&b, sb, name, &a, &b, span)?;
        self.combine_answers(x, y, span)
    }

    /// A number not known when compiling, of a kind not known either (`Rational | Float64`):
    /// the test of its first kind, the number as that kind, and the number as the others.
    fn split_kind(&mut self, v: &V) -> R<Option<(crate::value::TermId, V, V)>> {
        let V::Res(t, s) = v else { return Ok(None) };
        if set_nk(s) != NK::Unknown {
            return Ok(None);
        }
        let V::Union(alts) = &**s else {
            return Ok(None);
        };
        let first = alts[0].clone();
        let key = match set_nk(&first) {
            NK::Exact => crate::cx::TagKey::Rational,
            NK::F64 => crate::cx::TagKey::F64,
            NK::F32 => crate::cx::TagKey::F32,
            _ => return Ok(None),
        };
        let b = self.cx.d_bool.clone();
        let c = self.cx.term(crate::cx::Term::TagIs(*t, key), b);
        let x = self.res_in(*t, first)?;
        let rest = V::union(alts[1..].to_vec());
        let y = self.res_in(*t, rest)?;
        Ok(Some((c, x, y)))
    }

    /// One side's answer to `{ left: a, right: b }` for an arithmetic field.
    fn arith_answer(&mut self, side: &V, s: Side, name: &str, a: &V, b: &V, span: Span) -> R<V> {
        match s {
            // a number's field knows two numbers; here the pair is not two numbers
            Side::Number => Ok(self.tag_v("NotMine")),
            Side::Fields => self.field_answer(side, name, a, b, span),
            other => self.no_op_field(side, other, name, span),
        }
    }

    // ------------------------------------------------------------------ comparisons

    /// `a op b` for `== != < <= > >=` (section 9). Both sides are needed.
    pub fn comparison(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        // two sets of many values (`Int32 == Int8`): sets have `eq`
        if matches!(op, ast::Compare::Eq | ast::Compare::Ne) && is_set(&a) && is_set(&b) {
            return self.set_eq(op, &a, &b, span);
        }
        let a = self.need(a, span)?;
        let b = self.need(b, span)?;
        self.comparison_v(op, a, b, span)
    }

    fn set_eq(&mut self, op: ast::Compare, a: &V, b: &V, span: Span) -> R<V> {
        let same =
            match (a, b) {
                (V::Ty(x), V::Ty(y)) => x == y,
                _ => return unsupported(
                    span,
                    "comparing sets other than the named sets of the language (OPEN_QUESTIONS #10)",
                ),
            };
        Ok(V::Val(self.cx.bool_val(same == (op == ast::Compare::Eq))))
    }

    pub(super) fn comparison_v(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        match (a, b) {
            (V::Never, _) | (_, V::Never) => Ok(V::Never),
            (V::Choice(c, x, y), o) => {
                let p = self.comparison_v(op, (*x).clone(), o.clone(), span)?;
                let q = self.comparison_v(op, (*y).clone(), o, span)?;
                Ok(self.choice(c, p, q))
            }
            (o, V::Choice(c, x, y)) => {
                let p = self.comparison_v(op, o.clone(), (*x).clone(), span)?;
                let q = self.comparison_v(op, o, (*y).clone(), span)?;
                Ok(self.choice(c, p, q))
            }
            (V::Guarded(c, x), o) => {
                let r = self.comparison_v(op, (*x).clone(), o, span)?;
                Ok(super::eval::guard(c, r))
            }
            (o, V::Guarded(c, x)) => {
                let r = self.comparison_v(op, o, (*x).clone(), span)?;
                Ok(super::eval::guard(c, r))
            }
            (V::Res(t, s), o) if structural_set(&s) => {
                let w = self.view(t, (*s).clone())?;
                if matches!(w, V::Res(..)) {
                    self.comparison_sides(op, w, o, span)
                } else {
                    self.comparison_v(op, w, o, span)
                }
            }
            (o, V::Res(t, s)) if structural_set(&s) => {
                let w = self.view(t, (*s).clone())?;
                if matches!(w, V::Res(..)) {
                    self.comparison_sides(op, o, w, span)
                } else {
                    self.comparison_v(op, o, w, span)
                }
            }
            (a, b) => self.comparison_sides(op, a, b, span),
        }
    }

    /// A struct that names the library's list shapes at each level (`Cons & { first: 10,
    /// rest: Empty }`) is a list (section 10, OPEN_QUESTIONS 6): it compares as the list it
    /// is the same as. The list kept with its members side by side; `None` for any other
    /// value, or a list whose end is not known.
    pub(crate) fn written_list(&mut self, v: &V, span: Span) -> R<Option<V>> {
        let V::Struct(sv) = v else { return Ok(None) };
        // (a struct that gives its own `eq` or `cmp` answers with them)
        if (!sv.has("first") && !sv.has("len")) || sv.has("eq") || sv.has("cmp") {
            return Ok(None);
        }
        let shape = |ev: &mut Self, name: &str| -> R<Option<V>> {
            match ev.lib_by_name.get(name).copied() {
                Some(i) => Ok(Some(ev.name_value(i)?)),
                None => Ok(None),
            }
        };
        let (Some(cons), Some(empty)) = (shape(self, "Cons")?, shape(self, "Empty")?) else {
            return Ok(None);
        };
        let mut items = Vec::new();
        let mut cur = v.clone();
        loop {
            match &cur {
                V::Struct(_) => {
                    if self.fits(&cur, &empty, span)? == Fit::Yes {
                        break;
                    }
                    if self.fits(&cur, &cons, span)? != Fit::Yes {
                        return Ok(None);
                    }
                    items.push(self.get_field(cur.clone(), "first", span)?);
                    cur = self.get_field(cur, "rest", span)?;
                }
                other => match self.list_items(other, span)? {
                    Some(more) => {
                        items.extend(more);
                        break;
                    }
                    None => return Ok(None),
                },
            }
        }
        Ok(Some(V::List(Rc::new(ListV { items, tail: None }))))
    }

    fn comparison_sides(&mut self, op: ast::Compare, a: V, b: V, span: Span) -> R<V> {
        let a = self.written_list(&a, span)?.unwrap_or(a);
        let b = self.written_list(&b, span)?.unwrap_or(b);
        let order = !matches!(op, ast::Compare::Eq | ast::Compare::Ne);
        let name = if order { "cmp" } else { "eq" };
        let (sa, sb) = (self.side(&a), self.side(&b));
        // a value not known whose set is one of several kinds (`Int32 | None`): which kind
        // it is is found as the program runs, and each kind answers with its own field
        for (k, (v, s)) in [(&a, sa), (&b, sb)].into_iter().enumerate() {
            if s != Side::Unknown {
                continue;
            }
            if let Some(parts) = self.union_parts(v, span)? {
                let mut acc: Option<V> = None;
                for (c, x) in parts.into_iter().rev() {
                    let r = if k == 0 {
                        self.comparison_v(op, x, b.clone(), span)?
                    } else {
                        self.comparison_v(op, a.clone(), x, span)?
                    };
                    acc = Some(match (acc, c) {
                        (None, _) => r,
                        (Some(rest), Some(c)) => self.choice(c, r, rest),
                        (Some(rest), None) => rest,
                    });
                }
                return Ok(acc.unwrap_or(V::Never));
            }
        }
        for (v, s) in [(&a, sa), (&b, sb)] {
            let has = match s {
                Side::Unknown => false,
                Side::Tag => !order,
                _ => true,
            };
            if !has {
                return self.no_op_field(v, s, name, span);
            }
        }
        if sa != Side::Fields && sb != Side::Fields {
            // fields the compiler provides on both sides
            return self.provided_compare(op, a, sa, b, sb, span);
        }
        let ans = if sa == Side::Fields
            && sb == Side::Fields
            && self.same_field_definition(&a, &b, name, span)?
        {
            let x = self.field_answer(&a, name, &a, &b, span)?;
            self.combine_answers(x.clone(), x, span)?
        } else {
            let x = self.compare_answer(&a, sa, name, &a, &b, span)?;
            let y = self.compare_answer(&b, sb, name, &a, &b, span)?;
            self.combine_answers(x, y, span)?
        };
        if !order {
            return if op == ast::Compare::Ne {
                self.not(ans, span)
            } else {
                Ok(ans)
            };
        }
        // `a < b` is whether `cmp` is `Less`, `a <= b` whether it is `Less` or `Same`, …
        let wanted: &[&str] = match op {
            ast::Compare::Lt => &["Less"],
            ast::Compare::Le => &["Less", "Same"],
            ast::Compare::Gt => &["Greater"],
            _ => &["Greater", "Same"],
        };
        if ans.is_never() {
            return Ok(V::Never);
        }
        let mut acc = Fit::No;
        for w in wanted {
            let t = self.tag_v(w);
            let f = self.fits(&ans, &t, span)?;
            acc = self.fit_or(acc, f);
        }
        Ok(match acc {
            Fit::Yes => V::Val(self.cx.bool_val(true)),
            Fit::No => V::Val(self.cx.bool_val(false)),
            Fit::Test(t) => self.bool_res(t),
            Fit::Partly => {
                return unsupported(span, "an answer of `cmp` that is a set of many values")
            }
        })
    }

    /// One side's answer for `eq` or `cmp`, when the other side is a struct.
    fn compare_answer(&mut self, side: &V, s: Side, name: &str, a: &V, b: &V, span: Span) -> R<V> {
        match s {
            Side::Fields => self.field_answer(side, name, a, b, span),
            // a tag is equal only to itself, so a tag's `eq` knows every pair: a struct is
            // not the tag
            Side::Tag | Side::Bool if name == "eq" => Ok(V::Val(self.cx.bool_val(false))),
            _ => Ok(self.tag_v("NotMine")),
        }
    }

    /// `a op b` where both sides have the field from the compiler. When both are of one kind,
    /// the two answers are one; otherwise each answers `NotMine` but a tag's `eq`, which says
    /// a tag is equal only to itself.
    fn provided_compare(
        &mut self,
        op: ast::Compare,
        a: V,
        sa: Side,
        b: V,
        sb: Side,
        span: Span,
    ) -> R<V> {
        let same_kind = sa == sb
            || (matches!(sa, Side::Tag | Side::Bool) && matches!(sb, Side::Tag | Side::Bool));
        if same_kind {
            return self.provided_same_kind(op, a, b, span);
        }
        let tag_side = matches!(sa, Side::Tag | Side::Bool) || matches!(sb, Side::Tag | Side::Bool);
        match op {
            ast::Compare::Eq if tag_side => Ok(V::Val(self.cx.bool_val(false))),
            ast::Compare::Ne if tag_side => Ok(V::Val(self.cx.bool_val(true))),
            // neither side knows the pair: both answer NotMine
            _ => Ok(V::Never),
        }
    }

    // ------------------------------------------------------------------ fields read by name

    /// `v.name` for an operator field of a value whose field the compiler provides: a
    /// struct `{ left: _, right: _, value: … }` that answers as the operator does.
    pub fn provided_op_field(&mut self, v: &V, name: &str, span: Span) -> R<V> {
        let side = self.side(v);
        // the library's struct of the operator fields of this kind (`library.graph`)
        let set = match side {
            Side::Number => "number_operators",
            Side::Text => "text_operators",
            Side::Bool => "bool_operators",
            Side::List => "list_operators",
            _ => {
                // a tag's `eq` (a tag is equal only to itself, section 4) has no set to be
                // written with: the language has no name for "any tag"
                if side == Side::Tag && name == "eq" {
                    return unsupported(
                        span,
                        &format!("reading the field `.{name}` of a tag by name"),
                    );
                }
                return self.no_op_field(v, side, name, span);
            }
        };
        let Some(i) = self.lib_by_name.get(set).copied() else {
            return err("E-INTERNAL", span, format!("the library has no `{set}`"));
        };
        let ops = self.name_value(i)?;
        let ops = self.top_ref(ops);
        match &ops {
            V::Struct(sv) if sv.has(name) => self.get_field(ops, name, span),
            _ => self.no_op_field(v, side, name, span),
        }
    }

    /// A value not known whose set is a union of alternatives of definite kinds: each
    /// alternative with the test that the value is in it (the last needs none: it is what is
    /// left), the value seen as that alternative. `None` when the set is not such a union.
    fn union_parts(
        &mut self,
        v: &V,
        span: Span,
    ) -> R<Option<Vec<(Option<crate::value::TermId>, V)>>> {
        let V::Res(_, s) = v else { return Ok(None) };
        let V::Union(alts) = &**s else {
            return Ok(None);
        };
        let alts = alts.to_vec();
        if alts.len() < 2 {
            return Ok(None);
        }
        for a in &alts {
            let kind = match a {
                V::Val(_) | V::Struct(_) | V::List(_) => self.side(a),
                V::Ty(d) => match &**d {
                    crate::value::Desc::Range { .. }
                    | crate::value::Desc::F64
                    | crate::value::Desc::F32 => Side::Number,
                    crate::value::Desc::Str => Side::Text,
                    _ => Side::Unknown,
                },
                _ => Side::Unknown,
            };
            if kind == Side::Unknown {
                return Ok(None);
            }
        }
        let mut parts = Vec::new();
        let n = alts.len();
        for (i, a) in alts.iter().enumerate() {
            let x = self.narrow(v, a, span)?;
            if i + 1 == n {
                parts.push((None, x));
                break;
            }
            match self.fits(v, a, span)? {
                Fit::No => {}
                Fit::Yes => {
                    parts.push((None, x));
                    break;
                }
                Fit::Test(c) => parts.push((Some(c), x)),
                Fit::Partly => return Ok(None),
            }
        }
        Ok(Some(parts))
    }

    // ------------------------------------------------------------------ patterns

    /// Whether `v` fits the set `op y` (`< 0`, `== a`): read from the same fields as the
    /// comparison (section 9: "The patterns `== a`, `< 0` and the rest read the same fields").
    pub fn fits_compare(&mut self, v: &V, op: ast::Compare, y: &V, span: Span) -> R<Fit> {
        if let V::Res(_, vs) = v {
            let s = V::Cmp(op, Rc::new(y.clone()));
            if self.includes(vs, &s)? {
                return Ok(Fit::Yes);
            }
            if self.disjoint(vs, &s)? {
                return Ok(Fit::No);
            }
        }
        // a value not known to be of any kind (wide as `_`), tested as the program runs:
        // the test is whether it is a number, text, … that compares so
        let wide = matches!(v, V::Res(..))
            && self.side(v) == Side::Unknown
            && self.union_parts(v, span)?.is_none();
        let r = if wide {
            let y2 = self.need(y.clone(), span)?;
            self.provided_same_kind(op, v.clone(), y2, span)?
        } else {
            self.comparison(op, v.clone(), y.clone(), span)?
        };
        Ok(match r {
            V::Val(_) => match r.bool_val() {
                Some(true) => Fit::Yes,
                _ => Fit::No,
            },
            V::Never => Fit::No,
            V::Res(t, _) => {
                let f = self.fit_term(Fit::Test(t));
                match f {
                    Some(t) => self.fit_from_term(t),
                    None => Fit::Partly,
                }
            }
            V::Choice(..) | V::Guarded(..) => match self.term_of(&r) {
                Some(t) => self.fit_from_term(t),
                None => Fit::Partly,
            },
            _ => Fit::Partly,
        })
    }

    fn fit_from_term(&mut self, t: crate::value::TermId) -> Fit {
        match self.cx.term_const_bool(t) {
            Some(true) => Fit::Yes,
            Some(false) => Fit::No,
            None => match self.cx.prove(t) {
                crate::facts::V3::Yes => Fit::Yes,
                crate::facts::V3::No => Fit::No,
                crate::facts::V3::Unknown => Fit::Test(t),
            },
        }
    }
}

/// Two pieces that are the same piece of a definition (the same literal, seen from the same
/// scope, with the same fields left out).
pub fn same_piece(p: &Piece, q: &Piece) -> bool {
    match (p, q) {
        (
            Piece::Lit {
                lit: l1,
                skip: s1,
                env: e1,
                group: g1,
                copied: c1,
            },
            Piece::Lit {
                lit: l2,
                skip: s2,
                env: e2,
                group: g2,
                copied: c2,
            },
        ) => {
            l1.key == l2.key && Rc::ptr_eq(e1, e2) && Rc::ptr_eq(g1, g2) && c1 == c2 && **s1 == **s2
        }
        _ => false,
    }
}

/// Whether the struct value `v` has, among its pieces, the piece `p` with its statement
/// about `f`: then that statement holds for `v`, since `v`'s field `f` is what all of its
/// statements about `f` say at once.
pub fn has_piece_for(v: &StructV, p: &Piece, f: &str) -> bool {
    let Piece::Lit {
        lit,
        skip,
        env,
        group,
        ..
    } = p
    else {
        return false;
    };
    v.pieces.iter().any(|q| match q {
        Piece::Lit {
            lit: l2,
            skip: s2,
            env: e2,
            group: g2,
            ..
        } => {
            l2.key == lit.key
                && Rc::ptr_eq(e2, env)
                && Rc::ptr_eq(g2, group)
                && !s2.contains(f)
                && !skip.contains(f)
        }
        _ => false,
    })
}

/// Whether `v` has, among its pieces, every condition piece `p` stands for (the same
/// literal, not copied, from the same scope).
pub fn has_condition_piece(v: &StructV, p: &Piece) -> bool {
    let Piece::Lit {
        lit, env, group, ..
    } = p
    else {
        return false;
    };
    v.pieces.iter().any(|q| match q {
        Piece::Lit {
            lit: l2,
            env: e2,
            group: g2,
            ..
        } => l2.key == lit.key && Rc::ptr_eq(e2, env) && Rc::ptr_eq(g2, group),
        _ => false,
    })
}

fn structural_set(s: &V) -> bool {
    match s {
        V::Struct(_) | V::Rec(_) => true,
        V::Union(xs) => xs.iter().any(|x| matches!(x, V::Struct(_) | V::Rec(_))),
        _ => false,
    }
}

fn all_tags(s: &V) -> bool {
    match s {
        V::Val(Value::Tag(..)) => true,
        V::Union(xs) => xs.iter().all(all_tags),
        _ => false,
    }
}

/// A set of many values, not one value (known or not), as a side of `==`.
fn is_set(v: &V) -> bool {
    matches!(
        v,
        V::Ty(_) | V::Union(_) | V::Inter(_) | V::Cmp(..) | V::Rec(_) | V::Any
    ) && !v.is_value()
}

/// The pieces of the set `set` whose statements about `f` are not already pieces of `v`,
/// as a set of their own; `None` when every statement the set makes about `f` is one of
/// `v`'s own (so `v`'s field is already inside it: "two things with the same definition are
/// the same thing", section 1).
pub fn pieces_not_in(v: &StructV, set: &StructV, f: &str) -> Option<Vec<Piece>> {
    let mut rest = Vec::new();
    let mut any = false;
    for p in &set.pieces {
        let writes = match p {
            Piece::Lit { lit, skip, .. } => lit.written.contains(f) && !skip.contains(f),
            Piece::Given { name, .. } => name == f,
            #[allow(unreachable_patterns)]
            _ => true,
        };
        if writes && !has_piece_for(v, p, f) {
            any = true;
            rest.push(p.clone());
        }
    }
    if any {
        Some(rest)
    } else {
        None
    }
}

/// Whether a field of a struct is written by a statement in braces (or copied with `..`), and
/// not only a value given to it.
fn written_field(sv: &StructV, f: &str) -> bool {
    sv.pieces.iter().any(|p| match p {
        Piece::Lit { lit, skip, .. } => lit.written.contains(f) && !skip.contains(f),
        Piece::Provided { name, .. } => name == f,
        Piece::Given { .. } => false,
    })
}
