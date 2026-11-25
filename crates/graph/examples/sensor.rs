//! A sensor pipeline: raw ADC counts from Rust, a calibrated, smoothed pressure, and log
//! events when it crosses a limit. The program is `sensor/sensor.graph`, built on the units
//! library of the units case study (`units/units.graph`), which it includes.
//!
//!     cargo run -p graph --example sensor
//!
//! What it prints is in `sensor.out`; `examples/WALKTHROUGH.md` ("A sensor") explains it in
//! plain words.

use graph::graph_std::{ListStore, ListView, PoolVec};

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
    let mut g = Monitor::new(MonitorInputs {
        samples: window(readings[0]),
        avg: 50.0,
        last: 50.0,
        alarm: false,
    });
    for (i, r) in readings.iter().enumerate() {
        if i > 0 {
            // the kept fields become what `next` says of the instant before
            g.step();
        }
        g.set_samples(window(r));
        writeln!(
            out,
            "step {i:>4}: {:>3} samples  p = {:6.2} kPa  smooth = {:6.2} kPa  rate = {:+7.2} kPa",
            r.len(),
            g.p(),
            g.smooth(),
            g.rate()
        )
        .unwrap();
        for e in g.events().view().iter() {
            writeln!(out, "          event [{}] {}", e.level, e.message).unwrap();
        }
    }
    out
}

fn main() {
    print!("{}", run());
}
