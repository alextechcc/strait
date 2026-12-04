# Roadmap

Every section of work, in order, with its state. Decided 2026-11-28 by the designer: all
recommended paths. Design: DESIGN_EVENTS.md (events), DESIGN_TYPES.md (types and programs
as data), DESIGN_OPTIMIZER.md (passes). Details of each item: TODO.md. Mark an item `[x]`
with its merge commit when it lands on `book-implementation-wip`.

States: `[ ]` to do · `[~]` in progress (branch) · `[x]` done.

## 1. Now

- [x] `receive: None | …` (merged 8f69623; question 126 decided (a)): handlers write `None` themselves; `received` worked out from
  `receive`, so `history[1]` is proven in an event's arm (branch `ev-none`). Unblocks
  examples 05, 07, state/counter, the two notebook slow tests, the hover card's thermostat
  test. Then check whether OPEN_QUESTIONS 120 is moot.
- [x] `graph-embedded-gui` (the designer's checkout) on the EventHandler design, with the
  checkout's generator changes ported (branch `embedded-display`).
- [x] Merge, full tiers, deploy, push `ai-slop`: done after every merge (latest 0263a0a8,
  2026-12-01). 18 files deleted on the branch may still be in the designer's checkout.

## 1a. Decided 2026-12-01: components, events, identity, reads (DESIGN_EVENTS §10)

The designer's direction of 2026-12-01 (OPEN_QUESTIONS 133–139; the design page
"Components and Events"). Build in this order; each waits on what it says.

- [~] **f-strings are templates** (137): `f"…"` is `Template { template, values }`, a member
  of `Str`; `t"…"` gone; `Html` its own set, not a `Str`; no field named `value`. Branch
  `fstring-template`: built (elements written `Html: f"<{e.element}…>"`, the lexer and parser
  at parity; IMPLEMENTATION_LOG, "f-strings are templates"). Left: question 139's `[ ]`
  reads (a later branch).
