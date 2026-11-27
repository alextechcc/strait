//! Target: a button that counts on another counter (DESIGN_EVENTS.md, rewritten 2026-11-27,
//! case 2). Hand-written first; the generator is to be changed to match.
//!
//! The panel's button says where its event goes (`onclick: Increment: { to: counter }`), so
//! there is no panel logic: the panel has no input, keeps nothing and is nothing in Rust.
//!
//! - **A view's handler known when compiling is a `const In`.** When the browser reports a
//!   click, the host reads the handler's event from the page and hands it in, to its `to`
//!   when it has one, else to the nearest thing around the element. Both buttons' events and
//!   places are known when compiling, so what each click hands in is a constant
//!   (`COUNTER_CLICK`, `PANEL_CLICK`); both go into the counter's input.
//! - **An input of a choice of kinds carries that choice**: `[OnClick | Increment; _]` is
//!   `In::Counter(CounterEvent)`, an `enum` of the two kinds (named for its owner: the
//!   counter's event). The count reads only how many there are, so the kind is never looked
//!   at (`In::Counter(_)`).
//!
//! (The design's case 1 counter takes `[OnClick; _]`, which an `Increment` does not fit; the
//! counter here takes both. Report, "Choices".)

/// The program this is the target of.
pub const PROGRAM: &str = r#"OnClick: { id };
Increment: { id };
Counter: { steps: [OnClick | Increment; _], count: steps.len, view: button: { onclick: OnClick, body: f"{count}" } };
counter: Counter: { id };
panel: { view: button: { onclick: Increment: { to: counter }, body: "+1" } };
"#;

/// `OnClick | Increment`: what the counter's input takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CounterEvent {
    OnClick,
    Increment,
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// An event into `counter`'s input.
    Counter(CounterEvent),
}

/// What a click on the counter's button hands in: `OnClick`, to the counter around it.
pub const COUNTER_CLICK: In = In::Counter(CounterEvent::OnClick);
/// What a click on the panel's button hands in: `Increment: { to: counter }`.
pub const PANEL_CLICK: In = In::Counter(CounterEvent::Increment);

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `counter.count`.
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
            In::Counter(_) => self.counter_count += 1,
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// A click on either button counts on the counter.
    #[test]
    fn both_buttons_count_on_the_counter() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        for click in [PANEL_CLICK, COUNTER_CLICK, PANEL_CLICK] {
            assert!(app.handle(click).is_empty());
        }
        assert_eq!(app.counter_count, 3);
    }
}
