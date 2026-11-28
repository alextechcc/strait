//! Target: a room's alarm and a door's log, over values' changes (the events design of
//! 2026-11-28). Hand-written first; the generator is to be changed to match.
//!
//! - **A handler that hears `Changed: { of: v }` stores nothing of `v`**: the value before
//!   the event is worked out at the start of the arm that can change it (from what is kept:
//!   `room.value` before the step, `front_door.state`), compared after, and the change goes
//!   straight into the handler's update. `room.value > 30` and `room.value <= 30` are two
//!   values, each compared on its own (with a NaN neither holds).
//! - **Only the arms that can change a value look at it**: a door's event cannot change the
//!   room, nor a reading the door.
//! - **An event to a list inside is a direct update**: `door_log`'s `DoorMoved` goes into
//!   `notices`, so it is pushed into `log`'s window in place (`fn log`, also the arm of
//!   `In::Notices`). `TooHot` and `Cooled` go to `pager`, outside: `Outputs`.
//! - **The first look is `start`, and what it changes is known when compiling**: before any
//!   event the runtime looks at each watched value once (`old` is `None`): the room is 20,
//!   so `cooled` hears `new: true` and sends `Cooled` (in `start`, which a host calls once),
//!   and `door_log` sends `DoorMoved: { old: None, new: Closed }` into `notices`, which is in
//!   the log from the start (`new`).

use std::collections::VecDeque;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Reading: { id, value: F64 };
ExpFilter: EventHandler: {
    receive:   None | Reading,
    smoothing: F64,
    initial:   F64,
    value: match receive {
        None       => initial,
        r: Reading => history[1].value * smoothing + r.value * (1 - smoothing),
    },
};
kitchen: [Reading; _];
room:    ExpFilter: { received: kitchen, smoothing: 0.2f64, initial: 20f64 };

Push: { id }; Lock: { id }; Unlock: { id };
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

TooHot: { id }; Cooled: { id };
pager: Entity: { id };

hot_alert: EventHandler: { id, receive: None | (Changed: { of: room.value > 30 }),
    send: match receive { Changed: { new: true } => TooHot: { to: pager }, _ => None } };
cooled:    EventHandler: { id, receive: None | (Changed: { of: room.value <= 30 }),
    send: match receive { Changed: { new: true } => Cooled: { to: pager }, _ => None } };

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log:  EventHandler: { id, receive: None | (Changed: { of: front_door.state }),
    send: match receive { c: Changed => DoorMoved: { to: notices, old: c.old, new: c.new }, None => None } };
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
/// What both watched values compare the room with.
const TOO_HOT: f64 = 30.0;

/// `Reading`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub value: f64,
}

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

/// `DoorMoved`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DoorMoved {
    pub old: Option<State>,
    pub new: State,
}

/// `TooHot`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TooHot;

/// `Cooled`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cooled;

/// An event handed in, by the path of what hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum In {
    /// Into `kitchen`.
    Kitchen(Reading),
    /// Into `front_door`.
    FrontDoor(DoorEvent),
    /// Into `notices`.
    Notices(DoorMoved),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `TooHot: { to: pager }`, from `hot_alert`.
    fn too_hot(&mut self, e: TooHot);
    /// `Cooled: { to: pager }`, from `cooled`.
    fn cooled(&mut self, e: Cooled);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    TooHot(TooHot),
    Cooled(Cooled),
}

impl<F: FnMut(Out)> Outputs for F {
    fn too_hot(&mut self, e: TooHot) {
        self(Out::TooHot(e));
    }
    fn cooled(&mut self, e: Cooled) {
        self(Out::Cooled(e));
    }
}

/// The program running.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// `room.value`.
    room_value: f64,
    /// `front_door.state`.
    front_door: State,
    /// `log.moves`: the newest hundred moves, newest first.
    log_moves: VecDeque<DoorMoved>,
}

impl App {
    /// The program before any event, after the first look: `door_log`'s first move is in the
    /// log.
    #[must_use]
    pub fn new() -> Self {
        let mut log_moves = VecDeque::with_capacity(LOG_MOVES);
        log_moves.push_front(DoorMoved { old: None, new: State::Closed });
        Self { room_value: INITIAL, front_door: State::Closed, log_moves }
    }

    /// Sends what the program sends before any event: the first look at `room.value <= 30`.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.cooled(Cooled);
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        match e {
            In::Kitchen(r) => {
                let was = self.room_value;
                self.room_value = was * SMOOTHING + r.value * KEEP;
                // `hot_alert` and `cooled` hear their values' changes
                let (hot_was, hot) = (was > TOO_HOT, self.room_value > TOO_HOT);
                if hot && !hot_was {
                    out.too_hot(TooHot);
                }
                let (cool_was, cool) = (was <= TOO_HOT, self.room_value <= TOO_HOT);
                if cool && !cool_was {
                    out.cooled(Cooled);
                }
            }
            In::FrontDoor(e) => {
                let was = self.front_door;
                self.front_door = was.step(e);
                // `door_log` hears the state's change
                if self.front_door != was {
                    self.log(DoorMoved { old: Some(was), new: self.front_door });
                }
            }
            In::Notices(m) => self.log(m),
        }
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

    fn sent(app: &mut App, e: In) -> Vec<Out> {
        let mut out = Vec::new();
        app.handle(e, &mut |o| out.push(o));
        out
    }

    /// The pager hears as the room gets hot and as it cools; the log gets each move of the
    /// door.
    #[test]
    fn the_alarm_and_the_door_log() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |o| first.push(o));
        assert_eq!(first, [Out::Cooled(Cooled)]);
        assert_eq!(app.log_moves, [moved(None, State::Closed)]);
        // 20 → 28 → 36 → 44: hot once
        assert_eq!(sent(&mut app, reading(30.0)), []);
        assert_eq!(sent(&mut app, reading(38.0)), [Out::TooHot(TooHot)]);
        assert_eq!(sent(&mut app, reading(46.0)), []);
        // 44 * 0.2 + 26 * 0.8 = 29.6: cooled
        assert_eq!(sent(&mut app, reading(26.0)), [Out::Cooled(Cooled)]);
        assert_eq!(sent(&mut app, In::FrontDoor(DoorEvent::Push)), []);
        assert_eq!(sent(&mut app, In::FrontDoor(DoorEvent::Unlock)), []);
        assert_eq!(sent(&mut app, In::FrontDoor(DoorEvent::Push)), []);
        assert_eq!(app.log_moves, [moved(Some(State::Open), State::Closed), moved(Some(State::Closed), State::Open), moved(None, State::Closed)]);
        // handed straight into the list
        sent(&mut app, In::Notices(moved(None, State::Locked)));
        assert_eq!(app.log_moves[0], moved(None, State::Locked));
    }

    /// A NaN: neither value holds, so nothing is sent, then or after.
    #[test]
    fn a_nan_room_sends_nothing() {
        let mut app = App::new();
        assert_eq!(sent(&mut app, reading(f64::NAN)), []);
        assert_eq!(sent(&mut app, reading(50.0)), []);
        assert_eq!(sent(&mut app, reading(0.0)), []);
    }

    /// The log keeps the newest hundred moves.
    #[test]
    fn the_log_keeps_the_newest_hundred() {
        let mut app = App::new();
        for _ in 0..150 {
            app.handle(In::FrontDoor(DoorEvent::Push), &mut |_| {});
        }
        assert_eq!(app.log_moves.len(), LOG_MOVES);
        assert_eq!(app.log_moves[0], moved(Some(State::Open), State::Closed));
    }
}
