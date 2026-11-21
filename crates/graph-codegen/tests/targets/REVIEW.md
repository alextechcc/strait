# Review: generated Rust against the targets (2026-11-21)

An independent read of `cargo run -q -p cargo-graph --example pretty` for each program,
side by side with its target. It looks at quality, not line counts: work done again at run
time, allocation, missing `const`, wrong types, setters that mark more than they need to,
readability, and whether the code is correct.

The generator changed while this review ran. `step_run` and `page`'s `set_users` are
reviewed as they stood at the end; their earlier forms are mentioned where it matters.

Notation: **G** is the generated code, **T** the target. `G → should be` gives the fix.
Findings are ranked by value within each program. Changes made to the targets are marked
**[T changed]**.

---

## page (`reactive_page/page.graph`): G 589 lines, T 328

The biggest gap. G gets the outputs right (the scenarios pass), but it does several times
the work T does, both when an input is set and when a settle runs.

**P1. `set_users` copies the users three times and still over-marks.**
G: `__s1112` copies the `VecList` into a persistent `graph_runtime::Vector`, cloning every
`String` and doing a persistent `push` (path copies with `Arc`) for each element. `__s1114`
then clones that vector and builds a throwaway persistent `Map` to find `NotUnique`.
`__s1115` builds a second persistent treap `Map` (priorities from `id_of`, a hash of the
key), cloning every `String` again. `self.s1115 != s1115` compares the two whole maps.
After all that, `__reaches1` marks **every comment** dirty if the map changed anywhere.
Renaming `u3`, who has no comment and is not selected, still re-renders the comment list
and the page (`is_stale()` is true; the `…_changed` flags only come out false because the
settle compares strings afterwards).
→ T's `index(users)`: one `HashMap::with_capacity`, built by moving the `String`s out of
the list (`into_vec`), with `NotUnique` turned into `{}` as it is built. Then one lookup
for `selected` and one per comment author, stopping at the first that differs (`any`).
The `s1114: bool` flag goes away, along with the full map that G keeps even when the flag
says nobody is known. `__reaches3` also repeats the `selected` lookup twice, and
`… || __reaches2 || __reaches1` reduces to `__reaches1`.

