# The optimizer, written in the language

Written 2026-11-27 for the designer. What is built is marked **Built**; everything else is a
proposal. Open points are questions 110 to 117 in `OPEN_QUESTIONS.md`.

## 1. Where this is going

The program a user writes is (almost) the compiler's tree. The goal (CLAUDE.md, "Where the
compiler is going"): the language optimizes that tree down to hardly anything, with passes
written in the language itself, then emits code for what is left.

- **Partial evaluation** is the heart of it. Whatever is known while compiling is worked out
  then; what is left, the **residual program**, is only what depends on inputs and events.
  The evaluator already does this (`v.graph` shows the residual steps of a value; book,
  "What is looked at is what is known").
- **Passes** rewrite the program as data into a smaller program as data, or choose how a part
  of it is made. The keep policy of DESIGN_EVENTS ("What is kept") and the removal of fields
  nothing reads are passes of this kind.
- **Lowering** turns the residual program into a small form close to what a Rust programmer
  writes: state, steps, enums, loops.
- **An emitter** writes that form as Rust. Rust is the target, by far, and must be very good;
  the existing generator (`crates/graph-codegen`) is the Rust emitter. A lowering is kept
  general only where that costs the Rust nothing. JavaScript (the browser side of a page)
  is a reasonable second emitter; nothing here is shaped for it beyond that.

**The principle: every decision is a setting you may narrow later.** Each choice a pass
makes (keep a step or work it out again, parallel or sequential, where rayon goes, a
threshold, an int width, an enum's layout) is a setting in a struct's `build`: un-narrowed
by default, which means the pass chooses, and narrowed by refining the struct, in plain
graphlang, in a file of its own, never touching the program's definitions. A profiler writes the same kind
of file. The program says what things are; the tuning file says how they are made; the
tests check both builds agree.

```graph
// app.graph: what the program means, untouched
Report: { rows: [Row; _], scores: [(score: { of: r }).value for r in rows],
          total: scores.sum, title: f"{rows.len} rows" };
Search: { query: Str, names: [Str; _], found: [n for n: == query in names].len };
Report.build.visible: true;           // Rust sees it (was `export Report;`)
Search.build.visible: true;

// tuning.graph: how it is made, by hand or by a profiler
Report.build.memoize:  Memoized;       // keep each step
Report.build.parallel: Parallel;       // walk the rows in parallel
Search.build.memoize:  Recomputed;     // cheap, asked often: no cells
Search.build.parallel: Sequential;     // and no threads
passes.parallel.at_least: 5000;        // the parallel pass's threshold
```

**Built (branch `build-settings`, 2026-11-28).** A path at the top of a file through `build`
is said about the name, not its values (question 117 (a), taken for every name, not only sets
that are not structs): `Report.build.memoize: Memoized;` is a setting of `Report` and narrows
nothing. It is read with what `Report`'s own braces write in their `build` (`Report: { …,
build: { memoize: Memoized } }`, a field like any other, question 115 (a)). So a name made
from `Report` does not get `Report`'s path settings, a set that is not a struct says its
settings the same way (`Count.build.visible: true;`), and so may a file of a name it
includes (`initial_current.build.visible: true;`), which `graph!`, `lint` and `run` all read
the same way (`settings.rs`). Narrowing the struct instead (the first build, `top-conditions`)
gave every value of a visible type a `build` field (in walks, `repr`, comparisons), made a
value made from a visible struct visible too, and changed how an input of such a type was
lowered.

How the tuning file reaches the program's definitions is question 113, **built**: the root
reads the program as two files, `include ["main.graph", "tuning.graph"] as main;`, so the
statements of `tuning.graph` are more statements of the program's own file and those about
`Report` are said about `Report`. The host says where `tuning.graph` is (`cargo graph
--tuning <file>`, a notebook's tab of that name); `graph!` lists its files itself,
`include ["app.graph", "app.tuning.graph"];`. A tuning file that narrows anything but a
setting is warned about (`W-TUNING-MEANING`). Built: `memoize` (section 5), `visible` and
`rust` (section 5, "`export` going"), `parallel` for walks (section 6).

Words used below:

| Word | Meaning |
| --- | --- |
| prelude | the library every program sees (`Int`, `List`, `get`, …) |
| postlude | the library part that reads the program and says how it is to be made |
| pass | a struct in the postlude that reads the program as data and gives choices |
| choice | data the generator obeys, such as "keep this step in a cell" |
| setting | a field of a struct's `build` that says how it is made, never what it means (`build: { memoize: … }`) |
| `build` | the one field of a struct that holds its settings, so they sit in one place |
| fact | something the compiler knows and a pass reads (a step's ops, whether Rust passes a value by value) |

## 2. One root file: `graphlang.graph`

**Built.** `crates/graph-compiler/src/book/prelude.graph` is now `graphlang.graph` (a pure
rename, then additions at its end). It is the prelude, then the program, then the postlude:

```graph
// … everything the prelude had …

