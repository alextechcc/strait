//! Pages on events, clicked in the notebook.
//!
//! A cell whose answer is a page (`html.graph`'s `BrowserPage`) runs its program on events
//! (`graph_html::run`, the evaluator's event runtime): the notebook starts it when it runs
//! (`notebook::run_keeping`) and shows the first page. The page reports what is clicked or
//! typed (`live.js`, with `graph-patch.js`'s reading of an event: the element's path, the
//! event's name, the element's value) to `POST /api/page_event`; the host finds the element
//! in the page as it is now, hands its event in, and answers with the commands the page sent
//! the browser, which the page carries out (`GraphPatch.apply`), and the log. What the
//! program sends `files` is carried out here (a file the notebook can include, read by its
//! name), and a timer (`StartTimer` to `clock`) is kept by the page, which sends a `Tick`
//! back each time it fires; a `TickRequest` (to `clock`) once, after its `ms`. A new `TickRequest` from
//! the same sender replaces the one waiting: the page forgets it, and a `Tick` for a `TickRequest`
//! no longer kept (replaced, or answered) is handed in to nothing.
//!
//! What the session keeps is the truth: the program, and the events handed in so far
//! ([`Handed`]). The child process (`graph-web --page`) is only where the program stays
//! running between clicks (starting one takes a second or two; each event, as many compiles
//! as its consequences take). A child that is gone (stopped, out of memory, out of time, or
//! the session's other page clicked) is started again from what the session keeps, the
//! events handed in again, and a notebook run starts the page with them again, so what was
//! typed stays while the program around it is edited (an event that no longer fits is left
//! out).
//!
//! The child is the server's own program, as each compile's worker is: `include` reads only
//! the bundled files, and its memory and processor time are capped.

use super::*;
use graph_html::patch::{Command, CommandsJson};
use graph_html::run::{BrowserEvent, Out, Running};
use graph_compiler::book::events::Sent;
use graph_compiler::book::world::{Access, World};
use std::io::BufRead;

/// The page's side, served at `/live.js`.
pub const SCRIPT: &str = include_str!("live.js");
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};

/// One event handed in to a page's program, kept so that it can be handed in again to the
/// program started afresh: as the program writes it, and for an answer (a `Tick`), which
/// event the program sent outside it answers: the `i`-th sent for the `k`-th handed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Handed {
    pub event: String,
    pub reply_to: Option<(usize, usize)>,
    /// The input it was handed into, by the runtime's name for it (`moves`,
    /// `todos → rows → 4`), when it was given one rather than read from its `to`.
    pub into: Option<String>,
}

impl Handed {
    pub fn json(&self) -> Value {
        let mut v = match self.reply_to {
            Some((k, i)) => json!({ "event": self.event, "reply_to": [k, i] }),
            None => json!({ "event": self.event }),
        };
        if let Some(i) = &self.into {
            v["into"] = json!(i);
        }
        v
    }
    pub fn from_json(v: &Value) -> Option<Handed> {
        let event = v["event"].as_str()?.to_string();
        let reply_to = v["reply_to"].as_array().and_then(|a| Some((a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize)));
        let into = v["into"].as_str().map(str::to_string);
        Some(Handed { event, reply_to, into })
    }
    pub fn list(v: &Value) -> Vec<Handed> {
        v.as_array().map(|a| a.iter().filter_map(Handed::from_json).collect()).unwrap_or_default()
    }
}

/// What one event handed in did.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    /// The event handed in, as the program writes it.
    pub handed: String,
    /// The commands the page was sent.
    pub changes: Vec<Command>,
    /// Everything else sent outside, as the language writes it, with who sent it.
    pub sent: Vec<String>,
    /// Timers started (`[k, i]` names one: the event that started it, and `every_ms`) and
    /// stopped.
    pub started: Vec<((usize, usize), u64)>,
    pub stopped: Vec<(usize, usize)>,
    /// `TickRequest`s asked for (fired once, after their `ms`), each named as a timer is.
    pub after: Vec<((usize, usize), u64)>,
    /// The event handed in as the log writes it (`Clicked: { to: pears }`), and the rest of
    /// what the log gained for it, in order (`counter → Notice: { … }`): the settle.
    pub shown: String,
    pub caused: Vec<String>,
    /// Nothing around the element takes the event the browser reported (a focus leaving a
    /// button): it is dropped, as the browser drops an event no listener takes, and nothing is
    /// handed in.
    pub dropped: bool,
}

