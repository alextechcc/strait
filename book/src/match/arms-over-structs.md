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

A match is refused when a value could fit two arms, as a value known only to be a
`Circle: Square` would here. To make a choice that can never be both, give each
alternative a field that differs, or say that each has no fields but its own with `Only`
([Saying a struct has no other fields](../structs/saying-a-struct-has-no-other-fields.md)).
