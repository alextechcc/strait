# Watching values

Events are tied to the runtime: an `onclick` says "browser, when the user clicks this, send me
`OnClick`", never *when*. Three rules:

1. **Only the runtime decides when.** It delivers events: those handed in, and those things
   send each other.
2. **A thing may answer the newest event it received** (`events_out`), once per event.
3. **Anything that should hold for a while is declared as a value, and the runtime watches
   it.**

```graph
Watch: { value: _, on_change: Event };
```

A `Watch` asks the runtime: remember `value`, and after each handed-in event, if it changed,
send `on_change: { old, new }` to the thing that declared this watch (the nearest value with
an id of its own around it). The first time, `old` is `None`. A watch with no thing around it
is refused, with a hint to give the thing `{ id }`.

```graph
DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log: Receiver: Sender: {
    id,
    watch:      Watch: { value: front_door.state, on_change: DoorMoved },
    events_out: match events_in[-1] { m: DoorMoved => [{ ..m, to: "doors" }], _ => [] },
};
moves: Receiver: {
    listens_to: ["doors"],
    seen:       [[m.old, m.new] for m: DoorMoved in events_in],
};
```

After launch `moves.seen` is `[[None, Closed]]`; after a push on the front door it gains
`[Closed, Open]`. A push on the back door, or a lock while the front door is open, moves
nothing the watch sees.

## When a condition becomes true

```graph
ConditionChanged: { id, old: Bool | None, new: Bool };
When: Receiver: Sender: {
    condition: Bool,
    send:      Event,
    watch:     Watch: { value: condition, on_change: ConditionChanged },
    events_out: match events_in[-1] {
        c: ConditionChanged => match c.new { true => [send], false => [] },
        _                   => [],
    },
};
```

`When` is library code over a `Watch`: it sends `send` each time `condition` becomes true.
An alarm when the filtered room temperature of [Machines](machines.md) passes 30:

```graph
TooHot: { id };
Cooled: { id };
pager:  Entity: { id };  // outside: someone's phone

hot_alert: When: { id, condition: room.value > 30, send: TooHot: { to: pager } };
cooled:    When: { id, condition: room.value <= 30, send: Cooled: { to: pager } };
```

`room.value > 30` is a plain value, always valid, and knows nothing about sending. `TooHot`
is sent once when the reading crosses 30 and `Cooled` once when it drops back, whichever
event moved it. Nothing here hears the sensor or redoes the filter's arithmetic.

When the watches look, and in what order, is [A run](a-run.md).
