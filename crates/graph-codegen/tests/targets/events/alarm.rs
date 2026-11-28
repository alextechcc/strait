//! Target: an alarm when the room gets too hot, and a log of the door's moves
//! (DESIGN_EVENTS.md, rewritten 2026-11-27, case 12: three `EventOnChange`s).
//! Hand-written first; the generator is to be changed to match.
//!
//! The room is `filter.rs`'s (`ExpFilter` over the topic `kitchen`, numbers `F64`: `f64`),
//! the front door is `door.rs`'s.
//!
//! - **`EventOnChange` look after each run**, in the order they are written (`hot_alert`,
//!   `cooled`, `door_log`), inline at the end of `handle`. Nothing of them is ever a value:
//!   no `RunDone` is stored, and `runs` keeps nothing.
//! - **What an `EventOnChange` saw last** (`history[1].condition`): the two conditions read the room's
//!   value, which a run can change, so each `EventOnChange` keeps the `bool` it saw, and the run
//!   compares the condition now with it. (Working the condition out again from the value
//!   before the run would cost a second comparison and a kept `f64` for a `bool`.)
//! - **What an `EventOnChange` saw last** (`history[1].value`): the door's state is a `Copy` value
//!   that changes only inside a run, so what the watch saw is the state at the start of the
//!   run: a local `door`, nothing stored. Its event reads `old`, which is that local.
//! - **The first look is at `Start`**, every value known: `hot_alert` sees `false` and sends
//!   nothing, `cooled` sees `true` and sends `Cooled`, `door_log` has no earlier look and
//!   sends `DoorMoved: { old: None, new: Closed }` into `notices`. So `new()` sends `Cooled`,
//!   starts each `EventOnChange`'s `bool` with what it saw (no `Option`), and starts the log with that
//!   move.
//! - **What a watch sends inside starts a new run**, which ends with another look. A
//!   `DoorMoved` into `notices` changes only the log, which no `EventOnChange` reads, so
//!   the second look sees nothing new and is not written: the move is pushed in place.
//! - **`notices[0..100]` keeps the newest hundred** moves (`log.rs`), each a `Copy` struct.
//! - `pager` is no thing of the program with an input: `TooHot` and `Cooled` are `Out`s.
//! - `f64` arithmetic cannot fail, so `handle` is no `Result`. A NaN reading makes the room
//!   NaN, which is neither `> 30` nor `<= 30`: both conditions are `false`.
//!
//! (The design sends `DoorMoved` to case 3's `notices: [Notice; _]`, which a `DoorMoved` does
//! not fit; here `notices` is `[DoorMoved; _]`. Report, "Choices".)

use std::collections::VecDeque;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: F64 };
ExpFilter: Recurrence: {
    smoothing: F64,
    initial:   F64,
    value: match steps {
        []      => initial,
        [r, ..] => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { steps: kitchen, smoothing: 0.2f64, initial: 20f64 };

Push: { id }; Lock: { id }; Unlock: { id };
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

TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: EventOnChange: { value: room.value > 30,  send: match new { true => TooHot: { to: pager }, _ => None } };
cooled:    EventOnChange: { value: room.value <= 30, send: match new { true => Cooled: { to: pager }, _ => None } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log:  EventOnChange: { value: front_door.state, send: DoorMoved: { to: notices, old, new } };
log:       { moves: notices[0..100] };
"#;

/// How many moves `log` reads: `notices[0..100]`.
pub const LOG_MOVES: usize = 100;

/// `room.smoothing`.
const SMOOTHING: f64 = 0.2;
/// `1 - room.smoothing`.
const KEEP: f64 = 1.0 - SMOOTHING;
/// `room.initial`.
const INITIAL: f64 = 20.0;
/// What both `EventOnChange`s compare the room with.
const TOO_HOT: f64 = 30.0;

/// `Reading`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub value: f64,
}

/// `Closed | Open | Locked`: a door's `state`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum State {
    #[default]
    Closed,
    Open,
    Locked,
}

/// `DoorMoved`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DoorMoved {
    pub old: Option<State>,
    pub new: State,
}

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Reading(Reading),
    Push,
    Lock,
    Unlock,
    TooHot,
    Cooled,
    DoorMoved(DoorMoved),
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

/// An event handed in: one variant per input and topic of the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    /// A reading into the topic `kitchen`.
    Kitchen(Reading),
    /// Into `front_door`'s input.
    FrontDoor(Event),
    /// A move into the topic `notices`.
    Notices(DoorMoved),
}

