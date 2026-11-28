//! Target: the page (DESIGN_EVENTS.md, rewritten 2026-11-27, case 11): the counter and panel
//! (`panel.rs`), the viewer (`viewer.rs`) and the todo list (`todos.rs`) shown in one page.
//! Hand-written first; the generator is to be changed to match.
//!
//! The page's meaning is the page after a handed-in event compared with the page before;
//! `html.graph` puts an `EventOnChange` on each part of the view that can change, and each part asks
//! for exactly the command it needs. In Rust:
//!
//! - **The first page is known when compiling**: `App::new()` sends `FIRST_PAGE`, a `const`,
//!   as one `Insert`. The watches' first looks send nothing (the page went out whole).
//! - **Only parts that can change are watched, each at a path known when compiling** (a
//!   `const`): the counter's text, the viewer's text, the todo list's rows (by key), and each
//!   row's `checked`. The panel's `"+1"`, the row titles and the handlers never change and
//!   cost nothing.
//! - **A part changed by one arm only is looked at in that arm**: each handed-in event
//!   changes one part, so the arm that changes it sends that part's `Patch`, after what the
//!   run itself sent (`Read` before the viewer's `Patch`).
//! - **What a watch remembers is the value itself**: the count (its text `f"{count}"` changes
//!   exactly when it does, and every event to the counter changes it), the viewer's text
//!   (kept as text: it is compared, and an empty text is no node, so it is put in or taken
//!   out), each row's `done`, and the rows' keys (the map itself).
//! - **A keyed list of rows**: a new row is one `Insert` at its place (keys only grow, so the
//!   last), a deleted row one `Remove` by its key (its `on_removed`: none is written, so the
//!   usual) and then it is dropped (`todos.rs`); rows never move. A row's `checked` is one
//!   `SetAttribute`, `On` or `Off`.
//! - **A click is read from the page as it is now** (`clicked`): the browser reports the path
//!   of the element; the handler there gives the event and where it goes. The counter's and
//!   the panel's are constants; a row's is found by its key, and a row that has left takes
//!   no click.
//!
//! Places are counted as in `todos.rs`. A page part's watch sends its `Patch` to `browser`,
//! outside, so it takes no place and starts no run inside.

use graph_html::patch::{Command, Escaped, Step, Value};
use std::collections::BTreeMap;

/// The program this is the target of.
pub const PROGRAM: &str = r#"OnClick: { id };
Increment: { id };
Counter: { steps: [OnClick | Increment; _], count: steps.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
panel: { view: button: { onclick: Increment: { to: counter }, body: "+1" } };

Load:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };
Viewer: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } },
    view:  pre: { body: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                      => "",
    } },
};
viewer: Viewer: { id };

Add: { id, title: Str };
Toggle: { id };
Delete: { id };
Row: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., Delete, ..],
    view:    li: { body: [input: { type_: "checkbox", checked: done, onclick: Toggle },
                          title, button: { onclick: Delete, body: "×" }] },
};
Todos: {
    steps: [Add; _],
    rows:  OrderedMap: { pairs: [[a.place, Row: { id: id[a.place], title: a.title }] for a in steps.reversed] },
    view:  ul: { body: keyed_rows: { rows, shown: { deleted: false } } },
};
todos: Todos: { id };

export page: Page: { id, view: div: { body: [counter, panel, viewer, todos] } };
"#;

/// The page at the start, as the browser is sent it.
pub const FIRST_PAGE: &str = "<div><button onclick>0</button><button onclick>+1</button><pre></pre><ul></ul></div>";

/// The page's `div`, where the first page is put in.
const PAGE: [Step; 1] = [Step::Place(0)];
/// The counter's text: in the `div`, the first `button`'s text.
const COUNTER_TEXT: [Step; 3] = [Step::Place(0), Step::Place(0), Step::Place(0)];
/// The viewer's text, inside its `pre`.
const VIEWER_TEXT: [Step; 3] = [Step::Place(0), Step::Place(2), Step::Place(0)];
/// The todo list's `ul`, which holds the rows.
const TODOS: [Step; 2] = [Step::Place(0), Step::Place(3)];

/// An event's place in the whole run: how many events arrived before it.
pub type Place = u64;

/// `OnClick | Increment`: what the counter's input takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CounterEvent {
    OnClick,
    Increment,
}

/// `Load`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Load {
    pub path: String,
}

/// `Read`: a request to `files`, and the type of a reply's `request`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Read {
    pub path: String,
}

/// `ReadCompleted`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadCompleted {
    pub request: Read,
    pub contents: String,
}

/// `ReadFailed`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadFailed {
    pub request: Read,
    pub error: String,
}

/// `Add`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Add {
    pub title: String,
}

