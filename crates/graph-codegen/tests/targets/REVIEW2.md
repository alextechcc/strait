# Review, round 2: generated Rust against the targets (2026-11-21)

A second independent read of `cargo run -q -p cargo-graph --example pretty` for each program,
against its target and against round 1 (`REVIEW.md`). **G** is the generated code, **T** the
target. The generator moved during this review (the `monitor` code gained an `EventLook` and
`const` helpers between two runs); what is below is the last state seen.

Part 1 says what became of each round-1 finding. Part 2 lists what is open, ranked by value.
Part 3 lists the changes made to the targets, and part 4 what they do to
`targets_compare.rs`.

---

## 1. Round-1 findings: status

| # | finding | status | what is left |
| --- | --- | --- | --- |
| P1 | `set_users` copies the users three times, over-marks | **partly** | One `HashMap::with_capacity`, `NotUnique` handled as it is built, one lookup for `selected` and one per comment author: fixed. But it builds from `&users` and clones every id and every name, although the setter owns the list and drops it (2 allocations per user per `set_users`). See R4. |
| P2 | each comment allocates about six times | **partly** | The class is `&'static str` and `CharMap` escapes into the formatter: fixed. Still a `format!` per comment (`__each105`) that is `push_str`ed and dropped, and `contains_key` followed by `get` (two lookups). See R2. |
| P3 | the selected user's lookup runs six times per settle | **not fixed** | Now seven: `get` in `__s1125`, `contains_key` in `__side` and `__top`, `contains_key` + `get` in each of `__side_nodes` and `__top_nodes`. See R1. |
| P4 | `html` renders the page again | **partly** | `__html` now joins `top`, `side` and `talk`: fixed. But `html_dirty_` is set by every setter that changes anything, so `html` is rebuilt into a new `String` and compared whole even when no part changed. See R3. |
| P5 | the comments are stored twice | **partly** | The `<li>` text is no longer a field, but it is still built as a `String` of its own and then copied whole by `format!("<ul …>{}</ul>")`. And a new duplicate appeared: the escaped selected name is kept for the struct's life as field `s1125`. See R1, R2. |
| P6 | node lists: the class allocates, four lists compared | **partly** | The class lists are `const &[Attr]`s with `from_static`: fixed. `side`, `top`, `side_nodes`, `top_nodes` are still each rebuilt and compared. See R1. |
| P7 | readability of page | **not fixed** | `s1115`, `s1125`, `s1118`, `__each105`, `__cap0`, `__cap1`, `.expect("key proven present")`, `match (comments).as_slice() { __coll => … }`. New: `__each105` takes a `c1: bool` it never reads (`__cap1 = false`). See R7. |
| M1 | the mean through `i128` and a triple cast | **partly** | Summed as `u32`: fixed. Still `sum::<u32>() as i128 as f64` and `len() as i64 as i32 as f64`. |
| M2 | `Event`'s `Look` is `&Event` | **fixed** | During this review: G now has `EventLook { level: &str, message: &str }`, as T. |
| M3 | known numbers as bare literals | **not fixed** | `12f64`, `0.00080735595703125f64`, `0.2f64`, `0.03f64`, `80f64` inline. |
| M4 | fields `last_`, `avg_`, `alarm_` | **partly** | Now `next_last`, `next_avg`, `next_alarm`: they name `next.*`, which is honest, but `high()`, `p()` and `smooth()` return `next_alarm`, `next_last`, `next_avg`. |
| M5 | too few `const fn` | **partly** | The five float helpers became `const fn` during this review. `alarm`/`avg`/`last`, `is_stale`, `settled` and all 22 `MonitorSettled` getters are still plain `fn` although none needs run-time code. |
| M6 | `is_stale` order, carry test twice, nested `if` | **not fixed** | `(carry && …) \|\| stale`; the carry test is spelled out in `is_stale` and again in `settle`; `__events` is a nested `if/else` (T: `match (high, alarm)`). |
| S1 | `step` not reduced at the door | **fixed** | `next_out`/`out`, no `stale`, as T. |
| S2 | helper functions per `match` | **fixed** | One `const fn __out` with one `match`. Bindings are still `__alt0.x` (T: `Step::Inc(Inc { x })`); cosmetic. |
| S3 | derives and stores of the exported `Step` | **not fixed** | `Inc`, `Dbl`, `Step` derive `PartialEq` but not `Eq, Hash` (every field is an `i32`). No `Store` impls although the program says `export Step;`. Still undecided whether `export` of a type means "make it a store"; T keeps them. |
| A1 | `big` repeats the range test | **partly** | No more `i128` range test, but `__big` does `total.checked_add(step)` a second time instead of reading `next_total` (the program says `next.total > 5`). |
| A2 | `Acc::total()` not `const` | **fixed** | |
| A3 | `total` / `total_` | **fixed** | `total` / `next_total`, as T. |
| C1 | `settled()` moves before `settle()` | **fixed** | `value`/`next_value`, `small`/`next_small`. |
| C2 | the book's clamp has `value: i32` | **fixed** | `i8`. |
| C3 | `n` not reduced at the door | **fixed** | |
| C4 | readability and duplicates | **mostly fixed** | One shared `__condition0`. Left: `(i8::MIN as i32) <= p0 && p0 <= 127i32` (one bound named, the other a literal), and `as i8` after the test instead of one `int8(n) -> Option<i8>`. |
| C5 | door sites and order | **open (question)** | Unchanged in both: `Int8 & n` is reported at column 0, and `s` tests `Int8 & n` before `n > 0` although the program says `n > 0` first. |
| pace | cosmetic wrappers | **unchanged** | `const _: () = { … }`, `#[allow(unused, non_snake_case, clippy::all)]`, `Self::__speed_amount`. Nothing at run time. |
| X1 | getters return `&f64`, `&String` | **fixed** | `Copy` values by value, texts as `&str`. T updated to match (part 3). |
| X2 | `settled()` is an always-`Some` `Option` | **open** | In G and T: it is the public API. |
| X3 | `…Inputs` / `…Outputs` derive almost nothing | **partly** | G's inputs now derive `Default` only; outputs `Clone, Debug` only. T now derives `Clone, Copy, Debug, PartialEq` (`Eq, Hash` for integers) on both (part 3). |
| X4 | attribute noise | **not fixed** | `#[allow(non_snake_case)]` on every struct, `#[allow(unused, non_snake_case, clippy::all)]` on every `impl`. |

