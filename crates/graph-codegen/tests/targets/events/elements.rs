//! Target: elements that hear (the events design, browser events decided 2026-11-28): an
//! element that hears is an `EventHandler` taking the kinds its `events` (or its `match event`) names; `html.graph` declares the
//! browser as a `Host` (`browser: Host: { rust: "graph_html::BrowserApp", things: Element |
//! VoidElement, events: BrowserEvent, commands: ElementCommand }`). Hand-written first; the
//! generator is to be changed to match.
//!
//! - **`In` by path, with the library's kinds**: `In::Plus(graph_html::Click)`,
//!   `In::TitleBox(graph_html::KeyDown)`.
//! - **A narrowed kind is tested where it is heard**: `title_box` hears `KeyDown`s whose `key`
//!   is `Enter` or `Escape`, so its arm takes only those (another key, handed in from Rust,
//!   changes nothing), and the browser is told the same in `LISTEN` (`only`), so other keys
//!   never leave it; the field tested crosses (`fields`).
//! - **`impl graph_html::BrowserApp`**: `LISTEN` (what each element hears, the fields read),
//!   and the routing from an element's path to its `In`. Nothing is sent to the browser here (no
//!   page): the sink is there and unused.

/// The program this is the target of.
pub const PROGRAM: &str = r#"include "../../../../graph-html/html.graph";

plus: Button: EventHandler: { id, event: Init | Click, body: "+" };
count: plus.events.len;
title_box: Input: EventHandler: { id, event: Init | (KeyDown: { key: "Enter" | "Escape" }) };
entered: title_box.events.len;
"#;

use graph_html::{BrowserApp, BrowserEvent, Click, ElementCommand, KeyDown, Listen, Step};

/// `plus`, along a path.
const PLUS: Step = Step::Name("plus");
/// `title_box`, along a path.
const TITLE_BOX: Step = Step::Name("title_box");

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `plus`.
    Plus(Click),
    /// Into `title_box`.
    TitleBox(KeyDown),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `count`.
    count: i64,
    /// `entered`.
    entered: i64,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { count: 0, entered: 0 }
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, _browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        match e {
            In::Plus(_) => self.count += 1,
            In::TitleBox(e) => {
                if e.key == "Enter" || e.key == "Escape" {
                    self.entered += 1;
                }
            }
        }
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(PLUS)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TITLE_BOX)], kind: "KeyDown", only: &[("key", &["Enter", "Escape"])], fields: &["key"] },
    ];

    fn browser(&mut self, at: &[Step], event: BrowserEvent, browser: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([PLUS], BrowserEvent::Click(c)) => In::Plus(c),
            ([TITLE_BOX], BrowserEvent::KeyDown(c)) => In::TitleBox(c),
            // an element no longer there, or an event nothing there hears
            _ => return,
        };
        self.handle(e, browser, out);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_html::app::reported;

    /// What the page script sends is read against `LISTEN` and routed; another key never
    /// crosses, and handed in from Rust it changes nothing.
    #[test]
    fn each_element_hears_what_it_says() {
        let mut app = App::new();
        let listen = <App as BrowserApp<()>>::LISTEN;
        for json in [r#"{"at":["plus"],"type":"Click","fields":{}}"#, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"Enter"}}"#] {
            let (at, e) = reported(listen, json).unwrap();
            app.browser(&at, e, &mut |_: &[Step], _| {}, &mut ());
        }
        assert_eq!(reported(listen, r#"{"at":["title_box"],"type":"KeyDown","fields":{"key":"a"}}"#), None);
        app.handle(In::TitleBox(KeyDown { key: "a".into(), ..KeyDown::default() }), &mut |_: &[Step], _| {}, &mut ());
        assert_eq!((app.count, app.entered), (1, 1));
    }
}
