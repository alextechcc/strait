//! Target: answers in the log's order (`order` in `crates/graph/tests/events_rust.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! `starter` answers a `Go` with a `Ping` to `echo` and a `Note` to `rec`; `echo` answers the
//! `Ping` with a `Pong` to `rec`. All the answers to one event come before any answer to those
//! answers, so `rec` hears `Note` before `Pong`. Every receiver and every answer is known when
//! compiling and no answer leads back to its sender, so the order of the log is worked out
//! when compiling too: a handed-in `Go` to `starter` is `rec` hearing `Note`, then `Pong`, in
//! place. No queue is needed, nothing can go on without end, and `handle` cannot fail.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Go: { id }; Ping: { id }; Pong: { id }; Note: { id };
starter: Receiver: Sender: { id, events_out: match events_in[-1] { _: Go => [Ping: { to: echo }, Note: { to: rec }], _ => [] } };
echo: Receiver: Sender: { id, events_out: match events_in[-1] { _: Ping => [Pong: { to: rec }], _ => [] } };
rec: Receiver: { id, lines: [e.id for e in events_in] };
"#;

/// The kinds of event: what `e.id` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Go,
    Ping,
    Pong,
    Note,
}

/// The things an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Starter,
    Echo,
    Rec,
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Go { to: To },
    Ping { to: To },
    Pong { to: To },
    Note { to: To },
}

/// An event the program sends outside: none.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {}

/// The program running: what `rec` heard.
#[derive(Clone, Debug)]
pub struct App {
    rec_lines: Vec<Kind>,
}

impl App {
    /// Hands in `Start`: nothing hears it.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { rec_lines: Vec::new() }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            // `Ping` to `echo` and `Note` to `rec`, then `echo`'s `Pong` to `rec`
            In::Go { to: To::Starter } => self.rec_lines.extend([Kind::Note, Kind::Pong]),
            In::Ping { to: To::Echo } => self.rec_lines.push(Kind::Pong),
            In::Go { to: To::Rec } => self.rec_lines.push(Kind::Go),
            In::Ping { to: To::Rec } => self.rec_lines.push(Kind::Ping),
            In::Pong { to: To::Rec } => self.rec_lines.push(Kind::Pong),
            In::Note { to: To::Rec } => self.rec_lines.push(Kind::Note),
            _ => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn lines(app: &App) -> String {
        let kinds: Vec<String> = app.rec_lines.iter().map(|k| format!("{k:?}")).collect();
        format!("[{}]", kinds.join(", "))
    }

    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        for (rust, text) in [
            (In::Go { to: To::Starter }, "Go: { to: starter }"),
            (In::Ping { to: To::Rec }, "Ping: { to: rec }"),
            (In::Ping { to: To::Echo }, "Ping: { to: echo }"),
            (In::Go { to: To::Starter }, "Go: { to: starter }"),
            (In::Go { to: To::Topic("all".into()) }, "Go: { to: \"all\" }"),
        ] {
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")).is_empty());
            assert_eq!(lines(&app), ev.show("rec.lines").unwrap(), "{text}");
        }
        assert_eq!(lines(&app), "[Note, Pong, Ping, Pong, Note, Pong]");
    }
}
