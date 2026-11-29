# The program's text as data

`5 + 5` and `10` are one value: a program never tells them apart. What tells them apart is
the text, and the library writes a program's text as data too: a file is a `SyntaxFile`, its
statements `SyntaxStatement`s, and each part of a statement a value of the form of its kind,
`SyntaxOp` for `a + b`, `SyntaxName` for `a`, with the place it was read from. A parser
written in the language makes such values, and the passes after it (names and scopes, the
checks, the optimizer) read them. Today the parser is written in Rust, and its tree is turned
into these values; a test checks the two say the same of every program of the repository and
every block of this book.

The forms are ordinary structs, written in the [prelude](prelude.md):

```graph
SyntaxName: { id, name: Str, place: SyntaxPlace };
SyntaxOp: {
    id,
    op:       Str,
    left:     SyntaxExpr,
    right:    SyntaxExpr,
    op_place: SyntaxPlace,
    place:    SyntaxPlace,
};
SyntaxStatement: {
    id,
    at:    SyntaxPos,
    left:  SyntaxPattern,
    right: SyntaxExpr,
    doc:   Str | None,
    place: SyntaxPlace,
};
SyntaxExpr: SyntaxName | SyntaxNumeral | SyntaxQuoted | SyntaxOp | SyntaxList
    | SyntaxMatch;
```

(`SyntaxExpr` has more alternatives than shown: one for each kind of expression.) Each form has
an `id` of its own, so the kinds are `[a.id for a in SyntaxExpr.any_of]`, and a `match` tells
them apart as it tells any union's alternatives apart ([Either and
both](../set-operations/either-and-both.md)):

```graph
e: SyntaxOp: {
    op: "+",
    left: SyntaxName: {
        name:  "w",
        place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 1 } },
    },
    right: SyntaxNumeral: {
        text:   "1",
        suffix: None,
        place:  { lo: { line: 0, col: 4 }, hi: { line: 0, col: 5 } },
    },
    op_place: { lo: { line: 0, col: 2 }, hi: { line: 0, col: 3 } },
    place:    { lo: { line: 0, col: 0 }, hi: { line: 0, col: 5 } },
};
shown: match e { n: SyntaxName => n.name, o: SyntaxOp => o.op };  // "+"
kind:  e is SyntaxExpr;                                           // true
```

- **A text the parser refuses** is a file with no statements and the parser's error, a
  `SyntaxDiagnostic`: its `code` (`"E-SYNTAX"`), its message, its place, its `severity`
  (`SyntaxError` or `SyntaxWarning`), and the edits that do what its help says (`fixes`).
- **Sized sets.** Lines and columns are `UInt32`s, never `Nat`: the parser compiled to Rust
  holds `u32`s, and a file of more than four billion lines is refused at the door ([Choosing
  the Rust form](../rust/choosing-the-rust-form.md)).

## Places

A place is a `SyntaxPlace`, from `lo` up to `hi`, each a `SyntaxPos`: a line and a column, each
counted from 1, the column in chars. A statement's `at` is where it starts, and every place in
it is counted from `at`: `line` is how many lines after it, and on the line of `at` (`line`
0) `col` is how many chars after it; on a later line `col` is the column itself. So a statement
moved down the file, or with another written before it, is the same value but for its `at`,
and what was worked out from it is kept (two things with the same definition are the same
thing). A statement in braces has its own `at`, counted from the `at` of the statement around
it.

The place in the file is worked out by the library's `pos_from` and `place_from`, given the
`at` the place is counted from:

```graph
p:       SyntaxPos: { line: 0, col: 4 };
at:      SyntaxPos: { line: 3, col: 5 };
in_file: (pos_from: { pos: p, at }).value;  // { col: 9, line: 3 }
```

## What a file means: `program`

A file's `program` is the program its text means: the struct `include "f.graph" as m` makes
of the file, with a field for each name it defines, worked out as the compiler works out any
file, in a scope of its own that sees the library and nothing of the program that reads it.

```graph
f: SyntaxFile: {
    path:     "f.graph",
    doc:      None,
    silences: [],
    errors:   [],
    statements: [SyntaxStatement: {
        at:  { line: 1, col: 1 },
        doc: None,
        left: SyntaxName: {
            name:  "w",
            place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 1 } },
        },
        right: SyntaxNumeral: {
            text:   "3",
            suffix: None,
            place:  { lo: { line: 0, col: 3 }, hi: { line: 0, col: 4 } },
        },
        place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 4 } },
    }],
};
w: f.program.w;  // 3
```

This is the one piece the compiler provides here: what a text means is what the language
is, so it cannot be written in it. Each part of the program has the place the data says, and
the same statements mean one program, worked out once.

- **Not built yet:** the `program` of a file that includes another or names a Rust item
  (`extern`); statements that arrive while the program runs (a program that does this links
  the evaluator into what it builds, so it pays for it only when it asks); and reading a file
  and parsing it in the language, so that `include` is itself a file's `program`. The forms are
  `SyntaxOp` and the others rather than fields of one struct `syntax` (`syntax.Op`) because a
  field holding a union of structs is not yet read as that union ([Not built
  yet](../limits/not-built-yet.md)).
