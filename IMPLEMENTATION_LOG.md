# Implementation log

This file records the work of bringing the compiler in line with the book (`Language.md`).
It is written for someone who has not followed the work. "The book" is `Language.md`;
"section 14" is its list of what the compiler does not yet build. All work is uncommitted
and can be compared against commit `9efdee5`.

## Starting point (commit 9efdee5)

- `cargo test --workspace`: 71 tests pass, 0 fail.
- The compiler reads the book's notation for statements, structs, lists and `match`, but
  turns structs into the older notation the built-in library is written in. Most of
  sections 3 and 7 to 13 of the book are not built (see section 14 of the book as it was
  at that commit).

## Phases

(Each phase below says what was done, which section 14 items it closed, and the test
counts after it.)

### Phase 0: reading and planning

- A read-only review of the compiler concluded that the book's model cannot be reached by
  extending how structs are handled today. Today a struct with fields not yet given is turned
  into the older notation's "waiting" form, decided once where it is written; `..` fills in
  those fields rather than copying, structs are closed, and two statements about a name must
  nest. Each of these is the opposite of a rule in the book.
- Chosen approach: build the book's language as a **new pipeline beside the old one**. A new
  parser (`crates/graph-syntax/src/book/`) produces a syntax tree that follows the book's
  notation directly, and a new evaluator (`crates/graph-compiler/src/book/`) works out values
  from it. The new evaluator hands its results to the same layer the old one did (the
  "residual" steps that the Rust generator reads), so code generation and the runtime library
  are kept. The old pipeline and its 71 tests stay as they are until the new one can replace
  it under `graph!`.
- The questions the book leaves open were written to `OPEN_QUESTIONS.md`.
- The fixed entry point for tests of the new pipeline: `graph_compiler::book::compile_book`,
  with `show` (a value as the language writes it) and `type_of`.
- Note on tools: background jobs are normally made to work in a separate copy of the
  repository (a "worktree"). You asked for no worktrees, so files are written in the working
  directory itself.

### Phase 1a: parser and target tests (two agents at once)

- Parser for the book's notation (owner: one agent; files `crates/graph-syntax/src/book/`).
- Target tests: one test per claim of the book, marked "ignored" until the feature is built,
  and the units case study as an example library (owner: another agent; files
  `crates/graph/tests/book_*.rs`, `crates/graph/examples/units_book*`).

### Where the work is kept

The tools refuse to let this background job write into your checkout (`~/src/newlang`)
unless it works in a git worktree, and you asked for no worktrees or branches. Rather than get
round that guard, the team works in a plain copy of the repository at
`~/.claude/jobs/8d19ff31/tmp/newlang` (its `.git` is a copy too, so `git diff 9efdee5` works
there). Nothing is committed. A few files were written into your checkout before the guard took
effect (this log, `OPEN_QUESTIONS.md`, the first version of the parser and an empty
`crates/graph-compiler/src/book/mod.rs`); the copy has them too, in later versions. To bring the
work into your checkout, see the last section of this log.

### Phase 1a results: parser

- New parser for the book's notation: `crates/graph-syntax/src/book/` (`ast.rs` the tree,
  `parse.rs`, `show.rs` writes a tree back as text). Every code block of the book parses,
  except four that are not programs (an illustration of what `a * b` stands for, two blocks with
  `…` standing for something left out, and a REPL session). The test
  `crates/graph-syntax/tests/book_parse.rs` reads the book when it runs.
- Choices where the book is silent: ranges (`0..n + 1` is `0..(n + 1)`); `> 0`, `in xs` written
  where a value is expected; a minus written against a number is part of it; `pair.1` is refused
  with a hint to write `pair[1]`; any word may follow `.`, so `v.type` reads even though `type`
  is a word of the language.
- graph-syntax tests: 12 pass, 1 ignored (a test that prints every book program as read).

### Phase 1b/1c (started)

- Core evaluator for sections 2–6 (one agent, `crates/graph-compiler/src/book/`).
- The Rust side of stores (one agent, new crate `crates/graph-std`).
- The target-test agent from phase 1a continues.

### Phase 1a results: target tests

