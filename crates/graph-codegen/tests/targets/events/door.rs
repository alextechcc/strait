//! Target: a door, two doors (the events design of 2026-11-28). Hand-written first; the
//! generator is to be changed to match.
//!
//! - **An `EventHandler` is a fold.** `status`'s match is the recursion: `Init` (the first
//!   event) is where it starts, the event with `state.status` one step from the value one
//!   step ago. The deepest read back is `state`, so one value is kept and each event
//!   steps it in place: `self.front_door = self.front_door.step(e)`. No history is stored.
//! - **The step is a `const fn` of the value one step ago and the event**, one arm per arm of
//!   the match, in order; `[s, _] => s` is the last arm, `(s, _) => s`.
//! - **A kind made twice is written once**: both doors are `Status`s stepped by the same
//!   `step`; each door is its own `In` variant, carrying what a door hears (`DoorEvent`).
//! - **The set of the field, unnamed, is named for the field**: `Closed | Open | Locked` is
//!   `Status`, its start (`Init => Closed`) the `Default`.
//! - `check:` lines are proved when compiling and are not in the Rust; the test below runs
//!   the same fold.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Push: { id }; Lock: { id }; Unlock: { id };
Closed: id; Open: id; Locked: id;

Door: EventHandler: {
    status: match event {
        Init                    => Closed,
        e: Push | Lock | Unlock => match [state.status, e] {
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

check: (Door: { events: [Lock, Push, Push] }).status;
check: Locked;
"#;

/// `Push | Lock | Unlock`: what a door hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorEvent {
    Push,
    Lock,
    Unlock,
}

/// `Closed | Open | Locked`: a door's `status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Status {
    #[default]
    Closed,
    Open,
    Locked,
}

impl Status {
    /// `Door`'s step: the status after `e`, from the status one step ago.
    const fn step(self, e: DoorEvent) -> Status {
        match (self, e) {
            (Status::Closed, DoorEvent::Push) => Status::Open,
            (Status::Open, DoorEvent::Push) => Status::Closed,
            (Status::Closed, DoorEvent::Lock) => Status::Locked,
            (Status::Locked, DoorEvent::Unlock) => Status::Closed,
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

/// The program running: each door's status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `front_door.status`.
    front_door: Status,
    /// `back_door.status`.
    back_door: Status,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { front_door: Status::Closed, back_door: Status::Closed }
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
        let status = steps.iter().rev().fold(Status::default(), |s, &e| s.step(e));
        assert_eq!(status, Status::Locked);
    }

    /// Each door steps on its own events; a push while locked changes nothing.
    #[test]
    fn each_door_has_its_own_status() {
        let mut app = App::new();
        let script = [
            (In::FrontDoor(DoorEvent::Push), Status::Open, Status::Closed),
            (In::BackDoor(DoorEvent::Lock), Status::Open, Status::Locked),
            (In::BackDoor(DoorEvent::Push), Status::Open, Status::Locked),
            (In::FrontDoor(DoorEvent::Lock), Status::Open, Status::Locked),
            (In::FrontDoor(DoorEvent::Push), Status::Closed, Status::Locked),
            (In::BackDoor(DoorEvent::Unlock), Status::Closed, Status::Closed),
            (In::FrontDoor(DoorEvent::Unlock), Status::Closed, Status::Closed),
        ];
        for (event, front, back) in script {
            app.handle(event, &mut ());
            assert_eq!((app.front_door, app.back_door), (front, back), "{event:?}");
        }
    }
}
