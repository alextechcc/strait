# Copying

The examples use `Room` and `kitchen` from [Combining](combining.md).

`..name` inside braces copies every field of that struct into them. A field written in
the same braces replaces the copied one. Anything said about the field in another piece of
the definition narrows it as usual:

```graph
origin: { x: 0, y: 0 };
above:  { ..origin, y: 5 };   // { x: 0, y: 5 }
room2:  { ..kitchen, w: 5 };  // area 20: the copied w * h, with the new w
Room3:  { ..Room, d: Int32, volume: area * d };
```

What is copied are the fields' statements, so a computed field follows the new values.
This is also how a default is written: copy a struct that has every field, and replace
the ones that differ.

## Names inside the copy's braces

The fields `..` copies are names in its braces, as the fields written there are: in
`{ ..defaults, label: f"{size}" }`, `size` is the copied `size`. One name is not: the name
written after `..` keeps the meaning it has outside the braces, everywhere in them. So the
value copied can be read beside the copy, as in Rust's `Point { x: p.x + 1, ..p }` or
JavaScript's `{ ...p, x: p.x + 1 }`:

```graph
node:  { node: 1, n: 10 };
moved: { ..node, n: node.n + 1 };  // n 11: `node` is the value copied
inner: moved.node;                 // 1: the copied field is still a field of the result
```

For a path, `..a.b`, the name is its first, `a`. A field the braces write of that spelling
is a name there, as any field written is. This is what lets a `Machine`'s step be written
`{ ..before, total: before.total + p.amount }` ([Machines](../state/machines.md)), though the
value before has a field `before` of its own.

`..` copies every statement of the braces, conditions included. In a copied statement,
the names of the copied struct's fields mean the fields of the new struct; any other name
means what it meant where it was written. `{ ..Span, lo: 9, hi: 2 }` is `never` (`Span` is
on [Conditions](conditions.md)).

## Copying, then checking

`..` does not check that the copy is what the original was: a field written beside it
replaces the copied one, and is not checked against it. `{ ..kitchen, area: "big" }`
builds, and is not a `Room`. To say that a struct meets another, put the other on the left
of `:` ([Combining](combining.md)), which checks every field of the braces against it, the
copied ones included. That is how usual values are written: the usual values are a plain
struct, copied in with `..`, and the struct they are for checks them:

```graph
Size:            "sm" | "md" | "lg";
Button:          { size: Size, label: Str, class: f"btn btn-{size}" };
button_defaults: { size: "md" };

save: Button: { ..button_defaults, label: "Save" };            // size "md"
big:  Button: { ..button_defaults, size: "lg", label: "Go" };  // size "lg" replaces "md"
```

`..button_defaults` fills the fields the braces do not write, as Rust's struct update
(`Button { label, ..defaults }`) does; a field written beside it replaces the copied one;
and `Button:` checks every field of the result. `Button: { ..button_defaults, size: "huge"
}` is refused at `size: "huge"`, which is not a `Size`, as an error naming the field and
both sets.

## Building on a struct

Here `Shape` is anything with an area and a perimeter that are the same kind of number,
and `Rectangle` is a `Shape`:

```graph
number_kinds: [Rational, Float32, Float64];
NumberKind:   in number_kinds;  // one of the three sets

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape: {
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};
```

`Shape`'s fields are names inside the braces on the right of `Shape:`, so `width:
number_type` is this value's `number_type`, with nothing copied. The `area` and `perimeter`
written there narrow `Shape`'s: each must still be of the type. A path names a field of a
named set: `Shape.number_type` is any kind a `Shape` may have, not this value's.

`number_type` holds a set: one of the three kinds of number. It does not hold a number,
which is what `number_type: Numeric` would say, since the members of `Numeric` are
numbers. A set does not remember how it was built (`Int8 | Int16` is the same set as
`Int16`), so the three kinds are kept as a list, and `in` makes "one of them".

`area` and `perimeter` are each some member of the set `number_type` holds, separately,
so a rectangle's area and perimeter can differ. `width` and `height` are always the same
kind of number, since there is one `number_type`. To choose the kind, say which set it
holds with `==`; `number_type: Float64` would say it holds a float.

```graph
FloatRect: Rectangle: { number_type: == Float64 };
my_box:    FloatRect: { width: 1.float, height: 3.float };
box_area:  my_box.area;  // 3.0
```
