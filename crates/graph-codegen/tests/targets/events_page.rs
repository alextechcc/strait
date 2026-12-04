//! **Replaced** by `events/page.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: the page (DESIGN_EVENTS.md, case 11; the program of
//! `crates/graph-html/tests/page_events.rs`). Hand-written first; the generator is to be
//! changed to match.
//!
//! `BrowserPage` sends the whole page when the program starts, and after that each part of
//! its `view` that can change sends its own command, through a `Watch` on it. In Rust:
//!
//! - **The first page is known when compiling** (every value is its start), so `App::new()`
//!   sends `FIRST_PAGE`, a `const`. A browser that connects later (`Connected`) is sent the
//!   page as it is now, written by `page_html` with the same shape; a test checks the two
//!   agree at the start.
//! - **Only the parts that can change are watched**: the counter's `disabled`, its text
//!   (`f"{count}"`) and the viewer's text. The panel's `"+1"` and the handlers (`onclick`)
//!   never change, so they have no watch and cost nothing. Where each part is (`at`) is known when compiling: a
//!   `const` path.
//! - **What a watch remembers is the value itself.** Each part is read only by its watch,
//!   and after every run the watch has seen the value as it is, so one copy is kept: the
//!   count, the viewer's text. A run keeps the value before it in a local (or works out the
//!   new one in a local) and compares at the end. The first look is in `new()`, where the
//!   values are known, so nothing is an `Option`. The count's text is `f"{count}"`, which
//!   changes exactly when the count does, so the count is compared, and the text written
//!   only when it changed.
//! - **An attribute that can change** (`disabled: count >= 3`) is one
//!   `Command::AttributeChange`, `Value::On`/`Value::Off` for a `Bool`. It follows from the count
//!   alone, so nothing more is remembered: the count before and after the run give it before
//!   and after.
//! - Each watch's event goes to the page, which answers with its own `Patch`, so a run that
//!   changes two parts sends two `Patch`es, in the order the parts are in the page.
//!
//! The commands are `graph_html::patch::Command`, what the host carries out on the browser's
//! page. Clicks and the viewer's events are as in `events_panel.rs` and `events_viewer.rs`:
//! direct updates.

use graph_html::patch::{Command, Escaped, Step, Value};

/// The program this is the target of (after `html.graph`).
pub const PROGRAM: &str = r#"OnClick: { id };
Increment: { id };
Counter: Receiver: Component: { count: events_in.len, view: Button: { onclick: OnClick, disabled: count >= 3, body: f"{count}" } };
counter: Counter: { id };
Panel: Receiver: Sender: Component: {
    target:     Address,
    events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
    view:       Button: { onclick: OnClick, body: "+1" },
};
panel: Panel: { id, target: counter };
Open: { id, path: Str };
Read: { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
Viewer: Receiver: Sender: Component: {
    events_out: match events_in[-1] { o: Open => [Read: { to: files, path: o.path }], _ => [] },
    view: Pre: { body: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        _                => "",
    } },
};
viewer: Viewer: { id };
page: BrowserPage: { id, view: Div: { body: [counter, panel, viewer] } };
"#;

/// The page at the start, as the browser is sent it.
pub const FIRST_PAGE: &str = "<div><button onclick>0</button><button onclick>+1</button><pre></pre></div>";

/// The counter's `button`: the first in the page's `div`.
const COUNTER_BUTTON: [Step; 2] = [Step::Place(0), Step::Place(0)];
/// Where the counter's text is: in the page's `div`, the first `button`.
const COUNTER_TEXT: [Step; 3] = [Step::Place(0), Step::Place(0), Step::Place(0)];
/// The viewer's text, inside its `pre`.
const VIEWER_TEXT: [Step; 3] = [Step::Place(0), Step::Place(2), Step::Place(0)];

/// An id: of a thing the program names, or of one the host made while running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Counter,
    Panel,
    Viewer,
    Page,
    /// Made by the host (a browser that connected): the host's own number for it.
    Host(u64),
}

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Counter,
    Panel,
    Viewer,
    Page,
    /// A channel: the page hears `"connected"`.
    Topic(String),
}

