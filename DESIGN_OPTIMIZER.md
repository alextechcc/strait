# The optimizer, written in the language

Written 2026-11-27 for the designer. What is built is marked **Built**; everything else is a
proposal. Open points are at the end, and as questions 110 to 115 in `OPEN_QUESTIONS.md`.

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

Words used below:

| Word | Meaning |
| --- | --- |
| prelude | the library every program sees (`Int`, `List`, `get`, …) |
| postlude | the library part that reads the program and says how it is to be made |
| pass | a struct in the postlude that reads the program as data and gives choices |
| choice | data the generator obeys, such as "keep this step in a cell" |
| property | a field a struct may narrow to say how it is made, never what it means (`memoize`) |
| fact | something the compiler knows and a pass reads (a step's ops, whether Rust passes a value by value) |

## 2. One root file: `graphlang.graph`

**Built.** `crates/graph-compiler/src/book/prelude.graph` is now `graphlang.graph` (a pure
rename, then additions at its end). It is the prelude, then the program, then the postlude:

```graph
// … everything the prelude had …

include "main.graph" as main;          // the program, as one struct

Memoize: id;
Recompute: id;
Keeping: Memoize | Recompute;
postlude: {
    properties: ["memoize"],
    keeping:    { of: Str, …, value: { few: …, more: …, lent: … } },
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
2. **The `Sound` rule.** Today the evaluator finds the library's rule by its name `Sound`
   (`eval.rs`, `module_rule`), which CLAUDE.md now forbids (no rule may depend on how a name
   is spelt). **Recommendation:** say it on the include, where a reader sees it:
   `include "main.graph" as main: Sound;` means each struct written in the file is narrowed
   by `Sound`, and the evaluator reads the rule from there. One spelling for every file:
   a library could say the same of its own files. (Question 111.)
3. **Targets by included libraries.** The root does not change per target. What a program
   includes (`html.graph`) brings its own definitions and, later, its own passes: a library
   adds a pass by widening the postlude's list of passes (question 47's `^` rule, (b)).
   **Recommendation:** until question 47 is settled, the postlude lists every pass, and a
   pass about pages does nothing for a program with no page. (Question 112.)

## 3. What a pass is

A pass is a struct of the postlude. The generator narrows it with what it asks about and
reads its `value`, as a program narrows any computation:

```graph
(postlude.keeping: { of: "App" }).value   // { few: Recompute, more: Memoize, lent: Memoize }
```

- **What it reads.** Today: the program through `main` (walked with `for k: v in main`, read
  with `get`), each value's residual steps through `v.graph` (`{ op, text, reads }`), and the
  facts the generator hands it as givens. Later: sets as data (question 93: `any_of`,
  `fields`, `conditions`, `rules`) and the program's syntax as data (stage 7 of the syntax
  plan: `Program`, `Unit`, `Step`), which let a pass see a definition's parts and rewrite
  them, not only choose.
- **What it writes.** Choices, as plain values: per struct, per field path, or per kind of
  step. The generator obeys them and decides nothing a pass could decide. A choice the Rust
  cannot honour (a recomputed text cannot be lent) is the pass's to avoid: its rule says so
  (`lent: Memoize`).
- **Warnings.** A pass may give `warnings: [{ code, at, message }]`, `at` the path of the
  field it is about; the compiler tells them at that field's line, and `// silence: W-…` on
  that line silences them, as it does today (`W-KEEPS-ALL` from the keep policy is the first).
  Not built.
- **Order and modes.** A pass's input is the program and the earlier passes' output, so the
  order is what each reads, not a list position: a pass that removes fields reads the
  program; one that chooses cells reads what is left. The mode (question 79's decision C:
  `CompilerMode: Debug | Release; mode: CompilerMode;`, `mode: Release;` in main) is read by
  each pass that cares: `Debug` keeps the generated Rust close to the program (no inlining,
  every step named), `Release` takes every pass. Not built.
- **Choosing a policy.** Two levels, both plain graphlang:
  - **Properties.** A struct narrows a property to choose for itself; un-narrowed, the
    property is its whole set and the pass chooses (section 5). This is how a user, or a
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
  For `memoize`, a program is built three ways (left to the pass, `Memoize`, `Recompute`) and
  each output compared after each change of input.
- **The checker** above, on every compile, once there are passes that remove things.
- **Targets**: where a pass changes the default Rust, its target in
  `crates/graph-codegen/tests/targets/` is written first.

## 5. The first property: `memoize`

The designer (OPEN_QUESTIONS 79): "a property on all structs for users customizing elements
of the emitted implementation. The first to consider is memoization. `memoize: Memoize |
Recompute | LRU {depth: PositiveInt}`", and "you can even write your whole app, and then
later, refine your types to include these memoize as like a profile driven optimizer would
emit, regular, easily read graphlang."

```graph
App: { n: Int32, m: Int32, double: n * 2, label: f"{n} items" };
export App;

// later, from a profiler or by hand:
App: { memoize: Memoize };
```

**Built** (Memoize and Recompute, for structs Rust runs):

- `Memoize`, `Recompute` and `Keeping` in the postlude part; `postlude.keeping` reads the
  struct's own `memoize` through `main` (`get`), and when it says none, chooses: a few
  operations on a value Rust passes by value are worked out again (a cell costs about what it
  saves), more work is kept, a lent value (text, list, struct) is kept to be lent.
- The lowering asks the pass once per struct Rust runs (`lower.rs`, `postlude_keeping`) and
  hands the generator a `Keeping`; the generator (`lazy.rs`) works out each step's kind (its
  facts) and does what the choice for that kind says.
