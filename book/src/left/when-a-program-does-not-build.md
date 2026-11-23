# When a program does not build

What the compiler says when what is left is empty.

A program that does not build is told where, why, and when it can be seen, what to write.
An empty value names what left it empty: the statements about a name that have nothing in
common, each with its line; the two sides of an `&`; the pair no side's operator has a value
for ([Operators](../operators/README.md)); a division by zero. In a struct, the field named is the one the emptiness
starts at, not a field computed from it:

```graph
Room: { w: Int32, h: Int32, area: w * h };
k:    Room & { w: "wide", h: 4 };
```

```text
E-NEVER (line 2): in `k`, the field `w` has no value: its statements have nothing in
common: `Int32` (line 1) and `"wide"` (line 2)
```

A name or a field nothing defines is answered with the one it is a slip of (``did you mean
`width`?``), or with what the same thing is called here when the word is another language's:
`xs.length` is `xs.len`, `null` is a set with the tag `None` in it, `if` is a `match`, and
`a = 3` is `a: 3`.
