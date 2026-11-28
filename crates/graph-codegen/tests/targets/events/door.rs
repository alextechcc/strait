//! Target: a door, two doors (DESIGN_EVENTS.md, rewritten 2026-11-27, case 4). Hand-written
//! first; the generator is to be changed to match.
//!
//! - **A `Recurrence` is a fold.** `state`'s match is the recursion: `[]` is where it starts,
//!   `[e, ..]` with `history[1].state` is one step from the value one step ago. The deepest
//!   `history` read is `history[1]` and the deepest pattern `[e, ..]`, so one value is kept
//!   and each event steps it in place: `self.front_door = self.front_door.step(e)`. The
//!   recursion is never worked out again, and no history is stored.
//! - **The step is a `const fn` of the value one step ago and the newest event**, one arm per
//!   arm of the match, in order; `[s, _] => s` is the last arm, `(s, _) => s`.
//! - **A kind made twice is written once**: both doors are `State`s stepped by the same
//!   `step`; each door's input is its own `In` variant.
//! - **An input nobody narrows takes any event of the program** (`[Event; _]`), so its `In`
//!   variant carries `Event`, an `enum` of every kind the program declares (here all three
//!   carry nothing).
//! - **The set of the field, unnamed, is named for the field** (convention 2): `Closed |
//!   Open | Locked` is `State`, its start (`[] => Closed`) the `Default`.
//! - `check:` lines are proved when compiling and are not in the Rust; the test below runs
//!   the same fold.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: Recurrence: {
    steps: [Event; _],
    state: match steps {
        []      => Closed,
        [e, ..] => match [history[1].state, e] {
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

check: (Door: { steps: [Lock, Push, Push] }).state;
check: Locked;
"#;

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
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
    const fn step(self, e: Event) -> State {
        match (self, e) {
            (State::Closed, Event::Push) => State::Open,
            (State::Open, Event::Push) => State::Closed,
            (State::Closed, Event::Lock) => State::Locked,
            (State::Locked, Event::Unlock) => State::Closed,
            (s, _) => s,
        }
    }
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// An event into `front_door`'s input.
    FrontDoor(Event),
    /// An event into `back_door`'s input.
    BackDoor(Event),
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: each door's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `front_door.state`.
    front_door: State,
    /// `back_door.state`.
    back_door: State,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::FrontDoor(e) => self.front_door = self.front_door.step(e),
            In::BackDoor(e) => self.back_door = self.back_door.step(e),
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The program's `check`: `[Lock, Push, Push]` (newest first) leaves a door locked.
    #[test]
    fn the_check_holds() {
        let steps = [Event::Lock, Event::Push, Event::Push];
        let state = steps.iter().rev().fold(State::default(), |s, &e| s.step(e));
        assert_eq!(state, State::Locked);
    }

    /// Each door steps on its own events; a push while locked changes nothing.
    #[test]
    fn each_door_has_its_own_state() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        let script = [
            (In::FrontDoor(Event::Push), State::Open, State::Closed),
            (In::BackDoor(Event::Lock), State::Open, State::Locked),
            (In::BackDoor(Event::Push), State::Open, State::Locked),
            (In::FrontDoor(Event::Lock), State::Open, State::Locked),
            (In::FrontDoor(Event::Push), State::Closed, State::Locked),
            (In::BackDoor(Event::Unlock), State::Closed, State::Closed),
            (In::FrontDoor(Event::Unlock), State::Closed, State::Closed),
        ];
        for (event, front, back) in script {
            assert!(app.handle(event).is_empty());
            assert_eq!((app.front_door, app.back_door), (front, back), "{event:?}");
        }
    }
}
