//! The inputs of a program running on events (`events.rs`, `DESIGN_EVENTS.md` section 6).
//!
//! "A field nothing narrows is given later" (book, "What arrives while the program runs"): a
//! list of events nothing narrows, on a thing the program makes, is that thing's **input**,
//! and one made at a statement is a **topic**. While a program runs on events, the runtime
//! gives each its value: every event sent to it so far, newest first. Nothing else is given:
//! every field of the library and of the program is worked out as written.
//!
//! - A field is an input when what its statements say together is a list of events not known
//!   (`[OnClick; _]`, `[Event; _]`), of a struct whose `id` is a thing's: made under a
//!   statement that is a thing, not a definition other statements narrow (`counter` of
//!   `counter: Counter: { id }`, a row `todos → rows → 3`, not the kind `OnClick`).
//! - A statement is a topic when its value is such a list (`notices: [Notice; _]`).
//!
//! Each input's value is a list of its own (kept by address, so `to: notices` names the topic,
//! not a list that happens to hold the same events), and reading one is reading what the
//! runtime gives (`vol.rs`: what reads it is worked out again when it grows).
//!
//! **A thing one step ago.** A `Recurrence` the runtime runs (one reached from the program's
//! statements) is, one step ago, as it was then (`DESIGN_EVENTS.md`, "What a step sees"):
//! `seen.history[1].now` of an `EventOnChange` is its value at the end of the run before, not
//! the value now. The runtime keeps, for each such value, what its fields were at its last
//! steps (`Past`), and a copy of it given its steps as they were then (`{ ..s, steps: rest }`,
//! the library's `Recurrence`) is the value with those fields. For a value worked out from its
//! steps alone (a door, a filter) that is what the copy works out anyway.

use super::eval::{Ev, R};
use super::val::*;
use crate::value::Value;
use proc_macro2::Span;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// An input: a thing's field (by the thing's id), or a topic (by its statement's name).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum InputId {
    Thing(Value, String),
    Topic(String),
}

/// What a value the runtime runs was at one of its steps: how many steps it had, the place of
/// the newest of them, and the values of its fields then.
pub type Past = (usize, Option<usize>, Rc<Vec<(String, V)>>);

/// What the runtime gives a program running on events.
#[derive(Default)]
pub struct Inputs {
    /// The statements that are definitions (other statements narrow them): an id made under
    /// one is a kind's, and a struct holding it is no thing.
    pub kinds: HashSet<String>,
    /// The value of each input now.
    pub given: HashMap<InputId, V>,
    /// Each input met, in the order met, with the set of events it takes.
    pub found: Vec<(InputId, V)>,
    found_ix: HashMap<InputId, usize>,
    /// The input each given list is, by the list's address.
    pub by_ptr: HashMap<usize, InputId>,
    /// The statements found to be topics.
    pub topic_defs: Vec<usize>,
    /// The values the runtime runs, by address (each as its own twin), with what their
    /// fields were at their last steps, and the field that holds their steps.
    pub pasts: HashMap<usize, (Rc<Vec<Past>>, Rc<str>)>,
}

impl Inputs {
    pub fn new(kinds: HashSet<String>) -> Inputs {
        Inputs { kinds, ..Default::default() }
    }

    /// Gives the input `id` the value `v` (a list, newest first).
    pub fn give(&mut self, id: InputId, v: V) {
        if let V::List(l) = &v {
            self.by_ptr.insert(Rc::as_ptr(l) as usize, id.clone());
        }
        self.given.insert(id, v);
    }

    /// The set of events the input takes, once it has been met.
    pub fn takes(&self, id: &InputId) -> Option<&V> {
        self.found_ix.get(id).map(|&i| &self.found[i].1)
    }

    /// The input a list is, when it is one the runtime gave.
    pub fn input_of(&self, v: &V) -> Option<&InputId> {
        match v {
            V::List(l) => self.by_ptr.get(&(Rc::as_ptr(l) as usize)),
            _ => None,
        }
    }
}

/// A list of `items` as the runtime gives it: one list whose address is its own.
pub fn given_list(items: Vec<V>) -> V {
    V::List(Rc::new(ListV { items, tail: None }))
}

/// The struct a value is kept as (its twin, when it has one).
pub fn canonical(sv: &Rc<StructV>) -> Rc<StructV> {
    sv.twin.borrow().clone().unwrap_or_else(|| sv.clone())
}

impl Ev {
    /// The member set of `v` when it is a list of events not known (`[OnClick; _]`): every
    /// member a struct with an `id` (as `Event: { id: Id }` says).
    pub(crate) fn events_listed(&mut self, v: &V) -> R<Option<V>> {
        let V::ListSet(ls) = v else { return Ok(None) };
        fn events(v: &V) -> bool {
            match v {
                V::Struct(sv) => sv.has("id"),
                V::Union(xs) => !xs.is_empty() && xs.iter().all(events),
                _ => false,
            }
        }
        Ok(events(&ls.member).then(|| ls.member.clone()))
    }

