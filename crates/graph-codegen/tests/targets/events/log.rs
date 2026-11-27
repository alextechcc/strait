//! Target: a log of a topic, the newest hundred notices (DESIGN_EVENTS.md, rewritten
//! 2026-11-27, case 3). Hand-written first; the generator is to be changed to match.
//!
//! - **A topic Rust hands into is an `In` variant**, as an input is: `notices` is
//!   `In::Notices(Notice)`. A kind with fields is a `pub struct` of them (the `id` is the
//!   kind itself).
//! - **`notices[0..100]` keeps the newest hundred** (the keep policy): newest first makes it
//!   a slice from the front, so the kept part is a window that a new notice enters at the
//!   front and the 101st leaves from the back. Nothing else reads `notices`, so the window is
//!   all that is kept of it, and of each notice only what the reader reads (`n.text`): the
//!   window holds the log's lines themselves, the text moved out of the event. A `VecDeque`
//!   made with room for the hundred never grows past it.
//! - The reader's other fields: none. Nothing goes outside.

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

/// An event handed in: one variant per input and topic of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// A notice into the topic `notices`.
    Notices(Notice),
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `log.lines`: the texts of the newest hundred notices, newest first.
    log_lines: VecDeque<String>,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { log_lines: VecDeque::with_capacity(LOG_LINES) }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Notices(n) => {
                if self.log_lines.len() == LOG_LINES {
                    self.log_lines.pop_back();
                }
                self.log_lines.push_front(n.text);
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The log shows the newest hundred notices, newest first, and keeps no more.
    #[test]
    fn the_log_keeps_the_newest_hundred() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        for n in 0..150 {
            assert!(app.handle(In::Notices(Notice { text: format!("n{n}") })).is_empty());
            assert_eq!(app.log_lines.len(), (n + 1).min(LOG_LINES));
            assert_eq!(app.log_lines[0], format!("n{n}"));
        }
        let lines: Vec<&str> = app.log_lines.iter().map(String::as_str).collect();
        let expected: Vec<String> = (50..150).rev().map(|n| format!("n{n}")).collect();
        assert_eq!(lines, expected);
        assert!(app.log_lines.capacity() < 2 * LOG_LINES);
    }
}
