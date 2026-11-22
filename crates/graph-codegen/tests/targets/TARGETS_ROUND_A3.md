# Targets, round A3 (the last): the generator's output against the targets

The standard: "pay for what you use, what a person writing rust would write ... really nice
code where dyn and enums used exactly when a coder would need to write them, const used
extensively, ideally in const context whenever const is used".

How this round was done:

- All six programs were generated fresh with `cargo run -p cargo-graph --example pretty`.
  The outputs are in `jobs/8d19ff31/tmp/roundA3/*.rs`.
- They were read side by side with the targets.
- Both were run through clippy `pedantic` and `nursery`: the generated code in the scratch
  crate `roundA2/clippy` (`gen.sh`), the targets in `roundA2/tclip` (`sync.sh`).
- The two caveats the generator raised were tested with a small crate,
  `roundA3/ext`. Both turned out to be real.
- Toolchain: stable `rustc 1.97.1`. The targets use stable Rust only.

## The short answer

- **Run time.** The generated code now does almost exactly the work the targets do. Two gaps
  are left, and both are small. In `room`, `h` is an `i32`, so `wrapping_rem` keeps a
  divide-by-zero branch. In `page`, a settle of the selected user's group renders all four
  of its outputs, where the target renders `top` and stops if it did not change.
- **`const`.** Nothing that could be `const` is worked out at run time:
  - every known value is a `const` item or an inline `const { … }`;
  - clippy's `missing_const_for_fn` (nursery) finds nothing;
  - no `const fn` is called at run time with arguments known when compiling.
- **Enums and `dyn`.** Enums are used exactly where the program has a choice (`Step`,
  `Node`). There is no `dyn` anywhere, and none is needed.
- **Correctness.** One bug was found, plus two hazards (section 1). A relative path in an
  `extern` line now points one module too far out (E0433/E0425). A user's `Result` alias
  breaks the modules that glob-import (E0107). And `graph!` written inside a function body
  can no longer see its own data types (E0432).
- **What a reviewer would say.** `pace`, `step_run`, `scale_counter` and `clamp` would pass
  review as hand-written, with nits. `monitor` would pass, with a remark about three
  unnamed constants. `page` would not pass: its names (`s1110`, `each93_into`, `__v`) and its
  four near-copied render functions show it was generated.

## Ratios

`cargo test -p cargo-graph --test targets_compare` (generated / target, lines of code).
`cargo test -p graph-codegen --test targets`: all 28 scenarios pass. I did not touch the
ceilings.

| program | generated | target A2 | target A3 | ratio before | ratio now | ceiling |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| pace | 84 | 85 | 82 | 0.99 | **1.02** | 0.99 |
| step_run | 103 | 123 | 98 | 0.84 | **1.05** | 0.84 |
| monitor | 322 | 285 | 286 | 1.13 | 1.13 | 1.13 |
| page | 431 | 315 | 316 | 1.37 | 1.36 | 1.37 |
| scale_counter | 214 | 183 | 183 | 1.17 | 1.17 | 1.17 |
| clamp | 322 | 289 | 289 | 1.11 | 1.11 | 1.12 |

**`pace` and `step_run` now fail their ceilings.** The generator did not get worse. In both
places the target caught up with what the generator already writes:

- `pace` lost its one-operation helper `fn`.
- `step_run` lost three `Store` impls that nothing needs.

The ceilings of 0.99 and 0.84 were set against targets that were longer than the generated
code. They would now have to be 1.02 and 1.05. That decision belongs to the generator's
owner.

## 1. Correctness: the two caveats decided, and a third one

### (b) `self::`/`super::` in `extern` paths: a bug, now confirmed

The program's paths are written relative to the place where `graph!` is invoked. The
generator copies them unchanged into `mod <struct> { … }`, which is one module deeper. A
test crate (`roundA3/ext`) shows it:

```rust
pub mod outer {
    pub mod helpers { pub fn twice(n: i32) -> i64 { … } }
    pub mod inner {
        pub fn thrice(n: i32) -> i64 { … }
        graph! {   // (included as the pretty-printed expansion)
            extern twice:  fn (Int32) => Int64 = super::helpers::twice;
            extern thrice: fn (Int32) => Int64 = self::thrice;
            d: { n: Int32, out: (twice & { of: [n] }).value, out3: (thrice & { of: [n] }).value };
            export d;
        }
    }
}
```

