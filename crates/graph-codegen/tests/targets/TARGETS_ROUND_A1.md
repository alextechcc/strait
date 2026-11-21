# Targets, round A1: const context, enums, plain Rust

The standard: "pay for what you use, what a person writing rust would write ... really nice
code where dyn and enums used exactly when a coder would need to write them, const used
extensively, ideally in const context whenever const is used". Not "implement the language
behaviour".

The six targets were re-read against their programs with that standard. They were already
close on ownership, `dyn` (none), maps (one, keyed at run time) and `const fn`. What was
missing was **const context**: known values were often `const fn` *calls at run time with
known arguments* (a `Node` built per settle from literals, an event list built per crossing
from literals, a `Mismatch::at(1, 0)` written at each refusal), and proofs the code relies on
were in comments, not checked by Rust. That is what this round fixes, plus range patterns,
narrow types, derives, and program names.

Toolchain: `rustc 1.102.0-nightly`; nothing here needs more than stable (float arithmetic in
`const fn`, `f64::to_bits` in `const`, `NonZeroI32::new` in `const`, inline `const {}`,
`let … else` in `const fn`, half-open range patterns are all stable).

Ratios after this round (generated / target, `cargo test -p cargo-graph --test targets_compare`,
ceilings not touched; all six pass):

| target | generated | target before | target now | ratio |
| --- | ---: | ---: | ---: | ---: |
| pace | 88 | 76 | 80 | 1.10 |
| step_run | 82 | 93 | 115 | 0.71 |
| monitor | 348 | 270 | 280 | 1.24 |
| page | 477 | 311 | 322 | 1.48 |
| scale_counter | 225 | 189 | 197 | 1.14 |
| clamp | 333 | 269 | 281 | 1.19 |

Targets got longer (derives, `#[must_use]`, named consts, associated items), so the ratios
fell; they say less than before about the generator. `step_run` is under 1.0 because the
generated code lacks `Inc::KIND`, `Inc::result`, `Step::kind` (item 5 below).

## Interface changes the generator must follow

All additive; nothing the tests or README relied on was removed or renamed.

- `step_run`: `Inc::KIND`, `Dbl::KIND` (`&'static str`), `pub const fn Inc::result`,
  `Dbl::result`, `Step::kind`, `Step::result` (was private).
- `monitor`: `pub type Window = PoolVec<u16, WINDOW_LEN>`, `pub type Events = PoolVec<Event,
  EVENTS_LEN>`; `MonitorInputs::samples: Window`, `MonitorOutputs::events: Events`,
  `set_samples(impl Into<Window>)`, `events() -> &Events` (same types as before, by alias).
- `clamp`: `pub const` refusals `door::VALUE_NOT_INT8`, `room::LEFT_EMPTY`,
  `both::SMALL_NOT_INT8`, `both::N_NOT_POSITIVE` (same `Mismatch` values as before).
- Derives: `Default` on `PaceInputs`, `ScaleInputs`, `AccInputs`, `MonitorInputs`,
  `PageInputs`, `door::ClampInputs`, `clamped::ClampInputs` (not `RoomInputs`, `SInputs`:
  their defaults are refused at the door; not `RunInputs`: `Step` has no default);
  `Clone, Debug` on every running struct; `Clone, Copy` on every `…Settled<'a>`.

## Per program

### pace

Already one `f64` division in a `const fn`, run in a `const` block by a test. Added: `Default`
on the inputs, `Clone, Debug` on `Pace`, `Clone, Copy` on `PaceSettled`, `#[must_use]` on
`new` and `to_outputs`. Considered and left out: the speed's known unit (`km/h`, scale 5/18)
as associated consts. It is known, so it would be a `const`, but nothing reads it and the
outputs carry only `speed.amount`; a `Unit` type with `const fn div` would be the library
reimplemented for a value nobody asks for.

### step_run

