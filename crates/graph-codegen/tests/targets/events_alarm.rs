//! **Replaced** by `events/alarm.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: an alarm when the filtered room temperature gets too hot, two `When`s on one value
//! (DESIGN_EVENTS.md, case 12; `ALARM` in `crates/graph-compiler/tests/events.rs`).
//! Hand-written first; the generator is to be changed to match. (Case 12's `Watch` on any
//! value, `door_log`, is `events_door.rs`.)
//!
//! The room is the filter of `events_filter.rs` with `smoothing: 0` and `initial: 20`: one
//! `Numeric`, stepped by each `Reading` to `"sensor"`, and a `handle` that fails once it has no
//! value (a `Float32` meeting a `Float64`), as there.
//!
//! A `When` is library code over a `Watch`: its watch remembers `condition` and, when it
//! changed, sends `ConditionChanged` to the `When`, which answers with `send` when `new` is
//! `true`. Both are known when compiling, so in Rust a `When` is what the runtime and the
//! library do together, inline after the run: one remembered `bool`, compared with the
//! condition now; on a change, remember it and, when it is `true`, send. No
//! `ConditionChanged` is ever a value: nothing else hears it.
//!
//! The first look is at `Start`, when the room is `20` and every value is known: `hot_alert`
//! sees `false` and sends nothing, `cooled` sees `true` and sends `Cooled`. So `new()` sends
//! `Cooled` and starts each watch with what it saw (a plain `bool`, not an `Option`).
//! `pager` is no receiver of the program: `TooHot` and `Cooled` are `Out`s, each from one
//! `When`, so `from` is known when compiling (`Out::from`).

use graph_runtime::Refusal;
use graph_std::{BigInt, BigRational};
use num_traits::ToPrimitive;
use std::cmp::Ordering;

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
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0, initial: 20 };

TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: When: { id, condition: room.value > 30,  send: TooHot: { to: pager } };
cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };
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

    /// How `self` compares with the whole number `k` (exactly: every `i16` is a float of
    /// either kind); `None` for a NaN, which no comparison holds for.
    fn cmp_whole(&self, k: i16) -> Option<Ordering> {
        match self {
            Self::Rational(x) => Some(x.cmp(&BigRational::from_integer(BigInt::from(k)))),
            Self::Float32(x) => x.partial_cmp(&f32::from(k)),
            Self::Float64(x) => x.partial_cmp(&f64::from(k)),
        }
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
/// `smoothing` `0`. (`before.value * 0` is not `0` for every float, so it stays.)
fn room_step(before: Numeric, reading: Numeric) -> Option<Numeric> {
    before.times(&ratio(0, 1), 0.0, 0.0).plus(reading.times(&ratio(1, 1), 1.0, 1.0))
}

/// `room.value` with no value: what `handle` gives from the event that made it so on.
pub const ROOM_VALUE_NONE: Refusal = Refusal::new(
    "room",
    "events_in",
    "`value` has no value: a `Float32` reading met a `Float64` value, or the other way round",
    11,
    1,
);

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    HotAlert,
    Cooled,
    /// A channel: `room` hears `"sensor"`.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Reading { to: To, value: Numeric },
    TooHot { to: To },
    Cooled { to: To },
}

/// An event the program sends outside, to `pager`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    TooHot,
    Cooled,
}

impl Out {
    /// Who sent it.
    #[must_use]
    pub const fn from(&self) -> To {
        match self {
            Out::TooHot => To::HotAlert,
            Out::Cooled => To::Cooled,
        }
    }
}

/// The program running: the room's value (`None` once it has none), and what each `When`'s
/// watch last saw.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    room_value: Option<Numeric>,
    /// `hot_alert.watch`: `room.value > 30` when it last looked.
    hot_alert_watch: bool,
    /// `cooled.watch`: `room.value <= 30` when it last looked.
    cooled_watch: bool,
}

impl App {
    /// Hands in `Start`: the watches look for the first time, and `cooled`'s condition holds.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let app = Self { room_value: Some(Numeric::Rational(ratio(20, 1))), hot_alert_watch: false, cooled_watch: true };
        (app, vec![Out::Cooled])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Result<Vec<Out>, Refusal> {
        match event {
            In::Reading { to: To::Topic(topic), value } if topic == "sensor" => {
                self.room_value = self.room_value.take().and_then(|before| room_step(before, value));
            }
            // heard by a `When`, which answers only its watch's `ConditionChanged`; or heard by
            // nobody
            In::Reading { .. } | In::TooHot { .. } | In::Cooled { .. } => {}
        }
        let Some(value) = &self.room_value else { return Err(ROOM_VALUE_NONE) };

        // the watches, in the order they are declared
        let mut out = Vec::new();
        let order = value.cmp_whole(30);
        let hot = order == Some(Ordering::Greater);
        if hot != self.hot_alert_watch {
            self.hot_alert_watch = hot;
            if hot {
                out.push(Out::TooHot);
            }
        }
        let cool = matches!(order, Some(Ordering::Less | Ordering::Equal));
        if cool != self.cooled_watch {
            self.cooled_watch = cool;
            if cool {
                out.push(Out::Cooled);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|o| match o {
                Out::TooHot => "TooHot: { to: pager }".to_string(),
                Out::Cooled => "Cooled: { to: pager }".to_string(),
            })
            .collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    fn same_from(a: &[Out], b: &[Sent], what: &str) {
        for (o, s) in a.iter().zip(b) {
            let name = match o.from() {
                To::HotAlert => "hot_alert",
                To::Cooled => "cooled",
                To::Topic(_) => unreachable!(),
            };
            assert_eq!(s.from.as_ref().and_then(|f| f.id_name()).as_deref(), Some(name), "{what}");
        }
    }

    /// The Rust and the evaluator agree, event by event: what is sent and who sent it, and
    /// both refuse from the same event on.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        same_from(&start, &first, "Start");
        let sensor = || To::Topic("sensor".into());
        let exact = |n: i64| Numeric::Rational(ratio(n, 1));
        let script = [
            (In::Reading { to: sensor(), value: exact(25) }, "Reading: { to: \"sensor\", value: 25 }"),
            (In::Reading { to: sensor(), value: exact(35) }, "Reading: { to: \"sensor\", value: 35 }"),
            (In::Reading { to: sensor(), value: exact(36) }, "Reading: { to: \"sensor\", value: 36 }"),
            (In::TooHot { to: To::HotAlert }, "TooHot: { to: hot_alert }"),
            (In::Reading { to: sensor(), value: exact(30) }, "Reading: { to: \"sensor\", value: 30 }"),
            (In::Reading { to: To::Topic("attic".into()), value: exact(99) }, "Reading: { to: \"attic\", value: 99 }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(30.5) }, "Reading: { to: \"sensor\", value: 30.5.float }"),
            (In::Cooled { to: To::Cooled }, "Cooled: { to: cooled }"),
            (In::Reading { to: sensor(), value: Numeric::Float64(f64::NAN) }, "Reading: { to: \"sensor\", value: 0.float / 0.float }"),
            (In::Reading { to: sensor(), value: Numeric::Float32(12.0) }, "Reading: { to: \"sensor\", value: 12.float32 }"),
            (In::Reading { to: sensor(), value: exact(40) }, "Reading: { to: \"sensor\", value: 40 }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text);
            match (a, b) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(texts(&a), evaluated(&b), "{text}");
                    same_from(&a, &b, text);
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
}
