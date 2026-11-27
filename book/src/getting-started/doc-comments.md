# Doc comments

Comments that are kept, so that a file's names can be read about. They follow the plain
comments of [Basic syntax](basic-syntax.md).

A comment of three slashes, `///`, says what the statement or field written after it is
for; one of `//!` says what the whole file is for. They are comments: a program means the
same with them or without them. They are kept, so that a file's names can be read about:
the web REPL's Docs pane shows them, and Rust shows them on the items the names become
([Rust](../rust/README.md)). Four slashes, `////`, is a plain comment again.

~~~graph
//! Rooms and what they cost.

/// A room: its width and height, and the area they make.
Room: {
    /// In metres.
    w: Int32,
    h: Int32,
    area: w * h,
};
~~~

A doc comment is Markdown. A code block in it is an example: code to read and to try,
written as a cell of a notebook that includes the file would be. The web REPL's Docs pane
shows it highlighted, with a button that puts it into a cell. It is not run: an example is
an example, and no comment, in it or anywhere else, means anything to the program (the
one comment the compiler reads, `// silence:`, says only which warnings are not told:
[Silencing a warning](../left/when-a-program-does-not-build.md#silencing-a-warning)).

~~~graph
/// ```
/// kitchen: Room: { w: 3, h: 4 };
/// kitchen.area
/// ```
~~~

Running the examples of doc comments as tests is not built yet ([Not built
yet](../limits/not-built-yet.md)).
