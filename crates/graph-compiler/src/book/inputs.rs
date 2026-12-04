//! The inputs of a program running on events (`events.rs`, `DESIGN_EVENTS.md` section 6).
//!
//! "A field nothing narrows is given later" (book, "What arrives while the program runs"): a
//! list of events nothing narrows, on a thing the program makes, is that thing's **input**,
//! and one made at a statement is a **topic**. While a program runs on events, the runtime
//! gives each its value: every event sent to it so far, newest first. Nothing else is given:
//! every field of the library and of the program is worked out as written.
//!
//! - A field is an input when what its statements say together is a list of events not known
//!   (`events` nobody narrows), of a thing that handles events (made with the library's
//!   `EventHandler`) whose `id` is a thing's: made under a statement that is a thing, not a
//!   definition other statements narrow (`counter` of `counter: Counter: { id }`, a row
//!   `todos → rows → 3`, not the kind `OnClick`). An `id` alone makes nothing an input.
//! - A statement is a topic when its value is such a list (`notices: [Notice; _]`).
//!
//! Each input's value is a list of its own (kept by address, so `to: notices` names the topic,
//! not a list that happens to hold the same events), and reading one is reading what the
//! runtime gives (`vol.rs`: what reads it is worked out again when it grows).
//!
//! **A thing one step ago.** An `EventHandler` or `Recurrence` the runtime runs (one reached from the program's
//! statements) is, one step ago, as it was then (`DESIGN_EVENTS.md`, "What a step sees"):
//! `state.temp` of a thermostat is its value one event ago, not worked out again from
//! the world as it is now. The runtime keeps, for each such value, what its fields were at its last
//! steps (`Past`), and a copy of it given its steps as they were then (`{ ..s, steps: rest }`,
//! the library's `Recurrence`) is the value with those fields. For a value worked out from its
//! steps alone (a door, a filter) that is what the copy works out anyway.

