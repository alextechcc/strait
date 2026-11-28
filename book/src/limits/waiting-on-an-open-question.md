# Waiting on an open question

What is not built because the book leaves a question open.

- **Fields that hold a set** (`number_type` of [Copying](../set-operations/copying.md):, `NumberKind`, `Rectangle`,
  `FloatRect`, `box_area`; `scaled` of [Compile time and run time](../compile-and-run-time/README.md)), and the `into` of `wrap` and `saturate`
  ([The library](../library/README.md)): whether `[Rational, Int, Float64]` holds three sets or three numbers.
  `wrap` and `saturate` are not in the library.
- **Sources** read with `get` ([Rust](../rust/README.md)): not built.
- **Equality of sets** other than named sets and sets of exact numbers (those are equal when they hold the same numbers).
- **The sum of an empty list** (`[].sum`): refused while compiling, 0 as the program runs, until
  this is decided.
- **A pool of memory shared by several stores** ([The library](../library/README.md)).
- **Operators the families have no word for** (OPEN_QUESTIONS 73): `and`, `or` and `not` read from fields, so that something other than
  Bools is a `Lattice`; texts and lists put one after another as a monoid; what an operator
  gives (`x: Add` says nothing of `x + x`); and `+` of temperatures in units with an offset,
  which keeps no law of a group ([Operators and their families](../operators/families.md)).
- **`OrderedMap` with nothing given** ([Values by key, in order](../library/values-by-key-in-order.md),
  OPEN_QUESTIONS 94): a map made from pairs whose keys may be anything is refused, so the
  definition written in a program does not build, and `OrderedMap` alone has no value. Every
  `OrderedMap` given its pairs is built.
- **A type's own `both` and `either`** ([Either and both](../set-operations/either-and-both.md),
  OPEN_QUESTIONS 125): when `:` reads a `both` a type writes rather than meeting field by
  field (a `Range: { … }` is itself a `:` with such a type), what the answer keeps of the two
  sides' checks, whether a union's `id` is `Union`'s, and whether only a type that stands for
  a set of values is met by its own `both`. Until then `:` is field by field, `|` is a
  `Union`, and `Ev is Union` is `false`. The prelude's `Span` and `Range` wait with it.
