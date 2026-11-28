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

Built 2026-11-27 (`opt-passes`, `DESIGN_OPTIMIZER.md`): `graphlang.graph` is the prelude,
`include "main.graph" as main;` (the program as one struct, its own values) and the postlude
(`postlude: { … }`), with the first pass, `memoize` (`postlude.keeping`). Left:

- The three points, recommended in DESIGN_OPTIMIZER.md section 2 and questions 110 to 112:
  a lint when a program reads `main` or `postlude`; the `Sound` rule said on the include
  (`include "main.graph" as main: Sound;`) instead of found by its name; libraries adding
  passes (question 47).
- `events.graph` as an `include` of `graphlang.graph` once the library's files are split.
- The postlude's next parts, in DESIGN_OPTIMIZER.md's order: the keep policy as a pass,
  the mode and pass switches, warnings from passes, `LRU`.

## Examples to write on the new events design (for the examples+book agent)

- **A thermostat that emits an alarm log** (designer, 2026-11-27): a `Series` over `SetTarget |
  Reading` with `target`, `reading`, `heating`; a `When` sending `Alarm { text, celsius }` to
  an outside `log` thing when the reading goes over a limit (and one when it comes back), so
  Rust gets each alarm from `handle`; optionally the same alarms kept as a topic read by an
  in-program log of the newest 100.

## Rate shaping on EventMapping (designer approved 2026-11-28; build after the EventMapping rename lands on events-v2)

- Optional fields on `EventMapping`, each written only when wanted (a field not written does not apply):
  `quiet: 300` (debounce: send once the list has been quiet that many ms, with the newest event),
  `at_most: 50` (throttle: at most one per that many ms, by the events' own times; leading edge),
  `in_groups_of: 10` (batch: send once per N events, `events` the group inside `send`).
- The same as library list pieces over `Recurrence` and the clock, which the fields use:
  `Debounce: { list, ms }.settled`, `Throttle: { list, ms }.passed`, `Batch: { list, size }.groups`.
- Debounce needs the clock: a one-shot `After: { id, ms }` in the clock's library (a new `After` from
  the same sender replaces the old), answered by a `Tick`; hosts (cargo graph run, the web REPL,
  the page host) and the generator support it.
- Build and test in full; update DESIGN_EVENTS.md, the book's events chapter, examples (a debounced
  search box, a throttled pointer trail, batched readings), and the explainer page.

## no_std and no allocator (designer, 2026-11-28)

- Every program must be buildable for `no_std` with no allocator. Anything that allocates must be
  customisable or refinable (a `build` setting, a narrower set, a bound), never fixed in the generator.
