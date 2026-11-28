//! Target: an exponential filter over a list no thing owns (the events design of
//! 2026-11-28). Hand-written first; the generator is to be changed to match.
//!
//! Numbers: `F64` (NUMBERS_PROPOSAL.md, stage 1: a float is an `F64`, Rust's `f64`, written
//! `0.2f64`).
//!
//! - **A handler steps over whatever list its `received` is narrowed to**: `room`'s
//!   `received` is `kitchen`, so a reading handed into `kitchen` (`In::Kitchen`) steps the
//!   room in place. The list itself keeps nothing: its one reader reads only the newest.
//! - **An instance's values known when compiling are `const`s folded into its step**:
//!   `smoothing` is `0.2`, `1 - smoothing` is worked out when compiling (`KEEP`, the same
//!   `f64` subtraction the program does); `initial` (`None => initial`) is where the room
//!   starts. The step is one line of `f64` arithmetic, and `handle` cannot fail.
//! - The `check:` lines are proved when compiling; the test below runs the same fold with
//!   their values.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: F64 };
ExpFilter: EventHandler: {
    receive:   None | Reading,
    smoothing: F64,
    initial:   F64,
    value: match receive {
        None       => initial,
        r: Reading => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { received: kitchen, smoothing: 0.2f64, initial: 20f64 };

check: (ExpFilter: { smoothing: 0.5f64, initial: 0f64, received: [Reading: { value: 1f64 }, Reading: { value: 1f64 }] }).value;
check: 0.75f64;
"#;

/// `room.smoothing`.
const SMOOTHING: f64 = 0.2;
/// `1 - room.smoothing`.
const KEEP: f64 = 1.0 - SMOOTHING;
/// `room.initial`.
const INITIAL: f64 = 20.0;

/// `Reading`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub value: f64,
}

/// An event handed in, by the path of what hears it (a thing, or a list no thing owns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    /// Into `kitchen`.
    Kitchen(Reading),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct App {
    /// `room.value`.
    room_value: f64,
}

impl App {
    /// The program before any event: the room at `initial`.
    #[must_use]
    pub const fn new() -> Self {
        Self { room_value: INITIAL }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Kitchen(r) = e;
        self.room_value = self.room_value * SMOOTHING + r.value * KEEP;
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The program's `check`: two readings of `1` from `0` with `smoothing: 0.5` give `0.75`.
    #[test]
    fn the_check_holds() {
        let step = |v: f64, r: f64| v * 0.5 + r * (1.0 - 0.5);
        assert_eq!(step(step(0.0, 1.0), 1.0), 0.75);
    }

    /// The room follows the kitchen's readings, newest weighted `0.8`.
    #[test]
    fn the_room_follows_the_kitchen() {
        let mut app = App::new();
        assert_eq!(KEEP, 0.8);
        let mut expected = 20.0_f64;
        for r in [30.0, 30.0, 10.0, -4.5] {
            app.handle(In::Kitchen(Reading { value: r }), &mut ());
            expected = expected * 0.2 + r * 0.8;
            assert_eq!(app.room_value, expected);
        }
        // a reading that is no number makes the room none from then on, as `f64` does
        app.handle(In::Kitchen(Reading { value: f64::NAN }), &mut ());
        app.handle(In::Kitchen(Reading { value: 1.0 }), &mut ());
        assert!(app.room_value.is_nan());
    }
}
