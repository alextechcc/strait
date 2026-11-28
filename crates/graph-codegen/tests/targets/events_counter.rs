//! **Replaced** by `events/counter.rs` and `events/panel.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a counter and a panel that turns clicks into `Increment`s for it (DESIGN_EVENTS.md,
//! cases 1 and 2), with a watch on the count that shows it outside (`display`). Hand-written
//! first, as a Rust programmer would write the app; the generator is to be changed to match.
//!
//! The whole interface is events in, events out: `App::new()` hands in `Start` and gives what
//! the program sent; `app.handle(e)` hands in one event and gives what it sent outside. Rust
//! never reads the program's fields.
//!
//! What it keeps is what its readers need, nothing more:
//!
//! - `counter.count` is `events_in.len`: one number, stepped by one for each event the
//!   counter hears. The events themselves are never kept.
//! - The panel's `events_out` reads only the newest event, so the panel keeps nothing.
//! - The watch on `counter.count` keeps the count it last saw (`None` before the first look).
//!
//! Every receiver is known when compiling, so no event is a value at run time: the panel's
//! `Increment: { to: counter }` is a direct update of the count inside `handle` (the target
//! is a constant), and the watch's `CountChanged` to `shown` is the `Show` it sends. There is
//! no queue and no log: nothing else handled for the same event reads what those touch.
//! Nothing can cascade without end, so `handle` cannot fail.

/// The program this is the target of.
pub const PROGRAM: &str = r#"OnClick: { id };
Increment: { id };
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
Panel: Receiver: Sender: {
    target:     Address,
    events_out: match events_in[-1] { _: OnClick => [Increment: { to: target }], _ => [] },
};
panel: Panel: { id, target: counter };
CountChanged: { id, old: Int | None, new: Int };
Show: { id, count: Int };
display: Entity: { id };
shown: Receiver: Sender: {
    id,
    watch:      Watch: { value: counter.count, on_change: CountChanged },
    events_out: match events_in[-1] { c: CountChanged => [Show: { to: display, count: c.new }], _ => [] },
};
"#;

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Counter,
    Panel,
    Shown,
    /// A channel: nothing in this program listens to one, so what is sent there is heard by
    /// nobody.
    Topic(String),
}

/// An event handed in: one variant per kind of the program, each with where it goes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    OnClick { to: To },
    Increment { to: To },
    CountChanged { to: To, old: Option<i64>, new: i64 },
    Show { to: To, count: i64 },
}

/// An event the program sends outside: the only one is `Show` to `display`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `Show: { to: display, count }`, sent by `shown`.
    Show { count: i64 },
}

/// The program running: the count, and what the watch on it last saw.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`: how many events the counter has heard.
    counter_count: i64,
    /// `shown.watch`: the count when it last looked.
    shown_watch: Option<i64>,
}

impl App {
    /// Hands in `Start` (to `"start"`, which nobody here hears) and gives what was sent: the
    /// watch's first look, `Show: { count: 0 }`.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let mut app = Self { counter_count: 0, shown_watch: None };
        let mut out = Vec::new();
        app.watches(&mut out);
        (app, out)
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            // the counter hears whatever is sent to it
            In::OnClick { to: To::Counter }
            | In::Increment { to: To::Counter }
            | In::CountChanged { to: To::Counter, .. }
            | In::Show { to: To::Counter, .. } => self.counter_count += 1,
            // the panel answers a click with `Increment: { to: counter }`
            In::OnClick { to: To::Panel } => self.counter_count += 1,
            // `shown` answers a `CountChanged` with `Show: { to: display, count: new }`
            In::CountChanged { to: To::Shown, new, .. } => out.push(Out::Show { count: new }),
            // heard, and answered with nothing; or heard by nobody
            In::Increment { to: To::Panel }
            | In::CountChanged { to: To::Panel, .. }
            | In::Show { to: To::Panel | To::Shown, .. }
            | In::OnClick { to: To::Shown }
            | In::Increment { to: To::Shown }
            | In::OnClick { to: To::Topic(_) }
            | In::Increment { to: To::Topic(_) }
            | In::CountChanged { to: To::Topic(_), .. }
            | In::Show { to: To::Topic(_), .. } => {}
        }
        self.watches(&mut out);
        out
    }

    /// After the run: the watch on `counter.count` sends `CountChanged` to `shown` when the
    /// count moved, which sends `Show` to `display`.
    fn watches(&mut self, out: &mut Vec<Out>) {
        if self.shown_watch != Some(self.counter_count) {
            self.shown_watch = Some(self.counter_count);
            out.push(Out::Show { count: self.counter_count });
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn shown(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Show { count }| format!("Show: {{ to: display, count: {count} }}")).collect()
    }

    fn evaluated(out: Vec<graph_compiler::book::events::Sent>) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    /// The Rust and the evaluator agree, event by event.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_send_the_same() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(shown(&start), evaluated(first));
        assert_eq!(shown(&start), vec!["Show: { to: display, count: 0 }"]);
        let script = [
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Panel }, "Increment: { to: panel }"),
            (In::Increment { to: To::Counter }, "Increment: { to: counter }"),
            (In::OnClick { to: To::Topic("all".into()) }, "OnClick: { to: \"all\" }"),
            (In::CountChanged { to: To::Shown, old: None, new: 7 }, "CountChanged: { to: shown, old: None, new: 7 }"),
        ];
        for (rust, text) in script {
            let a = shown(&app.handle(rust));
            let b = evaluated(ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        assert_eq!(app.counter_count, 3);
        assert_eq!(ev.show("counter.count").unwrap(), "3");
    }
}
