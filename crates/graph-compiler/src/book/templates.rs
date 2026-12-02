//! A text with holes, `f"…"`, is the library's `Template` (OPEN_QUESTIONS 137 and 138): a
//! struct that keeps its parts, `template` and `values`, and works out its finished text,
//! `value` (Rust's `format!`, the library's provided part). A template is a text: where a
//! text is wanted it is its `value`, so an `f"…"` read only as a text is that text, and all the
//! evaluator knows of it is kept (`f"{points} points"` is the texts ending in " points").
//!
//! "Where a text is wanted" is everywhere a text is told apart from other values:
//!
//! - a set it is asked to be in, or met with, that holds texts (`Str`, `"on"`, `r"[a-z]+"`, a
//!   `match` arm's pattern, a field's set, the members of `[Str; _]`): it is there as its text
//!   (`fits` and `meet`, `sets.rs`); a set of structs (`{ template: Str }`, `Html`) has it as
//!   the struct it is;
//! - `==` and the other comparisons (`opfields.rs`);
//! - a field it does not have of its own: a text's (`len`, `upper`, `chars`, …, `eval.rs`);
//! - a hole of another template, which writes it (`residual.rs`, `library.rs`);
//! - what is shown of it, and what Rust is given of it (`view.rs`, `lower.rs`).
//!
//! The evaluator knows a template as it knows a list (`Empty` and `Cons`, `forc.rs`): by
//! what made it, here the library's provided `value` of `Template`, which every value made
//! with `Template` holds. A template that gives a `display` of its own (`Html: f"…"`, whose
//! display is its `html`) is written as that display and is not a text: HTML is not a text.

use super::eval::{Ev, R};
use super::library::ProvidedOp;
use super::val::*;
use crate::value::{Desc, Value};
use proc_macro2::Span;

/// Whether `sv` was made with the library's `Template` (it holds `Template`'s provided
/// `value`).
pub(crate) fn is_template(sv: &StructV) -> bool {
    sv.pieces
        .iter()
        .any(|p| matches!(p, Piece::Provided { op: ProvidedOp::Format, .. }))
}

/// Whether `sv` is a template that is a text: one with no `display` of its own.
pub(crate) fn is_text_template(sv: &StructV) -> bool {
    is_template(sv) && !sv.has("display")
}

/// Whether a value is a template that is a text.
pub(crate) fn text_template(v: &V) -> bool {
    matches!(v, V::Struct(sv) if is_text_template(sv))
}

/// Whether every member of the set `s` is a text (as far as its form says): a template is met
/// with it as the text it is.
pub(crate) fn texts_only(s: &V) -> bool {
    match s {
        V::Val(Value::Str(_)) | V::Regex(_) => true,
        V::Ty(d) => matches!(**d, Desc::Str),
        V::Res(_, x) | V::Guarded(_, x) | V::Held(x) => texts_only(x),
        V::Choice(_, a, b) => texts_only(a) && texts_only(b),
        V::Union(xs) | V::Inter(xs) => !xs.is_empty() && xs.iter().all(texts_only),
        _ => false,
    }
}

/// Whether the set `s` may hold a struct (as far as its form says): a template is asked to be
/// in it as the struct it is, too.
pub(crate) fn may_hold_structs(s: &V) -> bool {
    match s {
        V::Val(_) | V::Regex(_) | V::Ty(_) | V::Num(_) | V::Never | V::List(_) | V::ListSet(_)
        | V::Seq(_) | V::Gen(..) | V::Sect(_) | V::Cmp(..) => false,
        V::Res(_, x) | V::Guarded(_, x) => may_hold_structs(x),
        V::Choice(_, a, b) => may_hold_structs(a) || may_hold_structs(b),
        V::Union(xs) => xs.iter().any(may_hold_structs),
        V::Inter(xs) => xs.iter().all(may_hold_structs),
        _ => true,
    }
}

impl Ev {
    /// The text a template that is a text is: its `value`. `None` for any other value.
    pub(crate) fn template_text(&mut self, v: &V, span: Span) -> R<Option<V>> {
        match v {
            V::Struct(sv) if is_text_template(sv) => {
                let sv = sv.clone();
                let t = self.field(&sv, "value", span)?;
                Ok(Some(self.need(t, span)?))
            }
            _ => Ok(None),
        }
    }

    /// The text a template that is a text is, where nothing can fail (what is shown or written
    /// of it): `None` for any other value, or when its text cannot be worked out.
    pub(crate) fn template_text_quiet(&mut self, v: &V) -> Option<V> {
        if !text_template(v) {
            return None;
        }
        self.template_text(v, Span::call_site()).ok().flatten()
    }

    /// `v`, or the text it is when it is a template that is a text.
    pub(crate) fn as_text(&mut self, v: V, span: Span) -> R<V> {
        Ok(match self.template_text(&v, span)? {
            Some(t) => t,
            None => v,
        })
    }
}
