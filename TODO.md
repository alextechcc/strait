# To do

Work that is decided and waiting to be built. Open design questions go in
`OPEN_QUESTIONS.md`; this file is for what we already know we want.

## One evaluator

The parser and one evaluator are the interpreter, the REPL, the JIT and the compiler. It is
partial evaluation: the evaluator works out what it can and leaves the rest as a smaller
program.

| Known when it runs | What it is |
| --- | --- |
| everything | the interpreter and the REPL: an answer |
| the program and the app's config (`App::new`) | the JIT: a program specialised to that config |
| only the program | the compiler: the remainder written out as Rust |

The evaluator already leaves a remainder for unknown inputs: with `topic_filter` unknown, the
REPL shows `match "my_counter" == topic_filter { … }`. What is left to build:

- **The program as a value.** The optimizer's passes read the program as data. This is the
  same gap as the collector's `deep` and question 93 (`.type`).
- **Optimizer passes written in the language**, as rules over the program as data: for
  example, "this comprehension reads only its own previous member, so keep one value".
- **Rust output written in the language**: a library struct that turns a remainder into
  Rust text. Today's codegen in Rust is the first version.
- **Every pass shown to keep the meaning**, by tests: the generated code agrees with the
  evaluator, and a stepped app agrees with folding its history from nothing.

## One root file: `graphlang.graph`

Replace the prelude and the postlude with one file that wraps every program:

```graph
// graphlang.graph
… everything the prelude has today …
program: include "main.graph" as program_file;   // the app, as one struct
sent:   [e for _: s: { events_out: List } in (deep: { of: program }).all, e in s.events_out];
… what the postlude would read (question 79's export and mode data) …
```

- The event system is in it from the start: `Entity`, `Topic`, `EventHandler`,
  `EntityEventHandler`, `EventEmitter`, `Stateful` (one step, run over the history), the
  collector, and `In`/`Out` for the Rust interface. One file for now; split later into
  builtin modules it includes (`types.graph`, `events.graph`, …).
- No stages: the language has no order, so "before" and "after" were never real.
- The library can read the program: `EventHandler`, the collector and `program` are names in
  one file.
- To settle while building: (1) `main.graph` sees the names around it, so reading `sent`
  from the app needs a lint (or a scope it cannot reach); (2) the `Sound` rule the compiler
  applies to every struct today is written on the include instead, so it is visible;
  (3) targets differ by the libraries `main.graph` includes (`html.graph`), not by the root.

## State and events (design page: "Events In, Events Out"; building paused by the designer)

- **`Machine`**: `last`, the list of the value's earlier versions, newest first (`last[1]` is
  the value before its own newest event). Replaces `Stateful`. Needs `Self`.
- **The history doesn't grow.** The meaning is a fold over every event so far; the app keeps
  only what its readers still need, and drops an event once every reader has stepped past it.
  - Each library construct states how it steps, in the language, next to its definition:
    `Stateful` keeps its last step; `.len`, `.sum`, `.any`, `.max` keep one running value.
    A test checks each stepping form agrees with the plain definition.
  - An optimizer pass, run once the program is known (like a postlude), handles plain
    comprehensions: a scan (`values[i]` reads only `values[i - 1]`) keeps its last member; a
    filter or translation is a new stream stepped the same way; a window
    (`events_in[n - 5..n]`) keeps a buffer; `events_in[3]` keeps that one event. Written in
    the language once the program can be read as a value; until then the same rules live in
    the evaluator and the generator, behind the same tests.
  - Anything else (a reverse, a sort) keeps the whole history, with a warning naming the
    field.
  - Recording a log for replay is the host's choice, with snapshots of the running values.
- **Events in, events out** (design page: "Events In, Events Out"): `App::new()` and
  `App::handle(event)` each return the events for the host to carry out; one generated
  `enum In`, one `enum Out`. Configuration and time are events.
- **The page as a diff**, written in `html.graph`: the first page is the diff from `Empty`,
  then only what changed, compared only for entities that heard the event.
- **I/O as events**: a request out (`Read`), a reply in (`ReadCompleted`, `ReadFailed`).
- **Subscriptions**: a field worked out from current state that says what the host should
  keep running ("a tick every second while the door is open"); its changes go out as `Start`
  and `Stop`.
- **The collector's `deep`**: a walk of the program that gives each value with its path.
- **Events whose receiver is known when compiling are not events in the generated Rust.**
  A self-addressed event, or one to a constant target (`panel` → `counter`), becomes a direct
  update of the receiver's state inside `handle` (`self.counter.count += 1`): no event value,
  no queue, no log entry. Allowed where nothing else queued for the same handed-in event
  reads or changes what the inlined step touches (the compiler knows who reads what);
  elsewhere a real queue stays. Targets chosen while running (`r.conn`, a row by key) skip
  the log and go straight to a `match` on the receiver. Hand-write the target first (the
  panel and counter).
- **Library helpers over the history**: the latest value, changes only, count since the last
  reset.

## Library and compiler gaps found along the way

- `.sum` of a list that may be empty should be 0. Today it is refused.
- Lists have no `.last`.
- `[.._, v]` is not built for lists whose length is known only as the program runs.
- `for` over a set that can be listed (`A | B`): the book allows it, but the compiler gives
  `E-NOT-LIST`.
- A set used as the pattern for a walked name (`for (topics): list in events`) is not built.