impl Answer {
    pub fn json(&self) -> Value {
        json!({
            "event": self.handed,
            "dropped": self.dropped,
            "shown": self.shown,
            "caused": self.caused,
            "changes": serde_json::from_str::<Value>(&CommandsJson(&self.changes).to_string()).unwrap_or(Value::Null),
            "sent": self.sent,
            "timers": {
                "start": self.started.iter().map(|((k, i), ms)| json!({ "timer": [k, i], "every_ms": ms })).collect::<Vec<_>>(),
                "stop": self.stopped.iter().map(|(k, i)| json!([k, i])).collect::<Vec<_>>(),
                "after": self.after.iter().map(|((k, i), ms)| json!({ "timer": [k, i], "ms": ms })).collect::<Vec<_>>(),
            },
        })
    }
}

/// The shortest a timer the page keeps may be.
const MIN_TIMER_MS: u64 = 100;

/// A page's program running on events, with what was handed in to it.
pub struct PageRun {
    run: Running,
    /// The expression naming the page (`page`), and the name of its id.
    root: String,
    page_id: String,
    handed: Vec<Handed>,
    /// For each event handed in, what it made the program send outside (but the page's
    /// commands), in order: what a later answer names.
    sent: Vec<Vec<Sent>>,
    /// The timers running: the event that started each, and who it answers.
    timers: Vec<(usize, usize)>,
    /// The `TickRequest`s waiting, at most one per sender.
    afters: Vec<(usize, usize)>,
    /// What the program asks of the world (`graph_compiler::book::world`): a notebook reads
    /// its own tabs and the libraries, writes nothing, and has no environment.
    world: World,
}

/// The world a notebook's page runs in: its files are the notebook's tabs and the libraries.
fn notebook_world() -> World {
    World::new(Access::Texts { read: Box::new(|p| crate::file_text(p).map(str::to_string)) }, Vec::new())
}

impl PageRun {
    /// The program `src` started, its page `root`, and the events `handed` handed in again,
    /// for as long as `budget` allows. Gives it, and how many of `handed` were left out (an
    /// event that no longer fits the program, or past the budget).
    pub fn start(src: &str, root: &str, handed: &[Handed], budget: Duration) -> Result<(PageRun, usize), String> {
        let (run, first) = Running::new(src, None, crate::files())?;
        PageRun::on(run, first, root, handed, budget)
    }

    /// `start`, on a program started already (nothing handed in), which sent `first` at its
    /// first look: what it asks of the world there is answered.
    pub fn on(run: Running, first: Vec<Out>, root: &str, handed: &[Handed], budget: Duration) -> Result<(PageRun, usize), String> {
        let mut p = PageRun { run, root: root.to_string(), page_id: String::new(), handed: Vec::new(), sent: Vec::new(), timers: Vec::new(), afters: Vec::new(), world: notebook_world() };
        p.answer_first(first);
        // (a program on events with no page: `root` is empty, and it shows nothing)
        if !root.is_empty() {
            p.page_id = p.run.show(&format!("{root}.id")).map_err(|e| format!("`{root}` is not a page that runs on events: {e}"))?;
        }
        p.hand_in_again(handed, budget)
    }

    /// The program `src` started and the events `handed` handed in again, as a page's are,
    /// for what reads its values after them (the hover card): no page need be named.
    pub fn replay(src: &str, handed: &[Handed], budget: Duration) -> Result<(PageRun, usize), String> {
        let (run, first) = Running::new(src, None, crate::files())?;
        let mut p = PageRun { run, root: String::new(), page_id: String::new(), handed: Vec::new(), sent: Vec::new(), timers: Vec::new(), afters: Vec::new(), world: notebook_world() };
        p.answer_first(first);
        p.hand_in_again(handed, budget)
    }

