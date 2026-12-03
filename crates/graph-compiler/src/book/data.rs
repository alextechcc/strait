//! A program's values as data, for a host that walks them while the program runs (the
//! state runtime of `graph-html`): evaluate an expression with some values bound to names,
//! look at what a value is, read one field, write a value back as the language writes it.
//!
//! A [`Handle`] is a value of one program. It stays a value of that program for as long as
//! the program lives (the evaluator only adds to what it has made), so a host may keep one
//! between requests; each call below is one request of the program, with the whole budget.
//! A handle given to another program means nothing there.

use super::val::{Frame, Locals, Sym, V};
use super::BookProgram;
use crate::value::Value;
use crate::Error;
use proc_macro2::Span;

/// A value of a program (opaque: read it with [`BookProgram::look`]).
#[derive(Clone)]
pub struct Handle(pub(crate) V);

/// What a value is, one level deep.
#[derive(Clone)]
pub enum Look {
    /// A known text.
    Text(String),
    /// A known number, as `f"{x}"` writes it.
    Number(String),
    Bool(bool),
    /// A tag (`Inc`), by its name.
    Tag(String),
    /// A known list: its members.
    List(Vec<Handle>),
    /// A struct: the names of its fields (each read with [`BookProgram::field_of`]).
    Struct(Vec<String>),
    /// A value not known: it waits for something not given yet.
    NotKnown,
    /// A set of many values, or a value of another kind: the set, as text.
    Other(String),
}

/// How many rounds of a host's work a value kept for its twins stays kept without being met
/// (`BookProgram::let_go_since`).
const ROUNDS_KEPT: u64 = 3;

impl BookProgram {
    /// The value of `expr`, read where the program's own names are, with `bound` names
    /// standing for the values given (they hide names of the program of the same spelling).
    pub fn eval_expr(&self, expr: &str, bound: &[(&str, &Handle)]) -> Result<Handle, Error> {
        let e = self.parsed(expr)?;
        let e = &*e;
        self.request(|ev| {
            let saved = ev.save();
            let r = (|| {
                let mut env = ev.file.clone();
                if !bound.is_empty() {
                    let m: Locals =
                        bound.iter().map(|(n, h)| (Sym::new(n), h.0.clone())).collect();
                    env = super::val::push(&env, Frame::Local(m));
                }
                let v = ev.eval(&e, &env)?;
                ev.need(v, e.span)
            })();
            ev.restore(saved);
            if let Ok(V::Never) = &r {
                return Err(Error::new("E-NEVER", e.span, format!("`{expr}` has no value")));
            }
            r.map(Handle)
        })
    }

    /// What the value is, one level deep.
    pub fn look(&self, h: &Handle) -> Result<Look, Error> {
        let sp = Span::call_site();
        let display = self.parsed("f\"{x}\"")?;
        self.request(|ev| {
            let saved = ev.save();
            let r = (|| {
                let v = ev.need(h.0.clone(), sp)?;
                // a template that is a text is the text it is (`templates.rs`)
                let v = ev.as_text(v, sp)?;
                Ok(match &v {
                    V::Val(x) => match x {
                        Value::Str(s) => Look::Text(s.to_string()),
                        Value::Num(_) | Value::F64(_) | Value::F32(_) => {
                            let mut m = Locals::default();
                            m.insert(graph_syntax::book::Sym::new(&"x"), v.clone());
                            let env = super::val::push(&ev.file, Frame::Local(m));
                            let shown = ev.eval(&display, &env)?;
                            match ev.as_text(shown, sp)? {
                                V::Val(Value::Str(s)) => Look::Number(s.to_string()),
                                _ => Look::Number(super::show::fmt_value(x)),
                            }
                        }
                        Value::Tag(_, None) if v.bool_val().is_some() => {
                            Look::Bool(v.bool_val().unwrap())
                        }
                        Value::Tag(t, None) => Look::Tag(t.name.clone()),
                        _ => Look::Other(super::show::fmt_value(x)),
                    },
                    V::Struct(sv) => Look::Struct(super::show::sorted_fields(sv.fields())),
                    V::List(_) | V::Gen(..) => {
                        let len = ev.get_field(v.clone(), "len", sp)?;
                        let V::Val(Value::Num(n)) = &len else {
                            return Ok(Look::NotKnown);
                        };
                        let n: usize = n.to_integer().try_into().unwrap_or(0);
                        let mut items = Vec::with_capacity(n);
                        for i in 0..n {
                            let at = V::Val(Value::Num(std::rc::Rc::new(crate::value::Rat::from_integer(i.into()))));
                            items.push(Handle(ev.index(v.clone(), at, sp)?));
                        }
                        Look::List(items)
                    }
                    V::Res(..) | V::Choice(..) | V::Guarded(..) => Look::NotKnown,
                    other => Look::Other(ev.set_text(other, 0)),
                })
            })();
            ev.restore(saved);
            r
        })
    }

