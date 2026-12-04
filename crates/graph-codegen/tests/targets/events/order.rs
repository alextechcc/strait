//! Target: answers in the log's order (the events design of 2026-11-28, `EventHandler`).
//! Hand-written first; the generator is to be changed to match.
//!
//! `starter` answers a `Go` with a `Ping` to `echo` and a `Note` to `rec`; `echo` answers the
//! `Ping` with a `Pong` to `rec`; `rec` keeps the kind of every event it took, newest first.
//!
//! - **All the answers to one event come before any answer to those answers** (book, "A
//!   run"), so `rec` takes `Note` before `Pong`. Every handler and every answer is known when
//!   compiling and no answer leads back to its sender, so the order is worked out when
//!   compiling: a `Go` handed to `starter` is `rec` taking `Note`, then `Pong`, in place. No
//!   queue, nothing that can go on without end, and `handle` cannot fail.
//! - **`In` by path**: `starter` takes `Go`, `echo` `Ping` (unit structs), `rec` any of the
//!   four (`RecEvent`, named for its owner).
//! - **`e.id` of a kind that carries nothing else is the kind**: `rec.lines` is the `RecEvent`
//!   of each event, so the event itself is kept.
//! - **A walk of the whole input keeps every event** (`KeptWhole`, as `log_all.rs`), newest
//!   first: a `VecDeque`, `push_front`. The program says it means it (`// silence:
//!   W-KEEPS-ALL`).
//! - **Nothing goes outside**: `Outputs` is empty.

use std::collections::VecDeque;

/// The program this is the target of (`crates/graph/tests/programs/events/order.graph`).
pub const PROGRAM: &str = r#"Go: { id }; Ping: { id }; Pong: { id }; Note: { id };
starter: EventHandler: {
    id,
    send: match event { Go => [Ping: { to: echo }, Note: { to: rec }], Init => None },
};
echo: EventHandler: { id, send: match event { Ping => Pong: { to: rec }, Init => None } };
rec: EventHandler: {
    id,
    event: Init | Go | Ping | Pong | Note,
    lines: [e.id for e in events],  // silence: W-KEEPS-ALL
};
"#;

/// `Go`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Go;

/// `Ping`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ping;

/// `Go | Ping | Pong | Note`: what `rec` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecEvent {
    Go,
    Ping,
    Pong,
    Note,
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `starter`.
    Starter(Go),
    /// Into `echo`.
    Echo(Ping),
    /// Into `rec`.
    Rec(RecEvent),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `rec.lines`: the kind of every event `rec` took, newest first.
    rec_lines: VecDeque<RecEvent>,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { rec_lines: VecDeque::new() }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        match e {
            // `Ping` to `echo` and `Note` to `rec`, then `echo`'s `Pong` to `rec`
            In::Starter(Go) => {
                self.rec_lines.push_front(RecEvent::Note);
                self.rec_lines.push_front(RecEvent::Pong);
            }
            In::Echo(Ping) => self.rec_lines.push_front(RecEvent::Pong),
            In::Rec(e) => self.rec_lines.push_front(e),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// `rec` takes the answers to a `Go` in the log's order, `Note` before `Pong`.
    #[test]
    fn the_answers_come_in_the_logs_order() {
        let mut app = App::new();
        for e in [In::Starter(Go), In::Rec(RecEvent::Ping), In::Echo(Ping), In::Starter(Go)] {
            app.handle(e, &mut ());
        }
        assert_eq!(format!("{:?}", app.rec_lines), "[Pong, Note, Pong, Ping, Pong, Note]");
    }
}
