# What it compiles to

The [sensor case study](README.md) continued: the Rust the program becomes, an `App` that Rust
hands one event at a time ([State: In Rust](../state/in-rust.md)).

Everything about units is gone when the program runs: the `match`es that chose `sub` and
`div`, the powers, the scales and the checks were all known. The calibration of channel 0,
the volts per count and the gain are multiplied together when compiling. What is left of
`pressure` for one window is its mean, a subtraction, a multiplication, a subtraction and a
division on `f64`s, in the monitor's step:

```rust
/// What a `Monitor` keeps.
pub struct MonitorState { pub pressure: f64, pub smooth: f64, pub rate: f64 }

impl MonitorState {
    pub fn step(self, event: MonitorEvent) -> Self {
        match event {
            MonitorEvent::Samples { counts } => {
                if counts.is_empty() {
                    self
                } else {
                    // the mean of the window, summed where it is kept, in a `u32`
                    let pressure = ((f64::from(counts.as_slice().iter().copied().map(u32::from).sum::<u32>())
                        / counts.len() as f64 - 12.0) * 0.00080735595703125 - 0.2) / 0.03;
                    MonitorState {
                        pressure,
                        smooth: self.smooth + (pressure - self.smooth) * 0.25,
                        rate: pressure - self.pressure,
                    }
                }
            }
        }
    }
}
```

(`0.00080735595703125` is 1.0021 × 3.3 / 4096, worked out exactly and then made a float
once.) The `App` keeps the monitor's state and what the alarm's watch last saw; an event in
is an `In`, and what the program sends outside an `Out`:

```rust
pub enum In {
    Samples { to: To, counts: Window },   // `Window` is `graph_std::PoolVec<u16, 8>`
    …
}
pub enum Out {
    Measured { pressure: f64, smooth: f64, rate: f64 },
    Log { level: String, message: String },
}
```

Rust makes the app once and hands it each window. The example gives it twelve windows of
readings, rising past the limit and falling back, and prints what comes out:

```rust
let (mut app, _) = App::new();
for r in readings {
    for sent in app.handle(In::Samples { to: To::Topic("adc".into()), counts: window(r) }) {
        // … print each `Out::Measured`, and each `Out::Log`
    }
}
```

```text
step    0:   3 samples  p =  49.82 kPa  smooth =  49.96 kPa  rate =   -0.18 kPa
step    1:   2 samples  p =  49.79 kPa  smooth =  49.92 kPa  rate =   -0.03 kPa
step    2:   4 samples  p =  98.03 kPa  smooth =  61.94 kPa  rate =  +48.24 kPa
step    3:   2 samples  p =  98.03 kPa  smooth =  70.97 kPa  rate =   +0.00 kPa
step    4:   1 samples  p =  98.24 kPa  smooth =  77.78 kPa  rate =   +0.20 kPa
step    5:   3 samples  p =  98.01 kPa  smooth =  82.84 kPa  rate =   -0.22 kPa
          event [warn] pressure 82.8 kPa is above 80 kPa
step    6:   1 samples  p =  97.97 kPa  smooth =  86.62 kPa  rate =   -0.04 kPa
step    7:   2 samples  p =  33.24 kPa  smooth =  73.28 kPa  rate =  -64.72 kPa
          event [info] pressure is back below the limit
step    8:   1 samples  p =  33.24 kPa  smooth =  63.27 kPa  rate =   +0.00 kPa
step    9:   3 samples  p =  33.41 kPa  smooth =  55.80 kPa  rate =   +0.16 kPa
step   10:   1 samples  p =  33.30 kPa  smooth =  50.18 kPa  rate =   -0.11 kPa
step   11:   1 samples  p =  33.43 kPa  smooth =  45.99 kPa  rate =   +0.13 kPa
```

The pressure jumps at step 2, but the smoothed pressure crosses the limit only at step
5, and the log line is sent once; it stays above at step 6 with no second line. When the
smoothed pressure falls below the limit again, at step 7, the other line is sent.

Two things are not yet as small as the machine would like: a log line's message is made
with `format`, so it is a text the program builds as it runs, and what one event sends is a
`Vec`; both take memory from the heap.
