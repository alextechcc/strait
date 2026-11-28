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
//! **`Numeric` is all three kinds of number** (`Rational | Float32 | Float64`), and the step
//! says what each does: an exact number stays exact (`20 → 28 → 29.6`, a `BigRational`: the
//! denominators grow as `5ⁿ`), an exact number that meets a float becomes a float of that
//! kind first, and a `Float32` and a `Float64` do not meet. The last means a `Float32`
//! reading after a `Float64` one (or the other way round) leaves `room.value` with no value,
//! from then on: every value of the program is a fold over every event so far. So `handle`
//! can fail, with a `Refusal` naming the field, and fails for every event after it, as the
//! evaluator does. A program that wants plain `f64` arithmetic says `Float64`, and gets `f64`
//! with a `handle` that cannot fail.
//!
//! (`Numeric` here is a type of this program; once two programs use it, it belongs in
//! graph-std, with the conversions. `to_f32` of a `BigRational` goes through `f64`, which
//! can round twice where the evaluator rounds once: graph-std's is to round once.)

use graph_runtime::Refusal;
use graph_std::{BigInt, BigRational};
use num_traits::ToPrimitive;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: Numeric };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Numeric,
    initial:   Numeric,
    { value: Numeric }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20 };
"#;

/// `Numeric`: `Rational | Float32 | Float64`, each number as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Numeric {
    Rational(BigRational),
    Float32(f32),
    Float64(f64),
}

impl Numeric {
    /// `self * k`, for an exact `k` known when compiling, given also as each kind of float
    /// (rounded when compiling): the product is of `self`'s kind.
    fn times(self, k: &BigRational, k32: f32, k64: f64) -> Self {
        match self {
            Self::Rational(x) => Self::Rational(x * k),
            Self::Float32(x) => Self::Float32(x * k32),
            Self::Float64(x) => Self::Float64(x * k64),
        }
    }

    /// `self + other`: an exact number meeting a float becomes a float of that kind first;
    /// a `Float32` and a `Float64` do not meet, and the sum has no value (`None`).
    fn plus(self, other: Self) -> Option<Self> {
        use Numeric::{Float32 as F32, Float64 as F64, Rational as Q};
        Some(match (self, other) {
            (Q(a), Q(b)) => Q(a + b),
            (F64(a), F64(b)) => F64(a + b),
            (F32(a), F32(b)) => F32(a + b),
            (Q(a), F64(b)) => F64(f64_of(&a) + b),
            (F64(a), Q(b)) => F64(a + f64_of(&b)),
            (Q(a), F32(b)) => F32(f32_of(&a) + b),
            (F32(a), Q(b)) => F32(a + f32_of(&b)),
            (F32(_), F64(_)) | (F64(_), F32(_)) => return None,
        })
    }
}

/// The `Float64` nearest an exact number.
fn f64_of(x: &BigRational) -> f64 {
    x.to_f64().expect("an exact number is a number")
}

/// The `Float32` nearest an exact number.
fn f32_of(x: &BigRational) -> f32 {
    x.to_f32().expect("an exact number is a number")
}

fn ratio(n: i64, d: i64) -> BigRational {
    BigRational::new_raw(BigInt::from(n), BigInt::from(d))
}

/// `room`'s step on a reading: `before.value * smoothing + r.value * (1 - smoothing)` with
/// `smoothing` `0.2`.
fn room_step(before: Numeric, reading: Numeric) -> Option<Numeric> {
    before.times(&ratio(1, 5), 0.2, 0.2).plus(reading.times(&ratio(4, 5), 0.8, 0.8))
}

/// `room.value` with no value: what `handle` gives from the event that made it so on.
pub const ROOM_VALUE_NONE: Refusal = Refusal::new(
    "room",
    "events_in",
    "`value` has no value: a `Float32` reading met a `Float64` value, or the other way round",
    11,
    1,
);

/// The things in the program an event can be handed to, and the channels: here only
/// channels (`room` hears `"sensor"`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Reading { to: To, value: Numeric },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: the room's value (`None` once it has none).
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    room_value: Option<Numeric>,
}

