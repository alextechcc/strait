# What arrives while the program runs

Values that are sets of many values when compiling, and the `match` that narrows them. `Span` is from [Conditions](../set-operations/conditions.md).

A field nobody narrows is its set ([Given and computed fields](../structs/given-and-computed-fields.md)).
Nothing is "given later" inside a program: read in it, such a field is the whole set it was
said to be in. What arrives while the program runs comes from outside, from the one that
runs it, and the language says exactly what that is.

**Inputs.** A field nobody narrows is an input when the host that runs the program narrows
it to one value each time:

- **Rust, for a struct it runs** ([Structs Rust runs](../rust/structs-rust-runs.md)): what
  the struct reads that the program leaves a set (its own fields, and the names of the file
  and the fields of the file's structs it reads). Rust gives each one value whenever it
  reads the struct, so what the compiler makes is the struct narrowed by those values,
  worked out once for every value Rust may give: a `match` on an input is a test the program
  makes as it runs, and a value outside the input's set never reaches the struct.
- **The event runtime, for a list of events nobody narrows** ([State](../state/README.md)):
  a handler's `received`, or a topic. It narrows the list to every event sent to it so far,
  and a handler's `receive` to the event each step is about (`None` before any).

The same field, read in the program itself (another statement, the REPL), is its set: an
input is a field the host narrows, not a different kind of field. A computation over an
input is what is left for the host: it waits for the value. Where one value is needed and a
set is all there is (asking the REPL for `age + 1` with `age: Adult`), the answer is that
it is a set of many values, written as what is left.

And where a value is needed, it must be known not to be empty. So a wide value does not fit
where something narrower is needed:

```graph
clamp: { n: Int32, value: Int8: n };
```

Given an `n` from Rust, `value` is empty when `n` is not an
`Int8`, and then there is no such struct ([Given and computed fields](../structs/given-and-computed-fields.md)): `clamp` holds only the structs whose
`n` is an `Int8`. Run from Rust, a `clamp` therefore refuses 300 when Rust gives it
([Rust](../rust/README.md)). To accept every `Int32` and bring it into range instead, `match` is what
narrows it. An arm names a new value known to be in the arm's set:

```graph
clamp: {
    n: Int32,
    value: Int8: match n {
        m: Int8 => m,
        > 127   => 127,
        _       => -128,
    },
};
```

When `n` is known to the compiler, the compiler picks the arm and the others are gone.
When it is an input, the test happens as the program runs. Read with `n` nobody narrows,
`n` is the set `Int32`, which flows through the arms in order
([Match](../match/README.md)): the first takes the `Int8`s, and `m` is that part; the
second takes what is above 127, the last what is left, below -128. `clamp.value` is the
union of what they give, `Int8 | 127 | -128`, which is `Int8`: the same set as for every
`n` Rust may give. Either way a value of a set is really in it; nothing is assumed.

The same goes for conditions. `Span: { lo: 2, hi: 9 }` is checked by the compiler. A
`Span` whose fields are inputs is checked by a `match` you write.

Arithmetic is exact, so the sum of two `Int32`s is an `Int`, which has no size. Anything
worked out as the program runs must end up in a set with a size, and a `match` is how it
gets there.
