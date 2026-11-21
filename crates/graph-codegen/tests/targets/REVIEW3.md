# Review, round 3: generated Rust against the targets (2026-11-21)

A third independent read of the generated Rust for each of the six programs, against its
target and against round 2 (`REVIEW2.md`). **G** is the generated code, **T** the target.
G was printed with `cargo run -p cargo-graph --example pretty <program>` (the same
expansion `targets_compare.rs` uses); the three inline programs (`step_run`,
`scale_counter`, `clamp`) were written to files with the exact text of `targets_compare.rs`.

Part 1 is what changed since round 2. Part 2 lists every finding, program by program.
Part 3 ranks them by run-time cost and groups them by the generator change that fixes
several at once. Part 4 is where the targets should change. Part 5 is the round-2 status
table, and part 6 the line-count ratios.

---

## 1. In short

- **Most of round 2's run-time waste in `page` is gone or smaller.** The comment list is
  now written straight into one `String` with one lookup per author (R2 fixed). `html` is
  rebuilt only when `top`, `side` or `talk` changed (R3 half fixed). The escaped selected
  name is no longer a field (P5). A change to the selected user costs 5 lookups, not 7.
- **Still open in `page`:** the selected user's four outputs are each rebuilt and
  compared on their own (5 lookups, 7 allocations, 4 whole comparisons where T does 1, 1
  and 1); `set_users` still clones every id and name of a list it owns; `html` is still
  compared whole and built into a new `String`.
- **`settled()` no longer returns an always-`Some` `Option`** (R10/X2): G is now better
  than T here, and the targets should follow.
- **The scalar programs (`pace`, `step_run`, `scale_counter`, `clamp`) and `monitor`
  have no run-time waste worth measuring** after the optimiser. What is left there is a
  repeated comparison in `settle`, a repeated `checked_add`, missing `Copy`/`const`, and
  names. I checked the one item that looked expensive, the `as i128 as f64` in `monitor`:
  with `-O` it compiles to the same single `cvtsi2sd` as T (see M1 below).

---

## 2. Findings, program by program

Each finding says what G does, what it should do, and whether it costs at run time.

### 2.1 `pace` (units.graph)

G is T with a few cosmetic differences. No run-time difference.

- **p1. `Inputs`/`Outputs` are not `Copy`.** G: `#[derive(Clone, Debug, PartialEq,
  Default)] pub struct PaceInputs { pub distance_amount: f64, pub taken_amount: f64 }`.
  Every field is `f64`, so a Rust programmer adds `Copy`; T does. `PaceOutputs` likewise.
  API only.
- **p2. Wrappers.** `const _: () = { … }`, `#[allow(unused, non_snake_case,
  clippy::all)]` on every `impl`, a private `Self::__speed_amount` where T has a free
  `const fn speed_amount`. Readability only.
- **p3. Extra parentheses.** `(distance_amount / taken_amount)`. Clippy would flag it;
  the `#[allow(clippy::all)]` hides it. Readability only.
- **p4. The doc of `settled()` is out of date.** It says "The last successful settle, if
  the struct has not trapped since", but `settled()` now returns `PaceSettled` directly.
  Same in every program.

### 2.2 `step_run` (Inc / Dbl / Step / run)

- **s1. `settle` compares twice** (all door-reduced structs, see group F):

  ```rust
  // G
  self.out_changed = false;
  if self.next_out != self.out {
      let out = self.next_out;
      self.out_changed = self.out != out;   // the same test again
      self.out = out;
  }
  // wanted (T)
  self.out_changed = self.next_out != self.out;
  self.out = self.next_out;
  ```

  One extra compare and branch per settle; LLVM very likely merges them. Tiny.
- **s2. `RunInputs`, `RunOutputs` are not `Copy`** although `Step` and `i64` are. API.
- **s3. No `Store` impls for `Step`, `Inc`, `Dbl`**, although the program says
  `export Step;` and T has them (round 2 S3). This is the one reason G is *shorter* than T
  here (ratio 0.92). Still undecided whether exporting a type means "make it a store";
  someone should decide, then G or T moves.
- **s4. Alternative bindings by number.** `Step::Inc(__alt0) => ((__alt0.x as i64) +
  1i64)`; wanted `Step::Inc(Inc { x }) => x as i64 + 1`. Also `(match …)` in parentheses.
  Readability.