```text
error[E0433]: cannot find `helpers` in `super`          out: super::helpers::twice(n),
error[E0425]: cannot find function `thrice` in module `self`   out3: self::thrice(n),
```

Rewriting the paths to `super::super::helpers::twice` and `super::thrice` fixes it, and the
crate then builds.

**Decision (README, "Paths the program writes, inside the module"):** rewrite every path
that starts with `self::` or `super::` according to the depth it lands at.

- At depth *d*, `self::` becomes *d* `super::`s, and each written `super::` gains *d* more.
- The depth is 1 in a struct's module, plus 1 for each included file's `pub mod` around it.
- Paths starting with `crate::`, `::` or a crate root are left as written.
- At the invocation itself (depth 0) nothing changes.

How to do it:

- In `Gen::graph` (`graph-codegen/src/lib.rs`, the fn that wraps `decls` and `helpers` in
  `mod #m { … }`), apply one token pass to `decls` and to each helper before they are
  quoted into the module. Call it `shift_relative(ts, depth)`.
  - It rewrites an `Ident` `self` or `super` that is followed by the two `:` puncts and is
    not itself preceded by `::`.
  - Nothing the generator writes inside `decls` starts with `self::` or `super::`. The
    `use super::…` lines are added afterwards, by `quote!` in `graph()` and by
    `narrow_super_glob`. `self.x` and `Self::` are different tokens.
  - So the pass only touches the program's paths: `extern_fns[i].tokens` (written at
    `lib.rs:1141`) and `extern_tys[i].tokens` (field types, stores).
- Apply the same pass with depth 1 to the items of an included file's `pub mod #mi`
  (`lib.rs`, the loop over `modules`). Those modules have had the same problem since they
  were introduced.
- The `relative` set (`lib.rs:7113`) already treats `self` and `super` as roots, so after
  the rewrite these paths need no glob import.

### (a) Bare `Result`/`Option` under `use super::*`: real, and decided

A module falls back to `use super::*;` only when the program names a Rust item through a
relative path whose first segment is not a root (`local::twice`). With a user's
`pub type Result<T> = core::result::Result<T, String>;` at the invocation:

```text
error[E0107]: type alias takes 1 generic argument but 2 generic arguments were supplied
    pub fn new(inputs: CInputs) -> Result<Self, Mismatch> {
```

A glob import shadows the prelude. An explicit `use` shadows a glob. So adding
`use ::core::result::Result;` after the glob fixes it, which I checked.

**Decision:**

- Where the module has the glob, the prelude names it uses are imported explicitly after
  it. The candidates are `Result`, `Option`, `Ok`, `Err`, `Some`, `None`, `String`, `Vec`
  and `Box`, and only the ones it names are imported.
- They are written with `::core`/`::std` paths, because a user may have a module named
  `core`.
- Modules without the glob write these names bare, as a person does. That includes all six
  modules here.
- Derive names (`Clone`, `Debug`…) live in the macro namespace, so only a user's own derive
  macro of the same name could shadow them. That is not handled, and a person would not
  guard against it either.

How to do it: in `narrow_super_glob`, in the branch that keeps `quote!(use super::*;)`, look
at `named` (the identifiers the module uses). For each prelude name it contains, emit
`use ::core::result::Result;`, `use ::core::result::Result::{Err, Ok};`,
`use ::core::option::Option::{self, None, Some};` and so on. These lines are not in the six
programs, so `targets_compare`'s `FORBIDDEN` entries for `use ::core::result::Result` still
hold there.

Why the glob cannot simply be dropped: when a path starts with any other name
(`helpers::twice`, `my_crate::f`), that name may be a module of the invocation or an extern
crate. A macro cannot tell which, and `super::my_crate` does not name an extern crate. The
glob makes both cases resolve exactly as they would at the invocation.

### (c) New: `graph!` inside a function body

A struct's module now imports the program's data types by name: `use super::{Event, …}`.
When `graph!` is written inside a `fn`, those types are items of the function's block. To a
`mod` declared in that block, `super` means the enclosing *module*, not the block. A
four-line check (`roundA3/cc/f.rs`) gives `E0432: unresolved import super::Event`. The old
`const _: () = { … }` wrapper was not a module, so this used to work.

The tests in `crates/graph/tests` all invoke `graph!` at module level, so none of them
catches this. No hand-written layout can fix it either, since a module declared in a block
cannot name the block's items.

