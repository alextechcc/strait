//! Target: the sensor's monitor on events (book: "Case study: a sensor";
//! `crates/graph/examples/sensor/sensor.graph`, which includes the units library), on the
//! events design of 2026-11-28 (`EventHandler`, `Changed`, `In` by path, `Outputs`).
//! Hand-written first; the generator is to be changed to match (it does not write this program
//! yet: `targets_compare::events_monitor_against_its_target` says what it waits for).
//!
//! Rust hands in one window of raw counts at a time (`Samples` into the topic `adc`); `now`,
//! the rule `monitor` at the means of the windows that have counts (`monitor[means]`, a rule
//! over lists that reads itself at the rest of its key, OPEN_QUESTIONS 144), steps on each such
//! window's mean, and `measured`, which steps over `adc`, sends the step's pressures to
//! `display`; `limit_log` watches whether the smoothed pressure is above the limit and sends a
//! `Log` line to `console` at each change, its first look included.
//!
//! - **Everything about units is gone.** The `match`es that chose `sub` and `div`, the powers,
//!   the scales and the checks were all known: what is left of `pressure` for one window is
//!   its mean, a subtraction, a multiplication, a subtraction and a division on `f64`s. The
//!   gain of channel 0 times the volts per count is one literal (1.0021 × 3.3 / 4096, worked
//!   out exactly and made a float once).
//! - **The window is kept as the program says**: a pool of eight `u16`s
//!   (`Window.build.rust: "graph_std::PoolVec<u16, 8>"; Window.build.visible: true;`), lent to
//!   the step and summed where it is kept, in a `u32` that cannot overflow (checked when
//!   compiling).
//! - **The state** is the rule's member at the means so far, its three fields: a `Copy` struct
//!   named for the rule (`Monitor`), with a `const INIT` (the member at `[]`) and a `step` (the
//!   member at `[mean, ..rest]`, from the member at `rest`, `self`). Its `before` is no field:
//!   the step reads it as `self`. A window with no counts has no mean (`means` leaves it out),
//!   so `now` does not step; `measured` still sends what it is (it steps over every window).
//! - **The watch** remembers nothing: after every event it has seen the smoothed pressure as it
//!   is, so whether it was above the limit at the start of `handle` is what it compares with.
//!   Its first look (`old` `None`, 50 kPa, not above 80) is `start`'s `Log`.
//! - `Log`'s texts: the level always one of two known texts, the message known or made with
//!   `format!` (`Cow<'static, str>`).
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

/// `limit`.
const LIMIT: f64 = 80.0;

/// `Samples`.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub struct Samples {
    pub counts: Window,
}

/// `Measured`.
#[derive(Clone, Copy, Debug, PartialEq, ::graph_ui::Interface)]
pub struct Measured {
    pub pressure: f64,
    pub smooth: f64,
    pub rate: f64,
}

/// `Log`.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub struct Log {
    pub level: Cow<'static, str>,
    pub message: Cow<'static, str>,
}

/// `monitor`'s member at a list, as it is kept: what it is at the list's tail one member
/// shorter is all its step reads.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Monitor {
    pressure: f64,
    smooth: f64,
    rate: f64,
}

impl Monitor {
    /// `monitor` at `[]`.
    const INIT: Self = Self { pressure: 50.0, smooth: 50.0, rate: 0.0 };

    /// `monitor` at one more member, `mean`, from its member at the rest (`self`).
    #[must_use]
    fn step(self, mean: f64) -> Self {
        let pressure = ((mean - 12.0) * 0.000_807_355_957_031_25 - 0.2) / 0.03;
        Monitor { pressure, smooth: self.smooth + (pressure - self.smooth) * 0.25, rate: pressure - self.pressure }
    }
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub enum In {
    /// A window into the topic `adc`.
    Adc(Samples),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Measured: { to: display, … }`, from `measured`.
    fn measured(&mut self, e: Measured);
    /// `Log: { to: console, … }`, from `limit_log`.
    fn log(&mut self, e: Log);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, ::graph_ui::Interface)]
pub enum Out {
    Measured(Measured),
    Log(Log),
}

impl<F: FnMut(Out)> Outputs for F {
    fn measured(&mut self, e: Measured) {
        self(Out::Measured(e));
    }
    fn log(&mut self, e: Log) {
        self(Out::Log(e));
    }
}

/// The program running: `now`, the monitor at the means so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct App {
    now: Monitor,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { now: Monitor::INIT }
    }

    /// Sends what the program sends before any event: `limit_log`'s first look, 50 kPa, not
    /// above the limit.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.log(BELOW);
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        let In::Adc(s) = e;
        let high = self.now.smooth > LIMIT;
        // `means` keeps a window that has counts: its mean steps `now`
        if !s.counts.is_empty() {
            let mean = f64::from(s.counts.as_slice().iter().copied().map(u32::from).sum::<u32>()) / s.counts.len() as f64;
            self.now = self.now.step(mean);
        }
        let Monitor { pressure, smooth, rate } = self.now;
        out.measured(Measured { pressure, smooth, rate });
        // `limit_log` sees `now.smooth > limit` change
        if (smooth > LIMIT) != high {
            out.log(if smooth > LIMIT {
                Log { level: Cow::Borrowed("warn"), message: Cow::Owned(format!("pressure {smooth:.1} kPa is above 80 kPa")) }
            } else {
                BELOW
            });
        }
    }
}

/// What `limit_log` sends as the smoothed pressure is not above the limit.
const BELOW: Log = Log { level: Cow::Borrowed("info"), message: Cow::Borrowed("pressure is below the limit") };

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
                Out::Measured(Measured { pressure, smooth, rate }) => format!(
                    "Measured: {{ to: display, pressure: {pressure}f64, smooth: {smooth}f64, rate: {rate}f64 }}"
                ),
                Out::Log(Log { level, message }) => format!("Log: {{ to: console, level: {level:?}, message: {message:?} }}"),
            })
            .collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    /// The Rust and the evaluator agree, window by window, an empty one included, across the
    /// limit both ways.
    #[test]
    fn the_app_and_the_evaluator_agree() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../graph/examples/sensor");
        let source = std::fs::read_to_string(dir.join("sensor.graph")).unwrap();
        let (mut ev, first) = Evaluated::with_files(&source, Some(dir), graph_compiler::book::include::Files::Read)
            .unwrap_or_else(|e| panic!("{e}"));
        let mut app = App::new();
        let mut start = Vec::new();
        app.start(&mut |o| start.push(o));
        assert_eq!(texts(&start), evaluated(&first));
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
        let mut logs = 0;
        for w in windows {
            let text = format!("Samples: {{ counts: {w:?} }}");
            let mut out = Vec::new();
            app.handle(In::Adc(Samples { counts: window(w) }), &mut |o| out.push(o));
            logs += out.iter().filter(|o| matches!(o, Out::Log(_))).count();
            let b = evaluated(&ev.handle_into("adc", &text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(texts(&out), b, "{text}");
        }
        assert!(logs >= 2, "the windows cross the limit both ways");
    }
}
