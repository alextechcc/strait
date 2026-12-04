# The monitor

The [sensor case study](README.md) continued: the program on events, made of `channel`,
`Window` and the events from the pages before.

```graph
adc: [Samples; _];

means: [s.counts.sum.f64 / s.counts.len.f64 for s: { counts: [_, ..] } in adc];

monitor[steps: [F64; _]]: { pressure: F64, smooth: F64, rate: F64 }: match steps {
    []             => { pressure: 50f64, smooth: 50f64, rate: 0f64 },
    [mean, ..rest] => {
        before:   monitor[rest],
        pressure: (channel: { cal: calibration[0], count: mean }).pressure.amount,
        smooth:   before.smooth + (pressure - before.smooth) * 0.25,
        rate:     pressure - before.pressure,
    },
};
now: monitor[means];

measured: EventHandler: {
    events: adc,
    send: match event {
        Init => None,
        _ => Measured: {
            to:       display,
            pressure: now.pressure,
            smooth:   now.smooth,
            rate:     now.rate,
        },
    },
};

limit_log: EventHandler: {
    id,
    send: match event {
        Changed: { watched: now.smooth > limit, new: true } => Log: {
            to:      console,
            level:   "warn",
            message: f"pressure {now.smooth:.1} {kilopascal.short_name} is above {limit} {kilopascal.short_name}",
        },
        Changed: { watched: now.smooth > limit, new: false } => Log: {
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
- **The monitor is a rule over lists of means** that reads itself at the rest of its key
  ([A recurrence in a loop](../data/members-at-a-key.md#a-recurrence-in-a-loop)): its member
  at `[]` is where it starts, at 50 kPa, and its member at `[mean, ..rest]` follows from its
  member one mean earlier (`before`, the member at `rest`) and the newest mean. It takes no
  events itself; `now` is its member at every mean so far, and `monitor` can be read at any
  list of means (a test writes one by hand).
- **The reading** is the mean given to channel 0. Which channel is known, so its calibration
  is known too.
- **Smoothing** moves a quarter of the way from the smoothed pressure one window earlier
  towards the new pressure; **the rate of change** is the difference from the pressure one
  window earlier.
- **It sends** what it measured after each window: `measured` is a handler whose `events`
  is `adc`, so it takes a step for each window and sends a `Measured`; before the first it
  sends nothing ([Sending: `send`](../state/senders.md)).
- **The log lines** come from `limit_log`, which watches `now.smooth > limit` with a
  `Changed` ([Watching: `Changed`](../state/watching.md)): a warning as the smoothed pressure
  goes above the limit, a line as it comes back below. The first look is a change from
  nothing to `false`, so the console is told at the start that the pressure is below the
  limit.
