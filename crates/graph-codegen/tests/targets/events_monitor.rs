//! Target: the sensor's monitor on events (book: "Case study: a sensor";
//! `crates/graph/examples/sensor/sensor.graph`, which includes the units library). Hand-written
//! first; the generator is to be changed to match.
//!
//! Rust hands in one window of raw counts at a time (`Samples` to the channel `"adc"`); the
//! monitor, a `Machine` with no id, steps on it and sends the step's pressures to `display`;
//! `alarm` watches whether the smoothed pressure is above the limit and sends a `Log` line to
//! `console` at each crossing.
//!
//! - **Everything about units is gone.** The `match`es that chose `sub` and `div`, the powers,
//!   the scales and the checks were all known: what is left of `pressure` for one window is
//!   its mean, a subtraction, a multiplication, a subtraction and a division on `f64`s. The
//!   gain of channel 0 times the volts per count is one literal (1.0021 × 3.3 / 4096, worked
//!   out exactly and made a float once).
//! - **The window is kept as the program says**: a pool of eight `u16`s
//!   (`Window.build.rust: "graph_std::PoolVec<u16, 8>"; Window.build.visible: true;`), lent to the step and summed where it is
//!   kept, in a `u32` that cannot overflow (checked when compiling).
//! - **The state** is the three fields taken apart from the step's one `match`: a `Copy`
//!   struct with a `const INIT` (`Init`'s arm) and a `step` on the one kind it steps on, given
//!   that kind's field. An empty window changes nothing (the program's `[] => before`). The
//!   pressure is worked out once in the step and read by the two fields after it.
//! - **The alarm's watch** remembers a plain `bool`: its first look is at `Start`, where the
//!   pressure is the start's 50 kPa and the answer (old `None`) sends nothing, so it is done
//!   when compiling and `new()` sends nothing. A `HighChanged` handed in by Rust is answered
//!   as the watch's own is.
//! - `Out` borrows the levels, which are known (`Cow<'static, str>`); a message with a
//!   number in it is made with `format!`.
//!
//! This is the expansion as a notebook's runner has it (`graph_codegen::interface`): the types
//! a caller writes values of derive `::graph_ui::Interface`, so the Events runner cell
//! (`runners/events.rs`) can edit an `In` and show what comes `Out`.

use std::borrow::Cow;

/// `Window`, as the program names it: up to eight raw counts.
pub type Window = graph_std::PoolVec<u16, WINDOW_LEN>;
/// The most members `Window` holds.
pub const WINDOW_LEN: usize = 8;
// the sum of a full window of `u16`s fits a `u32`
const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);

/// What the monitor keeps: the newest window's pressure, smoothed, and how fast it changes.
#[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
pub struct MonitorState {
    pub pressure: f64,
    pub smooth: f64,
    pub rate: f64,
}

impl MonitorState {
    /// The start: `Init`'s arm.
    pub const INIT: Self = Self { pressure: 50.0, smooth: 50.0, rate: 0.0 };

    /// One step, on a window of counts.
    #[must_use]
    pub fn step(self, counts: &Window) -> Self {
        if counts.is_empty() {
            return self;
        }
        let mean = f64::from(counts.as_slice().iter().copied().map(u32::from).sum::<u32>()) / counts.len() as f64;
        let pressure = ((mean - 12.0) * 0.000_807_355_957_031_25 - 0.2) / 0.03;
        Self { pressure, smooth: self.smooth + (pressure - self.smooth) * 0.25, rate: pressure - self.pressure }
    }
}

/// The things an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash, ::graph_ui::Interface)]
pub enum To {
    Alarm,
    /// A channel: the monitor hears `"adc"`.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub enum In {
    Samples { to: To, counts: Window },
    Measured { to: To, pressure: f64, smooth: f64, rate: f64 },
    Log { to: To, level: String, message: String },
    HighChanged { to: To, old: Option<bool>, new: bool },
}

/// An event the program sends outside.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub enum Out {
    /// To `display`.
    Measured { pressure: f64, smooth: f64, rate: f64 },
    /// To `console`.
    Log { level: Cow<'static, str>, message: Cow<'static, str> },
}

