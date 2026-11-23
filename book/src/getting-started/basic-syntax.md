# Basic syntax

The first thing to write is a statement. This page shows what one is; the pages after it show the values and patterns that go on its right.

A statement is `name: pattern;`. It says the name lies in the set the pattern writes.

```graph
answer:   42;
greeting: "hello";
ratio:    1 / 3;           // exact: one third, not 0.333…
```

Statements are not run in order, so they may come in any order and refer to each other.
Comments are `//` to the end of the line. Comments that are kept, `///` and `//!`, are
[Doc comments](doc-comments.md).

`value -> name;` is the same statement written the other way round, for when that reads
better: `answer + 1 -> after;` is `after: answer + 1;`.
