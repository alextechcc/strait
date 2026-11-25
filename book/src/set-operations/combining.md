# Combining

The examples use `Point` from [Structs say what is known](../structs/structs-say-what-is-known.md).

`A: B` is what is in both `A` and `B`, and it has a direction: `B` **refines** `A`. It may
say more about `A`, and it may not contradict it. For structs, that is every struct that
meets both sides, so it has the fields of both:

```graph
origin_x: Point: { x: 0 };              // the Points whose x is 0
named:    Point: { name: Str };         // the Points that also have a name
```

Giving the fields of a struct with computed fields is the same thing:

```graph
Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room: { w: 3, h: 4 };
size:    kitchen.area;                   // 12
```

`kitchen` is every `Room` whose `w` is 3 and whose `h` is 4. There is only one, and its
`area` is 12. Fields may be given a few at a time, each `:` refining what is before it:

```graph
wide: Room: { w: 10 };                  // still waits for h
hall: wide: { h: 2 };                   // area 20
```

## The right side only narrows

Three things follow from the direction.

**A field the left side says something about may only be narrowed.** What the braces write
for it must leave something of what the left says, and must not be wider. Either mistake is
an error at the field, naming it and both sets:

```text
loft: Room: { w: "wide", h: 3 };
error[E-NARROW]: `Room` says `w` is `Int32`, and `"wide"` is not in it: `:` narrows what is on its left, and nothing would be left
  = because: `Room: { … }` refines `Room`: what is on the right may only narrow `w`

lab: Room: { w: Int, h: 3 };
error[E-NARROW]: `Room` says `w` is `Int32`, and `Int` is wider: `:` narrows what is on its left, and may not widen it
  = because: `Room: { … }` refines `Room`: what is on the right may say more about `w`, not less
  = help: write a set inside `Int32`, or leave `w` out to keep `Int32`
```

The right side is read inside the left: `Room: { w: > 0 }` is a narrowing, though `> 0`
alone holds fractions and numbers too large for an `Int32`. It is the `Int32`s above zero.
Writing the same set again (`w: Int32`) is allowed, and says nothing new. A value is never
wider than a set: one not known yet (`unit: u`, with `u` some `Unit`) fits it, or is tested
against it where it is given.

The same holds for a value: `hall: wide: { w: 3 }` is refused at `w: 3`, since `wide` says
`w` is 10. Written the other way round, with the definition on the right, the check goes
the wrong way too: `x: { w: 3, h: 4 }: Room` says `w` is any `Int32` after saying it is 3,
and is refused. The definition comes first: `x: Room: { w: 3, h: 4 }`.

**The right side may add fields the left does not write**, since a struct says nothing
about the fields it does not write ([Structs say what is
known](../structs/structs-say-what-is-known.md)). `named` above is a `Point` that also has a
`name`. A struct that should have no other fields says so, and then adding one is an error
with "did you mean" ([Saying a struct has no other
fields](../structs/saying-a-struct-has-no-other-fields.md)). A field added that nothing reads
is most likely a slip, and the compiler warns, with the field it may have meant
([Warnings](../left/when-a-program-does-not-build.md#warnings)).

**Inside the right side's braces, the left side's fields are names**, as the braces' own
fields are:

```graph
Base:    { n: Int32, twice: n * 2 };
Counter: Base: { next: twice + 1 };      // `twice` is Base's field, of this value
c:       Counter: { n: 4 };
c_next:  c.next;                         // 9
```

`twice` in `Counter`'s braces is the field of the value being described, as if the braces
had written it, and so it is in every struct written inside them too. Only the left of this
`:` brings names: a field that another statement about `Counter` brings with its own `:` is
not a name here, and the braces on the left of a `:` do not see the fields of its right.

A field of the left hides a name of the same spelling outside, as a field the braces write
does ([Where a name is looked for](../names/where-a-name-is-looked-for.md)). `^name` is the
one it hides: in `Above5: { value: Int32: > 5, repr: (format: { text: "{}", with: [^value]
}).value }`, `value` inside `format`'s braces is `format`'s own `value`, and `^value` is
`Above5`'s. To name one field of another struct, use a path: `Room.area`.

## A chain, and pieces

A chain reads left to right: in `a: Int32: > 0: 3`, each set refines what is before it.
Several statements about one name are different: they are pieces of one definition
([Saying it in pieces](../names/saying-it-in-pieces.md)), none refines another, and their
order does not matter. Only the `:` inside a statement has a direction. When both orders of
a `:` build, they are the same set; what differs is which is refused, and where.

`.` binds more tightly than `:`, so reading a field of a combination takes parentheses:
`(Room: { w: 3, h: 4 }).area`.