- **Event lists stay conceptually unbounded** (an input is every event so far). What is real is what
  the program reads: the keep policy keeps only that (a count, the newest, `xs[0..100]` as a fixed
  ring, a fold's state). So the illusion holds: a program never says "at most 10 queued"; it says
  what it reads, and storage follows. On no_std, reading the whole list (`W-KEEPS-ALL`) is an error,
  not a warning, with a fix that changes what is read (`xs[0..10]`), not a storage knob that would
  silently drop events.
- **Two kinds of memory to keep apart:** (1) history kept for reading: decided by reads, as above;
  (2) events in flight: the run's cascade (events sent inside a run, not yet handled) and the host's
  inbox. (2) is real and needs a bound on no_std: the generator works out the largest cascade when it
  can, else a `build` setting (e.g. `build.max_in_flight`) bounds it, and going past it is the
  existing `E-EVENTS-LIMIT` error from `handle`, never a silent drop. The host's inbox is the host's
  (its channel); the generated `App` takes one event at a time.
- Other allocations to make refinable: texts (`String` → a fixed-capacity text when the set bounds
  its length), lists in values (`Vec` → arrays/`heapless` when a set bounds them, as `[UInt16; <= 8]`
  already becomes a pool), `OrderedMap` rows (a fixed table when the keys are bounded), `Out` vectors
  from `handle` (a bounded buffer or a callback), rationals (`BigRational` → `Ratio<i64>` when bounded).
- Target: a no_std build of the sensor and the thermostat as checked examples (the book's sensor
  chapter already keeps a window of eight in a fixed pool).

## Optimizer passes in the language (design: DESIGN_OPTIMIZER.md, agent `opt-passes`)

- **Configurable:** passes are chosen and tuned by the program (per mode, per definition), as
  plain graphlang, like the `memoize` property (OPEN_QUESTIONS 79).
- **Parallel work** (designer, 2026-11-27): passes should be aware of calculations that are
  independent of each other (no order between them, which a language with no order shows
  directly) and able to emit an **execution strategy**: which parts run in parallel, which in
  sequence, on what (threads, tasks, SIMD), as data the Rust generator follows. Configurable
  like the rest (e.g. a struct's setting saying parallel / sequential / let the pass choose).
- **Rayon is the executor** (designer): `par_iter` for a `for` over a list, `rayon::join` for
  independent fields; the strategy is where those go and whether the crate uses rayon at all.
- **Fully controllable, separately from the core definitions** (designer): every choice a pass
  makes (memoize, parallel or not, where, thresholds) can be overridden by refining the struct
  in another file later, as plain graphlang, without touching the program's definitions; a
  profiler's output is the same kind of file.

## `export` goes (decided 2026-11-27, OPEN_QUESTIONS 79; after `opt-passes` lands)

- Remove the `export` keyword (parser, compiler, generator, book, examples, notebooks, tests).
- Visibility to Rust, the store type and every implementation setting live under `build` on a
  struct, read by the postlude in `graphlang.graph`; `trip.build.rust: Visible;` from anywhere.
- A program on events exports nothing: `App`/`In`/`Out` come from its inputs and outside things.
- Rename the design's `optim` to `build` wherever it was written.

## State and events (design: `DESIGN_EVENTS.md`, "Events In, Events Out")

- **`Machine.on` as a set** (`on: Push | Lock | Unlock`) instead of a list: blocked on question 95.
- **Exact `before` for a `Machine` that reads other things** ("what a step sees"). The kept
  program gives what compiling again gives: a machine's kept field that reads another thing
  is worked out again when that thing changes (its key holds the thing's value), so it sees
  it as it is after the run.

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
  on events. Done in ev-rustapp-4: the log's order worked out when compiling (breadth first,
  no run-time queue unless events may answer each other without end), watches looking again
  in place, a `Machine` on one kind taking its fields, plain watch memories when `old` is
  read, exact whole-number arithmetic (ranges; checked operations that refuse), a bounded
  list set with no store a pool, and TodoMVC's model (a `Machine` whose state is a list).
  Left for the generator, against the targets: the htmx board (`events_board.rs`: a struct
  that names itself, `moved`, walked over a run-time list; `keep in`, a `for` of two parts;
  an `OrderedMap` keyed by a kept list with `id[k]`); the page (`events_page.rs`, `events_watching.rs`); getters for what a
  program on events shows when nothing sends it out (a question for the designer).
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
  only what its readers still need. The generated Rust keeps only the running values (the
  targets show it). The evaluator's runtime keeps one program for a run (2026-11-27,
  `ev-speed`, `book/vol.rs`): the log grows in it and a step works out what the event
  changed (IMPLEMENTATION_LOG, "One program kept for a run on events"). Left:
  - The log itself is kept whole (a receiver made later walks it from the start), and a
    machine's states as values (their fields let go of two steps back): memory still grows
    slowly with the log.
  - A new state of a machine (`before` after a step) is a new value whose every field is
    worked out (a struct needed has every field worked out), each walk of its `events_in`
    from the start: a step costs the machine's history in walks (`filter`, `edited` of
    TodoMVC), cheap per event but not constant.
  - Twins are what the kept program reuses; a value with no key (a struct still a set, a
    literal that is not only `name: value` statements) is worked out again each time.
  - Each library construct states how it steps, in the language, next to its definition.
  - An optimizer pass for plain comprehensions (a scan keeps its last member, a window a
    buffer), written in the language once the program can be read as a value.
