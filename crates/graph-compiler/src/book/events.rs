//! The event runtime over the evaluator (book, "State"; `DESIGN_EVENTS.md`): Rust creates the
//! app once, then hands it one event at a time, and the app answers with the events it sends
//! to things outside the program.
//!
//! ```ignore
//! let (mut app, first) = App::new(src)?;              // hands `Start` into `start`
//! let out = app.handle("Push: { to: front_door }")?;   // one event, and what it caused
//! let out = app.handle_into("kitchen", "Reading: { value: 25 }")?;   // into an input by name
//! ```
//!
//! What the runtime does is only what the library (`events.graph`) cannot say:
//!
//! - **Inputs** (`inputs.rs`). A list of events nothing narrows, on a thing the program makes,
//!   is that thing's input; one made at a statement is a topic. The runtime gives each every
//!   event sent to it so far, newest first, each with its `place` in the whole run. An input's
//!   name, for a host, is its path: the thing's id (`front_door`, `todos → rows → 3`), or the
//!   topic's statement (`kitchen`); a thing with more than one input names each as the id and
//!   the field (`door → pushes`), and is addressed by the list itself (`to: door.pushes`).
//! - **Where an event goes**: into the input its `to` names (a thing: its input; a list: that
//!   list); with no `to`, into the input of the nearest thing around the piece that sent it
//!   that has an id. A thing with no input is outside the program: what is sent to it is what
//!   `handle` gives back, and the host's answer (`reply`) goes into the input of whoever sent
//!   the request.
//! - **`EventMapping`**: each `EventMapping` reached from the program's statements (in written
//!   order, depth first) whose `heard` gained a member emits its `send`, worked out in the
//!   program just after it (`event`). `heard` is `each`, or what the rate written on the piece
//!   (`quiet`, `at_most`, `in_groups_of`) leaves of it: the library says which.
//! - **`RunDone` and `Start`**: `Start` goes into `start` when the app is made, and a `RunDone`
//!   into `runs` at the end of each run that put an event inside the program.
//! - **A thing one step ago**: each `Recurrence` reached from the statements is, one step ago, as
//!   it was then (`inputs.rs`, `Past`): the runtime keeps its fields as they were at its last
//!   two steps.
//!
//! # A run
//!
//! A handed-in event goes into its input. Then each event not yet handled is handled in turn:
//! every `EventMapping` whose `each` gained it emits its `send`, after everything already there, so all
//! answers to one event come before any answer to those answers. When none is left and some
//! event went inside, a `RunDone` goes into `runs`, and what it causes (the `EventOnChange`s)
//! is a new run, which ends with another `RunDone`. Past the limit for one handed-in
//! event, the run stops with an error naming the event. Places count the events that go
//! inside: `Start` is 0, its run's `RunDone` 1, and so on; an event sent outside takes none.
//!
//! # What a step sees
//!
//! Handling the event at place `k` works the program out with every input as it was just
//! after it: the event before it, everything else as it was then. The program is either kept
//! for the whole run (`vol.rs`: one evaluator, each name that can follow from an input worked
//! out again when an input grows) or compiled again for each event (`App::recompiling`, the
//! oracle the tests compare the kept program with).
//!
//! # Where the pieces are
//!
//! The `EventMapping`s and `Recurrence`s are found by walking the program's values from its
//! statements, in written order, through fields and list members. A statement another
//! statement narrows (`counter: Counter: { id }` narrows `Counter`) is a definition, not a
//! thing, and is not walked; nor is one that names nothing leading to `EventMapping` or
//! `Recurrence`. The walk does not enter a struct whose `id` was made elsewhere (an event, or a
//! thing that lives at its own place and is found there), or a copy of a value it is inside
//! (`history`); it enters an `EventMapping` only through the fields its definition writes (the
//! pieces its rate is made with), never those it is given (`each`, `send`).

use super::eval::{Ev, IdKey, Source, R};
use super::include::Files;
use super::inputs::{given_list, InputId, Inputs, Past};
use super::val::{Piece, StructV, V};
use super::BookProgram;
use crate::value::{Rat, TagDef, Value};
use crate::Error;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

/// How many events one handed-in event may cause before the run stops (`App::set_limit`).
pub const DEFAULT_LIMIT: usize = 500;

/// How many of a `Recurrence`' last steps the runtime keeps its fields for (`history[1]` reads
/// the last).
const PASTS_KEPT: usize = 2;

/// What an `EventMapping`'s `heard` was when it last looked: the place of its newest event, or
/// its length (a list of lists, or an empty one).
#[derive(Clone, Copy, PartialEq)]
enum Heard {
    Newest(usize),
    Len(usize),
}

/// Where an event goes.
#[derive(Clone, PartialEq)]
enum Target {
    /// Into an input or a topic.
    Input(InputId),
    /// To a thing outside the program (one with no input): for the host.
    Outside,
}

/// One event of the run.
#[derive(Clone)]
struct Entry {
    /// Its place among the events that went inside (`None` for one sent outside).
    place: Option<usize>,
    /// The id of the thing around the piece that sent it (`None` for what the host handed
    /// in and what the runtime adds).
    from: Option<Value>,
    /// The input of that thing, where a reply goes.
    reply_to: Option<InputId>,
    /// The event, with its `place` when it went inside, and its `to` when that is a thing.
    event: Data,
    target: Target,
}

/// An event the program sent to a thing outside it, for the host to carry out.
#[derive(Clone)]
pub struct Sent {
    /// The id of who sent it, when it has one: a reply goes back there (`App::reply`).
    pub from: Option<Data>,
    /// The event, with its `to`.
    pub event: Data,
    reply_to: Option<InputId>,
}

impl Sent {
    /// The kind of the event (`Read`, `Patch`).
    pub fn kind(&self) -> String {
        self.event.kind().unwrap_or_default()
    }
    /// A field of the event.
    pub fn field(&self, name: &str) -> Option<&Data> {
        self.event.field(name)
    }
    /// The name of the thing it is addressed to (`files`, `browser`, a client's id).
    pub fn to(&self) -> String {
        match self.event.field("to") {
            Some(d) => address_name(d),
            None => String::new(),
        }
    }
}

fn address_name(d: &Data) -> String {
    match d {
        Data::Struct(_) => d.field("id").map(|i| i.to_string()).unwrap_or_default(),
        other => other.to_string(),
    }
}

/// An event written as the design writes it: `Read: { to: files, path: "a.txt" }` (`to` the
/// name of where it went, when given).
fn event_text(e: &Data, to: Option<String>) -> String {
    let kind = e.kind().unwrap_or_else(|| "?".into());
    let mut parts = Vec::new();
    match (to, e.field("to")) {
        (Some(t), _) => parts.push(format!("to: {t}")),
        (None, Some(t)) => parts.push(format!("to: {}", address_name(t))),
        _ => {}
    }
    if let Data::Struct(fs) = e {
        for (n, x) in fs {
            if n != "id" && n != "to" && n != "place" {
                parts.push(format!("{n}: {x}"));
            }
        }
    }
    if parts.is_empty() {
        kind
    } else {
        format!("{kind}: {{ {} }}", parts.join(", "))
    }
}

impl fmt::Display for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", event_text(&self.event, None))
    }
}

impl fmt::Debug for Sent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// The ids the program made, carried from one compile to the next.
#[derive(Clone, Default)]
struct Ids {
    tags: Vec<Rc<TagDef>>,
    made: HashMap<IdKey, Value>,
}

/// What the runtime knows of the program's inputs, from every program it worked out.
#[derive(Default)]
struct Known {
    /// Each input met, with the set of events it takes, in the order met.
    inputs: Vec<InputId>,
    /// The fields of each thing that are its inputs, as they are met.
    things: HashMap<Value, Vec<String>>,
    /// The things whose every field has been worked out to find their inputs.
    looked: HashSet<Value>,
}

impl Known {
    fn add(&mut self, ins: &Inputs) {
        for (id, _) in &ins.found {
            if !self.inputs.contains(id) {
                self.inputs.push(id.clone());
            }
            if let InputId::Thing(t, f) = id {
                let fs = self.things.entry(t.clone()).or_default();
                if !fs.contains(f) {
                    fs.push(f.clone());
                }
            }
        }
    }