- 297 target tests, one per claim of the book, all marked "ignored" until the feature they
  check is built: `crates/graph/tests/book_core.rs` (174, sections 2–6), `book_lists.rs` (72,
  sections 7, 8, 10), `book_ops.rs` (24, section 9), `book_units.rs` (27, section 11 and the
  `given` example of section 13). Helpers in `crates/graph/tests/book_support/`. A test that
  expects "does not build" does not count "not built yet" or a syntax error as success.
- The units case study is an example library: `crates/graph/examples/units_book/units.graph`
  (section 11's program, copied line for line). The old `crates/graph/examples/units.rs` is
  untouched for now.
- 27 tests wait on an open question and say which. The test writer found more unclear places;
  they were added to `OPEN_QUESTIONS.md` as questions 12 to 17.
- Whole workspace after phase 1a: 71 old tests pass, 12 new parser tests pass, 297 new
  target tests ignored, 0 failing.

### Phase 1c results: the store library

- New crate `crates/graph-std` (Rust name `graph_std`, as the book writes it): the `Store`
  trait every store implements, and the library's stores: `VecList` (a list kept in a `Vec`, or
  in fixed memory for a list known when compiling), `PoolVec` (a fixed pool with no heap, to
  show a store for a small machine is possible), `Str`, a map store and a store for sets held as
  data. Design notes in `crates/graph-std/DESIGN.md`.
- Known values: stable Rust does not allow `const` code inside traits, so a known value is
  written by the generated code as a type, and each store says how to build its value from it
  as a constant. A store that cannot be built in `const` code is refused by Rust where it is
  used. A `HashMap` cannot be built in `const` code, so the map stores also have a fixed-memory
  form for known maps.
- A reusable checker tests any list store against the definition of a list on many values.
- 31 tests pass. Nothing in the compiler uses the crate yet (that is a later phase).
- New open questions: 18 (stores).

### Phase 1b results: the new evaluator, sections 2–6

- `crates/graph-compiler/src/book/` (about 5,000 lines): statements in any order and in
  pieces; exact numbers and separate floats (a float set holds no plain numbers); exact `/` and
  `%` need a divisor known not to be 0; `never` (empty sets build; an error only where a value is
  needed); open structs; given and computed fields; `&` between structs; `..` copying with
  replacement (`{ ..kitchen, w: 5 }` has area 20); scopes and name lookup as section 3 says
  (`{ n: n - 1 }` is `never`); conditions; lists kept as real lists with `first`/`rest`/`len`;
  taking apart; `tag`/`here`; `match` with every rule of section 5; structs that combine with
  themselves (`fact`); values not known when compiling, kept as the same "residual" steps the old
  compiler used, so the Rust generator can use them later.
- Checked by hand: `kitchen` shows `{ area: 12, h: 4, w: 3 }`, `{ ..kitchen, w: 5 }.area` is
  20, `(fact & { n: 20 }).value` is 2432902008176640000, the `Circle`/`Square` match gives
  "circle", `half` of 7 is `Odd`.
- `book_core.rs`: 149 of 174 target tests pass. The other 25 wait on open questions (1, 2, 6,
  10, 11, 4) or on later work (ranges, list parts, `.type`, `.graph`).
- Choices made where the book is silent: `show` writes every field, computed ones too, numbers
  first then alphabetical (the order the book gives for `fields`); a float is shown as
  `2.5.float`; comparing two different kinds of value gives `never`; a text's `len` counts
  characters. These are in open question 14.
- Whole workspace: 280 pass, 0 fail, 150 ignored.

### Phase 2 (started): three agents at once

- Lists, `for`, ranges, endless lists, the library of section 10.
- Operators and comparisons read from fields (section 9), and the units case study.
- The Rust side (section 12 with no `export`): every defined name becomes a Rust item, inputs
  and outputs follow from the struct, stores, `extern`, go-to-definition. For now behind a
  temporary macro `graph_book!`, so the old `graph!` and its tests stay as they are until the
  switch-over.

### Decision during phase 2: names in patterns follow Rust's rule

You decided (live) that a bare name in a pattern follows Rust's rule. Built as: in a `match`
arm or a `for`, a bare name that refers to a top-level name (a statement of the file, a `tag`,
a library name) is that name's set, so `Circle => …` and `Odd => …` are tests; any other bare
name makes a new name. You then asked me to edit the book myself, so I rewrote the passages that described the old
reading: section 4 ("Taking apart": the table and the paragraph on bare names), section 5
(the default arm, and the examples now write `Str =>`, `Circle =>`, `Odd =>`), section 9 (the
expansion of `a * b` uses `NotMine =>` arms) and section 10 (`NotUnique => 0.0`). The edited
book is in the working copy; your checkout's copy is unchanged until the work is brought
back. From here on, the working copy's `Language.md` is the one the team follows.

