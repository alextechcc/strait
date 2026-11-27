//! Target: a click counter (DESIGN_EVENTS.md, rewritten 2026-11-27, case 1). Hand-written
//! first, as a Rust programmer would write it; the generator is to be changed to match.
//!
//! The whole interface is events in, events out: `App::new()` hands in `Start` and gives what
//! it sent; `app.handle(e)` hands in one event and gives what went to the outside world.
//!
//! - **One `In` variant per input.** `counter.steps` (`[OnClick; _]`, a list nobody narrows)
//!   is the counter's input, so `In::Counter` hands an event into it. `OnClick` carries
//!   nothing but its kind, so the variant carries nothing.
//! - **What is kept is what the readers need** (the keep policy): `count` is `steps.len`, so
//!   the input is one count, `+= 1` per event; the events themselves are never kept.
//! - **Nothing goes outside**: `Out` is an empty `enum`, and `handle` keeps its `Vec<Out>`
//!   (which never allocates). The view is a page part: with no page in the program, nothing
//!   reads it, and it costs nothing (the page is `page.rs`).
//! - Nothing reads `place`, so places are not counted; no `When` or `Watch`, so nothing looks
//!   after the run; nothing can fail, so `handle` is no `Result`.

/// The program this is the target of.
pub const PROGRAM: &str = r#"OnClick: { id };
Counter: { steps: [OnClick; _], count: steps.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
"#;

/// An event handed in: one variant per input of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// An `OnClick` into `counter`'s input.
    Counter,
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`: how many events the counter's input holds.
    counter_count: i64,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Counter => self.counter_count += 1,
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// Each click is counted, and nothing goes outside.
    #[test]
    fn each_click_is_counted() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        assert_eq!(app.counter_count, 0);
        for n in 1..=3 {
            assert!(app.handle(In::Counter).is_empty());
            assert_eq!(app.counter_count, n);
        }
    }
}
