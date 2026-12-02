//! A program on events, with the pages it shows in browsers: the host side of `html.graph`'s
//! `BrowserPage` (book, "State: events in, events out" and "The page on events").
//!
//! The program runs on the evaluator's event runtime ([`App`]): Rust hands it one event at a
//! time and gets back the events it sends outside. [`Running`] adds what a host of pages
//! needs on top:
//!
//! - **What a page is sent.** A `Patch` sent to `browser` is read as [`Command`]s
//!   ([`Out::Patch`], with the id of the page that sent it), ready for `graph-patch.js`'s
//!   `GraphPatch.apply`. Everything else sent outside (a `Read` for `files`, a `StartTimer`
//!   for `clock`, a `Reply` to a client) is [`Out::Other`], for the host to carry out and
//!   answer with [`Running::reply`].
//! - **What a browser reports.** An element with a handler (`onclick: Toggle`) is written
//!   alone in the page (`<button onclick>`), so the browser knows it listens. The browser
//!   reports the element by its path from the place the page is shown in (the same steps a
//!   command's `at` has: `{"key":"3"}` or `{"place":0}`), the event's name and the element's
//!   value ([`BrowserEvent`]). [`Running::interact`] finds the element in the page as it is
//!   now, reads its handler, and hands the event in: to its `to` when it has one, else to the
//!   nearest thing around the element (a value with an `id` of its own), given what the
//!   element sends as `value` when the event has a field `value` nothing gave, and when it
//!   happened as `time_ms` (the browser's `timeStamp`) when it has a field `time_ms` nothing
//!   gave (`EventMapping`'s `at_most` reads it). The handler is
//!   never sent to the browser, so a click always means what the page now says it means.
//!
//! ```ignore
//! let (mut run, first) = Running::new(&source, None, Files::Read)?;  // Start: the first page
//! let out = run.interact("page", &BrowserEvent::click(vec![Step::Place(0), Step::Place(1)]))?;
//! for o in out { if let Out::Patch { commands, .. } = o { /* send CommandsJson(&commands) */ } }
//! ```

use crate::commands::{self, is_event};
use crate::patch::{AsAttr, Command, ForBrowser, Node, Step};
use graph_compiler::book::data::{Handle, Look};
use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;
use graph_compiler::book::BookProgram;
use std::path::PathBuf;

pub use graph_compiler::book::events::Data;

type R<T> = Result<T, String>;

/// What a handed-in event made the program send outside.
#[derive(Clone, Debug)]
pub enum Out {
    /// A `Patch` for the browser, from the page `page` (the name of its id): the commands
    /// that change it.
    Patch { page: String, commands: Vec<Command> },
    /// Anything else sent outside, for the host to carry out.
    Other(Sent),
}

/// One event a browser reports: where the element is (`at`, from the place the page is shown
/// in), the event's name (`click`, `input`, …) and the element's value (the text typed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserEvent {
    pub at: Vec<Step>,
    pub name: String,
    pub value: Option<String>,
    /// When it happened, in milliseconds (the browser's `timeStamp`), given to the event as
    /// its `time_ms` when its kind has one nothing gave (an event a rate reads the time of).
    pub time_ms: Option<i64>,
}

impl BrowserEvent {
    pub fn click(at: Vec<Step>) -> BrowserEvent {
        BrowserEvent { at, name: "click".into(), value: None, time_ms: None }
    }
    pub fn input(at: Vec<Step>, text: impl Into<String>) -> BrowserEvent {
        BrowserEvent { at, name: "input".into(), value: Some(text.into()), time_ms: None }
    }
    /// An event as a browser sends it: the path as JSON (`[{"place":0},{"key":"3"}]`), the
    /// event's name and its value.
    pub fn from_json_path(at: &str, name: &str, value: Option<String>) -> R<BrowserEvent> {
        let at = parse_path(at).ok_or_else(|| format!("`{at}` is not a path of the page"))?;
        Ok(BrowserEvent { at, name: name.to_string(), value, time_ms: None })
    }
    /// The event, happened at `ms` (milliseconds, the browser's `timeStamp`).
    pub fn at_time(self, ms: Option<i64>) -> BrowserEvent {
        BrowserEvent { time_ms: ms, ..self }
    }
}

