# Waiting on an open question

What is not built because the book leaves a question open.

- **Fields that hold a set** (`number_type` of [Copying](../names/copying.md):, `NumberKind`, `Rectangle`,
  `FloatRect`, `box_area`; `scaled` of [Compile time and run time](../compile-and-run-time/README.md)), and the `into` of `wrap` and `saturate`
  ([The library](../library/README.md)): whether `[Rational, Float32, Float64]` holds three sets or three numbers.
  `wrap` and `saturate` are not in the library, so the `counter` of [Structs Rust runs](../rust/structs-rust-runs.md) does not build.
- **Kept fields whose sum is an `Int`, a list input reset at each settle, and sources**
  read with `get` ([Rust](../rust/README.md)): the mechanism of kept fields is built; sources are not.
- **Equality of sets** other than named sets.
- **The sum of an empty list** (`[].sum`): refused while compiling, 0 as the program runs, until
  this is decided.
- **A pool of memory shared by several stores** ([The library](../library/README.md)).
