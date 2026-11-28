//! A sensor on events: Rust hands in windows of raw ADC counts, one a step; the program
//! sends back a calibrated, smoothed pressure, and a log line when it crosses a limit. The
//! program is `sensor/sensor.graph`, built on the units library of the units case study
//! (`units/units.graph`), which it includes.
//!
//!     cargo run -p graph --example sensor
//!
//! What it prints is in `sensor.out`; `examples/WALKTHROUGH.md` ("A sensor") explains it in
//! plain words.

use graph::graph_std::{ListStore, PoolVec};

graph::graph! {
    include "examples/sensor/sensor.graph";
}

/// What `main` prints (`tests/examples.rs` compares it with `sensor.out`).
pub fn run() -> String {
    use std::fmt::Write;
    let mut out = String::new();
    // the window of raw samples Rust reads from the converter at each step
    let window = |xs: &[u16]| PoolVec::<u16, 8>::from_members(xs.iter().copied());
    let readings: [&[u16]; 12] = [
        &[2110, 2114, 2109], // about 50 kPa
        &[2112, 2108],
        &[3900, 3910, 3895, 3905], // a jump: about 97 kPa
        &[3905, 3900],
        &[3910],
        &[3902, 3899, 3904],
        &[3900],
        &[1500, 1490], // falling back: about 29 kPa
        &[1495],
        &[1500, 1505, 1498],
        &[1497],
        &[1502],
    ];
    // the program, started: `limit_log` looks for the first time (a `Changed` from nothing):
    // the pressure starts below the limit, which it says once
    let (mut app, start) = App::new();
    assert_eq!(start.len(), 1);
    for (i, r) in readings.iter().enumerate() {
        // one window, into `adc`; what comes back is what the program sent: the step's
        // pressures, and a log line when one is due
        for sent in app.handle(In::Adc(Samples { counts: window(r) })) {
            match sent {
                Out::Measured { pressure, smooth, rate } => writeln!(
                    out,
                    "step {i:>4}: {:>3} samples  p = {pressure:6.2} kPa  smooth = {smooth:6.2} kPa  rate = {rate:+7.2} kPa",
                    r.len(),
                )
                .unwrap(),
                Out::Log { level, message } => writeln!(out, "          event [{level}] {message}").unwrap(),
            }
        }
    }
    out
}

fn main() {
    print!("{}", run());
}
