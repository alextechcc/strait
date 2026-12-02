//! Operators read from fields (book section 9): `+ - * / %` read `add sub mul div rem` of the
//! values on both sides, `==` reads `eq`, and `< <= > >=` read `cmp`. `a * b` is short for
//! `((a.mul | b.mul): { left: a, right: b }).value`:
//!
//! - a side whose operator has no value for the pair (its `match` reaches `_ => never`, or
//!   its answer is a struct with no value) is an empty part of the union, so it leaves nothing;
//! - neither side has a value: `never`;
//! - one side has a value: that value;
//! - both sides have the same operator (two numbers, two quantities): it is one thing
//!   (section 1), worked out once;
//! - two different operators both have a value: either of them, `x | y`.
//!
//! Numbers, texts, Bools, lists and tags have some of these fields already (sections 9 and
//! 10): the compiler provides them. A number's `mul` knows two numbers and has no value for
//! any other pair, and so on. Their answers are worked out here directly, so arithmetic on
//! numbers known while compiling is folded then. Reading such a field by name (`2.mul`)
//! gives a struct that answers in the same way.

use super::eval::{err, unsupported, DefState, Ev, R};
use super::ops::{may_be_non_number, set_nk, NK};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

/// Whether a name is one of the library's tags (`None: id;` … in `prelude.graph`).
pub fn is_library_tag(name: &str) -> bool {
    thread_local! {
        static NAMES: Vec<String> = match graph_syntax::book::parse_program_str(super::library::LIBRARY_SOURCE) {
            Ok(p) => p
                .items
                .iter()
                .filter_map(|i| match i {
                    graph_syntax::book::Item::Statement(s) => s.tag_name().map(|n| n.name.clone()),
                    _ => None,
                })
                .collect(),
            Err(_) => Vec::new(),
        };
    }
    NAMES.with(|n| n.iter().any(|x| x == name))
}

