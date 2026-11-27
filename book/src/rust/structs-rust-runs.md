# Structs Rust runs

Exported structs with fields still to give, and how Rust drives them. Kept fields and `next` are here as the book has them; state over time is a program on events, whose Rust form is one `App` ([State: In Rust](../state/in-rust.md)).

An exported struct with fields still to give becomes a Rust type that runs it. What each
field is to Rust follows from the struct itself:

- **Inputs** are what nothing decides that the struct reads: its own fields nothing decides,
  and the names of the file nothing decides that its fields read, through any other name.
  In `pace` of the [units case study](../units/at-run-time.md), `speed` needs
  `distance.amount` and `taken.amount`, and both are written in `pace`. A name of the file
  (`n: Int32;`) read through `foo: { a: n * 2 }` is the struct's input `n`, one value
  wherever it is read; a struct of the file with a field nothing decides (`bar: { k: Int32,
  a: k * 2 }`) gives the input `bar_k`. Listing one (`{ n }`, short for `n: ^n`) says the
  same, and is never needed. A field of the struct's own and a name of the file of the same
  spelling, both read, are an error that names both: they would be two values given as one.
  The `left` and `right` inside `pace`'s operator fields are never needed as values, so they
  are not inputs. A field that holds a computation, a struct still waiting for a field that
  may be anything (`add: { left: _, right: _, value: … }`), is neither an input nor an
  output: it is used where something gives it what it waits for. That is told by what the
  field holds, not by its name, so an input called `add` (`{ add: Int32, b: add + 1 }`) is an
  input like any other.
- Each input is of its set's Rust type: a set narrower than the type its members have is a
  type of its own, which only its `new` makes ([What the compiler makes](what-the-compiler-makes.md)),
  so a value outside the set never reaches the struct.
- **Outputs** are exactly the fields the struct lists that the program works out. Each is a
  getter of the struct, worked out when it is first read, from only the steps it needs, and
  kept until an input it reads changes. A field that holds a struct is one output, a Rust
  struct named by its definition, of the fields of it worked out as the program runs:
  `pace`'s `speed` is a `Quantity` of its `amount`, lent (`fn speed(&self) -> &Quantity`); a
  text is lent as a `&str`, a number, a Bool or an id given by value. Its known fields are
  constants of the struct that runs it (`Pace::SPEED_UNIT`), read with getters too, and a
  field Rust gave is not given back. What no listed field needs is not worked out: to read
  only `speed.amount`, list `amount: speed.amount` instead of `speed`.
- **Kept fields** are the fields named in `next`: Rust gives their first value with the
  inputs, and `step()` moves the struct to its next instant, where each is what `next` says
  of it now.
- **Sources** are fields with no fields known that are read with `get`: a lookup by name
  that Rust fills when asked, with `provide_…(…)`.

```graph
scale: { a: Float64, b: Float64, double: a * 2.0, triple: b * 3.0 };
export scale;
```

```rust
let mut g = Scale::new(ScaleInputs { a: 1.0, b: 1.0 });
assert_eq!(g.double(), 2.0);     // worked out now, and kept
g.update(|i| i.a = 4.0);         // forgets `double`; `triple` reads only `b`
assert_eq!(g.double(), 8.0);     // worked out again; `triple` was never worked out
```

The inputs change only through `update`: its closure changes any of them at once, and what
reads an input that changed is forgotten, to be worked out again when it is read.
`set_a(v)` is `update(|i| i.a = v)`. The struct keeps each step in a `core::cell::OnceCell`,
so it is not `Sync`.

A struct may read names of the file, and list only what Rust reads:

```graph
n:   Int32;
m:   Int32;
foo: { a: n * 2, junk: n + 100 };
baz: { r: m - 1, other: f"{m}" };
export Out: { a: foo.a, b: baz.r };
```

```rust
let g = Out::new(OutInputs { n: 3, m: 10 });
assert_eq!(g.to_outputs(), OutOutputs { a: 6, b: 9 });
```

`export Out: { … };` is `Out: { … };` and `export Out;` ([Files and Rust items](files-and-rust-items.md)).
`foo.junk` and `baz.other` are read by nothing `Out` lists, so no step works them out. Two
exported structs that read the same `n` are two Rust structs, each with its own `n`; a
struct type both output, or a type of a set both read, is written once for both.

`next` is a field whose own fields say what each kept field will be at the next instant:

```graph
counter: {
    clicks: [Int32; _],  // what happened since the last instant
    step:   Int32,
    count:  Int64,
    next:   { count: (wrap: { n: ^count + clicks.len * step, into: Int64 }).value },
    big:    next.count > 5,
};
export counter;
```

Rust gives `count` its first value, which is tested against `count`'s set like any input.
After that, `step()` makes it what `next.count` is, and that needs no test: a program
builds only if `next.count` is in `count`'s set whenever `count` is. Nothing is changed in
place: `count` is what was kept, and `next.count` is a new value. Inside the braces of
`next`, `count` means `next.count`; `^count` is the kept `count` it hides
([Where a name is looked for](../names/where-a-name-is-looked-for.md)). The getter `count()`
reads `next.count`, and `inputs().count` the kept value.

A source is asked for the names the program reads with `get`, and `get` gives `Missing`
until Rust has provided that one.

What a struct tests is what no single value can know: a condition over its inputs
(`lo <= hi`), a computed field that would be empty for these inputs (`small: Int8: n`), or
a member's set that reads another input (`user: in ids`). The first values of kept fields
are tested with them. A struct that has any of these has a `new` that returns a `Result`,
and its `update` returns one too; refused, the struct keeps what it had. One with none of
them returns the struct, and its `update` returns nothing.

Several inputs that are valid only together are given together:

```graph
Count: Int32: >= 0: <= 999;
Span:  { lo: Count, hi: Count, lo <= hi: true, width: hi - lo };
export Span;
```

```rust
let c = |v| Count::new(v).unwrap();          // `Count::new(1000)` is an `Err` naming `Count`
let mut g = Span::new(SpanInputs { lo: c(2), hi: c(9) })?;
assert!(g.set_lo(c(20)).is_err());           // 20 > 9: refused, nothing changes
g.update(|i| {
    i.lo = c(20);
    i.hi = c(30);
})?;                                          // tested together: it goes through
assert_eq!(g.width(), 10);
```

A refusal is a `graph_runtime::Refusal`: the set or struct that refuses (`Span`), the inputs
the failing test reads (`lo, hi`), why (`` `lo <= hi: true` does not hold ``), and where the
test is written. An output that is a value or one of some ids is an `enum`.

A struct whose steps may stop at a failure as the program runs (a recursion) is the one
case still worked out at once: its `settle` works out every output and returns a `Result`.
