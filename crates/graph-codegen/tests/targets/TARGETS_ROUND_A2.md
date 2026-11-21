# Targets, round A2: a fresh review of the generator's output, and of the targets

The standard: "pay for what you use, what a person writing rust would write ... really nice
code where dyn and enums used exactly when a coder would need to write them, const used
extensively, ideally in const context whenever const is used".

How this round was done. All six programs were generated fresh
(`cargo run -p cargo-graph --example pretty`, outputs in `jobs/8d19ff31/tmp/roundA2/*.rs`)
and read side by side with the targets. Both were also run through clippy with `pedantic`
and `nursery`. The generated code went into a scratch crate with the real graph-std and
graph-runtime, first as generated and then with its `#[allow(…)]` lines removed, to see
what the allows hide. The targets went into a second scratch crate the same way. Toolchain:
`rustc 1.102.0-nightly`. Everything in the targets builds on stable. The only new things
used are graph-std's `text::CharMap` (now included by `support.rs`) and the fact that
`PoolVec::as_slice` is now a `const fn`.

## Ratios

`cargo test -p cargo-graph --test targets_compare` (generated / target, lines of code).
Ceilings not touched.

| program | generated | target before | target now | ratio before | ratio now | ceiling |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| pace | 91 | 80 | 85 | 1.14 | 1.07 | 1.14 |
| step_run | 109 | 115 | 123 | 0.95 | 0.89 | 0.95 |
| monitor | 335 | 280 | 285 | 1.20 | 1.18 | 1.20 |
| page | 494 | 322 | 315 | 1.53 | **1.57** | 1.54 |
| scale_counter | 231 | 197 | 183 | 1.17 | **1.26** | 1.18 |
| clamp | 337 | 281 | 289 | 1.20 | 1.17 | 1.20 |

**Two of the six now fail their ceiling: `page` and `scale_counter`.** The generator did not
get worse. Those two targets got shorter for real reasons. In `page`, the hand-written
`Esc` gave way to graph-std's `CharMap`, which the generator already uses. In
`scale_counter`, the outputs are now kept as one `…Outputs` value. To pass as things stand,
the ceilings would need to be 1.57 and 1.27. That call is the generator owner's: I did not
edit the ceilings. The other targets got longer, mostly from the module per struct and the
`# Errors` docs, so their ratios fell. Every target still compiles, and all 28 scenarios pass
(`cargo test -p graph-codegen --test targets`).

## Item 12 decided: a private module per struct, named by the program, re-exported

The question: how should the items a macro writes for itself avoid colliding with the crate
it expands in?

- **Today:** a `const _: () = { use …; #[allow(unused, non_snake_case, clippy::all)] impl … };`
  wrapper, plus `__`-prefixed associated helpers (`Self::__speed_amount`) and `s1110`-style
  locals.
- **Wanted:** what a person writes for a component, which is a module:

```rust
pub use pace::{Pace, PaceInputs, PaceOutputs, PaceSettled};

mod pace {
    use super::*;
    use core::convert::Infallible;

    pub struct Pace { … }
    …
    const fn speed_amount(distance_amount: f64, taken_amount: f64) -> f64 { … }  // plain name
    impl Pace { … }
    graph_runtime::impl_graph!(Pace, …);
}
```

Why this and not the alternatives:

- **`const _ = { … }`** is a trick from derive macros (serde) for hiding `use` lines and
  `extern crate`. Nobody writes it by hand. It also cannot hold named items that a user
  reaches: a `const` inside it is invisible outside. That is why helpers end up as `__`
  associated items on the public type, where rustdoc shows them if they are ever `pub`.
- **Associated private items** (`Self::speed_amount`) can collide with the type's own public
  API. `Acc::total()` is a kept-field getter, and a helper for the output `total` would want
  the same name, which is why the generator prefixes `__`. They also have nowhere to put
  things that are not one type's: a `macro_rules!` (`copy_store!`), a table, a `Display`
  wrapper.