/// A program running on events, with its pages.
pub struct Running {
    app: App,
}

impl Running {
    /// Starts the program written in `source` (its `include`s read relative to `dir`, from
    /// `files`): `Start` is handed in. Gives what it sent at launch: each page's first page.
    pub fn new(source: &str, dir: Option<PathBuf>, files: Files) -> R<(Running, Vec<Out>)> {
        let (app, sent) = App::with_files(source, dir, files).map_err(|e| e.to_string())?;
        let mut run = Running { app };
        let out = run.outs(sent)?;
        Ok((run, out))
    }

    /// The program in the file at `path`, its `include`s read relative to it.
    pub fn from_file(path: impl Into<PathBuf>) -> R<(Running, Vec<Out>)> {
        let path = path.into();
        let source = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Running::new(&source, path.parent().map(PathBuf::from), Files::Read)
    }

    /// Hands in one event, written as the program would write it (`Tick: { to: clock_user }`).
    pub fn handle(&mut self, event: &str) -> R<Vec<Out>> {
        let sent = self.app.handle(event).map_err(|e| e.to_string())?;
        self.outs(sent)
    }

    /// Hands `event` into the input named `input`, as the runtime names it (`counter`,
    /// `moves`, `todos → rows → 4`, `door → pushes`: [`App::inputs`]).
    pub fn handle_into(&mut self, input: &str, event: &str) -> R<Vec<Out>> {
        let sent = self.app.handle_into(input, event).map_err(|e| e.to_string())?;
        self.outs(sent)
    }

    /// Hands in the answer to an event the program sent outside: it goes to whoever sent
    /// `sent`, which it reads as `request` (`ReadCompleted: { request, contents: "…" }`).
    pub fn reply(&mut self, sent: &Sent, event: &str) -> R<Vec<Out>> {
        let back = self.app.reply(sent, event).map_err(|e| e.to_string())?;
        self.outs(back)
    }

    /// The event a browser reports on the page `page` (an expression naming it, `page`), as
    /// the event handed in for it, written as the program would write it: the handler of the
    /// element, with its `to` and `value` when it waits for them. `Err` when the page has no
    /// such element now, or the element no handler for it (a page the browser has not yet
    /// changed: nothing is handed in).
    pub fn event_for(&mut self, page: &str, e: &BrowserEvent) -> R<String> {
        Ok(self.events_for(page, e)?.remove(0))
    }

    /// Every event a browser's report could hand in, the nearest `EventHandler` around the
    /// element first (the runtime refuses one whose `receive` does not take it). `Err` when
    /// the page has no such element now, or nothing around it hears the report.
    pub fn events_for(&mut self, page: &str, e: &BrowserEvent) -> R<Vec<String>> {
        let p = self.app.program().map_err(|e| e.to_string())?;
        let texts = event_texts(p, page, e)?;
        if texts.is_empty() {
            return Err("a browser's event names no element that hears it".into());
        }
        Ok(texts)
    }

    /// Hands in the event a browser reports ([`Running::event_for`]). Gives the event handed
    /// in, as text (a host may keep it, to hand it in again to a program started afresh), and
    /// what it caused.
    pub fn interact(&mut self, page: &str, e: &BrowserEvent) -> R<(String, Vec<Out>)> {
        let texts = self.events_for(page, e)?;
        self.handle_first_taken(texts)
    }