    /// The name a host gives an input: its thing's id (and the field, when the thing has
    /// more than one), or its topic's statement.
    fn name(&self, id: &InputId) -> String {
        match id {
            InputId::Topic(n) => n.clone(),
            InputId::Thing(t, f) => {
                let thing = match t {
                    Value::Tag(d, _) => d.name.clone(),
                    _ => "?".into(),
                };
                // (named by the field too when the thing has more than one input)
                let many = self.things.get(t).is_some_and(|fs| fs.len() > 1)
                    || self.inputs.iter().filter(|i| matches!(i, InputId::Thing(u, _) if u == t)).count() > 1;
                if many {
                    format!("{thing} → {f}")
                } else {
                    thing
                }
            }
        }
    }
}

/// A program running on events: the events so far and what the runtime remembers.
pub struct App {
    source: String,
    dir: Option<PathBuf>,
    files: Files,
    /// The statements other statements narrow: definitions, not things.
    kinds: HashSet<String>,
    /// The statements walked for pieces: neither definitions nor ones that can hold none.
    walked: Option<HashSet<String>>,
    /// The definitions that lead to `EventMapping` or `Recurrence`.
    live_names: HashSet<String>,
    ids: Ids,
    log: Vec<Entry>,
    /// How many events have gone inside (the next place).
    places: usize,
    /// How many members each `EventMapping` had in its `each` when it last looked.
    heard: HashMap<String, Heard>,
    /// What each `Recurrence` the runtime runs was at its last steps: its number of steps, and
    /// its fields as plain data.
    pasts: HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    known: Known,
    limit: usize,
    /// Whether the program is compiled again for each event (the oracle, `App::recompiling`)
    /// rather than kept, its inputs growing in it (`vol.rs`).
    recompile: bool,
    /// The program worked out for the run's first `n` events, and the length up to which it
    /// is the program still (the events after it read by nothing).
    at: Option<(usize, BookProgram)>,
    valid_to: usize,
    /// Whether the pieces have been looked at once (until then, which inputs they read is
    /// not known).
    walked_once: bool,
}

fn sp() -> Span {
    Span::call_site()
}

fn events_error(message: String) -> Error {
    Error::new("E-EVENTS", sp(), message)
}

impl App {
    /// Starts the program written in `source`: it is compiled, and `Start` goes into `start`.
    /// Gives the app and what the program sent at launch.
    pub fn new(source: &str) -> Result<(App, Vec<Sent>), Error> {
        App::with_files(source, None, Files::Read)
    }

    /// `new`, with the program's `include`s read relative to `dir`, from `files`.
    pub fn with_files(source: &str, dir: Option<PathBuf>, files: Files) -> Result<(App, Vec<Sent>), Error> {
        App::start(source, dir, files, false)
    }

    /// `with_files`, the program compiled again for each event with the events so far: the
    /// runtime as first built, which works everything out again each time. What it gives is
    /// what the kept program must give (the tests compare the two); it is slow.
    pub fn recompiling(source: &str, dir: Option<PathBuf>, files: Files) -> Result<(App, Vec<Sent>), Error> {
        App::start(source, dir, files, true)
    }

    fn start(source: &str, dir: Option<PathBuf>, files: Files, recompile: bool) -> Result<(App, Vec<Sent>), Error> {
        let mut app = App {
            source: source.to_string(),
            dir,
            files,
            kinds: HashSet::new(),
            walked: None,
            live_names: HashSet::new(),
            ids: Ids::default(),
            log: Vec::new(),
            places: 0,
            heard: HashMap::new(),
            pasts: HashMap::new(),
            known: Known::default(),
            limit: DEFAULT_LIMIT,
            recompile,
            at: None,
            valid_to: 0,
            walked_once: false,
        };
        // the program with no event yet: whatever does not build is found here
        app.program_at(0)?;
        let out = app.hand_in("Start", &[], Some(Target::Input(InputId::Topic("start".into()))))?;
        Ok((app, out))
    }

    /// The most events one handed-in event may cause.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Hands in one event, written as the program would write it (`Push: { to: front_door }`,
    /// read where the program's names are), and handles everything it causes. Gives the events
    /// sent to things outside the program, in the order sent.
    pub fn handle(&mut self, event: &str) -> Result<Vec<Sent>, Error> {
        self.hand_in(event, &[], None)
    }

    /// Hands `event` into the input named `input` (`inputs`): `kitchen`, `front_door`,
    /// `todos → rows → 3`.
    pub fn handle_into(&mut self, input: &str, event: &str) -> Result<Vec<Sent>, Error> {
        self.program_now()?;
        // (the inputs met while values were read since the last step)
        if let Some(ins) = &self.at.as_ref().unwrap().1.ev.borrow().ins {
            self.known.add(ins);
        }
        let found = self.known.inputs.iter().find(|i| self.known.name(i) == input).cloned();
        let id = match found {
            Some(id) => id,
            // a path to a thing or a list, read as the program reads one (`todos.rows.at[3]`)
            None => {
                let p = &self.at.as_ref().unwrap().1;
                let h = p.eval_expr(input, &[])?;
                let known = &mut self.known;
                let t = p.request(|ev| address_target(ev, h.0.clone(), known, input))?;
                match t {
                    Target::Input(id) => id,
                    Target::Outside => return Err(events_error(format!("`{input}` is no input of the program: it is a thing with no list of events nothing narrows"))),
                }
            }
        };
        self.hand_in(event, &[], Some(Target::Input(id)))
    }

    /// The inputs the program has shown so far, by the names `handle_into` takes.
    pub fn inputs(&mut self) -> Vec<String> {
        if let Some((_, p)) = &self.at {
            if let Some(ins) = &p.ev.borrow().ins {
                self.known.add(ins);
            }
        }
        self.known.inputs.iter().map(|i| self.known.name(i)).collect()
    }

    /// The inputs the program has shown so far (`inputs`), each with the kinds of event it
    /// takes, by their names (`Increment`); `None` for an input that takes any event
    /// (`[Event; _]`).
    pub fn input_kinds(&mut self) -> Result<Vec<(String, Option<Vec<String>>)>, Error> {
        self.program_now()?;
        let names = self.inputs();
        let p = &self.at.as_ref().unwrap().1;
        let found: Vec<(InputId, V)> = match &p.ev.borrow().ins {
            Some(ins) => ins.found.clone(),
            None => Vec::new(),
        };
        let mut out = Vec::new();
        for (name, id) in names.into_iter().zip(self.known.inputs.clone()) {
            let member = found.iter().find(|(i, _)| *i == id).map(|(_, m)| m.clone());
            let kinds = match member {
                Some(m) => p.request(|ev| kinds_of(ev, &m))?,
                None => None,
            };
            out.push((name, kinds));
        }
        Ok(out)
    }

    /// Hands in the answer to an event the program sent (`sent`): `event` goes into the input
    /// of whoever sent it, and reads the request as `request` (`ReadCompleted: { request,
    /// contents: "…" }`).
    pub fn reply(&mut self, sent: &Sent, event: &str) -> Result<Vec<Sent>, Error> {
        let Some(to) = sent.reply_to.clone() else {
            return Err(events_error(format!("`{sent}` was sent by nothing with an input, so nothing can be answered")));
        };
        self.hand_in(event, &[("request", sent.event.clone())], Some(Target::Input(to)))
    }

    /// The value of an expression read where the program's names are (`counter.count`,
    /// `front_door.history[1].state`), after every event so far, written as the language
    /// writes it.
    pub fn show(&mut self, path: &str) -> Result<String, Error> {
        self.program_now()?;
        let p = &self.at.as_ref().unwrap().1;
        let h = p.eval_expr(path, &[])?;
        p.literal(&h)
    }

    /// The program after every event so far: read its values with `book::data`.
    pub fn program(&mut self) -> Result<&BookProgram, Error> {
        self.program_now()?;
        Ok(&self.at.as_ref().unwrap().1)
    }