- **s5. `#[derive(Default)]` on `Inc` and `Dbl`, not on `Step`.** Harmless (no door), but
  a reader wonders why. T derives none.
- **s6. `#[allow(non_snake_case)]` on `Inc` and `Dbl`**, whose names are fine.

### 2.3 `scale_counter` (scale + acc)

- **a1. `scale::settle` compares each output twice.** G tests
  `next_double != double || next_triple != triple` in the `if`, then compares each again
  for its `…_changed` flag (same as s1, with two outputs: 4 compares where T does 2).
  Tiny.
- **a2. `Acc::__big` redoes `next.total`.** The program says `big: next.total > 5`, and
  `next_total` has just been worked out; G works it out again:

  ```rust
  // G
  const fn __big(total: i64, step: i32) -> bool {
      (match total.checked_add((step as i64)) { Some(__t) => (5i64 < __t), None => false })
  }
  let next_total = Self::__next_total(total, step);
  let big = Self::__big(total, step);
  // wanted (T)
  let next = next_total(total, step);
  let big = next > 5;
  ```

  Note that `monitor` *does* pass a worked-out output to the next one
  (`__next_avg(avg, next_last)`), so the generator can already do this; it does not here,
  apparently because `next.total` is read through `next` and then inlined. One extra
  `checked_add` per settle (LLVM may CSE it after inlining). Tiny, but it is the same
  general fault as the biggest `page` item (group A).
- **a3. `is_stale` order.** `(self.carry && (self.next_total != self.total)) ||
  self.stale`: the cheap flag should come first (T: `self.stale || …`). Tiny.
- **a4. Inputs/Outputs not `Copy`** (`ScaleInputs`, `AccInputs`, …). API.
- **a5. Literals as `2f64`, `3f64`, `0i64`**, extra parentheses, `__t`. Readability.

### 2.4 `clamp` (clamp, room, s, clamped)

- **c1. Same double comparison in `settle`** for `Clamp`, `S`, `Clamped` (s1). Tiny.
- **c2. The door test and the conversion are two steps.** G:
  `__condition0(p0) = (i8::MIN as i32) <= p0 && p0 <= 127i32`, then later
  `__value(n) = n as i8`. T has one `const fn int8(n: i32) -> Option<i8>` and the
  conversion falls out of the test. No run-time cost; the mixed spelling of the two
  bounds (`i8::MIN as i32` and `127i32`) is the same in `Clamped::__value`. Wanted:
  `i8::MIN as i32 <= n && n <= i8::MAX as i32` inside one `int8(n) -> Option<i8>`
  (`TryFrom` is not usable in a `const fn`, so the explicit range test is right).
- **c3. Names `__condition0`, `__condition2`, `__condition6`** (numbering with gaps), and
  one helper per test instead of one `door(n) -> Result<i8, Mismatch>` for `s`. For `s`,
  G repeats both `if !…{ return Err(…) }` in `new` and in `set_n`; T writes the door once.
  Readability and code size, no run-time cost.
- **c4. Door sites and order (round 2 C5), still open.** G reports `Int8 & n` at column 0
  (`Mismatch::at(1, 0)`, `at(3, 0)`), where the program has it at column 26 and 38, and
  `s` tests `Int8 & n` before `n > 0` although the program says `n > 0` first. T does the
  same. Needs a decision, not a generator fix.
- **c5. `Clamped::__value`**: `(if (((i8::MIN as i32) <= n) && (n <= 127i32)) { (n as i8) }
  else { (if (127i32 < n) { 127i8 } else { i8::MIN }) })`. Same comparisons as T, but
  `-128` is written `i8::MIN` and `127` is `127i8`: one bound by name, one by number.
  Readability only.
- **c6. `(w).wrapping_rem(h)`**: parentheses around a plain name. Readability.
- **c7. Inputs/Outputs not `Copy`.** API.
- **Good:** `Default` is now derived only on `ClampedInputs`, the one struct of the four
  with no door (round 2 R8 fixed).

### 2.5 `monitor` (sensor.graph)

Run-time work is the same as T: one mean per `set_samples`, one block of float
operations and one events list per stale settle, one `format!` per upward crossing.