    /// Hands in the first of `texts` (as [`Running::events_for`] gives them) that the thing it
    /// is sent to takes: one whose `receive` does not take it is refused, and the next is
    /// tried. Gives the event handed in and what it caused; `Err` when every one is refused
    /// (the last refusal), or one does not build.
    pub fn handle_first_taken(&mut self, texts: Vec<String>) -> R<(String, Vec<Out>)> {
        let mut refused = String::new();
        for text in texts {
            match self.handle(&text) {
                Ok(out) => return Ok((text, out)),
                // not what that one hears: the next around
                Err(why) if why.contains("E-EVENTS-REFUSED") => refused = format!("{text}: {why}"),
                Err(why) => return Err(format!("{text}: {why}")),
            }
        }
        Err(refused)
    }

    /// The page `page` as it is now, as the HTML a browser is sent (each element known by a
    /// key written with it, `data-key`): for a browser that connects after the start.
    pub fn page_html(&mut self, page: &str) -> R<String> {
        let p = self.app.program().map_err(|e| e.to_string())?;
        let view = p.eval_expr(&format!("{page}.view"), &[]).map_err(|e| e.to_string())?;
        Ok(ForBrowser(&commands::nodes(p, &view)?).to_string())
    }

    /// The value of an expression after every event so far, as the language writes it.
    pub fn show(&mut self, expr: &str) -> R<String> {
        self.app.show(expr).map_err(|e| e.to_string())
    }

    /// The log: every event so far, oldest first, as `from → event`.
    pub fn log(&self) -> Vec<String> {
        self.app.log()
    }

    /// The runtime itself.
    pub fn app(&mut self) -> &mut App {
        &mut self.app
    }

