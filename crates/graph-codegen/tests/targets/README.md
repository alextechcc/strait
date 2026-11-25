# Targets: the Rust `graph!` should write

Each file here is what a good Rust programmer would write by hand for one program, with the
public API the generated code has today and the scenarios its tests run (copied from
`crates/graph/tests`). `cargo test -p graph-codegen --test targets` runs them.

graph-std and graph-runtime are dev-dependencies of graph-codegen, so each target names
everything as generated code does (`graph_std::PoolVec`, `graph_runtime::Mismatch`).

## Line counts

Lines of code (not blank, not comments; for the targets, everything before the scenarios),
as `crates/cargo-graph/tests/targets_compare.rs` counts them. "Generated" is
`cargo run -p cargo-graph --example pretty` on the program, at TARGETS_ROUND_A3.md
(2026-11-21, the last round); the targets column is after that round, less the line each
target had for the copies of graph-std and graph-runtime it used before they were
dev-dependencies (structure round S2).

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `pace.rs` | `units_book/pace.graph` (`export pace;`) | 84 | 80 |
| `step_run.rs` | section 6 `Inc`/`Dbl`/`Step`/`run` | 103 | 97 |
| `monitor.rs` | `sensor/sensor.graph` | 322 | 285 |
| `page.rs` | `reactive_page/page.graph` (2026-11-23, `Html` one set) | 255 | 238 |
| `card.rs` | `components/card.graph` (2026-11-23) | 122 | 111 |
| `scale_counter.rs` | `scale` + `acc` | 214 | 180 |
| `clamp.rs` | `clamp` (door), `room`, `s`, `clamped` (the book's `clamp` with a `match`) | 322 | 287 |
| `lists.rs` | `tagged` (a tuple), `pairs` (a `Vec` of groups), `shapes` (sets made of parts tested as the program runs) | 340 | 277 |
| `choices.rs` | `one`, `maybe` (a choice of values of different Rust types), `flags` (`[A \| B; _]`), `column` (`[A; _] \| [B; _]`) | 430 | 362 |
| `shares.rs` | `THIRD` (a `const` `Ratio<i32>`), `split` (`cents / people`, a `Ratio<i32>`), `scaled` (`Rational & >= 0`, a `BigRational` tested at the door) | 246 | 222 |
| `counter.rs` | the counter's `update` (book, State: "Reducers"), `export step;` | — | — |

`pace.rs` and `monitor.rs` then gained their known structs (rust-gaps G2, 2026-11-24): one
associated `const` per known struct of the plain types `Unit`, `Dims` and `Calibration`, with
getters. Generated against target: `pace` 170 against 161, `monitor` 398 against 358 (a doc
of several lines, `/** … */` as `prettyplease` writes it, is not counted).

Exports list their outputs and inputs (the designer, 2026-11-24; OPEN_QUESTIONS 78): what Rust
reads is exactly the fields a struct lists that the program works out, and a field that holds
a struct is one output of a struct type, not one output per leaf. `pace` gives `speed`, a
`Quantity { amount }` (161 → 165 lines); `price` gives `t`, a `Tax { tax }` (111 → 115);
`monitor` gives `sensor`, a `Channel { count, volts: Volts, pressure: Pressure }` (357 → 360).
Generated against target after it: `pace` 169 against 165, `price` 124 against 115, `monitor`
398 against 360. Three targets were written for it first (generated, then target):

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `listed_struct.rs` | `Out: { n: Int32, f: Foo: { n }, a: f.a }`: `f` one output, a `Foo { a, junk }` | 98 | 91 |
| `file_inputs.rs` | `Out: { n, m, a: foo.a, b: baz.r }` over names of the file: `OutInputs { n, m }`, `OutOutputs { a, b }`, nothing for `foo.junk` or `baz.other` | 86 | 95 |
| `overlap.rs` | `A: { n, p: Pair: { x: n }, twice: p.d }`, `B: { n, q: Pair: { x: n } }`: two structs, each its own `n`; one `Pair` type and one `fn` for the text, outside both modules | 188 | 174 |

The Rust API of question 80 (the designer, 2026-11-24): a set narrower than its Rust type is
a type of its own (`Count(i32)`, made by `Count::new`, refusing with a `graph_runtime::Refusal`
that names the set), the same set is one type (`pub type Age = Count;`), a struct tests only its
conditions, `to_inputs` and `update(|i| …)` change several inputs at once and test them
together, and a field that holds a struct is kept whole and lent (`&'a Quantity`). Every target
was rewritten to it first; `typed.rs` is new:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `typed.rs` | `Count`, `Age: Count`, `Small: Count: < 10`, `Span` (`lo <= hi`), `Ages` | — | — |

Lines (generated against target) after it: `pace` 177/169, `card` 146/130, `clamp` 412/331,
`monitor` 427/374, `sets` 52/38, `scale_counter` 249/209, `shares` 308/259. Most of the
difference is each `Refusal::new(set, inputs, reason, line, column)`, which `prettyplease` lays
out one argument a line.

## Runner cells

`runners/` holds the cells a notebook runs its program with (`graph_codegen::runner::cell`),
each over one of the targets above, which the test crate includes as the module `notebook`:
`plain.rs` (no kind, over `thermostat_ui.rs`), `steps.rs` (Steps, over `monitor.rs`: the
monitor is made at the first step and stepped with `set_samples` and `settle`), and
`messages.rs` (Messages, over `counter.rs`: the model is kept as the runner's state). Each
is hand-written first; `the_…_cell_matches_its_target` checks that the generator writes the
same tokens, and `the_runner_cells_run` runs them.

Every target writes its `graph_runtime::Graph` impl with one `graph_runtime::impl_graph!`
line, as the generated code does; its last word,
`view`, says that `settled()` returns the settled view itself (a struct that cannot trap
always has a last settle), which the macro wraps in `Some` for `Graph::last_settled`.

## The rules the targets follow

1. **Keep what the program reads, and what Rust gave.** (Since question 80 the struct keeps
   each input as given too, so that `to_inputs` gives it back and `update` can compare with
   it; where it can be got back exactly from what is kept, as `clamp`'s `n` from its `i8`,
   only that is kept.) Before: An input read only through one
   reduction is reduced at the door and the reduction is kept: `monitor` keeps the mean of
   its samples (an `f64`), not the `PoolVec`; `page` keeps the users as the map it reads them
   through, built by moving the `String`s out of the list, not the list and a copy of it. A
   setter compares the reduction with the old one, so a new window with the same mean, or new
   users with the same names, leaves the struct as it was.
2. **An input proven narrower at the door is kept at its narrow type.** `clamp`'s `n` passes
   `Int8 & n`, so it is kept as an `i8`, and `value` *is* `n`: no conversion is left. It is
   still two fields, `next` (what the setter gave) and `value` (what the last settle
   reported), because `settled()` is the outputs of the last settle and must not move before
   one; `settle` only copies and says whether it changed. (REVIEW.md, finding C1.)
3. **No `stale` flag where the struct keeps the reduced input next to the output**
   (`run`, `scale`, the three `clamp`s): it is stale exactly when `next != output`.
   **One `stale` flag for a group of cheap outputs; a dirty flag per group only where
   recomputing is not cheap.** `pace`, `acc`, `room`, `monitor`: a settle
   works every output out again (a few float or integer operations) and compares each with
   its old value for `…_changed`. A dirty bit per output costs as much as the operation it
   saves. `page` has three groups (the selected user's views, the comments, `html`), because
   rendering is not cheap.
4. **Find what an input change reaches with the cheapest exact test.** `page.set_users` asks
   one lookup for the selected user and one per comment author whether the new map answers
   differently; only then is that group marked. `page.settle` renders `top` and compares it:
   `top`, `side`, `top_nodes` and `side_nodes` are all functions of the same class and name,
   and escaping keeps texts apart, so they change exactly when `top` does, and one
   `who_changed` flag answers all four `…_changed()`.
5. **No caches.** Nothing in these programs repeats work across settles, so there is no memo
   table, no hashing of values, no identity keys. `with_memo_capacity` and
   `template_evaluations` are gone.
6. **Fold everything known into `const` items, evaluated in const context.** A known
   value is a named `const` (or associated `const`) whose initializer Rust evaluates when
   compiling, never a `const fn` called at run time with known arguments. A known operand
   the program reaches through a name is a `const` named by the program's path to it,
   followed through what a struct's field was given, so the name does not depend on which
   struct the operation is written in: calibration and units become
   `CALIBRATION_0_OFFSET` (`cal.offset`, `cal` given `calibration[0]`),
   `CALIBRATION_0_GAIN_VOLTS_PER_COUNT`, `SENSOR_ZERO_AMOUNT` (the units' `b.amount`, `b`
   given `sensor_zero`), `SENSITIVITY_AMOUNT`, `LIMIT`. A literal the program writes
   (`0.25`, `2.0`) stays a literal. Whole known event lists are `const` `Events` (`NO_EVENTS`, `BACK_BELOW`, built by
   `PoolVec`'s `const fn`s); every known HTML node is a `const Node` (`SPAN_USER`,
   `SPAN_CLOSE`, `HEADER: [Node; 3]`), so a node list copies five constants and allocates the
   shown name only; a field known per alternative is an associated `const` (`Inc::KIND`); a whole struct known
   when compiling is one `const` of a plain struct type named as the program names its set
   (`Pace::SPEED_UNIT: Unit`), not one per leaf;
   a refusal is an associated `const Mismatch` of its struct, named for what failed
   (`Clamp::VALUE_NOT_INT8`, `Room::LEFT_EMPTY`); a pool size is a `pub const` used as the
   const generic (`Window = PoolVec<u16, WINDOW_LEN>`); the escaping is a `const` table
   (`HTML_ESCAPES`); and what the code relies on but Rust would not check is a compile-time
   assertion (`const _: () = assert!(…)`: the `u32` sum of a full window,
   `i32::MIN.wrapping_rem(-1) == 0`).
7. **Everything that can be `const fn` is.** Constructors, setters, `settle`, getters and
   `to_outputs` of the scalar structs are `const fn`, so a struct given known inputs runs in a
   `const` block with the same code (`pace`, `run`, `scale`, `acc` and `clamp` each have a
   test doing so). Where the work allocates (`format!`) or drops a store whose `Drop` is not
   `const` (`monitor` takes and replaces `PoolVec`s), the functions are plain `fn`. A helper
   they call is a `const fn` when it can be one as written (`floats`, `same`: straight-line
   arithmetic, which is what clippy's `missing_const_for_fn` asks), and a plain `fn` when
   being `const` would mean writing it worse (`mean` would need a `while` loop in place of
   its iterator, and no `const` can reach it). A `const fn` called at run time is fine when
   its inputs arrive at run time; one called at run time with inputs known when compiling
   is the mistake this rule is about.
8. **Exact, with the narrowest type that is exact.** `Int32 + 1` and `Int32 * 2` are `i64`
   (never overflow); `Int64 + Int32` is `i128`; `next.total: Int64 & match grown {…}` is
   `checked_add` with `None => 0`; `w % h` is `wrapping_rem`, which is exact (the one case
   `%` overflows, `MIN % -1`, has remainder 0); floats compare by bits for `…_changed`; the
   mean's sum is a `u32` (eight `u16`s fit), the same float as today's `i128` sum.
9. **Plain data.** A struct is a struct of its stored fields, a choice an `enum` of them, and
   their derives are `Clone, Debug, PartialEq` (plus `Copy, Eq, Hash` when every field has
   them, as the API guidelines' C-COMMON-TRAITS asks), and `Default` exactly when the value
   of all defaults is in the set: on a plain data type (`Inc`, `Event`, `Attr`) whenever
   every field has one, on `…Inputs` when the default inputs pass the door (not `RoomInputs`,
   `SInputs`). The running struct derives `Clone, Debug`, not `Copy` (copying a state machine
   and setting the copy is a bug a `Copy` would hide); the `…Settled<'a>` view, a shared
   borrow, `Clone, Copy`. `#[must_use]` on `new` (when it returns the struct, not a `Result`)
   and on `to_outputs`, not on every getter. `Self` in `new` and its literal. No `#[inline]`:
   the code is expanded in the crate that uses it, and across crates rustc (since 1.75) makes
   functions as small as the getters inlinable on its own; `settle` is not small, and a
   person would not mark it either. An input range tested at
   the door is a range pattern (`-128..=127 => n as i8`), which is also how a `match` on
   ranges is written; an input proven non-zero is kept as `NonZeroI32`. A lookup that may be
   `Missing` is an `Option`. No `…Parts` struct that repeats the store; no `…Look` struct when every field is a
   `Copy` value: then the value is its own look, like a number's (`type IncLook<'a> = Inc;`).
10. **A `Store` impl only where something needs it.** `Event` has one because `PoolVec`
    asks its members to be stores. `Step`, `Inc` and `Dbl` have none: exporting a type does
    not put it in a store, and a program that keeps steps in a pool names the pool
    (`export Steps = graph_std::PoolVec<Step, 4>;`), which then asks for the impl. `page`'s `Node`, `Open`, `Text`, `Close` and `Attr` have none:
    nothing uses one. No `FromKnown` impl unless a known value of the type is built.
11. **Borrow, don't clone.** Texts in values are `Cow<'static, str>`, borrowed when known
    (`"warn"`, `"span"`, `"user missing"`). Escaping is a `Display` wrapper that writes
    straight into the output (graph-std's `CharMap` over the `const HTML_ESCAPES` table),
    not four `replace`s with a `String` each. A comment
    list is one `String` written with `write!`; `html` is one `String` of known capacity.
    Lookups return `&str` into the map.
12. **`HashMap` only for data keyed at run time** (`page`'s users). Choices are `enum`s; a value
    or `Missing` is an `Option` (`Who::user`); a two-way test with no data a `bool`. No `dyn`
    was needed anywhere: every choice in these programs is closed, so dispatch is a `match`
    and everything else is monomorphic.
13. **API.** (Question 80: an input of a set narrower than its Rust type takes the set's
    type, `set_was(v: Count)`; `to_inputs` and `update` beside the setters; a struct output is
    lent, `fn speed(self) -> &'a Quantity`.) Setters of `Copy` inputs take the type itself (`set_a(v: f64)`, which `const fn`
    needs); setters of `String` and list inputs keep `impl Into<…>`. Getters return `Copy`
    values by value and texts as `&str`. The view is `Copy`, so its getters take `self`, and
    a borrowed output borrows from the struct, not from the view: `fn html(self) -> &'a str`,
    so `let h = page.settle().html();` compiles. A fallible `new` or setter has an `# Errors`
    section naming its refusal constants. `settled()` returns the view of the last settle
    (`PaceSettled<'_>`, not an `Option`: nothing here traps). Each output keeps its getter and its `…_changed()`; outputs that are the same value (`monitor`'s `p`, `last`,
    `sensor_pressure_amount`) share one field and one flag.
14. **Kept fields: the kept values, a `carry` flag, and the outputs.** `next.x` is an output
    already stored, so it is not stored twice: `carry` says whether the next settle takes the
    outputs as its kept values (false until the first settle, which reports what `new` worked
    out from the values Rust gave). `is_stale` is "an input changed, or `carry` and `next`
    differs from what is kept".

15. **Outputs that are all `Copy` are kept as one `…Outputs` value** (`scale`, `acc`): one
    `const fn` works them all out from the inputs, `settle` compares field by field (by bits
    for floats; derived `PartialEq` is not `const`) and assigns the value, and `to_outputs`
    is a copy. `scale`'s setters write into `next`, a second `ScaleOutputs`.

## Where the items go

Generated items must not collide with the crate the macro expands in, and a person would
not write `const _: () = { … }` or `__`-prefixed names to get that. What a person writes is
a module per component, and the macro does the same:

```rust
// the program's data types, public, at the invocation, with the program's names
pub struct Event { … }
pub type Window = PoolVec<u16, WINDOW_LEN>;
pub const WINDOW_LEN: usize = 8;

// each exported struct: a private module of the program's name for it, re-exported
pub use monitor::{Monitor, MonitorInputs, MonitorOutputs, MonitorSettled};

mod monitor {
    use super::{Event, Events, WINDOW_LEN, Window};   // by name: what it reads of the expansion
    // the struct, its view, inputs, outputs, and its private helpers under plain names:
    const LIMIT: f64 = 80.0;
    const BACK_BELOW: Events = …;
    fn mean(samples: &Window) -> f64 { … }
    …
}
```

- The module is named as the program names the struct, in snake case (`mod price` for
  `Price`, `mod p` for `P`), so a crate with `#![deny(warnings)]` takes it
  (`crates/graph/tests/no_warnings.rs`); a name another item of the expansion has gets a
  `_` after it.
- Inside the module, helpers take plain names (`mean`, `int8`, `LIMIT`, `HTML_ESCAPES`),
  with no prefix, and nothing of the module leaks out.
- The module imports by name what it reads of the expansion's own items
  (`use super::{Event, Events, WINDOW_LEN, Window};`), or nothing; the targets add the
  test crate's `graph_runtime`/`graph_std` to that list (see `targets.rs`). The
  re-export may be the named list or `pub use monitor::*;` (the generator writes the glob;
  the module's only public items are the four types, so the two are the same API).

### Paths the program writes, inside the module (decided in TARGETS_ROUND_A3.md)

The program's `extern` and `export … = path` lines are written relative to where `graph!`
is invoked, and the items that use them are now one module deeper. So:

- **`self::` and `super::` paths are rewritten by the depth of the module they land in.**
  The depth is the number of modules between the invocation and the item: 1 in a struct's
  module, one more for each included file's `pub mod` around it. At depth 1, `self::x`
  becomes `super::x` and `super::x` becomes `super::super::x`; at depth *d*, `self::` becomes
  *d* `super::`s and each written `super::` gains *d* more. `crate::…`, `::…` and paths whose first
  segment is a crate (`std`, `core`, `alloc`, `graph_std`, `graph_runtime`) are left as
  written. At the invocation itself (the program's data types, depth 0), nothing changes.
  Without this, `extern twice: fn (Int32) => Int64 = super::helpers::twice;` names an item
  one module too far out (E0433), and `self::thrice` a function of the struct's own module
  (E0425): checked with a small crate in round A3.
- **A path that starts with any other name** (`helpers::twice`, `my_crate::f`) may be a
  module of the invocation or an extern crate, which a macro cannot tell apart, and
  `super::my_crate` does not name an extern crate. So such a module keeps `use super::*;`,
  which makes both resolve as at the invocation.
- **Where a module has `use super::*;`, the prelude items it names come after the glob as
  explicit imports** (`use ::core::result::Result;`, and `Option`, `Some`/`None`/`Ok`/`Err`,
  `String`, `Vec` when it names them). An explicit `use` beats a glob, and a glob beats the
  prelude, so without them a user's `type Result<T> = …;` at the invocation reaches the
  module and `-> Result<Self, Mismatch>` fails (E0107; checked in round A3). Written with
  `::core`/`::std` because a user may also have a module named `core`. Modules without the
  glob (every one of these six) write the prelude names bare, as a person does.
- What a user names from outside is the re-exported struct and its associated items
  (`Clamp::VALUE_NOT_INT8`, `Inc::KIND`), never a module path: the public surface is flat.
- A program data type with no helpers needs no module; one whose impls need a macro or
  helpers would get one too (a `macro_rules!` at the invocation would shadow a user's macro
  of that name after the expansion). None of the six needs one now.
- `graph!` goes where a module's items go, not inside a function body: a `mod` declared in
  a block cannot name the block's items, so `use super::{Event, …}` fails there (E0432;
  TARGETS_ROUND_A3.md, 1c). A program with no data types of its own still works anywhere.
- A helper two structs need is written in each (here no helper is shared); a bigger one
  would go in a `mod` named for the program definition it comes from (`esc`).
- In this test crate each target file is itself a module (`mod pace` in `targets.rs`), so
  clippy's `module_inception` fires on `pace::pace`: that is the test layout, not the code.
  (Most clippy lints skip another crate's macro expansions, so the generated code, once
  clean, needs no `#[allow(clippy::…)]` of its own.)
- The `#![allow(unused_imports)]` at the top of each target is for the test crate only:
  there the re-exports are not used outside the file; in a library they are its API.

## Per target

### `pace.rs`

- Units, dimensions and the operator are known: one `f64` division, written where it is
  worked out (`new`, `settle`); no helper `fn` for one operation.
- Fields: the two amounts, the speed, `stale`, `speed_amount_changed`. The speed is stored
  because `…_changed` must compare it with the new one.
- The three quantities' units and dimensions are known structs: six associated `const`s
  (`SPEED_UNIT: Unit`, `SPEED_DIMS: Dims`, …) of two plain struct types named as the
  library names them, shared by every quantity, with getters on `PaceSettled`. A unit's
  `dims` equal to a constant written before is that constant (`dims: Self::SPEED_DIMS`).
  `Unit`'s `scale` and `offset` are `Ratio<i32>`: a field's type holds the values of every
  known value of the type in the program (the library's Celsius has an `offset` of 273.15).
  `Dims`'s `A` and `K` are `a` and `k` (snake case, no `#[allow]`).
- All `const fn`; a test computes a pace in a `const`.
- Differences from today: none that matter. Round A3 found the generated code to be this
  target, apart from field and derive order and the glob re-export.

### `step_run.rs`

- `kind` is `Inc::KIND`/`Dbl::KIND` and `Step::kind()`; `result` is `Inc::result`,
  `Dbl::result`, and `Step::result` matches and delegates (all `pub const fn`), since the
  program exports `Step` and these are its fields.

- `Step` is an `enum` of two `Copy` structs of one `i32` each. `kind` and `result` are not
  stored. `Step::result` is a `const fn` `match`; `out` is an exact `i64`.
- No `Store` impls (rule 10): nothing keeps a step in a store. Round A2's target had three,
  through a `copy_store!` macro in a `mod step`, which the generator had already dropped.
- `step` is read only through `step.result`, so `set_step` reduces it at the door (rule 1):
  the struct keeps `next_out` and `out`, and is stale when they differ. A different step
  with the same result is not a change. (REVIEW.md, finding S1.)
- Differences from today: none that matter (round A3).

### `monitor.rs`

- `Window` and `Events` are `pub type` aliases (the program names and exports them), with
  their limits as `WINDOW_LEN`/`EVENTS_LEN`; the two known event lists are `const`s.

- Kept: the mean `count` (not the window), the kept fields as one `Kept`, `carry`, the six
  worked-out values as one `Copy` struct `Floats`, the events, `stale`, and the `Changed`
  flags as a struct of seven `bool`s (eleven getters: `alarm`/`high`, `avg`/`smooth`,
  `last`/`p`/`sensor_pressure_amount` share).
- One `stale` flag: all of `Floats` is a dozen float operations.
- The calibration, converter and sensor fold into five `const`s named by the program's
  paths (rule 6); the arithmetic is in the same order as today, so the results are the
  same bits (a test checks).
- Events: `PoolVec::from_array` of a `const` `BACK_BELOW` (no allocation), of a warning with
  its message formatted (the one allocation, once per crossing), or `PoolVec::new()`.
  Recomputed whenever the floats are; a crossing happens once, so the `format!` runs once.
- `Event` is `Cow` texts with a `Store` impl (`PoolVec` needs it); its `Parts` is `Event`.
- `sensor.cal` (`Calibration`) and the units and dimensions of `sensor.volts` and
  `sensor.pressure` are known structs: five associated `const`s of plain structs
  (`Calibration`, `Unit`, `Dims`), as in `pace`, with getters; nothing of them is stored or
  in `MonitorOutputs`.
- Not `const`: `new` and `set_samples` drop a `PoolVec` (its `Drop` is not `const`) and
  the warning formats; `floats`, the float work, is a `const fn`.
- Differences from today (round A3): the five constants are three literals (`12.0`, `0.2`,
  `0.03`; `LIMIT` is named); the kept fields and the worked-out values are fields of their
  own rather than `Kept` and `Floats`, which costs nothing; the events are an `if`/`else if`
  rather than a `match` on the pair. The work done is the same.

### `page.rs`

- Kept: `db: HashMap<String, String>` (the users, moved in, `{}` when an id has two names),
  `comments` (read again when the map changes), `selected`, the six outputs, two dirty
  flags (`who_stale`, `talk_stale`), three changed flags (`who_changed`, `talk_changed`,
  `html_changed`).
- `HashMap` because the ids arrive at run time. `Who { user_id, user: Option<&str> }` is the
  component with its database given: a lookup that borrows.
- Rendering: one `format!`/`write!` per output with every known tag, attribute and class in
  its text; `esc` is graph-std's `CharMap` over `const HTML_ESCAPES`, which escapes into
  the formatter in one pass (the same result as the four `replace`s in order; the test
  checks the node lists against the four `replace`s written out).
- Nodes: every known node is a `const Node` built by `const fn` constructors over
  `Cow::Borrowed` texts (`SPAN_USER`, `SPAN_MISSING`, `SPAN_CLOSE`, `HEADER`, `SIDEBAR`);
  the class attribute is one of three `const` `&[Attr]`s, so a node list allocates its `Vec` and
  the shown name only.
- Granularity: `set_users` marks the selected user's group if their lookup changed and the
  comments if any author's did (the comments are not walked when they are already marked); renaming a user nobody shows leaves the page not stale.
  `set_selected` marks only the user's group; `set_comments` only the comments. `html` is
  rebuilt only if `top` or `talk` changed.
- Differences from today (round A3): the slot and helper names (`s1110`, `each93_into`,
  `s1113`, `__v`, `__reaches1`); `top`/`side` and `top_nodes`/`side_nodes` written as four
  near-copies, each working out the class and the text node again; `&String` parameters;
  the escape table written out at each of its four uses; `write_fmt(format_args!(…))` for
  `write!`; and the settle of the selected user's group renders all four outputs where the
  target renders `top` and stops when it did not change. The memo tables, hashing,
  `Option` slots and copies of the inputs are long gone.

### `scale_counter.rs`

- `scale`: `a` is read only through `double` and `b` only through `triple`, so each setter
  does its multiplication and keeps the result (`next_double`, `next_triple`); no `stale`
  flag, and an input given and given back before a settle leaves nothing to do.
- `scale` keeps `next` and `out`, two `ScaleOutputs`; `acc` keeps `kept_total`, `carry`
  and `out: AccOutputs` (`grown: i128`, exact; `total: i64`, `checked_add` with
  `None => 0`; `big`), all worked out by one `const fn outputs`. `Acc::total()` is
  `out.total` once `carry` is set.
- All `const fn`; a test runs three settles in a `const`.
- Differences from today (round A3): the outputs are fields of their own rather than one
  `…Outputs` value, and `acc` keeps a `stale` flag; the code does the same work.

### `clamp.rs`

- The four structs are `Clamp`, `Room`, `S` and `Clamped`, as the program names them, each
  in its module (`mod clamp`, `mod room`, `mod s`, `mod clamped`), re-exported.
- `room` keeps `h` as a `NonZeroI32`; the refusals are associated `pub const Mismatch`es
  (`Clamp::VALUE_NOT_INT8`, `Room::LEFT_EMPTY`, `S::SMALL_NOT_INT8`, `S::N_NOT_POSITIVE`),
  each named in the `# Errors` section of the `new` and setter that return it.

- `clamp` (door): `new` and `set_n` test `Int8 & n` with a range test (`const fn int8`)
  and return `Err(Mismatch)` (same sites as today); the field is the `i8`.
- `room`: door `h != 0`; `left` is `wrapping_rem` (exact, see rule 8).
- `s`: both tests in the program's order, each with its own site; kept as `i8`.
- The book's `clamp` with a `match`: no door, `new` returns the struct; `value` is an `i8`
  (today's is an `i32`: its type is `Int8`); `set_n` reduces `n` to `value` at the door.
- All `const fn`, including `new` returning `Result`.
- Differences from today (round A3): `h` is an `i32`, so `wrapping_rem` keeps its
  divide-by-zero branch; the door is `condition0(p0)` and then `n as i8`, rather than one
  `int8` that returns the `i8`; `s`'s two tests are two `if`s rather than one `match`.

### `price.rs`

- Outputs known when compiling (rust-gaps G1): `t.rate`, `t.label`, `double_rate`, `shown`
  and `fixed` are associated `const`s named by the path (`Price::T_RATE`), of the narrowest
  exact type (`i32`, `&'static str`); each is read through a `const fn` getter of
  `PriceSettled` that gives the constant. No `…_changed`: a constant never changes.
- Constants are not fields of `PriceOutputs` (the designer, 2026-11-24): `…Outputs` holds
  what each value works out, and a constant is read from the type.
- Differences from today: the generator writes the fields of `PriceOutputs` in its own
  order, the integer literals suffixed (`20i32`), helper `fn`s for `t_tax` and `gross`,
  and `to_outputs` as a plain `fn` (a struct with a `Ratio` is not `const` there).

## Not done here

- Nothing is left out any more: the generator no longer writes `__graph_notes`, and it
  derives `Default` on `…Inputs` by rule 9, as the targets do (not on `RoomInputs` or
  `SInputs`, whose default inputs the door refuses).
