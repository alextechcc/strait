//! Target: rates on `EventHandler` (TODO.md, "Fewer pieces": `quiet`, `at_most`,
//! `in_groups_of` apply to `received`): a debounced search box, a throttled pointer and
//! readings in groups. Hand-written first; the generator is to be changed to match.
//!
//! - **`quiet: 300` is the newest event waiting, and a `TickRequest`**: each `Typed` replaces the
//!   one waiting (`search_waiting: Option<Typed>`) and asks the clock for a `Tick` 300 ms
//!   later (`out.tick_request`, which replaces the one asked for before: the host forgets it). The
//!   clock's `Tick` comes back to the handler that asked (`In::Search(Tick)`), and sends with
//!   the event that waited, once (`take`).
//! - **`at_most: 50` is the time of the newest event that passed** (`follow_last:
//!   Option<i64>`), by the events' own `time_ms`: an event passes when 50 ms have gone by
//!   since it, and the first passes.
//! - **`in_groups_of: 3` is a fixed buffer and a count** (`[Reading; 3]` and a `usize`): no
//!   allocation, the group's size known when compiling. The third reading sends with
//!   `receive` the group, newest first (`[c, b, a]`: `a` is the buffer's first), and empties
//!   the buffer.
//! - Each rate's number is a `const` named for its field. What is sent goes to things
//!   outside, known when compiling: one `Outputs` method per kind.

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

search: EventHandler: { id, received: typed, quiet: 300, send: match receive {
    t: Typed => Query: { to: finder, text: t.text },
    _        => None,
} };
follow: EventHandler: { received: pointer, at_most: 50, send: match receive {
    m: Moved => Point: { to: screen, x: m.x, y: m.y },
    _        => None,
} };
batched: EventHandler: { received: readings, in_groups_of: 3, send: match receive {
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

/// `Tick`: the clock's answer to a `TickRequest`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tick;

/// `TickRequest`: a `Tick` asked of the clock, `ms` from now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TickRequest {
    pub ms: i64,
}

/// `Query`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Query {
    pub text: String,
}

/// `Point`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// `Total`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Total {
    pub celsius: i64,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `typed`.
    Typed(Typed),
    /// Into `pointer`.
    Pointer(Moved),
    /// Into `readings`.
    Readings(Reading),
    /// Into `search`: the clock's `Tick`, answering its `TickRequest`.
    Search(Tick),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `TickRequest: { to: clock, ms }`, from `search`.
    fn tick_request(&mut self, e: TickRequest);
    /// `Query: { to: finder, text }`, from `search`.
    fn query(&mut self, e: Query);
    /// `Point: { to: screen, x, y }`, from `follow`.
    fn point(&mut self, e: Point);
    /// `Total: { to: log, celsius }`, from `batched`.
    fn total(&mut self, e: Total);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    TickRequest(TickRequest),
    Query(Query),
    Point(Point),
    Total(Total),
}

impl<F: FnMut(Out)> Outputs for F {
    fn tick_request(&mut self, e: TickRequest) {
        self(Out::TickRequest(e));
    }
    fn query(&mut self, e: Query) {
        self(Out::Query(e));
    }
    fn point(&mut self, e: Point) {
        self(Out::Point(e));
    }
    fn total(&mut self, e: Total) {
        self(Out::Total(e));
    }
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
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { search_waiting: None, follow_last: None, batched: [Reading { celsius: 0 }; IN_GROUPS_OF], batched_len: 0 }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        match e {
            In::Typed(e) => {
                self.search_waiting = Some(e);
                out.tick_request(TickRequest { ms: QUIET });
            }
            In::Pointer(e) => {
                if self.follow_last.is_none_or(|t| e.time_ms - t >= AT_MOST) {
                    self.follow_last = Some(e.time_ms);
                    out.point(Point { x: e.x, y: e.y });
                }
            }
            In::Readings(e) => {
                self.batched[self.batched_len] = e;
                self.batched_len += 1;
                if self.batched_len == IN_GROUPS_OF {
                    self.batched_len = 0;
                    out.total(Total { celsius: self.batched[0].celsius + self.batched[1].celsius + self.batched[2].celsius });
                }
            }
            In::Search(Tick) => {
                if let Some(e) = self.search_waiting.take() {
                    out.query(Query { text: e.text });
                }
            }
        }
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

    fn sent(app: &mut App, e: In) -> Vec<Out> {
        let mut out = Vec::new();
        app.handle(e, &mut |o| out.push(o));
        out
    }

    /// A search goes out once typing has been quiet: a `Tick` sends the newest text, once.
    #[test]
    fn the_search_waits_for_quiet() {
        let mut app = App::new();
        let after = || Out::TickRequest(TickRequest { ms: 300 });
        assert_eq!(sent(&mut app, typed("a")), [after()]);
        assert_eq!(sent(&mut app, typed("ap")), [after()]);
        assert_eq!(sent(&mut app, In::Search(Tick)), [Out::Query(Query { text: "ap".into() })]);
        assert!(sent(&mut app, In::Search(Tick)).is_empty());
        assert_eq!(sent(&mut app, typed("app")), [after()]);
        assert_eq!(sent(&mut app, In::Search(Tick)), [Out::Query(Query { text: "app".into() })]);
    }

    /// At most one move each 50 ms passes, by the moves' own times; the first passes.
    #[test]
    fn the_pointer_passes_at_most_once_each_50_ms() {
        let mut app = App::new();
        let passed: Vec<bool> = [(1, 0), (2, 20), (3, 49), (4, 50), (5, 80), (6, 101)].into_iter().map(|(x, t)| !sent(&mut app, moved(x, t)).is_empty()).collect();
        assert_eq!(passed, [true, false, false, true, false, true]);
        assert_eq!(app.follow_last, Some(101));
    }

    /// Readings go out in threes, summed; the buffer starts again.
    #[test]
    fn readings_go_in_groups_of_three() {
        let mut app = App::new();
        let out: Vec<Vec<Out>> = [1, 2, 6, 4, 4, 4, 9].into_iter().map(|c| sent(&mut app, In::Readings(Reading { celsius: c }))).collect();
        assert_eq!(out[2], [Out::Total(Total { celsius: 9 })]);
        assert_eq!(out[5], [Out::Total(Total { celsius: 12 })]);
        assert!(out[6].is_empty() && out[0].is_empty());
        assert_eq!(app.batched_len, 1);
    }
}