### Phase 2 results: lists, `for`, the library

- New: `book/lists.rs`, `book/forc.rs`, `book/library.rs`, and `book/library.graph`, the
  library written in the book's own notation (`List`, `Finite`, the library structs). Rust is
  used only for what the language cannot say (a number's `floor`, a text's `upper`, `format`).
- Built: lists seen as `first`/`rest`/`len` and kept as real lists; `List` and `Finite` as
  ordinary definitions, checked step by step (an endless list is a `List` but not `Finite`);
  `xs[i]` (also with `i` not known when compiling), ranges, slices; `for` in brackets and braces
  with patterns, conditions, several `in` parts and joins; `NotUnique`; endless lists and lists
  that mention themselves, worked out a member at a time (`powers[10]` is 1024, `facts[5]` is
  120); fields of values (`show`, `type`, text, list and number fields); `fields`/`keys` of
  structs whose fields are all given; `split`, `join`, `replace`, `format`, `same`, `get`; maps
  and sets held as data.
- Not built: `.graph`; asking `in` of an endless list; `Pow2` built by arithmetic; walking
  lists that arrive while the program runs; `wrap`/`saturate` (open question 1).
- `book_lists.rs`: 64 of 72 pass. `book_core.rs`: 160 of 180 pass.
- Slow: checking a long list against `List` copies the rest at each step (10,000 members take
  50 seconds in a debug build). To be fixed.
- New open questions 21 to 24.

### Phase 2 results: the Rust side

- `crates/graph-compiler/src/book/lower.rs` turns what the new evaluator leaves into what the
  existing code generator reads; `crates/graph-codegen/src/book.rs` adds stores (the Rust types
  that keep values), known values built in `const` code, and reading through stores. A
  temporary macro `graph_book!` runs the new pipeline; the old `graph!` is unchanged.
- No `export`: known numbers, text and Bools become constants; a struct with fields still to
  give becomes a Rust type that runs it, its inputs being the given fields something needs and
  its outputs the computed fields; struct definitions used as values become Rust structs, and a
  choice of structs an `enum`; `extern Reading = crate::…;` uses your own Rust type.
- Your efficiency check for `Step` holds: `run.out` compiles to one Rust `match` on the enum,
  each arm folded (`x + 1`, `x * 2`), and `kind`/`result` are not stored. The `pace` check waits
  for the operators work.
- `crates/graph/tests/book_rust.rs`: 12 pass, 4 ignored (kept fields and sources wait on
  question 11's points, list stores on question 18, `pace` on operators).
- Not built yet: kept fields (`next`), sources, list stores, `extern name: fn …`, `extern Name`
  for a name with no definition, library definitions as real items in `graph-std` (designed),
  structs that combine with themselves on values from Rust.
- New open question 25.

### Phase 2 results: operators and the units case study

- `book/opfields.rs`: every operator and comparison now goes one way. Each side's field
  (`add`, `mul`, `eq`, `cmp`, …) is asked with `{ left: a, right: b }`, and the two answers are
  combined as section 9's nested `match` (both `NotMine` gives `never`; two answers are combined
  with `&`). Numbers have these fields, provided by the compiler; when both sides are numbers
  the two answers are the same definition with the same inputs, so they are worked out once and
  known arithmetic is still done when compiling, with no special case.
- Comparisons: `==` reads `eq`, `<` and the others read `cmp` (`Unordered` makes all four
  false); the patterns `< 0`, `== a` read the same fields. A struct has no `eq` or `cmp` unless it
  gives them, so `{ x: 1 } == { x: 1 }` does not build.
- Rust's rule for names in `match` arms is built (six tests added).
- **The units case study (section 11) works**: `crates/graph/tests/book_units.rs` 26 of 27 pass:
  `trip / time` is 50 km/h with scale 5/18 and the right dimensions, `trip + extra` 13 km,
  `trip * trip` 156.25 km·km, `2 * trip` 25 km, `convert` 12500 m, `trip > extra` true, `close`
  true; `trip + time`, `trip + 1`, 20 °C times a length, `Length & { unit: hour }` and converting
  a length into hours are all `never`, and `trip == metres` does not build. The one ignored test
  waits on open question 2.