- `postlude.properties` lists `memoize`: a struct's `memoize` is said to the compiler, so it is
  not an output in Rust (no `App::MEMOIZE` constant, no getter).
- Left to the pass, the Rust is what it was before: the rule moved, it did not change.

The designer's points to settle, with the answers taken here:

- **Not narrowed means the compiler chooses.** Built so: an un-narrowed `memoize` is not given
  a value; the pass reads that it is missing (`get` gives `Missing`) and chooses. No default.
- **Refining later, as plain graphlang.** Statements about one name in one file combine, so
  `App: { memoize: Memoize };` anywhere in main refines `App`. From another file it needs
  question 47's rule (a file adding a piece to an included definition): today a statement
  about an included name makes a new name. **Recommendation:** a tuning file is the one that
  includes the app (`include "app.graph"; App: { memoize: … };` does not refine; it hides),
  so take question 47's widening rule, or let `main.graph` include `tuning.graph` after the
  app as pieces of the same file. (Question 113.)
- **Meaning never changes.** Tested: three builds of one program agree.
- **Two kinds of keeping.** A struct Rust runs keeps each field of one value (the `OnceCell`
  today): that is `Memoize`. A memo table, answers kept across many values of one definition
  keyed by their givens (`fib: { n, value: … }` asked for many `n`), is `LRU: { depth }`
  (bounded) and needs a table the generator does not make yet. **Recommendation:** `Memoize`
  is per value; `LRU: { capacity: Int: > 0 }` is the table, bounded; an unbounded table, if
  wanted, is a fourth member (`MemoTable`). Name `capacity` rather than `depth` (what LRU
  caches say, and `depth` reads as recursion depth); `Int: > 0` rather than a new
  `PositiveInt`. (Question 114.)
- **Walks and user fields.** A struct that writes `memoize` has it as a field: a walk, `data`
  and `repr` meet it. **Recommendation:** accept it in the language (it is a field the user
  wrote, and `Only` must allow it), and keep it out of the Rust outputs only, through
  `postlude.properties` (built). A user who wants a data field named `memoize` cannot have
  one in a struct Rust runs; the postlude refuses a `memoize` that is not a `Keeping` with an
  error naming the field (not built: today it is taken as unsaid). (Question 115.)
- **Steps inside a struct.** `memoize` is per struct; the pass's choice is per kind of step.
  A field that wants its own choice is a struct of its own (`speed: Quantity: { …, memoize:
  Memoize }`). Per-field narrowing (`memoize: { total: Recompute }`) is possible later.

## 6. Candidate passes, in order of value

| Pass | What it does | Where it belongs |
| --- | --- | --- |
| keep policy (DESIGN_EVENTS) | each reader of a growing list keeps only what can still matter; `W-KEEPS-ALL` | the language: a pass reading each `Series`' patterns and `history[k]` reads; the runtime and generator obey its table. Another agent builds the runtime now: its rule table should be the pass's output. |
| `memoize` (built) | cell or recompute, per kind of step | the language; facts from Rust |
| dead fields | a field nothing listed reads is not made | the language once steps are data; today `plan()` in Rust prunes by reachability |
| constants | what is known is worked out while compiling | the evaluator (it is partial evaluation itself); a pass only chooses `const` versus a getter |
| inlining | a step one reader reads is worked out in it (`lazy.rs`: hosted, placed) | the language, as a choice per step, once steps have paths |
| representation | int widths, `Ratio` sizes, `Cow`, enums | facts in Rust (ranges, Rust types); a pass may choose between forms the facts allow |
| folds | a `Series` kept as one running value; a scan keeps its last member | the language, by pattern on the program as data (TODO, "an optimizer pass for plain comprehensions") |

## 7. The road

What can be written in the language **now**: choices over named things (structs, fields)
from `main` and `get`, over residual steps from `v.graph`, and over facts the generator hands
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
(6) dead fields and inlining moved from `plan()` and `lazy.rs` into passes; (7) lowering to a
small form the Rust emitter reads.

## 8. What other compilers do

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
