//! Target: a page app that holds rows (the events design of 2026-11-28: elements are things,
//! the browser a `Host`; README, rules P1–P5 and R1–R4). Hand-written first; the generator
//! writes it.
//!
//! `html.graph` declares its host as data, `browser: Host: { rust: "graph_html::BrowserApp",
//! things: Element, events: BrowserEvent, commands: ElementCommand }`, and the generator
//! writes that trait's impl for a program that includes it. What it writes:
//!
//! - **`In` by path, with the library's kinds**: an element that hears is an `EventHandler`
//!   (an `id` alone makes nothing hear: `title_box: input: EventHandler: { id, receive: … }`),
//!   so it is an `In` variant named for its path (`In::CounterPlus`, `In::TodosRowsDoneBox(k,
//!   _)` for `todos → rows → k → done_box`), carrying the library's Rust type of the kind it
//!   hears (`graph_html::Click`): a kind declared by a library with a Rust side is that
//!   crate's type, next to its trait.
//! - **`LISTEN`: only what the program reads**: the elements that are `EventHandler`s, each
//!   with the kinds its narrowed `receive` names, the tests that narrow them (`key: "Enter"`:
//!   other keys never leave the browser), and the fields read (`target.value`, and `key`,
//!   which the title box tests); `None` where a row's key goes.
//! - **The routing is a `match (at, event)`** from an element's path (constants named for the
//!   program's names) to its `In`, then `handle`; anything else is an element no longer on
//!   the page, and hands in nothing.
//! - **The commands go to the host, the rest to `Outputs`**: what the page sends the browser
//!   (`html.graph`'s `Patch`, `to: browser`) goes to `commands` (the host's sink, with the
//!   path it is sent to: the browser itself); `Milestone: { to: pager }` goes to the user's
//!   `Outputs`. `graph_html::serve_with(App::new(), addr, pager)` is the whole `main`.
//! - **The page, as before** (P1–P5): `start` sends it whole (`FIRST_PAGE`), a browser that
//!   connects is sent the page as it is now, and each part that can change is compared in the
//!   arm that changes it. An element that hears is known by its address (`data-at`, the path
//!   of its id), in a command's path too (`Key("counter.plus")`), as the evaluator's
//!   `step_to` names it.
//! - **The rows (R1–R4)**: `todos.rows` is made one row per `Enter`, keyed by how many came
//!   before it (`for [n, k] in title_box.received.reversed.enumerated`): a `BTreeMap<u64,
//!   Row>`, the next key a `u64` count. A row is its title and `done`, a flipped `bool` (a
//!   count read only as whether it is odd); `deleted` (`remove.received.len > 0`, a count read
//!   only as whether it is above 0) is a flag that never goes back, read only by the walk of
//!   the row and by `kept`'s test, which keeps the rows it is not set on: a row is dropped once
//!   it is set, so every row in the map is shown.
//! - **The rows on the page**: a row made is put in with one `Insertion` after every row (its
//!   key is the greatest), written by `row_html` (one `format!`); a row dropped is taken out by
//!   its key (`Removal` at `[..TODOS_ROWS, Key(k)]`); a row's `checked` is an
//!   `AttributeChange` at its box's address in the row (`[..TODOS_ROWS, Key(k),
//!   Key("todos.rows.{k}.done_box")]`), sent with no comparison (it flips with each `Change`).
//! - **`Changed: { of: counter.count >= 10 }`** is compared in the one arm that changes the
//!   count, as in `alarm.rs`.
//!
//! Nothing reads an event's `place`, so no place is counted. (The rows are keyed by their
//! position among the title box's events, not by `place`: the evaluator counts every event
//! that goes inside, the page's own `Changed`s too, so a place would depend on how many parts
//! of the page changed before.)

use graph_html::patch::{Command, Escaped, Step as At, Value};
use graph_html::{BrowserApp, BrowserEvent, Change, Click, Connected, ElementCommand, KeyDown, Listen, Step};
use std::collections::BTreeMap;

