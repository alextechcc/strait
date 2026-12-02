# The prelude

Every program is compiled inside one file, `graphlang.graph`
(`crates/graph-compiler/src/book/graphlang.graph`): the **prelude**, then the program, then
the **postlude**. The prelude (the word is Rust's, for what every crate sees without naming
it) is what every program has. Its names are seen everywhere, and a name a program defines hides
the prelude's name of the same spelling in that program only
([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

The prelude is written in the language. What the compiler provides beside it (the fields of
numbers and texts listed in [What a value already has](what-a-value-already-has.md)) is
listed where it is used, with the reason the language cannot write it. A struct's
fields are not one of them: `for` walks a struct.

It names the operators a value has (`Addable`, `Comparable`, …) and the laws they keep
(`Ring`, `Field`, `TotalOrder`, …), with `holds` to try the laws on known values
([Operators and their families](../operators/families.md)).

It states the sets of numbers as patterns (`Int: Rational: % 1 == 0;`, with the Rust form of
each sized one), and `Checked`, the struct a type narrows to check its values
([Conditions](../set-operations/conditions.md)). No rule is given to every struct
([Rules](../for/rules.md)).

The program comes in as two files read as one, `main.graph` and its tuning file
`tuning.graph`, one struct:

```text
include ["main.graph", "tuning.graph"] as main;
```

`main.app` is the program's `app`, the very value the program has: nothing is worked out
twice. `main.graph` is the program being compiled; `tuning.graph` is more statements of it,
which say how it is made, where a host was given one ([A tuning
file](../rust/what-the-compiler-makes.md#a-tuning-file)). The **postlude** reads the program through `main` and says how it is to be made, as
data the Rust generator obeys. Its parts are fields of one struct, `postlude`, so a program
sees two names from it, `main` and `postlude`, and its own name of either spelling hides the
library's. Its parts are **passes**: each is given what the generator asks about (a
definition's settings, its `build`; the facts the generator found, such as how a field reads
a list that grows) and reads of the program only its names, its `mode` and its `passes`:
what Rust sees (`visible`), the Rust type that keeps a set's values (`rust`), how a struct
Rust runs keeps its steps (`keeping`, from `memoize`), how it runs its walks (`parallel`),
which of its steps are named (`inlining`), whether a rule that reads its own members a few
keys back is worked out in a loop over that window (`folds`, `members`), and what is stored
of each list that grows as the program runs (`kept`, the keep policy) ([What the compiler
makes](../rust/what-the-compiler-makes.md#how-a-definition-is-made-build)). A pass may warn
(`W-KEEPS-ALL`, `W-FLOAT-ORDER`): the warning is told at the line of what it is about. The
three parts are one library: none comes before another, and the postlude is worked out only
when the generator reads it.

This is the whole file, as the compiler reads it:

```graph
{{#include ../../../crates/graph-compiler/src/book/graphlang.graph}}
```

The event system follows it, in a file of its own read with it as one library,
`events.graph` ([State](../state/README.md)):

```graph
{{#include ../../../crates/graph-compiler/src/book/events.graph}}
```
