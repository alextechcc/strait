//! Operators read from the prelude's tables (book section 9; OPEN_QUESTIONS 139, option C):
//! `a * b` is `operators.mul[{ left: a, right: b }]`, the member of the table `mul` at the
//! pair, and `-x` is `operators.neg[{ right: x }]`; `==` reads `operators.eq`, and `< <= > >=` read
//! `operators.cmp`. A table is a struct of rules, each about a set of pairs; a file adds rules
//! with a statement about the table (`operators.mul: { … }`, a piece of the prelude's
//! `operators`, `eval.rs`, `compute_def`).
//!
//! - one rule about the pair: its member there;
//! - two rules about it: both answer, so the answer is in both (they meet);
//! - no rule: no value (`never`), the reason kept for the name's error;
//! - a pair some of whose values a rule is about, decided as the program runs: that rule's
//!   member where it is.
//!
//! The prelude's rules over two numbers, two values of one kind compared, and an id beside
//! anything are the language's own: their answers cannot be written in terms of anything
//! simpler, so they are worked out here directly, and arithmetic on numbers known while
//! compiling is folded then. A rule a file adds about such a pair is met with that answer
//! (`provided_and_added`). Floats known while compiling are answered by the prelude's rules over
//! `FloatPair` as written; floats that arrive, by Rust's own arithmetic, which a test checks
//! agrees with them (`floats.rs`).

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
        static NAMES: Vec<String> = match super::library::library_program() {
            Ok(p) => p
                .items
                .iter()
                .filter_map(|i| match i {
                    graph_syntax::book::Item::Statement(s) => s.tag_name().map(|n| n.name.to_string()),
                    _ => None,
                })
                .collect(),
            Err(_) => Vec::new(),
        };
    }
    NAMES.with(|n| n.iter().any(|x| x == name))
}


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

