# Watching values

What should hold for a while is declared as a value and looked at after each run. The
library writes one piece for it, `EventOnChange`, on `EventMapping` over the topic `runs`, to
which the runtime adds a `RunDone` at the end of each run, and a `Recurrence` that keeps what
the value was:

```graph
runs:    [RunDone; _];
RunDone: { id };

EventOnChange: {
    value: _,
    send:  Event | None,
    seen: Recurrence: {
        id:    id[0],
        steps: runs,
        now:   match steps { [] => None, _ => value },
    },
    old: seen.history[1].now,
    new: value,
    fire: EventMapping: {
        each: runs,
        send: match (same: { a: old, b: new }).value { true => None, false => ^send },
    },
};
```

`EventOnChange` sends `send` each time `value` changes: at the end of a run where it differs
from what it was at the end of the run before. `send` is worked out with `old`, what the value
was, and `new`, what it is; before any run there was nothing, so the first look has `old:
None` and sends. Which changes matter is said in `send` itself, by matching on `new` or on
both:

```graph
TooHot: { id };
Cooled: { id };
pager:  Entity: { id };

too_hot: EventOnChange: {
    value: room.value > 30,
    send:  match new { true => TooHot: { to: pager }, _ => None },
};
cooled: EventOnChange: {
    value: room.value > 30,
    send:  match new { false => Cooled: { to: pager }, _ => None },
};
heat: EventOnChange: {
    value: room.value > 30,
    send: match [old, new] {
        [false, true] => TooHot: { to: pager },
        [true, false] => Cooled: { to: pager },
        _             => None,
    },
};

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log: EventOnChange: {
    value: front_door.state,
    send:  DoorMoved: { to: notices, old, new },
};
```

`room.value > 30` is a plain value and knows nothing about sending; `EventOnChange` watches
it. `cooled` sends at the start, where the room is not hot: the first look is a change from
nothing. `heat` says the same as the two before it in one piece, and sends nothing at the
start (`old` is `None` there). `{ old, new }` in `DoorMoved` is `{ old: old, new: new }`, the
change being sent.

`seen` is a thing of its own (`id[0]`: one for each `EventOnChange`), so two looks at values
that happen to be equal keep their own histories. The comparison is the library's `same`, not
`==`, so a value of any kind can be watched, a struct with no `eq` too. When the looks look,
and in what order, is [A run](a-run.md).
