//! Target: two things that answer each other (the events design of 2026-11-28,
//! `EventHandler`). Hand-written first; the generator is to be changed to match.
//!
//! `left` and `right` send a `Ball` back and forth while its `n` lasts; `hits` counts what
//! both heard (`left.received.len + right.received.len`: one count, since nothing reads either
//! alone).
//!
//! - **`In` by path**: `In::Left(Ball)`, `In::Right(Ball)`; `Ball` is a struct of its fields.
//! - **A cycle of events is a run-time queue** (README rule H10). How long a rally goes on is
//!   known only as the program runs, so an event sent into a thing an event is already being
//!   delivered into waits, and is handled after the one before it, in the log's order. No arm
//!   adds more than one event, so at most one waits: the queue is `next: Option<In>`, no
//!   allocation.
//! - **A cascade is counted**: one handed-in event may cause at most `limit` events
//!   (`graph_runtime::EVENT_LIMIT`, as the evaluator's; `set_limit` changes it). Past it,
//!   `handle` stops with a `graph_runtime::Cascade` naming the event handed in, a bug in the
//!   program rather than an event it handles. A program with no cycle has no limit and its
//!   `handle` returns nothing.
//! - **Nothing goes outside**: `Outputs` is empty.

use graph_runtime::{Cascade, EVENT_LIMIT};

/// The program this is the target of.
pub const PROGRAM: &str = r#"Ball: { id, n: Int };
left: EventHandler: {
    id,
    receive: None | Ball,
    send: match receive {
        b: Ball => match b.n > 0 {
            true  => Ball: { to: right, n: b.n - 1 },
            false => None,
        },
        None => None,
    },
};
right: EventHandler: {
    id,
    receive: None | Ball,
    send: match receive {
        b: Ball => match b.n > 0 {
            true  => Ball: { to: left, n: b.n - 1 },
            false => None,
        },
        None => None,
    },
};
hits: { count: left.received.len + right.received.len };
"#;

/// `Ball`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ball {
    pub n: i64,
}

/// An event handed in, by the path of the thing that hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `left`.
    Left(Ball),
    /// Into `right`.
    Right(Ball),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `hits.count`: what both heard.
    hits_count: i64,
    /// How many events one event handed in may cause before `handle` stops.
    limit: usize,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { hits_count: 0, limit: EVENT_LIMIT }
    }

    /// How many events one event handed in may cause before `handle` stops.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Hands in one event and handles what it causes, in the order sent.
    ///
    /// # Errors
    ///
    /// A `Cascade` when the event causes more events than the limit: a cascade that does not
    /// end.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) -> Result<(), Cascade> {
        let handed = e;
        let mut next = Some(e);
        let mut caused: usize = 1;
        while let Some(e) = next.take() {
            if caused > self.limit {
                return Err(Cascade { event: format!("{handed:?}"), limit: self.limit });
            }
            // `hits` counts what either heard, then the one it is sent to answers
            match e {
                In::Left(b) => {
                    self.hits_count += 1;
                    if b.n > 0 {
                        next = Some(In::Right(Ball { n: b.n - 1 }));
                        caused += 1;
                    }
                }
                In::Right(b) => {
                    self.hits_count += 1;
                    if b.n > 0 {
                        next = Some(In::Left(Ball { n: b.n - 1 }));
                        caused += 1;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// A rally of `n` is `n + 1` hits; past the limit, `handle` stops and says which event.
    #[test]
    fn a_rally_goes_on_while_its_ball_lasts() {
        let mut app = App::new();
        app.handle(In::Left(Ball { n: 3 }), &mut ()).unwrap();
        assert_eq!(app.hits_count, 4);
        // six events: within a limit of six, past one of five
        app.set_limit(6);
        app.handle(In::Left(Ball { n: 5 }), &mut ()).unwrap();
        assert_eq!(app.hits_count, 10);
        app.set_limit(5);
        assert!(app.handle(In::Left(Ball { n: 5 }), &mut ()).is_err());
        let mut app = App::new();
        let stop = app.handle(In::Right(Ball { n: 1000 }), &mut ()).unwrap_err();
        assert_eq!((stop.limit, stop.event.as_str()), (EVENT_LIMIT, "Right(Ball { n: 1000 })"));
        // a host that wants one `enum` passes a closure
        App::new().handle(In::Left(Ball { n: 0 }), &mut |o: Out| match o {}).unwrap();
    }
}