    /// Answers what the program asked of the world at its first look (a file read as a
    /// value is made), and what those answers ask in turn; nothing else it sent then (a page,
    /// a timer) is carried out here. The answers are not kept as handed in: starting again
    /// asks again.
    fn answer_first(&mut self, first: Vec<Out>) {
        let mut todo: std::collections::VecDeque<Sent> = first
            .into_iter()
            .filter_map(|o| match o {
                Out::Other(s) => Some(s),
                Out::Patch { .. } => None,
            })
            .collect();
        while let Some(s) = todo.pop_front() {
            let Some(answers) = self.world.answer(&s) else { continue };
            for a in answers {
                match self.run.reply(&s, &a) {
                    Ok(more) => todo.extend(more.into_iter().filter_map(|o| match o {
                        Out::Other(s) => Some(s),
                        Out::Patch { .. } => None,
                    })),
                    Err(_) => break,
                }
            }
        }
    }

    /// The program after every event handed in so far.
    pub fn program(&mut self) -> Result<&graph_compiler::book::BookProgram, String> {
        self.run.app().program().map_err(|e| e.to_string())
    }

    fn hand_in_again(self, handed: &[Handed], budget: Duration) -> Result<(PageRun, usize), String> {
        let mut p = self;
        let started = Instant::now();
        let mut left_out = 0;
        // what an old index names, after some were left out
        let mut moved: HashMap<usize, usize> = HashMap::new();
        for (k, h) in handed.iter().enumerate() {
            if started.elapsed() > budget {
                left_out += handed.len() - k;
                break;
            }
            let r = match h.reply_to {
                None => match &h.into {
                    Some(i) => p.handle_into(i, &h.event).map(|_| ()),
                    None => p.handle(&h.event).map(|_| ()),
                },
                Some((j, i)) => match moved.get(&j) {
                    Some(&j) => p.reply((j, i), &h.event).map(|_| ()),
                    None => Err("what it answers was left out".into()),
                },
            };
            match r {
                Ok(()) => {
                    moved.insert(k, p.handed.len() - 1);
                }
                Err(_) => left_out += 1,
            }
        }
        Ok((p, left_out))
    }

    /// Hands in what a browser reports.
    /// (the nearest `EventHandler` around the element that takes it: `interact`
    /// tries each around, outermost last, and the element's handler field)
    pub fn event(&mut self, e: &BrowserEvent) -> Result<Answer, String> {
        let before = self.run.app().log_len();
        let (text, out) = match self.run.interact(&self.root, e) {
            Ok(x) => x,
            // (an event nothing around the element takes, a focus that leaves a button, passes
            // up and is dropped, as the browser drops an event no listener takes: nothing is
            // handed in, and nothing is wrong)
            Err(why) if why.contains("E-EVENTS-REFUSED") => {
                return Ok(Answer { handed: format!("(nothing takes the {})", e.name), dropped: true, ..Answer::default() })
            }
            Err(why) => return Err(why),
        };
        Ok(self.handed_in(before, None, text, out))
    }

    /// Hands in an event written as the program writes it.
    pub fn handle(&mut self, text: &str) -> Result<Answer, String> {
        self.hand_in(None, text)
    }

    /// Hands `text` into the input named `into` (the runtime's name: `moves`,
    /// `todos → rows → 4`): what the Events pane sends.
    pub fn handle_into(&mut self, into: &str, text: &str) -> Result<Answer, String> {
        self.hand_in(Some(into), text)
    }

    fn hand_in(&mut self, into: Option<&str>, text: &str) -> Result<Answer, String> {
        let before = self.run.app().log_len();
        let out = match into {
            Some(i) => self.run.handle_into(i, text)?,
            None => self.run.handle(text)?,
        };
        Ok(self.handed_in(before, into, text.to_string(), out))
    }

    /// Keeps the event `text` handed in (into the input `into`, when given), whose log held
    /// `before` events, and carries out what it caused (`out`).
    fn handed_in(&mut self, before: usize, into: Option<&str>, text: String, out: Vec<Out>) -> Answer {
        self.handed.push(Handed { event: text.clone(), reply_to: None, into: into.map(str::to_string) });
        self.sent.push(Vec::new());
        let mut a = Answer { handed: text, ..Answer::default() };
        self.carry_out(out, &mut a);
        self.settled(before, &mut a);
        a
    }

