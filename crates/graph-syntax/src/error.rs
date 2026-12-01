//! What a program that does not build is told: one error, with the place it is about, from
//! the parser and the compiler alike.
//!
//! Every error is told the same way, wherever it is shown (`cargo graph lint`, the REPL, the
//! web notebook, `graph!`):
//!
//! ```text
//! error[E-NEVER]: `t` is not `Checked`: its `valid_if`, `lo <= hi`, is `9 <= 2`, which is false, but it needs to be in the set `true`
//!  --> shapes.graph:2:1
//!   |
//! 2 | t: Span: { lo: 9, hi: 2 };
//!   | ^
//!   = because: `Checked` (prelude) says `valid_if` is in the set `true`
//! ```
//!
//! - the headline, one sentence: which name or value, which rule or set it is not in, and the
//!   expression that decided it with the values put in;
//! - where, with the line and a caret under the place;
//! - `because:` the steps that led there, one per line, when there is more than one;
//! - `help:` what to write instead, when there is something obvious.

use proc_macro2::Span;
use std::fmt;

/// An error (or, with a `W-` code, a warning) about a program: a short code such as
/// `E-NEVER`, `E-NO-FIELD`, `E-NAME`, `E-SYNTAX` or `E-UNSUPPORTED`, what it says, and where:
/// the tokens of the statement or expression it is about. Inside `graph!` those are the
/// invocation's own tokens, so Rust points at them; for a text they carry its line and
/// column. A place not in the program (a path asked of a REPL) is `Span::call_site()`.
///
/// (Held behind one box, `ErrorData`: an error is rare and much bigger than a value, and every
/// `Result` the compiler returns is as big as the bigger of the two.)
#[derive(Clone)]
pub struct Error(Box<ErrorData>);

/// What an [`Error`] holds.
#[derive(Debug, Clone)]
pub struct ErrorData {
    pub code: &'static str,
    /// The headline: one sentence saying what is wrong.
    pub message: String,
    pub at: Span,
    /// The steps that led to it, in order, each a sentence (`because: …`).
    pub because: Vec<String>,
    /// What to write instead, when there is something obvious (`help: …`).
    pub help: Option<String>,
    /// The same as an edit a tool can make in one step (the REPL offers it as a button).
    pub fix: Option<Fix>,
}

/// An edit of the program's text that does what an error's help says.
#[derive(Debug, Clone)]
pub struct Fix {
    /// The place the edit is at: the text written there is replaced by `text`. An empty
    /// place (`insert`) puts `text` before the place's start; an empty `text` with
    /// `remove_comma` also removes the `,` that follows the place (a field of a struct).
    pub at: Span,
    pub text: String,
    /// Whether `text` goes before `at` rather than in its place.
    pub insert: bool,
    /// Whether the `,` after the place goes too.
    pub remove_comma: bool,
}

impl std::ops::Deref for Error {
    type Target = ErrorData;
    fn deref(&self) -> &ErrorData {
        &self.0
    }
}