- [x] **Names cleanup** (133 notes, CLAUDE.md): no `type_`-style names (the generator writes
  `r#type`); quoted names always allowed (`"data-row": …`); the HTML library uses
  underscores; `data_*`/`aria_*` as name-pattern rules in `html.graph`. After 137. Built,
  branch `names-cleanup` (IMPLEMENTATION_LOG, "Names cleanup"; DESIGN_TYPES §7): a word of
  the language before a statement's `:` is a name too (`for: "q"`); every codegen target
  byte-identical. Left: a quoted name with a `-` where Rust sees it (refused, "not built
  yet"); the tree-sitter grammar not run through the CLI.
- [~] **One read, the member at a key** (139): `x.name` / `x[k]`; members given by a rule over
  any set of keys (`{ k: BODY for k in S }`); computations as members (`a.plus[b]`,
  `text.replace[{ … }]`); operators as reads (option C: `a * b` is `operators.mul[{ left: a, right: b }]`); no `.value`
  convention. Evaluator first (members keyed by any set, kept per key), then the library
  and programs migrated. After 137. Branch `member-reads`: the evaluator built (rules over
  any set of keys, `x[k]` at any key, `None` for a key no rule is about, sets of keys, each
  rule's members kept per key; book page "Members at a key"; IMPLEMENTATION_LOG). Branch
  `member-reads-2`: a rule that reads itself at keys from Rust is a `fn` that recurses, given
  the set the rule states (`rule_answers.rs`). Branch `operators-c`: the operators as reads,
  one table per operator keyed by both sides, a library adding rules with a path statement
  (`operators.mul: { … }`), which now narrows the name it starts at wherever it is written;
  units, `Money`, `Vec2`, the families and `equal_by_fields` (146) rewritten. Left: the
  library's `(x: { … }).value` reads, and the operators' `impl` for a pair Rust gives whole
  (TODO, "Question 139: what is left").
- [x] **How a rule is written** (143) and **`Recurrence` goes** (144): (d) built (branches
  `rules-d`, `old-forms`); a rule over lists folded over its key's tails in the evaluator; its
  Rust (branch `recurrence-rust`): a loop over the tails of a slice read from Rust, and, read at
  a list that grows as events arrive, one kept value stepped per new member (a struct of its
  own with `INIT` and `step` when its members are structs of numbers). `Monitor`, `Board`,
  `Throttled` and `ExpFilter` are rules; `Recurrence` is gone from the library, the runtime and
  the book. Left: TODO, "Question 144: what is left".
- [ ] **Defaults** (`Defaulted: { default }`, narrowed with `:`; a short operator later):
  components narrowed (`save: btn: { color: "primary" }`) instead of copied, no `is`
  conditions. To write up as its own question (138 on the f-string branch is taken).
- [x] **Handler names and `Init`** (135): `event`/`events`, `state`/`states`; `Init` the first
  event; a bare kind in a pattern (`Init =>`). A mechanical rename across `events.graph`,
  the evaluator, the generator and every program. Built on branch `handler-names`
  (DESIGN_EVENTS 10.3, "Built"): `event: Init | receive` in the library, `states[0]` is
  `state`, a `Recurrence` keeps `history`; programs' own `state` fields are `status`.
- [~] **Components are the element they narrow** (133): no `view`, no `Component` set;
  `inner` for what is inside (not `body`/`children`); well-known HTML attributes at the top
  level, typed by a table generated from the standard; unknown ones in `x_attrs`;
  `htmx.graph` adds its own; bold and italic are elements; no `on…` fields. Built on branch
  `components` (OPEN_QUESTIONS 133, "Settled while building"; DESIGN_EVENTS 10): the table
  generated from the WHATWG index (`cargo graph html-attributes`, checked by a test) and typed
  by rules per element; an event with no `to` goes to the nearest value around where it was
  made that takes it (the browser's and the program's alike), else out to Rust; row keys are
  `key` (page data), not HTML's `id` while `id` is the language's; the host, `graph-patch.js`,
  the generator, the programs, notebooks, the book and the tests moved. Left: TODO,
  "Components (133): what is left".
- [ ] **Identity is the path; no `id`** (136, A and B recommended, C open): kinds narrow
  `Event`/`Kind`; a place used only to make others takes no events; rows at their place;
  moved rows by HTML `id`; `to` stays.
- [x] **The outside world** (140, decided 2026-12-02): every interaction is a request out and a
  stream of events back, ending in success or `Failed` (files: `Opened`/`Chunk`/`Ended`;
  env and args asked for too, as in Haskell); library folds (`whole_text`, `lines`); a file
  held open is a value with an identity, closed when it stops being part of the program;
  a subscription likewise (141): live while part of the running program. Built on branch
  `outside-world` (2026-12-04; names and choices in 165): `FileText`, `FileLines`, `OpenFile`,
  `EnvWatch` in `events.graph`, a held value's `closing`, the hosts' `book::world`; the Rust of
  `FileLines` generated. Left: TODO, "The outside world (140, 141): what is left".
- [x] **Which events a value takes** (134, decided 2026-12-02: option 3): no list; the
  kinds a value's `match event` names are the events it takes, worked out by the compiler.
  `to` stays (`to: counter`, by path); an event with no `to` goes out to Rust (136 C (b)).
  Built on branch `events-by-match` (DESIGN_EVENTS 10.2, "Built"): `receive` gone;
  `graph_compiler::book::takes` finds the arms for the evaluator and the generator alike; a
  bare name that names no kind is `E-EVENT-KIND`; a value that reads its events without
  matching says them as the set of its `events`; a watch is named in its arm; the page's
  watches are its arm `c: in parts`; generated Rust byte-identical.

## 2. Events: what is left of the design (DESIGN_EVENTS.md)

- [~] The page lowered to Rust (a `BrowserPage` → `page.rs`-style code): built on branch
  `page-rust` (2f86683; targets README P1–P5): `events/watching.rs` generated, compared and
  agreeing three ways; a page app from generated Rust served by `graph_html::serve`
  (`crates/graph/examples/watching_page.rs`, `tests/browser/watching.mjs`, 6fcecc4). A keyed
  list of rows on a page: built on `page-2-rows` (README P6–P8): `events/page.rs` generated,
  `crates/graph/examples/page_app.rs` serves generated code (`serve.mjs` 11/11). The page
  program on the evaluator: built on `page-eval` (its three-way test is on).
- [~] Rows made while running: built on `page-rust` (4feaf77; README R1–R4): `events/todos.rs`
  generated (a `BTreeMap<Place, Row>`, `In::TodosRows(k, RowEvent)`), agreeing three ways.
  The board's rows built on `board-rows` (README R7–R10): `events/board.rs` generated (a
  `Recurrence`'s struct kept as its fields, its list the rows in order stepped in place,
  `said[k]` kept in the row it made, proved), agreeing three ways. TodoMVC's: built on
  `todomvc-rust` (README T1–T6): `events/todomvc.rs` rewritten for today's program and generated
  (2.12), agreeing three ways; the card's body a part whose nodes come and go, compared in
  `Diff`'s order. Left (TODO.md): a TodoMVC page app from generated Rust (its elements send by
  handler fields: after every element is an `EventHandler`); the evaluator's stale page for a
  browser that connects when the page's view is a thing.
- [x] Element handlers nested in another struct (`counter → plus`): a bare `id` in a field's
  braces is the thing at that field (book, Identity); generator, evaluator, target
  `events/nested.rs` (branch `ev-rust`, 723dd10). Left: a page whose component holds such
  things sent a stale page to a browser that connects: fixed on `page-2` (a value narrowed
  keeps its place, so the things in it keep their ids). An element's field reading its holder's field (`body: f"{count}"`)
  has its value: `page-rust`, 1a2c579.