/// `Toggle | Delete`: what a row's input takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowEvent {
    Toggle,
    Delete,
}

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    OnClick,
    Increment,
    Load(Load),
    Read(Read),
    ReadCompleted(ReadCompleted),
    ReadFailed(ReadFailed),
    Add(Add),
    Toggle,
    Delete,
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `counter`'s input.
    Counter(CounterEvent),
    /// Into `viewer`'s input; the host's replies to its `Read`s come here.
    Viewer(Event),
    /// Into `todos`'s input.
    Todos(Add),
    /// Into the input of the row keyed by this place.
    TodosRows(Place, RowEvent),
}

/// What a click on the counter's button hands in.
pub const COUNTER_CLICK: In = In::Counter(CounterEvent::OnClick);
/// What a click on the panel's button hands in: `Increment: { to: counter }`.
pub const PANEL_CLICK: In = In::Counter(CounterEvent::Increment);

/// An event the program sends to the outside world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// `Read: { to: files, path }`, from the viewer.
    Read(Read),
    /// `Patch: { to: browser, changes }`, from the page.
    Patch { changes: Vec<Command> },
}

/// A row that can still be shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    pub done: bool,
}

/// The program running: each part of the page that can change, as its watch last saw it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
    /// The viewer's text.
    viewer_text: String,
    /// The place the next event to arrive takes.
    next_place: Place,
    /// `todos.rows`, less the rows deleted.
    todos_rows: BTreeMap<Place, Row>,
}

/// One `Patch` of one command.
fn patch(change: Command) -> Out {
    Out::Patch { changes: vec![change] }
}

/// The path of the row keyed `k`, then `inside` it.
fn row_at(k: Place, inside: &[Step]) -> Vec<Step> {
    let mut at = TODOS.to_vec();
    at.push(Step::Key(k.to_string()));
    at.extend_from_slice(inside);
    at
}