    /// A value an event carried (`Data`), as a value of the program after every event so far.
    pub fn value_of(&mut self, d: &Data) -> Result<super::data::Handle, Error> {
        self.program_now()?;
        let p = &self.at.as_ref().unwrap().1;
        p.request(|ev| Ok(super::data::Handle(value_of_data(ev, d))))
    }

    /// The run: each event, in order, as `from → event` (`host` for what the host handed in
    /// and what the runtime adds), with where it went.
    pub fn log(&self) -> Vec<String> {
        self.log
            .iter()
            .map(|e| {
                let from = match &e.from {
                    Some(Value::Tag(t, _)) => t.name.clone(),
                    _ => "host".to_string(),
                };
                let to = match &e.target {
                    Target::Input(i) => Some(self.known.name(i)),
                    Target::Outside => None,
                };
                format!("{from} → {}", event_text(&e.event, to))
            })
            .collect()
    }

    /// How many events are in the run.
    pub fn log_len(&self) -> usize {
        self.log.len()
    }

    // ------------------------------------------------------------------ a run

    /// Hands in `event` (with the names `given` bound), to `target` or where its `to` says.
    fn hand_in(&mut self, event: &str, given: &[(&str, Data)], target: Option<Target>) -> Result<Vec<Sent>, Error> {
        self.program_now()?;
        let entry = {
            let p = &self.at.as_ref().unwrap().1;
            let bound: Vec<(String, super::data::Handle)> = p.request(|ev| {
                Ok(given.iter().map(|(name, d)| (name.to_string(), super::data::Handle(value_of_data(ev, d)))).collect())
            })?;
            let refs: Vec<(&str, &super::data::Handle)> = bound.iter().map(|(n, h)| (n.as_str(), h)).collect();
            let h = p.eval_expr(event, &refs)?;
            let known = &mut self.known;
            p.request(|ev| {
                let r = entry_of(ev, h.0.clone(), None, target.clone(), known, &format!("`{event}`"));
                if let Some(ins) = &ev.ins {
                    known.add(ins);
                }
                r
            })?
        };
        let start = self.log.len();
        self.push(entry);
        let mut k = start;
        let mut run_from = start;
        loop {
            while k < self.log.len() {
                if self.log.len() - start > self.limit {
                    return Err(self.too_many(start, event));
                }
                self.step(k)?;
                k += 1;
            }
            // a run that put an event inside ends with a `RunDone`, which starts another
            // when it causes anything
            if !self.log[run_from..].iter().any(|e| matches!(e.target, Target::Input(_))) {
                break;
            }
            let done = self.runtime_event("RunDone", "runs")?;
            self.push(done);
            run_from = self.log.len();
            self.step(k)?;
            k += 1;
            if self.log.len() == run_from {
                break;
            }
        }
        if !self.recompile {
            if let Some((_, p)) = &self.at {
                let mut ev = p.ev.borrow_mut();
                ev.vol_let_go();
                // what the runtime holds of the program's values: what it gave the inputs
                let roots: Vec<V> = ev.ins.as_ref().map(|i| i.given.values().cloned().collect()).unwrap_or_default();
                ev.vol_collect(&roots);
            }
        }
        Ok(self.log[start..]
            .iter()
            .filter(|e| e.target == Target::Outside)
            .map(|e| Sent {
                from: e.from.clone().map(Data::Id),
                event: e.event.clone(),
                reply_to: e.reply_to.clone(),
            })
            .collect())
    }

    /// Appends an event to the run, giving it its place when it goes inside.
    fn push(&mut self, mut e: Entry) {
        if matches!(e.target, Target::Input(_)) {
            e.place = Some(self.places);
            if let Data::Struct(fs) = &mut e.event {
                fs.retain(|(n, _)| n != "place");
                fs.push(("place".into(), Data::Num(Rat::from_integer(self.places.into()))));
            }
            self.places += 1;
        }
        self.log.push(e);
    }

    /// The event the runtime adds (`RunDone`, `Start`): the library's kind, into the
    /// library's topic.
    fn runtime_event(&mut self, kind: &str, topic: &str) -> R<Entry> {
        let n = self.log.len();
        self.program_at(n)?;
        let p = &self.at.as_ref().unwrap().1;
        let h = p.eval_expr(kind, &[])?;
        let event = p.request(|ev| data_of(ev, h.0.clone(), 0))?;
        Ok(Entry { place: None, from: None, reply_to: None, event, target: Target::Input(InputId::Topic(topic.into())) })
    }

    fn too_many(&self, start: usize, what: &str) -> Error {
        let last: Vec<String> = self.log[self.log.len().saturating_sub(3)..].iter().map(|e| event_text(&e.event, None)).collect();
        Error::new(
            "E-EVENTS-LIMIT",
            sp(),
            format!(
                "the event handed in as `{what}` caused more than {} events: a cascade that does not end (the last were {})",
                self.limit,
                last.join(", ")
            ),
        )
        .with_because(format!("{} events were added to the run for it", self.log.len() - start))
        .with_help("an event that answers itself, or two things that answer each other, without a case that sends nothing")
    }

    /// Whether anything can read the input `t`: one the program has met.
    fn read(&self, t: &Target) -> bool {
        match t {
            Target::Outside => false,
            Target::Input(i) => self.known.inputs.contains(i),
        }
    }

    /// Handles the event at `k`: each `EventMapping` whose `each` gained a member emits its `send`,
    /// added to the run after everything already there; each `Recurrence` that took a step keeps
    /// its fields as they are now.
    fn step(&mut self, k: usize) -> R<()> {
        // an event no input the program has met takes, or one sent outside, changes nothing:
        // the program after it is the one before it
        if self.walked_once && self.valid_to == k && !self.read(&self.log[k].target) {
            self.valid_to = k + 1;
            return Ok(());
        }
        self.program_at(k + 1)?;
        let (p_len, p) = self.at.take().unwrap();
        let place = self.log[k].place;
        let mut st = Stepping {
            heard: std::mem::take(&mut self.heard),
            pasts: std::mem::take(&mut self.pasts),
            known: std::mem::take(&mut self.known),
        };
        let (walked, live_names) = (self.walked.as_ref().unwrap(), &self.live_names);
        let r = p.request(|ev| st.run(ev, walked, live_names, place));
        self.at = Some((p_len, p));
        self.heard = st.heard;
        self.pasts = st.pasts;
        self.known = st.known;
        self.walked_once = true;
        for e in r? {
            self.push(e);
        }
        Ok(())
    }

    // ------------------------------------------------------------------ the program at a length

    /// The program with every event so far in its inputs, even those nothing had read when
    /// they went in (a host reading a topic, `runs`, then).
    fn program_now(&mut self) -> R<()> {
        let n = self.log.len();
        if let Some((m, _)) = &self.at {
            if *m < n {
                self.valid_to = *m;
            }
        }
        self.program_at(n)
    }

