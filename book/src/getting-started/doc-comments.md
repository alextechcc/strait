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

A doc comment is Markdown. A code block in it is an example, written as a cell of a
notebook that includes the file would be: a few statements, and lines that ask a question
and say its answer after `// =>`, the answer as the REPL writes it:

~~~graph
/// ```
/// kitchen: Room & { w: 3, h: 4 };
/// kitchen.area        // => 12
/// ```
~~~

`cargo graph test` runs every example: its statements must build together with the file,
and each question must be answered as written (`// => error E-CODE` asks for an error with
that code). A block marked `refused` must not build, which is how a doc shows what a name
does not allow; one marked `ignore`, or with another language (`text`, `rust`), is not run.
So what the docs say stays true as the file changes.
