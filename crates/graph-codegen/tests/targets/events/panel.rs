//! Target: a counter and a panel that increments it (the events design of 2026-11-28).
//! Hand-written first; the generator is to be changed to match.
//!
//! - **The counter hears a choice of kinds**: `In::Counter(CounterEvent)`, an `enum` named for
//!   its owner, a unit variant for a kind with no fields.
//! - **A thing that only sends is nothing in Rust**: `panel` hears `Press` and sends
//!   `Increment: { to: counter }`, a thing inside, so `In::Panel(Press)` is a direct update of
//!   the counter in the panel's arm. The panel keeps nothing.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Press: { id };
Increment: { id };
Counter: EventHandler: { receive: None | Press | Increment, count: received.len };
counter: Counter: { id };
panel: EventHandler: { id, receive: None | Press, send: Increment: { to: counter } };
"#;

/// `Press`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Press;

/// `Press | Increment`: what the counter hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CounterEvent {
    Press,
    Increment,
}

/// An event handed in, by the path of the thing that hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `counter`.
    Counter(CounterEvent),
    /// Into `panel`.
    Panel(Press),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
    counter_count: i64,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { counter_count: 0 }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        match e {
            // the counter's own events, and the panel's `Increment` to it
            In::Counter(_) | In::Panel(Press) => self.counter_count += 1,
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// A press on the counter and one on the panel each count once.
    #[test]
    fn the_panel_increments_the_counter() {
        let mut app = App::new();
        app.handle(In::Counter(CounterEvent::Press), &mut ());
        app.handle(In::Panel(Press), &mut ());
        app.handle(In::Counter(CounterEvent::Increment), &mut ());
        assert_eq!(app.counter_count, 3);
    }
}
