//! The runtime that keeps state: a page of components, each keeping what it keeps between
//! clicks by one of `html.graph`'s contracts (`Fields`, `Reducer`, `EventLog`).
//!
//! The language keeps nothing between clicks. [`App`] does: it mounts a page (a name of the
//! program, or any expression), draws it, and on each event finds the element's handler in
//! the page as it was last drawn, gives it to the nearest component around the element whose
//! contract takes it, keeps that component's new state, draws that component again and
//! answers with the [`Command`]s that change the page in a browser.
//!
//! ```ignore
//! let mut app = App::new(include_str!("counter.graph"), "page")?;
//! let first = app.render()?;                         // the page: its HTML and its nodes
//! let changes = app.handle(&Event::click("a/inc"))?; // what changed, for graph-patch.js
//! ```
//!
//! # What is kept, and by whom
//!
//! A component is a struct with a `view` that narrows with a contract (`counter: Reducer &
//! { … }`); the runtime tells the three apart by their field `state` and nothing else. Its
//! state is kept by its path: the `key` of each component with a contract around it and its
//! own (`"list/row-3"`), a component with no `key` by `#n`, its place among those of its
//! component. A path that is no longer drawn loses its state.
//!
//! - `Fields`: the state is the component's fields named in `start`, and those a handler
//!   gave. A handler is a struct of fields with their new values; `was: { … }` in it is a
//!   compare-and-set: the click is refused when those fields are no longer what it says.
//! - `Reducer`: the state is the model (and, with `keep_messages: true`, the messages). A
//!   handler is a message; the new model is `(update: { was: model, message }).now`.
//! - `EventLog`: the state is the list of events; a handler is an event, added at its end.
//!
//! # Elements and events
//!
//! An element with handlers (fields `on…` that hold anything but a text) is drawn with two
//! attributes: `data-graph-key`, its address, and `data-graph-on`, the events it has
//! handlers for. The address is the path of its component, the `key`s of the elements
//! around it in that component that have one, and its own `key` (or `id`), or `#n`
//! (its place among the elements its component draws) when it has none, joined with `/`:
//! `"a/inc"` is the element keyed `inc` in the component keyed `a`, or in an element keyed
//! `a` of the page.
//! A browser sends the address, the event's name and, for `input` and `change`, the text
//! ([`Event`]); `graph-patch.js`'s `GraphPatch.events(url)` does so. The handler itself is
//! never sent to the browser: the runtime reads it from the page as it last drew it, so a
//! click always means what the page now says it means.
//!
//! # How the page is worked out
//!
//! This runtime walks the page as the program's values, with the evaluator of
//! `graph-compiler` (`graph_compiler::book::data`). The public API says nothing of that:
//! a page whose parts all have a Rust form could be drawn by code `graph!` generates
//! instead, with the same [`App`] calls (`README.md`, "Two ways to work a page out").

use crate::patch::{self, diff, Command, Rendered};
use graph_compiler::book::data::{Handle, Look};
use graph_compiler::book::include::Files;
use graph_compiler::book::BookProgram;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;

/// One event from a page: the address of the element (`data-graph-key`), the event's name
/// (`"click"`, `"input"`, …) and what the element sends (the text typed, for `input`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Event {
    pub target: String,
    pub name: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub value: Option<String>,
}

impl Event {
    pub fn new(target: impl Into<String>, name: impl Into<String>, value: Option<String>) -> Event {
        Event { target: target.into(), name: name.into(), value }
    }
    /// A click on the element at `target`.
    pub fn click(target: impl Into<String>) -> Event {
        Event::new(target, "click", None)
    }
    /// Text typed into the element at `target`.
    pub fn input(target: impl Into<String>, text: impl Into<String>) -> Event {
        Event::new(target, "input", Some(text.into()))
    }
}

/// The page as it is drawn: its HTML, and its tree of elements (for [`patch::diff`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Render {
    pub html: String,
    pub nodes: Vec<patch::Node>,
}

/// What a component keeps, each value written as the language writes it (`5`, `Inc`,
/// `{ done: true }`): a program can read it back.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum State {
    /// `Fields`: the fields kept, by name.
    Fields(BTreeMap<String, String>),
    /// `Reducer`: the model, and the messages when it keeps them.
    Reducer { model: String, messages: Option<Vec<String>> },
    /// `EventLog`: the events, in order.
    Log(Vec<String>),
}