include "main.graph" as main;          // the program, as one struct

Memoized: id;
Recomputed: id;
LRU: { capacity: Int: > 0 };
Memoization: Memoized | Recomputed | LRU;
Parallel: id;
Sequential: id;
Parallelism: Parallel | Sequential;
postlude: {
    properties: ["build"],
    visible:    { build: {}, value: … },   // Bool
    rust:       { build: {}, value: … },   // a Rust type's text, or None
    keeping:    { build: {}, …, value: { few: …, more: …, lent: … } },
    parallel:   { build: {}, …, value: { few: …, more: … } },
};
```

- **`main.graph` is the program being compiled.** `include "main.graph" as main;` means what
  `include … as` always means: the file's statements as one struct. `main.app` is the
  program's `app`. The evaluator does not work the program out twice: `main` is
  `{ a: ^a, b: ^b, … }` over the names of the program's own file, read where those names are,
  so each field is the program's own value (`eval.rs`, `load_main`). Names of files the
  program includes are not fields of `main`, as with any `include … as`.
- **No stages.** The three parts are one library; nothing is "before" anything. The postlude
  is worked out only when the generator reads it, so a program that exports nothing never
  works it out.
- **`events.graph`** is still read with it as one text (another agent is changing it); it
  becomes an `include` of `graphlang.graph` once the library's files are split.

The TODO named three things to settle:

1. **The program sees the names around it.** It sees the prelude, as before, and two new
   names, `main` and `postlude`. Every name of the postlude is a field of `postlude`, so the
   postlude adds one name a program can collide with, not one per pass (syntax question K's
   concern), and a program's own `postlude` or `main` hides the library's for the program
   only. A program that reads `main` reads itself; nothing useful comes of it.
   **Recommendation:** keep it so, and add a lint (`W-READS-POSTLUDE`) when a program reads
   `main` or `postlude`. A scope the program cannot reach would be a second kind of scope;
   the struct already hides the postlude's parts. (Question 110.)
2. **The `Sound` rule.** The evaluator found the library's rule by its name `Sound`
   (`eval.rs`, `module_rule`), which CLAUDE.md forbids. **Answered 2026-11-28 and built
   (branch `types-1`):** there is no single module rule; `Sound` and `module_rule` are gone,
   and a type that checks its values narrows the prelude's `Checked: { valid_if: true }`
   (DESIGN_TYPES §4–5). (Question 111.)
3. **Targets by included libraries.** The root does not change per target. What a program
   includes (`html.graph`) brings its own definitions and, later, its own passes: a library
   adds a pass by widening the postlude's list of passes (question 47's `^` rule, (b)).
   **Recommendation:** until question 47 is settled, the postlude lists every pass, and a
   pass about pages does nothing for a program with no page. (Question 112.)

## 3. What a pass is

A pass is a struct of the postlude. The generator narrows it with what it asks about and
reads its `value`, as a program narrows any computation:

```graph
(postlude.keeping: { build: <App's settings> }).value   // { few: Memoized, more: Memoized, lent: Memoized }
```

- **What it reads.** Today: the program through `main` (walked with `for k: v in main`, read
  with `get`), each value's residual steps through `v.graph` (`{ op, text, reads }`), and the
  facts the generator hands it as givens. Later: sets as data (question 93: `any_of`,
  `fields`, `conditions`, `rules`) and the program's syntax as data (stage 7 of the syntax
  plan: `Program`, `Unit`, `Step`), which let a pass see a definition's parts and rewrite
  them, not only choose.
  A pass must not work out the program's values to read its shape: found while building,
  `get` on a struct walks values, and a program with an endless list (`squares: [n * n for
  n in 0..]`) then has no answer. A pass reads names (`[k for k: _ in s]`), small settings
  it is given (`build`), and `graph`, which works nothing out.
- **What it writes.** Choices, as plain values: per struct, per field path, or per kind of
  step. The generator obeys them and decides nothing a pass could decide. A choice the Rust
  cannot honour (a recomputed text cannot be lent) is the pass's to avoid: its rule says so
  (`lent: Memoized`).
- **Warnings.** A pass may give `warnings: [{ code, at, message }]`, `at` the path of the
  field it is about; the compiler tells them at that field's line, and `// silence: W-…` on
  that line silences them, as it does today (`W-KEEPS-ALL` from the keep policy is the first).
  Not built.
- **Order and modes.** A pass's input is the program and the earlier passes' output, so the
  order is what each reads, not a list position: a pass that removes fields reads the
  program; one that chooses cells reads what is left. The mode (decided 2026-11-25, syntax question C:
  `CompilerMode: Debug | Release; mode: CompilerMode;`, `mode: Release;` in main) is read by
  each pass that cares: `Debug` keeps the generated Rust close to the program (no inlining,
  every step named), `Release` takes every pass. Not built.
- **Choosing a policy.** Two levels, both plain graphlang:
  - **Settings.** A struct narrows a setting in its `build` to choose for itself; un-narrowed,
    the setting is its whole set and the pass chooses (section 5). This is how a user, or a
    profiler, refines a finished program without changing what it means.
  - **Switching a pass.** `passes: { keep: false }` in main, read by the postlude through
    `main` with `get`, as it reads `mode` (syntax question G, option 1, taken). Adding a
    pass of one's own waits for the checker below and question 47's rule. Not built.
- **No magic.** The generator reads only data the passes give. What stays in Rust, and why:
  the parser (until it is self-hosted); the evaluator's core forms; the **facts** only the
  Rust side knows (a value's Rust form, whether a step is a few operations or a walk); the
  emitter, which writes tokens; and a fixed **checker** of the passes' output (every kept
  step's reads are kept; every choice names something that exists), so a wrong pass is a
  compile error, not wrong Rust.

## 4. How correctness is checked

A pass may change what the Rust costs, never what it gives. For each pass:

- **Its choices, on small programs**: the choices for a program, as data (`crates/graph/tests/optimizer.rs`).
- **Agreement**: the same program compiled under each choice gives the same outputs for the
  same inputs (CLAUDE.md: generated Rust may differ in form, and tests check the two agree).
  For `memoize`, a program is built three ways (left to the pass, `Memoized`, `Recomputed`) and
  each output compared after each change of input.
- **The checker** above, on every compile, once there are passes that remove things.
- **Targets**: where a pass changes the default Rust, its target in
  `crates/graph-codegen/tests/targets/` is written first.

## 5. The first setting: `build: { memoize }`

The designer (OPEN_QUESTIONS 79): "a property on all structs for users customizing elements
of the emitted implementation. The first to consider is memoization. `memoize: Memoize |
Recompute | LRU {depth: PositiveInt}`", and "you can even write your whole app, and then
later, refine your types to include these memoize as like a profile driven optimizer would
emit, regular, easily read graphlang."

```graph
App: { n: Int32, m: Int32, double: n * 2, label: f"{n} items" };
App.build.visible: true;

// later, from a profiler or by hand:
App.build.memoize: Memoized;
```

**Built** (`Memoized` and `Recomputed`, for structs Rust runs; renamed from `Memoize`,
`Recompute` and `Keeping` on branch `build-settings`, the "x is …" rule):

- `Memoized`, `Recomputed`, `LRU: { capacity: Int: > 0 }` and `Memoization` in the postlude
  part; `postlude.keeping` reads the struct's own `memoize` (the generator gives it the
  struct's settings, `settings.rs`: its own `build` met with the paths that say its settings,
  `{}` when nothing does; the program's values are never walked), and when it says none, or
  `LRU`, chooses: a few
  operations on a value Rust passes by value are worked out again (a cell costs about what it
  saves), more work is kept, a lent value (text, list, struct) is kept to be lent.
- The lowering asks the pass once per struct Rust runs (`lower.rs`, `postlude_keeping`) and
  hands the generator a `Keeping` (the Rust side's name for the choice); the generator (`lazy.rs`) works out each step's kind (its
  facts) and does what the choice for that kind says.
- `postlude.properties` lists `build`: a struct's `build` is said to the compiler, so it is
  not an output in Rust (no `App::OPTIM` constant, no getter).
- Left to the pass, the Rust is what it was before: the rule moved, it did not change.

The designer's points to settle, with the answers taken here:

- **Not narrowed means the compiler chooses.** Built so: an un-narrowed `memoize` is not given
  a value; the pass reads that `build` has no field of that name and chooses. No default.
- **Refining later, as plain graphlang.** Statements about one name in one file combine, so
  `App: { build: { memoize: Memoized } };` anywhere in main refines `App` (and
  `App.build.memoize: Memoized;` is a setting of it from any file that sees it). From another file it needs
  question 47's rule (a file adding a piece to an included definition): today a statement
  about an included name makes a new name. **Recommendation:** a tuning file is the one that
  includes the app (`include "app.graph"; App: { build: … };` does not refine; it hides),
  so take question 47's widening rule, or let `main.graph` include `tuning.graph` after the
  app as pieces of the same file. (Question 113.)
- **Meaning never changes.** Tested: three builds of one program agree.
- **Two kinds of keeping.** A struct Rust runs keeps each field of one value (the `OnceCell`
  today): that is `Memoized`. A memo table, answers kept across many values of one definition
  keyed by their givens (`fib: { n, value: … }` asked for many `n`), is `LRU: { depth }`
  (bounded). **Decided (a), built** (the table on branch `build-leftovers`): `Memoized`
  is per value; `LRU: { capacity: Int: > 0 }` is the table, bounded. Said of a definition that
  asks for its own answers as the program runs (`Term::Call`), `postlude.answers` reads it:
  `Memoized` an unbounded table (a `HashMap`, so no fourth member `MemoTable`), `LRU`
  graph-std's `Lru`, `Recomputed` none; left alone, none for a work that asks once (a chain)
  and `LRU: { capacity: 65536 }` for one that asks more (the pass is given `calls`). The
  generator writes such a definition as a `fn` that calls itself with its table, the struct
  keeping the table in a `RefCell` lent by a method (target `answers.rs`). Name `capacity` rather than `depth` (what LRU
  caches say, and `depth` reads as recursion depth); `Int: > 0` rather than a new
  `PositiveInt`. (Question 114.)
- **One place: `build`** (the designer: "maybe they're all in a 'optim' substruct so they're
  easier to sequester in one place", then "yes build is good"). Every implementation setting, `memoize` now and
  `parallel`, thresholds and representation later, is a field of one struct, a struct's
  `build`: `fib: { build: { memoize: LRU: { capacity: 1000 }, parallel: Sequential } };`.
  - **Rust outputs**: `postlude.properties` is `["build"]`, so the lowering leaves `build` out
    of the struct's inputs and outputs (built: no constant, no getter, nothing in
    `…Outputs`). The pass is given the struct's `build` (`{}` when it writes none) and walks
    only that small struct, never the program's values.
  - **Walks, `data`, `repr`**: a struct that writes `build` has it as a field, so
    `for k: v in s`, `data`, `repr` and the derives meet it. **Recommendation:** leave it so
    in the language (no special case in `for`; `Closed` allows it, since the struct writes
    it), and let `data` and `repr`, which are written in the prelude, leave out the
    postlude's `properties` by reading that list, as they read `notation` today. Built
    (`data`; `{:?}` through the view's `data_fields`).
  - **A user's own field `build`**: in a struct Rust runs it is read as settings. The postlude
    refuses one that is not a struct of known settings, with an error naming the field and
    saying `build` is the compiler's (built: `E-SETTING`, against `postlude.settings`). A program that wants a data field of that name renames it: one name
    taken, not one per setting (question 115).
- **Steps inside a struct.** `memoize` is per struct; the pass's choice is per kind of step.
  A field that wants its own choice is a struct of its own (`speed: Quantity: { …, build: {
  memoize: Memoized } }`). Per-field settings (`build: { fields: { total: { memoize:
  Recomputed } } }`) are possible later.

### What the postlude reads from `build`, and `export` gone

The designer (2026-11-27, names settled 2026-11-28): the settings group is `build`, and the
`export` keyword goes: whether Rust sees a name is a setting (`visible`), and so is the Rust
type that keeps a set's values (`rust`). Nothing is visible to Rust unless a program says so.
A program on events needs none of it (its inputs and outside things make `App`, `In` and
`Out`).

**Built (branch `build-settings`, 2026-11-28).**

| Was | Now | Read by |
| --- | --- | --- |
| `export trip;` | `trip.build.visible: true;` | `postlude.visible` |
| `export App: { … };` | `App: { … }; App.build.visible: true;` (or `build: { visible: true }` in its braces) | `postlude.visible` |
| `export Window = graph_std::PoolVec<u16, 8>;` | `Window.build.rust: "graph_std::PoolVec<u16, 8>";` (and `.visible`) | `postlude.rust` |
| `export Int32 = i32;` (the prelude) | `Int32.build.rust: "i32";` | `library::rust_types` (the library's text) |
| (the pass chooses) | `App.build.memoize: Memoized;` | `postlude.keeping` |
| (nothing) | `App.build.parallel: Parallel;` | `postlude.parallel` (section 6) |

- Every pass has the shape `postlude.keeping` has: the lowering gives it a definition's
  settings (`settings.rs`, `settings_of`: its own `build` met with the paths at the top of a
  file that say its settings, `{}` when nothing does) and reads its `value`. It never walks
  the program's values, so a program with an endless list is safe.
- `postlude.visible` is `build.visible` when said, else `false`; `postlude.rust` is
  `build.rust` when it is a text, else `None` (the compiler's own choice of store). The
  lowering's set `exported` is the names whose `postlude.visible` is `true`, found when the
  program is checked (`check_names`, after every name's value is worked out, so a program on
  events is not worked out before its log is given); the stores are the names whose
  `postlude.rust` names a type. Nothing downstream changed: the generator reads `exported`
  and the stores as before.
- The parser refuses `export` (`E-SYNTAX`) with what to write instead and a fix
  (`x.build.visible: true;`, `X.build.rust: "…"; X.build.visible: true;`). `export` stays a
  word of the language so that the message can be given.
- A set that is not a struct (`Window: [UInt16; <= 8]`, `Int32`) says its settings with the
  same path (question 117 (a)); so does every name, struct or not (above, section 1).
- The library's own (`Int32.build.rust: "i32";`, `F64.build.rust: "f64";`, `List.build.rust:
  "graph_std::VecList<_>";`) are read from its text (`library::rust_types`), as its `export`
  lines were: the library's statements are not checked as a program's. `F64` and `F32` are
  kept as Rust's floats by the evaluator because their `build.rust` names them (CLAUDE.md's
  exception for Rust primitives; `floats_agree_with_rust`). Two whole numbers that fit `i64`
  are worked out in Rust's `i128` (`ops.rs`), and `sized_ints` checks the sized sets'
  operators against Rust's `checked_…` (branch `build-leftovers`).
- The tools that ask before compiling (the REPL's Rust panes, the runner, `graph!`'s check
  for a program on events that also shows names) read the settings from the text
  (`settings::visible_in_text`, `rust_in_text`): a path or a `build: { visible: true }` in
  braces.

## 6. Configuring passes, and an execution strategy

The designer: "the optimizer passes should probably be able to be configured and cognizant of
parallel independent calculations, and able to spit out an execution strategy somehow."

**Configuration is plain graphlang**, at three levels, each read by the passes through
`main` as `memoize` is:

- **per definition**: a setting in the struct's `build` (`memoize`, and `parallel` below);
- **per pass**: `passes: { keep: { window: 100 }, inline: false };` in main, one field per
  pass, each the pass's own settings (an un-narrowed setting is the pass's choice);
- **per mode**: a pass reads `mode` and picks its defaults from it (`Debug`: nothing
  parallel, nothing inlined, every step named; `Release`: every pass).

A profiler's output is the same statements written by a program (question 113).

**Independent work is visible.** The language has no order: two fields that do not read each
other, directly or through others, may be worked out in either order or at once. The residual
steps (`v.graph`: each step's `reads`) are the dependency graph, so a pass can find:

- **independent fields** of one struct (`a: heavy(xs)`, `b: heavy(ys)`, neither reads the
  other): two tasks;
- **a walk whose members do not read each other** (`[f(x) for x in xs]`, a filter, a sum):
  a parallel map or reduce (each member's work reads only its member), or a SIMD loop when
  the work is a few operations on numbers;
- **a fold** (`Recurrence`, a list that reads its own earlier members): sequential, unless its
  step is associative (a sum, a max: the prelude's laws say so, `holds`), then a parallel
  reduce.

**The strategy is data** the generator obeys, like `memoize`'s choices:

```graph
App: { xs: [Float64; _], ys: [Float64; _], a: (score: { of: xs }).value, b: (score: { of: ys }).value };
App: { build: { parallel: Parallel } };   // or Sequential; left alone, the pass chooses

// what the pass gives for App (sketch)
{ steps: [
    { at: ["a"], on: Task },       // a and b at once (rayon::join)
    { at: ["b"], on: Task },
    { at: ["a", "of"], on: Items }, // inside a: a parallel map over xs (par_iter)
] }
```

- **The setting.** `build: { parallel: Parallel | Sequential }` on a struct, beside
  `memoize`; un-narrowed, the pass chooses. `Parallel` says "where
  the work is independent and big enough", never "change what it means".
- **Cost thresholds.** Parallel work costs a task's start (microseconds) and its memory
  traffic; a pass that splits tiny work makes the program slower. The pass takes a step to
  a task only when the facts say it is big: a walk of a list that arrives (its length not
  known, or known above a bound, `passes: { parallel: { at_least: 10000 } }`), a step that
  walks or recurses; never a few operations on numbers. A list known to be short (`[T; <=
  64]`) stays sequential. The bound is a setting of the pass, the facts (how much a step
  walks) come from the compiler.
- **Rayon is the executor** (the designer: "could just use rust's rayon"). The strategy is
  only where rayon's two tools go, and whether the crate uses rayon at all:
  - a `for` over a list whose members' work is independent: `par_iter().map(…).collect()`,
    `par_iter().filter(…)`, `par_iter().sum()` for a reduce the laws say is associative;
  - independent fields or steps: `rayon::join(|| a(), || b())` (more than two: nested joins
    or `rayon::scope`).
  - rayon is an optional feature of `graph-std` (`parallel`), turned on only for a program
    whose strategy uses it: a program with nothing parallel has no rayon in its build
    (pay for what you use).
  - Constraints the generator keeps: a step kept in a cell (`memoize`) that tasks on two
    threads read is a `OnceLock`, not a `OnceCell` (which is not `Sync`), so a struct that
    runs anything in parallel is `Sync` and pays for it, and one that does not pays nothing;
    what tasks share must be `Send`/`Sync` (the generated types are plain data, so they are;
    a store named with `X.build.rust: "path";` that is not makes the pass choose sequential, with
    a warning); `join` costs a task's start, so tiny work stays sequential (the threshold
    above, or the struct's `build.parallel`); and a build for a target without threads (`no_std`, the
    book's sensor chapter; wasm without threads) gets the sequential code, whatever the
    strategy says: the target is a fact the pass reads.
  - A few operations over a fixed-size array of numbers stay a plain loop, which Rust's
    auto-vectoriser takes (SIMD without a crate).
- **Events.** A run handles one event to the end before the next (DESIGN_EVENTS, "A run");
  inside a run, the watches and pieces that answer one event may be independent, but their
  order is the log's order, so a parallel run must merge what they send in that order. Not
  before the single-thread runtime is done.
- **Tests.** The sequential form is the meaning. Each program built with `parallel: Sequential`
  and with `parallel: Parallel` gives the same outputs, the same refusals and the same events in
  the same order; a float sum in parallel is the one place where the two may differ (the
  order of additions), so a parallel reduce of floats is chosen only for a reduce the
  prelude's laws say is associative for that type (whole numbers, not `Float64`), unless the
  struct narrows `parallel: Parallel` itself, which then accepts the difference (a warning,
  `W-FLOAT-ORDER`, says so).

Built (branches `build-settings`, `build-leftovers`): the setting, and the pass's choices per
kind of walk (`few`, `short`, `more`, `floats`) with `at_least` (64, rayon's `with_min_len`);
maps, filters, tests of every member and sums of a walk at once; `W-FLOAT-ORDER`. Not built:
a program's own `passes`, independent fields as `rayon::join` (a demand-driven struct works
each field out when it is read, so running two at once needs a reader that asks for both and
`Sync` cells; TODO.md), and a strategy as data naming what runs where (section 8, step 5).

## 7. Candidate passes, in order of value

| Pass | What it does | Where it belongs |
| --- | --- | --- |
| keep policy (DESIGN_EVENTS) | each reader of a growing list keeps only what can still matter; `W-KEEPS-ALL` | the language: a pass reading each `Recurrence`' patterns and `history[k]` reads; the runtime and generator obey its table. Another agent builds the runtime now: its rule table should be the pass's output. |
| `memoize` (built) | cell or recompute, per kind of step | the language; facts from Rust |
| dead fields | a field nothing listed reads is not made | the language once steps are data; today `plan()` in Rust prunes by reachability |
| constants | what is known is worked out while compiling | the evaluator (it is partial evaluation itself); a pass only chooses `const` versus a getter |
| inlining | a step one reader reads is worked out in it (`lazy.rs`: hosted, placed) | the language, as a choice per step, once steps have paths |
| representation | int widths, `Ratio` sizes, `Cow`, enums | facts in Rust (ranges, Rust types); a pass may choose between forms the facts allow |
| folds | a `Recurrence` kept as one running value; a scan keeps its last member | the language, by pattern on the program as data (TODO, "an optimizer pass for plain comprehensions") |
| execution strategy (section 6) | independent fields as tasks, parallel walks, SIMD | the language, from the dependency graph and cost facts |

## 8. The road

What can be written in the language **now**: choices over named things (structs, fields)
from `main` (`get`, and walks by name), over residual steps from `v.graph`, and over facts the generator hands
in (built: `memoize`). The keep policy can be written now in the same way, the generator
handing it each reader's facts (deepest pattern, deepest `history` read, a whole walk).

What needs **sets as data** first (question 93): passes that look inside a set (which
alternatives a union has, a struct's fields and conditions, a number's interval), such as
choosing an enum's layout, an int width, or proving a field is always one value.

What needs **syntax as data** first (stage 7: `Program`, `Unit`, `Step`): passes that rewrite
rather than choose: removing fields, inlining, fusing loops, folds. Then the checker, then
the generator reading a residual program instead of terms.

Order: (1) the keep policy as a pass, on this pattern; (2) the mode and pass switches;
(3) warnings from passes; (4) sets as data; (5) the program's steps as data, with the checker;
(6) dead fields and inlining moved from `plan()` and `lazy.rs` into passes; (7) the execution
strategy (section 6); (8) lowering to a small form the Rust emitter reads.

## 9. What other compilers do

- **GHC**: Core-to-Core passes (simplifier, specialisation, worker/wrapper) over a small typed
  core; users add `RULES` pragmas (rewrite `map f . map g` to `map (f . g)`) and `INLINE`
  pragmas: properties that change cost, never meaning, as `memoize` is.
- **Lean, Racket**: macros and elaborators are written in the language; Racket's `#lang`
  is a whole language as a library, close to `graphlang.graph` being the language.
- **MLIR**: passes are pattern rewrites over one data form at several levels ("dialects"),
  lowered step by step; a pass declares what it reads and what it leaves.
- **Zig**: `comptime` runs ordinary code while compiling; what is known is worked out, what is
  not is residual: partial evaluation, as here.
- **Rust**: MIR passes (const propagation, inlining, dead code) in the compiler, chosen by
  `opt-level`; `#[inline]` and `#[cold]` are properties.
- **Leptos, Solid**: `create_memo` versus a plain closure: the memoization choice written
  where the value is made, as `memoize`.