**P2. Each comment allocates about six times; T allocates none.**
In `__each105`: `p0.0.clone()` (the author's id), `.get(..).expect("key proven present").clone()`
(the name), `CharMap(..).to_string()` (the escaped name), `String::from("user"/"user missing")`
(the class), `p0.1.clone()` (the words, cloned only to be escaped), then `format!`, whose
result is `push_str`ed and dropped.
→ `Who::of` borrows `&str` from the map. The class is `&'static str`. `Esc`/`CharMap`
writes straight into the one output `String` with `write!`. The `contains_key` followed by
`get().expect()` becomes one `match db.get(id)`.

**P3. The selected user's lookup runs six times per settle.**
`s1118 = s1114 || !s1115.contains_key(selected)` is recomputed in `__s1125`, `__side`,
`__top`, `__side_nodes`, `__top_nodes` and `__html`, and three of those also call
`get(selected)`.
→ Look the user up once per settle (`let w = Who::of(&db, &selected)`) and pass `w` to
each renderer.

**P4. `html` renders the whole page again instead of joining its parts.**
`__html` formats the header, the sidebar and the comments a second time from `s1119`,
`s1125` and `s1128`, after `top`, `side` and `talk` were just built. `html_dirty_` is set
by every setter, so `html` is rebuilt and compared on every settle that does anything,
even when no part changed.
→ T: `html` is rebuilt only if `top` or `talk` changed, by joining the three strings into
one buffer.

**P5. The comments are stored twice.**
G keeps `s1128` (the `<li>`s) and `talk` (the same text inside `<ul>`). That is two
`String`s of the same size.
→ T writes `talk` once, with the `<ul>` around it.

**P6. Node lists: the class attribute allocates; four lists are compared.**
`__side_nodes`/`__top_nodes` build the `span`'s class as `String::from(..)` →
`Cow::Owned`, inside `VecList::from_vec(vec![Attr{..}])`. That is a `Vec` and a `String`
per list, per settle. Then `side`, `top`, `side_nodes` and `top_nodes` are each compared
with their old value.
→ T: the class list is one of three `const &[Attr]`s, given with `VecList::from_static`.
`top` is compared once, and one `who_changed` flag answers all four outputs (escaping
keeps texts apart, so all four change exactly when `top` does).

**P7. Readability.**
G uses names like `s1112`/`s1114`/`s1125`/`s1128`/`__each105`/`__cap0` and
`.expect("key proven present")`, and has `match (x).as_slice() { __coll => { … } }`
blocks that do nothing.
→ Name each value after the program's field (`db`, `talk`, `who`). Use a plain `for`.

**Target, page:**
- **[T changed]** `html()` reserved 36 bytes for the fixed text, but the fixed text is 37
  bytes long (`<main>` is 6, `<div class="body">` is 18, `</div></main>` is 13). So the
  last `push_str` reallocated every time. It is now `html_into`, with the lengths taken
  from named `const`s.
- **[T changed]** `html` is written into the old buffer (`clear` + `reserve`) rather than
  into a new `String`. `html_changed` is now set to `true` with no comparison. This is
  sound because `top` ends at its first `</header>` and `side` at its first `</aside>`
  (escaping keeps `<` out of the texts), so `html` changes exactly when a part does.
- **[T changed]** `Who::view` uses the `open()` `const fn` instead of spelling the node
  out. The `PageSettled` getters and `settled()` are now `const fn` (rule 7).
- Not changed, but worth noting: by the same argument, `talk_stale` implies `talk`
  changes. A different comment list, or a different lookup for some author, gives a
  different text. So `talk != self.talk` is also always true. It was left in because the
  proof depends on how `set_users` marks the comments.
- `talk()` starts from `String::from(..)` with no capacity. A `reserve` of about
  `comments.len() * 40` would avoid the regrowth.

---

## monitor (`sensor/sensor.graph`): G 341 lines, T 290

The structure is now close: one `stale` flag, the mean kept at the door, `carry`, shared
fields for the outputs that are the same value. The remaining differences are small.

**M1. The mean is summed in `i128` through the generic view, with a triple cast.**
G: `ListView::iter(ListStore::view(samples)).map(|v| v as i128).sum::<i128>() as f64 / (len as i64 as i32) as f64`.
→ `samples.as_slice().iter().map(|&x| x as u32).sum::<u32>() as f64 / xs.len() as f64`.
Eight `u16`s fit a `u32` exactly, so the result is the same bits, and the width comes from
the `len <= 8` bound. `as i64 as i32` is a narrowing that a reader has to check.

**M2. G's `Event` store breaks the `Store` contract.**
G has `type Look<'a> = &'a Event` and `from_look = clone`. graph-std says `Look` "is made
from the definition, not from the store", so that two stores of one set share `Look` and
`copy` works between them. `&Event` ties the look to this store.
→ T's `EventLook { level: &str, message: &str }`. G's version is cheaper (a `from_look`
of a `const` event stays `Borrowed`), but it is not a store of the set.

**M3. The known numbers appear as bare literals.**
G writes `12f64`, `0.00080735595703125f64`, `0.2f64`, `0.03f64` and `80f64` inline.
→ Name them `OFFSET`, `VOLTS_PER_COUNT`, `ZERO`, `SENSITIVITY`, `LIMIT` as `const`s, with
the program expression in the doc comment. This changes no code but makes it readable.

**M4. Fields are named `last_`, `avg_` and `alarm_`.**
These hold `p`, `smooth` and `high`, so the getter `high()` returns `&self.g.alarm_`.
→ Name the field after the output it holds, or use T's `Floats`/`Kept` grouping.

**M5. Too few functions are `const fn`.**
None of G's helpers or getters are `const fn`, although only `__sensor_count` (a list
view) and `__events` (`format!`) need run-time code.
→ `__sensor_volts_amount`, `__last_`, `__avg_`, `__rate`, `__alarm_`, `is_stale`, the
kept getters and every settled getter can be `const fn`.

