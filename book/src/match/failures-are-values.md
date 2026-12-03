# Failures are values

How a program says that something went wrong, with an id ([Identity](../structs/identity.md)) and a `match`.

There is no special way to fail. Something that can go wrong gives a value that says so,
and whoever uses it matches. Such a value is usually an id, a value unique to where it is written ([Identity](../structs/identity.md)):

```graph
Odd:  id;
half: { n: Int, value: match n % 2 { 0 => (n / 2).floor, _ => Odd } };
quarter: {
    of:    Int,
    value: match (half: { n: of }).value { Odd => Odd, h => (half: { n: h }).value },
};
```

`floor` ([The library](../library/README.md)) gives the whole number at or below `n / 2`, which here is `n / 2`
itself. In the arm `h`, the value is known not to be `Odd`, so it is an `Int`.

A kind of failure can say that it is one, with a statement: `Odd: Failure: { id };`. It joins
the library's set `Failure`, beside `None`, `Missing` and `Err`. Nothing then reads into a value
that may be an `Odd` before a `match` takes it apart, and `(half: { n: 7 }).value or 0` gives
0 in its place ([Values that may be missing](../library/values-that-may-be-missing.md)).
