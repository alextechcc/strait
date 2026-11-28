//! Target: an exponential filter over a topic (DESIGN_EVENTS.md, rewritten 2026-11-27,
//! case 5). Hand-written first; the generator is to be changed to match.
//!
//! Numbers: `Float64` (`f64` in Rust), written `0.2.float`. (The target was first written with
//! NUMBERS_PROPOSAL.md's `F64` and `0.2.f64`, which the library does not have yet.)
//!
//! - **A kind folds over whatever series it is given**: `room`'s `steps` is the topic
//!   `kitchen`, so a reading handed into `kitchen` (`In::Kitchen`) steps the room in place.
//!   The topic itself keeps nothing: its one reader reads only the newest reading.
//! - **An instance's values known when compiling are `const`s folded into its step**:
//!   `smoothing` is `0.2`, `1 - smoothing` is worked out when compiling (`KEEP`, the same
//!   `f64` subtraction the program does); `initial` (`[] => initial`) is where the room
//!   starts. The step is one line of `f64` arithmetic, and `handle` cannot fail.
//! - The `check:` lines are proved when compiling; the test below runs the same fold with
//!   their values.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: Float64 };
ExpFilter: Series: {
    smoothing: Float64,
    initial:   Float64,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { steps: kitchen, smoothing: 0.2.float, initial: 20.float };

check: (ExpFilter: { smoothing: 0.5.float, initial: 0.float, steps: [Reading: { value: 1.float }, Reading: { value: 1.float }] }).value;
check: 0.75.float;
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

/// An event handed in: one variant per input and topic of the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    /// A reading into the topic `kitchen`.
    Kitchen(Reading),
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct App {
    /// `room.value`.
    room_value: f64,
}

impl App {
    /// Hands in `Start`: nothing is sent; the room starts at `initial`.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { room_value: INITIAL }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Kitchen(r) => self.room_value = self.room_value * SMOOTHING + r.value * KEEP,
        }
        Vec::new()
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
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        assert_eq!(KEEP, 0.8);
        let mut expected = 20.0_f64;
        for r in [30.0, 30.0, 10.0, -4.5] {
            assert!(app.handle(In::Kitchen(Reading { value: r })).is_empty());
            expected = expected * 0.2 + r * 0.8;
            assert_eq!(app.room_value, expected);
        }
        // a reading that is no number makes the room none from then on, as `f64` does
        app.handle(In::Kitchen(Reading { value: f64::NAN }));
        app.handle(In::Kitchen(Reading { value: 1.0 }));
        assert!(app.room_value.is_nan());
    }
}