pub(crate) fn arith_field(op: ast::BinOp) -> &'static str {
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
            Side::Unknown => "a value",
        };
        let sym = op_symbol(name);
        let sym = if name == "cmp" { "<" } else if name == "neg" { "-" } else { sym };
        let op = if sym.is_empty() { "this operator".to_string() } else { format!("`{sym}`") };
        // the value itself, when it is one that can be written
        let which = match self.short_value(v) {
            Some(t) if side != Side::Unknown => format!("`{t}`, {what}"),
            Some(t) => format!("`{t}`"),
            None => what.to_string(),
        };
        let about = if side != Side::Unknown && self.short_value(v).is_some() {
            "is about it"
        } else {
            "is about every value of its set"
        };
        let e = super::Error::new(
            "E-NO-FIELD",
            span,
            if name == "neg" {
                format!("a minus sign cannot stand before {which}: no rule of `operators.neg` {about}")
            } else {
                format!("{op} cannot work on {which}: no rule of `operators.{name}` {about}")
            },
        )
        .with_because(if name == "neg" {
            "a minus sign reads the member of `operators.neg` at the value after it (section 9)".to_string()
        } else {
            format!("{op} reads the member of `operators.{name}` at its two sides, and a rule must be about every pair they may be (section 9)")
        })
        .with_help(instead_text(side, side, name));
        Err(e)
    }

    /// `{ right: x }`: the key of `operators.neg` (a struct, so that a text is never read as a
    /// field's name, as `x["name"]` is)
    fn of_key(&self, x: &V) -> V {
        V::Struct(StructV::new(
            vec![Piece::Given { name: "right".into(), val: x.clone() }],
            None,
            &self.made,
        ))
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
        // only a value given to the struct (a member a walk gave it, a map's name) is
        // data, so `+` does not read an `add` that came as a pair (section 10)
        if let V::Struct(sv) = side {
            if sv.has(name) && !written_field(sv, name) {
                return err(
                    "E-NO-FIELD",
                    span,
                    format!("this struct's `{name}` is data, a value it was given (a pair a walk gave it), so it is no operator: operators are read only from fields written in braces (section 10)"),
                );
            }
        }
        let f = match self.get_field(side.clone(), name, span) {
            Err(e) if e.code == "E-NO-FIELD" => {
                return self.no_op_field(side, Side::Fields, name, span)
            }
            other => other?,
        };
        // the operator's rule at the pair (`both[{ left, right }]: …`): where it has no value it
        // leaves nothing, so its member is read as a field that may be empty is
        let lr = self.left_right(a, b);
        let reached = self.reached_never.take();
        self.lenient += 1;
        // (a struct answer with an empty field has no value, as a narrowed struct's field
        // holding it had none: it is needed here)
        let r = self.index(f.clone(), lr.clone(), span).and_then(|r| {
            let none = self.none_value();
            match r {
                r if r.is_val_of(&none) => Ok(V::Never),
                V::Struct(sv) => self.need_struct(sv, span),
                r => Ok(r),
            }
        });
        self.lenient -= 1;
        let q_kept = lr;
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
        // rules written in one place (`both[{ left, right }]: …` of one type): one definition
        let rules = |s: &StructV| -> Option<Vec<usize>> {
            let mut out = Vec::new();
            for p in &s.pieces {
                match p {
                    Piece::Rule(r) => out.push(r.value.0 as usize),
                    _ => return None,
                }
            }
            (!out.is_empty()).then(|| {
                out.sort();
                out
            })
        };
        if let (Some(x), Some(y)) = (rules(&fa), rules(&fb)) {
            return Ok(x == y);
        }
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
                    best = Some((dk.len(), d.name.to_string()));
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
                best = Some((dk.len(), d.name.to_string()));
            }
        }
        best.map(|(_, n)| n).unwrap_or_else(|| "this struct".into())
    }

    /// The result of an operator whose table has no member at its pair: `never`, with the
    /// reason kept for the message of the name it is written in (`r` has no value:
    /// `operators.mul` has no rule for [DegreesC, Kilometres] …). `covered`: a rule is about
    /// the pair, and its member there has no value (the reasons say why).
    fn no_rule_answers(&mut self, name: &str, a: &V, b: &V, reasons: usize, covered: bool) -> V {
        if self.lenient == 0 {
            let why: Vec<String> = self.why_none.drain(reasons..).collect();
            let pair = self.pair_text(a, b);
            let sym = op_symbol(name);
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
            let mut text = if covered {
                format!("{written}`operators.{name}` has no value for {pair}")
            } else {
                format!("{written}`operators.{name}` has no rule for {pair}")
            };
            // each reason is a step of why (`mod.rs`, `because_lines`)
            for w in why {
                text.push('\n');
                text.push_str(&w);
            }
            if !covered {
                let (sa, sb) = (self.side(a), self.side(b));
                let instead = instead_text(sa, sb, name);
                if !instead.is_empty() {
                    text.push('\n');
                    text.push_str(&instead);
                }
            }
            self.never_why = Some(text);
        } else {
            self.why_none.truncate(reasons);
        }
        V::Never
    }

    /// The prelude's table of an operator (`operators.add`, …, `operators.cmp`): a struct of
    /// rules keyed by the operator's sides (OPEN_QUESTIONS 139, option C), with every rule a
    /// file adds by a statement about it.
    fn operator_table(&mut self, name: &str, span: Span) -> R<Rc<StructV>> {
        let Some(i) = self.lib_by_name.get("operators").copied() else {
            return err("E-INTERNAL", span, "the prelude has no `operators`".to_string());
        };
        let ops = self.name_value(i)?;
        let t = self.get_field(ops, name, span)?;
        match self.need(t, span)? {
            V::Struct(sv) => Ok(sv),
            _ => err("E-INTERNAL", span, format!("the prelude's `operators.{name}` is no table of rules")),
        }
    }

    /// `a op b` for a pair the language does not answer itself: the member of the
    /// operator's table at `{ left: a, right: b }`.
    pub(crate) fn pair_answer(&mut self, name: &str, a: &V, b: &V, span: Span) -> R<V> {
        let key = self.left_right(a, b);
        self.table_answer(name, key, a, Some(b), span)
    }

    /// `a op b` with `b` not worked out yet: the member of the operator's table at `{ left:
    /// a, right: b }`, whose `right` is worked out, in `env`, only where a rule reads it
    /// (OPEN_QUESTIONS 151: `x or d` works out `d` only where `x` is a `Failure`).
    pub(crate) fn pair_answer_later(&mut self, name: &str, a: &V, b: &ast::Expr, env: &Env, span: Span) -> R<V> {
        let key = V::Struct(StructV::new(
            vec![
                Piece::Given { name: "left".into(), val: a.clone() },
                Piece::Later {
                    name: "right".into(),
                    expr: AstRef(b as *const ast::Expr),
                    env: env.clone(),
                    open: self.rule_sets_open.len(),
                },
            ],
            None,
            &self.made,
        ));
        self.table_answer(name, key, a, None, span)
    }

    /// The right side of an operator's key, for saying why the table has no member there:
    /// `b` as given, or the key's field given as written, worked out now (only where there is
    /// no member, after the rules read what they read); `never` for a key of one side.
    fn right_side(&mut self, key: &V, b: Option<&V>, span: Span) -> R<V> {
        if let Some(b) = b {
            return Ok(b.clone());
        }
        let V::Struct(sv) = key else { return Ok(V::Never) };
        let later = sv.pieces.iter().find_map(|p| match p {
            Piece::Later { name, .. } => Some(name.to_string()),
            _ => None,
        });
        match later {
            Some(f) => self.get_field(key.clone(), &f, span),
            None => Ok(V::Never),
        }
    }

    /// The member of the operator's table `name` at `key` (`{ left: a, right: b }`, or the
    /// value itself for `neg`): what each rule about the key writes, met where two are about
    /// it, as a field written twice is. A key no rule is about has no member: the operator has
    /// no value there (`never`, with the reason kept for the name's error), as before an
    /// operator no side answered. A key some of whose values a rule is about, decided as the
    /// program runs, has that rule's member where it is.
    pub(crate) fn table_answer(&mut self, name: &str, key: V, a: &V, b: Option<&V>, span: Span) -> R<V> {
        let table = self.operator_table(name, span)?;
        let reasons = self.why_none.len();
        let reached = self.reached_never.take();
        let mut full: Option<V> = None;
        let mut parts: Option<V> = None;
        let mut rules_about = Vec::new();
        for i in 0..table.pieces.len() {
            let Piece::Rule(r) = &table.pieces[i] else { continue };
            let r = r.clone();
            let fit = self.fits(&key, &r.names, span)?;
            let t = match fit {
                Fit::No => continue,
                Fit::Yes => self.rule_at_key(&r, key.clone(), &table, span)?,
                Fit::Partly => {
                    let at = self.meet(key.clone(), r.names.clone(), span)?;
                    self.rule_at_key(&r, at, &table, span)?
                }
                Fit::Test(c) => {
                    let at = self.meet(key.clone(), r.names.clone(), span)?;
                    let t = self.rule_at_key(&r, at, &table, span)?;
                    super::eval::guard(c, t)
                }
            };
            rules_about.push(r.span);
            if fit == Fit::Yes {
                full = Some(match full {
                    None => t,
                    Some(x) => self.meet(x, t, span)?,
                });
            } else {
                parts = Some(match parts {
                    None => t,
                    Some(x) => self.either(x, t),
                });
            }
        }
        let here = std::mem::replace(&mut self.reached_never, reached);
        let r = match (full, parts) {
            (Some(x), Some(y)) => self.meet(x, y, span)?,
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => {
                self.no_rule_hit = true;
                let b = self.right_side(&key, b, span)?;
                return Ok(self.no_rule_answers(name, a, &b, reasons, false));
            }
        };
        // a member that is a struct with no value (`trip + time`, whose `dims` would be two
        // things at once) is no value
        let why = match &r {
            V::Struct(_) => self.empty_reason(&r),
            _ => None,
        };
        if r.is_never() || why.is_some() {
            if self.lenient == 0 {
                let at = rules_about
                    .iter()
                    .map(|sp| format!("line {}", ast::line(*sp)))
                    .collect::<Vec<_>>()
                    .join(" and ");
                self.why_none.push(match (here, why) {
                    (_, Some(w)) => format!("its rule ({at}) gives a value that has none: {w}"),
                    (Some(sp), None) => format!("its rule ({at}) reaches `_ => never` on line {}", ast::line(sp)),
                    (None, None) => format!("its rule ({at}) has no value for it"),
                });
            }
            let b = self.right_side(&key, b, span)?;
            return Ok(self.no_rule_answers(name, a, &b, reasons, true));
        }
        self.why_none.truncate(reasons);
        // the answer as a struct of its own: what was worked out of it while asking whether
        // it has a value (with less depth allowed, `strict.rs`) is not kept
        if let V::Struct(sv) = &r {
            let inst = sv.inst.get();
            return Ok(V::Struct(StructV::new(sv.pieces.clone(), inst, &self.made)));
        }
        self.float_answer(r, span)
    }

    /// A pair the language answers itself (two numbers, two values of one kind compared, an id
    /// beside anything) with the answer `provided`, met with the member of every rule a file
    /// added to the table that is about the pair: two rules about one pair both answer
    /// (OPEN_QUESTIONS 139, option C). The prelude's own rules are those answers, so they are
    /// not asked again. Whether a rule may be about such a pair is asked once per rule and
    /// kinds of sides.
    pub(crate) fn provided_and_added(&mut self, name: &str, provided: V, a: &V, b: &V, span: Span) -> R<V> {
        // a rule is added to a table only by a statement about it at the top of a file
        // (`operators.add: { … }`): with none, the table holds the prelude's rules alone
        if !self.table_has_added_rules(name) {
            return Ok(provided);
        }
        let table = self.operator_table(name, span)?;
        let (ka, kb) = (self.side(a), self.side(b));
        let mut acc = provided;
        for i in 0..table.pieces.len() {
            let Piece::Rule(r) = &table.pieces[i] else { continue };
            let r = r.clone();
            if env_is_library(&r.env) {
                continue;
            }
            let probe_key = (Rc::as_ptr(&r) as usize, ka as u8, kb as u8);
            let may = match self.rules_on_provided.get(&probe_key) {
                Some(m) => *m,
                None => {
                    let (Some(sa), Some(sb)) = (self.kind_set(ka), self.kind_set(kb)) else { continue };
                    let probe = self.left_right(&sa, &sb);
                    let m = self.fits(&probe, &r.names, span)? != Fit::No;
                    self.rules_on_provided.insert(probe_key, m);
                    m
                }
            };
            if !may {
                continue;
            }
            let key = self.left_right(a, b);
            let t = match self.fits(&key, &r.names, span)? {
                Fit::No => continue,
                Fit::Yes => self.rule_at_key(&r, key, &table, span)?,
                Fit::Partly => {
                    let at = self.meet(key, r.names.clone(), span)?;
                    self.rule_at_key(&r, at, &table, span)?
                }
                Fit::Test(c) => {
                    let at = self.meet(key, r.names.clone(), span)?;
                    let t = self.rule_at_key(&r, at, &table, span)?;
                    super::eval::guard(c, t)
                }
            };
            acc = self.meet(acc, t, span)?;
        }
        Ok(acc)
    }

    /// Whether a statement at the top of a file adds a rule to the prelude's table `name`: a
    /// path from the prelude's `operators` through `name` (`operators.mul: { … }`). Found once.
    pub(crate) fn table_has_added_rules(&mut self, name: &str) -> bool {
        if self.added_tables.is_none() {
            let mut found = std::collections::BTreeSet::new();
            let ops = self.lib_by_name.get("operators").copied();
            for ci in 0..self.conds.len() {
                let c = self.conds[ci].clone();
                let Some((root, fields)) = c.condition_path() else { continue };
                let Some(f) = fields.first() else { continue };
                if ops.is_some() && self.def_seen(&root.name, self.cond_scopes[ci]) == ops {
                    found.insert(f.name.to_string());
                }
            }
            self.added_tables = Some(found);
        }
        self.added_tables.as_ref().is_some_and(|t| t.contains(name))
    }

    /// The set of every value of a kind of side, for asking whether a rule may be about it.
    fn kind_set(&mut self, k: Side) -> Option<V> {
        match k {
            Side::Number => self.builtin("Number"),
            Side::Text => self.builtin("Str"),
            Side::Tag | Side::Bool => self.builtin("Id"),
            Side::List => {
                let i = self.lib_by_name.get("List").copied()?;
                self.name_value(i).ok()
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------------ -x

    /// `-x` (section 9): the member of the table `operators.neg` at `{ right: x }` (OPEN_QUESTIONS 139,
    /// option C). The rule for a number is the language's own: the number times -1.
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
            V::Struct(_) => {
                let key = self.of_key(&v);
                self.table_answer("neg", key, &v, None, span)
            }
            V::Val(ref x) if super::floats::value_fkind(x).is_some() => {
                let key = self.of_key(&v);
                self.table_answer("neg", key, &v, None, span)
            }
            other => {
                let minus_one = V::Val(Value::Num(std::rc::Rc::new(crate::value::rat(-1))));
                self.arith(ast::BinOp::Mul, other, minus_one, span)
            }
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
                // known floats: the table's rule over `FloatPair`, as the prelude writes it
                return self.pair_answer(name, &a, &b, span);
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
            // a rule a file adds for pairs of numbers answers too (`provided_and_added`)
            let r = self.provided_and_added(name, r, &a, &b, span)?;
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
                return Ok(self.no_rule_answers(name, &a, &b, reasons, false));
            }
            return Ok(r);
        }
        // a value whose set is of no one kind (`_`): some value of it may be in no rule
        for (v, s) in [(&a, sa), (&b, sb)] {
            if s == Side::Unknown {
                return self.no_op_field(v, s, name, span);
            }
        }
        // every other pair: the member of the operator's table at it (OPEN_QUESTIONS 139, C)
        self.no_rule_hit = false;
        let r = self.pair_answer(name, &a, &b, span)?;
        // a text, a Bool, an id or a list no rule is about cannot be a side at all: said
        // where the operator is written, with what is written instead
        if r.is_never() && self.no_rule_hit {
            for (v, s) in [(&a, sa), (&b, sb)] {
                if matches!(s, Side::Text | Side::Bool | Side::Tag | Side::List) {
                    self.never_why = None;
                    return self.no_op_field(v, s, name, span);
                }
            }
        }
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
        Ok(Some(V::List(Rc::new(ListV { items, tail: None, known: Default::default() }))))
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
            if s == Side::Unknown {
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
        // the language's own rules (`SameKindPair`, and `IdPair` for `==`): two values of one
        // kind, or an id beside anything, compared as the compiler compares them
        let tag_side = matches!(sa, Side::Tag | Side::Bool) || matches!(sb, Side::Tag | Side::Bool);
        let same_kind = sa == sb
            || (matches!(sa, Side::Tag | Side::Bool) && matches!(sb, Side::Tag | Side::Bool));
        let provided = !floats
            && ((same_kind && sa != Side::Fields && !(order && sa == Side::Tag))
                || (!order && tag_side));
        if provided {
            let r = self.provided_compare(op, a.clone(), sa, b.clone(), sb, span)?;
            // a rule a file adds for such pairs answers too (`provided_and_added`)
            let r = match op {
                ast::Compare::Eq => self.provided_and_added(name, r, &a, &b, span)?,
                _ => r,
            };
            if r.is_never() && !a.is_never() && !b.is_never() {
                let reasons = self.why_none.len();
                return Ok(self.no_rule_answers(name, &a, &b, reasons, false));
            }
            return Ok(r);
        }
        // every other pair (structs, known floats, two kinds): the member of the table
        self.no_rule_hit = false;
        let ans = self.pair_answer(name, &a, &b, span)?;
        if ans.is_never() {
            // a struct no rule is about cannot be compared at all, as before a rule says how:
            // an error where it is compared (a pattern `== a` included), not an empty answer
            let tag = |s: Side| s == Side::Tag;
            if self.no_rule_hit
                && (sa == Side::Fields || sb == Side::Fields || (order && (tag(sa) || tag(sb))))
            {
                let what = if sa == Side::Fields || (order && tag(sa)) { &a } else { &b };
                let which = match self.short_value(what) {
                    Some(t) if t.len() <= 40 => format!("`{t}`"),
                    _ => self.kind_name(what),
                };
                let sym = match op {
                    ast::Compare::Eq => "==",
                    ast::Compare::Ne => "!=",
                    ast::Compare::Lt => "<",
                    ast::Compare::Le => "<=",
                    ast::Compare::Gt => ">",
                    _ => ">=",
                };
                let pair = self.pair_text(&a, &b);
                self.never_why = None;
                return Err(super::Error::new(
                    "E-NO-FIELD",
                    span,
                    format!("`{sym}` cannot compare {which}: `operators.{name}` has no rule for {pair}"),
                )
                .with_because(format!("`{sym}` reads the member of `operators.{name}` at its two sides, and no rule is about a struct until a program writes one (section 9)"))
                .with_help(instead_text(Side::Fields, Side::Fields, name)));
            }
            return Ok(V::Never);
        }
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
    let fs = super::val::Sym::of(f);
    sv.pieces.iter().any(|p| match p {
        Piece::Lit { lit, skip, .. } => lit.shape.slot(fs).is_some() && (skip.is_empty() || !skip.contains(f)),
        Piece::Provided { name, .. } => name == f,
        Piece::Given { .. } | Piece::Later { .. } | Piece::Rule(_) => false,
    })
}

/// The symbol of an operator's table, for messages.
fn op_symbol(name: &str) -> &'static str {
    match name {
        "add" => "+",
        "sub" => "-",
        "mul" => "*",
        "div" => "/",
        "rem" => "%",
        "eq" => "==",
        _ => "",
    }
}