- **m1. Cast chain in the mean (round 2 M1).**
  `((sum::<u32>() as i128) as f64) / ((((samples).len() as i64) as i32) as f64)`.
  I compiled G's and T's versions with `rustc -O`: both are one `cvtsi2sd` each; the
  `i128` is folded away. So no run-time cost in release; in debug and in `const`
  evaluation it is a 128-bit conversion. Wanted: `sum::<u32>() as f64 / len as f64`.
  Readability (and a reader has to check the `as i32` truncation is safe).
- **m2. Kept-field getters and `is_stale` are not `const`.** `alarm()`, `avg()`,
  `last()`, `is_stale()` are plain `fn` although they only read `bool`s and `f64`s. The
  22 `MonitorSettled` getters and `settled()` *are* `const` now (round 2 R5, mostly
  fixed). API.
- **m3. The carry test is written out twice** (in `is_stale` and in `settle`), and
  `is_stale` tests `carry && (3 compares)` before the `stale` flag. T: one `const fn
  next()` and `if self.is_stale()`. Tiny.
- **m4. Calibration as bare literals (round 2 M3).** `(sensor_count - 12f64) *
  0.00080735595703125f64`, `(sensor_volts_amount - 0.2f64) / 0.03f64`, `80f64 < next_avg`.
  T names them `OFFSET`, `VOLTS_PER_COUNT`, `ZERO`, `SENSITIVITY`, `LIMIT` after the
  program's `calibration`, `volts_per_count`, `sensor_zero`, `sensitivity`, `limit`.
  Same machine code. Readability.
- **m5. `events` as nested `if`.** `if (next_alarm && (!alarm)) { … } else { (if
  ((!next_alarm) && alarm) { … } else { … }) }`; the program says `match [high, alarm]`,
  and T writes `match (f.high, alarm) { (true, false) => …, (false, true) => …, _ => … }`.
  Up to two extra boolean tests per settle; nothing measurable. The `info` event is built
  inline from `Cow::Borrowed` parts (no allocation; T names it `const BACK_BELOW`).
- **m6. Type paths spelled out.** `<graph_std::PoolVec<Event, 2>>::from_array([...])`,
  `::core::convert::Into::into(::std::format!(…))` for what is `Cow::Owned(format!(…))`.
  Same code. Readability.
- **m7. Seven change flags as seven fields, cleared one by one; outputs as eleven loose
  fields.** T groups them in `Changed` and `Floats` and clears with
  `Changed::default()`. Same memory and work; readability.
- **m8. `MonitorInputs` derives `Default`**: an empty window, whose mean is `0/0 = NaN`.
  Not wrong (no door), but a default that produces `NaN` everywhere is a poor default.
  Question: should `Default` be derived when the default inputs make `NaN`s?
- **Good:** `Event` derives `Eq, Hash` (rule 9 asks for it; T does not, see part 4).

### 2.6 `page` (reactive_page/page.graph)

This is where all the run-time cost left is.

- **g1. A change to the selected user: 5 lookups, 7 allocations, 4 whole comparisons;
  T: 1, 1, 1 (when nothing visible changed).** When `side_stale` is set, `settle` calls:

  | G function | lookups | allocations |
  | --- | ---: | ---: |
  | `__s1125` (escaped name, `.to_string()`) | 1 | 1 |
  | `__side` (`format!`) | 1 | 1 |
  | `__top` (`format!`) | 1 | 1 |
  | `__side_nodes` (name `.clone()`, `vec!`) | 1 | 2 |
  | `__top_nodes` (name `.clone()`, `vec!`) | 1 | 2 |

  then compares `side`, `top`, `side_nodes`, `top_nodes` with their old values. Each
  helper re-derives the same `__found0 = s1115.get(selected)` and `s1118 =
  (!__found0.is_some())`. T looks the user up once (`Who::of`), renders `top`, compares
  it, and only if it changed renders the other three (`who_changed` answers all four
  `…_changed()`: they are functions of the same class and escaped name).

  Even without T's "one flag for four outputs" reasoning, the simple fix is worth most of
  it: look up once per settle, pass the found name and class down, and write the escaped
  name with a `Display` wrapper inside each `format!` instead of building `s1125` as a
  `String` first (that drops 4 lookups and 1 allocation and copy).
