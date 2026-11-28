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

The same check can be named: `Span: { lo: Int32, hi: Int32, type: lo <= hi };` computes it
as the field `type`, which the prelude's rule says is `true` ([Rules](../for/rules.md), "The
default module's rule"). Both refuse the same spans; the named one can also be read.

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
that leaves nothing, `server.log.level: 7;`, does not build. So a struct's build settings
can be narrowed later, beside it, as a profiler would: `App.build.memoize: Memoize;`
([What the compiler makes](../rust/what-the-compiler-makes.md)).

The name is one the condition's own scope writes: a field of the braces, or a name of the
file. A path from a name of an included file, or to a field every value has (`len`,
`graph`), or through a list, a number or a value that arrives while the program runs, is
checked as written, as is any other condition: it must hold for the values its names have,
and the compiler does not work backwards from it (`b + 1: 10` does not make `b` 9:
[Built with limits](../limits/built-with-limits.md)).

**At the top of a file.** A file is a struct, and a condition written at its top narrows
its names as one in braces narrows the fields: `server.log.level: 2;` above is written at
the top of the file. A condition there that cannot be seen to hold does not build.