    /// The program with the run's first `n` events in its inputs.
    fn program_at(&mut self, n: usize) -> R<()> {
        // the program worked out for `m` events is the one for `n` when nothing reads the
        // events between (`step`)
        if matches!(&self.at, Some((m, _)) if *m <= n && n <= self.valid_to) {
            return Ok(());
        }
        if !self.recompile {
            if let Some((m, p)) = &mut self.at {
                if *m > n {
                    return Err(events_error("the run is never given shorter than it was".into()));
                }
                // the kept program, its inputs grown: a new round (`vol.rs`)
                let new = &self.log[*m..n];
                p.request(|ev| {
                    for e in new {
                        let Target::Input(id) = &e.target else { continue };
                        let v = value_of_data(ev, &e.event);
                        let ins = ev.ins.as_mut().unwrap();
                        let mut items = match ins.given.get(id) {
                            Some(V::List(l)) => l.items.clone(),
                            _ => Vec::new(),
                        };
                        items.insert(0, v);
                        ins.give(id.clone(), given_list(items));
                    }
                    if let Some(ins) = ev.ins.as_mut() {
                        ins.pasts.clear();
                        ins.past_places.clear();
                    }
                    ev.vol_new_round();
                    Ok(())
                })?;
                *m = n;
                self.valid_to = n;
                return Ok(());
            }
        }
        // the ids the program made since it was compiled are kept for the next compile
        if let Some((_, p)) = self.at.take() {
            let ev = p.ev.borrow();
            self.ids = Ids { tags: ev.cx.tags.clone(), made: ev.made_tags.clone() };
        }
        let program = ast::parse_program_str(&self.source)?;
        let ids = self.ids.clone();
        let log: Vec<Entry> = self.log[..n].to_vec();
        // the program was checked with no event (`App::new`): later, only the values that
        // follow from the inputs change, worked out as they are read
        let checks = if n == 0 { super::Checks::All } else { super::Checks::None };
        let kept = !self.recompile;
        let mut found = None;
        let mut bp = super::externs::compile_with_externs_then(program, self.dir.as_deref(), self.files, false, checks, |ev| {
            if !ids.tags.is_empty() {
                if ev.cx.tags.len() > 2 || !ev.made_tags.is_empty() {
                    return Err(events_error("the program made ids before its inputs were given".into()));
                }
                ev.cx.tags = ids.tags;
                ev.made_tags = ids.made;
            }
            let (kinds, walked, live_names) = program_kinds(ev);
            let mut ins = Inputs::new(kinds.clone());
            let mut lists: HashMap<InputId, Vec<V>> = HashMap::new();
            let mut order = Vec::new();
            for e in log.iter().rev() {
                let Target::Input(id) = &e.target else { continue };
                let v = value_of_data(ev, &e.event);
                if !lists.contains_key(id) {
                    order.push(id.clone());
                }
                lists.entry(id.clone()).or_default().push(v);
            }
            for id in order {
                let items = lists.remove(&id).unwrap();
                ins.give(id, given_list(items));
            }
            ev.ins = Some(Box::new(ins));
            if kept {
                ev.vol_start();
            }
            found = Some((kinds, walked, live_names));
            Ok(())
        })?;
        if let Some((kinds, walked, live_names)) = found {
            self.kinds = kinds;
            self.walked = Some(walked);
            self.live_names = live_names;
        }
        bp.source = self.source.clone();
        if let Some(ins) = &bp.ev.borrow().ins {
            self.known.add(ins);
        }
        self.at = Some((n, bp));
        self.valid_to = n;
        Ok(())
    }
}

/// What one step works with: what the runtime remembers, lent for the step.
struct Stepping {
    heard: HashMap<String, Heard>,
    pasts: HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    known: Known,
}

impl Stepping {
    /// The step of the event at `place` (`None`: one the runtime handed in that went
    /// outside), in the program just after it: the `EventMapping`s that answer, and the
    /// `Recurrence`s that keep their fields. Gives the events sent.
    fn run(&mut self, ev: &mut Ev, walked: &HashSet<String>, live_names: &HashSet<String>, place: Option<usize>) -> R<Vec<Entry>> {
        let (ons, series) = walk(ev, walked, live_names, &self.pasts)?;
        let mut sent = Vec::new();
        for on in &ons {
            // the list whose new members it answers: `each`, or what its rate leaves of it
            let each = one_field(ev, &on.value, "heard")?;
            // a list of events has gained one when its newest is another (read alone: the
            // length of a list a rate leaves may need all of it worked out); any other list
            // (groups) when it is longer
            let newest = ev.newest_place(&each)?;
            let now = match newest {
                Some(p) => Heard::Newest(p),
                None => Heard::Len(list_len(ev, &each)?),
            };
            let gained = match self.heard.insert(on.key.clone(), now) {
                Some(Heard::Newest(b)) => newest != Some(b),
                Some(Heard::Len(b)) => match now {
                    Heard::Len(n) => n > b,
                    Heard::Newest(_) => true,
                },
                // an `EventMapping` first met answers its newest only when that is this event: what
                // came before it was there is not answered
                None => place.is_some() && newest == place,
            };
            if !gained {
                continue;
            }
            let send = one_field(ev, &on.value, "send")?;
            let send = ev.need(send, sp())?;
            if let V::Val(t) = &send {
                if ev.library_tag("None").is_some_and(|n| super::ops::same_value(t, &n)) {
                    continue;
                }
            }
            let e = entry_of(ev, send, on.thing.clone(), None, &mut self.known, &format!("`{}`'s `send`", on.key))?;
            sent.push(e);
        }
        if let Some(ins) = &ev.ins {
            self.known.add(ins);
        }
        // each `Recurrence` that took a step (or was met first) keeps its fields as they are now
        for s in &series {
            let steps = one_field(ev, &s.value, "steps")?;
            let len = list_len(ev, &steps)?;
            let newest = if len > 0 { ev.newest_place(&steps)? } else { None };
            let kept = self.pasts.entry(s.key.clone()).or_default();
            if kept.last().is_some_and(|(l, n, _)| *l == len && *n == newest) {
                continue;
            }
            let fields = past_fields(ev, &s.value)?;
            let kept = self.pasts.get_mut(&s.key).unwrap();
            kept.push((len, newest, Rc::new(fields)));
            if kept.len() > PASTS_KEPT {
                kept.remove(0);
            }
        }
        Ok(sent)
    }
}

/// The fields of a `Recurrence` as it is now, as plain data, for its value one step later
/// (`inputs.rs`, `Past`): every field but those the library's `Recurrence` writes (its steps and
/// its history) and the pieces it holds (`EventMapping`s), each worked out; one that cannot be kept as
/// data is left out (it is worked out again where it is read).
fn past_fields(ev: &mut Ev, v: &V) -> R<Vec<(String, Data)>> {
    let V::Struct(sv) = v else { return Ok(Vec::new()) };
    let own = library_written(ev, "Recurrence");
    let on = library_literal(ev, "EventMapping");
    let mut out = Vec::new();
    for f in field_order(sv) {
        if own.contains(&f) {
            continue;
        }
        let Ok(x) = one_field(ev, v, &f) else { continue };
        if let Some(d) = plain(ev, x, on, &own, 0)? {
            out.push((f, d));
        }
    }
    Ok(out)
}

/// `v` as plain data, as `data_of` makes it, but without the pieces it holds and the fields a
/// `Recurrence` writes; `None` when it cannot be kept so.
fn plain(ev: &mut Ev, v: V, on: Option<usize>, own: &HashSet<String>, depth: usize) -> R<Option<Data>> {
    if depth > 16 {
        return Ok(None);
    }
    let v = match v {
        V::Struct(_) => v,
        other => match ev.need(other, sp()) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        },
    };
    // a list the runtime gives is kept by where it is: not copied into what is kept
    if ev.ins.as_ref().is_some_and(|i| i.input_of(&v).is_some()) {
        return Ok(None);
    }
    Ok(match &v {
        V::Struct(sv) => {
            if made_with(sv, on) {
                return Ok(None);
            }
            let series = made_with(sv, library_literal(ev, "Recurrence"));
            let mut fs = Vec::new();
            for f in field_order(sv) {
                if series && own.contains(&f) {
                    continue;
                }
                let Ok(x) = one_field(ev, &v, &f) else { continue };
                if f == "to" {
                    if let Ok(d) = address_of(ev, x.clone(), depth) {
                        fs.push((f, d));
                        continue;
                    }
                }
                if let Some(d) = plain(ev, x, on, own, depth + 1)? {
                    fs.push((f, d));
                }
            }
            Some(Data::Struct(fs))
        }
        _ => data_of(ev, v, depth).ok(),
    })
}

/// The field `f` of the struct `v`, worked out alone: reading a field through `get_field`
/// works every field of the struct out first, to see it is not empty (a `Recurrence`' whole
/// `history`, each member with every field), which a step needs none of.
fn one_field(ev: &mut Ev, v: &V, f: &str) -> R<V> {
    match v {
        V::Struct(sv) => ev.field(sv, f, sp()),
        other => ev.get_field(other.clone(), f, sp()),
    }
}

