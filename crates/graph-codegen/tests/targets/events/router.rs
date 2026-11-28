//! Target: choosing where per event (DESIGN_EVENTS.md, rewritten 2026-11-27, "Choosing where
//! per event"): an `EventMapping` that routes by matching, forwarding each event as a copy with a new
//! `to`. Hand-written first; the generator is to be changed to match.
//!
//! - **An `EventMapping` over a topic is the topic's arm**, its `match` on the newest event a Rust
//!   `match` on the handed-in event; `incoming` itself keeps nothing.
//! - **Forwarding is a move**: `{ ..a, to: pager }` is the same event with another `to`, so
//!   the event handed in is moved on, never copied.
//! - **Where an event goes, known when compiling, is a direct update or an `Out`**: an
//!   `Alarm` goes to `pager`, outside (`Out::Alarm`); any other kind into the topic
//!   `notices`, whose one reader counts it (`noticed += 1`).
//! - **Where it goes, chosen at run time, is a `match` on the `Entity`**: `r.room` is one of
//!   the things the program names (`Entity::Kitchen`, `Entity::Hall`, `Entity::Pager`) or one
//!   the host made (`Entity::Host`). A thing with an input is a direct update of it (the
//!   thermometer keeps the newest reading's `celsius`); the rest is an `Out`.
//! - **A `to` that is a field of the event sent is not carried twice**: a reading forwarded
//!   outside goes to its own `room`, so `Out::Reading(Reading)` carries no `to`.
//! - A thermometer's input and the topic `notices` are inputs too, so Rust can hand into them
//!   directly (`In::Kitchen`, `In::Notices`), as it hands into `incoming`.
//!
//! (The program is the design's router made whole: `Alarm`, `Reading` with a `room`, `Note`
//! for "any other event", two thermometers and a count of the notices.)

/// The program this is the target of.
pub const PROGRAM: &str = r#"Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, celsius: Int32 };
Note:    { id, text: Str };
pager:   Entity: { id };

Thermometer: { steps: [Reading; _], celsius: match steps { [r, ..] => r.celsius, [] => None } };
kitchen: Thermometer: { id };
hall:    Thermometer: { id };

notices: [Event; _];
noticed: notices.len;

incoming: [Event; _];
route: EventMapping: { each: incoming, send: match event {
    None       => None,
    a: Alarm   => { ..a, to: pager },
    r: Reading => { ..r, to: r.room },
    e          => { ..e, to: notices },
} };
"#;

/// An `Entity`: a thing the program names, or one the host made (by its own number for it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entity {
    Kitchen,
    Hall,
    Pager,
    Host(u64),
}

/// `Alarm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Alarm {
    pub level: i32,
}

/// `Reading`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reading {
    pub room: Entity,
    pub celsius: i32,
}

/// `Note`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Note {
    pub text: String,
}

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Alarm(Alarm),
    Reading(Reading),
    Note(Note),
}

/// An event handed in: one variant per input and topic of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `kitchen`'s input.
    Kitchen(Reading),
    /// Into `hall`'s input.
    Hall(Reading),
    /// Into the topic `notices`.
    Notices(Event),
    /// Into the topic `incoming`.
    Incoming(Event),
}

/// An event the program sends to the outside world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// An `Alarm`, to `pager`.
    Alarm(Alarm),
    /// A `Reading`, to its `room`: `Entity::Pager` or one the host made.
    Reading(Reading),
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `kitchen.celsius`.
    kitchen_celsius: Option<i32>,
    /// `hall.celsius`.
    hall_celsius: Option<i32>,
    /// `noticed`: how many events `notices` holds.
    noticed: i64,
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
            In::Kitchen(r) => self.kitchen_celsius = Some(r.celsius),
            In::Hall(r) => self.hall_celsius = Some(r.celsius),
            In::Notices(_) => self.noticed += 1,
            // `route`
            In::Incoming(Event::Alarm(a)) => return vec![Out::Alarm(a)],
            In::Incoming(Event::Reading(r)) => match r.room {
                Entity::Kitchen => self.kitchen_celsius = Some(r.celsius),
                Entity::Hall => self.hall_celsius = Some(r.celsius),
                Entity::Pager | Entity::Host(_) => return vec![Out::Reading(r)],
            },
            In::Incoming(Event::Note(_)) => self.noticed += 1,
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn reading(room: Entity, celsius: i32) -> Reading {
        Reading { room, celsius }
    }

    /// Each incoming event goes where its kind says: alarms to the pager, readings to their
    /// room, the rest to the notices.
    #[test]
    fn each_event_is_routed_by_its_kind() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        let incoming = |e| In::Incoming(e);
        assert_eq!(app.handle(incoming(Event::Alarm(Alarm { level: 3 }))), [Out::Alarm(Alarm { level: 3 })]);
        assert!(app.handle(incoming(Event::Reading(reading(Entity::Kitchen, 21)))).is_empty());
        assert!(app.handle(incoming(Event::Reading(reading(Entity::Hall, 18)))).is_empty());
        let outside = reading(Entity::Host(4), 30);
        assert_eq!(app.handle(incoming(Event::Reading(outside))), [Out::Reading(outside)]);
        let paged = reading(Entity::Pager, 40);
        assert_eq!(app.handle(incoming(Event::Reading(paged))), [Out::Reading(paged)]);
        assert!(app.handle(incoming(Event::Note(Note { text: "hi".into() }))).is_empty());
        assert_eq!((app.kitchen_celsius, app.hall_celsius, app.noticed), (Some(21), Some(18), 1));
        // handed straight into the inputs
        app.handle(In::Kitchen(reading(Entity::Hall, 5)));
        app.handle(In::Notices(Event::Alarm(Alarm { level: 1 })));
        assert_eq!((app.kitchen_celsius, app.hall_celsius, app.noticed), (Some(5), Some(18), 2));
    }
}
