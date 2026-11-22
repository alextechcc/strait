//! The one way into the compiler, for every front end: a `Source` says what to read (a text
//! or the tokens of `graph! { … }`), where its `include`s are read from and whether files
//! may be read at all; then `evaluate` gives the program's values (the REPLs, the notebook,
//! the web's Values view) and `lower` what is left for Rust (`graph!`, `cargo graph`, the
//! web's Rust pane).
//!
//! ```text
//! let values = Source::text("a: 3;").evaluate()?;
//! let rust = Source::tokens(ts).relative_to(crate_dir).lower()?;
//! let typed = Source::text(src).files(Files::Refused).with_externs().evaluate()?;
//! ```

use crate::book::include::Files;
use crate::book::{BookError, BookProgram};
use crate::{Compiled, Diag};
use graph_syntax::book as ast;
use proc_macro2::TokenStream;
use std::path::PathBuf;

/// A program to compile, and how its files are read.
pub struct Source<'a> {
    input: Input<'a>,
    dir: Option<PathBuf>,
    files: Files,
    externs: bool,
}

enum Input<'a> {
    Text(&'a str),
    Tokens(TokenStream),
}

impl<'a> Source<'a> {
    /// A program written as text.
    pub fn text(src: &'a str) -> Source<'a> {
        Source {
            input: Input::Text(src),
            dir: None,
            files: Files::Read,
            externs: false,
        }
    }

    /// A program as Rust tokens: the inside of `graph! { … }`.
    pub fn tokens(ts: TokenStream) -> Source<'static> {
        Source {
            input: Input::Tokens(ts),
            dir: None,
            files: Files::Read,
            externs: false,
        }
    }

    /// The directory the program's `include`s are relative to (the crate's, for `graph!`;
    /// the file's, for `cargo graph`). With none, the crate being built
    /// (`CARGO_MANIFEST_DIR`), or the working directory.
    pub fn relative_to(mut self, dir: Option<PathBuf>) -> Self {
        self.dir = dir;
        self
    }

    /// Whether `include` may read files (`Files::Refused` for a program someone else typed).
    pub fn files(mut self, files: Files) -> Self {
        self.files = files;
        self
    }

    /// For `evaluate`: the program may name Rust items with `extern` (registered, since no
    /// Rust is loaded here: section 13, "Rust is the edge") and its `export` lines are
    /// checked as `graph!` checks them. (`lower` always reads both.)
    pub fn with_externs(mut self) -> Self {
        self.externs = true;
        self
    }

    /// The program's values: every name worked out, so that whatever does not build is found
    /// here (book section 3).
    pub fn evaluate(self) -> Result<BookProgram, BookError> {
        let src = match &self.input {
            Input::Text(s) => Some(s.to_string()),
            Input::Tokens(_) => None,
        };
        let program = self.parse().map_err(|e| BookError {
            code: e.code.to_string(),
            message: e.msg,
            line: ast::line(e.span),
        })?;
        let mut bp = if self.externs {
            crate::book::externs::compile_with_externs(program, self.dir.as_deref(), self.files)?
        } else {
            crate::book::compile_parsed(&program, self.dir.as_deref(), self.files, |_| Ok(()))?
        };
        if let Some(src) = src {
            bp.source = src;
        }
        Ok(bp)
    }

    /// What is left for Rust: the exports, their terms and the program's items.
    pub fn lower(self) -> Result<Compiled, Diag> {
        let program = self
            .parse()
            .map_err(|e| crate::book::lower::diag(e.code, e.span, e.msg))?;
        crate::book::lower::compile_program(program, self.dir, self.files)
    }

    fn parse(&self) -> Result<ast::Program, graph_syntax::SynError> {
        match &self.input {
            Input::Text(s) => ast::parse_program_str(s),
            Input::Tokens(ts) => ast::parse_program(ts.clone()),
        }
    }
}