**M6. Small items.**
- `is_stale` tests `carry && (…3 comparisons…)` before `stale`. Test the cheap flag
  first.
- The carry test is written twice, once in `is_stale` and once in `settle`.
  → `if self.is_stale()`.
- The nested `if/else` for `events` would read better as T's
  `match (high, alarm)`.

**Target, monitor:**
- **[T changed]** `next`, `is_stale`, `alarm`/`avg`/`last` and all `MonitorSettled`
  getters, including `events()`, and `settled()` are now `const fn` (rule 7). Only `new`,
  `set_samples`, `settle` and `to_outputs` still need run-time code.
- `Changed` has seven `bool`s and is reset with `Changed::default()`. A `u8` bit set would
  be tighter, but the struct is clearer. Left as it is.

---

## step_run (section 6): G 111 lines, T 113

**S1. Neither the original T nor the current G reduces `step` at the door.**
`step` is read only through `step.result`, so by T's own rule 1 the setter should reduce
it. A step with the same result (`Inc{3}` then `Dbl{2}`) is then not a change.
Earlier in this review, G did this (`out_of_step`) but was not `const`. G now stores
`step` and compares it through three helper functions (`__same_Run_0/1/2`).
→ **[T changed]** T now keeps `next_out: i64` and `out: i64`. `set_step` is
`self.next_out = v.result()`, `is_stale` is `next_out != out`, and the `stale` flag and
the 10-line `match` comparison are gone. G should use that: earlier G's door reduction,
with today's `const fn` and no `stale` flag.

**S2. Helper functions where one `match` would do.**
G emits `__same_Run_1`/`__same_Run_2`/`__same_Run_0` for equality of `Copy` structs.
→ Inline the `match`, or, after S1, drop the comparison altogether. `__out(step: Step)`
is fine. G's `__alt0`/`__alt1` bindings → `Step::Inc(Inc { x })`.

**S3. Derives and stores.**
G derives `Clone, Copy, Debug, PartialEq`, but every field is `Eq + Hash`.
→ Also derive `Eq, Hash`. G emits no `Store` impls although the program says
`export Step;`, while T has them (rule 10) and a test calls `.look()`. The book test
(`book_rust.rs`, `a_choice_of_structs_is_an_enum`) no longer looks at a store. Someone
needs to decide whether `export` of a type means "make it a store". If it does not, drop
`copy_store!` and the `…Look` aliases from T.

---

## scale_counter (`scale` + `acc`): G 247 lines, T 244

`scale` is equivalent. `acc`:

**A1. `big` repeats the range test.**
G: `__big(grown)` = `(i64::MIN as i128 <= grown) && (grown <= i64::MAX as i128) && 5 < grown as i64`.
That is the overflow test of `checked_add` done a second time, in `i128`.
→ `big = next_total > 5` (the program says `next.total > 5`). It is one comparison, and
it reads like the program.

**A2. `Acc::total()` (the kept-field getter) is not `const fn`.**
Every other function is.
→ `pub const fn total(&self) -> &i64`.

**A3. Two copies of the same field, with confusing names.**
G names the fields `total` and `total_`, and `AccSettled::total()` returns `total_`.
→ T's `total` and `next_total`.

**Target:** no change. `grown: i128` is the narrowest exact type for `Int64 + Int32`.

---

## clamp (door `clamp`, `room`, `s`, the book's `clamp` with a `match`): G 361 lines, T 300

**C1. `settled()` changes before `settle()` (in G, and in T until this review).**
The `Graph` contract says `last_settled` is "the outputs of the last successful settle".
For door `Clamp` and `S`, `value()`/`small()` returned `self.n`, which `set_n` writes. So
`set_n(-7)` then `settled().value()` gave `-7` before any settle, with `value_changed()`
left from the settle before. `Room` and `pace` do not do this.
→ **[T changed]** keep `next: i8` (what the setter gave) and `value: i8` (what the last
settle reported). That is the same number of fields as `n, stale`, since `is_stale` is
`next != value` and the flag goes. A new test,
`a_setter_does_not_move_the_settled_outputs`, checks this. G has the same bug and should
change the same way.

