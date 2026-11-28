//! Target: two watches on one value, shown on a page (`examples/events/04_watching.graph`, the
//! events notebook's fourth step), on the events design of 2026-11-28 (`EventHandler`,
//! `Changed`). Hand-written first; the generator is to be changed to match.
//!
//! The room's temperature is `20 + warmers - coolers`; `too_hot` watches `room.temperature >
//! 22` and sends `TooHot` to `alerts` when it goes from `false` to `true`; `changes` watches
//! the temperature and shows what it was and is now, `c.old ?? "nothing"` the first time. The
//! page shows the three.
//!
//! - **The temperature is one `i64`**, stepped by each `Warmer` and `Cooler` (two counts of
//!   events read only as their difference are one number).
//! - **A watch on a value the program keeps needs no memory of its own.** After every run each
//!   watch has seen the value as it is, so the value before a run (a local) is what the watch
//!   remembers: `too_hot`'s `old` is `temperature > 22` of it, `changes`' `old` is it. Nothing
//!   is an `Option`: both first looks are in `new()`, where every value is known. `too_hot`
//!   sends when the value became true (`TooHot` to `alerts`, a direct update: one more event
//!   heard).
//! - **`changes`' text is kept as the text it shows** (a `match receive` read later): set by
//!   each `Changed` it hears. `alerts` keeps its count of events heard.
//! - **The page as in `events_page.rs`**: the first page is a `const`, and the watch's first
//!   `Changed` (`"was nothing, now 20"`, known) is a second `const` command, sent after it as
//!   the evaluator does. Each part that can change is a `const` path, compared and sent
//!   after the watches, in the page's order. The room's text `f"{temperature}° "` and the
//!   alerts' `f"too hot {n} times"` change exactly when their numbers do: the numbers are
//!   compared, the texts written only then.
//! - **Each input takes only the kinds it says** (`room` its `Warmer`s and `Cooler`s, `alerts`
//!   its `TooHot`s, the topic `connected` a browser's `Connected`; `changes` and `too_hot` only
//!   the runtime's `Changed`): anything else is refused by the runtime, and is not handed in.

use graph_html::patch::{Command, Escaped, Step};

/// The program this is the target of (after `html.graph`).
pub const PROGRAM: &str = r#"Warmer: { id };
Cooler: { id };
room: EventHandler: Component: {
    id,
    receive: None | Warmer | Cooler,
    temperature: 20 + [w for w: Warmer in received].len - [
        c
        for c: Cooler in received
    ].len,
    view: p: { body: [
        f"{temperature}° ",
        button: { onclick: Warmer, body: "warmer" },
        button: { onclick: Cooler, body: "cooler" },
    ] },
};
TooHot: { id };
alerts:  EventHandler: Component: { id, receive: None | TooHot, view: p: { body: f"too hot {received.len} times" } };
too_hot: EventHandler: {
    id,
    receive: None | (Changed: { of: room.temperature > 22 }),
    send: match receive { Changed: { old: false, new: true } => TooHot: { to: alerts }, _ => None },
};
changes: EventHandler: Component: {
    id,
    receive: None | (Changed: { of: room.temperature }),
    view: p: { body: match receive {
        c: Changed => f"was {c.old ?? \"nothing\"}, now {c.new}",
        None       => "",
    } },
};
page: BrowserPage: { id, view: div: { body: [room, alerts, changes] } };
"#;

/// The page at the start, as the browser is sent it.
pub const FIRST_PAGE: &str = "<div><p>20° <button onclick>warmer</button><button onclick>cooler</button></p>\
<p>too hot 0 times</p><p></p></div>";
/// What `changes` shows after the watch's first look.
const FIRST_CHANGE: &str = "was nothing, now 20";

/// The room's text, in the page's `div`, the first `p`.
const ROOM_TEXT: [Step; 3] = [Step::Place(0), Step::Place(0), Step::Place(0)];
/// The alerts' text, in the second `p`.
const ALERTS_TEXT: [Step; 3] = [Step::Place(0), Step::Place(1), Step::Place(0)];
/// `changes`' text, in the third `p`.
const CHANGES_TEXT: [Step; 3] = [Step::Place(0), Step::Place(2), Step::Place(0)];

