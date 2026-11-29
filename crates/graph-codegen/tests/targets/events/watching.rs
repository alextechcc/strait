//! Target: two watches on one value, shown on a page (`examples/events/04_watching.graph`, the
//! events notebook's fourth step, with its buttons as elements that hear), on the events
//! design of 2026-11-28 (`EventHandler`, `Changed`, the browser a `Host`). Hand-written first;
//! the generator writes it (README, rules P1–P5).
//!
//! The room's temperature is `20 + warmer's clicks - cooler's`; `too_hot` watches
//! `room.temperature > 22` and sends `TooHot` to `alerts` when it goes from `false` to `true`;
//! `changes` watches the temperature and shows what it was and is now, `c.old ?? "nothing"`
//! the first time. The page shows the three.
//!
//! - **`In` by path, with the library's kinds**: `In::Warmer(Click)`, `In::Cooler(Click)` (the
//!   buttons are `EventHandler`s), `In::Alerts(TooHot)`, `In::Connected(Connected)`.
//! - **The temperature is one `i64`**, stepped by each click: two counts read only as their
//!   difference are one number (`Form::Sum`), `+= 1` for the warmer's, `-= 1` for the
//!   cooler's.
//! - **A watch on a value the program keeps needs no memory of its own.** After every event
//!   each watch has seen the value as it is, so the value at the start of the run (a local) is
//!   what it remembers: `too_hot`'s `old` is `temperature > 22` of it, `changes`' `old` is it.
//!   `too_hot` sends when the value became true (`TooHot` to `alerts`, a direct update).
//! - **`changes`' text is kept as the text it shows**, set by each `Changed` it hears; the
//!   arms that can change it keep a copy of it as it was, which the page compares with.
//! - **The browser's commands go to its sink** (`html.graph`'s `Patch`, `to: browser`), one
//!   command at a time, with the path of the thing sent to (empty: the browser itself). What
//!   the first look sends is `start`: the page whole (`FIRST_PAGE`, known), then the watch's
//!   first `Changed` (`"was nothing, now 20"`, known), as the evaluator sends them. A browser
//!   that connects is sent the page as it is now (`page_html`, one `format!`). Each part that
//!   can change is a `const` path, compared after the watches in each arm that can change it,
//!   in the page's order; the room's and the alerts' texts are one number among known texts,
//!   so the numbers are compared and the texts written only then.
//! - **An element that hears is written with its address** (`data-at="warmer"`), as the
//!   browser's host writes it (`graph_html::commands`): the page script names it so, and it is
//!   what the element is known by.
//! - **Nothing goes outside the page**: `Outputs` is empty.

use graph_html::patch::{Command, Escaped, Step as At};
use graph_html::{BrowserApp, BrowserEvent, Click, Connected, ElementCommand, Listen, Step};

/// The program this is the target of (`crates/graph/tests/programs/events/watching.graph`).
pub const PROGRAM: &str = r#"include "../../../../graph-html/html.graph";

warmer: button: EventHandler: { id, receive: None | Click, body: "warmer" };
cooler: button: EventHandler: { id, receive: None | Click, body: "cooler" };
room: Component: {
    temperature: 20 + warmer.received.len - cooler.received.len,
    view:        p: { body: [f"{temperature}° ", warmer, cooler] },
};
TooHot: { id };
alerts: EventHandler: Component: {
    id,
    receive: None | TooHot,
    view:    p: { body: f"too hot {received.len} times" },
};
too_hot: EventHandler: {
    id,
    receive: None | (Changed: { of: room.temperature > 22 }),
    send: match receive {
        Changed: { old: false, new: true } => TooHot: { to: alerts },
        _ => None,
    },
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

/// Where the page goes in the place it is shown in.
const PAGE: [At; 1] = [At::Place(0)];
/// Where `room.text` is on the page: in the page's `div`, the first `p`.
const ROOM_TEXT: [At; 3] = [At::Place(0), At::Place(0), At::Place(0)];
/// Where `alerts.text` is: in the second `p`.
const ALERTS_TEXT: [At; 3] = [At::Place(0), At::Place(1), At::Place(0)];
/// Where `changes.text` is: in the third `p`.
const CHANGES_TEXT: [At; 3] = [At::Place(0), At::Place(2), At::Place(0)];
/// The page at the start, as the browser is sent it.
const FIRST_PAGE: &str = "<div><p>20° <button data-at=\"warmer\">warmer</button><button data-at=\"cooler\">cooler</button></p>\
<p>too hot 0 times</p><p></p></div>";
/// `warmer`, along a path.
const WARMER: Step = Step::Name("warmer");
/// `cooler`, along a path.
const COOLER: Step = Step::Name("cooler");
/// `connected` (`html.graph`'s list of the browsers that open the page), along a path.
const CONNECTED: Step = Step::Name("connected");

/// `TooHot`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TooHot;

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `warmer`.
    Warmer(Click),
    /// Into `cooler`.
    Cooler(Click),
    /// Into `alerts`.
    Alerts(TooHot),
    /// Into `connected`: a browser opened the page.
    Connected(Connected),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running: the count of alerts, what `changes` shows, and the temperature.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `alerts.view.body`'s count: `alerts.received.len`.
    alerts_view_body: i64,
    /// `changes.view.body`: what `changes` shows.
    changes_view_body: String,
    /// `room.temperature`.
    room_temperature: i64,
}

