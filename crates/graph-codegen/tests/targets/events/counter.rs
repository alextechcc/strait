//! Target: a click counter (the events design of 2026-11-28, `EventHandler`). Hand-written
//! first, as a Rust programmer would write it; the generator is to be changed to match.
//!
//! - **In, typed by path.** `counter` hears `OnClick`, so `In::Counter(OnClick)` hands one
//!   into it. A kind with no fields is a unit struct: the variant still says which kind it is.
//! - **What is kept is what the readers need**: `count` is `received.len`, one count, `+= 1`
//!   per event; the events themselves are never kept.
//! - **Out through callbacks.** `handle(e, out)` takes the program's `Outputs`, one method per
//!   kind sent to an outside thing: none here, so the trait is empty and `()` implements it.
//!   `Out` (one value per kind sent outside) is for hosts that want one `enum`, through the
//!   impl for `FnMut(Out)`. Nothing is allocated, so the same code runs on `no_std`.
//! - **`new` is a `const fn`**: nothing is sent before any event (no `send` in a `None` arm).

/// The program this is the target of.
pub const PROGRAM: &str = r#"OnClick: { id };
Counter: EventHandler: { receive: None | OnClick, count: received.len };
counter: Counter: { id };
"#;

/// `OnClick`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct OnClick;

/// An event handed in, by the path of the thing that hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `counter`.
    Counter(OnClick),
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
    /// `counter.count`: how many events the counter heard.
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
        let In::Counter(OnClick) = e;
        self.counter_count += 1;
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// Each click is counted, and nothing goes outside.
    #[test]
    fn each_click_is_counted() {
        let mut app = App::new();
        assert_eq!(app.counter_count, 0);
        for n in 1..=3 {
            app.handle(In::Counter(OnClick), &mut ());
            assert_eq!(app.counter_count, n);
        }
        // a host that wants one `enum` passes a closure
        app.handle(In::Counter(OnClick), &mut |o: Out| match o {});
        assert_eq!(app.counter_count, 4);
    }

    /// The program before any event is known when compiling.
    #[test]
    fn new_is_const() {
        const START: App = App::new();
        assert_eq!(START.counter_count, 0);
    }
}
