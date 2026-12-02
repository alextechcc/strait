# Conditions

Statements whose left side is not a name.

The left of `:` is a pattern ([Data structures](../data/README.md)). A condition is a pattern made only of names that
are already there, and it narrows them together: `lo <= hi: true` leaves only the values
where `lo` is at most `hi`. Nothing is named. It is a condition every value of the struct
meets:

```graph
Span: { lo: Int32, hi: Int32, lo <= hi: true };
s:    Span: { lo: 2, hi: 9 };
```

`Span: { lo: 9, hi: 2 }` is `never`. A field's own set may also mention the other
fields: `Window: { from: Int32: <= to, to: Int32 };`.

**A named check.** The same check can be a field, read like any other. The prelude's
`Checked` is a struct whose `valid_if` is `true`, and nothing else:

```graph
Checked: { valid_if: true };  // the prelude
Span:    Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };
s:       Span: { lo: 2, hi: 9 };  // s.valid_if is true
```

`Span` says its `valid_if` is `lo <= hi`, and `Checked` says it is `true`: two statements
about one field, which must agree, so a span whose `lo` is above its `hi` has a field with
no value, and is empty. Both forms refuse the same spans; the named one can also be read,
and `s is Checked` asks it. The error names the condition and its values:

```text
t: Span: { lo: 9, hi: 2 };
error[E-NEVER]: `t` is not `Checked`: its `valid_if`, `lo <= hi`, is `9 <= 2`, which is false, but it needs to be in the set `true`
  = because: `Checked` (prelude) says `valid_if` is in the set `true`
```

A checked type built on another keeps both checks: `Small: Span: Checked: { valid_if: hi -
lo <= 10 }` has two statements that its `valid_if` is a condition and two that it is
`true`, so both conditions must hold. Conditions that must be read one by one are fields
with names of their own: `Box: Checked: { w: Int32, h: Int32, wide: w > 0, tall: h > 0,
valid_if: wide and tall }`. In Rust, a check that depends on an input is a test at the door:
`new` refuses the inputs that make it `false` ([Structs Rust runs](../rust/structs-rust-runs.md)).

**A path narrows the name it starts at.** A condition whose left reads fields of a name,
`a.b.c: X`, leaves the values of `a` whose `b.c` is in `X`. For a struct, that is one more
piece of `a`'s definition, `a: { b: { c: X } }`, with `X` read where the condition is
written, and it combines with the other pieces as any piece does
([Saying it in pieces](../names/saying-it-in-pieces.md)): it narrows `b` where `a` writes
it, and adds it where `a` has none.

```graph
server: { port: Int32, log: { level: 0..=3, to: Str } };
server.log.level: 2;
level: server.log.level;  // 2
```

`server.log.level: 2;` says what `server: { log: { level: 2 } };` would, and a condition
that leaves nothing, `server.log.level: 7;`, does not build.

A path through `build`, the field the postlude names for how a definition is made, says
something else: `App.build.memoize: Memoized;` is a setting of the name `App`, not a
condition on its values, so it narrows nothing, and a struct made from `App` does not get it
(a definition says for itself what Rust sees of it and how it is made). It reads the same for
any name the file sees: a struct, a set that is not one (`Count.build.visible: true;`), or a
name of an included file. Settings are written beside the definition, or later, as a
profiler would ([What the compiler makes](../rust/what-the-compiler-makes.md)).

The name is found as any name is ([Where a name is looked for](../names/where-a-name-is-looked-for.md)):
a field of the braces, a name of the file, a name of a file it includes, or a name of the
prelude. Wherever that name is written, the condition is one more piece of it, for the whole
program, as two statements about one name in one file are. That is how a library gives an
operator a meaning for its own sets: `operators.mul: { pair: … for pair in { left: Number,
right: Quantity } };` is one more piece of the prelude's `operators`, and every `*` of the
program reads it ([Operators](../operators/README.md)). A path to a field every value of a kind
has (`len`), or through a list, a number or a value that arrives while the program runs, is
checked as written, as is any other condition: it must hold for the values its names have,
and the compiler does not work backwards from it (`b + 1: 10` does not make `b` 9:
[Built with limits](../limits/built-with-limits.md)).

**At the top of a file.** A file is a struct, and a condition written at its top narrows
its names as one in braces narrows the fields: `server.log.level: 2;` above is written at
the top of the file. A condition there that cannot be seen to hold does not build.
