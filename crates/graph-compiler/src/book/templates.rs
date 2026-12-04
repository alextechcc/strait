//! A text with holes, `f"…"`, is the library's `Template` (OPEN_QUESTIONS 137, 138 and 139): a
//! value that keeps its parts, `template` and `values`, and is a `Str`, the text those parts
//! write. Nothing is converted: a template is a member of `Str`, so it compares, matches,
//! hashes and is shown by its finished text, and narrowing it by a set of texts gives the
//! template back, its text narrowed (or no value). The finished text is worked out by Rust's
//! `format!` (the library's provided `text` of `Template`), and the evaluator keeps all it
//! knows of it: `f"{points} points"` is the texts ending in " points".
//!
//! The evaluator knows a template as it knows a list (`List`, `forc.rs`): by what
//! made it, here `Template`'s provided `text`, which every value made with `Template` holds.
//! Where a native step works on a text (`split`, `join`, `replace`, `contains`, a regex, a
//! map's key, a comparison, a text's own fields, a hole), it reads a template's
//! finished text: the template is that text.
//!
//! A struct set is not a set of texts, so a struct set met with a template (`Html: f"…"`)
//! narrows by what the template holds, its members `template` and `values`: what is made is a
//! struct of that set (an `Html`, which is markup, not a text), not a template.

use super::eval::{Ev, R};
use super::library::ProvidedOp;
use super::val::*;
use crate::value::{Desc, Value};
use proc_macro2::Span;
use std::rc::Rc;

/// Where `Template`'s provided `text` is among the pieces of `sv`, when `sv` was made with
/// `Template`.
fn text_piece(sv: &StructV) -> Option<usize> {
    sv.pieces
        .iter()
        .position(|p| matches!(p, Piece::Provided { name, op: ProvidedOp::Format } if name == "text"))
}

/// Whether `sv` was made with the library's `Template`: a template, a member of `Str`.
pub(crate) fn is_template(sv: &StructV) -> bool {
    text_piece(sv).is_some()
}

/// Whether a value is a template.
pub(crate) fn text_template(v: &V) -> bool {
    matches!(v, V::Struct(sv) if is_template(sv))
}

/// What a template holds of its own, without `Template`'s pieces: the givens it was written
/// with (`{ template: "…", values: [ … ] }`) and anything that narrowed it after.
pub(crate) fn template_parts(sv: &StructV) -> Option<Vec<Piece>> {
    let at = text_piece(sv)?;
    Some(sv.pieces[at + 1..].to_vec())
}

/// Whether every member of the set `s` is a text (as far as its form says).
pub(crate) fn texts_only(s: &V) -> bool {
    match s {
        V::Val(Value::Str(_)) | V::Regex(_) => true,
        V::Ty(d) => matches!(**d, Desc::Str),
        V::Res(_, x) | V::Guarded(_, x) | V::Held(x) => texts_only(x),
        V::Listed(l) => texts_only(&l.members),
        V::Choice(_, a, b) => texts_only(a) && texts_only(b),
        V::Union(xs) | V::Inter(xs) => !xs.is_empty() && xs.iter().all(texts_only),
        _ => false,
    }
}

/// Whether the set `s` may hold a struct (as far as its form says).
pub(crate) fn may_hold_structs(s: &V) -> bool {
    match s {
        V::Val(_) | V::Regex(_) | V::Ty(_) | V::Num(_) | V::Never | V::List(_) | V::ListSet(_)
        | V::Seq(_) | V::Gen(..) | V::Sect(_) | V::Cmp(..) => false,
        V::Res(_, x) | V::Guarded(_, x) | V::Held(x) => may_hold_structs(x),
        V::Listed(l) => may_hold_structs(&l.members),
        V::Choice(_, a, b) => may_hold_structs(a) || may_hold_structs(b),
        V::Union(xs) => xs.iter().any(may_hold_structs),
        V::Inter(xs) => xs.iter().all(may_hold_structs),
        _ => true,
    }
}

impl Ev {
    /// The finished text of a template: the text it is. `None` for any other value.
    pub(crate) fn template_text(&mut self, v: &V, span: Span) -> R<Option<V>> {
        match v {
            V::Struct(sv) if is_template(sv) => {
                // (read as any field of a value is, the value needed first: a template met
                // before with the same parts is its twin, its text worked out once)
                // (its text as it is: a set of texts stays the set, not made one member given
                // later)
                Ok(Some(self.read_struct_field(sv.clone(), "text", span)?))
            }
            _ => Ok(None),
        }
    }

    /// The same, where nothing can fail (what is shown or written of it): `None` for any
    /// other value, or when its text cannot be worked out.
    pub(crate) fn template_text_quiet(&mut self, v: &V) -> Option<V> {
        if !text_template(v) {
            return None;
        }
        self.template_text(v, Span::call_site()).ok().flatten()
    }

    /// The text a native step on texts reads of `v`: a template's finished text, else `v`.
    pub(crate) fn as_text(&mut self, v: V, span: Span) -> R<V> {
        Ok(match self.template_text(&v, span)? {
            // (needed, as what a native step reads is; a set of texts with no term stays the
            // set, `residual.rs`)
            Some(t) if super::residual::set_without_term(&t) => t,
            Some(t) => self.need(t, span)?,
            None => v,
        })
    }

