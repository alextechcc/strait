//! Target: watches that look again (the events design of 2026-11-28, `EventHandler`,
//! `Changed`). Hand-written first; the generator is to be changed to match.
//!
//! `mirror` watches `a.count` and answers each change with an `Increment` to `b`; `shower`
//! watches `b.count` and sends each new count to `display`.
//!
//! - **The watches look again until a look changes nothing** (book, "A run"): what a change
//!   causes can change what another watch watches (`mirror`'s `Increment` changes `b.count`),
//!   so `shower` looks again after it. All the watches of one look see their values before any
//!   change of that look is handled.
//! - **The first looks are known when compiling**: both counts are 0, so `mirror` sends `b` an
//!   `Increment` and `shower` shows 0 (it looked before that `Increment`), then looks again
//!   and shows 1. `new()` is the program after them, `start` sends the two `Show`s.
//! - **A count stepped in an arm has changed**: `a.count` after an `Increment` into `a` is not
//!   what it was, so `mirror`'s change is handled with no test, and so is `shower`'s after it.
//!   Nothing is kept for either watch.
//! - `Show` goes to `display`, outside: its `Outputs` method.

/// The program this is the target of (`crates/graph/tests/programs/events/mirror.graph`).
pub const PROGRAM: &str = r#"Increment: { id }; Show: { id, n: Int };
display: Entity: { id };
a: EventHandler: { id, event: Init | Increment, count: events.len };
b: EventHandler: { id, event: Init | Increment, count: events.len };
mirror: EventHandler: {
    id,
    send: match event { Changed: { watched: a.count } => Increment: { to: b }, Init => None },
};
shower: EventHandler: {
    id,
    send: match event { c: Changed: { watched: b.count } => Show: { to: display, n: c.new }, Init => None },
};
"#;

/// `Increment`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Increment;

/// `Show`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Show {
    pub n: i64,
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `a`.
    A(Increment),
    /// Into `b`.
    B(Increment),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Show: { to: display, n }`, from `shower`.
    fn show(&mut self, e: Show);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Show(Show),
}

impl<F: FnMut(Out)> Outputs for F {
    fn show(&mut self, e: Show) {
        self(Out::Show(e));
    }
}

/// The program running: the two counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `a.count`.
    a_count: i64,
    /// `b.count`.
    b_count: i64,
}

impl App {
    /// The program after the first looks: `mirror`'s `Increment` has gone into `b`.
    #[must_use]
    pub const fn new() -> Self {
        Self { a_count: 0, b_count: 1 }
    }

    /// Sends what the program sends before any event: `shower`'s first look, then its look
    /// again after `mirror`'s `Increment`.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.show(Show { n: 0 });
        out.show(Show { n: 1 });
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        match e {
            In::A(Increment) => {
                self.a_count += 1;
                // `mirror` sees `a.count` change: an `Increment` into `b`, which `shower` sees
                self.b_count += 1;
                out.show(Show { n: self.b_count });
            }
            In::B(Increment) => {
                self.b_count += 1;
                out.show(Show { n: self.b_count });
            }
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// Each `Increment` into `a` is one into `b`; `shower` shows every count `b` reaches.
    #[test]
    fn the_watches_look_until_nothing_changes() {
        let mut app = App::new();
        let mut sent = Vec::new();
        app.start(&mut |o| sent.push(o));
        assert_eq!(sent, [Out::Show(Show { n: 0 }), Out::Show(Show { n: 1 })]);
        for (e, n) in [(In::A(Increment), 2), (In::B(Increment), 3), (In::A(Increment), 4)] {
            let mut sent = Vec::new();
            app.handle(e, &mut |o| sent.push(o));
            assert_eq!(sent, [Out::Show(Show { n })], "{e:?}");
        }
        assert_eq!((app.a_count, app.b_count), (2, 4));
    }
}
