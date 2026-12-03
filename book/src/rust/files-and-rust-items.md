# Files and Rust items

How a program is split into files and uses Rust's items, and what Rust sees of it: `include`,
`extern`, and where `graph!` may go.

- `include "file";` makes a file's names usable here. The file is a scope of its own
  ([Where a name is looked for](../names/where-a-name-is-looked-for.md)): its names are looked for in itself, in the files it includes and in the
  library, never in the file that includes it. A statement here about one of its names
  makes a new name, which hides the included one here only; to extend one under a name of
  your own, make a new name: `MyQuantity: Quantity: { … }`. A path is different: `a.b: X`
  makes no name, so it is one more piece of the `a` it finds, an included one or the
  prelude's, for the whole program ([Conditions](../set-operations/conditions.md)). That is how
  a library adds rules to the prelude's operator tables: `operators.mul: { … }`.
- `include "file" as geo;` makes the file's statements one struct named `geo`, so
  `geo.area` is its `area`. Its braces do not see the including file's names either.
- `include ["shapes.graph", "shapes.tuning.graph"];` reads the files as one file: one scope
  (or, with `as`, one struct) holding the statements of all of them, so statements about one
  name in any of them are pieces of one definition. This is how a file is given its tuning
  file ([A tuning file](what-the-compiler-makes.md#a-tuning-file)), and how the root reads
  the program with its own.
- `extern name: fn (A, B) => C = rust::path;` names a Rust function. In the language it
  is a struct with one field to give, `inputs`, and one to read, `value`:
  `(name: { inputs: [a, b] }).value`.
- `extern Name = rust::Path;` names a Rust type that the program does not define. Its
  values can be carried and given to Rust, but not looked inside.
- `name.build.visible: true;` makes a name of the program visible to Rust, and
  `Name.build.rust: "rust::Path";` chooses the Rust type that keeps a set's values
  ([Rust](README.md)). Both are settings of the name, said by a path at the top of a file
  that sees it, or in the definition's own braces (`App: { db, page: render: { db }, build:
  { visible: true } };`). A file may say them of a name of a file it includes
  (`initial_current.build.visible: true;`): a setting says how a name is made, so it adds no
  piece to the definition, and every host (`graph!`, `cargo graph lint`, `cargo graph run`)
  reads it the same way. There is no `export` line: the parser says what to write instead.
- A name's doc comment ([Doc comments](../getting-started/doc-comments.md)) is the doc of the Rust item it becomes (its struct, enum
  or constant), so Rust's tools show it. An example in it is marked as written in this
  language, so Rust does not take it for Rust to test.

Inside `graph! { … }` Rust reads the program's tokens itself, and it keeps `f"` for
itself: there a text with holes is written with a space, `f "{n} of {total}"`, which is the
same. A file `graph!` includes may write `f"…"`.

`build.visible` goes from the language to Rust, and `extern` from Rust into the language. In an
`extern` line without `= path`, the Rust item of the same name is meant.

`graph! { … }` goes where Rust items go: in a module, or in a function body as long as no
type of the program is used by two of the structs Rust sees (each struct's Rust items are
in a module of their own, and two modules in a function body cannot see each other's
items).