- `book_ops.rs`: 23 of 24 pass (`by_fields` waits on question 7).
- One old unit test of the new evaluator was changed: comparing a struct with no `eq` was
  expected to give an empty value; section 9 says it does not build, and it now does not.
- New open question 26, and a point added to question 14.
- Book, section 13 REPL: you decided the REPL shows the value itself (what is left), not its `show`; the example now asks for `(trip / time).amount` and `.unit.short_name` (question 27).

### Phase 2b results: values that arrive while the program runs (lists agent, round 2)

- `book/residual.rs`: a `for` over a list given by Rust becomes the runtime's map/filter step;
  a struct that combines with itself on values given by Rust becomes a generated Rust routine
  that repeats (`tri` of 100 gives 5050 when run); library fields on values not known yet
  (`trim`, `upper`, `split`, `join`, `replace`, `format`, `floor`/`ceil` of a quotient) become
  run-time steps.
- Speed: the rest of a list is now a view, nothing copied; checking 10,000 members against
  `List` takes about 0.45 s in a debug build (was 50 s).
- `in` on an endless list walks it until found; `.graph` gives the list of steps.
- New test file `crates/graph/tests/book_lists_rust.rs` (3 pass, run through Rust).
  `book_core.rs` 161 of 180 pass, `book_lists.rs` 65 of 72.
- Still missing: lists that arrive from Rust as an input can be counted but not yet walked,
  summed or sorted (the code generator needs to read the list store as a list — the Rust side's
  next step).
- New open question 28.
- Whole workspace: 520 pass, 0 fail, 41 ignored.

### Decision: `repr` and `display` instead of `show`

You decided (live) to follow Rust: `show` becomes two fields, `repr` (like `Debug`) and
`display` (like `Display`). Section 10 of the book now says: numbers, texts and Bools have both,
lists have `repr` when their members do, tags have `repr`, a struct has neither until it gives
them (like the operator fields), and `format`'s `{}` reads `display`, `{:?}` reads `repr`. The
REPL bullet of section 13 was reworded to match. (Question 27.)

### Phase 2b results: the Rust side, round 2

- Kept fields (`next`) work: Rust gives the first value, and each settle takes what `next`
  said at the one before.
- `extern name: fn (A, B) => C = path;` works (a struct with `of` and `value`; the Rust code runs
  as the program runs, never in the compiler), and `extern Name;` for a Rust type with no
  definition (values carried, nothing inside read).
- Lists in stores: a known list becomes a constant built by its store in `const` code
  (`VecList`), a list given by Rust is kept by the list store, `xs.len` and `xs[i]` read the
  store directly. The library's `extern List = graph_std::VecList;` line is in `library.graph`.
- Go-to-definition on a library name lands on an item in `graph_std::library` whose
  documentation is the library statement (the item is generated, so it lands on one line of
  `graph-std`, not on the statement itself; landing on the statement would need the library
  written inside a Rust file).
- **Your `pace` check holds**: the generated Rust is
  `PaceInputs { distance_amount: f64, taken_amount: f64 }` and one division
  `distance_amount / taken_amount`; nothing of the operator matching is left.
- Definitions that cannot become Rust items (for example `convert`, whose fields hold exact
  numbers) get a note in the generated code instead of stopping the build.
- `crates/graph/tests/book_rust.rs`: 18 of 24 pass. Not built: sources (question 11), list
  outputs, walking a list given by Rust with `for`, lists of structs or texts.
- New open question 29.
- Whole workspace: 440 pass, 0 fail, 43 ignored (counted before the lists agent's last round
  was added in; see the next count).
- Rust side, round 3: lists given by Rust can now be walked with `for`, summed and sorted, and
  a list made by `for` is given back to Rust as `graph_std::VecList`. Still not built: a list
  written out of run-time values (`[n, n]`), lists of structs or texts in a store.
  Whole workspace: 467 pass, 0 fail, 53 ignored.

### Lists agent, round 3

- `repr`/`display` built as section 10 now says; `show` removed. Tests in `book_lists.rs` that
  read `.show` were changed to `.repr`/`.display` for this decision (`show_writes_the_value_as_in_
  the_language` -> `repr_writes_the_value_as_in_the_language`, `show_is_a_text` ->
  `repr_and_display_are_texts`, `"show"` replaced by `"round"` in the reserved-names test) and
  four tests added.
