//! The event runtime over the evaluator (book, "State"; `DESIGN_EVENTS.md`): Rust creates the
//! app once, then hands it one event at a time, and the app answers with the events it sends
//! to things outside the program.
//!
//! ```ignore
//! let (mut app, first) = App::new(src)?;           // hands in `Start`
//! let out = app.handle("OnClick: { to: panel }")?;  // one event, and what it caused
//! ```
//!
//! What the runtime does is only what the library (`events.graph`) cannot say: it keeps the
//! log, `events`, and gives it to the program; it delivers each event, by appending it; and it
//! runs `Watch`es. Who hears an event is the library's `Receiver`, worked out by the
//! evaluator; what a sender sends is its `events_out`, worked out by the evaluator.
//!
//! # A run
//!
//! A handed-in event is appended to the log. Then each event of the log not yet handled is
//! handled in turn: every `Sender` whose `handled` gained it (the events it receives, or a
//! `Machine`'s steps, `events.graph`'s `Handling`) sends its `events_out`, appended
//! after it, senders in the order each is first reached (statements in written order, and
//! within one, depth first). So all answers to one event come before any answer to those
//! answers. When none is left, every `Watch` compares its value with what it last saw, and
//! each that changed sends `on_change: { old, new }` to the thing that declared it (in the
//! order the watches were reached); those are handled the same way, until nothing changes.
//! Past the limit for one handed-in event, the run stops with an error naming the event.
//!
//! # What a step sees
//!
//! Handling the event at place `k` of the log works the program out with the log as it was up
//! to and including that event (`program_at(k + 1)`): every other thing is as it was with
//! everything earlier in the log done. The program is compiled again for each such log: what
//! the evaluator worked out for one log is not reused for another, and the ids the program
//! makes (`Id`s, which no text can write) are carried from one compile to the next, so a thing
//! is the same thing in all of them.
//!
//! # Where listeners are
//!
//! The things that may hear an event are found by walking the program's values from its
//! statements, in written order, through fields and list members. A statement another
//! statement narrows (`counter: Counter: { id }` narrows `Counter`) is a definition, not a
//! thing, and is not walked. The walk does not enter:
//!
//! - a struct whose `id` was made elsewhere: an event (its kind's id), or a thing that lives at
//!   its own place and is found there (a counter shown in a page's body);
//! - a copy of a value it is inside (`before`, `states`): a copy keeps its place.
//!
//! What it reaches made with `Receiver`, `Sender` or `Watch` is live.

use super::eval::{Ev, IdKey, Source, R};
use super::include::Files;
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
    fn bool(&self) -> Option<bool> {
        match self {
            Data::Id(Value::Tag(t, None)) if t.id == 0 => Some(true),
            Data::Id(Value::Tag(t, None)) if t.id == 1 => Some(false),
            _ => None,
        }
    }

    /// The value written so that a program can read it back, each id as a name the host gives
    /// (`given`), since no text can write an id.
    fn source(&self, given: &mut HashMap<String, V>) -> R<String> {
        Ok(match self {
            Data::Num(r) => {
                if r.is_integer() {
                    format!("({})", r.numer())
                } else {
                    format!("({} / {})", r.numer(), r.denom())
                }
            }
            Data::F64(_) | Data::F32(_) => {
                let v = match self {
                    Data::F64(f) => Value::F64(*f),
                    Data::F32(f) => Value::F32(*f),
                    _ => unreachable!(),
                };
                format!("({})", super::show::fmt_value(&v))
            }
            Data::Text(s) => super::show::fmt_value(&Value::Str(s.clone())),
            Data::Id(v) => match self.bool() {
                Some(b) => b.to_string(),
                None => {
                    let Value::Tag(t, None) = v else {
                        return Err(Error::new("E-EVENTS", Span::call_site(), "an event holds an old-style tag with a payload".to_string()));
                    };
                    let name = format!("__id_{}", t.id);
                    given.insert(name.clone(), V::Val(v.clone()));
                    name
                }
            },
            Data::List(xs) => {
                let parts: R<Vec<String>> = xs.iter().map(|x| x.source(given)).collect();
                format!("[{}]", parts?.join(", "))
            }
            Data::Struct(fs) => {
                if fs.is_empty() {
                    return Ok("{}".to_string());
                }
                let mut parts = Vec::new();
                for (n, x) in fs {
                    if !n.chars().all(|c| c.is_alphanumeric() || c == '_') || n.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                        return Err(Error::new(
                            "E-EVENTS",
                            Span::call_site(),
                            format!("an event holds a struct with a field `{n}`, which the runtime cannot write back yet"),
                        ));
                    }
                    parts.push(format!("{n}: {}", x.source(given)?));
                }
                format!("{{ {} }}", parts.join(", "))
            }
        })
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

/// Where an event goes.
#[derive(Clone, PartialEq)]
enum To {
    /// A thing, by its id.
    Thing(Value),
    /// A channel.
    Topic(Rc<str>),
}

/// One event of the log.
#[derive(Clone)]
struct Entry {
    /// Who sent it: its id, or `None` for what the host handed in and what the runtime sends
    /// for a watch.
    from: Option<Value>,
    event: Data,
    to: To,
    /// Whether it is for the host: addressed to a thing no live receiver is.
    outside: bool,
}