**Decision:** `graph!` is invoked where items of a module go. The Rust section of
Language.md (§12) should say so, in one sentence. A program that exports only structs and no
data types (`pace`) still works inside a function.

## 2. Per program: what changed in the target, and why

Changes to all six:

- **Each module imports by name**, as the generator now does:
  - `use super::{Event, Events, PoolVec, WINDOW_LEN, Window};`, or nothing.
  - In the test crate, the list also names `graph_runtime`/`graph_std` (see `targets.rs`).
  - The generator is better here than the round A2 targets: a named import cannot pick up
    a user's `Result`.
- **Docs on the public methods** (`is_stale`, `settle`, `settled`, `…_changed`, the setters,
  `to_outputs`), as the generator writes them.
  - A fallible setter's summary line comes first, then a blank `///`, then `# Errors`.
  - The generator puts `# Errors` straight after the summary, which renders but reads
    worse (item 13).

Per program:

- **pace**: the `speed_amount` helper `fn` is gone. The division is written in `new` and in
  `settle`, as the generator does (A2 item 5: no helper for one operation). The generated
  code and the target now differ only in field and derive order.
- **step_run**: the `Store` impls, `copy_store!`, `mod step` and the `IncLook`/`DblLook`/
  `StepLook` aliases are gone, along with the scenario line that looked at a step.
  - The generator writes a `Store` impl only where a store of the program asks for one
    (`plain_needing_store`). That is the right rule ("pay for what you use"): exporting a
    type does not put it in a store.
  - README rule 10 is changed to match.