- [x] Nested event fields (`target.value`) in `LISTEN`: only the leaves read cross (branch
  `ev-rust`, 723dd10).
- [ ] htmx-demo on the new route.
- [x] The board, rally and watching targets on the design's Rust interface (`In` by path,
  `Outputs`): `events/rally.rs` generated (a cycle of events a run-time queue, H10; dd2ea7a),
  `events/board.rs` (0ef649e; generated on `board-rows`) and `events/watching.rs` (0a99a1c)
  agree with the evaluator (branch `ev-rust`).
- [~] The keep policy (branch `keep-policy`): a thing's past keeps what is read of it; the kept
  program lets go of old rounds; TodoMVC 7.4 → 0.5–1.2 MB a click, 374 → 102 ms (release).
  Branch `page-2`: a plain `for` list on a page is one `Insertion`/`Removal` a member; the
  `Changed`s of one look are one round, and a round works out again only what follows from the
  inputs that grew (thermostat 12 readings 1.77 → 0.40 s, TodoMVC 102 → 87 ms a click); `sent`
  read by nothing is not kept, the log lets go of its events. Branch `page-eval`: inputs kept by
  what is read of them, a copy's unread `sent` its set, an input given before what its thing
  hears is worked out again; TodoMVC 1,000 clicks in 551 MB RSS (heap 61 → 88 MB from 100
  clicks to 1,000) where 430 clicks stopped past 2.5 GB. Branch `kept-copies` (OPEN_QUESTIONS 132 (b)):
  a copy or a meet in the kept program takes the fields it does not change as they are, and the
  event collector follows a finished struct's scopes only where a copy may read them; the two
  counters' page, which held every earlier round through its nodes' scopes, runs 1,000 clicks
  in 143 MB RSS (557 before), +0.03 MB an event. Left (TODO.md): a click's time grows where the
  program walks a whole input. `history` stays the
  walk (measured: not the cost). Was: history memory (TodoMVC ~8 MB a click); `history` in the recursive
  form.