- Fixed for stores: `Small: [Int32 for _ in Finite] & { len: <= 4 }; Small & [1, 2, 3]` is the
  list (it was `never`), and becomes a fixed pool built in `const` code; the length of a `Small`
  from Rust is known to be 0 to 4; list patterns on lists from Rust build.
- `book_lists.rs` 69 of 76 pass. New open question 30.

### Old tests moved to the book's notation (operators agent, round 2)

Six new files replace the old test files, test for test; the old files stay until the switch
of `graph!`: `book_examples.rs` (replaces `book.rs`: the current book's examples, sections 2
to 12), `features_book.rs`, `library_book.rs`, `spec18_book.rs`, `units_static_book.rs`,
`crates/graph-compiler/tests/spec_book.rs`. No test was dropped; tests of features not built yet
are kept and ignored with the reason. Where the book changed a meaning, the test now checks the
book's meaning:

- `{ a: a, b: b, ..sum }` (filling in fields) became `(sum & { a: x, b: y }).value`: inside
  braces `a: a` is now the field itself.
- `{ n: n - 1, ..fib }` became `fib & { n: m - 1 }` with `m` named by an arm; fib(30) became
  fib(20) to keep compiling quick (6765).
- Structs over `_` that added their fields no longer build (`_` has no `add`); they now say
  `Rational`, or an interface struct.
- Errors that are now not errors: `n: 30; n: 31` builds with `n` empty and a warning (was "two
  statements do not nest"); `v: Str; v: 3` builds with `v` empty; `m: { a: 1, a: 2 }` builds with
  `m.a` empty; an extra field given to a struct builds (was "unknown field"); `q: { x: 4, ..p }`
  builds with `q.x` 4 (`..` copies; was "does not nest"). Errors where a narrowing was written
  are now errors where the value is needed.
- Renamed error codes: arms that overlap, do not cover, or two defaults are all `E-MATCH`;
  `1 + "a"` is `E-NO-FIELD` (text has no `add`).
- Library pieces of the old notation, each re-expressed in the book's: `check` -> `match`;
  `quot` -> `(a / b).floor` (note: floored, so `-7 / 2` is -4 where the old `quot` gave -3);
  `Some`/`Optional` -> `T | None`; `Events`/`Kept` -> section 12's kept fields; `Source` -> `get`;
  `map`/`filter`/`fold`/`len`/`list.*` -> `for`, `.sum`, `.len`, `.sorted`, parts;
  `text.*` -> `split`, `join`, `.trim`, …; `entries` -> `.fields`; `one_of` -> `in [...]` or `|`;
  `push` (add at the end) -> `[0, ..ys]` (add at the front).
- Things the book no longer has, re-expressed or dropped: tags that carry a value -> plain tags
  or a struct; `#[rust(...)]` -> `extern Point = …` with a written store; `extern type` ->
  `extern T = path`; `export` -> not needed. Text `contains`/`find`/`substring`/`starts_with`/
  `ends_with` and `dissoc` have no counterpart in the book and are no longer checked.
- Choices of structs now have a field that tells them apart (`kind`), as section 6 requires.
- Fields named like library fields (`upper`, `sum`, `sorted`, `first`) were renamed in tests,
  since those names are reserved.
- Whole workspace: 521 pass, 0 fail, 87 ignored.

### Section 13 and the REPL (Rust-side agent, round 4)

- `book/left.rs`: what is left after compiling, written as source. For `pace` it gives the
  book's text except that the worked-out unit is named `pace_speed_unit` (a name cannot be
  worked out from the unit's `short_name`; the book calls it `km_per_h`) and fields come in
  alphabetical order. Each remaining step remembers the statement it came from, so the one
  division left in `pace` expands to the line of `Quantity`'s `div` that made it.
- The REPL: `cargo graph repl [file…]` (`crates/cargo-graph/src/repl.rs`). The book's session
  replays exactly; `:undo` takes back the last statement, `:drop name` every statement about a
  name; `:left name` and `:steps name` show what is left; a Rust function or a store that is
  your own Rust type is answered "waiting for its Rust". Tests in `crates/cargo-graph/tests/repl.rs`.
- Whole workspace: 521 pass, 0 fail, 87 ignored.
