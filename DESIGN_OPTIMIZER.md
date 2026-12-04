# The optimizer, written in the language

Written 2026-11-27 for the designer. What is built is marked **Built**; everything else is a
proposal. Open points are questions 110 to 117 in `OPEN_QUESTIONS.md`.

## 1. Where this is going

The program a user writes is (almost) the compiler's tree. The goal (CLAUDE.md, "Where the
compiler is going"): the language optimizes that tree down to hardly anything, with passes
written in the language itself, then emits code for what is left.

- **Partial evaluation** is the heart of it. Whatever is known while compiling is worked out
  then; what is left, the **residual program**, is only what depends on inputs and events.
  The evaluator already does this (the REPL's `:left` shows what is left of a name; book,
  "Seeing what is left").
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
Report: { rows: [Row; _], scores: [(score: { row: r }).value for r in rows],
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

- **What it reads.** Today: the program through `main` (walked with `for [k, v] in main`, read
  with `get`), the program's text as data (`file.program`: what each definition reads), and the
  facts the generator hands it as givens. Later: sets as data (question 93: `any_of`,
  `fields`, `conditions`, `rules`) and the program's syntax as data (stage 7 of the syntax
  plan: `Program`, `Unit`, `Step`), which let a pass see a definition's parts and rewrite
  them, not only choose.
  A pass must not work out the program's values to read its shape: found while building,
  `get` on a struct walks values, and a program with an endless list (`squares: [n * n for
  n in 0..]`) then has no answer. A pass reads names (`[k for [k, _] in s]`), small settings
  it is given (`build`), and `graph`, which works nothing out.
- **What it writes.** Choices, as plain values: per struct, per field path, or per kind of
  step. The generator obeys them and decides nothing a pass could decide. A choice the Rust
  cannot honour (a recomputed text cannot be lent) is the pass's to avoid: its rule says so
  (`lent: Memoized`).
- **Warnings.** A pass may give `warnings: [PassWarning; _]` (`{ code, at, message, help }`),
  `at` the path of the field or setting it is about; the compiler tells them at that line,
  and `// silence: W-…` on that line silences them, as it does today. **Built** (branch
  `optimizer-passes`, section 10): `W-KEEPS-ALL` from the keep policy, and `W-FLOAT-ORDER`,
  moved from the lowering into `postlude.parallel`.
- **Order and modes.** A pass's input is the program and the earlier passes' output, so the
  order is what each reads, not a list position: a pass that removes fields reads the
  program; one that chooses cells reads what is left. The mode (decided 2026-11-25, syntax question C:
  `CompilerMode: Debug | Release; mode: CompilerMode;`, `mode: Release;` in main) is read by
  each pass that cares: `Debug` keeps the generated Rust close to the program (no inlining,
  every step named), `Release` takes every pass. **Built** (section 10): `mode` and
  `CompilerMode` in the library, `postlude.mode`; left alone, each pass chooses as in `Release`.
- **Choosing a policy.** Two levels, both plain graphlang:
  - **Settings.** A struct narrows a setting in its `build` to choose for itself; un-narrowed,
    the setting is its whole set and the pass chooses (section 5). This is how a user, or a
    profiler, refines a finished program without changing what it means.
  - **Switching a pass.** `passes: { kept: false }` in main, read by the postlude through
    `main` with `get`, as it reads `mode` (syntax question G, option 1, taken). Adding a
    pass of one's own waits for the checker below and question 47's rule. **Built** (section
    10): `postlude.switch`, for `kept`, `parallel` and `inlining`; another name is
    `E-SETTING`.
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
    `for [k, v] in s`, `data`, `repr` and the derives meet it. **Recommendation:** leave it so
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
other, directly or through others, may be worked out in either order or at once. What each
definition reads, in the program's text as data (`tooling.graph`'s `tool_names`; no value has a
field that lists its steps, OPEN_QUESTIONS 131), is the dependency graph, so a pass can find:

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
App: { xs: [Float64; _], ys: [Float64; _], a: (score: { xs }).value, b: (score: { xs: ys }).value };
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
maps, filters, tests of every member and sums of a walk at once; `W-FLOAT-ORDER`. Branch
`optimizer-passes` (section 10): a program's own `passes: { parallel: { at_least: n } }` and
`parallel: false`, and `W-FLOAT-ORDER` given by the pass. Not built: independent fields as
`rayon::join` (a demand-driven struct works
each field out when it is read, so running two at once needs a reader that asks for both and
`Sync` cells; TODO.md), and a strategy as data naming what runs where (section 8, step 5).

## 7. Candidate passes, in order of value

