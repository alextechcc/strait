# Saying it in pieces

One definition, written as several statements. The example is `Rectangle` and `Shape` from [Copying](../set-operations/copying.md), written in pieces.

Several statements about one name are one definition written in pieces. For a struct, the
pieces share a scope, since they are one definition, so a definition can be split up:

```graph
Rectangle: Shape: { width: number_type, height: number_type };
Rectangle: { area: width * height };
Rectangle: { perimeter: width * 2 + height * 2 };
```

Pieces are symmetric: none refines another, and their order does not matter. A piece
narrows what the other pieces say, so in `B: { ..A }; B: { x: 2 };` the second piece does
not replace the copied `x`, it narrows it, and with `A`'s `x` being 1, `B.x` is `never`.
Only the `:` inside one statement has a direction ([Combining](../set-operations/combining.md)):
`Shape:` refines the braces of the first piece, which are checked against it.

A name in any piece may be a field written in any piece or copied into one with `..`. The
fields that a `:` brings are names only in the braces on its right: `number_type`, which
`Shape:` brings to the first piece, is not a name in the other two. A piece that needs it
says `Shape:` too.
