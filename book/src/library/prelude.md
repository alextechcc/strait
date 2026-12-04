# The prelude

Every program is compiled inside one file, `graphlang.graph`
(`crates/graph-compiler/src/book/graphlang.graph`): the **prelude**, the program and the
**postlude**. The prelude (the word is Rust's, for what every crate sees without naming
it) is what every program has. Its names are seen everywhere, and a name a program defines hides
the prelude's name of the same spelling in that program only
([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

`graphlang.graph` itself is short: it includes the files the library is written in, read
with it as one file, so every program sees the names of all of them and a statement in any
of them may read a name of any other. The prelude is in the folder `prelude/`, a file for
each kind of value it is about:

| File | What it holds |
| --- | --- |
| `prelude/sets.graph` | the ids (`None`, `Less`, …), `Failure` and `Err`, `Entity`, `Checked`, `Union` |
| `prelude/numbers.graph` | the sets of numbers (`Int`, `Int32`, `Within`, …), Bools, the exact arithmetic the library writes, `numeral` and `Literal` |
| `prelude/floats.graph` | Rust's floats, `F64` and `F32`, and their arithmetic (IEEE 754) |
| `prelude/operators.graph` | what the operators mean (the tables `operators.add`, …), their families and laws, and their syntax |
| `prelude/lists.graph` | `List` (a record with entries at `0..len`), `NonEmpty`, and the fields every list has, `zip`, `inserted`, `run`, `Map`, `OrderedMap`, `ListChanges` |
| `prelude/text.graph` | `join`, `split`, `replace`, `starts_with`, `contains`, `format`; `Template` and `Html` |
| `prelude/structs.graph` | `self`, `every_struct`, `equal_by_fields`, `ordered_by_fields`, `Closed`, `same` |
| `prelude/program.graph` | a program's text as data (`SyntaxFile`, `SyntaxStatement`, …) |

Beside it are the postlude (`postlude.graph`), which includes the program where it reads it,
the event system (`events.graph`), the parser
written in the language (`parse.graph`) and the tools over a program's text
(`tooling.graph`).

The prelude is written in the language. What the compiler provides beside it (the fields of
numbers and texts listed in [What a value already has](what-a-value-already-has.md)) is
listed where it is used, with the reason the language cannot write it. A struct's
`fields`, its fields seen as entries, is one of them, the one member the core gives every
struct (designer, 2026-12-03, "for now"): which fields a struct has cannot be said in the
language ([Reading a field by its name](../data/reading-a-field-by-its-name.md)).

It names the operators a value has (`Addable`, `Comparable`, …) and the laws they keep
(`Ring`, `Field`, `TotalOrder`, …), with `laws_hold` to try the laws on known values
([Operators and their families](../operators/families.md)).

It states the sets of numbers as patterns (`Int: Rational: % 1 == 0;`, with the Rust form of
each sized one), and `Checked`, the struct a type narrows to check its values
([Conditions](../set-operations/conditions.md)). No rule is given to every struct
([Rules](../for/rules.md)).

The program comes in as two files read as one, `main.graph` and its tuning file
`tuning.graph`, one struct, at the top of `postlude.graph`:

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

This is `graphlang.graph`, as the compiler reads it:

```graph
{{#include ../../../crates/graph-compiler/src/book/graphlang.graph}}
```

`prelude/sets.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/sets.graph}}
```

`prelude/numbers.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/numbers.graph}}
```

`prelude/floats.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/floats.graph}}
```

`prelude/operators.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/operators.graph}}
```

`prelude/lists.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/lists.graph}}
```

`prelude/text.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/text.graph}}
```

`prelude/structs.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/structs.graph}}
```

`prelude/program.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/prelude/program.graph}}
```

The postlude, `postlude.graph`:

```graph
{{#include ../../../crates/graph-compiler/src/book/postlude.graph}}
```

The event system, `events.graph` ([State](../state/README.md)):

```graph
{{#include ../../../crates/graph-compiler/src/book/events.graph}}
```
