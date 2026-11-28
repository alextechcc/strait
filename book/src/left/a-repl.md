# A REPL

The same compiler used a line at a time.

Since a program, its types and what is left of it are all written in the language, the
same compiler can be used a line at a time: a REPL, where you type statements and ask
about names.

```graph
> Adult: Int: >= 18;
> Adult                       // a set is shown as what it is
Int: >= 18
> age: Adult;
> age + 1                     // a set, worked out from the set `age` holds: shown as what is left
age + 1, where age: Int: >= 18
> age: 30;
> age + 1
31
> (trip / time).amount        // with [Case study: units](../units/README.md) loaded
50
> (trip / time).unit.short_name
"km/h"
```

- **A line is a statement added to the program**, and an expression on its own is a
  question about it. The answer is what is left ([Seeing what is left](README.md)): a value when everything
  it needs is known, and otherwise what is left of it, with what is known about it: a name
  nobody narrows is its set, and what is worked out from it is a set too.
  It is the value itself, written in the language with the view of [The library](../library/README.md) (the data
  fields, one depth at a time within a size), not its `display` or `repr`: those are
  fields like any other, and you see them by asking for them. A question that narrows is
  written in parentheses, `(Int8: > 200)`: a line that starts `name: …` is a statement
  about `name`, as in a file.
- **A statement about a name already given narrows it, as anywhere else.** `age: 30`
  after `age: Adult` says more about `age`. It does not replace it. To change your mind,
  the REPL takes a statement back, which a program never does.
- **A line's warnings are told under it** (`warning W-RANGE-MEMBER: …`), after the answer to
  a question; a statement that builds is still added. A `// silence: W-…` comment at the end
  of the line is kept with it and silences them, as in a file
  ([Silencing a warning](when-a-program-does-not-build.md#silencing-a-warning)); any other
  comment is left out.
- **Rust is the edge.** The language, the library and stores written in it all run in
  the REPL. A Rust function named with `extern`, or a store that is your own Rust type,
  needs that Rust compiled first and loaded, so a REPL that only has the language itself
  shows such names as waiting.

To inspect an inferred result set without giving a computation its inputs, use the REPL
command `:type expression`. It reads each name nobody narrows as one value given later, as
what is left for Rust does: it shows every value the expression may be once its inputs are
given, where the expression on its own is worked out from their sets. `:assert-type expression = expected_set` checks that the compiler
can prove the inferred and expected sets contain the same values; it reports an error when
they differ or the compiler cannot prove the relationship. These are REPL commands, not
fields or annotations in the language: checking the inferred set does not narrow the result.
