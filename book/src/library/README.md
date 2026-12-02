# The library

The library adds no way of using values. It is fields and structs.

The library is written in the language, as a file of its own that every program sees: the
[prelude](prelude.md). Like
any file, it is a scope of its own ([Where a name is looked for](../names/where-a-name-is-looked-for.md)): its names are looked for in itself, never in
the program, and a name the program defines hides the library's of the same spelling in the
program only. Its names carry doc comments with examples ([Doc comments](../getting-started/doc-comments.md)), which `cargo graph
test` runs; the libraries that come beside it (`units.graph`, `html.graph`,
`notebook.graph`) are documented the same way.
