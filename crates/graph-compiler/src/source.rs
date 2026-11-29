//! The one way into the compiler, for every front end: a `Source` says what to read (a text
//! or the tokens of `graph! { … }`), where its `include`s are read from and whether files
//! may be read at all; then `evaluate` gives the program's values (the REPLs, the notebook,
//! the web's Values view) and `lower` what is left for Rust (`graph!`, `cargo graph`, the
//! web's Rust pane).
//!
//! ```text
//! let values = Source::text("a: 3;").evaluate()?;
//! let rust = Source::tokens(ts).relative_to(crate_dir).lower()?;
//! let typed = Source::text(src).files(Files::Refused).evaluate()?;
//! ```

use crate::book::include::Files;
use crate::book::BookProgram;
use crate::{Compiled, Error};
use graph_syntax::book as ast;
use proc_macro2::TokenStream;
use std::path::PathBuf;

/// A program to compile, and how its files are read.
pub struct Source<'a> {
    input: Input<'a>,
    dir: Option<PathBuf>,
    files: Files,
    noting_uses: bool,
    over_inputs: bool,
    /// The `// silence:` comments of tokens read from a text (`with_text`).
    silences: Vec<ast::Silence>,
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
            noting_uses: false,
            over_inputs: false,
            silences: Vec::new(),
        }
    }

    /// A program as Rust tokens: the inside of `graph! { … }`.
    pub fn tokens(ts: TokenStream) -> Source<'static> {
        Source {
            input: Input::Tokens(ts),
            dir: None,
            files: Files::Read,
            noting_uses: false,
            over_inputs: false,
            silences: Vec::new(),
        }
    }

    /// For tokens read from a text (a `graph!` in a Rust file that `cargo graph lint` reads):
    /// the text, whose `// silence: W-…` comments on the tokens' lines then silence warnings
    /// as in a program's text.
    pub fn with_text(mut self, text: &str) -> Self {
        if let Input::Tokens(ts) = &self.input {
            self.silences = ast::silences(text, ts);
        }
        self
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

    /// For `evaluate`: the evaluator notes what each name and field written is found to be,
    /// by its place (`Ev::uses`), for go-to-definition (`book::definition`).
    pub(crate) fn noting_uses(mut self) -> Self {
        self.noting_uses = true;
        self
    }

    /// For `evaluate`: each field nobody narrows read as one value given later, as what is
    /// left for Rust reads it (`Ev::choosing`, OPEN_QUESTIONS 95), so a value's set is every
    /// value it may be once its inputs are given (the REPL's `:type`). Without it, a field
    /// nobody narrows is its set.
    pub fn over_inputs(mut self) -> Self {
        self.over_inputs = true;
        self
    }

    /// The program's values: every name worked out, so that whatever does not build is found
    /// here (book section 3).
    pub fn evaluate(self) -> Result<BookProgram, Error> {
        let src = match &self.input {
            Input::Text(s) => Some(s.to_string()),
            Input::Tokens(_) => None,
        };
        let program = self.parse()?;
        // the program may name Rust items with `extern` (registered, since no Rust is loaded
        // here: section 13, "Rust is the edge"), and its settings (what Rust sees) are checked as
        // `graph!` checks them
        let mut bp = crate::book::externs::compile_with_externs(
            program,
            self.dir.as_deref(),
            self.files,
            self.noting_uses,
            self.over_inputs,
        )?;
        if let Some(src) = src {
            bp.source = src;
        }
        Ok(bp)
    }

    /// What is left for Rust: the exports, their terms and the program's items.
    pub fn lower(self) -> Result<Compiled, Error> {
        let program = self.parse()?;
        crate::book::lower::compile_program(program, self.dir, self.files)
    }

    /// The program as written, with its `include`s read in place (each file a `Scope`): what
    /// the generator reads to write a program on events as one Rust `App`.
    pub fn program(&self) -> Result<ast::Program, Error> {
        let program = self.parse()?;
        crate::book::include::expand_in(&program, self.dir.as_deref(), self.files)
    }

    fn parse(&self) -> Result<ast::Program, Error> {
        match &self.input {
            Input::Text(s) => ast::parse_program_str(s),
            Input::Tokens(ts) => {
                let mut p = ast::parse_program(ts.clone())?;
                p.silences = self.silences.clone();
                Ok(p)
            }
        }
    }
}