Summary: of 29 round-1 items, 9 fixed, 11 partly (C4 counted here), 6 not fixed, `pace`
unchanged (cosmetic only), and 2 open (C5, X2). Everything
left that costs at run time is in `page`.

---

## 2. Open findings, ranked

Ranked by value: run-time waste first, then correctness, `const`, types, incremental
behaviour, readability.

**R1. page: a change to the selected user costs 7 lookups, 7 allocations and 4 whole
comparisons; T costs 1, 1 and 1.** (P3, P5, P6.)
When `s1125_dirty_` is set, G does: `__s1125` (a `get`, and a `CharMap(..).to_string()`
kept as a field), `__side` and `__top` (each a `contains_key` and a `format!`),
`__side_nodes` and `__top_nodes` (each a `contains_key`, a `get(..).expect(..).clone()` of
the name and a `vec!`). Then it compares `side`, `top`, `side_nodes` and `top_nodes` with
their old values. If the user's shown name did not change (another user with the same name
selected), all of it is thrown away.
→ T: `let w = Who::of(&db, &selected)` once (a `&str` into the map, no `String`); render
`top` and compare it; only if it changed, render `side` and the two node lists, and set one
`who_changed` that answers all four `…_changed()` (they are functions of the same class and
name, and escaping keeps texts apart). Drop the `s1125` field.

