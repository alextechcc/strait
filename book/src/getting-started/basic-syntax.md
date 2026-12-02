# Basic syntax

A program is made of statements, so a statement is what to write first. This page shows what one is; the pages after it show the values and patterns that go on its right.

A statement is `name: pattern;`. It says the name lies in the set the pattern writes.

```graph
answer:   42;
greeting: "hello";
ratio:    1 / 3;  // exact: one third, not 0.333…
```

Statements are not run in order, so they may come in any order and refer to each other.
Comments are `//` to the end of the line. Comments that are kept, `///` and `//!`, are
[Doc comments](doc-comments.md). One comment at the end of a line means something to the
compiler: `// silence: W-…` names warnings it is not to give for that line
([Silencing a warning](../left/when-a-program-does-not-build.md#silencing-a-warning)).

A statement is always written name first: `after: answer + 1;`. (There was once a second
form written the other way round, `answer + 1 -> after;`. It is gone: `:` is the one way to
say what a name is.)

`:` is the only narrowing operator, and it chains: `x: Int32: >= 0;` narrows `x` by `Int32`
and then by `>= 0`. Where a chain stands says whose it is. As a statement (of a file, or a
field in braces), it narrows the name it starts with. Anywhere else (in parentheses, as a
member of a list, as an arm's result) it narrows only its own value:
`(Room: { w: 3, h: 4 }).area` gives a `Room` its fields and reads `area`, and says nothing
about the name `Room`. In a pattern it narrows the part the pattern looks at:
`n: Int: > 5 => n + 1` ([Taking apart](../data/taking-apart.md)). `:` is looser than every
other operator, `|` included: write `(Int: >= 0) | Str` for "a whole number from 0 up, or a
text".

## Names

A name is letters, digits and `_`, not starting with a digit: `answer`, `Point`,
`hotel_cost`. A name that holds other characters is written in double quotes, as in JSON:
`"data-row"`. A quoted name is the plain name with the same text, so `"title"` is `title`.
It is read with `.` like any other (`row."data-row"`). Outside quotes `-` is always
subtraction: `data-row` is `data` minus `row`.

```graph
row:   { "data-row": "4", "title": "Home" };
key:   row."data-row";  // "4"
title: row.title;       // "Home": "title" is title
label: { for: "email", text: "Your email" };
which: label.for;  // "email"
```

The words of the language ([Patterns](patterns.md)) are not names, except straight before the
`:` of a statement: there the word is the name being given, as `label`'s `for` is above, and
it is read with `.` (`label.for`). A name is never chosen to suit a target language: the Rust
`graph!` writes for `{ type: "checkbox" }` names the field `r#type`.
