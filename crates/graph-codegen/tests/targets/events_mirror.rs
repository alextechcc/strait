//! Target: watches that look again (`mirror` in `crates/graph/tests/events_rust.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! `mirror` watches `a.count` and answers each change with an `Increment` to `b`; `shower`
//! watches `b.count` and sends each new count to `display`. A watch's event changes another
//! watched value, so after each handed-in event the watches look again until nothing
//! changes, all of them first and then what each sends. The first looks, at `Start`, are
//! known when compiling: both counts are 0, `mirror` sends `b` an `Increment`, `shower` shows
//! 0, then 1. So `new()` is the state after them and the two `Show`s, and each watch's
//! memory is a plain count. What a watch sends inside is handled in place (`b`'s count), so
//! no queue is needed; a look that changes nothing ends it. (The evaluator's limit still
//! holds, and no cascade here can reach it: each look that sends changes a count that only
//! grows by one, which the next look sees as no change.)

/// The program this is the target of.
pub const PROGRAM: &str = r#"Increment: { id }; Changed: { id, old: Int | None, new: Int }; Show: { id, n: Int };
display: Entity: { id };
a: Receiver: { id, count: events_in.len };
b: Receiver: { id, count: events_in.len };
mirror: Receiver: Sender: { id, watch: Watch: { value: a.count, on_change: Changed }, events_out: match events_in[-1] { c: Changed => [Increment: { to: b }], _ => [] } };
shower: Receiver: Sender: { id, watch: Watch: { value: b.count, on_change: Changed }, events_out: match events_in[-1] { c: Changed => [Show: { to: display, n: c.new }], _ => [] } };
"#;

/// The things an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    A,
    B,
    Mirror,
    Shower,
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq)]
pub enum In {
    Increment { to: To },
    Changed { to: To, old: Option<i64>, new: i64 },
    Show { to: To, n: i64 },
}

/// An event the program sends outside, to `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Show { n: i64 },
}

impl Out {
    /// Who sent it.
    #[must_use]
    pub const fn from(&self) -> To {
        To::Shower
    }
}

/// The program running: the two counts, and what each watch last saw.
#[derive(Clone, Debug)]
pub struct App {
    a_count: i64,
    b_count: i64,
    mirror_watch: i64,
    shower_watch: i64,
}

impl App {
    /// Hands in `Start`: the watches' first looks, worked out when compiling.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let app = Self { a_count: 0, b_count: 1, mirror_watch: 0, shower_watch: 1 };
        (app, vec![Out::Show { n: 0 }, Out::Show { n: 1 }])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            In::Increment { to: To::A } | In::Changed { to: To::A, .. } | In::Show { to: To::A, .. } => self.a_count += 1,
            In::Increment { to: To::B } | In::Changed { to: To::B, .. } | In::Show { to: To::B, .. } => self.b_count += 1,
            In::Changed { to: To::Mirror, .. } => self.b_count += 1,
            In::Changed { to: To::Shower, new, .. } => out.push(Out::Show { n: new }),
            _ => {}
        }
        // the watches, until a look changes nothing: all look, then each sends
        loop {
            let (a, b) = (self.a_count, self.b_count);
            let mirror = a != self.mirror_watch;
            let shower = b != self.shower_watch;
            if !mirror && !shower {
                return out;
            }
            if mirror {
                self.mirror_watch = a;
                self.b_count += 1;
            }
            if shower {
                self.shower_watch = b;
                out.push(Out::Show { n: b });
            }
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Show { n }| format!("Show: {{ to: display, n: {n} }}")).collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(&first));
        for (rust, text) in [
            (In::Increment { to: To::A }, "Increment: { to: a }"),
            (In::Increment { to: To::B }, "Increment: { to: b }"),
            (In::Show { to: To::A, n: 1 }, "Show: { to: a, n: 1 }"),
            (In::Changed { to: To::Mirror, old: None, new: 4 }, "Changed: { to: mirror, old: None, new: 4 }"),
            (In::Changed { to: To::Shower, old: Some(1), new: 9 }, "Changed: { to: shower, old: 1, new: 9 }"),
        ] {
            let a = texts(&app.handle(rust));
            let b = evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
            assert_eq!(app.b_count.to_string(), ev.show("b.count").unwrap(), "{text}");
        }
    }
}