| Pass | What it does | Where it belongs |
| --- | --- | --- |
| keep policy (DESIGN_EVENTS) (**built**, section 10) | each reader of a growing list keeps only what can still matter; `W-KEEPS-ALL` | the language: `postlude.kept` (the generator's readers of inputs) and `postlude.past` (the runtime's copies one step ago), given the facts Rust finds; the runtime and the generator obey their tables |
| `memoize` (built) | cell or recompute, per kind of step | the language; facts from Rust |
| dead fields | a field nothing listed reads is not made | the language once steps are data; today `plan()` in Rust prunes by reachability (a fact, not a choice: section 10) |
| constants | what is known is worked out while compiling | the evaluator (it is partial evaluation itself); a pass only chooses `const` versus a getter |
| inlining (**built** per kind of step, section 10) | a step one reader reads is worked out in it (`lazy.rs`: hosted, placed) | the language: `postlude.inlining`, per kind of step (`once`, `fused`), obeyed by `plan()`; per step once steps have paths |
| representation | int widths, `Ratio` sizes, `Cow`, enums | facts in Rust (ranges, Rust types); a pass may choose between forms the facts allow |
| folds (**built** for rules, section 11) | a rule that reads its own members a few keys back is one loop over that window (`fib`: two locals); a `Recurrence` kept as one running value; a scan keeps its last member | the language: `postlude.folds` (the evaluator's choice) and `postlude.members` (the Rust's), given how the rule reads itself (`RuleReads`, a fact the evaluator and the lowering find); the `Recurrence` already keeps its newest (`postlude.kept`'s `KeptValue`) |
| execution strategy (section 6) | independent fields as tasks, parallel walks, SIMD | the language, from the dependency graph and cost facts |

## 8. The road

What can be written in the language **now**: choices over named things (structs, fields)
from `main` (`get`, and walks by name), over the program's text as data, and over facts the generator hands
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

Where it stands (2026-12-01): (1), (2) and (3) are built (section 10); (4) is built (DESIGN_TYPES
§2–5); (5) is not (the program's *text* is data, DESIGN_TYPES §6, but not its residual
steps); (6) is built as far as a choice per kind of step allows: inlining is
`postlude.inlining`, and dead fields stay a fact of `plan()` (section 10 says why).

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

## 10. The passes built on branch `optimizer-passes` (2026-12-01)

The designer: take every recommended path, in section 8's order. What was built, and the
choices taken while building it (no question needed; recorded here).

**One way to ask a pass** (`crates/graph-compiler/src/book/passes.rs`). A pass is asked
`(postlude.<part>: { …given })` and gives `value` and, when it has them, `warnings`. The
lowering asks with the evaluator it compiled the program with (`Ev::pass_answer`); the event
generator, which reads the program as written, asks through a `Postlude`: the program made
with nothing checked (`Checks::None`: its names are worked out only when a pass reads them,
through `main`), the facts given as a text of the language (`{ readers: [ … ] }`), the answer
read back as data (`events::Data`). The texts are kept as long as the evaluator
(`Ev::pass_givens`): it knows a literal by where its tree is.

**(1) The keep policy** (DESIGN_EVENTS "What is kept"), two parts of the postlude:

- `postlude.kept`, for the generated Rust. The generator finds each reader of an input (a
  topic, a thing's `received`) as it lowered it before (`Form`), and what working the field
  it is read in out at chosen counts shows (the old `find_sums`, `find_flips`, `find_sets`,
  `find_drops` and `settle`'s test, now facts: `sum_candidates`, `flip_candidates`,
  `set_candidates`, `row_flag`). It hands the pass one `ListReader` each: `at` (the field's
  path), `reads` (`CountRead`, `SearchRead`, `WindowRead: { newest }`, `NewestRead`,
  `WholeRead`) and the Bools `summed`, `parity`, `started`, `row_flag`, `derived`. The pass
  gives a `Kept` for each (`KeptCount`, `KeptSum`, `KeptParity`, `KeptFlag`, `KeptDropped`,
  `KeptNewest: { count }`, `KeptValue`, `KeptNothing`, `KeptWhole`; no union of them is
  named, to add fewer names every program sees), which the generator
  obeys; a choice that does not keep what the reader reads, or rests on a fact not found, is
  `E-POSTLUDE` (the checker of section 3, for this pass: a wrong pass is an error, never
  other Rust). Left alone, the choices are the generator's of before: every target writes
  the same Rust.
- `postlude.past`, for the evaluator's runtime: which fields of a value one step ago are kept
  as data (the old `Keep::keeps`). The runtime finds, from the program's text, each field's
  facts (`PastField`: `copies`, `written`, `read`, `alone`, `reads_copies`) and keeps the
  fields the pass names, at its last `steps` steps.
- **Choices taken.** The facts are found in Rust, the choices made in the language (section
  3's "facts the generator hands it"): finding how a field reads a list needs the generator's
  own lowering of the field (its environments, what it worked out at chosen counts), which is
  not data yet (section 8 (5)). The kinds of read and of keeping are top-level sets, as
  `Memoized` is (a union of ids written as fields of one struct is not read as a union yet,
  DESIGN_TYPES §6). A fact that a sum folds several counts is per count; the generator folds a
  sum only when the pass chose `KeptSum` for every count in it. The derived test (a `match`
  whose value after any event is a few operations on values kept already) is found after
  `new()` is worked out, so the generator asks the pass about each such reader then, one by
  one, in the order the old test ran (each depends on the ones before). Readers first found
  after the pass is asked keep what they read as written, and are asked about for the
  warnings and the checker (`keep_policy_rest`). The choices read back by their names
  (`KeptSum`), as `Memoized` is: they are the postlude's protocol with the generator, not a
  program's names.
- **A walk of the whole input** was not built in the generator; it is now `KeptWhole`: every
  event, newest first (a `VecDeque` with no bound, `const fn new`), with `W-KEEPS-ALL` at the
  field. Target first: `events/log_all.rs` (`[n.text for n in notices]`), agreeing three ways.
- **The runtime's past keeps two steps**, said by the pass: `history[2]` and further are
  worked out from their steps where they are read, and for a value that reads the rest of
  the program that is what it means today (OPEN_QUESTIONS 102.2): keeping more steps would
  change answers, so the depth is not a cost the pass may trade. Facts are per field name
  over every value the runtime runs, where the old rule looked at each value's own literals:
  a field of the same name in another value is kept too when one value's statement reads a
  copy, which costs memory, never an answer. The runtime's choices do not follow `mode` or
  `passes`: the evaluator is the meaning.
- **Not built.** The runtime still keeps every event of an input (TODO.md "Inputs keep every
  event"); the generator's facts would let it, once the runtime lowers reads as the generator
  does. The facts as `Syntax…` data read by the pass itself waits for the program's steps as
  data.

**(2) The mode and the pass switches.** `Debug`, `Release`, `CompilerMode` and `mode:
CompilerMode` in the library (syntax question C as decided); `postlude.mode` is the program's
own `mode` when it is a `CompilerMode`, else `None` (a program's `mode: Mode;` of its own set,
the thermostat's, says nothing to the compiler). `postlude.switch: { name }` gives `said` (the
program's `passes.<name>`, `Missing` when it says none) and `on` (what is said, else not in
`Debug`). `postlude.passes` lists the passes a program may name, `postlude.unknown_passes` the
names it says that are none (`E-SETTING` at that line); `postlude.compiling` (`mode`,
`passes`) is what a tuning file may say without `W-TUNING-MEANING`.

- **Choices taken.** `Debug` switches off the passes that fold, drop or inline (`kept`'s
  refinements, `inlining`); a pass the program switches on by name is on in `Debug` too.
  `Debug` changes nothing a definition says itself (`build.parallel: Parallel` still runs at
  once), and `parallel`'s default is `Sequential` already; `passes: { parallel: false }`
  switches every walk to one thread, whatever a struct says (a target with no threads), and
  `passes: { parallel: { at_least: n } }` is the threshold (TODO's "a program's own
  `at_least`"). `memoize` does not follow the mode: a cell or not names no step. Left alone,
  every pass chooses as before: no target changed.

**(3) Warnings from passes.** `PassWarning: { code, at, message, help }`; `Ev::pass_answer`
reads them; `span_of_path` finds the line (a path at the top of a file that says it, else the
field it leads to in the name's braces); a code must be one of `silence::WARNINGS`
(`E-POSTLUDE` otherwise). `W-FLOAT-ORDER` moved into `postlude.parallel` (given `name` and
`sums_floats`), at the line that says `Parallel`, as before. `W-KEEPS-ALL` comes from the
event generator, which `graph!` cannot show; `cargo graph lint` asks it
(`graph_codegen::app_warnings`) for a program on events and tells its warnings with the
compiler's (`silence::with_late`, so a `// silence: W-KEEPS-ALL` is no `W-SILENCE-UNUSED`).

**(4) Dead fields and inlining.**

- **Inlining** is `postlude.inlining`, a choice per kind of step, the same for every struct
  (`Cx::inlining`): `once`, a step one other step reads, and `fused`, a list a loop makes that
  one walk reads (walked with it, never made). `plan()` obeys it: `Named` makes such a step a
  slot (a getter or a cell of its own; under a guard, worked out where its guard holds, as any
  slot). Left alone, both `InlinedStep`, the Rust of before; `mode: Debug;` or `passes: {
  inlining: false }`, both `NamedStep`: every step named, as section 3 says of `Debug`. A choice
  per step waits for steps with paths (section 8 (5)).
- **Dead fields stay a fact.** `plan()` makes what the roots (the outputs) read, and nothing
  else: a step nothing reads cannot be written as anything Rust uses, so there is no choice to
  move. Which fields are outputs is the postlude's already (`postlude.properties` leaves
  `build` out). A pass that removes fields from the program (section 8 (5)) waits for steps as
  data and the checker.

**Agreement.** Every target writes the same Rust as before (the mode and passes left alone);
the new target `events/log_all.rs` agrees three ways (`events_agree`); `Debug` and `Release`
builds of a struct agree with the evaluator (`optimizer.rs`); the pass's choices are tested on
facts (`optimizer.rs`: left alone, `Release`, `Debug`, switched off, switched on in `Debug`, a
program's own `mode`).

## 11. Folds: a recurrence in a loop (branch `folds-pass`, 2026-12-02)

**Built.** A rule that reads its own members only a few keys back (`fib[n: Nat]: UInt64: match n
{ 0 => 0, 1 => 1, _ => … fib[n - 1] + fib[n - 2] … }`) is a recurrence with a
fixed window: its member at `n` needs only the `window` members before it. Read at a key that
arrives from Rust, it is one loop from the least key up, the window in locals (target
`rule_folds.rs`, written first):

```rust
fn fib(at: u16) -> u64 {
    let (mut back1, mut back2) = (0u64, 0u64);
    for n in 0..=at {
        let v = match n { 0 => 0, 1 => 1, _ => back1.checked_add(back2).unwrap_or(0) };
        (back1, back2) = (v, back1);
    }
    back1
}
```

Read at a key known when compiling, the evaluator works the members out from the least key up
too, keeping only the window of those it passes and the ones the program reads: constant memory
and no deep recursion.

- **The fact** (`RuleReads: { back: [Int; _], other: Bool, from: Int | None }`): for each read
  the rule makes of its own members at its key less a whole number, that number; whether it
  reads them any other way; the least key when its keys are every whole number from it on. The
  lowering finds it in the rule's template (`Cx::asks_back`: each `Term::Call` of the template
  at its given less a constant; `Cx::whole_from` of its key's set); the evaluator in what the
  rule writes (`rules::rule_reads_written`: `fib[n - c]`, with a name an arm of a `match` on
  the key gives standing for the key).
- **The passes.** `postlude.folds: { build, reads }` gives `Folded: { from, window }`, the
  window the greatest read back, when nothing reads another way, the keys have a least, and
  the rule's `memoize` says nothing; else `None`. `postlude.members: { build, calls, reads,
  by_value }` is the Rust's choice: `folds`' when the pass is on (`passes: { folds: false }`
  and `mode: Debug` switch it off, as for every pass that folds) and the members are numbers
  or Bools (`by_value`); else `answers`' (a table or none, as before). The evaluator asks
  `folds` only, once per rule: its cost is the meaning's, so `mode` and `passes` do not change
  it (as `postlude.past`).
- **The checker.** A `Folded` whose `from` is not the fact's, or whose window is less than a
  read back, or for a rule that reads itself another way, is `E-POSTLUDE`, in the lowering and
  in the evaluator; the generator finds each ask in the loop at `back{c}` and refuses (a bug)
  one its window does not keep.

**Choices taken while building it.**

- *The base keys are not peeled.* The loop works every key out from the same `match`, the
  first arms included: the keys below `from + window` are those the rule answers without
  reading itself (the evaluator already refuses a read below the least key, so the arms that
  read are narrowed past it). Peeling them (`(a, b) = (0, 1)`, then only the last arm) would
  need the base arms' keys proved to be the first `window` keys and the recurrence written
  backwards; LLVM peels a loop's first iterations itself.
- *Locals start at the members' zero* (`0u64`, `0.0`, `false`), which no arm reads: the
  `match` reads `back{c}` only at keys the loop has passed. A recurrence of members with no such
  zero (a struct, a text) is `by_value: false`, so `answers` chooses for it (TODO).
- *An explicit `Recomputed` is obeyed* (each member worked out again by recursion), as
  `Memoized` and `LRU` are: the program said how its members are kept. A `Folded` setting
  (`build.memoize: Folded`) is not added: left alone the pass folds where it can, and a fold
  where the facts do not allow it would only be an error.
- *The window has no bound.* A loop over `w` locals costs `w` moves a step; no window found in
  a program is large, and a table costs more for any.
- *The evaluator's fold is a warm-up of the rule's own `kept`*: before working out the member
  at `K`, the members from just past the greatest key whose window is kept up to `K - 1` are
  worked out in order (each reads only members kept), and those worked out there are let go of
  once the window has passed them; a member the program read itself stays. A member with no
  value stops the warm-up, and the read goes on as it would have. What a member is never
  changes: a fact read wrongly from what is written costs work, never an answer.
- *A rule no longer keeps each number it is read at as a name* (`RuleV::keys_of_names`,
  decided once per name for a page's attributes): a position spelt as a name (`fib.5000`'s
  read path for a whole-number key) is decided each time, or memory grew with every key a fold
  passed.

**Over lists (branch `rules-d`, 2026-12-02, for question 144).** A rule keyed by lists that
reads itself at its key's rest (`running[xs: [Int; _]]: match xs { [] => …, [x, ..rest] => {
before: running[rest], … } }`) is a recurrence too, its keys counted by their
lengths from `[]`: the fact's `back` holds, for each read at a name a `match` on the key gives
the rest after `c` members (`[x, ..rest]`: 1), or at `key[c..]`, that `c`, and `from` is `0`.
The evaluator (`rules::rule_at_list`) works the members at the key's tails out from `[]` up,
keeping the window of them by length (`Ev::list_folds`); a read of the rule at a tail while it
does so is the kept member, found by the tail's length before the key is checked against the
rule's set (which walks the list). A member that is a struct has its fields worked out as it is
made (`work_fields_out`), while the member before it is kept: read later, a field would ask
for a member the window has let go of and work the recurrence out again from `[]` (that made
`running` over 4 000 members run out of steps; 20 000 now take 0.2 s in a debug REPL).

*Left (TODO, "Folds: what is left"):* the Rust of a recurrence over lists, and of members that
are structs (`by_value: false`, so `answers` still chooses); a recurrence over a list that grows
with events (a topic Rust appends to) as one kept value stepped per new member, which is what
removing `Recurrence` (144) needs; the evaluator keeps no member of a rule in a run on events
(`vol_on`), so there it recurses over the whole list each step.

## 12. The evaluator's cost: by design (branch `eval-speed`, 2026-12-02)

The designer: "the efficiency is still way way off what it needs to be". Twelve rounds of local
fixes (IMPLEMENTATION_LOG, `ev2-speed` to `folds-fix`) each found one cliff, and none closed the
gap: `parse.graph` reading the 140 KB prelude takes 52 s (debug) and peaks near 3 GB, where a
hand-written Rust parser takes about a millisecond and an ordinary tree-walking interpreter
running `parse.graph` would take well under a second. This section measures why, says what the
evaluator should be instead, and plans the way there. **Built** marks what this branch built.

### 12.1 What was measured

Release `textbench` with frame pointers, `perf`, and counters of each kind of work (added for
the measurement, taken out again); the prelude's text as at c2831329, `(parse: { text: input,
path: "x" }).statements.len`. A *step* is what the budget counts (`Ev::spend`): each expression
worked out (`eval`) and each piece of set work one level deeper (`deep`: a meet, a fit, an
inclusion).

| parsing 10,000 chars (19 statements, about 1,560 tokens) | count | per token |
| --- | --- | --- |
| steps (expressions worked out + deeper work) | 2.84 M + 1.95 M = 4.79 M | 3,070 |
| field reads / of them found kept / worked out | 1.68 M / 1.08 M / 0.61 M | 1,080 / 690 / 390 |
| structs made | 455 K | 290 |
| — braces written (`{ … }`, `make_struct`) | 187 K | 120 |
| — meets of two structs (`D: { … }`, `pos: SyntaxPos` given a place) | 160 K | 100 |
| — a definition's fresh copy, read as a set (`top_ref`) | 104 K | 67 |
| structs needed (`need_struct`) / checked field by field (`struct_state`) | 168 K / 121 K | 108 / 78 |
| twin keys made / found (`twins.rs`) | 147 K / 4.7 K (3%) | 94 / 3 |
| meets / going the long way (`meet_inner`) | 1.30 M / 1.02 M | 830 / 650 |
| fits / going the long way (`fits_inner`) | 1.31 M / 0.54 M | 840 / 350 |
| names looked up by their spelling / scopes pushed | 1.22 M / 0.75 M | 780 / 480 |
| instructions | 13.2 G | 8.5 M |

At 30,000 chars (81 statements) the counts are 4.4 times these (21.2 M steps, 2.09 M structs,
56.8 G instructions, 4.5 s, 339 MB the most held, 293 MB held at the end, 202 K structs alive).
The lexer alone (`lex.graph`, 10,000 chars, 1,559 tokens): 970 steps, 67 structs and 126 fields
worked out a token; 60,000 chars take 29.7 G instructions, 2.1 s.

**What one step costs.** 56.8 G instructions over 21.2 M steps: about **2,700 instructions a
step**, 210 ns. An ordinary tree-walking interpreter spends 20 to 50 instructions on a node.

**How many steps a token takes.** The lexer's algorithm, as `parse.graph` writes it, is about 45
uses of a definition a token (`(parse_longest_in: { … }).value` for each kind and each prefix
length, `join`'s recursion over the prefix's chars, `parse_past`, the token's struct). The
evaluator makes 67 structs and takes 970 steps a token for them, about 21 steps a use; an
interpreter takes about 6 (a frame, its givens bound, the body's few nodes). Parsing (the
descent and precedence climbing over 12 ranks) is about 120 uses a token at 25 steps each.

So the gap is the product of two factors, neither a cliff: **4 to 5 times the steps** an
interpreter would take for the same written algorithm, and **50 to 100 times the cost of each
step**. (A third factor, the algorithm itself against a hand-written lexer, is the program's:
`longest_in` joins every prefix again; that is `parse.graph`'s to change, not the evaluator's.)

**Where the time goes** (`perf`, self time): no function above 6%; `field_statements` 5.5%,
`meet_inner` 3.2%, `eval_inner` 2.8%, `meaning_narrowed` (a name by its spelling) 2.7%,
`twin` 2.1%, `field_end` 1.9%, `lookup_held` 1.8%, `field_begin` 1.8%, `Memo::insert` 1.6%,
`V::clone` 1.4%, a struct let go of 1.2%, `mentions_place` 1.1%, `read_noted` (the lints' reads)
1.0%, … ; the C library a quarter of all cycles (the allocator about 10%, `memcmp` of names
about 8%). Every part of a field's work costs a little; together they are the 2,700
instructions.

**Where the memory goes.** Not terms (772 at 30,000 chars) nor memo tables as such: **structs
kept alive**, about 1.4 KB each with their memos, pieces and scopes, 202 K at the end of 30,000
chars. A struct holds the scope its braces were written in, and each step of the lexer and the
descent is written inside the step before, so a token holds the chain of steps that made it;
the collector (`collect.rs`) empties the memos cycles hold but cannot cut a scope (a struct's
pieces never change). Memory grows with the work done, not with the data kept: the whole
prelude holds 1.45 GB (release), 2.9 GB resident in the debug test.

**What runs for values that are already one known value.** For a token (a struct of known
texts and numbers), each use of a definition still:

- meets every given field with the set its definition declares, through the general `meet`
  and `fits`: of 1.02 M long meets, 243 K are a number or a text met with `Nat`, `Int` or
  `Str`, 350 K are something met with `_` (each field's statements begin from `_`), 100 K are
  a view of chars met with `[Str; _]`, 57 K a list met with `List`; each long meet passes
  twelve checks for templates, exports, sets that write `has`, listed sets, maps, floats and
  automata before its last `match`;
- makes up to three structs (the braces, the meet with the definition, a fresh copy of each
  definition read as a set) where one would do;
- makes a twin key (every given field worked out and hashed: 3% are ever found again);
- checks the struct field by field (`struct_state`) where it is needed;
- brackets every field's work with the bookkeeping of what is off: the ways to read (memo keys
  with prefixes), fields asked again inside a choice (`active`), the event runtime's log
  (`vol_push`), places, lints' reads, `busy_hits`, `fields_working`;
- looks every name up by its spelling through the chain of scopes, comparing texts.

Terms and fact tracking cost nearly nothing here (none are made); the cost is the general set
operations and the bookkeeping around each field.

### 12.2 The suspicion, tested

*"The evaluator pays its set machinery even where every value is known; a known list built
member by member is checked against `Cons`/`List` by walking it."* Half right.

- **Lists**: since `folds-fix` a list's check against `List` is kept by list and found again
  (at 10,000 chars, 3 K checks made, 25.6 K found kept); not where the time goes. What was a
  walk is the spread: `[..^toks, t]` is short for the walk `[m for part in [toks, [t]] for m in
  part]`, and the evaluator stepped it member by member (a scope, a pattern, the body) at every
  token, so a statement of `n` tokens cost `n²/2` member steps: 5% of all instructions.
  **Built**: below.
- **The set machinery on scalars and structs** is the larger part: the meets above are 21% of
  all steps, and each is the general operation.
- **The rest is not "set machinery" at all** but the field's own bookkeeping and the cost of
  a name and a struct, which every value pays, known or not.

### 12.3 The design: known values as an interpreter knows them

The meaning stays where it is: the same statements, the same sets, the same answers, every
library field worked out from what the library writes. What changes is how a value that is
known is held and how a step that touches only such values is done. Every candidate below is
representation, not meaning; each is checked against the general evaluator.

| | what | expected gain (from §12.1) | risk to meaning |
| --- | --- | --- | --- |
| A | **Names resolved once** where they are written: a name of the braces is a slot number, of braces around it a (depth, slot), of a file or the library a definition's number, of an arm or a `for` a local's number. Kept by the literal, resolved the first time it is read. Only a scope whose names depend on a value (`..x` copies, the `Refined` frame of `A: B`) keeps the lookup by spelling. | `meaning_narrowed`, `lookup_held`, `key_of`, `has`, `written_field` and most of `memcmp`: 15–20% | none (lexical scope is already static there; a narrowed name, `Frame::Narrowed`, is a second slot) |
| B | **Structs with slots**: a struct made of literals of known shapes holds its fields as a vector indexed by slot, not a memo keyed by text; the ways to read other than the plain one keep a second, rarely used table. | `Memo::insert`, `get_first_spelt`, the key tables: 5–8% | none |
| C | **One struct a use** of a definition: `(D: { a: x }).f` made as `D`'s pieces and the given values directly, no braces struct, no meet struct, no fresh copy; a definition read as a set is met as it is (its pieces), copied only where the meet is that definition itself. | 2 of the 3 structs a use, their meets and drops: 10–15% | low: the meet's results are the same pieces; places and `:` checks must be carried as `refine` does |
| D | **Facts by construction**: a value carries the declared sets it has been met with (a token's `lo` met with `SyntaxPos` once, a list met with `List` once); meeting it again with the same set is the value. A known scalar in a set of scalars, a list in `List`, anything in `_`: decided before any of the long meet's checks. | most of the 1 M long meets: 10–20% | none where the fact is a meet already made (the answer kept, as `list_fits` does for lists) |
| E | **Checks and twins where they decide something**: a struct whose givens are known values and whose definition's other fields were found to have values for every value of those givens' sets needs no check of its own (`strict_memo` already decides some definitions once); a twin key only for a definition whose keys are found again (a count kept by the definition, sampled, so a definition met again later is keyed again). | `twin`'s 2% plus the keys' hashing, part of `struct_state`: 5–10% | low (twins and checks only save work or say "empty"; sampling must never lose an "empty") |
| F | **The plain way as its own loop**: in the plain way of working out known values (`tail_mode`), a field's work skips the bookkeeping of what is off (events, ways to read, lowering for Rust), decided once a request rather than at each field. Where a nested part leaves the plain way (a choice made as the program runs), it pushes what that part needs. | `field_begin`/`field_end`, the stacks: 5–10% | medium: today a field begun in the plain way is seen by a nested part that is not (`active`, `kind_of_given`); that must be kept |
| G | **Expressions compiled to closures once** a literal is first used: the `match` on the expression's kind, the arms' patterns and the names resolved (A) are made once; each step runs a closure over slots. | `eval_inner`, `eval_match`, `stacker` checks: 10–15% | none (the same rules, in the same order) |
| H | **Scalars as Rust's**: `Int` arithmetic in `i64`/`i128` (already, `ops.rs`), texts as `Rc<str>` views (already), Bools as tags (already); numbers not behind an `Rc<BigRational>` when they fit `i64`. | allocation for numbers: 2–4% | none (CLAUDE.md's exception, with agreement tests) |
| I | **An arena per request** for the structs a request makes and lets go of, and **a known struct that reads nothing more holds no scope**: once every field of a struct is a known value and nothing it holds can be worked out again in its scope (no copy or meet of it is pending), its pieces are its values. | allocator 10% of cycles; memory from ∝ work to ∝ data kept (the prelude's 1.45 GB to tens of MB) | medium: a copy `{ ..x, f }` works `x`'s fields that read `f` again in `x`'s scopes, so a struct may let go of its scope only for fields that read no other field (`settled_fields` already decides this for copies) |
| J | Interning field names (`Sym(u32)` in the syntax tree) | the remaining `memcmp` | none; touches `graph-syntax` and every `BTreeSet<String>` |

A to G multiply: together they take a step from about 2,700 instructions toward the 50 to 100
an interpreter with sets as a fallback should cost, and C to E take the steps a use from about
21 to under 10. That is the 50 to 100 times §12.1 asks for; none alone is.

**What is not a candidate**: answering a library field natively (`join`'s `text`, `List`'s
`len`, a regex set's membership written in the library), however much faster. Where a
library definition is slow by its own algorithm (`longest_in` joining each prefix again), the
library's text changes, as a program's would, and its meaning is re-checked.

### 12.4 The plan

The right fix is **a rewrite of the evaluator's core step**, not more local fixes. The core
today is one `eval` over `V` that is both the interpreter and the set reasoner. The plan keeps
the set reasoner as it is and puts a known-value interpreter in front of it:

1. **Shapes and slots (A, B, J).** Each literal gets a shape when first used: its field names
   in slot order, each field's statements, each name in them resolved. `StructV` keeps its
   pieces (the set reasoner reads them) and gains a slot vector the plain way reads and writes.
   Checked by running every test with both the slot vector and the memo, comparing.
2. **Compiled expressions (G)** over shapes: a closure per expression node, made once per
   literal; the plain way runs them; any closure meeting a set of many values (a `Ty`, a
   `Union`, a term) returns to the general `eval` with the same expression and scope, so
   nothing the set reasoner does is lost.
3. **One struct a use, facts by construction, checks and twins where they decide (C, D, E)**:
   in the compiled form, a use of a definition is one frame; its givens' declared sets are met
   once per (set, value) and remembered on the value.
4. **Memory (I, H)**: an arena per request; known structs let go of their scopes.

Each stage is measured on the prelude's parse, the lexer, `html.graph`'s check and TodoMVC's
lint, keeps every generated Rust target byte for byte, and passes the agreement tests. The
budget's steps stay the unit (`parse_graph_reads_the_prelude_within_its_cost` lowers its
ceiling as each stage lands).

**Built on this branch** (the parts that pay without the rewrite; IMPLEMENTATION_LOG, "The
evaluator's cost: by design"):

- *A spread of known lists is its members in turn* (`listsets.rs`, `members_in_turn`): in the
  plain way, where every part of `[a, ..xs, b]` is one value or a list kept as its members
  (or a view of one) and every member one value (a scalar, a struct, a list of such), the walk
  the spread is short for gives each member as it is, so its value is those members side by
  side, made without stepping the walk. Otherwise the walk is worked out as before.
- *Anything met with `_` is itself, a known scalar met with a set of scalars, a list kept as
  its members met with `List` and the chars of a text met with `[Str; _]` are decided at once*
  (`Ev::meet`): every check of the long way passes `_` by and its last arm gives the other
  side; a number or text with `Nat`, `Int`, `Str` is the long way's `fits` first check; the
  last two are facts by construction (D) for the two sets every step of `parse.graph` meets.
- *The texts that begin with a text asked whether they are one text* (`Ev::fits`): never all of
  them, some exactly when that text begins with the prefix (the lexer's `f"{p}{Str}" is
  LexemeSymbol`, asked of each symbol).
- *A ceiling on the prelude's parse* (`slow::parse_graph_reads_the_prelude_within_its_cost`):
  80 million steps and 60 s (the debug test: 14.5 s).

Together (after merging `operators-c`): the whole prelude's parse 28.1 → 25.1 s release, 350 →
302 G instructions, 100.1 → 71.3 M steps, heap 1.83 → 1.60 GB; lexing 60,000 chars 29.0 → 27.7
G; TodoMVC's lint and `html.graph`'s check about 1% (their cost is the check of each
definition and the lowering, §12.1's per-step cost, not these meets). As expected from §12.1:
local fixes take the steps down and leave the cost of a step; the targets need §12.4.

### 12.5 Stage 1 built: names kept once, shapes (branch `eval-core-1`, 2026-12-03)

**Built** (A, B and J of §12.3, as far as each measured as a win; IMPLEMENTATION_LOG, "The
evaluator's core, stage 1"):

- **J: every name of the syntax tree is kept once.** `ast::Name::name` is a `Sym`
  (`graph-syntax`, `book/sym.rs`): one copy of each spelling for the process, compared and
  hashed as a number, read as its text (`Deref<Target = str>`), ordered as its text (a sorted
  set of names is in the order it was). `Sym::of` finds the name of a text read from a `Sym`
  by its address alone; any other text is looked up. The library's tree read when the
  compiler is built makes its names once.
- **A, B: a literal's shape.** Each literal (`Lit`) has a `Shape` made with it: the names it
  writes in slot order and, for each, the statements about it. A field's work goes straight to
  its statements (`field_statements`, `statements_each_pieces`, `says_alone`,
  `one_statement_only`), where it compared every statement's left with the field's name; whether
  a struct has a field (`has`, `written_field`, `only_field`, the noted reads) compares numbers.
- **B: a struct's memo keyed by numbers.** `Memo` is keyed by `MKey` (the field's `Sym` and the
  char of the way it was read): a few fields are a short vector looked along by two numbers,
  many a hash table. The fields being worked out, the active fields, an arm's memo and a tail
  read hold `Sym`s.
- **A: names looked up by number.** A braces' names (`Group::syms`, kept with its texts by
  `set_names` and `add_name`), the names an arm, a `for` or a rule gives (`Locals`, keyed by
  `Sym`), a pattern's binds and the members every struct has are looked for by number
  (`meaning_narrowed`, `lint_copied_name`, which no longer holds each scope it looks through).
- **Found on the way, not part of the design:** each struct made with rules in its braces
  looked for the definition holding the rule by comparing the line and column of the rule
  with every definition's statement (`definition_holding`), and a line and column of a place
  in a long line is a count of its chars: 20% of the instructions of the prelude's parse
  (its input is one line). Now found once a rule (`Ev::rule_owners`).

**Measured, not kept:** each struct holding the scope of its braces made last (a weak
reference, so that a struct's fields after the first find it): no fewer instructions, 6%
more heap. **Not built, and why:** a slot vector indexed by a struct's own slots. A read
finds a field kept in its struct's memo by looking along a few keys of two numbers; a slot
number would have to be found first in the shapes of the struct's pieces, which is the same
look. A name resolved where it is written to a (depth, slot): the scopes a name is looked
through are not the same at every read (a `match` arm's narrowing, a copy's names, the
`Refined` frame of `A: B`), so a resolution would have to be checked at each read; with every
scope's names compared as numbers, the look through the scopes is about 3% of the time.

**What it gives** (release, capped, book-implementation-wip at f99f05a7 against this branch):
the prelude's parse 149.8 → 103.5 G instructions (of which about 30 G the rule owners, the
rest stage 1: about −14%), cycles −18%; lexing 60,000 chars −12% instructions, −8% cycles;
`html.graph`'s check −6% and −7%; TodoMVC's lint −4% and −6%; the tiny program −3%. Steps
unchanged (39.5 M): stage 1 makes a step cheaper, not fewer. That is about half of what §12.3
expected of A, B and J (15–30%): the names were cheaper than §12.1's `memcmp` suggested (a cache
of keys by address, `key_cache`, already shared most of them), and what is left of a step's
cost is the bookkeeping around a field, the twin keys and checks, the meets and the allocator
(C to F and I), none of which names touch. Stage 2 (G) is next; C to F are where the steps a
use of a definition takes come down.

### 12.6 Stage 3 built, stage 2 not (branch `eval-core-2`, 2026-12-03)

**Built** (C, D, E and F of §12.3, each measured alone and kept only as a win; IMPLEMENTATION_LOG,
"The evaluator's core, stage 3"). The steps are nearly the same (39.6 → 39.3 M on the
prelude): like stage 1, these make the work around a step cheaper, and take away work no step
counted.

- **C: one struct for `D: { … }`.** Braces written right of a definition (`(next: { cs
  }).size`) are met with it as they are made (`make_struct_on`, `def_with_braces`): the meet
  is `D`'s pieces then the braces' piece with the `:` kept (`StructV::refines`), as `refine`
  makes it, with no struct of the braces alone and none of `meet`'s long way. Only where
  nothing that long way asks first could decide otherwise (`joins_braces`: neither side a
  template nor a set that writes `has`, `D` no set of lists, braces that say something, no
  copy, rule or `self`, nothing lowered for Rust or read by a host). One step of the budget, as
  the meet's. The definition read as a set (`top_ref`, `t: ParseToken`) is still copied: the
  copy is cheap, and a meet that gives the other side at once (D2 below) did not pay.
- **E: twin keys where they decide something.** A struct's key (`twins.rs`) is made for every
  value of a definition only while at least one key in 32 is found again (`TwinCount`, by the
  definition's first literal; every key for the first 64); below that, one value in 16, so a
  definition whose values begin to be met again is keyed again from its next hit, with room
  for as many keys again. Only in the plain way (`tail_mode`) and for structs none of whose
  literals writes an `id` (a twin is that value's thing). A key only saves work: a value not
  keyed is worked out as its own. On the prelude's parse 3% of keys were found; `join`'s
  values alone made 83 K keys at 30,000 chars, none found again.
- **D: facts by construction.** A value made with every piece of a struct set is in it
  (`fits_struct`, `own_piece`: each of the set's statements, rules and conditions is one of its
  own, so nothing is asked). A list's being one value (`V::is_value`) and its having a value for
  good (`value_state`) are kept on the list (`ListV::known`): both were walks of every member,
  at each field and each struct holding the list.
- **Proofs under an arm's facts kept** (`prove_in_arm`): with no other local fact, what is
  proved depends only on the global facts, which only grow, and on the arms' facts; kept by
  the goal and those facts while the global facts are as many. Learning the arms' facts again
  for each field read inside an arm was a third of TodoMVC's lint (bounds of `F64` and
  `Int32` as exact rationals).
- **F: the plain way's bookkeeping.** A field's memo is looked at once where nothing could
  change it before the second look; the literals that write a field found by a loop; the
  scopes of braces kept in 64 places found from the struct, its braces and the scope around
  (`braces_scope`; it kept the last 4); the names of files and of the library found by number
  (`Ev::index_of`, cleared wherever those tables change); a place's being a thing's kept on the
  place; a pattern's names looked for by number; a set's field names not copied to be ordered;
  a struct missing a field of a set told so before the set's key is made.
- **Automata** (`regex.rs`): the pairs of states of two automata walked by one byte of each
  class both tell apart, with a fast hash (the same reachable pairs, so the same answers; the
  shortest text of a message is still found byte by byte).

**Measured, not kept:** a meet where one struct's every piece is the other's, decided before
the long way (D2: `t: ParseToken` given a token): −0.3% on the prelude, +0.1% elsewhere.

**Not built: stage 2 (G).** Compiling expressions to closures removes the `match` on an
expression's kind and the walk to its parts. After stage 3, `eval_inner` and `eval` together
are about 7% of the prelude's parse (their own instructions, `perf`, frame pointers), and the
rest of a step is the work a closure would call just the same: a field's work and its memo
(`field_statements`, `field_begin`, `field_end`, 20%), the struct made and met, the scope
looked through, the collector (4%). A closure per node saves part of the 7%; it does not pay
for a second form of every expression that must agree with `eval`.

**What it gives** (release, capped; book-implementation-wip at 044f1c70 against this branch
merged with it; the prelude's text and `html.graph` as at f99f05a7):

| | before | after |
| --- | --- | --- |
| the prelude's parse | 39.6 M steps, 104.9 G instructions, 51.4 G cycles, 9.5 s, heap 688 MB | 39.3 M steps, 83.6 G (−20%), 42.7 G cycles (−17%), 7.9 s, heap 621 MB |
| lexing 60,000 chars | 23.8 G, 9.6 G cycles, 1.85 s, heap 65 MB | 17.6 G (−26%), 7.4 G cycles (−23%), 1.43 s, heap 51 MB |
| `include "html.graph"` and `x: 1 + 2;` | 1,586 M, 622 M cycles, 125 ms | 1,506 M (−5%), 589 M cycles, 118 ms |
| TodoMVC's lint | 11.41 G, 4.28 G cycles, 0.84 s | 7.83 G (−31%), 3.27 G cycles (−24%), 0.65 s |
| `x: 1 + 2;` | 114.0 M | 106.5 M (−7%) |

The targets (the prelude under 1 s, TodoMVC under 100 ms) are still 8 and 6.5 times away.
What is left is spread as §12.1 found it, a little thinner: no part of the evaluator above 11%
of the prelude's parse, a field's work about a fifth, the scope of braces made for each
struct's fields (`braces_scope`, 3%, a miss for most structs), meets and fits about a tenth,
the collector 4%, the allocator about a tenth. The large remaining lever is how many steps a
use of a definition takes (about 20), which these changes did not touch: each declared set of
a definition is worked out again at each use (`n: Nat`, `cs: [Str; _]`, `t: ParseToken`, a
step and a scope each), and every field of a needed struct is worked out by its check
(`struct_state`), read or not. Cutting those is a change of how a use is worked out (a use as
one frame of its definition's fields, its declared sets met once per definition and value),
which is §12.3's C and D taken further than this branch could check against the general
evaluator; and I (an arena, known structs letting go of their scopes) for the allocator and
the memory.

### 12.7 A use of a definition, fewer steps (branch `eval-core-3`, 2026-12-03)

**Built** (each measured alone, release, capped, instructions exact; kept only as a win;
IMPLEMENTATION_LOG, "The evaluator's core: fewer steps a use"):

- **A `match` on a value asks no arm below the one it takes, and keeps that arm's names**
  (`eval_match_in`, `kept_binds`). In the plain way (`tail_mode`) the arms below the first the
  value fits are not walked: nothing read whether they fit (`take_nth` and the lint read only
  the arms above it). The names the taken arm's pattern made while the arms were tried are
  given to the arm (`take_arm`), where its pattern was walked a second time. The prelude's
  parse (20,000 chars) −7% steps, −5% instructions.
- **A use's declared sets met once where they are written** (`kept_set`): the right of a
  statement (or the left of its `S: e`) written only with names of the library and of the
  language, literals, `|` and `[S; _]` (`set_form`: `n: Nat`, `doc: Str | None`, `cs: [Str;
  _]`, `value: Nat: …`) is worked out once and kept by where it is written, held with its
  statement (a key is an address: kept only while the statement is). A name's value is given
  again through `top_ref`, so a struct is a new value of its definition at each use, as reading
  the name makes one; a set that holds structs is not kept (its parts are told apart by where
  they are kept, `is_every_list`). Not while only sets are asked, for tooling, a host or the
  event runtime, nor in braces with a copy (`..x` brings names in). A literal in a pattern
  (`true`, `";"`, `0`) is its value with no step (`literal_now`). The meet of the kept set with
  the given value is as before: a scalar's is decided at once (stage 1), and a struct value met
  with its own definition was measured on `eval-core-2` (D2, −0.3%), so it is not kept on the
  value. Steps −23% (parse), −26% (lex); instructions −3%.
- **Anything is in `_`, and a known text in a regex, decided at once** (`Ev::fits`): what the
  long way's first and last checks answer. Steps −2 to −4%, instructions unchanged.

**Measured, not built:**

- *The struct check of a needed struct only where it decides something.* Counted on the
  prelude's parse: the check (`struct_state_inner`) is where every field of a use is worked out
  first, and every one of them is read by the use as well (`join`'s `parts`, `by`, `text`;
  `parse_longest_in`'s five fields; `Template`'s two): no field is worked out for the check
  alone. A check that skipped fields would save no step here.
- *An arena (I).* The C library is 22% of the parse's cycles (allocating, freeing, copying).
  Run with jemalloc or tcmalloc in its place (`LD_PRELOAD`, no rebuild): the parse −8.6% and
  −7.3% cycles, −14% and −12% time; lexing −8.6% and −6.3% cycles. An arena per request can
  save about that much and no more: the allocator is a tenth, not a factor. Not built: a
  struct's `Rc` cannot be made in an arena on stable Rust, and every `Rc<StructV>` (hundreds of
  places) would change. A faster allocator for the binaries (`cargo-graph`, the tests) is a
  dependency for the designer to choose (a `#[global_allocator]` in the binary, not in the
  library).
- *Known structs letting go of their scopes (I).* The collector already leaves out the scopes
  of a struct whose every field is worked out (`collect.rs`, "a scope that nothing can read
  again"), so what such a struct holds is freed when nothing else reaches it; letting go of the
  scope itself would need a struct's pieces to change after it is made, which every reader of
  `pieces` assumes they do not.
- *Numbers outside an `Rc` (H).* The whole numbers from 0 below 65,536 are made once and
  shared (`small_num`), and `Int` arithmetic is in `i64`/`i128` (`ops.rs`): no allocation for
  the numbers the parse and the lexer use.

**Steps a use of a definition takes** (steps over the uses `D: { … }`, release):

| | before | after |
| --- | --- | --- |
| lexing 10,000 chars (`lex.graph`) | 20.5 | 14.1 |
| the prelude's parse, 20,000 chars | 27.4 | 19.1 |
| a count down, `(Loop: { i: ^i - 1, acc: ^acc + 1 }).value` | 16.1 | 13.0 |

**What it gives** (release, capped; "before" book-implementation-wip as merged on `eval-core-2`
at 6adfbab4; inputs as in §12.6):

| | before | after | target |
| --- | --- | --- | --- |
| the prelude's parse | 39.3 M steps, 83.6 G instructions, 42.7 G cycles, 7.9 s, heap 621 MB | 28.0 M steps (−29%), 76.5 G (−8%), 39.1 G cycles (−8%), 7.3 s, heap 642 MB | under 1 s |
| lexing 60,000 chars | 8.14 M steps, 17.6 G, 7.4 G cycles, 1.43 s | 5.57 M steps (−32%), 16.7 G (−5%), 6.7 G cycles (−10%), 1.28 s | |
| `include "html.graph"` and `x: 1 + 2;` | 1,506 M, 589 M cycles, 118 ms | 1,482 M (−2%), 578 M cycles, 116 ms | under 20 ms |
| TodoMVC's lint | 7.83 G, 3.27 G cycles, 0.65 s | 7.71 G (−2%), 3.20 G cycles, 0.63 s | under 100 ms |
| `x: 1 + 2;` | 106.5 M | 106.2 M | |

The steps fell by a third and the instructions by a twelfth: a step costs more now (2,130 →
2,740 instructions on the parse), because the steps taken away were the cheap ones (a name of
the library read, a literal, an arm's pattern walked again). A use of `Loop` above costs 29,300
instructions for its 13 steps (30,700 before). The targets are 7, 6 and 6 times away.

### 12.8 What reaching the targets would take: a value interpreter beside the set reasoner

**The evidence.** Four branches of local work (§12.4 to §12.7) took the prelude's parse from
150 G instructions to 76.5 G and its steps from 100 M to 28 M; what is left is spread as §12.1
found it. No part of the evaluator is above 7% of the parse's cycles (`field_statements` 6.8%,
`field_begin` 3.2%, `eval_inner` 2.5%, `field_end` 2.2%, `meaning_narrowed` 2.1%, `V::clone`
2.0%, `Memo::insert` 1.5%, the collector about 3%, the C library 22%). A use of a definition in
the parse costs about 57,000 instructions (19 steps); one in the count down 29,000 (13 steps).
An interpreter that keeps a frame of slots for a use takes a few hundred instructions for the
same work: binding the given values, reading the fields the use reads, a `match`'s test. The
gap is not in how many expressions are worked out (a third fewer changed the time by a twelfth)
but in what every field, struct and scope costs in the evaluator that is also the set reasoner:
each field read goes through `field_begin`/`field_end` (memo keys by way of reading, the
fields being worked out, the active fields, the event log, places, lints' reads), each use
makes a `StructV` with its memo, refines, place, twin and state cells, a scope for its braces,
a check of the struct that works each field inside `outer_field` with its depth limits, a twin
key now and then, and the collector's walk over all of them. Each is there for a reason the
set reasoner has (a field asked again inside a choice made as the program runs, a struct that
combines with itself, a value given later, the event runtime's rounds); none is needed when
every value is known.

**The design.** Keep today's evaluator as the set reasoner, unchanged in meaning, and put a
second, small evaluator in front of it for known values only:

1. *A definition compiled once* (each struct literal, the first time a use of it is worked
   out): a frame layout (a slot for each field it writes, given or worked out), and each
   field's statements as a tree of plain operations over slots, the arm's names and the
   library's names, which are resolved where written (A, which the general evaluator could
   not do because its scopes vary: here a compiled literal is only used where its scope is the
   lexical one, no copy, no `A: B` of a value, no rule).
2. *A use is a frame*: `(D: { a: x }).f` makes a vector of slots, puts the given values in,
   and works out `f`, each other slot when first read (a slot being worked out read again is a
   field that needs itself, as `Slot::Busy` is). The declared sets are tested once per (set,
   value): a scalar against a range or a regex directly, a struct value by its definition (a
   value made with every piece of `D` is in `D`, D1). The strict rule (a struct with an empty
   field has no value) is kept by working out every slot before the frame is given as a value,
   or once per definition where a check of the definition with its given fields' sets proves
   them all non-empty (`strict_memo` taken to given fields).
3. *Operations on values as Rust's*: numbers, texts, Bools, tags, lists as vectors (a spread
   that shares its prefix where it only appends), struct values as frames. The library's
   fields are still worked out from what the library writes (`join`, `len`, the operators'
   tables): compiled like any definition, never answered natively (CLAUDE.md); where a written
   definition is slow by its own algorithm, the library's text changes.
4. *Falling back*: any operation that meets a set of many (a `Ty`, a `Union` not of values, a
   term, a `Lazy`), a rule, a copy, an `id`, an export, a host, the event runtime, lowering or
   tooling gives the same expression and a scope made from the frame (its slots as given
   pieces, `Piece::Given`) to today's `eval`, which goes on as now. A frame read by the general
   evaluator is a `StructV` of given pieces plus the definition's literal, made when asked.
5. *Agreement*: the two are run side by side on every test and example (as `events_agree`
   runs the event runtime against a fresh compile), comparing values; the budget's steps count
   the compiled operations one each, so the ceiling tests keep their meaning.

**The estimate.** For the parse and the lexer nearly everything is a known value: the lexer's
chars and tokens, the descent's lists of tokens and its nodes; the sets met are the declared
sets of the definitions and the patterns' sets, all written with the library's names. At a few
hundred to 2,000 instructions a use (the frame, the given values, a `match`, a slot or two, the
declared sets tested), against 57,000 now: the prelude's parse 76.5 G → about 3–8 G
instructions, 0.4–1 s; lexing 60,000 chars about 0.1–0.2 s. That reaches the parse's target,
and lexing becomes the program's own algorithm (`longest_in` joins every prefix again). The
lints are different work: TodoMVC's and `html.graph`'s cost is the check of each definition
with sets and the lowering (their step profiles are meets and fits of sets, `fits(struct,
struct)`, `meet(union, …)`, patterns' sets), where the value interpreter helps little. For
them: `html.graph` is the same file in every program that includes it, so its check could be
made once and kept (as the library is read when the compiler is built, branch `cold-speed`),
leaving a lint the cost of the program's own definitions; and the set reasoner's meets of a
definition's sets could be kept by definition (the same sets each time).

**The size.** The compiled layouts and the interpreter for what `parse.graph` and the lexer use
(struct literals, field reads, `match` with literal, list, struct and set patterns, the
operators' tables, lists with spreads and slices, f-strings) are about 3,000–5,000 lines of
Rust; the fallback and the frame's view as a `StructV` about 1,000–2,000; the agreement runs
and their tests about 1,000. Built in stages behind a switch, each agreeing with the general
evaluator before the next: (a) frames for definitions given known values, the declared sets
tested once, falling back on anything else, on the lexer; (b) patterns and lists, on the parse;
(c) f-strings, the operators' tables and texts; (d) on by default, the ceilings lowered. Several
branches of the size of `eval-speed`; not started here.

### 12.9 Stages 1 and 2 of §12.8 built, on the evaluator's own values (branch `value-interp`, 2026-12-03)

**Built** (`interp.rs`; IMPLEMENTATION_LOG, "The value interpreter, stages 1 and 2"):

- **The switch and agreement** (stage 1). `GRAPH_INTERP` is `off` (the default), `on`, or
  `agree`: in agreement mode the outermost read of a use is worked out by the evaluator alone
  first, then by the interpreter, each on the budget the read began with, and a read where the
  two differ stops the program with both answers (the evaluator's is the one used). Values
  are compared as values (scalars, lists member by member, structs by their definitions and
  the fields both worked out), errors by their codes; a request cancelled or a budget spent
  compares nothing. The interpreter's side looks for no twins (`interp_no_twins`): a twin
  would be the value the evaluator worked out just before, compared with itself.
  `GRAPH_BUDGET_REPORT` adds a line `INTERP uses= given-back= compared=
  differ=`, and `GRAPH_INTERP_WHY` says why each read was given back.
- **The interpreter for the plain cases** (stage 2), in the plain way of working out known
  values only (`tail_mode`). A read `(D: { … }).f` is made, needed and read by it: the use made
  as `def_with_braces` makes it (`iuse`, its join with the definition decided once per braces);
  its twin looked for first, with the fields it is given worked out by the interpreter before
  the twin's key reads them; the struct checked once by working out each of its fields, in the
  evaluator's order and inside the same checks (`checking`, `strict_memo`, `outer_field`'s
  notes); each field kept in the memo under the key `field_end` would keep it, with its value,
  error, naming and place made by the evaluator's own steps (`field_value_of`, `field_failed`,
  `field_named`, factored out of `field_end`); a statement `S: e` as `eval_def_in` works it
  out (`fast_def`). Its expressions: names (a field of a struct it
  works out read by it, any other through `lookup_meaning`), field reads, operators (the
  evaluator's `binary_op`), lists, `not`, `-`, and a `match` on one value (its arms tried in
  order, a literal against a scalar compared directly, other patterns walked by `walk`, the
  arm taken noted for the lint of arms never taken). Every other expression, a struct none of
  whose pieces is a literal of plain statements (`plain_lit`: no condition, copy, rule,
  `self`, `id`, `event(s)`, `has`, `len`, `repr`, `display`), a field that needs itself, and a
  set a `match` has to split go to `eval` with the same expression and scope. A read it cannot
  finish is given back to the evaluator at that read (`read_struct_field` on the same struct).
  Nothing of the library is answered natively: the operators, `join`, the patterns are the
  evaluator's, as written.

**What it gives.** Every targeted test passes with the switch on, and in agreement mode no read differs (two of the largest parses stop at the memory guard there, holding both sides' values). Measured
(release, capped, instructions exact; book-implementation-wip at 15d42b75 merged, the
interpreter off against on, the same binary):

| | off | on |
| --- | --- | --- |
| the prelude's parse | 27.1 M steps, 75.2 G instructions, 40.9 G cycles, 7.7 s | 29.7 M steps, 80.5 G (+7%), 41.9 G cycles (+2%), 7.8 s |
| the parse of its first 20,000 chars | 3.36 M steps, 10.23 G | 3.85 M steps, 11.59 G (+13%) |
| lexing 60,000 chars | 5.57 M steps, 17.1 G, 6.99 G cycles, 1.35 s | 5.47 M steps, 15.0 G (−12%), 6.09 G cycles (−13%), 1.19 s |
| a count down (`Loop`, 1,000 uses) | 33,000 instructions a use | 25,600 (−22%) |
| `include "html.graph"` and `x: 1 + 2;` | 1,462 M | 1,452 M (−0.7%) |
| TodoMVC's lint | 7.51 G, 0.58 s | 7.46 G (−0.7%), 0.57 s |
| `x: 1 + 2;` | 98.9 M | 98.9 M |

So the switch stays off. **Why so little**: this stage keeps the evaluator's representation —
a use is still a `StructV` with its memo, its `Group`, a `Refined` scope and a scope of braces
for each piece, its twin looked for, its definition's key made (`mentions_place`), its field
names asked (`struct_fields`), each field kept in a memo by key, each name looked up through
the chain of scopes — and takes away only the bookkeeping of `field_begin`/`field_end` and of
`eval`'s step around each expression. That is a fifth of a use (33,000 → 25,600 instructions),
not the factor of 20 to 100 §12.8 estimates for a frame of slots. On the prelude's parse it costs
more than it saves: more structs are made (414 K → 548 K on the whole prelude), most of the parse's field work is in definitions it gives to `eval` (the
f-strings and templates, `join`, `format`: §12.8's stage (c)), and the count of fields worked
out (`GRAPH_FIELD_PROFILE`) shows twin keys made for a definition of `parse.graph` (its line
3623, 6,757 at 40,000 chars) that the evaluator, reaching those structs through `tail_chain`,
does not key.
A profile of a count down of 20,000 uses (frame pointers, `perf`, user cycles, inclusive):
the start and end of the program a fifth; the allocator a seventh; twins, with the given
fields they have the interpreter work out, a fifth; the operators' general path (`binary_op` →
`operator` → `operator_sides` → `arith_v`) a thirteenth; no other part above a tenth.

A chain of reads in the tail of a field (the lexer's step at each token) is a Rust frame a
use in the interpreter, where the evaluator keeps it flat (`tail_chain`): the same steps (a
count down of 100,000: 1.30 M steps off, 1.20 M on), but about 3 KB of stack a use (its peak
memory 175 → 459 MB); a use is given back to the evaluator past 200,000 nested uses.

**What is next**, by that evidence: the frame of §12.8 itself — a use as a vector of slots, its
names resolved to slots where they are written, made into a `StructV` only where a value
leaves it (`(stage a)` there) — and with it stage (c) (f-strings, templates and the operators'
tables in the interpreter), without which the parse's work stays in `eval`. The switch, the
agreement runs and the plain cases built here are what those stages are checked with.

**Also measured.** *jemalloc for the binaries*: `cargo-graph` built with it against the same
build with the system's allocator, `include "html.graph"` and `x: 1 + 2;` 605 → 552 M cycles
(−9%), TodoMVC's lint 3.33 → 2.95 G cycles (−11%, 0.58 s), `x: 1 + 2;` −9% (instructions −3%);
preloaded under `textbench`, the parse of the prelude's first 20,000 chars −11% cycles and
lexing −2%. Built in `cargo-graph` behind its `jemalloc` feature, on by default
(`tikv-jemallocator` 0.6, a `#[global_allocator]` in the binary; the library crates keep the
allocator of whatever links them; it builds within the 3 GB cap). Not in `graph-web`, whose
REPL limits are read from its resident memory, which jemalloc keeps differently: the
designer's choice. *`html.graph` checked once and kept* (§12.8): not built — what a lint of a
program that includes it keeps of its check is the evaluator's state after reading it (every
definition's value, memo and terms), which is made at run time, not by the compiler's build
as the library's tree is (`cold-speed`), and keeping it across runs is caching earlier results;
not small.

### 12.10 A use as a frame of slots, tail chains as a loop (branch `eval-frames`, 2026-12-03)

**Built** (`interp.rs`; IMPLEMENTATION_LOG, "The value interpreter: frames of slots"):

- **A use is a frame** (`UseFrame`). `(D: { a: x }).f`, read in the interpreter where the use
  is made, is `D`'s pieces, the braces' piece and a vector of slots, one a field
  (`Layout`, made once for each definition and braces: the fields, the statements about each
  in each piece, the order a check works them out, the literals the check is known by, one
  group of names for every use of the braces). Its statements are read in a scope of its own
  (`Frame::Slots`), where a name of the use is a slot (`Meaning::Slot`), read by the
  interpreter or, from the evaluator (`lookup_meaning`), the same way with the evaluator taking
  over where the interpreter gives a field back. No `StructV`, memo, `Group`, scope of braces or
  definition key a use (a use whose braces read a field of the definition mentions its place:
  decided once a layout, `braces_mention`). The check (`frame_need`: every slot worked out,
  inside the same checks as `struct_state`), the fields being worked out, the active fields and
  the slots' keeping follow the evaluator's `field_begin`/`field_end` as before.
- **A frame is made a struct only where it has to be one** (`frame_struct`): its definition
  is keyed for twins at this use (`TwinCount`), the interpreter gives the read back to the
  evaluator, a field is read that it does not have (or `len`), a field's value is kept for one
  way to read only, or the evaluator asks the struct of the scope (an `id`'s place). The
  struct is made as `def_with_braces` makes it (its step was spent with the use) and given what
  the slots hold; from then on its memo is where its fields are. On the count down, 1 use in 16
  is made a struct (the twins' sampling), the parse 266 K structs where it made 414 K.
- **A chain of reads in the tail of a field is a loop** (`work_field`): where a field's one
  statement ends, through `match` arms, in a read of a use (`(Lex: { … }).value`), the read is
  left to the field's work (`TailReq`), which begins the next field at the same depth and
  finishes each, innermost first, as the reads would have (`read_post`, `tail_post`,
  `unit_end`); `S: e` too, `S` met with the read's value after (`refine_tail`). The Rust stack
  is as deep for 100,000 uses as for one, and a chain of frames is let go of in a loop, as a
  chain of structs is (`let_go_of`). A count down of 100,000 peaks at 131 MB (459 MB a Rust
  frame a use before; the evaluator 175 MB).
- **Frames are let go of** as structs are: the collector follows them (`Node::Frame`) and
  empties the slots of one nothing in use reaches; the evaluator, when it is let go of,
  empties the slots of every frame it made (`frames_made`), where a slot can hold a struct
  whose scope holds the frame. (Found by the agreement runs: without it, a frame's cycle
  outlived its evaluator, and `parse_graph_coverage` reached the memory guard on 30 programs
  after the first.)
- **Found on the way, and the cause of the parse's +7% (§12.9):** the fields a use is given
  were worked out for its twin key on every struct, also a definition read by its name and
  copied: reading `operators.Fixity` worked out the prelude's operator tables again each time
  (50 K steps at 20,000 chars). Now only a use's braces (`fast_given`). And a `match` on a list
  that is a set of many (`[Str, ..[Str; _]]`, a template's hole) goes to the evaluator at once,
  not after trying its arms.
- **Small, measured, kept:** what a use's braces note for the lints, noted once a layout; an arm
  noted as taken once.
- **Each expression a level deeper, as `eval`'s** (`enter`/`leave` in `ieval`): work that goes
  on without end (`hops`, a read that asks itself again, `optimizer.rs`) stopped at the
  interpreter's own limit of 200,000 nested reads, ten times deeper than the evaluator's
  `E-DEPTH`; the test took 138 s with the switch on, 6.7 s off. Now it stops where the
  evaluator does: 9.8 s (the work up to that depth is the interpreter's, then the
  evaluator's). A chain in the tail of a field is a loop and goes no deeper.

**Declared sets tested once per (set, value)** (stage (c) of the brief): not built further. A
known scalar with its declared set (`n: Nat`) is decided at once already (§12.5), the set kept
where it is written (§12.7); on the count down `i: _` in place of `i: Nat` saves 230
instructions a use of 12,700. A struct with its definition (`t: ParseToken`) was measured on
`eval-core-2` (D2, −0.3%): the meet makes a new struct each use by design (a struct value is a
new value of its definition at each use, `top_ref`), so a kept answer would share one value's
memo and place between uses.

**What it gives** (release, capped, instructions exact; the same binary, `GRAPH_INTERP=off`
against `on`; inputs as in §12.6):

| | off | on |
| --- | --- | --- |
| the prelude's parse | 27.1 M steps, 75.7 G instructions, 40.7 G cycles, 7.65 s, peak 709 MB | 26.7 M steps, 65.5 G (−13%), 35.3 G cycles (−13%), 6.59 s, peak 589 MB |
| lexing 60,000 chars | 5.57 M steps, 17.2 G, 7.09 G cycles, 1.36 s, peak 65 MB | 5.51 M steps, 14.2 G (−18%), 5.68 G cycles (−20%), 1.10 s, peak 56 MB |
| a count down (`Loop`), a use | 30,500 instructions; 100,000 uses 253 ms, peak 175 MB | 18,500 (−40%); 118 ms, peak 131 MB |
| `include "html.graph"` and `x: 1 + 2;` | 1,464 M, 578 M cycles, 117 ms | 1,455 M (−0.6%), 560 M cycles, 113 ms |
| TodoMVC's lint | 7.522 G, 3.02 G cycles, 0.594 s | 7.487 G (−0.5%), 3.00 G cycles, 0.588 s |
| `x: 1 + 2;` | 98.91 M | 98.92 M (+0.01%) |

(Before this branch, `on`: the parse 80.5 G, lexing 15.0 G, a use 25,600, the count down's peak
459 MB. Of a use's 18,500 here, about 1,300 are the work of letting frames go and keeping the
record of them and of each expression's depth, added last for memory and for `E-DEPTH`: 17,200
before them.) The targets are still far: the parse 6.6 s where the target is under 1 s,
TodoMVC 0.59 s where it is under 100 ms, a use 18,500 instructions where it is a few hundred to
2,000.

**On by default.** Faster than the evaluator alone on every measure but `x: 1 + 2;`, where
the two are the same within 0.01% (a program with no use of a definition to work out), and
every targeted test passes with the switch on and in agreement mode, where no read differs
(three runs reach the memory guard there, as on `value-interp`, by holding both sides' values:
`parse_graph_reads_itself` and two of `parse_graph_coverage`'s 352 programs). So `GRAPH_INTERP`
is on by default; `off` and `agree` stay, to compare. The ceiling test is left at 9 M steps a
file: the steps fell 1.4%.

**Where a use's instructions go** (count downs with a field or an operation taken
away): a use given one field and reading one `match`, 12,700; a second given field read with
`^acc`, 2,800; `+ 1`, 1,700 (the operator's general path: `binary_op`, `operator`,
`operator_sides`, the number's `add` and the rules a file adds, `provided_and_added`, the
literal through `literal_value`). Each expression is still a step of the budget (`spend`), a
`stacker` check and a walk of the syntax tree; each name is still looked up through the chain
of scopes by number. What is left is §12.8's other half: expressions compiled once a layout
(names resolved to slots, literals made once, the operator chosen by the kinds of its sides),
and for the parse, its f-strings and templates (`join`'s `text`, `Template`'s `values`: the
parse's largest counts of fields worked out, all in the evaluator still, `GRAPH_FIELD_PROFILE`).

### 12.11 Operators by their sides' kinds, provided fields in the interpreter, the lints' arithmetic (branch `eval-compile`, 2026-12-03)

**How it was found.** `perf` takes no call chains on this machine (`perf_event_paranoid` 2), so
the profiles here are a sampler written for it: the program run under `gdb`, stopped by a
`SIGINT` every few milliseconds from outside, its stack written each time
(`ec-tools/sampler.py`), then counted by function, inclusive and by the innermost of a chosen
set of functions (`region.py`). Each change below was measured alone (release, capped,
instructions exact) and kept only as a win.

**Built:**

- **An operator chosen by its sides' kinds** (`ivals_op`, at the top of `binary_op`, so the
  evaluator takes it too): two known values of one kind the language answers itself (two exact
  numbers for `+ - * / %`, two numbers or two texts compared, two ids for `==` and `!=`) go
  straight to the answer `binary_op` reaches for them (`arith_vals`, `compare_vals`), without
  needing each side, a template's text, a written list, the sides' kinds asked twice. Where a
  file adds a rule to the operator's table, or the answer is no value (a division by zero,
  said why), the general path. A use of the count down 18,450 → 16,950 instructions.
- **The prover's whole numbers without a gcd** (`facts.rs`: `radd`, `rsub`, `rmul`, `rdiv`; a
  whole number its own floor and ceiling, `value.rs`). `num-rational` reduces every answer by
  the gcd of its numerator and denominator, and `num-bigint`'s binary gcd of a sized set's
  bound and 1 (`2^63 - 1`, `2^128 - 1`) takes a shift and a subtraction for each bit: the
  intervals of `prove_lin` and `learn` were a tenth of TodoMVC's lint and a twentieth of
  `html.graph`'s (and `sized_iv` was in every program's start). Two whole numbers are now added,
  subtracted and multiplied as integers, and a whole number divided by ±1 is itself: the same
  numbers. TodoMVC's lint −18%, `html.graph`'s −11%; the rest of the prover's sums then −5%
  and −4% more.
- **Structs with a provided text field worked out by the interpreter** (`fast_struct` takes a
  `Piece::Provided` of `join`, `split`, `replace`, `format`, a template's `text` and the text
  tests; `fast_statements` asks the provided part first, as `field_statements` does, and the
  field is never a tail read): `(join: { … }).text`, read 52,800 times in the parse of 20,000
  chars, went to the evaluator's `read_struct_field` each time (with
  `GRAPH_INTERP_WHY`, the reads the interpreter gives to the evaluator are now named with
  why, `INTERP-GENERAL-READ`). The parse −2.6% instructions (−2% cycles), lexing −3.4%. The
  interpreter notes each name it reads as `lookup_meaning` does (`name_reads`), so a field
  that needs itself is still explained where it was asked from.
- **A union drops repeated values by a table** once it has more than 16 alternatives
  (`V::union`): a set written as a long `a | b | …` met each new value with every one before
  at each `|`. `html.graph` −5%, TodoMVC −4%.
- Small: the collector reads a literal's names kept once (`reads_no_scope` made a text and two
  lookups by text for each name of each struct at each collection); the lint of copied names
  is not looked for in the library's text.

**Measured and not kept:** a frame's slots inside the frame (`SmallVec`, one allocation a use
not two): a use −1.8% but lexing +0.7%; the twin key's checks of given names by a table and a
field's statements from the literal's shape (`struct_key`, `field_is_given`): no change in
instructions on `html.graph` (the sampler's share there was the walk of the names, not the
checks).

**What it gives** (release, capped; the branch's start, book-implementation-wip at 51eade75, against its
end, both with the interpreter on):

| | before | after |
| --- | --- | --- |
| the prelude's parse | 26.7 M steps, 65.6 G instructions, 35.1 G cycles, 6.55 s | 27.1 M steps, 62.7 G (−4.4%), 35.0 G cycles, 6.52 s |
| lexing 60,000 chars | 5.51 M steps, 14.2 G, 5.69 G cycles, 1.11 s | 5.67 M steps, 13.4 G (−5.7%), 5.43 G cycles, 1.05 s |
| a count down, a use | 18,450 instructions | 16,960 (−8%) |
| `include "html.graph"` and `x: 1 + 2;` | 1,455 M, 564 M cycles, 114 ms | 1,161 M (−20%), 486 M cycles, 99 ms |
| TodoMVC's lint (the components rewrite) | 17.62 G, 6.59 G cycles, 1.30 s | 13.02 G (−26%), 5.30 G cycles, 1.04 s |
| `x: 1 + 2;` | 99.0 M | 96.5 M (−2.5%) |

(TodoMVC is the program after `components`, 17.6 G where §12.10 measured 7.5 G on the one
before it.) The steps grew 1.6%: a provided field's work is now the interpreter's, a step for
each expression, where the evaluator's took fewer; the ceiling test is left at 9 M a file.

**Where the time is now**, by the sampler. *The parse*: the collector an eighth (14
collections, about 1 s of 6.5, its walk about 300 ns a node), letting values go a tenth (a
twentieth of it the evaluator's own letting go at the end), the set reasoner's `fits` and
`walk` (a lexeme's pattern `p: set`, `f"{p}{Str}" is set`) a tenth, the evaluator's field
work for what is not plain (ids, places, copies, `Fixity` with a term) a twentieth; nothing
else above 5%. *The count down*: a use is about 17,000 instructions spread over two dozen
steps (making the frame and its two scopes, three allocations of a number, the check of each
of its three fields, the twin's sample), none above a tenth. *The lints*: the set reasoner's
general work (meets, fits, the twin keys of `html.graph`'s elements, `page_parts`, the
lowering's `analyse`), flat. So the targets (the parse under 1 s, TodoMVC under 100 ms,
`html.graph` under 20 ms, a use under 2,000 instructions) are still 6, 10, 5 and 8 times away;
what is left is §12.8's other half: expressions compiled once a layout, so that a use is a
frame filled by a few plain operations, and a cheaper collector (a table of nodes by address
costs more than the walk it serves).

### 12.12 The lints' cost after `components`, and the collector (branch `eval-memory`, 2026-12-03)

**What the components rewrite cost, found.** Measured by taking parts out of a copy of
`html.graph` (instructions, release, TodoMVC's lint, then 13.0 G):

- *The attribute rules* (`GlobalAttributes`, each element's, `PatternAttributes`,
  `AddedAttributes`) cost 2%: with none of them, 12.76 G. A rule already decides once per name
  whether the name is one of its keys and keeps its member per key (`rules.rs`); the big
  `match k { … }` is walked only for a key not met before.
- *`is_attribute`* was the rest: `match html_attributes[known] { { on: tags } => …, _ => true }`.
  Checking the definition (its `field` is any `Str`) reads `html_attributes` at the set of
  every name it knows: a member read at a set of keys is a choice between every member, a chain
  of ~180 choices. Two walks over that chain were quadratic: `narrow` (an arm taking the
  chain) asked each side whether it fits, then narrowed each side, which asked the same of the
  sides inside it again; and a field read of a choice asked whether a failure is among its
  alternatives (`no_failure_struct_read`, OPEN_QUESTIONS 147), then read the field of each
  side, which asked the same of the choice inside it again. Twelve such checks were 44% of
  `html.graph`'s cost and 1.1 M of its 1.5 M steps. The bench's `html.graph` + `x: 1 + 2;` was
  still the file before `components` (1.15 G, 93 ms); the file as it is cost 3.41 G, 219 ms.
- *A use of a definition read by its name*: every read of `html_attributes` (as of any
  definition read by its name and not met with braces at once) is a new copy of it
  (`top_ref`), whose twin key worked out each of its ~180 fields again to see that each is one
  value, and compared each name with every other (`field_is_given`): about 1 M instructions a
  read, against 0.2 M for the rest of an `is_attribute`.

**Built** (each measured alone, kept as a win; no definition's meaning changed, no library
field answered natively, the generated Rust byte-identical):

- **A choice narrowed asks each side once** (`narrow`, `fits_side`, `choice_fits`): while a
  choice is narrowed by a set, whether each side met fits it is kept by the side (its `Rc`,
  held), so a chain of n choices asks n questions, not n²/2.
- **A choice's alternatives not asked again for failures** (`field_of_alternative`): a choice
  whose alternatives hold no failure beside what is none has no such alternative in any choice
  inside it (its alternatives are some of those), so a field read of an alternative that is a
  choice skips the question. Both: `html.graph` 3.45 → 2.26 G (−34%), TodoMVC −9.4%.
- **Choice names looked for only under their conditions** (`choice_conds`): `select` made a
  text key of both sides (a `Debug` of a value) for every `Select` once any choice had a name.
- **A definition's own fields found to be values once** (`fixed_values`, `struct_key`): for a
  struct made only of literals written at the top of a file (a definition, or a copy of one
  read by its name), whether each field it gives without the others is one value is found the
  first time and kept with its pieces (held, so their addresses stay theirs); a copy's key
  then reads none of them. Not used for a run on events, inputs, an export, Rust or `declare`.
  `html.graph` −5%, TodoMVC −1.5%, a distinct `is_attribute` 1.1 M → 0.2 M instructions; the
  prelude's parse −5.2% instructions, −9.8% cycles, its terms 15,549 → 199 (the copies' fields
  made terms).
- **The collector's graph by numbers** (`collect.rs`): each node numbered once, its edges kept
  as visited (an edge to a scope marked), so that what the roots reach is a walk over numbers,
  not a second table of addresses per node. The parse's collections 1,028 → 706 ms.
- **Young collections**: three collections in four look only at the structs made since the
  last one and what they reach short of an older struct (not looked into, so held from
  outside: in use); a cycle through an older struct waits for the fourth. On the parse, whose
  tree grows the whole time, 737 → 406 ms, and the structs alive after each are the same
  within 1% (the full ones let go of the rest). Every eighth instead of fourth: −3% cycles,
  +4% peak memory; kept at four. `GRAPH_COLLECT_YOUNG=0` turns it off, to compare.
- Small: a walk's names put in one scope for all its members, not one each (`for_clauses`);
  the generator's `GRAPH_APP_TRACE` read once (`events.rs`'s `field` read the environment
  at every field: 4.8% of TodoMVC's lint), a format's holes found by bytes.

**Measured, not kept:** the library's names given by a statement whose path begins with a
pattern (`owners.names`) as a hash table (−0.1%); layouts and `joins_braces` kept for the
copies of a definition by its pieces (−0.3% on `html.graph`, none on the parse).

**What it gives** (release, interpreter on, instructions exact; book-implementation-wip at
a70f6d67 against this branch at its end):

| | before | after |
| --- | --- | --- |
| the prelude's parse | 27.1 M steps, 63.2 G instructions, 34.5 G cycles, 6.41 s, peak 616 MB | 26.3 M steps, 58.5 G (−7.4%), 29.0 G cycles (−16%), 5.33 s, peak 507 MB |
| lexing 60,000 chars | 13.42 G, 1.04 s | 13.30 G (−0.9%), 1.05 s |
| `include "html.graph"` and `x: 1 + 2;` (the file now) | 1.51 M steps, 3.41 G, 1.12 G cycles, 219 ms | 0.38 M steps, 2.11 G (−38%), 0.82 G cycles, 165 ms |
| the same with the file before `components` | 1.15 G, 93 ms | 1.14 G, 96 ms |
| TodoMVC's lint | 3.3 M steps, 12.94 G, 5.13 G cycles, 1.00 s | 2.2 M steps, 11.41 G (−12%), 4.90 G cycles, 0.96 s |
| a count down, a use | 17,000 instructions | 17,000 |
| `x: 1 + 2;` | 81.6 M | 81.6 M |

(Times measured while debug test builds ran on other cores; instructions are exact.)

**Where the cost is now.** *TodoMVC's lint*: 2.2 M steps at 5,200 instructions a step, flat:
`is_attribute` used 28,000 times (twin hits, about 25,000 instructions each: its key's given
fields worked out by the interpreter, the key hashed), `attrs_of` 2,600 times, the text
templates' fields; the generator's own work (paths cloned at each value it makes) about a
twentieth. Writing `is_attribute` as a rule over the field's name (`attribute_on[field]`), whose
member is kept per key, would make each of those reads a table look-up; that is the `.value`
migration's (`no-value`), not done here. *`html.graph`*: its check is every definition of the
file checked in every program that includes it (`check_one`, two thirds); 165 ms where the
target is 20 ms needs that check made once and kept (§12.9), or not made for a library's
definitions a program does not use (a design question). *The parse*: the collector now 7%
(406 ms), letting values go 7%, the set reasoner's `fits`/`walk`/`meet` a third, the
interpreter's own work a third, spread over two dozen steps a use, the allocator a seventh of
it (the bench runs on the system's allocator; `cargo-graph` has jemalloc). An arena per
request (I) was not built: every `Rc<StructV>` would change, and the allocator is a seventh, not
a factor.
