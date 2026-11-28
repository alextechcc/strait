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

measured: EventHandler: {
    received: adc,
    send: match receive {
        None => None,
        _ => Measured: {
            to:       display,
            pressure: monitor.pressure,
            smooth:   monitor.smooth,
            rate:     monitor.rate,
        },
    },
};

limit_log: EventHandler: {
    id,
    receive: None | (Changed: { of: monitor.smooth > limit }),
    send: match receive {
        Changed: { new: true } => Log: {
            to:      console,
            level:   "warn",
            message: f"pressure {monitor.smooth:.1} {kilopascal.short_name} is above {limit} {kilopascal.short_name}",
        },
        Changed: { new: false } => Log: {
            to:      console,
            level:   "info",
            message: "pressure is below the limit",
        },
        _ => None,
    },
};
```

- **Rust hands each window into `adc`**, a topic ([Handlers and topics](../state/receivers.md)).
- **`means` is the mean count of each window**, newest first. An empty window has no mean:
  the program says what it means (it is left out, and changes nothing) rather than refusing
  it. The pattern `{ counts: [_, ..] }` keeps the windows with at least one count, and says
  so of `s.counts`, so its `sum` and `len` are those of a list that is not empty.
- **The monitor is a `Recurrence`** ([Step by step](../state/machines.md)) over the means: a
  kind folds over whatever list it is given, and takes no events itself. Its three fields follow from what they were one window
  earlier (`history[1]`) and the newest mean. `[]` is where it starts, at 50 kPa.
- **The reading** is the mean given to channel 0. Which channel is known, so its calibration
  is known too.
- **Smoothing** moves a quarter of the way from the smoothed pressure one window earlier
  towards the new pressure; **the rate of change** is the difference from the pressure one
  window earlier.
- **It sends** what it measured after each window: `measured` is a handler whose `received`
  is `adc`, so it takes a step for each window and sends a `Measured`; before the first it
  sends nothing ([Sending: `send`](../state/senders.md)).
- **The log lines** come from `limit_log`, which watches `monitor.smooth > limit` with a
  `Changed` ([Watching: `Changed`](../state/watching.md)): a warning as the smoothed pressure
  goes above the limit, a line as it comes back below. The first look is a change from
  nothing to `false`, so the console is told at the start that the pressure is below the
  limit.
