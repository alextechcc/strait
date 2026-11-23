# Given and computed fields

Fields written from other fields of the same struct, after [Structs say what is known](structs-say-what-is-known.md).

A field may be written from the other fields of its struct:

```graph
room:  { w: 3, h: 4, area: w * h };
room_area: room.area;   // 12
```

`w` and `h` are **given**. `area` is **computed**: it follows from the others. It is an
ordinary field, and its statement says it is exactly `w * h`.

**Inside a struct, a field's name means what that field holds.** Think of one value of
the struct at a time: in it, each field holds one value. A statement in the braces that
names a field means what that field holds in the same value. That goes for a field of
this struct, of a struct around it, and a path starting from one, like `p.y`. A name
defined outside every struct, like `Int32` or `Adult`, means its whole set.

```graph
T: { a: Int32, b: a, c: a - b };         // b is what a holds, so c is always 0
```

`b` is not some other `Int32`: it is the one `a` holds. When a field holds a set, as
`number_type` does in [Copying](../set-operations/copying.md), a field written from it is some member of that set.

Two things follow for every struct with computed fields:

- **A computed field is worked out from its inputs as they are.** In
  `{ w: Int32, h: Int32, area: w * h }`, once `w` is 3 and `h` is 4, `area` is 12. It is
  never some other product of two `Int32`s.
- **A struct with an empty field is empty.** A struct is a set of values, and each value of
  it holds one value in every field. So every statement in its braces, given or computed, is
  something each of its values meets. `{ n: Int32, small: Int8 & n }` is the structs whose
  `n` is an `Int8`, the same set as `{ n: Int32, n is Int8: true, small: n }`. Given 300
  there is no such struct, so `small & { n: 300 }` does not build, and nor does reading its
  `n`. A struct held in a field, or as a member of a list, is a value like any other: if it
  is empty, so is what holds it. Nothing is wrong with the definition itself: only some
  inputs leave nothing.

A field may hold a struct whose own fields are still open, like an operator's `left` and
`right` ([Operators](../operators/README.md)). Such a field holds a set of structs, and it is empty only when no
choice of those fields leaves a value. What it says about its own open fields narrows it,
not the struct that holds it: `{ v: Int32, scale_by: { k: Int32, value: Int8 & k } }` has
a value for every `v`, since `k: 1` leaves one.