    /// A template narrowed to the texts `texts`: the template itself when its finished text is
    /// in them, no value when none of it is, else the template whose text is known to be in
    /// both (a `text` given beside `Template`'s provided one, which the provided answer meets).
    pub(crate) fn narrow_template(&mut self, sv: &Rc<StructV>, texts: V, span: Span) -> R<V> {
        let tpl = V::Struct(sv.clone());
        let text = self.template_text(&tpl, span)?.unwrap_or(V::Never);
        if text.is_never() {
            return Ok(V::Never);
        }
        if self.fits(&text, &texts, span)? == Fit::Yes {
            return Ok(tpl);
        }
        let m = self.meet(text, texts, span)?;
        if m.is_never() {
            return Ok(V::Never);
        }
        let Some(at) = text_piece(sv) else { return Ok(tpl) };
        let mut pieces = sv.pieces.clone();
        pieces.insert(at, Piece::Given { name: "text".into(), val: m });
        Ok(V::Struct(StructV::new(pieces, None, &self.made)))
    }

    /// A struct set met with a template: the set narrowed by what the template holds of its
    /// own (`template`, `values`), a struct of that set and no template.
    pub(crate) fn struct_of_template_parts(&mut self, sv: &StructV) -> Option<V> {
        let parts = template_parts(sv)?;
        Some(V::Struct(StructV::new(parts, None, &self.made)))
    }

    /// A value as Rust holds it, where a template is the text it is (`lower.rs`): each
    /// template in it, through run-time choices and lists, its finished text.
    pub(crate) fn texts_for_rust(&mut self, v: V) -> V {
        match v {
            V::Struct(_) if text_template(&v) => self.template_text_quiet(&v).unwrap_or(v),
            V::Choice(c, a, b) if holds_template(&a) || holds_template(&b) => {
                let a = self.texts_for_rust((*a).clone());
                let b = self.texts_for_rust((*b).clone());
                V::Choice(c, Rc::new(a), Rc::new(b))
            }
            V::Guarded(c, x) if holds_template(&x) => {
                let x = self.texts_for_rust((*x).clone());
                V::Guarded(c, Rc::new(x))
            }
            V::List(l) if l.items.iter().any(holds_template) => {
                let items = l.items.iter().map(|x| self.texts_for_rust(x.clone())).collect();
                V::List(Rc::new(ListV { items, tail: l.tail.clone(), known: Default::default() }))
            }
            other => other,
        }
    }

    /// `v`, the result of an arm of a `match` decided as the program runs (`matching.rs`,
    /// `arm_result`), with each template it holds, through run-time choices, made the text it
    /// is, its holes worked out now (kept where no read of them was decided by the arm). A template's holes are otherwise worked out when its text
    /// is read, after the arm: without what the arm knows (that a step is there, so `state` is
    /// no `None`), and outside the field being worked out, so that a hole reading that field
    /// one step back (`f"{state.shown}{c.text}"`) would work it out again one copy deeper
    /// without end. Worked out here, the hole reads the field while it is being worked out, as
    /// `state.count + 1` does, and the field is built from itself. (A template narrowed by a
    /// set of texts, or whose text cannot be worked out here, is kept as it is.)
    pub(crate) fn settle_templates(&mut self, v: V) -> V {
        match v {
            V::Struct(sv) if is_template(&sv) && !narrowed_text(&sv) => match self.holes_now(&sv) {
                Ok(Some(t)) => t,
                _ => V::Struct(sv),
            },
            V::Choice(c, a, b) if holds_template(&a) || holds_template(&b) => {
                let a = self.settle_templates((*a).clone());
                let b = self.settle_templates((*b).clone());
                V::Choice(c, Rc::new(a), Rc::new(b))
            }
            V::Guarded(c, x) if holds_template(&x) => {
                let x = self.settle_templates((*x).clone());
                V::Guarded(c, Rc::new(x))
            }
            other => other,
        }
    }

    /// The text of the template `sv` with its holes worked out now, where it is made: its
    /// `values` worked out from what its braces say, not read as a field of the template (a
    /// field read is kept, and a template met again inside its own holes, one step back,
    /// would be taken for a struct that combines with itself).
    fn holes_now(&mut self, sv: &Rc<StructV>) -> R<Option<V>> {
        let span = Span::call_site();
        let t = self.field(sv, "template", span)?;
        let t = self.need(t, span)?;
        let Some(t) = super::library::known_text(&t) else { return Ok(None) };
        let w = self.field_statements(sv, "values", span, false)?;
        let w = if super::residual::sets_without_term(&w) { w } else { self.need(w, span)? };
        self.format_list(&t, w, span).map(Some)
    }

    /// A field of a struct as Rust holds it (`texts_for_rust`).
    pub(crate) fn field_for_rust(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<V> {
        let v = self.field(sv, f, span)?;
        let was_template = text_template(&v);
        let v = self.texts_for_rust(v);
        // (the text's step is named for the field, as a value not known is where it is first
        // read: `eval.rs`, `get_field`)
        if let (true, V::Res(t, _)) = (was_template, &v) {
            self.cx.name_term(*t, f, false);
        }
        Ok(v)
    }
}

/// Whether a template was narrowed by a set of texts (`narrow_template`): a `text` given beside
/// `Template`'s provided one.
fn narrowed_text(sv: &StructV) -> bool {
    sv.pieces.iter().any(|p| matches!(p, Piece::Given { name, .. } if name == "text"))
}

/// Whether a value holds a template, through run-time choices and lists.
pub(crate) fn holds_template(v: &V) -> bool {
    match v {
        V::Struct(_) => text_template(v),
        V::Choice(_, a, b) => holds_template(a) || holds_template(b),
        V::Guarded(_, x) => holds_template(x),
        V::List(l) => l.items.iter().any(holds_template),
        _ => false,
    }
}
