//! **Replaced** by `events/timer.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a door that keeps a timer running while it is open (DESIGN_EVENTS.md, case 10;
//! `TIMED` in `crates/graph-compiler/tests/events.rs`). Hand-written first; the generator is
//! to be changed to match.
//!
//! `TimedDoor` is a `Door` (`events_door.rs`: one `DoorState`, stepped in place by the
//! definition's `match`) that is also a `Sender`. Its `events_out` reads `before.state` and
//! `state`: the state the step arrived to and the state after it. So handling a step keeps
//! the state before it in a local, steps, and compares the two; `before` is never stored.
//! A `Machine` that sends answers each of its steps (`handled` is its `steps`), not each
//! event it hears: the arms of the `match` on the handed-in event say which are steps, so a
//! `Tick` (or a `StartTimer` handed in) goes to an arm that sends nothing. Its `Init` step
//! (at `Start`) sends nothing either: `before.state` is `None` there, which only `_` takes,
//! so `new()` sends nothing, known when compiling.
//!
//! `clock` is no receiver of the program, so `StartTimer` and `StopTimer` are `Out`s. The
//! clock sends its `Tick`s to who started it: only the garage sends these, so `from` is known
//! when compiling and `Out::from` gives it.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;
Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open,   Push]   => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};
Tick:       { id };
StartTimer: { id, every_ms: Int64 };
StopTimer:  { id };

TimedDoor: Door: Receiver: Sender: {
    events_out: match [before.state, state] {
        [Closed, Open] => [StartTimer: { to: clock, every_ms: 1000 }],
        [Open, Closed] => [StopTimer: { to: clock }],
        _              => [],
    },
};
garage: TimedDoor: { id };
"#;

/// `Closed | Open | Locked`: a door's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorState {
    Closed,
    Open,
    Locked,
}

/// The kinds a `Door` steps on (its `on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorEvent {
    Push,
    Lock,
    Unlock,
}

impl DoorState {
    /// `Init`'s arm.
    pub const INIT: Self = Self::Closed;

    /// One step: the state after `event`, from the state before it.
    #[must_use]
    pub const fn step(self, event: DoorEvent) -> Self {
        match (self, event) {
            (Self::Closed, DoorEvent::Push) => Self::Open,
            (Self::Open, DoorEvent::Push) => Self::Closed,
            (Self::Closed, DoorEvent::Lock) => Self::Locked,
            (Self::Locked, DoorEvent::Unlock) => Self::Closed,
            (before, _) => before,
        }
    }
}

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Garage,
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Push { to: To },
    Lock { to: To },
    Unlock { to: To },
    Tick { to: To },
    StartTimer { to: To, every_ms: i64 },
    StopTimer { to: To },
}

/// An event the program sends outside, to `clock`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    StartTimer { every_ms: i64 },
    StopTimer,
}

impl Out {
    /// Who sent it: where the clock's `Tick`s go.
    #[must_use]
    pub const fn from(&self) -> To {
        match self {
            Out::StartTimer { .. } | Out::StopTimer => To::Garage,
        }
    }
}

/// The program running: the garage door's state.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    garage: DoorState,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { garage: DoorState::INIT }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let step = match event {
            In::Push { to: To::Garage } => DoorEvent::Push,
            In::Lock { to: To::Garage } => DoorEvent::Lock,
            In::Unlock { to: To::Garage } => DoorEvent::Unlock,
            // heard and not a step (a `Tick`), or heard by nobody
            _ => return Vec::new(),
        };
        let before = self.garage;
        self.garage = before.step(step);
        match (before, self.garage) {
            (DoorState::Closed, DoorState::Open) => vec![Out::StartTimer { every_ms: 1000 }],
            (DoorState::Open, DoorState::Closed) => vec![Out::StopTimer],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|o| match o {
                Out::StartTimer { every_ms } => format!("StartTimer: {{ to: clock, every_ms: {every_ms} }}"),
                Out::StopTimer => "StopTimer: { to: clock }".to_string(),
            })
            .collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    fn state(s: DoorState) -> &'static str {
        match s {
            DoorState::Closed => "Closed",
            DoorState::Open => "Open",
            DoorState::Locked => "Locked",
        }
    }

    /// The Rust and the evaluator agree, event by event: what is sent, who sent it, and the
    /// door's state.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
            (In::StartTimer { to: To::Garage, every_ms: 5 }, "StartTimer: { to: garage, every_ms: 5 }"),
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Tick { to: To::Garage }, "Tick: { to: garage }"),
            (In::Lock { to: To::Garage }, "Lock: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Unlock { to: To::Garage }, "Unlock: { to: garage }"),
            (In::Push { to: To::Topic("all".into()) }, "Push: { to: \"all\" }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
            (In::Lock { to: To::Garage }, "Lock: { to: garage }"),
            (In::Push { to: To::Garage }, "Push: { to: garage }"),
        ];
        for (rust, text) in script {
            let a = app.handle(rust);
            let b = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(texts(&a), evaluated(&b), "{text}");
            for (o, s) in a.iter().zip(&b) {
                assert_eq!(o.from(), To::Garage);
                assert_eq!(s.from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("garage"), "{text}");
            }
            assert_eq!(state(app.garage), ev.show("garage.state").unwrap(), "{text}");
        }
    }
}
