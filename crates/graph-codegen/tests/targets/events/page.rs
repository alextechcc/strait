//! Target: a page app (the events design of 2026-11-28: elements are things, the browser a
//! `Host`). Hand-written first; the generator is to be changed to match.
//!
//! `html.graph` declares its host as data, `browser: Host: { rust: "graph_html::BrowserApp",
//! things: Element, events: BrowserEvent, commands: ElementCommand }`, and the generator
//! writes that trait's impl for a program that includes it. What it writes:
//!
//! - **`In` by path, with the library's kinds**: an element that hears is an `EventHandler`
//!   (an `id` alone makes nothing hear: `title_box: input: EventHandler: { id, receive: … }`),
//!   so it is an `In` variant named for its path (`In::CounterPlus`, `In::TodosRowsDoneBox(k, _)` for
//!   `todos → rows → k → done_box`), carrying the library's Rust type of the kind it hears
//!   (`graph_html::Click`): a kind declared by a library with a Rust side is that crate's
//!   type, next to its trait.
//! - **`LISTEN`: only what the program reads**: the elements that are `EventHandler`s, each
//!   with the kinds
//!   its narrowed `receive` names, the tests that narrow them (`key: "Enter"`: other keys
//!   never leave the browser), and the fields read (`target.value`, and `key`, which the
//!   title box tests).
//! - **The routing is a `match (at, event)`** from an element's path (constants named for the
//!   program's names) to its `In`, then `handle`; anything else is an element no longer on
//!   the page, and hands in nothing.
//! - **The commands go to the host, the rest to `Outputs`**: what the page sends the browser
//!   (`html.graph`'s `Patch`, `to: browser`) goes to `commands` (the host's sink, with the
//!   path it is sent to: the browser itself); `Milestone: { to: pager }` goes to the user's
//!   `Outputs`. `graph_html::serve_with(App::new(), addr, pager)` is the whole `main`.
//! - **The page, as before**: a browser that connects is handed into `connected` and sent the
//!   page as it is now, alone; each element that can change is at a `const` path, its command
//!   sent in the arm that changes it; rows are put in with an `Insertion` at the end and taken
//!   out with a `Removal` by key; a row's `checked` is an `AttributeChange`. An element that hears is written with its path
//!   (`data-at`), which is how the page script names it.
//! - **`Changed: { of: counter.count >= 10 }`** is compared in the one arm that changes the
//!   count, as in `alarm.rs`.
//!
//! Places: each event handed in takes the next, `connected`'s too.

