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
and what was worked out from it is kept (two values with the same definition are the same
value). A statement in braces has its own `at`, counted from the `at` of the statement around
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
kept: bad.statements.len;  // 1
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

## Reading names: `tool_names`

The library's tools read a file's names from its text, as an editor does: which definition
each name written means, by the rules of [Where a name is looked for](../names/where-a-name-is-looked-for.md).
`(tool_names: { path, statements, outside })` is given the file's statements and what the file
sees around it (`outside`, the names of the library's files and of the files it includes, each
a `ToolEntry` that `tool_outline` makes from that file's statements). Its `uses` are the names
written where they are read, each a `ToolUse` with the definition it means (`def`, a `ToolDef`:
the name, its kind, and the place of each statement that writes it, in the file), `None` where
nothing of that name is; its `defs` are the definitions the file's scopes make.

```graph
read: (tool_names: {
    path:       "f.graph",
    statements: (parse: { text: "area: w * h;\nw: 3;\n", path: "f.graph" }).statements,
    outside:    [],
});
first: read.uses[0].name;                    // "w"
there: read.uses[0].def.places[0].place.lo;  // { col: 1, line: 2 }
none:  read.uses[1].def;                     // None: nothing here is called `h`
```

- **Fields, patterns and pieces.** A name in braces finds a field of the braces (written in
  any piece of the definition, or copied in with `..`), then a field of what is on the left of
  the `:` they are on the right of, then the scopes around. A name in a pattern is read when
  something in scope says something about it, and is a new name (a `ToolPatternName`)
  otherwise. `^name` skips one scope that has the name.
- **Diagnostics.** `(tool_diagnostics: { path, statements, outside }).value` is what the text
  alone says is wrong, as `SyntaxDiagnostic`s with the edits that fix them: a name nothing is
  there for (`E-NAME`, with the name in scope it is one slip from as the edit), and an arm that
  is only a new name one slip from an id or a set (`W-PATTERN-NEW-NAME`).
- **One definition checked.** `(tool_check: { path, def, reads }).errors` is what building a
  definition says, given only its statements and those of the definitions it reads (through
  `program_errors`, below). A check is kept by what it is given: after an edit, a
  definition whose statements and reads are the same values is the same check, and is not
  worked out again. `(tool_checks: { file }).value` is a check for each name of a file.
- **Going to a definition.** `(tool_definition: { file, at }).value` is the definition of the
  name at the position `at`; `(tool_references: { file, def })` has the places that read it
  (`reads`) and those that write it (`defines`).
- **The hover card.** `(tool_hover: { file, text, at }).value` is what an editor shows over
  the name at `at` (a `ToolCard`, `None` where no name is): the name and its definition
  (`def`), whether its statements say it is an id or a set (`tests`), its doc comment (the
  `///` lines of each statement of the name), the names of the sets it narrows (`Room` of
  `k: Room: { … }`), and its definition as written, on one line. The card is given the
  file's `text` too: the definition is cut from it.
- **Completion and the names of a file.** `(tool_completion: { file, text, at }).value` is
  the definitions whose names begin with the name written before `at` (after a `.`, the
  fields of the value before it); `(tool_symbols: { file }).value` the names the file's
  statements write, in order, each with its place and its fields.
- Tests check `tool_names` against the compiler's own lookup, name for name, on the
  repository's programs, and the card against the compiler's own card.

```graph
text: "/// The room's sides.\nRoom: { w: Int32, h: Int32 };\nk: Room: { w: 3, h: 4 };\n";
card: (tool_hover: {
    file: ToolFile: {
        path:       "f.graph",
        statements: (parse: { text, path: "f.graph" }).statements,
        outside:    [],
    },
    text,
    at: { line: 3, col: 4 },
}).value;
doc: card.doc;         // "The room's sides."
def: card.definition;  // "{ w: Int32, h: Int32 }"
```

**The language server** (`cargo graph lsp`, the crate `graph_lsp`) speaks the Language
Server Protocol on standard input and output with these queries: diagnostics with their
fixes as quick fixes, the hover card, going to a definition, references, completion and the
names of a file. Rust only carries the messages and counts positions as the editor does;
the answers, in the protocol's shape, are written in the language (`lsp.graph`). A newer
edit or request makes an older one still running worthless, and it is answered "content
modified".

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

`(program_errors: { path, statements }).value` is what building that program says, each a
`SyntaxDiagnostic` at its place in the file. These are the one piece the compiler provides
here: what a text means, and whether it means anything, is what the language is, so it cannot
be written in it. Each part of the program has the place the data says, and the same
statements mean one program, worked out once.

- **The forms gathered:** `syntax` holds each form as one value (`syntax: { Op: == SyntaxOp, …
  }`, `==` holds a set, as in [Copying](../set-operations/copying.md)), so `syntax.Op` is `SyntaxOp`
  and `syntax.Expr.any_of` lists the kinds of expression.
- **Not built yet:** the `program` of a file that includes another or names a Rust item
  (`extern`); statements that arrive while the program runs (a program that does this links
  the evaluator into what it builds, so it pays for it only when it asks); and reading a file
  while compiling, so that `include` is itself `parse` and a file's `program` ([Not built
  yet](../limits/not-built-yet.md)).
