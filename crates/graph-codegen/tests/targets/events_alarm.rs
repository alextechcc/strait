//! **Replaced** by `events/alarm.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: an alarm when the filtered room temperature gets too hot, two `When`s on one value
//! (DESIGN_EVENTS.md, case 12; `ALARM` in `crates/graph-compiler/tests/events.rs`).
//! Hand-written first; the generator is to be changed to match. (Case 12's `Watch` on any
//! value, `door_log`, is `events_door.rs`.)
//!
//! The room is the filter of `events_filter.rs` with `smoothing: 0` and `initial: 20f64`: one
//! `f64`, stepped by each `Reading` to `"sensor"`. The conditions compare it with the exact
//! `30`, exactly: `value > 30.0` (30 is an `f64`), false for NaN as the prelude's `F64.cmp`
//! says (`Unordered`).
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
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0, initial: 20f64 };

TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: When: { id, condition: room.value > 30,  send: TooHot: { to: pager } };
cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };
"#;

/// `room`'s step on a reading: `before.value * smoothing + r.value * (1 - smoothing)` with
/// `smoothing` `0`. (`before.value * 0` is not `0` for every float, so it stays; `* 1.0`
/// changes nothing, so it goes.)
fn room_step(before: f64, reading: f64) -> f64 {
    before * 0.0 + reading
}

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
    Reading { to: To, value: f64 },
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

/// The program running: the room's value, and what each `When`'s watch last saw.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    room_value: f64,
    /// `hot_alert.watch`: `room.value > 30` when it last looked.
    hot_alert_watch: bool,
    /// `cooled.watch`: `room.value <= 30` when it last looked.
    cooled_watch: bool,
}

impl App {
    /// Hands in `Start`: the watches look for the first time, and `cooled`'s condition holds.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let app = Self { room_value: 20.0, hot_alert_watch: false, cooled_watch: true };
        (app, vec![Out::Cooled])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Reading { to: To::Topic(topic), value } if topic == "sensor" => {
                self.room_value = room_step(self.room_value, value);
            }
            // heard by a `When`, which answers only its watch's `ConditionChanged`; or heard by
            // nobody
            In::Reading { .. } | In::TooHot { .. } | In::Cooled { .. } => {}
        }
        // the watches, in the order they are declared
        let mut out = Vec::new();
        let hot = self.room_value > 30.0;
        if hot != self.hot_alert_watch {
            self.hot_alert_watch = hot;
            if hot {
                out.push(Out::TooHot);
            }
        }
        let cool = self.room_value <= 30.0;
        if cool != self.cooled_watch {
            self.cooled_watch = cool;
            if cool {
                out.push(Out::Cooled);
            }
        }
        out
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

    /// The Rust and the evaluator agree, event by event: what is sent and who sent it.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        same_from(&start, &first, "Start");
        let sensor = || To::Topic("sensor".into());
        let script = [
            (In::Reading { to: sensor(), value: 25.0 }, "Reading: { to: \"sensor\", value: 25f64 }"),
            (In::Reading { to: sensor(), value: 35.0 }, "Reading: { to: \"sensor\", value: 35f64 }"),
            (In::Reading { to: sensor(), value: 36.0 }, "Reading: { to: \"sensor\", value: 36f64 }"),
            (In::TooHot { to: To::HotAlert }, "TooHot: { to: hot_alert }"),
            (In::Reading { to: sensor(), value: 30.0 }, "Reading: { to: \"sensor\", value: 30f64 }"),
            (In::Reading { to: To::Topic("attic".into()), value: 99.0 }, "Reading: { to: \"attic\", value: 99f64 }"),
            (In::Reading { to: sensor(), value: 30.5 }, "Reading: { to: \"sensor\", value: 30.5f64 }"),
            (In::Cooled { to: To::Cooled }, "Cooled: { to: cooled }"),
            // NaN is neither above 30 nor at most 30: both watches see `false`
            (In::Reading { to: sensor(), value: f64::NAN }, "Reading: { to: \"sensor\", value: 0f64 / 0f64 }"),
            (In::Reading { to: sensor(), value: 12.0 }, "Reading: { to: \"sensor\", value: 12f64 }"),
            (In::Reading { to: sensor(), value: f64::INFINITY }, "Reading: { to: \"sensor\", value: 1f64 / 0f64 }"),
            (In::Reading { to: sensor(), value: 40.0 }, "Reading: { to: \"sensor\", value: 40f64 }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(texts(&a), evaluated(&b), "{text}");
            same_from(&a, &b, text);
        }
    }
}
