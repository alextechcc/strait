# The monitor

The [sensor case study](README.md) continued: the struct Rust runs, made of `channel`, `Window` and `Events` from the pages before.

```graph
limit: 80.float;

monitor: {
    samples: Window,
    sensor:  channel: {
        cal:   calibration[0],
        count: samples.sum.float / samples.len.float,
    },

    avg:     Float64,                     // kept: the smoothed pressure, kPa
    last:    Float64,                     // kept: the pressure at the step before
    alarm:   Bool,                        // kept: whether the pressure is above the limit

    p:       sensor.pressure.amount,
    smooth:  avg + (p - avg) * 0.25,
    rate:    p - last,
    high:    smooth > limit,

    events:  Events: match [high, alarm] {
        [true, false] => [Event: {
            level:   "warn",
            message: f"pressure {smooth:.1} {kilopascal.short_name} is above {limit} {kilopascal.short_name}",
        }],
        [false, true] => [Event: {
            level:   "info",
            message: "pressure is back below the limit",
        }],
        _ => [],
    },

    next:    { avg: smooth, last: p, alarm: high },
};
export monitor;
```

- **The reading** is the mean of the window, given to channel 0. Which channel is known, so
  its calibration is known too.
- **Smoothing** moves a quarter of the way from what was kept towards the new pressure.
  `avg` is a kept field ([Rust](../rust/README.md)): Rust gives its first value, and after each `step()` it
  is what `next.avg` was.
- **The rate of change** is the difference from the pressure kept from the step before.
- **Events** are edge-triggered. `alarm` keeps whether the pressure was above the limit at
  the step before; an event is written only when `high` differs from it. Both arms that
  write an event give a list of one, the other a list of none, so `events` is always a list
  of at most two, and is kept in its pool.