**C2. The book's `clamp` with a `match` has `value: i32` where its type is `Int8`.**
G: `value: i32`, `__value` returns `((n as i8) as i32)`, and `ClampedOutputs.value: i32`.
→ `value: i8`, as T has: `match int8(n) { Some(m) => m, None if n > 127 => 127, None => -128 }`.

**C3. `n` is read only through `value`, so it should be reduced at the door.**
The same as S1.
→ **[T changed]** `clamped::Clamp` keeps `next: i8, value: i8`. `set_n(300)` then
`set_n(1000)` is not a change, and the struct is 2 bytes instead of 4 + 1 + 1 + 1 bytes.

**C4. Readability and duplicates.**
- G writes `(-127i32 - 1 as i32) <= p0` → `i8::MIN as i32 <= p0` (or T's
  `const fn int8(n) -> Option<i8>`, which also gives back the narrowed value, so there is
  no separate `as i8` after the test).
- `__condition0` and `__condition5` are the same function, emitted twice.
- `if self.stale { self.value_changed = true; self.stale = false; }` →
  `self.value_changed = self.stale; self.stale = false` (moot after C1).

**C5. Door sites and order: questions, not defects.**
- Both G and T report the `Int8 & n` refusal at column 0, the start of the struct, not
  at `Int8`. If a site is "where the set was said", `small: Int8 & n` is the place.
- For `s`, both test `Int8 & n` before `n > 0`, but the program states `n > 0` first. For
  `n = -300` the two orders report different sites.
- T's columns (`1, 15`) come from its own one-line layout, while G's (`3, 19`) come from
  the program in `targets_compare.rs`. Neither is wrong, but the scenarios cannot compare
  sites across the two.

---

## pace (`units_book/units.graph`): G 91 lines, T 96

G is equivalent to T: the same fields, all `const fn`, one division. The only
differences are cosmetic: `const _: () = { … }` and `#[allow(…)]` wrappers, and a
`Self::__speed_amount` associated function in place of a free `const fn`. Nothing at run
time.

---

## Across all programs (G and T both)

These come from the generated API, which T copies. They were not changed in T because
changing them changes the public API.

1. **Getters return `&f64`, `&i64`, `&bool` and `&String`.**
   → `f64`, `i64` and `bool` by value, and `&str` for texts.
2. **`settled()` returns an `Option` that is always `Some`.**
   No struct here traps. Where `Trap = Infallible`, a plain `settled(&self) -> …Settled`
   would do, with the `Graph` impl wrapping it in `Some`.
3. **`…Inputs` and `…Outputs` derive almost nothing.**
   Most have no derives, or only `Clone, Debug`. The usual set for plain data is
   `Clone, Debug, PartialEq`, plus `Copy`/`Eq`/`Hash` where every field has them: for
   example `PaceInputs`/`PaceOutputs: Clone, Copy, Debug, PartialEq`, and
   `RunInputs: Copy, Eq, Hash`. That is rule 9, applied to the API types too.
4. **G's attribute noise.**
   `#[allow(non_snake_case, non_camel_case_types)]` sits on every struct whose names are
   already snake/camel case. Emit it only where a program name needs it.

## Effect on `targets_compare.rs`

The target changes make `clamp.rs` (313 → 300 lines) and `step_run.rs` (126 → 113)
shorter, and `page.rs` slightly longer (325 → 328).

| program | ratio now | ceiling | result |
| --- | ---: | ---: | --- |
| `clamp` | 1.20 (1.203) | 1.20 | fails until G adopts C1/C3 or the ceiling moves |
| `step_run` | 0.98 | 0.80 | already failed before these changes: G grew when it went back to storing `step` |
| `page` | 1.80 | 1.80 | at the ceiling: G grew when `__reaches*` was added |
