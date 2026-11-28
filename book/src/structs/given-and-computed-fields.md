# Given and computed fields

Fields written from other fields of the same struct, after [Structs say what is known](structs-say-what-is-known.md).

A field may be written from the other fields of its struct:

```graph
room:      { w: 3, h: 4, area: w * h };
room_area: room.area;  // 12
```

`w` and `h` are **given**. `area` is **computed**: it follows from the others. It is an
ordinary field, and its statement says it is exactly `w * h`.

**Inside a struct, a field's name means what that field holds.** A statement in the braces
that names a field means what that field holds in the same value. That goes for a field of
this struct, of a struct around it, and a path starting from one, like `p.y`. A name
defined outside every struct, like `Int32` or `Adult`, means its whole set.

**A field nobody narrows is its set.** `body: Str | None`, with nothing more said, holds the
set `Str | None`: it is not one text or `None` to be given later. Narrowing says more
(`T: { body: "milk" }`); nothing else does. A field written from it holds the same set:

```graph
T: { a: Int32, b: a, c: a - b };  // b is what a holds, so c is always 0
```

`b` is not some other `Int32`: it is what `a` holds, the same set, so `a - b` is 0
whatever `a` is narrowed to. A computation over a set is the set of what it gives (`a + 1`
is every `Int32` plus one), written as what is left ([Seeing what is left](../left/README.md)).
A `match` on a set gives each arm the part of what is still left that its pattern holds,
in order, and is the union of what the arms give ([Match](../match/README.md)); `x is P` is
`true` when all of `x` is in `P`, `false` when none of it is, and `true | false` otherwise:

```graph
Note:  { body: Str | None, out: match body { b: Str => b, _ => "" } };
empty: Note: {};                // empty.out is Str | "": `b` is the `Str` part, `_` gets `None`
milk:  Note: { body: "milk" };  // milk.out is "milk"
```

A program Rust runs gives some of these fields their values: they are its inputs
([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)).

Two things follow for every struct with computed fields:

- **A computed field is worked out from what it is given as it is.** In
  `{ w: Int32, h: Int32, area: w * h }`, once `w` is 3 and `h` is 4, `area` is 12. It is
  never some other product of two `Int32`s.
- **A struct with an empty field is empty.** A struct with fields nobody narrows is the
  set of its narrowings, and it has a value when some narrowing of those fields leaves one.
  Every statement in its braces, given or computed, is something each narrowing meets. `{ n: Int32, small: Int8: n }` is the structs whose
  `n` is an `Int8`, the same set as `{ n: Int32, n is Int8: true, small: n }`. Given 300
  there is no such struct, so `small: { n: 300 }` does not build, and nor does reading its
  `n`. A struct held in a field, or as a member of a list, is a value like any other: if it
  is empty, so is what holds it. Nothing is wrong with the definition itself: only some
  narrowings leave nothing. (Reading a field is another question: `Note: { … out: match
  body { b: Str => b } }` has a value, `Note: { body: "x" }`, but `(Note: {}).out` has
  none, since no arm takes the `None` part of `Str | None`.)

A field may hold a struct whose own fields are still open, like an operator's `left` and
`right` ([Operators](../operators/README.md)). Such a field holds a set of structs, and it is empty only when no
narrowing of those fields leaves a value. What it says about its own open fields narrows it,
not the struct that holds it: `{ v: Int32, scale_by: { k: Int32, value: Int8: k } }` has
a value for every `v`, since `k: 1` leaves one.
