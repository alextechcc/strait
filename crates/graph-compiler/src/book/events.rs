//! The event runtime over the evaluator (book, "State"; `DESIGN_EVENTS.md`): Rust creates the
//! app once, then hands it one event at a time, and the app answers with the events it sends
//! to things outside the program.
//!
//! ```ignore
//! let (mut app, first) = App::new(src)?;              // each EventHandler's first look
//! let out = app.handle("Push: { to: front_door }")?;   // one event, and what it caused
//! let out = app.handle_into("kitchen", "Reading: { value: 25 }")?;   // into an input by name
//! ```
//!
//! What the runtime does is only what the library (`events.graph`) cannot say:
//!
//! - **Inputs** (`inputs.rs`). The `events` of a thing that handles events (made with the
//!   library's `EventHandler`, and given an id of its own) that nothing narrows is its input;
//!   a list of events nothing narrows made at a statement is a topic. An `id` alone makes
//!   nothing an input. The runtime gives each every event sent to it so far, newest first,
//!   each with its `place` in the whole run, and narrows each thing's `event` to the event
//!   of its step (`steps[0]`, `Init` at the start). An input's name, for a host, is its path:
//!   the thing's id (`front_door`, `todos → rows → 3`), or the topic's statement (`kitchen`).
//! - **Where an event goes**: into the input its `to` names (a thing that handles events: its
//!   `events`; a topic); to an `Entity` (or an address carried as data, `{ id }`), outside;
//!   with no `to`, outside. Outside is what `handle` gives back; the host's answer (`reply`)
//!   goes into the input of the nearest thing around the piece that sent the request.
//! - **A step**: each `EventHandler` reached from the program's statements (in written order,
//!   depth first) whose `steps` gained a member sends its `send` (when written), worked out in
//!   the program just after the event. `steps` is `events`, or what the rate written on the
//!   thing (`quiet`, `at_most`, `in_groups_of`) leaves of it: the library says which. A thing
//!   first met with nothing taken looks once (`event` is `Init`) and sends what `send`
//!   is then: at the start, that is the program's first look.
//! - **Watching**: a `Changed` with `watched` narrowed, among the kinds a thing takes (its `match
//!   event` names `c: Changed: { watched: too_hot }`), is a value it watches. Once an event and everything it caused are handled, each value
//!   watched that is not what it was at the last look (as plain data) goes to the thing as
//!   `Changed: { watched, old, new }` (with the other fields its `Changed` narrows), `old` `None`
//!   the first time. This is the one thing the runtime provides for watching, found by the
//!   structure of what it takes, never by names.
//! - **A thing one step ago**: each `EventHandler` (and `Recurrence`) reached from the
//!   statements is, one step ago, as it was then (`inputs.rs`, `Past`): the runtime keeps its
//!   fields as they were at its last two steps.
//!
//! # A run
//!
//! A handed-in event goes into its input. Then each event not yet handled is handled in turn:
//! every `EventHandler` whose `steps` gained it sends, after everything already there, so all
//! answers to one event come before any answer to those answers. When none is left, the values
//! watched are looked at, and the `Changed`s they give are handled the same way, until nothing
//! changes. Past the limit for one handed-in event, the run stops with an error naming the
//! event. Places count the events that go inside, from 0; an event sent outside takes none.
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
//! The `EventHandler`s and `Recurrence`s are found by walking the program's values from its
//! statements, in written order, through fields and list members, by the library literal
//! they are made with. A statement another statement narrows (`counter: Counter: { id }`
//! narrows `Counter`) is a definition, not a thing, and is not walked; nor is one that names
//! nothing leading to `EventHandler` or `Recurrence`. The walk does not enter a struct whose
//! `id` was made elsewhere (an event, or a thing that lives at its own place and is found
//! there), or a copy of a value it is inside (`history`).

use super::eval::{DefState, Ev, IdKey, Source, R};
use super::include::Files;
use super::inputs::{given_list, InputId, Inputs, Past};
use super::val::{Piece, StructV, Sym, V};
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

/// What an `EventHandler`'s `steps` were when it last looked: the place of its newest event, or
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
    /// Its line in the log (`App::log`), once its run is over and the kept program holds it
    /// in its inputs: the event itself is then let go of (nothing reads it again).
    line: Option<Rc<str>>,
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

/// How much of a field of an event the run's log writes (`App::log`): a page's watches carry
/// what a part of it was and is, which a log line need not spell out whole.
const LOG_FIELD_MAX: usize = 160;

/// An event as the run's log writes it: as `event_text`, each field cut to `LOG_FIELD_MAX`
/// characters.
fn log_text(e: &Data, to: Option<String>) -> String {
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
                let x = x.to_string();
                match x.char_indices().nth(LOG_FIELD_MAX) {
                    Some((at, _)) => parts.push(format!("{n}: {}…", &x[..at])),
                    None => parts.push(format!("{n}: {x}")),
                }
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
#[derive(Default, Clone)]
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
                    Value::Tag(d, _) => d.name.to_string(),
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
    /// The definitions that lead to `EventHandler` or `Recurrence`.
    live_names: HashSet<String>,
    ids: Ids,
    log: Vec<Entry>,
    /// How many events have gone inside (the next place).
    places: usize,
    /// What each `EventHandler`'s `steps` were when it last looked.
    heard: HashMap<String, Heard>,
    /// What each `EventHandler` that writes `closing` sends when it stops being part of the
    /// program, as it was the last time it looked (OPEN_QUESTIONS 141).
    closings: HashMap<String, Entry>,
    /// Each value watched with `Changed` (by the thing that watches it and the place of the
    /// `Changed` in what it hears), as it was the last time the runtime looked.
    watched: HashMap<String, Data>,
    /// What each `Recurrence` the runtime runs was at its last steps: its number of steps, and
    /// its fields as plain data.
    pasts: HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    known: Known,
    /// What of each thing's past the program reads (`Keep`), found once.
    keep: Option<Rc<Keep>>,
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
    /// What of each thing's input is read (`Reads`), found once.
    reads: Option<Rc<Reads>>,
    /// For each input whose older members are let go of, how many of its oldest are already.
    let_go: HashMap<InputId, usize>,
}

/// The runtime and its kept program as they were before work that was cancelled
/// (`App::cancellable`).
struct Before {
    log: usize,
    places: usize,
    heard: HashMap<String, Heard>,
    closings: HashMap<String, Entry>,
    watched: HashMap<String, Data>,
    pasts: HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    known: Known,
    keep: Option<Rc<Keep>>,
    at: Option<usize>,
    valid_to: usize,
    walked_once: bool,
    ids: Ids,
    program: Option<ProgramBefore>,
}

/// The kept program's part of `Before`: each name's value (`None`: not worked out), its
/// inputs, the ids it made, its topics, and the values its runtime held by address, kept
/// alive so that no address it names is another value's when they are put back.
struct ProgramBefore {
    names: Vec<Option<V>>,
    ins: Option<Box<Inputs>>,
    tags: Vec<Rc<TagDef>>,
    made_tags: HashMap<IdKey, Value>,
    roots: Vec<usize>,
    graveyard: Vec<V>,
    held: Vec<Rc<StructV>>,
}

fn sp() -> Span {
    Span::call_site()
}

fn events_error(message: String) -> Error {
    Error::new("E-EVENTS", sp(), message)
}

