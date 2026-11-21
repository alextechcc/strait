//! The library's default view of a value (book section 10, `repr` and `display`): what
//! `{:?}` writes for a value that gives no `repr` of its own, and what the REPL answers.
//!
//! - A number, text, Bool or tag is written as the language writes it.
//! - A list is its members in brackets.
//! - A struct is its data fields in braces: every field except those that back the
//!   language's notation (`add sub mul div rem eq cmp repr display`).
//! - A field that holds a set, or a value not known, is written as its set.
//!
//! The bounded view is written breadth first: the top level whole, then one depth more at a
//! time while the whole text stays within [`BUDGET`] characters. A depth that would go over
//! stays collapsed as a whole (`{…}`, `[… 3 members]`). A long list writes its first
//! [`MEMBERS`] members and `… N more`, and a text is cut at [`TEXT`] characters. The full view
//! (`{:#?}`, the REPL's `:full`) writes everything.

use super::eval::{err, Ev, R};
use super::show::{fmt_value, sorted_fields};
use super::val::*;
use crate::facts::V3;
use crate::value::Value;
use proc_macro2::Span;

/// How many characters the bounded view tries to stay within.
pub const BUDGET: usize = 160;
/// How many members of a list the bounded view writes before `… N more`.
pub const MEMBERS: usize = 10;
/// How many characters of a text the bounded view writes before `…`.
pub const TEXT: usize = 60;

/// The fields that back the language's notation (operators, `{:?}`, `{}`): not data.
pub const NOTATION: [&str; 9] = [
    "add", "sub", "mul", "div", "rem", "eq", "cmp", "repr", "display",
];

/// How a view is written.
#[derive(Clone, Copy)]
pub struct Bounds {
    /// Whether the bounds apply (`false`: `{:#?}`, everything).
    pub bounded: bool,
    /// Whether a value not known is an error (`E-NOT-KNOWN`) rather than written as its set:
    /// the REPL asks so, to answer such a value its own way.
    pub known: bool,
}

enum Node {
    Leaf(String),
    Fields(Vec<(String, Node)>),
    Members(Vec<Node>, usize),
    /// A struct or list not written at this depth, with how many fields or members it has.
    Collapsed {
        list: bool,
        n: usize,
    },
}

impl Node {
    fn write(&self, out: &mut String) {
        match self {
            Node::Leaf(s) => out.push_str(s),
            Node::Fields(fs) if fs.is_empty() => out.push_str("{}"),
            Node::Fields(fs) => {
                out.push_str("{ ");
                for (i, (f, x)) in fs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(f);
                    out.push_str(": ");
                    x.write(out);
                }
                out.push_str(" }");
            }
            Node::Members(xs, more) => {
                out.push('[');
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    x.write(out);
                }
                if *more > 0 {
                    if !xs.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(&format!("… {more} more"));
                }
                out.push(']');
            }
            Node::Collapsed { list: true, n: 0 } => out.push_str("[]"),
            Node::Collapsed { list: true, n: 1 } => out.push_str("[… 1 member]"),
            Node::Collapsed { list: true, n } => out.push_str(&format!("[… {n} members]")),
            Node::Collapsed { list: false, n: 0 } => out.push_str("{}"),
            Node::Collapsed { list: false, .. } => out.push_str("{…}"),
        }
    }

    fn text(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
}

impl Ev {
    /// The view of a value: bounded (`{:?}`, the REPL) or full (`{:#?}`, `:full`).
    pub fn view_text(&mut self, v: &V, b: Bounds, span: Span) -> R<String> {
        if !b.bounded {
            let mut collapsed = false;
            return Ok(self
                .view_node(v, usize::MAX, b, &mut collapsed, span)?
                .text());
        }
        // breadth first: one depth more at a time, while the text stays within the budget
        let mut best: Option<String> = None;
        let mut depth = 1;
        loop {
            let mut collapsed = false;
            let t = self.view_node(v, depth, b, &mut collapsed, span)?.text();
            match &best {
                Some(_) if t.chars().count() > BUDGET => break,
                _ => best = Some(t),
            }
            if !collapsed || depth > 64 {
                break;
            }
            depth += 1;
        }
        Ok(best.unwrap_or_default())
    }

    /// The value written down to `depth` levels (the value itself is level 1).
    fn view_node(
        &mut self,
        v: &V,
        depth: usize,
        b: Bounds,
        collapsed: &mut bool,
        span: Span,
    ) -> R<Node> {
        self.deep(span, |ev| ev.view_node_inner(v, depth, b, collapsed, span))
    }

