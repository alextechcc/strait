# Structs Rust runs

Exported structs with fields still to give, and how Rust drives them. Kept fields and `next` are here as the book has them; the [State](../state/README.md) chapter covers state over time.

An exported struct with fields still to give becomes a Rust type that runs it. What each
field is to Rust follows from the struct itself:

- **Inputs** are the fields the struct lists that nothing decides. Rust gives them, to
  `new` and with `set_…(…)`. A struct lists every input it needs: in `pace` of the
  [units case study](../units/at-run-time.md), `speed` needs `distance.amount` and
  `taken.amount`, and both are written in `pace`. A name of the file that nothing decides
  (`n: Int32;`) and that a field reads, through any other name, is listed with `{ n }`
  (short for `n: ^n`): then it is the struct's input `n`, one value wherever it is read.
  A struct of the file with a field nothing decides is listed whole (`{ foo }`), and its
  input is named by its path, `foo_n`. An input the struct needs and does not list is an
  error that names it and the field that needs it; so is an input it lists that nothing
  reads. The `left` and `right` inside `pace`'s operator fields are never needed as
  values, so they are not inputs.
- **Outputs** are exactly the fields the struct lists that the program works out. Rust
  reads them after `settle`. A field that holds a struct is one output, a Rust struct
  named by its definition, of the fields of it worked out as the program runs: `pace`'s
  `speed` is a `Quantity` of its `amount`. Its known fields are constants of the struct
  that runs it (`Pace::SPEED_UNIT`), read with getters too, and a field Rust gave is not
  given back. What no listed field needs is not worked out: to read only `speed.amount`,
  list `amount: speed.amount` instead of `speed`.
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

A struct may read names of the file, and list only what Rust reads:

```graph
n: Int32;
m: Int32;
foo: { a: n * 2, junk: n + 100 };
baz: { r: m - 1, other: f"{m}" };
export Out: { n, m, a: foo.a, b: baz.r };
```

```rust
let mut g = Out::new(OutInputs { n: 3, m: 10 });
assert_eq!(g.settle().to_outputs(), OutOutputs { a: 6, b: 9 });
```

`export Out: { … };` is `Out: { … };` and `export Out;` ([Files and Rust items](files-and-rust-items.md)).
`foo.junk` and `baz.other` are read by nothing `Out` lists, so no step works them out. Two
exported structs that read the same `n` are two Rust structs, each with its own `n`; a
struct type both output, or a step both make the same way, is written once for both.

`next` is a field whose own fields say what each kept field will be at the next settle:

```graph
counter: {
    clicks: [Int32; _],     // what happened since the last settle
    step:   Int32,
    count:  Int64,
    next:   { count: (wrap: { n: ^count + clicks.len * step, into: Int64 }).value },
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
