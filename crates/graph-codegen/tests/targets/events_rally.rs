//! Target: two things that answer each other (`rally` in `crates/graph/tests/events_rust.rs`),
//! on the events design of 2026-11-28 (`EventHandler`). Hand-written first; the generator is
//! to be changed to match.
//!
//! `left` and `right` send a `Ball` back and forth while its `n` lasts; `hits` counts what
//! both heard (`left.received.len + right.received.len`: one count, since nothing reads either
//! alone). How long a rally goes on is known only as the program runs, so the events wait in
//! a run-time queue, handled in the log's order, and one handed-in event may cause at most
//! `limit` events (`graph_runtime::EVENT_LIMIT`, as the evaluator's): past it, `handle` stops
//! with a `graph_runtime::Cascade` naming the event, a bug in the program rather than an
//! event it handles. Before any event each sends what its `send` is with `receive` `None`:
//! nothing, so `new()` sends nothing and handles no queue. Nothing goes outside: `Out` is
//! empty and nothing is pushed to it.

use graph_runtime::{Cascade, EVENT_LIMIT};
use std::collections::VecDeque;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Ball: { id, n: Int };
left: EventHandler: {
    id,
    receive: None | Ball,
    send: match receive {
        b: Ball => match b.n > 0 { true => Ball: { to: right, n: b.n - 1 }, false => None },
        None    => None,
    },
};
right: EventHandler: {
    id,
    receive: None | Ball,
    send: match receive {
        b: Ball => match b.n > 0 { true => Ball: { to: left, n: b.n - 1 }, false => None },
        None    => None,
    },
};
hits: { count: left.received.len + right.received.len };
"#;

/// The things an event can be handed to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Left,
    Right,
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Ball { to: To, n: i64 },
}

/// An event the program sends outside: none.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {}

/// The program running: what `hits` counted, and the limit of one cascade.
#[derive(Clone, Debug)]
pub struct App {
    hits_count: i64,
    limit: usize,
}

impl App {
    /// The program before any event: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { hits_count: 0, limit: EVENT_LIMIT }, Vec::new())
    }

    /// How many events one handed-in event may cause before `handle` stops.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Hands in one event and handles what it causes, in the log's order.
    pub fn handle(&mut self, event: In) -> Result<Vec<Out>, Cascade> {
        let handed = format!("{event:?}");
        let mut queue = VecDeque::from([event]);
        let mut handled = 0;
        while let Some(e) = queue.pop_front() {
            handled += 1;
            match e {
                // `hits` counts what either heard, then the one it is sent to answers
                In::Ball { to: To::Left, n } => {
                    self.hits_count += 1;
                    if n > 0 {
                        queue.push_back(In::Ball { to: To::Right, n: n - 1 });
                    }
                }
                In::Ball { to: To::Right, n } => {
                    self.hits_count += 1;
                    if n > 0 {
                        queue.push_back(In::Ball { to: To::Left, n: n - 1 });
                    }
                }
            }
            if handled + queue.len() > self.limit {
                return Err(Cascade { event: handed, limit: self.limit });
            }
        }
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        #[test]
        #[ignore = "slow: the full tier"]
        fn the_app_and_the_evaluator_agree() {
            let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, start) = App::new();
            assert!(start.is_empty());
            assert!(app.handle(In::Ball { to: To::Left, n: 3 }).unwrap().is_empty());
            assert!(ev.handle("Ball: { to: left, n: 3 }").unwrap().is_empty());
            assert_eq!(app.hits_count.to_string(), ev.show("hits.count").unwrap());
            assert_eq!(app.hits_count, 4);
            app.set_limit(6);
            ev.set_limit(6);
            assert!(app.handle(In::Ball { to: To::Left, n: 5 }).is_ok());
            assert!(ev.handle("Ball: { to: left, n: 5 }").is_ok());
            assert_eq!(app.hits_count.to_string(), ev.show("hits.count").unwrap());
            app.set_limit(5);
            ev.set_limit(5);
            assert!(app.handle(In::Ball { to: To::Left, n: 5 }).is_err());
            assert!(ev.handle("Ball: { to: left, n: 5 }").is_err());
            let (mut ev, _) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
            let (mut app, _) = App::new();
            let stop = app.handle(In::Ball { to: To::Right, n: 1000 }).unwrap_err();
            assert_eq!(ev.handle("Ball: { to: right, n: 1000 }").unwrap_err().code, "E-EVENTS-LIMIT");
            assert_eq!((stop.limit, stop.event.as_str()), (EVENT_LIMIT, "Ball { to: Right, n: 1000 }"));
        }
    }
}
