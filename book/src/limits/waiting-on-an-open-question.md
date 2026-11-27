# Waiting on an open question

What is not built because the book leaves a question open.

- **Fields that hold a set** (`number_type` of [Copying](../set-operations/copying.md):, `NumberKind`, `Rectangle`,
  `FloatRect`, `box_area`; `scaled` of [Compile time and run time](../compile-and-run-time/README.md)), and the `into` of `wrap` and `saturate`
  ([The library](../library/README.md)): whether `[Rational, Float32, Float64]` holds three sets or three numbers.
  `wrap` and `saturate` are not in the library, so the `counter` of [Structs Rust runs](../rust/structs-rust-runs.md) does not build.
- **Kept fields whose sum is an `Int`, a list input reset at each step, and sources**
  read with `get` ([Rust](../rust/README.md)): the mechanism of kept fields is built; sources are not.
- **Equality of sets** other than named sets and sets of exact numbers (those are equal when they hold the same numbers).
- **The sum of an empty list** (`[].sum`): refused while compiling, 0 as the program runs, until
  this is decided.
- **A pool of memory shared by several stores** ([The library](../library/README.md)).
- **`Int`, `Nat`, the sized integers and `Numeric` written in the prelude**, as
  `Int: { value: Rational, type: value % 1 == 0 }`, and the prelude's rule that every
  member's `type` is `true`: waiting on how a plain value has a `value` (OPEN_QUESTIONS,
  "Decided 2026-11-22: types as data") and on a `for` over a set of names. Until then these
  sets are provided by the compiler, in the canonical form of [Patterns](../getting-started/patterns.md).
- **Operators the families have no word for** (OPEN_QUESTIONS 73): `and`, `or` and `not` read from fields, so that something other than
  Bools is a `Lattice`; texts and lists put one after another as a monoid; what an operator
  gives (`x: Add` says nothing of `x + x`); and `+` of temperatures in units with an offset,
  which keeps no law of a group ([Operators and their families](../operators/families.md)).
- **`OrderedMap` with nothing given** ([Values by key, in order](../library/values-by-key-in-order.md),
  OPEN_QUESTIONS 94): a map made from pairs whose keys may be anything is refused, so the
  definition written in a program does not build, and `OrderedMap` alone has no value. Every
  `OrderedMap` given its pairs is built.
- **A field nothing narrows holding its set** (OPEN_QUESTIONS 95): whether `body: Str | None`
  with nothing more said is one text or `None` not known yet (as the book says now, and as
  is built), or the set `Str | None` itself, chosen between by a `match` by containment.
- **`before` inside `{ ..before, … }`** (OPEN_QUESTIONS 101; [Machines](../state/machines.md)):
  the copied fields are names in the copy's braces, so `before` there is the copy's own
  `before`, two events back. Until it is decided, a field written beside `..before` that
  reads the value before writes `^before`.