- **Events nobody takes** (`Unhandled`) and **order and loss** (the host's promise): the
  design's open questions.
- **Library helpers over the history**: the latest value, changes only, count since the last
  reset.

## The Application tab on the new design (designer, 2026-11-27; for the hosts agent)

- **HTML programs run through the Events runner.** The separate `Page` runner kind goes: a page
  is events like any other (clicks come in as `In`, page commands go out to `browser`), as
  `crates/graph-codegen/tests/targets/events/page.rs` shows. The tab shows the generated Rust for
  TodoMVC and the other page examples, and the page it shows is driven by what that Rust sends.
  The refusal text naming `Receiver`/`Sender` goes.
- **Done (events-pane):** see every message, one level less nesting, the Events pane. The tab
  has a top bar (what the program is, the chooser of what runs it), then the Events pane: a
  picker of the kinds the app takes, a form made from the picked kind's shape, **Send** (Enter);
  the page itself, live, for a page on events (both copies kept the same); the log, always
  open, two columns (Sent | Emitted), a row a settle, newest on top, sliding in. The pane is
  driven by a source (`rustSource`: the runner's `In`/`Out`; `pageSource`: `/api/flow`'s
  `events`, from `graph_codegen::hearing`, and the page's answers), so moving the hosts onto the
  new runtime changes the source, not the pane.
- **The HTML updates live from the generated program's page commands**: still to do with the
  move above (today the page a cell shows is driven by the language's runtime; the Rust
  source's rows have no page commands yet: `rustSource` puts what goes to `browser` in `page`
  once the Rust sends them).
- **Designed well:** review the tab as a whole for clarity (layout, labels, what is shown
  first), with the browser suites updated to match (partly done with the Events pane).

## Traps met while writing the event examples (ev-review, 2026-11-27)

Each is a place where a program that reads right means something else, or is refused far
from the mistake. Each has a recommended fix; the entry marked Done is fixed.

- **Done (ev-fix-2):** `{ ..before, x: … before … }` now reads the value copied (OPEN_QUESTIONS
  101, decided (b)); a field that reads its own name with a name of that spelling outside
  warns (`W-READS-ITSELF`), and an error met in the library or an included file is told at
  the program's place that led there; the false `W-ARM-NEVER` over kinds of events is gone (a
  value not known, seen through an open struct set, may have more fields); a name read beside
  `..x` that is a copied field hiding an outer name warns (`W-COPY-HIDES`).
- **A `Machine` step written as a copy costs too much on a big thing.** The htmx board's
  `Up` arm written `{ ..before, order: … }` (OPEN_QUESTIONS 101 makes it mean what each field
  written means) takes `htmx-demo`'s `the_commands_bring_a_browser_up_to_date` past the
  evaluator's budget (20 000 000 steps; 22 s with each field written): the copy brings every
  field of the board (its items, its view) into each step. *Recommended:* the evaluator's
  cost of a copy whose fields are only read by a struct pattern (`{ order, made }: match …`),
  not the program's spelling.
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

- **A list that contains itself is not refused** (found 2026-11-27): `xs: [..xs, 1];` builds, and
  the REPL answers `xs.len, where xs: [..xs, 1]`; no list is one longer than itself, so it should
  be `E-NEVER` (book: Sets and self, "What can go wrong").

- `.sum` of a list that may be empty should be 0. Today it is refused.
- Lists have no `.last`.
- `[.._, v]` is not built for lists whose length is known only as the program runs.
- `for` over a set that can be listed (`A | B`): the book allows it, but the compiler gives
  `E-NOT-LIST`.
- A set used as the pattern for a walked name (`for (topics): list in events`) is not built.
