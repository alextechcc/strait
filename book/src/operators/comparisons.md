# Comparisons

`==`, `<` and the rest, read from the operator tables as the [operators](README.md) are.

Comparisons are read from the prelude's tables in the same way, keyed by both sides.

- `a == b` is `operators.eq[{ left: a, right: b }]`, a Bool. `a != b` is `not (a == b)`.
- `a < b`, `a <= b`, `a > b` and `a >= b` read `operators.cmp[{ left: a, right: b }]`, one of
  the ids `Less`, `Same`, `Greater` and `Unordered`. `a < b` is whether it is `Less`, `a <= b`
  whether it is `Less` or `Same`, and so on. `Unordered` makes all four false, as a float
  that is not a number does in Rust.
- The patterns `== a`, `< 0` and the rest read the same tables.

The prelude's rules of `operators.eq` are about two numbers, two texts, two Bools, two lists,
an id beside anything, and floats; those of `operators.cmp` about the same but ids. No rule is
about a struct of yours, so two structs cannot be compared until a rule says how. The library's
`equal_by_fields` is the member such a rule reads to compare the data fields one by one in the
order a `for` walks them, and `ordered_by_fields` the same for `<`
([What a value already has](../library/what-a-value-already-has.md)):

```graph
Point: { x: Int32, y: Int32 };
operators.eq: { pair: equal_by_fields[pair] for pair in { left: Point, right: Point } };
operators.cmp: {
    pair: ordered_by_fields[pair]
    for pair in { left: Point, right: Point }
};
```

A rule may compare in any other way: `operators.eq: { pair: pair.left.id == pair.right.id for
pair in { left: User, right: User } };` says two users are equal when their ids are.

`and`, `or` and `not` are for Bools.

Everything `operators.eq` has an answer for is the set `Equatable`, and everything
`operators.cmp` has one for is `Comparable`, as Rust's `PartialEq` and `PartialOrd`. The names
promise nothing about the answers: a float that is not a number is not equal to itself. A set
whose `==` and `<=` keep the usual laws is an `Equivalence` or a `TotalOrder` ([Operators and
their families](families.md)).