    fn outs(&mut self, sent: Vec<Sent>) -> R<Vec<Out>> {
        let mut out = Vec::with_capacity(sent.len());
        for s in sent {
            if s.kind() == "Patch" && s.to() == "browser" {
                let Some(changes) = s.field("changes").cloned() else {
                    return Err(format!("`{s}` has no `changes`"));
                };
                let h = self.app.value_of(&changes).map_err(|e| e.to_string())?;
                let p = self.app.program().map_err(|e| e.to_string())?;
                let commands = commands::read(p, &h)?;
                let page = s.from.as_ref().and_then(Data::id_name).unwrap_or_default();
                out.push(Out::Patch { page, commands });
            } else {
                out.push(Out::Other(s));
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- the element a browser names

/// A node of the page as the browser holds it: texts side by side are one, an empty text is
/// none (as `html.graph`'s `nodes_of` reads a `body`).
enum Item {
    Text,
    /// Finished HTML (`Html: f"…"`): one node here, whatever it holds.
    Other,
    El {
        h: Handle,
        /// The expression that reads it, from the page.
        path: String,
        /// The expression of the nearest thing around it.
        thing: Option<String>,
        /// What it is known by among its neighbours.
        key: String,
    },
}

fn look(p: &BookProgram, h: &Handle) -> R<Look> {
    p.look(h).map_err(|e| e.to_string())
}

fn field(p: &BookProgram, h: &Handle, name: &str) -> R<Option<Handle>> {
    p.field_of(h, name).map_err(|e| e.to_string())
}

/// The field `name` as a text, a number or an id's name.
fn known(p: &BookProgram, h: &Handle, name: &str) -> R<Option<String>> {
    Ok(match field(p, h, name)? {
        Some(v) => match look(p, &v)? {
            Look::Text(t) | Look::Number(t) => Some(t),
            Look::Tag(t) => Some(crate::commands::address(&t)),
            _ => None,
        },
        None => None,
    })
}

/// Whether `h` has an `id` of its own: an id, not a text (an element's `id` attribute).
fn has_id(p: &BookProgram, h: &Handle) -> R<bool> {
    Ok(match field(p, h, "id")? {
        Some(id) => matches!(look(p, &id)?, Look::Tag(_)),
        None => false,
    })
}

/// Whether `h` hears events: an `EventHandler` (it has the list of what it heard, `received`)
/// with an id of its own. An `id` alone makes nothing hear.
fn hears(p: &BookProgram, h: &Handle) -> R<bool> {
    Ok(has_id(p, h)? && field(p, h, "received")?.is_some())
}

/// The library's kinds of what an element reports (`html.graph`'s `BrowserEvent`), by the
/// browser's name of the event (`click`, `keydown`).
const BROWSER_KINDS: &[&str] = &["Click", "DblClick", "Input", "Change", "KeyDown", "Submit", "FocusOut"];

/// The nodes of what a `body` holds (`h`, read by `path`), inside the thing `thing`.
fn items(p: &BookProgram, h: &Handle, path: &str, thing: &Option<String>, key: Option<String>, out: &mut Vec<Item>) -> R<()> {
    match look(p, h)? {
        Look::Text(t) | Look::Number(t) => {
            if !t.is_empty() && !matches!(out.last(), Some(Item::Text)) {
                out.push(Item::Text);
            }
        }
        Look::List(xs) => {
            for (i, x) in xs.iter().enumerate() {
                items(p, x, &format!("{path}[{i}]"), thing, None, out)?;
            }
        }
        Look::Struct(fields) if fields.iter().any(|f| f == "element") => {
            let key = match key {
                Some(k) => k,
                None => match known(p, h, "key")? {
                    Some(k) => k,
                    None => known(p, h, "id")?.unwrap_or_default(),
                },
            };
            let thing = if hears(p, h)? { Some(path.to_string()) } else { thing.clone() };
            out.push(Item::El { h: h.clone(), path: path.to_string(), thing, key });
        }
        Look::Struct(fields) if fields.iter().any(|f| f == "view") => {
            let thing = if hears(p, h)? { Some(path.to_string()) } else { thing.clone() };
            let key = match key {
                Some(k) => Some(k),
                None => known(p, h, "key")?,
            };
            if let Some(view) = field(p, h, "view")? {
                items(p, &view, &format!("{path}.view"), &thing, key, out)?;
            }
        }
        // a keyed list (`keyed_rows`, no component): its rows
        Look::Struct(fields) if fields.iter().any(|f| f == "rows") && fields.iter().any(|f| f == "shown") => {
            if let Some(shown) = field(p, h, "shown")? {
                items(p, &shown, &format!("{path}.shown"), thing, None, out)?;
            }
        }
        Look::Struct(fields) if fields.iter().any(|f| f == "html") => out.push(Item::Other),
        _ => {}
    }
    Ok(())
}

/// The event handed in for `e` on the page `page`.
fn event_texts(p: &BookProgram, page: &str, e: &BrowserEvent) -> R<Vec<String>> {
    if !e.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || e.name.is_empty() {
        return Err(format!("`{}` is not an event of a page", e.name));
    }
    let page_h = p.eval_expr(page, &[]).map_err(|e| e.to_string())?;
    let mut thing = if hears(p, &page_h)? { Some(page.to_string()) } else { None };
    // the handlers around the element, outermost first (not the page: it hears its own
    // parts' changes)
    let mut around: Vec<String> = Vec::new();
    let view = field(p, &page_h, "view")?.ok_or_else(|| format!("`{page}` has no `view`: it is not a page"))?;
    let mut nodes = Vec::new();
    items(p, &view, &format!("{page}.view"), &thing, None, &mut nodes)?;
    let mut found = None;
    for (n, step) in e.at.iter().enumerate() {
        let item = match step {
            Step::Key(k) => nodes.iter().find(|i| matches!(i, Item::El { key, .. } if key == k)),
            Step::Place(at) => nodes.get(*at as usize),
        };
        let Some(Item::El { h, path, thing: t, .. }) = item else {
            return Err(format!("the page has no element at {}", path_text(&e.at[..=n])));
        };
        let (h, path) = (h.clone(), path.clone());
        thing = t.clone();
        if let Some(t) = t {
            if around.last() != Some(t) && t != page {
                around.push(t.clone());
            }
        }
        if n + 1 == e.at.len() {
            found = Some((h, path));
            break;
        }
        nodes = Vec::new();
        if let Some(body) = field(p, &h, "body")? {
            items(p, &body, &format!("{path}.body"), &thing, None, &mut nodes)?;
        }
    }
    let Some((el, path)) = found else {
        return Err("a browser's event names no element".into());
    };
    // the library's event, to the nearest `EventHandler` around the element (the element
    // itself first) whose `receive` takes it
    // (the runtime refuses one whose `receive` does not take it: `Running::interact` tries
    // the next around)
    let mut texts = Vec::new();
    if let Some(kind) = BROWSER_KINDS.iter().find(|k| k.to_lowercase() == e.name) {
        let value = e.value.clone().unwrap_or_default();
        let key = if *kind == "KeyDown" { format!("key: {value:?}, ") } else { String::new() };
        let fields = format!("{key}target: {{ value: {value:?}, checked: false }}, time_ms: {}", e.time_ms.unwrap_or(0));
        for handler in around.iter().rev() {
            texts.push(format!("{kind}: {{ to: {handler}, {fields} }}"));
        }
    }
    let name = format!("on{}", e.name);
    let handler = match field(p, &el, &name)? {
        Some(h) if is_event(p, &h)? => h,
        _ if !texts.is_empty() => return Ok(texts),
        _ => return Err(format!("the element at {} has no `{name}` now", path_text(&e.at))),
    };
    texts.push(handler_text(p, &path, &name, &handler, &thing, e)?);
    Ok(texts)
}

/// The event an element's handler (`onclick: Toggle`) hands in: to its `to`, else to the
/// nearest `EventHandler` around the element.
fn handler_text(p: &BookProgram, path: &str, name: &str, handler: &Handle, thing: &Option<String>, e: &BrowserEvent) -> R<String> {
    let handler = handler.clone();
    let text = format!("{path}.{name}");
    let mut extra = Vec::new();
    if field(p, &handler, "to")?.is_none() {
        match &thing {
            Some(t) => extra.push(format!("to: {t}")),
            None => {
                return Err(format!(
                    "`{text}` has no `to`, and there is no `EventHandler` around the element to send it to"
                ))
            }
        }
    }
    if let (Some(v), Some(given)) = (&e.value, field(p, &handler, "value")?) {
        if matches!(look(p, &given)?, Look::NotKnown | Look::Other(_)) {
            extra.push(format!("value: {v:?}"));
        }
    }
    if let (Some(t), Some(given)) = (e.time_ms, field(p, &handler, "time_ms")?) {
        if matches!(look(p, &given)?, Look::NotKnown | Look::Other(_)) {
            extra.push(format!("time_ms: {t}"));
        }
    }
    Ok(if extra.is_empty() { text } else { format!("({text}): {{ {} }}", extra.join(", ")) })
}

/// A path as a browser writes it.
fn path_text(at: &[Step]) -> String {
    let steps: Vec<String> = at.iter().map(|s| s.to_string()).collect();
    format!("[{}]", steps.join(","))
}

/// The path a browser reports for an element of `html` (a page as [`Running::page_html`]
/// writes it): the element known by `names[0]` (its key, or its `id`), then inside it the one
/// known by `names[1]`, and so on. For a host's tests: what a click on that element sends.
pub fn path_of(html: &str, names: &[&str]) -> Option<Vec<Step>> {
    fn known(n: &Node, name: &str) -> bool {
        match n {
            Node::El { key, attrs, .. } => key == name || attrs.iter().any(|a| a.name() == "id" && a.value() == Some(name)),
            _ => false,
        }
    }
    // the path to the first element known by `name` in `nodes`, depth first
    fn find<'a>(nodes: &'a [Node], name: &str, at: &mut Vec<Step>) -> Option<&'a Node> {
        let mut place = 0;
        for n in nodes {
            match n {
                Node::El { key, children, .. } => {
                    at.push(if key.is_empty() { Step::Place(place) } else { Step::Key(key.to_string()) });
                    if known(n, name) {
                        return Some(n);
                    }
                    if let Some(found) = find(children, name, at) {
                        return Some(found);
                    }
                    at.pop();
                }
                Node::Text(t) if t.is_empty() => continue,
                _ => {}
            }
            place += 1;
        }
        None
    }
    let page = crate::patch::parse(html);
    let mut at = Vec::new();
    let mut within: &[Node] = &page;
    for name in names {
        let found = find(within, name, &mut at)?;
        within = match found {
            Node::El { children, .. } => children,
            _ => &[],
        };
    }
    Some(at)
}

/// A path written as JSON, `[{"place":0},{"key":"3"}]` (a key may be a number).
pub fn parse_path(json: &str) -> Option<Vec<Step>> {
    let s: String = json.chars().filter(|c| !c.is_whitespace()).collect();
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    let mut out = Vec::new();
    let mut rest = inner;
    while !rest.is_empty() {
        let body = rest.strip_prefix('{')?;
        let end = body.find('}')?;
        let (one, after) = (&body[..end], &body[end + 1..]);
        rest = after.strip_prefix(',').unwrap_or(after);
        if let Some(n) = one.strip_prefix("\"place\":") {
            out.push(Step::Place(n.parse().ok()?));
        } else if let Some(k) = one.strip_prefix("\"key\":") {
            let k = match k.strip_prefix('"') {
                Some(q) => unquote(q.strip_suffix('"')?)?,
                None => k.to_string(),
            };
            out.push(Step::Key(k));
        } else {
            return None;
        }
    }
    Some(out)
}

/// The inside of a JSON text (its escapes read).
fn unquote(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut cs = s.chars();
    while let Some(c) = cs.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match cs.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'u' => {
                let hex: String = cs.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}

// ---------------------------------------------------------------- a thread of its own

/// A value on a thread of its own, for a server whose handlers run on many threads: the
/// evaluator a program runs on is not `Send`, so a [`Running`] stays on its thread and each
/// call is sent there. Cloning it shares the one value.
pub struct OnThread<T> {
    calls: std::sync::mpsc::Sender<Box<dyn FnOnce(&mut T) + Send>>,
}

impl<T> Clone for OnThread<T> {
    fn clone(&self) -> Self {
        OnThread { calls: self.calls.clone() }
    }
}

impl<T: 'static> OnThread<T> {
    /// Starts the thread, with the value `make` makes there.
    pub fn spawn(make: impl FnOnce() -> R<T> + Send + 'static) -> R<OnThread<T>> {
        let (calls, inbox) = std::sync::mpsc::channel::<Box<dyn FnOnce(&mut T) + Send>>();
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("graph-html-run".into())
            // the evaluator recurses deeply on a page of many parts
            .stack_size(256 << 20)
            .spawn(move || {
                let mut value = match make() {
                    Ok(v) => {
                        let _ = ready.send(Ok(()));
                        v
                    }
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                for call in inbox {
                    call(&mut value);
                }
            })
            .map_err(|e| format!("no thread for the program: {e}"))?;
        started.recv().map_err(|_| "the program's thread stopped".to_string())??;
        Ok(OnThread { calls })
    }

    /// Runs `f` on the value, and answers what it answers.
    pub fn call<A: Send + 'static>(&self, f: impl FnOnce(&mut T) -> A + Send + 'static) -> A {
        let (tx, rx) = std::sync::mpsc::channel();
        self.calls
            .send(Box::new(move |v| {
                let _ = tx.send(f(v));
            }))
            .expect("the program's thread is running");
        rx.recv().expect("the program's thread answers")
    }
}
