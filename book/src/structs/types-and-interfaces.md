# Types and interfaces

What a named struct is: a type, and an interface. The examples use `Point` and `point` from [Structs say what is known](structs-say-what-is-known.md).

Giving a struct its fields with `:` and copying one with `..` are worked out in [Operations on sets](../set-operations/README.md). What else a struct is:

**There is no changing a field.** A struct is what it was written as. To have a different
one, write a new one, copying the old and replacing what changes: `{ ..point, x: 10 }`.

**A named struct is a type.** `p: Point` below says `p` holds a `Point`; nobody narrows it, so
it is the set `Point` until `mirror` is narrowed with one:

```graph
mirror: { p: Point, flipped: Point: { x: p.y, y: p.x } };
there:  (mirror: { p: { x: 1, y: 2 } }).flipped;  // { x: 2, y: 1 }
```

**A struct is an interface.** Since a struct says only what is known, `HasArea` below is
everything with an `area`, given or computed:

```graph
HasArea: { area: F64 };
Circle:  { r: F64, area: r * r * 3.0 };
Square:  { side: F64, area: side * side };
measure: { shape: HasArea, twice: shape.area * 2.0 };

m1: (measure: { shape: Circle: { r: 1f64 } }).twice;  // 6f64
```

There are no methods. `area` is a field computed from its neighbours; a definition that
needs the value as a whole gives it a name ([Naming the value being defined](../names/naming-the-value.md)).
