//! What a program that does not build is told: one error, with the place it is about, from
//! the parser and the compiler alike.

use proc_macro2::Span;
use std::fmt;

/// An error (or, with a `W-` code, a warning) about a program: a short code such as
/// `E-NEVER`, `E-NO-FIELD`, `E-NAME`, `E-SYNTAX` or `E-UNSUPPORTED`, what it says, and where:
/// the tokens of the statement or expression it is about. Inside `graph!` those are the
/// invocation's own tokens, so Rust points at them; for a text they carry its line and
/// column. A place not in the program (a path asked of a REPL) is `Span::call_site()`.
#[derive(Debug, Clone)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
    pub at: Span,
}

impl Error {
    pub fn new(code: &'static str, at: Span, message: impl Into<String>) -> Error {
        Error {
            code,
            message: message.into(),
            at,
        }
    }

    /// The 1-based line the place starts at.
    pub fn line(&self) -> usize {
        self.at.start().line
    }

    /// The 1-based column the place starts at.
    pub fn column(&self) -> usize {
        self.at.start().column + 1
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (line {}): {}", self.code, self.line(), self.message)
    }
}