/// `Read`: a request for a file, the type of `request` in the answer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Read {
    pub path: String,
}

/// An event handed in: the program's kinds, and `Connected`, which the host hands in when a
/// browser connects.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    OnClick { to: To },
    Increment { to: To },
    Open { to: To, path: String },
    Read { to: To, path: String },
    ReadCompleted { to: To, request: Read, contents: String },
    Connected { to: To, conn: Id },
}

/// An event the program sends outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// `Read: { to: files, path }`, from the viewer.
    Read(Read),
    /// `Patch: { to: browser, changes }`, from the page.
    Patch { changes: Vec<Command> },
}

impl Out {
    /// Who sent it: where the host's answer goes.
    #[must_use]
    pub const fn from(&self) -> To {
        match self {
            Out::Read(_) => To::Viewer,
            Out::Patch { .. } => To::Page,
        }
    }
}

/// The program running: each part of the page that can change, as its watch last saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
    /// The viewer's text.
    viewer_text: String,
}

impl App {
    /// Hands in `Start`: the page is sent whole.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let first = Command::Insertion { at: vec![Step::Place(0)], html: FIRST_PAGE.to_string() };
        (Self::default(), vec![Out::Patch { changes: vec![first] }])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        let count = self.counter_count;
        // what the viewer shows after this event, when it heard it
        let mut viewer = None;
        match event {
            In::OnClick { to: To::Counter }
            | In::Increment { to: To::Counter }
            | In::Open { to: To::Counter, .. }
            | In::Read { to: To::Counter, .. }
            | In::ReadCompleted { to: To::Counter, .. }
            | In::Connected { to: To::Counter, .. } => self.counter_count += 1,
            // the panel answers a click with `Increment: { to: counter }`
            In::OnClick { to: To::Panel } => self.counter_count += 1,
            In::Open { to: To::Viewer, path } => {
                viewer = Some(format!("loading {path}"));
                out.push(Out::Read(Read { path }));
            }
            In::ReadCompleted { to: To::Viewer, contents, .. } => viewer = Some(contents),
            In::OnClick { to: To::Viewer }
            | In::Increment { to: To::Viewer }
            | In::Read { to: To::Viewer, .. }
            | In::Connected { to: To::Viewer, .. } => viewer = Some(String::new()),
            // the page hears what is sent to it and to `"connected"`, and answers a
            // `Connected` with the page as it is now
            In::Connected { to, .. } if matches!(&to, To::Page) || matches!(&to, To::Topic(t) if t == "connected") => {
                out.push(Out::Patch { changes: vec![Command::Insertion { at: vec![Step::Place(0)], html: self.page_html() }] });
            }
            // heard and answered with nothing, or heard by nobody
            _ => {}
        }