impl App {
    /// The program before any event (after the watch's first look, which `start` sends).
    #[must_use]
    pub fn new() -> Self {
        Self { alerts_view_body: 0, changes_view_body: "was nothing, now 20".to_string(), room_temperature: 20 }
    }

    /// Sends what the program sends before any event: the page whole, then the watch's first
    /// look in it.
    pub fn start(&mut self, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        browser(&[], Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.to_string() });
        browser(&[], Command::Insertion { at: CHANGES_TEXT.to_vec(), html: "was nothing, now 20".to_string() });
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        let alerts_view_body = self.alerts_view_body;
        let room_temperature = self.room_temperature;
        match e {
            In::Warmer(_) => {
                let changes_view_body = self.changes_view_body.clone();
                self.room_temperature += 1;
                self.look(room_temperature, alerts_view_body, &changes_view_body, browser);
            }
            In::Cooler(_) => {
                let changes_view_body = self.changes_view_body.clone();
                self.room_temperature -= 1;
                self.look(room_temperature, alerts_view_body, &changes_view_body, browser);
            }
            In::Alerts(TooHot) => {
                self.alerts_view_body += 1;
                self.alerts_text(alerts_view_body, browser);
            }
            // the page answers a browser that connects with the page as it is now
            In::Connected(_) => browser(&[], Command::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
    }

    /// After the temperature changed: the watches (`too_hot` sends `TooHot` to `alerts` when
    /// its value became true, `changes` hears the change), then the page's parts that changed,
    /// in the page's order.
    fn look(&mut self, room_temperature: i64, alerts_view_body: i64, changes_view_body: &str, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        if self.room_temperature > 22 && !(room_temperature > 22) {
            self.alerts_view_body += 1;
        }
        if self.room_temperature != room_temperature {
            self.changes_view_body = format!("was {}, now {}", room_temperature, self.room_temperature);
        }
        if self.room_temperature != room_temperature {
            browser(&[], Command::TextChange { at: ROOM_TEXT.to_vec(), text: format!("{}° ", self.room_temperature) });
        }
        self.alerts_text(alerts_view_body, browser);
        if self.changes_view_body != changes_view_body {
            // an empty text is no node: it is put in, or taken out
            let change = if changes_view_body.is_empty() {
                Command::Insertion { at: CHANGES_TEXT.to_vec(), html: Escaped(&self.changes_view_body).to_string() }
            } else if self.changes_view_body.is_empty() {
                Command::Removal { at: CHANGES_TEXT.to_vec() }
            } else {
                Command::TextChange { at: CHANGES_TEXT.to_vec(), text: self.changes_view_body.clone() }
            };
            browser(&[], change);
        }
    }

    /// The alerts' text, when their count changed.
    fn alerts_text(&self, alerts_view_body: i64, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        if self.alerts_view_body != alerts_view_body {
            browser(&[], Command::TextChange { at: ALERTS_TEXT.to_vec(), text: format!("too hot {} times", self.alerts_view_body) });
        }
    }

    /// The page as it is now, as a browser that connects is sent it.
    fn page_html(&self) -> String {
        format!(
            "<div><p>{}° <button data-at=\"warmer\">warmer</button><button data-at=\"cooler\">cooler</button></p>\
             <p>too hot {} times</p><p>{}</p></div>",
            self.room_temperature,
            self.alerts_view_body,
            Escaped(&self.changes_view_body)
        )
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(WARMER)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(COOLER)], kind: "Click", only: &[], fields: &[] },
    ];

    fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        App::start(self, commands, out);
    }

    fn browser(&mut self, at: &[Step], event: BrowserEvent, browser: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([CONNECTED], BrowserEvent::Connected(c)) => In::Connected(c),
            ([WARMER], BrowserEvent::Click(c)) => In::Warmer(c),
            ([COOLER], BrowserEvent::Click(c)) => In::Cooler(c),
            // an element no longer there, or an event nothing there hears
            _ => return,
        };
        self.handle(e, browser, out);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};
    use graph_html::commands;

    /// Where the program's `include` is read from.
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph/tests/programs/events");

    /// What the evaluator sent, as the commands each `Patch` holds, in order.
    fn evaluated(ev: &mut Evaluated, sent: &[Sent], what: &str) -> Vec<Command> {
        let mut out = Vec::new();
        for s in sent {
            assert_eq!((s.kind().as_str(), s.to().as_str()), ("Patch", "browser"), "{what}: {s}");
            let changes = s.field("changes").unwrap().clone();
            let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
            let p = ev.program().unwrap();
            out.extend(commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")));
        }
        out
    }

    /// The event as the evaluator is handed it, and the input it goes into.
    fn text(e: &In) -> (&'static str, &'static str) {
        const CLICK: &str = "Click: { target: { value: \"\", checked: false }, time_ms: 0 }";
        match e {
            In::Warmer(_) => ("warmer", CLICK),
            In::Cooler(_) => ("cooler", CLICK),
            In::Alerts(TooHot) => ("alerts", "TooHot"),
            In::Connected(_) => ("connected", "Connected: { conn: page.id }"),
        }
    }

    /// The commands one event sends.
    fn sent(app: &mut App, e: In) -> Vec<Command> {
        let mut cs = Vec::new();
        app.handle(e, &mut |to: &[Step], c| {
            assert!(to.is_empty());
            cs.push(c);
        }, &mut ());
        cs
    }

    /// Too hot once past 22, not again while it stays so; a browser that connects gets the
    /// page as it is.
    #[test]
    fn the_watches_follow_the_room() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |_: &[Step], c| first.push(c), &mut ());
        assert_eq!(first.len(), 2);
        for _ in 0..2 {
            sent(&mut app, In::Warmer(Click::default()));
        }
        let cs = sent(&mut app, In::Warmer(Click::default()));
        assert_eq!(cs[1], Command::TextChange { at: ALERTS_TEXT.to_vec(), text: "too hot 1 times".into() });
        assert_eq!(sent(&mut app, In::Warmer(Click::default())).len(), 2);
        let cs = sent(&mut app, In::Connected(Connected {}));
        assert_eq!(
            cs,
            [Command::Insertion {
                at: PAGE.to_vec(),
                html: "<div><p>24° <button data-at=\"warmer\">warmer</button><button data-at=\"cooler\">cooler</button></p><p>too hot 1 times</p><p>was 23, now 24</p></div>".into()
            }]
        );
        // the page written now is the first page, before the watch's first look
        let mut start = App::new();
        start.changes_view_body.clear();
        assert_eq!(start.page_html(), FIRST_PAGE);
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The Rust and the evaluator agree, event by event: every command sent to the browser,
        /// and the temperature.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_app_and_the_evaluator_agree() {
            let (mut ev, first) = Evaluated::with_files(PROGRAM, Some(DIR.into()), graph_compiler::book::include::Files::Read).unwrap_or_else(|e| panic!("{e}"));
            let mut app = App::new();
            let mut start = Vec::new();
            app.start(&mut |_: &[Step], c| start.push(c), &mut ());
            assert_eq!(start, evaluated(&mut ev, &first, "the start"));
            let click = || Click::default();
            let script = [
                In::Warmer(click()),
                In::Warmer(click()),
                // 23: too hot
                In::Warmer(click()),
                // still too hot: nothing more is sent to `alerts`
                In::Warmer(click()),
                In::Cooler(click()),
                In::Cooler(click()),
                // too hot again
                In::Warmer(click()),
                In::Connected(Connected {}),
                In::Cooler(click()),
                // `alerts` counts what it hears
                In::Alerts(TooHot),
            ];
            for rust in script {
                let (into, text) = text(&rust);
                let what = format!("{into} ← {text}");
                let a = sent(&mut app, rust);
                let b = ev.handle_into(into, text).unwrap_or_else(|err| panic!("{what}: {err}"));
                assert_eq!(a, evaluated(&mut ev, &b, &what), "{what}");
                assert_eq!(app.room_temperature.to_string(), ev.show("room.temperature").unwrap(), "{what}");
            }
            // what no input takes is refused, and changes nothing
            for e in ["TooHot: { to: warmer }", "Click: { to: alerts }", "TooHot: { to: changes }", "TooHot: { to: too_hot }", "TooHot: { to: page }"] {
                assert!(ev.handle(e).is_err(), "{e}");
            }
            assert_eq!(app.room_temperature.to_string(), ev.show("room.temperature").unwrap());
        }
    }
}