/// Why the runtime did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppError {
    /// The program does not build.
    Program(String),
    /// The page could not be drawn (a part with no value, or something that is not an
    /// element, a text, a number, an `Html`, a component or a list of these).
    Draw(String),
    /// No element of the page has this address.
    NoTarget(String),
    /// The element has no handler for this event.
    NoHandler { target: String, event: String },
    /// No component around the element took the event: each one tried, by its path, with why
    /// it did not (an empty list: no component around it has a contract).
    Refused { event: Event, refusals: Vec<(String, String)> },
    /// No component with a contract has this path, or it is not of the contract asked for.
    NoComponent(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Program(e) => write!(f, "the program does not build: {e}"),
            AppError::Draw(e) => write!(f, "the page cannot be drawn: {e}"),
            AppError::NoTarget(t) => write!(f, "no element of the page has the address `{t}`"),
            AppError::NoHandler { target, event } => write!(f, "the element `{target}` has no handler `on{event}`"),
            AppError::Refused { event, refusals } if refusals.is_empty() => write!(
                f,
                "the `{}` of `{}` reached no component with a contract (`Fields`, `Reducer` or `EventLog`)",
                event.name, event.target
            ),
            AppError::Refused { event, refusals } => {
                write!(f, "no component took the `{}` of `{}`:", event.name, event.target)?;
                for (path, why) in refusals {
                    let path = if path.is_empty() { "the page" } else { path };
                    write!(f, " `{path}`: {why};")?;
                }
                Ok(())
            }
            AppError::NoComponent(p) => write!(f, "no component at `{p}` keeps what was asked"),
        }
    }
}

impl std::error::Error for AppError {}

type R<T> = Result<T, AppError>;

/// A component's place: the keys (or `#n`) of the components with a contract around it and
/// its own. The page itself is the empty path.
type Path = Vec<String>;

