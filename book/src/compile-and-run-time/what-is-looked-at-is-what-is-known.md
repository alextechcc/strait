# What is looked at is what is known

What looking at a value sees.

Everything that looks at a value sees what the value is known to be, and no more:
reading a field, taking it apart, walking its fields ([Walking with for](../for/README.md)).
To look at more, first narrow it with a `match`.

Narrowing never throws a field away: `Point: t` is `t`, with every field `t` has. And a
value that arrives from Rust is of the Rust type of an input, with exactly that type's
fields ([Rust](../rust/README.md)), so the compiler always knows which fields a value has, even when
each is still a set of many values. What is seen is therefore the same at compile time and
as the program runs.

What the compiler knows about a value is not a field of it. A value is the set it is in,
and every field it has is one a statement writes: there is no `v.type`, and no field that
lists how the value is worked out. The REPL says what a name is known to be, and what is
left of it to work out as the program runs, when it is asked
([A REPL](../left/a-repl.md)); how a definition follows from others is in the program's
text, which a program reads as data ([The program's text as data](../library/the-programs-text-as-data.md)).