/// An event the program sends to the outside world: to `pager`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// From `hot_alert`.
    TooHot,
    /// From `cooled`.
    Cooled,
}

/// The program running.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// `room.value`.
    room_value: f64,
    /// `front_door.state`.
    front_door: State,
    /// `hot_alert`: its condition when it last looked.
    hot_alert: bool,
    /// `cooled`: its condition when it last looked.
    cooled: bool,
    /// `log.moves`: the newest hundred moves, newest first.
    log_moves: VecDeque<DoorMoved>,
}

impl App {
    /// Hands in `Start`: the watches look for the first time.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        let mut log_moves = VecDeque::with_capacity(LOG_MOVES);
        log_moves.push_front(DoorMoved { old: None, new: State::Closed });
        let app = Self { room_value: INITIAL, front_door: State::Closed, hot_alert: false, cooled: true, log_moves };
        (app, vec![Out::Cooled])
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        // what `door_log` saw when it last looked
        let door = self.front_door;
        match event {
            In::Kitchen(r) => self.room_value = self.room_value * SMOOTHING + r.value * KEEP,
            In::FrontDoor(e) => self.front_door = self.front_door.step(e),
            In::Notices(m) => self.log(m),
        }

        // the watches, in the order they are written
        let mut out = Vec::new();
        let hot = self.room_value > TOO_HOT;
        if hot != self.hot_alert {
            self.hot_alert = hot;
            if hot {
                out.push(Out::TooHot);
            }
        }
        let cool = self.room_value <= TOO_HOT;
        if cool != self.cooled {
            self.cooled = cool;
            if cool {
                out.push(Out::Cooled);
            }
        }
        if self.front_door != door {
            self.log(DoorMoved { old: Some(door), new: self.front_door });
        }
        out
    }

    /// A move into `notices`: the log's window takes it.
    fn log(&mut self, m: DoorMoved) {
        if self.log_moves.len() == LOG_MOVES {
            self.log_moves.pop_back();
        }
        self.log_moves.push_front(m);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn reading(value: f64) -> In {
        In::Kitchen(Reading { value })
    }

    fn moved(old: Option<State>, new: State) -> DoorMoved {
        DoorMoved { old, new }
    }

    /// The `EventOnChange`s send as the room gets hot and as it cools; the watch logs each move of
    /// the door, the first with no `old`.
    #[test]
    fn the_alarm_and_the_door_log() {
        let (mut app, start) = App::new();
        assert_eq!(start, [Out::Cooled]);
        assert_eq!(app.log_moves, [moved(None, State::Closed)]);
        // 20 → 28 → 36 → 44: hot once
        assert_eq!(app.handle(reading(30.0)), []);
        assert_eq!(app.handle(reading(38.0)), [Out::TooHot]);
        assert_eq!(app.handle(reading(46.0)), []);
        // 44 * 0.2 + 26 * 0.8 = 29.6: cooled
        assert_eq!(app.handle(reading(26.0)), [Out::Cooled]);
        assert_eq!(app.handle(In::FrontDoor(Event::Push)), []);
        assert_eq!(app.handle(In::FrontDoor(Event::Unlock)), []);
        assert_eq!(app.handle(In::FrontDoor(Event::Push)), []);
        assert_eq!(
            app.log_moves,
            [moved(Some(State::Open), State::Closed), moved(Some(State::Closed), State::Open), moved(None, State::Closed)]
        );
        // handed straight into the topic
        app.handle(In::Notices(moved(None, State::Locked)));
        assert_eq!(app.log_moves[0], moved(None, State::Locked));
        // a NaN: neither condition holds, so neither sends, and each remembers `false`
        assert_eq!(app.handle(reading(f64::NAN)), []);
        assert!(!app.hot_alert && !app.cooled);
    }

    /// After a NaN the room stays NaN, and nothing is sent again.
    #[test]
    fn a_nan_room_sends_nothing() {
        let (mut app, _) = App::new();
        assert_eq!(app.handle(reading(f64::NAN)), []);
        assert_eq!(app.handle(reading(50.0)), []);
        assert_eq!(app.handle(reading(0.0)), []);
    }

    /// The log keeps the newest hundred moves.
    #[test]
    fn the_log_keeps_the_newest_hundred() {
        let (mut app, _) = App::new();
        for _ in 0..150 {
            app.handle(In::FrontDoor(Event::Push));
        }
        assert_eq!(app.log_moves.len(), LOG_MOVES);
        assert_eq!(app.log_moves[0], moved(Some(State::Open), State::Closed));
    }
}
