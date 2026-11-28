# Machines

Most things need no earlier value of themselves: a count is `events_in.len`, a field of a form
is its newest event's text. A thing whose next value depends on its last one (a door that
opens on a push only when it is closed) is a `Machine`.

```graph
Init: { id };
Machine: m: {
    events_in: [Event; _],
    on: [Event; _],
    steps: [Init, ..[e for e: (in on) in events_in]],
    event: steps[-1],
    before: match steps { [_] => None, _ => { ..m, steps: ^steps[0..^steps.len - 1] } },
    states: [..(before.states ?? []), m],
};
```

It is a fold written as a list's `len` is:

| list | `Machine` |
| --- | --- |
| `first` | `event`: the event a step handles |
| `rest` | `before`: this same value before that event |
| `Empty: { len: 0 }` | `Init`: the first step, whose arm gives the start and reads no `before` |
| `len: rest.len + 1` | `{ total: Int }: match event { Init => { total: 0 }, p: Paid => { total: before.total + p.amount } }` |

- `on` lists the kinds of event it steps on, as a list: `on: [Push, Lock, Unlock]` (a field
  written with a set holds one member of it, not the set: open question 95, [Waiting on an
  open question](../limits/waiting-on-an-open-question.md)).
- `steps` is `Init`, then each event of `events_in` of a kind in `on`; `event` is the newest.
- `before` is this value as it was when its newest step's event arrived: a copy of it given
  the events it had received before that one (the library's `Arrived`), so it is worked out
  again without its newest step, as a list's `rest` is the list without its first member,
  and is `None` at `Init`. A copy keeps its ids, so `before` is the same thing as the value,
  one event ago; and it holds what the value held then (`before.events_in` is what had
  arrived by then), so the same `before` is the same value however many events come later.
- `states` is every value it has had, oldest first: `states[-1]` is the value itself,
  `states[0]` the value after `Init`, and `before` is `states[-2]`.

## A door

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

after_lock: (Door: { events_in: [Push, Push, Lock] }).state;
after_lock: Locked;
```

The kind holds the logic, and each door opts into receiving, so a test gives the kind a
history by hand. Two statements about one name both hold, so `after_lock` is the result of
the run and is also `Locked`; if the run gave anything else, the program would not build.
`_ => before` is real logic: a `Push` while locked changes nothing.

```text
front_door              the door now (front_door.states[-1])
front_door.before       one event ago
front_door.states[-3]   two events ago
front_door.states[0]    after Init: Closed
```

## A thermostat

A machine keeps as many fields as it needs. They are taken apart from one `match` on `event`,
and each says its set ([Taking apart](../data/taking-apart.md)):

```graph
SetTarget: { id, value: Int32 };
Measured:  { id, value: Int32 };

Thermostat: Machine: {
    on: [SetTarget, Measured],
    { target: Int32, temperature: Int32 }: match event {
        Init         => { target: 20, temperature: 20 },
        t: SetTarget => { ..before, target: t.value },
        m: Measured  => { ..before, temperature: m.value },
    },
    heating: temperature < target,
};
hall: Thermostat: Receiver: { id };
```

`Init`'s arm gives every kept field. Every other arm is the value the event leads to, here
`{ ..before, x: … }`, "as before, with `x` changed". A `Machine` steps only on `Init` and the
kinds in `on`, so its `match` needs no other arm. A field that only follows from the kept
ones (`heating`) is written plainly, and is never copied. After a `SetTarget` of 22 and a
`Measured` of 19, `hall.heating` is `true`, `hall.before.target` is 22 and
`hall.states[0].target` is 20.

**Reading the value before inside the copy.** Inside `{ ..before, … }` the copied fields are
names, but the name written after `..` keeps the meaning it has outside the braces
([Copying](../set-operations/copying.md)): `before` there is still the value before, so a
fold is written as it reads:

```graph
Paid: { id, amount: Int };

Till: Machine: {
    on: [Paid],
    { total: Int, count: Int }: match event {
        Init    => { total: 0, count: 0 },
        p: Paid => { ..before, total: before.total + p.amount, count: before.count + 1 },
    },
};

paid_in: (Till: { events_in: [Paid: { amount: 3 }, Paid: { amount: 4 }] }).total;
paid_in: 7;
```

The other copied fields are names there too: `count` alone, beside `..before`, would be
`before.count`. Writing `before.count` says so.

## A filter

```graph
Reading: { id, value: F64 };
ExpFilter: Machine: {
    on:        [Reading],
    smoothing: Rational: >= 0: <= 1,
    initial:   F64,
    { value: F64 }: match event {
        Init       => { value: initial },
        r: Reading => { value: before.value * smoothing + r.value * (1 - smoothing) },
    },
};
room: ExpFilter: Receiver: { listens_to: ["sensor"], smoothing: 0.2, initial: 20f64 };

smoothed: (ExpFilter: {
    smoothing: 0.2,
    initial:   0f64,
    events_in: [Reading: { value: 1f64 }, Reading: { value: 1f64 }],
}).value;
smoothed: 0.9600000000000001f64;
```

`room` has no id: it hears only what is sent to the channel `"sensor"`. A reading of `30f64`
takes it from 20 to 28, and another to 29.6. The readings and the state are `F64`s, Rust's
`f64`; the smoothing factor is an exact number (`0.2`), and so is `1 - smoothing`, and each
meets an `F64` as its nearest `F64`, as `x * 0.2` does in Rust. So the state is what Rust's
`f64` arithmetic gives: two readings of 1 from 0 make `0.9600000000000001f64`, not `0.96`.
A filter for exact readings and float readings alike writes `Reading: { id, value: Number |
F64 }` and `{ value: Number | F64 }`: an exact reading keeps the state exact until the first
float reading, after which it is an `F64`.