    fn view_node_inner(
        &mut self,
        v: &V,
        depth: usize,
        b: Bounds,
        collapsed: &mut bool,
        span: Span,
    ) -> R<Node> {
        match v {
            V::Val(Value::Str(s)) if b.bounded && s.chars().count() > TEXT => {
                let cut: String = s.chars().take(TEXT).collect();
                let mut w = fmt_value(&Value::Str(cut.into()));
                w.insert(w.len() - 1, '…');
                Ok(Node::Leaf(w))
            }
            V::Val(x) => Ok(Node::Leaf(fmt_value(x))),
            V::Never => err("E-NEVER", span, "this has no value: its set is empty"),
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(x) => self.view_node(&x, depth, b, collapsed, span),
                None => err("E-NEVER", span, "this value needs itself"),
            },
            V::Guarded(c, x) if self.cx.prove(*c) == V3::Yes => {
                let x = (**x).clone();
                self.view_node(&x, depth, b, collapsed, span)
            }
            V::List(_) | V::Gen(..) => {
                if matches!(v, V::Gen(..)) && self.list_ends(v)? == Some(false) {
                    return super::lists::endless(span);
                }
                match self.list_items(v, span)? {
                    Some(items) => self.view_members(&items, depth, b, collapsed, span),
                    None => self.view_set(v, b, span),
                }
            }
            V::Struct(sv) => {
                // the conditions first: a struct whose condition fails has no value at all
                for (a, s, sp) in self.struct_conditions(sv)? {
                    match self.fits(&a, &s, sp)? {
                        Fit::Yes => {}
                        Fit::No => {
                            return err(
                                "E-NEVER",
                                sp,
                                "this struct has no value: one of its conditions does not hold",
                            )
                        }
                        _ if b.known => {
                            return err(
                                "E-NOT-KNOWN",
                                sp,
                                "whether this struct's condition holds is not known when compiling",
                            )
                        }
                        _ => {}
                    }
                }
                // a struct that names the list shapes at each level is a list
                if let Some(l) = self.written_list(v, span)? {
                    return self.view_node(&l, depth, b, collapsed, span);
                }
                let sv = sv.clone();
                let fields: Vec<String> = sorted_fields(sv.fields())
                    .into_iter()
                    .filter(|f| !NOTATION.contains(&f.as_str()))
                    .collect();
                if depth == 0 {
                    *collapsed |= !fields.is_empty();
                    return Ok(Node::Collapsed {
                        list: false,
                        n: fields.len(),
                    });
                }
                let mut out = Vec::new();
                for f in fields {
                    let x = self.field(&sv, &f, span)?;
                    let n =
                        self.view_node(&x, depth - 1, b, collapsed, span)
                            .map_err(|mut e| {
                                if e.code != "E-DEPTH" && !e.message.starts_with("field `") {
                                    e.message = format!("field `{f}`: {}", e.message);
                                }
                                e
                            })?;
                    out.push((f, n));
                }
                Ok(Node::Fields(out))
            }
            _ => self.view_set(v, b, span),
        }
    }

    fn view_members(
        &mut self,
        items: &[V],
        depth: usize,
        b: Bounds,
        collapsed: &mut bool,
        span: Span,
    ) -> R<Node> {
        if depth == 0 {
            *collapsed |= !items.is_empty();
            return Ok(Node::Collapsed {
                list: true,
                n: items.len(),
            });
        }
        let shown = if b.bounded {
            items.len().min(MEMBERS)
        } else {
            items.len()
        };
        let mut out = Vec::new();
        for x in &items[..shown] {
            out.push(self.view_node(x, depth - 1, b, collapsed, span)?);
        }
        Ok(Node::Members(out, items.len() - shown))
    }

    /// A value not known, or a set: written as its set (or refused when asked to be known).
    fn view_set(&mut self, v: &V, b: Bounds, span: Span) -> R<Node> {
        if b.known {
            return match v {
                V::Res(..) | V::Choice(..) | V::Guarded(..) => err(
                    "E-NOT-KNOWN",
                    span,
                    "this is not known when compiling: it waits for a value that arrives while the program runs",
                ),
                _ => err("E-NOT-KNOWN", span, "this is a set of many values, not one value"),
            };
        }
        Ok(Node::Leaf(self.set_text(v, 0)))
    }
}

/// A struct's own `repr`, when it gives one: the reason `{:?}` does not use the view.
pub fn gives_repr(v: &V) -> bool {
    matches!(v, V::Struct(sv) if sv.has("repr"))
}