impl std::ops::DerefMut for Error {
    fn deref_mut(&mut self) -> &mut ErrorData {
        &mut self.0
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Error {
    pub fn new(code: &'static str, at: Span, message: impl Into<String>) -> Error {
        Error(Box::new(ErrorData {
            code,
            message: message.into(),
            at,
            because: Vec::new(),
            help: None,
            fix: None,
        }))
    }

    /// The same error, with the edit that does what its help says.
    pub fn with_fix(mut self, fix: Fix) -> Error {
        self.fix = Some(fix);
        self
    }

    /// The same error, with what to write instead.
    pub fn with_help(mut self, help: impl Into<String>) -> Error {
        let h = help.into();
        if !h.is_empty() {
            self.help = Some(h);
        }
        self
    }

    /// The same error, with one more step of why.
    pub fn with_because(mut self, step: impl Into<String>) -> Error {
        self.because.push(step.into());
        self
    }

    /// The 1-based line the place starts at.
    pub fn line(&self) -> usize {
        self.at.start().line
    }

    /// The 1-based column the place starts at.
    pub fn column(&self) -> usize {
        self.at.start().column + 1
    }

    /// Whether the place is in a program text (not `Span::call_site()`).
    pub fn has_place(&self) -> bool {
        // the place of no token (`Span::call_site()`) is the empty range at 0
        let r = self.at.byte_range();
        r.start != 0 || r.end != 0
    }

    /// What the error says, without its place: the headline, then a line for each step of
    /// why (`because: …`) and for the help (`help: …`). What the REPL and the notebook show
    /// under a statement they already point at.
    pub fn text(&self) -> String {
        let mut out = self.message.clone();
        for b in &self.because {
            out.push_str("\n  because: ");
            out.push_str(b);
        }
        if let Some(h) = &self.help {
            out.push_str("\n  help: ");
            out.push_str(h);
        }
        out
    }

    /// `text` on one line, for a place with room for one line only (a value shown in a
    /// table, a test's message): the steps joined with `; `.
    pub fn one_line(&self) -> String {
        let mut out = self.message.clone();
        for b in &self.because {
            out.push_str("; because ");
            out.push_str(b);
        }
        if let Some(h) = &self.help {
            out.push_str("; help: ");
            out.push_str(h);
        }
        out
    }

    /// The whole error as a terminal shows it: `error[CODE]: headline`, the file, line and
    /// column, the line of `source` it is about with a caret under the place, then the steps
    /// of why and the help. `file` names the program (`None`: the line and column alone);
    /// `source` is its text (`None`, or a place not in it: no excerpt).
    pub fn render(&self, file: Option<&str>, source: Option<&str>) -> String {
        let kind = if self.code.starts_with("W-") { "warning" } else { "error" };
        let mut out = format!("{kind}[{}]: {}\n", self.code, self.message);
        let excerpt = source.and_then(|s| self.excerpt(s));
        let gutter = excerpt
            .as_ref()
            .map(|(n, _, _)| n.to_string().len())
            .unwrap_or(1);
        let pad = " ".repeat(gutter);
        if self.has_place() {
            match file {
                Some(f) => out.push_str(&format!("{pad}--> {f}:{}:{}\n", self.line(), self.column())),
                None => out.push_str(&format!("{pad}--> line {}, column {}\n", self.line(), self.column())),
            }
        }
        if let Some((n, text, carets)) = &excerpt {
            out.push_str(&format!("{pad} |\n{n} | {text}\n{pad} | {carets}\n"));
        }
        for b in &self.because {
            out.push_str(&format!("{pad} = because: {b}\n"));
        }
        if let Some(h) = &self.help {
            out.push_str(&format!("{pad} = help: {h}\n"));
        }
        out
    }

    /// The line the place is on, as (line number, its text, carets under the place), when
    /// `source` holds it. A place whose own text (when known) is not what `source` has
    /// there is in another text (the prelude, an included file): no excerpt is made.
    fn excerpt(&self, source: &str) -> Option<(usize, String, String)> {
        if !self.has_place() {
            return None;
        }
        let (start, end) = (self.at.start(), self.at.end());
        let line = source.lines().nth(start.line - 1)?;
        let chars: Vec<char> = line.chars().collect();
        if start.column > chars.len() {
            return None;
        }
        if let Some(t) = self.at.source_text() {
            let first = t.lines().next().unwrap_or("");
            let here: String = chars[start.column..].iter().collect();
            if !first.is_empty() && !here.starts_with(first) {
                return None;
            }
        }
        let to = if end.line == start.line {
            end.column.min(chars.len())
        } else {
            line.trim_end().chars().count()
        };
        let width = to.saturating_sub(start.column).max(1);
        // tabs keep their width under the caret
        let lead: String = chars[..start.column]
            .iter()
            .map(|c| if *c == '\t' { '\t' } else { ' ' })
            .collect();
        let text = line.trim_end().to_string();
        Some((start.line, text, format!("{lead}{}", "^".repeat(width))))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (line {}): {}", self.code, self.line(), self.one_line())
    }
}