use super::eval::{Ev, R};
use graph_syntax::book as ast;
use super::val::*;
use crate::value::Value;
use proc_macro2::Span;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The code of a value not known yet while the runtime finds the values it runs
/// (`Inputs::finding`): no memo keeps it, and a struct checked for empty fields takes the
/// field as having a value.
pub const PENDING: &str = "E-PENDING";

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
#[derive(Default, Clone)]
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
    /// The values of `pasts` whose place is named (`Place::named`), by the place's key: an
    /// earlier value of the same thing, at the same place, is that thing too (book,
    /// "Identity").
    pub past_places: HashMap<u64, usize>,
    /// While the runtime looks for the values it runs (`events.rs`, `walk`) and has kept
    /// the past of some: the key of the library's `Recurrence` literal. A value made with it
    /// that has not been given its past yet may be one the walk has not reached, so its
    /// value one step ago is not known yet (`as_it_was`).
    pub finding: Option<usize>,
    /// The fields whose answer, while the runtime looked, was that they wait for it
    /// (`PENDING`): worked out again once it has looked (`forget_waiting`).
    pub waiting: Vec<(std::rc::Weak<StructV>, String)>,
    /// The values one step ago the runtime made (`as_it_was`), by address, with the fields
    /// given them as they were: a copy of one is a copy of it as written.
    pub was_given: HashMap<usize, Rc<std::collections::BTreeSet<String>>>,
    /// The structs `pasts` and `was_given` hold entries for, by address: a struct still alive
    /// in a later round keeps them (a name not worked out again in that round holds it, the
    /// same value: `vol.rs`, `vol_follows`).
    pub held: HashMap<usize, std::rc::Weak<StructV>>,
    /// Each thing the runtime's last walk of the program met (`events.rs`, `walk`), by the
    /// name of its id: what its address stands for (`BookProgram::thing_named`).
    pub things: HashMap<String, V>,
    /// The fields of a value the runtime runs that nothing reads (`events.rs`, `Keep`): one
    /// step ago, each is the set it is in (`_`), not worked out from the steps before it.
    pub unread: HashSet<String>,
    /// The field that is a thing's input and the library's fields worked out from it
    /// (`events.rs`, `Reads`): lists of events and copies, which hold no thing the program
    /// makes.
    pub from_input: HashSet<String>,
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

    /// A new round: what is kept of the values the runtime runs is kept for those still
    /// alive (the same values, held by names not worked out again), and let go of for the
    /// others; which value stands for a place is found again.
    pub fn new_round(&mut self) {
        self.held.retain(|_, w| w.strong_count() > 0);
        let held = &self.held;
        self.pasts.retain(|a, _| held.contains_key(a));
        self.was_given.retain(|a, _| held.contains_key(a));
        self.past_places.clear();
    }

    /// Forgets the answers of the fields that waited for the runtime to look
    /// (`waiting`): each is worked out again where it is next read.
    pub fn forget_waiting(&mut self) {
        for (sv, f) in self.waiting.drain(..) {
            let Some(sv) = sv.upgrade() else { continue };
            let mut memo = sv.memo.borrow_mut();
            if matches!(memo.get(f.as_str()), Some(Slot::Failed(e)) if e.code == PENDING) {
                memo.remove(f.as_str());
            }
        }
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
    V::List(Rc::new(ListV { items, tail: None, known: Default::default() }))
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

    /// The field `f` of `sv` when it is an input the runtime has met and given already: what
    /// it gives it. (What the thing hears, which `events_field` works out to say which
    /// events the input takes, is asked only the first time: the input takes them already.)
    pub fn given_input(&mut self, sv: &Rc<StructV>, f: &str) -> R<Option<V>> {
        if f != "events" || !self.ins.as_ref().is_some_and(|i| !i.given.is_empty()) || !sv.has("id") || !self.handles_events(sv) {
            return Ok(None);
        }
        // (a thing that steps over another list: its `events` is narrowed, no input)
        if sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, skip, .. } if !skip.contains(f) && lit.written.contains(f) && Some(lit.key) != self.handler_key.flatten())) {
            return Ok(None);
        }
        let id = match self.field(sv, "id", Span::call_site()).and_then(|x| self.need(x, Span::call_site())) {
            Ok(V::Val(t @ Value::Tag(_, None))) => t,
            _ => return Ok(None),
        };
        let key = InputId::Thing(id, f.to_string());
        let ins = self.ins.as_ref().unwrap();
        if !ins.found_ix.contains_key(&key) {
            return Ok(None);
        }
        let Some(v) = ins.given.get(&key).cloned() else { return Ok(None) };
        self.vol_read_root();
        Ok(Some(v))
    }

    /// The field `f` of `sv`, when it is an input: what the runtime gives it. `said` is what
    /// the field's statements say together.
    pub fn input_field(&mut self, sv: &Rc<StructV>, f: &str, said: &V) -> R<Option<V>> {
        // (only a thing that handles events takes events: an `id` alone is identity, not an
        // input)
        if self.ins.is_none() || f == "id" || !sv.has("id") || !self.handles_events(sv) {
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

    /// Whether `sv` is made with the library's `EventHandler`.
    pub(crate) fn handles_events_pub(&mut self, sv: &Rc<StructV>) -> bool {
        self.handles_events(sv)
    }

    fn handles_events(&mut self, sv: &Rc<StructV>) -> bool {
        let key = match self.handler_key {
            Some(k) => k,
            None => {
                let k = super::events::library_literal(self, "EventHandler");
                self.handler_key = Some(k);
                k
            }
        };
        key.is_some_and(|key| sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == key)))
    }

    /// The `event` of a value made with the library's `EventHandler`: `Init`, or one of the
    /// kinds it takes (`hearing`), a set nobody narrows to one value, an input narrowed at each step
    /// to the event the step is about, the newest of its `steps` (`steps[0]`), and at the start
    /// to the library's `Init` (book, "A value that handles events"). While the program runs
    /// the runtime narrows it so, as it gives `events`; a value whose steps are given in the
    /// program (`(Door: { events: [Push] }).status`) is narrowed the same way; one whose steps
    /// are not known (a definition checked) is the newest of them when there is one, in what
    /// it takes, else `Init`.
    pub(crate) fn event_field(&mut self, sv: &Rc<StructV>, f: &str) -> R<Option<V>> {
        if f != "event" || !self.handles_events(sv) {
            return Ok(None);
        }
        let steps = self.field(sv, "steps", Span::call_site())?;
        // steps not known when compiling: the newest when there is one (and then there is one
        // step at least, as inside `[e, ..]`: what reads one step ago knows it is there), else
        // `Init`
        if let V::Res(t, set) = &steps {
            if let Some(member) = self.res_member_set(set) {
                let lt = self.cx.len_term(*t);
                let b = self.cx.d_bool.clone();
                let z = self.cx.const_term(Value::int(0));
                let some = self.cx.term(crate::cx::Term::Prim(crate::cx::Op::Lt, vec![z, lt]), b);
                let init = self.init_value();
                // (what it takes, where that is worked out: not while only the set a field
                // says is asked; a value it watches is taken as any `Changed`: a step's is
                // about the value as it was then)
                let hears = if self.declare > 0 {
                    None
                } else {
                    match self.hearing(sv) {
                        Ok(h) => Some(h),
                        Err(e) if e.code == "E-EVENT-KIND" || e.code == "E-EVENTS-LIST" => return Err(e),
                        Err(_) => None,
                    }
                };
                let member = match hears {
                    Some(hears) => {
                        let kinds = super::events::heard_kinds(self, &hears)?;
                        self.meet(member, kinds, Span::call_site())?
                    }
                    None => member,
                };
                let d = self.to_desc(&member);
                let t1 = self.cx.index_term(*t, z, d);
                let newest = self.view(t1, member)?;
                return Ok(Some(self.choice(some, newest, init)));
            }
        }
        // no step yet: `Init`
        if matches!(&steps, V::List(l) if l.items.is_empty() && l.tail.is_none()) {
            return Ok(Some(self.init_value()));
        }
        let n = V::Val(Value::Num(std::rc::Rc::new(crate::value::Rat::from_integer(0.into()))));
        // (past the end of steps that turn out empty: `None`, which no event is; the step is
        // then the start, `Init`)
        let newest = self.index(steps, n, Span::call_site())?;
        let none = self.none_value();
        let is_none = |x: &V| matches!((x, &none), (V::Val(a), V::Val(b)) if super::ops::same_value(a, b));
        if is_none(&newest) {
            return Ok(Some(self.init_value()));
        }
        if let V::Union(xs) = &newest {
            let mut out = Vec::with_capacity(xs.len());
            let mut any = false;
            for x in xs.iter() {
                if is_none(x) {
                    any = true;
                    out.push(self.init_value());
                } else {
                    out.push(x.clone());
                }
            }
            if any {
                return Ok(Some(V::union(out)));
            }
        }
        Ok(Some(newest))
    }

    /// The library's `Init`: every handler's first event (`events.graph`).
    pub(crate) fn init_value(&mut self) -> V {
        match self.lib_by_name.get("Init").copied() {
            Some(i) => self.name_value(i).unwrap_or(V::Never),
            None => V::Never,
        }
    }

    /// What a value made with `EventHandler` takes (OPEN_QUESTIONS 134; book, "A value that
    /// handles events"): the members of its `events` when it says them itself (`events:
    /// [Click; _]`; a list it steps over, `events: alarms`, takes what that list holds, any
    /// event here), else the kinds the arms of its `match event`s name (`takes.rs`), `Init` left
    /// out: it is every handler's first event, never one it takes. The runtime finds the values
    /// it watches in it (`Changed: { watched: room.temp }`). A copy of it one step ago (`state`)
    /// takes what the value takes (the arms of the pieces it copies; any event where the value
    /// says its `events`: the copy's steps are the value's own, already of those).
    pub(crate) fn hearing(&mut self, sv: &Rc<StructV>) -> R<V> {
        // (what it writes, whatever is being worked out when it is asked: a page asked what
        // it hears while its own `states` are worked out reads the things it shows, whose
        // `states` are not the page's asked again)
        let ctx = self.save();
        let r = self.hearing_now(sv);
        self.restore(ctx);
        r
    }

    fn hearing_now(&mut self, sv: &Rc<StructV>) -> R<V> {
        // (a copy, `{ ..h, steps: … }`, takes what the value it copies takes: its pieces, not
        // the copy's own braces)
        let copy = sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }));
        let handler = self.handler_key.flatten();
        let pieces: Vec<(Rc<Lit>, Env, Rc<Group>)> = sv
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, env, group, copied, .. } if Some(lit.key) != handler && (*copied || !copy) => Some((lit.clone(), env.clone(), group.clone())),
                _ => None,
            })
            .collect();
        // what each piece's arms name (a bare name that names nothing is refused, whichever
        // way the value says what it takes)
        let mut named = Vec::new();
        for (lit, env, group) in &pieces {
            // (the scope of its braces, made here: the few kept for the fields worked out one
            // after another, `braces_scope`, are theirs)
            let env2 = push_struct(&env, &group, &sv);
            let arms = self.event_arms_of(lit, &env2);
            for p in arms.iter() {
                named.push((p.clone(), env2.clone()));
            }
        }
        // the old form, the set of its `events` (`events: [Click; _]`), is refused: a value
        // says what it takes by narrowing `event` (OPEN_QUESTIONS 154)
        for (lit, _, _) in &pieces {
            if let Some(st) = lit.stmts.iter().find(|st| st.left.as_name().is_some_and(|n| n.name == "events") && super::takes::list_set(&st.right).is_some()) {
                return Err(events_list_error(st));
            }
        }
        // the value steps over another list (`events: alarms`): that list's members (a copy's
        // own `events` is its steps as they were, of what the value takes already)
        if pieces.iter().any(|(lit, _, _)| lit.written.contains("events")) {
            if copy {
                // (what the value copied says, read where it says it: a copy given later, a
                // row of a kept program, takes what the value takes)
                for (lit, env, group) in &pieces {
                    let Some(st) = lit.stmts.iter().find(|st| st.left.as_name().is_some_and(|n| n.name == "events")).cloned() else { continue };
                    let env2 = push_struct(&env, &group, &sv);
                    return Ok(match self.eval(&st.right, &env2) {
                        Ok(V::ListSet(ls)) => self.members_of_set(&ls.member)?,
                        _ => V::Any,
                    });
                }
                return Ok(V::Any);
            }
            for (p, env2) in &named {
                if let ast::PatternKind::Name(_) = &p.get().kind {
                    if !self.event_arms_checked.contains(&(p.get() as *const ast::Pattern as usize)) {
                        self.kinds_named(p.get(), env2)?;
                    }
                }
            }
            let said = self.field_statements(sv, "events", Span::call_site(), true)?;
            return Ok(match said {
                V::ListSet(ls) => self.members_of_set(&ls.member)?,
                _ => V::Any,
            });
        }
        // what it says it takes by narrowing `event` (`event: Init | Toggle | Mark`): that set,
        // which holds `Init` (its event at the start); the kinds its arms name are in it
        let init = super::events::library_kind(self, "Init");
        let mut said: Option<(V, String)> = None;
        for (lit, env, group) in &pieces {
            for st in lit.stmts.iter().filter(|st| st.left.as_name().is_some_and(|n| n.name == "event")) {
                let env2 = push_struct(&env, &group, &sv);
                self.raw_watches += 1;
                let v = self.eval(&st.right, &env2);
                self.raw_watches -= 1;
                let v = v?;
                let mut starts = false;
                for alt in super::events::alternatives(self, &v)? {
                    starts |= self.is_event_kind(&alt, &init);
                }
                if !starts {
                    return Err(super::Error::new("E-EVENT-KIND", st.right.span, format!("`event: {}` leaves out `Init`, the event of every handler at its start", plain_text(&st.right)))
                        .with_because("a value's `event` is `Init` before anything has happened to it (book, \"A value that handles events\")")
                        .with_help(format!("write `event: Init | {}`", plain_text(&st.right))));
                }
                said = Some(match said {
                    None => (v, plain_text(&st.right)),
                    Some((s, t)) => (self.meet(s, v, Span::call_site())?, t),
                });
            }
        }
        let mut sets = Vec::new();
        for (p, env2) in &named {
            if let Some(s) = self.kinds_named(p.get(), env2)? {
                if let Some((all, text)) = &said {
                    self.lenient += 1;
                    let m = self.meet(s.clone(), all.clone(), p.get().span);
                    self.lenient -= 1;
                    if matches!(m, Ok(V::Never)) {
                        return Err(super::Error::new("E-EVENT-KIND", p.get().span, format!("`{}` is no event this value takes: its `event` is `{text}`", p.get()))
                            .with_because("what a value takes is the set its `event` is narrowed to, and an arm of its `match event` names some of it (book, \"A value that handles events\")")
                            .with_help("add the kind to the set of `event`, or take the arm out"));
                    }
                }
                sets.push(s);
            }
        }
        if let Some((all, _)) = said {
            sets = vec![all];
        }
        // (two values watched are told apart by a field of their own: a change's `watched` is the
        // value as it was, no test of which value it is)
        let mut watches: Vec<(String, Vec<String>, proc_macro2::Span)> = Vec::new();
        for (p, _) in &named {
            let Some((of, others)) = super::takes::watch_of(p.get()) else { continue };
            let of_text = of.to_string();
            if let Some((first, _, _)) = watches.iter().find(|(o, x, _)| *o != of_text && *x == others) {
                return Err(super::Error::new(
                    "E-EVENT-KIND",
                    p.get().span,
                    format!("this arm watches `{of_text}`, and another watches `{first}`: their changes cannot be told apart"),
                )
                .with_because("a change's `watched` is the value as it was at its step, not which value is watched")
                .with_help("narrow a field of each watch to tell them apart (`Changed: { watched: a, which: \"a\" }`)"));
            }
            watches.push((of_text, others, p.get().span));
        }
        // (`Init` is every handler's first event, never one it takes)
        let mut out = Vec::new();
        for s in sets {
            for alt in super::events::alternatives(self, &s)? {
                if !self.is_event_kind(&alt, &init) {
                    out.push(alt);
                }
            }
        }
        Ok(V::union(out))
    }

    /// The set the pieces of `sv` narrow `event` to, without `Init` (`event: Init | Click` is
    /// `Click`), when one of them writes it: what the value takes, read where it is written
    /// with no arm asked (for a copy, what the value it copies takes).
    pub(crate) fn event_said(&mut self, sv: &Rc<StructV>) -> R<Option<V>> {
        let handler = self.handler_key.flatten();
        let pieces: Vec<(Rc<Lit>, Env, Rc<Group>)> = sv
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, env, group, .. } if Some(lit.key) != handler && lit.written.contains("event") => Some((lit.clone(), env.clone(), group.clone())),
                _ => None,
            })
            .collect();
        if pieces.is_empty() {
            return Ok(None);
        }
        let init = super::events::library_kind(self, "Init");
        let mut out = Vec::new();
        for (lit, env, group) in &pieces {
            for st in lit.stmts.iter().filter(|st| st.left.as_name().is_some_and(|n| n.name == "event")) {
                // (in the braces' scope; where that cannot be made here, a copy of a value
                // not worked out yet, in the scope around them, where the kinds are)
                let env2 = push_struct(env, group, sv);
                let mut v = Err(super::Error::new("E-NEVER", Span::call_site(), ""));
                for scope in [&env2, env] {
                    let ctx = self.save();
                    self.raw_watches += 1;
                    v = self.eval(&st.right, scope);
                    self.raw_watches -= 1;
                    self.restore(ctx);
                    if v.is_ok() {
                        break;
                    }
                }
                let Ok(v) = v else { return Ok(None) };
                for alt in super::events::alternatives(self, &v)? {
                    if !self.is_event_kind(&alt, &init) {
                        out.push(alt);
                    }
                }
            }
        }
        Ok(Some(V::union(out)))
    }

    /// Whether `alt`, one kind of event, is the kind whose id is `kind` (`Init`'s).
    fn is_event_kind(&mut self, alt: &V, kind: &Option<Value>) -> bool {
        match (kind, alt) {
            (Some(t), V::Struct(a)) if a.has("id") => {
                matches!(super::events::one_field(self, alt, "id").and_then(|x| self.need(x, Span::call_site())), Ok(V::Val(i)) if super::ops::same_value(&i, t))
            }
            _ => false,
        }
    }

    /// A set of events as its members: a set made of a list (`in parts`) is the union of the
    /// list's members.
    fn members_of_set(&mut self, m: &V) -> R<V> {
        Ok(match m {
            V::Listed(l) => {
                let ms = self.listed_members(l, Span::call_site())?;
                match self.list_items(&ms, Span::call_site())? {
                    Some(items) => V::union(items),
                    None => V::Listed(l.clone()),
                }
            }
            m => m.clone(),
        })
    }

    /// The patterns of the arms of every `match event` the literal `lit` writes (`takes.rs`),
    /// found once for each literal: braces inside it narrowed by a value that takes events
    /// (`EventHandler: { … }`) have their own.
    fn event_arms_of(&mut self, lit: &Rc<Lit>, env: &Env) -> Rc<Vec<AstRef<ast::Pattern>>> {
        if let Some(a) = self.event_arms.get(&lit.key) {
            return a.clone();
        }
        let lit2 = lit.clone();
        let stmts: Vec<&ast::Statement> = lit2.stmts.iter().map(|s| &**s).collect();
        let mut own = |chain: &ast::Expr| -> bool { self.takes_events_itself(chain, env) };
        let arms: Vec<AstRef<ast::Pattern>> = super::takes::event_arms(stmts, &mut own).into_iter().map(|p| AstRef(p as *const ast::Pattern)).collect();
        let arms = Rc::new(arms);
        self.event_arms.insert(lit.key, arms.clone());
        arms
    }

    /// Whether braces narrowed by the sets of `chain` (`EventHandler: { … }`, `Row: { … }`)
    /// make a value that takes events itself: one of the sets it narrows is made with
    /// `EventHandler`.
    fn takes_events_itself(&mut self, chain: &ast::Expr, env: &Env) -> bool {
        let mut parts = Vec::new();
        super::takes::narrowed_by(chain, &mut parts);
        for p in parts {
            let ctx = self.save();
            let v = self.eval(p, env);
            self.restore(ctx);
            if let Ok(V::Struct(s)) = v {
                if self.handles_events(&s) {
                    return true;
                }
            }
        }
        false
    }

    /// The set the pattern `p` of an arm of a `match event` names, in the scope `env` the
    /// value's braces make; `None` for `_` and a name made (`e`), which name no kind. A bare
    /// name that is no name in scope is refused (`E-EVENT-KIND`), as is one whose set holds no
    /// event: what an event `match` names is what the value takes, so a misspelt kind would
    /// otherwise be a new name taking every event.
    fn kinds_named(&mut self, p: &ast::Pattern, env: &Env) -> R<Option<V>> {
        use ast::PatternKind as P;
        let bare = match &p.kind {
            P::Any => return Ok(None),
            P::Name(n) => Some(n),
            _ => None,
        };
        // (each arm is checked until it passes: what it names is the same wherever it is asked)
        let key = p as *const ast::Pattern as usize;
        let bare = if self.event_arms_checked.contains(&key) { None } else { bare };
        if let Some(n) = bare {
            if !self.pattern_reads(&n.name, env)? {
                let near = self.near_name(&n.name, env);
                let mut e = super::Error::new(
                    "E-EVENT-KIND",
                    n.span,
                    format!("`{}` names no kind of event: a `match event` takes the kinds its arms name", n.name),
                )
                .with_because("what a value's `match event` names is what it takes, so a bare name there is read, never made (book, \"A value that handles events\")");
                e = match near {
                    Some(k) => e.with_help(format!("did you mean `{k}`? To name every other event, write `_`; to name the event of a kind, `e: {k}`")),
                    None => e.with_help("name a kind of event (`Click`), or write `_` for every other event; to name the event of a kind, write `e: Click`"),
                };
                return Err(e);
            }
        }
        self.raw_watches += 1;
        let s = self.pat_set(p, env);
        self.raw_watches -= 1;
        let s = s?;
        // (`_: Changed` names every `Changed`; a name made before a set names that set)
        if matches!(s, V::Any) {
            self.event_arms_checked.insert(key);
            return Ok(None);
        }
        let ev = match self.lib_by_name.get("Event").copied() {
            Some(i) => self.name_value(i).ok(),
            None => None,
        };
        if let (Some(ev), Some(n)) = (ev, bare) {
            self.lenient += 1;
            let m = self.meet(s.clone(), ev, n.span);
            self.lenient -= 1;
            if matches!(m, Ok(V::Never)) {
                return Err(super::Error::new(
                    "E-EVENT-KIND",
                    n.span,
                    format!("`{}` names no kind of event: it is {}", n.name, self.what_it_is(&s)),
                )
                .with_because("what a value's `match event` names is what it takes (book, \"A value that handles events\")")
                .with_help("name a kind of event (`Click`), or write `_` for every other event"));
            }
        }
        self.event_arms_checked.insert(key);
        Ok(Some(s))
    }

    /// The `events` of a value made with `EventHandler`, when nothing narrows it to a list
    /// (`said`, a set of lists): its members are what the thing hears. As an input, it takes
    /// those events and no others. (Not for a thing that watches values, whose `Changed`s
    /// change as it runs.)
    pub(crate) fn events_field(&mut self, sv: &Rc<StructV>, f: &str, said: V) -> R<V> {
        if f != "events" || !matches!(said, V::ListSet(_)) || !self.handles_events(sv) {
            return Ok(said);
        }
        // (a copy of it, one step ago, takes what it takes: what its arms name is not asked
        // again; the set it narrows `event` to, written in a piece it copies, is read again,
        // as the set of its `events` was: a copy of a struct that holds it, a row copied with
        // its key, takes what it takes)
        if sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. })) {
            return match (self.event_said(sv)?, &said) {
                (Some(kinds), _) => {
                    let taken = self.lists_of(kinds)?;
                    self.meet(said, taken, Span::call_site())
                }
                _ => Ok(said),
            };
        }
        let hears = match self.hearing(sv) {
            Ok(h) => h,
            // (an arm that names no kind is the program's mistake, wherever it is asked)
            Err(e) if e.code == "E-EVENT-KIND" || e.code == "E-EVENTS-LIST" => return Err(e),
            // (not worked out here: the set it narrows `event` to, when it writes one, as the
            // set of its `events` was read where nothing else could be)
            Err(_) => {
                return match (self.event_said(sv)?, &said) {
                    (Some(kinds), _) => {
                    let taken = self.lists_of(kinds)?;
                    self.meet(said, taken, Span::call_site())
                }
                    _ => Ok(said),
                };
            }
        };
        // (a value it watches is heard as any `Changed` of that value's set: a step's is about
        // the value as it was then, as for `event`; so the watch a thing writes in its own
        // `events`, `[in parts; _]`, is not the set of what it took, whose `watched` was the value
        // then)
        let watching = super::events::watches(self, &hears)?;
        let hears = if watching {
            match super::events::heard_kinds(self, &hears) {
                Ok(kinds) => kinds,
                Err(_) => return Ok(said),
            }
        } else {
            hears
        };
        let V::ListSet(ls) = &said else { return Ok(said) };
        let member = if watching { hears } else { self.meet(ls.member.clone(), hears, Span::call_site())? };
        // every event that arrived has its `place` in the whole run (`events.graph`, `Event`),
        // given by the runtime whatever its kind says: a whole number from 0
        let placed = self.placed();
        let member = match self.meet(member.clone(), placed, Span::call_site())? {
            // (a kind that cannot be given a `place`: as it says)
            V::Never => member,
            m => m,
        };
        // a value that takes no kind (its arms name only `Init` and `_`): the lists whose every
        // member is in no set are `[]` alone, as two sets of lists with no member in common
        // meet in `[]` (`sets.rs`); it steps over nothing and looks once, at `Init`
        if member.is_never() {
            return Ok(super::lists::empty_list());
        }
        Ok(V::ListSet(Rc::new(ListSetV { source: ls.source.clone(), member, source_name: ls.source_name.clone() })))
    }

    /// `{ place: Nat }`: what the runtime gives every event that arrives, its place in the
    /// whole run (`events.graph`, `Event`), whatever its kind says.
    pub(crate) fn placed(&mut self) -> V {
        V::Struct(StructV::new(
            vec![Piece::Given { name: "place".into(), val: V::Ty(crate::value::range(Some(crate::value::rat(0)), None, true)) }],
            None,
            &self.made,
        ))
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
        self.event_place(steps, 0)
    }

    /// The place of the member `i` of a list of events (`newest_place` of the list from `i`).
    pub fn event_place(&mut self, steps: &V, i: usize) -> R<Option<usize>> {
        let n = V::Val(Value::Num(std::rc::Rc::new(crate::value::Rat::from_integer(i.into()))));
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
    ///
    /// While the runtime is still finding the values it runs (`finding`), a copy of a
    /// `Recurrence` not given its past yet is not known yet (`E-PENDING`, kept only while it
    /// looks): what reads it (one step ago of a thing, worked out when a list holding it is
    /// checked for empty members) is worked out again once the walk has reached it.
    pub fn as_it_was(&mut self, made: &Rc<StructV>, copied: &Rc<StructV>, written: &std::collections::BTreeSet<String>) -> R<Option<V>> {
        // A copy of a value one step ago (`states` written step by step: the value two steps
        // ago is a copy of the one one step ago) is a copy of that value as written: the fields
        // it was given as they were are not copied with it.
        let given = self.ins.as_ref().and_then(|i| i.was_given.get(&(Rc::as_ptr(copied) as usize)).cloned());
        let Some(names) = given else { return self.as_it_was_of(made, copied, written) };
        let mut pieces = Vec::new();
        for p in &made.pieces {
            match p {
                Piece::Lit { lit, skip, env, group, copied: c } if names.iter().all(|n| skip.contains(n)) && !names.is_empty() => {
                    let s2: std::collections::BTreeSet<String> = skip.iter().filter(|n| !names.contains(*n)).cloned().collect();
                    pieces.push(Piece::Lit { lit: lit.clone(), skip: Rc::new(s2), env: env.clone(), group: group.clone(), copied: *c });
                }
                Piece::Given { name, .. } if names.contains(name.as_str()) && !written.contains(name.as_str()) => {}
                other => pieces.push(other.clone()),
            }
        }
        let plain = StructV::new(pieces, None, &self.made);
        *plain.place.borrow_mut() = made.place.borrow().clone();
        match self.as_it_was_of(&plain, copied, written)? {
            Some(v) => Ok(Some(v)),
            None => Ok(Some(V::Struct(plain))),
        }
    }

    /// Whether the copy `made` of `copied` is given the steps `copied` has (`len` of them),
    /// and, when it writes what it heard, what `copied` heard: the same lists (as long, with
    /// the same newest event).
    fn same_steps(&mut self, copied: &Rc<StructV>, made: &Rc<StructV>, steps: &str, len: usize, written: &std::collections::BTreeSet<String>) -> R<bool> {
        for f in written {
            let mine = if f.as_str() == steps { None } else { Some(self.field(made, f, Span::call_site())?) };
            let theirs = self.field(copied, f, Span::call_site())?;
            let theirs_len = self.get_field(theirs.clone(), "len", Span::call_site())?;
            let theirs_len = match self.need(theirs_len, Span::call_site())? {
                V::Val(Value::Num(n)) if n.is_integer() => num_traits::ToPrimitive::to_usize(n.numer()),
                _ => None,
            };
            let (mine, mine_len) = match mine {
                None => (self.field(made, steps, Span::call_site())?, Some(len)),
                Some(m) => {
                    let l = self.get_field(m.clone(), "len", Span::call_site())?;
                    let l = match self.need(l, Span::call_site())? {
                        V::Val(Value::Num(n)) if n.is_integer() => num_traits::ToPrimitive::to_usize(n.numer()),
                        _ => None,
                    };
                    (m, l)
                }
            };
            if mine_len.is_none() || mine_len != theirs_len {
                return Ok(false);
            }
            if mine_len != Some(0) && self.newest_place(&mine)? != self.newest_place(&theirs)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn as_it_was_of(&mut self, made: &Rc<StructV>, copied: &Rc<StructV>, written: &std::collections::BTreeSet<String>) -> R<Option<V>> {
        let Some(ins) = &self.ins else { return Ok(None) };
        let by_place = || {
            let place = copied.place.borrow();
            let p = place.as_ref().filter(|p| p.named())?;
            ins.pasts.get(ins.past_places.get(&p.key)?)
        };
        let Some((pasts, steps)) = ins.pasts.get(&(Rc::as_ptr(&canonical(copied)) as usize)).or_else(by_place).cloned() else {
            // (a copy itself, a value one step ago, is never one the runtime runs)
            let pending = ins.finding.is_some_and(|key| {
                written.contains("steps")
                    && written.iter().all(|w| w == "steps" || w == "events")
                    && copied.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == key || Some(lit.key) == self.handler_key.flatten()))
                    && !copied.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. }))
            });
            if pending {
                return super::eval::err(PENDING, Span::call_site(), "a value the runtime runs, one step ago, before the runtime has found it");
            }
            return Ok(None);
        };
        // (the copy writes its steps, and what it heard when that is what it steps over)
        if !written.contains(&*steps) || !written.iter().all(|w| w.as_str() == &*steps || w == "events") {
            return Ok(None);
        }
        let given = self.field(made, &steps, Span::call_site())?;
        let len = self.get_field(given.clone(), "len", Span::call_site())?;
        let len = match self.need(len, Span::call_site())? {
            V::Val(Value::Num(n)) if n.is_integer() => num_traits::ToPrimitive::to_usize(n.numer()).unwrap_or(usize::MAX),
            _ => return Ok(None),
        };
        // a copy given the steps the value has now, and so what it heard then too, is the
        // value itself: every field it writes is the value's own
        if self.same_steps(copied, made, &steps, len, written)? {
            return Ok(Some(V::Struct(copied.clone())));
        }
        let Some((_, newest, fields)) = pasts.iter().find(|(l, _, _)| *l == len) else { return Ok(None) };
        // steps of that length that are those steps: the same newest event
        if len > 0 && self.newest_place(&given)? != *newest {
            return Ok(None);
        }
        let mut names: std::collections::BTreeSet<String> = fields.iter().map(|(n, _)| n.clone()).collect();
        // (a field nothing reads, worked out from steps some of which were let go of (their
        // fields are the sets they are in: `events.rs`, `let_go_of`), is the set it is in one
        // step ago too, not worked out from the copy before: what it was is not kept)
        let lost = match &given {
            V::List(l) => l.items.last().is_some_and(|e| matches!(e, V::Struct(sv) if sv.pieces.iter().any(|p| matches!(p, Piece::Given { val: V::Any, .. })))),
            _ => false,
        };
        let unread: Vec<String> = match &self.ins {
            Some(ins) if lost => ins.unread.iter().filter(|f| !names.contains(*f) && made.has(f)).cloned().collect(),
            _ => Vec::new(),
        };
        names.extend(unread.iter().cloned());
        let mut pieces = Vec::new();
        for p in &made.pieces {
            match p {
                Piece::Lit { lit, skip, env, group, copied } => {
                    let mut s2 = (**skip).clone();
                    s2.extend(names.iter().cloned());
                    pieces.push(Piece::Lit { lit: lit.clone(), skip: Rc::new(s2), env: env.clone(), group: group.clone(), copied: *copied });
                }
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } if names.contains(name.as_str()) => {}
                other => pieces.push(other.clone()),
            }
        }
        for (name, val) in fields.iter() {
            pieces.push(Piece::Given { name: graph_syntax::book::Sym::new(&name), val: val.clone() });
        }
        for name in unread {
            pieces.push(Piece::Given { name: graph_syntax::book::Sym::from(name), val: V::Any });
        }
        let was = StructV::new(pieces, None, &self.made);
        *was.place.borrow_mut() = made.place.borrow().clone();
        if let Some(ins) = self.ins.as_mut() {
            ins.was_given.insert(Rc::as_ptr(&was) as usize, Rc::new(names));
            ins.held.insert(Rc::as_ptr(&was) as usize, Rc::downgrade(&was));
        }
        Ok(Some(V::Struct(was)))
    }
}

