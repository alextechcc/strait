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

## Found while writing the event examples on the new design (ev2-examples, 2026-11-27)

- **A `Series` field worked out from `history[1]`, read where its steps are not known,
  overflows the stack** (`cargo graph lint`, `cargo graph run`, `App::new`: the program is
  checked first). The smallest: a count over `Int`s, as a thing,
  ```graph
  Click: { id, n: Int32 };
  Counter: Series: { steps: [Click; _], count: match steps { [] => 0, [c, ..] => (history[1].count + c.n) % 100 } };
  counter: Counter: { id };
  ```
  (the tour's step 10 counts with `steps.len % 100` for it). Two more:
  ```graph
  Push: { id }; Closed: id; Open: id;
  Door: Series: { steps: [Push; _], state: match steps {
      [] => Closed, [e, ..] => match [history[1].state, e] { [Closed, Push] => Open, [was, _] => was } } };
  front_door: Door: { id };
  x: front_door.state == Open;          // a statement reading it: overflows
  ```
  ```graph
  Push: { id };
  T: Series: { steps: [Push; _], n: match steps { [] => 0, [_, ..] => history[1].n + 1 }, big: n > 3 };
  ```
  The first is what a page does with any part that shows a `Series` (`BrowserPage` works out
  its parts' values when the program is checked: `f"{front_door.state}"` in a view, or
  `(same: { a: front_door.state, b: … })`), so no example can show a door's or a filter's
  value on its page yet: `examples/events/03_series` lists the doors' moves through a
  `Watch` instead, and `crates/graph/examples/state/counter.graph` (a `Series` on a page)
  does not build. A `Watch` or `When` on the value (case 12, the sensor) builds, as does a
  field that reads the steps only (`seconds: [t for t: Tick in steps].len`). In the second,
  `y: n + 1` builds, and so does a filter whose arm also reads the step. The walk goes
  `history[1]` → `{ ..s, steps: ^steps[k..] }` → `match` on steps not known → `history[1]` …
  through `twins.rs` (`struct_key` works the definition's given fields out, `history` among
  them) and `field_statements`; bounding the nesting of `twin` alone does not end it (tried).
  The thermostat example reads the newest of each kind with a `for` and is no `Series`.
  *Recommended:* checking a value whose steps are not known, `history[1]` (the value given
  `steps[1..]` of a list not known, which is the same set) is the value being worked out:
  a fixpoint, not a new value to work out again.
- **The generator: a list pattern on some members of an input** (`means: [… for s: { counts:
  [_, ..] } in adc]`, the sensor) is `E-UNSUPPORTED` in `graph!`, so `sensor.rs` and the
  sensor tests are still built only with the feature `events-app` (`tests/all/sensor.rs`
  also still hands in the earlier `In`s: `In::Adc(Samples { … })` now).
- **`match` over a list of a choice of kinds is not seen to be covered** by an arm per kind
  and `[]`: `match inbox { [o: Order, ..] => …, [c: Complaint, ..] => …, [] => None }` over
  `[Order | Complaint; _]` is `E-MATCH` ("do not cover everything"). The examples write
  `_ => None` as the last arm.
- **A statement named as a library statement narrows it, silently**: `Field: Component: {…}`
  narrows the prelude's algebraic `Field`, and `card: …` html.graph's daisyUI `card`; with
  `html.graph` included, `s`, `a`, `label`, `title`, `summary` and the other elements are
  names too, so `[s, _] => s` in a pattern reads the element `s` (`E-MATCH`, no arm fits).
  *Recommended:* a warning for a statement that narrows a statement of the library or of an
  included file without saying so; and an `E-MATCH` whose arm reads a name of an included
  file saying so (as `W-PATTERN-READS` does).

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

**The new design in the evaluator** (2026-11-27, branch `nd-runtime`): the library
(`events.graph`: `Event`, `Address`, `On`, `Series`, `runs`/`RunDone`, `When`, `Watch`,
`start`/`Start`, `files`, `clock`, `browser`) and the runtime (`graph_compiler::book::events`,
`book/inputs.rs`): inputs (a list of events nothing narrows on a thing the program makes) and
topics (one made at a statement) given every event sent to them, newest first, with its
`place`; `On`s answering in the design's order; `RunDone` after each run that went inside;
`Start`; replies; the limit; a `Series` one step ago as it was then; a thing with two inputs
addressed by the list (OPEN_QUESTIONS 102). The kept program (`vol.rs`) and the oracle
(`App::recompiling`) agree on every case. `html.graph`'s page is a thing with an input and
`On`s, its parts watched by `Watch`. Left:

- **The keep policy** (DESIGN_EVENTS section 5, "What is kept"): every input keeps every
  event for now; the policy (a count, the newest few, a flipped bool, dropping deleted rows,
  `W-KEEPS-ALL`, `// silence:`) is built next, by another agent.
- **The generator** (`crates/graph-codegen/src/app.rs`) still lowers the earlier pieces
  (`Receiver`, `Sender`, `Machine`, a global log): its event targets' tests are ignored
  ("waits for the new design's lowering") until it lowers inputs, `On` and `Series` against
  the new targets (`crates/graph-codegen/tests/targets/events/README.md`).
- **The hosts** are on the new design (2026-11-27, branch `ev2-hosts`): `graph_html::run`,
  `cargo graph run`, `htmx-demo` (its board a `Series` over the topic `moves`), the web
  REPL's pages and its Events pane. **The examples** (`examples/events`,
  `crates/graph/examples/state`, the web examples, TodoMVC) **and the book's other chapters**
  (the sensor, Copying, Taking apart) still write the earlier pieces: their tests are ignored
  with "waits for the examples" (`kept_agrees.rs`'s TodoMVC and state examples, graph-web's
  `todomvc.rs`, the REPL's runner forms, the browser suites `event_examples`, `todomvc`, the
  TodoMVC parts of `application` and `pages`).