        // the watches, in the order their parts are in the page: the counter's button's
        // attribute, then its text, then the viewer's text
        if (self.counter_count >= 3) != (count >= 3) {
            let value = if self.counter_count >= 3 { Value::On } else { Value::Off };
            out.push(Out::Patch { changes: vec![Command::AttributeChange { at: COUNTER_BUTTON.to_vec(), name: "disabled".into(), value }] });
        }
        if self.counter_count != count {
            out.push(Out::Patch { changes: vec![Command::TextChange { at: COUNTER_TEXT.to_vec(), text: self.counter_count.to_string() }] });
        }
        if let Some(text) = viewer {
            if text != self.viewer_text {
                // an empty text is no node: it is put in, or taken out
                let change = if self.viewer_text.is_empty() {
                    Command::Insertion { at: VIEWER_TEXT.to_vec(), html: Escaped(&text).to_string() }
                } else if text.is_empty() {
                    Command::Removal { at: VIEWER_TEXT.to_vec() }
                } else {
                    Command::TextChange { at: VIEWER_TEXT.to_vec(), text: text.clone() }
                };
                self.viewer_text = text;
                out.push(Out::Patch { changes: vec![change] });
            }
        }
        out
    }

    /// The page as it is now, as the browser is sent it.
    fn page_html(&self) -> String {
        format!(
            "<div><button{} onclick>{}</button><button onclick>+1</button><pre>{}</pre></div>",
            if self.counter_count >= 3 { " disabled" } else { "" },
            self.counter_count,
            Escaped(&self.viewer_text)
        )
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};
    use graph_html::commands;

    const HTML: &str = include_str!("../../../graph-html/html.graph");

    /// What the evaluator sent, as `Out`s: each `Patch`'s changes read as `Command`s.
    fn evaluated(ev: &mut Evaluated, sent: &[Sent]) -> Vec<Out> {
        sent.iter()
            .map(|s| match s.kind().as_str() {
                "Patch" => {
                    assert_eq!(s.to(), "browser");
                    let changes = s.field("changes").unwrap().clone();
                    let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
                    let p = ev.program().unwrap();
                    Out::Patch { changes: commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")) }
                }
                "Read" => {
                    assert_eq!(s.to(), "files");
                    Out::Read(Read { path: s.field("path").and_then(|p| p.as_text()).unwrap().to_string() })
                }
                other => panic!("sent {other}"),
            })
            .collect()
    }

    fn from(s: &Sent) -> String {
        s.from.as_ref().and_then(|f| f.id_name()).unwrap_or_default()
    }

    fn same(app_out: &[Out], ev: &mut Evaluated, sent: &[Sent], what: &str) {
        assert_eq!(app_out, evaluated(ev, sent).as_slice(), "{what}");
        for (o, s) in app_out.iter().zip(sent) {
            let name = match o.from() {
                To::Viewer => "viewer",
                To::Page => "page",
                other => panic!("{other:?}"),
            };
            assert_eq!(name, from(s), "{what}");
        }
    }

    /// The Rust and the evaluator agree, event by event: every command sent to the browser,
    /// and every `Read` to `files`, with who sent it.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(&format!("{HTML}\n{PROGRAM}")).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        same(&start, &mut ev, &first, "Start");

        let read = |path: &str| Read { path: path.into() };
        let script = [
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }".to_string()),
            (In::Open { to: To::Viewer, path: "a<b.txt".into() }, "Open: { to: viewer, path: \"a<b.txt\" }".to_string()),
            (
                In::ReadCompleted { to: To::Viewer, request: read("a<b.txt"), contents: "hello".into() },
                "ReadCompleted: { to: viewer, request: Read: { path: \"a<b.txt\" }, contents: \"hello\" }".to_string(),
            ),
            (In::Open { to: To::Viewer, path: "b.txt".into() }, "Open: { to: viewer, path: \"b.txt\" }".to_string()),
            (In::OnClick { to: To::Viewer }, "OnClick: { to: viewer }".to_string()),
            (In::OnClick { to: To::Counter }, "OnClick: { to: counter }".to_string()),
            (In::Increment { to: To::Panel }, "Increment: { to: panel }".to_string()),
            // the third: the button is disabled
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }".to_string()),
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }".to_string()),
            (In::OnClick { to: To::Topic("nowhere".into()) }, "OnClick: { to: \"nowhere\" }".to_string()),
            (
                In::Connected { to: To::Topic("connected".into()), conn: Id::Page },
                "Connected: { to: \"connected\", conn: page.id }".to_string(),
            ),
            (
                In::ReadCompleted { to: To::Viewer, request: read("c"), contents: "x & y".into() },
                "ReadCompleted: { to: viewer, request: Read: { path: \"c\" }, contents: \"x & y\" }".to_string(),
            ),
            (
                In::Connected { to: To::Topic("connected".into()), conn: Id::Page },
                "Connected: { to: \"connected\", conn: page.id }".to_string(),
            ),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            same(&a, &mut ev, &b, &text);
        }
    }

    /// The page written at run time is the first page, at the start.
    #[test]
    fn the_page_written_now_is_the_first_page_at_the_start() {
        let (app, _) = App::new();
        assert_eq!(app.page_html(), FIRST_PAGE);
    }
}