    /// A `Tick` for the timer or `TickRequest` the `i`-th event the `k`-th handed in sent: handed in
    /// when it is kept (a `TickRequest` once: it is forgotten), else to nothing (a `TickRequest` replaced
    /// or answered, a timer stopped: what the page asked for before it heard).
    pub fn tick(&mut self, (k, i): (usize, usize)) -> Result<Answer, String> {
        if !self.afters.contains(&(k, i)) && !self.timers.contains(&(k, i)) {
            return Ok(Answer { handed: "Tick (for nothing waiting)".into(), ..Answer::default() });
        }
        self.reply((k, i), "Tick")
    }

    /// Hands in `text` as the answer to the `i`-th event the `k`-th handed in sent outside
    /// (a timer's `Tick`).
    pub fn reply(&mut self, (k, i): (usize, usize), text: &str) -> Result<Answer, String> {
        let to = self.sent.get(k).and_then(|s| s.get(i)).cloned().ok_or("no such event was sent")?;
        // a `TickRequest` is answered once
        self.afters.retain(|&t| t != (k, i));
        let before = self.run.app().log_len();
        let out = self.run.reply(&to, text)?;
        self.handed.push(Handed { event: text.to_string(), reply_to: Some((k, i)), into: None });
        self.sent.push(Vec::new());
        let mut a = Answer { handed: format!("{text} (answering {to})"), ..Answer::default() };
        self.carry_out(out, &mut a);
        self.settled(before, &mut a);
        Ok(a)
    }

    /// What the log gained since it held `before` events: the event handed in, as the log
    /// writes it, and everything it caused.
    fn settled(&self, before: usize, a: &mut Answer) {
        let log = self.run.log();
        let mut new = log.into_iter().skip(before);
        if let Some(first) = new.next() {
            a.shown = first.strip_prefix("host → ").map(str::to_string).unwrap_or(first);
        }
        a.caused = new.collect();
    }

    /// The page as it is now, as HTML.
    pub fn html(&mut self) -> Result<String, String> {
        let root = self.root.clone();
        if root.is_empty() {
            return Ok(String::new());
        }
        self.run.page_html(&root)
    }

    pub fn log(&self) -> Vec<String> {
        self.run.log()
    }

    pub fn handed(&self) -> &[Handed] {
        &self.handed
    }

    /// The timers running now, each with how often it fires.
    pub fn timers(&self) -> Vec<((usize, usize), u64)> {
        self.timers.iter().filter_map(|&(k, i)| Some(((k, i), every_ms(self.sent.get(k)?.get(i)?)))).collect()
    }

    /// What the program sent outside, carried out where the notebook can: the page's commands
    /// kept for the browser, a file read, a timer kept; the answers handed in, and what they
    /// cause carried out the same way.
    fn carry_out(&mut self, out: Vec<Out>, a: &mut Answer) {
        let k = self.sent.len() - 1;
        let mut todo = std::collections::VecDeque::from(out);
        while let Some(o) = todo.pop_front() {
            let s = match o {
                Out::Patch { page, commands } => {
                    if page == self.page_id {
                        a.changes.extend(commands);
                    }
                    continue;
                }
                Out::Other(s) => s,
            };
            let from = s.from.as_ref().and_then(|f| f.id_name()).unwrap_or_else(|| "host".into());
            a.sent.push(format!("{from} → {s}"));
            let i = self.sent[k].len();
            self.sent[k].push(s.clone());
            // (what the library's values ask of the world: each answer handed back in order)
            if let Some(answers) = self.world.answer(&s) {
                for answer in answers {
                    match self.run.reply(&s, &answer) {
                        Ok(more) => todo.extend(more),
                        Err(e) => {
                            a.sent.push(format!("(the host could not answer: {e})"));
                            break;
                        }
                    }
                }
                continue;
            }
            match (s.kind().as_str(), s.to().as_str()) {
                ("StartTimer", "clock") => {
                    let gone: Vec<(usize, usize)> = self.timers.iter().copied().filter(|&(j, n)| self.sent[j][n].from == s.from).collect();
                    self.timers.retain(|t| !gone.contains(t));
                    a.stopped.extend(gone);
                    self.timers.push((k, i));
                    a.started.push(((k, i), every_ms(&s)));
                }
                ("TickRequest", "clock") => {
                    let gone: Vec<(usize, usize)> = self.afters.iter().copied().filter(|&(j, n)| self.sent[j][n].from == s.from).collect();
                    self.afters.retain(|t| !gone.contains(t));
                    a.stopped.extend(gone);
                    self.afters.push((k, i));
                    a.after.push(((k, i), after_ms(&s)));
                }
                ("StopTimer", "clock") => {
                    let gone: Vec<(usize, usize)> = self.timers.iter().copied().filter(|&(j, n)| self.sent[j][n].from == s.from).collect();
                    self.timers.retain(|t| !gone.contains(t));
                    a.stopped.extend(gone);
                }
                _ => {}
            }
        }
    }
}