- **monitor**: the constants are named by the program's path to them, followed through what
  each struct field was given:
  - `CALIBRATION_0_OFFSET`, `CALIBRATION_0_GAIN_VOLTS_PER_COUNT`, `SENSOR_ZERO_AMOUNT`,
    `SENSITIVITY_AMOUNT`, `LIMIT`;
  - before: `CAL_OFFSET`, `CAL_GAIN_VOLTS_PER_COUNT`, `SENSOR_ZERO`, `SENSITIVITY`.
  - The old names mixed two rules. `cal.offset` was named at the place it is used (in
    `channel`). `sensor_zero` was named at the place it is given, because at its use (the
    units' `a.amount - b.amount`) the names mean nothing.
  - One rule ("resolve a struct's field to what it was given, out to the program's own
    definition") gives names a generator can produce and a reader can trace. It also needs
    no special case for `amount`. `CALIBRATION_0_…` also says which channel.
  - README rule 6 is changed to match. README rule 7 now says plainly why `floats` is a
    `const fn` and `mean` is not:
    - `floats` is straight-line arithmetic, which is what `missing_const_for_fn` asks for.
    - `mean` would need a `while` loop, and nothing `const` reaches it.
    - Round A2's wording ("const only where called in a const") contradicted `floats`.
- **page**: the narrowed import only; nothing else. The target is still what a person would
  write.
- **scale_counter**: the narrowed import, plus a short summary line on `Scale`'s doc
  (clippy `too_long_first_doc_paragraph`).
- **clamp**: the narrowed import only.

Considered and left alone:

- **`pub use x::*` against the named list.** The generator writes the glob. The module's only
  public items are the four types, so both give the same API. The targets keep the named
  list, which a reviewer reads faster. Either is acceptable.
- **The field order of `…Inputs`/`…Outputs`.** Both are alphabetical. A person would follow
  the program's order, but named fields make the order invisible to users.
- **`Step::Inc` inside `impl Step`** (clippy nursery `use_self`). Both sides write it this
  way, and it reads as well as `Self::Inc`.
- **`i32 as i64` in `const fn`.** `i64::from` is not `const`. The cast is lossless.

## 3. What the generator should change, ranked

Correctness first: section 1, items (b), (a) and (c). After that, run-time cost, then how a
reviewer would judge it. Each item gives the generated snippet, the wanted one, and where
the information is.

### 1. `room`: an input proven non-zero is a `NonZeroI32` (A2 item 7). Run time: one branch

```rust
// today
h: i32,
if inputs.h == 0 { return Err(Self::LEFT_EMPTY); }
let left = self.w.wrapping_rem(self.h);      // keeps the `h == 0` panic branch
// wanted
h: NonZeroI32,
let Some(h) = NonZeroI32::new(inputs.h) else { return Err(Self::LEFT_EMPTY) };
let left = self.w.wrapping_rem(self.h.get()); // the compiler knows h != 0
```

This is the only gap left in the six programs that costs machine work in a settle. It also
gives `Option<Room>` a niche.

How:

- `ge.checks` (graph-compiler `lib.rs`, `GraphExport`) holds `(tpl, reads, span)`.
- In `graph_pass`, at the loop over `ge.checks` (`graph-codegen/src/lib.rs`, around line
  2660), look for a check whose template body is `Prim(Ne, [Port(p), Const(0)])` (or the
  facts layer's interval for the port with only 0 removed) and that reads exactly one port.
- For that port:
  - its field and setter types become `NonZero…` (`port_fields`, about line 2483);
  - the door is `let … else` on `NonZero…::new`;
  - every read of `Port(p)` is written `.get()`;
  - the setter compares `.get()`s.
- This is the same decision as keeping `Int8 & n` as an `i8`, so it goes in the same place.

### 2. `page`: render the selected user's group only as far as it changes (A2 item 14). Run time: about six allocations a settle

```rust
// today: when side_stale, all four are rendered and compared
let __v: String = side(&self.selected, found_selected); self.side_changed = self.side != __v; …
let __v: String = top(…);  …  side_nodes(…) …  top_nodes(…) …
// wanted (the target)
let top = top(w);
if top != self.top { self.top = top; self.side = side(w); self.top_nodes = …; self.side_nodes = …; self.who_changed = true; }
```

This only costs anything when the selection or the user map changes in a way that leaves
the rendered user the same. That is uncommon, so the item is low priority. The target
relies on a proof that escaping keeps texts apart, which the generator does not have.

The general, exact version:

- keep what the group read last time: here the class (`&'static str`) and the shown name;
- compare those before rendering anything.

This needs item 4 (the shared subterms) first. It is the only thing in `page` left with a
run-time cost.

### 3. Names from the program (rest of A2 item 3). The main reason `page` reads as generated

```rust
// today
s1110: HashMap<String, String>,
fn each93_into(out: &mut String, p0: &(String, String), c0: &HashMap<String, String>)
let first: &String = &p0.0; let __found0 = c0.get(first); let s1000: bool = __found0.is_none();
let s1113 … s1114 … s741 … s1130 … s1133 …   let __v: String = …;   let __reaches1 = …;
let __it = users.into_vec().into_iter(); let mut __m … for (__k, __v) in __it { match __m.entry(__k) … }
const fn condition0(p0: i32) -> bool { matches!(p0, -128..=127) }
Some(__t) => __t,
// wanted
db: HashMap<String, String>,
fn comment_into(out: &mut String, (author, words): &(String, String), db: &HashMap<String, String>)
let user = db.get(author); …   let side = side(…);   let talk_reached = …;
for (id, name) in users.into_vec() { match db.entry(id) … }
const fn int8(n: i32) -> Option<i8>      // (with item 6)
Some(t) => t,
```

Where the names are:

- **`s1110`** is the map given as `profile`'s field `db`. `term_names` is filled only in
  `Ev::get_field`, when a field is *read*, and this value is never read through a field: it
  is *given* (`UserProfile & { db: match … }`). So also record `term_names` where a struct
  literal gives a field a `V::Res`, which is where the field's statement is evaluated in a
  `Piece::Lit`. The first name wins, as now.
- **`s1113`/`s1114`/`s1130`/`s1133`/`s741`** are `UserProfile`'s `user` lookup, `class`,
  `view`'s nodes, and the `el` closing node. The same `get_field` rule names them once
  they are recorded on the template's own terms. Today `term_names` is copied into
  templates only for the root (`lower.rs:2331`). Copy the table for every term a template
  is lowered from.
- **`each93`**: `tpl_ident` takes `templates[tpl].name`, which `lower.rs` sets to
  `each`/`condition_{tpl}`. When a template is made for
  `[(comment & { … }).html for [a, w] in items]`, name it after the struct it instantiates
  (`comment`). `_into` is already added.
- **Parameters `p0`, `c0`**: use the comprehension's pattern (`[a, w]`, which the AST has)
  and the captured names. A pattern of two names becomes a tuple pattern in the signature.
- **`__v` in `settle`** becomes the output's own name (`side`, `top`), known at that site.
  **`__reaches1`** becomes `<group>_reached`. **`__found0`** becomes `user`.
- **The map-building loop** (`__it`, `__m`, `__k`, `__v`, `__e`): use the comprehension's
  names (`{ [id, name] for [id, name] in users }`): `id`, `name`, and `db` from item 3's
  first rule. Drop the `{ { … } }` double block.
- **`condition0`**: a check that is a range test of a sized integer type is named after the
  type (`int8`). Any other check is named after its field (`check_fields`), for example
  `h_nonzero`.
- **`__t`**: the program's own pattern name (`t & Int64 => t`).

The `__` locals are not items, so `targets_compare`'s `__`-item check does not see them. A
reviewer sees them on every line.

### 4. One lookup, its subterms computed once, shared by the group (A2 item 8)

```rust
// today: four helpers over (selected: &String, found_selected: Option<&String>), each
// computing is_none() and the class again; side_nodes and top_nodes identical but for
// their three known nodes
fn side(selected: &String, found_selected: Option<&String>) -> String { let s1113 = found_selected.is_none(); … }
fn side_nodes(…) { let s741 = const {…}; let s1113 = …; let s1133 = …; let s1130 = …; … }
fn top_nodes(…)  { /* the same seven lines */ }
// wanted
struct Who<'a> { user_id: &'a str, user: Option<&'a str> }  // const fn shown, const fn class, fn view
fn tree([start, label, end]: [Node; 3], w: Who<'_>) -> VecList<Node>
```

The lookup is already shared: `self.pre.shared` feeds `lookup_names` and gives
`found_selected`. The next step:

- Walk `cx.terms[t].children()` from each slot of the dirty group (`side_stale`). Collect
  the non-`Const`, non-`Port` terms that two or more of its slots reach (`is_none`, the
  class, the text node, the opening node).
- Bind each one with a `let` in the group's block in `settle` and in `new`, named per
  item 3, and pass it to the slot helpers as a parameter.
- Two helpers whose bodies then differ only in `const` operands are one `fn` with those as
  parameters. `dedup_fns` already merges identical bodies; this is the next step of it.
- Parameters are `&str` and `Option<&str>`, not `&String` and `Option<&String>` (clippy
  `ptr_arg`, 2 hits): write `db.get(k).map(String::as_str)` at the lookup.

### 5. Hygiene a reviewer would point at in `page`

- `let _ = ::core::fmt::Write::write_fmt(out, format_args!("…", …));` should be
  `let _ = write!(out, "…", …);`. Add `use std::fmt::Write as _;` to the `SHORT_PATHS`
  import table, as is done for `Cow` and `HashMap`.
- The escape table is written out at each of its four uses:
  `CharMap(x, &[('&', "&amp;"), …])`. Name it once as `const HTML_ESCAPES: &[(char, &str)]`
  plus `const fn esc(s) -> CharMap`, named after the program's `esc` (A2 item 9). This is
  free at run time, since the slice is promoted either way.
- `for __x in __coll.iter()` should be `for x in coll` (clippy `explicit_iter_loop`).
- On a duplicate id, `__m.clear(); break;` keeps the half-built map's allocation for as long
  as the struct lives. `return HashMap::new()` frees it. This is memory, not time.
- `html_into` reserves `37 + side.len() + …`. The 37 is right and is worked out when
  compiling, but it is a bare number. Name it, or at least add a doc comment saying it is
  the length of the known text.
- The data types' fields come out alphabetically (`Open { attrs, kind }`). Write them in the
  program's order (`kind`, `attrs`).

### 6. The door's test and the narrowing in one `match` (A2 item 6)

```rust
// today
if !condition0(inputs.n) { return Err(Self::VALUE_NOT_INT8); }
let n = inputs.n; let value: i8 = n as i8;
if !condition5(v) { return Err(Self::SMALL_NOT_INT8); }  if v <= 0 { return Err(Self::N_NOT_POSITIVE); }
// wanted
let Some(n) = int8(inputs.n) else { return Err(Self::VALUE_NOT_INT8) };
match n { 1..=127 => Ok(n as i8), -128..=0 => Err(S::N_NOT_POSITIVE), _ => Err(S::SMALL_NOT_INT8) }
```

This has no run-time cost: both compile to the same comparisons. How:

- In the `ge.checks` loop, a check that is a range test on one port, where a slot is that
  port's narrowing cast to the same range, becomes the template that returns `Option<i8>`.
  The slot then reads the bound value.
- Several range checks on one port become one `match`. For each refusal, its arm is the
  interval where its check fails and every earlier check passes, computed with
  `graph_compiler::facts::sized_iv` and printed with `range_pattern`. The order of the
  checks stays as it is today, so `n < -128` still gives `SMALL_NOT_INT8`.

### 7. Named constants through what a field was given (rest of A2 item 2)

```rust
// today (monitor): LIMIT is named; these are not
(sensor_count - 12.0) * 0.000_807_355_957_031_25       (sensor_volts_amount - 0.2) / 0.03
// wanted
(count - CALIBRATION_0_OFFSET) * CALIBRATION_0_GAIN_VOLTS_PER_COUNT
(volts - SENSOR_ZERO_AMOUNT) / SENSITIVITY_AMOUNT
```

Why they are missing:

- `Ev::name_operands` (`book/eval.rs`) names an operand only when the path's head is a
  program definition (`global`).
- `cal.offset` is read inside `channel`, where `cal` is a field. The units' `b.amount` is
  read inside `Quantity.sub`'s `match [left, right] { [a & Quantity, b & Quantity] => … }`,
  where `b` is a match binding and `left`/`right` are `Piece::Given` fields made by
  `left_right` in `opfields.rs`.

What to record, and where:

1. **Put the name on the struct value where the program names it.**
   - In `Ev::lookup_up`, arm `Frame::File | Frame::Scope(_)`: when the found value is
     `V::Struct(rc)`, record `cx.value_names[Rc::as_ptr(&rc)] = name`. (An `OnceCell<Rc<str>>`
     field on `StructV` would do the same job.)
   - When `K::Index` with a written number reads a member of a named list, record
     `calibration_0`.
   - When `K::Field` reads a struct member of a named struct, record `base.field`.
2. **In `name_operands`' `path()`, for `K::Name(n)` that is not global:** look the name up
   with `self.lookup(n, env)`. If the result is a struct with a recorded name, use that name
   as the head. So `b.amount` becomes `sensor_zero.amount`, `SENSOR_ZERO_AMOUNT`, and
   `cal.gain * volts_per_count` becomes `calibration_0.gain volts_per_count`,
   `CALIBRATION_0_GAIN_VOLTS_PER_COUNT`.
3. **The risk:** `b & Quantity` in the match pattern may make a *new* `StructV`, a meet with
   more pieces, and lose the pointer. If so, `meet` carries the name across when exactly one
   side has one, and the result has the same fields' values. Check that first with the
   sensor program. It is the only part of this item whose effort I could not size from
   reading.
4. Codegen does not change: `named_operands` already turns the recorded path into
   `UPPER_SNAKE`, makes the name unique, writes the doc comment, and declares the `const`
   once per module.

### 8. Copy outputs kept as one `…Outputs` value (A2 item 10)

```rust
// today (acc)
grown: i128, total: i64, big: bool,             // and `kept_total as i128 + step as i128` in new and in settle
// wanted
out: AccOutputs,  const fn outputs(total: i64, step: i32) -> AccOutputs { … }   to_outputs: self.g.out
```

This has no run-time cost. A reviewer would mostly notice the arithmetic written twice, in
`new` and in `settle`. How:

- In `graph_pass`, when every output's repr satisfies `Self::is_copy`, declare one
  `out: XOutputs` field instead of the per-output fields.
- Keep `next: XOutputs` too where the setters reduce at the door (`scale`).
- Write the slot expressions once, in `const fn outputs(…)`, called from `new` and
  `settle`.
- The `…_changed` comparisons stay field by field (by bits for floats).
- `to_outputs` becomes `self.g.out`.

### 9. Small things (each a line or two in the emitter)

- **Type annotations on `let`** where the right-hand side already says the type:
  `let value: i8 = n as i8;`, `let sensor_count: f64 = sensor_count(&samples);`,
  `let __v: graph_std::VecList<Node> = side_nodes(…)`. Rust needs one only for
  `into`/`collect`/`Default::default()`.
- **The program's literal** in the last arm of `clamped`: `_ => -128`, not `_ => i8::MIN`.
  The other arms already use the program's numbers.
- **`u32 → f64` in a non-`const` fn**: write `f64::from(sum)`, not `sum as f64` (clippy
  `cast_lossless`, in `monitor`'s `sensor_count`).
- **Docs:** a blank `///` between the summary line and `/// # Errors`.
- **The events choice:** `match (high, alarm) { (true, false) => …, (false, true) => …, _ => … }`
  in place of `if alarm && !kept_alarm { … } else if !alarm && kept_alarm { … } else { … }`
  (A2 item 11). Either way is fine. `targets_compare` expects the `if` form today, so this is
  the owner's call.
- **Precedence:** `self.stale || self.carry && self.total != self.kept_total` is correct, but
  it reads better with parentheses or through `carry_differs()`, as in `monitor`.

### Not worth doing

- `#[must_use]` on getters (84 `must_use_candidate`), bit flags in place of the `…_changed`
  bools (`struct_excessive_bools`), `mul_add` (it changes the bits), `i8::try_from` (not
  `const`), `#[inline]`.

## 4. Final verdict, per program

The question each verdict answers: would a skilled Rust reviewer accept the generated code
as hand-written, and what would they still flag?

- **pace: yes.** It is the target, apart from field order. There is nothing to flag.
- **step_run: yes.** It has plain types, an `enum` for the choice, associated `const`s,
  delegating `const fn` `match`es, and a struct that reduces its input at the door. A
  nursery user would suggest `Self::Inc` in `impl Step`. A reader might merge
  `let step = inputs.step; let out: i64 = step.result();` into one line.
- **scale_counter: yes, with nits.** `acc` writes `kept_total as i128 + step as i128` both in
  `new` and in `settle`, which a reviewer would want as one `fn` (item 8). `Some(__t) => __t`
  stands out (item 3). `a || b && c` could use parentheses. The work done is minimal.
- **clamp: yes, with nits.** The refusal constants, the `# Errors` docs, the range patterns,
  `wrapping_rem` and its compile-time assertion all read as careful hand-written code. A
  reviewer would rename `condition0`/`condition5` (items 3 and 6). They would ask for
  `NonZeroI32` only if they were thinking about the branch (item 1). They would notice
  `i8::MIN` beside the `-128..=127` it came from.
- **monitor: yes, with a remark.** The mean is reduced at the door, the event lists are
  built when compiling, the format arguments are inline, and the module imports by name.
  The remark: `LIMIT` is named, but `12.0`, `0.2` and `0.03` are bare numbers, and the
  inconsistency is what draws the eye (item 7). They might also suggest grouping the seven
  `…_changed` bools, as the target's `Changed` does. That is taste.
- **page: no.** The *design* would pass: a `HashMap` only for the ids, one lookup shared,
  `Cow` texts borrowed when known, `const` nodes, `write!` into one buffer, reaching only
  the groups an input reaches. The *text* would not pass. `s1110`, `each93_into(p0, c0)`,
  `s1113`/`s1114`/`s741`, the `__v`/`__reaches1`/`__it`/`__m` locals, four near-copied
  render functions, `&String` parameters, `write_fmt(format_args!(…))`, and the escape
  table written out four times all say the code was generated. Items 3, 4 and 5 fix all of
  that without changing what it does. Item 2 is the one run-time difference left.

## A2 items: status after this round

| A2 item | status |
| --- | --- |
| 1 module per struct | done |
| 2 named consts from program paths | partly done: `LIMIT`; the rest needs names recorded on given struct values (item 7) |
| 3 names from the program | partly done: outputs, `found_selected`, `capacity`, `CLASS_*`; open for given fields, templates, locals (item 3) |
| 4 view getters take `self` | done |
| 5 no one-line helpers | done (and the `pace` and `step_run` targets now follow the generator) |
| 6 door and narrowing in one `match` | open (item 6) |
| 7 `NonZero` | open (item 1) |
| 8 shared lookup and subterms | the lookup is shared; its subterms and the duplicated helpers are open (item 4) |
| 9 known values named or whole, no `<T>::` | partly done: `Events::new()`, `CLASS_*`; the escape table and repeated nodes are open (item 5) |
| 10 one `…Outputs` value | open (item 8) |
| 11 expression hygiene | done, apart from the pair `match` (owner's call) and the small things in item 9 |
| 12 docs that match the code | done (one blank `///` left, item 9) |
| 13 derives | done |
| 14 settle granularity in `page` | open (item 2) |
| new: relative `extern` paths | bug, decided (section 1b) |
| new: prelude names under the glob | decided (section 1a) |
| new: `graph!` in a function body | decided: module level only; say so in §12 (section 1c) |
