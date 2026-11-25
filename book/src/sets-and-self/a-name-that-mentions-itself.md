# A name that mentions itself

The only way anything is repeated. `xs` is the list `[3, 1, 2]` of [Walking with for](../for/README.md).

A statement may mention the name it is about. This is the only way anything is repeated:
`[items; _]` ([Data structures](../data/README.md)) is such a statement written without a name, `[Int32; _]` being the
set `Ints` below.

**A name that mentions itself holds what can be built in finitely many steps.** Start from
what its statement gives without mentioning the name, then build again from that, and so
on. Every value reached this way is in the set, and nothing else is.

```graph
tag Leaf;
Ints: [] | [Int32, ..Ints];
Tree: Leaf | { left: Tree, right: Tree };
```

`Ints` gives `[]`, then every one-member list, then every two-member list, and so on, so it
holds every list of `Int32`s: it is `[Int32; _]`. A name that mentions itself at the end of
its brackets, as `Ints` does, says "this, then again", and the compiler sees everything about
it that it sees about `[items; _]`: what it has in common with another such set, and whether
that is nothing (`Ints: Triples`, with `Triples: [] | [_, _, _, ..Triples];`, is the lists
of `Int32`s whose length is a multiple of 3). A name that mentions itself between other
members, `S: [] | [0, ..S, 1];` (as many 0s as 1s), still means what this page says, and
a known list is checked against it; but between it and another set the compiler may not be
able to tell, and a question it cannot answer does not build ([What is not built](../limits/README.md)). `X: Int32 | X` is just `Int32`. A statement with nowhere to
start builds nothing: `a: b; b: a;`, `xs: [..xs]` and `{ n: n - 1 }` are `never`, so they
do not build. So every set holds only values that end: every list in a set of lists reaches
the empty list, and its `len` is a whole number.

One value is not built in finitely many steps and still has a value: a list that mentions
itself after a member written first, `ones: [1, ..ones]`. It is a description with no end,
read a member at a time; every read of it ends, and it is never kept
([Lists](../data/lists.md#lists-with-no-end)).

To check `[1, 2]` against `Ints`: it is not `[]`, so its first member must be an `Int32`
(it is) and its rest must be in `Ints`. The rest is `[2]`: its first member is an
`Int32`, and its rest is `[]`, which is in `Ints`. So `[1, 2]` is in `Ints`. Each step
looks at a smaller part of the value, so the check ends.

A set built from itself by arithmetic, `Pow2: 1 | Pow2 * 2`, means 1, 2, 4, 8 and so on.
But asking whether 3 is in it asks whether 1.5 is, then 0.75, and so on, and the compiler
cannot see that this ends, so the question does not build. Write such a set from a list
instead: `Pow2: in powers`, with `powers` from below, is the first 64 powers of two.

A name narrowed to one value is a set of one, so the same rule covers it. A list may read
itself by position: each member is worked out from the ones before it. Carrying a value
along a list is this: a list of where you have got to, read at its end.

```graph
powers: [1, ..[powers[i] * 2 for i in 0..63]];     // 1, 2, 4, 8, … 64 members
facts:  [1, ..[facts[n - 1] * n for n in 1..10]];  // 1, 1, 2, 6, 24, 120, …
f5:     facts[5];                                  // 120

sums:  [0, ..[sums[i] + xs[i] for i in 0..xs.len]];
total: sums[xs.len];                             // 6
```

`powers` is the one list its statement builds: its first member is 1, and each of the
others is the one before it doubled. Without the `for i in 0..63` it has no end, and is still
read a member at a time: `[1, ..[p * 2 for p in powers]]`. `zs: [Int32, ..zs]` is a set of
lists (its first member is the set `Int32`), and builds no list in finitely many steps, so it
is `never`, and does not build.

**A struct** may combine with itself. Each computed field must then say what set it is
in:

```graph
fact: { n: Nat,
    value: Int: match n {
        0 | 1   => 1,
        m: > 1 => m * (fact: { n: m - 1 }).value,
    },
};
f5: (fact: { n: 5 }).value;                     // 120
```

Use this where what is repeated is not a walk along a list: a tree, or a search.

A struct that combines with itself, like `fact`, has a value only if the combining ends.
When what it is given is known, the compiler works it out, and does not build if it cannot
finish. When what it is given arrives while the program runs, the compiler must see that it
ends: each time the struct combines with itself, it is given a part of a value it was given
(a member, a `rest`, a field) or a whole number that is smaller and has a lower bound. A
search that might not end is given a number of steps it may take, and a tag for running
out. Repeating without end is Rust's part: Rust reads a struct's outputs as often as it likes
([Rust](../rust/README.md)).