/// The old way of saying what a value takes, the set of its `events` (`events: [Click; _]`),
/// refused with the new one (OPEN_QUESTIONS 154): `event` narrowed to `Init` and the kinds.
fn events_list_error(st: &ast::Statement) -> super::Error {
    let item = super::takes::list_set(&st.right).expect("a set of lists");
    let mut parts = Vec::new();
    super::takes::either_parts(item, &mut parts);
    let kinds: Vec<String> = parts
        .iter()
        .map(|p| match &p.kind {
            ast::ExprKind::Binary { op: ast::BinOp::Both, .. } => {
                let t = p.to_string();
                if t.starts_with('(') { t } else { format!("({t})") }
            }
            _ => p.to_string(),
        })
        .collect();
    super::Error::new("E-EVENTS-LIST", st.right.span, "a value says the events it takes by narrowing `event`, not by the set of its `events`")
        .with_because("`events` is the list of what it took; what it takes is the set of `event` without `Init` (book, \"A value that handles events\")")
        .with_help(format!("write `event: Init | {}`", kinds.join(" | ")))
}

/// An expression as written, without the parentheses `Display` puts around a whole operator.
fn plain_text(e: &ast::Expr) -> String {
    let t = e.to_string();
    match (&e.kind, t.strip_prefix('(').and_then(|x| x.strip_suffix(')'))) {
        (ast::ExprKind::Binary { .. }, Some(inner)) => inner.to_string(),
        _ => t,
    }
}
