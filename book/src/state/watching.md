# Watching values

What should hold for a while is declared as a value and looked at after each run. The
library writes two pieces for it, on `On` over the topic `runs`, to which the runtime adds a
`RunDone` at the end of each run:

```graph
runs:    [RunDone; _];
RunDone: { id };

When: Series: {
    steps:     runs,
    condition: Bool,
    send:      Event,
    seen:      match steps { [] => None, _ => condition },
    fire: On: {
        steps,
        send: match [history[1].seen ?? false, condition] {
            [false, true] => ^send,
            _             => None,
        },
    },
};

Watch: Series: {
    steps:     runs,
    value:     _,
    on_change: Event,
    seen:      match steps { [] => None, _ => value },
    fire: On: {
        steps,
        send: (match history[1].seen {
            None => { ..on_change, old: None, new: value },
            was => match (same: { a: was, b: ^value }).value {
                true  => None,
                false => { ..on_change, old: was, new: value },
            },
        }): Event | None,
    },
};
```

`When` sends `send` each time `condition` becomes true: at the end of a run where it holds and
did not at the end of the run before (before any run, it did not, so a condition true at the
start sends at the end of the start's run). `Watch` sends `on_change: { old, new }` each time
`value` differs from what it was at the end of the run before; the first time, `old` is
`None`.

```graph
TooHot: { id };
Cooled: { id };
pager:  Entity: { id };

hot_alert: When: { condition: room.value > 30, send: TooHot: { to: pager } };
cooled:    When: { condition: room.value <= 30, send: Cooled: { to: pager } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log:  Watch: { value: front_door.state, on_change: DoorMoved: { to: notices } };
```

`room.value > 30` is a plain value and knows nothing about sending; `When` watches it. When
the watches look, and in what order, is [A run](a-run.md).