/// The program running: the monitor's state, and what the alarm's watch last saw.
#[derive(Clone, Debug)]
pub struct App {
    monitor: MonitorState,
    /// `alarm.watch`: whether the smoothed pressure was above the limit when it last looked.
    alarm_watch: bool,
}

impl App {
    /// The program before any event: the watch's first look sees 50 kPa, not above the
    /// limit, and sends nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self { monitor: MonitorState::INIT, alarm_watch: false }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out` (the
    /// events design of 2026-11-28: callbacks, nothing collected).
    pub fn handle(&mut self, event: In, out: &mut impl FnMut(Out)) {
        match event {
            In::Samples { to: To::Topic(topic), counts } if topic == "adc" => {
                self.monitor = self.monitor.step(&counts);
                let MonitorState { pressure, smooth, rate } = self.monitor;
                out(Out::Measured { pressure, smooth, rate });
            }
            In::HighChanged { to: To::Alarm, old, new } => self.alarm(old, new, out),
            _ => {}
        }
        // the watch, after the run
        let high = self.monitor.smooth > 80.0;
        if high != self.alarm_watch {
            let old = std::mem::replace(&mut self.alarm_watch, high);
            self.alarm(Some(old), high, out);
        }
    }

    /// What `alarm` sends for a `HighChanged`.
    fn alarm(&self, old: Option<bool>, new: bool, out: &mut impl FnMut(Out)) {
        match (old, new) {
            (Some(false), true) => out(Out::Log {
                level: Cow::Borrowed("warn"),
                message: Cow::Owned(format!("pressure {:.1} kPa is above 80 kPa", self.monitor.smooth)),
            }),
            (Some(true), false) => out(Out::Log {
                level: Cow::Borrowed("info"),
                message: Cow::Borrowed("pressure is back below the limit"),
            }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};
    use graph_std::{ListStore, PoolVec};

    fn window(xs: &[u16]) -> Window {
        PoolVec::from_members(xs.iter().copied())
    }

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|o| match o {
                Out::Measured { pressure, smooth, rate } => format!(
                    "Measured: {{ to: display, pressure: {pressure}f64, smooth: {smooth}f64, rate: {rate}f64 }}"
                ),
                Out::Log { level, message } => format!("Log: {{ to: console, level: {level:?}, message: {message:?} }}"),
            })
            .collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    /// The Rust and the evaluator agree, window by window, an empty one and a handed-in
    /// `HighChanged` included.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph/examples/sensor");
        let source = std::fs::read_to_string(dir.join("sensor.graph")).unwrap();
        let (mut ev, first) = Evaluated::with_files(&source, Some(dir), graph_compiler::book::include::Files::Read)
            .unwrap_or_else(|e| panic!("{e}"));
        let mut app = App::new();
        assert_eq!(Vec::<String>::new(), evaluated(&first));
        let handle = |app: &mut App, e: In| {
            let mut out = Vec::new();
            app.handle(e, &mut |o| out.push(o));
            out
        };
        let windows: [&[u16]; 12] = [
            &[2110, 2114, 2109],
            &[3900, 3910, 3895, 3905],
            &[],
            &[3905, 3900],
            &[3910],
            &[3902, 3899, 3904],
            &[3900],
            &[1500, 1490],
            &[4095; 8],
            &[0],
            &[1495],
            &[1500, 1505, 1498],
        ];
        for w in windows {
            let text = format!("Samples: {{ to: \"adc\", counts: {w:?} }}");
            let a = texts(&handle(&mut app, In::Samples { to: To::Topic("adc".into()), counts: window(w) }));
            let b = evaluated(&ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        let a = texts(&handle(&mut app, In::HighChanged { to: To::Alarm, old: Some(true), new: false }));
        let b = evaluated(&ev.handle("HighChanged: { to: alarm, old: true, new: false }").unwrap());
        assert_eq!(a, b);
        assert_eq!(a, vec!["Log: { to: console, level: \"info\", message: \"pressure is back below the limit\" }"]);
    }
}