`kind` is known per alternative: the book says a known field is a constant, so it is an
associated `const` of each alternative (`Inc::KIND = "inc"`), and `Step::kind()` a `const fn`
`match` returning them. `result` is a computed field of `Inc` and `Dbl`, so it is a `pub const
fn` on each; `Step::result` matches and delegates (as a person writes `impl` per type, not one
`match` that inlines each alternative's arithmetic). `Step` is exported, so these are its
fields to Rust. A test reads `kind` in a `const`.

### monitor

- `Window` and `Events` are the program's names, and it exports them: `pub type` aliases,
  with the limits `len: <= 8` and `len: <= 2` as `const WINDOW_LEN`/`EVENTS_LEN` used as the
  const generic. Today the generator writes `PoolVec<u16, 8>` everywhere and a note that
  `Window` "has no Rust item of its own".
- The two known event lists are `const Events` items, built when compiling by `PoolVec`'s
  `const fn new` and `const fn from_array` (whose `K <= N` check then runs when compiling):
  `events()` returns `BACK_BELOW` or `NO_EVENTS`, a copy of a constant. Only the warning,
  whose message holds `smooth`, is built as the program runs.
- `const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);` — the
  mean sums as `u32`, which is exact only because of that bound, and in release a `u32` sum
  would wrap silently. The proof was a comment; now Rust checks it.
- Constants renamed for the program's names: `CAL_OFFSET` (`cal.offset`),
  `CAL_GAIN_VOLTS_PER_COUNT` (`cal.gain * volts_per_count`, two rationals multiplied
  exactly, rounded once), `SENSOR_ZERO`, `SENSITIVITY`, `LIMIT`. The folded literal stays: the
  program's product is exact, and `1.0021 * (3.3 / 4096.0)` in `f64` has three roundings
  (it happens to give the same bits here, not in general), so writing the product as a `const`
  expression in `f64` would change the meaning.
- Not `const`: `new`, `set_samples`, `settle`, because `PoolVec::as_slice` is not a `const fn`
  (it could be: `slice::from_raw_parts` is `const`; that is a graph-std change, outside this
  round) and the warning formats.

### page

- Every known node is a `const Node`: `SPAN_USER`, `SPAN_MISSING`, `SPAN_CLOSE`, and each
  layer's known nodes as `const HEADER: [Node; 3]` / `SIDEBAR` (open, label, close). Before,
  `open("span", attrs)`, `close("span")`, `text("Signed in as ")` were `const fn` calls run
  at every settle. `tree(HEADER, w)` now copies five constants and allocates the name only.
- `Who` is `{ user_id, user: Option<&str> }`: `get` gives a value or `Missing`, which is an
  `Option`; `shown` and `class` are `const fn` `match`es on it, as the program's two
  `match user` fields are. Before, `Who { missing: bool, shown }` worked both out in `of`.
- `html_into`'s known length is `const KNOWN_LEN` of its three `const` pieces.
- Derives: `Default` on `PageInputs`; `Clone, Debug` on `Page`.

### scale_counter

Already all `const fn` with a `const` test of three settles. Added the derives and
`#[must_use]`. `acc`'s `grown: i128` and `checked_add` stay: they are the narrowest exact form.

### clamp

- `Int8 & n` is a range pattern: `match n { -128..=127 => Some(n as i8), _ => None }`, the
  set written as Rust writes a set of integers; the `as i8` is then visibly lossless.
- The book's `clamp`'s `match` is the program's three arms as three range arms:
  `-128..=127 => n as i8, 128.. => 127, _ => -128`.
- `s`'s two tests are one `match`: `1..=127 => Ok(n as i8), -128..=0 => Err(N_NOT_POSITIVE),
  _ => Err(SMALL_NOT_INT8)` (same answers as before, including `n < -128`, REVIEW.md C5).
- `room` keeps `h` as `NonZeroI32` (rule 2: an input proven narrower at the door is kept
  narrow; `NonZeroI32::new` is `const`), and `const _: () = assert!(i32::MIN.wrapping_rem(-1)
  == 0);` checks the fact that makes `wrapping_rem` exact.
- Refusals are `pub const Mismatch` items named for what failed, written once, instead of
  `Mismatch::at(…)` at each site.
- `#[must_use]` only on the `new` that returns the struct; a `Result` is already must-use.

### Not changed, and why

- **`dyn`**: still none. Every choice in the six programs is closed (`Step`, `Node`, a
  lookup's `Missing`, an event arm), so it is an `enum` or `Option` and a `match`.
- **Maps**: still one, `page`'s users, keyed by ids that arrive at run time.
- **`#[inline]`**: not added. `graph!` expands in the crate that calls it, so every function
  is already a candidate for inlining; `#[inline]` matters across crates only.
- **Generics**: none added. Nothing in these programs is used at more than one type; the one
  natural const generic is the pool size, which is now a named `const`.

## What the generator must do differently

General rules, ranked by importance; const context first. Each has the snippet the generator
writes today (`scratchpad/gen/*.rs`, the `pretty` output) and the one wanted.

### Const context

1. **A known value is a named `const` item, evaluated when compiling; a helper never takes
   known literals inline.** Name it from the program path that produced it (`cal.offset` →
   `CAL_OFFSET`; `sensor_zero` → `SENSOR_ZERO`).

   ```rust
   // today
   const fn __sensor_volts_amount(sensor_count: f64) -> f64 {
       ((sensor_count - 12f64) * 0.00080735595703125f64)
   }
   // wanted
   const CAL_OFFSET: f64 = 12.0;
   const CAL_GAIN_VOLTS_PER_COUNT: f64 = 0.00080735595703125;
   let volts = (count - CAL_OFFSET) * CAL_GAIN_VOLTS_PER_COUNT;
   ```

2. **An expression whose whole value is known is hoisted into a `const` item (or an inline
   `const { … }` when it has no name), whatever its type, including stores with `const fn`
   constructors.** A `match` arm, list, struct or node that has no unknown in it is built
   once, by Rust, when compiling; at run time it is a copy.

   ```rust
   // today (monitor, every crossing back)
   <graph_std::PoolVec<Event, 2>>::from_array([Event {
       level: ::std::borrow::Cow::Borrowed("info"),
       message: ::std::borrow::Cow::Borrowed("pressure is back below the limit"),
   }])
   // … and `<graph_std::PoolVec<Event, 2>>::new()` for `_ => []`
   // wanted
   const NO_EVENTS: Events = PoolVec::new();
   const BACK_BELOW: Events = PoolVec::from_array([Event { level: Cow::Borrowed("info"), … }]);
   match (f.high, alarm) { (true, false) => /* the warning */, (false, true) => BACK_BELOW, _ => NO_EVENTS }
   ```

   ```rust
   // today (page, in both __side_nodes and __top_nodes, at every settle)
   let s746: Node = Node::Close(Close { kind: ::std::borrow::Cow::Borrowed("span") });
   let s1135: Node = Node::Open(Open {
       attrs: (if s1118 { <VecList<Attr>>::from_static(__KNOWN_0) } else { <VecList<Attr>>::from_static(__KNOWN_1) }),
       kind: ::std::borrow::Cow::Borrowed("span"),
   });
   … Node::Open(Open { attrs: <VecList<Attr>>::EMPTY, kind: Cow::Borrowed("header") }),
     Node::Text(Text { words: Cow::Borrowed("Signed in as ") }), …
   // wanted
   const SPAN_USER: Node = open("span", CLASS_USER);
   const SPAN_MISSING: Node = open("span", CLASS_MISSING);
   const SPAN_CLOSE: Node = close("span");
   const HEADER: [Node; 3] = [open("header", &[]), text("Signed in as "), close("header")];
   let open = if w.user.is_some() { SPAN_USER } else { SPAN_MISSING };   // a choice of two consts
   ```

   The rule for a choice between known values (`if c { K0 } else { K1 }`) is: hoist each
   alternative whole, then choose between the constants, not between pieces of them.

3. **Each refusal is one `const Mismatch` item, named for what fails, `pub` in the struct's
   module.** Today `return Err(::graph_runtime::Mismatch::at(1, 0));` is written in `new` and
   again in each setter.

   ```rust
   // wanted
   /// `value: Int8 & n` is empty.
   pub const VALUE_NOT_INT8: Mismatch = Mismatch::at(1, 0);
   ```

   Name: the field or condition that fails plus why (`VALUE_NOT_INT8`, `LEFT_EMPTY`,
   `N_NOT_POSITIVE`); the doc comment quotes the program text.

4. **A proof the generated code relies on, and that Rust would not check, is a compile-time
   assertion.** Whenever the generator picks a type or an operation because of a bound it
   proved (an accumulator width, a wrapping op that is exact, a pool that holds the longest
   list), it emits `const _: () = assert!(…)` stating that bound in terms of the named
   consts.

   ```rust
   // today
   (samples).as_slice().iter().map(|&__v| __v as u32).sum::<u32>()      // proof nowhere
   (w).wrapping_rem(h)
   // wanted
   const _: () = assert!(WINDOW_LEN as u64 * u16::MAX as u64 <= u32::MAX as u64);
   const _: () = assert!(i32::MIN.wrapping_rem(-1) == 0);
   ```

5. **A field known per alternative is an associated `const`; a computed field of an exported
   struct is a `pub const fn` on that struct; a choice's field `match`es and delegates.**

   ```rust
   // today
   const fn __out(step: Step) -> i64 {
       (match step {
           Step::Inc(__alt0) => ((__alt0.x as i64) + 1i64),
           Step::Dbl(__alt1) => ((__alt1.x as i64) * 2i64),
       })
   }
   // wanted
   impl Inc {
       pub const KIND: &'static str = "inc";
       pub const fn result(self) -> i64 { self.x as i64 + 1 }
   }
   impl Step {
       pub const fn kind(self) -> &'static str { match self { Step::Inc(_) => Inc::KIND, Step::Dbl(_) => Dbl::KIND } }
       pub const fn result(self) -> i64 { match self { Step::Inc(s) => s.result(), Step::Dbl(s) => s.result() } }
   }
   // and the struct's output is `v.result()`
   ```

6. **A set with a fixed-size store that the program names (and exports) is a `pub type`
   alias, its limit a named `const` used as the const generic.** Today: `graph_std::PoolVec<u16,
   8>` spelled at each use, and a `__graph_notes` line "a set of many values has no Rust item
   of its own".

   ```rust
   // wanted
   pub type Window = PoolVec<u16, WINDOW_LEN>;
   const WINDOW_LEN: usize = 8;
   pub struct MonitorInputs { …, pub samples: Window }
   ```

### Enums, patterns, narrow types

7. **A range test is a range pattern; a `match` on ranges is a `match` with range arms; several
   door tests on one input are one `match`.**

   ```rust
   // today
   (((i8::MIN as i32) <= p0) && (p0 <= 127i32))
   (if (((i8::MIN as i32) <= n) && (n <= 127i32)) { (n as i8) } else { (if (127i32 < n) { 127i8 } else { i8::MIN }) })
   // wanted
   match n { -128..=127 => Some(n as i8), _ => None }
   match n { -128..=127 => n as i8, 128.. => 127, _ => -128 }
   match n { 1..=127 => Ok(n as i8), -128..=0 => Err(N_NOT_POSITIVE), _ => Err(SMALL_NOT_INT8) }
   ```

8. **An input proven non-zero at the door is kept as `NonZero…`** (the same rule as `Int8 & n`
   kept as `i8`).

   ```rust
   // today
   h: i32,  …  if h == 0 { return Err(…) }  …  (w).wrapping_rem(h)
   // wanted
   h: NonZeroI32,
   let Some(h) = NonZeroI32::new(inputs.h) else { return Err(LEFT_EMPTY) };
   w.wrapping_rem(h.get())
   ```

9. **A lookup that may be `Missing` is one `Option<&T>`, computed once and passed to what
   reads it; fields that `match` on it are `const fn`s of the `Option`.** Today `__top`,
   `__side`, `__top_nodes`, `__side_nodes` each take `found_selected: Option<&String>` and each
   recompute `is_none()` and the class string, and the text node is built from
   `match found_selected { Some(__x) => __x.clone(), None => selected.clone() }` through
   `Into::into`. Wanted: `Who { user_id, user: Option<&str> }` with `const fn shown`,
   `const fn class`, and `Cow::Owned(w.shown().to_owned())` (one copy, no `Into`).

### Derives and API

10. **Derive what a person would.** `Copy` (and `Eq, Hash` when the fields allow) on `…Inputs`
    and `…Outputs` whose fields are all `Copy` (today none is `Copy`: `RunInputs`,
    `ClampInputs`, `PaceInputs` …); `Default` on `…Inputs` exactly when the default inputs pass the
    door (today it is left off every struct with a door, including `clamp`'s, whose `n: 0`
    passes; `RoomInputs` and `SInputs` rightly have none);
    `Clone, Debug` on the running struct; `Clone, Copy` on `…Settled<'a>` (today none).

11. **`#[must_use]` on `new` when it returns the struct (not on a `Result`) and on
    `to_outputs`.** No `#[inline]` (same-crate expansion).

12. **Unchanged from earlier rounds, still open in the generated code**: the `const _: () = {
    #[allow(unused, non_snake_case, clippy::all)] impl … }` wrapper and the
    `__`-prefixed helper names (`__speed_amount`, `__KNOWN_0`, `s1118`); constants and
    helpers take the program's names (`CLASS_USER`, not `__KNOWN_1`).