/// An event the program sent to a thing outside it, for the host to carry out.
#[derive(Clone)]
pub struct Sent {
    /// The id of who sent it, when it has one: a reply goes back there (`App::reply`).
    pub from: Option<Data>,
    /// The event, with its `to`.
    pub event: Data,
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

/// An event written as the design writes it: `Read: { to: files, path: "a.txt" }`.
fn event_text(e: &Data) -> String {
    let kind = e.kind().unwrap_or_else(|| "?".into());
    let mut parts = Vec::new();
    if let Some(t) = e.field("to") {
        parts.push(format!("to: {}", address_name(t)));
    }
    if let Data::Struct(fs) = e {
        for (n, x) in fs {
            if n != "id" && n != "to" {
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
        write!(f, "{}", event_text(&self.event))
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

/// A program running on events: the log so far and what the runtime remembers.
pub struct App {
    source: String,
    dir: Option<PathBuf>,
    files: Files,
    /// The statements not walked for live values: those other statements narrow
    /// (definitions, not things), and those that can hold none (`never_live`).
    kinds: HashSet<String>,
    ids: Ids,
    log: Vec<Entry>,
    /// How many events each live sender had handled (its `handled`) at the last event.
    heard: HashMap<String, usize>,
    /// What each watch last saw, and the value it was (a value the same as it now, as the
    /// evaluator keeps one, is not looked at again).
    watched: HashMap<String, (Data, V)>,
    limit: usize,
    /// Whether the program is compiled again for each log (the runtime as first built, kept
    /// to check the other against: `App::recompiling`), rather than kept, the log growing in
    /// it (`vol.rs`).
    recompile: bool,
    /// Each event of the log as a value of the kept program, as far as it was given.
    values: Vec<V>,
    /// The program compiled for the log up to a length, and the length up to which it is the
    /// program still (the events after it heard by no live receiver).
    at: Option<(usize, BookProgram)>,
    valid_to: usize,
    /// What the live receivers of the program at `at` hear, found by the last step.
    hearing: Option<Hearing>,
    /// The definitions that lead to `Receiver`, `Sender`, `Watch` or `events` (`never_live`).
    live_names: HashSet<String>,
}

/// The addresses the live receivers of a program hear: their own ids, and what they list in
/// `listens_to` (a thing's id, an id, a channel).
#[derive(Default)]
struct Hearing {
    ids: HashSet<Value>,
    topics: HashSet<Rc<str>>,
}

impl Hearing {
    fn add(&mut self, ev: &mut Ev, l: &Live) -> R<()> {
        if let Some(id) = &l.id {
            self.ids.insert(id.clone());
        }
        let V::Struct(sv) = &l.value else { return Ok(()) };
        if !sv.has("listens_to") {
            return Ok(());
        }
        let ls = ev.get_field(l.value.clone(), "listens_to", sp())?;
        let Data::List(ls) = data_of(ev, ls, 0)? else { return Ok(()) };
        for a in ls {
            match a {
                Data::Text(t) => {
                    self.topics.insert(t);
                }
                Data::Id(i) => {
                    self.ids.insert(i);
                }
                d @ Data::Struct(_) => {
                    if let Some(Data::Id(i)) = d.field("id") {
                        self.ids.insert(i.clone());
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn hears(&self, to: &To) -> bool {
        match to {
            To::Thing(id) => self.ids.contains(id),
            To::Topic(t) => self.topics.contains(t),
        }
    }
}

/// A thing the walk found.
struct Live {
    /// Its id's name when it has one, else its path from the statement.
    key: String,
    value: V,
    id: Option<Value>,
    receiver: bool,
    sender: bool,
}

/// A watch the walk found, with the thing that declared it.
struct LiveWatch {
    key: String,
    watch: V,
    thing: Option<Value>,
    /// The statement it is in, for the error when there is no thing.
    statement: String,
}

const MAX_WALK_DEPTH: usize = 200;

thread_local! { pub static TRACE: std::cell::RefCell<HashMap<&'static str, (f64, usize)>> = std::cell::RefCell::new(HashMap::new()); }
pub fn trace_add(k: &'static str, t: std::time::Instant) { let d = t.elapsed().as_secs_f64()*1e3; TRACE.with(|m| { let mut m = m.borrow_mut(); let e = m.entry(k).or_insert((0.0,0)); e.0 += d; e.1 += 1; }); }
pub fn trace_count(k: &'static str, n: usize) { TRACE.with(|m| { let mut m = m.borrow_mut(); let e = m.entry(k).or_insert((0.0,0)); e.0 += n as f64; e.1 += 1; }); }
pub fn profile_take() -> Vec<(String, u64)> { super::eval::profile_take() }
pub fn trace_take() -> Vec<(&'static str, f64, usize)> { TRACE.with(|m| { let mut v: Vec<_> = m.borrow_mut().drain().map(|(k,(t,n))| (k,t,n)).collect(); v.sort_by(|a,b| b.1.partial_cmp(&a.1).unwrap()); v }) }

fn sp() -> Span {
    Span::call_site()
}

fn events_error(message: String) -> Error {
    Error::new("E-EVENTS", sp(), message)
}

impl App {
    /// Starts the program written in `source`: it is compiled, and `Start` is handed in, to
    /// the channel `"start"`. Gives the app and what the program sent at launch.
    pub fn new(source: &str) -> Result<(App, Vec<Sent>), Error> {
        App::with_files(source, None, Files::Read)
    }

    /// `new`, with the program's `include`s read relative to `dir`, from `files`.
    pub fn with_files(source: &str, dir: Option<PathBuf>, files: Files) -> Result<(App, Vec<Sent>), Error> {
        App::start(source, dir, files, false)
    }

    /// `with_files`, the program compiled again for each event with the log so far: the
    /// runtime as first built, which works everything out again each time. What it gives is
    /// what the kept program must give (the tests compare the two); it is slow, and its
    /// memory grows with the log.
    pub fn recompiling(source: &str, dir: Option<PathBuf>, files: Files) -> Result<(App, Vec<Sent>), Error> {
        App::start(source, dir, files, true)
    }

    fn start(source: &str, dir: Option<PathBuf>, files: Files, recompile: bool) -> Result<(App, Vec<Sent>), Error> {
        let parsed = ast::parse_program_str(source)?;
        let mut kinds = HashSet::new();
        narrowed_names(&parsed.items, &mut kinds);
        let mut app = App {
            source: source.to_string(),
            dir,
            files,
            kinds,
            ids: Ids::default(),
            log: Vec::new(),
            heard: HashMap::new(),
            watched: HashMap::new(),
            limit: DEFAULT_LIMIT,
            at: None,
            valid_to: 0,
            hearing: None,
            live_names: HashSet::new(),
            recompile,
            values: Vec::new(),
        };
        // the program with nothing in the log: whatever does not build is found here
        app.program_at(0)?;
        // the statements of the files it includes narrow names too (`include "html.graph"`);
        // and a statement whose definition names nothing that leads to `Receiver`, `Sender`,
        // `Watch` or the log holds no live value whatever the log is: it is not walked (the
        // places listeners can sit, as the compiler lists them)
        let more = app.at.as_ref().unwrap().1.request(|ev| -> R<(HashSet<String>, HashSet<String>)> {
            let mut out = HashSet::new();
            for d in &ev.defs[..ev.n_user] {
                for s in &d.sources {
                    let (Source::Stmt(st) | Source::Pat(st)) = s;
                    narrowed_in(st, &mut out);
                }
                // a statement of an included file that makes no id is a definition the file
                // offers (`html.graph`'s `BrowserPage`, unused by this program), not a thing
                if d.scope != 0 && !d.sources.iter().any(|s| {
                    let (Source::Stmt(st) | Source::Pat(st)) = s;
                    makes_id(st)
                }) {
                    out.insert(d.name.clone());
                }
            }
            let (never, live) = never_live(ev);
            out.extend(never);
            Ok((out, live))
        })?;
        app.kinds.extend(more.0);
        app.live_names = more.1;
        let out = app.hand_in("Start: { to: \"start\" }", &[])?;
        Ok((app, out))
    }

    /// The most events one handed-in event may cause (each answer, and each watch's event).
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Hands in one event, written as the program would write it (`OnClick: { to: panel }`,
    /// read where the program's names are), and handles everything it causes. Gives the events
    /// sent to things outside the program, in the order sent.
    pub fn handle(&mut self, event: &str) -> Result<Vec<Sent>, Error> {
        self.hand_in(event, &[])
    }

    /// Hands in the answer to an event the program sent (`sent`): `event` goes to whoever sent
    /// it (its `from`), and reads the request as `request` (`ReadCompleted: { request,
    /// contents: "…" }`).
    pub fn reply(&mut self, sent: &Sent, event: &str) -> Result<Vec<Sent>, Error> {
        let Some(from) = &sent.from else {
            return Err(events_error(format!("`{sent}` was sent by nothing with an id, so nothing can be answered")));
        };
        let text = format!("({event}): {{ to: __reply_to }}");
        self.hand_in(&text, &[("__reply_to", from.clone()), ("request", sent.event.clone())])
    }

    /// The value of an expression read where the program's names are (`counter.count`,
    /// `front_door.states[-3]`), after every event so far, written as the language writes it.
    pub fn show(&mut self, path: &str) -> Result<String, Error> {
        let n = self.log.len();
        self.program_at(n)?;
        let p = &self.at.as_ref().unwrap().1;
        let h = p.eval_expr(path, &[])?;
        p.literal(&h)
    }

    /// The program after every event so far: read its values with `book::data`.
    pub fn program(&mut self) -> Result<&BookProgram, Error> {
        let n = self.log.len();
        self.program_at(n)?;
        Ok(&self.at.as_ref().unwrap().1)
    }

    /// A value an event carried (`Data`), as a value of the program after every event so far.
    pub fn value_of(&mut self, d: &Data) -> Result<super::data::Handle, Error> {
        let n = self.log.len();
        self.program_at(n)?;
        let p = &self.at.as_ref().unwrap().1;
        let mut g = HashMap::new();
        let text = d.source(&mut g)?;
        p.ev.borrow_mut().given.extend(g);
        p.eval_expr(&text, &[])
    }

    /// The log: each event, oldest first, as `from → event`.
    pub fn log(&self) -> Vec<String> {
        self.log
            .iter()
            .map(|e| {
                let from = match &e.from {
                    Some(Value::Tag(t, _)) => t.name.clone(),
                    _ => "host".to_string(),
                };
                format!("{from} → {}", event_text(&e.event))
            })
            .collect()
    }

    /// How many events are in the log.
    pub fn log_len(&self) -> usize {
        self.log.len()
    }

    // ------------------------------------------------------------------ a run

    fn hand_in(&mut self, event: &str, given: &[(&str, Data)]) -> Result<Vec<Sent>, Error> {
        let n = self.log.len();
        self.program_at(n)?;
        let entry = {
            let p = &self.at.as_ref().unwrap().1;
            let mut g = HashMap::new();
            let mut bound = Vec::new();
            for (name, d) in given {
                let text = d.source(&mut g)?;
                bound.push((name.to_string(), text));
            }
            let lets: Vec<String> = bound.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            p.ev.borrow_mut().given.extend(g);
            // the names given are read as fields of braces around the event
            let text = if lets.is_empty() {
                event.to_string()
            } else {
                format!("{{ {}, __event: {event} }}.__event", lets.join(", "))
            };
            let h = p.eval_expr(&text, &[])?;
            p.request(|ev| entry_of(ev, h.0.clone(), None, &format!("`{event}`")))?
        };
        let start = self.log.len();
        self.log.push(entry);
        let what = event.to_string();
        self.drain(start, start, &what)?;
        if !self.recompile {
            if let Some((_, p)) = &self.at {
                let (kinds, live_names) = (&self.kinds, &self.live_names);
                p.request(|ev| {
                    let (live, _) = walk(ev, kinds, live_names)?;
                    let_go_of_history(ev, &live);
                    Ok(())
                })?;
                let mut ev = p.ev.borrow_mut();
                ev.vol_let_go();
                // what the runtime holds of the program's values: the log, what the watches saw
                let mut roots = self.values.clone();
                roots.extend(self.watched.values().map(|(_, v)| v.clone()));
                ev.vol_collect(&roots);
            }
        }
        if std::env::var("TRACE").is_ok() {
            if let Some((_, p)) = &self.at {
                let ev = p.ev.borrow();
                trace_count("alive", ev.made.alive());
                trace_count("kept_twins", ev.twins.values().filter(|h| matches!(h, super::twins::Held::Kept(..))).count());
            }
        }
        // the watches, until nothing changes
        loop {
            let k = self.log.len();
            if !self.watches()? {
                break;
            }
            self.drain(k, start, &what)?;
        }
        Ok(self.log[start..]
            .iter()
            .filter(|e| e.outside)
            .map(|e| Sent {
                from: e.from.clone().map(Data::Id),
                event: e.event.clone(),
            })
            .collect())
    }

    /// Handles each event of the log from `k` on, in turn, appending what each causes.
    fn drain(&mut self, mut k: usize, start: usize, what: &str) -> R<()> {
        while k < self.log.len() {
            if self.log.len() - start > self.limit {
                return Err(self.too_many(start, what));
            }
            self.step(k)?;
            k += 1;
        }
        Ok(())
    }

    fn too_many(&self, start: usize, what: &str) -> Error {
        let last: Vec<String> = self.log[self.log.len().saturating_sub(3)..].iter().map(|e| event_text(&e.event)).collect();
        Error::new(
            "E-EVENTS-LIMIT",
            sp(),
            format!(
                "the event handed in as `{what}` caused more than {} events: a cascade that does not end (the last were {})",
                self.limit,
                last.join(", ")
            ),
        )
        .with_because(format!("{} events were appended to the log for it", self.log.len() - start))
        .with_help("an event that answers itself, or two things that answer each other, without a case that sends nothing")
    }

    /// Handles the event at `k`: each sender whose `handled` (what it answers: the events it
    /// receives, or a `Machine`'s steps) gained a member sends its `events_out`, appended to
    /// the log after everything already there.
    fn step(&mut self, k: usize) -> R<()> {
        // an event no live receiver can hear changes nothing: the program after it is the one
        // before it (nothing but `Receiver` reads the log), so it is not worked out again
        if let Some(hearing) = &self.hearing {
            if self.valid_to == k && !hearing.hears(&self.log[k].to) {
                self.log[k].outside = matches!(self.log[k].to, To::Thing(_));
                self.valid_to = k + 1;
                return Ok(());
            }
        }
        let t0 = std::time::Instant::now();
        self.program_at(k + 1)?;
        trace_add("step.program_at", t0);
        let t0 = std::time::Instant::now();
        let (p_len, p) = self.at.take().unwrap();
        let mut heard = std::mem::take(&mut self.heard);
        let entry = self.log[k].clone();
        let (kinds, live_names) = (&self.kinds, &self.live_names);
        let log = &self.log[..=k];
        let r = p.request(|ev| -> R<(Vec<Entry>, bool, Hearing)> {
            let tw = std::time::Instant::now();
            let (live, _) = walk(ev, kinds, live_names)?;
            trace_add("step.walk", tw);
            let mut sent = Vec::new();
            let mut inside = false;
            let mut hearing = Hearing::default();
            for l in &live {
                if l.receiver {
                    hearing.add(ev, l)?;
                }
                if let (Some(id), To::Thing(to)) = (&l.id, &entry.to) {
                    if l.receiver && id == to {
                        inside = true;
                    }
                }
                if !l.sender {
                    continue;
                }
                let handled = ev.get_field(l.value.clone(), "handled", sp())?;
                let len = list_len(ev, &handled)?;
                let before = heard.insert(l.key.clone(), len);
                let gained = match before {
                    Some(b) => len > b,
                    // a sender first met (at the start, or made by this event): it answers its
                    // newest when that is this event, or one no one sent (a `Machine`'s `Init`,
                    // its first step, taken where it begins); what it heard from before it was
                    // there is not answered
                    None => len > 0 && {
                        let last = ev.index(handled.clone(), num(len - 1), sp())?;
                        let last = data_of(ev, last, 0)?;
                        last == entry.event || !log.iter().any(|e| e.event == last)
                    },
                };
                if !gained {
                    continue;
                }
                let out = ev.get_field(l.value.clone(), "events_out", sp())?;
                let n = list_len(ev, &out)?;
                for i in 0..n {
                    let e = ev.index(out.clone(), num(i), sp())?;
                    sent.push(entry_of(ev, e, l.id.clone(), &format!("`{}`'s `events_out`", l.key))?);
                }
            }
            Ok((sent, inside, hearing))
        });
        {
            let ev = p.ev.borrow();
            trace_count("step.steps", ev.budget.steps as usize);
            trace_count("made", ev.made.recorded());
            trace_count("twins", ev.twins.len());
            trace_count("terms", ev.cx.terms.len());
        }
        self.at = Some((p_len, p));
        trace_add("step.eval", t0);
        self.heard = heard;
        let (sent, inside, hearing) = r?;
        self.hearing = Some(hearing);
        self.log[k].outside = matches!(self.log[k].to, To::Thing(_)) && !inside;
        self.log.extend(sent);
        Ok(())
    }

    /// Compares each watch's value with what it last saw; appends `on_change: { old, new }`
    /// for each that changed. Whether any did.
    fn watches(&mut self) -> R<bool> {
        let n = self.log.len();
        let t0 = std::time::Instant::now();
        self.program_at(n)?;
        trace_add("watches.program_at", t0);
        let t0 = std::time::Instant::now();
        let (p_len, p) = self.at.take().unwrap();
        let r = (|| -> R<Vec<Entry>> {
            let tw = std::time::Instant::now();
            let found = p.request(|ev| walk(ev, &self.kinds, &self.live_names).map(|(_, w)| w))?;
            trace_add("watches.walk", tw);
            let mut out = Vec::new();
            for w in found {
                let kept = self.watched.get(&w.key).map(|(_, v)| v.clone());
                let (value, now) = p.request(|ev| {
                    let v = ev.get_field(w.watch.clone(), "value", sp())?;
                    // the value it saw last, kept by the evaluator as it was: nothing to compare
                    if let Some(k) = &kept {
                        if ev.same_kept(k, &v, 0) {
                            return Ok((v, None));
                        }
                    }
                    let d = data_of(ev, v.clone(), 0)?;
                    Ok((v, Some(d)))
                })?;
                let Some(now) = now else { continue };
                let old = self.watched.get(&w.key).map(|(d, _)| d);
                if old == Some(&now) {
                    self.watched.insert(w.key.clone(), (now, value));
                    continue;
                }
                let Some(thing) = w.thing.clone() else {
                    return Err(events_error(format!(
                        "the watch `{}` sends what changed to the thing that declared it, and `{}` has no id: give it `{{ id }}`",
                        w.key, w.statement
                    )));
                };
                let mut g = HashMap::new();
                let old_text = match old {
                    Some(d) => d.source(&mut g)?,
                    None => "None".to_string(),
                };
                p.ev.borrow_mut().given.extend(g);
                let text = format!("{{ __old: {old_text}, __e: (__w.on_change): {{ old: __old, new: __new, to: {{ id: __to }} }} }}.__e");
                let h = p.eval_expr(
                    &text,
                    &[
                        ("__w", &super::data::Handle(w.watch.clone())),
                        ("__new", &super::data::Handle(value.clone())),
                        ("__to", &super::data::Handle(V::Val(thing.clone()))),
                    ],
                )?;
                let entry = p.request(|ev| entry_of(ev, h.0.clone(), None, &format!("the watch `{}`", w.key)))?;
                self.watched.insert(w.key.clone(), (now, value));
                out.push(entry);
            }
            Ok(out)
        })();
        self.at = Some((p_len, p));
        trace_add("watches.eval", t0);
        let out = r?;
        let any = !out.is_empty();
        self.log.extend(out);
        Ok(any)
    }

    // ------------------------------------------------------------------ the program at a log

    /// The program with the log's first `n` events as `events`.
    fn program_at(&mut self, n: usize) -> R<()> {
        // the program worked out for `m` events is the one for `n` when no live receiver can
        // hear the events between (`step`)
        if matches!(&self.at, Some((m, _)) if *m <= n && n <= self.valid_to) {
            return Ok(());
        }
        if !self.recompile {
            if let Some((m, p)) = &mut self.at {
                if *m > n {
                    return Err(events_error("the log is never given shorter than it was".into()));
                }
                // the kept program, given the longer log: a new round (`vol.rs`)
                let (log, values) = (&self.log, &mut self.values);
                p.request(|ev| {
                    while values.len() < n {
                        let e = &log[values.len()];
                        let v = entry_value(ev, e);
                        values.push(v);
                    }
                    set_log(ev, &values[..n]);
                    Ok(())
                })?;
                *m = n;
                self.valid_to = n;
                self.hearing = None;
                return Ok(());
            }
        }
        // the ids the program made since it was compiled are kept for the next compile
        if let Some((_, p)) = self.at.take() {
            let ev = p.ev.borrow();
            self.ids = Ids {
                tags: ev.cx.tags.clone(),
                made: ev.made_tags.clone(),
            };
        }
        let mut given = HashMap::new();
        let mut entries = Vec::new();
        for e in &self.log[..n] {
            // read in the library's scope, where `None` is the library's
            let from = match &e.from {
                Some(v) => Data::Id(v.clone()).source(&mut given)?,
                None => "None".to_string(),
            };
            entries.push(format!("{{ from: {from}, event: {} }}", e.event.source(&mut given)?));
        }
        let stmt_text = format!("events: [{}];", entries.join(", "));
        let stmt = ast::parse_program_str(&stmt_text)?;
        let Some(ast::Item::Statement(stmt)) = stmt.items.into_iter().next() else {
            return Err(events_error("the log could not be written as a statement".into()));
        };
        let program = ast::parse_program_str(&self.source)?;
        let ids = self.ids.clone();
        // the program was checked with an empty log (`App::new`): a later log changes only
        // the values that follow from it, worked out as they are read
        let checks = if n == 0 { super::Checks::All } else { super::Checks::None };
        let kept = !self.recompile;
        let mut bp = super::externs::compile_with_externs_then(program, self.dir.as_deref(), self.files, false, checks, move |ev| {
            if kept {
                // the program kept for the whole run, the log growing in it (`vol.rs`); empty
                // to begin with
                let Some(&i) = ev.lib_by_name.get("events") else {
                    return Err(events_error("the library has no `events`".into()));
                };
                ev.vol_start(i);
                let empty = V::List(Rc::new(super::val::ListV { items: Vec::new(), tail: None }));
                *ev.defs[i].state.borrow_mut() = super::eval::DefState::Done(empty);
                return Ok(());
            }
            if !ids.tags.is_empty() {
                if ev.cx.tags.len() > 2 || !ev.made_tags.is_empty() {
                    return Err(events_error("the program made ids before the log was given".into()));
                }
                ev.cx.tags = ids.tags;
                ev.made_tags = ids.made;
            }
            ev.given.extend(given);
            let Some(&i) = ev.lib_by_name.get("events") else {
                return Err(events_error("the library has no `events`".into()));
            };
            let def = Rc::get_mut(&mut ev.defs[i]).ok_or_else(|| events_error("the log is read before it is given".into()))?;
            def.sources.push(Source::Stmt(Rc::new(stmt)));
            Ok(())
        })?;
        bp.source = self.source.clone();
        self.at = Some((n, bp));
        self.valid_to = n;
        self.hearing = None;
        Ok(())
    }
}

/// A machine's states before the one just before its newest (`before.before` and earlier)
/// are no longer kept worked out: `states` still holds them, and a field of one read is
/// worked out again. (The kept program, `vol.rs`: what a step reads is `before`.)
fn let_go_of_history(ev: &mut Ev, live: &[Live]) {
    let Some(machine) = library_literal(ev, "Machine") else { return };
    let held = |sv: &Rc<StructV>, f: &str| -> Option<Rc<StructV>> {
        match sv.memo.borrow().get(f) {
            Some(super::val::Slot::Done(V::Struct(b))) => Some(b.twin.borrow().clone().unwrap_or_else(|| b.clone())),
            _ => None,
        }
    };
    for l in live {
        let V::Struct(sv) = &l.value else { continue };
        let sv = sv.twin.borrow().clone().unwrap_or_else(|| sv.clone());
        if !made_with(&sv, Some(machine)) {
            continue;
        }
        let Some(b) = held(&sv, "before") else { continue };
        if let Some(c) = held(&b, "before") {
            // its fields but what it received (whether it has a value stays known, so a list
            // of states holding it is not worked out again); and those of the value it was
            // copied from, a state of an earlier round, which its scope holds
            let mut olds = vec![c.clone()];
            for p in &c.pieces {
                if let Piece::Lit { env, copied: false, .. } = p {
                    let mut cur = Some(env);
                    while let Some(e) = cur {
                        if let super::val::Frame::Struct { this, .. } = &e.frame {
                            if !Rc::ptr_eq(this, &sv) && !Rc::ptr_eq(this, &b) {
                                olds.push(this.clone());
                            }
                        }
                        cur = e.parent.as_ref();
                    }
                }
            }
            for o in olds {
                let mut memo = std::mem::take(&mut *o.memo.borrow_mut());
                let kept = memo.remove("events_in");
                if let Some(k) = kept {
                    o.memo.borrow_mut().insert("events_in".to_string(), k);
                }
                o.root_fields.borrow_mut().take();
                drop(memo);
            }
        }
    }
}

/// The library's `events` given the log `values` (`vol.rs`: a new round).
fn set_log(ev: &mut Ev, values: &[V]) {
    // (the list seen as its members, which a name read from another statement gives as it is:
    // a list written out would be given as new values of each of its members, each read)
    let list = Rc::new(super::val::ListV { items: values.to_vec(), tail: None });
    let seen = super::lists::new_gen(super::val::GenKind::Of { list });
    ev.vol_give_log(V::Gen(seen, 0));
}

/// An event of the log as a value: `{ from, event }`, each field given as plain data.
fn entry_value(ev: &mut Ev, e: &Entry) -> V {
    let from = match &e.from {
        Some(v) => V::Val(v.clone()),
        None => ev.none_value(),
    };
    let event = value_of_data(ev, &e.event);
    struct_of(ev, vec![("from".into(), from), ("event".into(), event)])
}

/// A struct of given fields.
fn struct_of(ev: &mut Ev, fields: Vec<(String, V)>) -> V {
    let pieces = fields.into_iter().map(|(name, val)| Piece::Given { name, val }).collect();
    V::Struct(StructV::new(pieces, None, &ev.made))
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

/// The event `v`, sent by `from`, as an entry of the log.
fn entry_of(ev: &mut Ev, v: V, from: Option<Value>, what: &str) -> R<Entry> {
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
    let to = match event.field("to") {
        Some(Data::Text(t)) => To::Topic(t.clone()),
        Some(Data::Id(i)) => To::Thing(i.clone()),
        Some(d @ Data::Struct(_)) => match d.field("id") {
            Some(Data::Id(i)) => To::Thing(i.clone()),
            _ => return Err(events_error(format!("{what} sends an event whose `to` is not an address (a thing, an id or a channel)"))),
        },
        Some(_) => return Err(events_error(format!("{what} sends an event whose `to` is not an address (a thing, an id or a channel)"))),
        // no `to`: back to its sender
        None => match &from {
            Some(id) => {
                if let Data::Struct(fs) = &mut event {
                    fs.push(("to".into(), Data::Struct(vec![("id".into(), Data::Id(id.clone()))])));
                }
                To::Thing(id.clone())
            }
            None => {
                return Err(events_error(format!(
                    "{what} sends `{}` with no `to`, which goes back to the sender, and the sender has no id: give it `{{ id }}`, or give the event a `to`",
                    event_text(&event)
                )))
            }
        },
    };
    Ok(Entry { from, event, to, outside: false })
}

/// The value as plain data: every field worked out. A field `to` that holds a thing is kept as
/// its address (`{ id }`): an address is all an event needs of where it goes.
fn data_of(ev: &mut Ev, v: V, depth: usize) -> R<Data> {
    if depth > 64 {
        return Err(events_error("an event holds a value too deep to keep in the log".into()));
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
        V::Struct(sv) => {
            let mut fs = Vec::new();
            for f in field_order(sv) {
                let x = ev.get_field(v.clone(), &f, sp())?;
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
                format!("an event holds a value not known yet (`{shown}`): an event in the log is plain data"),
            ));
        }
    })
}

/// An address: a thing kept as `{ id }`, an id or a channel as it is.
fn address_of(ev: &mut Ev, v: V, depth: usize) -> R<Data> {
    if let V::Struct(sv) = &v {
        if sv.has("id") {
            let id = ev.get_field(v.clone(), "id", sp())?;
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

/// The names a statement of `items` narrows: the operands of a `:` written in an expression
/// (`Counter` in `counter: Counter: { id }`, `Door` in `(Door: { … }).state`).
fn narrowed_names(items: &[ast::Item], out: &mut HashSet<String>) {
    for it in items {
        match it {
            ast::Item::Statement(st) => narrowed_in(st, out),
            ast::Item::Scope(sc) => narrowed_names(&sc.items, out),
            _ => {}
        }
    }
}

/// The program's statements that can hold no live value, with any log: those whose
/// definitions name nothing that leads, through the definitions it names, to `Receiver`,
/// `Sender`, `Watch` or `events`. A value is made live only by one of those pieces, and a piece
/// is reached only through a name, so a statement none of whose names leads there holds none.
/// (A name may be a field rather than a definition; counting it as one only walks more.)
fn never_live(ev: &Ev) -> (HashSet<String>, HashSet<String>) {
    let mut refs: HashMap<String, HashSet<String>> = HashMap::new();
    for d in &ev.defs {
        let names = refs.entry(d.name.clone()).or_default();
        for s in &d.sources {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            st.each_expr(&mut |e| {
                if let Some(n) = name_in(e) {
                    names.insert(n.to_string());
                }
            });
        }
    }
    let mut live: HashSet<String> = ["Receiver", "Sender", "Watch", "events"].iter().map(|s| s.to_string()).collect();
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
fn makes_id(st: &ast::Statement) -> bool {
    let mut found = false;
    st.each_expr(&mut |e| {
        if matches!(e.kind, ast::ExprKind::Id { .. }) {
            found = true;
        }
    });
    found
}

/// The names one statement narrows.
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

/// The key of the struct literal a library definition is written with (`Receiver`).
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

struct Walker<'a> {
    kinds: &'a HashSet<String>,
    live_names: &'a HashSet<String>,
    /// Whether a field of a literal (its key, the field) may hold a live value.
    fields: HashMap<(usize, String), bool>,
    receiver: Option<usize>,
    sender: Option<usize>,
    watch: Option<usize>,
    live: Vec<Live>,
    watches: Vec<LiveWatch>,
    seen: HashSet<String>,
}

/// The live things of the program, in the order first reached, and its watches.
fn walk(ev: &mut Ev, kinds: &HashSet<String>, live_names: &HashSet<String>) -> R<(Vec<Live>, Vec<LiveWatch>)> {
    let mut w = Walker {
        kinds,
        live_names,
        fields: HashMap::new(),
        receiver: library_literal(ev, "Receiver"),
        sender: library_literal(ev, "Sender"),
        watch: library_literal(ev, "Watch"),
        live: Vec::new(),
        watches: Vec::new(),
        seen: HashSet::new(),
    };
    let mut done = HashSet::new();
    for i in 0..ev.n_user {
        let name = ev.defs[i].name.clone();
        if w.kinds.contains(&name) || !done.insert(name.clone()) {
            continue;
        }
        let Ok(v) = ev.name_value(i) else { continue };
        let mut holders = Vec::new();
        w.value(ev, v, &name, &name, &mut holders, None, 0)?;
    }
    Ok((w.live, w.watches))
}

impl Walker<'_> {
    /// Whether the field `f` of `sv` may hold a live value: what it is written as names a
    /// definition that leads to `Receiver`, `Sender`, `Watch` or `events`, or it was given as
    /// a value. A field written with none of those (an element's `html`, a row's `title`, a
    /// list filtered from another field) holds only values made without them, or values
    /// another field holds already (`kept` of `rows`), and is not walked.
    fn may_live(&mut self, sv: &StructV, f: &str) -> bool {
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, .. } => {
                    if skip.contains(f) || !lit.written.contains(f) {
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
                    if name == f {
                        return true;
                    }
                }
                Piece::Rule(_) => {}
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn value(&mut self, ev: &mut Ev, v: V, path: &str, stmt: &str, holders: &mut Vec<u64>, thing: Option<Value>, depth: usize) -> R<()> {
        if depth > MAX_WALK_DEPTH {
            return Ok(());
        }
        let v = match v {
            V::Struct(_) => v,
            other => match ev.need(other, sp()) {
                Ok(v) => v,
                Err(_) => return Ok(()),
            },
        };
        match &v {
            V::Struct(sv) => {
                let mut thing = thing;
                let mut own = None;
                if sv.has("id") {
                    let id = match ev.get_field(v.clone(), "id", sp()).and_then(|x| ev.need(x, sp())) {
                        Ok(x) => x,
                        Err(_) => return Ok(()),
                    };
                    match id {
                        // an id made under this statement: a thing that lives here
                        V::Val(t @ Value::Tag(..)) if id_root(&t) == stmt => own = Some(t),
                        // an event, a thing that lives elsewhere, or a kind's id not given
                        _ => return Ok(()),
                    }
                }
                let place = sv.place.borrow().as_ref().map(|p| p.key);
                if let Some(p) = place {
                    // a copy of a value it is inside (`before`, `states`)
                    if holders.contains(&p) {
                        return Ok(());
                    }
                }
                let key = match &own {
                    Some(Value::Tag(t, _)) => t.name.clone(),
                    _ => path.to_string(),
                };
                if own.is_some() {
                    thing = own.clone();
                }
                let receiver = made_with(sv, self.receiver);
                let sender = made_with(sv, self.sender);
                if (receiver || sender) && self.seen.insert(key.clone()) {
                    self.live.push(Live { key: key.clone(), value: v.clone(), id: own.clone(), receiver, sender });
                }
                if made_with(sv, self.watch) {
                    self.watches.push(LiveWatch { key: path.to_string(), watch: v.clone(), thing: thing.clone(), statement: stmt.to_string() });
                }
                if let Some(p) = place {
                    holders.push(p);
                }
                for f in field_order(sv) {
                    if !self.may_live(sv, &f) {
                        continue;
                    }
                    let Ok(x) = ev.get_field(v.clone(), &f, sp()) else { continue };
                    self.value(ev, x, &format!("{path}.{f}"), stmt, holders, thing.clone(), depth + 1)?;
                }
                if place.is_some() {
                    holders.pop();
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

/// The statement an id was made under: the first step of its path (`shopping` of
/// `shopping → rows → 0`).
fn id_root(t: &Value) -> String {
    match t {
        Value::Tag(d, _) => d.name.split(" → ").next().unwrap_or("").to_string(),
        _ => String::new(),
    }
}
