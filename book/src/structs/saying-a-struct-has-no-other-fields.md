# Saying a struct has no other fields

A struct that says all of its fields, written with the prelude's `Closed`.

A struct says nothing about fields it does not write ([Structs say what is
known](structs-say-what-is-known.md)), and the right of `:` may add fields
([Combining](../set-operations/combining.md)), so a misspelt field given to it is one more
field: `Room: { widht: 3, h: 4 }` builds, its `area` waits for a `width` nobody gives, and
the compiler can only warn that nothing reads `widht`. A struct that should have its own
fields and no others says so with `Closed`, and then an added field is an error:

```graph
Point: Closed[{ x: Int32, y: Int32 }];
Room:  Closed[{ width: Int32, h: Int32, area: width * h }];

p:       Point: { x: 1, y: 2 };     // fine
kitchen: Room: { width: 3, h: 4 };  // fine: its area is 12
```

```text
q: Point: { x: 1, yy: 2 };
error[E-NEVER]: `q` is given a field `yy`, and `Point` has no field of that name
 --> 1:19
  |
1 | q: Point: { x: 1, yy: 2 };
  |                   ^^
  = because: `Closed` (prelude) says there is no member named `yy`
  = because: its fields are `x`, `y`
  = help: did you mean `y`?
```

The error is where the field is given, wherever that is: in a list member
(`ps: [Point; _]`, then `ps: [{ x: 3, z: 4 }]` names `ps[0]`), in a component, or in a
struct given as a field. Reading a field that is not there is the usual error
(`p.colour`: nothing says `p` has a field `colour`).

## What `Closed` is

`Closed` is written in the [prelude](../library/prelude.md), as a [rule](../for/rules.md)
whose key is the struct it closes:

```graph
Closed[shape: {}]: match [..[n for [n, _] in shape.fields], ..every_struct] { names => shape: { fields[
    k: Str
]: match k { in names => _, _ => never } } };
```

`names` are the names of the fields `shape` writes, its computed fields included, walked
through `shape.fields` ([Reading a field by its name](../data/reading-a-field-by-its-name.md)),
and the names every struct has (`every_struct`, `self`). The member at `shape` is `shape`
narrowed by a rule over every field name, written after `fields` in braces: a field whose name
is one of `names` may be anything else `shape` says, and any other field is `never`. A field
that is `never` has no value, so a struct given one is empty, and the rule is named in the
error. A rule that says a name is `never` also says there is no field of that name: reading it
is an error, as for any field that is not there.

Nothing new is in the core beyond `fields` itself: structs stay open, and `Closed` is a
definition any program could have written. A rule's names may be any set of texts that cannot
be listed, `Str` narrowed as well: `Point: { x: Int32, y: Int32, fields[k: Str: != "x": !=
"y"]: never }` is the same rule written by hand.

**Why the struct is a key.** It would be shorter to narrow by `Closed` directly, `Point:
Closed: { x: Int32, y: Int32 }`, with `Closed` walking the fields of the value it narrows.
That cannot mean "these fields". `:` has a direction
([Combining](../set-operations/combining.md)), but what it orders is what may be said, not
what the value is: `Point: { x: 1, yy: 2 }` is one value with three fields, and a walk of its
`fields` finds `yy` among them ([The whole value: `self`](../names/naming-the-value.md)),
whichever braces wrote it. Nothing inside a set can tell the fields of its definition from
those given later. The fields that are allowed have to be held apart from the value they are
about, and that is the key, `Closed[{ x: Int32, y: Int32 }]`.

## Adding fields

A struct narrowed by `Closed` has no field it does not write, so `Point: { name: Str }` is
refused, and so is a copy, `{ ..Point, name: Str }`: a copy holds the rule too. A wider
struct is `Closed` of a wider struct. Keep the open one under a name of its own:

```graph
Shape: { x: Int32, y: Int32 };
Point: Closed[Shape];
Named: Closed[{ ..Shape, name: Str }];
n:     Named: { x: 1, y: 2, name: "start" };
```

## Choosing between them

Two structs narrowed by `Closed` with different fields have no value in common: a value of
one has a field the other says is `never`. So in a `match` between them no value fits two
arms, and the order of the arms does not matter ([Arms over structs](../match/arms-over-structs.md)):

```graph
Circle: Closed[{ r: Int32 }];
Square: Closed[{ side: Int32 }];
area: {
    shape: Circle | Square,
    value: match shape { c: Circle => c.r * c.r * 3, s: Square => s.side * s.side },
};
```

Without `Closed`, `{ r: 1, side: 2 }` is both a `Circle` and a `Square`, and takes the first
arm: the `match` builds either way, and `Closed` only makes the order of its arms not
matter.

## In Rust

Nothing of the rule is left. An input `p: Point` is `pub struct Point { pub x: i32, pub y:
i32 }`, as it is without `Only` (a value Rust gives has exactly its type's fields), and
`shape: Circle | Square` is an `enum` of the two structs, with no tag in the data.
