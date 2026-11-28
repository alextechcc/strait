//! **Replaced** by `events/door.rs` and `events/alarm.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: two doors, each a `Machine` (DESIGN_EVENTS.md, case 4), and a watch on the front
//! door's state that tells a pager outside (case 12's `door_log`). Hand-written first; the
//! generator is to be changed to match.
//!
//! A `Machine` keeps its state: `states` and `before` are its earlier values, but nothing here
//! reads further back than `before`, and only inside the step, so each door is one
//! `DoorState` updated in place (`&mut`) by `DoorState::step`, the `match` of the definition.
//! `Init`'s arm is the state each door starts in (`DoorState::INIT`, a `const`).
//!
//! An event to a door is a direct call of its step: the receiver is known when compiling.
//! The watch keeps the front door's state when it last looked; a change is the
//! `DoorMoved` it sends `door_log`, which sends it on to `pager`: one `Out`.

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
front_door: Door: Receiver: { id };
back_door:  Door: Receiver: { id };

pager: Entity: { id };
DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
door_log: Receiver: Sender: {
    id,
    watch:      Watch: { value: front_door.state, on_change: DoorMoved },
    events_out: match events_in[-1] { m: DoorMoved => [{ ..m, to: pager }], _ => [] },
};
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
    FrontDoor,
    BackDoor,
    DoorLog,
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// An event handed in: one variant per kind of the program, each with where it goes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Push { to: To },
    Lock { to: To },
    Unlock { to: To },
    DoorMoved { to: To, old: Option<DoorState>, new: DoorState },
}

/// An event the program sends outside: `DoorMoved` to `pager`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    DoorMoved { old: Option<DoorState>, new: DoorState },
}

/// The program running: each door's state, and what the watch last saw.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    front_door: DoorState,
    back_door: DoorState,
    door_log_watch: Option<DoorState>,
}

impl App {
    /// Hands in `Start` and gives what was sent: the watch's first look.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let mut app = Self { front_door: DoorState::INIT, back_door: DoorState::INIT, door_log_watch: None };
        let mut out = Vec::new();
        app.watches(&mut out);
        (app, out)
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        let step = match &event {
            In::Push { .. } => Some(DoorEvent::Push),
            In::Lock { .. } => Some(DoorEvent::Lock),
            In::Unlock { .. } => Some(DoorEvent::Unlock),
            In::DoorMoved { .. } => None,
        };
        match (event, step) {
            (In::Push { to: To::FrontDoor } | In::Lock { to: To::FrontDoor } | In::Unlock { to: To::FrontDoor }, Some(e)) => {
                self.front_door = self.front_door.step(e);
            }
            (In::Push { to: To::BackDoor } | In::Lock { to: To::BackDoor } | In::Unlock { to: To::BackDoor }, Some(e)) => {
                self.back_door = self.back_door.step(e);
            }
            // `door_log` sends a `DoorMoved` on to the pager
            (In::DoorMoved { to: To::DoorLog, old, new }, _) => out.push(Out::DoorMoved { old, new }),
            // heard and answered with nothing (a door hears a `DoorMoved` and does not step),
            // or heard by nobody
            _ => {}
        }
        self.watches(&mut out);
        out
    }

    fn watches(&mut self, out: &mut Vec<Out>) {
        if self.door_log_watch != Some(self.front_door) {
            out.push(Out::DoorMoved { old: self.door_log_watch, new: self.front_door });
            self.door_log_watch = Some(self.front_door);
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn state(s: Option<DoorState>) -> &'static str {
        match s {
            None => "None",
            Some(DoorState::Closed) => "Closed",
            Some(DoorState::Open) => "Open",
            Some(DoorState::Locked) => "Locked",
        }
    }

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|Out::DoorMoved { old, new }| format!("DoorMoved: {{ to: pager, old: {}, new: {} }}", state(*old), state(Some(*new))))
            .collect()
    }

    fn evaluated(out: Vec<graph_compiler::book::events::Sent>) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_step_is_the_definitions_match() {
        use DoorEvent::*;
        let mut s = DoorState::INIT;
        for e in [Push, Push, Lock] {
            s = s.step(e);
        }
        // `(Door: { events_in: [Push, Push, Lock] }).state` is `Locked`
        assert_eq!(s, DoorState::Locked);
    }

    /// The Rust and the evaluator agree, event by event.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_send_the_same() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert_eq!(texts(&start), evaluated(first));
        let script = [
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Push { to: To::BackDoor }, "Push: { to: back_door }"),
            (In::Lock { to: To::FrontDoor }, "Lock: { to: front_door }"),
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Lock { to: To::FrontDoor }, "Lock: { to: front_door }"),
            (In::Push { to: To::FrontDoor }, "Push: { to: front_door }"),
            (In::Unlock { to: To::FrontDoor }, "Unlock: { to: front_door }"),
            (In::DoorMoved { to: To::FrontDoor, old: None, new: DoorState::Open }, "DoorMoved: { to: front_door, old: None, new: Open }"),
            (In::DoorMoved { to: To::DoorLog, old: None, new: DoorState::Open }, "DoorMoved: { to: door_log, old: None, new: Open }"),
        ];
        for (rust, text) in script {
            let a = texts(&app.handle(rust));
            let b = evaluated(ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")));
            assert_eq!(a, b, "{text}");
        }
        assert_eq!(ev.show("back_door.state").unwrap(), "Open");
        assert_eq!(app.back_door, DoorState::Open);
    }
}
