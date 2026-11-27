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

Reading a field by its name (OPEN_QUESTIONS 87, 2026-11-24), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `fields_by_name.rs` | `pick`: `p[k]` with `k: "x" \| "y" \| "z"` (a `match` on the text), `p["y"]` (the field), `{ n: p[n] for n in in ["x", "z"] }` (a plain struct), `get` from a map (one `get`) | 144 | 82 |

Inputs said to be `in` a list another input gives (rust-gaps G8, 2026-11-25), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `picks.rs` | `Pick`: `sel: in ids` (`ids.as_slice().contains(&sel)`, a condition); `Viewer`: `selected: in [k for k: _ in users]` and each comment's `author` likewise (`users.contains_key(…)`, the names never listed) | 213 | 137 |

The generator writes the tests as the target does (`contains`, `contains_key`); what it does
not yet: `get(…).is_some()` for `contains_key`, the member test's key made a `String` (`author.to_string()`), and the comments'
refusal reads "`the test: true`" (as `members.rs`'s `Thread` does).

A list with no member twice (OPEN_QUESTIONS 88, 2026-11-25), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `unique.rs` | `Users` (`ids.is_unique: true`, a `HashSet`), `Tags` (`type: names.is_unique`, texts), `Samples` (floats: a sort by `total_cmp` and a scan) | — | — |

The generator now gives a plain condition the inputs it reads that are not `Copy` borrowed
(`condition(&inputs.ids)`), so a check does not copy the list; `members.rs`' `Authored` and
`Thread` are read the same way.

An ordered map whose pairs arrive while the program runs (the library's `OrderedMap`,
2026-11-27), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `ordered_map.rs` | `till`: `menu: OrderedMap: { pairs: items }` read for `keys`, `values.len`, the first value (a `match`) and `get` from `at` | 207 | 90 |

The pairs are kept once, as Rust gives them (`VecList<(String, i32)>`); `at` is a `HashMap` made
on its first read in one pass, `None` for `NotUnique`. Not an `IndexMap`: `pairs` may hold a key
twice, which an `IndexMap` cannot keep, and reading by position needs no index. The generator now
reads `values.len` as the pairs' length (a `for` that keeps every member is as long as its
list). What it does not yet: it keeps a step that copies the pairs that nothing reads
(`[[_, _]; _]` narrowing `items`), makes `keys` and `values` as run-time vectors before copying
`keys` into a `VecList`, and tests "a key with two values" in a pass of its own before making
the map.

## Runner cells