fn path_text(p: &[String]) -> String {
    p.join("/")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contract {
    Fields,
    Reducer,
    Log,
}

/// What a component draws: its tree of elements, with the place of each component inside
/// it with a contract (drawn by that component).
#[derive(Clone)]
enum Drawn {
    El { kind: String, key: String, attrs: Vec<patch::Attr>, children: Vec<Drawn> },
    Text(String),
    Raw(String),
    Comp(Path),
}

struct Comp {
    /// The component as its parent placed it, before its state is given.
    placed: Handle,
    contract: Option<Contract>,
    state: Option<State>,
    drawn: Vec<Drawn>,
    /// The handlers of its elements, by address and event name.
    targets: HashMap<String, Vec<(String, Handle)>>,
    /// The components with a contract it drew, in order.
    children: Vec<Path>,
}

/// A page whose components keep state. See the module's documentation.
pub struct App {
    source: String,
    dir: Option<PathBuf>,
    /// Which files its `include`s read.
    files: Files,
    root: String,
    program: BookProgram,
    /// What Rust gives the page itself ([`App::give`]), as the language writes it.
    given: BTreeMap<String, String>,
    comps: HashMap<Path, Comp>,
    drawn: Vec<patch::Node>,
}

/// When the evaluator has made this many terms, the program is compiled again (each request
/// adds to them, and a page runs for long).
const FRESH_AFTER_TERMS: usize = 1_000_000;
/// The same for the expressions asked of it (each state given is one, and each is kept).
const FRESH_AFTER_EXPRS: usize = 20_000;

impl App {
    /// Mounts `root` (a name of the program, or an expression) of the program `source`.
    /// `include`s are read relative to the working directory.
    pub fn new(source: &str, root: &str) -> R<App> {
        App::with_dir(source, None, root)
    }

    /// The same, with `include`s read relative to `dir`.
    pub fn with_dir(source: &str, dir: Option<PathBuf>, root: &str) -> R<App> {
        App::with_inputs(source, dir, root, &[])
    }

    /// The same, with what Rust gives the page first (as [`App::give`] gives it later): a
    /// page that waits for an input cannot be drawn without it.
    pub fn with_inputs(source: &str, dir: Option<PathBuf>, root: &str, inputs: &[(&str, &str)]) -> R<App> {
        App::mount(source, dir, Files::Read, root, inputs)
    }

    /// The same, with `include`s read only from `files` (a host that reads nothing from disk,
    /// such as the notebook's worker).
    pub fn with_files(source: &str, files: Files, root: &str) -> R<App> {
        App::mount(source, None, files, root, &[])
    }

    /// The same, with `source` already compiled (`program`, with `include`s read from
    /// `files`): a host that has worked the program out for something else mounts it without
    /// compiling it again.
    pub fn with_program(program: BookProgram, source: &str, files: Files, root: &str) -> R<App> {
        App::mounted(program, source, None, files, root, &[])
    }

    fn mount(source: &str, dir: Option<PathBuf>, files: Files, root: &str, inputs: &[(&str, &str)]) -> R<App> {
        let program = compile(source, dir.clone(), files)?;
        App::mounted(program, source, dir, files, root, inputs)
    }

    fn mounted(program: BookProgram, source: &str, dir: Option<PathBuf>, files: Files, root: &str, inputs: &[(&str, &str)]) -> R<App> {
        let mut app = App {
            source: source.to_string(),
            dir,
            files,
            root: root.to_string(),
            program,
            given: inputs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            comps: HashMap::new(),
            drawn: Vec::new(),
        };
        app.draw_page()?;
        app.drawn = app.tree(&[]);
        Ok(app)
    }

    /// The program in the file at `path`, its `include`s read relative to its directory.
    pub fn from_file(path: impl Into<PathBuf>, root: &str) -> R<App> {
        let path = path.into();
        let source = std::fs::read_to_string(&path).map_err(|e| AppError::Program(format!("{}: {e}", path.display())))?;
        App::with_dir(&source, path.parent().map(|d| d.to_path_buf()), root)
    }

    /// The page as it is now.
    pub fn render(&self) -> Render {
        Render { html: Rendered(self.drawn.as_slice()).to_string(), nodes: self.drawn.clone() }
    }

    /// The page as HTML.
    pub fn html(&self) -> String {
        Rendered(self.drawn.as_slice()).to_string()
    }

    /// The HTML of the component at `path` (`"a/b"`), as it is drawn now.
    pub fn html_of(&self, path: &str) -> Option<String> {
        let p = split_path(path);
        self.comps.contains_key(&p).then(|| Rendered(self.tree(&p).as_slice()).to_string())
    }

    /// The page's tree of elements.
    pub fn nodes(&self) -> &[patch::Node] {
        &self.drawn
    }

    /// Gives the page itself a field (`literal` is a value as the language writes it,
    /// `"3"`, `"\"Ann\""`), as Rust gives an input: the page is drawn again, each component
    /// keeping its state. Answers what changed.
    pub fn give(&mut self, field: &str, literal: &str) -> R<Vec<Command>> {
        let was = self.given.insert(field.to_string(), literal.to_string());
        match self.draw_page() {
            Ok(()) => Ok(self.changes()),
            Err(e) => {
                match was {
                    Some(w) => self.given.insert(field.to_string(), w),
                    None => self.given.remove(field),
                };
                self.draw_page()?;
                Err(e)
            }
        }
    }

    /// What the component at `path` (`"a/b"`, `""` for the page) keeps.
    pub fn state(&self, path: &str) -> Option<&State> {
        self.comps.get(&split_path(path)).and_then(|c| c.state.as_ref())
    }

    /// What every component keeps, by its path, in the order of the paths: what a host that
    /// does not keep the `App` itself keeps, to give back with [`App::restore`].
    pub fn states(&self) -> Vec<(String, State)> {
        let mut out: Vec<(String, State)> =
            self.comps.iter().filter_map(|(p, c)| Some((path_text(p), c.state.clone()?))).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Gives the components the states [`App::states`] answered (of this page, or of the same
    /// page after its program changed), and draws the page again. A component placed inside
    /// another is drawn only once the one around it has its state, so the states are given
    /// outside in. A state its component no longer takes (its contract changed, or the
    /// program does not take its value) is left out, and the component starts again; a path
    /// no longer drawn is left out. Answers the paths left out.
    pub fn restore(&mut self, states: &[(String, State)]) -> R<Vec<String>> {
        let mut left_out = Vec::new();
        let mut todo: Vec<(Path, State)> = states.iter().map(|(p, s)| (split_path(p), s.clone())).collect();
        todo.sort_by_key(|(p, _)| p.len());
        for (path, state) in todo {
            let fits = match (self.comps.get(&path).and_then(|c| c.contract), &state) {
                (Some(Contract::Fields), State::Fields(_)) | (Some(Contract::Reducer), State::Reducer { .. }) | (Some(Contract::Log), State::Log(_)) => true,
                _ => false,
            };
            if !fits {
                left_out.push(path_text(&path));
                continue;
            }
            let old = self.comps.get_mut(&path).unwrap().state.replace(state);
            if self.redraw(&path).is_err() {
                self.comps.get_mut(&path).unwrap().state = old;
                self.redraw(&path)?;
                left_out.push(path_text(&path));
            }
        }
        self.drawn = self.tree(&[]);
        Ok(left_out)
    }

    /// The paths of the components that keep state, in no order.
    pub fn components(&self) -> Vec<String> {
        self.comps.iter().filter(|(_, c)| c.contract.is_some()).map(|(p, _)| path_text(p)).collect()
    }

    /// Handles one event: finds the element and its handler in the page as last drawn, gives
    /// the handler to the nearest component around it whose contract takes it, draws that
    /// component again, and answers the commands that turn the page as it was into the page as it
    /// is. When no component takes it, nothing changes and the error says why each refused.
    pub fn handle(&mut self, event: &Event) -> R<Vec<Command>> {
        // what is worked out for this event is let go of after it: the page drawn is kept as
        // nodes, and the values it was drawn from are not held by themselves
        let mark = self.program.mark();
        let r = self.handle_event(event);
        self.program.let_go_since(mark);
        r
    }

    fn handle_event(&mut self, event: &Event) -> R<Vec<Command>> {
        let (owner, handler) = self.find(event)?;
        let (handler, sent) = self.with_value(handler, event)?;
        let mut refusals = Vec::new();
        let mut at = Some(owner.clone());
        while let Some(path) = at {
            let parent = (!path.is_empty()).then(|| path[..path.len() - 1].to_vec());
            if self.comps.get(&path).is_some_and(|c| c.contract.is_some()) {
                match self.apply(&path, &handler, sent) {
                    Ok(new) => {
                        let old = self.comps.get_mut(&path).unwrap().state.replace(new);
                        match self.redraw(&path) {
                            Ok(()) => return Ok(self.changes()),
                            Err(e) => {
                                self.comps.get_mut(&path).unwrap().state = old;
                                self.redraw(&path)?;
                                refusals.push((path_text(&path), format!("{e}")));
                            }
                        }
                    }
                    Err(why) => refusals.push((path_text(&path), why)),
                }
            }
            at = parent;
        }
        Err(AppError::Refused { event: event.clone(), refusals })
    }

    /// A component that keeps its messages (`Reducer` with `keep_messages: true`) forgets
    /// the last one, and its model is worked out again from `start` with those left.
    pub fn undo(&mut self, path: &str) -> R<Vec<Command>> {
        self.refold(path, true)
    }

    /// The model of a component that keeps its messages, worked out again from `start`
    /// with all of them (`run`), as a check or after its program changed.
    pub fn replay(&mut self, path: &str) -> R<Vec<Command>> {
        self.refold(path, false)
    }

    // ------------------------------------------------------------ the program

    fn eval(&self, expr: &str, bound: &[(&str, &Handle)]) -> R<Handle> {
        self.program.eval_expr(expr, bound).map_err(|e| AppError::Draw(format!("{e}")))
    }

    fn look(&self, h: &Handle) -> R<Look> {
        self.program.look(h).map_err(|e| AppError::Draw(format!("{e}")))
    }

    fn field(&self, h: &Handle, name: &str) -> R<Option<Handle>> {
        self.program.field_of(h, name).map_err(|e| AppError::Draw(format!("{e}")))
    }

    fn literal(&self, h: &Handle) -> R<String> {
        self.program.literal(h).map_err(|e| AppError::Draw(format!("{e}")))
    }

    fn text_field(&self, h: &Handle, name: &str) -> R<Option<String>> {
        Ok(match self.field(h, name)? {
            Some(x) => match self.look(&x)? {
                Look::Text(t) => Some(t),
                Look::Number(n) => Some(n),
                _ => None,
            },
            None => None,
        })
    }

    // ------------------------------------------------------------ drawing

    /// Draws the whole page again (each component keeps its state), compiling the program
    /// again first when it has grown large.
    fn draw_page(&mut self) -> R<()> {
        if self.grown() {
            self.program = compile(&self.source, self.dir.clone(), self.files)?;
        }
        let given: Vec<String> = self.given.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        let expr = if given.is_empty() { self.root.clone() } else { format!("({}): {{ {} }}", self.root, given.join(", ")) };
        let placed = self.eval(&expr, &[])?;
        self.draw(Vec::new(), placed)
    }

    /// Draws the component at `path` again with its state now.
    fn redraw(&mut self, path: &Path) -> R<()> {
        if path.is_empty() || self.grown() {
            return self.draw_page();
        }
        let placed = self.comps[path].placed.clone();
        self.draw(path.clone(), placed)
    }

    /// How many struct values the evaluator holds alive now: what an event worked out is
    /// let go of after it, so this does not grow with the events.
    pub fn values_alive(&self) -> usize {
        self.program.values_alive()
    }

    /// Whether the evaluator has kept so much that the program is better compiled again.
    fn grown(&self) -> bool {
        self.program.terms_made() > FRESH_AFTER_TERMS || self.program.exprs_kept() > FRESH_AFTER_EXPRS
    }

    /// The commands from the page last answered to the page now.
    fn changes(&mut self) -> Vec<Command> {
        let now = self.tree(&[]);
        let changes = diff(self.drawn.as_slice(), now.as_slice());
        self.drawn = now;
        changes
    }

    /// The tree of the component at `path`, each component inside it drawn as it is now.
    fn tree(&self, path: &[String]) -> Vec<patch::Node> {
        let mut out = Vec::new();
        if let Some(c) = self.comps.get(path) {
            self.tree_into(&c.drawn, &mut out);
        }
        out
    }

    fn tree_into(&self, drawn: &[Drawn], out: &mut Vec<patch::Node>) {
        for d in drawn {
            match d {
                Drawn::El { kind, key, attrs, children } => {
                    let mut inside = Vec::new();
                    self.tree_into(children, &mut inside);
                    out.push(patch::Node::El { kind: kind.clone().into(), key: key.clone().into(), attrs: attrs.clone(), children: inside });
                }
                Drawn::Text(t) => out.push(patch::Node::Text(t.clone().into())),
                Drawn::Raw(r) => out.push(patch::Node::Raw(r.clone().into())),
                Drawn::Comp(child) => {
                    if let Some(c) = self.comps.get(child) {
                        self.tree_into(&c.drawn, out);
                    }
                }
            }
        }
    }

    /// Draws the component placed at `path`: its state (kept, or its `start`) given, its view
    /// walked, and each component with a contract inside it drawn in turn. Components that
    /// were inside it and are no longer lose their state.
    fn draw(&mut self, path: Path, placed: Handle) -> R<()> {
        let contract = match self.text_field(&placed, "state")?.as_deref() {
            Some("fields") => Some(Contract::Fields),
            Some("reducer") => Some(Contract::Reducer),
            Some("log") => Some(Contract::Log),
            _ => None,
        };
        let kept = self.comps.get(&path).filter(|c| c.contract == contract).and_then(|c| c.state.clone());
        let state = match (contract, kept) {
            (None, _) => None,
            (Some(_), Some(s)) => Some(s),
            (Some(c), None) => Some(self.start(c, &placed)?),
        };
        let given = self.given_state(&placed, state.as_ref())?;
        // the page itself may be an element; a component is drawn as its `view`
        let view = match self.field(&given, "view")? {
            Some(v) if !self.is_element(&given)? => v,
            _ => given,
        };
        let mut walk = Walk { path: path.clone(), keys: Vec::new(), targets: HashMap::new(), children: Vec::new(), comps: 0, elements: 0 };
        let before: HashSet<Path> = self.descendants(&path);
        let mut drawn = Vec::new();
        self.walk(&view, &mut walk, &mut drawn)?;
        let comp = Comp { placed, contract, state, drawn, targets: walk.targets, children: walk.children };
        self.comps.insert(path.clone(), comp);
        let now = self.descendants(&path);
        for gone in before.difference(&now) {
            self.comps.remove(gone);
        }
        Ok(())
    }

    fn descendants(&self, path: &Path) -> HashSet<Path> {
        let mut out = HashSet::new();
        let mut todo = vec![path.clone()];
        while let Some(p) = todo.pop() {
            if let Some(c) = self.comps.get(&p) {
                for ch in &c.children {
                    if out.insert(ch.clone()) {
                        todo.push(ch.clone());
                    }
                }
            }
        }
        out
    }

    fn is_element(&self, h: &Handle) -> R<bool> {
        Ok(matches!(self.look(h)?, Look::Struct(fields) if fields.iter().any(|f| f == "element")))
    }

    /// The state a component starts with.
    fn start(&self, contract: Contract, placed: &Handle) -> R<State> {
        let start = || -> R<Handle> {
            self.field(placed, "start")?.ok_or_else(|| AppError::Draw("a component with a contract has no `start`".into()))
        };
        Ok(match contract {
            Contract::Fields => {
                let s = start()?;
                let Look::Struct(names) = self.look(&s)? else {
                    return Err(AppError::Draw("the `start` of `Fields` is a struct of fields".into()));
                };
                let mut fields = BTreeMap::new();
                for n in names {
                    let v = self.field(&s, &n)?.unwrap();
                    fields.insert(n, self.literal(&v)?);
                }
                State::Fields(fields)
            }
            Contract::Reducer => {
                let model = self.literal(&start()?)?;
                let keep = match self.field(placed, "keep_messages")? {
                    Some(k) => matches!(self.look(&k)?, Look::Bool(true)),
                    None => false,
                };
                State::Reducer { model, messages: keep.then(Vec::new) }
            }
            Contract::Log => State::Log(Vec::new()),
        })
    }

    /// The component with its state given.
    fn given_state(&self, placed: &Handle, state: Option<&State>) -> R<Handle> {
        let fields = match state {
            None => return Ok(placed.clone()),
            Some(s) => state_fields(s),
        };
        if fields.is_empty() {
            return Ok(placed.clone());
        }
        self.eval(&format!("c: {{ {} }}", fields.join(", ")), &[("c", placed)])
    }

    /// What is inside an element, or a component's view: a text, a number, an element, a
    /// component, finished HTML (an `Html` that is neither), or a list of these.
    fn walk(&mut self, h: &Handle, w: &mut Walk, out: &mut Vec<Drawn>) -> R<()> {
        match self.look(h)? {
            Look::Text(t) => out.push(Drawn::Text(t)),
            Look::Number(n) => out.push(Drawn::Text(n)),
            Look::List(items) => {
                for x in &items {
                    self.walk(x, w, out)?;
                }
            }
            Look::Struct(fields) if fields.iter().any(|f| f == "element") => self.element(h, &fields, w, out)?,
            Look::Struct(fields) if fields.iter().any(|f| f == "view") => {
                let state = self.text_field(h, "state")?;
                if matches!(state.as_deref(), Some("fields" | "reducer" | "log")) {
                    let own = match self.text_field(h, "key")? {
                        Some(k) => k,
                        None => {
                            w.comps += 1;
                            format!("#{}", w.comps)
                        }
                    };
                    let mut path = w.path.clone();
                    path.push(own);
                    if w.children.contains(&path) {
                        return Err(AppError::Draw(format!("two components at `{}`: give them different keys", path_text(&path))));
                    }
                    self.draw(path.clone(), h.clone())?;
                    w.children.push(path.clone());
                    out.push(Drawn::Comp(path));
                } else {
                    let view = self.field(h, "view")?.unwrap();
                    self.walk(&view, w, out)?;
                }
            }
            // finished HTML: a text of HTML (`Html: t"…"`), put in as its `html`
            Look::Struct(fields) if self.text_field(h, "content_type")?.as_deref() == Some("text/html") && fields.iter().any(|f| f == "html") => {
                let html = self.text_field(h, "html")?.ok_or_else(|| AppError::Draw("an `Html` whose `html` is not known".into()))?;
                out.push(Drawn::Raw(html));
            }
            Look::NotKnown => return Err(AppError::Draw("a part of the page is not known: it waits for a field nobody gave".into())),
            Look::Bool(b) => return Err(AppError::Draw(format!("`{b}` is not something an element can hold (a text, a number, an `Html`, or a list of these)"))),
            Look::Tag(t) => return Err(AppError::Draw(format!("the tag `{t}` is not something an element can hold"))),
            Look::Struct(fields) => {
                return Err(AppError::Draw(format!("a struct with the fields {fields:?} is not `Html` (an element, a component or a text of HTML)")))
            }
            Look::Other(s) => return Err(AppError::Draw(format!("`{s}` is not one value"))),
        }
        Ok(())
    }

    /// An element, as `html.graph` writes it: its attributes are its fields but `NotAttr`
    /// (its own and those of `Html`), in the order of their names; a handler is not written.
    fn element(&mut self, h: &Handle, fields: &[String], w: &mut Walk, out: &mut Vec<Drawn>) -> R<()> {
        w.elements += 1;
        let place = w.elements;
        let kind = self.text_field(h, "element")?.ok_or_else(|| AppError::Draw("an element's `element` is a text".into()))?;
        let own_key = self.text_field(h, "key")?;
        let key = match &own_key {
            Some(k) => k.clone(),
            None => self.text_field(h, "id")?.unwrap_or_default(),
        };
        let mut attrs: Vec<patch::Attr> = Vec::new();
        let mut handlers: Vec<(String, Handle)> = Vec::new();
        for f in fields {
            if NOT_ATTR.contains(&f.as_str()) {
                continue;
            }
            let v = self.field(h, f)?.unwrap();
            let look = self.look(&v)?;
            let name = attr_name(f);
            match look {
                Look::Bool(true) => attrs.push(patch::Attr::alone(name)),
                Look::Bool(false) => {}
                Look::Text(t) => attrs.push(patch::Attr::new(name, t)),
                Look::Number(n) => attrs.push(patch::Attr::new(name, n)),
                _ if f.starts_with("on") && f.len() > 2 => handlers.push((f[2..].to_string(), v)),
                _ => {}
            }
        }
        if !handlers.is_empty() {
            let own = if key.is_empty() { format!("#{place}") } else { key.clone() };
            let mut parts: Vec<String> = w.path.iter().chain(w.keys.iter()).cloned().collect();
            parts.push(own);
            let address = path_text(&parts);
            if w.targets.contains_key(&address) {
                return Err(AppError::Draw(format!("two elements with handlers at `{address}`: give them different keys")));
            }
            let on: Vec<&str> = handlers.iter().map(|(n, _)| n.as_str()).collect();
            attrs.push(patch::Attr::new("data-graph-key", address.clone()));
            attrs.push(patch::Attr::new("data-graph-on", on.join(" ")));
            attrs.sort_by(|a, b| a.name.cmp(&b.name));
            w.targets.insert(address, handlers);
        }
        let mut children = Vec::new();
        if !patch::VOID.contains(&kind.as_str()) {
            if let Some(body) = self.field(h, "body")? {
                if let Some(k) = &own_key {
                    w.keys.push(k.clone());
                }
                let r = self.walk(&body, w, &mut children);
                if own_key.is_some() {
                    w.keys.pop();
                }
                r?;
            }
        }
        out.push(Drawn::El { kind, key, attrs, children });
        Ok(())
    }

    // ------------------------------------------------------------ events

    /// The component the element at the event's address belongs to, and its handler.
    fn find(&self, event: &Event) -> R<(Path, Handle)> {
        for (path, c) in &self.comps {
            if let Some(hs) = c.targets.get(&event.target) {
                return match hs.iter().find(|(n, _)| *n == event.name) {
                    Some((_, h)) => Ok((path.clone(), h.clone())),
                    None => Err(AppError::NoHandler { target: event.target.clone(), event: event.name.clone() }),
                };
            }
        }
        Err(AppError::NoTarget(event.target.clone()))
    }

    /// A handler that waits for `value` is given what the element sent (and says so).
    fn with_value(&self, handler: Handle, event: &Event) -> R<(Handle, bool)> {
        let Some(v) = self.field(&handler, "value")? else { return Ok((handler, false)) };
        if !matches!(self.look(&v)?, Look::NotKnown) {
            return Ok((handler, false));
        }
        let text = event.value.clone().unwrap_or_default();
        self.eval(&format!("h: {{ value: {} }}", text_literal(&text)), &[("h", &handler)])
            .map(|h| (h, true))
            .map_err(|e| AppError::Refused { event: event.clone(), refusals: vec![(String::new(), format!("the handler does not take `{text}` as its `value`: {e}"))] })
    }

    /// The state the component at `path` has after the handler, or why it does not take it.
    /// `sent`: the handler's `value` is what the element sent, which a `Fields` component
    /// with no field `value` is not given.
    fn apply(&self, path: &Path, handler: &Handle, sent: bool) -> Result<State, String> {
        let c = &self.comps[path];
        let err = |e: AppError| match e {
            AppError::Draw(s) => s,
            other => other.to_string(),
        };
        match (c.contract, c.state.clone()) {
            (Some(Contract::Fields), Some(State::Fields(mut fields))) => {
                let Look::Struct(names) = self.look(handler).map_err(err)? else {
                    return Err("a handler of `Fields` is a struct of the fields it changes".into());
                };
                let given = self.given_state(&c.placed, c.state.as_ref()).map_err(err)?;
                let names: Vec<String> = if sent && self.field(&given, "value").map_err(err)?.is_none() {
                    names.into_iter().filter(|n| n != "value").collect()
                } else {
                    names
                };
                for n in &names {
                    if n != "was" && self.field(&given, n).map_err(err)?.is_none() {
                        return Err(format!("it has no field `{n}`"));
                    }
                }
                if names.iter().any(|n| n == "was") {
                    let was = self.field(handler, "was").map_err(err)?.unwrap();
                    let Look::Struct(was_names) = self.look(&was).map_err(err)? else {
                        return Err("`was` is a struct of the fields as they were".into());
                    };
                    for n in &was_names {
                        let then = self.literal(&self.field(&was, n).map_err(err)?.unwrap()).map_err(err)?;
                        let now = match self.field(&given, n).map_err(err)? {
                            Some(x) => self.literal(&x).map_err(err)?,
                            None => return Err(format!("it has no field `{n}`")),
                        };
                        if then != now {
                            return Err(format!("the click was worked out from `{n}: {then}`, and it is `{now}` now (compare-and-set)"));
                        }
                    }
                }
                for n in names.iter().filter(|n| *n != "was") {
                    let v = self.field(handler, n).map_err(err)?.unwrap();
                    fields.insert(n.clone(), self.literal(&v).map_err(err)?);
                }
                let new = State::Fields(fields);
                self.given_state(&c.placed, Some(&new)).map_err(err)?;
                Ok(new)
            }
            (Some(Contract::Reducer), Some(State::Reducer { model, mut messages })) => {
                let given = self.given_state(&c.placed, c.state.as_ref()).map_err(err)?;
                let now = self
                    .eval(&format!("(g.update: {{ was: {model}, message: m }}).now"), &[("g", &given), ("m", handler)])
                    .map_err(|e| format!("its `update` has no `now` for this message ({})", err(e)))?;
                let model = self.literal(&now).map_err(err)?;
                if let Some(ms) = &mut messages {
                    ms.push(self.literal(handler).map_err(err)?);
                }
                Ok(State::Reducer { model, messages })
            }
            (Some(Contract::Log), Some(State::Log(mut events))) => {
                events.push(self.literal(handler).map_err(err)?);
                let new = State::Log(events);
                self.given_state(&c.placed, Some(&new)).map_err(|e| format!("its `events` do not hold this event ({})", err(e)))?;
                Ok(new)
            }
            _ => Err("it keeps no state".into()),
        }
    }

    fn refold(&mut self, path: &str, drop_last: bool) -> R<Vec<Command>> {
        let p = split_path(path);
        let (placed, messages) = match self.comps.get(&p) {
            Some(Comp { placed, state: Some(State::Reducer { messages: Some(ms), .. }), .. }) => (placed.clone(), ms.clone()),
            _ => return Err(AppError::NoComponent(path.to_string())),
        };
        let mut messages = messages;
        if drop_last {
            messages.pop();
        }
        let now = self.eval(
            &format!("(run: {{ update: c.update, start: c.start, messages: [{}] }}).now", messages.join(", ")),
            &[("c", &placed)],
        )?;
        let model = self.literal(&now)?;
        let old = self.comps.get_mut(&p).unwrap().state.replace(State::Reducer { model, messages: Some(messages) });
        if let Err(e) = self.redraw(&p) {
            self.comps.get_mut(&p).unwrap().state = old;
            self.redraw(&p)?;
            return Err(e);
        }
        Ok(self.changes())
    }
}

struct Walk {
    path: Path,
    /// The keys of the elements with one that the walk is inside, in this component.
    keys: Vec<String>,
    targets: HashMap<String, Vec<(String, Handle)>>,
    children: Vec<Path>,
    comps: usize,
    elements: usize,
}

fn compile(source: &str, dir: Option<PathBuf>, files: Files) -> R<BookProgram> {
    graph_compiler::Source::text(source).relative_to(dir).files(files).evaluate().map_err(|e| AppError::Program(format!("{e}")))
}

fn split_path(p: &str) -> Path {
    if p.is_empty() {
        Vec::new()
    } else {
        p.split('/').map(str::to_string).collect()
    }
}

/// The fields a state gives its component, as the language writes them.
fn state_fields(s: &State) -> Vec<String> {
    match s {
        State::Fields(fs) => fs.iter().map(|(k, v)| format!("{k}: {v}")).collect(),
        State::Reducer { model, messages: None } => vec![format!("model: {model}")],
        State::Reducer { model, messages: Some(ms) } => vec![format!("model: {model}"), format!("messages: [{}]", ms.join(", "))],
        State::Log(es) => vec![format!("events: [{}]", es.join(", "))],
    }
}

/// The fields of an element that are not attributes: `html.graph`'s `NotAttr`.
pub(crate) const NOT_ATTR: &[&str] = &["element", "body", "key", "on_removed", "content_type", "text", "with", "html", "display"];

/// `html.graph`'s `attr_name`: `_` is `-`, and a `_` at the end is left out.
pub(crate) fn attr_name(field: &str) -> String {
    let dashed = field.replace('_', "-");
    match field.ends_with('_') {
        true => dashed[..dashed.len() - 1].to_string(),
        false => dashed,
    }
}

/// A text as the language writes it.
fn text_literal(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The app on a thread of its own, for a server whose handlers run on many threads: the
/// evaluator a page is worked out with is not `Send`, so the [`App`] stays on its thread and
/// each call is sent there. Cloning it shares the one app.
#[derive(Clone)]
pub struct AppThread {
    calls: std::sync::mpsc::Sender<Box<dyn FnOnce(&mut App) + Send>>,
}

impl AppThread {
    /// Starts the thread, with the app `make` mounts there.
    pub fn spawn(make: impl FnOnce() -> R<App> + Send + 'static) -> R<AppThread> {
        let (calls, inbox) = std::sync::mpsc::channel::<Box<dyn FnOnce(&mut App) + Send>>();
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("graph-html-app".into())
            .spawn(move || {
                let mut app = match make() {
                    Ok(app) => {
                        let _ = ready.send(Ok(()));
                        app
                    }
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                for call in inbox {
                    call(&mut app);
                }
            })
            .map_err(|e| AppError::Program(format!("no thread for the app: {e}")))?;
        started.recv().map_err(|_| AppError::Program("the app's thread stopped".into()))??;
        Ok(AppThread { calls })
    }

    /// Runs `f` on the app, and answers what it answers.
    pub fn call<T: Send + 'static>(&self, f: impl FnOnce(&mut App) -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        self.calls
            .send(Box::new(move |app| {
                let _ = tx.send(f(app));
            }))
            .expect("the app's thread is running");
        rx.recv().expect("the app's thread answers")
    }
}