impl App {
    /// Starts the program written in `source`: it is compiled, and each `EventHandler` takes
    /// its first look (`event` is `Init`), each value watched its first `Changed`. Gives the
    /// app and what the program sent at launch.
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
            closings: HashMap::new(),
            watched: HashMap::new(),
            pasts: HashMap::new(),
            known: Known::default(),
            keep: None,
            limit: DEFAULT_LIMIT,
            recompile,
            at: None,
            valid_to: 0,
            walked_once: false,
            reads: None,
            let_go: HashMap::new(),
        };
        // the program with no event yet: whatever does not build is found here
        app.program_at(0)?;
        let out = app.run(0, true, "the start")?;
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
        self.cancellable(|a| a.hand_in(event, &[], None))
    }

    /// Hands `event` into the input named `input` (`inputs`): `kitchen`, `front_door`,
    /// `todos → rows → 3`.
    pub fn handle_into(&mut self, input: &str, event: &str) -> Result<Vec<Sent>, Error> {
        self.cancellable(|a| a.hand_into(input, event))
    }

    fn hand_into(&mut self, input: &str, event: &str) -> Result<Vec<Sent>, Error> {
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
        self.cancellable(|a| a.program_now())?;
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
        self.cancellable(|a| a.hand_in(event, &[("request", sent.event.clone())], Some(Target::Input(to))))
    }

    /// The value of an expression read where the program's names are (`counter.count`,
    /// `front_door.state.status`), after every event so far, written as the language
    /// writes it.
    pub fn show(&mut self, path: &str) -> Result<String, Error> {
        self.cancellable(|a| {
            a.program_now()?;
            let p = &a.at.as_ref().unwrap().1;
            let h = p.eval_expr(path, &[])?;
            p.literal(&h)
        })
    }

    /// The program after every event so far: read its values with `book::data`.
    pub fn program(&mut self) -> Result<&BookProgram, Error> {
        self.cancellable(|a| a.program_now())?;
        Ok(&self.at.as_ref().unwrap().1)
    }

    /// A value an event carried (`Data`), as a value of the program after every event so far.
    pub fn value_of(&mut self, d: &Data) -> Result<super::data::Handle, Error> {
        self.cancellable(|a| a.program_now())?;
        let p = &self.at.as_ref().unwrap().1;
        p.request(|ev| Ok(super::data::Handle(value_of_data(ev, d))))
    }

    /// The run: each event, in order, as `from → event` (`host` for what the host handed in
    /// and what the runtime adds), with where it went.
    pub fn log(&self) -> Vec<String> {
        self.log.iter().map(|e| self.line(e)).collect()
    }

    /// An event's line in the log: `from → event` (each field cut to `LOG_FIELD_MAX`).
    fn line(&self, e: &Entry) -> String {
        if let Some(l) = &e.line {
            return l.to_string();
        }
        let from = match &e.from {
            Some(Value::Tag(t, _)) => t.name.to_string(),
            _ => "host".to_string(),
        };
        let to = match &e.target {
            Target::Input(i) => Some(self.known.name(i)),
            Target::Outside => None,
        };
        format!("{from} → {}", log_text(&e.event, to))
    }

    /// Lets go of the events of the kept program's log that its inputs hold (the program has
    /// them) and whose run is over: each keeps its line for the log, nothing else reads them.
    /// (The program compiled again for each event, `recompiling`, reads its whole log at each
    /// compile, and keeps it.)
    fn let_go_of_log(&mut self) {
        if self.recompile {
            return;
        }
        let upto = self.at.as_ref().map_or(0, |(m, _)| *m).min(self.log.len());
        for k in (0..upto).rev() {
            if self.log[k].line.is_some() {
                break;
            }
            let line: Rc<str> = Rc::from(self.line(&self.log[k]));
            let e = &mut self.log[k];
            e.line = Some(line);
            e.event = Data::Struct(Vec::new());
        }
    }

    /// How many events are in the run.
    pub fn log_len(&self) -> usize {
        self.log.len()
    }

    // ------------------------------------------------------------------ a cancelled round

    /// Does `f`, work that a newer event or edit may cancel (`cancel.rs`, DESIGN_TYPES §8
    /// decided F). When it is cancelled, the runtime and the kept program are put back as they
    /// were before it (`Before`): as if the event had not been handed in. The host hands it in
    /// again, with the newer one, when it wants its answer. With no flag (`Cancel::within`),
    /// nothing is kept to put back.
    fn cancellable<T>(&mut self, f: impl FnOnce(&mut App) -> Result<T, Error>) -> Result<T, Error> {
        if !super::cancel::active() {
            return f(self);
        }
        let before = self.before();
        let r = f(self);
        if super::cancel::cancelled_now() || r.as_ref().is_err_and(super::cancel::is_cancelled) {
            self.put_back(before);
            return Err(super::cancel::cancelled_error(sp()));
        }
        r
    }

    /// What `put_back` puts back.
    fn before(&self) -> Before {
        let program = match (&self.at, self.recompile) {
            (Some((_, p)), false) => {
                let ev = p.ev.borrow();
                Some(ProgramBefore {
                    names: ev
                        .defs
                        .iter()
                        .map(|d| match &*d.state.borrow() {
                            DefState::Done(v) => Some(v.clone()),
                            _ => None,
                        })
                        .collect(),
                    ins: ev.ins.clone(),
                    tags: ev.cx.tags.clone(),
                    made_tags: ev.made_tags.clone(),
                    roots: ev.vol.roots.clone(),
                    graveyard: ev.vol.graveyard.clone(),
                    held: ev.ins.as_ref().map(|i| i.held.values().filter_map(|w| w.upgrade()).collect()).unwrap_or_default(),
                })
            }
            _ => None,
        };
        Before {
            log: self.log.len(),
            places: self.places,
            heard: self.heard.clone(),
            closings: self.closings.clone(),
            watched: self.watched.clone(),
            pasts: self.pasts.clone(),
            known: self.known.clone(),
            keep: self.keep.clone(),
            at: self.at.as_ref().map(|(m, _)| *m),
            valid_to: self.valid_to,
            walked_once: self.walked_once,
            ids: self.ids.clone(),
            program,
        }
    }

    /// Puts the runtime and the kept program back as `before` says they were. The program's
    /// names are given back the values they had (a value is never changed in place, so each
    /// is that value whole), its inputs what they were, and it goes on in a round of its own
    /// (`vol_put_back`): no struct of the cancelled round is taken for one made from now on.
    /// A program compiled again for each event (`recompiling`), or one not kept, is compiled
    /// again when next needed.
    fn put_back(&mut self, b: Before) {
        self.log.truncate(b.log);
        self.places = b.places;
        self.heard = b.heard;
        self.closings = b.closings;
        self.watched = b.watched;
        self.pasts = b.pasts;
        self.known = b.known;
        self.keep = b.keep;
        self.valid_to = b.valid_to;
        self.walked_once = b.walked_once;
        self.ids = b.ids;
        match (b.program, b.at, self.at.as_mut()) {
            (Some(pb), Some(m), Some((at, p))) => {
                *at = m;
                let mut ev = p.ev.borrow_mut();
                for (d, v) in ev.defs.iter().zip(pb.names) {
                    *d.state.borrow_mut() = match v {
                        Some(v) => DefState::Done(v),
                        None => DefState::Todo,
                    };
                }
                ev.ins = pb.ins;
                ev.cx.tags = pb.tags;
                ev.made_tags = pb.made_tags;
                ev.vol_put_back(pb.roots, pb.graveyard);
                drop(ev);
                drop(pb.held);
            }
            _ => self.at = None,
        }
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
        self.run(start, false, &format!("the event handed in as `{event}`"))
    }

    /// Handles every event of the run from `start` on, and everything they cause, in order;
    /// once nothing is left, each value watched that changed sends its `Changed`, and what
    /// that causes is handled the same way. `first`: the program's first look, before any
    /// event. Gives the events sent outside.
    fn run(&mut self, start: usize, first: bool, what: &str) -> Result<Vec<Sent>, Error> {
        if first {
            self.look(0, None)?;
        }
        let mut k = start;
        loop {
            while k < self.log.len() {
                if self.log.len() - start > self.limit {
                    return Err(self.too_many(start, what));
                }
                self.step(k)?;
                k += 1;
            }
            // everything is handled: the values watched are looked at
            let before = self.log.len();
            self.watch()?;
            let after = self.log.len();
            if after == before {
                break;
            }
            // the `Changed`s of one look are handled in one round (`look_many`)
            if after - before > 1 {
                if after - start > self.limit {
                    return Err(self.too_many(start, what));
                }
                self.look_many(before, after)?;
                k = after;
            }
        }
        if !self.recompile {
            if let Some((_, p)) = &self.at {
                let mut ev = p.ev.borrow_mut();
                ev.vol_let_go();
                // what the runtime holds of the program's values: what it gave the inputs
                let roots: Vec<V> = ev.ins.as_ref().map(|i| i.given.values().cloned().collect()).unwrap_or_default();
                // (`GRAPH_VOL_REPORT`: what is held after each event, not what waits to be
                // collected)
                if std::env::var("GRAPH_VOL_REPORT").is_ok() {
                    ev.vol_collect_now(&roots);
                    eprintln!("{}", ev.vol_report());
                } else {
                    ev.vol_collect(&roots);
                }
            }
        }
        let sent = self.log[start..]
            .iter()
            .filter(|e| e.target == Target::Outside)
            .map(|e| Sent {
                from: e.from.clone().map(Data::Id),
                event: e.event.clone(),
                reply_to: e.reply_to.clone(),
            })
            .collect();
        self.let_go_of_log();
        Ok(sent)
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

    fn too_many(&self, start: usize, what_: &str) -> Error {
        let last: Vec<String> = self.log[self.log.len().saturating_sub(3)..].iter().map(|e| event_text(&e.event, None)).collect();
        Error::new(
            "E-EVENTS-LIMIT",
            sp(),
            format!(
                "{what_} caused more than {} events: a cascade that does not end (the last were {})",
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

    /// Handles the event at `k`: each `EventHandler` whose `steps` gained a member takes a
    /// step, and what it sends is added to the run after everything already there; each
    /// `Recurrence` that took a step keeps its fields as they are now.
    fn step(&mut self, k: usize) -> R<()> {
        // an event no input the program has met takes, or one sent outside, changes nothing:
        // the program after it is the one before it
        if self.walked_once && self.valid_to == k && !self.read(&self.log[k].target) {
            self.valid_to = k + 1;
            return Ok(());
        }
        let place = self.log[k].place;
        self.look(k + 1, place)
    }

    /// The program with the run's first `n` events looks: each `EventHandler` that took a step
    /// (the event at `place`, `None` for the first look) sends what it sends.
    fn look(&mut self, n: usize, place: Option<usize>) -> R<()> {
        self.look_at(n, place.as_slice())
    }

    /// The events at `start..end`, the `Changed`s of one look (`watch`), handled in one round:
    /// the program with all of them in its inputs, each thing that heard some taking a step
    /// for each, in the order they came (`Stepping::run`). What each step sends is what it
    /// sends handled one by one: a `Changed` changes nothing but the input of the thing that
    /// hears it, and a thing that heard several reads each of its steps' `send` from itself as
    /// it was after that one (`states[k]`).
    fn look_many(&mut self, start: usize, end: usize) -> R<()> {
        let places: Vec<usize> = self.log[start..end].iter().filter_map(|e| e.place).collect();
        self.look_at(end, &places)
    }

    /// The program with the run's first `n` events looks: each `EventHandler` whose steps
    /// gained the events at `places` (none: the first look) takes a step for each.
    fn look_at(&mut self, n: usize, places: &[usize]) -> R<()> {
        self.program_at(n)?;
        let (p_len, p) = self.at.take().unwrap();
        let mut st = Stepping {
            keep: self.keep.take(),
            heard: std::mem::take(&mut self.heard),
            closings: std::mem::take(&mut self.closings),
            pasts: std::mem::take(&mut self.pasts),
            known: std::mem::take(&mut self.known),
        };
        let (walked, live_names) = (self.walked.as_ref().unwrap(), &self.live_names);
        let r = p.request(|ev| st.run(ev, walked, live_names, places));
        self.at = Some((p_len, p));
        self.keep = st.keep;
        self.heard = st.heard;
        self.closings = st.closings;
        self.pasts = st.pasts;
        self.known = st.known;
        self.walked_once = true;
        for e in r? {
            self.push(e);
        }
        Ok(())
    }

    /// Once everything is handled: each value a thing watches (a `Changed` with `watched` narrowed
    /// among the kinds it takes, `Changed: { watched: room.temp }`) that is not what it was the last time it was looked
    /// at sends `Changed: { watched, old, new }` into that thing's `events` (`old` is `None` the
    /// first time).
    fn watch(&mut self) -> R<()> {
        let n = self.log.len();
        self.program_at(n)?;
        let (p_len, p) = self.at.take().unwrap();
        let mut known = std::mem::take(&mut self.known);
        let mut watched = std::mem::take(&mut self.watched);
        let (walked, live_names, pasts) = (self.walked.as_ref().unwrap(), &self.live_names, &self.pasts);
        let r = p.request(|ev| changes(ev, walked, live_names, pasts, &mut watched, &mut known));
        self.at = Some((p_len, p));
        self.known = known;
        self.watched = watched;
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
                // the kept program, its inputs grown: a new round (`vol.rs`); events that went
                // outside grow no input, and the program is the one it was
                let new = &self.log[*m..n];
                if new.iter().all(|e| e.target == Target::Outside) {
                    *m = n;
                    self.valid_to = n;
                    return Ok(());
                }
                p.request(|ev| {
                    // the statements whose inputs grew: a thing's input is of the statement its
                    // id was made under, a topic of its own (`None`: one not found, every name
                    // is worked out again)
                    let mut grown: Option<Vec<usize>> = Some(Vec::new());
                    for e in new {
                        let Target::Input(id) = &e.target else { continue };
                        let name = match id {
                            InputId::Topic(n) => n.clone(),
                            InputId::Thing(t, _) => id_root(t),
                        };
                        match (ev.by_name.get(&name).or_else(|| ev.lib_by_name.get(&name)), grown.as_mut()) {
                            (Some(&i), Some(g)) => g.push(i),
                            _ => grown = None,
                        }
                    }
                    let reads = match &self.reads {
                        Some(r) => r.clone(),
                        None => {
                            let r = Rc::new(Reads::of(ev));
                            if let Some(ins) = ev.ins.as_mut() {
                                ins.from_input = r.names.clone();
                            }
                            self.reads = Some(r.clone());
                            r
                        }
                    };
                    // (how many events each input gains now: all of them are newer than what
                    // is let go of)
                    let mut gains: HashMap<&InputId, usize> = HashMap::new();
                    for e in new {
                        if let Target::Input(id) = &e.target {
                            *gains.entry(id).or_default() += 1;
                        }
                    }
                    for e in new {
                        let Target::Input(id) = &e.target else { continue };
                        let v = value_of_data(ev, &e.event);
                        // (how many of its newest members a thing's fields can read: the older
                        // are let go of, `Reads`)
                        let read = reads.depth_of(ev, id).map(|k| k + gains[id]);
                        let ins = ev.ins.as_mut().unwrap();
                        let mut items = match ins.given.get(id) {
                            Some(V::List(l)) => l.items.clone(),
                            _ => Vec::new(),
                        };
                        items.insert(0, v);
                        // the older members nothing reads: each an event of its kind, at its
                        // place, whose other fields are the sets they are in (`let_go_of`)
                        if let Some(k) = read {
                            let done = self.let_go.entry(id.clone()).or_insert(0);
                            let n = items.len();
                            if n > k + *done {
                                for x in &mut items[k..n - *done] {
                                    *x = let_go_of(x, &ev.made);
                                }
                                *done = n - k;
                            }
                        }
                        ins.give(id.clone(), given_list(items));
                    }
                    if let Some(ins) = ev.ins.as_mut() {
                        ins.new_round();
                    }
                    ev.vol_new_round_from(grown.as_deref());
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
    keep: Option<Rc<Keep>>,
    heard: HashMap<String, Heard>,
    closings: HashMap<String, Entry>,
    pasts: HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    known: Known,
}

impl Stepping {
    /// The step of the event at `place` (`None`: the first look, before any event), in the
    /// program just after it: the `EventHandler`s that take a step send, and the `Recurrence`s
    /// keep their fields. Gives the events sent.
    fn run(&mut self, ev: &mut Ev, walked: &HashSet<String>, live_names: &HashSet<String>, places: &[usize]) -> R<Vec<Entry>> {
        if let (Some(k), Some(ins)) = (&self.keep, ev.ins.as_mut()) {
            if ins.unread.len() != k.unread.len() {
                ins.unread = k.unread.clone();
            }
        }
        let (ons, series) = walk(ev, walked, live_names, &self.pasts)?;
        // what each step sent, by the place of the event it took (`None`: the first look)
        let mut sent: Vec<(Option<usize>, Entry)> = Vec::new();
        for on in &ons {
            // what it steps over: `events`, or what its rate leaves of it
            let steps = one_field(ev, &on.value, "steps")?;
            // a list of events has gained one when its newest is another (read alone: the
            // length of a list a rate leaves may need all of it worked out); any other list
            // (groups) when it is longer
            let newest = ev.newest_place(&steps)?;
            let now = match newest {
                Some(p) => Heard::Newest(p),
                None => Heard::Len(list_len(ev, &steps)?),
            };
            let before_now = self.heard.insert(on.key.clone(), now);
            let gained = match before_now {
                Some(Heard::Newest(b)) => newest != Some(b),
                Some(Heard::Len(b)) => match now {
                    Heard::Len(n) => n > b,
                    Heard::Newest(_) => true,
                },
                // first met: it looks once with nothing taken yet (`event` is `Init`), or
                // takes the step of this event when it is its newest; what came before it was
                // there is not answered
                None => now == Heard::Len(0) || newest.is_some_and(|p| places.contains(&p)),
            };
            if !gained {
                continue;
            }
            // (`send` is there only when written)
            let V::Struct(sv) = &on.value else { continue };
            if !sv.has("send") {
                continue;
            }
            // the steps it took: one, or one for each of the events of this round it gained,
            // newest first (`look_many`)
            let before = match before_now {
                Some(Heard::Newest(b)) => Some(b),
                _ => None,
            };
            let mut took = vec![newest];
            if places.len() > 1 && matches!(now, Heard::Newest(_)) {
                took.clear();
                let len = list_len(ev, &steps)?;
                for i in 0..places.len().min(len) {
                    let p = if i == 0 { newest } else { ev.event_place(&steps, i)? };
                    match p {
                        Some(p) if places.contains(&p) && before.is_none_or(|b| p > b) => took.push(Some(p)),
                        _ => break,
                    }
                }
            }
            let what = format!("`{}`'s `send`", on.key);
            // oldest first: the thing as it was after each, `states[k - 1]` (the thing `k`
            // steps ago)
            for (k, place) in took.iter().enumerate().rev() {
                let at = if k == 0 {
                    on.value.clone()
                } else {
                    let states = one_field(ev, &on.value, "states")?;
                    ev.index(states, num(k - 1), sp())?
                };
                let send = one_field(ev, &at, "send")?;
                let send = ev.need(send, sp())?;
                let events = match &send {
                    V::Val(t) if ev.library_tag("None").is_some_and(|n| super::ops::same_value(t, &n)) => continue,
                    V::List(_) | V::Gen(..) | V::Seq(_) => {
                        let n = list_len(ev, &send)?;
                        let mut xs = Vec::with_capacity(n);
                        for i in 0..n {
                            xs.push(ev.index(send.clone(), num(i), sp())?);
                        }
                        xs
                    }
                    _ => vec![send.clone()],
                };
                for e in events {
                    let e = ev.need(e, sp())?;
                    if matches!(&e, V::Val(t) if ev.library_tag("None").is_some_and(|n| super::ops::same_value(t, &n))) {
                        continue;
                    }
                    sent.push((*place, entry_of(ev, e, on.thing.clone(), None, &mut self.known, &what)?));
                }
            }
        }
        // in the order of the events the steps took, as handled one by one (each thing in the
        // order reached)
        if places.len() > 1 {
            sent.sort_by_key(|(p, _)| *p);
        }
        let mut sent: Vec<Entry> = sent.into_iter().map(|(_, e)| e).collect();
        sent.extend(self.closing(ev, &ons)?);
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
            let keep = match &self.keep {
                Some(k) => k.clone(),
                None => {
                    let k = Rc::new(Keep::of(ev)?);
                    self.keep = Some(k.clone());
                    k
                }
            };
            let fields = past_fields(ev, &s.value, &keep)?;
            let kept = self.pasts.get_mut(&s.key).unwrap();
            kept.push((len, newest, Rc::new(fields)));
            if kept.len() > keep.steps {
                kept.remove(0);
            }
        }
        Ok(sent)
    }
}

impl Stepping {
    /// What the handlers that stopped being part of the program send as they go (OPEN_QUESTIONS
    /// 141): each `EventHandler` that writes `closing` (a file held open, a subscription) has
    /// it worked out each time it looks, and when a walk no longer reaches it, what it was
    /// is sent, from it, after what this step sent. A value gone is first met again if it
    /// comes back.
    fn closing(&mut self, ev: &mut Ev, ons: &[LiveOn]) -> R<Vec<Entry>> {
        let mut present = HashSet::new();
        for on in ons {
            present.insert(on.key.as_str());
            let V::Struct(sv) = &on.value else { continue };
            if !sv.has("closing") {
                continue;
            }
            let c = one_field(ev, &on.value, "closing")?;
            let c = ev.need(c, sp())?;
            if matches!(&c, V::Val(t) if ev.library_tag("None").is_some_and(|n| super::ops::same_value(t, &n))) {
                self.closings.remove(&on.key);
                continue;
            }
            let what = format!("`{}`'s `closing`", on.key);
            let e = entry_of(ev, c, on.thing.clone(), None, &mut self.known, &what)?;
            self.closings.insert(on.key.clone(), e);
        }
        let mut gone: Vec<String> = self.closings.keys().filter(|k| !present.contains(k.as_str())).cloned().collect();
        gone.sort();
        let mut out = Vec::new();
        for k in gone {
            if let Some(e) = self.closings.remove(&k) {
                out.push(e);
            }
            self.heard.remove(&k);
        }
        Ok(out)
    }
}

/// The members of a set of events (what a thing hears): each alternative of a union, each
/// member of a set made of a list (`in parts`), or the set itself.
pub(crate) fn alternatives(ev: &mut Ev, v: &V) -> R<Vec<V>> {
    Ok(match v {
        V::Union(xs) => {
            let mut out = Vec::new();
            for x in xs.iter() {
                out.extend(alternatives(ev, x)?);
            }
            out
        }
        V::Listed(l) => {
            let ms = ev.listed_members(l, sp())?;
            match ev.list_items(&ms, sp())? {
                Some(items) => items,
                None => Vec::new(),
            }
        }
        other => vec![other.clone()],
    })
}

/// Whether what a thing hears holds a `Changed` with `watched` narrowed: a value it watches.
pub(crate) fn watches(ev: &mut Ev, hears: &V) -> R<bool> {
    let Some(changed) = library_kind(ev, "Changed") else { return Ok(false) };
    for alt in alternatives(ev, hears)? {
        let V::Struct(a) = &alt else { continue };
        if !a.has("watched") || !a.has("id") {
            continue;
        }
        if let Ok(V::Val(t)) = one_field(ev, &alt, "id").and_then(|x| ev.need(x, sp())) {
            if super::ops::same_value(&t, &changed) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// What a thing hears, as the events its steps are about: each `Changed` it watches a value
/// with (`Changed: { watched: room.temp }`) is a `Changed` whose `watched` and `new` are in that value's
/// set, and whose `old` is too or is `None` (the first look), as the runtime makes them. A
/// step's `Changed` is about the value as it was at that step, not as it is now, so it is not
/// the `Changed` written, whose `watched` is the value now.
pub(crate) fn heard_kinds(ev: &mut Ev, hears: &V) -> R<V> {
    let (Some(changed), Some(&i)) = (library_kind(ev, "Changed"), ev.lib_by_name.get("Changed")) else { return Ok(hears.clone()) };
    let mut out = Vec::new();
    for alt in alternatives(ev, hears)? {
        let watched = match &alt {
            V::Struct(a) if a.has("watched") && a.has("id") => {
                matches!(one_field(ev, &alt, "id").and_then(|x| ev.need(x, sp())), Ok(V::Val(t)) if super::ops::same_value(&t, &changed))
            }
            _ => false,
        };
        if !watched {
            out.push(alt);
            continue;
        }
        // (the value watched, whatever is being worked out when it is asked, as for `hearing`:
        // asked inside a copy of the thing one step ago, while a walk is built, it is not yet
        // the value)
        let ctx = ev.save();
        let of = one_field(ev, &alt, "watched").and_then(|x| ev.need(x, sp()));
        ev.restore(ctx);
        let of = of?;
        let set = super::forc::set_of_member(&of);
        let none = ev.none_value();
        let given = struct_of(ev, vec![("watched".into(), set.clone()), ("old".into(), V::union(vec![set.clone(), none])), ("new".into(), set)]);
        let kind = ev.name_value(i)?;
        out.push(ev.meet(kind, given, sp())?);
    }
    Ok(V::union(out))
}

/// A watch written in a pattern (`c: Changed: { watched: too_hot }`, `Changed: { watched: hot, new: true
/// }`), as the set of events its arm takes: the changes of that value. Its `watched` names which
/// value is watched (what the value takes, `hearing`) and is no test: a change is about the
/// value as it was at its step, and the arm takes every change of it the runtime makes (the
/// other fields it narrows, `new: true`, are tested). `None` when `s` is no watch: a struct
/// with `watched` narrowed that is a `Changed` (`changed`: the pattern before the sets reads the
/// library's `Changed`, else `s` says it is one by its `id`).
pub(crate) fn watch_in_pattern(ev: &mut Ev, s: &V, changed: bool) -> R<Option<V>> {
    let V::Struct(sv) = s else { return Ok(None) };
    if !sv.has("watched") {
        return Ok(None);
    }
    let Some(tag) = library_kind(ev, "Changed") else { return Ok(None) };
    if !changed {
        let is = sv.has("id") && matches!(one_field(ev, s, "id").and_then(|x| ev.need(x, sp())), Ok(V::Val(t)) if super::ops::same_value(&t, &tag));
        if !is {
            return Ok(None);
        }
    }
    // (the library's `Changed`, narrowed by what the watch itself narrows but `watched`: the fields
    // its own braces write, not those `Changed` leaves open)
    let Some(&i) = ev.lib_by_name.get("Changed") else { return Ok(None) };
    let kind = ev.name_value(i)?;
    let kind_lits: Vec<usize> = match &kind {
        V::Struct(k) => k.pieces.iter().filter_map(|p| match p {
            Piece::Lit { lit, .. } => Some(lit.key),
            _ => None,
        }).collect(),
        _ => Vec::new(),
    };
    let written = |f: &str| {
        sv.pieces.iter().any(|p| match p {
            Piece::Lit { lit, skip, .. } => !kind_lits.contains(&lit.key) && lit.written.contains(f) && !skip.contains(f),
            Piece::Given { name, .. } => name == f,
            _ => false,
        })
    };
    // (a `watched` the watch leaves as `Changed` has it is no watch)
    if !written("watched") {
        return Ok(None);
    }
    let mut fields = Vec::new();
    for f in field_order(sv) {
        if f == "watched" || f == "id" || !written(&f) {
            continue;
        }
        let x = one_field(ev, s, &f)?;
        if !matches!(x, V::Any) {
            fields.push((f, x));
        }
    }
    if fields.is_empty() {
        return Ok(Some(kind));
    }
    let given = struct_of(ev, fields);
    Ok(Some(ev.meet(kind, given, sp())?))
}

/// The id of a kind of event the library writes (`Changed: { id, … }`).
pub(crate) fn library_kind(ev: &mut Ev, name: &str) -> Option<Value> {
    let &i = ev.lib_by_name.get(name)?;
    let v = ev.name_value(i).ok()?;
    match one_field(ev, &v, "id").and_then(|x| ev.need(x, sp())) {
        Ok(V::Val(t @ Value::Tag(..))) => Some(t),
        _ => None,
    }
}

/// The `Changed`s the values watched send (`App::watch`): for each thing that handles events
/// and has an input, each `Changed` among the kinds it takes whose `watched` is a value, when that
/// value is not what it was the last time (`watched`; the first time, `old` is `None`).
fn changes(
    ev: &mut Ev,
    walked: &HashSet<String>,
    live_names: &HashSet<String>,
    pasts: &HashMap<String, Vec<(usize, Option<usize>, Rc<Vec<(String, Data)>>)>>,
    watched: &mut HashMap<String, Data>,
    known: &mut Known,
) -> R<Vec<Entry>> {
    let (ons, _) = walk(ev, walked, live_names, pasts)?;
    let (Some(changed), Some(none)) = (library_kind(ev, "Changed"), ev.library_tag("None")) else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for on in &ons {
        let V::Struct(sv) = &on.value else { continue };
        if !sv.has("id") {
            continue;
        }
        let Ok(V::Val(id @ Value::Tag(..))) = one_field(ev, &on.value, "id").and_then(|x| ev.need(x, sp())) else { continue };
        let hears = ev.hearing(sv)?;
        for alt in alternatives(ev, &hears)? {
            let V::Struct(a) = &alt else { continue };
            if !a.has("watched") || !a.has("id") {
                continue;
            }
            match one_field(ev, &alt, "id").and_then(|x| ev.need(x, sp())) {
                Ok(V::Val(t)) if super::ops::same_value(&t, &changed) => {}
                _ => continue,
            }
            // a value not narrowed (`watched` left as any value) is no value to watch
            let Ok(of) = one_field(ev, &alt, "watched") else { continue };
            let Ok(new) = data_of(ev, of, 1) else { continue };
            // the other fields it is narrowed by say which watch it is (`at` of a page's
            // part), and go with what it hears
            let mut extra = Vec::new();
            for f in field_order(a) {
                if ["id", "watched", "old", "new"].contains(&f.as_str()) {
                    continue;
                }
                let Ok(x) = one_field(ev, &alt, &f) else { continue };
                if let Ok(d) = data_of(ev, x, 1) {
                    extra.push((f, d));
                }
            }
            let key = format!("{}#{}", on.key, Data::Struct(extra.clone()));
            let old = watched.get(&key).cloned();
            if old.as_ref() == Some(&new) {
                continue;
            }
            watched.insert(key, new.clone());
            let target = thing_target(ev, &id, &on.value, known, &format!("`{}`", on.key))?;
            if target == Target::Outside {
                return Err(events_error(format!("`{}` watches a value with `Changed`, but has no list of events nothing narrows to take it in", on.key)));
            }
            let mut fields = vec![("id".to_string(), Data::Id(changed.clone()))];
            fields.extend(extra);
            fields.push(("watched".into(), new.clone()));
            fields.push(("old".into(), old.unwrap_or_else(|| Data::Id(none.clone()))));
            fields.push(("new".into(), new));
            out.push(Entry { place: None, from: None, reply_to: None, event: Data::Struct(fields), target, line: None });
        }
    }
    Ok(out)
}

/// What of a thing's past the program reads (DESIGN_EVENTS, "What is kept"): a value the
/// runtime runs is, one step ago, its copy in its `states` (`{ ..h, steps: ^steps[k..] }`),
/// and the runtime keeps of each step only the fields `postlude.past` chooses
/// (`graphlang.graph`), given the facts about each field found here from the program's text,
/// once, by what is written, never by a name's spelling: the fields of the library's
/// `Recurrence` and `EventHandler` whose members are copies of the value (their `history`,
/// `states`) or that are one (`state`),
/// what those copies write themselves (their steps), every field read through one of them
/// anywhere (`state.done`, `fold.history[2].last`, a walk of a history with what its
/// pattern and body read of each member), the fields read so only by their own statement,
/// and those whose statement reads a copy.
pub(crate) struct Keep {
    /// The fields kept as data at each step.
    kept: HashSet<String>,
    /// How many of a value's last steps are kept.
    pub steps: usize,
    /// The fields read by nothing (read through a copy only by their own statement, and
    /// named nowhere else: the library's `sent`) that the pass does not keep: one step ago,
    /// each is the set it is in, not worked out from the steps before (`inputs.rs`,
    /// `as_it_was_of`).
    pub unread: HashSet<String>,
}

impl Keep {
    pub(crate) fn of(ev: &mut Ev) -> R<Keep> {
        let mut copies = HashSet::new();
        let mut copy_writes = HashSet::new();
        // (a field that is one member of a list of copies, where it is one, is a copy too:
        // `state: match event { Init => None, _ => states[0] }`)
        let mut copy_ones = HashSet::new();
        for name in ["Recurrence", "EventHandler"] {
            let Some(key) = library_literal(ev, name) else { continue };
            let Some(lit) = ev.lits.get(&key) else { continue };
            for st in &lit.stmts {
                let Some(n) = st.left.as_name() else { continue };
                if let Some((b, _)) = member_read(&st.right) {
                    copy_ones.insert((n.name.to_string(), b));
                }
            }
            for st in &lit.stmts {
                let Some(n) = st.left.as_name() else { continue };
                let ast::ExprKind::ListFor(fo) = &st.right.kind else { continue };
                let ast::ExprKind::Struct { entries } = &fo.body.kind else { continue };
                if !entries.iter().any(|e| matches!(e, ast::Entry::Copy { .. })) {
                    continue;
                }
                copies.insert(n.name.to_string());
                for e in entries {
                    if let ast::Entry::Statement(s) = e {
                        if let Some(w) = s.left.as_name() {
                            copy_writes.insert(w.name.to_string());
                        }
                    }
                }
            }
        }
        let copy_ones: HashSet<String> = copy_ones.into_iter().filter(|(_, b)| copies.contains(b)).map(|(n, _)| n).collect();
        let is_copies = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Name(n) => copies.contains(n.name.as_str()),
            ast::ExprKind::Field { name, .. } => copies.contains(name.name.as_str()),
            _ => false,
        };
        // one copy: a member of a list of copies (`states[k]`), or a field that is one
        // (`state`)
        let is_copy = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Index { base: h, .. } => is_copies(h),
            ast::ExprKind::Name(n) | ast::ExprKind::Field { name: n, .. } => copy_ones.contains(n.name.as_str()),
            _ => false,
        };
        let mentions_copies = |e: &ast::Expr| {
            let mut found = false;
            e.each(&mut |x| match &x.kind {
                ast::ExprKind::Name(n) | ast::ExprKind::Field { name: n, .. } if copies.contains(n.name.as_str()) || copy_ones.contains(n.name.as_str()) => found = true,
                _ => {}
            });
            found
        };
        let mut read = HashSet::new();
        let mut reads_copies = HashSet::new();
        let mut look = |e: &ast::Expr| match &e.kind {
            // `states[k].f`, `state.f`
            ast::ExprKind::Field { base, name } => {
                if is_copy(base) {
                    read.insert(name.name.to_string());
                }
            }
            // a walk of a history: what its patterns and its body read of each member
            ast::ExprKind::ListFor(fo) | ast::ExprKind::StructFor(fo) if fo.clauses.iter().any(|c| is_copies(&c.list)) => {
                for c in &fo.clauses {
                    for p in std::iter::once(&c.pattern).chain(c.member.iter()) {
                        if let ast::PatternKind::Struct { fields } = &p.kind {
                            read.extend(fields.iter().map(|f| f.field.name.to_string()));
                        }
                    }
                }
                fo.body.each(&mut |b| {
                    if let ast::ExprKind::Field { name, .. } = &b.kind {
                        read.insert(name.name.to_string());
                    }
                });
            }
            // a field whose own statement reads a copy (`done: … state.done`)
            ast::ExprKind::Struct { entries } => {
                for en in entries {
                    let ast::Entry::Statement(st) = en else { continue };
                    if let ast::Left::Pattern(pat) = &st.left {
                        if mentions_copies(&st.right) {
                            reads_copies.extend(pat.names().iter().map(|n| n.name.to_string()));
                        }
                    }
                }
            }
            _ => {}
        };
        for d in &ev.defs {
            for src in &d.sources {
                let (Source::Stmt(st) | Source::Pat(st)) = src;
                st.each_expr(&mut look);
            }
        }
        // a field read through a copy only by its own statement (`sent: [one,
        // ..state.sent]`), and named nowhere else, is read by nothing
        let mut named: HashMap<String, usize> = HashMap::new();
        let mut own: HashMap<String, usize> = HashMap::new();
        let mut count = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Name(n) | ast::ExprKind::Field { name: n, .. } => *named.entry(n.name.to_string()).or_default() += 1,
            ast::ExprKind::Struct { entries } => {
                for en in entries {
                    let ast::Entry::Statement(st) = en else { continue };
                    let Some(f) = st.left.as_name() else { continue };
                    st.right.each(&mut |x| {
                        if let ast::ExprKind::Field { base, name } = &x.kind {
                            if name.name == f.name && is_copy(base) {
                                *own.entry(f.name.to_string()).or_default() += 1;
                            }
                        }
                    });
                }
            }
            _ => {}
        };
        for d in &ev.defs {
            for src in &d.sources {
                let (Source::Stmt(st) | Source::Pat(st)) = src;
                st.each_expr(&mut count);
            }
        }
        let alone: HashSet<String> = own.into_iter().filter(|(f, n)| named.get(f) == Some(n)).map(|(f, _)| f).collect();
        // the facts, one for each field any of them names, given to `postlude.past`
        let copies: HashSet<String> = copies.iter().chain(&copy_ones).cloned().collect();
        let mut names: Vec<&String> = copies.iter().chain(&copy_writes).chain(&read).chain(&alone).chain(&reads_copies).collect();
        names.sort();
        names.dedup();
        let b = |x: bool| if x { "true" } else { "false" };
        let fields: Vec<String> = names
            .iter()
            .map(|f| {
                format!(
                    "{{ name: {}, copies: {}, written: {}, read: {}, alone: {}, reads_copies: {} }}",
                    super::passes::quoted(f),
                    b(copies.contains(*f)),
                    b(copy_writes.contains(*f)),
                    b(read.contains(*f)),
                    b(alone.contains(*f)),
                    b(reads_copies.contains(*f)),
                )
            })
            .collect();
        let given = format!("{{ facts: [{}] }}", fields.join(", "));
        let (v, _) = ev.pass_answer_text("past", &given, sp())?;
        let bad = || events_error(format!("`postlude.past` gives `{v}`, not `{{ kept: [Str; _], steps: Int }}`"));
        let (Some(Data::List(fs)), Some(Data::Num(steps))) = (v.field("kept"), v.field("steps")) else { return Err(bad()) };
        let mut kept = HashSet::new();
        for f in fs {
            let Data::Text(t) = f else { return Err(bad()) };
            kept.insert(t.to_string());
        }
        let steps = steps.to_integer().try_into().map_err(|_| bad())?;
        let unread = alone.iter().filter(|f| !kept.contains(*f)).cloned().collect();
        Ok(Keep { kept, steps, unread })
    }

    /// Whether the past of a value keeps its field `f`: the pass's choice.
    fn keeps(&self, f: &str) -> bool {
        self.kept.contains(f)
    }
}

/// The fields of a `Recurrence` or an `EventHandler` as it is now, as plain data, for its
/// value one step later (`inputs.rs`, `Past`): those the keep policy keeps (`Keep`), each
/// worked out; one that cannot be kept as data is left out (it is worked out again where it
/// is read).
fn past_fields(ev: &mut Ev, v: &V, keep: &Keep) -> R<Vec<(String, Data)>> {
    let V::Struct(sv) = v else { return Ok(Vec::new()) };
    let mut own = library_written(ev, "Recurrence");
    own.extend(library_written(ev, "EventHandler"));

    let on = library_literal(ev, "EventHandler");
    let mut out = Vec::new();
    for f in field_order(sv) {
        if !keep.keeps(&f) {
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
        // a template is the text it is (`templates.rs`): kept as that text, as `data_of` keeps it
        V::Struct(sv) if super::templates::is_template(sv) => data_of(ev, v.clone(), depth).ok(),
        V::Struct(sv) => {
            if made_with(sv, on) {
                return Ok(None);
            }
            let series = made_with(sv, library_literal(ev, "Recurrence")) || made_with(sv, on);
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
pub(crate) fn one_field(ev: &mut Ev, v: &V, f: &str) -> R<V> {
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
                    out.push(d.name.to_string());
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
/// definitions that lead to `EventHandler` or `Recurrence`.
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
            kinds.insert(d.name.to_string());
        }
    }
    let (never, live) = never_live(ev);
    let mut walked: HashSet<String> = ev.defs[..ev.n_user].iter().map(|d| d.name.to_string()).collect();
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
            Data::Id(Value::Tag(t, _)) => Some(t.name.to_string()),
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
        Data::Num(r) => V::Val(Value::Num(std::rc::Rc::new(r.clone()))),
        Data::F64(x) => V::Val(Value::F64(*x)),
        Data::F32(x) => V::Val(Value::F32(*x)),
        Data::Text(t) => V::Val(Value::Str(t.clone())),
        Data::Id(v) => V::Val(v.clone()),
        Data::List(xs) => {
            let items = xs.iter().map(|x| value_of_data(ev, x)).collect();
            V::List(Rc::new(super::val::ListV { items, tail: None, known: Default::default() }))
        }
        Data::Struct(fs) => {
            // (equal parts are one value: a `Changed`'s `watched` and `new`)
            let mut fields: Vec<(String, V)> = Vec::with_capacity(fs.len());
            for (i, (n, x)) in fs.iter().enumerate() {
                let same = fs[..i].iter().position(|(_, y)| y == x).map(|j| fields[j].1.clone());
                let v = same.unwrap_or_else(|| value_of_data(ev, x));
                fields.push((n.clone(), v));
            }
            struct_of(ev, fields)
        }
    }
}

/// A struct of given fields, a value of the program as one written in it is.
fn struct_of(ev: &mut Ev, fields: Vec<(String, V)>) -> V {
    let pieces: Vec<Piece> = fields.into_iter().map(|(name, val)| Piece::Given { name: graph_syntax::book::Sym::from(name), val }).collect();
    V::Struct(StructV::new(pieces, None, &ev.made))
}

/// The number `n`, as a value.
fn num(n: usize) -> V {
    V::Val(Value::Num(std::rc::Rc::new(Rat::from_integer(n.into()))))
}

/// How many members a list has.
fn list_len(ev: &mut Ev, v: &V) -> R<usize> {
    let len = ev.get_field(v.clone(), "len", sp())?;
    let len = ev.need(len, sp())?;
    match &len {
        V::Val(Value::Num(n)) if n.is_integer() => Ok(n.to_integer().try_into().unwrap_or(0)),
        _ => Err(events_error("a list of events whose length is a set of many lengths".into())),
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

/// The input a thing `v` with the id `id` takes events in: its one input (a thing that handles
/// events); `Outside` for an `Entity` (a thing outside the program: `files`, a client, a
/// pager); else nothing takes an event sent to it.
fn thing_target(ev: &mut Ev, id: &Value, v: &V, known: &mut Known, what: &str) -> R<Target> {
    let fs = thing_inputs(ev, id, v, known);
    match fs.as_slice() {
        [] => {
            // (an address carried as data, `{ id }`, is a thing outside, as an `Entity` is)
            let entity = matches!(v, V::Struct(sv) if made_with(sv, library_literal(ev, "Entity")) || sv.fields().iter().all(|f| f == "id"));
            let handler = matches!(v, V::Struct(sv) if ev.handles_events_pub(sv));
            if entity && !handler {
                return Ok(Target::Outside);
            }
            let name = match id {
                Value::Tag(d, _) => d.name.to_string(),
                _ => "?".into(),
            };
            if handler {
                return Err(events_error(format!(
                    "{what} is sent to `{name}`, which steps over another list (its `events` is narrowed), so nothing can be sent to it"
                )));
            }
            Err(Error::new(
                "E-EVENTS-NOT-HANDLER",
                sp(),
                format!("{what} is sent to `{name}`, which is neither a thing that handles events nor an `Entity` outside the program"),
            )
            .with_because("an `id` is identity only: a thing takes events when it is an `EventHandler`")
            .with_help(format!("narrow it by `EventHandler` and match the kinds it takes: `{name}: …: EventHandler: {{ id, count: match event {{ Init => 0, Click => state.count + 1 }} }}`")))
        }
        [f] => Ok(Target::Input(InputId::Thing(id.clone(), f.clone()))),
        many => {
            let name = match id {
                Value::Tag(d, _) => d.name.to_string(),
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
    // (the thing it is sent to, when it is one: what it hears says which events it takes)
    let mut to_thing = None;
    let target = match target {
        Some(t) => t,
        None if sv.has("to") => {
            let to = ev.get_field(v.clone(), "to", sp())?;
            if let V::Struct(t) = &to {
                if ev.handles_events_pub(t) {
                    to_thing = Some(t.clone());
                }
            }
            address_target(ev, to, known, what)?
        }
        // no `to`: to the nearest thing around the one that sent it that takes it, as the
        // browser's events go to the nearest around the element they happen on; with none,
        // outside the program, to the host (OPEN_QUESTIONS 133, "Settled while building")
        None => match &from {
            Some((id, _)) => match nearest_taker(ev, id, &v, known, what)? {
                Some((t, target)) => {
                    to_thing = Some(t);
                    target
                }
                None => Target::Outside,
            },
            None => Target::Outside,
        },
    };
    // an event that went into a list keeps no `to` naming the list (the list holds it)
    if let (Target::Input(_), Data::Struct(fs)) = (&target, &mut event) {
        fs.retain(|(n, d)| n != "to" || matches!(d, Data::Struct(_)));
    }
    // what the input takes: an event outside its set is refused (for a thing that handles
    // events, outside the kinds it takes: those its `match event` names, or the set it narrows `event` to)
    if let Target::Input(i) = &target {
        let takes = match &to_thing {
            Some(t) => match ev.hearing(t) {
                Ok(h) if !watches(ev, &h)? => Some(h),
                _ => None,
            },
            None => ev.ins.as_ref().and_then(|ins| ins.takes(i)).cloned(),
        };
        if let Some(set) = takes {
            // (the event as it arrives: given its place, a whole number from 0, which the
            // set of what the input holds says it has)
            let arriving = match &v {
                V::Struct(s) if !s.has("place") => {
                    let placed = ev.placed();
                    match ev.meet(v.clone(), placed, sp())? {
                        V::Never => v.clone(),
                        m => m,
                    }
                }
                _ => v.clone(),
            };
            if matches!(ev.condition_fit(&arriving, &set, sp())?, super::val::Fit::No) {
                let shown = ev.set_text(&set, 0);
                return Err(Error::new(
                    "E-EVENTS-REFUSED",
                    sp(),
                    format!("{what} sends `{}` into `{}`, which takes `{shown}`", event_text(&event, None), known.name(i)),
                )
                .with_because("an input is a list of the events its set says; an event outside it does not fit")
                .with_help("match the kind where it is taken (`match event { …, Increment => … }`), or send the event elsewhere"));
            }
        }
    }
    Ok(Entry { place: None, from: from.map(|(id, _)| id), reply_to, event, target, line: None })
}

/// The nearest thing around the thing `from` (by its id's path: `todomvc → filters → all` is
/// inside `todomvc → filters`, then `todomvc`) that takes the event `v` (the kinds its `match
/// event`s name, or the set it narrows `event` to): where an event `from` sends with no `to` goes, with the
/// input it goes into. `None` when no thing around it takes it.
fn nearest_taker(ev: &mut Ev, from: &Value, v: &V, known: &mut Known, what: &str) -> R<Option<(Rc<StructV>, Target)>> {
    let Value::Tag(d, _) = from else { return Ok(None) };
    let steps: Vec<String> = d.name.split(" → ").map(str::to_string).collect();
    for n in (1..steps.len()).rev() {
        let around = steps[..n].join(" → ");
        let Some(thing) = ev.ins.as_ref().and_then(|i| i.things.get(&around)).cloned() else { continue };
        let V::Struct(sv) = &thing else { continue };
        if !ev.handles_events_pub(sv) {
            continue;
        }
        let takes = match ev.hearing(sv) {
            Ok(h) if !watches(ev, &h)? => h,
            _ => continue,
        };
        let arriving = match v {
            V::Struct(s) if !s.has("place") => {
                let placed = ev.placed();
                match ev.meet(v.clone(), placed, sp())? {
                    V::Never => v.clone(),
                    m => m,
                }
            }
            _ => v.clone(),
        };
        if matches!(ev.condition_fit(&arriving, &takes, sp())?, super::val::Fit::No) {
            continue;
        }
        let Some(id) = thing_id(ev, &thing) else { continue };
        let target = thing_target(ev, &id, &thing, known, what)?;
        return Ok(Some((sv.clone(), target)));
    }
    Ok(None)
}

/// The value as plain data: every field worked out. A field `to` that holds a thing is kept as
/// its address (`{ id }`): an address is all an event needs of where it goes.
pub(crate) fn data_of(ev: &mut Ev, v: V, depth: usize) -> R<Data> {
    if depth > 64 {
        return Err(events_error("an event holds a value too deep to keep".into()));
    }
    let v = match v {
        // a template that is a text is the text it is (`templates.rs`)
        V::Struct(_) => ev.as_text(v, sp())?,
        // a list made a member at a time is read a member at a time (below): needed whole, it
        // would be the set it is in (a page's keyed rows, `[[k, …] for [k, row] in pairs]`)
        V::Gen(..) => v,
        other => ev.need(other, sp())?,
    };
    Ok(match &v {
        V::Val(Value::Num(r)) => Data::Num(num_rational::BigRational::clone(&r.clone())),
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
                    Err(e) if e.code == "E-EVENTS-MANY-VALUES" && f != "to" => {}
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
                "E-EVENTS-MANY-VALUES",
                sp(),
                format!("an event holds a set of many values (`{shown}`): an event is plain data, one value"),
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

/// A struct's fields in the order its pieces write them. A field given its value where a
/// literal writes it (a copy or a meet taking a field as it was, `settled_fields`; a value one
/// step ago, `as_it_was`) is where that literal writes it, as when it is worked out there. A
/// statement about the struct itself (`fields[k for …]: v`, `self: X`) gives its fields where
/// it is written: they are the pieces after its literal (`Ev::lit`, what the braces say of the
/// struct is met with it last), and the literal's statements written after it come after them,
/// before the next literal.
fn field_order(sv: &StructV) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // (a literal's names written after a statement about the struct itself, waiting for the
    // fields that statement gives)
    let mut after: Vec<String> = Vec::new();
    let all = sv.fields();
    let written_here = |n: &str| {
        sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, skip, .. } if lit.written.contains(n) && !skip.contains(n)))
    };
    // (the fields given a value that a literal writes, and no literal works out)
    let given_at_lit: Vec<&Sym> = sv
        .pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => Some(name),
            _ => None,
        })
        .filter(|n| !written_here(n) && sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.written.contains(n.as_str()))))
        .collect();
    let place = |out: &mut Vec<String>, after: &mut Vec<String>| {
        for n in after.drain(..) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    };
    for p in &sv.pieces {
        match p {
            Piece::Lit { lit, skip, .. } => {
                place(&mut out, &mut after);
                for (i, st) in lit.stmts.iter().enumerate() {
                    if let ast::Left::Pattern(pat) = &st.left {
                        let later = !lit.whole.is_empty() && i >= lit.whole_at;
                        for n in pat.names() {
                            if (!skip.contains(n.name.as_str()) || given_at_lit.iter().any(|q| **q == n.name)) && all.contains(n.name.as_str()) && !out.iter().chain(after.iter()).any(|q| *q == n.name) {
                                if later {
                                    after.push(n.name.to_string());
                                } else {
                                    out.push(n.name.to_string());
                                }
                            }
                        }
                    }
                }
            }
            Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => {
                if all.contains(name.as_str()) && !out.iter().chain(after.iter()).any(|q| *q == *name) && !given_at_lit.contains(&name) {
                    out.push(name.to_string());
                }
            }
            Piece::Rule(_) => {}
        }
    }
    place(&mut out, &mut after);
    for f in all {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// The program's statements that can hold no piece, whatever the events: those whose
/// definitions name nothing that leads, through the definitions it names, to `EventHandler` or
/// `Recurrence`. A piece is reached only through a name, so a statement none of whose names leads
/// there holds none. A name is counted as it is used (`vol.rs`, `names_leading_to`): one a
/// definition's own braces, arms or `for`s make is not a mention (a field of a struct it
/// narrows still is: counting it only walks more). With the definitions that do lead there.
fn never_live(ev: &Ev) -> (HashSet<String>, HashSet<String>) {
    let mut refs: HashMap<String, HashSet<String>> = HashMap::new();
    for d in &ev.defs {
        let names = refs.entry(d.name.to_string()).or_default();
        for s in &d.sources {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            names.extend(super::strict::stmt_free_names(st));
        }
    }
    let mut live: HashSet<String> = ["EventHandler", "Recurrence"].iter().map(|s| s.to_string()).collect();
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
    let never = ev.defs[..ev.n_user].iter().map(|d| d.name.to_string()).filter(|n| !live.contains(n)).collect();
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
pub(crate) fn narrowed_in(st: &ast::Statement, out: &mut HashSet<String>) {
    st.each_expr(&mut |e| {
        if let ast::ExprKind::Binary { op: ast::BinOp::Both, left, right, .. } = &e.kind {
            for side in [left, right] {
                if let ast::ExprKind::Name(n) = &side.kind {
                    out.insert(n.name.to_string());
                }
            }
        }
    })
}

/// The key of the struct literal a library definition is written with (`EventHandler`).
pub(crate) fn library_literal(ev: &Ev, name: &str) -> Option<usize> {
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

/// An event of an input nothing reads any more (`Reads`): its kind (`id`) and its `place`,
/// which say what it is and where it is in the run, kept; every other field the set it is
/// in, `_` (DESIGN_EVENTS, "What is kept": what can no longer change any output is let go of).
fn let_go_of(v: &V, made: &super::val::Made) -> V {
    let V::Struct(sv) = v else { return v.clone() };
    if !sv.pieces.iter().all(|p| matches!(p, Piece::Given { .. })) {
        return v.clone();
    }
    let pieces = sv
        .pieces
        .iter()
        .map(|p| match p {
            Piece::Given { name, val } if name == "id" || name == "place" => Piece::Given { name: name.clone(), val: val.clone() },
            Piece::Given { name, .. } => Piece::Given { name: name.clone(), val: V::Any },
            other => other.clone(),
        })
        .collect();
    V::Struct(StructV::new(pieces, None, made))
}

/// What the program reads of a thing's input (DESIGN_EVENTS, "What is kept"): the keep
/// policy for inputs, found once from the program's text. A thing's input is every event
/// sent to it, newest first; when nothing reads more of it than its newest few members and
/// its length, each older member is let go of (`let_go_of`: its kind and place, every other
/// field the set it is in): an input "grows forever in meaning; what is stored is only what
/// can still matter". (Not the input's set itself: a list holding a set is a set of lists,
/// and every field worked out from it would be a value not known.)
///
/// The names that read an input are its field (`events`) and the fields of the library's
/// `EventHandler` worked out from it (`steps`, `states`, `state`, `sent`, …: those whose statements
/// mention one already, found from the library's literal, not spelt). A read is bounded when
/// it is `x.len`, `x[n]` with `n` written (`states[0].done`), a field that is one such member
/// (`state.done`), or a `match` on `x` whose
/// every arm is a list pattern with no name for the rest (`[e, ..]`). Any other read in the
/// braces of a literal makes that literal's things keep every event; a field read
/// (`row.events`) in the program's own text that is not bounded, or a read outside any
/// braces, makes every thing keep every event (which thing it reads is not known from the
/// text). The library's own field reads are of its own parts (`Throttled`'s `fold.history`)
/// and count for its literal only.
pub(crate) struct Reads {
    /// The literals (by key) whose braces read an input's names unbounded.
    whole: HashSet<usize>,
    /// The deepest member a bounded read reads (`state`, `states[0]`: 2), over the whole program.
    depth: usize,
    /// A read that may be of any thing's input, unbounded: nothing is let go of.
    every: bool,
    /// The library's `EventHandler` literal: the meaning of the names, not a reader.
    handler: Option<usize>,
    /// The input's field and the handler's fields worked out from it.
    pub(crate) names: HashSet<String>,
}

impl Reads {
    pub(crate) fn of(ev: &Ev) -> Reads {
        let handler = library_literal(ev, "EventHandler");
        // the names worked out from the input: those of the handler's statements that mention
        // the input's field, or one of them, in turn
        let mut names: HashSet<String> = HashSet::new();
        names.insert("events".to_string());
        let mut stmts: Vec<(String, *const ast::Expr)> = Vec::new();
        if let Some(key) = handler {
            for d in &ev.defs {
                for src in &d.sources {
                    let (Source::Stmt(st) | Source::Pat(st)) = src;
                    st.right.each(&mut |e| {
                        if e as *const ast::Expr as usize == key {
                            if let ast::ExprKind::Struct { entries } = &e.kind {
                                for en in entries {
                                    if let ast::Entry::Statement(s) = en {
                                        if let Some(n) = s.left.as_name() {
                                            stmts.push((n.name.to_string(), &s.right as *const ast::Expr));
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            }
        }
        // (SAFETY of the pointers: the statements are the program's, alive with `ev`)
        let stmts: Vec<(String, &ast::Expr)> = stmts.into_iter().map(|(n, e)| (n, unsafe { &*e })).collect();
        // the handler's lists of copies of itself, each with how many steps ago its first
        // member is (`states: [{ ..h, steps: ^steps[k + 1..] } for k in 0..…]`: 1, the steps
        // its first copy leaves out), and its fields that are one member of such a list, with
        // how deep that member reads (`state: states[0]`: 2)
        let number = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Number(x) => x.text.parse::<usize>().ok(),
            _ => None,
        };
        let mut first_ago: HashMap<String, usize> = HashMap::new();
        for (n, right) in &stmts {
            let ast::ExprKind::ListFor(fo) = &right.kind else { continue };
            let ast::ExprKind::Struct { entries } = &fo.body.kind else { continue };
            if !entries.iter().any(|e| matches!(e, ast::Entry::Copy { .. })) {
                continue;
            }
            let from = match fo.clauses.first().map(|c| &c.list.kind) {
                Some(ast::ExprKind::Range { from, .. }) => number(from).unwrap_or(0),
                _ => 0,
            };
            // (what each copy's steps leave out beyond `k`: `^steps[k + 1..]`)
            let mut past = 0;
            for en in entries {
                let ast::Entry::Statement(st) = en else { continue };
                st.right.each(&mut |x| {
                    if let ast::ExprKind::Slice { from: Some(f), .. } = &x.kind {
                        if let ast::ExprKind::Binary { op: ast::BinOp::Add, right, .. } = &f.kind {
                            past = past.max(number(right).unwrap_or(0));
                        }
                    }
                });
            }
            first_ago.insert(n.clone(), from + past);
        }
        loop {
            let before = names.len();
            for (n, right) in &stmts {
                if names.contains(n) {
                    continue;
                }
                let mut mentions = false;
                right.each(&mut |e| match &e.kind {
                    ast::ExprKind::Name(m) | ast::ExprKind::Outer { name: m, .. } if names.contains(m.name.as_str()) => mentions = true,
                    _ => {}
                });
                if mentions {
                    names.insert(n.clone());
                }
            }
            if names.len() == before {
                break;
            }
        }
        // the handler's fields that are one member of a list worked out from the input, with
        // how deep that member reads: one of its copies (`state: states[0]`: 2), or of its
        // steps (`event: Init | in steps[0..1]`: 1)
        let mut one_deep: HashMap<String, usize> = HashMap::new();
        for (n, right) in &stmts {
            let Some((b, k)) = member_read(right) else { continue };
            if let Some(from) = first_ago.get(&b) {
                one_deep.insert(n.clone(), from + k + 1);
            } else if names.contains(&b) {
                one_deep.insert(n.clone(), k + 1);
            }
        }
        let occurrence = |e: &ast::Expr| match &e.kind {
            ast::ExprKind::Name(n) | ast::ExprKind::Outer { name: n, .. } => names.contains(n.name.as_str()),
            ast::ExprKind::Field { name, .. } => names.contains(name.name.as_str()),
            _ => false,
        };
        let mut r = Reads { whole: HashSet::new(), depth: 0, every: false, handler, names: HashSet::new() };
        for d in &ev.defs {
            for src in &d.sources {
                let (Source::Stmt(st) | Source::Pat(st)) = src;
                // the bounded reads, with how deep each reads
                let mut bounded: HashMap<usize, usize> = HashMap::new();
                st.each_expr(&mut |e| match &e.kind {
                    ast::ExprKind::Field { base, name } if name.name == "len" && occurrence(base) => {
                        bounded.insert(&**base as *const ast::Expr as usize, 0);
                    }
                    ast::ExprKind::Index { base, index } if occurrence(base) => {
                        if let ast::ExprKind::Number(n) = &index.kind {
                            if let Ok(k) = n.text.parse::<usize>() {
                                let from = match &base.kind {
                                    ast::ExprKind::Name(b) | ast::ExprKind::Outer { name: b, .. } | ast::ExprKind::Field { name: b, .. } => first_ago.get(b.name.as_str()).copied().unwrap_or(0),
                                    _ => 0,
                                };
                                bounded.insert(&**base as *const ast::Expr as usize, from + k + 1);
                            }
                        }
                    }
                    // the newest members, written out (`steps[0..1]`): as deep as the last
                    ast::ExprKind::Slice { base, from, to: Some(to) } if occurrence(base) && from.as_ref().is_none_or(|f| number(f).is_some()) => {
                        if let Some(k) = number(to) {
                            let from = match &base.kind {
                                ast::ExprKind::Name(b) | ast::ExprKind::Outer { name: b, .. } | ast::ExprKind::Field { name: b, .. } => first_ago.get(b.name.as_str()).copied().unwrap_or(0),
                                _ => 0,
                            };
                            bounded.insert(&**base as *const ast::Expr as usize, from + k);
                        }
                    }
                    // a field that is one copy (`state`): as deep as that copy reads
                    ast::ExprKind::Name(b) | ast::ExprKind::Outer { name: b, .. } | ast::ExprKind::Field { name: b, .. } if one_deep.contains_key(b.name.as_str()) => {
                        bounded.insert(e as *const ast::Expr as usize, one_deep[b.name.as_str()]);
                    }
                    ast::ExprKind::Match { subject, arms } if occurrence(subject) => {
                        let mut most = Some(0);
                        for a in arms {
                            match &a.pattern.kind {
                                ast::PatternKind::Any => {}
                                ast::PatternKind::List { items, rest } if rest.as_ref().is_none_or(|p| matches!(p.kind, ast::PatternKind::Any)) => {
                                    most = most.map(|m: usize| m.max(items.len()));
                                }
                                _ => most = None,
                            }
                        }
                        if let Some(m) = most {
                            bounded.insert(&**subject as *const ast::Expr as usize, m);
                        }
                    }
                    _ => {}
                });
                let mut unbounded: HashSet<usize> = HashSet::new();
                st.each_expr(&mut |e| {
                    if !occurrence(e) {
                        return;
                    }
                    let at = e as *const ast::Expr as usize;
                    match bounded.get(&at) {
                        Some(&k) => r.depth = r.depth.max(k),
                        None => {
                            if !d.lib && matches!(e.kind, ast::ExprKind::Field { .. }) {
                                r.every = true;
                            }
                            unbounded.insert(at);
                        }
                    }
                });
                if unbounded.is_empty() {
                    continue;
                }
                // each unbounded read counts for every literal around it
                let mut placed: HashSet<usize> = HashSet::new();
                st.each_expr(&mut |s| {
                    if let ast::ExprKind::Struct { .. } = &s.kind {
                        let key = s as *const ast::Expr as usize;
                        s.each(&mut |x| {
                            let at = x as *const ast::Expr as usize;
                            if unbounded.contains(&at) {
                                r.whole.insert(key);
                                placed.insert(at);
                            }
                        });
                    }
                });
                if !d.lib && placed.len() < unbounded.len() {
                    r.every = true;
                }
            }
        }
        r.names = names;
        r
    }

    /// How many of the newest members of the input `id` its thing can read, when it reads no
    /// more (`None`: every member may be read). Each step of the thing, and its copies one
    /// and two steps ago (`states[k]`, given what they were), read as deep as the program's
    /// deepest bounded read; the events of one round are newer still.
    fn depth_of(&self, ev: &mut Ev, id: &InputId) -> Option<usize> {
        if self.every {
            return None;
        }
        let InputId::Thing(Value::Tag(d, _), f) = id else { return None };
        let sv = match ev.ins.as_ref()?.things.get(&d.name)? {
            V::Struct(sv) => sv.clone(),
            _ => return None,
        };
        if sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if Some(lit.key) != self.handler && self.whole.contains(&lit.key))) {
            return None;
        }
        // (with a rate, what it steps over is made of the whole input)
        let steps = ev.field(&sv, "steps", sp()).ok()?;
        let received = ev.field(&sv, f, sp()).ok()?;
        match (&steps, &received) {
            (V::List(a), V::List(b)) if Rc::ptr_eq(a, b) => {}
            _ => return None,
        }
        Some(2 * self.depth + 4)
    }
}

/// The list and the position of the one member of a list `e` reads, written out (`states[0]`
/// in `match event { Init => None, _ => states[0] }`): a field that is that member where it
/// is one.
fn member_read(e: &ast::Expr) -> Option<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    e.each(&mut |x| match &x.kind {
        ast::ExprKind::Index { base, index } => {
            if let (ast::ExprKind::Name(b), ast::ExprKind::Number(k)) = (&base.kind, &index.kind) {
                if let Ok(k) = k.text.parse::<usize>() {
                    found.push((b.name.to_string(), k));
                }
            }
        }
        // (a member of the first ones, `in steps[0..1]`: the last of them)
        ast::ExprKind::Slice { base, from, to: Some(to) } => {
            let from_zero = match from.as_deref().map(|f| &f.kind) {
                None => true,
                Some(ast::ExprKind::Number(n)) => n.text == "0",
                _ => false,
            };
            if let (ast::ExprKind::Name(b), ast::ExprKind::Number(k), true) = (&base.kind, &to.kind, from_zero) {
                if let Ok(k) = k.text.parse::<usize>() {
                    if k > 0 {
                        found.push((b.name.to_string(), k - 1));
                    }
                }
            }
        }
        _ => {}
    });
    match found.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

fn made_with(sv: &StructV, key: Option<usize>) -> bool {
    let Some(key) = key else { return false };
    sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, .. } if lit.key == key))
}

/// An `EventHandler` the walk found, with the nearest thing around it (its id and value).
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

/// The `EventHandler`s and `Recurrence`s of the program, in the order first reached. Each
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
            on: library_literal(ev, "EventHandler"),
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
    /// definition that leads to `EventHandler` or `Recurrence`, or it was given as a value.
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
                Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } => {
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
                                path = d.name.to_string();
                            }
                            thing = Some((t, v.clone()));
                        }
                        // an id made at a place no statement names (an `id[k]` in the braces
                        // of a list's member, `id[0]` of a piece): no statement makes the
                        // thing, so it lives where it is reached, and is known by the path that
                        // reaches it
                        V::Val(t @ Value::Tag(..)) if !names_statement(ev, &id_root(&t)) => {
                            thing = Some((t, v.clone()));
                        }
                        // an event, a thing that lives elsewhere, or a kind's id not given
                        _ => return Ok(()),
                    }
                    // (what its address stands for, for a host: `BookProgram::thing_named`)
                    if let (Some((Value::Tag(d, _), _)), Some(ins)) = (&thing, ev.ins.as_mut()) {
                        ins.things.insert(d.name.to_string(), v.clone());
                    }
                }
                let place = sv.place.borrow().as_ref().map(|p| p.key);
                if let Some(p) = place {
                    // a copy of a value it is inside (`history`)
                    if holders.contains(&p) {
                        return Ok(());
                    }
                }
                // a thing that handles events: its fields are walked as any value's (the pieces
                // its rate is made with, those it holds)
                if made_with(sv, self.on) {
                    if !self.seen.insert(path.clone()) {
                        return Ok(());
                    }
                    self.ons.push(LiveOn { key: path.clone(), value: v.clone(), thing: thing.clone() });
                }
                let only = None;
                // (a thing that handles events is one step by step too; it was marked seen above)
                let handler = made_with(sv, self.on);
                if handler || (made_with(sv, self.series) && self.seen.insert(path.clone())) {
                    // this value, one step ago, is as it was then
                    if let Some(kept) = self.pasts.get(&path) {
                        let pasts: Vec<Past> = kept
                            .iter()
                            .map(|(len, newest, fields)| {
                                let fs: Vec<(String, V)> = fields.iter().map(|(n, d)| (n.clone(), value_of_data(ev, d))).collect();
                                (*len, *newest, Rc::new(fs))
                            })
                            .collect();
                        let pasts = Rc::new(pasts);
                        // (given by its place first: settling the value it stands for among
                        // those needed before looks at what that one worked out from its
                        // steps, its `sent`, which reads one step ago)
                        let own = Rc::as_ptr(sv) as usize;
                        // (one given its past in an earlier round is the same value, held by a
                        // name not worked out again since: `Inputs::new_round`)
                        let fresh = ev.ins.as_ref().is_some_and(|i| !i.pasts.contains_key(&own));
                        if let Some(ins) = ev.ins.as_mut() {
                            if fresh {
                                ins.pasts.insert(own, (pasts.clone(), Rc::from("steps")));
                                ins.held.insert(own, Rc::downgrade(sv));
                            }
                            if let Some(p) = sv.place.borrow().as_ref().filter(|p| p.named()) {
                                ins.past_places.entry(p.key).or_insert(own);
                            }
                        }
                        // (the value it stands for among those needed before, when it has
                        // been found: a copy of it reads that one's past, `inputs.rs`. One not
                        // looked for is not looked for here: its key is the whole of what it
                        // holds, a page's view)
                        let canon = super::inputs::canonical(sv);
                        let key = Rc::as_ptr(&canon) as usize;
                        // (given its past by an earlier look of this walk: as it is)
                        let new = if key == own { fresh } else { ev.ins.as_ref().is_some_and(|i| !i.pasts.contains_key(&key)) };
                        if let (false, Some(ins)) = (new || key == own, ev.ins.as_mut()) {
                            if let Some(p) = canon.place.borrow().as_ref().filter(|p| p.named()) {
                                ins.past_places.insert(p.key, key);
                            }
                        }
                        if let (true, Some(ins)) = (new, ev.ins.as_mut()) {
                            ins.pasts.insert(key, (pasts, Rc::from("steps")));
                            ins.held.insert(key, Rc::downgrade(&canon));
                            if let Some(p) = canon.place.borrow().as_ref().filter(|p| p.named()) {
                                ins.past_places.insert(p.key, key);
                            }
                            // what was worked out of it before it was known to be one the
                            // runtime runs (a list holding it is checked for empty members,
                            // field by field) is worked out again: its value one step ago is as
                            // it was
                            for s in [sv.clone(), canon] {
                                let given = s.key_given();
                                s.memo.borrow_mut().retain(|f, _| f.prefix == 0 && given.iter().any(|g| **g == *f.field));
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
                    // (the events of its input, and the lists the library works out from them,
                    // its steps, copies and what it sent, hold no thing the program makes)
                    if matches!(x, V::List(_) | V::Gen(..) | V::Seq(_)) && ev.ins.as_ref().is_some_and(|i| i.from_input.contains(&f)) {
                        continue;
                    }
                    // a list made of parts (`[p for n in ns for p in n.parts]` over several
                    // lists) is kept as a value not known when read as one field; its parts,
                    // worked out again, are the list
                    if let V::Res(..) = &x {
                        if let Ok(V::Seq(seq)) = ev.field_statements(sv, &f, sp(), false) {
                            match seq_items(ev, &seq) {
                                Some(items) => x = V::List(Rc::new(super::val::ListV { items, tail: None, known: Default::default() })),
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
