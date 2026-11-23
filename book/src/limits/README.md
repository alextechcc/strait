# What is not built

The compiler builds the book as written, apart from the points below. The examples it
builds are checked by `crates/graph/tests/book_examples.rs`, and each claim of the book by
the tests in `crates/graph-compiler/tests/sections/`. Questions the book leaves open are listed in
`OPEN_QUESTIONS.md`; nothing that depends on one of them is built.
