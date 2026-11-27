# Machines

Most things need no earlier value of themselves: a count is `events_in.len`, a field of a form
is its newest event's text. A thing whose next value depends on its last one (a door that
opens on a push only when it is closed) is a `Machine`.

```graph
Init: { id };
Machine: m: {
    events_in: [Event; _],
    on:        [Event; _],
    steps:     [Init, ..[e for e: (in on) in events_in]],
    event:     steps[-1],
    states:    [{ ..m, steps: ^steps[0..n] } for n in 1..steps.len + 1],
    before:    states[-2],
};
```

It is a fold written as a list's `len` is:

| list | `Machine` |
| --- | --- |
| `first` | `event`: the event a step handles |
| `rest` | `before`: this same value before that event (`states[-3]` two back) |
| `Empty: { len: 0 }` | `Init`: the first step, whose arm gives the start and reads no `before` |
| `len: rest.len + 1` | `{ total: Int }: match event { Init => { total: 0 }, p: Paid => { ..before, total: before.total + p.amount } }` |

- `on` lists the kinds of event it steps on. A field written with a set holds one member of
  it, not the set (open question 95, [Waiting on an open question](../limits/waiting-on-an-open-question.md)), so the kinds are a list:
  `on: [Push, Lock, Unlock]`.
- `steps` is `Init`, then each event of `events_in` of a kind in `on`.
- `states[n]` is this value worked out again over its first n + 1 steps: `{ ..m, … }` copies
  the value being defined (`m`) with a shorter `steps`, and everything follows the shorter
  history. `^steps` is the machine's own `steps`, which the copy's braces hide.
- `states[-1]` is the value itself, `states[0]` the value after `Init`, and `before` is
  `states[-2]`: `None` at `Init`, since a position past either end of a list is `None`. A copy
  keeps its ids, so `before` is the same thing as the value, one event ago.

## Writing a step

The fields a `Machine` keeps are taken apart from one `match` on `event`, and each says its
set ([Taking apart](../data/taking-apart.md)). `Init`'s arm gives every one of them; every
other arm is the value the event leads to, usually `{ ..before, x: … }`, "as before, with `x`
changed"; an event that changes nothing gives `before`.

```graph
Push:   { id };
Lock:   { id };
Unlock: { id };
Closed: id;
Open:   id;
Locked: id;

Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open, Push]     => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};
front_door: Door: Receiver: { id };
back_door:  Door: Receiver: { id };
```

The kind holds the logic, and each instance opts into receiving, so a test gives a kind a
history by hand (`(Door: { events_in: [Push, Push, Lock] }).state` is `Locked`). `_ => before`
is real logic: a `Push` while locked changes nothing.

```text
front_door              the door now (front_door.states[-1])
front_door.before       one event ago
front_door.states[-3]   two events ago
front_door.states[0]    after Init: Closed
```

## A filter

```graph
Reading: { id, value: Numeric };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Numeric,
    initial:   Numeric,
    { value: Numeric }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20 };

check: (ExpFilter: {
    smoothing: 0.2,
    initial:   0,
    events_in: [Reading: { value: 1 }, Reading: { value: 1 }],
}).value;
check: 0.96;
```

`room` hears every `Reading` sent to the channel `"sensor"`; a reading of 30 takes it from 20
to 28, and another to 29.6.

## A machine that sends

A machine that is also a sender sends on every event it hears, not only those it steps on.
A garage door asks the clock for a tick each second while it is open: the change of state is
the request, so nothing has to be cancelled by hand.

```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };
StopTimer:  { id };

TimedDoor: Door: Receiver: Sender: {
    events_out: match [events_in[-1] is (in on), before.state, state] {
        [true, Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
        [true, Open, Closed] => [StopTimer: { to: clock }],
        _                    => [],
    },
};
garage: TimedDoor: { id };
```

`events_out` is written for the newest event, so the state before it (`before.state`) and
after it (`state`) sit side by side. The `Tick`s the clock sends back are heard but are not
steps: `events_in[-1] is (in on)` is `false` for them, so a tick sends nothing.

## What a step sees

Every event has one place in the log: handed-in events in the order they come, and what each
causes after it. A step sees the program as it was just after the event before its own: its
own `before`, and every other thing with everything earlier in the log already done.

```text
panel sends [Increment → counter, Clicked → stats]
  counter steps on Increment: count 0 → 1
  stats steps on Clicked, reads counter.count → 1   (Increment came earlier in the log)
```

So a step may read anything, with no rule to check. The order of a sender's `events_out`
means something (`[Clicked, Increment]` would show `stats` 0); that is why it is a list.
