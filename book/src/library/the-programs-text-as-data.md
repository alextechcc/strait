# The program's text as data

`5 + 5` and `10` are one value: a program never tells them apart. What tells them apart is
the text, and the library writes a program's text as data too: a file is a `SyntaxFile`, its
statements `SyntaxStatement`s, and each part of a statement a value of the form of its kind,
`SyntaxOp` for `a + b`, `SyntaxName` for `a`, with the place it was read from. The library's
`parse`, a parser written in the language, makes such values from a text (below), and the
passes after it (names and scopes, the checks, the optimizer) read them. The compiler still
reads programs with its parser written in Rust, whose tree is turned into these values; tests
check that the two say the same, node for node.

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

## Reading a text: `parse`

`(parse: { text, path })` reads the text of a file the way the compiler reads one. Its
`statements` are the file's statements as values of the forms, its `errors` what it says of
the statements it cannot read, and its `doc` the file's `//!` lines:

```graph
read: (parse: { text: "area: w * h;\nw: 3;\n", path: "f.graph" });
n:    read.statements.len;          // 2
op:   read.statements[0].right.op;  // "*"
at:   read.statements[1].at;        // { col: 1, line: 2 }
bad:  (parse: { text: "a: 1 +;\nb: 2;\n", path: "f.graph" });
kept: bad.statements.len;           // 1
```

- **Tokens.** The text is cut into tokens, each the longest beginning of what is left that is
  in one of the kinds of `Lexeme` (`LexemeWord`, `LexemeNumber`, `LexemeQuoted`, …, regexes
  and the operators' symbols, `operators.symbols`), the earlier kind where two are as long. A
  kind is looked at only while some text that begins with what is read so far is in it, which
  is `true is (f"{p}{Str}" is k)`: `x is P` over a set is the set of its answers.
- **Statements.** A `;` outside brackets ends a statement, and each statement is read from its
  own tokens: one that cannot be read gives its error and is left out, and the ones after it
  are read as if it were not there. (The compiler's parser stops at the first error.)
- **Operators** are read by how tightly each binds, from the [operator
  tables](../operators/README.md#how-tightly-each-operator-binds) (`operators.binary[op].rank`): the parser has no list of its
  own.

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

- **The forms gathered:** `syntax` holds each form as one value (`syntax: { Op: == SyntaxOp, …
  }`, `==` holds a set, as in [Copying](../set-operations/copying.md)), so `syntax.Op` is `SyntaxOp`
  and `syntax.Expr.any_of` lists the kinds of expression.
- **Not built yet:** the `program` of a file that includes another or names a Rust item
  (`extern`); statements that arrive while the program runs (a program that does this links
  the evaluator into what it builds, so it pays for it only when it asks); and reading a file
  while compiling, so that `include` is itself `parse` and a file's `program` ([Not built
  yet](../limits/not-built-yet.md)).