/// The program this is the target of (`crates/graph/tests/programs/events/page.graph`).
pub const PROGRAM: &str = r#"include "../../../../graph-html/html.graph";

Counter: { plus: button: EventHandler: { id, receive: None | Click, body: f"{count}" }, count: plus.received.len };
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
    rows:  OrderedMap: { pairs: [[n, Row: { id: id[n], title: k.target.value }] for [n, k] in title_box.received.reversed.enumerated] },
    kept:  OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view:  ul: { body: keyed_rows: { rows: kept } },
};

page: BrowserPage: { id, view: div: { body: [counter.plus, title_box, todos.view] } };
"#;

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
/// Where `todos.rows` is on the page: the `ul`, the `div`'s third node.
const TODOS_ROWS: [At; 2] = [At::Place(0), At::Place(2)];
/// The page at the start, as the browser is sent it.
const FIRST_PAGE: &str = "<div><button data-at=\"counter.plus\">0</button><input data-at=\"title_box\"><ul></ul></div>";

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
    TodosRowsDoneBox(u64, Change),
    /// Into `todos → rows → k → remove`.
    TodosRowsRemove(u64, Click),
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
    /// How many rows `todos.rows` has made: the key the next takes.
    todos_rows_made: u64,
    /// `todos.rows`, less the rows deleted.
    todos_rows: BTreeMap<u64, Row>,
}