- **g2. `set_users` and `new` clone every id and name (round 2 R4/P1, not fixed).**

  ```rust
  // G
  let users = v.into();
  let s1115 = Self::__s1115(&users);          // borrows…
  … match __m.entry(__p.0.clone()) { Vacant(__e) => { __e.insert(__p.1.clone()); } … }
  // …and `users` is dropped at the end of the function
  // wanted (T)
  for (id, name) in users.into_vec() { match db.entry(id) { Vacant(e) => { e.insert(name); } … } }
  ```

  Two allocations and two copies per user, every `set_users`, all avoidable. With many
  users this is the largest cost in the program.
- **g3. `html` is compared whole and built into a new `String`.** `html` is now rebuilt
  only when `side`, `top` or `talk` changed (good). But then:

  ```rust
  let __v = Self::__html(&self.side, &self.talk, &self.top);   // new String
  self.html_changed = self.html != __v;                          // compare whole page
  self.html = __v;                                               // drop the old buffer
  ```

  When a part changed, the whole changed (the parts are separated by known tags that
  escaping keeps out of the texts), so the comparison always says `true`. T: `clear()` the
  old buffer, `reserve` the exact length, `push_str` the six pieces, `html_changed = true`.
  Cost: one allocation, one free and one comparison of the page's length per settle that
  changes anything.
- **g4. `html_stale` is a dead field.** It is set only inside `settle` (when a part
  changed) and cleared at the end of the same `settle`, so the `|| self.html_stale` in
  `is_stale()` is always `false`. It should be a local `bool` (or, with g3, simply
  `who_changed || talk_changed`). One byte and one test; mostly a sign the generator does
  not distinguish "dirty between settles" from "dirty within one settle".
- **g5. The comment list is not sized.** `__talk` starts from
  `String::from("<ul class=\"comments\">")` and grows by doubling; T starts at the old
  list's length, so a settle usually does not regrow. A few reallocations per settle for a
  long list. Small.
- **g6. `.expect("key proven present")` after a test that proves it** (both node
  helpers):

  ```rust
  let s1118: bool = (!__found0.is_some());
  … if s1118 { selected.clone() } else { __found0.expect("key proven present").clone() }
  // wanted
  match db.get(selected) { Some(name) => (false, name), None => (true, selected) }
  ```

  A redundant branch and a panic path the optimiser usually removes. Also
  `!x.is_some()` should be `x.is_none()`, or better a `match`.
- **g7. Six `…_changed` fields where three would do.** `side_changed`, `top_changed`,
  `side_nodes_changed`, `top_nodes_changed` always agree (g1). Memory and clearing only.
- **g8. `set_users` scans all comments even when `talk_stale` is already set.**
  `__reaches2` runs `any(…)` over every comment unconditionally. `if !self.talk_stale {
  … }` skips it. T has the same waste (part 4). Small: one lookup in each of two maps per
  comment.
- **g9. Names.** `s1115` (the users map, a field), `s1125`, `s1118`, `s1119`, `s1135`,
  `s1138`, `s746`, `s993`, `s1005`, `__each105_into`, `__found0`, `__cap0`, `__KNOWN_0`
  (`class="user missing"`), `__KNOWN_1`, `__KNOWN_2`, `__reaches1`. The program has
  names for all of these: `profile.db` (or `db`), `shown`, `class`, `view`, `comment`,
  `CLASS_USER`, … The group flag `side_stale` covers `top` too (`who`, or `profile`, would
  say so).
- **g10. Blocks that do nothing.**

  ```rust
  { match (comments).as_slice() { __coll => { let __cap0 = s1115; … } } }
  ```

  is `let mut s = …; for c in comments.iter() { … }`. Also `(& s1119)` passed to
  `format!`, `(&self.selected)` in parentheses, `let s993: &String = &(p0).0;`.
- **g11. Duplicated helper bodies.** `__side`/`__top` and `__side_nodes`/`__top_nodes`
  are the same function with a different tag and text (they are the same `el` in the
  program, given different `kind`/`attrs`). Code size, no run-time cost.
