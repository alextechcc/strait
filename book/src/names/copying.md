# Copying

The examples use `Room` and `kitchen` from [Combining](combining.md).

`..name` inside braces copies every field of that struct into them. A field written in
the same braces replaces the copied one. Anything said about the field elsewhere, in
another piece of the definition or on the other side of `&`, narrows it as usual:

```graph
origin: { x: 0, y: 0 };
above:  { ..origin, y: 5 };              // { x: 0, y: 5 }
room2:  { ..kitchen, w: 5 };             // area 20: the copied area is w * h, with the new w
Room3:  { ..Room, d: Int32, volume: area * d };
```

What is copied are the fields' statements, so a computed field follows the new values.
This is also how a default is written: copy a struct that has every field, and replace
the ones that differ.

`..` copies every statement of the braces, conditions included. In a copied statement,
the names of the copied struct's fields mean the fields of the new struct; any other name
means what it meant where it was written. `{ ..Span, lo: 9, hi: 2 }` is `never` (`Span` is
on [Conditions](conditions.md)).

`..` does not check that the copy is what the original was: a field written beside it
replaces the copied one, and is not checked against it. `{ ..kitchen, area: "big" }`
builds, and is not a `Room`. To say that a struct meets another, use `&`, which narrows.
Here `Shape` is anything with an area and a perimeter that are the same kind of number,
and `Rectangle` is a `Shape`:

```graph
number_kinds: [Rational, Float32, Float64];
NumberKind:   in number_kinds;             // one of the three sets

Shape: { number_type: NumberKind, area: number_type, perimeter: number_type };

Rectangle: Shape & {
    ..Shape,
    width:     number_type,
    height:    number_type,
    area:      width * height,
    perimeter: width * 2 + height * 2,
};
```

`..Shape` brings `Shape`'s fields, `number_type` among them, into the braces, and the
`area` and `perimeter` written there replace the copied ones. `Shape &` then checks that
the result is still a `Shape`: its `area` must still be of the type.

To use a field the other side of `&` brings without copying anything, say it in the braces:

```graph
Rectangle: Shape & {
    number_type: _,
    width:       number_type,
    height:      number_type,
    area:        width * height,
    perimeter:   width * 2 + height * 2,
};
```

`number_type: _` narrows nothing: the value already has a `number_type`, from `Shape`. It
makes `number_type` one of the names of these braces, so `width: number_type` is this
value's. A path names a field of a named set: `Shape.number_type` is any kind a `Shape`
may have, not this value's.

`number_type` holds a set: one of the three kinds of number. It does not hold a number,
which is what `number_type: Numeric` would say, since the members of `Numeric` are
numbers. A set does not remember how it was built (`Int8 | Int16` is the same set as
`Int16`), so the three kinds are kept as a list, and `in` makes "one of them".

`area` and `perimeter` are each some member of the set `number_type` holds, separately,
so a rectangle's area and perimeter can differ. `width` and `height` are always the same
kind of number, since there is one `number_type`. To choose the kind, say which set it
holds with `==`; `number_type: Float64` would say it holds a float.

```graph
FloatRect: Rectangle & { number_type: == Float64 };
my_box:    FloatRect & { width: 1.float, height: 3.float };
box_area:  my_box.area;                  // 3.0
```