/// The kinds of event a set of events holds (an input's members): each the name of its id;
/// `None` when it holds events of any kind (an `id` that is no one id).
fn kinds_of(ev: &mut Ev, member: &V) -> R<Option<Vec<String>>> {
    let alts: Vec<V> = match member {
        V::Union(xs) => xs.iter().cloned().collect(),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for a in alts {
        let id = one_field(ev, &a, "id")?;
        match ev.need(id, sp())? {
            V::Val(Value::Tag(d, _)) => {
                if !out.contains(&d.name) {
                    out.push(d.name.clone());
                }
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// The fields the library's definition `name` writes.
fn library_written(ev: &Ev, name: &str) -> HashSet<String> {
    let Some(key) = library_literal(ev, name) else { return HashSet::new() };
    ev.lits.get(&key).map(|l| l.written.iter().cloned().collect()).unwrap_or_default()
}

/// The statements that are definitions (`kinds`), the statements walked for pieces, and the
/// definitions that lead to `EventMapping` or `Recurrence`.
fn program_kinds(ev: &Ev) -> (HashSet<String>, HashSet<String>, HashSet<String>) {
    let mut kinds = HashSet::new();
    for d in &ev.defs[..ev.n_user] {
        for s in &d.sources {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            narrowed_in(st, &mut kinds);
        }
        // a statement of an included file that makes no id is a definition the file offers
        // (`html.graph`'s `BrowserPage`, unused by this program), not a thing
        if d.scope != 0
            && !d.sources.iter().any(|s| {
                let (Source::Stmt(st) | Source::Pat(st)) = s;
                makes_id(st)
            })
        {
            kinds.insert(d.name.clone());
        }
    }
    let (never, live) = never_live(ev);
    let mut walked: HashSet<String> = ev.defs[..ev.n_user].iter().map(|d| d.name.clone()).collect();
    walked.retain(|n| !kinds.contains(n) && !never.contains(n));
    (kinds, walked, live)
}

/// A value carried by an event, as plain data: what the log keeps between compiles.
#[derive(Clone)]
pub enum Data {
    Num(Rat),
    F64(f64),
    F32(f32),
    Text(Rc<str>),
    /// An id (a thing's, a kind's, or one of the library's: `None`, `true`).
    Id(Value),
    List(Vec<Data>),
    /// A struct's fields, in the order written.
    Struct(Vec<(String, Data)>),
}

impl PartialEq for Data {
    fn eq(&self, o: &Data) -> bool {
        match (self, o) {
            (Data::Num(a), Data::Num(b)) => a == b,
            (Data::F64(a), Data::F64(b)) => a.to_bits() == b.to_bits(),
            (Data::F32(a), Data::F32(b)) => a.to_bits() == b.to_bits(),
            (Data::Text(a), Data::Text(b)) => a == b,
            (Data::Id(a), Data::Id(b)) => a == b,
            (Data::List(a), Data::List(b)) => a == b,
            (Data::Struct(a), Data::Struct(b)) => {
                // two structs with the same fields are one value, whatever order they were written in
                a.len() == b.len() && a.iter().all(|(n, x)| b.iter().any(|(m, y)| n == m && x == y))
            }
            _ => false,
        }
    }
}

impl Data {
    /// The field `name` of a struct.
    pub fn field(&self, name: &str) -> Option<&Data> {
        match self {
            Data::Struct(fs) => fs.iter().find(|(n, _)| n == name).map(|(_, v)| v),
            _ => None,
        }
    }
    /// The name an id is shown by (`front_door`, `shopping → rows → 0`, `Read`).
    pub fn id_name(&self) -> Option<String> {
        match self {
            Data::Id(Value::Tag(t, _)) => Some(t.name.clone()),
            _ => None,
        }
    }
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Data::Text(s) => Some(s),
            _ => None,
        }
    }
    /// The kind of an event: the name its `id` is shown by.
    pub fn kind(&self) -> Option<String> {
        self.field("id").and_then(Data::id_name)
    }
}

impl fmt::Display for Data {
    /// As the language shows it, each id by its name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Data::Num(r) => write!(f, "{}", super::show::fmt_rat(r)),
            Data::F64(x) => write!(f, "{}", super::show::fmt_value(&Value::F64(*x))),
            Data::F32(x) => write!(f, "{}", super::show::fmt_value(&Value::F32(*x))),
            Data::Text(s) => write!(f, "{s:?}"),
            Data::Id(Value::Tag(t, _)) => write!(f, "{}", t.name),
            Data::Id(_) => write!(f, "?"),
            Data::List(xs) => {
                write!(f, "[")?;
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{x}")?;
                }
                write!(f, "]")
            }
            Data::Struct(fs) => {
                if fs.is_empty() {
                    return write!(f, "{{}}");
                }
                write!(f, "{{ ")?;
                for (i, (n, x)) in fs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{n}: {x}")?;
                }
                write!(f, " }}")
            }
        }
    }
}


/// Plain data as a value.
fn value_of_data(ev: &mut Ev, d: &Data) -> V {
    match d {
        Data::Num(r) => V::Val(Value::Num(r.clone())),
        Data::F64(x) => V::Val(Value::F64(*x)),
        Data::F32(x) => V::Val(Value::F32(*x)),
        Data::Text(t) => V::Val(Value::Str(t.clone())),
        Data::Id(v) => V::Val(v.clone()),
        Data::List(xs) => {
            let items = xs.iter().map(|x| value_of_data(ev, x)).collect();
            V::List(Rc::new(super::val::ListV { items, tail: None }))
        }
        Data::Struct(fs) => {
            let fields = fs.iter().map(|(n, x)| (n.clone(), value_of_data(ev, x))).collect();
            struct_of(ev, fields)
        }
    }
}

/// A struct of given fields, a value of the program as one written in it is (in the library's
/// `Sound`, so it has the fields every value has: `repr`, `eq`, …).
fn struct_of(ev: &mut Ev, fields: Vec<(String, V)>) -> V {
    let mut pieces: Vec<Piece> = fields.into_iter().map(|(name, val)| Piece::Given { name, val }).collect();
    if let Ok(Some(sound)) = ev.module_rule() {
        for p in &sound.pieces {
            if let Piece::Rule(r) = p {
                pieces.push(Piece::Rule(r.clone()));
            }
        }
    }
    V::Struct(StructV::new(pieces, None, &ev.made))
}

/// The number `n`, as a value.
fn num(n: usize) -> V {
    V::Val(Value::Num(Rat::from_integer(n.into())))
}

/// How many members a list has.
fn list_len(ev: &mut Ev, v: &V) -> R<usize> {
    let len = ev.get_field(v.clone(), "len", sp())?;
    let len = ev.need(len, sp())?;
    match &len {
        V::Val(Value::Num(n)) if n.is_integer() => Ok(n.to_integer().try_into().unwrap_or(0)),
        _ => Err(events_error("a list of events whose length is not known".into())),
    }
}

/// The inputs of the thing `v` (a struct with an id of its own): the fields of it the runtime
/// gives (`inputs.rs`), found by working out each of its fields the first time it is met.
fn thing_inputs(ev: &mut Ev, id: &Value, v: &V, known: &mut Known) -> Vec<String> {
    // (each field worked out once: what a thing's inputs are does not change)
    if !known.looked.contains(id) {
        if let V::Struct(sv) = v {
            for f in field_order(sv) {
                if f != "id" {
                    let _ = one_field(ev, v, &f);
                }
            }
            known.looked.insert(id.clone());
        }
    }
    if let Some(ins) = &ev.ins {
        known.add(ins);
    }
    known.things.get(id).cloned().unwrap_or_default()
}

