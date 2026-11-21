# Targets: the Rust `graph!` should write

Each file here is what a good Rust programmer would write by hand for one program, with the
public API the generated code has today and the scenarios its tests run (copied from
`crates/graph/tests`). `cargo test -p graph-codegen --test targets` runs them.

graph-codegen has no dependency on graph-std or graph-runtime, so `support.rs` provides them:
graph-std's own `list.rs`, `pool.rs`, `scalar.rs` and `vec_list.rs`, included with `#[path]`,
and verbatim copies of the few trait and error items the targets use. Each target says
`use crate::{graph_runtime, graph_std};` and then names everything as generated code does
(`graph_std::PoolVec`, `graph_runtime::Mismatch`). With graph-std and graph-runtime as
dev-dependencies, `support.rs` and that one line per target go away.

## Line counts

Lines of code (not blank, not comments; for the targets, everything before the scenarios),
as `crates/cargo-graph/tests/targets_compare.rs` counts them. "Generated" is
`cargo run -p cargo-graph --example pretty` on the program, at TARGETS_ROUND_A2.md
(2026-11-21); the targets column is after that round.

| target | program | generated | target |
| --- | --- | ---: | ---: |
| `pace.rs` | `units_book/units.graph` (`export pace;`) | 91 | 85 |
| `step_run.rs` | section 6 `Inc`/`Dbl`/`Step`/`run` | 109 | 123 |
| `monitor.rs` | `sensor/sensor.graph` | 335 | 285 |
| `page.rs` | `reactive_page/page.graph` | 494 | 315 |
| `scale_counter.rs` | `scale` + `acc` | 231 | 183 |
| `clamp.rs` | `clamp` (door), `room`, `s`, `clamped` (the book's `clamp` with a `match`) | 337 | 289 |

Every target writes its `graph_runtime::Graph` impl with one `graph_runtime::impl_graph!`
line, as the generated code does (`support.rs` carries a copy of the macro); its last word,
`view`, says that `settled()` returns the settled view itself (a struct that cannot trap
always has a last settle), which the macro wraps in `Some` for `Graph::last_settled`.

## The rules the targets follow

1. **Keep what the program reads, not what Rust gave.** An input read only through one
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
   compiling, never a `const fn` called at run time with known arguments. Calibration and
   units become `CAL_OFFSET`, `CAL_GAIN_VOLTS_PER_COUNT`, `SENSOR_ZERO`, `SENSITIVITY`,
   `LIMIT`; whole known event lists are `const` `Events` (`NO_EVENTS`, `BACK_BELOW`, built by
   `PoolVec`'s `const fn`s); every known HTML node is a `const Node` (`SPAN_USER`,
   `SPAN_CLOSE`, `HEADER: [Node; 3]`), so a node list copies five constants and allocates the
   shown name only; a field known per alternative is an associated `const` (`Inc::KIND`);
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
   `const` (`monitor` takes and replaces `PoolVec`s), the functions are plain `fn`, and what
   they call is `const fn` only where it is called in a `const` too (`floats` is, `mean` is
   not: no `const` could reach it). A `const fn` that nothing can call in a `const` is not
   worth a `while` loop in place of an iterator.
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
    asks its members to be stores; `Step`, `Inc` and `Dbl` because the program exports `Step`
    and the test looks at it. `page`'s `Node`, `Open`, `Text`, `Close` and `Attr` have none:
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
13. **API.** Setters of `Copy` inputs take the type itself (`set_a(v: f64)`, which `const fn`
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
    use super::*;
    // the struct, its view, inputs, outputs, and its private helpers under plain names:
    const LIMIT: f64 = 80.0;
    const BACK_BELOW: Events = …;
    fn mean(samples: &Window) -> f64 { … }
    …
}
```

- Inside the module, helpers take plain names (`mean`, `speed_amount`, `int8`, `LIMIT`,
  `HTML_ESCAPES`), with no prefix: an item of the module shadows anything `use super::*`
  brings in, so a user's `fn mean` is no conflict, and nothing of the module leaks out.
- What a user names from outside is the re-exported struct and its associated items
  (`Clamp::VALUE_NOT_INT8`, `Inc::KIND`), never a module path: the public surface is flat.
- A program data type with no helpers needs no module; one whose impls need a macro or
  helpers gets one too (`mod step` holds the `copy_store!` macro, which would otherwise
  shadow a user's macro of that name after the expansion).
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

- Units, dimensions and the operator are known: one `f64` division in a `const fn`.
- Fields: the two amounts, the speed, `stale`, `speed_amount_changed`. The speed is stored
  because `…_changed` must compare it with the new one.
- All `const fn`; a test computes a pace in a `const`.
- Differences from today: no `#[allow]` blocks, no `const _: () = { … }` wrapper (a private
  `mod pace`), no `__speed_amount` associated helper (a free `const fn speed_amount` in the
  module); the view's getters take `self`. Today's code is otherwise this.

### `step_run.rs`