/// The operator fields (section 10: "the exception that is not one").
pub const OP_FIELDS: [&str; 8] = ["add", "sub", "mul", "div", "rem", "neg", "eq", "cmp"];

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
    /// One of Rust's floats (`F64`, `F32`): a struct of the prelude kept in its fast form,
    /// whose operator fields are read from what the prelude writes (`floats.rs`).
    Float,
    /// None of these for every value of its set: some value may have no field at all.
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

    /// One of the library's tags (`None: id;` … in `prelude.graph`), by name.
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
        let key = (usize::MAX, named, None);
        if let Some(v) = self.made_tags.get(&key) {
            return v.clone();
        }
        let t = self
            .cx
            .new_tag(name, false, false, false, Span::call_site());
        let v = Value::Tag(t, None);
        self.made_tags.insert(key, v.clone());
        v
    }

    fn tag_v(&mut self, name: &str) -> V {
        V::Val(self.library_tag(name).expect("a library tag"))
    }

    // ------------------------------------------------------------------ sides

    /// Which fields a side has (see `Side`).
    pub fn side(&mut self, v: &V) -> Side {
        match v {
            V::Val(Value::Num(_)) => Side::Number,
            V::Val(Value::F64(_) | Value::F32(_)) => Side::Float,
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
                // the number a float that arrives holds, kept as the float's term
                if matches!(*self.cx.term_desc[*t as usize], crate::value::Desc::F64 | crate::value::Desc::F32)
                    && super::floats::set_fkind(s).is_none()
                    && !may_be_non_number(s)
                {
                    return Side::Number;
                }
                match set_nk(s) {
                    NK::Exact => Side::Number,
                    NK::F64 | NK::F32 => Side::Float,
                    NK::Unknown if !may_be_non_number(s) => Side::Number,
                    _ => {
                        // a text: one of a set of texts (`Str`, `Str: r"…"`, `"a" | "b"`,
                        // `in ["a", "b"]`)
                        if all_texts(s)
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
        // a list with no end has `first` and `rest` only: comparing it reads to its end
        if matches!(v, V::Gen(..) | V::List(_)) && self.list_ends(v)? == Some(false) {
            return super::lists::endless_field(name, span);
        }
        let what = match side {
            Side::Number => "a number",
            Side::Float => "a float",
            Side::Text => "a text",
            Side::Bool => "a Bool",
            Side::Tag => "an id",
            Side::List => "a list",
            Side::Fields => "a struct",
            Side::Unknown => {
                let _ = v;
                "a value"
            }
        };
        // what is written instead, for the habits of other languages
        let instead = match (side, name) {
            (Side::Text, "add") => ". Texts are put together in a text with holes, `f\"{a}{b}\"`, or with the library's `join` (section 10)",
            (Side::Text, "mul") => ". A text written out several times is `(join: { parts: [s; 3], by: \"\" }).text` (section 10)",
            (Side::List, "add") => ". Two lists one after the other are `[..xs, ..ys]` (section 4)",
            (Side::Bool, "add" | "mul") => ". Bools are combined with `and`, `or` and `not` (section 2)",
            (Side::Fields, "eq") => ". A struct has no `eq` until it gives one: narrow it with the library's `EqualByFields`, or ask `(same: { a, b }).value` (sections 9 and 10)",
            (Side::Fields, "neg") => ". A struct has no `neg` until it gives one, `neg: { of: _, value: … }` (section 9)",
            (Side::Fields, "cmp") => ". A struct has no `cmp` until it gives one: narrow it with the library's `OrderedByFields` (section 9)",
            _ => "",
        };
        let sym = match name {
            "add" => "+",
            "sub" => "-",
            "mul" => "*",
            "div" => "/",
            "rem" => "%",
            "eq" => "==",
            "cmp" => "<",
            "neg" => "-",
            _ => "",
        };
        let op = if sym.is_empty() { "this operator".to_string() } else { format!("`{sym}`") };
        // the value itself, when it is one that can be written
        let which = match self.short_value(v) {
            Some(t) if side != Side::Unknown => format!("`{t}`, {what},"),
            Some(t) => format!("`{t}`"),
            None => what.to_string(),
        };
        let e = super::Error::new(
            "E-NO-FIELD",
            span,
            if name == "neg" {
                format!("a minus sign cannot stand before {which} since some value of its set has no field `neg`")
            } else {
                format!("{op} cannot work on {which} since some value of its set has no field `{name}`")
            },
        )
        .with_because(if name == "neg" {
            "a minus sign reads the field `neg` of the value after it (section 9)".to_string()
        } else {
            format!("{op} reads the field `{name}` of its sides, and both must be known to have it (section 9)")
        })
        .with_help(lower_first(instead.trim_start_matches(". ")));
        Err(e)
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

    /// `(side.name: { left: a, right: b }).value`, for a side that gives the field itself,
    /// or nothing (`never`) where its operator has no value for the pair: an empty part of
    /// the union `a.name | b.name` leaves nothing (section 9).
    pub(crate) fn field_answer(&mut self, side: &V, name: &str, a: &V, b: &V, span: Span) -> R<V> {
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
        if q.is_never() {
            return Ok(V::Never);
        }
        // the operator's struct given the pair is a part of the union: where it has no value
        // it leaves nothing, so its `value` is read as a field that may be empty is
        let reached = self.reached_never.take();
        let q_kept = q.clone();
        self.lenient += 1;
        let r = self.get_field(q, "value", span);
        self.lenient -= 1;
        let here = std::mem::replace(&mut self.reached_never, reached);
        let v = r?;
        // (an answer that is a struct with no value, as in `trip + time`, whose `dims` would
        // be two things at once, leaves the operator's struct with no value: reading `value`
        // has already given nothing)
        if !v.is_never() {
            // the answer as a struct of its own: what was worked out of it while asking
            // whether it has a value (with less depth allowed, `strict.rs`) is not kept
            if let V::Struct(sv) = &v {
                let inst = sv.inst.get();
                return Ok(V::Struct(StructV::new(sv.pieces.clone(), inst, &self.made)));
            }
            return Ok(v);
        }
        if self.lenient == 0 {
            let owner = self.owner_name(side, name);
            // why the operator given the pair has no value, said of what the program wrote
            // (not of the operator's own field `value`)
            let why = match &q_kept {
                V::Struct(_) => self.empty_reason(&q_kept),
                _ => None,
            }
            .map(|w| {
                let w = w
                    .strip_prefix("its field `value` is empty (")
                    .and_then(|w| w.strip_suffix(')'))
                    .unwrap_or(&w)
                    .to_string();
                if w == "its field `value` is empty" {
                    String::new()
                } else {
                    format!(": {w}")
                }
            })
            .unwrap_or_default();
            self.why_none.push(match here {
                Some(_) if !why.is_empty() => format!("{owner}'s `{name}` has no value for it{why}"),
                Some(sp) => format!(
                    "{owner}'s `{name}` reaches `_ => never` on line {}",
                    ast::line(sp)
                ),
                None => format!("{owner}'s `{name}` has no value for it{why}"),
            });
        }
        Ok(v)
    }

    /// Whether the two sides' field `name` is one definition, the same wherever it is made
    /// (`strict.rs`, `definition_key`).
    pub(crate) fn same_field_definition(&mut self, a: &V, b: &V, name: &str, span: Span) -> R<bool> {
        let fa = match self.get_field(a.clone(), name, span) {
            Ok(V::Struct(s)) => s,
            _ => return Ok(false),
        };
        let fb = match self.get_field(b.clone(), name, span) {
            Ok(V::Struct(s)) => s,
            _ => return Ok(false),
        };
        // a piece copied with `..` says the same statements as the piece it copies, so it is
        // the same definition (section 3, "Copying")
        let plain = |k: Vec<(usize, Vec<String>)>| -> Vec<(usize, Vec<String>)> {
            let mut k: Vec<(usize, Vec<String>)> = k
                .into_iter()
                .map(|(l, s)| (l, s.into_iter().filter(|x| x != "\u{0}copied").collect()))
                .collect();
            k.sort();
            k.dedup();
            k
        };
        Ok(match (self.definition_key(&fa), self.definition_key(&fb)) {
            (Some(x), Some(y)) => plain(x) == plain(y),
            _ => false,
        })
    }

    /// The two sides' answers put together: `((a.op | b.op): { left: a, right: b }).value`,
    /// with each side's part already given the pair (section 9). A side with no value leaves
    /// nothing; two different answers are either of them.
    ///
    /// Two different answers are kept as they are, `x | y`: a value that is not one value
    /// is an error where it is used (section 6). So that the error can say where the two
    /// came from, which sides gave which answer is noted by the union (`two_answers`).
    #[allow(clippy::too_many_arguments)]
    pub fn combine_answers(&mut self, x: V, y: V, name: &str, a: &V, b: &V) -> V {
        match (x.is_never(), y.is_never()) {
            (true, true) => V::Never,
            (true, false) => y,
            (false, true) => x,
            (false, false) => {
                let r = self.either(x.clone(), y.clone());
                if let V::Union(alts) = &r {
                    if self.lenient == 0 {
                        let pair = self.pair_text(a, b);
                        let (oa, ob) = (self.owner_name(a, name), self.owner_name(b, name));
                        let (ta, tb) = (self.answer_text(&x), self.answer_text(&y));
                        self.two_answers.insert(
                            Rc::as_ptr(alts) as usize,
                            format!("both sides' `{name}` have a value for {pair}: {oa}'s gives {ta}, and {ob}'s gives {tb} (section 9: give each pair to one of them)"),
                        );
                    }
                }
                r
            }
        }
    }

    /// An answer as the language writes it: its value when it is known, else its set.
    fn answer_text(&mut self, v: &V) -> String {
        self.lenient += 1;
        let t = self.show_value(v, Span::call_site());
        self.lenient -= 1;
        match t {
            Ok(t) if t.len() <= 60 => t,
            _ => self.set_text(v, 0),
        }
    }

    /// `x | y` for two answers, each of which may be there only where a test holds (a
    /// `match` decided as the program runs): where only one is there, it is the answer.
    fn either(&mut self, x: V, y: V) -> V {
        match (x, y) {
            (V::Guarded(c, x), y) => {
                let both = self.either((*x).clone(), y.clone());
                self.choice(c, both, y)
            }
            (x, V::Guarded(c, y)) => {
                let both = self.either(x.clone(), (*y).clone());
                self.choice(c, both, x)
            }
            (x, y) => V::union(vec![x, y]),
        }
    }

    /// The pair an operator was given, as its sides are known (`[DegreesC, Kilometres]`),
    /// for its message when neither side has a value.
    fn pair_text(&mut self, a: &V, b: &V) -> String {
        let a = self.kind_name(a);
        let b = self.kind_name(b);
        format!("[{a}, {b}]")
    }

    /// The name a value is best known by: for a struct, the most particular name of the
    /// program or library already worked out whose definition it is built from, other than
    /// the value itself (`trip` is built from `Kilometres`); for anything else, its value or
    /// set as written.
    pub(crate) fn kind_name(&mut self, v: &V) -> String {
        if let V::Struct(sv) = v {
            let keys = sv.lit_keys();
            let mut best: Option<(usize, String)> = None;
            for d in self.defs.clone() {
                let DefState::Done(V::Struct(dv)) = &*d.state.borrow() else {
                    continue;
                };
                let dk = dv.lit_keys();
                // (a name made of exactly the value's own pieces is the value itself)
                if dk.is_empty() || dk.len() == keys.len() || !dk.iter().all(|k| keys.contains(k)) {
                    continue;
                }
                if best.as_ref().is_none_or(|(n, _)| dk.len() > *n) {
                    best = Some((dk.len(), d.name.clone()));
                }
            }
            return best.map(|(_, n)| n).unwrap_or_else(|| "a struct".into());
        }
        match self.show_value(v, Span::call_site()) {
            Ok(t) if t.len() <= 40 => t,
            _ => self.set_text(v, 0),
        }
    }

    /// The name of the definition that gives a side its operator field `name`: the most
    /// general name already worked out that has the field and that the side is built from
    /// (a temperature's `mul` is `Quantity`'s).
    fn owner_name(&mut self, side: &V, name: &str) -> String {
        let V::Struct(sv) = side else {
            return match self.side(side) {
                Side::Number => "a number".into(),
                Side::Text => "a text".into(),
                Side::Bool => "a Bool".into(),
                Side::List => "a list".into(),
                _ => "this value".into(),
            };
        };
        let keys = sv.lit_keys();
        let mut best: Option<(usize, String)> = None;
        for d in self.defs.clone() {
            let DefState::Done(V::Struct(dv)) = &*d.state.borrow() else {
                continue;
            };
            let dk = dv.lit_keys();
            if dk.is_empty() || !dv.has(name) || !dk.iter().all(|k| keys.contains(k)) {
                continue;
            }
            if best.as_ref().is_none_or(|(n, _)| dk.len() < *n) {
                best = Some((dk.len(), d.name.clone()));
            }
        }
        best.map(|(_, n)| n).unwrap_or_else(|| "this struct".into())
    }

    /// The result of an operator neither side has a value for: `never`, with the reason kept
    /// for the message of the name it is written in (`r` has no value: neither side's `mul`
    /// has a value for [DegreesC, Kilometres] …).
    fn no_side_answers(&mut self, name: &str, a: &V, b: &V, reasons: usize) -> V {
        if self.lenient == 0 {
            let why: Vec<String> = self.why_none.drain(reasons..).collect();
            let pair = self.pair_text(a, b);
            let sym = match name {
                "add" => "+",
                "sub" => "-",
                "mul" => "*",
                "div" => "/",
                "rem" => "%",
                "eq" => "==",
                _ => "",
            };
            // two plain values (numbers, texts, Bools) are written as the operator works on
            // them; structs are named in the pair
            let written = match (sym, a, b) {
                ("", ..) => String::new(),
                (s, V::Val(_), V::Val(_)) => match (self.short_value(a), self.short_value(b)) {
                    (Some(x), Some(y)) => format!("`{x} {s} {y}` has none: "),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            let mut text = format!("{written}neither side's `{name}` has a value for {pair}");
            // each side's reason is a step of why (`mod.rs`, `because_lines`)
            for w in why {
                text.push('\n');
                text.push_str(&w);
            }
            self.never_why = Some(text);
        } else {
            self.why_none.truncate(reasons);
        }
        V::Never
    }

    // ------------------------------------------------------------------ -x

    /// `-x` (section 9): short for `(x.neg: { of: x }).value`. A number's `neg` is provided,
    /// as its other operators are: it is the number times -1.
    pub fn negate(&mut self, v: V, span: Span) -> R<V> {
        let v = self.need(v, span)?;
        self.negate_v(v, span)
    }

    fn negate_v(&mut self, v: V, span: Span) -> R<V> {
        match v {
            V::Never => Ok(V::Never),
            V::Choice(c, x, y) => {
                let p = self.negate_v((*x).clone(), span)?;
                let q = self.negate_v((*y).clone(), span)?;
                Ok(self.choice(c, p, q))
            }
            V::Guarded(c, x) => {
                let r = self.negate_v((*x).clone(), span)?;
                Ok(super::eval::guard(c, r))
            }
            V::Res(t, s) if structural_set(&s) => {
                let w = self.view(t, (*s).clone())?;
                if matches!(w, V::Res(..)) {
                    self.no_op_field(&w, Side::Unknown, "neg", span)
                } else {
                    self.negate_v(w, span)
                }
            }
            V::Struct(_) => self.neg_answer(&v, span),
            V::Val(ref x) if super::floats::value_fkind(x).is_some() => {
                let r = self.neg_answer(&v, span)?;
                self.float_answer(r, span)
            }
            other => {
                let minus_one = V::Val(Value::Num(std::rc::Rc::new(crate::value::rat(-1))));
                self.arith(ast::BinOp::Mul, other, minus_one, span)
            }
        }
    }

    /// `(x.neg: { of: x }).value` for a struct, which gives the field itself.
    fn neg_answer(&mut self, x: &V, span: Span) -> R<V> {
        if let V::Struct(sv) = x {
            if sv.has("neg") && !written_field(sv, "neg") {
                return err(
                    "E-NO-FIELD",
                    span,
                    "this struct's `neg` is data, a value it was given (a pair of a `for` in braces), so it is no operator: operators are read only from fields written in braces (section 10)".to_string(),
                );
            }
        }
        let f = match self.get_field(x.clone(), "neg", span) {
            Err(e) if e.code == "E-NO-FIELD" => {
                return self.no_op_field(x, Side::Fields, "neg", span)
            }
            other => other?,
        };
        let of = V::Struct(StructV::new(
            vec![Piece::Given {
                name: "of".into(),
                val: x.clone(),
            }],
            None,
            &self.made,
        ));
        let q = self.meet(f, of, span)?;
        if q.is_never() {
            return Ok(V::Never);
        }
        let v = self.get_field(q, "value", span)?;
        if let V::Struct(sv) = &v {
            let inst = sv.inst.get();
            return Ok(V::Struct(StructV::new(sv.pieces.clone(), inst, &self.made)));
        }
        Ok(v)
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
        // a float with a float or a number: the float's operator, as the prelude writes it
        // for values known when compiling; for one that arrives while the program runs, the
        // run-time step that agrees with it (Rust's own `f64` arithmetic, `floats.rs`)
        if (sa == Side::Float || sb == Side::Float)
            && matches!(sa, Side::Float | Side::Number)
            && matches!(sb, Side::Float | Side::Number)
        {
            // a number whose kind is not known (`Number | F64`): which kind it is is found as
            // the program runs, each kind answering with its own field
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
            if self.known(&a) && self.known(&b) {
                let side = if sa == Side::Float { a.clone() } else { b.clone() };
                let reasons = self.why_none.len();
                let r = self.field_answer(&side, name, &a, &b, span)?;
                let r = self.float_answer(r, span)?;
                if r.is_never() {
                    return Ok(self.no_side_answers(name, &a, &b, reasons));
                }
                self.why_none.truncate(reasons);
                return Ok(r);
            }
            return self.number_arith(op, a, b, span);
        }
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
            let r = self.number_arith(op, a.clone(), b.clone(), span)?;
            if r.is_never() && !a.is_never() && !b.is_never() {
                // say why two numbers have no answer: a division by zero, or two kinds of
                // number that do not meet (section 2)
                let zero = matches!(&b, V::Val(Value::Num(n)) if num_traits::Zero::is_zero(&**n));
                if zero && matches!(op, ast::BinOp::Div | ast::BinOp::Rem) {
                    if self.lenient == 0 {
                        let x = self.short_value(&a).unwrap_or_else(|| "a".into());
                        self.never_why = Some(format!(
                            "`{x} {} 0` divides by zero, which has no value\n`a / b` and `a % b` need `b` known not to be 0 (section 2)",
                            op.text()
                        ));
                    }
                    return Ok(V::Never);
                }
                let reasons = self.why_none.len();
                return Ok(self.no_side_answers(name, &a, &b, reasons));
            }
            return Ok(r);
        }
        // both sides give the field with one definition (two quantities' `div`): the two
        // answers have the same definition and the same `left` and `right`, so they are the
        // same thing (section 1) and are worked out once, as for two numbers
        let reasons = self.why_none.len();
        let r = if sa == Side::Fields
            && sb == Side::Fields
            && self.same_field_definition(&a, &b, name, span)?
        {
            // one operator: `a.add | b.add` is that one
            self.field_answer(&a, name, &a, &b, span)?
        } else {
            let x = self.arith_answer(&a, sa, name, &a, &b, span)?;
            let y = self.arith_answer(&b, sb, name, &a, &b, span)?;
            self.combine_answers(x, y, name, &a, &b)
        };
        if r.is_never() {
            return Ok(self.no_side_answers(name, &a, &b, reasons));
        }
        self.why_none.truncate(reasons);
        Ok(r)
    }

    /// A number not known when compiling, of a kind not known either (`Number | F64`):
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
            // a number's field knows two numbers; here the pair is not two numbers, so it
            // has no value
            Side::Number => {
                if self.lenient == 0 {
                    self.why_none
                        .push(format!("a number's `{name}` knows only two numbers"));
                }
                Ok(V::Never)
            }
            Side::Fields | Side::Float => {
                let r = self.field_answer(side, name, a, b, span)?;
                self.float_answer(r, span)
            }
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
        // a template that is a text compares as its text (`templates.rs`)
        let a = self.as_text(a, span)?;
        let b = self.as_text(b, span)?;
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
        // (a struct `Empty` or `Cons` did not make is no list, whatever its fields are called;
        // one that gives its own `eq` or `cmp` answers with them)
        if sv.has("eq") || sv.has("cmp") || !self.struct_is_list(sv)? {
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
        let floats = (sa == Side::Float || sb == Side::Float)
            && matches!(sa, Side::Float | Side::Number)
            && matches!(sb, Side::Float | Side::Number);
        if floats && !(self.known(&a) && self.known(&b)) {
            // a float that arrives while the program runs: the run-time comparison, exact
            // with a number, IEEE's with a float (`floats.rs`)
            return self.provided_same_kind(op, a, b, span);
        }
        if sa != Side::Fields && sb != Side::Fields && !floats {
            // fields the compiler provides on both sides
            let r = self.provided_compare(op, a.clone(), sa, b.clone(), sb, span)?;
            if r.is_never() && !a.is_never() && !b.is_never() {
                let reasons = self.why_none.len();
                return Ok(self.no_side_answers(name, &a, &b, reasons));
            }
            return Ok(r);
        }
        let reasons = self.why_none.len();
        let ans = if floats {
            // known floats: the float's `eq` or `cmp`, as the prelude writes it
            let side = if sa == Side::Float { a.clone() } else { b.clone() };
            self.field_answer(&side, name, &a, &b, span)?
        } else if sa == Side::Fields
            && sb == Side::Fields
            && self.same_field_definition(&a, &b, name, span)?
        {
            self.field_answer(&a, name, &a, &b, span)?
        } else {
            let x = self.compare_answer(&a, sa, name, &a, &b, span)?;
            let y = self.compare_answer(&b, sb, name, &a, &b, span)?;
            self.combine_answers(x, y, name, &a, &b)
        };
        if ans.is_never() {
            return Ok(self.no_side_answers(name, &a, &b, reasons));
        }
        self.why_none.truncate(reasons);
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
            Side::Fields | Side::Float => self.field_answer(side, name, a, b, span),
            // a tag is equal only to itself, so a tag's `eq` knows every pair: a struct is
            // not the tag
            Side::Tag | Side::Bool if name == "eq" => Ok(V::Val(self.cx.bool_val(false))),
            // the field the compiler gives knows only two values of its own kind
            _ => Ok(V::Never),
        }
    }

    /// `a op b` where both sides have the field from the compiler. When both are of one kind,
    /// the two answers are one; otherwise neither has a value, but a tag's `eq`, which says a
    /// tag is equal only to itself.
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
            // neither side has a value for the pair
            _ => Ok(V::Never),
        }
    }

    // ------------------------------------------------------------------ fields read by name

    /// `v.name` for an operator field of a value whose field the compiler provides: a
    /// struct `{ left: _, right: _, value: … }` that answers as the operator does.
    pub fn provided_op_field(&mut self, v: &V, name: &str, span: Span) -> R<V> {
        let side = self.side(v);
        // the library's struct of the operator fields of this kind (`prelude.graph`)
        let kind = match side {
            Side::Number => "number",
            Side::Text => "text",
            Side::Bool => "bool",
            Side::List => "list",
            Side::Tag => "id",
            _ => "",
        };
        let set = match super::library::OPERATOR_FIELDS.iter().find(|(k, _, _)| *k == kind) {
            Some((_, home, _)) => *home,
            None => return self.no_op_field(v, side, name, span),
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
    pub(super) fn union_parts(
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
                    crate::value::Desc::Range { .. } => Side::Number,
                    crate::value::Desc::F64 | crate::value::Desc::F32 => Side::Float,
                    crate::value::Desc::Str => Side::Text,
                    crate::value::Desc::Tags => Side::Tag,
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
        V::Ty(d) => matches!(**d, crate::value::Desc::Tags),
        V::Union(xs) => xs.iter().all(all_tags),
        V::Inter(xs) => xs.iter().any(all_tags),
        V::Listed(l) => all_tags(&l.members),
        _ => false,
    }
}

/// Whether every member of the set `s` is a text.
pub(crate) fn all_texts(s: &V) -> bool {
    match s {
        V::Val(Value::Str(_)) | V::Regex(_) => true,
        V::Ty(d) => matches!(**d, crate::value::Desc::Str),
        V::Union(xs) => xs.iter().all(all_texts),
        // what is in all of these: texts when one of them is
        V::Inter(xs) => xs.iter().any(all_texts),
        V::Listed(l) => all_texts(&l.members),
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
pub(crate) fn written_field(sv: &StructV, f: &str) -> bool {
    sv.pieces.iter().any(|p| match p {
        Piece::Lit { lit, skip, .. } => lit.written.contains(f) && !skip.contains(f),
        Piece::Provided { name, .. } => name == f,
        Piece::Given { .. } | Piece::Rule(_) => false,
    })
}

/// `text` with its first letter small, for a help line that was a sentence of its own.
fn lower_first(text: &str) -> String {
    let mut c = text.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}
