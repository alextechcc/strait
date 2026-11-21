//! A struct with an empty field is empty (book section 3, "A struct with an empty field is
//! empty"; OPEN_QUESTIONS #2).
//!
//! A struct is a set of values, and each value of it holds one value in every field. So
//! wherever a struct value is needed (a field read with `.`, the value a `match` or an
//! operator is given, a value given to Rust), every one of its fields, given or computed,
//! must be known not to be empty, and its conditions must hold:
//!
//! - a field that is `never`, or a condition that does not hold, makes the struct `never`;
//! - a field that may be empty for some inputs (a value not known yet), or a condition that
//!   may not hold, makes the struct "may be empty": wherever it is needed it does not build;
//! - while another field is being worked out, such a struct makes that field empty (or may
//!   be empty) instead, and the error comes where that is needed, as for any empty value.
//!
//! Fields are still worked out only when asked for; asking for the struct asks for all of
//! them (each once: a field's value is kept). A field that holds a struct is checked when
//! that struct is itself needed; a list is empty when a member or its rest is.
//!
//! How the check ends for structs that mention themselves (section 8): while a struct is
//! being checked, a struct of the same definition met inside it is taken as not empty, as a
//! set that mentions itself takes the question being asked as holding there. A struct being
//! checked that is met again (its own field reads it) is likewise taken as not empty.
//!
//! Everything here is reached from two places in `eval.rs`: `need` and `get_field`.

use super::eval::{guard, Ev, R};
use super::val::*;
use crate::facts::V3;
use crate::value::{TermId, Value};
use proc_macro2::Span;
use std::cell::RefCell;
use std::rc::Rc;

/// What is known about whether a struct has a value.
enum State {
    Full,
    Empty(String),
    /// Not empty exactly when this Bool term holds.
    Maybe(TermId),
}

/// The key a struct's state is kept under in its memo, beside its fields (no field can be
/// called this: it is not a name).
const KEY: &str = "\u{0}not-empty";

/// How deep structs inside structs are checked before the rest is taken as not empty.
const MAX_NEST: usize = 64;

thread_local! {
    /// Why the last struct found to be "may be empty" may be, for the error message.
    static MAYBE: RefCell<String> = const { RefCell::new(String::new()) };
    /// The definitions being checked (their literals), innermost last.
    static CHECKING: RefCell<Vec<Vec<usize>>> = const { RefCell::new(Vec::new()) };
}

impl Ev {
    /// A struct value where it is needed: known not to be empty (see the module comment).
    pub fn need_struct(&mut self, sv: Rc<StructV>, span: Span) -> R<V> {
        match self.struct_state(&sv, span)? {
            State::Full => Ok(V::Struct(sv)),
            State::Empty(why) => {
                self.empty_needed::<()>(span, format!("this struct has no value: {why}"))?;
                Ok(V::Never)
            }
            State::Maybe(c) => {
                if self.cx.prove(c) == V3::Yes {
                    return Ok(V::Struct(sv));
                }
                if self.lenient > 0 {
                    return Ok(guard(c, V::Struct(sv)));
                }
                let why = MAYBE.with(|m| m.borrow().clone());
                super::eval::err(
                    "E-NEVER",
                    span,
                    format!("this struct may have no value: {why} (narrow it with a `match`)"),
                )
            }
        }
    }

    /// `sv.name` (a field read with `.`): the struct is needed, so it must be known not to
    /// be empty first.
    pub fn read_struct_field(&mut self, sv: Rc<StructV>, name: &str, span: Span) -> R<V> {
        match self.need_struct(sv, span)? {
            V::Struct(sv) => self.field(&sv, name, span),
            V::Guarded(c, x) => match &*x {
                V::Struct(sv) => {
                    let v = self.field(sv, name, span)?;
                    Ok(guard(c, v))
                }
                _ => Ok(V::Never),
            },
            _ => Ok(V::Never),
        }
    }

    /// A list value where it is needed: a list with an empty member or an empty rest is empty
    /// (a list is a struct, section 4).
    pub fn need_list(&mut self, v: V, span: Span) -> R<V> {
        match self.value_state(&v, span)? {
            State::Full => Ok(v),
            State::Empty(why) => {
                self.empty_needed::<()>(span, format!("this list has no value: {why}"))?;
                Ok(V::Never)
            }
            State::Maybe(c) => {
                if self.lenient > 0 {
                    return Ok(guard(c, v));
                }
                super::eval::err(
                    "E-NEVER",
                    span,
                    "this list may have no value: one of its members may be empty (narrow it with a `match`)",
                )
            }
        }
    }

