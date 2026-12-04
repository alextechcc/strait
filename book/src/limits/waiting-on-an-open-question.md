# Waiting on an open question

What is not built because the book leaves a question open.

- **Fields that hold a set** (`number_type` of [Copying](../set-operations/copying.md):, `NumberKind`, `Rectangle`,
  `FloatRect`, `box_area`; `scaled` of [Compile time and run time](../compile-and-run-time/README.md)), and the `into` of `wrap` and `saturate`
  ([The library](../library/README.md)): whether `[Rational, Int, Float64]` holds three sets or three numbers.
  `wrap` and `saturate` are not in the library: their `into` holds a set as `== Int32` does,
  but their form as a member read or a rule, with no `.value`, is not decided.
- **Sources** read at a key with brackets ([Rust](../rust/README.md)): not built.
- **Equality of sets** other than named sets and sets of exact numbers (those are equal when they hold the same numbers).
- **A pool of memory shared by several stores** ([The library](../library/README.md)).
- **Operators the families have no word for** (OPEN_QUESTIONS 73): `and`, `or` and `not`
  read from fields, so that something other than Bools is a `Lattice`; texts and lists put
  one after another as a monoid; what an operator gives (`x: Addable` says nothing of
  `x + x`); and `+` of temperatures in units with an offset, which keeps no law of a group
  ([Operators and their families](../operators/families.md)).
- **`OrderedMap` with nothing given** ([Values by key, in order](../library/values-by-key-in-order.md),
  OPEN_QUESTIONS 94): a map made from pairs whose keys may be anything is refused, so the
  definition written in a program does not build, and `OrderedMap` alone has no value. Every
  `OrderedMap` given its pairs is built.