/// What is written instead, for the habits of other languages, where a table has no rule
/// for two values of these kinds.
fn instead_text(sa: Side, sb: Side, name: &str) -> String {
    let side = if sa == Side::Fields || sb == Side::Fields {
        Side::Fields
    } else if sa == Side::Text || sb == Side::Text {
        Side::Text
    } else if sa == Side::List || sb == Side::List {
        Side::List
    } else if sa == Side::Bool || sb == Side::Bool {
        Side::Bool
    } else {
        sa
    };
    match (side, name) {
        (Side::Text, "add") => "texts are put together in a text with holes, `f\"{a}{b}\"`, or with the library's `join` (section 10)",
        (Side::Text, "mul") => "a text written out several times is `(join: { parts: [s; 3], by: \"\" }).text` (section 10)",
        (Side::List, "add") => "two lists one after the other are `[..xs, ..ys]` (section 4)",
        (Side::Bool, "add" | "mul") => "Bools are combined with `and`, `or` and `not` (section 2)",
        (Side::Fields, "eq") => "a struct is compared where a rule of `operators.eq` is about it: `operators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];`, or ask `(same: { a, b }).value` (sections 9 and 10)",
        (Side::Fields, "cmp") => "a struct is ordered where a rule of `operators.cmp` is about it: `operators.cmp[pair: { left: P, right: P }]: ordered_by_fields[pair];` (section 9)",
        (Side::Fields, _) => return format!("a file gives an operator a meaning for its own sets with a rule of the operator's table: `operators.{name}[pair: {{ left: P, right: P }}]: …;` (section 9)"),
        _ => "",
    }
    .to_string()
}

/// Whether a scope is the library's own: the prelude's rules of a table are the answers the
/// language gives itself.
fn env_is_library(env: &Env) -> bool {
    env.root == Root::Library
}
