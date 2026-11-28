//! Target: a timer that runs only while a door is open, two `EventOnChange`s on the door's state
//! (DESIGN_EVENTS.md, rewritten 2026-11-27, case 10). Hand-written first; the generator is
//! to be changed to match.
//!
//! - **`TimedDoor` is a `Door`** (`door.rs`): one `State`, stepped in place.
//! - **An `EventOnChange` looks after each run**, through `RunDone` on `runs`: it sends as its
//!   condition goes from `false` (or no earlier look) to `true`. Both conditions here read
//!   only the garage's state, a `Copy` value that changes only inside a run, and after every
//!   run each `EventOnChange` has seen it as it is. So what an `EventOnChange` saw last is the state at the start
//!   of the next run: a local `before`, and nothing is stored for either `EventOnChange`. Comparing
//!   `before` with the state after the step is both looks at once; the two conditions cannot
//!   both become true, so one `match` on the new state sends at most one of them.
//! - **The first look is at `Start`**, with no earlier look: the garage is `Closed`, so
//!   `stop_timer`'s condition becomes true and `new()` sends `StopTimer` (known when
//!   compiling).
//! - **What an `EventOnChange` sends to a thing outside is an `Out`**: `clock` is known, so no `to`;
//!   `every_ms: 1000` is a `const`. Each kind that goes out and is also an event of the
//!   program is its struct (`StartTimer`).
//! - **The clock's `Tick`s go back to whoever started it**: only the garage, so the host hands
//!   them into the garage's input (`In::Garage(Event::Tick)`); a tick changes no state, and
//!   with no change no `EventOnChange` sends. What an `EventOnChange` sends goes outside and changes nothing
//!   inside, so the run it starts has nothing for the `EventOnChange`s to see: no second look.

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

Tick:       { id };
StartTimer: { id, every_ms: Int64 };   // to clock; Ticks go to whoever started it
StopTimer:  { id };

TimedDoor: Door: {
    start_timer: EventOnChange: { value: state, send: match new { Open   => StartTimer: { to: clock, every_ms: 1000 }, _ => None } },
    stop_timer:  EventOnChange: { value: state, send: match new { Closed => StopTimer: { to: clock }, _ => None } },
};
garage: TimedDoor: { id };
"#;

/// `StartTimer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StartTimer {
    pub every_ms: i64,
}

/// What `start_timer` sends.
const START_TIMER: StartTimer = StartTimer { every_ms: 1000 };

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Push,
    Lock,
    Unlock,
    Tick,
    StartTimer(StartTimer),
    StopTimer,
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
    /// Into `garage`'s input; the clock's `Tick`s come here.
    Garage(Event),
}

/// An event the program sends to the outside world: to `clock`, from the garage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    StartTimer(StartTimer),
    StopTimer,
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `garage.state`.
    garage: State,
}

impl App {
    /// Hands in `Start`: the `EventOnChange`s look for the first time, and the garage is closed.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), vec![Out::StopTimer])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let In::Garage(e) = event;
        let before = self.garage;
        self.garage = before.step(e);
        // the `EventOnChange`s look: a condition that became true sends
        if self.garage == before {
            return Vec::new();
        }
        match self.garage {
            State::Open => vec![Out::StartTimer(START_TIMER)],
            State::Closed => vec![Out::StopTimer],
            State::Locked => Vec::new(),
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
        let (mut app, start) = App::new();
        assert_eq!(start, [Out::StopTimer]);
        let script = [
            (Event::Push, vec![Out::StartTimer(StartTimer { every_ms: 1000 })]),
            (Event::Tick, vec![]),
            (Event::Lock, vec![]),
            (Event::Tick, vec![]),
            (Event::Push, vec![Out::StopTimer]),
            (Event::Lock, vec![]),
            (Event::Push, vec![]),
            (Event::Unlock, vec![Out::StopTimer]),
            (Event::StopTimer, vec![]),
            (Event::Push, vec![Out::StartTimer(START_TIMER)]),
        ];
        for (e, out) in script {
            assert_eq!(app.handle(In::Garage(e)), out, "{e:?}");
        }
        assert_eq!(app.garage, State::Open);
    }
}
