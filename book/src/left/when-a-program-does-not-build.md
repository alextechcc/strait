# When a program does not build

What the compiler says when what is left is empty.

A program that does not build is told what, where, why, and, when it can be seen, what to
write instead. Every error is told the same way, by `cargo graph lint`, by the REPL, by the
notebook and by `graph!` in Rust:

- **the headline**, one sentence: which name or value has no value, which set or rule it is
  not in (by name: the prelude's `Sound`, a struct's condition, `Int8`, a rule of the
  program), and the expression that decided it, written again with its values put in;
- **where**: the file, line and column, and the line with a caret under the place;
- **`because:`** the steps that led there, each on a line of its own: the field the emptiness
  started at, what a set of the library is;
- **`help:`** what to write instead, when there is something obvious.

A type whose `type` works out to `false` ([Rules](../for/rules.md)) names the rule it is not
in, and the values that made it false:

```graph
Span: { lo: Int32, hi: Int32, type: lo <= hi };
t:    Span & { lo: 9, hi: 2 };
```

```text
error[E-NEVER]: `t` is not `Sound`: its `type`, `lo <= hi`, is `9 <= 2`, which is false, but it needs to be in the set `true`
 --> shapes.graph:2:1
  |
2 | t:    Span & { lo: 9, hi: 2 };
  | ^
  = because: `Sound` (prelude) says every member named `type` is in the set `true`
```

A condition is told the same way: `used <= limit: true`, with `used` 12 and `limit` 10, gives
``the condition `used <= limit: true` does not hold: `used <= limit` is `12 <= 10`, which is
false, but it needs to be in the set `true` ``.

An empty value names what left it empty: the statements about a name that have nothing in
common, each with its line, or a value and the set it is not in; the two sides of an `&`; the
pair no side's operator has a value for ([Operators](../operators/README.md)); a division by
zero. A set of the library is said with its statement, since that is where its bounds are
written:

```graph
a: Int8;
a: 300;
```

```text
error[E-NEVER]: `a` has no value: `300` (line 2) is not in `Int8` (line 1)
 --> sizes.graph:1:1
  |
1 | a: Int8;
  | ^
  = because: `Int8` is `Int & >= -128 & <= 127` (prelude)
```

In a struct, the field named is the one the emptiness starts at, not a field computed from
it; the fields it emptied on the way are a step of why:

```graph
Room: { w: Int32, h: Int32, area: w * h };
k:    Room & { w: "wide", h: 4 };
```

```text
error[E-NEVER]: `k.w` has no value: `"wide"` (line 2) is not in `Int32` (line 1)
 --> rooms.graph:2:1
  |
2 | k:    Room & { w: "wide", h: 4 };
  | ^
  = because: `k.area` has no value because `k.w` has none
  = because: `Int32` is `Int & >= -2147483648 & <= 2147483647` (prelude)
```

An operator a value has no field for names the operator and the value, and says how the same
thing is written here:

```text
error[E-NO-FIELD]: `+` cannot work on `"a"`, a text, since it is not known to have the field `add`
 --> sum.graph:1:4
  |
1 | v: 1 + "a";
  |    ^^^^^^^
  = because: `+` reads the field `add` of its sides, and both must be known to have it (section 9)
  = help: texts are put together in a text with holes, `f"{a}{b}"`, or with the library's `join` (section 10)
```

A name or a field nothing defines is answered with the one it is a slip of (``help: did you
mean `width`?``), or with what the same thing is called here when the word is another
language's: `xs.length` is `xs.len`, `null` is a set with the tag `None` in it, `if` is a
`match`, and `a = 3` is `a: 3`.
