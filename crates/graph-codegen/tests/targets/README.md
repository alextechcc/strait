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
| `pace.rs` | `units_book/pace.graph` (`pace.build.visible: true;`) | 84 | 80 |
| `step_run.rs` | section 6 `Inc`/`Dbl`/`Step`/`run` | 103 | 97 |
| `monitor.rs` | `sensor/sensor.graph` | 322 | 285 |
| `page.rs` | `reactive_page/page.graph` (2026-11-23, `Html` one set) | 255 | 238 |
| `card.rs` | `components/card.graph` (2026-11-23) | 122 | 111 |
| `scale_counter.rs` | `scale` + `acc` | 214 | 180 |
| `clamp.rs` | `clamp` (door), `room`, `s`, `clamped` (the book's `clamp` with a `match`) | 322 | 287 |
| `lists.rs` | `tagged` (a tuple), `pairs` (a `Vec` of groups), `shapes` (sets made of parts tested as the program runs) | 340 | 277 |
| `choices.rs` | `one`, `maybe` (a choice of values of different Rust types), `flags` (`[A \| B; _]`), `column` (`[A; _] \| [B; _]`) | 430 | 362 |
| `shares.rs` | `THIRD` (a `const` `Ratio<i32>`), `split` (`cents / people`, a `Ratio<i32>`), `scaled` (`Rational & >= 0`, a `BigRational` tested at the door) | 246 | 222 |
| `counter.rs` | the counter's `update` (book, State: "Reducers"), `step.build.visible: true;` | — | — |

(The numbers below are the history of these targets. Since ev-rustapp-3 (2026-11-27) there
are no kept fields: `monitor.rs` is `events_monitor.rs`, the sensor as a program on events,
and `scale_counter.rs`'s `acc` is a `Machine`; see "Event apps".)

`pace.rs` and `monitor.rs` then gained their known structs (rust-gaps G2, 2026-11-24): one
associated `const` per known struct of the plain types `Unit`, `Dims` and `Calibration`, with
getters. Generated against target: `pace` 170 against 161, `monitor` 398 against 358 (a doc
of several lines, `/** … */` as `prettyplease` writes it, is not counted).

Structs Rust sees list their outputs and inputs (the designer, 2026-11-24; OPEN_QUESTIONS 78): what Rust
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
| `fields_by_name.rs` | `pick`: `p[k]` with `k: "x" \| "y" \| "z"` (a `match` on the text), `p["y"]` (the field), `flat[n for n in in ["x", "z"]]: p[n]` (a plain struct), `get` from a map (one `get`) | 144 | 82 |

Inputs said to be `in` a list another input gives (rust-gaps G8, 2026-11-25), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `picks.rs` | `Pick`: `sel: in ids` (`ids.as_slice().contains(&sel)`, a condition); `Viewer`: `selected: in [k for [k, _] in users]` and each comment's `author` likewise (`users.contains_key(…)`, the names never listed) | 213 | 137 |

The generator writes the tests as the target does (`contains`, `contains_key`); what it does
not yet: `get(…).is_some()` for `contains_key`, the member test's key made a `String` (`author.to_string()`), and the comments'
refusal reads "`the test: true`" (as `members.rs`'s `Thread` does).

A list with no member twice (OPEN_QUESTIONS 88, 2026-11-25), written first:

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `unique.rs` | `Users` (`ids.is_unique: true`, a `HashSet`), `Tags` (`Checked: { valid_if: names.is_unique }`, texts), `Samples` (floats: a sort by `total_cmp` and a scan) | — | — |

The generator now gives a plain condition the inputs it reads that are not `Copy` borrowed
(since codegen loop 4, as the slice: `condition(inputs.ids.as_slice())`), so a check does not
copy the list; `members.rs`' `Authored` and `Thread` are read the same way.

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
The plain cell keeps each struct Rust sees from one run to the next (made with `new` at the
first run), gives it a run's inputs in one `update` (tested once; refused, nothing changes),
reads its outputs through its getters, and says which cells the run filled (`ran`, when a
struct has cells): `plain.rs` (over `thermostat_ui.rs`: no cells, no `ran`), `plain_extra.rs`
(an input no struct takes). The one kind of runner that keeps state is Events
(`events.rs`, over `events_monitor.rs`): a program on events is its `App`, made at the first
run and handed one event a run; the answer is what it sent outside (at the first run, what
`Start` sent first). Each is hand-written first; `the_…_cell_matches_its_target` checks that
the generator writes the same tokens, and `the_runner_cells_run` runs them.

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
   keys; but a definition that asks for its own answers keeps them, by its givens, in the
   table its `memoize` says (`answers.rs`: a `HashMap` or graph-std's `Lru`, or none).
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
    asks its members to be stores. `Step`, `Inc` and `Dbl` have none: making a type visible does
    not put it in a store, and a program that keeps steps in a pool names the pool
    (`Steps.build.rust: "graph_std::PoolVec<Step, 4>";`), which then asks for the impl. `page`'s `Node`, `Open`, `Text`, `Close` and `Attr` have none:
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
    `to_outputs()`. No view, no `…_changed()`: a reader that wants to know whether an output
    changed compares with what it read before. State over time is a program on events (an
    `App`, "Event apps" below), never a struct Rust steps.
14. **`!Sync`.** `OnceCell` makes the struct `!Sync` (it is `Send` when its values are); a `Sync`
    variant would use `std::sync::OnceLock` per step, the same code.

## Conventions (codegen loops 4 and 6, 2026-11-27)

Where the targets disagreed, one way was chosen, every target was edited to it, and the
generator follows it:

1. **A list a store keeps is walked with the store's own `iter()`** (`xs.iter()`, `for &x in
   xs.iter()`), as a `Vec` is: `VecList` and `PoolVec` (graph-std; `PoolVec::iter` added for
   it) both have it. `as_slice()` only for what only a slice has: `contains`, `first`, `last`,
   a slice pattern (`match xs.as_slice() { [a, ..] => … }`), indexing, and giving the list to
   a `fn` (3). Why: it is what a Rust programmer writes for any collection, and
   `as_slice().iter()` is two calls for one (and `prettyplease` breaks the longer chain over
   five lines). The generator: `tidy` writes `xs.as_slice().iter()` as `xs.iter()`, which
   holds for every type the expansion calls `as_slice` on.
2. **A set a struct's field narrows, that the program does not name, is a type named for the
   field** (`P`, `Xs`, `X`, `K`, `Cents`, `Comments`), with the struct's name put before it only
   when another item of the expansion has that name; a set the program names is that name
   (`Count`, `Age`). `members.rs`' `FixedComments` became `Comments`. Why: it is the rule
   OPEN_QUESTIONS 77 gives the structs written in braces (short names, as a person writes;
   the owner only to tell two apart), the book's `Amount(BigRational)`, and what every other
   target and the generator already wrote; the enum of a choice's Rust types keeps its place
   in the name (`OneX`, the type `X` wraps; book, "What the compiler makes"), since a set
   type and its enum need two names. The price (a name can change when another type of that
   name is added) is question 77's, which the designer may revise.
3. **A step's `fn` takes the slice, not the store** (`fn at(pairs: &[(String, i32)])`, `fn
   mean(samples: &[u16])`, `Db::new(users: &[(String, String)])`, `fn condition(ids: &[i32])`),
   called with `xs.as_slice()`, and counts it with `len()`. Why: clippy's `ptr_arg` asks it of
   a `&Vec`, a slice is what the `fn` reads, and the `fn` then works for any store that keeps
   its members side by side. The generator: a step's `fn` of the inputs (`lazy.rs`,
   `free_step`) takes a store it only walks, counts or reads as a slice as `&[T]`; `tidy`'s
   `slice_params` does the same for any other private `fn` of a module that takes
   `&VecList<T>` or `&PoolVec<T, N>` and is only called by name.

Codegen loop 6 (2026-11-27) added three more:

4. **An integer the program works out, or knows, is the narrowest of `i32`, `i64` and `i128`
   that holds every value of its set**; a narrower or unsigned type only where the program
   names one (`Int8: n` is an `i8`, a member `UInt16` a `u16`, `Byte: in 0..=255` a `u8`), and
   inside a step's work rule 8's narrowest exact type (the window's `u16`s summed in a `u32`).
   `order`'s `count` (`0..=4`) is an `i32`, `pieces` an `i64`; `port_parser`'s `MINIMUM` and
   `MAXIMUM` (`0`, `65535`) are `i32`s; `typed`'s `width`, `counter`'s `Count(i32)` stay. Why:
   what Rust reads is used in more arithmetic by the code that reads it, where a `u8` or `u16`
   overflows at a small number and an unsigned difference wraps below zero; `i32` is Rust's
   default integer, so the reader's code needs no casts; the steps are the ones rule 8 and the
   book's `Ratio<i32>`/`Ratio<i64>`/`Ratio<i128>` already use; and a value no cell keeps costs
   nothing more for being an `i32`. The set's bounds still choose among the three (`pieces` is
   no `i128`), and a type the program names is the type it names.
5. **A map Rust gives is Rust's `HashMap`, named as the program names its set** (`pub type
   Prices = HashMap<String, i32>;`; a set the program does not name is the type itself: `users:
   HashMap<String, String>`), and its setter takes it as it is (no `impl Into<…>`).
   `fields_by_name` and `picks` lost `graph_runtime::Map`. Why: it is the map every Rust caller
   already has, so the API names no type of the runtime crate; looking a key up is a hash, not
   a walk down a tree of `Arc`s; and what `graph_runtime::Map` adds (a persistent shape, an
   identity of the whole map) is for the evaluator, which no generated struct reads (rule 5:
   no hashing of values). (A program that walks a map Rust gives, in key order as the
   language walks one, would get a `BTreeMap`: no target has one yet.)
6. **A choice of structs delegates a field every alternative has (`Step::kind()`) when the
   program makes the choice visible by name, or when the expansion reads that field of it**; a choice
   that is only the type of an input (`order`'s `Shape`) has none. Why: `Step.build.visible: true;` says
   the choice's fields are its API, as `run`'s `step.result` reads one; Rust that builds a
   `Shape` to give it in can `match` it, and a public method nothing asks for is code to keep
   for nobody (pay for what you use).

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
    fn mean(samples: &[u16]) -> f64 { … }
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

The program's `extern` lines and `build.rust` paths are written relative to where `graph!`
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
- `scale_counter`'s `scale`, `step_run`, `clamp`, `typed`, `file_inputs`, `counter`,
  `thermostat_ui`: no cells; every output is a few operations.
- `page`: cells for the map (ids to places in the users list), `top`, `side`, `talk`, `view`;
  `update` asks the lookups whether a new users list answers differently (rule 4).
- `card`, `shapes`, `column`, `split`, `scaled`: one cell each for the costly step; the
  others are cheap reads.
- `members`, `lists`, `choices`, `shares`: the types of their sets (`Comments`, `P`,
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

## Targets for `EventHandler`, `Changed` and hosts (the events design of 2026-11-28)

`events/` was rewritten to the settled design (TODO.md, "EventHandler", "Out lists, and
callbacks for what goes outside"; the coordinator's notes of the same day: `HandleEvents` is
named `EventHandler`; `runs`, `RunDone`, `Start`, `EventMapping`, `EventOnChange` are gone; a
handler hears a value's changes with `Changed: { watched: … }` in its `receive`; since OPEN_QUESTIONS
134, in an arm of its `match event`, and a handler takes the kinds its arms name, or its
`events` says). Each program is written on `EventHandler` (`event`, `send`, `events`, `state`); `page.rs` and the new
`knob.rs` are programs that include a library with a `Host`. The section below ("Targets for the
new design") keeps the earlier rules N1–N10; where these rules differ, these hold.

| target | what it shows |
| --- | --- |
| `events/counter.rs` | `In::Counter(OnClick)` (a unit struct); empty `Outputs`, `impl Outputs for ()`; `const fn new` |
| `events/panel.rs` | a handler that only sends to a thing inside is a direct update in its own `In` arm |
| `events/log.rs` | a list no thing owns is an `In` variant by its name; a window |
| `events/door.rs` | the fold over `event` (`Init =>` its start); `DoorEvent` named for the owner |
| `events/filter.rs` | `events` narrowed to a list no thing owns: the handler is that list's arm |
| `events/form.rs` | `match event { t: Typed => t.text, Init => "" }` keeps the value |
| `events/viewer.rs` | `send` in the arm; `out.read(Read)`; a host implementing `Outputs` by hand |
| `events/todos.rs` | rows made while running (R1–R4): a `BTreeMap<Place, Row>`, `In::TodosRows(k, RowEvent)` by path with one arm per kind, `done` a flipped `bool`, a deleted row dropped; places from 0, one per event handed in; generated |
| `events/http.rs` | a `to` chosen at run time is the method's first argument (`reply(to, Reply)`) |
| `events/timer.rs` | `Changed: { watched: garage.state }`: compared in the arm that can change it, nothing stored; the first look is `start` (`StopTimer`) |
| `events/alarm.rs` | two `Changed`s on `f64` tests, each compared on its own; a change into a list inside |
| `events/router.rs` | forwarding to an `Entity` chosen at run time: a direct update or an `Outputs` method |
| `events/search.rs` | rates on `EventHandler`; the clock's `Tick` back into `In::Search(Tick)` |
| `events/page.rs` | a page that holds rows (P1–P8, R1–R6): `impl graph_html::BrowserApp`, `LISTEN` with `None` where a row's key goes, the routing `match (at, event)` with `Step::Key(k)`, a keyed list of rows on the page (a row made one `Insertion` after every row, `row_html(k, &Row)`; a row dropped one `Removal` by its key; a row's `checked` an `AttributeChange` at its box's address in the row), rows keyed by their position among the title box's events (`todos_rows_made: u64`), `Milestone` to `Outputs`; generated (`crates/graph/examples/page_app.rs` serves it) |
| `events/knob.rs` | the same for a device library (`knob::DeviceApp`): nothing about HTML is special |
| `events/readout.rs` | `graph-embedded-gui`'s current readout: `Str \| None` an `Option<String>`; `Changed`'s `old` in `handle` the value before (no `Option`: `match c.old { None => …, old: Int32 => … }` is its second arm); `Draw` to the display through `Outputs` |
| `events/rally.rs` | two things that answer each other: a cycle of events is a run-time queue (`next: Option<In>`), counted against `limit`; `handle` gives a `Cascade` past it (H10) |
| `events/todomvc.rs` | TodoMVC as question 133 made it (written again 2026-12-03): its elements take the browser's events (`In::TodomvcAddedDoneBox(k, Click)`, `LISTEN` names each) and send the value around them its own kinds; the target hands each element's event to the method of what takes the kind it sends (`todo`, `todos`, `every_todo`); the todos a `BTreeMap<u64, Todo>`, `Filter` an `enum`, the card's body one part compared from `InnerWas` in `Diff`'s order, "toggle all"'s class list a choice of two texts (`toggle_all_class`); generated (2.01: README, "An element's event is the kind it sends") |
| `events/board.rs` | the htmx board (R7–R10): topics by name (`In::Moves(MovesEvent)`, one arm per kind), a row made while running by its key (`In::BoardItems(k, Toggle)`), the rule `arranged`'s member at `moves` kept as its fields, its list the rows in order (`Vec<Item>`) stepped in place (`push`, `retain`, a struct that names itself as `position` and `swap`), `said[k]` kept in the row it made; generated (branch `board-rows`) |
| `events/watching.rs` | a page lowered (P1–P5): `impl BrowserApp`, `start` the page (`FIRST_PAGE`) and the first look, each part's command to the browser's sink at a `const` path, `page_html` for a browser that connects; two counts read only as their difference one `i64`; generated |
| `events/order.rs` | answers in the log's order: all the answers to one event before any answer to those answers, worked out when compiling (an event sent to a thing inside waits in the frame of the delivery that began the run); `e.id` of a kind that carries nothing else is the kind (`VecDeque<RecEvent>`); a list of events sent in order; generated |
| `events/mirror.rs` | watches that look again until a look changes nothing, every watch of a round looking before its changes are handled; the first looks in `start` (`Show` 0, then 1); a count stepped on no condition has changed, so its change is handled with no test; generated |
| `scale_counter.rs` | a plain struct beside an `EventHandler`; `match state.total + a.step { t: Int64 => t, _ => 0 }` is `checked_add`; what `Init` sends is `start`'s; what is sent reads the total just kept; generated |
| `events_monitor.rs` | the sensor on the design's interface (`In::Adc(Samples)`, `Outputs`, `start` the watch's first look), checked against the evaluator; not generated yet (`targets_compare::events_monitor_against_its_target` says what it waits for) |
| `events/nested.rs` | elements that hear inside structs (`In::CounterPlus`, `In::EntryTitleBox`, routed from their paths), `LISTEN` asking only for `target.value` of the event |

### The rules H1–H10

H1. **`In`, typed by path through ids.** One variant per thing that hears events from outside
    (a thing narrowed by `EventHandler`, with its `id`: an `id` alone makes nothing hear; an
    element that is an `EventHandler`, a handler in a keyed collection), and per list no thing owns (`notices: [Notice; _]`, `signals: [Signal;
    _]`), named for its path in UpperCamel (`Counter`, `TodosRows`, `CounterPlus`); a key on
    the path is carried first (`TodosRows(Place, RowEvent)`). The variant carries what the
    thing hears: one kind's struct (a unit struct for a kind with no fields: `In::Counter(
    OnClick)`), a choice an `enum` named for its owner (`DoorEvent`), `Event` for every kind.
    `Changed: { watched: … }` among what a handler takes is delivered inside and is no part of `In`.
H2. **A kind is a struct**, a unit struct when it has no fields; in a choice's `enum` a kind
    with no fields is a unit variant. A kind declared by a library with a Rust side (a
    `Host`) is that crate's type, next to its trait (`graph_html::app::Click`,
    `knob::KnobEvent`), and is not generated.
H3. **`Outputs`: one method per kind sent to an outside thing** (an `Entity` that takes
    nothing, or no `to`), named for the kind in snake case, taking the kind's struct
    (`fn too_hot(&mut self, e: TooHot)`); a `to` chosen at run time that is no field of the
    event is its first argument (`fn reply(&mut self, to: Entity, e: Reply)`). `enum Out`
    has a variant per method (`Out::Reply(Entity, Reply)`), and `impl<F: FnMut(Out)>
    Outputs for F` lets a host take one `enum`. With no method, `impl Outputs for ()` too.
    Nothing is collected or allocated (`no_std`).
H4. **`new` is the program before any event**, a `const fn` where every kept value's start is
    a constant. What is sent before any event (the `None` arm of a `send`, the first look at
    a watched value, `old` `None`) is known when compiling: `pub fn start(&mut self, out)`
    sends those constants (written only when something is sent), and what the first look
    sends inside is already in `new`'s values (`alarm.rs`'s first move in the log); a host
    calls `start` once (the host traits have it, a default that sends nothing). `handle(&mut self, e: In, out:
    &mut impl Outputs)`; a program that includes a host takes the host's command sink before
    `out`, named for the host (`browser`, `device`): `&mut impl FnMut(&[Step], Command)`,
    each command with the path of the thing it is sent to (empty: the host itself).
H5. **What is kept** is N3's keep policy, read on `events` (`events.len` a count, a
    `match event` the value it gives, `state` a step in place).
H6. **`Changed: { watched: v }`**: `v` is worked out at the start of each arm that can change it
    (from what is kept: nothing is stored for it, since after every `handle` the handler
    has seen the value as it is), compared after the arm's updates, and the change goes
    straight into the handler's update: its `match` on `event`, `old` and `new` the two
    values; a `Changed` value is built only where one is read whole. A value that changes
    with every event of an arm (a flipped `bool`) is not compared. `old` is `None` only at
    the first look (`start`); in `handle` it is the value before, of the value's own type
    (`Some(…)` only where an `Option` field is given it), so a `match` on it takes its arm
    when compiling (`readout.rs`).
H7. **Where an event goes**: a thing inside, a direct update in the arm; an outside thing,
    its `Outputs` method; a command (the host's `commands`) to the host or one of its things,
    the host's sink; chosen at run time, a `match` on the `Entity` (N4).
H8. **For each `Host` a program includes**, the generator writes `impl<O: Outputs>
    #rust<O> for App` (the `rust` path of the declaration): `const LISTEN: &'static
    [Listen]`, one `Listen` per (thing, kind) the program hears from the host — only the host's
    things that are `EventHandler`s —, with the
    path (`None` where a key goes), the tests the kind is narrowed by (`only`), and the fields
    read (`fields`); and the method named for the host statement, a `match (at, event)` from
    each path (constants named for the program's names, `Step::Key(k)` for a key) to its
    `In`, then `self.handle(…)`; any other path hands in nothing.
H9. **The library's crate writes the loop** (`graph_html::serve(App::new(), addr)`,
    `serve_with(app, addr, outputs)`), and the user writes only `Outputs` for the outside
    things they declared.
H10. **A cycle of events is a run-time queue** (`rally.rs`). An event sent from a thing's arm
    into a thing an event is already being delivered into (`left` answers `right`, which
    answers `left`) goes around a cycle: how long it goes on is known only as the program runs.
    Every event into a thing on the cycle, sent from another's arm, joins the run's queue and is
    handled after the one before it, in the log's order, as the evaluator does. The queue is
    `next: Option<In>` when no arm adds more than one event (at most one waits), else a
    `VecDeque<In>`. Each event added to the run (queued, delivered straight into a thing inside,
    or sent outside) counts against `limit` (`graph_runtime::EVENT_LIMIT`, `set_limit`), checked
    before each is handled; past it `handle` gives `Err(graph_runtime::Cascade)` naming the
    event handed in. Only a program with a cycle pays for this: elsewhere `handle` returns
    nothing and there is no `limit`.

### The page: P1–P8 (`events/watching.rs`, `events/page.rs`; the generator's `events/page.rs`)

P1. **A `BrowserPage` is lowered whole**, found as the runtime finds it, by its literal in the
    library (as `EventHandler` is): its `view` is worked out while compiling into a tree of
    elements whose tags, attributes and places are known, with values worked out at run time
    in its texts and attributes. An element is written as the browser's host writes it
    (`graph_html::commands`): its attributes are its fields that are no field of `Element` or
    `EventHandler` (`NotAttr`), and an element that hears is written with its address
    (`data-at="counter.plus"`, the path of its id), which the page script names it by and
    which is also what it is known by in a command's path.
P2. **The page at the start is a `const`** (`FIRST_PAGE`), sent by `start` as one `Insertion` at
    `PAGE`; what the other handlers' first looks change in it follows, known (`"was nothing,
    now 20"`), as the evaluator sends them.
P3. **Each part that can change is at a path known when compiling**, a `const` of `At`s where it
    is only places (`ROOM_TEXT`, named for the component the text is in), compared in each arm
    that can change it, after the arm and the watches, in the page's order: a text among
    others is `TextChange`; the one text inside an element `TextChange`, or `Insertion`/`Removal` when it
    may be empty (an empty text is no node); an attribute `AttributeChange`. A text that is one
    number among known texts is compared by the number. A kept text the page compares is
    cloned at the start of the arms that can change it.
P4. **A browser that connects** (`connected`, the library's topic) is `In::Connected`, answered
    with the page as it is now: `page_html(&self)`, one `format!` of the known texts and the
    values, texts escaped where they are written.
P5. **The commands go to the host's sink** (`browser(&[], Command::…)`), the host's crate's
    types (`graph_html::patch::Step`, `Value`, `Escaped`), named by the crate the `Host`
    declaration gives.
P6. **An element that hears is known by its address** in a command's path too, as the
    evaluator's `step_to` names it (`known_by`: its `key`, else its id): the counter's text
    is at `[Place(0), Key("counter.plus"), Place(0)]`, a `vec!` (a `Key` holds a `String`, so
    only a path of places is a `const`).
P7. **A keyed list of things made while running** (`Ul: { body: KeyedRows: { rows: kept } }`,
    found as the host's crate finds one: a struct with `rows` and `shown`) is one part, at
    the path of the element that holds it (`TODOS_ROWS`), its rows after `before` other nodes
    (no node may follow it). A row is the rows' template's `view`, one element, known by the
    row's key (`data-key="{k}"`); an element in it that hears is written with an address that
    holds the key (`data-at="todos.rows.{k}.done_box"`). `row_html(k: u64, row: &Row)` writes
    one row (one `format!`); `page_html` writes the text before the rows, each row, then the
    text after. Every row the map holds is shown: a test that keeps some of them (`kept:
    OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] }`) must fit
    every row there, which it does when its flag drops the row (R6); else not built.
P8. **The list's commands, by arm**: the arm that makes a row sends one `Insertion` of
    `row_html` at `[..TODOS_ROWS, Place(before + len - 1)]` (the new key is the greatest); the
    arm that drops a row sends `Removal` at `[..TODOS_ROWS, Key(k)]` when it was there
    (`if self.todos_rows.remove(&k).is_some()`); a row's own arm compares the row's parts it
    changed, at `[..TODOS_ROWS, Key(k), …]` (an attribute that flips with each event of the
    arm is sent with no comparison).

### Things made while running: R1–R10 (`events/todos.rs`, `events/page.rs`, `events/board.rs`; the generator's `events/rows.rs` and `events/lists.rs`)

R1. **A list made one member per event of an input, each member a thing** (`[[a.place, Row: {
    id: id[a.place], title: a.title }] for a in events.reversed]`, an `OrderedMap`'s pairs)
    is a `BTreeMap` from the key to a struct of the row, named for its definition (`Row`): the
    key is the event's place, which only grows, and the list is oldest first, so the map's
    order is the list's; lookup, insert at the end and removal anywhere are `O(log n)`, a walk
    is in order. (A list whose order is not its keys' order, the board's `items` over its
    `order`, is a `Vec` in that order: R10.)
R2. **A row is its given fields** (`title`, from the event that made it, put in where it is
    made) **and what is kept of its own events**, as for any thing (H5), in the row.
R3. **A row's input is by its path, the key first** (`In::TodosRows(k, RowEvent)`), one arm per
    kind it hears when its kinds have no fields; the arm finds the row by its key (`if let
    Some(row) = self.todos_rows.get_mut(&k)`), and an event to a key with no row is taken by
    nobody.
R4. **A row whose flag that never goes back (`events is [.., Delete, ..]`) is read by nothing
    but the walk of the row's own fields is dropped once the flag is set** (`remove(&k)`): it
    can no longer change anything that is read.
R5. **Rows keyed by their position** (`[[n, Row: { id: id[n], … }] for [n, k] in
    title_box.events.reversed.enumerated]`, `events/page.rs`): `n` is how many events of the
    input came before, the input's count before this event steps it, a `u64` (`todos_rows_made`,
    the key the next row takes), read first (`let n = self.todos_rows_made;`). A row is made
    before the input's own values are stepped. (Not `place` on a page: the evaluator counts
    every event that goes inside, the page's own `Changed`s too.)
R6. **A count read only as whether it is above 0** (`deleted: remove.events.len > 0`) is a
    `bool` set by the first event (`find_sets`, found as the flips are), a flag that never goes
    back; as a row's flag it drops the row (R4) when nothing but the walk of the row and the
    tests that keep the rows it is not set on (P7) read it, and nothing reads the rows whole.
    A row whose flag is set being gone, every row the map holds has it unset (`false`).

R7. **A kept struct is kept as its fields** (`events/board.rs`; the generator's `events/lists.rs`).
    A value a `match` on an input's newest member gives that is a struct the program writes
    (a rule over the moves, `arranged[steps]: match steps { [] => { order: [0, 1, 2], made: 3 },
    [m, ..rest] => (order_step: { before: arranged[rest], move: m }).after }`, read at `moves`) is one kept value per field
    (`board_made: i32`, the list below), each typed by its start and what the arms give it (a
    whole number written at the start an `i32`, as a kept value's is; `made + 1` stays one).
    The arm works the step out once, then writes each field where it changes: a `match` the
    step chooses by is one `match` around the fields' steps (`let typed =
    adding.value.trim(); if !typed.is_empty() { … }`: the value matched is named for the arm
    that names it where an arm reads it again), a field given back as it was is not written,
    and one that grows by a constant is `+=`. What one arm writes the others do not see.
R8. **A kept list is a `Vec`, stepped in place.** `[..before.order, x]` is a `push`; a walk that
    gives each member or nothing (`[k for k in before.order, keep in match k == gone.which {
    true => [], false => [k] }]`) is a `retain` by the arms that give the member (`row.n !=
    gone.which`). A list given anew is not built.
R9. **A struct that names itself to walk a kept list is a walk done in place.** `moved: { order,
    which, list: match order { [first, second, ..later] => match second == which { true =>
    [second, first, ..later], false => [first, ..(moved: { order: [second, ..later], which
    }).list] }, short => short } }` (the arm with the list's first members, which either puts
    them in a new order and keeps the rest, or keeps the first and is the definition again on
    the rest with every other field as it is; the short list as it is) is the first place
    whose members pass the test, put in the new order: `if let Some(i) =
    xs.iter().skip(1).position(|row| row.n == which) { xs.swap(i, i + 1); }` where the test
    reads the window's last member alone, else `windows(w).position(…)`. Found by the shape of
    what is written, never by a name.
R10. **Rows made from a kept list's members are that list** (R1's note). `[[k, Item: { id: id[k],
    n: k, … }] for k in order]` over a kept list is one `Vec<Item>` in the list's order, each row
    holding its key in the field the key is given to (`n`); the list's steps are done on the
    rows (a member put last is a row made last, `let n = self.board_made;` where the key is read
    from what is kept), its first members the first rows (`vec![Item { … }, …]`), a row's
    input found by a walk (`iter_mut().find(|row| row.n == k)`), and no row dropped by its own
    events. A row's given field that reads a list made of known members and then one member
    list per event (`said: [..first_words, ..[w.value.trim for w: Add in steps.reversed, keep
    in …]]`) at the key (`said[k]`) is the member the event adds, where the kept number the key
    is (`made`) is **proved** the list's length before every event: equal at the start, and in
    every arm of every `match` the step chooses by, grown by as many as the event adds to the
    list (what is known in an arm decides the list's own choices: the event's kind, the same
    `match` on `value.trim`). Not proved: not built. Such a list read only so is not kept.

### TodoMVC: T1–T6 (`events/todomvc.rs`; the generator's `events/page.rs` "regions", `events/rows.rs`, `events.rs`)

T1. **A set of texts the program writes is an `enum`** (`Filter: in ["all", "active",
    "completed"]`: `pub enum Filter { All, Active, Completed }`, a variant per text, named for the
    set). `filter == "all"` is `filter == Filter::All`, a `match` on it takes the variants, a text
    written beside it (the start, `"all"`) is the variant. Found by what the statement writes
    (`in` a list of texts), never by a name; no `as_str` unless something writes it as a text.
T2. **Rows made by some events of an input** (`[[k, Todo: { id: id[k], added: n.value.trim }] for
    [k, n: NewTodo] in events.reversed.enumerated, keep in match n.value.trim { "" => [], _ =>
    [n] }]`): made in the arm of the kind the member is narrowed to, where the second part gives
    the member (`if !n.value.trim().is_empty() { … }`); the key the next row takes counts every
    event the input heard (`todomvc_heard`). What a row keeps is named for the field that reads
    it (`done`, `editing`, `words`); a start that reads a field the row is given is worked out
    where the row is made (`words: n.value.trim().to_string()`), and a given field read only so
    is not stored (`added`).
T3. **A handler inside each row that steps over a topic** (`answer: EventHandler: { events:
    every_todo, send: … }`, sending to the row itself) is one walk of the rows in the topic's arm:
    `for row in self.todomvc_added.values_mut() { row.done = e.done; }`, and where a row's own
    event drops it, the rows kept (`self.todomvc_added.retain(|_, row| !row.done)`).
T4. **What is inside an element is one part when every node there is known by a key and some come
    and go** (`html.graph`'s `inside_parts`, "by keys"; a node chosen by a `match`, rows a test
    chosen at run time keeps). Its own method compares what it shows: `body_changes(&self, was:
    &BodyWas, browser)`, `was` what it is worked out from (the fields of `self` it reads), kept
    at the start of each arm that can change it (`let was = self.body_was();`, before a row is
    looked up). The commands are `Diff`'s, in its order: at each element, the nodes whose key is
    gone first, then each node wanted in order, changed where it is (attributes there now that
    changed, in the order of their names, then those gone; then what is inside) or put in at its
    place. A choice of two is compared by which arm it takes (`let was_empty = …; let empty = …;`,
    named for a node it shows); rows by key, both in order (`self.map.iter().filter(test)` and
    `was.map.get(&k).filter(test)`). The method names the page's types by their last names
    (`use graph_html::patch::Step;`) and sends through one closure, every path from its
    element's (`at(&[Step::Key("foot".into())])`).
T5. **Choices of known values are worked out as choices.** A `match` on a value a `match` chooses
    among known values matches each (`spaced: { words }` on `match left { 0 => "…", _ => "…" }`); a
    format of known values and one such choice is the choice of the texts (`classes`' `text`: one
    `match left { 0 => "btn join-item tm-all btn-success", _ => "btn join-item tm-all" }`); an arm
    of a `match` on the same value takes the same arm; such a choice compared with a known value
    is a test (`theme == "dark"`). A count read only as one of two known values in turn (`theme:
    match … .len % 2 { 0 => "light", _ => "dark" }`) is a `bool` flipped, the field the choice
    between the two (`todomvc_theme`).
T6. **One arm per kind where one arm cannot be written**, and for a row's events always. A part of
    a `for` that keeps a choice of kinds, one narrowed by tests of its fields (`e: StartEdit |
    SaveEdit | (EditKey: { value: "Escape" }) in events`), is in each kind's arm known, or the
    test of the event's fields (`if e.value == "Escape" { row.editing = false; }`); a value it
    leaves as it was is not written, and a kept value an arm does not write is not compared.
    The arms of one input's kinds that start with the same statements and end with the same
    statements are one arm, what they share around a `match` on the kind (`In::TodomvcAdded(k,
    e) => { let was = …; let Some(row) = … else { return }; match e { … } self.body_changes(…);
    }`; a row an arm drops is taken out in its arm), where `handle` has no queue (H10).

Branch `todomvc-tight` (2026-12-01): the generator writes the card as the target does (2.12 to
1.27 of the target's lines: 1,009 lines to 604 against 475). Each rule holds for any program; no other events program's Rust
changed.

T7. **A `bool` an arm flips is not compared** where the page shows it (as P8 says of a row's):
    read as it was it is `!self.x`, so its attribute (`checked`) and a choice of two texts by it
    (`data-theme`: `if self.todomvc_theme { "dark" } else { "light" }`) are sent with no
    comparison, and nothing is kept for it at the start of `handle` (a value kept so is kept
    only where an arm reads it).
T8. **A region's method is written as a person writes it.** A step to a node known by a key is
    `key("foot")` (`fn key`, made once); in the walk of the rows, paths are from the row's element
    (`let at = |steps: &[Step]| at(&[&[key("todo-list"), key(k)][..], steps].concat());`); which
    arm each choice shows is worked out once at the start (`let was_empty = …; let empty = …;`),
    shared by every choice of the same value and pattern ("toggle all" is shown when `!empty`);
    a number a field of the program is worked out to, read more than once, is worked out once
    at the start, named for its field (`let left = …; let was_left = …;`, `bind_named`, in
    `page_html` and each node's function too); a choice of two known texts is compared by which
    it chooses (`(left == 0) != (was_left == 0)`), a text that is one number among known texts
    and choices by that number by the number (`left != was_left`), the one flag of an element
    that changed set or unset in one command (`value: if row.done { Value::On } else {
    Value::Off }`); statements that differ only in constants (texts, numbers, paths of `::`) are
    one walk of those constants (`for (name, filter) in [("all", Filter::All), …] { … }`).
T9. **Each node a region puts in is written by a `const` or a function of its own**, named for
    its key: known, a `const` (`EMPTY`, `SPACER`, `DESTROY`); else a function of what it reads
    (`self.foot_html()`, `self.toggle_all_html()`, `done_html(row)`), which `page_html`, a row's
    function and the other nodes' functions write it with too (`finish_page`, once every node is
    known). A choice in a row's HTML is one `format!`, the text of each arm an argument; a choice
    of two texts by a test is an `if` (`if left == 1 { "item" } else { "items" }`; `xs.len() ==
    0` is `xs.is_empty()`); a choice of more than two known texts an element of a row has is a
    `const fn` of the row named for the element and the attribute (`todo_class(row)`); the test
    that keeps the rows a keyed list shows (chosen at run time) is a `const fn` of the values of
    the program it reads and the row, named for the list (`visible(self.todomvc_filter, row)`).

Two rules of what is kept, found by working a field out at chosen counts (`find_sums`,
`find_flips`): **counts read only as a sum** with fixed coefficients and a constant (`20 +
warmer.events.len - cooler.events.len`, rally's `hits.count`) are one number, stepped by
each count's coefficient; **a count read only as whether it is odd** (`len % 2 == 1`) is a
`bool`, flipped.

## Targets for the new design (DESIGN_EVENTS.md as rewritten 2026-11-27)

`events/` holds one target per case of the design as approved: inputs are un-narrowed event
lists, topics are lists made at a statement, `EventMapping` is the one piece that emits, state
is a `Recurrence` with `history`, newest first, `EventOnChange`s look after each run, and what
is kept follows the keep policy. (Pieces renamed by the designer, 2026-11-27/28: `On` is
`EventMapping`, `Series` is `Recurrence`, `When` and `Watch` are one `EventOnChange`.) Each is an `App` with `new() -> (App, Vec<Out>)` (hands in `Start`)
and `handle(In) -> Vec<Out>`, and its own unit tests (`cargo test -p graph-codegen --test
targets ev_`). The tests that feed the same events to a target and to the evaluator's runtime
and compare every output and readable value are to be added once the new runtime is built
(branch `nd-runtime`).

Numbers (NUMBERS_PROPOSAL.md, stage 1: `Numeric` is gone): the filter and the alarm are on
`F64` (`f64`; `smoothing: 0.2.f64`); counts are `Int` as `i64`; the router's `celsius` and
the HTTP `status` are `Int32` (`i32`); the timer's `every_ms` is `Int64`. No target uses
`graph_std::Numeric`, and no `handle` here can fail.

| target | case | what it shows | rules |
| --- | --- | --- | --- |
| `events/counter.rs` | 1 | an input of one fieldless kind is a unit `In` variant; `steps.len` one `i64`; `Out` empty | N1, N2, N3a |
| `events/panel.rs` | 2 | the panel is nothing in Rust; a handler known when compiling is a `const In` (`PANEL_CLICK`); an input of a choice of kinds carries `CounterEvent` | N1, N3a, N10 |
| `events/log.rs` | 3 | a topic is an `In` variant; `notices[0..100]` a `VecDeque` window of 100 holding only `n.text` | N1, N3e |
| `events/door.rs` | 4 | a `Recurrence` fold: one `State`, a `const fn step` with an arm per arm; two doors, one step; `[Event; _]` carries `Event` | N1, N3c, N6 |
| `events/filter.rs` | 5 | a `Recurrence` over a topic; the instance's values `const`s folded into the step (`KEEP = 1.0 - SMOOTHING`) | N3c, N6 |
| `events/form.rs` | 6 | `[t, ..] => t.text, [] => ""`: one `String` per thing, the text moved in | N3b |
| `events/viewer.rs` | 7 | an `EventMapping` is an arm of its input's `match`; `Out::Read(Read)` with no `to`; the reply into the sender's input; the newest event kept as the view's `match` reads it (`Body`), its text worked out when read | N2, N3b, N5 |
| `events/todos.rs` | 8 | places counted because read; rows a `BTreeMap<Place, Row>`, reached by key (`In::TodosRows(k, _)`); `done` a flipped `bool`; `deleted` never stored: the row is dropped | N3d, N3f, N4, N8 |
| `events/http.rs` | 9 | an `EventMapping` over a topic; a `to` chosen at run time carried by the `Out` (`Entity`, the host's number); `Reply` no struct | N2, N4, N5 |
| `events/timer.rs` | 10 | two `EventOnChange`s over a `Copy` state: no memory, the state before the run is a local; first look in `new()` (`StopTimer`); a `const` `StartTimer` | N6, N7 |
| `events/alarm.rs` | 12 | two `EventOnChange`s on an `f64`, each a remembered `bool`; an `EventOnChange` on a `Copy` state with `old` the local before; its event into a topic, pushed in place (no second look) | N3e, N7 |
| `events/router.rs` | "choosing where" | forwarding is a move; a `match` on the `Entity` (a thing with an input is a direct update, the rest `Out`); a `to` that is a field of the event is not carried twice | N4, N5 |
| `events/search.rs` | rates | `quiet` the newest event waiting (`Option`) and an `Out::TickRequest` per event, the clock's `Tick` an `In` variant named for the mapping, sending once (`take`); `at_most` the time of the newest that passed (`Option<i64>`, `is_none_or`); `in_groups_of` a fixed buffer `[E; N]` and a `usize`, no allocation; each rate's number a `const` (the group's size a `usize`) | N2, N5, N6 |
| `events/page.rs` | 11 | the first page a `const` sent as one `Insertion`; each changeable part at a `const` path, its `Patch` sent in the arm that changes it; keyed rows `Insertion` at the end and `Removal` by key; `checked` an `AttributeChange`; `clicked(at) -> Option<In>` reads a click from the page as it is now | N9, N10 |

### The rules, in the order to build them

N1. **`In`: one variant per input.** An input is a list of events nobody narrows on a thing
    made at a statement (`counter.steps`), or a topic statement (`notices`); the runtime's
    own topics (`start`, `runs`) are not. The variant is the input's path in UpperCamel
    (`FrontDoor`, `Kitchen`); an input of things made in a keyed collection carries the key
    first (`TodosRows(Place, RowEvent)`). It carries the list's member: nothing for one kind
    with no fields; the kind's `struct` for one kind; for a choice of kinds an `enum` named
    for its owner (`CounterEvent`, `RowEvent`); for `[Event; _]` the `enum Event` of every
    kind the program declares. A kind with fields is a `pub struct` of them (its `id` is the
    kind); in an `enum`, a kind with no fields is a unit variant.
N2. **`Out`: one variant per kind sent to a thing outside** (an `Entity` with no input:
    `files`, `clock`, `browser`, `pager`, a connection). No `to` when it is known when
    compiling; a `to` when it is chosen at run time, unless it is a field of the event sent
    (`{ ..r, to: r.room }`: `Out::Reading(Reading)`). The variant wraps the kind's `struct`
    where one exists (the kind is an input's event or a field's type: `Out::Read(Read)`,
    which the host moves into its reply), else has the kind's fields (`Out::Reply { to,
    status, body }`). An empty `enum` when nothing goes out. With one sender of a kind, the
    reply goes into that sender's input and `Out` carries no sender; several senders would
    carry which.
N3. **What is kept, per reader of an input** (the keep policy):
    a. `steps.len`: an `i64`, `+= 1`.
    b. a `match` on the newest event (`[e, ..]`, `[l: Load, ..]`): the value it gives, set
       as each event arrives, when it is one field of the event (`t.text` → a `String`
       moved in); else which arm the newest event chose and the fields that arm reads (an
       `enum`, `Body`), the value worked out when read.
    c. a `Recurrence` with `history[1]`: one value per field, stepped in place by a `const fn`
       of the value one step ago and the newest event, one arm per arm of the `match`; a
       kind made several times has one step.
    d. `[t for t: K in steps].len % 2 == 1`: a `bool` flipped by each `K`.
    e. `xs[0..n]`: a `VecDeque` of at most `n` (made with room for `n`), newest at the
       front, of only the fields read.
    f. a value that can no longer change any output (a row whose `deleted` became true and
       is only filtered out): nothing; the thing is dropped (`remove`), and the `bool` that
       says so is never stored. (`steps is [.., K, ..]` read otherwise is a `bool` set once.)
    An input read by nothing, or only by an `EventMapping` through its newest event, keeps nothing.
N4. **Where an event goes.** Known when compiling: a direct update of the thing's kept
    values in the arm, or a push to `out`. Chosen at run time: a `match` on the `Entity`
    (`enum Entity`: a variant per thing the program names, and `Host(u64)`; just `struct
    Entity(u64)` when no thing of the program has an id), an arm per thing with an input (a
    direct update), the rest out; a thing made while running is reached by its key
    (`get_mut`), and a key with no thing takes nothing.
N5. **An `EventMapping` is an arm of its `each`'s input**: what it emits, worked out with the
    handed-in event as its `event`, is pushed (or delivered, N4) in that arm; a forward (`{ ..a, to: … }`)
    moves the event.
N6. **Values known when compiling are `const`s**: an instance's parameters folded into its
    step (`SMOOTHING`, `KEEP`, `INITIAL`), what an `EventOnChange` sends (`START_TIMER`), a
    window's length (`LOG_LINES`), the first page and the paths of its parts.
N7. **`EventOnChange`s look at the end of `handle`**, in the order written; nothing of
    `runs` is stored. What one saw last: the watched value at the start of the run, a local,
    when it is `Copy` and changes only inside runs (the door's state: its `old` is that
    local); else a field (one over a test of an `f64`: the `bool` it saw). The first look is
    in `new()` with every value known, so the memories are plain values: the first look has
    `old: None` and sends what `send` says for it. What they send starts a new run with
    another look; that look is written only when what was sent can change something an
    `EventOnChange` reads (here it never can).
N8. **Places are counted only when read**: `next_place`; `Start` is 0 and its `RunDone` 1, then
    each handed-in event and each event sent inside take the next, and each run's `RunDone`
    the one after. Events sent outside take none, and a run of only outside events adds no
    `RunDone`. An `OrderedMap` keyed by places in the order they came is a `BTreeMap`: a new
    key is the greatest.
N9. **The page**: the first page is a `const` sent as one `Insertion` on `Start`; only parts that
    can change are watched, each at a `const` path; a part only one arm changes is looked at
    in that arm; a text part keeps its text (an empty text is no node: `Insertion`/`Removal`);
    a count's text is compared as the count; keyed rows: `Insertion` at the new key's place,
    `Removal` by key (or the row's `on_removed`), `Move` when keys can be reordered; an
    attribute is an `AttributeChange`. One `Patch` per changed part, in page order.
N10. **Handlers**: a handler whose event and destination are known when compiling is a `const
    In` (`COUNTER_CLICK`, `PANEL_CLICK`); on a page, `clicked(&self, at) -> Option<In>`
    matches the path the browser reports, a row's handlers found by its key (`Step::Key`)
    among the rows kept, places inside counting only nodes that are there.

### The generator against these rules (ev2-gen, 2026-11-27)

`crates/graph-codegen/src/events.rs` (it replaces `app.rs`, the earlier pieces' lowering,
which the library no longer had anything for) lowers the new design. It reads the program and
the library as written, works values out when compiling where they are known and as Rust
where they are not, and finds the library's pieces by their literals (`EventMapping`,
`Recurrence`, `Entity`, `format`, `same`), as the runtime does. `EventOnChange` is not known
to it: it is lowered from its library text, a `Recurrence` over `runs` and an `EventMapping`
over `runs`.
`crates/graph/tests/all/events_agree.rs` hands each program the same events three ways (the
generated `App`, the target, the evaluator's runtime) and compares what each sends and every
kept value; `crates/cargo-graph/tests/all/targets_compare.rs` (`ev_*_against_its_target`)
holds each ratio under a ceiling.

| target | generated | target | ratio |
| --- | ---: | ---: | ---: |
| `events/counter.rs` | 21 | 22 | 0.95 |
| `events/log.rs` | 34 | 33 | 1.03 |
| `events/door.rs` | 49 | 49 | 1.00 |
| `events/filter.rs` | 27 | 29 | 0.93 |
| `events/form.rs` | 32 | 32 | 1.00 |
| `events/viewer.rs` | 57 | 74 | 0.77 |
| `events/http.rs` | 30 | 29 | 1.03 |
| `events/timer.rs` | 63 | 64 | 0.98 |
| `events/alarm.rs` | 119 | 104 | 1.14 |
| `events/router.rs` | 72 | 65 | 1.11 |
| `events/panel.rs`, `todos.rs`, `page.rs` | — | — | not built |

Built: N1 (inputs and topics; one kind, a choice named for its owner, `Event`), N2 (`Out`,
wrapping the kind's struct where there is one, a `to` only when chosen at run time and no
field of the event), N3a, N3b (first clause: the value kept), N3c (a step `const fn` on a
generated type, shared by every thing of a definition; inline for an `f64`), N3e (the window
of the fields read, moved in where the event is read once), N4 (known: a direct update or an
`Out`; chosen at run time: a `match` on `Entity`, an arm per thing with an input), N5, N6
(an instance's numbers are `const`s named for the field; `1 - smoothing` is written
`(1.0 - SMOOTHING)`, not a named `KEEP`), N7 (the looks at the end of `handle`, the first in
`new()` with every value known; a kept `Option` that is never `None` after it kept as its
value; a value of `runs` that reads only `Copy` + `Eq` kept values is not stored, and one step
ago is its arm worked out on a copy of those values taken at the start of `handle`; a look
whose events change what the looks read is refused as not built).

Where the generated code differs from the target (each target left as the ideal):

- `viewer.rs`: the newest event is kept as the text (`viewer_shown: String`, `format!` per
  event), not as the arm it chose (`Body`, N3b's second clause, not built).
- `timer.rs`: the two `EventOnChange`s are two `if`s on the state before and after (`if
  !(garage == self.garage) { if let Status::Open = self.garage { … } }`), not one `match` after
  an early return.
- `alarm.rs`: the `EventOnChange`s assign their `bool` and compare with a copy
  (`before_hot_alert`);
  the window's push is written twice (no `fn log`).
- `counter.rs`, `form.rs`, `http.rs`: the same items; `handle` of one input is a `let`, and
  one that only sends gives `vec![…]`.
- `router.rs`: the handed-in event is matched by reference (`match &e`, `Out::Alarm(*a)`):
  the generator moves the event only where it is read once.

Not built: N3b's `Body`, N3d/N3f/N8 and things made while running (`todos.rs`: "the field
`reversed` of an input"), N9/N10 (`page.rs`, `panel.rs`: a view needs `html.graph`'s
elements). Their `ev_*` checks are ignored with that note.

Programs changed to run on the library as built (each target says so): `filter.rs` and
`alarm.rs` are on `F64` (`0.2f64`, numbers stage 1); `counter.rs`, `form.rs` and `todos.rs` leave out their views and `viewer.rs` reads its text
as a field `shown` (a view needs `html.graph`, and a page part no page reads costs nothing).

### Points the agreement tests must settle (with nd-runtime)

- **Places**: N8's counting (`RunDone` takes a place; outside events and runs of only outside
  events do not) is this file's reading of the design; the keys in `todos.rs` and `page.rs`
  follow it.
- **The first look**: `EventOnChange`'s `old` needs to be `None` at the first `RunDone`, where
  `Recurrence` gives the value before any step (its `seen.now` is `None` with no steps); the
  targets follow the prose (a condition true at `Start` sends; the first
  `DoorMoved` has `old: None`).
- **Program changes**: case 2's counter takes `[OnClick | Increment; _]` (case 1's
  `[OnClick; _]` does not fit an `Increment`); case 12's `notices` is `[DoorMoved; _]` (the
  design sends `DoorMoved` to case 3's `[Notice; _]`), read by `log: { moves: notices[0..100]
  }`; the router's kinds (`Alarm`, `Reading { room, celsius }`, `Note`) and readers are made
  up to make it whole; the checks of the filter use `0.5`, exact in `f64`.
- **`[Event; _]`** carries the kinds the program declares, not the library's (`Start`,
  `RunDone`, `Patch`).
- **The page**: a row's HTML (`<li data-key="k"><input type="checkbox" onclick>…`) is written
  from `html.graph`'s rules as read, not yet checked; `Connected` (a browser that connects
  later) is not in the new design's case 11 and not in the target.

The `events_*.rs` targets of the earlier pieces (`Receiver`, `Sender`, `Machine`, a global
log) that these replace are marked in the next section; those whose new target the generator
builds are removed (ev2-gen: counter, door, form, viewer, http, timer, filter, alarm), with
the earlier agreement tests (`crates/graph/tests/events_rust.rs`).

## Event apps of the earlier pieces (replaced by "Targets for the new design")

**Replaced** (removed where the new target is built, ev2-gen; `events_panel.rs`,
`events_todos.rs` and `events_page.rs` are left until theirs are): `events_counter.rs`,
`events_panel.rs`, `events_door.rs`, `events_form.rs`, `events_viewer.rs`, `events_todos.rs`,
`events_http.rs`, `events_timer.rs`, `events_filter.rs`, `events_alarm.rs`, `events_page.rs` are the cases on the earlier pieces (a global log,
`Receiver`, `Sender`, `Machine`); `events/` replaces them, and they go once the generator and
`targets_compare.rs` move. `events_order.rs` and `events_mirror.rs` are `events/order.rs`
and `events/mirror.rs`, `scale_counter.rs`'s `acc` and `events_monitor.rs` (the runner cell's)
are written again on `EventHandler` (branch `event-rust`; `events_todomvc.rs` is replaced by
`events/todomvc.rs`, branch `todomvc-rust`). The rally, the board and the watches are `events/rally.rs`, `events/board.rs`
and `events/watching.rs` (branch `ev-rust`), on the design's interface, each checked against
the evaluator event by event.

A program on events is one `App`: `App::new() -> (App, Vec<Out>)` hands in `Start`,
`app.handle(e: In) -> Vec<Out>` hands in one event and gives what was sent outside; one
`enum In`, one `enum Out`, state updated in place. Each target is checked event by event
against the evaluator's runtime (`graph_compiler::book::events::App`): what is sent, who sent
it, and the values the program shows. The programs are the cases' as built
(`crates/graph-compiler/tests/events.rs`, `crates/graph-html/tests/page_events.rs`).

| target | case | what it shows |
| --- | --- | --- |
| `events_counter.rs` | 1, 2 | a count kept as a number; the panel's `Increment` a direct update; a `Watch` sending outside |
| `events_door.rs` | 4, 12 | a `Machine` as one state stepped by a `const fn`; a `Watch` on another thing's value |
| `events_panel.rs` | 2, 3 | who hears what is worked out when compiling: an event to the panel is heard by the log (it listens to `panel`) and answered with a direct update of the counter; `log.lines` is a `Vec<Kind>`, the one list a reader needs whole; `Out` is an empty enum |
| `events_form.rs` | 6 | `events_in[-1].text or ""`: one `String` per field, set by each event, starting at the `or`'s value; three statements are three fields, not a collection |
| `events_viewer.rs` | 7 | a request out (`Out::Read`), the reply in (`In::ReadCompleted { request: Read, … }`): a kind that is a field's type is a struct; `from` known when compiling is `Out::from()`, a `const fn`; `shown` (a `match events_in[-1]` read later) kept as its value |
| `events_todos.rs` | 8 | things made at run time: an `OrderedMap` keyed `0..n` in order is a `Vec`; a row is `To::TodosRow(n)`, the receiver chosen at run time, reached by its key; `[t for t: Toggle in events_in].len % 2 == 1` a `bool` flipped, `events_in is [.._, Delete, .._]` a `bool` set |
| `events_http.rs` | 9 | a `to` chosen at run time (`r.conn`): `enum Id` (the program's named things and `Host(u64)`), a `match` on it collapsing to "out" since no receiver has an id; `App` a unit struct |
| `events_timer.rs` | 10 | `events_out` over `before.state` and `state`: the state before kept in a local around the step, never stored; a `Machine` that sends answers its steps only (`handled` is its `steps`), so an event that is no step goes to an arm that sends nothing, and `Init` (at `Start`) sends what its `before` of `None` gives |
| `events_filter.rs` | 5 | a `Machine` over a channel with its instance's parameters folded into its step; readings and state `F64`, so `f64`, with the exact smoothing factor rounded when compiling (`* 0.2`, `* 0.8`); a `handle` that cannot fail |
| `events_alarm.rs` | 12 | `When` inline after the run: one remembered `bool` per `When`, compared, then `send` when it became `true`; the first look done in `new()`, so the memory is no `Option` and `new()` sends `Cooled` |
| `events_monitor.rs` | the sensor | a `Machine` over a pool of counts (`PoolVec<u16, 8>`) lent to its step and summed where it is kept; the units folded into one literal; the step's three fields from one `match`, the pressure a `let` the others read; an empty window `before`; a `Watch` whose `old` is read kept as a plain `bool`, its first look done when compiling |
| `scale_counter.rs` | `scale` + `acc` | a plain struct beside an `App`; `match before.total + a.step { t: Int64 => t, _ => 0 }` is `checked_add`; the step a `const fn` of the one field of the one kind it steps on |
| `events_order.rs` | answers in the log's order | a cascade known when compiling with no cycle worked out when compiling (breadth first): `rec` hears `Note` then `Pong`, in place, no queue, a `handle` that cannot fail |
| `events_rally.rs` | answers to each other | a run-time queue (`VecDeque<In>`) with the limit, `Cascade` past it; nothing at `Start`, so no queue there |
| `events_mirror.rs` | watches that look again | the watches look until nothing changes, all first and then each sends, a watch's event inside handled in place; the first looks done when compiling (`new()` is the state after them and two `Show`s), the memories plain counts |
| `events_page.rs` | 11 | the first page a `const` sent as one `Insertion`, `Connected` the page written now; only parts that can change are watched, each a `const` path, the watch's memory the value itself; one `Patch` per changed part (`TextChange`, or `Insertion`/`Removal` of a text that becomes or stops being empty, `AttributeChange` for an attribute worked out from the count) as `graph_html::patch::Command`s |

### The rules of the lowering (what the generator implements)

Interface:

1. **`To`**: one unit variant per receiver with an id made at a statement (`Counter`), one
   tuple variant per receiver made in a keyed collection, carrying its key
   (`TodosRow(usize)`), and `Topic(String)` always. Things outside (`files`, `clock`,
   `browser`, an `Entity` that is no receiver: `pager`, `client`) are not in `To`: an event is
   handed to the program, never to them.
2. **`In`**: one variant per kind the program declares (and `Connected` where the program
   hears it), its fields inline after `to: To`. A kind used as a field's type
   (`request: Read`) is also a `pub struct`, and fields of that type hold it.
3. **`Out`**: one variant per kind that can reach a thing outside. No `to` when the place is
   known when compiling (`files`, `clock`, `pager`); `to: Id` when it is chosen at run time
   (`Reply { to: Id, … }`). An empty `enum Out {}` when nothing goes out; `handle` keeps its
   `Vec<Out>`.
4. **`from`**: where every `Out` variant has one sender with an id, `Out::from(&self) -> To`
   is a `const fn` giving it (the host answers there); nothing is stored. (A kind sent out by
   several things, or by a thing chosen at run time, would carry `from: To` as a field.)
   Senders with no id give none.
5. **`Id`** (for fields of the set `Id`): one variant per thing the program names, and
   `Host(u64)` for those the host makes while running. Kinds' ids are not in it.
6. **`handle` fails only where the program can have no value** (whole numbers past the
   `Int64` the program keeps them in, a step whose `match` has no arm): then it returns
   `Result<Vec<Out>, Refusal>`, and keeps failing, since every value is a fold over every
   event so far. Floats never make it fail: every two `F64`s (and an `F32` with an `F64`,
   and either with an exact number) have a sum.

Routing:

7. **Who hears an event is worked out when compiling**: each `(kind, to)` arm runs, in log
   order, every receiver that hears it (its own id, or an address in its `listens_to`: a
   thing in `To`, a channel compared as text in a `To::Topic` arm).
8. **An answer to a receiver known when compiling is a direct update** inside the arm (the
   panel's `Increment` is `counter_count += 1`; a `Machine`'s event is a call of its step),
   in the order the log would hold it, when nothing else that hears the same event could
   tell the difference. An answer to a thing outside is pushed to `out`.
9. **A receiver chosen at run time** is a `match` on the value: a key into the collection
   (`rows.get_mut(n)`, nobody hears a key with no row), or an `Id` (an arm per receiver among
   the ids, the rest out).

State, kept only as its readers need:

10. `events_in.len`: an integer, `+= 1`.
11. `events_in[-1].f or d`, and a field that is a `match events_in[-1]` read after the run:
    the value, set when an event arrives, starting at what it is for no event.
12. A field read only by `events_out` through `events_in[-1]`: nothing.
13. A list read whole (`[e.id for e in events_in]`): a `Vec`, pushed.
14. `[x for x: K in events_in].len % 2 == 1`: a `bool` flipped by each `K`;
    `events_in is [.._, K, .._]`: a `bool` set by the first `K`.
15. A `Machine`: its fields (one `f64`, one `DoorState`), stepped in place; the
    instance's parameters known when compiling are folded into the step. `before` read by
    `events_out` is a local copy around the step, never stored.
16. An `OrderedMap` keyed `0..n` in the order added: a `Vec` indexed by the key.
17. A `Watch`: the value it last saw. When the first look is in `new()` (every value
    known), it is a plain value, else an `Option`. When the watched value is read by nothing
    else, the program's value and the watch's memory are one field: the run computes the
    new value in a local and compares. A text `f"{n}"` of one integer is watched as the
    integer.
18. Watches run after the run, in the order declared (the page: the order of its parts),
    each inline with what its `on_change` causes: `When` sends when the new value is `true`;
    a page part sends its own `Patch`.

Values and constants:

19. Everything known when compiling is a literal or a `const`: `smoothing`, `every_ms`,
    `status`, the page's first HTML, each part's path.
20. *(Removed with `Number | F64`, NUMBERS_PROPOSAL stage 1.)* A program that says `F64` gets
    `f64` and Rust's own `f64` operators, which agree with `F64`'s written in the prelude; an
    exact number beside one is the `f64` nearest it, a constant rounded when compiling. A
    union of numbers of different Rust forms (`Number | F64`) is an `enum` of one variant
    per form, by the rule for any union.

What the targets found in the evaluator (2026-11-27): the page's `a: AttributeChanged` arm
never matches the events its watches send, so no `AttributeChange` is sent (the page target has
no attribute that changes until it does); `events_in is [.._, Delete, .._]` is refused
(E-PATTERN, "fits the list in 2 ways") once a row has two `Delete`s, though the pattern
names nothing. Not covered: keyed lists on the page (`keyed_changes` is not watched yet), and
events nobody takes (`Unhandled`, an open question): the targets drop them.

### The generator against these rules (ev-rustapp, then ev-rustapp-2, 2026-11-27)

`crates/graph-codegen/src/app.rs` writes the `App`; `crates/graph/tests/events_rust.rs` runs
each program through `graph!` and the evaluator's runtime side by side, and
`crates/cargo-graph/tests/targets_compare.rs` (`events_*_against_its_target`) holds each
ratio under a ceiling:

| target | generated | target | ratio |
| --- | ---: | ---: | ---: |
| `events_counter.rs` | 68 | 78 | 0.87 |
| `events_door.rs` | 106 | 108 | 0.98 |
| `events_panel.rs` | 57 | 61 | 0.93 |
| `events_form.rs` | 47 | 41 | 1.15 |
| `events_viewer.rs` | 63 | 73 | 0.86 |
| `events_timer.rs` | 109 | 102 | 1.07 |
| `events_http.rs` | 40 | 45 | 0.89 |
| `events_filter.rs` | 71 | 92 | 0.77 |
| `events_alarm.rs` | 114 | 139 | 0.82 |
| `events_todos.rs` | 54 | 65 | 0.83 |
| `events_page.rs` | — | — | not built |

Rules 1–5, 7–16, 18, 19 are built as written (round 2: rule 5 with things outside written as
`Entity`, OPEN_QUESTIONS 99.9; rules 9 and 16, things made while running; rule 14, a parity
as a flipped `bool`), with these differences:

- Rule 17: a watch's memory is a plain value when every watch's first look is known when
  compiling (its start is, nothing is sent before it, no event reads `old`), and `new()`
  sends the first look's events; else an `Option` (the door, whose `DoorMoved` reads `old`).
  The counter's target keeps an `Option`; the generator, following the rule, does not. A
  watched value read by nothing else is still kept beside the program's value (the single
  field is not built).
- Rule 20 (removed): `graph_std::Number | F64` is gone; floats are `f64`.
- Rule 6 holds, and also: where inline delivery would not give the log's order (an answer
  inside before a later event, an answer outside before a later event outside, a later
  event's fields read after an earlier one changed them, events that answer each other, a
  watch's event that changes what is kept), the program gets a run-time queue (`handle`,
  `drain`, `run`; answers to things inside pushed as `In`s; the watches looking again until
  nothing changes) and `handle` returns `Result<Vec<Out>, graph_runtime::Cascade>`, the
  limit (`graph_runtime::EVENT_LIMIT`, 500, as the evaluator's) set with `set_limit`
  (`graph_runtime::Stop` when a value can also have none). `events_rust.rs`'s `order`,
  `rally` and `mirror` check it against the evaluator; no target is written for it yet.
- Things made while running are built for receivers that keep counts, parities, "one has
  arrived", values worked out from what they were made from; not for ones that send, listen
  to a channel, watch or are `Machine`s.
- The page (18's page parts, `events_page`) is not built: it needs the lowering to work out
  `html.graph`'s `parts_of`, `Diff`, `text_changes` and `attribute_change` (struct walks,
  `for` of several parts, `.enumerated`, list patterns with a rest, `Html` written out with
  run-time holes) and `Command` as `graph_html::patch::Command`.
- Every `(kind, to)` is its own arm, identical arms joined with `|`; a `Machine` that sends
  repeats its send per kind it steps on (the timer), where the target steps once on a
  `DoorEvent` and sends once.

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
   step that read an input that is not `Copy` had a cell (`count: comments.len`, `ys[0] or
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

## Codegen loop 2 (2026-11-27): the waste loop 1 left, by general cause

Generated lines against the target, before and after (ratio; targets not listed did not
change):

| target | before | after |
| --- | ---: | ---: |
| `ordered_map` | 157/90 (1.74) | 125/90 (1.39) |
| `fields_by_name` | 133/82 (1.62) | 130/85 (1.53) |
| `members` | 283/219 (1.29) | 273/219 (1.25) |
| `lists` | 285/232 (1.23) | 273/232 (1.18) |
| `picks` | 165/137 (1.20) | 164/137 (1.20) |
| `choices` | 281/258 (1.09) | 276/258 (1.07) |
| `shares` | 189/168 (1.12) | 190/168 (1.13) |

`fields_by_name.rs` gained `K::into_inner` (82 → 85 lines): every other target with a set
type that is not `Copy` (`choices`, `lists`, `members`, `shares`) gives its value back with
`into_inner`, and the generator writes it for each; the target was the one without it.
`shares` is one line longer: `Amount`'s test is now written in its `new`, as the target
writes it, and `prettyplease` lays the `BigRational` comparison over three lines there.

The general rules (each with a test in `crates/graph/tests/target_rules.rs`, or `tidy`'s
tests):

1. **A list a loop's body reads is lent as the slice it is kept as** (`template_body`,
   `given_kept_lists`, `slice_reads_only`): when every loop over a body gives a captured list
   that a store keeps (`VecList`, `PoolVec`) and the body only walks it, counts it or reads it
   at a place, the body takes `&[T]` and the loop gives `ids.as_slice()`; nothing is copied
   into a run-time `Vector`. `Thread`'s condition is then one expression, written where it is
   tested (no `fn condition`: the `KNOWN_GAPS` entry is gone). `members` −11.
2. **A list a `for` makes for a store is made as the store's `Vec` at once** (`Term::Cast`
   of a loop, `made_for_store`; `each_expr`): `VecList::from_vec(xs.iter().map(…).collect())`,
   with no run-time vector and no cell of its own when nothing else reads it; and a list a
   plain body makes is `iter().map(…).collect()` (`filter(…)` for a filter), not pushed one
   member at a time. A loop body the generator cannot name (`each2`), one expression read
   once, is written in the loop (`tidy`, `IN_PLACE`): `.map(|x| x.0.clone())`.
   `ordered_map`'s `names` −15.
3. **A map read only where its names are unique, and that test, are one value made in one
   pass** (`choose_option_maps`, `option_guard`, `option_live`): `match { k: v for [k, v] in
   xs } { NotUnique => a, m => … m … }` keeps one `Option<HashMap<K, V>>`, `None` as soon as
   a name comes with a second value, and the choice is `match self.at() { None => a,
   Some(map) => … }`. A map is a `HashMap` when what Rust runs only looks it up: a value the
   program names but nothing Rust runs reads (`menu.at` read only through `match`, the
   outputs of a struct that is not exported) is no longer a use (`Maps::live`). `ordered_map`
   −17.
4. **One text among some known texts is `matches!(k.as_str(), "x" | "y" | "z")`**
   (`text_among`), however its `or`s nest, as one number in some ranges is; and **a set's
   test of one expression is written in its `new`** for a type that is not `Copy` too (on
   `v`, or `&v`), a `match` bound first (`let ok = match …;`, as clippy's
   `blocks_in_conditions` asks). `fields_by_name`, `choices`, `lists`, `members`.
5. **A choice on a list being long enough whose side reads members at known places from
   either end is a slice pattern** (`slice_arm`, `len_offset`): `match xs.as_slice() { [at,
   rest @ .., back] => … rest.len() …, _ => … }`; the length tests and `len - 1` are no
   steps of their own. `lists`' `ends` −10, `ordered_map`'s `first`.
6. **A key only asked about is `contains_key`** (no value is read at it anywhere), and a text
   a struct keeps is looked up where it is kept (`&*c.author`, `store_text_ref`), not copied
   into a `String` first. A `Copy` value found is `.copied()`, a known other value
   `unwrap_or(-1)`, not `unwrap_or_else(|| -1)`. `picks`, `fields_by_name`, `ordered_map`.
7. `prettyplease`'s layout of `Refusal::new(…)`, one argument a line: not changed. The
   targets write the call on two lines past the width `prettyplease` keeps to; no honest
   rule makes it write them so (a shorter call would only move the arguments elsewhere).

Not changed, on purpose: `fields_by_name`'s `flat` keeps its cell and is lent (OPEN_QUESTIONS
78/80 decided that every struct output is); the target returns it by value with no cell.

What is left, by general cause (input for the next round):

- **`Refusal::new(…)` laid out one argument a line** (`sets` 1.37, `span`, `typed`, `clamp`,
  `members`): formatting only.
- **A condition's refusal says `the test: true`** where the target says what does not hold
  (`members`' `Thread`, `picks`' comments: "`author: in […]` does not hold for every
  comment"): `show_test` does not describe a condition on each member of a list.
- **A loop body with a `let` stays a `fn`** (`member_comments`: `let x = p0.user;
  c0.iter().any(|m| *m == x)`), where the target writes `ids.contains(&c.user)` in the
  loop: a member of a slice compared with a value is `contains`, and a `let` of a field read
  once is the field.
- **A filter then a map is two loops and a run-time vector between** (`[v for [_, v: > 2] in
  pairs]`: a `Vector` of the pairs kept, then mapped): one iterator, `filter(…).map(…)`.
- **Steps named by their term** (`s215` for `menu.at`): named for the field they are.
- **`fields_by_name`'s `same_0`** (a `fn` comparing two `Point`s field by field, for `flat`'s
  cell) where `Point` derives `PartialEq`: goes with the `flat` question above.

## Codegen loop 3 (2026-11-27): the waste loop 2 left, by general cause

Generated lines against the target, before and after (ratio; targets not listed did not
change):

| target | before | after |
| --- | ---: | ---: |
| `members` | 273/219 (1.25) | 257/219 (1.17) |
| `page` | 235/212 (1.11) | 205/212 (0.97) |
| `picks` | 164/137 (1.20) | 161/137 (1.18) |
| `lists` | 273/232 (1.18) | 270/232 (1.16) |
| `ordered_map` | 125/90 (1.39) | 123/90 (1.37) |
| `tagged` | 79/116 (0.68) | 77/116 (0.66) |
| `shares` | 190/168 (1.13) | 192/168 (1.14) |

The event targets did not change: what is longer there than the target (`events_form` 1.15,
`events_timer` 1.07) is the `App`'s structure (`new` writing each field where the target
derives `Default`; a `match` per event and target where the target matches the target once,
or works out the step first and matches the states once), which is the event generator's.

The general rules (each with a test in `crates/graph/tests/target_rules.rs`, "codegen loop
3", or `tidy`'s tests):

1. **A member compared with the members of a list is `contains`** (`ListOp::Contains`):
   `ids.contains(&c.user)`, on a slice as on a run-time vector (graph-runtime's `Vector` got
   the same `contains`), not `{ let x = c.user; ids.iter().any(|m| *m == x) }`. **One number
   among known numbers or ranges is `matches!`** (`num_among`), however its `or`s nest, as
   one text among known texts is: `matches!(c.user, 3 | 5 | 8)`. **A `let` of a field read
   once is the field** (`tidy`, `let_of_field_read_once`, in a macro's arguments too). Then
   **a small `fn` written where it is called is written there however they nest** (`tidy`
   runs `inline_small_fns` until nothing changes: a loop body called in a condition that is
   itself written in `new` was left behind), outside every struct's module too (a set's test
   in its `new`), a lone `matches!(…)` being the `fn`'s expression; only a private `fn` is
   inlined or dropped, and a bare name in a macro (`cells [names]`) is no call. `Thread`,
   `Authored` and `Fixed`'s tests are each one closure in `new`, as the targets write them:
   `.all(|x| inputs.ids.as_slice().contains(&x.user))`. `members` −16, `picks` −3.
2. **A list a loop makes that one walk over it reads, and nothing else, is walked with it**
   (`graph-compiler`'s `plan`, `walked_with`; `walk_iter`): a map or a filter read once by a
   map, a filter, an `all`, a `sum` or a `join` that reads no input the list does not has no
   slot, and the walks are one iterator: `xs.iter().filter(|&x| x.1 > 2).map(|x| x.1)`,
   `.map(…).sum()`; a join writes each text into the one it makes. No run-time `Vector`, no
   cell between. `page`'s comments (with rules 3, 5 and 6, `page` −30).
3. **A step is named for the field it is** (`graph-compiler`, `Cx::name_term`): the field the
   program writes a value as names it even on a struct made from one of the library's
   (`db` of `UserProfile: Component: { db: … }`, `written` of `comment_list`), when no
   definition of the library writes that field (`from` of `get: { from: … }` names nothing);
   a field of the library's that the program reads names it too (`menu.at` is `at`), but
   gives way to a field of the program's own; the map a choice gives is named for the field
   too (`match … { NotUnique => {}, found => found }`). `ordered_map`'s `s215` is `at`,
   `page`'s `s6101` `db`, `s6118` `each`, `html` `written`.
4. **A condition on each member of a list says what fails** (`show_each`): "`user: author`
   does not hold for every comment", "`user: in ids` …", "`author: in [k for [k, _] in users]`
   …", "`user: 3 | 5 | 8` does not hold for every member" (a set of lists), where it said
   "`the test: true` does not hold". `members`, `picks`.
5. **A map whose names must be unique is looked up, then added to** (one-pass and emptied
   forms): `match m.get(k) { Some(was) if *was != *v => return None, Some(_) => {}, None => {
   m.insert(k.clone(), *v); } }`, the key copied only into the map (the `Entry` form copied
   it for every pair). `ordered_map` −4, `page`.
6. **A step one other step reads, that reads no input its reader does not, has no cell**
   (`lazy.rs`, `hosted`): it is worked out again exactly when its reader is, so it is a local
   of the reader's work (`page`'s `written` in `talk`). **One of some known texts chosen in a
   few operations is a `&'static str`** with no cell (`page`'s `class`). **A cell's work that
   reads only inputs, one expression, is written in its cell** (`IN_PLACE`), as the targets
   write `names`, `out`: no free `fn` and a call (one made the same way by two structs is
   still shared, `share_steps`). `lists`' `label` and `tagged`'s `value` (−3, −2); `ordered_map`'s
   `names` and `shares`' `out` (+2 each: `prettyplease` lays the closure over more lines than
   the call took).
7. **A text made only to be written in a plain `{}` hole is not made** (`tidy`):
   `format!("key {}", k.key)`, not `k.key.to_string()`.

Ceilings lowered to where the generator is (`members` 1.18, `page` 0.97, `picks` 1.18,
`lists` 1.17, `ordered_map` 1.37, `tagged` 0.67), and required patterns added so each rule
stays (`targets_compare.rs`). One raised: `shares` 1.14 → 1.15, as rule 6 writes `out`'s
work in its cell as the target does and `prettyplease` lays the closure over more lines than
the `fn` and its call took (layout, not work). No target was changed.

What is left, by general cause (input for round 4):

- **Layout** (`sets` 1.37, `span`, `typed`, `clamp`, `unique`): `prettyplease` lays
  `Refusal::new(…)` and a long signature (`update`, a setter) one part a line where the
  targets write two lines. Formatting, not work.
- **`fields_by_name`'s `flat`** (1.53): a struct output kept in a cell and lent (OPEN_QUESTIONS
  78/80) where the target returns it by value; and its `same_0`. For the designer.
- **A list a store keeps is walked as `.as_slice().iter()`** where `members`, `picks` and
  `page` write `.iter()` (graph-std's `VecList` has it) but `lists` and `ordered_map` write
  `.as_slice().iter()`: the targets disagree, and `prettyplease` breaks the longer chain over
  five lines (`members`, `picks`). The targets should pick one.
- **A step's `fn` over a list kept by a store takes the store** (`fn at(menu_pairs:
  &VecList<…>)`, `let pairs = ….iter(); with_capacity(pairs.size_hint().0)`) where the target
  takes the slice (`fn at(pairs: &[(String, i32)])`, `pairs.len()`): `ordered_map` 1.37.
- **A text made and then copied into a format** (`page`'s `talk`: the comments joined into
  `written`, then `format!("<ul…>{}</ul>", written)`): the join's step is hosted, so
  `fused_join`'s `pre`/`post` form (one `String`, the format's text written around the walk)
  is not reached. A format whose hole is a join it alone reads should write into one text.
- **Steps the program does not name** (`page`'s `s6104`, whether the selected user is
  missing, and `s6115`, the escaped name: made of the library's `get` and `esc`; `counter`'s
  `s41`, `was + 1`, and `s44`, `now` before it is a `Count`): no field is that value; a name
  from what they are made of (`user_missing`, `shown`) would need a rule of its own.
- **A sum of a map is two maps** (`.map(|x| *x as i64 * 2).map(|v| v as i128).sum()`): the
  widening to the sum's type is a map of its own.
- **`Fixed`'s set type is `Comments`** where `members` names it `FixedComments` (but `lists`
  names its `P`, `Xs` with no owner): the targets disagree on naming a member list's set
  type; and its doc says "not in `comments`" where the target says "a member's `user` is not
  in `Users`" (the member's set name is not kept to the generator).
- **Events**: the `App`'s structure, for the event generator (see above).

## Codegen loop 4 (2026-11-27): the targets agree, then the waste loop 3 left

First the targets were made to agree with each other ("Conventions" above: a store walks
itself with `iter()`; a set a field narrows is named for the field; a step's `fn` takes the
slice), then the generator was changed to write them, by general rules only.

Generated lines against the target, before and after (ratio; targets not listed did not
change):

| target | before | after |
| --- | ---: | ---: |
| `page` | 205/212 (0.97) | 179/212 (0.84) |
| `ordered_map` | 123/90 (1.37) | 118/90 (1.31) |
| `members` | 257/219 (1.17) | 252/219 (1.15) |
| `picks` | 161/137 (1.18) | 156/137 (1.14) |
| `lists` | 270/232 (1.16) | 263/232 (1.13) |
| `monitor` | 286/286 (1.00) | 279/285 (0.98) |
| `card` | 100/100 (1.00) | 99/100 (0.99) |
| `counter` | 80/83 (0.96) | 82/83 (0.99) |
| `events_form` | 47/41 (1.15) | 40/41 (0.98) |
| `events_counter` | 68/78 (0.87) | 62/78 (0.79) |
| `events_panel` | 57/61 (0.93) | 51/61 (0.84) |
| `events_viewer` | 63/73 (0.86) | 58/73 (0.79) |

(`monitor`'s target lost a line: `mean` takes the slice, so its `let xs = samples.as_slice();`
is gone.)

The general rules (each with a test in `crates/graph/tests/target_rules.rs`, "codegen loop
4", or `tidy`'s `loop4` tests; `targets_compare` now refuses a step named `s` and a number
in every program):

1. **A store walks itself** (`tidy`): `xs.as_slice().iter()` is `xs.iter()` (graph-std's
   `PoolVec` got `iter`, as `VecList` and `Vec` have it). `members`, `picks`, `monitor`,
   `lists`, `positions`, `ordered_map`; `prettyplease` no longer breaks the chains over five
   lines.
2. **A step's `fn` takes the slice** (`lazy.rs`, `free_step`, `slice_reads_only`; `tidy`,
   `slice_params`): a store the work only walks, counts or reads as a slice is a `&[T]`
   parameter, given `xs.as_slice()`; a private `fn` of a module that takes `&VecList<T>` or
   `&PoolVec<T, N>` likewise (`unique`'s conditions), when it is only called by name. A walk
   that knows its length gives a map its capacity with `len()`, not `size_hint().0`. A `fn`
   given the slice of a place is written where it is called like one given the place
   (`ordered_map`'s `names`). **A parameter every call gives the same named value is named
   as it** (`tidy`, `params_named_as_given`): `fn condition(ids: &[i32])`, `fn int8(n:
   i32)`, not `p0`.
3. **A join a format alone reads is written into the format's text** (`lib.rs`,
   `hosted_steps`): a join hosted in the one step that reads it (loop 3's rule 6) reaches
   `fused_join`'s prefix/suffix form: `String::from("<ul class=\"comments\">")`, the parts
   pushed, `push_str("</ul>")`; no `written` made and copied (`page`'s `talk`). **A closure
   of one expression has no block** (`|| match …`, `|| { … }` not `|| { { … } }`).
4. **A text with characters replaced, only written into formats, is written into each**
   (`lazy.rs`, `displayed`; the eager path had it as `displayed_only`): `page`'s escaped
   name (`s7610`, a cell and a `String`) is `CharMap(…)` in each part's `format!`. **A cheap
   step several steps read, each of which reads every input it reads, is worked out in each**
   (`lazy.rs`, `hosted`, "several"; a number or a Bool): it is worked out again exactly when
   one of them is, and a cell costs more than the lookup it saves (`page`'s `s7599`, whether
   the selected user is missing, a `contains_key` in `class`, as the target's `who()` is
   asked in each part). `page` −26, three cells fewer.
5. **A step no field names is written where it is read** (`tidy`, `inline_private_steps`,
   `let_into_next`, and `drop_rebindings`/`let_read_once` taking `let x: T = { e };`): a
   private `fn sN(&self)` with no cell read once, or of one operation however often it is read
   (`counter`'s `s41`, `was + 1`, and `s44`, `now` before it is a `Count`); `let s = e;` read
   once by the next statement (in a macro's arguments too, unless a format text names it, and
   not when a block's last expression would keep a temporary that borrows a local of the
   block); a name given again (`card`'s `let s6587: bool = { online };`). `counter` is two
   lines longer: `prettyplease` lays the `if` of `[was + 1, 999].min` over five lines where
   `s41`/`s44` took four (the ceiling raised to 0.99, layout).
6. **A sum widens in its one map** (`tidy`, `widened_map`): `.map(|x| *x as i64 * 2).map(|v|
   v as i128)` is `.map(|x| (*x as i64 * 2) as i128)`.
7. **The `App` derives `Default` when each field starts at its type's default** (`app.rs`,
   `starts_at_default`; rule 9): `new` is `(Self::default(), …)`. `events_form`, `_counter`,
   `_panel`, `_viewer`. (The getter of an output of a set's type says "kept until an input
   it reads changes" only when a cell keeps it.)

What is left, by general cause (input for round 5):

- **Layout** (`sets` 1.37, `span`, `typed`, `clamp`, `unique` 1.23, `counter`): `prettyplease`
  lays `Refusal::new(…)`, a long signature (`update`, a setter), a `format!` with a
  conditional argument and an `if` in a constructor's argument one part a line where the
  targets write one or two lines.
- **`fields_by_name`'s `flat`** (1.53): a struct output kept in a cell and lent (OPEN_QUESTIONS
  78/80) where the target returns it by value; and its `same_0`. For the designer.
- **The `App`'s `handle`** (`events_timer` 1.07, `events_form`): one arm per `(kind, to)`,
  each a block, where the targets match the kind once (`let In::Typed { to, text } = event;
  match to { To::Name => self.name_text = text, … }`) or work out the step first and match
  the states once (the timer's three identical arms but for the `DoorEvent`). The `App` is
  not passed through `tidy` (its arms could be joined there by a rule "arms that differ in
  one value compute the value, then share the body"); app.rs's structure is the event
  generator's (ev-rustapp-3).
- **`ordered_map`** (1.31): what is left is layout (`names`' closure over seven lines, the
  `use` lines) and the `with_capacity` map's `let pairs = menu_pairs.iter();` where the
  target walks the slice.
- **Parameters of the expansion's own** (`page`'s `comment_into(out, p0, c0)`, `lists`'
  `member_class(p0)`): a loop body's member and captures, given `x` and `cap` by the loop,
  keep `pN`/`cN` (the member is no named value); and `let cap = &self.db();` lends a
  reference to a reference.
- **`view` as `format!`** where the target concatenates its parts into one `String` of known
  length (`[…].concat()`): the same lines, one allocation more.

## Round 5 (2026-11-27): programs people write

Six programs with no target, chosen to cover what the targets did not: an export taking every
kind of input a form has, a text read as a number with its errors as data, units converted
while the program runs, TodoMVC's model, the htmx board's model (an `OrderedMap` keyed by a
list the program keeps, with `id[k]`), and a `When` and a `Watch` shown on a page. Each target
holds its program as `PROGRAM` and checks itself against the evaluator in its `mod scenarios`:
for a struct, every output and every refusal over a set of inputs (the inputs given to the
evaluator as a second statement about each name); for a program on events, every event's
outputs and every value the program shows.

Lines as `targets_compare` counts them, the `PROGRAM` constant left out; "generated" is
`cargo run -p cargo-graph --example pretty` on the program (with the units library included
for `trip`), or the first thing it refuses.

| target | program | why this one | generated | target |
| --- | --- | --- | ---: | ---: |
| `order.rs` | the web REPL's `inputs.graph`, `Order` | a form: `Int32: > 0`, a regex, `Str \| None`, a choice of ids, a choice of structs, a map whose keys arrive, `[Item; <= 4]`; `f"…"`, a sum of lookups | 299 | 225 |
| `port_parser.rs` | the web REPL's `error_sets.graph`, `PortParser` | a text read as a number, what is wrong with it given back as data (CLAUDE.md, "Inputs from Rust") | 153 | 92 |
| `trip.rs` | tour 11's `trip + walk`, `walk < trip`, `convert`, with the amounts from Rust | units of one dimension added, compared and converted at run time (an offset too: °C to K) | 169 | 134 |
| `events_todomvc.rs` | `todomvc.graph`'s `TodoMvc` without its page | a `Machine` whose state is a list (six steps), `[…][-1] or "all"`, `match […][-1] { e: K => e.f, _ => Nobody }`, a parity read by a `match`, `before.left` | refused: `I32` where `Tags(0)` is wanted (`edited`) | 127 |
| `events_board.rs` | `board.graph`'s board without its page | an `OrderedMap` keyed by a list a `Machine` keeps, `id[k]`, a struct that names itself (`moved`), `keep in` (a filter as a flat map), channels, `[…][-1] or 0` | refused: `trim` of a `Str` (in the `Machine`'s step) | 76 |
| `events_watching.rs` | `examples/events/04_watching.graph` with its page | a `When` and a `Watch` on one kept value, `c.old or "nothing"` in a text, a page whose parts mix texts and elements | refused: the set of `at` (the page) | 125 |

**`order.rs`.** Each input is of its set's type, so `Order` tests nothing (`Number(i32)`,
`Code(String)`, `Items(VecList<Item>)` testing its length and each `qty` in one pass, `Option`,
two `enum`s, `Prices = HashMap<String, i32>`); `count` is a `u8`, `pieces` a `u64`, `cost` an
`i128`; cells for `label`, `slip` and `cost` only. What the generator writes beyond it, by
general cause:

- **Types nothing needs**: a `struct Small;` and `struct Large;` for ids that are only
  alternatives of `Size`.
- **A regex run as a regex** (`graph_runtime::text::matches(&v.clone(), &"[A-Z]{3}")`): a regex
  of a fixed number of ASCII classes is a slice pattern over the bytes, `matches!(v.as_bytes(),
  [b'A'..=b'Z', b'A'..=b'Z', b'A'..=b'Z'])`.
- **Widths not taken from the bounds the sets give**: `count: i32` where the list's set says
  `0..=4` (a `u8`); `pieces: i128` where at most four `1..=i32::MAX` sum to a `u64`.
- **`match xs { [] => 0, xs => xs.sum }` as a length test, a collected `Vector`, then a second
  walk**: the empty arm gives the sum's identity, so it is `xs.sum`, one walk
  (`.map(…).sum()`); and `each` makes `let name = x.name.to_string();` it never reads, and reads
  the price with `is_none()` then `expect(…).clone()` where it is `.copied().unwrap_or(0)`.
- **Cells for what costs nothing**: `pieces` (a walk of at most four: a list whose set bounds
  its length by a small number is a few operations to walk) and `post` (one of four known
  texts, made a `String`, where it is a `&'static str` from a `match` on the tuple `(size,
  rush)`; the nested `match` also binds `let s450: bool = { rush };`).
- **An alternative's field read by matching again**: `area` calls `s354()`, which matches the
  shape again with `unreachable!`, where the arm's binding is read (`Shape::Circle(c) => c.r *
  c.r * 3.14159`).
- **Clones to borrow**: `(*note).clone().is_none()`, then `.clone().expect(…)`, where the
  `Option` is matched by reference.
- **The map input is `graph_runtime::Map`** (persistent) where a `HashMap` does (rule 12), with no
  `Prices` alias for the set the program names; `Item` derives `Default` though `qty: 0` is not
  in its set (rule 9); `Circle::KIND`, `Square::KIND` are not written (rule 6).
- A bug, not a cause: with the example's last line, `label: Order.label;`, the generator writes
  `pub type Label = Code;` (the file's `label` taken for `code`'s set); the target's program
  leaves the line out.

**`port_parser.rs`.** One `enum PortParserResult { UInt16(u16), EmptyInput(…), NotInteger(…),
OutOfRange(…) }` in one cell; `"".is_empty()` first, then `text.parse::<i64>()` and
`u16::try_from`; each error a struct of its unknown fields with its known ones as associated
`const`s. What the generator writes beyond it:

- **Types for sets no value Rust reads can be in**: `Timeout`, `AccessDenied` and `ErrorSet`.
- **A choice built in a wider `enum` and converted** (`ErrorSet::NotInteger(…)` then a `match`
  into `ParsePortResult`, `unreachable!` for `Timeout` and `AccessDenied`): a value is built in
  the `enum` of the set it ends in.
- **`.int` as a step with a cell and an `enum` of its own** (`ParsePortValue { Value(i64),
  NotANumber }`), matched twice: a step only the result reads is a local of its work (loop 3's
  rule 6), and a value or a tag is the `Result` the parse gives, matched once; a number tested
  for a Rust type's range is `T::try_from`.
- **Clones and comparisons**: `parse_int(&self.inputs.port_text.clone())`, `&text == ""`.
- **Naming**: the result's `enum` is `ParsePortResult` (named for the struct the value is made
  in) where the conventions name it for the export's field, `PortParserResult` (as `OneX`); no
  `KIND`, `MINIMUM`, `MAXIMUM`.

**`trip.rs`.** The library's arithmetic with the units' numbers folded in: `whole` is
`distance + (walk + 0.0) / DISTANCE_UNIT_SCALE`, `longer` is `walk < distance *
DISTANCE_UNIT_SCALE`, `in_kelvin` is `outside + OUTSIDE_UNIT_OFFSET`. What the generator writes
beyond it:

- **Known numbers in float arithmetic not folded**: `(walk * 1.0 + 0.0 - 0.0) / 1000.0`,
  `(outside * 1.0 + 273.15 - 0.0) / 1.0`. `* 1.0`, `/ 1.0` and `- 0.0` are the identity for
  every float and go; `+ 0.0` is not (`-0.0 + 0.0` is `0.0`: the test checks it, and the
  evaluator writes `0f64` where `walk / 1000.0` would give `-0f64`), so it stays where a
  `-0.0` can reach an output and goes where it cannot (`longer`: `a - b < 0.0` is `a < b` for
  every pair of floats). The numbers are `const`s named by the path to them (rule 6).
- **The output struct is named `Kilometres`** (the set `distance` was) where `pace` names it
  `Quantity`; the doc comments of `Dims` and `Unit` are the library's `/** … */`.

**`events_todomvc.rs`.** The state is one `Vec<Todo>` stepped in place (push, flip, `retain`,
rename), `steps.len - 1` a counter, `filter` a `Filter` `enum` set by `ShowOnly`, `edited` an
`Option<i32>`, the theme a `bool` flipped. The generator refuses `edited` (an `Int32` or the
id `Nobody`: an `Option`), and refuses a kind whose field is of the set `Filter` (a closed
choice of texts as a field of an event: an `enum`). Without those two it writes an `App` that
keeps only the theme, as an `i64` count, and drops the todos: no event sent out reads them.
What it needs, by general cause:

- **A `Machine` whose state is a list**, each arm a change in place: `[..before.xs, x]` a push,
  `[match one.f == k { true => { ..one, g: … }, false => one } for one in before.xs]` a change of
  the matching members, `[one for one: cond in before.xs]` a `retain`, `before` itself nothing;
  `before.left` (a field worked out from the state before) read before the change.
- **`steps.len - 1`** as a counter of the steps taken.
- **`[x.f for x: K in events_in][-1] or d`** as a value set by each `K` (rule 11 for a list made
  by a `for`), and **`match [e for e: A | B | (C: {…}) in events_in][-1] { a: A => a.f, _ =>
  Id }`** as an `Option` set by `A` and cleared by the others.
- **`match [x for x: K in events_in].len % 2 { 0 => a, _ => b }`** as rule 14's flipped `bool`
  (today rule 14 is built for `… == 1` only).
- **What a program on events shows, with nothing sent out**: the target keeps it, as
  `events_todos.rs` does, and the test reads it; nothing public reads it yet. A host of a
  program with no page (this one) needs getters: a question for the designer.

**`events_board.rs`.** The `OrderedMap` `items`, keyed by the `Machine`'s `order`, is one
`Vec<Item>` in the keys' order, each item holding its key (`order` is not kept apart); `Up` is
`position` then `swap`, `Delete` a `retain`, `Add` a push of a row made once with the trimmed
words (`said[k]` is not kept: the first three are borrowed `const` texts in a `Cow`); a row is
`To::BoardItem(k)`, found by its key. The generator refuses `trim` of a text in the
`Machine`'s step, and without it `before` as a whole arm of a `Machine` whose state has two
fields. What it needs, by general cause:

- **A `Machine` whose state is a struct of a list and a number**, `before` as an arm, `[k for k in
  before.order, keep in match k == w { true => [], false => [k] }]` (a flat map that keeps or
  drops each member: a `retain`), a struct that names itself over the list (`moved`: a walk in
  place).
- **An `OrderedMap` keyed by a list a `Machine` keeps, each value made from its key with `id[k]`**:
  one `Vec` of the values in the keys' order (rule 16 is built for keys `0..n` only), a value
  made once when its key is added, a receiver chosen at run time found by its key.
- **`[w.now for w: Watching in events_in][-1] or 0`** on a receiver with no id that only a
  channel reaches.
- Found in the evaluator: an event to a key with no value (`board.items.at[0]` after `Delete`)
  is refused (`E-NO-FIELD`), where the Rust drops it as heard by nobody; the test hands in no
  such event.

**`events_watching.rs`.** The temperature is one `i64`; the `When` and the `Watch` remember
nothing of their own (the value before the run, a local, is what both last saw); `changes`'
text is kept as the text; `new()` sends the first page and the watch's first `Changed` as two
`const` commands; each part that changed is one `Patch`, in the page's order. The generator
refuses the page (`the set of at`), as for `events_page`. What it needs, by general cause:

- **The page** (`events_page`'s list: `parts_of`, `Diff`, `text_changes`, `Command`), here with
  a `p` whose members mix a text and elements (each its own part) and two `p`s of one text
  (`InsideChanged` parts, a text that comes and goes).
- **A watch on a value the program keeps has no memory**: its last look is the value before the
  run; a `When`'s condition before is the condition of it (rule 17 keeps a field per watch).
- **The first look's events at `Start`** worked out when compiling (`"was nothing, now 20"`), sent
  as constants after the first page.
- Found in the evaluator: with `html.graph`'s text written before the program (as
  `events_page.rs`' test does) rather than included, the page does not hear its parts' first
  `InsideChanged` at `Start`: it is sent to the host. The test includes the file.

### What the generator needs for them, by priority

1. **A `Machine` whose state is a list, or a struct of several fields** (`todomvc`, `board`):
   each arm a change in place (push, `retain`, change of the matching members, a walk that
   swaps), `before` as a whole arm, a field of the state before read before the change, text
   fields (`trim`) in a step, `steps.len - 1` a counter. Two of the six programs, and the shape
   of every list a page edits.
2. **Values read off the newest events** (`todomvc`, `board`): `[x.f for x: K in events_in][-1]
   or d`, `match [e for e: A | B in events_in][-1] { … _ => Id }` as an `Option`, a parity read
   by a `match`, a closed choice of texts as an event's field (`enum Filter`).
3. **An `OrderedMap` keyed by a kept list, with `id[k]`** (`board`): one `Vec` of values in key
   order, each holding its key.
4. **The page** (`watching`, and `events_page`), with watches on kept values remembering nothing
   and the first look's events as constants.
5. **Pay only for the types a value can be in** (`order`, `port_parser`): no `struct` per id that
   is only an alternative, no type for a set no value Rust reads is in, no wider `enum` to
   convert from, no `enum` for a step's value or a tag where a `Result`/`Option` is matched
   once.
6. **Widths from the bounds the sets give** (`order`): a list's length bounded by its set, a sum
   bounded by its length and its members.
7. **Fold known numbers into float arithmetic as IEEE does** (`trip`): drop `* 1.0`, `/ 1.0`,
   `- 0.0`; keep `+ 0.0` where a `-0.0` reaches an output; `a - b < 0.0` is `a < b`; the numbers
   named `const`s.
8. **Walks and reads** (`order`): `match xs { [] => 0, xs => xs.sum }` is one sum; an arm's
   binding is read for its alternative's fields; a walk of a list bounded by a small number, and
   a choice of known texts on two inputs (`&'static str` from a `match` on the tuple), have no
   cell; a fixed-length ASCII regex is a slice pattern; no clone to borrow.
9. **Names and small items**: a map input is a `HashMap` with its set's alias; a result `enum` is
   named for the export's field; a units output struct is `Quantity`; known fields per
   alternative are associated `const`s; no `Default` where the default is not in the set.

Not decided here, for the designer: how a host reads what a program on events shows when
nothing sends it out (the event targets keep it in private fields that only their tests read).

## Codegen loop 5 (2026-11-27): the three struct targets of round 5

The generator was changed to write `order.rs`, `port_parser.rs` and `trip.rs` by general rules
(round 5's items 5–9); the event programs (items 1–4) are the event generator's. Each rule has
a test in `crates/graph/tests/target_rules.rs` ("codegen loop 5") or `tidy`'s `loop5` tests.
`targets_compare` now counts a target without the `PROGRAM` it holds (as round 5's table
does), so the ceilings of the targets that hold one (`counter`, `thermostat_ui`, the event
targets) were measured again.

The rules:

1. **Only the types a value can be in** (`lib.rs`, `item_uses`): the name of an alternative
   is no use of an item of that name (in `enum Size { Small, Large }` and in `Size::Small`), so
   a `struct Small;` nothing else names is not written (`order`, and `counter`'s `Inc`/`Reset`,
   `thermostat_ui`'s `Heat`/`Cool`/`Off`: those targets lost their unit structs, which no value
   is in). **A value is built in the `enum` it ends in** (`lib.rs`, `expr_as`/`select_as`): a
   choice between stores that ends in a wider choice is made there, each branch converted, so
   the `ErrorSet` it was built in and converted from is named by nothing, and with it `Timeout`
   and `AccessDenied`; `tidy` folds what is left of the pattern anywhere (`match E::V(x) {
   E::V(v) => … }` is the arm it takes, and a `match` on a `match` whose arms build values is
   one `match`). **A value matched again in the rest of a `match`** (`book.rs`, `rest_arms`) is
   matched once: the arms are this `match`'s. **A step one other step reads at one place**
   (`lazy.rs`, `read_in_place`) is written there, a guarded one too (worked out only where its
   reader needs it): `.int` is no cell, its `Int64 | NotANumber` no `enum` (the `Option` the
   parse gives, matched once).
2. **Widths from set bounds** (`residual.rs`): a walk that keeps every member is as long as
   its list, so what the list's set says of `len` holds of it and of its sum: `pieces` is an
   `i64` (four `qty`s of `1..=i32::MAX`), not an `i128`.
3. **Float folding as IEEE does it** (`tidy`): `* 1.0`, `/ 1.0` and `- 0.0` go; `+ 0.0` stays
   where a `-0.0` can reach the value and goes in a comparison's operands (never in a
   divisor); `a - b < 0.0` (and `> 0.0`) is `a < b`.
4. **Walks and reads** (`tidy`): `if xs.len() <= 0 { 0 } else { xs.iter()….sum() }` is the sum;
   `.collect::<C>().iter().map(|v| f(*v))` is `.map(|v| f(v))`; in the arm `E::V(c)` of `match
   x`, `match &x { E::V(l) => l, _ => unreachable!() }` is `c` (and a private step that is such
   a read is written where it is read); `if o.is_none() { a } else { …o.expect(…)… }` is `match
   &o { None => a, Some(value) => … }`; `match a { A => if b { x } else { y }, … }` is `match
   (a, b) { (A, true) => x, … }`; one of some known texts chosen by alternatives (`post`) is a
   `&'static str` with no cell, given out as one (`lib.rs`, `static_text`); a fixed-length
   ASCII regex is a byte slice pattern (`lib.rs`, `byte_pattern`); `&x.clone()` given to a
   `fn`, `x.clone()` in a format's arguments, `(*o).clone().is_none()`, `x == ""` and a copy
   nothing reads are no copies. A step a struct output's cell holds is read off the cell by the
   other work (`lazy.rs`, `held`: `in_metres` reads `self.whole().amount`).
5. **Names and small items**: a choice the compiler named by where it is made, read through one
   field of an export, is named for that field (`PortParserResult`, `lib.rs`,
   `output_choice_names`); a field every value of a struct with nothing worked out has is an
   associated `const` (`Circle::KIND`, `OutOfRange::MINIMUM`, `lower.rs`); no `Default` on a
   struct whose field's set has no 0 (`Item`'s `qty: >= 1`); a private associated `fn` called
   once (`Items::test`) is written in its `new`; `if c { e } else { false }` is `c && e`;
   `matches!(xs.len() as T, 0..=n)` is `xs.len() <= n`.
6. **The bug** (`lib.rs`, `newtype`): a set was taken for another of the same description, and
   `Str: r"[A-Z]{3}"` is described as all of `Str`; now a set is found by its description only
   when the description says all of it (not the whole of its Rust type), so the REPL's
   `label: Order.label;` no longer makes `pub type Label = Code;`.

Generated lines against the target, before and after (ratio). Round 5's three start from the
README's table above; a target that holds its `PROGRAM` is now counted without it, so its
"before" is given both ways (the old count, then the new):

| target | before | after |
| --- | ---: | ---: |
| `order` | 299/225 (1.33) | 263/225 (1.17) |
| `port_parser` | 153/92 (1.66) | 108/92 (1.17) |
| `trip` | 169/134 (1.26) | 165/134 (1.23) |
| `counter` | 82/83 (0.99); 82/72 (1.14) | 78/68 (1.15) |
| `thermostat_ui` | 146/144 (1.01); 146/129 (1.13) | 137/123 (1.11, after merging ev-rustapp-3's `acc`) |
| `scale_counter`, the event targets | generated code unchanged by this loop; ceilings measured again without `PROGRAM` (`scale_counter` 117/94, 1.24) | |

(`counter` and `thermostat_ui` lost their unit structs on both sides; every other target is
unchanged.)

What is left, by cause:

- **`order`** (1.17): `Shape::kind()`, the choice's delegation of a field every alternative
  has (8 lines): `step_run.rs` asks for it (`Step::kind`, an exported choice whose field is
  read), `order.rs` does not (`Shape` is not exported and nothing reads `kind`); the two targets
  disagree, and the generator writes it for both. The map input is `graph_runtime::Map` with no
  `Prices` alias: `fields_by_name.rs` and `picks.rs` keep a map Rust gives as
  `graph_runtime::Map` while `order.rs` wants a `HashMap` (rule 12): a convention to choose
  before the generator follows one. `count` is an `i32` and `pieces` an `i64` where the
  target has `u8` and `u64`: the generator's widths are the signed `i32`/`i64`/`i128` steps
  (rule 8, `typed.rs`' `width: i32` for `-999..=999`, `counter`'s `Count(i32)`), and the
  narrowest unsigned type for a range of `0..=4` would contradict those targets; also a
  question of convention. `pieces` keeps a cell: a list's length bound is in its set, not in
  the description of its term, so the generator cannot see the walk is of at most four. Layout
  (`Refusal::new`), `each` and `slip` as `fn`s of the inputs (`match &prices.get(…)`, where the
  target writes `.copied().unwrap_or(0)`).
- **`port_parser`** (1.17): the parse as `graph_std::text::parse_int` then a guard, where the
  target writes `u16::try_from` (the same lines); `result` a `fn` of the input; layout; the
  constants' types (`MINIMUM: i32` where the target writes `u16`).
- **`trip`** (1.23): the output struct is `Kilometres` (the narrowest definition it is in:
  `add` keeps `..a`) where the target names it `Quantity` (as `pace`'s): naming a struct by
  the literal that makes it rather than by the definitions it narrows would change other
  targets; the units' docs written twice (`/** … */` and `///`); the known numbers stay
  literals (`1000.0`, `273.15`): naming them by the program's path (`DISTANCE_UNIT_SCALE`)
  needs the evaluator to follow the library's pattern binding (`[a: Quantity, b: Quantity]`
  given `[left, right]`) to what the export gives (rule 6's `operand_names` stops at a local).

## Codegen loop 6 (2026-11-27): the targets agree, then the waste loop 5 left

First the targets were made to agree ("Conventions" 4–6 above: integers in the `i32`/`i64`/
`i128` steps, a map Rust gives a `HashMap` named as its set, a choice's delegating method only
when the choice is exported or the field read): `order.rs` (`count: i32`, `pieces: i64`),
`port_parser.rs` (`MINIMUM`, `MAXIMUM: i32`), `fields_by_name.rs` (`pub type Prices =
HashMap<String, i32>;`) and `picks.rs` (`users: HashMap<String, String>`, its setter taking
it as it is) were edited; `typed`, `counter`, `step_run` already followed them. Then the
generator was changed to write them, by general rules only. `crates/graph/tests/round5_rust.rs`
is new: it compiles `order`, `port_parser` and `trip` through `graph!` and checks them against
the evaluator (until now only their line counts were checked, and the generated `order` did
not compile: `match &m.get(k) { Some(value) => … value.clone() as i64 }` cast a `&i32`).

The rules (each with a test in `crates/graph/tests/target_rules.rs`, "codegen loop 6", or
`tidy`'s `loop6` tests):

1. **A map Rust gives that the program only looks up in is Rust's `HashMap`** (`lib.rs`,
   `choose_hash_maps`; `Cx::hash_map_descs`, read by `repr_of`): every read of the input, in
   the struct, in a loop it is given to and in the tests of its conditions and set, is a
   `get` or a `contains_key`, and no map of that set the program makes is walked. **Named as
   the program names its set** (`lazy.rs`, `port_alias`; `lower.rs`, `named_sets` takes a set
   of maps too, `Prices[k: Str]: Int32` included): `pub type Prices = HashMap<String,
   i32>;`, the input's field and setter of that type. **A setter takes a map as it is** (no
   `impl Into`), and **a choice of tags alone is `Copy`**, given by value (`set_size(v:
   Size)`; `book.rs`): `order`, `fields_by_name`, `picks`, `counter`, `thermostat_ui`.
2. **A choice's delegating method is public only when the program makes the choice visible by
   name** (`book.rs`, `choice_field_fns`); else it is private, and **a private method nothing
   names is not written** (`tidy`, `drop_unused_methods`, an `impl` left empty with it):
   `order`'s `Shape::kind()` (8 lines) is gone, `step_run`'s `Step::kind()` stays.
3. **A walk of a list its set keeps short is a few operations** (`lazy.rs`, `list_len_max`,
   `test_len_max`, `SHORT_WALK` = 8; `is_cheap`): the length bound is read off the input's
   test (`v.len() <= 4`, in its set's `new`), and a walk of such a list (or of a walk of one)
   whose body is a few operations has no cell: `order`'s `pieces`. (A cell costs a test and a
   store, about what eight additions cost.)
4. **A step's `fn` called once, its arguments places, is written where it is called however
   often it reads them** (`tidy`, `inline_small_fns`; the "each parameter read once" test was
   for arguments worked out, and a place is not): `order`'s `slip` and `each`, `port_parser`'s
   `result` (no `fn result(port_text: &String)`), `card`'s `view`, `lists`' `member_class`.
5. **Conversions and literals** (`tidy`): a test of a Rust integer type's whole range with the
   conversion to it is `T::try_from` (`match u16::try_from(x) { Ok(i) => UInt16(i), Err(_) =>
   OutOfRange { number: x } }`, `range_conversion`); a length cast twice, the first type at
   least as wide, is cast once (`len() as i64 as i32` is `len() as i32`); an integer `0` added
   is nothing; `(if c { 1 } else { 0 }) == 1` is `c`; an associated `const`'s literal and a
   literal given to `unwrap_or`/`nth` have no suffix (`MAXIMUM: i32 = 65535`, `unwrap_or(-1)`);
   `match &&x` is `match &x`; `let it = xs.iter();` of a slice read as `it.len()` and a `for`'s
   list is the slice (`ordered_map`'s `at`); `(*value).clone()` in the `match` an
   `is_none`/`expect` pair becomes (exact for an `Option<&T>` too: the bug above), and an
   `Option` made where it is matched is matched as it is (`match m.get(k) { Some(value) =>
   value.clone() … }`, `option_temporary`); `*x` in a format's arguments is `x`;
   `Option::Some`/`Option::None` are `Some`/`None`; **a struct known whole, built in a `const`
   block where it is read, is a `const` of the module named for its type** (rule 6,
   `name_known_structs`: `port_parser`'s `EMPTY_INPUT`, as the target writes it).
6. **A set of lists that accepts once a member of some classes has come is `any`, one that
   accepts while every member is of some classes `all`** (`lib.rs`, `dfa_any`): `lists`'
   `has_zero` (`[.._, 0, .._]`) is `xs.iter().any(|x| *x == 0)`, not an automaton's table.
7. **A struct output is of the definition its own literals narrow, not of those it copies with
   `..`** (`lower.rs`, `def_of_made`): the library's `add` makes `Quantity: { ..a, … }`, so
   `trip`'s `whole` is a `Quantity` (as `pace`'s `speed` is), not a `Kilometres`. **A
   program's doc is the item's doc** (`book.rs`, `add_docs`: the expansion's own words for the
   item go), and **only a fence that opens a code block is marked `graph`** (`rust_doc`: the
   closing one had become an opening one).

Generated lines against the target, before and after (ratio; targets not listed did not
change):

| target | before | after |
| --- | ---: | ---: |
| `order` | 263/225 (1.17) | 244/225 (1.08) |
| `lists` | 264/232 (1.14) | 252/232 (1.09) |
| `fields_by_name` | 130/85 (1.53) | 131/87 (1.51) |
| `card` | 99/100 (0.99) | 96/100 (0.96) |
| `counter` | 78/68 (1.15) | 77/68 (1.13) |
| `picks` | 156/137 (1.14) | 153/137 (1.12) |
| `port_parser` | 108/92 (1.17) | 107/92 (1.16) |
| `ordered_map` | 118/90 (1.31) | 117/90 (1.30) |
| `page` | 179/212 (0.84) | 178/212 (0.84) |
| `thermostat_ui` | 137/123 (1.11) | 136/123 (1.11) |
| `trip` | 165/134 (1.23) | 165/134 (1.23): `Quantity`, one doc each, the same lines |

(`fields_by_name`'s target gained the `Prices` alias and its `use`. `port_parser` lost
the `fn result`, its call and the known `EmptyInput` built in place, and `prettyplease` lays
the cell's closure over as many lines again. The event targets' numbers moved with
ev-rustapp-4, merged in this round, not with these rules: `scale_counter` 117/94 → 109/94.)

What is left, by cause (input for round 7):

- **Known numbers through the library's pattern bindings** (`trip`): `1000.0` and `273.15`
  stay literals where rule 6 names them `DISTANCE_UNIT_SCALE` and `OUTSIDE_UNIT_OFFSET`. The
  evaluator's `name_operands` names an operand by the program's path only when every name on
  it is a definition of the file; here the path is `b.unit.scale` with `b` bound by `add`'s
  `[a: Quantity, b: Quantity]` from `[left, right]`, and `right` a field of the library's
  `add` given `walk` by `distance + walk`. Following it needs two links the evaluator does not
  keep: a `match` arm's names to the parts of the subject they were bound from, and a
  struct's field to the expression it was given where the struct is made (here by an
  operator). Two lines more in the generated code when it is done (the two `const`s).
- **Layout** (`trip` 1.2x: each known `Dims` and `Unit` laid over seven to nine lines where
  the target writes one; `sets`, `span`, `typed`, `clamp`, `unique`: `Refusal::new(…)` and
  long signatures one part a line). Formatting, not work.
- **`fields_by_name`'s `flat`** and its `same_0`: for the designer (OPEN_QUESTIONS 78/80).
- **A map Rust gives that the program walks** would be a `BTreeMap` ("Conventions" 5); it is
  still `graph_runtime::Map` (no target walks one yet).
- **`port_parser`** (1.16): `graph_std::text::parse_int(…)` matched as `Some`/`None` where the
  target writes `text.parse::<i64>()` and `Ok`/`Err` (the same work and lines: `parse_int` is
  that call); the rest is the cell's closure laid out by `prettyplease`.
- **`lists`' `alternating`** stays an automaton's table where the target flips a `bool`: an
  automaton that alternates between two classes is a flag, a rule like loop 6's `any`/`all`.
- **`order`'s `cost`** (1.08): `match prices.get(…) { None => 0, Some(value) => q *
  value.clone() as i64 }` where the target writes `q * prices.get(…).copied().unwrap_or(0)`:
  the product was distributed into the arms when the program's `match` was folded (`q * 0` is
  `0`), and is not taken back out; and `.clone()` of a `&i32` where `*` reads it (`tidy` does
  not know the type is `Copy`).
- **Events**: the `App` (app.rs) is not passed through `tidy`, so what tidy does for a
  struct is not done there (`counts.as_slice().iter()` in `events_monitor`), and the
  structure of `handle` (`events_timer`, `events_door`, `events_mirror`, `events_order`) is the
  event generator's.

## The event generator, round 4 (ev-rustapp-4, 2026-11-27)

General rules built in `app.rs`, none about a program or a name:

- **The log's order worked out when compiling, breadth first.** Handing an event in is a queue
  kept while compiling: each event's hearers are updated, what they send goes at the end of
  that queue, and the next one is handled, so every answer to one event comes after every
  event already sent. Where what is sent is chosen at run time (a `match`), the rest of the
  queue is handled inside each arm. A run-time queue is needed only where an event is caused
  by one of its own kind to the same hearer (events that may answer each other without end),
  or where an event's fields read what the program keeps and an update is written between
  its sending and its handling. `events_order` has no queue and a `handle` that cannot fail.
- **Watches that look again, in place.** All watches look before any event of theirs is
  handled; each watch's event (and what it causes) is handled before the next watch's when
  nothing one causes deeper in the log meets what a later one does (reads what it writes,
  writes what it reads, or is sent out too: depths are compared). Where a watch's event
  changes what a watch reads, the watches look again until a look changes nothing: a `loop`
  in `watches`, which ends when no watch's event leads back to itself (a cycle among the
  watches is a run-time queue with the limit). `events_mirror` has no queue.
- **A run-time queue with nothing to drain at the start** is `handle`'s own loop (no `run`,
  no `drain`): `events_rally`.
- **A watch's memory is a plain value** wherever its first look is known when compiling
  (values that are literals count, so `50.0 > 80.0` is folded), also when its event reads
  `old` (`let old = Some(mem::replace(…))`); `new()` handles the first look's events, then
  lets the watches look again when those changed what they read.
- **A `Machine` that steps on one kind takes that kind's fields** (`step(self, counts:
  &Window)`, `acc_step(total, step)`): no `enum` of what it steps on; fields that are not
  `Copy` lent (a text as `&str`); a step of one field that is no method names the value
  before by the field (`total`) unless an event has a field of that name.
- **What a thing does with an event both handed in and sent by its own watch** is written
  once, a method named for the thing (`fn alarm(&self, old, new, out)`), when it is more than
  one statement.
- **Whole numbers are exact.** Each value worked out at run time has a range: its Rust type's,
  narrowed by the arm a test chose (`match n > 0 { true => … }`: `n >= 1` there; `> 127 =>`),
  by the operation that made it, and for a state's field by its start and its steps (worked
  out again until they stop growing, then its type's: `(before.count + c.n) % 100` keeps the
  count in 0..=99). `+ - *` whose result's range is an `Int64` is Rust's
  operation; otherwise `checked_…`, and where it has none the value has none: in a step, the
  step returns `None` (the state's sticky refusal), elsewhere the handled event is refused
  (`ok_or(ADDER_EVENTS_OUT_NONE)?`, `handle` a `Result`). A whole number put in a narrower
  set (`Int32`) is `as` where its range fits, else `i32::try_from(…)` with the same refusal.
  A count of events, and a list's length, is taken to be at most 2^62 (more events than a
  program is ever handed, as `+= 1` on an `i64` count always assumed), so that a count plus
  or minus a few is an `Int64`.
- **A list of a set the program names and gives no store**, at most `n` long, is a pool of
  `n` (`Window: [UInt16; <= 8]` alone is `pub type Window = ::graph_std::PoolVec<u16,
  WINDOW_LEN>`); with no bound, a `Vec`. The web sensor no longer exports a store.
- **TodoMVC's model** (`events_todomvc`): a struct the program defines by its fields' sets is
  a generated struct (`Todo`); `[X; _]` a `Vec`; a closed choice of texts (`Filter: in […]`) an
  `enum` with `as_str`, written as its variant where a text is compared or given; a value that
  is a `T` or one id (`edit.which` or `Nobody`) an `Option<T>`, the id `None`; `match
  h.len % 2 { 0 => …, _ => … }` the flipped `bool` (rule 14 read by a `match`); a member that
  fits a history by a test made as the program runs (`EditKey: { value: "Escape" }`) updates
  what is kept under that test; a kept value's type is that of its value as an event arrives
  (`Filter`, not the start's `Str`). A `Machine` whose state is a list steps by walks of it:
  `[..before.todos, x]` moves the list and pushes, `[f(one) for one in before.todos]` is
  `into_iter().map(…)`, `[one for one: P in …]` a `filter`, a struct pattern or section
  (`.number != k`) over members a test of their fields; a copy of a member with fields over
  it (`{ ..one, done: … }`) Rust's struct update; `before.left` (worked out from the state
  before, not kept) a `let` in the arm that reads it; `steps.len` a count the state keeps; a
  state that is not `Copy` is moved into its step (`mem::take`) and back.
- **A step as changes in place** (`step(mut self, …)`), where each arm's new value of each
  field is the value before (nothing), that list grown at its end (`push`), kept by a test
  (`retain`), changed member by member (`for one in &mut self.todos { if … { one.done = …; }
  }`, from a copy of the member with fields set), or a value that does not read the field;
  and no field is read after an earlier one in the arm changed. Else the step makes a new
  value.
- **The value before, by meaning** (after ev-speed's `Machine.before`, `{ ..m, events_in:
  (Arrived: { events: ^events_in, on }).before }`): a copy of the value itself over its
  history cut at the position of the newest member of a history read from it (`events[0..k]`,
  `k` of `fit[-1]`, `fit` made with `enumerated`) is the value as it was when that member
  arrived: one step earlier, the state stepping on that history's members. In a step, a
  history of the thing's that gains a member for exactly the events the state steps on
  (`steps`, `fit`) has the step's event as its newest member. The older spelling (`h[0..h.len
  - 1]`) is the same rule with the history itself.

Lines as `targets_compare` counts them since codegen loop 5 (a target without its `PROGRAM`):

| target | before | after |
| --- | ---: | ---: |
| `events_order.rs` | 2.23 | 1.02 |
| `events_mirror.rs` | 2.23 | 1.27 |
| `events_rally.rs` | 1.57 | 1.20 |
| `events_monitor.rs` | 1.62 | 1.33 |
| `events_todomvc.rs` | refused | 1.51 |
| `scale_counter.rs` | 1.25 | 1.16 |
| `events_timer.rs` | 1.42 | 1.34 |
| `events_door.rs` | 1.25 | 1.26 |
| `events_filter.rs` | 0.89 | 0.75 |
| `events_alarm.rs` | 0.93 | 0.85 |
| `events_form.rs` | 1.15 | 0.97 |
| `events_counter.rs`, `_panel`, `_viewer` | 1.04, 1.03, 1.06 | 1.02, 0.98, 1.02 |
| `events_http.rs`, `_todos` | 1.18, 1.08 | 1.18, 1.08 |
| `events_board.rs` | refused | refused |
| `events_watching.rs`, `events_page.rs` | refused | refused |

(An arm of one statement is written alone, `=> self.n += 1,`, and `xs.push(a); xs.push(b)` is
`xs.extend([a, b])`; the others did not change by more than a line.) What is left, by
general cause:

- **TodoMVC's step**: the target keeps the count of steps beside the list and reads each
  step's event once (`match event` per kind with one `step` call), where the generator keeps
  the count in the state and writes one arm per kind calling one method; the generator's
  `TodoMvcEvent` has no counterpart in the target.
- **The board** (`events_board.rs`, refused): `moved`, a struct that names itself, walked
  over a list worked out at run time (a recursive definition: a Rust `fn` of its own, or the
  target's `position` and `swap`); `keep in` (a `for` of two parts over a run-time list, a
  filter); an `OrderedMap` keyed by a kept list with `id[k]`.
- **The page** (`events_page.rs`, `events_watching.rs`): not started; it needs the lowering to
  work out `html.graph`'s `parts_of`, `Diff`, `text_changes` and `attribute_change`.
- **`Out`'s texts** are `String` where the target lends known ones (`Cow<'static, str>`), and
  `events_monitor`'s `Measured` reads the state's fields one by one where the target takes
  the state apart once.


## `build` settings: answers kept, and walks at once (branch `build-leftovers`, 2026-11-30)

Written first (DESIGN_OPTIMIZER §5–6; OPEN_QUESTIONS 114, 116):

| target | program | what it shows |
| --- | --- | --- |
| `answers.rs` | `fib: { n: UInt8, value: UInt64: … (fib: { n: m - 1 }).value + (fib: { n: m - 2 }).value … }`, `fib.build.memoize: LRU: { capacity: 1000 }` | a definition that asks for its own answers as a free `fn` that calls itself, given its table (graph-std's `Lru`, keyed by its givens) last; the struct keeps the table in a `RefCell` lent by a private method of the definition's name, so a getter that asks twice never holds two borrows; the struct's `value` is the `fn`'s answer at its input, kept with the others (no cell of its own); `checked_add` for a sum that may leave `UInt64` |
| `parallel.rs` (again) | `Scores` with `shouted` (a filter testing each name of a second input against a pattern) and `digits` (a sum of a text made for each member) | `with_min_len(64)` on every walk at once (the postlude's `at_least`); `filter` kept in order; a sum and the work of its members in one walk, `map(…).sum::<i64>()`, no list made between (a chain of walks written as one iterator runs whole at once when one of its walks does) |

`Memoized` writes the same `fn` with a `HashMap`; `Recomputed` the `fn` with no table (a
`const fn` where its work can be one). Left alone, the postlude keeps nothing for a work that
asks once (a chain, `tri`) and the 65 536 most recently used answers for one that asks more.
A struct whose definitions ask for each other's answers, or whose work reads a value from
around it, is still settled (`graph_pass`, `TemplateMemo`).

## An answer that needs itself, and the library read by what it is (branch `gen-identity`, 2026-12-01)

| target | program | what it shows |
| --- | --- | --- |
| `answers_itself.rs` | `hops: { at: UInt8, value: UInt8: … (hops: { at: a * 2 % 7 }).value + 1 … }` | a definition whose asks are not seen to end (no given is less at every ask, or more at every ask) marks the givens it works on (`asking: &mut HashSet<u8>`, made afresh by the getter for each ask; beside a table, never in it, since a table may forget) and an ask of givens marked is `Err(Trap)`, passed on with `?`; the getter and `to_outputs` are `Result`s, `impl_graph!(…, trap Trap)`; from 1 to 6 the asks go round (1, 2, 4, 1) and there is no value, as in the evaluator; `fib` and `tri`, whose `n` is less at every ask, pay for no marks |

The rates' target (`events/search.rs`) is unchanged, and is now generated from the library's
own definitions: the rates a handler may write are the fields `EventHandler`'s `rates` walks it
for; `quiet` is lowered as the definition its `rate` narrows holds a handler that asks a thing
outside (`TickRequest`, the kind it sends; `Tick`, the kind of `Debounced`'s `events`),
`at_most` as one that holds a `Recurrence` (by the field its fold reads, `time_ms`),
`in_groups_of` as neither (its `const` named for the field). A unit test of `events.rs` spells
all of these otherwise in a copy of `events.graph` and gets the same `App`, spelt otherwise.

## A rule that reads its own members (branch `member-reads-2`, 2026-12-02; OPEN_QUESTIONS 139)

| target | program | what it shows |
| --- | --- | --- |
| `rule_answers.rs` | `fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => … fib[n - 1] + fib[n - 2] … }`, `fib.build.memoize: Memoized`, `nth: { n: UInt8, number: fib[n] }` | a rule read at a key from Rust that reads its own members is a free `fn` that recurses, `fn fib(n: u8, answers: &mut HashMap<u8, u64>) -> u64`: its parameter the set of the key it is first read at (`UInt8`), its answer the set the rule says (`UInt64`); kept as the definition that holds the rule says (`build.memoize`), with the table lent by a method of the struct, as for a struct that combines with itself (`answers.rs`); the read itself, `fib[n]`, is the `fn` at `n`, kept with the others |

A rule that reads itself and says no set for its members is refused where it is read at a key
not known when compiling: the set of its answer is needed before the answer is worked out.

## An element's event is the kind it sends (components, question 133, 2026-12-03)

With no `onclick`, an element takes the browser's event and sends the value around it a kind of
the program's own (`send: match event { Click => Toggle, _ => None }`), which goes to the
nearest value around that takes it. The TodoMVC target hands such an event to the method of
what takes the kind (`In::TodomvcAddedDoneBox(k, _) => self.todo(k, TodoEvent::Toggle,
browser)`): one method each for the todo, the list and the topic every todo answers. The
generator writes each element's arm with the kind's effect in it (`row.done = !row.done` and
the page's changes, again in each arm), most of the generated TodoMVC's lines over the target's
(2.01) beside `prettyplease`'s layout. To build: an arm of an element whose `send` gives one
kind for its event is the arm of that kind, called with the kind made from the event's fields.

A list of class names known but for one `match`'s choice of known texts (`["btn", "tm-all",
match left { 0 => "btn-success", _ => "" }]`) is that choice of the joined names (T5, as a
format of such values is): `toggle_all_class(left)` in the target, compared by which it chooses
(`(left == 0) != (was_left == 0)`); built (`events/page.rs`, `tokens_choice`).

