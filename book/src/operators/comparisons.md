# Comparisons

`==`, `<` and the rest, read from fields as the [operators](README.md) are.

Comparisons are read from fields in the same way, and combined the same way.

- `a == b` reads `eq`, whose answer is a Bool. `a != b` is `not (a == b)`.
- `a < b`, `a <= b`, `a > b` and `a >= b` read `cmp`, whose answer is one of the ids
  `Less`, `Same`, `Greater` and `Unordered`. `a < b` is whether it is `Less`, `a <= b`
  whether it is `Less` or `Same`, and so on. `Unordered` makes all four false, as a float
  that is not a number does in Rust.
- The patterns `== a`, `< 0` and the rest read the same fields.

Numbers, text, Bools, lists, ids and sets have `eq` already. Numbers, text, Bools and
lists have `cmp`. A struct has neither until it gives them, so two structs cannot be
compared until one says how. The library's `EqualByFields` gives `eq`, comparing the data
fields one by one in the order a `for` walks them, and `OrderedByFields` gives `cmp` as well
([The library](../library/README.md)). A struct narrowed by one has them:

```graph
Point: OrderedByFields: { x: Int32, y: Int32 };
```

A struct narrowed by either is in `Equatable`, the values that have an `eq`, however it
works. A struct that writes its own `eq` is in it too, and a struct can be narrowed by
`Equatable` to say it must have one.

`and`, `or` and `not` are for Bools.

Everything that has `eq` is the set `Equatable`, and everything that has `cmp` is
`Comparable`, as Rust's `PartialEq` and `PartialOrd`. The names promise nothing about the
answers: a float that is not a number is not equal to itself. A set whose `==` and `<=` keep
the usual laws is an `Equivalence` or a `TotalOrder` ([Operators and their
families](families.md)).
