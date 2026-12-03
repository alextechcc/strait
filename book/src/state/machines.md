# Step by step: `state`

A value that follows from its own earlier value is a fold over the steps it reads. A handler
reads itself before this event as `state`, and says what each step makes of it, with an
`Init =>` arm for the start (`Init` is every handler's first event):

```graph
Push:   { id };
Lock:   { id };
Unlock: { id };
Closed: id;
Open:   id;
Locked: id;

Door: EventHandler: { status: match event {
    Init => Closed,
    e: Push | Lock | Unlock => match [state.status, e] {
        [Closed, Push]   => Open,
        [Open, Push]     => Closed,
        [Closed, Lock]   => Locked,
        [Locked, Unlock] => Closed,
        [s, _]           => s,
    },
} };
front_door: Door: { id };
back_door:  Door: { id };

check: (Door: { events: [Lock, Push, Push] }).status;  // newest first
check: Locked;
```

The kind holds the logic, and each door steps on its own input. It takes what its arms name:
`Push`, `Lock` and `Unlock`, named once, as the set its second arm matches (a bare `e =>`
there would be a name that names no kind, which does not build). `[s, _] => s` is real logic:
a `Push` while locked changes nothing. By hand, a door is given its events, newest first:
two pushes and a lock leave it locked. (A door's own field is `status`, not `state`: `state`
is the library's, the door before this event.)

`states` is the handler before each of its steps, newest first: `states[0]` is `state`, the
handler given its steps but the newest, `states[1]` the one before that, `states[-1]` the
handler at `Init`, before any step. A copy keeps its ids, so `front_door.state` is the front
door, one step ago. It reads as Haskell's `door (e : older) = step (door older) e`, with
`event` for `e` and `state` for the result over the older steps; `Init` is the start, the
first event of every handler.

A field may also take apart `steps`, what the handler steps over (its `events`, or what its
rate leaves of it), with a base case for each list of steps too short to go on:
`count: match steps { [] => 0, [c, ..] => state.count + c.n }`.

## `Recurrence`: step by step over any list

The fold is the library's `Recurrence`, a value over any list `steps`, newest first. Its
`history` is the value after each step, newest first: `history[0]` is the value itself,
`history[1]` the value one step ago, `history[-1]` the value before any step:

```graph
Recurrence: {
    steps:   List,
    history: [{ ..self, steps: ^steps[k..] } for k in 0..steps.len + 1],
};
```

A `Recurrence` takes no events: it is a value of the list it is given (a topic, a filtered
list, a list written by hand in a test, payments read from a file). A filter over a sensor's
readings is one, over the topic Rust hands them into:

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

**One step ago is as it was then.** A handler the runtime runs is, one step ago, the value it
was at its previous step: for a door, which is worked out from its steps alone, that is the
value given the older steps; for a value that reads the rest of the program, it is what it
read then (`OPEN_QUESTIONS.md` 102).

A count is not a fold: it is `events.len`.

## What is kept

Every input grows for ever in meaning; what is stored is only what can still matter, and
what a field reads of a growing list says how much that is:

| A reader of a growing list | Keeps |
| --- | --- |
| `events.len` | a count |
| `event`, `[e, ..]`, `[b, a, ..]` | the newest event, the newest two |
| `state`, `states[1]` (a `Recurrence`'s `history[1]`, `history[2]`) | one, two earlier values |
| `[t for t: Toggle in events].len % 2 == 1` | one `bool`, flipped |
| `events is [.., Delete, ..]` | one `bool`, set once |
| `notices[0..100]` | the newest hundred |
| `sent`, which nothing reads | nothing: what is new at its front is handed on and forgotten |
| a value that can no longer change any output (a row whose `deleted` became true, and which is only filtered out) | nothing: it is dropped |
| a walk of the whole list (`[n.text for n in notices]`) | all of it, with a warning |

This is what the generated Rust keeps ([In Rust](in-rust.md)), and the choice is written in
the language: the generator finds how each field reads a growing list, and the postlude's
pass `kept` ([The prelude](../library/prelude.md)) chooses what is stored for it. A walk of
the whole list keeps every member, and says so where it is read:

```text
warning[W-KEEPS-ALL]: `log.lines` walks the whole of a list that grows as the program runs, so every member of it is kept
  = help: read a part of it (`xs[0..100]`) if that is not what you want; if it is, end the line with `// silence: W-KEEPS-ALL`
```

In `mode: Debug;`, or with `passes: { kept: false }` ([What the compiler
makes](../rust/what-the-compiler-makes.md#how-the-program-is-compiled-mode-and-passes)), each
reader keeps what it reads as written: a count is a count, not a flipped `bool`, and a row
stays once deleted. The runtime the REPL uses keeps every event of an input for now ([Not
built yet](../limits/not-built-yet.md)); of a value one step ago it keeps, as data, only the
fields a copy in its `states` is read for, which the postlude's `past` chooses.
