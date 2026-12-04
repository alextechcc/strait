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

## Step by step over any list: a rule read at its rest

A value step by step over any list, not only the events a handler took, is a rule over lists
that reads itself at the rest of its key ([A recurrence in a loop](../data/members-at-a-key.md#a-recurrence-in-a-loop)):
its member at `[]` is where it starts, and its member at `[r, ..rest]` follows from its member
at `rest`, the list one member shorter. It takes no events: it is read at whatever list it is
given (a topic, a filtered list, a list written by hand in a test, payments read from a file).
A filter over a sensor's readings is one, read at the topic Rust hands them into:

```graph
Reading: { id, value: F64 };
ExpFilter: {
    smoothing: Rational: >= 0: <= 1,
    initial:   F64,
    smoothed[readings: [Reading; _]]: F64: match readings {
        []          => initial,
        [r, ..rest] => smoothed[rest] * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
filter:  ExpFilter: { smoothing: 0.2, initial: 20f64 };
room:    filter.smoothed[kitchen];

check_filter: (ExpFilter: { smoothing: 0.2, initial: 0f64 }).smoothed[[
    Reading: { value: 1f64 },
    Reading: { value: 1f64 },
]];
check_filter: 0.9600000000000001f64;
```

`smoothed` is a rule written inside the filter's braces, so it reads the filter's own
`smoothing` and `initial`; `filter.smoothed[kitchen]` is its member at the readings so far,
and `filter.smoothed[kitchen[1..]]` the same one reading earlier. In Rust the member is kept
as each reading arrives and stepped by it, never worked out again from the start ([In
Rust](in-rust.md)).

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
| `state`, `states[1]`; a rule over the list read at its rest (`f[rest]`) | one, two earlier values; the rule's member one member back |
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
