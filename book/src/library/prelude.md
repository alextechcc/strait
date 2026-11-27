# The prelude

Every program begins as if it included one file, the **prelude**
(`crates/graph-compiler/src/book/graphlang.graph`; the word is Rust's, for what every crate
sees without naming it). Its names are seen everywhere, and a name a program defines hides
the prelude's name of the same spelling in that program only
([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

The prelude is written in the language. What the compiler provides beside it (the fields of
numbers and texts listed in [What a value already has](what-a-value-already-has.md), and
`graph`) is listed where it is used, with the reason the language cannot write it. A struct's
fields are not one of them: `for` walks a struct.

It names the operators a value has (`Add`, `PartialOrd`, …) and the laws they keep
(`Ring`, `Field`, `TotalOrder`, …), with `holds` to try the laws on known values
([Operators and their families](../operators/families.md)).

It states the sets of numbers as patterns (`Int: Rational: % 1 == 0;`, with the Rust form of
each sized one), and the default module's rule, `Sound`: every struct written in a program
has a `type` that is `true` when it has one ([Rules](../for/rules.md)).

This is the whole file, as the compiler reads it:

```graph
{{#include ../../../crates/graph-compiler/src/book/graphlang.graph}}
```

The event system follows it, in a file of its own read with it as one library,
`events.graph` ([State](../state/README.md)):

```graph
{{#include ../../../crates/graph-compiler/src/book/events.graph}}
```