impl App {
    /// Hands in `Start`: nothing is sent. The room starts at `initial`, `20`.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { room_value: Some(Numeric::Rational(ratio(20, 1))) }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Result<Vec<Out>, Refusal> {
        let In::Reading { to: To::Topic(topic), value } = event;
        if topic == "sensor" {
            self.room_value = self.room_value.take().and_then(|before| room_step(before, value));
        }
        match self.room_value {
            Some(_) => Ok(Vec::new()),
            None => Err(ROOM_VALUE_NONE),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;
    use graph_std::BigInt;

    /// A number as the language shows it.
    fn shown(n: &Numeric) -> String {
        match n {
            Numeric::Float64(f) => format!("{f}.float"),
            Numeric::Float32(f) => format!("{f}.float32"),
            Numeric::Rational(r) => {
                if r.is_integer() {
                    return r.numer().to_string();
                }
                // a denominator of only 2s and 5s is a decimal that ends
                let mut d = r.denom().clone();
                let mut digits = 0u32;
                for p in [2, 5] {
                    let mut k = 0;
                    while (&d % p) == BigInt::from(0) {
                        d /= p;
                        k += 1;
                    }
                    digits = digits.max(k);
                }
                if d != BigInt::from(1) {
                    return format!("{} / {}", r.numer(), r.denom());
                }
                let scaled = (r * BigRational::from_integer(BigInt::from(10).pow(digits))).to_integer();
                let s = format!("{:0>w$}", scaled.magnitude(), w = digits as usize + 1);
                let (int, frac) = s.split_at(s.len() - digits as usize);
                let sign = if scaled < BigInt::from(0) { "-" } else { "" };
                format!("{sign}{int}.{}", frac.trim_end_matches('0'))
            }
        }
    }

    /// The Rust and the evaluator agree, event by event: nothing is sent, the room's value is
    /// the same number of the same kind, and both refuse from the same event on.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        assert_eq!(shown(app.room_value.as_ref().unwrap()), ev.show("room.value").unwrap());
        let sensor = || To::Topic("sensor".into());
        let exact = |n: i64| Numeric::Rational(ratio(n, 1));
        let script = [
            (In::Reading { to: sensor(), value: exact(30) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: sensor(), value: exact(30) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: To::Topic("attic".into()), value: exact(5) }, "Reading: { to: \"attic\", value: 5 }"),
            (In::Reading { to: sensor(), value: Numeric::Rational(ratio(-7, 4)) }, "Reading: { to: \"sensor\", value: -1.75 }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(1.5) }, "Reading: { to: \"sensor\", value: 1.5.float }"),
            (In::Reading { to: sensor(), value: exact(30) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(0.1) }, "Reading: { to: \"sensor\", value: 0.1.float }"),
            // a Float32 meets the Float64 value: no value, from here on
            (In::Reading { to: sensor(), value: Numeric::Float32(2.5) }, "Reading: { to: \"sensor\", value: (2.5.float).float32 }"),
            (In::Reading { to: To::Topic("attic".into()), value: exact(2) }, "Reading: { to: \"attic\", value: 2 }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text);
            match (a, b) {
                (Ok(a), Ok(b)) => {
                    assert!(a.is_empty() && b.is_empty(), "{text}");
                    assert_eq!(shown(app.room_value.as_ref().unwrap()), ev.show("room.value").unwrap(), "{text}");
                }
                (Err(r), Err(e)) => {
                    assert_eq!(e.code, "E-NEVER", "{text}: {e}");
                    // (the evaluator names the empty field: `value`)
                    assert!(e.to_string().contains("`value`"), "{text}: {e}");
                    assert_eq!(r, ROOM_VALUE_NONE);
                }
                (a, b) => panic!("{text}: the app gives {a:?}, the evaluator {b:?}"),
            }
        }
    }

    /// `(ExpFilter: { smoothing: 0.2, initial: 0, events_in: [Reading: { value: 1 }, Reading:
    /// { value: 1 }] }).value` is `0.96`: the step, from `0`.
    #[test]
    fn a_step_is_the_definitions_match() {
        let one = || Numeric::Rational(ratio(1, 1));
        let v = room_step(room_step(Numeric::Rational(ratio(0, 1)), one()).unwrap(), one()).unwrap();
        assert_eq!(shown(&v), "0.96");
    }
}
