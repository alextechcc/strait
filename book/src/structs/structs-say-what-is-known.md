# Structs say what is known

The first page on structs, written `{ x: p, y: q }` in [Patterns](../getting-started/patterns.md): what one says about its fields.

A struct is values by name. Its fields are statements, exactly like those of a program:

```graph
point: { x: 3, y: 4 };
px:    point.x;             // 3
```

A struct says what is known about its fields, and nothing about any others. So
`{ x: 3, y: 4 }` is every struct whose `x` is 3 and whose `y` is 4, whatever else it has.
A field need not be narrowed to one value:

```graph
Point: { x: Int32, y: Int32 };
```

`Point` is every struct with an `x` and a `y` that are `Int32`s, and `point` is inside
it. A struct that should have no other fields says so with the prelude's `Only`
([Saying a struct has no other fields](saying-a-struct-has-no-other-fields.md)).

**A field can be read only when the value is known to have it.** `point.x` builds.
`point.colour` does not: nothing says `point` has a colour.