use graph_html::{BrowserApp, BrowserEvent, Change, Click, Connected, ElementCommand, KeyDown, Listen, Step};
use graph_html::patch::{Command, Escaped, Step as At, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Counter: { plus: button: EventHandler: { id, receive: None | Click, body: f"{count}" }, count: plus.received.len };
counter: Counter: { id };

Milestone: { id, count: Int };
pager:     Entity: { id };
ten: EventHandler: { id, receive: None | (Changed: { of: counter.count >= 10 }),
    send: match receive { Changed: { new: true } => Milestone: { to: pager, count: counter.count }, _ => None } };

title_box: input: EventHandler: { id, receive: None | (KeyDown: { key: "Enter" }) };
Row: {
    title:    Str,
    done_box: input: EventHandler: { id, type_: "checkbox", checked: done, receive: None | Change },
    remove:   button: EventHandler: { id, receive: None | Click, body: "×" },
    done:     done_box.received.len % 2 == 1,
    deleted:  remove.received.len > 0,
    view:     li: { body: [done_box, title, remove] },
};
todos: {
    rows: OrderedMap: { pairs: [[k.place, Row: { id: id[k.place], title: k.target.value }] for k in title_box.received.reversed] },
    view: ul: { body: keyed_rows: { rows, visible: { deleted: false } } },
};

page: BrowserPage: { view: div: { body: [counter.plus, title_box, todos.view] } };
"#;

/// An event's place: how many events arrived before it.
pub type Place = u64;

/// `connected` (`html.graph`'s list of the browsers that open the page), along a path.
const CONNECTED: Step = Step::Name("connected");
/// `counter`, along a path.
const COUNTER: Step = Step::Name("counter");
/// `plus`, along a path.
const PLUS: Step = Step::Name("plus");
/// `title_box`, along a path.
const TITLE_BOX: Step = Step::Name("title_box");
/// `todos`, along a path.
const TODOS: Step = Step::Name("todos");
/// `rows`, along a path.
const ROWS: Step = Step::Name("rows");
/// `done_box`, along a path.
const DONE_BOX: Step = Step::Name("done_box");
/// `remove`, along a path.
const REMOVE: Step = Step::Name("remove");

/// `counter.count >= 10`'s number.
const TEN: i64 = 10;

/// Where the page goes in the place it is shown in.
const PAGE: [At; 1] = [At::Place(0)];
/// The counter's text: in the `div`, the first `button`'s text.
const COUNTER_TEXT: [At; 3] = [At::Place(0), At::Place(0), At::Place(0)];
/// The todo list's `ul`, which holds the rows.
const TODOS_UL: [At; 2] = [At::Place(0), At::Place(2)];

/// `Milestone`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Milestone {
    pub count: i64,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `counter → plus`.
    CounterPlus(Click),
    /// Into `title_box`.
    TitleBox(KeyDown),
    /// Into `todos → rows → k → done_box`.
    TodosRowsDoneBox(Place, Change),
    /// Into `todos → rows → k → remove`.
    TodosRowsRemove(Place, Click),
    /// Into `connected`: a browser opened the page.
    Connected(Connected),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Milestone: { to: pager, count }`, from `ten`.
    fn milestone(&mut self, e: Milestone);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Milestone(Milestone),
}

impl<F: FnMut(Out)> Outputs for F {
    fn milestone(&mut self, e: Milestone) {
        self(Out::Milestone(e));
    }
}

/// A row that can still be shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    pub done: bool,
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
    /// The place the next event to arrive takes.
    next_place: Place,
    /// `todos.rows`, less the rows deleted.
    todos_rows: BTreeMap<Place, Row>,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { counter_count: 0, next_place: 0, todos_rows: BTreeMap::new() }
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), out: &mut impl Outputs) {
        let place = self.next_place;
        self.next_place += 1;
        match e {
            In::CounterPlus(_) => {
                let was = self.counter_count;
                self.counter_count += 1;
                browser(&[], Command::TextChange { at: COUNTER_TEXT.to_vec(), text: self.counter_count.to_string() });
                // `ten` hears `counter.count >= 10`'s change
                let (ten_was, ten) = (was >= TEN, self.counter_count >= TEN);
                if ten && !ten_was {
                    out.milestone(Milestone { count: self.counter_count });
                }
            }
            In::TitleBox(k) if k.key == "Enter" => {
                let html = row_html(place, &k.target.value, false);
                self.todos_rows.insert(place, Row { title: k.target.value, done: false });
                // the newest key is the last: it goes in after every row there
                let mut at = TODOS_UL.to_vec();
                at.push(At::Place(self.todos_rows.len() as u32 - 1));
                browser(&[], Command::Insertion { at, html });
            }
            In::TitleBox(_) => {}
            In::TodosRowsDoneBox(k, _) => {
                if let Some(row) = self.todos_rows.get_mut(&k) {
                    row.done = !row.done;
                    let value = if row.done { Value::On } else { Value::Off };
                    browser(&[], Command::AttributeChange { at: row_at(k, &[At::Place(0)]), name: "checked".into(), value });
                }
            }
            In::TodosRowsRemove(k, _) => {
                if self.todos_rows.remove(&k).is_some() {
                    browser(&[], Command::Removal { at: row_at(k, &[]) });
                }
            }
            In::Connected(_) => browser(&[], Command::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
    }

    /// The page as it is now, as a browser that connects is sent it.
    fn page_html(&self) -> String {
        let mut html = format!("<div><button data-at=\"counter.plus\">{}</button><input data-at=\"title_box\"><ul>", self.counter_count);
        for (&k, row) in &self.todos_rows {
            html.push_str(&row_html(k, &row.title, row.done));
        }
        html.push_str("</ul></div>");
        html
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(COUNTER), Some(PLUS)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TITLE_BOX)], kind: "KeyDown", only: &[("key", &["Enter"])], fields: &["key", "target.value"] },
        Listen { at: &[Some(TODOS), Some(ROWS), None, Some(DONE_BOX)], kind: "Change", only: &[], fields: &[] },
        Listen { at: &[Some(TODOS), Some(ROWS), None, Some(REMOVE)], kind: "Click", only: &[], fields: &[] },
    ];

    fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([CONNECTED], BrowserEvent::Connected(c)) => In::Connected(c),
            ([COUNTER, PLUS], BrowserEvent::Click(c)) => In::CounterPlus(c),
            ([TITLE_BOX], BrowserEvent::KeyDown(k)) => In::TitleBox(k),
            ([TODOS, ROWS, Step::Key(k), DONE_BOX], BrowserEvent::Change(c)) => In::TodosRowsDoneBox(*k, c),
            ([TODOS, ROWS, Step::Key(k), REMOVE], BrowserEvent::Click(c)) => In::TodosRowsRemove(*k, c),
            // an element no longer on the page, or an event nothing there hears
            _ => return,
        };
        self.handle(e, commands, out);
    }
}

/// The path of the row keyed `k`, then `inside` it.
fn row_at(k: Place, inside: &[At]) -> Vec<At> {
    let mut at = TODOS_UL.to_vec();
    at.push(At::Key(k.to_string()));
    at.extend_from_slice(inside);
    at
}

/// A row as the browser is sent it: known by its key, its elements by their paths.
fn row_html(k: Place, title: &str, done: bool) -> String {
    let checked = if done { " checked" } else { "" };
    let mut html = String::new();
    let _ = write!(
        html,
        "<li data-key=\"{k}\"><input type=\"checkbox\" data-at=\"todos.rows.{k}.done_box\"{checked}>{}<button data-at=\"todos.rows.{k}.remove\">×</button></li>",
        Escaped(title)
    );
    html
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_html::app::reported;
    use graph_html::Target;

    /// What one event sends: the browser's commands, and the rest.
    fn sent(app: &mut App, at: &[Step], e: BrowserEvent) -> (Vec<Command>, Vec<Out>) {
        let (mut commands, mut out) = (Vec::new(), Vec::new());
        app.browser(at, e, &mut |to: &[Step], c| {
            assert!(to.is_empty());
            commands.push(c);
        }, &mut |o| out.push(o));
        (commands, out)
    }

    fn click() -> BrowserEvent {
        BrowserEvent::Click(Click::default())
    }

    fn enter(title: &str) -> BrowserEvent {
        BrowserEvent::KeyDown(KeyDown { key: "Enter".into(), target: Target { value: title.into(), checked: false }, time_ms: 0 })
    }

    /// A browser that connects is sent the page as it is now.
    #[test]
    fn a_browser_that_connects_gets_the_page() {
        let mut app = App::new();
        let (cs, _) = sent(&mut app, &[CONNECTED], BrowserEvent::Connected(Connected {}));
        let first = "<div><button data-at=\"counter.plus\">0</button><input data-at=\"title_box\"><ul></ul></div>";
        assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: first.into() }]);
        sent(&mut app, &[COUNTER, PLUS], click());
        sent(&mut app, &[TITLE_BOX], enter("a<b"));
        sent(&mut app, &[TODOS, ROWS, Step::Key(2), DONE_BOX], BrowserEvent::Change(Change::default()));
        let (cs, _) = sent(&mut app, &[CONNECTED], BrowserEvent::Connected(Connected {}));
        let now = "<div><button data-at=\"counter.plus\">1</button><input data-at=\"title_box\"><ul><li data-key=\"2\"><input type=\"checkbox\" data-at=\"todos.rows.2.done_box\" checked>a&lt;b<button data-at=\"todos.rows.2.remove\">×</button></li></ul></div>";
        assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: now.into() }]);
    }

    /// Each element's event sends the command of the part it changed; the tenth click pages
    /// someone, through the user's `Outputs`.
    #[test]
    fn each_element_changes_its_part() {
        let mut app = App::new();
        for n in 1..=11 {
            let (cs, out) = sent(&mut app, &[COUNTER, PLUS], click());
            assert_eq!(cs, [Command::TextChange { at: COUNTER_TEXT.to_vec(), text: n.to_string() }]);
            assert_eq!(out, if n == 10 { vec![Out::Milestone(Milestone { count: 10 })] } else { vec![] });
        }
        // place 11: eleven clicks before it
        let (cs, _) = sent(&mut app, &[TITLE_BOX], enter("milk"));
        let milk = "<li data-key=\"11\"><input type=\"checkbox\" data-at=\"todos.rows.11.done_box\">milk<button data-at=\"todos.rows.11.remove\">×</button></li>";
        assert_eq!(cs, [Command::Insertion { at: [TODOS_UL.as_slice(), &[At::Place(0)]].concat(), html: milk.into() }]);
        // another key is heard by nobody
        let escape = BrowserEvent::KeyDown(KeyDown { key: "Escape".into(), ..KeyDown::default() });
        assert_eq!(sent(&mut app, &[TITLE_BOX], escape).0, []);
        let done_box = [TODOS, ROWS, Step::Key(11), DONE_BOX];
        let checked = |value| Command::AttributeChange { at: row_at(11, &[At::Place(0)]), name: "checked".into(), value };
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, [checked(Value::On)]);
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, [checked(Value::Off)]);
        assert_eq!(sent(&mut app, &[TODOS, ROWS, Step::Key(11), REMOVE], click()).0, [Command::Removal { at: row_at(11, &[]) }]);
        // gone: nobody takes it, and nothing changes
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, []);
        assert!(app.todos_rows.is_empty());
        // a path the program has no element at
        assert_eq!(sent(&mut app, &[TODOS], click()).0, []);
    }

    /// What the page script sends is read against `LISTEN` and routed.
    #[test]
    fn the_page_script_is_read_against_listen() {
        let listen = <App as BrowserApp<fn(Out)>>::LISTEN;
        let mut app = App::new();
        let (at, e) = reported(listen, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"Enter","target.value":"tea"}}"#).unwrap();
        sent(&mut app, &at, e);
        assert_eq!(app.todos_rows[&0].title, "tea");
        let (at, e) = reported(listen, r#"{"at":["todos","rows",0,"done_box"],"type":"Change","fields":{}}"#).unwrap();
        sent(&mut app, &at, e);
        assert!(app.todos_rows[&0].done);
        assert_eq!(reported(listen, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"a"}}"#), None);
    }
}