/// How long a `TickRequest` asks to wait (none less than nothing).
fn after_ms(s: &Sent) -> u64 {
    s.field("ms").map(|d| d.to_string()).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0).max(0.0) as u64
}

/// How often a `StartTimer` asks to fire (at least `MIN_TIMER_MS`).
fn every_ms(s: &Sent) -> u64 {
    let ms = s.field("every_ms").map(|d| d.to_string()).and_then(|t| t.parse::<f64>().ok()).unwrap_or(1000.0);
    (ms.max(MIN_TIMER_MS as f64)) as u64
}

/// The child's side (`graph-web --page`): reads one request a line, answers one line each.
/// `{"mount": {"src", "root", "handed", "tabs"}}` starts the program and hands the events in
/// again; `{"event": {"at", "name", "value"}}` hands in what a browser reports;
/// `{"handle": "Event: { … }"}` an event written as the program writes it (with `"into"`, into
/// that input); `{"tick": [k, i]}`
/// a timer's `Tick`. Each answers `{"html", "log", "handed", "timers", …}` (with the event's
/// `changes` and what it `sent`) or `{"error"}`.
pub fn page_main() -> i32 {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(serve)
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or(2)
}

/// The memory the child holds now (its resident set), in bytes.
pub(crate) fn resident() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096)
}

/// How long handing the kept events in again may take, on a notebook run or a child started
/// afresh; the rest are left out.
pub const REPLAY_BUDGET: Duration = Duration::from_secs(8);

/// A page's state as the session keeps it and the page shows it.
fn state_of(p: &mut PageRun) -> Value {
    json!({
        "html": p.html().unwrap_or_default(),
        "log": p.log(),
        "handed": p.handed().iter().map(Handed::json).collect::<Vec<_>>(),
        "running": p.timers().iter().map(|((k, i), ms)| json!({ "timer": [k, i], "every_ms": ms })).collect::<Vec<_>>(),
    })
}

fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut page: Option<PageRun> = None;
    // the memory past which the child ends after answering: the evaluator keeps all it has
    // worked out, so a page clicked for long is started afresh by the server, from what the
    // session keeps (the events handed in)
    let mut fresh = u64::MAX;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let answer = if let Some(m) = request.get("mount") {
            let tabs: Vec<(String, String)> = serde_json::from_value(m["tabs"].clone()).unwrap_or_default();
            crate::set_tabs(&tabs);
            fresh = m["fresh"].as_u64().unwrap_or(u64::MAX);
            let src = m["src"].as_str().unwrap_or("");
            let root = m["root"].as_str().unwrap_or("");
            match PageRun::start(src, root, &Handed::list(&m["handed"]), REPLAY_BUDGET) {
                Ok((mut p, left_out)) => {
                    let mut v = state_of(&mut p);
                    v["left_out"] = json!(left_out);
                    page = Some(p);
                    v
                }
                Err(e) => json!({ "error": e }),
            }
        } else if let Some(p) = page.as_mut() {
            let done = if let Some(e) = request.get("event") {
                let value = e["value"].as_str().map(str::to_string);
                let time = e["time_ms"].as_i64();
                graph_html::run::BrowserEvent::from_json_path(e["at"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or(""), value)
                    .and_then(|e| p.event(&e.at_time(time)))
            } else if let Some(t) = request.get("handle").and_then(Value::as_str) {
                match request.get("into").and_then(Value::as_str) {
                    Some(i) => p.handle_into(i, t),
                    None => p.handle(t),
                }
            } else if let Some(t) = request.get("tick").and_then(Value::as_array) {
                let k = t.first().and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                let i = t.get(1).and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                p.tick((k, i))
            } else {
                Err("not a request".into())
            };
            match done {
                Ok(a) => {
                    let mut v = state_of(p);
                    if let (Value::Object(v), Value::Object(a)) = (&mut v, a.json()) {
                        v.extend(a);
                    }
                    v
                }
                Err(e) => json!({ "error": e }),
            }
        } else {
            json!({ "error": "no page is running" })
        };
        if writeln!(stdout, "{answer}").and_then(|_| stdout.flush()).is_err() || resident() > fresh {
            break;
        }
    }
    0
}

