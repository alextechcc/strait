# Combining

The examples use `Point` from [Structs say what is known](../structs/structs-say-what-is-known.md).

`:` narrows: what it chains is in all of them. For structs, that is every struct that meets
both sides, so it has the fields of both:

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
`area` is 12. Fields may be given a few at a time:

```graph
wide: Room: { w: 10 };                  // still waits for h
hall: wide: { h: 2 };                   // area 20
```

A value that does not fit leaves nothing: `Room: { w: "wide" }` is `never`.

The two sides of `:` do not see each other's fields. To use another struct's fields inside
braces, copy them with `..` ([Copying](copying.md)), or name one with a path: `Room.area`.

`.` binds more tightly than `:`, so reading a field of a combination takes parentheses:
`(Room: { w: 3, h: 4 }).area`.