- **A page's start costs an event per part** (`htmx-demo`: 28 s to start in a debug build,
  7 s a click): each `Watch` on a part looks first with `old: None`, one event each into the
  page, each a round of the kept program. A piece of `html.graph`'s own whose first look sends
  nothing (OPEN_QUESTIONS 102.8 (b)) was tried and is past the evaluator's budget as a
  definition (its `same` over values not known); the htmx-demo tests are in the slow tier.
- **The hosts** (the web REPL, `htmx-demo`, `cargo graph run`) still run the earlier pieces
  in places: their tests on events are ignored with a note. The examples and the book moved
  (ev2-examples) but for **TodoMVC** (`crates/graph-web/examples/todomvc.notebook`) and **the
  board** (`crates/htmx-demo/src/board.graph`), whose lists of todos are `Machine`s: as a
  `Series` on a page they meet the overflow under "Found while writing the event examples",
  and both are mostly typing and clicks, whose events are being redesigned. The web's browser
  suite of the event examples (`crates/graph-web/tests/browser/event_examples.mjs`) still
  opens the six earlier notebooks by their ids and looks for the page in the last cell's
  frame: the page is now in the Application tab, and the ids are `ev-inputs` … `ev-thermostat`.
- **`history` deeper than one step of a value that reads the world** (`history[2]` of a
  `When`) is the copy as written, worked out now (OPEN_QUESTIONS 102.2).
- **The design's `Series`** (recursive `history`) does not build as a definition; the library
  writes it with a `for` (OPEN_QUESTIONS 102.3).
- **Done (ev2-hosts): the page on the new runtime.** Reading the page after the first `Patch`
  (`E-NO-FIELD … repr`: the library's `List` was worked out again each round, because a
  name made inside its braces, `i` of `for i in 0..len`, was counted as a mention of the
  element `i`; `vol.rs` now counts the names a statement may read, `strict::stmt_free_names`);
  the keyed list's watch (a hook written in a view has an `at` nothing gives, and a handler
  a `value` the browser fills: `plain_node` holds a hook with no place yet, `at: []`, and a
  handler as its kind alone); the kept program's agreement on case 11 (the same cause).