    fn struct_state(&mut self, sv: &Rc<StructV>, span: Span) -> R<State> {
        match sv.memo.borrow().get(KEY) {
            Some(Slot::Busy) => return Ok(State::Full),
            Some(Slot::Done(V::Any)) => return Ok(State::Full),
            Some(Slot::Done(V::Val(Value::Str(why)))) => return Ok(State::Empty(why.to_string())),
            Some(Slot::Done(V::Guarded(c, _))) => return Ok(State::Maybe(*c)),
            _ => {}
        }
        let keys = sv.lit_keys();
        let skip = CHECKING.with(|c| {
            let c = c.borrow();
            c.len() >= MAX_NEST || c.contains(&keys)
        });
        if skip {
            return Ok(State::Full);
        }
        sv.memo.borrow_mut().insert(KEY.to_string(), Slot::Busy);
        CHECKING.with(|c| c.borrow_mut().push(keys));
        let r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || {
            self.struct_state_inner(sv, span)
        });
        CHECKING.with(|c| c.borrow_mut().pop());
        let st = match r {
            Ok(st) => st,
            Err(e) => {
                sv.memo.borrow_mut().remove(KEY);
                return Err(e);
            }
        };
        let kept = match &st {
            State::Full => V::Any,
            State::Empty(why) => V::Val(Value::Str(Rc::from(why.as_str()))),
            State::Maybe(c) => V::Guarded(*c, Rc::new(V::Any)),
        };
        sv.memo.borrow_mut().insert(KEY.to_string(), Slot::Done(kept));
        Ok(st)
    }

    fn struct_state_inner(&mut self, sv: &Rc<StructV>, span: Span) -> R<State> {
        let mut cond: Option<TermId> = None;
        for f in sv.fields() {
            let v = self.field(sv, &f, span)?;
            match self.value_state(&v, span)? {
                State::Full => {}
                State::Empty(why) => {
                    return Ok(State::Empty(if why.starts_with("its field") {
                        format!("its field `{f}` is empty ({why})")
                    } else {
                        format!("its field `{f}` is empty")
                    }))
                }
                State::Maybe(c) => {
                    cond = Some(self.and_cond(cond, c));
                    MAYBE.with(|m| *m.borrow_mut() = format!("its field `{f}` may be empty"));
                }
            }
        }
        for (a, b, sp) in self.struct_conditions(sv)? {
            match self.fits(&a, &b, sp)? {
                Fit::No => return Ok(State::Empty("one of its conditions does not hold".into())),
                Fit::Test(t) => {
                    cond = Some(self.and_cond(cond, t));
                    MAYBE.with(|m| *m.borrow_mut() = "one of its conditions may not hold".into());
                }
                Fit::Yes | Fit::Partly => {}
            }
        }
        Ok(match cond {
            None => State::Full,
            Some(c) => match self.cx.term_const_bool(c) {
                Some(true) => State::Full,
                Some(false) => State::Empty("one of its fields is empty".into()),
                None => State::Maybe(c),
            },
        })
    }

    /// Whether the given fields of a struct inside a struct are known to have values.
    fn given_state(&mut self, sv: &Rc<StructV>, span: Span) -> R<State> {
        let keys = sv.lit_keys();
        let skip = CHECKING.with(|c| {
            let c = c.borrow();
            c.len() >= MAX_NEST || c.contains(&keys)
        });
        if skip {
            return Ok(State::Full);
        }
        CHECKING.with(|c| c.borrow_mut().push(keys));
        let r = (|| -> R<State> {
            let mut cond: Option<TermId> = None;
            for f in sv.fields() {
                if !self.field_is_given(sv, &f) {
                    continue;
                }
                let v = self.field(sv, &f, span)?;
                match self.value_state(&v, span)? {
                    State::Full => {}
                    State::Empty(_) => return Ok(State::Empty(format!("its field `{f}` is empty"))),
                    State::Maybe(c) => cond = Some(self.and_cond(cond, c)),
                }
            }
            Ok(match cond {
                None => State::Full,
                Some(c) => State::Maybe(c),
            })
        })();
        CHECKING.with(|c| c.borrow_mut().pop());
        r
    }

    fn and_cond(&mut self, acc: Option<TermId>, c: TermId) -> TermId {
        match acc {
            None => c,
            Some(a) => self.cx.and_term(a, c),
        }
    }

    /// Whether a value (a field's, or a list's member) is known to have a value.
    fn value_state(&mut self, v: &V, span: Span) -> R<State> {
        Ok(match v {
            V::Never => State::Empty("it is `never`".into()),
            V::Guarded(c, x) => match self.value_state(x, span)? {
                State::Full => State::Maybe(*c),
                State::Empty(why) => State::Empty(why),
                State::Maybe(d) => State::Maybe(self.cx.and_term(*c, d)),
            },
            // A field that holds a struct is empty when one of that struct's given fields is
            // (or a given field of a struct inside it). Its computed fields are checked when
            // that struct is itself needed (read, matched, given to Rust). Working them out
            // here as well would work out the computed fields of every struct inside, such as
            // the operator fields of a quantity (section 11) for values not known: the units
            // tests become some 700 times slower, and a field that is not built yet in such a
            // struct stops the program (see the report on OPEN_QUESTIONS #2).
            V::Struct(inner) => self.given_state(inner, span)?,
            V::List(l) => {
                let mut cond: Option<TermId> = None;
                let parts: Vec<V> = l.items.iter().cloned().chain(l.tail.iter().cloned()).collect();
                for x in parts {
                    // a set of lists after `..` (`[Int32, ..Ints]`) is not a value to ask
                    if !x.is_value() {
                        continue;
                    }
                    match self.value_state(&x, span)? {
                        State::Full => {}
                        State::Empty(_) => return Ok(State::Empty("a member, or its rest, is empty".into())),
                        State::Maybe(c) => cond = Some(self.and_cond(cond, c)),
                    }
                }
                match cond {
                    None => State::Full,
                    Some(c) => State::Maybe(c),
                }
            }
            _ => State::Full,
        })
    }
}
