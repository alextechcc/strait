//! Target: a door, two doors (the events design of 2026-11-28). Hand-written first; the
//! generator is to be changed to match.
//!
//! - **An `EventHandler` is a fold.** `state`'s match is the recursion: `None` (before any
//!   event) is where it starts, the event with `history[1].state` one step from the value one
//!   step ago. The deepest `history` read is `history[1]`, so one value is kept and each event
//!   steps it in place: `self.front_door = self.front_door.step(e)`. No history is stored.
//! - **The step is a `const fn` of the value one step ago and the event**, one arm per arm of
//!   the match, in order; `[s, _] => s` is the last arm, `(s, _) => s`.
//! - **A kind made twice is written once**: both doors are `State`s stepped by the same
//!   `step`; each door is its own `In` variant, carrying what a door hears (`DoorEvent`).
//! - **The set of the field, unnamed, is named for the field**: `Closed | Open | Locked` is
//!   `State`, its start (`None => Closed`) the `Default`.
//! - `check:` lines are proved when compiling and are not in the Rust; the test below runs
//!   the same fold.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: EventHandler: {
    receive: None | Push | Lock | Unlock,
    state: match receive {
        None => Closed,
        e    => match [history[1].state, e] {
            [Closed, Push]   => Open,
            [Open,   Push]   => Closed,
            [Closed, Lock]   => Locked,
            [Locked, Unlock] => Closed,
            [s, _]           => s,
        },
    },
};
front_door: Door: { id };
back_door:  Door: { id };

check: (Door: { received: [Lock, Push, Push] }).state;
check: Locked;
"#;

/// `Push | Lock | Unlock`: what a door hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorEvent {
    Push,
    Lock,
    Unlock,
}

/// `Closed | Open | Locked`: a door's `state`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum State {
    #[default]
    Closed,
    Open,
    Locked,
}

impl State {
    /// `Door`'s step: the state after `e`, from the state one step ago.
    const fn step(self, e: DoorEvent) -> State {
        match (self, e) {
            (State::Closed, DoorEvent::Push) => State::Open,
            (State::Open, DoorEvent::Push) => State::Closed,
            (State::Closed, DoorEvent::Lock) => State::Locked,
            (State::Locked, DoorEvent::Unlock) => State::Closed,
            (s, _) => s,
        }
    }
}

/// An event handed in, by the path of what hears it (a thing, or a list no thing owns).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `front_door`.
    FrontDoor(DoorEvent),
    /// Into `back_door`.
    BackDoor(DoorEvent),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// The program running: each door's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `front_door.state`.
    front_door: State,
    /// `back_door.state`.
    back_door: State,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { front_door: State::Closed, back_door: State::Closed }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        match e {
            In::FrontDoor(e) => self.front_door = self.front_door.step(e),
            In::BackDoor(e) => self.back_door = self.back_door.step(e),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The program's `check`: `[Lock, Push, Push]` (newest first) leaves a door locked.
    #[test]
    fn the_check_holds() {
        let steps = [DoorEvent::Lock, DoorEvent::Push, DoorEvent::Push];
        let state = steps.iter().rev().fold(State::default(), |s, &e| s.step(e));
        assert_eq!(state, State::Locked);
    }

    /// Each door steps on its own events; a push while locked changes nothing.
    #[test]
    fn each_door_has_its_own_state() {
        let mut app = App::new();
        let script = [
            (In::FrontDoor(DoorEvent::Push), State::Open, State::Closed),
            (In::BackDoor(DoorEvent::Lock), State::Open, State::Locked),
            (In::BackDoor(DoorEvent::Push), State::Open, State::Locked),
            (In::FrontDoor(DoorEvent::Lock), State::Open, State::Locked),
            (In::FrontDoor(DoorEvent::Push), State::Closed, State::Locked),
            (In::BackDoor(DoorEvent::Unlock), State::Closed, State::Closed),
            (In::FrontDoor(DoorEvent::Unlock), State::Closed, State::Closed),
        ];
        for (event, front, back) in script {
            app.handle(event, &mut ());
            assert_eq!((app.front_door, app.back_door), (front, back), "{event:?}");
        }
    }
}