impl App {
    /// Hands in `Start`: the page is sent whole.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let app = Self { counter_count: 0, viewer_text: String::new(), next_place: 2, todos_rows: BTreeMap::new() };
        (app, vec![patch(Command::Insert { at: PAGE.to_vec(), html: FIRST_PAGE.to_string() })])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let place = self.next_place;
        // this event, and the run's `RunDone`
        self.next_place += 2;
        let mut out = Vec::new();
        match event {
            In::Counter(_) => {
                self.counter_count += 1;
                out.push(patch(Command::SetText { at: COUNTER_TEXT.to_vec(), text: self.counter_count.to_string() }));
            }
            In::Viewer(e) => {
                let text = match e {
                    Event::Load(l) => {
                        let text = format!("loading {}", l.path);
                        out.push(Out::Read(Read { path: l.path }));
                        text
                    }
                    Event::ReadCompleted(r) => r.contents,
                    Event::ReadFailed(f) => format!("could not read: {}", f.error),
                    _ => String::new(),
                };
                if text != self.viewer_text {
                    // an empty text is no node: it is put in, or taken out
                    let change = if self.viewer_text.is_empty() {
                        Command::Insert { at: VIEWER_TEXT.to_vec(), html: Escaped(&text).to_string() }
                    } else if text.is_empty() {
                        Command::Remove { at: VIEWER_TEXT.to_vec() }
                    } else {
                        Command::SetText { at: VIEWER_TEXT.to_vec(), text: text.clone() }
                    };
                    self.viewer_text = text;
                    out.push(patch(change));
                }
            }
            In::Todos(a) => {
                let html = row_html(place, &a.title);
                self.todos_rows.insert(place, Row { title: a.title, done: false });
                // the newest key is the last: it goes in after every row there
                let mut at = TODOS.to_vec();
                at.push(Step::Place(self.todos_rows.len() as u32 - 1));
                out.push(patch(Command::Insert { at, html }));
            }
            In::TodosRows(k, RowEvent::Toggle) => {
                if let Some(row) = self.todos_rows.get_mut(&k) {
                    row.done = !row.done;
                    let value = if row.done { Value::On } else { Value::Off };
                    out.push(patch(Command::SetAttribute { at: row_at(k, &[Step::Place(0)]), name: "checked".into(), value }));
                }
            }
            In::TodosRows(k, RowEvent::Delete) => {
                if self.todos_rows.remove(&k).is_some() {
                    out.push(patch(Command::Remove { at: row_at(k, &[]) }));
                }
            }
        }
        out
    }

    /// What a click on the element at `at` hands in, read from the page as it is now: the
    /// event of the handler there, to where it goes; `None` where there is no handler.
    #[must_use]
    pub fn clicked(&self, at: &[Step]) -> Option<In> {
        match at {
            [Step::Place(0), Step::Place(0)] => Some(COUNTER_CLICK),
            [Step::Place(0), Step::Place(1)] => Some(PANEL_CLICK),
            [Step::Place(0), Step::Place(3), Step::Key(k), Step::Place(n)] => {
                let k: Place = k.parse().ok()?;
                let row = self.todos_rows.get(&k)?;
                // the checkbox, the title (no node when empty), the button
                let button = if row.title.is_empty() { 1 } else { 2 };
                match *n {
                    0 => Some(In::TodosRows(k, RowEvent::Toggle)),
                    b if b == button => Some(In::TodosRows(k, RowEvent::Delete)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// A new row as the browser is sent it: known by its key, not done.
fn row_html(k: Place, title: &str) -> String {
    format!("<li data-key=\"{k}\"><input type=\"checkbox\" onclick>{}<button onclick>×</button></li>", Escaped(title))
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_html::patch::parse;

    fn read(path: &str) -> Read {
        Read { path: path.into() }
    }

    fn set_text(at: &[Step], text: &str) -> Out {
        patch(Command::SetText { at: at.to_vec(), text: text.into() })
    }

    /// The first page is sent at the start, and is the HTML of the page's parts.
    #[test]
    fn the_first_page_is_sent_whole() {
        let (_, start) = App::new();
        assert_eq!(start, [patch(Command::Insert { at: vec![Step::Place(0)], html: FIRST_PAGE.into() })]);
        assert_eq!(parse(FIRST_PAGE).len(), 1);
    }

    /// Each event sends the command of the part it changed, after what the run sent.
    #[test]
    fn each_part_asks_for_its_own_command() {
        let (mut app, _) = App::new();
        assert_eq!(app.handle(PANEL_CLICK), [set_text(&COUNTER_TEXT, "1")]);
        assert_eq!(app.handle(COUNTER_CLICK), [set_text(&COUNTER_TEXT, "2")]);

        let load = In::Viewer(Event::Load(Load { path: "a<b".into() }));
        let first = patch(Command::Insert { at: VIEWER_TEXT.to_vec(), html: "loading a&lt;b".into() });
        assert_eq!(app.handle(load), [Out::Read(read("a<b")), first]);
        let done = In::Viewer(Event::ReadCompleted(ReadCompleted { request: read("a<b"), contents: "hi".into() }));
        assert_eq!(app.handle(done), [set_text(&VIEWER_TEXT, "hi")]);
        let again = In::Viewer(Event::ReadCompleted(ReadCompleted { request: read("x"), contents: "hi".into() }));
        assert_eq!(app.handle(again), []);
        assert_eq!(app.handle(In::Viewer(Event::Toggle)), [patch(Command::Remove { at: VIEWER_TEXT.to_vec() })]);

        // place 14: `Start`, then six runs of two
        let milk = r#"<li data-key="14"><input type="checkbox" onclick>milk<button onclick>×</button></li>"#;
        let at = |n| [TODOS.as_slice(), &[Step::Place(n)]].concat();
        assert_eq!(app.handle(In::Todos(Add { title: "milk".into() })), [patch(Command::Insert { at: at(0), html: milk.into() })]);
        let out = app.handle(In::Todos(Add { title: "tea".into() }));
        assert!(matches!(&out[..], [Out::Patch { changes }] if matches!(&changes[..], [Command::Insert { at: a, html }] if *a == at(1) && html.contains("data-key=\"16\""))));
        let checked = |value| patch(Command::SetAttribute { at: row_at(14, &[Step::Place(0)]), name: "checked".into(), value });
        assert_eq!(app.handle(In::TodosRows(14, RowEvent::Toggle)), [checked(Value::On)]);
        assert_eq!(app.handle(In::TodosRows(14, RowEvent::Toggle)), [checked(Value::Off)]);
        assert_eq!(app.handle(In::TodosRows(14, RowEvent::Delete)), [patch(Command::Remove { at: row_at(14, &[]) })]);
        // gone: nobody takes it, and nothing changes
        assert_eq!(app.handle(In::TodosRows(14, RowEvent::Toggle)), []);
        assert_eq!(app.todos_rows.len(), 1);
    }

    /// A click is read from the page as it is now.
    #[test]
    fn a_click_hands_in_the_handlers_event() {
        let (mut app, _) = App::new();
        assert_eq!(app.clicked(&[Step::Place(0), Step::Place(0)]), Some(COUNTER_CLICK));
        assert_eq!(app.clicked(&[Step::Place(0), Step::Place(1)]), Some(PANEL_CLICK));
        assert_eq!(app.clicked(&[Step::Place(0), Step::Place(2)]), None);
        app.handle(In::Todos(Add { title: "milk".into() }));
        app.handle(In::Todos(Add { title: String::new() }));
        let row = |k: &str, n| [TODOS.as_slice(), &[Step::Key(k.into()), Step::Place(n)]].concat();
        assert_eq!(app.clicked(&row("2", 0)), Some(In::TodosRows(2, RowEvent::Toggle)));
        assert_eq!(app.clicked(&row("2", 1)), None);
        assert_eq!(app.clicked(&row("2", 2)), Some(In::TodosRows(2, RowEvent::Delete)));
        // an empty title is no node: the button is the second
        assert_eq!(app.clicked(&row("4", 1)), Some(In::TodosRows(4, RowEvent::Delete)));
        app.handle(In::TodosRows(2, RowEvent::Delete));
        assert_eq!(app.clicked(&row("2", 0)), None);
        assert_eq!(app.clicked(&row("x", 0)), None);
    }
}
