# Structs Rust runs

Exported structs with fields still to give, and how Rust drives them. Kept fields and `next` are here as the book has them; the [State](../state/README.md) chapter covers state over time.

An exported struct with fields still to give becomes a Rust type that runs it. What each
field is to Rust follows from the struct itself:

- **Inputs** are the fields that nothing decides and that something needs. Rust gives
  them, to `new` and with `set_…(…)`. In `pace` of the [units case study](../units/at-run-time.md), `speed` needs
  `distance.amount` and `taken.amount`, so those are its inputs. The `left` and `right`
  inside its operator fields are never needed as values, so they are not.
- **Outputs** are the computed fields. Rust reads them after `settle`.
- **Kept fields** are the fields named in `next`: Rust gives their first value, and after
  that each is what `next` said at the settle before.
- **Sources** are fields with no fields known that are read with `get`: a lookup by name
  that Rust fills when asked, with `provide_…(…)`.

```graph
scale: { a: Float64, b: Float64,
    double: a * 2.0,
    triple: b * 3.0,
};
export scale;
```

```rust
let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
g.settle();
g.set_a(4.0);
let s = g.settle();              // only `double` is recomputed
assert!(s.double_changed() && !s.triple_changed());
```

`settle` brings the outputs up to date, recomputing only what follows from what changed.

`next` is a field whose own fields say what each kept field will be at the next settle:

```graph
counter: {
    clicks: [Int32; _],     // what happened since the last settle
    step:   Int32,
    count:  Int64,
    next:   { count: (wrap & { n: ^count + clicks.len * step, into: Int64 }).value },
    big:    next.count > 5,
};
export counter;
```

Rust gives `count` its first value, which is tested against `count`'s set like any input.
At each settle after that, it is what `next.count` was at the one before, and that needs no
test: a program builds only if `next.count` is in `count`'s set whenever `count` is. Nothing is changed in place: `count` is what was kept, and
`next.count` is a new value. Inside the braces of `next`, `count` means `next.count`;
`^count` is the kept `count` it hides ([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

A source is asked for the names the program reads with `get`, and `get` gives `Missing`
until Rust has provided that one.

Rust's inputs, and the first values of kept fields, are tested when they are given, for
every reason the struct could be left without a value: a condition that does not hold, an
input outside its set, or a computed
field that would be empty for these inputs. Then `new` returns a `Result`, and a setter that
would empty the struct is refused and keeps the old value. An output that is a value or one
of some tags is an `enum`.
