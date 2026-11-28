//! Target: rates on `EventMapping` (TODO.md, "Rate shaping on EventMapping", built
//! 2026-11-28): a debounced search box, a throttled pointer and readings in groups.
//! Hand-written first; the generator is to be changed to match.
//!
//! - **`quiet: 300` is the newest event waiting, and an `After`**: each `Typed` replaces the
//!   one waiting (`search_waiting: Option<Typed>`) and asks the clock for a `Tick` 300 ms
//!   later (`Out::After`, which replaces the one asked for before: the host forgets it). The
//!   clock's `Tick` comes into the input of the piece that asked (the library's `Debounce`,
//!   `search → rate → 0` to the evaluator; `In::Search` here, named for the mapping), and
//!   sends with the event that waited, once (`take`). The deadline is the host's: it keeps
//!   one `After` per sender, so a `Tick` always answers the newest event's.
//! - **`at_most: 50` is the time of the newest event that passed** (`follow_last:
//!   Option<i64>`), by the events' own `time_ms`: an event passes when 50 ms have gone by
//!   since it, and the first passes.
//! - **`in_groups_of: 3` is a fixed buffer and a count** (`[Reading; 3]` and a `usize`): no
//!   allocation, the group's size known when compiling. The third reading sends with
//!   `events` the group, newest first (`[c, b, a]`: `a` is the buffer's first), and empties
//!   the buffer.
//! - Each rate's number is a `const` named for its field (`QUIET`, `AT_MOST`; the group's
//!   size a `usize`, the length of an array). What is sent goes to things outside, known
//!   when compiling: `Out` variants with no `to`.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Typed:   { id, text: Str };
Query:   { id, text: Str };
Moved:   { id, x: Int32, y: Int32, time_ms: Int64 };
Point:   { id, x: Int32, y: Int32 };
Reading: { id, celsius: Int64 };
Total:   { id, celsius: Int64 };

typed:    [Typed; _];
pointer:  [Moved; _];
readings: [Reading; _];
finder:   Entity: { id };
screen:   Entity: { id };
log:      Entity: { id };

search: EventMapping: { each: typed, quiet: 300, send: match event {
    t: Typed => Query: { to: finder, text: t.text },
    _        => None,
} };
follow: EventMapping: { each: pointer, at_most: 50, send: match event {
    m: Moved => Point: { to: screen, x: m.x, y: m.y },
    _        => None,
} };
batched: EventMapping: { each: readings, in_groups_of: 3, send: match events {
    [c, b, a] => Total: { to: log, celsius: a.celsius + b.celsius + c.celsius },
    _         => None,
} };
"#;

/// `batched.in_groups_of`.
const IN_GROUPS_OF: usize = 3;
/// `search.quiet`.
const QUIET: i64 = 300;
/// `follow.at_most`.
const AT_MOST: i64 = 50;

/// `Typed`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Typed {
    pub text: String,
}

/// `Moved`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Moved {
    pub x: i32,
    pub y: i32,
    pub time_ms: i64,
}

/// `Reading`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Reading {
    pub celsius: i64,
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `typed`.
    Typed(Typed),
    /// Into `pointer`.
    Pointer(Moved),
    /// Into `readings`.
    Readings(Reading),
    /// The clock's `Tick`, answering `search`'s `After`.
    Search,
}

/// An event the program sends to the outside world.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `After: { to: clock, ms }`, from `search`.
    After { ms: i64 },
    Point { x: i32, y: i32 },
    Total { celsius: i64 },
    Query { text: String },
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `search`: the newest event, waiting for the list to be quiet.
    search_waiting: Option<Typed>,
    /// `follow`: the time of the newest event that passed.
    follow_last: Option<i64>,
    /// `batched`: the group so far, oldest first, and how many it holds.
    batched: [Reading; IN_GROUPS_OF],
    batched_len: usize,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            In::Typed(e) => {
                self.search_waiting = Some(e);
                out.push(Out::After { ms: QUIET });
            }
            In::Pointer(e) => {
                if self.follow_last.is_none_or(|t| e.time_ms - t >= AT_MOST) {
                    self.follow_last = Some(e.time_ms);
                    out.push(Out::Point { x: e.x, y: e.y });
                }
            }
            In::Readings(e) => {
                self.batched[self.batched_len] = e;
                self.batched_len += 1;
                if self.batched_len == IN_GROUPS_OF {
                    self.batched_len = 0;
                    out.push(Out::Total { celsius: self.batched[0].celsius + self.batched[1].celsius + self.batched[2].celsius });
                }
            }
            In::Search => {
                if let Some(e) = self.search_waiting.take() {
                    out.push(Out::Query { text: e.text });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn typed(text: &str) -> In {
        In::Typed(Typed { text: text.into() })
    }

    fn moved(x: i32, time_ms: i64) -> In {
        In::Pointer(Moved { x, y: x, time_ms })
    }

    /// A search goes out once typing has been quiet: a `Tick` sends the newest text, once.
    #[test]
    fn the_search_waits_for_quiet() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        assert_eq!(app.handle(typed("a")), [Out::After { ms: 300 }]);
        assert_eq!(app.handle(typed("ap")), [Out::After { ms: 300 }]);
        assert_eq!(app.handle(In::Search), [Out::Query { text: "ap".into() }]);
        assert!(app.handle(In::Search).is_empty());
        assert_eq!(app.handle(typed("app")), [Out::After { ms: 300 }]);
        assert_eq!(app.handle(In::Search), [Out::Query { text: "app".into() }]);
    }

    /// At most one move each 50 ms passes, by the moves' own times; the first passes.
    #[test]
    fn the_pointer_passes_at_most_once_each_50_ms() {
        let (mut app, _) = App::new();
        let passed: Vec<bool> = [(1, 0), (2, 20), (3, 49), (4, 50), (5, 80), (6, 101)].into_iter().map(|(x, t)| !app.handle(moved(x, t)).is_empty()).collect();
        assert_eq!(passed, [true, false, false, true, false, true]);
        assert_eq!(app.follow_last, Some(101));
    }

    /// Readings go out in threes, summed; the buffer starts again.
    #[test]
    fn readings_go_in_groups_of_three() {
        let (mut app, _) = App::new();
        let out: Vec<Vec<Out>> = [1, 2, 6, 4, 4, 4, 9].into_iter().map(|c| app.handle(In::Readings(Reading { celsius: c }))).collect();
        assert_eq!(out[2], [Out::Total { celsius: 9 }]);
        assert_eq!(out[5], [Out::Total { celsius: 12 }]);
        assert!(out[6].is_empty() && out[0].is_empty());
        assert_eq!(app.batched_len, 1);
    }
}
