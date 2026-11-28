//! **Replaced** by `events/panel.rs` and `events/log.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a panel that turns clicks into `Increment`s for a counter, and a log that hears a
//! channel and the panel (DESIGN_EVENTS.md, cases 2 and 3; `PANEL` in
//! `crates/graph-compiler/tests/events.rs`). Hand-written first; the generator is to be
//! changed to match.
//!
//! What it keeps:
//!
//! - `counter.count` is `events_in.len`: one number.
//! - `log.lines` is `[e.id for e in events_in]`, the kinds of what the log heard: a `Vec` of
//!   `Kind`, since the whole list is the value. Each event the log hears pushes one kind.
//! - The panel's `events_out` reads only the newest event: the panel keeps nothing.
//!
//! Who hears what is worked out when compiling, from each receiver's id and `listens_to`:
//! the counter hears what is sent to `counter`; the log has no id, so it hears only what is
//! sent to `"all"` and to `panel`. So an event handed to the panel is two direct updates, in
//! log order: the log pushes its kind (it heard it), and, for a click, the panel's
//! `Increment: { to: counter }` steps the count. The `Increment` is never a value: nothing
//! else that hears it (the log does not: it is addressed to the counter) could tell.
//!
//! Nothing is sent outside, so `Out` has no variants; `handle` still returns `Vec<Out>`, the
//! one shape every app has.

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
log: Receiver: { listens_to: ["all", panel], lines: [e.id for e in events_in] };
"#;

/// The kinds of event of the program: what `e.id` is for an event `e`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    OnClick,
    Increment,
}

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Counter,
    Panel,
    /// A channel: the log hears `"all"`.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    OnClick { to: To },
    Increment { to: To },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: the count and the log's lines.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
    /// `log.lines`: the kind of each event the log heard, oldest first.
    log_lines: Vec<Kind>,
}

impl App {
    /// Hands in `Start` (to `"start"`, which nobody here hears): nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let (kind, to) = match event {
            In::OnClick { to } => (Kind::OnClick, to),
            In::Increment { to } => (Kind::Increment, to),
        };
        match to {
            To::Counter => self.counter_count += 1,
            To::Panel => {
                // the log hears what is sent to the panel
                self.log_lines.push(kind);
                // the panel answers a click with `Increment: { to: counter }`
                if kind == Kind::OnClick {
                    self.counter_count += 1;
                }
            }
            To::Topic(topic) => {
                if topic == "all" {
                    self.log_lines.push(kind);
                }
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn lines(app: &App) -> String {
        let kinds: Vec<&str> = app
            .log_lines
            .iter()
            .map(|k| match k {
                Kind::OnClick => "OnClick",
                Kind::Increment => "Increment",
            })
            .collect();
        format!("[{}]", kinds.join(", "))
    }

    /// The Rust and the evaluator agree, event by event: what is sent (nothing), the count and
    /// the log's lines.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Topic("all".into()) }, "Increment: { to: \"all\" }"),
            (In::OnClick { to: To::Panel }, "OnClick: { to: panel }"),
            (In::Increment { to: To::Panel }, "Increment: { to: panel }"),
            (In::Increment { to: To::Counter }, "Increment: { to: counter }"),
            (In::OnClick { to: To::Counter }, "OnClick: { to: counter }"),
            (In::OnClick { to: To::Topic("all".into()) }, "OnClick: { to: \"all\" }"),
            (In::OnClick { to: To::Topic("elsewhere".into()) }, "OnClick: { to: \"elsewhere\" }"),
        ];
        for (rust, text) in script {
            let sent = app.handle(rust);
            let evaluated = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(sent.is_empty() && evaluated.is_empty(), "{text}: {evaluated:?}");
            assert_eq!(app.counter_count.to_string(), ev.show("counter.count").unwrap(), "{text}");
            assert_eq!(lines(&app), ev.show("log.lines").unwrap(), "{text}");
        }
        assert_eq!(app.counter_count, 4);
        assert_eq!(lines(&app), "[OnClick, Increment, OnClick, Increment, OnClick]");
    }
}