/// A row as the browser is sent it: known by its key, its elements by their paths.
fn row_html(k: u64, row: &Row) -> String {
    format!(
        "<li data-key=\"{k}\"><input data-at=\"todos.rows.{k}.done_box\" type=\"checkbox\"{}>{}<button data-at=\"todos.rows.{k}.remove\">×</button></li>",
        if row.done { " checked" } else { "" },
        Escaped(&row.title)
    )
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { counter_count: 0, todos_rows_made: 0, todos_rows: BTreeMap::new() }
    }

    /// Sends what the program sends before any event: the page whole.
    pub fn start(&mut self, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        browser(&[], Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.to_string() });
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), out: &mut impl Outputs) {
        match e {
            In::CounterPlus(_) => {
                let was = self.counter_count;
                self.counter_count += 1;
                // `ten` hears `counter.count >= 10`'s change
                if self.counter_count >= TEN && was < TEN {
                    out.milestone(Milestone { count: self.counter_count });
                }
                let at = vec![At::Place(0), At::Key("counter.plus".into()), At::Place(0)];
                browser(&[], Command::TextChange { at, text: self.counter_count.to_string() });
            }
            In::TitleBox(k) => {
                if k.key == "Enter" {
                    let n = self.todos_rows_made;
                    self.todos_rows.insert(n, Row { title: k.target.value, done: false });
                    self.todos_rows_made += 1;
                    // the newest key is the greatest: the row goes in after every row there
                    let mut at = TODOS_ROWS.to_vec();
                    at.push(At::Place(self.todos_rows.len() as u32 - 1));
                    browser(&[], Command::Insertion { at, html: row_html(n, &self.todos_rows[&n]) });
                }
            }
            In::TodosRowsDoneBox(k, _) => {
                if let Some(row) = self.todos_rows.get_mut(&k) {
                    row.done = !row.done;
                    let at = row_at(k, Some(format!("todos.rows.{k}.done_box")));
                    let value = if row.done { Value::On } else { Value::Off };
                    browser(&[], Command::AttributeChange { at, name: "checked".into(), value });
                }
            }
            // deleted: the row can no longer change anything, so it is dropped
            In::TodosRowsRemove(k, _) => {
                if self.todos_rows.remove(&k).is_some() {
                    browser(&[], Command::Removal { at: row_at(k, None) });
                }
            }
            In::Connected(_) => browser(&[], Command::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
    }

    /// The page as it is now, as a browser that connects is sent it.
    fn page_html(&self) -> String {
        let mut html = format!("<div><button data-at=\"counter.plus\">{}</button><input data-at=\"title_box\"><ul>", self.counter_count);
        for (&k, row) in &self.todos_rows {
            html.push_str(&row_html(k, row));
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

    fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        App::start(self, commands, out);
    }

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

/// The path of the row keyed `k`, then (`inside`) of the element there known by that address.
fn row_at(k: u64, inside: Option<String>) -> Vec<At> {
    let mut at = TODOS_ROWS.to_vec();
    at.push(At::Key(k.to_string()));
    at.extend(inside.map(At::Key));
    at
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

    /// The page at the start; a browser that connects is sent the page as it is now.
    #[test]
    fn a_browser_that_connects_gets_the_page() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |_: &[Step], c| first.push(c), &mut |_: Out| {});
        assert_eq!(first, [Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.into() }]);
        let (cs, _) = sent(&mut app, &[CONNECTED], BrowserEvent::Connected(Connected {}));
        assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.into() }]);
        sent(&mut app, &[COUNTER, PLUS], click());
        sent(&mut app, &[TITLE_BOX], enter("a<b"));
        sent(&mut app, &[TODOS, ROWS, Step::Key(0), DONE_BOX], BrowserEvent::Change(Change::default()));
        let (cs, _) = sent(&mut app, &[CONNECTED], BrowserEvent::Connected(Connected {}));
        let now = "<div><button data-at=\"counter.plus\">1</button><input data-at=\"title_box\"><ul><li data-key=\"0\"><input data-at=\"todos.rows.0.done_box\" type=\"checkbox\" checked>a&lt;b<button data-at=\"todos.rows.0.remove\">×</button></li></ul></div>";
        assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: now.into() }]);
    }

    /// Each element's event sends the command of the part it changed; the tenth click pages
    /// someone, through the user's `Outputs`.
    #[test]
    fn each_element_changes_its_part() {
        let mut app = App::new();
        for n in 1..=11 {
            let (cs, out) = sent(&mut app, &[COUNTER, PLUS], click());
            let at = vec![At::Place(0), At::Key("counter.plus".into()), At::Place(0)];
            assert_eq!(cs, [Command::TextChange { at, text: n.to_string() }]);
            assert_eq!(out, if n == 10 { vec![Out::Milestone(Milestone { count: 10 })] } else { vec![] });
        }
        // the first row: no `Enter` before it
        let (cs, _) = sent(&mut app, &[TITLE_BOX], enter("milk"));
        let milk = "<li data-key=\"0\"><input data-at=\"todos.rows.0.done_box\" type=\"checkbox\">milk<button data-at=\"todos.rows.0.remove\">×</button></li>";
        assert_eq!(cs, [Command::Insertion { at: [TODOS_ROWS.as_slice(), &[At::Place(0)]].concat(), html: milk.into() }]);
        // another key is heard by nobody
        let escape = BrowserEvent::KeyDown(KeyDown { key: "Escape".into(), ..KeyDown::default() });
        assert_eq!(sent(&mut app, &[TITLE_BOX], escape).0, []);
        let (cs, _) = sent(&mut app, &[TITLE_BOX], enter("tea"));
        assert_eq!(cs.len(), 1);
        let done_box = [TODOS, ROWS, Step::Key(0), DONE_BOX];
        let checked = |value| Command::AttributeChange { at: row_at(0, Some("todos.rows.0.done_box".into())), name: "checked".into(), value };
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, [checked(Value::On)]);
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, [checked(Value::Off)]);
        assert_eq!(sent(&mut app, &[TODOS, ROWS, Step::Key(0), REMOVE], click()).0, [Command::Removal { at: row_at(0, None) }]);
        // gone: nobody takes it, and nothing changes
        assert_eq!(sent(&mut app, &done_box, BrowserEvent::Change(Change::default())).0, []);
        assert_eq!(app.todos_rows.keys().copied().collect::<Vec<_>>(), [1]);
        // a row made now goes in after the one left
        let (cs, _) = sent(&mut app, &[TITLE_BOX], enter("jam"));
        assert!(matches!(&cs[..], [Command::Insertion { at, .. }] if at[..] == [At::Place(0), At::Place(2), At::Place(1)]));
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
