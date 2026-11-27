# The monitor

The [sensor case study](README.md) continued: the program on events, made of `channel`,
`Window` and the events from the pages before.

```graph
Monitor: Machine: Sender: {
    on: [Samples],
    { pressure: Float64, smooth: Float64, rate: Float64 }: match event {
        Init => { pressure: 50.float, smooth: 50.float, rate: 0.float },
        s: Samples => match s.counts {
            // an empty window changes nothing
            [] => before,
            counts => {
                pressure: (channel: {
                    cal:   calibration[0],
                    count: counts.sum.float / counts.len.float,
                }).pressure.amount,
                smooth: before.smooth + (pressure - before.smooth) * 0.25,
                rate:   pressure - before.pressure,
            },
        },
    },
    events_out: match event {
        _: Samples => [Measured: { to: display, pressure, smooth, rate }],
        _          => [],
    },
};
monitor: Monitor: Receiver: { listens_to: ["adc"] };

HighChanged: { id, old: Bool | None, new: Bool };
alarm: Receiver: Sender: {
    id,
    watch: Watch: { value: monitor.smooth > limit, on_change: HighChanged },
    events_out: match events_in[-1] {
        c: HighChanged => match [c.old, c.new] {
            [false, true] => [Log: {
                to:      console,
                level:   "warn",
                message: f"pressure {monitor.smooth:.1} {kilopascal.short_name} is above {limit} {kilopascal.short_name}",
            }],
            [true, false] => [Log: {
                to:      console,
                level:   "info",
                message: "pressure is back below the limit",
            }],
            _ => [],
        },
        _ => [],
    },
};
```

- **The monitor is a `Machine`** ([Machines](../state/machines.md)): its three fields follow
  from what they were one window earlier (`before`) and the window (`event`). `Init`'s arm is
  where it starts, at 50 kPa. It hears the channel `"adc"`, where Rust hands the windows in.
- **The reading** is the mean of the window, given to channel 0. Which channel is known, so
  its calibration is known too. An empty window has no mean: the program says what it means
  (nothing changes), rather than refusing it.
- **Smoothing** moves a quarter of the way from the smoothed pressure before towards the new
  pressure; **the rate of change** is the difference from the pressure before.
- **It sends** what it measured after each window: `events_out` answers the newest step.
- **The log lines** are edge-triggered. The runtime watches whether the smoothed pressure is
  above the limit ([Watching values](../state/watching.md)) and tells `alarm` each time that
  changes; `alarm` logs a crossing, and nothing at the first look, which has no `old`.
