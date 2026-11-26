# Arms over structs

The examples use `Circle` and `Square` from [Types and interfaces](../structs/types-and-interfaces.md).

Two structs may be told apart even though neither rules out the other's fields:

```graph
c: Circle: { r: 1.float };
kind: match c {
    Circle => "circle",
    Square => "square",
};                                  // "circle"
```

`c` has an `r` and an `area`, which is all `Circle` asks. It is not known to have a
`side`, so it is not known to be a `Square`. One arm fits.

A value that fits both takes the first arm. A `Circle` that also has a `side` (`Circle:
Square: { r: 1.float, side: 2.float }`, were its two areas the same) is a `"circle"` here, and
a `"square"` with the arms the other way round: the order the arms are written in says which
wins, as in Rust. Nothing has to tell the two apart, no field that differs and no `Only`
([Saying a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).
A value Rust gives is one or the other, by its type: `shape: Circle | Square` is an `enum` of
the two structs, and the `match` is Rust's `match` on it.

When the arms should not depend on their order, give each alternative a field that differs:
then no value fits two, and any order means the same.