`runners/` holds the cells a notebook runs its program with (`graph_codegen::runner::cell`),
each over one of the targets above, which the test crate includes as the module `notebook`.
Every cell keeps each exported struct from one run to the next (made with `new` at the first
run), gives it a run's inputs in one `update` (tested once; refused, nothing changes), reads
its outputs through its getters, and says which cells the run filled (`ran`, when a struct
has cells): `plain.rs` (no kind, over `thermostat_ui.rs`: no cells, no `ran`),
`plain_cells.rs` (no kind, over `monitor.rs`: the same inputs again fill no cell),
`steps.rs` (Steps, over `monitor.rs`: `step()`, then the window in one `update`), and
`messages.rs` (Messages, over `counter.rs`: the message and the model in one `update`; the
model is the runner's state, the struct beside it `#[interface(skip)]`). Each is hand-written
first; `the_…_cell_matches_its_target` checks that the generator writes the same tokens, and
`the_runner_cells_run` and `a_run_works_out_only_what_its_changed_inputs_reach` run them.

Every target writes its `graph_runtime::Graph` impl with one `graph_runtime::impl_graph!`
line, as the generated code does: the struct, its inputs and outputs, the error type of
`new`, and whether `new` returns a `Result` (`result`) or the struct (`ok`); a struct with
cells names them last (`cells [sensor, smooth, events]`), so that `Graph::cells` can say which
hold a value without running a getter (what a runner reports as a run's work,
`graph_runtime::worked_out`).

## The rules the targets follow

1. **Inputs kept once, as given** (question 81): `inputs: XInputs`, read with `inputs()`. A
   reduction an output reads (the mean of a window, the map of users) is a step with a cell,
   not a second copy of the input.
2. **Types of sets** (question 80): an input of a set narrower than its Rust type is of the
   set's own type (`Count(i32)`); the struct tests only its conditions.
3. **Demand-driven, one `OnceCell` per step worth keeping** (question 81). A getter works its
   value out on first read through the getters of the steps it reads, and keeps it. A step of
   a few operations on numbers has no cell: it is worked out at each read (a cell costs as
   much as it saves). A struct output, a text, a list, a mean, a rendering has one.
4. **`update` forgets only what a changed input reaches.** It compares each input with the
   copy taken before the closure ran (floats by bits) and takes the cells that read it,
   directly or through other steps: straight code from the static dependency graph. `page`
   asks its lookups whether a new map answers differently for the selected user and the
   comment authors, so renaming a user nobody shows forgets nothing.
5. **No caches but the steps' cells.** No memo table, no hashing of values, no identity
   keys.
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
7. **Everything that can be `const fn` is.** Constructors, `inputs` and the getters of
   the scalar structs are `const fn` where a getter needs no cell, so a struct given known inputs runs in a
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
   functions as small as the getters inlinable on its own; `update` is not small, and a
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
13. **API** (questions 80, 81). `new` (a `Result` only with conditions), `inputs()`,
    `update(|i| …)`, setters as one-line `update` shortcuts, getters on the struct (`&self`:
    numbers, Bools, ids and `Copy` set types by value, a struct, list or text lent),
    `to_outputs()`, `step()` for kept fields. No `settle`, no view, no `…_changed()`: a reader
    that wants to know whether an output changed compares with what it read before.
14. **Kept fields.** The getter named as a kept field is its next value (`next.total`), the
    kept value is `inputs().total`, and `step()` makes the one the other.
15. **`!Sync`.** `OnceCell` makes the struct `!Sync` (it is `Send` when its values are); a `Sync`
    variant would use `std::sync::OnceLock` per step, the same code.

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

Each file's doc comment says what it keeps and why; in short (question 81):

- `pace`, `price`, `listed_struct`, `overlap`: a cell for each struct output (lent); an output
  that is a cheap field of it is worked out from the inputs (`overlap`'s `twice` builds no
  text). Step counters (`#[cfg(test)]`) show one read works out only its steps.
- `scale_counter`, `step_run`, `clamp`, `typed`, `file_inputs`, `counter`, `thermostat_ui`: no
  cells; every output is a few operations. `acc`'s `step()` is `inputs.total = total()`.
- `monitor`: cells for the channel (it holds the mean of the window), the smoothed pressure
  and the events; `step()` moves `avg`, `last`, `alarm` and forgets what reads them.
- `page`: cells for the map (ids to places in the users list), `top`, `side`, `talk`, `view`;
  `update` asks the lookups whether a new users list answers differently (rule 4).
- `card`, `shapes`, `column`, `split`, `scaled`: one cell each for the costly step; the
  others are cheap reads.
- `members`, `lists`, `choices`, `shares`: the types of their sets (`FixedComments`, `P`,
  `Xs`, `X`, `Cents`, `People`, `Amount`, `By`); `Authored` and `Thread` keep their condition.

## Not done here

- Nothing is left out any more: the generator no longer writes `__graph_notes`, and it
  derives `Default` on `…Inputs` by rule 9, as the targets do (not on `RoomInputs` or
  `SInputs`, whose default inputs the door refuses).

A struct with an id of its own (OPEN_QUESTIONS 92, 2026-11-26, `{ tag }` then; `{ id }` since
2026-11-27), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `tagged.rs` | `OnClick: { id, target: Str }` and two more, `Ev` their choice, `word` a `match` with `k: OnKey => f"key {k.key}"`, `aim` reading an `OnClick` alone | see `targets_compare` | — |

The id is not kept: each struct with an id is a plain struct of its other fields, `Ev` an
`enum` of them, and the `match` one Rust `match`. What the generator still writes beyond the
target: a cell for `aim`'s `c.target` where the target lends the field.

## Codegen loop 1 (2026-11-27): the general waste, measured over every target

`targets_compare` now checks every target that has a program (it covered 15 of 27): `price`,
`listed_struct`, `file_inputs`, `overlap`, `members`, `picks`, `typed`, `span`, `unique`,
`thermostat_ui` and `counter` were added, each with the program its doc writes (a target
that keeps its scenarios in `mod scenarios` is counted up to it). A `FORBIDDEN` pattern the
target itself writes is allowed for that target (`use super::` where two structs share a
type, `fn condition` in `unique`); one the generator still writes against its target is in
`KNOWN_GAPS`, with why. `TARGETS_DUMP=dir` writes each program's generated Rust there.

Generated lines against the target, before and after (ratio):

| target | before | after |
| --- | ---: | ---: |
| `ordered_map` | 207/90 (2.30) | 157/90 (1.74) |
| `fields_by_name` | 146/82 (1.78) | 133/82 (1.62) |
| `positions` | 122/72 (1.69) | 73/72 (1.01) |
| `unique` | 261/160 (1.63) | 197/160 (1.23) |
| `members` | 343/219 (1.57) | 283/219 (1.29) |
| `picks` | 213/137 (1.55) | 165/137 (1.20) |
| `lists` | 330/232 (1.42) | 285/232 (1.23) |
| `sets` | 52/38 (1.37) | 52/38 (1.37) |
| `choices` | 342/258 (1.33) | 281/258 (1.09) |
| `clamp` | 254/191 (1.33) | 227/191 (1.19) |
| `page` | 282/212 (1.33) | 235/212 (1.11) |
| `span` | 62/47 (1.32) | 53/47 (1.13) |
| `thermostat_ui` | 177/144 (1.23) | 146/144 (1.01) |
| `typed` | 148/124 (1.19) | 139/124 (1.12) |
| `counter` | 97/83 (1.17) | 80/83 (0.96) |
| `shares` | 189/168 (1.12) | 189/168 (1.12) |
| `scale_counter` | 111/102 (1.09) | 111/102 (1.09) |
| `listed_struct` | 63/58 (1.09) | 63/58 (1.09) |
| `file_inputs` | 50/48 (1.04) | 50/48 (1.04) |
| `overlap` | 119/117 (1.02) | 119/117 (1.02) |
| `price` | 84/83 (1.01) | 84/83 (1.01) |
| `card`, `pace`, `monitor`, `step_run`, `tagged` | 1.00, 1.00, 0.99, 0.97, 0.68 | 1.00, 1.00, 1.00, 0.97, 0.68 |

The general rules changed (each with a test in `crates/graph/tests/target_rules.rs` or
`graph-codegen`'s `tidy` tests):

1. **A cell is for what costs, whatever it reads** (`lazy.rs`, `constant_time`): a step with no
   cell is one that takes a few operations whatever its inputs hold. A list's length, one
   member at a position (`first()`, `get(k)`), a text's length, a choice's alternative, a
   comparison with a known value are a few operations; a walk (`for`, a comparison of two
   lists or texts), a lookup in a map (hashing), and a text or list made are not. Before, any
   step that read an input that is not `Copy` had a cell (`count: comments.len`, `ys[0] ??
   0`, `on: match mode {…}`). Took 49 lines out of `positions`, and cells out of `members`,
   `unique`, `choices`, `lists`, `thermostat_ui`, `counter`, `picks`.
2. **A step nothing reads is not written** (`live_steps`): what Rust reads (outputs, kept
   fields' next values), then each step the work of a step read names, as written; a step
   the terms name but the Rust that works out its readers does not (the copy of
   `ordered_map`'s pairs, `[[_, _]; _]` narrowing `items`) has no cell, no getter, no `fn`.
   A private `fn` of a module nothing names is not written either (`tidy::drop_unused_fns`).
3. **A struct's conditions with no cell to forget** (`lazy.rs`, `anew`): `new` tests them
   where it makes the struct (no `check`), `update` is `let mut next = …; f(&mut next); *self
   = Self::new(next)?;`. A condition the generator cannot name for what it tests (no set
   names it, unlike `int8`), one expression called once with places for arguments, is written
   where it is tested (`if !inputs.ids.as_slice().contains(&inputs.sel)`; `tidy`,
   `IN_PLACE`).
4. **A list walked where it is kept** (`Term::Each`): no `match coll { items => … }` when the
   list is not made there, and a captured value that is a place is read where it is, not
   bound first (`let cap = p1;`).
5. **A member of a list made by a `for` is the `for`'s body on the member of the list it
   walks** (`graph-compiler`, `Cx::index_term`, `position_term`, and the length test of
   `[x, .._]` through `len_term`): `menu.values` is never made to read its first member
   (`self.inputs.menu_pairs.as_slice()[0].1`).
6. **An output that is an input as given is lent from the inputs** (`shown: selected` is
   `&self.inputs.selected`), and **a step that only reads** (a field of an input, a list's
   length) is written where it is read, not as a private getter (`fn s72(&self) -> i32`).
7. **Tidying that did not happen**: `(&x).len()` kept its borrow (an earlier arm of the
   tidy's `match` caught `len`/`iter`/`as_slice` first), `(&x).f` and `(&x.clone()).f` are
   `x.f`; a program whose field is named `type` was not tidied at all (the keyword was made
   raw after the tidy, so the file did not read as Rust); `{ let found = m.get(k);
   found.is_some() }` is `m.get(k).is_some()`; `is_unique` is two statements, not four
   `__`-named ones; a `Copy` member is copied, not `.clone()`d; a text compared with a known
   one is compared with the literal (`x == "x"`, not `x == &String::from("x")`).

What is left, by general cause (input for the next round):

- **`Refusal::new(…)` laid out one argument a line** by `prettyplease` where the targets
  write two lines: most of `sets` (1.37), `span`, `typed`, `clamp`, `members`. Formatting,
  not work.
- **A captured list converted to the loop body's run-time type** (`members`' `Thread`, the
  one `KNOWN_GAPS` entry): the body takes `&graph_runtime::Vector<i32>`, so the condition
  first copies the `VecList` into one. The body's parameter should be a slice.
- **A list made by a `for` that becomes an output is made as a run-time `Vector` and then
  copied into the output's `VecList`** (`ordered_map`'s `names`); a `for`'s list is pushed
  into a persistent `Vector` one member at a time where `iter().map(…).collect()` would do.
- **Two passes where one does** (`ordered_map`: "a key with two values" tested in a pass of
  its own before the map is made, the map a persistent `graph_runtime::Map` built by
  `insert` where the target makes a `HashMap` and answers `None` in the same pass).
- **A struct output made only of reads** (`fields_by_name`'s `flat`): kept in a cell and lent,
  as OPEN_QUESTIONS 78/80 decided for every struct output (`library.rs`' `again.value` is
  lent); the target returns it by value with no cell. The two disagree: either the target
  or the rule needs the designer.
- `fields_by_name`'s set type `K` keeps `into_inner` and a `test` `fn` where the target writes
  one `matches!`; `lists`' `ends` writes the `match` on both ends as guarded reads where the
  target writes a slice pattern (`[a, m @ .., b]`).
