//! **Replaced** by `events/filter.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: an exponential filter, a `Machine` over readings that arrive on a channel
//! (DESIGN_EVENTS.md, case 5; `FILTER` in `crates/graph-compiler/tests/events.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! The `Machine` keeps its one field, `value`: nothing reads `before` but the step, so it is
//! never stored. `room`'s `smoothing` and `initial` are known when compiling: they are folded
//! into its step (`room_step`), and `Init`'s arm, `initial`, is where the state starts. The
//! room has no id: it hears the channel `"sensor"`, so a `Reading` to `"sensor"` is a direct
//! call of its step.
//!
//! **Floats in, floats kept** (NUMBERS_PROPOSAL, "A filter's smoothing factor"): a reading is
//! an `F64`, Rust's `f64`, and the state is one. The smoothing factor is exact (`0.2`), and so
//! is `1 - smoothing` (`4/5`); each meets an `F64` as its nearest `F64` (`0.2_f64`, `0.8_f64`,
//! rounded when compiling), then IEEE's `*` and `+`: what Rust's `x * 0.2` does. Every pair of
//! values has a sum, so `handle` cannot fail.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: F64 };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Rational: >= 0: <= 1,
    initial:   F64,
    { value: F64 }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20f64 };
"#;

/// `room`'s step on a reading: `before.value * smoothing + r.value * (1 - smoothing)` with
/// `smoothing` `0.2`.
fn room_step(before: f64, reading: f64) -> f64 {
    before * 0.2 + reading * 0.8
}

/// The things in the program an event can be handed to, and the channels: here only
/// channels (`room` hears `"sensor"`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Reading { to: To, value: f64 },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: the room's value.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    room_value: f64,
}

impl App {
    /// Hands in `Start`: nothing is sent. The room starts at `initial`, `20f64`.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { room_value: 20.0 }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let In::Reading { to: To::Topic(topic), value } = event;
        if topic == "sensor" {
            self.room_value = room_step(self.room_value, value);
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    /// A float as the language writes it (`F64`'s `repr`).
    fn shown(f: f64) -> String {
        if f.is_nan() {
            "(F64: { holds: NotANumber })".into()
        } else if f.is_infinite() {
            format!("(F64: {{ holds: {} }})", if f > 0.0 { "Infinity" } else { "MinusInfinity" })
        } else {
            format!("{f}f64")
        }
    }

    /// The Rust and the evaluator agree, event by event: nothing is sent, and the room's
    /// value is the same `f64`, bit for bit (the evaluator works `F64`'s operators out as the
    /// prelude writes them; Rust uses its own).
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        assert_eq!(shown(app.room_value), ev.show("room.value").unwrap());
        let sensor = || To::Topic("sensor".into());
        let script = [
            (In::Reading { to: sensor(), value: 30.0 }, "Reading: { to: \"sensor\", value: 30f64 }"),
            (In::Reading { to: sensor(), value: 30.0 }, "Reading: { to: \"sensor\", value: 30f64 }"),
            (In::Reading { to: To::Topic("attic".into()), value: 5.0 }, "Reading: { to: \"attic\", value: 5f64 }"),
            (In::Reading { to: sensor(), value: -1.75 }, "Reading: { to: \"sensor\", value: -1.75f64 }"),
            (In::Reading { to: sensor(), value: 0.1 }, "Reading: { to: \"sensor\", value: 0.1f64 }"),
            // a subnormal reading
            (In::Reading { to: sensor(), value: 2f64.powi(-1030) }, "Reading: { to: \"sensor\", value: (power: { of: 2, n: -1030 }).value.f64 }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(a.is_empty() && b.is_empty(), "{text}");
            assert_eq!(shown(app.room_value), ev.show("room.value").unwrap(), "{text}");
        }
    }

    /// Two readings of `1f64` from `0f64`: `0.96` exactly would be the exact step's, and
    /// the `F64` steps round twice each, so it is the `f64` nearest neither, but within an
    /// ulp or two.
    #[test]
    fn a_step_is_the_definitions_match() {
        let v = room_step(room_step(0.0, 1.0), 1.0);
        assert!((v - 0.96).abs() <= 2.0 * f64::EPSILON, "{v}");
    }
}