    /// The value of the input `id`, which takes `member`: what the runtime gave it, or no
    /// event yet.
    fn input_value(&mut self, id: InputId, member: V) -> V {
        self.vol_read_root();
        let ins = self.ins.as_mut().unwrap();
        if !ins.found_ix.contains_key(&id) {
            ins.found_ix.insert(id.clone(), ins.found.len());
            ins.found.push((id.clone(), member));
        }
        if let Some(v) = ins.given.get(&id) {
            return v.clone();
        }
        let v = given_list(Vec::new());
        ins.give(id, v.clone());
        v
    }

    /// The field `f` of `sv`, when it is an input: what the runtime gives it. `said` is what
    /// the field's statements say together.
    pub fn input_field(&mut self, sv: &Rc<StructV>, f: &str, said: &V) -> R<Option<V>> {
        if self.ins.is_none() || f == "id" || !sv.has("id") {
            return Ok(None);
        }
        let Some(member) = self.events_listed(said)? else { return Ok(None) };
        let id = match self.field(sv, "id", Span::call_site()).and_then(|x| self.need(x, Span::call_site())) {
            Ok(V::Val(t @ Value::Tag(_, None))) => t,
            _ => return Ok(None),
        };
        let Value::Tag(d, _) = &id else { unreachable!() };
        let root = d.name.split(" → ").next().unwrap_or("");
        if self.ins.as_ref().unwrap().kinds.contains(root) {
            return Ok(None);
        }
        Ok(Some(self.input_value(InputId::Thing(id.clone(), f.to_string()), member)))
    }

    /// The statement `i`, whose value is `v`, when it is a topic: what the runtime gives it.
    pub fn topic_value(&mut self, i: usize, v: &V) -> R<Option<V>> {
        if self.ins.is_none() || !matches!(v, V::ListSet(_)) {
            return Ok(None);
        }
        let name = self.defs[i].name.clone();
        let Some(member) = self.events_listed(v)? else { return Ok(None) };
        let ins = self.ins.as_mut().unwrap();
        if !ins.topic_defs.contains(&i) {
            ins.topic_defs.push(i);
            self.vol_add_root(i);
        }
        Ok(Some(self.input_value(InputId::Topic(name), member)))
    }

    /// The place of the newest member of a list of events (its first), when it has one.
    pub fn newest_place(&mut self, steps: &V) -> R<Option<usize>> {
        let n = V::Val(Value::Num(crate::value::Rat::from_integer(0.into())));
        let first = self.index(steps.clone(), n, Span::call_site())?;
        let first = self.need(first, Span::call_site())?;
        let V::Struct(sv) = &first else { return Ok(None) };
        if !sv.has("place") {
            return Ok(None);
        }
        let p = self.get_field(first.clone(), "place", Span::call_site())?;
        Ok(match self.need(p, Span::call_site())? {
            V::Val(Value::Num(r)) if r.is_integer() => num_traits::ToPrimitive::to_usize(r.numer()),
            _ => None,
        })
    }

    /// A copy `{ ..s, steps: rest }` of a value the runtime runs, given its steps as they
    /// were at one of its steps: the value as it was then (`Past`), its fields given as they
    /// were. `made` is the copy as written, `copied` the value copied, `written` what the
    /// copy writes.
    pub fn as_it_was(&mut self, made: &Rc<StructV>, copied: &Rc<StructV>, written: &std::collections::BTreeSet<String>) -> R<Option<V>> {
        let Some(ins) = &self.ins else { return Ok(None) };
        let Some((pasts, steps)) = ins.pasts.get(&(Rc::as_ptr(&canonical(copied)) as usize)).cloned() else {
            return Ok(None);
        };
        if written.len() != 1 || !written.contains(&*steps) {
            return Ok(None);
        }
        let given = self.field(made, &steps, Span::call_site())?;
        let len = self.get_field(given.clone(), "len", Span::call_site())?;
        let len = match self.need(len, Span::call_site())? {
            V::Val(Value::Num(n)) if n.is_integer() => num_traits::ToPrimitive::to_usize(n.numer()).unwrap_or(usize::MAX),
            _ => return Ok(None),
        };
        let Some((_, newest, fields)) = pasts.iter().find(|(l, _, _)| *l == len) else { return Ok(None) };
        // steps of that length that are those steps: the same newest event
        if len > 0 && self.newest_place(&given)? != *newest {
            return Ok(None);
        }
        let names: std::collections::BTreeSet<String> = fields.iter().map(|(n, _)| n.clone()).collect();
        let mut pieces = Vec::new();
        for p in &made.pieces {
            match p {
                Piece::Lit { lit, skip, env, group, copied } => {
                    let mut s2 = (**skip).clone();
                    s2.extend(names.iter().cloned());
                    pieces.push(Piece::Lit { lit: lit.clone(), skip: Rc::new(s2), env: env.clone(), group: group.clone(), copied: *copied });
                }
                Piece::Given { name, .. } | Piece::Provided { name, .. } if names.contains(name) => {}
                other => pieces.push(other.clone()),
            }
        }
        for (name, val) in fields.iter() {
            pieces.push(Piece::Given { name: name.clone(), val: val.clone() });
        }
        let was = StructV::new(pieces, None, &self.made);
        *was.place.borrow_mut() = made.place.borrow().clone();
        Ok(Some(V::Struct(was)))
    }
}