- **g12. `is_stale()` is not `const`** (it reads three `bool`s; T's is `const`). API.
- **Good:** the HTML value types derive `Eq, Hash` (T does not, part 4); per comment there
  is one lookup and no temporary `String` (round 2 R2 fixed); the `<li>` text is written
  with `write_fmt` into the one buffer.

### 2.7 Everywhere

- **x1. `…Inputs` and `…Outputs` never derive `Copy`** even when every field is `Copy`
  (`pace`, `step_run`, `scale`, `acc`, all four `clamp`s). Rule 9 of README; T does.
- **x2. `#[allow(unused, non_snake_case, clippy::all)]` on every `impl` and
  `#[allow(non_snake_case)]` on structs with ordinary names; `const _: () = { … }`.** The
  `unused` and `clippy::all` allows hide exactly the things this review lists (unneeded
  parentheses, `!x.is_some()`, needless borrows). If the generated code were clean they
  could go, and clippy would keep it clean.
- **x3. Every expression is parenthesised** (`(a * 2f64)`, `((x as i64) + 1i64)`), and
  literals carry suffixes (`2f64`, `0i64`) where the type is already fixed.
- **x4. `settled()`'s doc** (p4).

---

## 3. Ranked by run-time cost, grouped by the generator change

Cost order (largest first). "Per settle" means per settle that has work to do.

| rank | finding | cost | group |
| ---: | --- | --- | --- |
| 1 | g2 `set_users`/`new` clone every id and name | 2 allocations + copies per user per `set_users` | C |
| 2 | g1 selected user: 5 lookups, 7 allocations, 4 whole comparisons | per change of `selected` or of its entry; T: 1, 1, 1 | A, B |
| 3 | g3 `html` built into a new `String` and compared whole | 1 allocation + free + a page-length comparison per changing settle | B, D |
| 4 | g5 comment list grows from empty | a few reallocations per comment-list rebuild | D |
| 5 | g8 `set_users` scans comments when already stale | 2 lookups per comment, sometimes | E |
| 6 | g6 `.expect` after a proving test | a branch, usually optimised away | A |
| 7 | a2 `big` redoes `checked_add` | one add per `acc` settle, maybe CSE'd | A |
| 8 | s1/a1/c1 `settle` compares twice | one compare per settle (5 structs), probably merged | F |
| 9 | m3/a3 carry test twice, cheap flag last | a few compares per call | F |
| 10 | g4 `html_stale` dead field | one byte, one test | B |
| — | m1 `as i128 as f64` | none with `-O` (verified); a 128-bit conversion in debug/`const` | I |
| — | m2/g12 missing `const`; x1 missing `Copy`; s3 `Store` | API, not run time | G, H |
| — | names, parentheses, allows, literals, duplicated helpers | none | I |

### The generator changes

**A. Work a shared sub-value out once and pass it down.** Every output function today
re-derives what it reads from the inputs: each of the five `page` helpers does its own
`s1115.get(selected)`; `__big` does its own `checked_add`. The generator already passes a
named output to the next (`monitor`'s `__next_avg(avg, next_last)`), so extend that to
(1) a field read through `next.` (fixes a2) and (2) an unnamed value read by several
outputs of the same group, here the component's lookup (`profile & { user_id: selected }`
is one value in the program, used four times). In `settle`, compute it once at the top of
the group and give it to each output as a `&str`/`bool`, matched once with a `match`
(fixes g6's `expect` and `!is_some()` too). Fixes: g1 (4 of 5 lookups), g6, a2.

**B. Know when an output changes without comparing it.** Two pieces, both general:
(1) An output that is a `format` of other outputs with known text between them, where
escaping keeps that text out of the parts, changes exactly when a part changes: set its
flag from the parts' flags and do not compare (fixes g3's comparison, makes g4's field
go). (2) Outputs that are functions of the same sub-value through the same injective
steps (the escaped name and the class) change together: compare the cheapest one, and
build the others only if it changed; they share one flag (fixes most of g1, g7). (1) is
easy and safe; (2) needs the generator to know which steps are injective, and could be
left for later.

**C. Move what a setter owns.** When a setter's input is read only through a reduction
(`users` only through the map), the reduction should take it by value
(`users.into_vec()`, `entry(id)` / `insert(name)`), not borrow and clone. Same in `new`.
Fixes: g2.

**D. Write rebuilt text into the old buffer.** For a text output rebuilt in `settle`,
`clear()` the old `String`, `reserve` what is known (the exact length for `html`, the
old length for a list), and write into it, instead of building a new `String` and
dropping the old one. When the output is compared (talk), keep the comparison but build
the new text in a scratch buffer kept in the struct, then `swap`. Fixes: g3's allocation,
g5.

**E. Skip a reach test once its group is already marked.** In a setter, test whether the
new value reaches a group only if that group is not stale yet. Fixes: g8 (and T should
do the same).

**F. One `settle` template that tests each thing once.** For a door-reduced struct,
`x_changed = next_x != x; x = next_x;` with no outer `if`. For kept state, one
`const fn next()` (or one `carry_differs()` helper) used by `is_stale`, `settle` and the
kept getters; in `is_stale`, the flag first. Fixes: s1, a1, c1, m3, a3.

**G. Decide `const` per function, by what the body calls.** A function that only reads
`Copy` fields, compares, or calls `const fn`s is `const`. Fixes: m2 (`alarm`, `avg`,
`last`, `is_stale`), g12.

**H. Derives and impls of the public types by the same rule everywhere.** `Copy` (and
`Eq, Hash`) on `…Inputs`/`…Outputs` when every field has it (x1). Once someone decides
whether `export` of a type makes it a store, `Store` for `Step`/`Inc`/`Dbl` (s3).

**I. Write it the way a person would.** Names from the program (`db`, `shown`, `class`,
`comment`, `CLASS_USER`, `OFFSET`), the alternative's own fields in patterns
(`Step::Inc(Inc { x })`), a `match` where the program has a `match` (m5), no
parentheses around single terms, `x.is_none()`, no `match x { __coll => … }`, one helper
for one `el` used twice (g11), known numbers as named `const`s (m4), no `as i128` or
`as i64 as i32` steps (m1), no `#[allow(unused, clippy::all)]` once the code is clean
(x2), an up-to-date doc on `settled()` (p4).

---

## 4. Where the targets should change (not edited here)

- **`settled()` should return the settled view, not an `Option` (all six).** G now writes
  `pub const fn settled(&self) -> PaceSettled<'_>` and passes `view` to `impl_graph!`,
  which wraps it in `Some` for `Graph::last_settled`. That is round 2's R10, done; T still
  returns `Option<…>`. Update every target, and the copy of `impl_graph!` in `support.rs`
  (it has no `view` arm).
- **Derive `Eq, Hash` on `Event` (monitor) and on `Attr`, `Open`, `Text`, `Close`,
  `Node` (page).** Every field (`Cow<'static, str>`, `VecList<Attr>`) has them, and README
  rule 9 says to add them; G does. `Default` on them (G derives it) is not needed.
- **`page::set_users` should skip the comments scan when `talk_stale` is already set**
  (group E): `if !self.talk_stale { self.talk_stale = self.comments.iter().any(…) }`.
- **README:** the line-count table's "generated" column is round 2's (`page` is now 516,
  `step_run` 86); the per-target "Differences from today" bullets still describe the
  generator before round 1 (round 2 said so too). Rule 13/`settled()` text should follow
  the first item above.

I found no place where T does run-time work that G avoids.

---

## 5. Round-2 items: status now

Round-2 "R" findings:

| # | finding | now | evidence |
| --- | --- | --- | --- |
| R1 | selected user: 7 lookups, 7 allocations, 4 comparisons | **partly** | 5 lookups (`__s1125`, `__side`, `__top`, `__side_nodes`, `__top_nodes`), no `contains_key`; `s1125` no longer a field. Still 7 allocations and 4 comparisons (g1). |
| R2 | comment list: a `format!` per comment, copied again, two lookups | **fixed** | `__each105_into` writes with `write_fmt` into the one `String` that starts with `<ul …>`; one `c0.get(..)` per comment. Only the sizing is left (g5). |
| R3 | `html` rebuilt whenever any input changed | **partly** | `html_stale` set only if `side`, `top` or `talk` changed. Still a new `String` and a whole comparison (g3); `html_stale` is now a dead field (g4). |
| R4 | `set_users`/`new` clone every id and name | **open** | `__s1115(&users)`, `__p.0.clone()`, `__p.1.clone()` (g2). |
| R5 | `const fn` stops at the helpers | **partly** | All `…Settled` getters and `settled()` are `const` in `monitor` and `page`. Not: `monitor`'s `alarm`/`avg`/`last`/`is_stale`, `page`'s `is_stale` (m2, g12). |
| R6 | names and dead plumbing | **partly** | The unused `c1: bool` / `__cap1` and `contains_key` are gone. Still `s1115`…, `__each105_into`, `__cap0`, `match … { __coll => … }`, `.expect("key proven present")`, bare calibration literals, carry test twice, nested `if` for `events` (g9, g10, g6, m3, m4, m5). |
| R7 | derives of the API types | **partly** | `Inc`, `Dbl`, `Step` and integer `…Inputs`/`…Outputs` now derive `Eq, Hash`; `…Inputs`/`…Outputs` derive `Clone, Debug, PartialEq`. No `Copy` anywhere (x1). |
| R8 | `Default` on inputs the door refuses | **fixed** | `ClampInputs`, `RoomInputs`, `SInputs` no longer derive `Default`; `ClampedInputs` (no door) does. |
| R9 | `settle` compares twice; `big` repeats `checked_add`; cast chain | **open** | All three as before (s1, a2, m1); the cast chain costs nothing with `-O`. |
| R10 | `settled()` an always-`Some` `Option` | **fixed** (G better than T) | `pub const fn settled(&self) -> PaceSettled<'_>`, `impl_graph!(…, view)`. |

Round-1 items as round 2 tracked them:

| # | round 2 | now | note |
| --- | --- | --- | --- |
| P1 | partly | **partly** (no change) | = R4 |
| P2 | partly | **fixed** | = R2 |
| P3 | not fixed | **partly** | 7 → 5 lookups |
| P4 | partly | **partly** (better) | = R3 |
| P5 | partly | **mostly fixed** | no `s1125` field, no `<li>` string; the escaped name is still built as a `String` per settle (g1) |
| P6 | partly | **partly** (no change) | four lists still rebuilt and compared |
| P7 | not fixed | **partly** | `c1`/`__cap1` gone; the rest stays (g9, g10) |
| M1 | partly | **partly** (no change) | no run-time cost (verified) |
| M2 | fixed | fixed | |
| M3 | not fixed | **not fixed** | m4 |
| M4 | partly | **partly** (no change) | `next_alarm` etc.; acceptable |
| M5 | partly | **partly** (better) | = R5 |
| M6 | not fixed | **not fixed** | m3, m5 |
| S1 | fixed | fixed | |
| S2 | fixed | fixed | `__alt0.x` bindings remain (s4) |
| S3 | not fixed | **partly** | `Eq, Hash` now; no `Store` (open question) |
| A1 | partly | **partly** (no change) | a2 |
| A2, A3 | fixed | fixed | |
| C1, C2, C3 | fixed | fixed | |
| C4 | mostly fixed | **mostly fixed** (no change) | c2 |
| C5 | open | **open** (question) | c4 |
| pace | unchanged | **unchanged** | p2, p3 |
| X1 | fixed | fixed | |
| X2 | open | **fixed** | = R10 |
| X3 | partly | **partly** (better) | `Clone, Debug, PartialEq` (+`Eq, Hash`), no `Copy` |
| X4 | not fixed | **not fixed** | x2 |

Counts, round-2 R1–R10: **3 fixed** (R2, R8, R10), **5 partly** (R1, R3, R5, R6, R7),
**2 open** (R4, R9).
Round-1 items (29): **11 fixed** (M2, S1, S2, A2, A3, C1, C2, C3, X1, P2, X2), **2 mostly
fixed** (P5, C4), **11 partly** (P1, P3, P4, P6, P7, M1, M4, M5, S3, A1, X3), **3 not
fixed** (M3, M6, X4), **1 unchanged** (`pace`, cosmetic only), **1 open question** (C5).
Since round 2: P2, X2 moved to fixed; P5 to mostly fixed; P3, P7, S3 from not fixed to
partly.

---

## 6. `targets_compare.rs` now

`cargo test -p cargo-graph --test targets_compare`: 6 passed.

| program | G | T | ratio | ceiling | round 2 G |
| --- | ---: | ---: | ---: | ---: | ---: |
| `pace` | 88 | 76 | 1.16 | 1.16 | 88 |
| `step_run` | 86 | 93 | 0.92 | 0.93 | 85 |
| `monitor` | 349 | 270 | 1.29 | 1.30 | 349 |
| `page` | 516 | 309 | 1.67 | 1.67 | 505 |
| `scale_counter` | 236 | 189 | 1.25 | 1.25 | 236 |
| `clamp` | 345 | 269 | 1.28 | 1.29 | 345 |

`page` grew by 11 lines (the `write_fmt` comment writer and the three `__KNOWN_n`
constants) and sits exactly at its ceiling (516/309 = 1.670). The line counts say little
about run time here: `page`'s biggest costs (g1, g2) are a few lines each, and the
largest line savings available (group I, g11) cost nothing at run time.
