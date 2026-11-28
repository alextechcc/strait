//! Target: a log of notices (the events design of 2026-11-28). Hand-written first; the
//! generator is to be changed to match.
//!
//! - **A list no thing owns is an input by its name**: `notices: [Notice; _]` is made at a
//!   statement and nobody narrows it, so the host adds to it with `In::Notices(Notice)`.
//! - **`notices[0..100]` is a window**: a `VecDeque` of at most 100 (made with room for 100),
//!   newest at the front, of only the field read (`n.text`).

use std::collections::VecDeque;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Notice: { id, text: Str };
notices: [Notice; _];
log: { lines: [n.text for n in notices[0..100]] };
"#;

/// How many notices `log` reads: `notices[0..100]`.
pub const LOG_LINES: usize = 100;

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
    /// `log.lines`: the texts of the newest hundred notices, newest first.
    log_lines: VecDeque<String>,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub fn new() -> Self {
        Self { log_lines: VecDeque::with_capacity(LOG_LINES) }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Notices(n) = e;
        if self.log_lines.len() == LOG_LINES {
            self.log_lines.pop_back();
        }
        self.log_lines.push_front(n.text);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The log shows the newest hundred notices, newest first, and keeps no more.
    #[test]
    fn the_log_keeps_the_newest_hundred() {
        let mut app = App::new();
        for n in 0..150 {
            app.handle(In::Notices(Notice { text: format!("n{n}") }), &mut ());
            assert_eq!(app.log_lines.len(), (n + 1).min(LOG_LINES));
            assert_eq!(app.log_lines[0], format!("n{n}"));
        }
        let lines: Vec<&str> = app.log_lines.iter().map(String::as_str).collect();
        let expected: Vec<String> = (50..150).rev().map(|n| format!("n{n}")).collect();
        assert_eq!(lines, expected);
        assert!(app.log_lines.capacity() < 2 * LOG_LINES);
    }
}
