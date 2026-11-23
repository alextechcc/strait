# Saying it in pieces

The example is `Rectangle` and `Shape` from [Copying](../set-operations/copying.md), written in pieces.

Several statements about one name are one definition written in pieces. For a struct, the
pieces share a scope, since they are one definition, so a definition can be split up:

```graph
Rectangle: Shape & { ..Shape, width: number_type, height: number_type };
Rectangle: { area: width * height };
Rectangle: { perimeter: width * 2 + height * 2 };
```

A piece narrows what the other pieces say, as `&` does: in `B: { ..A }; B: { x: 2 };` the
second piece does not replace the copied `x`, it narrows it, so with `A`'s `x` being 1,
`B.x` is `never`. A name in any piece may be a field written in any piece or copied into
one with `..`. A field that only `&` brings is used by saying it: `number_type: _`.