- `kind` is `Inc::KIND`/`Dbl::KIND` and `Step::kind()`; `result` is `Inc::result`,
  `Dbl::result`, and `Step::result` matches and delegates (all `pub const fn`), since the
  program exports `Step` and these are its fields.

- `Step` is an `enum` of two `Copy` structs of one `i32` each. `kind` and `result` are not
  stored. `Step::result` is a `const fn` `match`; `out` is an exact `i64`.
- The program exports `Step`, so the three types are stores; since every field is a `Copy`
  number, each value is its own look and parts (one `macro_rules!` for the three impls), and
  `IncLook`, `DblLook`, `StepLook` are aliases, so `StepLook::Inc(IncLook { x: 1 })` still
  matches.
- `step` is read only through `step.result`, so `set_step` reduces it at the door (rule 1):
  the struct keeps `next_out` and `out`, and is stale when they differ. A different step
  with the same result is not a change. (REVIEW.md, finding S1.)
- Differences from today: no `IncLook`/`IncParts`/`DblLook`/`DblParts`/`StepLook`/`StepParts`
  types (6 types, about 70 lines), no `FromKnown` impls; `match step` instead of
  `match Store::look(step)`; all `const fn`.

### `monitor.rs`

- `Window` and `Events` are `pub type` aliases (the program names and exports them), with
  their limits as `WINDOW_LEN`/`EVENTS_LEN`; the two known event lists are `const`s.

- Kept: the mean `count` (not the window), the kept fields as one `Kept`, `carry`, the six
  worked-out values as one `Copy` struct `Floats`, the events, `stale`, and the `Changed`
  flags as a struct of seven `bool`s (eleven getters: `alarm`/`high`, `avg`/`smooth`,
  `last`/`p`/`sensor_pressure_amount` share).
- One `stale` flag: all of `Floats` is a dozen float operations.
- The calibration, converter and sensor fold into five `const`s; the arithmetic is in the
  same order as today, so the results are the same bits (a test checks).
- Events: `PoolVec::from_array` of a `const` `BACK_BELOW` (no allocation), of a warning with
  its message formatted (the one allocation, once per crossing), or `PoolVec::new()`.
  Recomputed whenever the floats are; a crossing happens once, so the `format!` runs once.
- `Event` is `Cow` texts with a `Store` impl (`PoolVec` needs it); its `Parts` is `Event`.
- Not `const`: `new` and `set_samples` drop a `PoolVec` (its `Drop` is not `const`) and
  the warning formats; `floats`, the float work, is a `const fn`.
- Differences from today: no `samples` field (the mean is kept); one `stale` flag instead of
  seven dirty flags and seven `if` blocks; `Kept`/`Floats` structs instead of `avg_`,
  `last_`, `alarm_` beside `avg`, `last`, `alarm`, `next_avg`, `next_last`, `next_alarm`
  (nine fields become a `Kept` of three, the outputs, and `carry`); no `EventParts`, no
  `FromKnown` with `ManuallyDrop` and `ptr::read`; no list-store assertion consts; the
  `const` events are not rebuilt through `Store::make`/`Into::into` each time.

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
- Differences from today: no `TemplateMemo`, no 128-bit identity hashing of values
  (`__id_*`, `__same_*`, `mix`), no memoised template functions, no `Result`/`Trap` plumbing
  for work that cannot fail, no `Option` slots with `.expect("slot evaluated")`, no
  `graph_runtime::Vector`/`Map` copies of the inputs (today keeps `users`, a `Vector` copy
  of it and a `Map` built from that, cloning every `String` twice); 18 dirty flags and 18
  intermediate slots become 2 and 0; no `Store` impls or `…Look`/`…Parts` types for the five
  HTML types; no `with_memo_capacity`, `template_evaluations`.

### `scale_counter.rs`

- `scale`: `a` is read only through `double` and `b` only through `triple`, so each setter
  does its multiplication and keeps the result (`next_double`, `next_triple`); no `stale`
  flag, and an input given and given back before a settle leaves nothing to do.
- `scale` keeps `next` and `out`, two `ScaleOutputs`; `acc` keeps `kept_total`, `carry`
  and `out: AccOutputs` (`grown: i128`, exact; `total: i64`, `checked_add` with
  `None => 0`; `big`), all worked out by one `const fn outputs`. `Acc::total()` is
  `out.total` once `carry` is set.
- All `const fn`; a test runs three settles in a `const`.
- Differences from today: `acc` today has 12 intermediate slots and flags (`s51`…`s54`, two
  of them `Option` with `.expect`) for the range test of `grown`; here it is `checked_add`.
  `total_` and `next_total` (two copies of `next.total`) are one field. Setters take the
  type.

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
- Differences from today: no `__tpl_*`/`__id_*` helpers (a `const fn` per test, or an inline
  `if`), no `.clone()` of `i32` inputs before testing them, no `value` field where it is the
  input.

## Not done here

- The generated code's `__graph_notes` module (diagnostics, not runtime code) is not
  reproduced.
- `Default` on the `…Inputs` structs (the generated code derives it): for `room` and `s`
  the default inputs are refused at the door (REVIEW2.md).
