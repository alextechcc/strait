//! Target: a log that reads every notice (the keep policy, DESIGN_EVENTS "What is kept").
//! Hand-written first; the generator is to be changed to match.
//!
//! - **A walk of the whole input keeps every event**: `[n.text for n in notices]` reads each
//!   notice there is, so each is kept, newest first, of only the field read (`n.text`). The
//!   keep policy (`postlude.kept`) chooses `KeptWhole` for it and warns (`W-KEEPS-ALL`), since a
//!   list that grows as the program runs then grows the program's memory with it.
//! - **No bound to say**: unlike `notices[0..100]` (`log.rs`), there is no length to name, so
//!   no constant, and `new()` makes an empty `VecDeque` in `const` code.

use std::collections::VecDeque;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Notice: { id, text: Str };
notices: [Notice; _];
log: { lines: [n.text for n in notices] };
"#;

/// `Notice`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Notice {
    pub text: String,
}

/// An event handed in, by the path of what hears it (a thing, or a list no thing owns).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// A notice into the topic `notices`.
    Notices(Notice),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `log.lines`: the texts of every notice, newest first.
    log_lines: VecDeque<String>,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { log_lines: VecDeque::new() }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Notices(n) = e;
        self.log_lines.push_front(n.text);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The log shows every notice, newest first.
    #[test]
    fn the_log_keeps_every_notice() {
        let mut app = App::new();
        for n in 0..150 {
            app.handle(In::Notices(Notice { text: format!("n{n}") }), &mut ());
            assert_eq!(app.log_lines.len(), n + 1);
            assert_eq!(app.log_lines[0], format!("n{n}"));
        }
        let lines: Vec<&str> = app.log_lines.iter().map(String::as_str).collect();
        let expected: Vec<String> = (0..150).rev().map(|n| format!("n{n}")).collect();
        assert_eq!(lines, expected);
    }
}