/// The highest temperature that is not too hot.
const TOO_HOT_ABOVE: i64 = 22;

/// An id: of a thing the program names, or of one the host made while running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Room,
    Alerts,
    TooHot,
    Changes,
    Page,
    /// Made by the host (a browser that connected): the host's own number for it.
    Host(u64),
}

/// The inputs of the program an event can be handed into.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Room,
    Alerts,
    /// The topic `connected`, which the page steps over (`joined`).
    Connected,
}

/// An event handed in: the program's kinds, and `Connected`, which the host hands in when a
/// browser connects.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Warmer { to: To },
    Cooler { to: To },
    TooHot { to: To },
    Connected { to: To, conn: Id },
}

/// An event the program sends outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// `Patch: { to: browser, changes }`, from the page.
    Patch { changes: Vec<Command> },
}

impl Out {
    /// Who sent it: where the host's answer goes.
    #[must_use]
    pub const fn from(&self) -> Id {
        Id::Page
    }
}

/// The program running: the temperature, the count of alerts, and what `changes` shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `room.temperature`.
    room_temperature: i64,
    /// `alerts`' `received.len`.
    alerts_heard: i64,
    /// `changes`' text.
    changes_text: String,
}

/// `changes`' text for a `Changed`.
fn changed(old: Option<i64>, new: i64) -> String {
    match old {
        Some(old) => format!("was {old}, now {new}"),
        None => format!("was nothing, now {new}"),
    }
}

impl App {
    /// The program before any event, after its first look: the page is sent whole, then the
    /// watch's first look shows in it.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let app = Self { room_temperature: 20, alerts_heard: 0, changes_text: FIRST_CHANGE.to_string() };
        let page = Command::Insert { at: vec![Step::Place(0)], html: FIRST_PAGE.to_string() };
        let change = Command::Insert { at: CHANGES_TEXT.to_vec(), html: FIRST_CHANGE.to_string() };
        (app, vec![Out::Patch { changes: vec![page] }, Out::Patch { changes: vec![change] }])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        let (temperature, alerts) = (self.room_temperature, self.alerts_heard);
        match event {
            In::Warmer { to: To::Room } => self.room_temperature += 1,
            In::Cooler { to: To::Room } => self.room_temperature -= 1,
            In::TooHot { to: To::Alerts } => self.alerts_heard += 1,
            // the page answers a `Connected` with the page as it is now
            In::Connected { to: To::Connected, .. } => {
                out.push(Out::Patch { changes: vec![Command::Insert { at: vec![Step::Place(0)], html: self.page_html() }] });
            }
            other => unreachable!("refused by the runtime: {other:?}"),
        }

        // the watches: `too_hot` sends `TooHot` to `alerts` when its value went from `false`
        // to `true`, and `changes` hears a `Changed` when the temperature moved
        if self.room_temperature > TOO_HOT_ABOVE && temperature <= TOO_HOT_ABOVE {
            self.alerts_heard += 1;
        }
        // what `changes` shows after this run, when it heard something
        let changes = (self.room_temperature != temperature).then(|| format!("was {temperature}, now {}", self.room_temperature));