/// The input a thing `v` with the id `id` takes events in: its one input; `Outside` when it
/// has none (a thing outside the program: `files`, a client, a pager).
fn thing_target(ev: &mut Ev, id: &Value, v: &V, known: &mut Known, what: &str) -> R<Target> {
    let fs = thing_inputs(ev, id, v, known);
    match fs.as_slice() {
        [] => Ok(Target::Outside),
        [f] => Ok(Target::Input(InputId::Thing(id.clone(), f.clone()))),
        many => {
            let name = match id {
                Value::Tag(d, _) => d.name.clone(),
                _ => "?".into(),
            };
            let lists: Vec<String> = many.iter().map(|f| format!("`{name}.{f}`")).collect();
            Err(Error::new(
                "E-EVENTS-TWO-INPUTS",
                sp(),
                format!("{what} is sent to `{name}`, which has {} lists of events nothing narrows ({}): which of them is not said", many.len(), lists.join(", ")),
            )
            .with_because("a thing's input is a list of events nothing narrows; sent to the thing, an event goes into its one input")
            .with_help(format!("send it to the list itself: `to: {name}.{}`", many[0])))
        }
    }
}

/// Where an address sends an event: a list the runtime gives (a topic, an input), or a
/// thing (its input, or outside).
fn address_target(ev: &mut Ev, v: V, known: &mut Known, what: &str) -> R<Target> {
    let v = match v {
        V::Struct(_) => v,
        other => ev.need(other, sp())?,
    };
    if let Some(id) = ev.ins.as_ref().and_then(|i| i.input_of(&v)).cloned() {
        return Ok(Target::Input(id));
    }
    if let V::Struct(sv) = &v {
        if sv.has("id") {
            let id = one_field(ev, &v, "id")?;
            if let V::Val(t @ Value::Tag(..)) = ev.need(id, sp())? {
                return thing_target(ev, &t, &v, known, what);
            }
        }
    }
    if let V::Val(t @ Value::Tag(..)) = &v {
        // an id alone (a thing the host made): outside, unless it is a thing the runtime met
        if let Some(fs) = known.things.get(t) {
            if let [f] = fs.as_slice() {
                return Ok(Target::Input(InputId::Thing(t.clone(), f.clone())));
            }
        }
        return Ok(Target::Outside);
    }
    Err(events_error(format!("{what} has a `to` that is no address: a thing, or a list of events nothing narrows")))
}

/// The event `v`, sent by the thing `from` (its id and value) or handed in, as an event of the
/// run: where it goes (`target`, else its `to`, else `from`'s input), checked against what
/// that input takes.
fn entry_of(ev: &mut Ev, v: V, from: Option<(Value, V)>, target: Option<Target>, known: &mut Known, what: &str) -> R<Entry> {
    let v = match v {
        V::Struct(_) => v,
        other => ev.need(other, sp())?,
    };
    let V::Struct(sv) = &v else {
        return Err(events_error(format!("{what} sends something that is not an event: an event is a struct with the id of its kind (`Increment: {{ id }}`)")));
    };
    if !sv.has("id") {
        return Err(events_error(format!("{what} sends a struct with no `id`: an event carries the id of its kind (`Increment: {{ id }}`)")));
    }
    let mut event = data_of(ev, v.clone(), 0)?;
    let reply_to = match &from {
        Some((id, thing)) => match thing_target(ev, id, thing, known, what) {
            Ok(Target::Input(i)) => Some(i),
            _ => None,
        },
        None => None,
    };
    let target = match target {
        Some(t) => t,
        None if sv.has("to") => {
            let to = ev.get_field(v.clone(), "to", sp())?;
            address_target(ev, to, known, what)?
        }
        // no `to`: into the input of the nearest thing around the piece that sent it
        None => match (&from, &reply_to) {
            (Some(_), Some(i)) => Target::Input(i.clone()),
            (Some((id, _)), None) => {
                return Err(events_error(format!(
                    "{what} sends `{}` with no `to`, which goes into the input of the nearest thing around it, and `{}` has none (a list of events nothing narrows)",
                    event_text(&event, None),
                    Data::Id(id.clone())
                )))
            }
            (None, _) => {
                return Err(events_error(format!(
                    "{what} sends `{}` with no `to`, which goes into the input of the nearest thing around it, and nothing around it has an id: give the event a `to`",
                    event_text(&event, None)
                )))
            }
        },
    };
    // an event that went into a list keeps no `to` naming the list (the list holds it)
    if let (Target::Input(_), Data::Struct(fs)) = (&target, &mut event) {
        fs.retain(|(n, d)| n != "to" || matches!(d, Data::Struct(_)));
    }
    // what the input takes: an event outside its set is refused
    if let Target::Input(i) = &target {
        let takes = ev.ins.as_ref().and_then(|ins| ins.takes(i)).cloned();
        if let Some(set) = takes {
            if matches!(ev.condition_fit(&v, &set, sp())?, super::val::Fit::No) {
                let shown = ev.set_text(&set, 0);
                return Err(Error::new(
                    "E-EVENTS-REFUSED",
                    sp(),
                    format!("{what} sends `{}` into `{}`, which takes `{shown}`", event_text(&event, None), known.name(i)),
                )
                .with_because("an input is a list of the events its set says; an event outside it does not fit")
                .with_help("widen the input's set (`[OnClick | Increment; _]`), or send the event elsewhere"));
            }
        }
    }
    Ok(Entry { place: None, from: from.map(|(id, _)| id), reply_to, event, target })
}

/// The value as plain data: every field worked out. A field `to` that holds a thing is kept as
/// its address (`{ id }`): an address is all an event needs of where it goes.
fn data_of(ev: &mut Ev, v: V, depth: usize) -> R<Data> {
    if depth > 64 {
        return Err(events_error("an event holds a value too deep to keep".into()));
    }
    let v = match v {
        V::Struct(_) => v,
        other => ev.need(other, sp())?,
    };
    Ok(match &v {
        V::Val(Value::Num(r)) => Data::Num(r.clone()),
        V::Val(Value::F64(f)) => Data::F64(*f),
        V::Val(Value::F32(f)) => Data::F32(*f),
        V::Val(Value::Str(s)) => Data::Text(s.clone()),
        V::Val(t @ Value::Tag(..)) => Data::Id(t.clone()),
        // a thing inside an event (`conn`, `room`) is kept as its address: which thing, not
        // what it holds now
        V::Struct(_) if depth > 0 && thing_id(ev, &v).is_some() => {
            Data::Struct(vec![("id".into(), Data::Id(thing_id(ev, &v).unwrap()))])
        }
        V::Struct(sv) => {
            let mut fs = Vec::new();
            for f in field_order(sv) {
                let x = ev.get_field(v.clone(), &f, sp())?;
                // a `to` naming a list the runtime gives is where the event goes, not data
                if f == "to" && ev.ins.as_ref().is_some_and(|i| i.input_of(&x).is_some()) {
                    continue;
                }
                let d = if f == "to" { address_of(ev, x, depth) } else { data_of(ev, x, depth + 1) };
                match d {
                    Ok(d) => fs.push((f, d)),
                    // a field nothing gave (an element's attribute not written): it is not
                    // part of what the value says, and is left out of its data
                    Err(e) if e.code == "E-EVENTS-UNKNOWN" && f != "to" => {}
                    Err(e) => return Err(e),
                }
            }
            Data::Struct(fs)
        }
        V::List(_) | V::Gen(..) => {
            let n = list_len(ev, &v)?;
            let mut xs = Vec::with_capacity(n);
            for i in 0..n {
                let x = ev.index(v.clone(), num(i), sp())?;
                xs.push(data_of(ev, x, depth + 1)?);
            }
            Data::List(xs)
        }
        other => {
            let shown = ev.set_text(other, 0);
            return Err(Error::new(
                "E-EVENTS-UNKNOWN",
                sp(),
                format!("an event holds a value not known yet (`{shown}`): an event is plain data"),
            ));
        }
    })
}

/// The id of `v` when it is a thing: a struct whose `id` was made under a statement no other
/// statement narrows (`inputs.rs`).
fn thing_id(ev: &mut Ev, v: &V) -> Option<Value> {
    let V::Struct(sv) = v else { return None };
    if !sv.has("id") {
        return None;
    }
    let id = one_field(ev, v, "id").and_then(|x| ev.need(x, sp())).ok()?;
    let V::Val(t @ Value::Tag(..)) = id else { return None };
    let kinds = &ev.ins.as_ref()?.kinds;
    (!kinds.contains(&id_root(&t))).then_some(t)
}

