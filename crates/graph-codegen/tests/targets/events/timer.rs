//! Target: a garage door that runs a timer while it is open (the events design of
//! 2026-11-28: a handler hears a value's changes with `Changed: { watched: … }`). Hand-written
//! first; the generator is to be changed to match.
//!
//! - **`Changed: { watched: garage.status }` in `timer`'s arms**: the library's `Changed`
//!   (`{ id, watched, old, new }`) reaches `timer` whenever `garage.status` changes, once the event
//!   that changed it has been handled. In Rust nothing is built: the value it had before the
//!   event is a local (`was`: it changes only inside `handle`, so the value at the start is
//!   the one last compared), compared in the one arm that can change it, and the change goes
//!   straight into `timer`'s update, the arm of its `match` that `new` takes.
//! - **The first look is `start`**: the runtime looks at each watched value once before any
//!   event (`old` is `None`), so `timer` hears the garage `Closed` and sends `StopTimer`.
//!   Every value is known then, so `start` only sends constants; a host calls it once.
//! - **What `timer` sends goes through `Outputs`**: `clock` is outside, so `start_timer` and
//!   `stop_timer`; `START_TIMER` is known when compiling.
//! - **The clock's `Tick`s come back to whoever started it**: `In::Timer(Tick)`, which changes
//!   nothing here.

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
garage: Door: { id };

Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };
timer: EventHandler: {
    id,
    send: match event {
        Changed: { watched: garage.status, new: Open }   => StartTimer: { to: clock, every_ms: 1000 },
        Changed: { watched: garage.status, new: Closed } => StopTimer: { to: clock },
        Tick                                        => None,
        _                                           => None,
    },
};
"#;

/// `Push | Lock | Unlock`: what a door hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DoorEvent {
    Push,
    Lock,
    Unlock,
}

/// `Tick`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tick;

/// `StartTimer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StartTimer {
    pub every_ms: i64,
}

/// `StopTimer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StopTimer;

/// What `timer` sends as the garage opens.
const START_TIMER: StartTimer = StartTimer { every_ms: 1000 };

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

/// An event handed in, by the path of what hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `garage`.
    Garage(DoorEvent),
    /// Into `timer`: the clock's `Tick`s.
    Timer(Tick),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `StartTimer: { to: clock, every_ms }`, from `timer`.
    fn start_timer(&mut self, e: StartTimer);
    /// `StopTimer: { to: clock }`, from `timer`.
    fn stop_timer(&mut self, e: StopTimer);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    StartTimer(StartTimer),
    StopTimer(StopTimer),
}

impl<F: FnMut(Out)> Outputs for F {
    fn start_timer(&mut self, e: StartTimer) {
        self(Out::StartTimer(e));
    }
    fn stop_timer(&mut self, e: StopTimer) {
        self(Out::StopTimer(e));
    }
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `garage.status`.
    garage: Status,
}

impl App {
    /// The program before any event: the garage closed.
    #[must_use]
    pub const fn new() -> Self {
        Self { garage: Status::Closed }
    }

    /// Sends what the program sends before any event: the first look at `garage.status`.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.stop_timer(StopTimer);
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        match e {
            In::Garage(e) => {
                let was = self.garage;
                self.garage = was.step(e);
                // `timer` hears `garage.status`'s change
                if self.garage != was {
                    match self.garage {
                        Status::Open => out.start_timer(START_TIMER),
                        Status::Closed => out.stop_timer(StopTimer),
                        Status::Locked => {}
                    }
                }
            }
            In::Timer(Tick) => {}
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// The timer is started as the door opens and stopped as it closes; ticks and locking
    /// change nothing.
    #[test]
    fn the_timer_runs_while_the_door_is_open() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |o| first.push(o));
        assert_eq!(first, [Out::StopTimer(StopTimer)]);
        let script = [
            (In::Garage(DoorEvent::Push), vec![Out::StartTimer(StartTimer { every_ms: 1000 })]),
            (In::Timer(Tick), vec![]),
            (In::Garage(DoorEvent::Lock), vec![]),
            (In::Timer(Tick), vec![]),
            (In::Garage(DoorEvent::Push), vec![Out::StopTimer(StopTimer)]),
            (In::Garage(DoorEvent::Lock), vec![]),
            (In::Garage(DoorEvent::Push), vec![]),
            (In::Garage(DoorEvent::Unlock), vec![Out::StopTimer(StopTimer)]),
            (In::Garage(DoorEvent::Push), vec![Out::StartTimer(START_TIMER)]),
        ];
        for (e, sent) in script {
            let mut out = Vec::new();
            app.handle(e, &mut |o| out.push(o));
            assert_eq!(out, sent, "{e:?}");
        }
        assert_eq!(app.garage, Status::Open);
    }
}