        // the page's parts that changed, in the page's order
        if self.room_temperature != temperature {
            let text = format!("{}° ", self.room_temperature);
            out.push(Out::Patch { changes: vec![Command::SetText { at: ROOM_TEXT.to_vec(), text }] });
        }
        if self.alerts_heard != alerts {
            let text = format!("too hot {} times", self.alerts_heard);
            out.push(Out::Patch { changes: vec![Command::SetText { at: ALERTS_TEXT.to_vec(), text }] });
        }
        if let Some(text) = changes {
            if text != self.changes_text {
                // an empty text is no node: it is put in, or taken out
                let change = if self.changes_text.is_empty() {
                    Command::Insert { at: CHANGES_TEXT.to_vec(), html: Escaped(&text).to_string() }
                } else if text.is_empty() {
                    Command::Remove { at: CHANGES_TEXT.to_vec() }
                } else {
                    Command::SetText { at: CHANGES_TEXT.to_vec(), text: text.clone() }
                };
                self.changes_text = text;
                out.push(Out::Patch { changes: vec![change] });
            }
        }
        out
    }

    /// The page as it is now, as the browser is sent it.
    fn page_html(&self) -> String {
        format!(
            "<div><p>{}° <button onclick>warmer</button><button onclick>cooler</button></p>\
             <p>too hot {} times</p><p>{}</p></div>",
            self.room_temperature,
            self.alerts_heard,
            Escaped(&self.changes_text)
        )
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};
    use graph_html::commands;

    /// `html.graph`, included as a notebook includes it. (Its text written before the
    /// program instead makes the evaluator send the page's first `InsideChanged` outside, to
    /// the host, where the page should hear it.)
    const HTML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph-html/html.graph");

    /// What the evaluator sent, as `Out`s: each `Patch`'s changes read as `Command`s.
    fn evaluated(ev: &mut Evaluated, sent: &[Sent], what: &str) -> Vec<Out> {
        sent.iter()
            .map(|s| {
                assert_eq!((s.kind().as_str(), s.to().as_str()), ("Patch", "browser"), "{what}: {s}");
                let changes = s.field("changes").unwrap().clone();
                let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
                let p = ev.program().unwrap();
                Out::Patch { changes: commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")) }
            })
            .collect()
    }

    fn same(app_out: &[Out], ev: &mut Evaluated, sent: &[Sent], what: &str) {
        assert_eq!(app_out, evaluated(ev, sent, what).as_slice(), "{what}");
        for (o, s) in app_out.iter().zip(sent) {
            assert_eq!(o.from(), Id::Page, "{what}");
            assert_eq!(s.from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("page"), "{what}");
        }
    }

    fn to_text(to: &To) -> String {
        match to {
            To::Room => "room".into(),
            To::Alerts => "alerts".into(),
            To::Connected => "connected".into(),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::Warmer { to } => format!("Warmer: {{ to: {} }}", to_text(to)),
            In::Cooler { to } => format!("Cooler: {{ to: {} }}", to_text(to)),
            In::TooHot { to } => format!("TooHot: {{ to: {} }}", to_text(to)),
            In::Connected { to, conn } => {
                assert_eq!(conn, &Id::Page);
                format!("Connected: {{ to: {}, conn: page.id }}", to_text(to))
            }
        }
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The Rust and the evaluator agree, event by event: every command sent to the browser,
        /// and the values the page shows.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_app_and_the_evaluator_agree() {
            let (mut ev, first) = Evaluated::new(&format!("include {HTML:?};\n{PROGRAM}")).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, start) = App::new();
            same(&start, &mut ev, &first, "Start");

            let script = [
                In::Warmer { to: To::Room },
                In::Warmer { to: To::Room },
                // 23: too hot
                In::Warmer { to: To::Room },
                // still too hot: nothing more is sent to `alerts`
                In::Warmer { to: To::Room },
                In::Cooler { to: To::Room },
                In::Cooler { to: To::Room },
                // too hot again
                In::Warmer { to: To::Room },
                In::Connected { to: To::Connected, conn: Id::Page },
                In::Cooler { to: To::Room },
                // `alerts` counts what it hears
                In::TooHot { to: To::Alerts },
            ];
            for rust in script {
                let e = text(&rust);
                let a = app.handle(rust);
                let b = ev.handle(&e).unwrap_or_else(|err| panic!("{e}: {err}"));
                same(&a, &mut ev, &b, &e);
                assert_eq!(app.room_temperature.to_string(), ev.show("room.temperature").unwrap(), "{e}");
            }
            // what no input takes is refused, and changes nothing
            for e in [
                "Warmer: { to: alerts }",
                "TooHot: { to: room }",
                "Warmer: { to: changes }",
                "Warmer: { to: too_hot }",
                "Warmer: { to: page }",
                "Connected: { to: page, conn: page.id }",
            ] {
                assert!(ev.handle(e).is_err(), "{e}");
            }
            assert_eq!(app.room_temperature.to_string(), ev.show("room.temperature").unwrap());
        }
    }

    /// The page written at run time is the first page, before the watch's first look.
    #[test]
    fn the_page_written_now_is_the_first_page_at_the_start() {
        let (mut app, _) = App::new();
        app.changes_text.clear();
        assert_eq!(app.page_html(), FIRST_PAGE);
    }
}
