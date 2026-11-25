# What it compiles to

The [sensor case study](README.md) continued: the Rust that `monitor` becomes.

Everything about units is gone when the program runs: the `match` that chose `div`, the
powers, the scales and the checks were all known. The calibration of channel 0, the volts
per count and the gain are multiplied together when compiling. What is left of `pressure`
for one reading is a subtraction, a multiplication, a subtraction and a division on
`f64`s:

```rust
// the mean of the window, walked where it is kept: nothing is copied out of the pool
fn sensor_count(samples: &Window) -> f64 {
    f64::from(samples.as_slice().iter().copied().map(u32::from).sum::<u32>()) / samples.len() as f64
}
// volts
const fn sensor_volts_amount(sensor_count: f64) -> f64 {
    (sensor_count - 12.0) * 0.000_807_355_957_031_25
}
// kilopascals
const fn last(sensor_volts_amount: f64) -> f64 {
    (sensor_volts_amount - 0.2) / 0.03
}
// smoothing, and the rate of change
const fn avg(kept_avg: f64, last: f64) -> f64 {
    kept_avg + (last - kept_avg) * 0.25
}
let rate = last - self.kept_last;
```

(The excerpt is shortened: each step is worked out when it is first read and kept in a cell
of its own, so a new window forgets, and works out again when read, only what it reaches. `0.000_807_355_957_031_25` is
1.0021 × 3.3 / 4096, worked out exactly and then made a float once.)

The inputs Rust gives are the window and the first values of the kept fields:

```rust
pub struct MonitorInputs {
    pub alarm: bool,
    pub avg: f64,
    pub last: f64,
    pub samples: graph_std::PoolVec<u16, 8>,
}
```

and the events come back in their pool, `graph_std::PoolVec<Event, 2>`, each `Event` a Rust
struct of two texts:

```rust
pub struct Event { pub level: Cow<'static, str>, pub message: Cow<'static, str> }
```

Rust drives it like any struct the compiler makes. The example gives it twelve windows of
readings, rising past the limit and falling back:

```rust
let mut g = Monitor::new(MonitorInputs { samples: window(&[2110, 2114, 2109]),
                                         avg: 50.0, last: 50.0, alarm: false });
for r in readings {
    g.step();                       // the kept fields become what `next` says
    g.set_samples(window(r));
    // … print g.p(), g.smooth(), g.rate(), and each event of g.events()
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
5, and the event is written once; it stays above at step 6 with no second event. When the
smoothed pressure falls below the limit again, at step 7, the other event is written.

One thing is not yet as small as the machine would like: an event's message is made with
`format`, so it is a text the program builds as it runs, and it takes memory from the heap.
