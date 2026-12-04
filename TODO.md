# To do

Work that is decided and waiting to be built. Open design questions go in
`OPEN_QUESTIONS.md`; this file is for what we already know we want.

## Status board (kept current by the coordinator; newest state, 2026-12-03)

Everything being tracked, in one place. Details are in the sections below and in the
OPEN_QUESTIONS entry named. Status: **running** (an agent on a branch), **queued** (next, in
order), **waiting** (on the designer), **decided, not built**, **left over** (known gaps).

### Running
- Nothing running. Deployed 1388a77a (2026-12-04): list fields from `List`'s written definition, None reads,
  the `.value` migration finished, fold Rust, 144's Rust half, 140/141, htmx-demo.

### Queued (in this order)
- **136 A: `#Name:` kinds and `#here`** — the parser, the evaluator, codegen; every `{ id }` kind and
  `X: id;` to `#X:`; the book's Identity page. `id` for values and rows stays until 136 B/C.
- **Build 159, phase 2:** built on branch `lists-entries` (IMPLEMENTATION_LOG "Lists on
  entries"): `List: { len: Nat, self[i: Nat: < len]: _, first: self[0], rest: self[1..], … }`,
  `NonEmpty: List: { len: > 0 }`, `Cons`/`Empty` gone, `rest` a view; questions 163 (a record
  without `List:`) and 164 (`min` of `[]`) taken (a); 161 recorded. Left of the notes below:
  a list is still kept as `V::List`/`V::Gen` beside the record view (`list_as_struct`), so
  `struct_is_list` stays; the other notes stand. Page:
  https://claude.ai/artifact/WgGxP8ETLiRZxer2GE2zPe
  What phase 1 (branch `entries`) found that phase 2 needs:
  - entries are kept as members under names no field has (`["k"]`, `[3]`: `entries.rs`,
    `graph_syntax::book::entry_key`); a list's positions are still `Cons`/`Empty`'s `rest`
    chain, read by `index_held`'s list path. Rebuilt on entries, a list's `xs[i]` goes through
    `read_entry` like any other value, and `struct_is_list` (which decides positions against
    entries in `read_entry`, `walk_order`, `struct_walk`) goes.
  - a walk of a list gives members, of anything else `[key, value]` pairs: `walk_order` splits
    by `struct_is_list`; with lists on entries the split is "keys `0..len`, in order, the
    members alone", which must be said once for both.
  - `same` compares fields only (OPEN_QUESTIONS 161): a list on entries needs its entries
    compared, so 161 has to be settled with it.
  - an entry written by a walk is at a text or a number only; a struct or a tag as the key of
    a walk-written entry is `E-UNSUPPORTED` (`eval_struct_for`). Rules take any key.
  - a walk in a key whose values are sets (`fields[a for a in ["x", "y"]]: Int`) gives each
    field one symbol in `Int` (one member, chosen as the program runs), not the set `Int`, so
    `P: { fields[…]: Int }; P: { x: 1 }` has no value;
    the same was true of `self[…]` before 159. A rule over field names is the way meanwhile.
  - a walk in a key inside braces (`{ src: p, fields[n for n in …]: src.fields[n] }`, and the
    same with `self[…]`) is worked out in the scope around the braces, so its value does not
    see the braces' own fields; `self: f"…"` does (`Group::around`). Not decided whether it
    should; the book's examples read a name from outside.
  - a rule read as a set of maps (`Prices[k: Str]: Int32`, a field `prices: Prices` nobody
    gives) answers `prices["fig"]` with `Int32`, not `Int32 | None`: a rule writes an entry at
    every key of its set, while the Rust a map from Rust lowers to answers `None`. The page's
    "a set of maps is a rule" needs the two told apart; `db[who for [who, name] in [[Str,
    Str]; _]]: name` (the maps a walk of pairs gives) is what the reactive page uses meanwhile.
  - codegen: a struct whose entries reach Rust as fields (a record with `self[…]` entries and
    values from Rust) names its members `["k"]`; only `x_attrs` (page.rs) decodes them so far.
1. **Day-1 polish**: `counts` as pairs (in the migration), a struct pattern matching a text's
   members (waiting), `.keys`/`sorted_by` on pairs.
2. **Identity by path, no `id` (136 A/B)** — after components (which settled lists).
3. ~~**The outside world (140) and subscriptions (141)**~~: built, branch `outside-world` (Done,
   to merge); what is left: "The outside world (140, 141): what is left".
4. ~~**The sensor's Rust**~~: built (branch `recurrence-rust`, with item 5). The generator
   writes the sensor (`events_monitor_against_its_target`, the web sensor's pool) from the
   current program: an event field of a named list set is a pool (`pub type Window = …PoolVec<u16,
   WINDOW_LEN>`, emitted where the set is not visible to Rust), the walk `means` with its struct
   pattern (`!counts.is_empty()`, the sum in a `u32` checked to fit, `.len` and `.f64`), the units
   folded (a struct operand of `-` and `/` is the rule of `operators.sub`/`div` whose key the
   pair fits; exact numbers stay exact until they meet an `F64`), known values written into a
   `format!`'s text, and `now: monitor[means]` a `Monitor` with `INIT` and `step`.
5. ~~**`Recurrence` removal, the Rust half (144)**~~: built (branch `recurrence-rust`;
   IMPLEMENTATION_LOG 2026-12-04, "`Recurrence` goes"). What is left: "Question 144: what is
   left" below.
6. **Watches as named kinds (142)**: recommendation taken, never confirmed by the designer.
7. **`Self` (72)**: decided 2026-11-25, not built.
10. **htmx-demo on the new route** — partly done (branch `htmx-route`, IMPLEMENTATION_LOG
    2026-12-04): the board is a rule over the list of moves read at `rest` (144's form, no
    `Recurrence`), `moved` a rule, no `(name: { … }).value`; the host carries out what the
    program asks of the world (`World`). It still runs on the evaluator's runtime
    (`graph_html::run::Running`): start 0.3 s, an event 0.1–0.3 s in debug, but the start is
    still one `Changed` per part of the page (28, handled in one round; 102.8 (b)). What is left
    for a generated page app (`graph!` + `graph_html::serve`), each a generator gap met by
    `graph!` on `board.graph` (hand-write the board page's target first):
    - a first page whose keyed rows are not empty at the start (`page_first`: "a page whose
      first look is worked out at run time"; the board starts with three rows): send
      `page_html()` at the start;
    - rows kept as a `Vec` in the order of a fold's list (R10) on a page: `page_html` walks them
      as `(&k, row)` pairs (a type error), and no `Insertion`/`Move`/`Removal` is sent when a
      move adds, moves or deletes a row;
    - an element's `send` to a topic (`Up: { to: moves, which: n }`) inlined into the row's arm:
      `which` becomes `row.n` inside a closure over `row` (`position(|row| row.n == row.n)`,
      `retain(|row| row.n != row.n)`), and the row stays borrowed while the rows change;
    - the texts a step changes (`f"{left} of {all}"`) compared with themselves after the step,
      not with their values before it;
    - the board as a rule over lists (its Rust: branch `recurrence-rust`, the test board's
      `arranged`, kept as its fields; the demo's `board_after` keeps `said` too). Its lint builds
      quietly (branch `key-scope`, under a step ceiling in cargo-graph's
      `the_htmx_demo_board_lints_quietly_within_its_steps`);
    - the count of browsers watching: `serve` hands in nothing but the browser's events
      (OPEN_QUESTIONS 166).

### Done, to merge
- **A list given later: the store's steps read from the written work** — branch
  `list-fields-2`: `sum`, `product`, `min`/`max` of a `NonEmpty` list and `is_unique` are their
  written definition's template, read as a `Vec`'s step only where the template's work is that
  step's (`steps.rs`, no name); floats summed from the last member as written (Rust
  `iter().rev().sum()`, the known list's store too), sorted by `partial_cmp`; `xs.rest` as an
  output and `xs.rest.sum` build (target `list_fields.rs`); agreement test over `F64`, `min`,
  `max`, `product`; 130 reopened. IMPLEMENTATION_LOG, 2026-12-04. What is left: "Lists given
  later: the written fields".
- **The fields of a list given later are `List`'s written ones** — branch
  `list-fields-written`: `res_list_field`'s answers by name are gone; `first`, `rest`, `sum`,
  `sorted`, `reversed`, `enumerated`, `pairs`, `is_unique`, … are worked out from `lists.graph`
  over the list as the set it is in (a field reading itself at `rest` found from the list's
  tails); the Rust is the same (the store's steps, an agreement test); `xs.first + 1` is
  `E-MAY-FAIL`, `NonEmpty`'s `first` a member. IMPLEMENTATION_LOG, 2026-12-04. What is left:
  "Lists given later: the written fields".
- **Reads of a value that may be `None`** — branch `none-reads`: the `rest` of a list given later
  is a list (`rest.rest` builds, two keys back in a fold); `said[k].len` and a row given
  `said[k]` are `E-MAY-FAIL`, not `E-NO-FIELD`; a rule's member set written in place has its
  Rust (`Trend`, named for `trend`). IMPLEMENTATION_LOG, 2026-12-04. Found on the way: TODO "No
  silent `None`".
- **A rule's key names its fields; the htmx board lints** — branch `key-scope`: a struct in a
  rule's key names each field whose pattern names nothing, hiding a name outside
  (`moved[{ order, which }]` reads its own `order`, not the prelude's); `board.graph` lints
  quietly under a step ceiling. IMPLEMENTATION_LOG, 2026-12-04.
- **`Recurrence` goes, the Rust half (144; queue items 4 and 5)** — branch `recurrence-rust`: a
  rule over lists read at its rest is a loop over a slice's tails from Rust and one kept value
  (a struct with `INIT` and `step`) on events; `Monitor`, `Board`, `Throttled`, `ExpFilter` are
  rules; `Recurrence` gone; the sensor's Rust generated (both sensor tests un-ignored).
  IMPLEMENTATION_LOG, 2026-12-04.

### Waiting on the designer
- ~~**Kinds and tags (136 A)**~~ decided 2026-12-04 (`#Name:`, `#here`); building. Design page https://claude.ai/artifact/8it4tdLBo1Jfi8cm65CrrR
  (file `tags-design.html`): seven designs on ten examples; recommends (g) tags are data (`Tagged: { tag: Str }`,
  `Event: Tagged`, `Enum` tags each member by its key; one-offs `Quit: { tag: "Quit" }`). 136 B/C parked.
  All decisions: https://claude.ai/artifact/1dLk5LRcEZnPjEbti8Fwna
- **145, a detail to confirm** (branch `key-scope`, 2026-12-04): a struct in a rule's key now always
  names its fields, hiding an outer name of that spelling (`moved[{ order, which }]` reads its own
  `order`, not the prelude's). The book used to say "names its fields when they are new". Match arms
  unchanged. `book/src/for/rules.md` says the new reading.
- **158, printing as operator tables**: proposed by the coordinator, not decided; WIP on branch
  `print-tables` (81c0f78b), on hold.
- **130, reopened** (branch `list-fields-2`): `sum` from the members' `zero` cannot follow from
  `List`'s text while `[]` is one value in every set of lists; (b), an empty list carrying its
  members' set, recommended. Until then it stays by the field's name.
- **160** (an included library's check: (c) recommended), **163** (a record is a list only with
  `List:`), **164** (`min`/`max` of `[]`), **165** (the outside world's names and choices; one
  contradicts 141's "appearing again subscribes again", waiting on 136).
- **161** (library code over any value sees fields only; (a) taken for now) and **162** (`{}` read at
  a key gives `None`; (a) taken for now).
- **160: an included library's check** — every program (today), once and kept per definition
  with the slice a program narrows ((c), recommended), or skipped where unused ((b), weakens strict
  checks). The way to html.graph + tiny under 20 ms.
- **Defaults (`Defaulted: { default }`)**: to write up as a question first.
- **A struct pattern matching a value's members** (`[n for { number: n: UInt32 } in text.lines]`).
- **Names chosen in 152** (the `of` renames) — to confirm.
- **jemalloc in the REPL server** (it is in `cargo graph` by default).

### Decided, recorded, nothing to build
- Laziness: (a) lazy work, strict checks (151 end). Event handlers stay as they are (147 end).
  No silent absence; `or` over `Failure` (147). No field named `of`. No new `.value`.

### Left over (known gaps, no branch yet)
- **graph-html `run::a_click_goes_to_the_nearest_thing_around_the_element_that_takes_it` failed
  once** in the tiers at 1aeccedd (`Running::new` returned an error, run.rs:15); it passed alone and
  in three full runs of graph-html on 8 threads. Watch for it; capture the message if it returns.
- **`kept_agrees`' todos example lost its `page.inner.html` check** (154): compiled again it gives
  `E-UNSUPPORTED` (the keyed list's `format` is a set of lists) once a row's `events` come from what
  it takes; the same gap is ignored in `events_agree::page`.
- **`hovercard.mjs`: two phone checks of a tap on `hall` fail** (seen after 154; not checked against
  the base).
- Errors in the library name a line of the joined text, not the file.
- `x["3"]` read as the number 3 by a rule over numbers; `[-2, 3].counts` does not build.
- The old built-in `trim`, `int`, `f64` beside the written `trimmed`, `number`.
- A chain `a: x[k for p in xs]: Int` read by `parse.graph`, refused by the Rust parser.
- `or`'s Bool rule still works out both sides (`true or x`).
- The tree-sitter grammar is unchecked by its CLI (no CLI on this machine).
- A `Failure` struct among alternatives: the cost of the check on programs with many unions.

## The outside world (140, 141): what is left (branch `outside-world`, 2026-12-04)

- ~~**`FileText`'s Rust: a target to write.**~~ Done (branch `rust-folds`): `events/text.rs`,
  hand-written first; a kept text the arm gives with more after it (`f"{state.text}{c.text}"`)
  is `self.settings_text.push_str(&c.text)` in the arm that adds, and nothing in the others (no
  `format!`, no clone); `events_agree::text` runs the three.
- **Generated Rust** with targets for `FileLines` (`events/lines.rs`) and `FileText`
  (`events/text.rs`). Not yet: `OpenFile` and `EnvWatch` (a held value: its `closing` when a conditional value goes, a diff
  of what was held at the start of the run against what is now), `files.read[…]` written in a
  program's own handler (a rule member giving the request), `env.get`, `args.get`.
- **A value that comes back at the same place** keeps its id and input and asks for nothing
  again (OPEN_QUESTIONS 165 C): waits on 136 (identity by path); meanwhile a program keys the id.
- **The optimizer dropping a subscription nothing reads** (141): not built.
- **A notebook's page** answers what a program asks at its first look, but does not keep those
  answers as handed in: a page started again asks again (fine for its tabs, which do not
  change while it runs).
- ~~**htmx-demo** hands nothing it is sent outside to a world~~ Done (branch `htmx-route`):
  its host carries out each request with `World` and hands the answers back.
- `"a" + "b"` in a handler's arm was said to overflow the stack in `cargo graph lint`; not
  reproduced on `handler-bugs` (2026-12-04) in any of a dozen forms (an arm of `send`, of a
  field read or not, a handler that takes nothing, an answer of `env`, inside a struct sent):
  each is told `E-NO-FIELD` with the help `f"{a}{b}"`. The form is now in the error corpus. If
  it comes back, note the program here.
- A handler that takes nothing (its arms name only `Init` and `_`) never takes its `_` arm, so
  nothing in that arm is checked (`"a" + "b"` there builds). Right by the rule (the arm is
  never taken), but a lint could say the arm is never taken.

## EventHandler: one type for things that handle events (designer, 2026-11-28) — built in the evaluator (branch `he-core`)

- **What a value takes (branch `events-by-match`, OPEN_QUESTIONS 134):** below, `receive` is
  gone: a handler takes the kinds its `match event`s name, or what its `events` says
  (`events: [Click; _]`); a watch is named in an arm (`c: Changed: { watched: too_hot }`). Left:
  an element's `on…` fields map onto it when elements become handlers (components); **a watch
  as a kind of its own** (OPEN_QUESTIONS 142, recommendation (a) taken, not built): today a
  watch's `watched` in an arm is no test (a rule for one field: `matching.rs`, `within_set` and
  `pat_set`; `events::watch_in_pattern`), so two watches in one value need a field of their own
  each; under (a) the program names each watch as a kind (`HotChanged: Changed: { watched: hot }`),
  arms name the kind, the runtime makes each change a value of it, and the rule goes. A branch
  of its own: it changes generated Rust (a variant per watch kind), rewrites every watch (some
  130 places in 38 files, `html.graph`'s page parts one kind told apart by `at`), and wants
  question 136 A (kinds told apart by path) first.
  Done on branch `events-cleanup`: `EventHandler` writes `event: Init | in steps[0..1]`
  (`taken` is gone), and the Runner panel (`/api/flow`) builds for a value whose rows are made
  from the `events` it says (IMPLEMENTATION_LOG, "events-cleanup").
- **Renamed (branch `handler-names`, OPEN_QUESTIONS 135):** below, `received` is now `events`,
  the step's event `event` (of `Init | receive`, `Init` at the start, not `None`), `history[1]`
  `state` and the handler's `history` `states` (from one step ago: `states[0]` is `state`). A
  `Recurrence` keeps `history`. Left: `DESIGN_EVENTS.md` before section 10 still writes the old
  names; the evaluator finds `Init` by its name until question 128's marks are built.

- **Built** (IMPLEMENTATION_LOG, "EventHandler in the evaluator"): `EventHandler` (renamed from
  `HandleEvents`) in `events.graph`: a thing writes `receive` (the kinds it hears) and `send`
  (present only when written); the library keeps `received`, `steps` (what its rate leaves of
  `received`), `sent` and `history`. The runtime narrows `receive` to `steps[0]` at each step
  (`None` before any; a value given its steps by hand the same; a definition checked: the newest
  of its steps or `None`, with what its arms say of lengths known in them). Rates (`quiet`,
  `at_most`, `in_groups_of`) on the handler. `received` narrowed to another list steps over it.
  No `to` goes outside; only `EventHandler`s take events (an `id` is identity: sending to anything
  else is `E-EVENTS-NOT-HANDLER`; an `Entity`, or an address carried as data, is outside).
  `EventMapping`, `EventOnChange`, `Start`/`start`, `runs`/`RunDone` removed. Watching a value is a
  `Changed` with `watched` narrowed in `receive` (designer's last refinement: no `Watcher`): the runtime
  delivers `Changed: { watched, old, new, …the subscription's other fields }` once an event's cascade has
  settled, `old` `None` at the first look. The page (`BrowserPage`) is an `EventHandler` that
  watches each part of its view with `Changed`s and sends a `Patch` per part that changed.
  Elements hear events only when narrowed by `EventHandler` (by the designer; nothing in
  `html.graph`'s `Element` changed).
- **Left:**
  - **`history` is the walk, read a member at a time** (a walk of a range whose members are
    copies of a value is laid out lazily), not the design's recursive form: reading one step back
    is one copy, as the recursive form was meant to give. Two counters, 64 clicks: 20 MB (436 MB
    laid out whole); TodoMVC: 5 todos 398 MB, 40 clicks more 731 MB, its ten checks passing (was
    930 MB at 5 todos and past 2.5 GB within the clicks). The recursive form builds and runs (54
    MB) but a definition checked with its steps the set of every step asks `history` again inside itself and
    `history[1].target < x` is `E-NO-FIELD` (a field of the rest asked again is any value).
    The walk is not the cost (branch `keep-policy`, measured): with a thing's past given, a copy
    one step ago works nothing out of earlier steps, so the recursive form is not needed for
    `history[1]` to cost one copy, and it is left as it is.
  - **The keep policy, built for a thing's past** (branch `keep-policy`, IMPLEMENTATION_LOG): a
    thing's past keeps the fields read of a copy in its history and those that read one, and
    the kept program lets go of old rounds (twins and walks not met for 8 events, list caches of
    lists nothing reaches, no twin followed by the collector). TodoMVC 7.4 → 0.5–1.2 MB a click
    (counted heap, release), 374 → 102 ms; two counters 4.7 → 0.9 MB, 56 → 30 ms; thermostat 12
    readings 1.95 → 1.68 s. **Left:**
    - (Built, branch `page-eval`: inputs kept by what is read of them, a copy's unread
      `sent` its set, an input given before what its thing hears is worked out again, the
      runtime's walk passing over an input's lists; TodoMVC 1,000 clicks run in 551 MB RSS
      (heap 61 → 88 MB) where 430 reached 2.5 GB: IMPLEMENTATION_LOG, page-eval. Left: the clicked row's
      `received` is walked whole each round (the program reads it whole, so it is kept, and
      the time a click takes grows with the clicks: `walk_again` does not reuse a walk inside a
      struct that reads the input); a newest-first input is still copied whole each round
      (`program_at`) and the copy one step ago gets `steps[k..]` copied (`Ev::slice`); twins'
      keys hold a list member by member. The two counters' page grew +0.3 MB an
      event (RSS 85 → 557 MB over 1,000 clicks): each page node kept as data held the scope
      it was made in, and so every earlier round (branch `eval-cost-5`). Built (branch
      `kept-copies`, OPEN_QUESTIONS 132 (b), IMPLEMENTATION_LOG "Kept copies"): a copy or a
      meet in the kept program takes the fields it does not change as they are, and the event
      collector follows a finished struct's scopes only where a copy may work a field out
      again; the counters run 1,000 clicks in 143 MB RSS, heap +0.03 MB an event. Left: a meet
      or a `:` of such a struct that works a field out again in a scope let go of meets
      `E-LET-GO` (none met); TodoMVC's time a click still grows with its rows' `received`.)
    - **Inputs keep every event** (branch `page-2`: built in part). Built: a field read through
      a copy only by its own statement and named nowhere else (the library's `sent`) is not kept
      in a thing's past (`Keep::unread`): a page's `sent`, every `Patch` it sent, was kept as data
      at each step; the kept program's log lets go of each event once its run is over and the
      program's inputs hold it, keeping its line (`App::log`, each field cut to 160 characters).
      Left, measured (`ev_bench`, release): two counters 160 clicks +1.5 MB a click, TodoMVC 125
      events +1.7 MB an event, not flat. What grows is O(events) work kept per round: an input
      grown is copied whole (`program_at`, `items.insert(0, v)`), each copy one step ago holds
      `steps[k..]` copied (`Ev::slice`, `to_vec`), and a twin's key holds every member of a list
      of steps it was given. Next: a list given by the runtime grown at its front without a copy
      and sliced from the front without one (a chunked list kept as `items` and a `tail`); then
      the older members of a thing's `received` that no field reads let go of, kept as the set
      the input takes (no read analysis exists yet: every mention of `received`, `steps` and
      `history` in a thing's literals and outside it must be `.len` or `history[<number>]`, and
      the thing writes no rate).
    - **A round per event in a cascade** (built on `page-2`): the `Changed`s of one look are
      handled in one round (each thing that heard several takes a step for each, its `send` read
      from `history[k]`), and a round works out again only the names that follow from the inputs
      that grew (`vol_follows`; a value of a thing not worked out again keeps its memo and its
      past). Thermostat 12 readings 1.77 → 0.40 s. Left: a cascade with several looks (the
      thermostat's alarm: the status line in the first, the alarm's `li` in the second) is a step
      of the page per look, where the generated Rust compares every part once after the arm.
    - `kept_agrees`' TodoMVC case is still ignored (its events are the earlier `which` ones): an
      agreement test of the kept program on today's TodoMVC is missing (graph-web's ten checks
      pass).
    - ~~`kept_agrees`' TodoMVC case is still ignored~~ Rewritten for today's TodoMVC and on in
      the slow tier (branch `lint-fixes`).
  - `EventHandler` writes its own `history` instead of narrowing `Recurrence`: a narrowing of
    `Recurrence` whose rate is found by walking the value (`[ms for "quiet": ms in h]`) over a topic
    is `E-NEVER` in a definition checked (the copies' slices of a list that is a set of lists).
  - `BrowserPage` lost its condition `(view is Shown): true` (a copy of a page one step ago would
    hold `view` as given and the condition might not hold, `E-NEVER`).
  - Reading a field of a page read from the program compiled again (`App::recompiling`) works its
    whole `history` out (get_field checks every field is not empty): `kept_agrees`' keyed rows read
    `todos.view.html` instead of `page.view.html`.
  - ~~The lint stops on two event examples the runtime runs~~ Done (branch `lint-fixes`): every
    example lints (cargo-graph's `examples.rs` WAITING is empty). Left: the TodoMVC REPL check
    named there no longer overflows (no stack overflow under a 512 KB stack and
    `GRAPH_MAX_MEMORY_MB=800`), but asked with no event, `todomvc.left`, `todomvc.todos` and
    `todomvc.view` were `E-UNSUPPORTED`. Done (branch `eval-gaps`): `reversed` of a list given
    while running is built (`ListOp::Reversed`, Rust `xs.iter().rev()`, target `reversed.rs`),
    every event in `received` has its `place` (the runtime's), and a member of `xs.enumerated`
    is known to be below `xs.len` (the prover bounds a difference inside a longer sum); TodoMVC
    lints and its list, `left` and view are worked out with no event as far as `id[k]` (cargo-graph `todomvc_is_checked_with_no_event`). Left:
    `id[k]` with a key given while running (`Todo: { id: id[n.place], … }`, eval.rs) is not
    built, so `todomvc.left`, `todos`, `added` and the view still stop there with no event (the
    ids `id[k]` makes for the keys of a set: no form for that set yet), and the lint still
    passes over an `E-UNSUPPORTED` field (`check_one_here`) for what is not built.
  - Left by `eval-lists` (IMPLEMENTATION_LOG): (built on `ev-rust`, target `slices.rs`: an
    output that is a part of a list as it is given is lent, `&xs.as_slice()[start..start.max(end)]`
    with `a.min(len)` ends, and a whole quotient is Rust's `/`; a part another step reads is
    still a copy in a cell, `as_slice()[a..b].to_vec()` made into its list type twice); a part whose
    end may be below 0 or not whole is "not built" (its value is none there, as for a written
    end, which needs the prover to see such facts as `ends_with` giving `len >= 1`); top-level
    inputs (`xs: [Int64; _];` at the top of a file) are sets, not symbols, so `xs[a..b]` and
    `xs[a]` there are still not built. `receive`'s tie to `steps` is the evaluator's and the runtime's, not written in
    `events.graph` (OPEN_QUESTIONS 126, decided (a): said in words, the runtime narrows `receive` as a host narrows an input).
  - A `Changed`'s `old` and `new` are `_` in the library, so the page's handler is checked with
    `inside_changes` over any lists (`nodes_of` of `_`); with `new` in the set its `watched` is in,
    a text part like `f"{n} points"` would be one text node, patched, never added or removed.
  - `receive: None` (a thing that only looks at the start) is refused; hosts still find "the
    nearest thing around an element" by its id, not by its being an `EventHandler`
    (graph_html::run, branch `he-rust`). (Built on `page-2`: lines, rows of one kind known by no
    key each holding texts only, as a plain `for` over texts makes them, are one part, and a
    member added or gone is one `Insertion` or `Removal`.) Left: rows known by no key that hold
    elements (`li: { body: [b: { body: x.name }, x.text] }`), and a list of members of several
    kinds whose count changes (`[h1, ..[p for x in xs]]`), are still watched member by member, so
    a member added at the end is not put in (by value nothing tells such a list from a fixed
    one; watching rows that hold things whole would put them in again at each event).
  - The browser events of elements (an element narrowed by `EventHandler` hearing `Change`,
    `KeyDown`; its `state`), the `Host` declaration (a spot is left in `html.graph`), the generated
    Rust (typed `In`, `Outputs`): branch `he-rust`.
- Earlier bullets of this section (in_events/out_events, `HandleEvents`) are superseded by the
  names above.

## Out lists, and callbacks for what goes outside (designer, 2026-11-28; build after ev2-match and ev2-todo)

- Evaluator side built (branch `he-core`): `send`/`sent` on `EventHandler`, an event with no `to`
  goes outside, a `to` inside goes into that thing's `received` in the same run. The callbacks
  (`Outputs`, typed `In`): branch `he-rust`.

- **Out is a computed event list, the mirror of In.** In: a list of events nobody narrows (the
  runtime adds to it). Out: a list of events the program computes, newest first (`out: match
  [history[1].hot, hot] { [false, true] => [TooHot: { to: pager }, ..history[1].out], _ =>
  history[1].out }`); after each run the runtime sends what is new at its front. Which lists are
  inputs and which outputs follows from narrowing alone, no names.
- **An out list only grows at the front**: each run's list is the last run's with zero or more
  events added; dropping or reordering is an error (when compiling where provable, else E-EVENTS
  from `handle`). The keep policy then stores nothing: the new front is sent and forgotten.
- **Where an out event goes:** its `to`; with no `to`, outside (to Rust). Events for things inside
  go into their input in the same run (direct updates in generated Rust); events for outside things
  reach Rust.
- ~~`EventMapping` and `EventOnChange` stay as library shorthand that builds an out list~~ removed
  (designer, same day): `EventHandler` and `Changed` do both.
- **Rust gets outside events through callbacks, never an allocated `Vec`** (no_std): `handle(&mut
  self, e: In, out: &mut impl Outputs)` where the generated `trait Outputs` has one method per
  outside kind (`fn too_hot(&mut self, e: TooHot)`), plus an impl for `FnMut(Out)` for hosts that
  want one enum. Hosts (cargo graph run, the web REPL, graph_html::run, htmx-demo) implement it.

## The Rust side of `EventHandler` (branch `he-rust`, 2026-11-28) — what is left

Built: typed `In` by path, `Outputs` callbacks, `const fn new` and `start`, `Changed` in the
generator, `graph_runtime::host`, `graph_html::BrowserApp` / `serve` / the page script, host
declarations lowered to the trait's impl (IMPLEMENTATION_LOG). Left:

- (Built: the library's `Host`, the browser's in `html.graph`, elements that hear as
  `EventHandler`s, the hosts routing to the nearest one: IMPLEMENTATION_LOG.)
- **Elements as things** (design option D+E) so a page lowers to `targets/events/page.rs`:
  an element that hears is an `EventHandler` (`title_box: input: EventHandler: { id, receive:
  None | (KeyDown: { key: "Enter" }) }`; an `id` alone makes nothing hear), written with its path (`data-at="todos.rows.4.done_box"`), which the page script
  names it by. Today's `html.graph` keeps handlers and watches parts at DOM positions.
- **The generator**: things made while running (`todos.rs`, the board's rows (built,
  `board-rows`), the page's paths), `only` from a narrowed `receive`, two hosts in one program, arms with the same body
  joined (`panel.rs`). (Built on `ev-rust`: nested things, `counter → plus`; nested fields in
  `LISTEN`, `target.value`; a cycle of events as a run-time queue, `rally.rs`.)
- **The evaluator**: a command to a host's thing is outside (handed to the host), not into the
  thing's `received`; then `events_agree`'s knob case runs on it too.
- **The hosts that run the evaluator** (`cargo graph run`, `graph_html::run`, htmx-demo, the
  REPL's page runtime) on the runtime's new API; htmx-demo could instead be a generated page
  app on `graph_html::serve` (what that needs: "htmx-demo on the new route", queued item 10).

## Found closing the generated-Rust gaps of the events design (branch `ev-rust`, 2026-11-28)

- **Built (`page-2`): nested things on a page, a browser that connects was sent a stale page.**
  The cause: a value narrowed (`html_text`'s `markup: { content_type: …, html: Str }`, `plain_element`'s
  `el: { element: Str }`) was a new struct at no place, so the things in it (`room → warmer`)
  were made again with the id of the statement (`room`), whose input is empty: the room's text
  stayed 20°, and the host, finding `{ id: room }` in a part, wrote the room's view where each
  button was. Now the meet of a value at a place of the program's own (a statement no other
  narrows, not the library's) keeps that place (`sets.rs`, `Ev::thing_place`: a copy keeps its
  ids, book "Identity"), and the host finds a thing held in a part by its id as the runtime last
  met it (`BookProgram::thing_named`). Test `page_events::a_browser_that_connects_gets_the_page_
  as_it_is_now_with_things_inside_a_component`.
- **Built (`page-rust`, 1a2c579): an element's field that reads its holder's field, which reads
  the element**
  (`Counter: { plus: button: EventHandler: { id, …, body: f"{count}" }, count:
  plus.received.len }`, page.rs's program) has no value when the definition is checked:
  `Counter.count` reads `plus.received`, and reading a field through `plus` first checks that
  every field of `plus` has one, `body` among them, which reads `count`. The program runs with
  the text in the holder's view (`view: div: { body: [plus, f"{count}"] }`).
- **Built (`page-rust`, 2f86683, `find_sums`; and `find_flips`, a count read only as whether
  it is odd a flipped `bool`): counts read only as their sum are one count**: rally's `hits.count` is
  `left.received.len + right.received.len`, and the generator keeps one `i64` per thing where
  the target keeps the sum (the watching target's temperature the same: two counts read only
  as their difference). Needs the readers of each count known (a pass over what is kept).
- **The page's lowering** (ROADMAP §2): built for pages of texts and attributes
  (`events/watching.rs`, README P1–P5) and for a keyed list of rows on a page (branch
  `page-2-rows`: `events/page.rs` generated, README P6–P8 and R5–R6; rows put in at the end and
  taken out by key, a row's parts at key paths, its elements' addresses with the key; a count
  read only as "above 0" a `bool` set once that drops the row; `crates/graph/examples/page_app.rs`
  is `graph!` on the page program, `serve.mjs` passes on it). Left:
  - ~~the page program on the evaluator~~ Built (branch `page-eval`):
    `events_agree::page::the_three_agree` is on (DESIGN_EVENTS, "Choices taken on branch
    `page-eval`");
  - ~~the board's rows~~ Built (branch `board-rows`, README R7–R10): `events/board.rs`
    generated, agreeing three ways (`events_agree::board`). Left from it: a kept list given
    anew (not a step of the one before), a field of a kept struct read after another is
    written in the same step, `said`'s own `.len` (a count of the members each event adds), a
    list that grows with an input and is read by nothing else (kept whole, not built), rows
    from a kept list on a page (P7's keyed list over a `Vec`), the first rows' words as
    `Cow<'static, str>` (decided against for now);
  - ~~TodoMVC's rows~~ Built (branch `todomvc-rust`, README T1–T6): `events/todomvc.rs`
    rewritten by hand and generated (2.12, then 1.27), agreeing three ways (`events_agree::todomvc`). Left
    from it: a page app of TodoMVC from generated Rust (its elements send by handler fields,
    which `graph_html::serve` does not route: waits for every element being an `EventHandler`);
    a row's own arm keeping only its row for the card's comparison (the map is cloned: the
    card's method reads the rows as they were by key on both sides, so keeping one row needs a
    second form of `was`, the map with one row as it was; not done on branch `todomvc-tight`,
    which kept the target's one form); a choice of more than two in a part whose nodes come and
    go; a text that may be empty among other nodes there. ~~The theme's `data-theme` compared
    though it flips~~ and ~~`todo_html` written with `push_str`s~~: done (branch `todomvc-tight`,
    README T7–T9: the generated card as the target writes it, 1.27);
  - a node after a keyed list (its place depends on the rows); a page part whose text may be
    empty among other nodes (its later siblings' places move); the counter's text compared
    though its arm always changes it.
- **Built (`connect-stale`): the evaluator answered a browser that connects with a page of an
  earlier round when the page's view is a thing** (`page: BrowserPage: { id, view: todomvc }`):
  the page showed what the list itself heard but none of its rows' events. The cause: `Diff`
  reads its `to` as `Shown` (`to: Shown`), and the meet of the list with `Shown` took no place,
  since `Shown` (a statement of an included file that nothing narrows) counted as a value's
  place of its own too, and two places meant none: the meet's rows were made again with ids of
  no place (`_ → added → 0`), whose inputs are empty. Now a statement that writes no `id` gives
  a meet no place (`Ev::thing_place`), so the list met with `Shown` is the list, at its place,
  with its rows. `events_agree`'s TodoMVC and page-of-rows three-way tests compare the page a
  browser that connects is sent with the evaluator's `page.view` after the same events (and the
  whole commands with the generated app's); `sections` test
  `a_page_whose_view_is_a_thing_is_sent_as_it_is_now_to_a_browser_that_connects`.
- ~~**graph-html's `kept_agrees::todomvc_kept_agrees_with_compiling_again`**~~ Rewritten for the
  rows-as-things TodoMVC and on (slow tier, branch `lint-fixes`).

## Rate shaping (designer approved 2026-11-28) — built (branch `ev2-rate`), moved onto `EventHandler` (branch `he-core`)

- Built: `quiet`, `at_most`, `in_groups_of` on `EventMapping` over the library's `Debounced`,
  `Throttled`, `Batched`; `TickRequest`/`Tick` in the clock's library; the hosts (`cargo graph run`,
  the web page and Events pane) carry out `TickRequest`; browser events carry `time_ms`; the
  generator lowers the three to plain state (target `events/search.rs`); the book's
  "Sending" page, `examples/events/08_rate`, DESIGN_EVENTS ("Rates"). IMPLEMENTATION_LOG.
- Left: `Throttled.passed` walks its fold's `history` (each step reads every earlier one
  again in the evaluator: fine for examples, slow for long runs; the cost work on ev2-fix);
  the explainer page (the published artifact) is not updated.

## One evaluator

The parser and one evaluator are the interpreter, the REPL, the JIT and the compiler. It is
partial evaluation: the evaluator works out what it can and leaves the rest as a smaller
program.

| Known when it runs | What it is |
| --- | --- |
| everything | the interpreter and the REPL: an answer |
| the program and the app's config (`App::new`) | the JIT: a program specialised to that config |
| only the program | the compiler: the remainder written out as Rust |

The evaluator already leaves a remainder for inputs that arrive as the program runs: with `topic_filter` given then, the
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
  a lint when a program reads `main` or `postlude`; libraries adding passes (question 47).
  (The `Sound` rule is gone, with no rule in its place: question 111, branch `types-1`.)
- ~~`events.graph` as an `include` of `graphlang.graph` once the library's files are split.~~
  Done (branch `prelude-split`): the root includes every file of the library.
- ~~The postlude's next parts, in DESIGN_OPTIMIZER.md's order: the keep policy as a pass,
  the mode and pass switches, warnings from passes, `LRU`.~~ Built (`LRU` on
  `build-leftovers`; the rest on `optimizer-passes`, DESIGN_OPTIMIZER §10). Left there:
  - the keep policy's facts found in Rust (the generator's lowering of each reader); read by
    the pass itself from the program's steps once they are data (§8 (5));
  - the runtime keeps every event of an input: `postlude.kept`'s choices for the runtime too,
    once the runtime lowers reads as the generator does (with "Inputs keep every event");
  - `W-KEEPS-ALL` is told by `cargo graph lint` (the generator's warnings), not by the REPL or
    the notebook, which do not run the generator;
  - inlining per step, and dead fields as a pass, wait for steps with paths (§8 (5));

## Found while writing the event examples on the new design (ev2-examples, 2026-11-27)

- ~~**A `Recurrence` field worked out from `history[1]`, read where its steps are a set of many,
  overflows the stack**~~ Fixed (branch `ev2-series`, IMPLEMENTATION_LOG "A Recurrence read before
  its steps"): the three repros build and run, `x: front_door.state == Open` waits while
  compiling (`E-MANY-VALUES`) and is `true`/`false` while running, and
  `crates/graph/examples/state/counter.graph` (a `Recurrence` on a page) builds and updates. How
  the set of such a field is found is OPEN_QUESTIONS 120. Left to the examples work:
  `examples/events/03_series` can show the doors' states on its page directly; the tour's step
  10 can count as a `Recurrence` of `Int`s; TodoMVC and the board still wait on their own
  redesign.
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

## Rate shaping on EventMapping (designer approved 2026-11-28; build after the EventMapping rename lands on events-v2)

- Optional fields on `EventMapping`, each written only when wanted (a field not written does not apply):
  `quiet: 300` (debounce: send once the list has been quiet that many ms, with the newest event),
  `at_most: 50` (throttle: at most one per that many ms, by the events' own times; leading edge),
  `in_groups_of: 10` (batch: send once per N events, `events` the group inside `send`).
- The same as library list pieces over `Recurrence` and the clock, which the fields use:
  `Debounced: { list, ms }.settled`, `Throttled: { list, ms }.passed`, `Batched: { list, size }.groups`.
- `Debounced` needs the clock: a one-shot `TickRequest: { id, ms }` in the clock's library (a new `TickRequest` from
  the same sender replaces the old), answered by a `Tick`; hosts (cargo graph run, the web REPL,
  the page host) and the generator support it.
- Build and test in full; update DESIGN_EVENTS.md, the book's events chapter, examples (a debounced
  search box, a throttled pointer trail, batched readings), and the explainer page.

## Found bringing graph-embedded-gui onto `EventHandler` (branch `embedded-display`, 2026-11-28)

- ~~**`E-MATCH` on a watcher's `receive`**~~ Fixed (branch `lint-fixes`): with no event, a
  watcher's `receive` is `None` or a `Changed` whose `watched` and `new` are in the watched value's set
  and `old` in it or `None` (`events.rs`, `heard_kinds`); graph-embedded-gui's watchers write
  `None => None`.
- ~~**`cargo graph run` and an included `export`**~~ Gone with `export` (branch
  `build-settings`): `initial_current.build.visible: true;` is a setting of the included
  name, read the same way by `graph!`, `lint` and `run`.
- **graph-embedded-gui on no_std**: the generated app writes `String`s (`format!`) for the
  readout's `Draw`; a bounded text (the longest `Int32` readout is 14 characters) would let the
  app itself build with no allocator (see "no_std and no allocator").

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

## `build` settings (`export` gone; branch `build-settings`, 2026-11-28; OPEN_QUESTIONS 79, 114–118)

Built: `build.visible`, `build.rust`, `build.memoize` (`Memoized | Recomputed | LRU`),
`build.parallel` (`Parallel | Sequential`) read by the postlude; `export` refused with a fix;
a path through `build` said about the name (any name: struct, set, library, included file);
the run/`graph!`/lint mismatch on an included name's `export` gone. Branch `build-leftovers`
(2026-11-30): the table of answers (`postlude.answers`: `Memoized` a `HashMap`, `LRU`
graph-std's `Lru`, `Recomputed` none; target `answers.rs`), a struct that asks for its own
answers written demand-driven; the evaluator's whole numbers in Rust's `i128` with
`sized_ints` checking the sized sets against Rust's checked operations; `parallel` with a
threshold (`at_least`, `with_min_len`, `short`), filters, `all` and sums on rayon,
`W-FLOAT-ORDER`; `data` and `{:?}` leave out `build`, and `E-SETTING` for a `build` that is
not a struct of the postlude's `settings`; the tools' text reader follows narrowings and
copies. Left:

- **Independent fields as `rayon::join`**: not clear in the demand-driven struct. Two outputs
  that do not read each other are worked out by their getters, each when read; working them
  out at once needs a reader that asks for both (`to_outputs`) and cells two threads may fill
  (`OnceLock`, which makes every such struct pay for `Sync`). Worth it only past a size the
  pass can see, which it cannot for a struct's fields; left until a profile asks for it.
- **A struct that asks for answers of two definitions that ask for each other** (mutual
  recursion), or one whose work reads a value from around it (a captured value), or whose
  givens are not numbers or Bools: still settled (`graph_pass`, `TemplateMemo` keyed by
  hashes), not demand-driven with typed tables (`answerable` in the generator).
- ~~**A definition that asks for its own answer with the same givens**~~ (done on branch
  `gen-identity`): a template whose asks are not seen to end (`asks_end`: no sized whole given
  less at every ask, or more at every ask) marks the givens it works on and an ask of givens
  marked is `Err(Trap)` (target `answers_itself.rs`). Left: (1) it is built only where every
  output that reads the template is its answer at the struct's inputs (`asking_answer`); an
  output that reads such an answer inside other work, or a struct output holding one, makes
  the struct settled as before (`TemplateMemo` traps there too); (2) the evaluator does not
  see an ask come back to givens it is working on: `(hops: { at: 1 }).value` stops at its
  20 000 000 steps (`E-TOO-BIG`, seconds) where it should say the value needs itself
  (`E-NEVER`), as its `Busy` does for a name; (3) the generated work writes `at as i32 == 0`
  and a `match` on `checked_add` where the target writes `at == 0` and `unwrap_or(0)`, as
  every template's work does.
- ~~**The `at_least` of the parallel pass** is the postlude's (64)~~ Done (branch
  `optimizer-passes`): `passes: { parallel: { at_least: n } }` in main, and `parallel: false`.
- **Reading a setting in the language**: `App.build.memoize` reads `App`'s own braces only;
  a path setting is seen through `BookProgram::settings` (tests, tools), not as a field. A
  REPL command (`:settings App`) could show it.
- **`Bool` as `bool` in the evaluator**: it already is one tag of two, compared by identity;
  `sized_ints` checks `and`, `or`, `not` and `==` against Rust's `bool`.

## State and events (design: `DESIGN_EVENTS.md`, "Events In, Events Out")

**he-core (2026-11-28):** TodoMVC and the board are on `EventHandler`; TodoMVC's graph-web slow
checks pass but for the three longest, past the memory cap (the `history` cost, under
"EventHandler" above). **ev2-todo (2026-11-28, stopped part-way):** TodoMVC is on the new design (rows are things
keyed by place; IMPLEMENTATION_LOG). Left: a page's memory grows with its runs (each
`EventOnChange`'s `seen.history` made whole each run; the recursive `Recurrence` fixes the
cost but breaks 8 `events` checks), so `todomvc.mjs` stops after ~13 events; `kept_agrees`'
TodoMVC case and cargo-graph's `WAITING` entry for todomvc (both done, branch `lint-fixes`); the board and the three
earlier-design targets; the rest of the slow tier's 22 (listed in the log entry).

**The new design in the evaluator** (2026-11-27, branch `nd-runtime`): the library
(`events.graph`: `Event`, `Address`, `EventMapping`, `Recurrence`, `runs`/`RunDone`, `EventOnChange`,
`start`/`Start`, `files`, `clock`, `browser`) and the runtime (`graph_compiler::book::events`,
`book/inputs.rs`): inputs (a list of events nothing narrows on a thing the program makes) and
topics (one made at a statement) given every event sent to them, newest first, with its
`place`; `EventMapping`s answering in the design's order; `RunDone` after each run that went inside;
`Start`; replies; the limit; a `Recurrence` one step ago as it was then; a thing with two inputs
addressed by the list (OPEN_QUESTIONS 102). The kept program (`vol.rs`) and the oracle
(`App::recompiling`) agree on every case. `html.graph`'s page is a thing with an input and
`EventMapping`s, its parts watched by `EventOnChange`s. Left:

- **The pieces renamed** (designer, 2026-11-27/28; branch `ev2-names`): `On` is
  `EventMapping` (`each`, `event: each[0]`, `send`), `Series` is `Recurrence`, `When` and
  `Watch` are one `EventOnChange` (`value`, `send`, with `old` and `new`). `was` and `becomes`
  on `EventOnChange` are built (question 95 decided for the set, OPEN_QUESTIONS 121). Left: the
  generator's lowering of `EventOnChange`'s nested `seen` (a `Recurrence` with its own id) and
  of `event` was changed without running the agreement tests (the designer asked this branch
  to skip the test suites): the coordinator's run after the merge is the check. The example
  files `02_on` and `03_series` keep their names (other tests and the web's list name them).
- ~~**The keep policy** (DESIGN_EVENTS section 5, "What is kept")~~ Built: the generator's
  forms (branch `ev-rust`), then the choices as the postlude's `kept` and `past`, with
  `W-KEEPS-ALL` and a walk of a whole input kept whole (branch `optimizer-passes`,
  DESIGN_OPTIMIZER §10). The runtime still keeps every event of an input.
- **The generator** (`crates/graph-codegen/src/app.rs`) still lowers the earlier pieces
  (`Receiver`, `Sender`, `Machine`, a global log): its event targets' tests are ignored
  ("waits for the new design's lowering") until it lowers inputs, `EventMapping` and `Recurrence` against
  the new targets (`crates/graph-codegen/tests/targets/events/README.md`).
- **The hosts** are on the new design (2026-11-27, branch `ev2-hosts`): `graph_html::run`,
  `cargo graph run`, `htmx-demo` (its board a rule over the list of moves since `htmx-route`), the web
  REPL's pages and its Events pane. **The examples** (`examples/events`,
  `crates/graph/examples/state`, the web examples, TodoMVC) **and the book's other chapters**
  (the sensor, Copying, Taking apart) still write the earlier pieces: their tests are ignored
  with "waits for the examples" (`kept_agrees.rs`'s TodoMVC and state examples, graph-web's
  `todomvc.rs`, the REPL's runner forms, the browser suites `event_examples`, `todomvc`, the
  TodoMVC parts of `application` and `pages`).
- **A page's start costs an event per part** (`htmx-demo`: 28 s to start in a debug build,
  7 s a click, then; 2026-12-04: 0.3 s to start and 0.1–0.3 s an event, the 28 first looks
  handled in one round by `look_many`, but still one `Changed` each): each watch on a part
  looks first with `old: None`, one event each into the page. A piece of `html.graph`'s own whose first look sends
  nothing (OPEN_QUESTIONS 102.8 (b)) was tried and is past the evaluator's budget as a
  definition (its `same` over values that are sets of many); the htmx-demo tests are in the slow tier.
- **The hosts** (the web REPL, `htmx-demo`, `cargo graph run`) still run the earlier pieces
  in places: their tests on events are ignored with a note. The examples and the book moved
  (ev2-examples) but for **TodoMVC** (`crates/graph-web/examples/todomvc.notebook`) and **the
  board** (`crates/htmx-demo/src/board.graph`), whose lists of todos are `Machine`s: as a
  `Recurrence` on a page they meet the overflow under "Found while writing the event examples",
  and both are mostly typing and clicks, whose events are being redesigned. The web's browser
  suite of the event examples (`crates/graph-web/tests/browser/event_examples.mjs`) still
  opens the six earlier notebooks by their ids and looks for the page in the last cell's
  frame: the page is now in the Application tab, and the ids are `ev-inputs` … `ev-thermostat`.
- **`history` deeper than one step of a value that reads the world** (`history[2]` of a
  `When`) is the copy as written, worked out now (OPEN_QUESTIONS 102.2).
- **The design's `Recurrence`** (recursive `history`) does not build as a definition; the library
  writes it with a `for` (OPEN_QUESTIONS 102.3).
- **Done (ev2-hosts): the page on the new runtime.** Reading the page after the first `Patch`
  (`E-NO-FIELD … repr`: the library's `List` was worked out again each round, because a
  name made inside its braces, `i` of `for i in 0..len`, was counted as a mention of the
  element `i`; `vol.rs` now counts the names a statement may read, `strict::stmt_free_names`);
  the keyed list's watch (a hook written in a view has an `at` nothing gives, and a handler
  a `value` the browser fills: `plain_node` holds a hook with no place yet, `at: []`, and a
  handler as its kind alone); the kept program's agreement on case 11 (the same cause).
- **Done (ev2-cost): the keyed list on the page within budget.** The cause was not `esc`
  itself but what the kept program counted as changing each round: `split_from`'s `{ start }`
  (`start: ^start`, its own field) was read as the topic `start`, so `split`, `replace`, `esc`,
  `Html` and every element were worked out again each round, and an `esc` key held the round's
  `replace` (IMPLEMENTATION_LOG, ev2-cost). The keyed list, `kept_agrees`' page and todos
  cases and `events_6_rows_of_their_own` run (before the merge of the renamed pieces, below).
- **Done (ev2-fix): the renamed pieces' regressions.** A page's `EventOnChange`s update
  again (case 11, `run`'s three, the keyed list, the kept-agrees cases, the state chapter);
  cargo-graph's layout, `run` and the event targets pass (IMPLEMENTATION_LOG, ev2-fix).
- **A `Recurrence`'s cost each round** (largely fixed, branch `keep-policy`: the copy one step
  ago is given its past, by place, before anything reads it, and `history[0]` is the value; see
  "The keep policy, built for a thing's past"). Was: `history[1]` still needs the whole `history`, each
  copy checked to have a value. Steps a request now grow slowly (thermostat: 31 000 at the
  start, 123 000 after 12 readings, where it was 1.4 million), but the kept program's memory
  still grows with the readings: about 1.2 GB after 12 readings in a debug build. The walk
  made again while values wait (ev2-fix) adds to it: one walk alone reached 490 MB after 16
  readings, but that walk gives the page's parts no past. *Next:* why the structs kept grow
  each round (`GRAPH_BUDGET_REPORT`: 50 000 → 180 000 over 12 readings); the evaluator's
  cost of a list member known to have a value (a copy of a value with a value, given other
  steps), or the design's recursive `history` (OPEN_QUESTIONS 102.3). `event_examples.mjs`'
  "reads 31°" waits on it.
- **`event_examples.mjs`**: `ev-on`'s check now follows the example (one `Ding` a press);
  `ev-series` showed an id with `{m.new}` (an id has no `display`: now `{m.new:?}`), and its
  page updates. The browser checks were not run on ev2-fix. `htmx-demo`'s slow tests not run (run and passing on `htmx-route`, 2026-12-04).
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
  `adc`), the kinds only the program sends itself (written only as a piece's `send`: the
  page's watches, a topic its pieces fill) listed apart under "sent inside the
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
  value that is a set of many, seen through an open struct set, may have more fields); a name read beside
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

- **A struct that holds a new one like it without end** (`Money` with `doubled: m + m`) is
  not refused: the check of a definition walks each literal once, and reading `doubled`
  lazily ends. The prelude's `Sound` rule used to make `[a: Money, b: Money]` work out every
  field of `m`, which met the cycle; with `Sound` gone (branch `types-1`) the test
  `a_value_that_holds_a_new_one_like_it_without_end_is_refused` is ignored. The book's "a
  name that mentions itself holds what can be built in finitely many steps" needs the check
  to follow a field whose value is a new struct of the same literals (it ends for
  `countdown`, not for `doubled`), within the budget.

- **A list that contains itself is not refused** (found 2026-11-27): `xs: [..xs, 1];` builds, and
  the REPL answers `xs.len, where xs: [..xs, 1]`; no list is one longer than itself, so it should
  be `E-NEVER` (book: Sets and self, "What can go wrong").

- `.sum` of a list that may be empty should be 0. Today it is refused.
- Lists have no `.last`.
- `[.._, v]` is not built for lists whose length is known only as the program runs.
- `for` over a set that can be listed (`A | B`): the book allows it, but the compiler gives
  `E-NOT-LIST`.
- A set used as the pattern for a walked name (`for (topics): list in events`) is not built.

- **Rename library sets so each completes "x is …"** — done on branch `renames` (2026-11-28,
  IMPLEMENTATION_LOG "The rename pass"), but for the files' `Read`/`Write`: they are not in
  the library. Each program that reads a file writes `Read: { id, path: Str }` (and
  `ReadCompleted`, `ReadFailed`) itself, and the hosts (`cargo graph run`'s `run.rs`, the
  notebook's `live.rs`, `graph/examples/state.rs`) answer a sent `Read` for `files` by its
  spelling. When the files' kinds move into `events.graph`, name them `FileRead`/`FileWrite`
  there and in the hosts. `PartialEq` and the struct case merged as
  `Equatable: Number | Str | Bool | Id | List | { eq: Operator }`; `EqualByFields` no longer
  narrows it (a list is a struct, `Cons`/`Empty`, so `Equatable: { eq: … }` kept list
  alternatives: `P: EqualByFields: { a: Int32 }` then failed with `E-NAME` in `data`), and
  its `eq` answering a Bool is not asked
  (`{ value: match … { … => x == y, _ => never } } is { value: Bool }` is undecided, below).
  The table, kept for the record (the designer, 2026-11-28; the book's Style page, "Names of
  sets"). Rename in the library, the evaluator and generator where a name is read, the
  runtime JS (`graph-patch.js`, `live.js`) where a command's name crosses, the book, the
  examples and notebooks (`cargo graph program`), OPEN_QUESTIONS and DESIGN_*:

  | Now | New | Why |
  |---|---|---|
  | ~~`Memoize`, `Recompute`, `Keeping`~~ (done, `build-settings`) | `Memoized`, `Recomputed`, `Memoization` | verbs; a gerund |
  | `Debounce`, `Throttle`, `Batch` (events.graph) | `Debounced`, `Throttled`, `Batched` | verbs; each is its list, debounced / throttled / in groups: `(Debounced: { list, ms }).settled` |
  | `After` (asks the clock for a `Tick`) | `TickRequest` | a preposition |
  | `Only` | `Closed` | "s is Closed": it has no other fields |
  | `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` (operator families) | `Addable`, `Subtractable`, `Multipliable`, `Dividable`, `Modular`, `Negatable` | verbs (Rust's trait names); `Modular` for `%` since "-able" has no word there |
  | `PartialEq` | `Equatable` (today's `Equatable`, the struct case of the same set, merges into it; `EqualByFields` narrows it) | a Rust abbreviation |
  | `PartialOrd` | `Comparable` | a Rust abbreviation; `cmp` may answer `Unordered` |
  | `ToEven`, `AwayFromZero` (rounding) | `TiesToEven`, `TiesAwayFromZero` | prepositions; IEEE 754's own names |
  | `Insert`, `Remove`, `SetText`, `SetAttribute`, `AddClass`, `RemoveAfter` (html.graph commands) | `Insertion`, `Removal`, `TextChange`, `AttributeChange`, `ClassAddition`, `DelayedRemoval` | verbs; a command is a noun ("c is Removal"); `Move`, `FadeOut`, `Patch` already read as nouns |
  | files `Read`, `Write` (named in events.graph's comments, if built) | `FileRead`, `FileWrite` | verbs |

  Kept: nouns (`Int32`, `Ring`, `Element`, `Union`, `EventHandler`, `Diff`, `Hook`,
  `Template`, `Recurrence`, `Tick`, the algebraic structures), adjectives and participles
  (`Keyed`, `Shown`, `Missing`, `Connected`, `Stateful`, `Same`, `Less`, `Greater`,
  `NotUnique`), and DOM event kinds, whose names are the spec's (`Click`, `Submit`,
  `KeyDown`). Sets added later follow the same rule.

- **Say "not known" nowhere** (designer, 2026-11-28; CLAUDE.md "Everything boils down to
  sets"). Done on branch `renames`: the book, test names, `E-NOT-KNOWN` → `E-MANY-VALUES`,
  `E-NO-FIELD`'s message, and a text step on a few texts (IMPLEMENTATION_LOG "The rename
  pass"). Left:
  - ~~The evaluator's not-built messages~~ said in terms of sets (branch `text-speed`,
    586feb89; the last three, a range's start, a float's `.holds` and `E-EVENTS-UNKNOWN`, now
    `E-EVENTS-MANY-VALUES`, on branch `eval-gaps`). Left: code comments (about 180, `grep -rn "not known" crates/*/src`), test
    comments and `#[ignore = …]` reasons (`grep -rn "not known" crates/*/tests`).
  - The evaluator's own names: `V::Res` is documented "a value not known when compiling",
    `index_unknown`, `not_known_to_name`, `opfields::Kind::Unknown`, view's `unknown`, the
    REPL's "the steps the value follows from what is not known yet".
  - ~~**Widenings**~~ Done (branch `eval-gaps`, tests in `sections`): a value that is `Bool`
    where it has one (`_ => never` elsewhere) is in `Bool` (`number_operators is { eq: { left:
    _, right: _, value: Bool } }` is `true`); the run-time fit of a struct or list given while
    running reads each field and member in the set the value's set says (`res_part`); `len` of a
    text keeps the lengths its set allows (`f"<{s}>".len` is `>= 2`, `(Str: != "").len` `>= 1`,
    a regex's fewest to most characters); `upper`, `lower`, `trim` of a text in a regex are in
    the regex of what they give (`textsets.rs`: exact for `upper` and for `trim` where the ends
    are white space; `lower` maps `Σ` to `σ` or `ς`, a little wider; a class of more than 2^14
    characters is not mapped, and its step is in `Str`). Left: a text's lengths are a range
    (`(ab)+` has only even ones); `Equatable`'s struct case still says `{ eq: Operator }`.
    - A list of a map's names walks as `[r"[A-Z]{3}"; _]` already (checked; `maps.rs`'s
      `V::Res(ps[0], Any)` for the key inside the template is not what is seen).
- **`tests/browser/events.mjs` fails at its first check** ("the page on events is shown in the
  Application tab", then a 30 s wait for `#count`), on book-implementation-wip (71dfbdb6) as on
  `renames`: its notebook program is on the earlier design (`Counter: Component: { steps:
  [Clicked; _], … }`, no `EventHandler`), so no page is found to show. Move it to the
  `EventHandler` design (as `examples/events/06_rows`), then check its `TextChange` and
  `Insertion` counts.
- ~~**The generator reads library names by their spelling**~~ (done on branch
  `gen-identity`): the rates are read from `EventHandler`'s `rates` and `rate` (`RateDef`),
  each lowered by what its definition holds (`RateShape`: the request and answer kinds of
  `Debounced`, the field `Throttled`'s fold reads); `Changed` is the kind made with its
  literal; `LIB_SETS` is `library_sets` (the language's `Number`, `Str`, `Id` and the
  statements that write a set); `Start`, `RunDone`, `start`, `runs` and the looks were dead
  (the library has none of them) and are gone. `events.graph`'s `Debounced` says what it
  hears (`received: [Tick; _]`). Test: `events::tests::a_library_spelt_otherwise_gives_the_same_app`.
  Left: (1) the rate lowering is still native, keyed on the definitions' shapes: writing it
  from `Debounced`/`Throttled`/`Batched` as written needs the generator to see that
  `newest_before` over a list of ticks keeps one waiting event, and that `Batched`'s slices
  are a buffer (the Rust would be the same; the work is the optimizer's); (2) the runtime's
  own definitions (`EventHandler`, `Changed`, `Recurrence`, `Entity`, `Host`, `BrowserPage`,
  `None`) are found by their literals, found by name in the evaluator and the generator
  alike: OPEN_QUESTIONS 128 (recommended: a mark on the definition, as Rust's lang items);
  (3) the handler's protocol fields (`receive`, `received`, `send`, `steps`, `rate`, `rates`,
  `sent`, `history`; `Changed`'s `watched`, `old`, `new`; `to`) and the page's element names
  (`page.rs`) are still spelt, as are the native `format` and `same` (`lit_format`,
  `lit_same`, a separate CLAUDE.md item); `lit_map` (`EventMapping`) finds nothing, as the
  library no longer has it, and the code it guards is dead.

- ~~**The hover card's running-program test**~~ (done on branch `ev-none`):
  `graph-web inspect::a_running_event_program_now` runs on `ev-thermostat` (07), with
  `SetTarget` and `Reading`, now that 07's static check passes.

## Programs as data: what is left (branch `syntax-data`, 2026-11-28)

- ~~A field holding a union of structs is read as one struct of their fields~~ Settled by
  OPEN_QUESTIONS 1 (a) (branch `parse-graph`): a field written `F: U` holds some member of
  `U`; `F: == U` holds the union itself, read as that union (`F.any_of` its alternatives), so
  the forms are gathered as `syntax: { Op: == SyntaxOp, … }` (test
  `the_forms_gathered_as_syntax`).
- **A bare `id` in a field's braces is each value's own** (`m: { A: { id } }; (m.A: { x: 1 }).id`
  is the value's, not `m → A`'s): a kind written in a struct has no id of its own to tell its
  values by. Decide whether that is the meaning (the book's Identity page says "the thing at
  that field") or a kind needs a way to say its id.
- **`include` as reading a file, parsing it and taking `.program`:** needs a value of the
  language for a file's text read while compiling (the host's `Files` policy); `parse`
  written in the language is built (`parse.graph`, below).
- **`.program` of a file with `include` or `extern` items** (unsupported now), and of
  statements that arrive while the program runs (links the evaluator: pay for what you use).
- **`.program`'s messages** point at the places the data says, in a text of its own (spans
  made from a text with a token at each place): an error inside such a program cannot quote
  its text. Give `program_of` the file's text when the data was made from one.
- **`include "f.graph" as m` with a pattern naming `m` in the file** (`match x { m => … }`)
  reads the including struct's name: `E-PATTERN-NEVER` "`m` here is read: it is this file's
  `m`" (found with the tour's `06_match.graph`; the tests name the include `included_`).

## Cancelling a round: what is left (branch `cancel-round`, 2026-11-30)

Built (DESIGN_TYPES §8, decided F; IMPLEMENTATION_LOG, "cancel-round"): `Cancel`, checked at
the step counter; nothing kept after it; the event runtime put back as it was; the web
REPL's requests cancelled by a newer one, the page ignoring "content modified". Left:

- **A host that hands the cancelled event in again.** `App` puts itself back, so a cancelled
  event is as if it had not gone in; the language server (`graph_lsp`, ROADMAP §6) is to
  keep its events and hand the cancelled one in with the newer. Nothing does yet: the web
  REPL's pages on events (`/api/page_event`) are not cancelled (each click is an event of the
  run, never dropped).
- **A spent budget keeps its error.** `E-TOO-BIG` is still kept as a field's answer
  (`Slot::Failed`) in a program asked again (the REPL's): the next request meets it at once
  instead of trying with its own budget. The same rule as a cancel (`Ev::keeps` false once
  `spent`) would fix it; not done here since tests may lean on the error being met again.
- **Cut tests of pages.** The cut tests run six programs of the events chapter and a plain
  program; `graph-html`'s pages (`kept_agrees`, TodoMVC) are not cut. A slow-tier test that
  cuts each click of TodoMVC at many step counts would cover `html.graph`'s walks and
  diffs.
- **A run is still a whole compile.** A newer edit now starts at once, but each run of the
  notebook compiles every cell again (no kept program across edits): the newest answer comes
  a run's time after the last keystroke. The web REPL's editor questions are on
  `tooling.graph` now (branch `repl-tooling`); the run's values are the compiler's.
- **The runner and the Rust panes** (`/api/runner`, `/api/rust`, `/api/rust_for`) are not
  in a lane: a newer edit does not stop a cargo build or a lowering under way.

## parse.graph: what is left (branch `parse-graph`, 2026-11-30)

`parse.graph` (in the library, DESIGN_TYPES §7) reads statements, operators by their ranks,
lists, braces, walks, matches, texts with holes, `include` and `extern` as the Rust parser
does (`tests/sections/parse_graph.rs`; coverage in IMPLEMENTATION_LOG, "parse.graph"). Left:

- **`// silence:` comments** (`SyntaxFile.silences`): not read; the agreement test compares
  statements, the file's doc and errors only.
- **Error messages and places:** a statement that cannot be read gives an `E-SYNTAX` with a
  message in most of the Rust parser's words, but no `help`, `because` or `fixes`, and the
  Rust parser's habits (`->`, `export`'s message with the `build` setting to write, `E-ID-KEY`
  for a bare `id` in a walk, a reserved word's hint in each place) only in part. Not compared
  yet: the Rust parser stops at the first error, `parse.graph` goes on; compare the first.
- **A statement that cannot be read is left out:** keep its name (a `SyntaxUnparsed` right
  side) so that tooling still knows it is defined.
- **Texts with holes:** `text`/`with` deeper inside a hole than its whole value (the Rust
  parser writes each with one `^` more) are not read yet. (An escape in a hole's code and a
  width or precision written with a name, `{x:>w$}`, are read since branch `parser-speed`; a
  spec as Rust writes it, `{x: >5}` as `{:>5}` and `{x:}` as `{}`, and a `\` at a line's end,
  in a text with holes and in a plain text, since branch `parser-speed-2`.)
- **Not lexed:** block comments (`/* */`), raw texts with more than three `#`s (`LexemeRaw` is
  a regex, and a regex cannot count `#`s: each count is an alternative of its own, written up
  to three since branch `parser-speed-2`; Rust allows 255), `r#name`, byte texts, a number
  with an exponent or written in another base (the Rust parser refuses them; `parse.graph`
  reads `0x1F` as `0` and a suffix).
- **Speed and memory** (IMPLEMENTATION_LOG, "The parser's speed and memory" and its round
  2): since branch `parser-speed-2` the whole prelude (123,000 chars) is read in 31 s and
  1.4 GB, `parse.graph` itself in 32 s and 1.4 GB (the fixpoint, `slow::parse_graph_reads_itself`),
  `html.graph` in 21 s and 0.9 GB; 60,000 chars of the prelude in 16 s and 0.7 GB. What is
  left is per value: a struct narrowed with its definition where it says more than the value
  (a token, each node) is a new struct of both sides' pieces, worked out again; what a scope
  still holds stays alive, emptied by the collector (the steps a token's braces were written
  in); about 40 structs a token, allocation a third of the time. To try: a struct's state as a
  small enum, not a `Slot`; reusing the scope a field's statements are worked out in
  (`field_statements` pushes one for each field); the parser writing `SyntaxPos: { … }`
  where it makes a place; the token list built by appending (`[..^toks, t]` copies it).
- **An unclosed bracket** makes the rest of the file one statement (the `;`s after it are
  inside the bracket); the Rust tokenizer refuses the whole text. Cut a statement also where
  a line starts a new `name:` at the top, or say where the bracket opens.
- **`p: (parse: { … })` as a name of a user's program** is checked as any value: works since
  `as_pattern_expr`; a user file that defines a parser of its own (recursive descent over a
  list of structs) is checked definition by definition with each given its set, which costs
  more the more alternatives the sets the givens are in have (`SyntaxExpr`'s 25). The
  coinductive cuts in `fits`/`disjoint` (sets.rs) keep that finite; measure before relying
  on it.

## tooling.graph: what is left (branch `tooling-1`, 2026-12-01)

`tooling.graph` (in the library, DESIGN_TYPES §8) has names and scopes, diagnostics from the
text, `tool_check` per definition, definition and references (`tests/sections/tooling.rs`;
coverage and speed in IMPLEMENTATION_LOG, "tooling.graph"). Left:

- **Speed.** Done on branch `eval-cost-3` (IMPLEMENTATION_LOG, "The evaluator's cost a
  struct, round 3"): a spread was worked out twice at each level of the walk, and two
  definitions' disjointness worked out each time; every program of the repository now reads
  within the budget (44 alike, 1,875 names; `order.graph` 6.7 s → 0.3 s) but `html.graph`
  (23 million steps of 20). Branch `eval-gaps-2`: `html.graph` in 15.9 million steps (a
  `for`'s pattern set worked out once a walk, what a struct set says of a field kept where it
  reads nothing of the value asked; a long list keyed by its address once met again gave 13.4
  but held 286 MB more parsing the prelude, and was taken out; IMPLEMENTATION_LOG,
  "Evaluator gaps, round 2"). What is left there is a scan of a file's top scope (about 200
  names) for each name read that is not in an inner one (`tool_in_frame`, a `for` over a
  list), and a `ToolContext` made for each scope entered (its definition's statements worked
  out again for each, `at: SyntaxPos` and the like); the library's outline
  takes about 4 s in release (most of it the data written as text and parsed, about 4 MB) and
  a host should keep it as a value.
- (Done, branch `eval-gaps-2`: a name two parts of one `for` make is one name with both
  places, in the compiler's definition finder and in `tool_names`; `units.graph` in `AGREE`.)
- **Fields of a value the text cannot name:** braces on the right of `x: { … }` where `x` is
  a field, a pattern's name or a member walked see `x`'s fields in the compiler (it knows the
  value); `tool_names` gives them none. The same for `..x` with `x` not a name of a file.
- **A field's places** are those of the braces that write it (and of the left of the `:`
  they are on the right of); the compiler's are those of the value it was working out. The
  agreement test asks the text's to be among the compiler's.
- **Multi-statement fields in braces** (`{ b: { x }, b: { y: x } }`) share one scope in the
  compiler's pieces; `tool_names` gives each braces its own (a top-level name's pieces do
  share).
- **Diagnostics from the text not built yet:** `W-UNUSED` (a field added with `:` nothing
  reads), `W-PATTERN-READS`, `W-COPY-HIDES`, `W-RANGE-MEMBER`'s own `E-NAME` help (`[e..]`); a
  `^name` with nothing hidden gives no fix.
- **`W-PATTERN-NEW-NAME`** says the near name tests by its text (`id`, a bound, a union, …),
  where the compiler asks its value: a name defined as another name (`Size: Int32`) is not
  taken as a set.
- **`tool_check`** reads `program_errors`, which cannot work out a file that includes another
  or names a Rust item (`program_of`'s own limit); a definition's check reads the whole of each
  name it reads, not the fields it reads.
- **Not built (ROADMAP §6):** rename, semantic tokens, inlay hints, formatting (a printer in
  the language). The REPL on `tooling.graph` is begun (branch `repl-tooling`, below). Built on `tooling-2`: the hover card,
  completion, the names of a file, the `graph_lsp` host (below).
- **The hover card's definition** is the text as written (comments and a `,` before a closing
  bracket left out), where the compiler writes its tree when the text's chars differ from
  the tree's: the two can differ in how a numeral or a text is written. A printer of the tree
  in the language (formatting) settles it. A name of the library has no definition on its
  card (the outline holds no text).
- **The hover card (branches `hover-card`, `hover-card-2`) — what is left.** Done on
  `hover-card-2` (DESIGN_TYPES §8): short forms (`{..}`, `[3 items]`, a caret to open), a
  set of texts as the texts it is (`f"<div>{Str}…"`, never a regex), lengths `Int64: >= 0`,
  `List` for a list not at hand, the steps nearest first (`hall`, `Thermostat`, `Component`,
  `Html`, `EventHandler`), and a running page's card on the program the page runs (the
  `E-EVENTS` after the Inputs pane gave values: the topic `alarms`, given `[]`, was a list
  and no address). The Flow view is now a struct per step laid out as the merged tree the
  steps are, with every line (branch `flow-graph`, DESIGN_TYPES §8, "Flow: a struct per
  step"). Left: (1) a nested struct's fields have no `said` (only the value's own fields have
  a flow), so a nested row of the value has no lines. (2) A set of structs not
  named by one definition reads `None | {..} | {..}` (`hall.receive`, whose statement says
  `None | SetTarget | Reading`): naming a struct set by the definition it narrows, with the
  fields a library adds, would read better. (3) The Inputs pane offers a page on events'
  topics (`alarms`) as inputs, and the values it gives them are not the page's (the page runs
  on the program as typed): what `given` may hold of a page on events is the question.
  (4) The Flow view's head of a step writes `from` after its name, so a name its braces copy
  shows on the head (`big: sq: {` for `big: { ..sq, … }`), not as a `..sq,` row: the step
  would need its copies apart from its chain (an outline's `ToolEntry.from` mixes them).
  (5) Events 7's steps are about 1300 px wide: on a 1040 px screen, or a phone, they scroll
  sideways (or fit, small); capping a step's rows nearer 34 characters, or letting a long
  row wrap, would narrow it.
- **Completion** offers no names of the scopes inside braces or patterns (the walk keeps no
  scope at a position), and after a `.` only the fields of a name of a file (`k.`), not of a
  field or a longer path (`k.room.`).

## The language server, `graph_lsp` (branch `tooling-2`, 2026-12-01) — what is left

Built: `crates/graph-lsp` (`cargo graph lsp`, the `graph-lsp` binary): JSON-RPC over stdio,
diagnostics on open and change with their fixes as quick fixes, hover, definition,
references, completion, document symbols, positions in UTF-16 (or `utf-32`), cancelling
(DESIGN_TYPES §8, "Choices taken while building `tooling-2`"). Tested by a scripted session
(`crates/graph-lsp/tests/session.rs`). Left:

- **Speed** is `tooling.graph`'s (above). (Done, branch `repl-tooling`: a file's names are a
  field of the `ToolFile` the host keeps, so a request about a text asked before reads them;
  the host is `graph_tool_host`, shared with the web REPL.) Before that, every request worked
  `tool_names` of the document out again, even about the same text: a `ToolFile` holds the outline (`outside`, a long list),
  so a struct given it has no twin key and nothing is shared between requests (the index as
  a name of the program, not a value given, is the fix TODO "Speed" names). Measured
  (debug test binary, `session.rs`'s `timing`): `03_structs` (2 KB) diagnostics 1.3 s, hover
  0.7 s, definition 0.3 s; `08_operators` (1.5 KB) diagnostics past the 20,000,000 steps
  (`tool_checks`), hover 8.6 s, definition 4.4 s; the kept program 0.6 s (the outline read
  back), the outline worked out once about 10 s, then kept on disk.
- **Only the document asked about.** A file's `include`s are not read: their names are
  not seen there (`program_errors`' limit too). The library's files are the outline's.
- **The `EventHandler` app** (`lsp.graph` with `Opened`, `Edited`, `Asked` in, as §8 plans):
  the host asks one query a request of a kept program; the app's rounds would keep each
  document as a handler's state.
- **Memory:** the kept program keeps every value it was asked; it is made again after 200
  edits.
- Not answered: rename, formatting, semantic tokens, inlay hints, signature help,
  workspace symbols, incremental text sync (the whole text is sent on each change).

## The web REPL on `tooling.graph` (branch `repl-tooling`, 2026-12-01) — what is left

Built (DESIGN_TYPES §8, "Choices taken while building `repl-tooling`"; IMPLEMENTATION_LOG,
"repl-tooling"): `graph_tool_host` shared with the language server; a definition, its uses and
the card's name, doc, sets and definition as written from `tooling.graph`, the compiler's
answer where the tools have none; the names' diagnostics with their fixes, the names of each
cell and completion (`/api/diagnostics`, `/api/symbols`, `/api/complete_at`). Left:

- **Making the file of a new text costs `tool_names`**: 12–50 ms for the tour, 120–320 ms for
  the programs on events, 640 ms for TodoMVC's notebook (release, `tool_speed`, "edited diag";
  1.8 million steps, spread over the evaluator's work of a struct). So a definition or a card
  asked before the page's after-run questions made it takes the Rust path (`E-NOT-MADE`), and
  `/api/diagnostics` holds the session's lock that long after each run (a hover then waits).
  Each edit works the whole file's names out again: a per-statement `tool_item` kept across
  texts needs its context (`ToolContext`, holding the file's entries and the outline, long
  lists) to be a key, which a struct given a long list is not (the address key was tried and
  taken out twice: TODO, "tooling.graph: what is left").
- **The first question of a worker** makes the tools' program (about 0.3 s in release: the
  library and the outline read back, `diagnostics` 270–880 ms the first time). A worker is made
  again after 120 s of processor time; the server could have a new worker make the program
  before a question needs it.
- **What the tools do not answer** (the compiler does, `answered_by: "compiler"`; 19 of 323
  words of the examples): a field of a kind (`xs.len`, `t.trim`, `f64`), a field of a field
  (`k.room.w`), a field of a pattern's or a field's name (`x.value` of an arm's `x`), the
  names braces see of a value the text cannot name. The card's rows (the value at a level)
  are the compiler's by design.
- **The compiler's definition finder takes a name read in a pattern for a new name**:
  `30 is Adult` beside `Adult: Int: >= 18`, `match 7 { n => n * 2 }` beside `n: 4`
  (`graph_compiler::book::definition`, `Finder`; `uses_at` then leaves those places out of the
  uses). The book (Taking apart, `W-PATTERN-READS`) and the evaluator read the name, as the
  tools do (`tests/all/tools.rs` leaves the `is` places out of the agreement;
  `definition::shadowing_and_caret` records the arm).
- **The Docs pane's outline** (`/api/outline`) stays the compiler's (groups, operators, the
  fields of a kind: readings of values). `tool_symbols` gives a cell's names and the names
  not built yet.
- **Diagnostics are the text's only** (`tool_diagnostics`); `tool_checks` (each definition's
  check) is not asked: the run says what stops a cell, and the checks of an events program pass
  the budget (TODO, "The language server").
- **A worker's session lock**: the questions of a session are answered one at a time, and a
  session's jobs may go to another warm worker when its own is busy, which has not read the
  text (the Rust path then).

## The tree-sitter grammar (branch `tree-sitter`, 2026-12-01) — what is left

Built: `editors/tree-sitter-graph/tree_sitter.graph` prints `grammar.js` and
`queries/highlights.scm` (`cargo graph tree-sitter`, checked up to date by a test); with the
CLI (`TREE_SITTER=…`, `slow::tree_sitter_reads_what_the_parser_reads`) every `.graph` file
the parser reads parses with no error node and the highlight tests pass (DESIGN_TYPES §8).
Left:

- **Lenient where the parser is not:** `"\q"`, `1e5`, the reserved words no rule writes
  (`if`, `then`, … read as names: tree-sitter reserves only tokens of the grammar), a section
  (`% 2`) outside a comparison, `\"…\"` outside a hole. Stricter in one place: `match`
  as a name (`match: 3;`) is an error here.
- **A regex's text comes from data**: the host hands in `parse.graph`'s statements (the Rust
  parser's tree). When `f"{x:?}"` of a regex set is built (the text it is written with), the
  printer can read `Lexeme.any_of` as values and the host hands in nothing.
- **The printer's own pieces** (not in a table): the shapes of statements, braces, lists,
  `match`, `for`, `include`, `extern`, the pieces of a text with holes, the node names
  (`ts_lexeme_nodes`) and the highlight captures. When the parser's forms become data
  (`syntax.Expr.any_of` with their shapes), these can be printed from them too.
- **Not committed:** the generated parser (`src/`); no editor package (Neovim's
  `parser_config`, Helix's `languages.toml`) yet; no injections or locals queries; the
  book's ```graph blocks are not in the corpus the slow test parses.
- (Done, branch `eval-gaps-2`: the three `E-UNSUPPORTED`s were fields that need themselves,
  `text` inside `(join: { … })` being `join`'s own; they are `E-NEVER` now, naming the name,
  and the printer's `replace`s in fields of their own were the right form. DESIGN_TYPES §7.)

## Compiling from zero: what is left (branch `cold-speed`, 2026-12-02)

Built (IMPLEMENTATION_LOG, "Compiling from zero"): the library's tree read when the compiler
is built (`build.rs`, `graph_syntax::book::packed`), one tree a process, a cheaper Rust parser
and `// silence:` lookup, one copy of the compiler in a clean build. `cargo graph lint` of a
one-line program: 50 → 7 ms release, 150 → 9 ms debug. Left:

- **Lowering what nothing exports** (55 ms of a program that includes `html.graph`, release):
  `Lower::run` analyses every name of the program and of the files it includes and makes each
  a Rust item, then the generator writes only what is exported and what that needs. Lowering
  only that would need what an export needs before lowering (now found from the lowered
  items), and the warnings lowering gives (`W-FLOAT-ORDER`, from the postlude's `parallel`
  pass, asked of every struct) would then be given only for what is written: a change of what
  `lint` says, for the designer.
- **Checking an included file's names** (37 ms for `html.graph`): every `Html`'s `html` text is
  worked out to see that it has one (`format`, `html_part` 950 times). The evaluator's cost;
  checked once per process for a file that checks clean (`CHECKED`), not across processes.
- **The tooling agreement's outline** (`tests/sections/tooling.rs`): each program the test
  builds holds the library's outline as a 507 KB literal narrowed to `[ToolEntry; _]`: 24% of
  a program's time is reading it, 58% checking its 605 entries. The language server keeps one
  program with the outline instead; the test could do the same (`eval_expr` a program each),
  which is a change of what the test builds, not of the evaluator.
- **The packed tree's places**: a span's byte offset counts the literal's `r#"`, and a hole's
  code is a part of the library's text rather than a text of its own (the same lines,
  columns and text). Nothing reads either; a test that compared byte offsets of the library's
  places would see them.
- **The rest of a cold compile** (tiny, release, 6.9 ms): unpacking the library 2–3 ms (half
  of it allocating the tree), the process and the evaluator's tables the rest.

## The evaluator's cost: the rewrite of the core step (branch `eval-speed`, 2026-12-02)

Measured and designed in DESIGN_OPTIMIZER §12: a step costs about 2,700 instructions and a use
of a definition about 21–25 steps; the targets (the prelude's parse under 1 s and 100 MB,
`include "html.graph"` under 20 ms, TodoMVC's lint under 100 ms) need both cut, which no local
fix does. Built on `eval-speed`: spreads of known lists, meets with `_`, scalar sets, `List`
and `[Str; _]` decided at once, prefix sets against one text (the prelude's parse 100.1 → 71.3
M steps, 28.1 → 25.1 s release). Left, in §12.4's order:

1. ~~Shapes and slots~~: built on branch `eval-core-1` (DESIGN_OPTIMIZER §12.5): names kept
   once (`Sym`), literal shapes, memo keys of two numbers, scopes looked through by number;
   the prelude's parse −14% instructions (−31% with a rule's owner found once), lexing −12%,
   the lints −3 to −6%. Not built (§12.5 says why): a slot vector by a struct's own slots,
   names resolved to (depth, slot) where written.
2. Expressions compiled to closures once a literal is used (G), falling back to `eval` where a
   value is a set of many. Not built on branch `eval-core-2` (DESIGN_OPTIMIZER §12.6): after
   stage 3 `eval_inner` and `eval` are about 7% of the prelude's parse; it does not pay until
   the work around a step is far smaller.
3. ~~One struct a use, facts by construction, checks and twins where they decide, the plain
   way's bookkeeping~~: built as far as it measured as a win on branch `eval-core-2`
   (DESIGN_OPTIMIZER §12.6): `D: { … }` one struct, twin keys sampled by definition, a value
   made with a set's pieces in it, a list's facts kept on it, proofs under an arm's facts kept,
   the bookkeeping cut; the prelude's parse −20% instructions, lexing −26%, TodoMVC's lint
   −31%, `html.graph` −5%. ~~Left of it~~, built on branch `eval-core-3` (DESIGN_OPTIMIZER
   §12.7): a `match` on a value stops at the arm it takes and keeps its names, a use's declared
   sets kept where they are written, literal patterns and `_` with no step: the steps a use
   takes 20.5 → 14.1 (lexing), 27.4 → 19.1 (the parse); the prelude's parse −29% steps but
   only −8% instructions. The struct check only where it decides: measured, nothing to save
   (every field it works out is read by the use).
4. ~~An arena per request and known structs that let go of their scopes (I), numbers in `i64`
   outside an `Rc` (H)~~: measured on branch `eval-core-3`, not built (DESIGN_OPTIMIZER §12.7):
   another allocator saves 7–9% of cycles (an arena no more), the collector already leaves the
   scopes of settled structs out, small numbers are shared already. A faster allocator for
   the binaries (a `#[global_allocator]` in `cargo-graph` and the tests) is the designer's
   choice of a dependency.
5. **A value interpreter beside the set reasoner** (DESIGN_OPTIMIZER §12.8): a definition
   compiled once to a frame of slots, a use a frame, declared sets tested once per (set,
   value), falling back to `eval` on anything that is not a known value, agreeing with it on
   every test. The only change measured or estimated that reaches the parse's target (a use
   57,000 instructions now, a few hundred to 2,000 so); staged (a)–(d) there. For the lints,
   `html.graph` checked once and kept, as the library is.
   *Stages 1 and 2 built on branch `value-interp`* (§12.9, `interp.rs`): the switch
   (`GRAPH_INTERP=off|on|agree`, off by default), agreement runs (every targeted test agrees),
   and the plain cases on the evaluator's own values (a use still a `StructV` with its memo,
   scopes, twin and check). Lexing −12%, a use of the count down −22%, but the prelude's
   parse +7%: off by default. Left: the frame of slots itself (a use as a vector, names
   resolved to slots where written, a `StructV` made only where a value leaves the frame) and
   stage (c) (f-strings, templates, the operators' tables), where the parse's field work is;
   both checked with this branch's agreement mode. `html.graph` checked once and kept: not
   built (what would be kept is run-time state, not the build's: §12.9).
   *The frame of slots built on branch `eval-frames`* (§12.10): a use a frame (`UseFrame`, a
   `StructV` only where one is needed), tail chains a loop (stack flat: a count down of 100,000
   131 MB, was 459), frames let go of in a loop and with their evaluator, the parse's +7%
   found (`fast_given` worked out the operator tables at each `operators.Fixity`). Against
   the evaluator alone: the parse −13%, lexing −18%, a use 30,500 → 18,500 instructions, the
   lints −0.5 to −0.6%: **on by default**. Declared sets once per (set, value): not built
   further (a scalar's is decided at once already; a struct's meet is a new value by design).
   Left, toward the targets (6 to 10 times away): expressions compiled once a layout (a name
   a slot, a literal made once, an operator chosen by its sides' kinds: an `+ 1` is 1,700
   instructions), stage (c) (f-strings, templates: `join`'s `text` and `Template`'s fields are
   the parse's largest field counts, all the evaluator's), and the ceiling test lowered as the
   steps fall (they fell 1.4% here: left at 9 M a file).
   *Operators, provided fields and the lints' arithmetic on branch `eval-compile`* (§12.11): an
   operator on two known values of one kind chosen by their kinds (`ivals_op`: a use 18,450 →
   16,960 instructions), structs with a provided text field (`join`'s `text`, a template's,
   `split`'s `parts`) worked out by the interpreter (the parse −2.6%, lexing −3.4%), the
   prover's whole numbers added and multiplied without `num-rational`'s gcd (quadratic in the
   bits of a sized set's bound: TodoMVC's lint −18% and −5% more), a union's repeated values
   dropped by a table (`html.graph` −5%). Against the branch's start: the parse −4.4%
   instructions (6.55 → 6.52 s; its cycles are memory's), lexing −5.7%, `html.graph` −20%
   (114 → 99 ms), TodoMVC −26% (1.30 → 1.04 s). Measured, not kept: slots inside the frame,
   the twin key's name checks by a table. Left: expressions compiled once a layout (a use is
   still two dozen general steps, none above a tenth), a cheaper collector (an eighth of the
   parse), and for the lints the set reasoner's general work, flat in every profile.
   *The lints after components, and the collector, on branch `eval-memory`* (§12.12): what
   `components` cost found by taking parts of `html.graph` out (the attribute rules 2%;
   `is_attribute`'s `html_attributes[known]` at the set of every name a chain of ~180 choices,
   narrowed and read quadratically; a definition read by its name worked out its every field
   again for each copy's twin key). Built: a choice narrowed asks each side once, a choice's
   alternatives not asked again for failures, choice names looked for only under their
   conditions, a definition's own fields found to be values once, the collector's graph by
   numbers, young collections (three in four), the generator's trace switch read once.
   `html.graph` −38%, TodoMVC −12%, the parse −7.4% instructions and −16% cycles. Left: the
   check of an included library's every definition in every program (two thirds of
   `html.graph`'s cost: kept once, or a design question), `is_attribute` as a rule over the
   field's name (for `no-value`), and for the parse what §12.11 says.
6. ~~A faster allocator for the binaries~~: jemalloc in `cargo-graph` (feature `jemalloc`, on by
   default), the lints −9 to −11% cycles (§12.9). Not in `graph-web` (its limits read resident
   memory): the designer's choice.

Each stage lowers the ceiling of `parse_graph::slow::parse_graph_reads_the_prelude_within_its_cost`
(a file at a time since the prelude was split: 9 M steps a file since branch `eval-core-3`,
the largest file taking 7.6 M).

## Texts and the evaluator's speed (branch `text-speed`, 2026-11-28) — what is left

Built: texts as Rust `str` with `chars` as views, the six text structs as Rust's `str`
(decided E, `texts.rs`), tail steps as a loop (`tail_chain`), regex prefixes stepped on one
automaton. Measured in IMPLEMENTATION_LOG ("Texts as views"). Left:

- **Lexing 60,000 chars is seconds, not well under one** (2.0 s since branch `lexer-speed`,
  from 2.9 s on `eval-cost-3`, 4.0 s on `parser-speed-2` and 5.2 s before; the whole prelude
  parsed in 19.9 s). What is left is spread over every part of a field's work: a short token
  is about 24 structs and 90 fields, 1.6 million instructions; no part is above 7% of the
  time, a third of the cycles the system's allocator and `memcmp` (IMPLEMENTATION_LOG, "Lexer
  speed", which says how to profile with call graphs on this machine). Done: shared fields
  sets, keys and names, fast-hashed tables (`parser-speed-2`); a definition met with braces
  not copied first, one look along a memo for a field's keys, a struct's braces scope made
  once for its fields, every table on `FxHasher` (`eval-cost-3`); a field kept looked up
  first, keys compared as spelt and shared through small tables, the commonest meets and fits
  decided at once, small whole numbers and written texts made once, `Error` behind a box
  (`lexer-speed`). Branch `eval-cost-5` (IMPLEMENTATION_LOG, "The evaluator's cost, round
  5"): lexing 60,000 chars 28.0 → 27.2 G instructions, still 2.0 s. Weighed there: names looked
  up through a filter of each scope's names first (tried, no gain: the name lookups are not
  where the time goes, as `lexer-speed`'s two tries found); interning field names (not built:
  what it would make pointer comparisons is what the filter skipped; it touches
  `graph-syntax`'s `ast::Name` and every `BTreeSet<String>`); one struct for `D: { … }` (not
  built: making and letting go of the braces' struct is under 2% of lexing, against every
  pre-check of `meet_inner` to be shown not to apply); no twin key for a struct given a view
  made just now (not built: in lexing every key is new, 39,000 at 10,000 chars, none met
  again, but a view's key is its address and nothing tells a view made just now from one
  `list_views` kept). A short token's time, each sample given to the nearest of the
  evaluator's own functions: `field_statements`, `twin`, `eval_inner`, `field_begin` 8% each,
  `lookup_held` 6.5%, `meet_inner` 6%, the collector 4%, the rest under 4% each; 16,000
  instructions a field. Left: a faster allocator for the binaries (not the macro's, which runs
  in rustc); fewer fields a step (each `longest_in` step is 11 fields over 5 structs: the
  braces' 4 given fields, `join`'s 3 and the template's 3).
- (Done, branch `eval-tail`: a field written `S: e` is a tail read, `S` met with each
  step's value (`TailSet`); a count down of 100,000 with `Nat:` takes as many steps as without;
  a step whose given field is empty (`n: n + 1`) is read as a deeper read reads it, at once;
  the structs of a chain are needed with the checks around them in progress. The prover's
  chains at the lexer's start: a proof under local facts it never reads is the one kept with
  none (`facts_apart_from`), 1.08 → 0.64 G instructions. IMPLEMENTATION_LOG, "`S: e` in a
  tail; the prover's chains".)
- (Done, branch `eval-cost-5`: an `S: e` tail is read one level deeper while the evaluator is
  less than 256 levels deep, the loop past that, `SET_TAIL_DEPTH`; parsing 10,000 chars 13.52 →
  13.16 G instructions, 30,000 chars 55.5 → 54.1 G, lexing 27.50 → 27.27 G. Was:)
  **A `S: e` tail costs parsing a little** (branch `eval-tail`; the same after `eval-tail-fix`): parsing 10,000 chars of the
  prelude takes 13.25 → 13.46 G instructions (+1.6%; 30,000 chars +1.2%) and holds 0.5 MB more
  (80.3 of 79.9 MB; 1.6 MB at 30,000 chars), lexing none: the loop needs each struct of a chain after its field, where
  a deeper read needed it inside the check of the one around it, and some checks the deeper
  read skipped are made (`state` set on 775 more structs, 1,200 more fields kept, at 10,000
  chars). The checks of the chain's own structs are skipped as before (`struct_check_keys`);
  the rest (the structs those checks read, `ParseContext`s made by `{ ..^cx, … }`) is not
  found yet.
- **What a scope holds of a struct the collector emptied stays alive** (the step of a lexer
  holds the one before it through its braces' scope; at the end of lexing 30,000 chars about
  16,000 such structs, a few MB, and the twins table's keys of those steps). A struct's pieces
  never change, so a scope a struct reads no more cannot be let go of from it; cutting it
  would need a piece's scope that can be let go of (and given back when a copy or a meet
  works a field out in it again). Not built.
- **The lexer as §7 writes it** waits on OPEN_QUESTIONS 127 (how the walk asks that no text
  beginning with the prefix is in a kind; `lex.graph` writes the begun sets by hand) and 1
  (`longest_in: { set: k }` holds a set only under its answer).
- **Tail steps in other ways to read**: the loop is used only in the plain way of working out
  known values (`tail_mode`): not inside a choice made as the program runs, while only sets
  are asked, lowered for Rust, for tooling or for the event runtime. A long `history` walk on
  events still goes a Rust frame a step.
- **"Not known" in the compiler**: the evaluator's messages are reworded in terms of sets
  (branch `text-speed`, after the rename pass); what still says it is comments, the
  `Look::NotKnown` variant (`data.rs`, read by graph-html and the tests) and a few test
  comments.
- **A struct kept for its twins holds its whole chain**: a chain of 100,000 structs keyed by
  numbers (`C: { n, acc, value: … (C: { n: ^n - 1, … }).value }`) keeps all of them, about
  5 KB each, for the twins table (a key of numbers is kept, `Held::Kept`). Dropping the
  evaluator then went 100,000 frames deep (fixed: the twins table is emptied before the
  structs are let go, newest first).

## Types as data, part 2: what is left (branch `types-2`, 2026-11-28)

- ~~**The sized sets as `Int: Within: { lo, hi }`**~~ Done (branch `sets-fix`): `Int8` …
  `UInt64` are `Int: Within: { lo, hi }` in the prelude. What stopped it: the Rust form of an
  exact number that may not be whole is sized by every term of its type (`Cx::rat_work`), and
  terms made only to reason while compiling counted, so one unbounded `x: Rational` (the `x` of
  `Congruent`'s `has`, met while `Within` is worked out; a `has` lowered as a struct Rust does
  not see) made every quotient of the program a `BigRational` (`q: Int64: w / h` of two
  `Int32`s: "a conversion from `BigRational` to `i64`"). Now a term counts when Rust may run
  it: not one reading a symbol (reasoning), a walk's step only once a walk of it is made of
  what Rust runs, and nothing of a struct Rust does not see (`Cx::deferred`,
  `count_for_rust`). And restated so, the parser in the language (`parse_graph`'s programs)
  took four times the work: the first field to read `UInt32` worked `Within` out inside its
  own work, and the tests a way to read decides met there were counted as the field's, so it
  was kept for one way to read only and worked out again for each (`mode_tests`): a name's
  work keeps its tests to itself (`name_value`). Generated Rust of every target unchanged.
- ~~**A member kept by a field it works out**~~ Done (branch `sets-fix`): the set of a walk's
  members is what its step gave, each field the set its value was in there (`walk_member_set`;
  before, a struct kept its pieces, whose names read the step's own member, a term of a
  template already built); a member of a list a walk kept members of knows the walk's test
  holds of it (`learn_kept_member`, through walks that give their member back); equal
  automata of `is [.., x, ..]` are one step (`res_fits_by_automaton`), so the test asked again
  is the test already known; a value with a guard proven where it is made into a run-time
  value is that value (`materialize`). Tests `a_member_kept_by_a_field_it_works_out_is_in_its_set_when_walked_again`;
  graph `the_state_chapters_page_runs` on again.
- ~~**The page of rows linted with no event**~~ Done (branch `eval-cost-3`: 18.5 million
  steps, off cargo-graph's WAITING list; IMPLEMENTATION_LOG, "The evaluator's cost a struct,
  round 3"). (`examples/events/06_rows.graph`, WAITING in
  cargo-graph's `every_example_program_does_what_it_shows`): with the rows built
  (`received.reversed`, a kept member's `deleted`), `cargo graph lint` works each row's view out
  as a set of views, its HTML written in the language over texts that arrive (`format`,
  `html_part`, `attrs_of`, none kept as twins, `TW-keyless`), and a `keyed_rows` page of them
  takes about 27 million steps, over the budget of 20 million (a page without the list, 5
  million; a plain `for` of the views, 13 million). The program runs on events (graph
  `event_examples`, graph-html `run::`, `kept_agrees`). Next: keep the HTML of a value seen
  through its set once (a twin keyed by its terms), or work the view of one row out once for
  every row.
- ~~**A user's own `has` type whose ends are of several kinds**~~ Done (branch `eval-gaps`):
  an end narrowed to `Excluded` inside a part narrowed to the type (`match left { a: Mine =>
  … }`, `left: _`) kept the guard of the type's `valid_if` on its set, so `e_.at` read a guarded
  set (`narrow`, matching.rs). Test `a_users_own_within_with_ends_of_several_kinds_builds`.
- **`Range: Span: Checked: { valid_if: lo <= hi }`** in the prelude: waits on §4's comparison
  over sets (`_ <= _`).
- **A `Union` written by hand joined with spans** keeps them as alternatives (`(W0_2 | W6_8) |
  W3_6` is a union of three, exact, not merged into `W0_8`): `Union`'s `either` could merge an
  alternative with the type's own `either`.
- **`x is (A: { … })`** in a pattern is a struct pattern (`A` with those fields), not the set
  `A: { … }` stands for: name the set first (`s: Within: { … }; x is s`). Say so in the book's
  Patterns page if it trips readers.

## Found merging `page-eval` (2026-12-01)

- (Done, branch `eval-tail-fix`: graph-html's slow
  `html_graph::slow::components_write_daisyui_classes` passes again. Branch `eval-cost-5`:
  what `page-eval`'s merge added to lexing and parsing, +0.7 G and +0.3 G instructions,
  taken back: `field_end` asks a struct's names last and finds its own entry in
  `fields_working` by pointer, `writes_place_id` is kept in the literal.)

## Found merging `optimizer-passes` (coordinator, 2026-12-01)

- (Done, branch `eval-gaps-2`: no reserved list and no exemption for `main`; a field a struct
  writes meets what the sets it is in say of it, and only `graph`, which the library provides
  for every value, is refused (OPEN_QUESTIONS 129, decided (b)). `[].sum` is `0`, `Empty`'s
  (OPEN_QUESTIONS 42, decided (a)), while compiling as in the Rust made; agreement test
  `library::the_sum_of_a_list_that_may_be_empty_agrees`.)
- (Branch `sum-zero-fix`: a list of a set's members that may be empty sums to their `zero`,
  `-(0f64)` for `F64`s, so the Rust is `.sum::<f64>()`; `[]` alone sums to `0`.) Left: a known
  empty list given where `[F64; _]` is said sums to `0` while compiling and `-0.0` in the Rust
  (equal as numbers, not the same value); OPEN_QUESTIONS 130 asks whether an empty list should
  carry its members' set.
- (Done, branch `list-by-maker`: every list-or-struct test asks what made the value, the
  library's `Empty` or `Cons` (`Ev::struct_is_list`); IMPLEMENTATION_LOG lists where the old
  test and the new one disagreed.)
- (Done, branch `no-provided`: `graph` is gone, OPEN_QUESTIONS 131 decided (a). No field is
  the compiler's: `EVERY_VALUE_PROVIDES`, `graph_of`, `E-RESERVED` and every skip by the name
  `graph` (and the dead `fields`) are gone; the card's "graph" row and `html.graph`'s drawing
  with it. The REPL's `:left` still shows what is left of a name.) Left: DESIGN_OPTIMIZER's
  passes read the dependency graph from the program's text (`tool_names`), not built; question
  52 ("known when compiling") lost its (c) and now leans to a setting `build.known`.
- **Other rules that tell what made a value by its field names** (found by `list-by-maker`,
  2026-12-01, which moved every list-or-struct test to `Ev::struct_is_list`). Not about lists,
  so left: `floats.rs` takes any struct with a `holds` for a float's struct
  (`float_from_view`, `float_answer`); `view.rs`'s `is_template` / `is_html` and
  `inputs.rs` / `events.rs` (`id`, `watched`, `send`, `place`) use names as a first filter (some
  then ask `fits`); the generator's page code (`graph-codegen/src/events/page.rs`)
  tells an element, a view and keyed rows apart by `element`, `view`, `rows` and `shown`.
  Each is a rule that depends on how a name is spelt where the question is what made the
  value; move each to what made it. (Done, branch `no-provided`: `floats.rs` asks whether
  `F64`'s or `F32`'s literal made a struct (`float_kind_made`); `lower.rs` compares a pass's
  answer with the postlude's own ids (`Memoized`, `Recomputed`, `InlinedStep`, `NamedStep`,
  `Parallel`, `Sequential`) by identity and asks whether `LRU`'s literal made it, reading its
  one field. Those definitions are still found by their names in the library, as the
  runtime's are, until OPEN_QUESTIONS 128's marks. The event-related ones wait on 128.)
- **`[0, ..s]` of a struct that is no list** (`s: { first: 1, rest: [], len: 1 }`, or `{ len:
  2 }`) gives `[0, { … }]`, the struct as one member, where the book says `..` takes a list. And
  `[0, ..s]` of `s: Cons: { first: 1, rest: [] }` gives the same nested form, not `[0, 1]`.
  Found probing `list-by-maker`; the same before it.
- **Walking a list written out with the library's shapes**: `[x for x in s]` of `s: Cons: {
  first: 1, rest: [] }` gives `E-MANY-VALUES`, and `[x * 2 for x in s]` of a two-member one
  `E-NO-FIELD` (`mul`). It is a list (`Cons` made it), so it should walk as `[1]` does. Found
  probing `list-by-maker`; the same before it.
- **`(same: { a, b: [1] }).value` with `a` a struct** stops with `E-NAME` (`w`, inside
  `data`'s `value`: `[[k, w] for (k: in names): w in struct]` with `struct` a list). Found probing
  `list-by-maker`; the same before it.

## "Thing" left in code (after branch `plain-words`, 2026-12-01)

The book and design docs no longer use "thing" (CLAUDE.md: plain vocabulary). Left for a code
rename, best done with the identity-by-path build (question 136), which removes most of them:
compiler messages (`inputs.rs:328` "…and the thing hears…", quoted in the book's
`state/receivers.md`; `events.rs:1810` "…neither a thing that handles events…"); the `Host`
field `things` (`events.graph`, `html.graph`) and the runtime's `ins.things`; test names
(`identity_kinds_and_things`, `identity_a_thing_inside_a_thing`, `KINDS_AND_THINGS`,
`a_thing_that_leaves_none_out_is_refused`, `what_a_thing_sent_is_kept_newest_first`); the book
page file `state/things-in-a-list.md`; comments in `events.graph`, `events.rs`, `inputs.rs`,
`eval.rs`, `examples/events/*`, `htmx-demo/board.graph`, the targets README and `nested.rs`;
WALKTHROUGH.md.

## f-strings are templates: what is left (branch `fstring-template`, OPEN_QUESTIONS 137–139)

- **Question 139's reads** (`x[k]`, a member given by a rule) are built in the evaluator
  (branch `member-reads`); `format` and the library's `(x: { … }).value` reads stay as they
  are until the migration ("Question 139: what is left").
- **"`Str` holds templates" is the evaluator's rule** (`templates.rs`, by `Template`'s provided
  `text` among a value's pieces), as lists are known by `Empty` and `Cons`: `Str` is a leaf the
  prelude cannot write.
- **A twin's key goes by a template's parts, not its text** (working the text out to key a
  twin read fields still being worked out). Two templates of one text and other parts are two
  keys: no sharing lost that was had before.
- **`f"…" is { template: Str }` holds**: a template is asked about a set of structs as the
  struct it is too (`fits`); `f"…" is Html` likewise asks the struct. Nothing relies on it.
- **graph-web's syntax walks know `f"…"` by its form** (`Template: { … }`: `values.rs`'s roles,
  `definition.rs`'s field places), as the events lowering does (`is_fstring`): a text, whose
  holes are read.

## Components (133): what is left (branch `components`, 2026-12-03)

- **The evaluator's page of plain rows on a browser that connects**
  (`events_agree::page::the_three_agree`, ignored with this reason; crates/graph/tests/programs/events/page.graph): the
  row typed now agrees (a keyed watch's value, a list made a member at a time, is read a member
  at a time, `data_of`), but at `Connected` the page's `whole` fails with `E-UNSUPPORTED`:
  "`format` with a list that is a set of many lists". `todos.html` (the `ul` holding
  `keyed_rows`) is a `format` whose list is a `V::Gen` (made a member at a time), which `need`
  makes the set it is in; each row's own `html` works. Reading it a member at a time in
  `format` (as `data_of` now does) ran out of memory on the next `KeyDown`: what `need` should
  make of a `Gen` that ends is the open part.
- **An element's event is the kind it sends, in the generator** (targets README, same title):
  the TodoMVC target hands an element's event to the method of what takes the kind it sends
  (`self.todo(k, TodoEvent::Toggle, browser)`); the generator writes the kind's effect again in
  each element's arm. Generated TodoMVC is 2.01 of its target's lines (1.28 before 133).
- **A watch whose value is no plain data is passed over in silence** (`events.rs`, `changes`:
  `let Ok(new) = data_of(…) else { continue }`): that is how the keyed watch above sent nothing.
  A watch narrowed to a value that cannot be data should be an error that says so.
- **`html_attributes` is lowered as a struct of the program** for every program that includes
  `html.graph` (each entry a known struct type, `Abbr`, `Accept`, …, then dropped as unused):
  wasted work in every lowering.
- **Browser suites left failing**: `hovercard.mjs`'s phone part (a tap on `hall` in Events 7
  shows no ⓘ, and tapping it times out), and `application.mjs`'s TodoMVC part (it fills the
  `Submit` form's `.vfield[data-f="value"]`, which is now inside `target`; the locator times
  out). Everything before them in each suite passes.
- **`wrap` and `saturate`** (book: limits/waiting-on-an-open-question.md;
  `book_examples::s10_wrap`, `s12_counter`): question 1 gave their `into` (`into: == Int32`),
  but their form with no `.value` (a member read, `n.wrapped[== Int32]`, or a rule) is a design
  question; the book's library table still lists `(wrap: { … }).value`.
- **SVG's attributes** are in no table: an SVG element's go in `x_attrs` (SVG 2's attribute
  index lists few; its geometry is CSS properties). A `svg.graph` adding them, as `htmx.graph`
  adds htmx's, from the SVG standard.
- **`key` and HTML's `id`**: once question 136 removes `id` from the language, decide whether a
  row's `key` becomes HTML's `id` (the designer's direction) or stays a key among neighbours.
- **Typing errors read as the rule**: `x: input: { checked: "yes" }` says "`x` is not
  `InputAttributes`: its `checked` is \"yes\", but it needs to be in the set `match k { … }`";
  better: "`checked` of an `input` is a `Bool`". And a copy of a component given a wrong
  attribute (`{ ..toggle, size: "md" }`) runs out of memory instead of being refused.
- **A component's own field named like an attribute of its element** is refused by its type
  or written: a lint saying "`name` is an attribute of `button`: name it otherwise" (the
  design's lint) is not built.
- **An element that takes both the browser's events and the program's own** (`Counter:
  EventHandler: button: { events: [Click | Increment; _] }`) runs on the evaluator; the Rust
  generator refuses it (`not built`).
- **Every element an `EventHandler`** (the 2026-11-30 direction) is not taken: an element that
  takes events narrows `EventHandler` and, until 136, has an `id`.
- **A copy of a component made a handler** (`EventHandler: { ..btn, id, send: match event {
  Click => X, _ => None } }`) takes nothing: `hearing` reads only a copy's copied pieces (so
  that `state`'s copies take what the value takes). The programs write a plain element with
  daisyUI's classes instead.
- **A topic named inside an element of a plain struct** (`shown_board: div: { adder: form:
  EventHandler: { send: … Add: { to: moves } } }`) is read as its value, `to: []`, and nothing
  arrives; inside a `Recurrence`'s value the same form works.
- **`send: match event { Click => X, Init => None }`** on an element fails lint (`E-MATCH`: the
  event may be more than `Click | Init`); `_ => None` builds.
- **A list of class names worked out at run time** in generated Rust is joined at run time
  (`[&str; N]` filtered and joined); a target for it, hand-written first, is not.

## Names cleanup: what is left (branch `names-cleanup`, OPEN_QUESTIONS 133 "Names")

- **A quoted name Rust cannot spell** (`"data-row"` with its `-`) is refused where Rust would
  see it (`generate`: `E-UNSUPPORTED`, "not built yet"). To build it, the generator would
  map such a name to one it owns (`data_row`, a `_` more where that is taken) at the one place
  names enter it; today names are made into identifiers in some 190 places. An HTML attribute
  so named is folded into the page's text and never meets Rust.
- **The raw keyword pass reads positions** (`post::raw_program_keywords`): after `.`, `::`,
  `fn`, before a single `:`, alone in braces. A program's keyword name the generator writes
  anywhere else (a local the tidying passes name after the program, a parameter) would not be
  caught; none is known (term names keep the generator's own `for_`). Making identifiers
  through one function of the generator would remove the need to read positions.
- **The tree-sitter grammar** (`_keyword_name`, a quoted name after `.`) is printed and
  committed but was not generated or run through the CLI (no CLI at hand): run
  `slow::tree_sitter_reads_what_the_parser_reads` with `TREE_SITTER` set.
- **ARIA's rule** (`PatternAttributes`, a `match` on the name over `AriaBool`, …) is written by
  hand from WAI-ARIA 1.2 for the attributes that are not any text (`get` over a struct of sets
  left a rule undecided, so it is no table). The generated table of HTML's attributes (the components work) should take it
  over. A quoted `"aria-hidden"` is written as spelt and no rule is about it.
- **A field named by a word of the language** is read through the value's name inside its own
  braces (`v: { for: Str, x: v.for }`), as an `id` field is; bare it is the word.

- **graph-web finds a template by the name `Template`** (`definition.rs:173`, `values.rs:913`:
  `n.name == "Template"`), a spelling read in the tooling. Find it by what made it, as the
  evaluator does (found merging `fstring-template`, 2026-12-02).

## Questions 156, 157, 167, 168: what is left of the `.value` migration (branch `no-value-2`, 2026-12-04)

Done: no library file, program, example, notebook or book page writes `(name: { … }).value`
(OPEN_QUESTIONS 168 has the table; history files and Rust test sources excepted), and
`W-VALUE-READ` (157) says so where a program does. Left:

- **A typed rule key tests, it does not narrow** (OPEN_QUESTIONS 167): the tool files and
  `html.graph` key their rules by names only. If the designer wants a key that narrows, convert
  the keys back to their sets.
- **A struct key walked by a typed pattern sometimes did not fit where each field fit**, from one
  run to the next (seen converting `parse.graph` with typed keys: `parse_list_body` at a key
  holding a `SyntaxSpread`, about one run in three; `rules.rs`, `rule_at`, `walk` of the key).
  Not understood: something kept by an address while what it names is let go (`twins.rs`'s
  keys hold some values by address; `sets.rs`'s `assuming`). Typed keys elsewhere (the prelude's
  `split_from`, `nearest_at`, a program's `fib[n: Nat]`) may meet it.
- **A literal read while the same literal is worked out needs itself**: `number_written[text]`
  keeps its member per text, so a literal worked out inside the work of `+` (a program that adds
  a rule to `operators.add` makes `+` need the whole `operators` struct, whose `binary` ranks are
  literals) would read its own member; the maker `numeral` works its value out itself for that
  reason. `numeral_whole[{ digits, so_far }]` is kept by its twin where its keys are keyed (twin
  counts): the same can happen there. The cleaner fix: reading a table rule should not need the
  whole struct that holds the table.
- **The value interpreter reads a rule as a use only for keys written `{ a, b }`** (`interp.rs`,
  `irule_read`): a typed key, a key whose names are not its fields, a rule beside fields, a
  provided rule, or a key that is no braces written where it is read go to the evaluator
  (slower, no tail loop). The steps of a rule as fields of the use only for `match ({ … }) { {
  names } => … }` with one arm.
- **A number's and a float's own fields** (`library::OWN_FIELDS`, `binary_of` …): the compiler
  narrows those structs with the value and reads `value` itself (a protocol, not written); as
  149's members (`(number: Number).binary: …`) the table goes.
- **Literal makers as rules** (OPEN_QUESTIONS 168): `km: { suffix: "km", self[text: Str]: … }`,
  read at the digits; the sugar in `literals.rs` and the book's "Literals" with it.
- **Passes as rules**: the compiler narrows a pass with what it asks and reads its `value`
  (`passes.rs`, `settings.rs`); `answers_keeping` and `folded` are the rules two passes share.
- **`format` as a member of every text** (168, for the designer).
- **An event handler's `value` read where the handler is narrowed** (`filter.graph`): no warning
  (its state); a name for the handler changes the Rust the target compares.
- **The Inputs pane's tree job for Events 7 still has about a tenth of the worker's 1 GB to
  spare** (`inputs-oom`, 2026-12-03): fixed in the view (a 1 GB worker now answers it; the
  sequence the test runs fails at 900 MB of address space). What is left is the evaluator's:
  `hall.reading` read in each arm of `watch_hot`'s `match event` (the `celsius` of an `Alarm`)
  costs 170 ms (debug) each time, four times a job, hall worked out again under the arm's
  facts; `page.send`'s `changes` (0.3–0.5 s) and `page.sent` (0.5 s). And the limit is one of
  address space: an idle warm worker already holds 505 MB of it (its 256 MB stack, three
  64 MB malloc arenas reserved, the debug binary), so a debug job has about 500 MB resident.
- **Why a walk leaves out `self`**: the designer's "omit it for now" (150, revised) is built as
  "a walk lists what a struct has beyond what `{}` has" (`owners.rs`, `walked_fields`); the
  justification is open. `every_struct` is written out (`["self"]`), since a walk of `{}` lists
  nothing now.

## Question 139: what is left (branch `member-reads`, phase 1 built; phase 2 step 1 on `member-reads-2`)

- **Built (`member-reads-2`): a rule read at a key from Rust that reads itself** is a `fn`
  that recurses (`rule_answers.rs`), given the set its rule states (decided: `{ n: UInt64: …
  for n in Nat }`); with no set stated, `E-RULE`. Left: a read inside the `fn` at a key
  outside the set of the first read (`fib[n + 1]`) is `E-UNSUPPORTED`; a rule over several
  inputs (a struct key) read from Rust is untried. (`match n { 0 => …, 1 => …, _ => fib[n -
  1] … }` works over sets and in Rust since `match-narrowing`: a later arm sees the name
  matched without what the arms above took; `None` reaching an operator from a member read
  now names the read and its keys.)
- **Operators as reads: built (branch `operators-c`, OPEN_QUESTIONS 139 option C).** `a * b`
  is `operators.mul[{ left: a, right: b }]`. Left:
  - a rule read at a pair given whole by Rust (a struct value from Rust on either side) as one
    `impl Mul<Rhs> for Lhs`: today a struct's operators are worked out when compiling and
    inlined, as before; write a target first when a program needs it;
  - the outline and the web REPL's docs list no operators of a kind (`OPERATOR_FIELDS` is
    empty): they should show the tables' rules about a set (which rules of `operators.add`
    are about `Quantity`);
  - a rule a file adds about a pair the language answers itself is met with that answer for
    `+ - * / %` and `==` only, not for `<` (`provided_and_added`);
  - `x: Addable` as the set of a field an operator works on: the family is a set by its
    `has`, and an operator on any value of it does not build (the compiler does not see which
    rules are about every value of it);
  - `:` and `|` still read a set's own `both` and `either` fields (DESIGN_TYPES §2): whether
    they become tables too is not asked yet;
  - `??` stays `otherwise` until every value can be given a member (139, point 3).
- **The library's `(x: { … }).value` reads**: done on branch `no-value-2` ("Questions 156, 157,
  167, 168", above).
- **A struct key is not kept** (`joined[{ parts, by }]` is worked out again on each read):
  a member is kept by key only for a number, a text, a tag or another value of one piece.
  Keeping by a struct key needs the struct's sameness (`twins.rs`) as the key.
- **A member is not kept in a run on events** (`vol_on`): each read works it out again. To
  keep it per round, as fields are (`read_log`), when a program on events reads one often.


## Folds: what is left (branch `folds-pass`, DESIGN_OPTIMIZER §7 and §11)

- **A recurrence of members Rust does not keep in locals** (a struct, a text, a list as each
  member) is still a `fn` that recurses with `answers`' table: `postlude.members` is given
  `by_value: false`. A window of such members would be `Clone`d locals, or a ring of
  `Option`s; not built.
- **A recurrence over more than one key** (`grid[{ x, y }]` reading `grid[{ x: x - 1, y }]`)
  and one whose reads go forward (`f[n + 1]`, keys with a greatest) are not folds: the fact
  is per whole-number key. A table (`build.memoize`) or recursion as before.
- **The evaluator's fold rests on what is written** (`rules::rule_reads_written`): a read of
  `fib[n - 1]` through another name (`f: fib; f[n - 1]`) is `other`, so no fold, only the cost
  of before. Once the program's steps are data (§8 (5)) both sides read one fact.
- **A run on events keeps no member of a rule** (`rule_at_kept`, `vol_on`), so a recurrence
  read there still recurses and works members out again; folding it there waits on the
  runtime work (`events-cleanup`).
- **A count of a filter** (`[x for x: > 3 in xs].len`) collects a `Vector` and takes its
  length (found checking list folds): `.filter(…).count()` is what a Rust programmer writes,
  in constant memory. A sum of a map (`[x * 2 for x in xs].sum`) is already
  `iter().map(…).sum()`.
- **The other §7 folds**: a rule over a topic read at its rest keeps one running value
  (`postlude.kept`'s `KeptValue` for its `NewestRead`); a scan (a list each of whose members
  reads the one before, `[… for …]` over its own earlier members) kept as its last member is
  not built.

## Question 144: what is left (branches `rules-d`, `recurrence-rust` and `rust-folds`, OPEN_QUESTIONS 144 and 148)

Built: the evaluator's fold over a list's tails (`rules-d`); its Rust, from Rust and on events,
and `Recurrence` removed (`recurrence-rust`). Left:

- ~~**A rule over lists whose members are structs, read at a list Rust gives**~~ Done (branch
  `rust-folds`, `targets/rule_list_struct.rs`): when its members' set is a named struct of the
  program (`Trend: { smooth: F64, rate: F64 }; trend[xs]: Trend: …`), the rule is a `fn` whose
  members are made in that store (`fix_call_template`), folded as numbers are (`for &x in
  xs.iter().rev()`, a field the step reads twice a `let`), its `before` the member the loop
  keeps. A member set written in place (`trend[xs]: { smooth: F64, rate: F64 }: …`) is given
  a store named for the rule (`Trend`), as a struct in braces is named for its field (branch
  `none-reads`). Left: a struct output that is the member whole (`now: trend[xs]`) is
  made again field by field from a cell (`Trend { smooth: self.trend().smooth, … }`), where it
  could be the cell; a member of texts or lists.
- ~~**A fold whose window is more than one member**~~ Done for `xs[2..]` (branch `rust-folds`,
  `targets/rule_list_window.rs`): the loop over the tails keeps `back1`, `back2`; a list
  pattern with more than one member before `..` gives its rest as `xs[n..]` (it was `xs.rest`,
  one member shorter, whatever `n` was). Left: the step is a chain of `if p0.len() …` and
  `*p0.get(0).expect(…)` reads where the target writes `match xs[k..] { [] => …, [x] => …,
  [x, ..] => … }`; a `match rest` inside the arm is `E-UNSUPPORTED` ("outside the keys it was
  first read at"). `rest.rest` builds and reads two keys back, as `xs[2..]` (branch
  `none-reads`).
- **A rule's member read at its `before` from outside** (`now.before.smooth`): the kept struct
  has no `before`; the evaluator gives it. Not built on events (`the field `before` of a rule's
  member that has none`). Left as it is (`rust-folds`, 2026-12-04): the book says what it
  means (the member one step back, a field as any other) but not what the Rust keeps for it:
  the member at `[]` has none, so a reader matches first, and `now.before.before` reads two
  back, so the kept value would be a window as deep as the reads (the members before it kept
  beside it, as a fold's window is), a choice for the designer.
- **A rule's member kept as a struct, of members that are lists or texts** (the board's
  `arranged`): kept as its fields (`lists`, R7), as before; a struct of its own only for numbers,
  Bools and ids.
- **The evaluator in a run on events** keeps no member of a rule (`vol_on`), so such a rule
  works its member out over the whole list at each event: correct, and linear per event. The
  runtime's pasts were `Recurrence`'s and a handler's; a handler's stay.
- ~~**The check of a rule over lists at a set of lists**~~ Done (branch `key-scope`): the board's
  `E-NO-FIELD` `first` was its rows reading `said[k]`, which may be `None` to what reads it; the
  board writes `said[k] or ""` and lints quietly. The misreport is fixed (branch `none-reads`):
  without the `or` the board says `E-MAY-FAIL`, "this has a value only where `said[…]` is no
  `None`, and `said[…]` may be `None`".
## Found converting a Rust program by hand (2026-12-02, coordinator)

- Rules keyed by lists or structs are not built: `{ xs: … for xs in Numbers }` with
  `Numbers: [Int; _]` is `E-NOT-PAIR` ("the names of a map are texts or whole numbers from 0").
  139 and 144 need them (sent to branch `rules-d`).
- `for xs in [Nat; _]` in a rule walks `Nat`; `for xs in List` makes the key `_`.
- In today's rule form `{ xs: Nat: match xs … for xs in … }`, the `xs` of the `match` is the
  member, not the key (E-MATCH). Form (d) of 143 removes it.
- `enumerated`, `pairs` and `xs[0..i]` on a list whose length depends on an input fail while
  compiling: `E-UNSUPPORTED: a position that is a set of many positions, in a list whose length
  is a set of many lengths`.
- A recursion through a narrowed struct (`(Product: { xs: rest }).value`) needs its `value`'s
  set stated (`value: Int: match …`) before `x * …` builds (`E-NO-FIELD … mul`).
- ~~No `product`, `distinct`/`dedup`, `take`, `sort_by` in the prelude.~~ `product`, `distinct`,
  `take`, `drop`, `count`, `counts` written (branch `prelude-split`); `sorted_by` left (below,
  "The prelude's conveniences: what is left").

## The REPL's notebook files: what is left (branch `repl-files`, 2026-12-02)

- **A tab of your own is not in the file.** A `.notebook` keeps the notebook's cells; a
  library's tab opens again from its `include`, but a tab written in the page (`+ library`'s
  own files, a `x.graph` tab) is lost on Save (the page says so). Keeping it wants a decision:
  a file beside the notebook (`x.graph`, which `include "x.graph"` would then read from the
  folder), or the tab inside the notebook's file.
- **No rename, delete or folders** from the page: the folder is flat, and a notebook is
  renamed or deleted on disk.
- **Anyone who reaches the port reads and writes the folder.** A save must come from a page
  with a session (a page of another site sends no cookie), but there is no sign-in: on a
  network shared with others the REPL wants one, or to listen on a private address only.
- **`tests/browser/files.mjs` and `text_inputs.mjs`** (and the textarea changes in the other
  suites) are not in a tier: run by hand, as the other browser suites are. `application.mjs`
  (line 257, the Events pane's `Samples` kind) and `incremental.mjs` (the steps the runner
  reports for `PortParser`) already fail on `book-implementation-wip` (2026-12-02).
- **A text's box in a cell's inline slot** stays one line tall (the hint it is in is one line
  of the editor): a text of several lines is written in the Inputs pane or the Application tab.

## Question 145 — built (branches `rules-d` and `old-forms`, 2026-12-03); what is left

Every rule, struct comprehension, walk of a struct and nested walk in the repository is in the
decided form, and the old forms are refused with the new one in the help: a walk in braces
(`{ k: v for … }`, both parsers), walks joined by a comma (both parsers), `for k: v in s` over a
struct (the evaluator, `E-WALK`: over a list `x: P` is a member narrowed, so only the walk of a
struct can tell), and a walk in a key read as a value (OPEN_QUESTIONS 153). What is left:

- **`parse.graph` refuses a walk in a key not followed by `:`**, where the Rust parser refuses
  one anywhere but a statement's left: a chain `a: x[k for p in xs]: Int` is read by
  `parse.graph` and refused by the Rust parser. No program writes one.
- **Braces of no name use `self`** where a walk makes an anonymous struct: the prelude's
  `counts` (`match len { _ => { self[m for m in distinct]: count[m] } }`, the `match` holding
  the walk until it is read), `page.graph`'s database (`{ self[who for [who, name] in users]:
  name }`), and the texts the evaluator and the REPL write for a map or a set held as data
  (`view.rs`, `left.rs`, `graph-web`'s `ui.rs`).
- **The history files** (IMPLEMENTATION_LOG, DESIGN_ANALYSIS, NUMBERS_PROPOSAL, ROADMAP, the
  questions of OPEN_QUESTIONS before 145, the codegen targets' review notes) keep the forms they
  were written in.
- **The tree-sitter grammar** reads the new forms (`walk` with repeated `for`, `key_walk` in an
  index); the CLI's own test of every program (`TREE_SITTER`) was not run (no CLI here).

## No silent `None` — built (branch `no-silent-none`, 2026-12-03; OPEN_QUESTIONS 147, 151)

A read into a value that may be a `Failure` does not build (`E-MAY-FAIL`, naming the read, the
failure and the `match` to write); `or` gives a default, by the prelude's `operators.or`; `??`
and `otherwise` are gone (`??` is refused with `or` as the help). What is left:

- **A failure struct among alternatives** is refused where a union or a choice is read (each
  struct alternative asked whether it is a `Failure`); a run-time value whose set is a union
  of structs is read through its view, which is a choice, so it is too. Not measured: the cost
  of that fit on programs that read many unions of structs.
- **`or`'s right is worked out when the pair is made** (a struct with an empty field has no
  value), not only where the table's rule reads it, as `??`'s was (OPEN_QUESTIONS 151 (B)).
- **A read through an index** (`xs[0][1]` with `xs[0]` maybe `None`) is refused by the list
  read, not by `E-MAY-FAIL`.
- **Found on branch `none-reads`** (2026-12-04):
  - (Built on branch `list-fields-written`: `xs.first + 1` is `E-MAY-FAIL`; `NonEmpty`'s
    `first` and `xs[0]` are members; every field of a list given later is `List`'s written
    definition. What is left: "Lists given later: the written fields", below.)
  - A value that may be `None` put in an element's `inner` (`Span: { inner: said[k] }` read
    for its `html`) is `E-NARROW` deep in `html.graph` ("`html_text` says `markup` is …").
  - The `E-MAY-FAIL` of a row given `said[k]` names the read `said[…]` (from the run-time
    term: the key's name is not kept there) and is placed where the walk is needed, not at
    `said[k]`.
- **147 (a)**, a member `or` given to every `Failure` (`(f: Failure).or[d: _]: d`), is possible
  with 149's form if the designer reopens it.

## Lists given later: the written fields — built (branches `list-fields-written` and `list-fields-2`, 2026-12-04); what is left

Every field of a list given later but its `len` and its entries is `List`'s written definition,
worked out over the list as the set it is in (`residual.rs`, `res_list_field`,
`list_field_set`). On `list-fields-2` a field that reads itself is the template of its written
definition over the list's tails, read as a step of the list's store only where the template's
own work is that step's (`steps.rs`, `store_step`: `sum` and `product` as a fold of `+`/`*`,
`min`/`max` as a fold of a choice by `<=`, `is_unique`), never by the field's name. Left:

- **`sorted`, `reversed`, `enumerated` and `pairs` still take the store's step by the field's
  name** (`res_list_field_worked`, `named`), their set the written definition's. `sorted`'s
  template is not made ("a value of this kind as a run-time step (a list)": `inserted`'s list);
  the other three do not read themselves, and their written value (a walk of `0..len` reading
  `match k { 0 => first, k => rest[k - 1] }`) is no walk of the list the generator knows: its
  Rust reads `xs[0]` before the walk, which panics on `[]`, and `pairs`' says "a list output
  that is always empty". The way: the evaluator reads `rest[k - 1]` as `xs[k]` (a part's entry,
  as `xs[a..][k..]` is `xs[a + k..]`) and the two arms as one, then `steps.rs` reads a walk of
  `0..len` at `len - 1 - i`, at `i`, at `i` and `i + 1`.
- **`is_unique` of a list of lists takes the store's step by name**: its written work over a
  list of pairs given later is wrong, `[m for m: == first in rest]` taken to keep nothing (a
  `== first` pattern on a pair given later decided `No` in `for_residual_in`'s `keep`; the
  same walk outside a template is "a `for` pattern whose fit is decided as the program runs").
  So its template says "always unique" (`is_unique` of `[[Int32, Int32]; _]`, `graph`'s
  `unique_rust`). Fix the fit, then drop the fallback (`residual.rs`, after `store_step`).
- **`sum` of a list known only by its set starts from its members' `zero`** by the field's
  name (`sum_from_members_zero`): it cannot follow from the text. OPEN_QUESTIONS 130,
  reopened (recommends (b)); `[F64; _].product` is `1 | F64` for the same reason.
- **Not built** (`E-UNSUPPORTED`): `distinct` and `take[n]` (a list made as the program runs
  by a template, "a value of this kind as a run-time step (a list)", "a list given to Rust that
  is not written out"); `count[x]` (a rule read again at its rest with the same key,
  `rule_at_kept`); `counts`, `repr`, `min_by`/`max_by`. `counts` of a list given later takes
  minutes in a debug build (`f_counts`).
- **`product` of a list of unbounded length** is `E-UNBOUNDED` ("`Int in [-inf, +inf]`, which
  has no Rust form"): the set is found by rounds, a bound still moving after five is let go
  (`WIDEN`). Of `[Int32; <= 4]` it is an `i128`.
- **The known list's store** (`library.rs`, `store_list_field`) answers `sum`, `min`, `max`,
  `reversed` and `sorted` of a list known when compiling natively, by the field's name: a
  shortcut CLAUDE.md does not allow. Its `sum` now adds from the last member, as written.
- **`xs.rest` read by other steps is copied** into a run-time vector (`rest_` in the
  `list_fields` target's generated Rust) where the target lends `self.rest()`; `xs.rest` alone
  as an output is lent.
- **A rule read at keys given later while a set is found is worked out by rounds**
  (`rule_set_by_rounds`, for `sorted`'s `inserted`): only inside `list_field_set`.
- **Cost**: the same as before this branch (IMPLEMENTATION_LOG, `list-fields-2`).

## Question 149: `self` by a prelude rule — built (branch `self-rule`, 2026-12-03); what is left

- **A member given to the structs of a set other than `{}`** (`(p: Point).norm: …`) is read
  (`p.norm`) and walked, each struct asked whether the pattern fits it (`owners.rs`,
  `owner_binds`); it is no name in those structs' braces (only a member every struct has is,
  decided where the statement is written: its set is braces that say nothing). Not tried: a
  rule after such a path (`(f: Failure).or[d: _]: d`, 147 (a)), which the parsers read.
- **A struct read as a map** reads its `data` (OPEN_QUESTIONS 150, (a) taken): the programs
  still written `[k for [k, _] in users]` over a map given from Rust (`door_checks.rs`,
  `target_rules.rs`, `dependent_in.rs`, `targets_compare.rs`'s `picks`, `graph-web`'s
  `page.graph`) give `"self"` among the names once the map is a known struct. A map that
  arrives from Rust is walked as its entries (no `self`); left as they are.
- **`self: X` in braces** is worked out in the braces' scope where the braces are made: a part
  of `X` that is not braces (`self: match element { … }`) reads the names around the braces,
  not the struct's fields (an `f"…"` or braces in `X` read them, as chain pieces do).
- **The tree-sitter grammar and the language server** read `(s: {}).self` as any path;
  untested beyond the layout test and the tooling agreement.

## The prelude's conveniences: what is left (branches `prelude-split` and `conveniences`, 2026-12-03)

Built: the list members `product`, `distinct`, `take[n]`, `drop[n]`, `count[x]`, `counts`,
`sorted_by[key]`, `min_by[key]`, `max_by[key]`; the text members `lines`, `split[by]`,
`trimmed`, `number`; the day-1 program from its text (84 and 180). The three evaluator gaps
`prelude-split` found are closed on `conveniences` (IMPLEMENTATION_LOG). Left:

- **A struct pattern does not fit a text.** The brief's day-1 form `[n for { number: n:
  UInt32 } in text.lines]` takes no line: the book says a number or a text fits no struct
  pattern ("What a value already has": `3` is not in `{ abs: _ }`). The test and the book write
  `[n for n: UInt32 in [line.number for line in text.lines]]`. Whether a struct pattern should
  test the members of any value is a question for the designer.
- **Two of each.** A text's provided `trim`, `int` and `f64` (`library.rs`, `text_field`) beside
  the written `trimmed` and `number`: the provided ones could go once the Rust a program makes
  for the written ones is as good (`str::trim`, `str::parse`, with agreement tests), and the
  `take`/`drop`/`count` written by cases could be one rule each now that a rule reading its key
  is a member.
- `counts` is a struct, so its names are texts or whole numbers from 0: `[-2, 3].counts` does
  not build. Its pairs are read through `data` (a walk lists `self`, OPEN_QUESTIONS 150).
- A text whose `"x"` is a whole number's spelling, `x["3"]`, is read by a rule over numbers as
  the number 3 (`rule_key_of_name` tries the number after the text); the reverse of the gap
  closed on `conveniences`.
- An error met in the library still says "line 2074 of the library", a line of the joined
  text (`eval.rs`, the error's place in another file); a place (`inspect.rs`) and the web
  REPL's cards name the file (`prelude/lists.graph`, `library::library_file_at`).
- The members of a text and the `*_by` members for a text or list that arrives while the
  program runs, and the day-1 program as a codegen target: not tried.

## Laziness (designer, 2026-12-03: "the whole language should be lazy")

- ~~`or` works out its right side only where its left is a `Failure` (151 (B) reversed).~~
  Built (branch `lazy-or`): the key `{ left: a, right: b }` holds `b` as written
  (`Piece::Later`), and a rule's struct key pattern names its fields without reading them
  (`Frame::Member`), so `b` is worked out only where the rule reads `r`. What is left of it:
  - Two Bools: `true or x` and `false and x` still work out `x` (the language's own `or` and
    `and`); `x` with no value there still does not build.
  - Only a rule's key is taken apart lazily: a `match` arm's struct pattern (`{ a: x, b: y }
    => x`) and a statement's (`{ a, b }: s`) still read every field they name (`walk`).
  - The other operators read both sides before choosing a table (the language answers two
    numbers itself), so their keys are made with both worked out; only `or` builds a key with
    a side `Later`.
- Audit what else is worked out without being read (the struct emptiness check of every field,
  copies, walks) and list it against the book's rule "where one is empty, the program does not
  build, at that place, whether or not anything reads it" (Narrowing), which stands: the
  designer chose (a), lazy work and strict checks (2026-12-03).

## A value that holds only where a test holds loses the test on its way to Rust (found 2026-12-03, `old-forms-fix`)

The reactive page's `{ self[who for …]: name }`, its pairs from Rust, was the braces narrowed by
the walk's map-or-`NotUnique`: a map only where no id comes twice, and no value where one does.
The Rust kept one of two names instead of refusing those users, as Narrowing says a struct Rust
runs does. That page is right now (branch `unique-names`, 2026-12-04): braces whose walk on
`self` arrives from Rust are the map or `NotUnique` (155 (b)), as with pairs known while
compiling, so the page's `match` takes its `NotUnique` arm; the page is in the `self` form
again; `reactive_page::the_rust_and_the_evaluator_agree_on_an_id_given_twice` compares it with
the evaluator. Still open: the lowering dropped the test of a value that is something only where
a test holds. `lower.rs` makes the test for an output whose own value carries it
(`empty_tests`); where it was dropped between `db` and `top` (through `match` and `get`) was not
found, and no program known now shows it.
