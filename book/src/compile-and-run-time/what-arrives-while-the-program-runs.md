# What arrives while the program runs

Values the compiler does not know, and the `match` that narrows them. `Span` is from [Conditions](../set-operations/conditions.md).

A value that is not known yet is not special. It is simply wide: all that is known is the
set it was said to be in. And where a value is needed, it must be known not to be empty.
So a wide value does not fit where something narrower is needed:

```graph
clamp: { n: Int32, value: Int8 & n };
```

Given an `n` that arrives while the program runs, `value` is empty when `n` is not an
`Int8`, and then there is no such struct ([Given and computed fields](../structs/given-and-computed-fields.md)): `clamp` holds only the structs whose
`n` is an `Int8`. Run from Rust, a `clamp` therefore refuses 300 when Rust gives it
([Rust](../rust/README.md)). To accept every `Int32` and bring it into range instead, `match` is what
narrows it. An arm names a new value known to be in the arm's set:

```graph
clamp: { n: Int32,
    value: Int8 & match n {
        m & Int8 => m,
        > 127    => 127,
        _        => -128,
    },
};
```

When `n` is known to the compiler, the compiler picks the arm and the others are gone.
When it is not, the test happens as the program runs. Either way a value of a set is
really in it; nothing is assumed.

The same goes for conditions. `Span & { lo: 2, hi: 9 }` is checked by the compiler. A
`Span` whose fields arrive later is checked by a `match` you write.

Arithmetic is exact, so the sum of two `Int32`s is an `Int`, which has no size. Anything
worked out as the program runs must end up in a set with a size, and a `match` is how it
gets there.