- **The keyed list on the page is past the budget since numbers stage 1** (bisected: a merge
  of ev2-hosts 303f40b with 0227946, "Number the one leaf, the tower and F64/F32 written in
  the prelude", fails; 303f40b alone passes). In the kept program every request costs some
  3.5 million steps a row (4 rows: past 20 million; `GRAPH_BUDGET_REPORT`), where compiling
  again stays small. Counting the fields worked out in one such request: `esc`'s `amp`, `lt`,
  `gt` about 30 000 times each, `replace`'s `text_after` 130 000, `split_from`'s `at`,
  `start`, `bs`, `cs` 850 000: the escaping of the page's few texts (written char by char in
  the prelude, as it must be) is worked out again thousands of times in one request, as each
  copy of an element (`plain_node`, `shown_of`, the watches' values) works its `html` out
  again, and numbers stage 1 made each step of `split_from` dearer. Not the watch's `same`
  (a watch remembering only each row's HTML, tried: the same counts), not the scope of names,
  not the seeds of what is worked out again each round, not the memos' hash (all tried).
  *Next:* the evaluator's cost (CLAUDE.md: not the definition's meaning): an `esc` of a text
  already escaped in this program found by its key (`twins.rs`: why a `(esc: { of: t })` with
  the same `t` is not the twin of the one before), or the `html` of a copy of an element
  that changes nothing the html reads taken from the element copied. `page_events.rs`' keyed
  list and `kept_agrees.rs`' page cases are ignored with that note; `events.mjs` gets no
  answer from a row's delete on, and `ev-rows` is not shown, for the same reason.
- **`event_examples.mjs` on the rewritten examples**: `ev-inputs` and `ev-outside` pass;
  `ev-series` waits for the `Series` stack overflow (ev2-series); `ev-rows` for the keyed list
  above; `ev-on`'s bell, `ev-watching`'s "cooler" and `ev-thermostat`'s "reads 31°" get no
  answer in time: not looked into yet (likely the same cost: each click works the page's
  escaping out again).
- **Events nobody takes** (`Unhandled`) and **order and loss** (the host's promise): the
  design's open questions.
- **Speed**: a newest-first input is a new list each event, so a walk of it that only grew
  is no longer reused (`walk_again` looks for a walk the new list begins with); the keep
  policy is what bounds it.

## The Application tab on the new design (designer, 2026-11-27; for the hosts agent)

- **Done (ev2-hosts):** the `Page` runner kind is gone (a page is a program on events like any
  other); a program whose page no cell names is run as the app's own page (the result
  `app-page`, shown in the Events pane as "The page", clicked there), and a program on events
  with no page is run the same way, by its inputs alone; the Events pane's kinds come from the
  runtime's inputs (`App::input_kinds`), each kind's "to" its own input first (a `Samples` to
  `adc`), the kinds only the program sends itself (written only as a piece's `send` or
  `on_change`: the page's watches, a topic its pieces fill) listed apart under "sent inside the
  app"; an event sent from the pane is handed into the input picked (`handle_into`); the page
  updates from the commands the program sends.
- **Left:** the tab shows the generated Rust for a page program and the page it shows is driven
  by what that Rust sends: waits for the generator's lowering of the new design (`rustSource`
  puts what goes to `browser` in `page` once the Rust sends it). Undo, replay and Reset exist
  only for the Rust source; the language's runtime source has none yet. The kinds a thing made
  while running takes (a row's `Delete`) are listed only once the runtime has met that thing
  (`/api/flow` asks the program at its start).
- **Designed well:** review the tab as a whole for clarity (layout, labels, what is shown
  first), with the browser suites updated to match.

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
