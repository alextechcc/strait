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

- The event system is in it from the start (built as `events.graph`, read after the
  prelude as one library: `Receiver`, `Sender`, `Watch`, `When`, `Machine`, the log), and
  `In`/`Out` for the Rust interface. One file for now; split later into builtin modules it
  includes (`types.graph`, `events.graph`, …).
- No stages: the language has no order, so "before" and "after" were never real.
- The library can read the program: `Receiver`, the collector and `program` are names in
  one file.
- To settle while building: (1) `main.graph` sees the names around it, so reading `sent`
  from the app needs a lint (or a scope it cannot reach); (2) the `Sound` rule the compiler
  applies to every struct today is written on the include instead, so it is visible;
  (3) targets differ by the libraries `main.graph` includes (`html.graph`), not by the root.

## State and events (design: `DESIGN_EVENTS.md`, "Events In, Events Out")

- **`Machine.on` as a set** (`on: Push | Lock | Unlock`) instead of a list: blocked on question 95.
- **Exact `before` for a `Machine` that reads other things** ("what a step sees"), and the runtime's cost (it recompiles per event).

Built in the evaluator (2026-11-27): the library (`events.graph`: `Receiver`, `Sender`,
`Watch`, `When`, `Machine`, the log, the outside world's entities) and the runtime
(`graph_compiler::book::events::App`: `new`, `handle`, `reply`), cases 1 to 10 and 12.
Points found while building it: OPEN_QUESTIONS 99. Still to do:

- **The generator writes the `App`** (`crates/graph-codegen/src/app.rs`): built for ten of
  the eleven targets (`crates/graph-codegen/tests/targets/README.md`, "The generator against
  these rules"), with things made while the program runs (todos), a run-time queue with the
  per-event limit as `graph_runtime::Cascade`, watches that look again until nothing changes,
  a parity as a flipped `bool`, a watch's memory a plain value where its first look is known
  when compiling. Still to do: the page (`events_page.rs`: `BrowserPage`'s parts, which needs
  the lowering to work out `html.graph`'s `parts_of`, `Diff`, `text_changes` and
  `attribute_change`, and `Command` as `graph_html::patch::Command`); things made while
  running that send, listen to a channel, watch or are `Machine`s; a watched value that is
  also the watch's memory (rule 17's single field). The old state model is gone (ev-rustapp-3): no kept fields or
  `next`, no Steps or Messages runner; the sensor, the tour's Rust step and the web sensor are
  on events. Left for the generator, against the targets: a `Machine` stepping on one kind
  takes that kind's fields (`events_monitor.rs`, `scale_counter.rs`, 1.62 and 1.07); a
  watch whose first look sends nothing remembers a plain value even when `old` is read
  (`events_monitor`, `events_mirror`); a cascade known when compiling with no cycle worked
  out when compiling, breadth first, with no run-time queue (`events_order.rs`, 2.11); a
  queue only where nothing is known (`events_rally.rs`: nothing at `Start`); the watches
  looking again handled in place (`events_mirror.rs`). Exact whole-number arithmetic outside
  a `checked_…` `match` (`Int64 + Int64` is an `i64` today).
- **The page (case 11)**, built with a `Watch` per text and attribute, and one per keyed
  list (`keyed_rows` in a `body`, asking `keyed_changes`; its rows' parts watched by key):
  still to do, the compiler saying which parts can change (so the others are not watched);
  the runtime forgetting the watches of a row that left (OPEN_QUESTIONS 99, 5c); the hosts switching to
  it (`graph-html`'s `App` with `Fields`, `Reducer`, `EventLog` still runs the REPL's and the
  demo's pages; `live.js` to apply `Patch`es with `GraphPatch.apply`).
- **The runners on events:** the notebook's runner (Application tab) runs a program's
  generated `App` (Events); cargo-graph, the web REPL's pages and `htmx-demo` hand events to
  the evaluator's runtime. Left: the lint says the `to` of an event sent and the `id` of a
  thing nothing addresses are read by nothing (`W-UNUSED`, `examples.rs`' `WARNED`); a
  statement whose value holds `Sender`s (a tried machine's `states`) is walked as live.
- **What a step sees, for a machine that reads other things** (OPEN_QUESTIONS 99, point 8):
  its earlier states are worked out with every other thing as it is now.
- **The history doesn't grow.** The meaning is a fold over every event so far; the app keeps
  only what its readers still need. The evaluator's runtime keeps the whole log and compiles
  the program again for each event (fine for the REPL and tests, slow for long runs); the
  generated Rust keeps only the running values (the targets show it).
  - Each library construct states how it steps, in the language, next to its definition.
  - An optimizer pass for plain comprehensions (a scan keeps its last member, a window a
    buffer), written in the language once the program can be read as a value.
- **Events nobody takes** (`Unhandled`) and **order and loss** (the host's promise): the
  design's open questions.
- **Library helpers over the history**: the latest value, changes only, count since the last
  reset.

## Traps met while writing the event examples (ev-review, 2026-11-27)

Each is a place where a program that reads right means something else, or is refused far
from the mistake. Each has a recommended fix; none was changed in the compiler.

- **`{ ..before, x: … before … }` reads the copy's own `before`.** Inside braces with
  `..before`, the copied fields are names, and a `Machine`'s `before` has a field `before`: so
  `{ ..before, total: before.total + p.amount }` (the design's own fold, section 5) reads the
  value two events back, and is `None` on the second step (`+` on `None`: E-NO-FIELD). As
  built, write `^before` there (`{ ..before, total: ^before.total + p.amount }`), or give every
  kept field (`{ total: before.total + p.amount }`), as the book's Machines page and TodoMVC
  do. *Recommended:* (1) now, a warning when a statement written beside `..x` reads `x` and
  `x` is one of the copied fields ("`before` here is the copy's own `before`; write `^before`
  for the value copied"); (2) for the designer (an open question to write): whether the name
  after `..` keeps its outer meaning in its own braces, which would make the design's
  spelling work as written.
- **A field that reads a name its own braces make.** `todo_row: { todo: one, editing:
  editing == one.number }` reads the row's `editing`, not the list's (OPEN_QUESTIONS 100, G),
  and the error is `E-NARROW` inside the prelude's `Html.html` (`format`'s `with`), reported
  at line 845 of the *program's* file, which has 400 lines. *Recommended:* the warning
  OPEN_QUESTIONS 100 G proposes (`x: … x …` where an outer `x` is in scope); and an error
  inside an included file or the prelude names that file and line, with the program's
  statement that led there.
- **`W-ARM-NEVER` on arms over kinds of events** (OPEN_QUESTIONS 100, I1), met again in
  `examples/events/05_outside` (listed in cargo-graph's `WARNED`). With the log not known, the
  value is `{ id: Id, to: … } | None`; `excluded` (book/matching.rs) takes the first kind's
  pattern off it and gives back a set that prints the same, against which the second kind's
  pattern walks to `No` in one of the places the `match` is worked out. *Recommended:* `minus`
  of a struct pattern that names fields the set does not have returns the set unchanged (the
  difference cannot be written), and a test with two kinds of event over `events_in[-1]`.
- **What a step sees, as built** (book, A run; Not built yet): what a sender sends is worked
  out with the log up to its event, as the design says; every other field after the whole
  run. A `Machine` whose kept field reads another thing (`{ count_seen: counter.count }`)
  sees it after the run, even in its newest step, and `[Clicked, Increment]` gives the same
  as `[Increment, Clicked]`. *Recommended:* the evaluator works a machine's newest step out
  when its event is handled (as it does `events_out`) and keeps it, instead of working the
  fold out again after the run.
- **A run that never ends is not refused when building** (book, A run): `pinger` answering
  `Ping` with `[Ping]` builds and stops at the limit. *Recommended:* refuse a sender whose
  every arm for a kind it hears sends that kind back to itself.
- **Handing in a client's id needs `.id`**: `Request: { to: "http", conn: client.id, … }`,
  since `conn: Id` and `client` is an `Entity`. *Recommended:* an `Entity` given where an `Id`
  is asked is its id (as `to: counter` is), so `conn: client` works.
- **TodoMVC's browser suite fails part-way, before and after the rewrite**
  (`crates/graph-web/tests/browser/todomvc.mjs`): on the code before ev-review it stops at
  "empty words delete the todo"; with the rewritten example it passes that and stops at
  "Completed shows the one done" (the click on the Completed tab seems to reach the first
  row's box: `todomvc.todos` worked out by `cargo graph run` for the same events is right).
  The browser's page and the host's drift after rows leave and come back by key.
  *Recommended:* a host test that replays the suite's events through `graph_html::run` and
  compares the page the commands build with the view, after each event, to find the first
  command that drifts.
- **A file's contents shown on a page** past a few hundred characters is past the budget
  (OPEN_QUESTIONS 100, I2): the events example shows a file's length instead.

## Library and compiler gaps found along the way

- `.sum` of a list that may be empty should be 0. Today it is refused.
- Lists have no `.last`.
- `[.._, v]` is not built for lists whose length is known only as the program runs.
- `for` over a set that can be listed (`A | B`): the book allows it, but the compiler gives
  `E-NOT-LIST`.
- A set used as the pattern for a walked name (`for (topics): list in events`) is not built.
