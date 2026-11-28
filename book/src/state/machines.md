# Recurrence

A value that follows from its own earlier value is a fold over the steps it reads. Give the
thing `Recurrence`, say which `steps` it reads (or leave them as its input), and write the match:
a base case for each history too short to go on, and a case that takes the newest step off
the front and reads the value one step ago, `history[1]`.

```graph
Recurrence: s: {
    steps:   List,
    history: [{ ..s, steps: ^steps[k..] } for k in 0..steps.len + 1],
};
```

`history` is the value after each step, newest first: `history[0]` is this value,
`history[1]` the value given its steps but the newest, `history[-1]` the value before any
step.

```graph
Push:   { id };
Lock:   { id };
Unlock: { id };
Closed: id;
Open:   id;
Locked: id;

Door: Recurrence: {
    steps: [Event; _],
    state: match steps {
        [] => Closed,
        [e, ..] => match [history[1].state, e] {
            [Closed, Push]   => Open,
            [Open, Push]     => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id };  // `steps` is the front door's input
back_door:  Door: { id };

check: (Door: { steps: [Lock, Push, Push] }).state;  // newest first
check: Locked;
```

It reads as Haskell's `door (e : older) = step (door older) e`, with `[e, ..]` for `e :: _`
and `history[1]` for the result over the older steps. There is no start event: `[]` is the
start. A kind folds over whatever series it is given: its input, a topic, a list written by
hand in a test.

```graph
Reading: { id, value: F64 };
ExpFilter: Recurrence: {
    smoothing: Rational: >= 0: <= 1,
    initial:   F64,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { steps: kitchen, smoothing: 0.2, initial: 20f64 };

check_filter: (ExpFilter: {
    smoothing: 0.2,
    initial:   0f64,
    steps:     [Reading: { value: 1f64 }, Reading: { value: 1f64 }],
}).value;
check_filter: 0.9600000000000001f64;
```

The readings and the value are `F64`s, Rust's `f64`; the smoothing factor is an exact number
(`0.2`), and so is `1 - smoothing`, and each meets an `F64` as its nearest `F64`, as `x * 0.2`
does in Rust. So the value is what Rust's `f64` arithmetic gives: two readings of 1 from 0
make `0.9600000000000001f64`, not `0.96`. A filter for exact readings and float readings alike
writes `Reading: { id, value: Number | F64 }` and `initial: Number | F64`: an exact reading
keeps the value exact until the first float reading, after which it is an `F64`.

**One step ago is as it was then.** A thing the runtime runs is, one step ago, the value it
was at its previous step: for a door, which is worked out from its steps alone, that is the
value given the older steps; for a value that reads the rest of the program (an
`EventOnChange`'s value) it is what it read then (`OPEN_QUESTIONS.md` 102).

A count is not a `Recurrence`: it is `steps.len`.

## What is kept

Every input grows for ever in meaning; what is stored is only what can still matter, and
what a field reads of a growing list says how much that is:

| A reader of a growing list | Keeps |
| --- | --- |
| `steps.len` | a count |
| `[e, ..]`, `[b, a, ..]` | the newest event, the newest two |
| `history[1]`, `history[2]` | one, two earlier values |
| `[t for t: Toggle in steps].len % 2 == 1` | one `bool`, flipped |
| `steps is [.., Delete, ..]` | one `bool`, set once |
| `notices[0..100]` | the newest hundred |
| a value that can no longer change any output (a row whose `deleted` became true, and which is only filtered out) | nothing: it is dropped |
| a walk of the whole list (`[n.text for n in notices]`) | all of it |

This is what the generated Rust keeps ([In Rust](in-rust.md)); the runtime the REPL uses
keeps every event for now ([Not built yet](../limits/not-built-yet.md)).
