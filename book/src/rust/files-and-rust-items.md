# Files and Rust items

`include`, `extern` and `export`, and where `graph!` may go.

- `include "file";` makes a file's names usable here. The file is a scope of its own
  ([Where a name is looked for](../names/where-a-name-is-looked-for.md)): its names are looked for in itself, in the files it includes and in the
  library, never in the file that includes it. A statement here about one of its names
  makes a new name, which hides the included one here only, so a program cannot add a piece
  to an included definition; to extend one, make a new name: `MyQuantity: Quantity: { … }`.
- `include "file" as geo;` makes the file's statements one struct named `geo`, so
  `geo.area` is its `area`. Its braces do not see the including file's names either.
- `include ["shapes.graph", "shapes.tuning.graph"];` reads the files as one file: one scope
  (or, with `as`, one struct) holding the statements of all of them, so statements about one
  name in any of them are pieces of one definition. This is how a file is given its tuning
  file ([A tuning file](what-the-compiler-makes.md#a-tuning-file)), and how the root reads
  the program with its own.
- `extern name: fn (A, B) => C = rust::path;` names a Rust function. In the language it
  is a struct with one field to give, `of`, and one to read, `value`:
  `(name: { of: [a, b] }).value`.
- `extern Name = rust::Path;` names a Rust type that the program does not define. Its
  values can be carried and given to Rust, but not looked inside.
- `export name;` and `export Name = rust::Path;` make a name of the program visible to Rust
  ([Rust](README.md)). A definition can be exported where it is written:
  `export App: { db, page: render: { db } };` is exactly `App: { db, page: render: { db } };`
  followed by `export App;`, so its errors point into the definition and its doc comment is
  the definition's. `export Name = rust::Path;`, which chooses the Rust type that keeps a
  set's values, is another item.
- A name's doc comment ([Doc comments](../getting-started/doc-comments.md)) is the doc of the Rust item it becomes (its struct, enum
  or constant), so Rust's tools show it. An example in it is marked as written in this
  language, so Rust does not take it for Rust to test.

Inside `graph! { … }` Rust reads the program's tokens itself, and it keeps `f"` and `t"` for
itself: there a text with holes is written with a space, `f "{n} of {total}"`, which is the
same. A file `graph!` includes may write `f"…"`.

`export` goes from the language to Rust, and `extern` from Rust into the language. In an
`extern` line without `= path`, the Rust item of the same name is meant.

`graph! { … }` goes where Rust items go: in a module, or in a function body as long as no
type of the program is used by two of the structs it exports (each struct's Rust items are
in a module of their own, and two modules in a function body cannot see each other's
items).
