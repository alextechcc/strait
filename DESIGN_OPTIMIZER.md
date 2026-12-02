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
  with `get`), the program's text as data (`file.program`: what each definition reads), and the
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

**Built.** A rule that reads its own members only a few keys back (`fib: { n: UInt64: match n
{ 0 => 0, 1 => 1, _ => … fib[n - 1] + fib[n - 2] … } for n in Nat }`) is a recurrence with a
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
reads itself at its key's rest (`running: { xs: match xs { [] => …, [x, ..rest] => { before:
running[rest], … } } for xs in [Int; _] }`) is a recurrence too, its keys counted by their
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
