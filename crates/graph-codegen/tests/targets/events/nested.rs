//! Target: elements that hear, inside other structs (the events design of 2026-11-28:
//! elements are things, the browser a `Host`). Hand-written first; the generator is to be
//! changed to match.
//!
//! - **A thing inside a thing is addressed by its path of ids.** `plus` is written in
//!   `Counter`'s braces, so each `Counter` has its own: `counter → plus` (book, "Identity", "A
//!   thing inside a thing"). It is `In::CounterPlus(Click)`, and the browser names it
//!   `[counter, plus]`; `entry → title_box` is `In::EntryTitleBox(KeyDown)`. `entry` itself
//!   is no thing (it has no id): only what hears is.
//! - **Only what is read crosses, nested fields too.** `title` reads `k.target.value` of the
//!   `KeyDown`, so `LISTEN` asks the browser for `target.value` (and `key`, which the narrowed
//!   `receive` tests), not the whole `target`: `target.checked` never leaves the browser.
//! - **`title` is the newest `Enter`'s text**: a `match receive` kept as the value it gives,
//!   the event's text moved in.

/// The program this is the target of.
pub const PROGRAM: &str = r#"include "../../../../graph-html/html.graph";

Counter: {
    plus:  button: EventHandler: { id, receive: None | Click, body: "+" },
    count: plus.received.len,
    view:  div: { body: [plus, f"{count}"] },
};
counter: Counter: { id };
entry: {
    title_box: input: EventHandler: { id, receive: None | (KeyDown: { key: "Enter" }) },
    title:     match title_box.receive { None => "", k: KeyDown => k.target.value },
};
"#;

use graph_html::{BrowserApp, BrowserEvent, Click, ElementCommand, KeyDown, Listen, Step};

/// `counter`, along a path.
const COUNTER: Step = Step::Name("counter");
/// `plus`, along a path.
const PLUS: Step = Step::Name("plus");
/// `entry`, along a path.
const ENTRY: Step = Step::Name("entry");
/// `title_box`, along a path.
const TITLE_BOX: Step = Step::Name("title_box");

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `counter → plus`.
    CounterPlus(Click),
    /// Into `entry → title_box`.
    EntryTitleBox(KeyDown),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
    /// `entry.title`: the newest `Enter`'s text.
    entry_title: String,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { counter_count: 0, entry_title: String::new() }
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, _browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        match e {
            In::CounterPlus(_) => self.counter_count += 1,
            In::EntryTitleBox(k) => {
                if k.key == "Enter" {
                    self.entry_title = k.target.value;
                }
            }
        }
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(COUNTER), Some(PLUS)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(ENTRY), Some(TITLE_BOX)], kind: "KeyDown", only: &[("key", &["Enter"])], fields: &["key", "target.value"] },
    ];

    fn browser(&mut self, at: &[Step], event: BrowserEvent, browser: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([COUNTER, PLUS], BrowserEvent::Click(c)) => In::CounterPlus(c),
            ([ENTRY, TITLE_BOX], BrowserEvent::KeyDown(c)) => In::EntryTitleBox(c),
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

    /// What the page script sends is read against `LISTEN` and routed by path; of the target,
    /// only its value crosses.
    #[test]
    fn each_element_hears_at_its_path() {
        let mut app = App::new();
        let listen = <App as BrowserApp<()>>::LISTEN;
        for json in [
            r#"{"at":["counter","plus"],"type":"Click","fields":{}}"#,
            r#"{"at":["entry","title_box"],"type":"KeyDown","fields":{"key":"Enter","target.value":"tea","target.checked":true}}"#,
        ] {
            let (at, e) = reported(listen, json).unwrap();
            if let BrowserEvent::KeyDown(k) = &e {
                assert!(!k.target.checked, "only what is read crosses");
            }
            app.browser(&at, e, &mut |_: &[Step], _| {}, &mut ());
        }
        assert_eq!((app.counter_count, app.entry_title.as_str()), (1, "tea"));
        // `plus` alone is no path of the program
        assert_eq!(reported(listen, r#"{"at":["plus"],"type":"Click","fields":{}}"#), None);
    }
}
