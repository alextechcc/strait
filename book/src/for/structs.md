# Structs

Walking the fields of a struct. The examples use `point` from [Structs say what is known](../names/structs-say-what-is-known.md), and `cost` is from [Walking with for](README.md).

A struct that is not a list is not walked: `for p in point` does not build. Its `fields` is a
list of `[name, value]` pairs, one for every field the struct is known to have, and that list
is walked. `.x` on its own is a field name as a value. A `for` in braces makes a struct from
such pairs:

```graph
twice: { [k, v * 2] for [k, v] in point.fields };     // { x: 6, y: 8 }
```

A container of yours keeps what it holds in a list, an ordinary field, and that list is
walked:

```graph
Bag:  { items: [Int32; _] };
b:    Bag & { items: [5, 6] };
more: [x * 2 for x in b.items];          // [10, 12]
```

A pair cannot give `fields`, `type` or `graph`, which every struct has ([The library](../library/README.md)). And the
names a `for` in braces gives are data: `+` does not read an `add` that came as a pair, since
an operator is read only from a field written in braces ([Operators](../operators/README.md)).

Two pairs with the same name and the same value give one field. When two pairs give one
name different values, the result is not a struct but the tag `NotUnique`, so a `for` in
braces gives the struct or `NotUnique`. Where the compiler can see that no name gets two
values, the result is known to be the struct, and `NotUnique` does not come into it.
That is so when the names come straight from the fields of one struct, as in `twice`
above and `cost` on [Walking with for](README.md), and when the compiler can see every pair. Otherwise, as with
pairs that arrive from Rust, whoever uses the result matches ([The library](../library/README.md)).

Walking a list walks its members. To have the positions as well, walk the positions:

```graph
numbered: [[i, xs[i]] for i in 0..xs.len];   // [[0, 3], [1, 1], [2, 2]]
```