**R2. page: the comment list allocates once per comment, then copies itself.** (P2, P5.)
`__talk` builds `s1128` by `push_str(&__each105(..))`, where each call is a `format!` that
allocates and is dropped. Then `format!("<ul class=\"comments\">{}</ul>", s1128)` copies the
whole list into a second `String`. Each comment looks its author up twice (`contains_key`,
then `get(..).unwrap_or(..)`).
→ One `String` (T now sizes it from the old list's length, so a settle usually writes it with
no regrowth), the `<ul>` written first, each `<li>` with `write!` into it, one `match
db.get(author)` per comment.

**R3. page: `html` is rebuilt whenever any input changed, not when a part changed.** (P4.)
Every setter sets `html_dirty_`. A settle then formats a new `String` and compares it whole
with the old one, even when `top`, `side` and `talk` all came out the same. `is_stale()` is
also true in that case.
→ T: rebuild `html` only if `who_changed || talk_changed`, into the old buffer
(`clear` + `reserve`), with no comparison (`top` ends at its first `</header>`, `side` at its
first `</aside>`, so `html` changes exactly when a part does). `html_dirty_` goes.

**R4. page: `set_users` and `new` clone every id and name of a list they own.** (P1.)
`__s1115(&users)` does `__p.0.clone()` and `__p.1.clone()` for each entry; `users` is then
dropped. That is 2 allocations per user per `set_users`, all of them avoidable.
→ `users.into_vec()` and move each pair into the map (T's `index`).

**R5. monitor: `const fn` stops at the helpers.** (M5.)
`alarm()`, `avg()`, `last()`, `is_stale()`, `settled()` and every `MonitorSettled` getter
(22 of them) are plain `fn`. None needs run-time code (`events()` returns a reference). The
same holds for `page`: its getters return `self.g.html.as_str()`, and `String::as_str` is a
`const fn`; T has them all `const`.
→ Decide `const` per function, not per struct: only `new`, `set_samples`, `settle` and
`to_outputs` read `PoolVec::as_slice` or format.

**R6. page and monitor: G's names and dead plumbing.** (P7, M3, M4, M6.)
page: `s1115`, `s1125`, `s1118`, `s993`, `s1005`, `__each105`, `__cap0`, and an unused
`c1: bool` parameter fed `__cap1 = false`; `match (x).as_slice() { __coll => … }` blocks
that do nothing; `.expect("key proven present")` after a `contains_key`. monitor: bare
calibration literals; the carry test spelt out twice; nested `if/else` for `events`.
→ Name values after the program (`db`, `who`, `talk`; `OFFSET`, `VOLTS_PER_COUNT`, `LIMIT`),
`if self.is_stale()` in `settle`, a `match (high, alarm)`.

**R7. API types: what the public structs derive.** (S3, X3.)
`Inc`, `Dbl`, `Step` lack `Eq, Hash`. `…Outputs` derive only `Clone, Debug`, so a test or a
user cannot write `assert_eq!(g.outputs()?, PaceOutputs { … })`. `…Inputs` derive only
`Default`.
→ Rule 9 for the API types too: `Clone, Debug, PartialEq`, plus `Copy, Eq, Hash` where every
field has them. T now does this.

**R8. `Default` on inputs that the door refuses.** (New.)
G derives `Default` on every `…Inputs`. For `room` (`h: 0`) and `s` (`n: 0`) the default is
refused by `new`, so `Room::new(RoomInputs::default())` is an `Err`. `Inc` and `Dbl` derive
`Default`, `Step` does not. Either derive `Default` only where the default passes the door
(and the program gives a default), or not at all; T derives none.

**R9. Small redundant work in `settle` and `big`.** (A1, new.)
- Every door-reduced struct (`Run`, `Scale`, `Clamp`, `S`, `Clamped`) settles with
  `changed = false; if next != x { let v = next; changed = x != v; x = v; }`: the second
  test is the first one again. → `changed = next != x; x = next;` (T).
- `Acc::__big` does `total.checked_add(step)` again rather than `next_total > 5`.
- monitor's `__sensor_count`: `as i128 as f64` and `as i64 as i32 as f64` are no-ops that a
  reader has to check (M1).

**R10. `settled()` returns an `Option` that is always `Some`.** (X2.)
No struct here traps. Where `Trap = Infallible`, `settled(&self) -> …Settled` would say what
is true, with `impl_graph!` wrapping it in `Some` for `last_settled`. Open in both G and T,
because it changes the public API.

**Not ranked, a question:** C5 (door order and sites). For `s: { n: Int32, n > 0: true,
small: Int8 & n }`, G and T test `Int8 & n` first and report it at column 0; for `n = -300`
the program's order would report `n > 0` instead. Someone should decide what a site is and
which test comes first.

**Where G is now better than the round-1 target:** `scale`. G reduces `a` and `b` at the
door (`next_double`, `next_triple`; the setter does the multiplication), so there is no
`stale` flag and `set_b(5.0); set_b(1.0)` leaves nothing to do. T kept `a`, `b` and `stale`,
against its own rule 1. T now does what G does.

---

## 3. Changes to the targets

All in `crates/graph-codegen/tests/targets/`; `cargo test -p graph-codegen --test targets`
passes (27 tests), with no warnings.

- **Getters to G's API (all six targets).** `Copy` outputs and kept fields are returned by
  value (`f64`, `i64`, `i128`, `i8`, `i32`, `bool`), texts as `&str`; lists stay `&VecList`
  / `&PoolVec`. All still `const fn`, including `page`'s `&str` getters (`String::as_str`).
  The scenarios drop their `*`.
- **`Graph` impls through `graph_runtime::impl_graph!`**, as G writes them: one line per
  struct instead of about 22 (and `clamp.rs`'s own `graph_impl!` macro goes). `support.rs`
  carries a copy of the macro (with `$crate::graph_runtime::Graph`, since `$crate` is the
  test crate there) and of `Mismatch::at`, which `clamp.rs` now uses in place of its own
  `mismatch` function.
- **`scale` reduces at the door** (see above): fields `next_double`, `next_triple`, `double`,
  `triple` and two flags; no `a`, `b` or `stale`. A new check in
  `scale_runs_and_reports_only_what_changed`: an input given and given back leaves the
  struct not stale.
- **Derives on the API types (rule 9).** `…Inputs` and `…Outputs`: `Clone, Copy, Debug,
  PartialEq` for floats, plus `Eq, Hash` for integers; `Clone, Debug, PartialEq` for
  `monitor` and `page`.
- **monitor:** `set_samples` takes `impl Into<PoolVec<u16, 8>>` (rule 13, and what G
  takes); the kept getters read `self.next()` instead of repeating the carry test.
- **page:** `talk` is written into a `String` sized from the old list's length, so a settle
  that rebuilds the comments usually does not regrow it (round 1's note).
- **clamp:** the comment on `s`'s door said the program states `Int8 & n` first; it states
  `n > 0` first. The comment now says so and points at C5 (behaviour unchanged).
- **README.md:** the line-count table, rule 3 (`scale` moves to the group with no `stale`
  flag), rule 13 (getters by value), the `pace` and `scale` notes, and "Not done here". The
  per-target "Differences from today" bullets still describe the generator before round 1.

---

## 4. Effect on `targets_compare.rs`

The targets are shorter (mostly the `Graph` impls), so every ratio rises and all six
ceilings now fail. Nothing in G changed to cause that; the ceilings need to be set again.

| program | G now | T before | T now | ratio, old T | ratio, new T | ceiling |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `pace` | 88 | 96 | 76 | 0.92 | 1.16 | 0.95 |
| `step_run` | 85 | 113 | 93 | 0.75 | 0.91 | 0.76 |
| `monitor` | 349 | 290 | 270 | 1.20 | 1.29 | 1.17 |
| `page` | 505 | 328 | 309 | 1.54 | 1.63 | 1.55 |
| `scale_counter` | 236 | 244 | 189 | 0.97 | 1.25 | 0.98 |
| `clamp` | 345 | 300 | 269 | 1.15 | 1.28 | 1.16 |

(`monitor`'s G went from 337 to 349 lines during this review, when it gained `EventLook`.)