- [x] Evaluator: list slices at positions chosen while running (rates, example 08); `first`
  of a list given while running (`state/viewer`); branch `eval-lists`: built, 08 and
  `state/viewer` lint clean. Their generated Rust (`&xs[a..b]` lent, `.min`/`.max`, a whole
  quotient's `/`): branch `ev-rust`, 9d30d51 (target `slices.rs`).
- [ ] `Changed`'s `old`/`new` narrowed so a page patches a text node, never adds/removes it.
- [x] `cargo graph lint` accepts the 7 examples that run (branch `lint-fixes`, d8d33555,
  8e04fafe: a watcher's `receive` covered by a `Changed` and a `None` arm, a thing leaving `None`
  out refused as at the start, an event's `to` read by the runtime; cargo-graph's WAITING
  empty; `kept_agrees`' TodoMVC on). Left: the TodoMVC and events browser suites, not run there;
  TodoMVC's values asked with no event: `reversed` as the program runs is built (branch
  `eval-gaps`, target `reversed.rs`); they wait now for `id[k]` with a key given while
  running (TODO.md). The book's `state/the-page.md` waits on a member kept by a field it works
  out (TODO.md).

- [ ] (Superseded by §1a, 2026-12-01: question 134 and the names of 135.) Every element is an `EventHandler`, and the event fields renamed (decided 2026-11-30,
  OPEN_QUESTIONS end): `receives` (kinds, written), `event` (`None | receives`, the library's),
  `received`, `sends` (written), `sent`, `history`; the "write the kinds it hears" lint; the
  handler fields (`onclick: Toggle`, …) and the `value: Str` fill-in rule go; every program,
  the library, the runtime, the generator, the hosts, the book and DESIGN_EVENTS moved. After
  `page-2`.

## 3. Cleanups decided 2026-11-28

- [x] Remove `Sound` and `module_rule`; `Checked: { valid_if: true }`; each `type: c` becomes
  `Checked: { valid_if: c }` or `c: true` (DESIGN_TYPES §4–5). Built on branch `types-1`
  (commit e4cee3a).
- [~] The rename pass: every set's name completes "x is …" (TODO.md table). Branch
  `renames`: built: `Debounced`, `Throttled`, `Batched`, `TickRequest`, `Closed`, `Addable`,
  `Subtractable`, `Multipliable`, `Dividable`, `Modular`, `Negatable`, `Equatable` (the
  struct case merged in), `Comparable`, `TiesToEven`, `TiesAwayFromZero`, and the page
  commands `Insertion`, `Removal`, `TextChange`, `AttributeChange`, `ClassAddition`,
  `DelayedRemoval` (html.graph, graph_html's `Command`, the generator, `graph-patch.js`, the
  browser checks); earlier `Memoized`, `Recomputed`, `Memoization` (`build-settings`). Left:
  `FileRead`, `FileWrite` wait for the files' kinds to be in the library (TODO.md).
- [~] "Not known" said nowhere (branch `renames`): the book (the page "Lists not known yet" is
  "Walking a set of lists"), test names, `E-NOT-KNOWN` → `E-MANY-VALUES`, `E-NO-FIELD`'s
  message; a text step on a few texts keeps their answers. Left (TODO.md, "Say "not known"
  nowhere"): the evaluator's not-built messages, test comments, the widenings listed there.
- [~] `export` → `build` (OPEN_QUESTIONS 79, 117, 118): `build.rust` (the representation, and
  the evaluator's Rust primitives where a set is exactly a primitive's), `build.visible`,
  `build.memoize` (`Memoized | Recomputed | LRU`), `build.parallel` on rayon. Branch
  `build-settings`: built (`export` refused with a fix; every program, test and page moved;
  `Memoize`/`Recompute`/`Keeping` renamed; a path through `build` is said about the name;
  `parallel` for walks on rayon, target `parallel.rs`). Branch `build-leftovers`: the table
  of answers (`Memoized`/`LRU`/`Recomputed`, target `answers.rs`), the evaluator's whole
  numbers in `i128` checked against the sized sets' Rust primitives, the parallel threshold,
  filters, tests and sums, `W-FLOAT-ORDER`, `data`/`{:?}` without `build`, `E-SETTING`, the
  tools' settings read as the compiler reads them. Left (TODO.md): `rayon::join` for fields, a
  program's own `at_least`, mutual recursion demand-driven.

- [~] The generator finds library kinds by their spelling (`kind_of.get("TickRequest")`, `Tick`,
  `Changed`, `RunDone`, `Start`, the rate fields, `LIB_SETS`), a CLAUDE.md violation found by the
  rename pass. Branch `gen-identity`: read from the library's own definitions (the rates from
  `EventHandler`'s `rates` and `rate`, the clock's kinds from `Debounced`, `Changed` by its
  literal, sets by their statements; `Start`/`RunDone` were dead and are gone), tested by
  spelling `events.graph` otherwise; the same branch gives an answer that needs itself an
  `Err` (target `answers_itself.rs`). Left (TODO.md): the rate lowering is native (keyed on
  the definitions' shapes), and the runtime's own definitions are found by name in the
  evaluator and the generator alike (OPEN_QUESTIONS 128).

## 4. Types as data (DESIGN_TYPES §2–4)

- [x] `Checked` (shared with §3's `Sound` removal): branch `types-1`, commit e4cee3a.
- [x] `|` reads `either`, `:` reads `both`; fallbacks `Union: { id, any_of }` and
  field-by-field agreement; `Union`'s rule that its other fields are the `either` over the
  alternatives (`Ev.any_of`, `Ev.target`), `Ev.id` the kind's. `types-1` (878a3e8): `Union`
  and `Ev.any_of`; `types-2` (8ec37a8, 20496a2): the rest, question 125 as decided.
- [x] A type's own `both`/`either` for types that write `has`, laws checked on samples
  (`MeetSemilattice`, `JoinSemilattice`, `SetAlgebra`); branch `types-2` (8ec37a8, 20496a2,
  tests ac2c93f).
- [x] Number sets in the prelude: `Span`, `Excluded`, `Within`, `Congruent` with `has`,
  `both`, `either`; `numset.rs` as the tested fast form (`library_tests.rs`, `number_sets`);
  branch `types-2`. `Int8` … `UInt64` are `Int: Within: { … }` (branch `sets-fix`: the Rust
  form of a quotient is sized by the steps Rust runs, not by what is reasoned about while
  compiling; `is_unique`'s failure fixed on `eval-gaps`).

## 5. Programs as data: the parser (DESIGN_TYPES §6–7)

- [x] The prelude's operator tables (`binary`, `prefix`, `postfix`, `surround`, `rank`,
  `symbols`); the Rust parser checked against them (decided 2026-11-25). Branch `op-tables`,
  a076078: the parser climbs by its own copy (`graph_syntax::book::operators`), checked by
  `operators_agree_with_the_parser`.
- [~] Evaluator speed: texts as `String`/`char` with views (decided E), tail steps as loops,
  regex automata stepped a char at a time. Measure lexing 60,000 chars first. Branch
  `text-speed`: built and measured (IMPLEMENTATION_LOG, "Texts as views"; lexing 1,000 chars
  went past 800 MB before, 60,000 now run). Left (TODO.md, "Texts and the evaluator's speed"):
  the evaluator's own cost a struct (60,000 chars is seconds, not well under one). The lexer
  as §7 writes it is built (OPEN_QUESTIONS 127 (a) and 1 (a), branch `parse-graph`). Branch
  `eval-cost-3` (IMPLEMENTATION_LOG, "The evaluator's cost a struct, round 3"): a spread
  `[…, ..xs, …]` worked out once (it was twice at each level: `tooling.graph`'s walks went
  past the budget on 31-line programs), two definitions' disjointness kept, the statements of
  braces shared (`Entry::Statement` an `Rc`), free names found with one table, cheaper work a
  struct; `tool_names` of `order.graph` 6.7 s → 0.3 s, every program of the repository read
  within the budget but `html.graph`, `06_rows` linted (18.5 million steps), lexing 60,000
  chars 3.9 s → 2.9 s, the whole prelude parsed in 26 s (was 32). Branch `eval-gaps-2`
  (IMPLEMENTATION_LOG, "Evaluator gaps, round 2"): `tool_names` of `html.graph` 23 → 15.9
  million steps (a `for`'s pattern set worked out once a walk, a struct set's statement that
  reads nothing of the value kept), so every
  program of the repository reads within the budget; a library text field worked out from an
  empty value is empty (`E-NEVER` naming the name that needed itself, where it was
  `E-UNSUPPORTED`); a name two parts of a `for` make is one name in the tools; `[].sum` is `0`
  (OPEN_QUESTIONS 42); no reserved field names (OPEN_QUESTIONS 129, 131). Branch `lexer-speed`
  (IMPLEMENTATION_LOG, "Lexer speed"): a field kept looked up first, keys compared as spelt,
  the commonest meets and fits decided at once, small numbers and written texts made once,
  `Error` behind a box; lexing 60,000 chars 2.9 → 2.0 s, the whole prelude parsed 22.4 → 19.9 s
  in the same memory. Branch `eval-tail` (IMPLEMENTATION_LOG, "`S: e` in a tail; the prover's
  chains"): a field `value: Nat: match …` is a tail read (`Nat` met at each step), so a count
  down of 100,000 so written runs in as many steps as one without it (4,000 went past the
  budget); a chain whose step is empty (`n: n + 1`) says so at once instead of running until
  the budget; a proof under local facts it never reads is found kept, so the lexer's start
  takes 0.64 G instructions, not 1.08 G (59 → 38 ms). Branch `eval-cost-5`
  (IMPLEMENTATION_LOG, "The evaluator's cost, round 5"): what `page-eval` added taken back, an
  `S: e` tail read one level deeper near the top (`SET_TAIL_DEPTH`), the plain collector's
  table made at its last size; lexing 60,000 chars 28.0 → 27.2 G instructions (2.0 s),
  parsing 10,000 chars 13.75 → 13.15 G, heap 80.4 → 77.3 MB, 30,000 chars 56.3 → 54.0 G, RSS
  402 → 379 MB; interning, one struct for `D: { … }` and twin keys of fresh views weighed, a
  filter of scope names tried, none kept. Left: lexing under a second, the memory a scope
  holds of structs the collector emptied (TODO.md, "Texts and the evaluator's speed"). Branch
  `kept-copies` (IMPLEMENTATION_LOG, "Kept copies"): the event collector's cut made sound by
  copies that take the fields they do not change (OPEN_QUESTIONS 132); lexing and parsing
  unchanged (27.25 and 13.09 G instructions).
- [~] **The evaluator's cost, by design** (branch `eval-speed`, DESIGN_OPTIMIZER §12,
  IMPLEMENTATION_LOG "The evaluator's cost: by design"): measured why it is slow (a step is
  about 2,700 instructions, a use of a definition 21–25 steps, no cliff, memory ∝ work) and
  planned the rewrite of the core step (§12.4: names resolved once, slots, compiled
  expressions, one struct a use, facts by construction, an arena). Built: spreads of known
  lists, the commonest meets and a prefix set's fit decided at once; the prelude's parse 100.1
  → 71.3 M steps, 28.1 → 25.1 s release; a ceiling test in the slow tier. Stage 1 of the
  rewrite built on branch `eval-core-1` (§12.5: names kept once, literal shapes, memo keys of
  two numbers; a rule's owner found once): the prelude's parse 149.8 → 103.5 G instructions,
  lexing −12%, the lints −3 to −6%; ceiling 45 M steps. Stage 3 built on branch `eval-core-2`
  (§12.6: `D: { … }` one struct, twin keys only where found again, facts kept on values and
  lists, proofs under an arm's facts kept, the bookkeeping cut): the prelude's parse −20%
  instructions (9.5 → 7.9 s), lexing −26%, TodoMVC's lint −31% (0.84 → 0.65 s); stage 2
  (closures) not built, as it would not pay. Fewer steps a use on branch `eval-core-3`
  (§12.7: a `match` on a value stops at its arm and keeps its names, declared sets kept where
  written, literal patterns with no step): the prelude's parse 39.3 → 28.0 M steps but only
  −8% instructions (7.9 → 7.3 s), lexing −32% steps, −5%; an arena and the struct check
  measured and not built. A value interpreter beside the set reasoner (§12.8): stages 1 and 2
  built on branch `value-interp` (§12.9: `GRAPH_INTERP=off|on|agree`, agreement on every
  targeted test, the plain cases on the evaluator's own values), lexing −12% but the
  prelude's parse +7%, so off by default; jemalloc in `cargo-graph`, the lints −9 to −11%
  cycles. The frame of slots built on branch `eval-frames` (§12.10: a use a frame, made a
  struct only where one is needed; tail chains a loop, the stack flat; the cause of the parse's
  +7% found and fixed): against the evaluator alone, the prelude's parse −13% instructions
  (7.65 → 6.59 s), lexing −18%, a use of a count down 30,500 → 18,500 instructions, the lints
  −0.5 to −0.6%; every targeted test passes on and in agreement, so `GRAPH_INTERP` is on by
  default. Left: expressions compiled once a layout (names to slots, literals made once,
  operators chosen by their sides' kinds) and stage (c) (f-strings and templates, where the
  parse's field work is still the evaluator's); the targets are 6 to 10 times away (TODO.md,
  "The evaluator's cost: the rewrite of the core step"). On branch `eval-compile` (§12.11):
  operators chosen by their sides' kinds, provided text fields (`join`, templates) in the
  interpreter, the prover's whole numbers without a gcd, unions deduplicated by a table: the
  prelude's parse −4.4% instructions (6.5 s), lexing −5.7%, `html.graph` −20% (99 ms),
  TodoMVC's lint −26% (1.04 s), a use 16,960 instructions. Left: expressions compiled once a
  layout and a cheaper collector. On branch `eval-memory` (§12.12): the lint cost the components rewrite
  added, found (`is_attribute` reading `html_attributes` at a set of keys, narrowed and read
  quadratically; definitions read by name keyed again field by field) and cut, and the
  collector's graph by numbers with young collections: `html.graph` + tiny −38% (165 ms),
  TodoMVC's lint −12% (0.96 s), the prelude's parse −7.4% instructions, −16% cycles (5.3 s,
  peak 507 MB). Left: an included library's definitions checked once, not in every program.
- [~] `syntax.*` in the prelude, `file.program`, places relative to the statement (decided
  D), and a converter from the Rust tree for agreement tests. Built on branch `syntax-data`
  (converter 6ef396c9, forms fb17ccbe, `program` b20ea824): the forms (top-level `Syntax…`,
  DESIGN_TYPES §6 says why), the converter and its agreement on every program of the
  repository and every book block, `SyntaxFile`'s `program`; gathered as `syntax: { Op: ==
  SyntaxOp, … }` (branch `parse-graph`, question 1 (a)). Left: `include` as a file's
  `program` (needs reading a file while compiling as a value).
- [x] `parse.graph`: statements, lexer over `Lexeme.any_of`, descent and precedence climbing,
  recovery, places. Branch `parse-graph`: in the library (`parse: { text, path }`), every
  kind of node but the ones TODO.md lists ("parse.graph: what is left"); messages for the
  common errors, without help or fixes.
- [~] Agreement on every program in the repository and the fixpoint; then the compiler reads
  through `parse.graph` (the Rust parser stays as stage 0, decided G). Branch `parse-graph`:
  `tests/sections/parse_graph.rs`, the fast tier on small programs and the tour, the slow
  tier on every program the converter's test reads (coverage in IMPLEMENTATION_LOG,
  "parse.graph"). Left: the programs it does not read alike yet, the first error compared
  for texts the Rust parser refuses, `// silence:` comments, the fixpoint, speed. Branch
  `parser-speed`: the evaluator lets go of what nothing reads again while it works
  (`collect.rs`), copies and narrowings keep the fields they do not change, list rests are
  views, values are half the size; 10,000 chars of the prelude 4.4 s / 477 MB → 2.7 s / 163 MB,
  60,000 chars now read (29 s, 1.5 GB), `html.graph` read whole and alike; escapes in a hole's
  code, named widths and `r##"…"##` read; coverage 309 of 318, none differ. Branch
  `parser-speed-2`: the whole prelude (31 s, 1.4 GB) and `parse.graph` itself (32 s, 1.4 GB)
  are read, so the fixpoint (`slow::parse_graph_reads_itself`), and the coverage test reads
  every file and asserts none differs; templates of sets make no term (decided 2026-11-30);
  10,000 chars 2.7 s / 163 MB → 1.7 s / 77 MB, lexing 60,000 chars 5.2 s → 4.0 s; specs as
  Rust writes them, `\` at a line's end, `r###"…"###` and `include [ … ]` read. Left: speed
  (lexing is seconds, the prelude 20 s since `lexer-speed`), then the compiler reading through
  `parse.graph` (TODO.md, "parse.graph: what is left").
- [~] Compiling from zero (the designer, 2026-12-02: "even compiling from zero is lightning
  quick"; caching earlier results does not count). Branch `cold-speed` (IMPLEMENTATION_LOG,
  "Compiling from zero"): the library's tree read when the compiler is built (`build.rs` packs
  it, each thread unpacks it at the places it was read), one tree a process (the generator
  read the text again), the Rust parser's symbols worked out once a token, `// silence:`
  looked up only where it can be, and a clean build that compiles graph-compiler and
  graph-codegen once (`smallvec`'s features). `cargo graph lint` of `x: 1 + 2;`: 50.4 → 6.9 ms
  release, 150 → 8.7 ms debug; with `include "html.graph"`: 157 → 113 ms, 293 → 152 ms; a
  `tool_names` agreement program 405 → 267 ms. Left (TODO.md, "Compiling from zero"): the
  lowering of names nothing exports (55 ms with `html.graph`), checking `html.graph` (37 ms),
  the tooling test's outline checked in each program.

## 6. Programs as data: tooling (DESIGN_TYPES §8)

- [x] Names and scopes; diagnostics as values with fixes; `check` per definition; going to a
  definition and to its references (`tooling.graph`, branch `tooling-1`; agreement with the
  compiler's lookup in `tests/sections/tooling.rs`; what is left in TODO.md, "tooling.graph").
- [x] The hover card in graphlang (`tool_hover`), checked against `inspect.rs`'s card and the
  Docs view on the programs `tool_names` finishes (branch `tooling-2`; completion and the
  names of a file too).
- [x] Cancelling a round (decided F): built (branch `cancel-round`, 2026-11-30; DESIGN_TYPES
  §8 records the choices). `5688f64e`: the flag at the budget's step counter, nothing kept
  after it, the event runtime put back; `e83626fa`: the web REPL's requests cancelled by a
  newer one.
- [x] The `graph_lsp` host (stdio, JSON-RPC) and `cargo graph lsp` (branch `tooling-2`):
  diagnostics with fixes, hover, definition, references, completion, document symbols,
  cancelling; the answers' shapes in the language (`crates/graph-lsp/lsp.graph`). Left
  (TODO.md, "The language server"): speed (`tooling.graph`'s), rename, formatting,
  semantic tokens, inlay hints, the host as the `EventHandler` app.
- [x] The tree-sitter grammar and highlights printer (branch `tree-sitter`):
  `editors/tree-sitter-graph/tree_sitter.graph` prints `grammar.js` and
  `queries/highlights.scm` from `operators`, `Lexeme` (read as data where `parse.graph`
  writes it) and `parse_reserved`; `cargo graph tree-sitter [--check]`; every `.graph` file
  the parser reads parses with no error node (DESIGN_TYPES §8 records the choices).
- [x] The web REPL on `tooling.graph` (branch `repl-tooling`): `graph_tool_host` shared with
  `graph_lsp`; definition, uses and the card's name, doc, sets and definition from the queries
  (the compiler's answer where they have none: 19 of 323 words of the examples); the names'
  diagnostics with fixes, a cell's names, completion. Faster than the compiler's path on every
  example (definition 77 → 15 ms on average). Left (TODO, "The web REPL on `tooling.graph`"):
  the cost of a new text's file (0.6 s for TodoMVC), the card's rows (values, the compiler's).
- [x] The hover card redone (branch `hover-card`, DESIGN_TYPES §8, "The hover card"): Fields,
  every field flat as a debugger's watch window shows it (a value that holds itself is
  `Self`, a field nobody narrowed its set, never `?`), and Flow, a column for each step the
  value is narrowed through, read right to left, from `tool_hover`'s `steps` (the compiler's
  where the language has none), checked against the compiler's flow; the language server's
  hover lists the fields flat.
- [ ] The Rust generated from `parse.graph` replaces the evaluated parser.

## 7. The compiler, longer term (DESIGN_OPTIMIZER.md)

- [~] More optimizer passes in graphlang. Branch `optimizer-passes` (DESIGN_OPTIMIZER §10;
  §8's steps 1–3 and 6 as far as a choice per kind of step allows): the keep policy as
  `postlude.kept` (the generated Rust's store for each reader of a growing list, from the
  generator's facts, checked; a walk of a whole input kept whole with `W-KEEPS-ALL`, target
  `events/log_all.rs`) and `postlude.past` (the runtime's copies one step ago); `mode: Debug
  | Release` and `passes: { kept, parallel, inlining }`; warnings from passes (`W-KEEPS-ALL`,
  `W-FLOAT-ORDER` moved into `postlude.parallel`), told by `cargo graph lint`;
  `postlude.inlining` obeyed by `plan()`, `lazy.rs` and `tidy` (in `Debug` every step a getter
  of its own). Every target writes the same Rust left alone. Left: the facts read by the passes
  from the program's steps as data (§8 (5)), then dead fields as a pass and inlining per step;
  the runtime keeping only what readers read of an input.
- [~] An execution strategy for parallel work (rayon), fully controllable from tuning files.
  Built: `build.parallel` on maps, filters, tests of every member and sums, with a threshold
  (`at_least`, `with_min_len`) and `W-FLOAT-ORDER` (branches `build-settings`,
  `build-leftovers`); a program's own threshold and switch (`passes: { parallel: { at_least
  } }`, `parallel: false`, branch `optimizer-passes`); left: independent fields as
  `rayon::join`.
- [x] Folds (DESIGN_OPTIMIZER §7, §11; branch `folds-pass`): a rule that reads its own members
  a few keys back is one loop over that window, in Rust (`fib`: two `u64` locals, target
  `rule_folds.rs`) and in the evaluator (constant memory, no recursion: `fib[1_000_000]` in
  33 MB); `postlude.folds` and `postlude.members` choose from `RuleReads`, `build.memoize`
  said keeps a table. Left (TODO): non-number members, struct keys, runs on events, a count of
  a filter collected before it is counted, a scan kept as its last member.
- [ ] `no_std` with no allocator: anything that allocates can be refined.
- [ ] Rust output written in graphlang from `build`.

## The prelude split into files, and its conveniences (queued 2026-12-02; built, branches `prelude-split` and `conveniences`, 2026-12-03)

The designer: "the prelude should have the conveniences. I think the prelude should be split up
into different categories of stuff now that it's gotten large". Starts after `operators-c` and
`rules-d` merge (both rewrite most of `graphlang.graph`).

- Split `graphlang.graph` (3,010 lines) by its own sections into files `graphlang.graph`
  includes, so the program sees the same names: numbers (numbers and Bools, sets of numbers,
  Rust's floats, literals), sets (checked types, unions, defaults), lists (lists, runs, values
  by key in order, more than one value), text (split, join, format, numeral, templates),
  operators (operator fields, families, the operators' syntax), structs, the program as data
  (statements, expressions, patterns), and the postlude (build settings, mode and passes, the
  keep policy, folds). The packed library (`build.rs`, `graph_syntax::book::packed`), the
  library pages, go-to-definition and the book's prelude page follow the files.
- Conveniences, written in the language as fields of their class, in the 143 (d) form:
  `xs.product`, `xs.distinct` (first appearance kept, in order), `xs.take[n]` / `xs.drop[n]`
  (fewer when short), `xs.count[x]`, `xs.counts` (each value once with how many times, in
  order of first appearance), `text.lines` (as Rust's `lines`), `text.split[by]`,
  `text.trimmed`, and a text to a number that gives `None` when it is no number. A key
  computation passed in (`sorted_by`, `min_by`) waits on how a rule is handed to another as a
  value: an OPEN_QUESTIONS entry.
- Test: the day-1 program (TODO, "Found converting a Rust program by hand") written with them,
  also as a codegen target once its Rust form builds.

**Built (branch `prelude-split`, 2026-12-03).** `graphlang.graph` is one `include [ … ];` of the
library's files, read as one file: `prelude/sets.graph`, `numbers.graph`, `floats.graph`,
`operators.graph`, `lists.graph`, `text.graph`, `structs.graph`, `program.graph`, then
`postlude.graph` (which includes the program, `include ["main.graph", "tuning.graph"] as
main;`, where it reads it), `events.graph`, `parse.graph`, `tooling.graph`. `build.rs` lists
the files from that `include` (`LIBRARY_FILES`, `LIBRARY_SOURCE`), so it is the one list;
places, go-to-definition, the language server's files, the web REPL's cards and the book's
prelude page name each file. Generated Rust is byte-identical. The list members `product`,
`distinct`, `take[n]`, `drop[n]`, `count[x]` and `counts` are written in `Cons` and `Empty`, and
the day-1 program from its numbers gives 84 and 180.

**Built (branch `conveniences`, 2026-12-03).** The three evaluator gaps closed: a rule in
braces is a map that arrives only when nothing decides its value; a statement whose path
begins with a pattern gives members to values that are no struct; a whole number at a key is
the number. With them the text members `lines`, `split[by]`, `trimmed`, `number` and the list
members `sorted_by[key]`, `min_by[key]`, `max_by[key]` (a key rule named first), and the day-1
program from its text (84 and 180). Left: TODO, "The prelude's conveniences: what is left".