/// A session's pages on events.
#[derive(Default)]
pub(crate) struct Pages {
    /// By the id of the cell that shows each: the program it runs (`src`), the page's name
    /// (`root`), the events handed in so far (`handed`), its `html` now and the `log`.
    pub(crate) pages: HashMap<String, Value>,
    /// The notebook's tabs when it last ran (files the program includes by name).
    pub(crate) tabs: Value,
    /// The child the page last clicked is kept in, stopped when the session goes.
    pub(crate) proc: Option<PageProc>,
}

/// A page's child process, for one cell and one program.
pub(crate) struct PageProc {
    /// The cell, the program and the tabs it was mounted with.
    key: u64,
    child: Child,
    stdin: ChildStdin,
    answers: Receiver<String>,
}

impl Drop for PageProc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The processor time a page's child may take in all (it is started again after).
const PAGE_CPU_SECONDS: u64 = 300;

fn key_of(cell: &str, live: &Value, tabs: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cell.hash(&mut h);
    live["src"].as_str().unwrap_or("").hash(&mut h);
    live["root"].as_str().unwrap_or("").hash(&mut h);
    tabs.to_string().hash(&mut h);
    h.finish()
}

impl App {
    fn start_page(&self) -> Result<PageProc, String> {
        let mut cmd = std::process::Command::new(&self.worker);
        cmd.arg("--page").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        limit_page(&mut cmd, self.limits.memory.saturating_mul(2));
        let mut child = cmd.spawn().map_err(|_| "the page could not be started".to_string())?;
        let stdin = child.stdin.take().ok_or("the page could not be started")?;
        let out = child.stdout.take().ok_or("the page could not be started")?;
        let (tx, answers) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(out);
            let mut line = Vec::new();
            loop {
                line.clear();
                // an answer is a line; one over 16 MB is cut (and then is no JSON)
                match r.by_ref().take(16 << 20).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(PageProc { key: 0, child, stdin, answers })
    }

    /// One request to a page's child and its answer; `Err` when it gave none in time (it is
    /// stopped then) or is gone.
    fn ask_page(&self, p: &mut PageProc, request: &Value) -> Result<Value, String> {
        writeln!(p.stdin, "{request}").and_then(|_| p.stdin.flush()).map_err(|_| "the page has stopped".to_string())?;
        match p.answers.recv_timeout(self.limits.timeout) {
            Ok(line) => serde_json::from_str(&line).map_err(|_| "the page's answer could not be read".to_string()),
            Err(RecvTimeoutError::Timeout) => {
                let _ = p.child.kill();
                Err(format!("the page took longer than {} s and was stopped", self.limits.timeout.as_secs()))
            }
            Err(RecvTimeoutError::Disconnected) => Err("the page stopped (out of memory or time)".into()),
        }
    }

    /// `POST /api/page_event`: an event for the page a cell shows (`cell`): what the browser
    /// reports (the element's path `at`, the event's `name` and `value`, as `graph-patch.js`
    /// reads them), an event written as the program writes it (`handle`, into the input
    /// `into` when given), or a timer's `Tick`
    /// (`tick`: `[k, i]`). Answers the commands for the page (`changes`), the page's `html`,
    /// the log (`state`), what else was sent and the timers to start and stop; or `error`
    /// (an element no longer there, an event that does not build: nothing was handed in).
    pub(crate) fn page_event(&self, pages: &Mutex<Pages>, f: &[(String, String)]) -> Response {
        let mut pages = lock(pages);
        let pages = &mut *pages;
        let cell = get(f, "cell").unwrap_or("").to_string();
        let Some(live) = pages.pages.get(&cell).cloned() else {
            return Response::json(json!({ "error": "this cell shows no page on events; run the notebook" }));
        };
        let request = if let Some(t) = get(f, "handle") {
            match get(f, "into") {
                Some(i) => json!({ "handle": t, "into": i }),
                None => json!({ "handle": t }),
            }
        } else if let Some(t) = get(f, "tick") {
            json!({ "tick": serde_json::from_str::<Value>(t).unwrap_or(Value::Null) })
        } else {
            let mut e = json!({ "at": get(f, "at").unwrap_or(""), "name": get(f, "name").unwrap_or("") });
            if let Some(v) = get(f, "value") {
                e["value"] = json!(v);
            }
            if let Some(t) = get(f, "time_ms").and_then(|t| t.parse::<i64>().ok()) {
                e["time_ms"] = json!(t);
            }
            json!({ "event": e })
        };
        let tabs = pages.tabs.clone();
        let key = key_of(&cell, &live, &tabs);
        let slot = &mut pages.proc;
        if slot.as_ref().is_some_and(|p| p.key != key) {
            *slot = None;
        }
        // a child that is gone (stopped for its memory or time) is started again from what
        // the session keeps, once
        let mut tries = 0;
        let answer = loop {
            tries += 1;
            if slot.is_none() {
                let mut p = match self.start_page() {
                    Ok(p) => p,
                    Err(e) => return Response::json(json!({ "error": e })),
                };
                let mount = json!({ "mount": {
                    "src": live["src"], "root": live["root"], "handed": live["handed"], "tabs": tabs,
                    "fresh": self.limits.memory / 4 * 3,
                } });
                match self.ask_page(&mut p, &mount) {
                    Ok(a) if a.get("error").is_none() => {}
                    Ok(a) => return Response::json(json!({ "error": a["error"] })),
                    Err(e) => return Response::json(json!({ "error": e })),
                }
                p.key = key;
                *slot = Some(p);
            }
            match self.ask_page(slot.as_mut().unwrap(), &request) {
                Ok(a) => break a,
                Err(e) => {
                    *slot = None;
                    if tries > 1 {
                        return Response::json(json!({ "error": e }));
                    }
                }
            }
        };
        if let Some(e) = answer.get("error") {
            return Response::json(json!({ "error": e }));
        }
        if let Some(l) = pages.pages.get_mut(&cell) {
            l["handed"] = answer["handed"].clone();
            l["html"] = answer["html"].clone();
            l["log"] = answer["log"].clone();
        }
        Response::json(json!({
            "html": answer["html"],
            "state": state_text(&answer["log"]),
            "changes": answer["changes"],
            "sent": answer["sent"],
            "timers": answer["timers"],
            "event": answer["event"],
            "dropped": answer["dropped"],
            "shown": answer["shown"],
            "caused": answer["caused"],
        }))
    }
}

/// A page's log (`graph_html::run::Running::log`, as JSON) as the page shows it, its Graph
/// view: every event so far, oldest first, one a line, a page's long commands cut short.
pub(crate) fn state_text(log: &Value) -> String {
    let mut lines = Vec::new();
    for line in log.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let line = match line.find("changes: [") {
            Some(at) if line.len() > 160 => format!("{}changes: [ … ] }}", &line[..at]),
            _ => line.to_string(),
        };
        lines.push(line);
    }
    lines.join("\n")
}

/// The page child's limits: twice a compile's address space (it ends when its resident
/// memory passes three quarters of a compile's, and is started again), its processor time in all
/// `PAGE_CPU_SECONDS`, no core file.
#[cfg(unix)]
fn limit_page(cmd: &mut std::process::Command, memory: u64) {
    use std::os::unix::process::CommandExt;
    // SAFETY: only setrlimit runs between fork and exec, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(move || {
            let set = |what, n: u64| {
                let l = libc::rlimit { rlim_cur: n as libc::rlim_t, rlim_max: n as libc::rlim_t };
                libc::setrlimit(what, &l)
            };
            set(libc::RLIMIT_AS, memory);
            set(libc::RLIMIT_CPU, PAGE_CPU_SECONDS);
            set(libc::RLIMIT_CORE, 0);
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn limit_page(_: &mut std::process::Command, _: u64) {}
