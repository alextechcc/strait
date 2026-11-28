# The monitor

The [sensor case study](README.md) continued: the program on events, made of `channel`,
`Window` and the events from the pages before.

```graph
adc: [Samples; _];

means: [s.counts.sum.f64 / s.counts.len.f64 for s: { counts: [_, ..] } in adc];

Monitor: Recurrence: {
    steps: [F64; _],
    pressure: match steps {
        []         => 50f64,
        [mean, ..] => (channel: { cal: calibration[0], count: mean }).pressure.amount,
    },
    smooth: match steps {
        []      => 50f64,
        [_, ..] => history[1].smooth + (pressure - history[1].smooth) * 0.25,
    },
    rate: match steps { [] => 0f64, [_, ..] => pressure - history[1].pressure },
};
monitor: Monitor: { steps: means };

measured: EventMapping: {
    each: adc,
    send: Measured: {
        to:       display,
        pressure: monitor.pressure,
        smooth:   monitor.smooth,
        rate:     monitor.rate,
    },
};

above: EventOnChange: {
    value: monitor.smooth > limit,
    send: match new {
        true => Log: {
            to:      console,
            level:   "warn",
            message: f"pressure {monitor.smooth:.1} {kilopascal.short_name} is above {limit} {kilopascal.short_name}",
        },
        _ => None,
    },
};
below: EventOnChange: {
    value: monitor.smooth > limit,
    send: match new {
        false => Log: {
            to:      console,
            level:   "info",
            message: "pressure is below the limit",
        },
        _ => None,
    },
};
```

- **Rust hands each window into `adc`**, a topic ([Inputs and topics](../state/receivers.md)).
- **`means` is the mean count of each window**, newest first. An empty window has no mean:
  the program says what it means (it is left out, and changes nothing) rather than refusing
  it. The pattern `{ counts: [_, ..] }` keeps the windows with at least one count, and says
  so of `s.counts`, so its `sum` and `len` are those of a list that is not empty.
- **The monitor is a `Recurrence`** ([Recurrence](../state/machines.md)) over the means: a kind folds
  over whatever series it is given. Its three fields follow from what they were one window
  earlier (`history[1]`) and the newest mean. `[]` is where it starts, at 50 kPa.
- **The reading** is the mean given to channel 0. Which channel is known, so its calibration
  is known too.
- **Smoothing** moves a quarter of the way from the smoothed pressure one window earlier
  towards the new pressure; **the rate of change** is the difference from the pressure one
  window earlier.
- **It sends** what it measured after each window: `measured` is an `EventMapping` over
  `adc` ([Sending: `EventMapping`](../state/senders.md)).
- **The log lines** are a pair of `EventOnChange`s on `monitor.smooth > limit` ([Watching
  values](../state/watching.md)): one as the smoothed pressure goes above the limit, one as it
  comes back below. The first look sends too, so the console is told at the start that the
  pressure is below the limit.