/// An address: a thing kept as `{ id }`, an id as it is.
fn address_of(ev: &mut Ev, v: V, depth: usize) -> R<Data> {
    if let V::Struct(sv) = &v {
        if sv.has("id") {
            let id = one_field(ev, &v, "id")?;
            let id = ev.need(id, sp())?;
            if let V::Val(t @ Value::Tag(..)) = id {
                return Ok(Data::Struct(vec![("id".into(), Data::Id(t))]));
            }
        }
    }
    data_of(ev, v, depth + 1)
}

/// A struct's fields in the order its pieces write them.
fn field_order(sv: &StructV) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let all = sv.fields();
    for p in &sv.pieces {
        match p {
            Piece::Lit { lit, skip, .. } => {
                for st in &lit.stmts {
                    if let ast::Left::Pattern(pat) = &st.left {
                        for n in pat.names() {
                            if !skip.contains(&n.name) && all.contains(&n.name) && !out.contains(&n.name) {
                                out.push(n.name.clone());
                            }
                        }
                    }
                }
            }
            Piece::Given { name, .. } | Piece::Provided { name, .. } => {
                if all.contains(name) && !out.contains(name) {
                    out.push(name.clone());
                }
            }
            Piece::Rule(_) => {}
        }
    }
    for f in all {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// The program's statements that can hold no piece, whatever the events: those whose
/// definitions name nothing that leads, through the definitions it names, to `EventMapping` or
/// `Recurrence`. A piece is reached only through a name, so a statement none of whose names leads
/// there holds none. A name is counted as it is used (`vol.rs`, `names_leading_to`): one a
/// definition's own braces, arms or `for`s make is not a mention (a field of a struct it
/// narrows still is: counting it only walks more). With the definitions that do lead there.
fn never_live(ev: &Ev) -> (HashSet<String>, HashSet<String>) {
    let mut refs: HashMap<String, HashSet<String>> = HashMap::new();
    for d in &ev.defs {
        let names = refs.entry(d.name.clone()).or_default();
        for s in &d.sources {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            names.extend(super::strict::stmt_free_names(st));
        }
    }
    let mut live: HashSet<String> = ["EventMapping", "Recurrence"].iter().map(|s| s.to_string()).collect();
    loop {
        let more: Vec<String> = refs
            .iter()
            .filter(|(n, rs)| !live.contains(*n) && rs.iter().any(|r| live.contains(r)))
            .map(|(n, _)| n.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        live.extend(more);
    }
    let never = ev.defs[..ev.n_user].iter().map(|d| d.name.clone()).filter(|n| !live.contains(n)).collect();
    (never, live)
}

/// The name an expression is, written plainly or with `^`.
fn name_in(e: &ast::Expr) -> Option<&str> {
    match &e.kind {
        ast::ExprKind::Name(n) | ast::ExprKind::Outer { name: n, .. } => Some(&n.name),
        _ => None,
    }
}

/// Whether a statement writes `id` (makes an id) anywhere.
pub(crate) fn makes_id(st: &ast::Statement) -> bool {
    let mut found = false;
    st.each_expr(&mut |e| {
        if matches!(e.kind, ast::ExprKind::Id { .. }) {
            found = true;
        }
    });
    found
}

/// The names one statement narrows: the operands of a `:` written in an expression
/// (`Counter` in `counter: Counter: { id }`, `Door` in `(Door: { … }).state`).
fn narrowed_in(st: &ast::Statement, out: &mut HashSet<String>) {
    st.each_expr(&mut |e| {
        if let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &e.kind {
            for side in [left, right] {
                if let ast::ExprKind::Name(n) = &side.kind {
                    out.insert(n.name.clone());
                }
            }
        }
    })
}

/// The key of the struct literal a library definition is written with (`EventMapping`).
fn library_literal(ev: &Ev, name: &str) -> Option<usize> {
    let &i = ev.lib_by_name.get(name)?;
    for s in &ev.defs[i].sources {
        let (Source::Stmt(st) | Source::Pat(st)) = s;
        let mut found = None;
        st.right.each(&mut |e| {
            if found.is_none() {
                if let ast::ExprKind::Struct { .. } = &e.kind {
                    found = Some(e as *const ast::Expr as usize);
                }
            }
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

fn made_with(sv: &StructV, key: Option<usize>) -> bool {
    let Some(key) = key else { return false };
    sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == key))
}

/// An `EventMapping` the walk found, with the nearest thing around it (its id and value).
struct LiveOn {
    key: String,
    value: V,
    thing: Option<(Value, V)>,
}

/// A `Recurrence` the walk found.
struct LiveRecurrence {
    key: String,
    value: V,
}

const MAX_WALK_DEPTH: usize = 200;

struct Walker<'a> {
    walked: &'a HashSet<String>,
    live_names: &'a HashSet<String>,
    pasts: &'a HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    /// Whether a field of a literal (its key, the field) may hold a piece.
    fields: HashMap<(usize, String), bool>,
    on: Option<usize>,
    series: Option<usize>,
    ons: Vec<LiveOn>,
    found: Vec<LiveRecurrence>,
    seen: HashSet<String>,
}

/// The `EventMapping`s and `Recurrence`s of the program, in the order first reached. Each
/// `Recurrence` is given, for this program, its fields as they were at its last steps
/// (`inputs.rs`, `Past`).
fn walk(
    ev: &mut Ev,
    walked: &HashSet<String>,
    live_names: &HashSet<String>,
    pasts: &HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
) -> R<(Vec<LiveOn>, Vec<LiveRecurrence>)> {
    let series = library_literal(ev, "Recurrence");
    // A `Recurrence` the runtime has a past for may be read before the walk reaches it (a
    // list holding it is checked for empty members first, its fields worked out): while the
    // walk looks, its value one step ago waits (`inputs.rs`, `as_it_was`). The walk is made
    // again while it gives values their pasts, and once more as the values are, so that what
    // waited (a page's parts, waiting for a count) is walked too.
    let mut looks = if pasts.is_empty() { 0 } else { MAX_LOOKS };
    loop {
        let mut w = Walker {
            walked,
            live_names,
            pasts,
            fields: HashMap::new(),
            on: library_literal(ev, "EventMapping"),
            series,
            ons: Vec::new(),
            found: Vec::new(),
            seen: HashSet::new(),
        };
        let looking = looks > 0;
        let before = ev.ins.as_ref().map_or(0, |i| i.pasts.len());
        if let Some(ins) = ev.ins.as_mut() {
            ins.finding = if looking { series } else { None };
        }
        let r = w.statements(ev);
        let mut waited = false;
        if let Some(ins) = ev.ins.as_mut() {
            ins.finding = None;
            waited = !ins.waiting.is_empty();
            ins.forget_waiting();
        }
        r?;
        // (nothing waited: nothing read a value before it was given its past, so this walk
        // is the program as it is)
        if !looking || !waited {
            return Ok((w.ons, w.found));
        }
        let gave = ev.ins.as_ref().map_or(0, |i| i.pasts.len()) > before;
        looks = if gave { looks - 1 } else { 0 };
    }
}

/// How many times at most the walk looks for the values the runtime runs while what reads
/// them waits (`walk`): each look reaches what waited for the look before.
const MAX_LOOKS: usize = 4;

impl Walker<'_> {
    /// Walks the program's statements that may hold pieces, in written order.
    fn statements(&mut self, ev: &mut Ev) -> R<()> {
        let mut done = HashSet::new();
        for i in 0..ev.n_user {
            let name = ev.defs[i].name.clone();
            if !self.walked.contains(&name) || !done.insert(name.clone()) {
                continue;
            }
            let Ok(v) = ev.name_value(i) else { continue };
            let mut holders = Vec::new();
            self.value(ev, v, &name, &name, &mut holders, None, 0)?;
        }
        Ok(())
    }
}

impl Walker<'_> {
    /// Whether the field `f` of `sv` may hold a piece: what it is written as names a
    /// definition that leads to `EventMapping` or `Recurrence`, or it was given as a value.
    fn may_live(&mut self, sv: &StructV, f: &str, only: Option<usize>) -> bool {
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, .. } => {
                    if skip.contains(f) || !lit.written.contains(f) || only.is_some_and(|k| k != lit.key) {
                        continue;
                    }
                    let live_names = self.live_names;
                    let live = *self.fields.entry((lit.key, f.to_string())).or_insert_with(|| {
                        let mut live = false;
                        for st in &lit.stmts {
                            let ast::Left::Pattern(pat) = &st.left else { continue };
                            if !pat.names().iter().any(|n| n.name == f) {
                                continue;
                            }
                            st.right.each(&mut |e| {
                                if name_in(e).is_some_and(|n| live_names.contains(n)) {
                                    live = true;
                                }
                            });
                        }
                        live
                    });
                    if live {
                        return true;
                    }
                }
                Piece::Given { name, .. } | Piece::Provided { name, .. } => {
                    if name == f && only.is_none() {
                        return true;
                    }
                }
                Piece::Rule(_) => {}
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn value(&mut self, ev: &mut Ev, v: V, path: &str, stmt: &str, holders: &mut Vec<u64>, thing: Option<(Value, V)>, depth: usize) -> R<()> {
        if depth > MAX_WALK_DEPTH {
            return Ok(());
        }
        // (a list is walked as it is: worked out as a value it may be one not known yet, a
        // list a member at a time still waiting for a name)
        let v = match v {
            V::Struct(_) | V::List(_) | V::Gen(..) | V::Seq(_) => v,
            other => match ev.need(other, sp()) {
                Ok(v) => v,
                Err(_) => return Ok(()),
            },
        };
        // a list the runtime gives holds events, not pieces
        if ev.ins.as_ref().is_some_and(|i| i.input_of(&v).is_some()) {
            return Ok(());
        }
        match &v {
            V::Struct(sv) => {
                let mut thing = thing;
                let mut path = path.to_string();
                if sv.has("id") {
                    // (read as one field: reading a struct's field through `get_field` works
                    // every field of it out first, to see it is not empty, before this value
                    // is known to be one the runtime runs)
                    let id = match ev.field(sv, "id", sp()).and_then(|x| ev.need(x, sp())) {
                        Ok(x) => x,
                        Err(_) => return Ok(()),
                    };
                    match id {
                        // an id made under this statement: a thing that lives here
                        V::Val(t @ Value::Tag(..)) if id_root(&t) == stmt => {
                            if let Value::Tag(d, _) = &t {
                                path = d.name.clone();
                            }
                            thing = Some((t, v.clone()));
                        }
                        // an id made at a place no statement names (an `id[k]` in the braces
                        // of a list's member, `seen` of an `EventOnChange` among a page's
                        // parts): no statement makes the thing, so it lives where it is
                        // reached, and is known by the path that reaches it
                        V::Val(t @ Value::Tag(..)) if !names_statement(ev, &id_root(&t)) => {
                            thing = Some((t, v.clone()));
                        }
                        // an event, a thing that lives elsewhere, or a kind's id not given
                        _ => return Ok(()),
                    }
                }
                let place = sv.place.borrow().as_ref().map(|p| p.key);
                if let Some(p) = place {
                    // a copy of a value it is inside (`history`)
                    if holders.contains(&p) {
                        return Ok(());
                    }
                }
                // an `EventMapping` is walked only through the fields its definition writes (the
                // pieces its rate is made with), not those it is given: its list of events and
                // what it sends hold no pieces
                let only = if made_with(sv, self.on) {
                    if !self.seen.insert(path.clone()) {
                        return Ok(());
                    }
                    self.ons.push(LiveOn { key: path.clone(), value: v.clone(), thing: thing.clone() });
                    self.on
                } else {
                    None
                };
                if made_with(sv, self.series) && self.seen.insert(path.clone()) {
                    // this value, one step ago, is as it was then
                    if let Some(kept) = self.pasts.get(&path) {
                        let pasts: Vec<Past> = kept
                            .iter()
                            .map(|(len, newest, fields)| {
                                let fs: Vec<(String, V)> = fields.iter().map(|(n, d)| (n.clone(), value_of_data(ev, d))).collect();
                                (*len, *newest, Rc::new(fs))
                            })
                            .collect();
                        // (the value it stands for among those needed before is settled
                        // first: a copy of it reads that one's past, `inputs.rs`)
                        let canon = ev.twin(sv.clone(), sp())?;
                        let key = Rc::as_ptr(&canon) as usize;
                        // (given its past by an earlier look of this walk: as it is)
                        let new = ev.ins.as_ref().is_some_and(|i| !i.pasts.contains_key(&key));
                        if let (true, Some(ins)) = (new, ev.ins.as_mut()) {
                            ins.pasts.insert(key, (Rc::new(pasts), Rc::from("steps")));
                            if let Some(p) = canon.place.borrow().as_ref().filter(|p| p.named()) {
                                ins.past_places.insert(p.key, key);
                            }
                            // what was worked out of it before it was known to be one the
                            // runtime runs (a list holding it is checked for empty members,
                            // field by field) is worked out again: its value one step ago is as
                            // it was
                            for s in [sv.clone(), canon] {
                                let given = s.key_given.borrow().clone();
                                s.memo.borrow_mut().retain(|f, _| given.contains(f));
                            }
                        }
                    }
                    self.found.push(LiveRecurrence { key: path.clone(), value: v.clone() });
                }
                if let Some(p) = place {
                    holders.push(p);
                }
                for f in field_order(sv) {
                    if !self.may_live(sv, &f, only) {
                        continue;
                    }
                    let Ok(mut x) = ev.field(sv, &f, sp()) else { continue };
                    // a list made of parts (`[p for n in ns, p in n.parts]` over several
                    // lists) is kept as a value not known when read as one field; its parts,
                    // worked out again, are the list
                    if let V::Res(..) = &x {
                        if let Ok(V::Seq(seq)) = ev.field_statements(sv, &f, sp(), false) {
                            match seq_items(ev, &seq) {
                                Some(items) => x = V::List(Rc::new(super::val::ListV { items, tail: None })),
                                None => continue,
                            }
                        }
                    }
                    self.value(ev, x, &format!("{path}.{f}"), stmt, holders, thing.clone(), depth + 1)?;
                }
                if place.is_some() {
                    holders.pop();
                }
            }
            // a list, however it is kept (members side by side, worked out one at a time, or
            // parts of a walk, `V::Seq`)
            V::Seq(seq) => {
                let Some(items) = seq_items(ev, seq) else { return Ok(()) };
                for (i, x) in items.into_iter().enumerate() {
                    self.value(ev, x, &format!("{path}[{i}]"), stmt, holders, thing.clone(), depth + 1)?;
                }
            }
            V::List(_) | V::Gen(..) => {
                let Ok(n) = list_len(ev, &v) else { return Ok(()) };
                for i in 0..n {
                    let Ok(x) = ev.index(v.clone(), num(i), sp()) else { continue };
                    self.value(ev, x, &format!("{path}[{i}]"), stmt, holders, thing.clone(), depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The members of a list kept as parts, when each part is a value: a member, or a list.
fn seq_items(ev: &mut Ev, seq: &super::val::SeqV) -> Option<Vec<V>> {
    let mut out = Vec::new();
    for p in &seq.parts {
        match p {
            super::val::SeqPart::One(x) => out.push(x.clone()),
            super::val::SeqPart::Many(l) => out.extend(ev.list_items(l, sp()).ok()??),
            super::val::SeqPart::Rep { .. } => return None,
        }
    }
    Some(out)
}

/// Whether `name` is a statement's, the program's or the library's.
fn names_statement(ev: &Ev, name: &str) -> bool {
    ev.by_name.contains_key(name) || ev.lib_by_name.contains_key(name)
}

/// The statement an id was made under: the first step of its path (`todos` of
/// `todos → rows → 3`).
fn id_root(t: &Value) -> String {
    match t {
        Value::Tag(d, _) => d.name.split(" → ").next().unwrap_or("").to_string(),
        _ => String::new(),
    }
}