- **A module** gives every helper a plain name. A local item shadows whatever `use super::*`
  brings in, so a user's `fn mean` or `const LIMIT` is no conflict. Nothing leaks out, and the
  public surface stays flat because the types are re-exported. It is how a person splits a
  file per component. The `clamp` target already did this (`door`, `room`, `both`, `clamped`);
  now every target does, with the program's names.

The rules, as the targets apply them (README, "Where the items go"):

1. The program's data types (`Inc`, `Dbl`, `Step`, `Event`, `Window`, `WINDOW_LEN`, `Node`,
   `Attr` …) are public, at the invocation, under the program's names.
2. Each exported struct gets a private `mod <program name>` (`pace`, `run`, `monitor`,
   `page`, `scale`, `acc`, `clamp`, `room`, `s`, `clamped`). It holds the struct, its view,
   inputs and outputs, its helpers and its known constants, and it is re-exported with
   `pub use <name>::{X, XInputs, XOutputs, XSettled};`.
3. A data type whose impls need a macro or helpers gets a module too (`mod step` holds
   `copy_store!`; at the invocation the macro would shadow a user's macro of that name).
4. A user reaches associated items through the re-exported type (`Clamp::VALUE_NOT_INT8`,
   `Inc::KIND`), never through a module path.
5. With the smells gone (items 4, 5 and 11 below), no `#[allow]` is needed at all. Most clippy lints also skip
   another crate's macro expansions.

Two caveats. If `graph!` is written inside a function body, `use super::*` sees the
enclosing module, not the function's local items. A program can only refer to its own items
and to paths, so this matters only for user types it names, and those must be module-level
already. Second, in the test crate each target file is itself a module, so clippy reports
`module_inception` (`pace::pace`) and the `pub use` looks unused, hence one
`#![allow(unused_imports)]` per target file.

## Per program: what changed in the target and why

Changes common to all six:

- **Module per struct, re-exported.** See above.
- **The view's getters take `self` and borrowed outputs return `&'a`**
  (`impl<'a> PageSettled<'a> { pub const fn html(self) -> &'a str }`). The view is `Copy`
  (one reference), so taking `&self` is passing a pointer to a pointer. It also tied a
  returned `&str` to the temporary view, so `let top = page.settle().top();` did not compile
  (E0716). I checked this against the generated `page` in the scratch crate. The new
  `page` scenario `an_output_outlives_the_view` covers it.
- **`Self`** in `new`'s signature and literal.

Per program:

- **pace**: the module. Otherwise unchanged. The generated code is this program apart from
  the wrapper, the `__speed_amount` associated helper and the getters' `&self`.
- **step_run**:
  - `Default` on `Inc` and `Dbl`, as the generator writes. The rule is now one rule: derive
    `Default` exactly when the value of all defaults is in the set. For a plain data type
    that means whenever every field has a default; for `…Inputs` it means when the default
    inputs pass the door.
  - The `Store` impls and their macro moved into `mod step`; `Run` moved into `mod run`.
- **monitor**:
  - `WINDOW_LEN` and `EVENTS_LEN` are `pub`, as the generator writes. A user needs the
    capacity of a type that is part of the API.
  - `Event` derives `Default`. `EventLook` derives `Eq, Hash` (both `&str`); clippy flagged it
    in both the target and the generated code.
  - `mean` is `f64::from(xs.iter().copied().map(u32::from).sum::<u32>()) / xs.len() as f64`,
    with no lossy-looking `as` except the length.
  - `CAL_GAIN_VOLTS_PER_COUNT` is written `0.000_807_355_957_031_25`.
  - `high` reads `smooth > LIMIT`, the program's order.
  - The stores and the `Store` impl use `Self`.
  - Re-examined, and why not: `PoolVec::as_slice` is now a `const fn`, so `mean` *could* be
    `const` with a `while` loop. But both of its callers, `new` and `set_samples`, drop a
    `PoolVec` (its `Drop` is not `const`), so no `const` could ever reach it. A `const fn` that
    nothing can call in a `const` is not worth the loop. The README's claim that "as_slice is
    not const" was out of date and is corrected. `smooth`'s `a + (b - a) * 0.25` stays as
    written, not as `mul_add` (clippy nursery suggests it), because `mul_add` rounds once
    and would change the bits.
- **page**:
  - `esc` is graph-std's `CharMap` over a `const HTML_ESCAPES: &[(char, &str)]` table, in
    place of a hand-written `Esc` wrapper. The generator already uses `CharMap`, and a person
    with that library would too. The scenario that checks node lists against the texts now
    escapes with the four `replace`s written out, an independent check.
    `support.rs` includes graph-std's `text.rs` for this.
  - `PageInputs` and `PageOutputs` derive `Eq, Hash`, as the generator does. `Attr`, `Open`,
    `Text` and `Close` derive `Default`.
  - `Who<'_>` is spelled out in the helper signatures (rust_2018_idioms).
- **scale_counter**:
  - Every output is `Copy`, so each struct keeps its outputs as one `…Outputs` value.
  - `scale` keeps `next` and `out`, two `ScaleOutputs`. Each setter writes one field of
    `next`, and `settle` is `self.out = self.next` after the bit comparisons.
  - `acc` keeps `kept_total`, `carry` and `out: AccOutputs`, worked out by one
    `const fn outputs(total, step) -> AccOutputs`. Before, the arithmetic was duplicated
    between `new` and `settle`.
  - `to_outputs` is a copy of `out`.
  - This also fixes clippy's `misnamed_getters`: `AccSettled::total()` used to return a field
    named `next_total` beside a field named `total`.
- **clamp**:
  - The four structs are `Clamp`, `Room`, `S` and `Clamped`, the program's names. The
    generator already writes `Clamped`; the target had `clamped::Clamp`.
  - Each is in its own `mod clamp`, `mod room`, `mod s` and `mod clamped`.
  - The refusals are associated consts (`Clamp::VALUE_NOT_INT8`, `Room::LEFT_EMPTY`,
    `S::N_NOT_POSITIVE`), as the generator writes. That is better than a module-level const:
    a user reaches it through the type they already have.
  - Every fallible `new` and setter has an `# Errors` section linking the constants it
    returns (clippy pedantic `missing_errors_doc`).

Considered and left alone:

- **The `n as i8` in a range arm.** Clippy's `cast_possible_truncation` cannot see the arm,
  and `i8::try_from` is not `const`. The cast is correct by construction.
- **The `…Changed` bools** (`struct_excessive_bools`): bit flags would be less readable.
- **`#[must_use]` on every getter** (`must_use_candidate`, 84 hits): a person puts it on
  constructors and on `to_outputs`, not on every accessor.
- **`Copy` on the running structs:** copying a state machine and then setting the copy is a
  bug that `Copy` would hide.
- **`#[inline]`:** still none. Since rustc 1.75, functions as small as the getters are
  inlinable across crates on their own, and `settle` is not small.

## What the generator should change, ranked

Each item gives the generated snippet and the wanted one. Items 1–3 are the still-open
items of A1 (1, 12, 8, 9), with how to get the information they need.

### 1. Where items go (A1 item 12): a private module, not `const _ = { … }`

```rust
// today
const _: () = {
    use ::core::convert::Infallible;
    use ::core::result::Result;                 // a prelude item, imported
    #[allow(unused, non_snake_case, clippy::all)]
    impl Clamp { … const fn __value(n: i32) -> i8 { (n as i8) } … }
};
#[doc(hidden)] #[allow(non_snake_case)] pub mod __graph_notes { /// … pub struct Notes; }
// wanted
pub use clamp::{Clamp, ClampInputs, ClampOutputs, ClampSettled};
mod clamp {
    use super::*;
    use core::convert::Infallible;
    … const fn int8(n: i32) -> Option<i8> { … } …
}
```

How:

- In codegen, the per-struct `quote!` that now builds the `const _` block builds
  `mod #snake { use super::*; … }` instead, plus a `pub use`. The module name is the program
  name the struct was exported under (`ge.name`, the same string `Clamped` comes from).
- Inside, helpers lose their `__` prefix and become free items, because module scope makes
  the prefix pointless. Collisions inside one module are between generated names only, and
  `fresh` in `lib.rs` already resolves those.
- Drop all the `#[allow]`s once items 4, 5 and 11 remove what they hide. Those are 34 rustc
  `unused_parens`, `ptr_arg`, `needless_borrow` and `misnamed_getters`, and the
  `non_snake_case` on data structs, which have no such names.
- `__graph_notes` is diagnostics. It should not be a `pub` item of the user's crate: leave
  it out of the output, or put it behind the flag `book_expand_with` already takes.

### 2. Named constants from program paths (A1 item 1)

```rust
// today (monitor)
const fn __sensor_volts_amount(sensor_count: f64) -> f64 { ((sensor_count - 12f64) * 0.00080735595703125f64) }
const fn __next_last(v: f64) -> f64 { ((v - 0.2f64) / 0.03f64) }
const fn __next_alarm(next_avg: f64) -> bool { (80f64 < next_avg) }
// wanted
/// `cal.offset`
const CAL_OFFSET: f64 = 12.0;
/// `cal.gain * volts_per_count`
const CAL_GAIN_VOLTS_PER_COUNT: f64 = 0.000_807_355_957_031_25;
const SENSOR_ZERO: f64 = 0.2;
const SENSITIVITY: f64 = 0.03;
const LIMIT: f64 = 80.0;
let volts = (count - CAL_OFFSET) * CAL_GAIN_VOLTS_PER_COUNT;
```

The rule: a known value reached through a name becomes a `const` of that name. A literal the
program writes (`0.25`, `2.0`, `5`) stays a literal.

How the lowering can carry the name. The name is lost because a known value is a
`Term::Const(Value)`. It is made by `Cx::const_term` deep inside `Ev::arith` (`ops.rs`,
`as_kind`) and `term_of` (`sets.rs`), and it is interned, so one `0.2` term serves every
`0.2` in the program. The name cannot go on the term. It goes on the **use site**:

1. Add to `Cx` a side table `operand_names: HashMap<(TermId, u8), Rc<str>>`, meaning that
   operand *i* of term *t* was written as this name.
2. In `Ev::eval_inner`, arm `K::Binary` (`eval.rs`), the AST of both operands is at hand
   (`left`, `right`). After `self.arith(…)` or `self.compare(…)` returns `V::Res(t, _)`,
   look at `cx.terms[t]`, which is `Term::Prim(op, [x, y])`. For each operand that is a
   `Term::Const` and whose AST is a name path, record `operand_names[(t, i)]`:
   - `K::Name` gives `sensor_zero`;
   - a `K::Field` chain gives `cal.offset`, and `K::Index` with a number gives
     `calibration_0`;
   - a `K::Binary` whose result was itself a known `V::Val` gives the leaf names joined in
     order (`cal.gain * volts_per_count` becomes `CAL_GAIN_VOLTS_PER_COUNT`).

   Keep the span as well, for the doc comment, which quotes the source text.
3. In codegen, when writing operand *i* of term *t* that is a `Term::Const` with a recorded
   name, write the name. Register `const NAME: ty = lit;` once, in the struct's module,
   deduplicated by name. If one name meets two values (a second `cal`), append the index.
   Write the literal in Rust's spelling for its type: `12.0`, not `12f64`; digit groups
   past six digits.

Interning makes `Prim(Sub, [count, 12.0])` one term wherever it occurs, so the first name
wins. That is harmless: the same operation on the same constant.

### 3. Slot and helper names from the program (rest of A1 item 12)

```rust
// today (page)
s1110: HashMap<String, String>,         // the users map
let s1113: bool = found_selected.is_none();
let s1114: &'static str = (if s1113 { "user missing" } else { "user" });
fn __each93_into(__out: &mut String, p0: &(String, String), c0: &HashMap<…>)
const __KNOWN_0: &[Attr] = …;   const __KNOWN_1 …;   const __KNOWN_2 …;
// wanted
db: HashMap<String, String>,
let class = w.class();
fn comment_into(out: &mut String, (author, words): &(String, String), db: &HashMap<…>)
const CLASS_USER_MISSING: &[Attr] = …;  const CLASS_USER …;  const CLASS_PROFILE …;
```

How:

- Slot names are made at `lib.rs:2349`, `fresh(format!("s{t}"))`. Only outputs get program
  names today. The lowering should fill `ge.term_names: HashMap<TermId, String>` in
  `Ev::get_field`: whenever a field read gives `V::Res(t, _)`, do
  `term_names.entry(t).or_insert(field)`. The first field a value is reached through names
  it: `db`, `user`, `shown`, `class`, `view`.
- Codegen then does `fresh(term_names.get(t).unwrap_or(format!("s{t}")))`.
- A `Template`'s helper takes the name of the struct it instantiates (`comment`), plus
  `_into`.
- A known list (`book.rs:594`, `__KNOWN_{n}`) takes a name from its content when that is
  short: its members' text fields, joined and upper-cased with non-alphanumerics as `_`
  (`[{ name: "class", value: "user missing" }]` becomes `CLASS_USER_MISSING`). When the text
  is long or absent, the fallback is `KNOWN_{n}`.

### 4. The view's getters take `self` and return `&'a` (new)

```rust
// today
impl<'a> PageSettled<'a> { pub const fn html(&self) -> &str { self.g.html.as_str() } }
impl<'a> PaceSettled<'a> { pub const fn speed_amount(&self) -> f64 { … } }   // 'a unused: needless_lifetimes ×10
// wanted
impl<'a> PageSettled<'a> { pub const fn html(self) -> &'a str { self.g.html.as_str() } }
impl PaceSettled<'_> { pub const fn speed_amount(self) -> f64 { … } }
```

This is an API bug, not style: today `let top = page.settle().top();` fails with E0716.
Write `impl<'a>` only when a getter returns a borrow. `to_outputs(self)` as well.

### 5. No one-line helpers; a helper only for work worth a name

```rust
// today
const fn __out(step: Step) -> i64 { step.result() }
const fn __double(a: f64) -> f64 { (a * 2f64) }
const fn __big(next_total: i64) -> bool { (5i64 < next_total) }
const fn __condition2(p0: i32) -> bool { (p0 != 0i32) }
pub const fn set_step(&mut self, v: Step) { let step = v; self.next_out = Self::__out(step); }
// wanted
pub const fn set_step(&mut self, v: Step) { self.next_out = v.result(); }
pub const fn set_a(&mut self, v: f64) { self.next.double = v * 2.0; }
```

- Inline a slot's expression wherever it is one operation or one call.
- Keep a `const fn` when it is a `match` or several operations used in more than one place
  (`int8`, `left`, `outputs`, `floats`).
- Drop the `let n = v;` rebinding in setters.

### 6. The door's test and the narrowing in one `match` (rest of A1 item 7)

```rust
// today
const fn __condition0(p0: i32) -> bool { matches!(p0, -128..=127) }
if !__condition0(inputs.n) { return Err(Self::VALUE_NOT_INT8); }
let value: i8 = Self::__value(n);         // (n as i8)
if !__condition0(inputs.n) { return Err(Self::SMALL_NOT_INT8); }   // S: two tests
if !__condition6(inputs.n) { return Err(Self::N_NOT_POSITIVE); }
// wanted
let Some(n) = int8(inputs.n) else { return Err(Self::VALUE_NOT_INT8) };   // int8: match → Some(n as i8)
match n { 1..=127 => Ok(n as i8), -128..=0 => Err(S::N_NOT_POSITIVE), _ => Err(S::SMALL_NOT_INT8) }
```

When a door test is a range and the kept type is its narrowing, the test returns the
narrowed value (`Option<i8>`). Several range tests on one port merge into one `match` of
disjoint ranges. Both sets are known to the facts layer, so the arms can be computed.

### 7. An input proven non-zero is a `NonZero…` (A1 item 8)

```rust
// today
h: i32,   if !__condition2(inputs.h) { return Err(Self::LEFT_EMPTY) }   …  (w).wrapping_rem(h)
// wanted
h: NonZeroI32,   let Some(h) = NonZeroI32::new(inputs.h) else { return Err(Self::LEFT_EMPTY) };
w.wrapping_rem(h.get())
```

How: when the generator picks a port's Rust type, look at the struct's door conditions. If
one of them is exactly `Prim(Ne, [Port(p), Const(0)])`, or the facts layer's range for the
port excludes 0 and nothing else, the port is `NonZeroI32`/`NonZeroU…`:

- the door is `NonZero…::new(v)` in a `let … else`;
- every read of the port is `.get()`;
- the setter compares `.get()`s.

This is the same decision as `Int8 & n` kept as `i8`, so it belongs in the same place as the
port narrowing.

### 8. A lookup computed once, shared by the group (A1 item 9)

```rust
// today: four helpers, each taking (selected: &String, found_selected: Option<&String>),
// each recomputing is_none() and the class, and __side_nodes/__top_nodes each building the
// same three span nodes
fn __side(selected: &String, found_selected: Option<&String>) -> String { let s1113 = found_selected.is_none(); … }
// wanted
struct Who<'a> { user_id: &'a str, user: Option<&'a str> }   // const fn shown(self), const fn class(self)
fn view(self) -> [Node; 3]                                    // the component's `view`, once
```

How: the four slots of the `side_stale` group share subterms: the lookup, `is_none`, the
class and the text node. Today codegen gives each slot its own helper over the ports and
duplicates the shared subterms into each. Instead:

- compute the subterms that two or more slots of one dirty group read once, in the group's
  block in `settle` (and in `new`), and pass them to the slot helpers as parameters;
- a shared subterm that is a program struct's field (`UserProfile.view`) becomes one value,
  named by item 3 (`view`);
- parameters are `&str`, not `&String` (clippy `ptr_arg`, now hidden by the allow).

### 9. Known values: named when used twice; chosen whole; no `<T>::` paths (rest of A1 item 2)

```rust
// today, in both __side_nodes and __top_nodes
let s741: Node = const { Node::Close(Close { kind: Cow::Borrowed("span") }) };
… const { Node::Open(Open { attrs: <graph_std::VecList<Attr>>::from_static(__KNOWN_0), … }) }
const { <Events>::new() }
::graph_std::text::CharMap(x, &[('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;")])   // ×4
// wanted
const SPAN_CLOSE: Node = close("span");   // one item, used by both
VecList::from_static(CLASS_USER)          // a type path, as a person writes it
Events::new()
const HTML_ESCAPES: &[(char, &str)] = &[…];   esc(x)   // the program's `esc`, named once
```

- An inline `const { … }` is right when the value occurs at exactly one site and has no
  program name.
- When the same known value occurs at two or more sites (across helpers too), it becomes a
  named item. The name comes from item 3, or from the node's kind and class for known nodes
  (`SPAN_USER`, `SPAN_CLOSE`).
- A known argument table is a `const` named for the program definition it comes from
  (`esc`).
- Note: `targets_compare.rs` asks for `const { <Events>::new() }` literally. If the
  generator moves to `Events::new()`, that expected string changes with it.

### 10. Copy outputs kept as one `…Outputs` value (new)

```rust
// today (acc): grown, next_total, big as three fields; the arithmetic written in new and again in settle;
// to_outputs builds the struct field by field
// wanted
out: AccOutputs,
const fn outputs(total: i64, step: i32) -> AccOutputs { … }
pub const fn to_outputs(self) -> AccOutputs { self.g.out }
```

When every output of a struct is `Copy`:

- the struct keeps one `…Outputs` (and a `next: …Outputs` where the setters reduce at the
  door);
- one `const fn` works them all out;
- `settle` compares field by field (by bits for floats; a derived `PartialEq` is not
  `const`);
- `to_outputs` is a copy.

### 11. Expression hygiene (what the `#[allow]`s hide)

- **Parentheses.** No redundant parentheses: `(n as i8)`, `(w).wrapping_rem(h)`,
  `(a * 2f64)`, `(if … { … } else { … })` as a statement. There are 38 `unused_parens`
  under the allow.
- **Borrows.** No needless borrows: `(&s1114)` in format arguments, `get((&(p0).0))`,
  `((&self.comments)).as_slice()`.
- **Program order and literals.** The program's operand order and literals: `next_total > 5`,
  not `5i64 < next_total`; `-128`, not `i8::MIN`, where the program wrote `-128`.
- **Imports.** No imports of prelude items (`use ::core::result::Result;`,
  `use ::core::option::Option;`).
- **Format arguments.** Inline them where they are plain identifiers:
  `"pressure {next_avg:.1} kPa …"`.
- **Choices.** A choice on two Bools is a `match` on the pair:
  `match (high, alarm) { (true, false) => …, (false, true) => BACK_BELOW, _ => NO_EVENTS }`,
  not `if a && !b { … } else { (if !a && b { … } else { … }) }`.
- **Literal field order.** Struct literals list fields in declaration order: the generated
  `Pace { speed_amount, speed_amount_changed: false, stale: false, distance_amount, … }`
  reads as a different struct.
- **`Self`** in `new`'s signature and literal.

### 12. Docs that match the code

- `settled()` says "The last successful settle, if the struct has not trapped since." on
  every struct. All six return the view itself and cannot trap. Write "The outputs of the
  last settle." where `impl_graph!` says `view`.
- A fallible `new` or setter gets `/// # Errors` naming its constants
  (`[`Self::VALUE_NOT_INT8`] when n is not an Int8; the struct keeps the old n.`).

### 13. Derives (small)

- `EventLook` gets `Eq, Hash` (all `&str`).
- Drop `#[allow(non_snake_case)]` on data structs.
- `Default` on data types is right (the targets now agree), by the rule "the value of all
  defaults is in the set".

### 14. Lower priority: settle granularity in `page`

The generated `settle` rebuilds and compares all four outputs of the selected-user group
(`top`, `side`, `top_nodes`, `side_nodes`), each with its own `…_changed` flag. The target
builds `top`, compares it, and rebuilds the other three only if it changed, with one
`who_changed` flag. That relies on the four being functions of the same `(class, shown)`
and on escaping being injective, a proof the generator does not have.

A general, exact and cheaper test the generator could use: keep what the group read last
time (the class and the shown name, both small) and compare that before rendering anything.
This is worth doing only after items 3 and 8.

## A1 items, status after this round

| A1 item | status |
| --- | --- |
| 1 named consts from program paths | open: item 2 above, with the use-site name table |
| 2 known values hoisted | done for whole values; open for repeated and partly known ones (item 9) |
| 3 refusals as named consts | done (associated consts, now also in the targets) |
| 4 compile-time assertions | done |
| 5 per-alternative consts, delegating `match` | done; only the `__out` wrapper is left (item 5) |
| 6 pool size alias and const | done |
| 7 range patterns | done for tests and `match`; open: door and narrowing in one `match` (item 6) |
| 8 `NonZero` | open: item 7 |
| 9 one `Option<&T>`, `Who` | open: item 8 |
| 10 derives | done |
| 11 `#[must_use]` | done |
| 12 wrapper and `__` names | decided: item 1 (module) and item 3 (names) |