    /// The thing whose id is named `name` (`room → warmer`, `todos → rows → 4 → done_box`),
    /// as the event runtime last found it among the program's values: what an event or a
    /// page's part holds as its address (`events.rs`, `data_of`) stands for. `None` when the
    /// runtime has met no such thing.
    pub fn thing_named(&self, name: &str) -> Option<Handle> {
        let ev = self.ev.borrow();
        ev.ins.as_ref()?.things.get(name).cloned().map(Handle)
    }

    /// The field `name` of a struct, or `None` when it has no such field.
    pub fn field_of(&self, h: &Handle, name: &str) -> Result<Option<Handle>, Error> {
        let sp = Span::call_site();
        self.request(|ev| {
            let saved = ev.save();
            let r = (|| {
                let v = ev.need(h.0.clone(), sp)?;
                let V::Struct(sv) = &v else { return Ok(None) };
                if !sv.has(name) {
                    return Ok(None);
                }
                Ok(Some(Handle(ev.get_field(v.clone(), name, sp)?)))
            })();
            ev.restore(saved);
            r
        })
    }

    /// The value written as the language writes it: a text a program can read back.
    pub fn literal(&self, h: &Handle) -> Result<String, Error> {
        self.request(|ev| ev.show_value(&h.0, Span::call_site()))
    }

    /// The expression `expr`, parsed once and kept (see `BookProgram::asked`).
    fn parsed(&self, expr: &str) -> Result<std::rc::Rc<graph_syntax::book::Expr>, Error> {
        if let Some(e) = self.asked.borrow().get(expr) {
            return Ok(e.clone());
        }
        let e = std::rc::Rc::new(graph_syntax::book::parse_expr_str(expr)?);
        self.asked.borrow_mut().insert(expr.to_string(), e.clone());
        Ok(e)
    }

    /// A mark before the requests of one piece of a host's work (a click on a page), whose
    /// work is let go of after it (`let_go_since`).
    pub fn mark(&self) -> u64 {
        self.ev.borrow().made.mark()
    }

    /// Lets go of what was worked out since `mark`: the memos of the struct values made
    /// since then are emptied, but for those kept for the next value with the same
    /// definition and values (`twins.rs`), so that values held only through themselves (a
    /// field's scope holds its struct) are freed. A value the host still holds works its
    /// fields out again when they are read.
    pub fn let_go_since(&self, mark: u64) {
        use super::twins::Held;
        let mut ev = self.ev.borrow_mut();
        ev.round += 1;
        let round = ev.round;
        // a value kept for its twins that was not met in the last few rounds is let go of
        // too (each round of a page that runs for long meets new values: kept for ever, they
        // would only grow)
        let mut gone: Vec<std::rc::Rc<super::val::StructV>> = Vec::new();
        ev.twins.retain(|_, h| match h {
            Held::Kept(s, _, used) if used.get() + ROUNDS_KEPT < round => {
                gone.push(s.clone());
                false
            }
            _ => true,
        });
        let kept: std::collections::HashSet<usize> = ev
            .twins
            .values()
            .filter_map(|h| match h {
                Held::Kept(s, ..) => Some(std::rc::Rc::as_ptr(s) as usize),
                Held::Weakly(_) => None,
            })
            .collect();
        gone.retain(|s| !kept.contains(&(std::rc::Rc::as_ptr(s) as usize)));
        super::val::forget(gone);
        ev.made.forget_since(mark, |sv| kept.contains(&(std::rc::Rc::as_ptr(sv) as usize)));
    }

    /// How many struct values the evaluator holds alive now (a host that runs for long
    /// checks that what one request worked out is let go of).
    pub fn values_alive(&self) -> usize {
        self.ev.borrow().made.alive()
    }

    /// How many expressions a host has asked for (each is kept: see `terms_made`).
    pub fn exprs_kept(&self) -> usize {
        self.asked.borrow().len()
    }

    /// How many terms the evaluator has made: it only grows, so a host that runs a program
    /// for long compiles it again when this is large.
    pub fn terms_made(&self) -> usize {
        self.ev.borrow().cx.terms.len()
    }
}
