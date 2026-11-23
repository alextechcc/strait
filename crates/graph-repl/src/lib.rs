//! The REPL of book section 13, without a terminal: `Repl` takes a line and answers it
//! (statements, questions, `:left`, `:steps`, `:rust`, `:defs`), completes names and fields,
//! and `highlight` colours a line for a terminal. `cargo graph repl` puts a line editor
//! around it; the web REPL (`graph-web`) runs it in its sandboxed worker.

pub mod doctest;
pub mod highlight;
pub mod repl;
