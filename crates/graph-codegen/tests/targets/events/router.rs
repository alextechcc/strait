//! Target: choosing where per event (the events design of 2026-11-28): a handler over a list
//! no thing owns that routes by matching, forwarding each event as a copy with a new `to`.
//! Hand-written first; the generator is to be changed to match.
//!
//! - **A handler over a list no thing owns is that list's arm**, its `match` on `receive` a
//!   Rust `match` on the handed-in event; `incoming` itself keeps nothing.
//! - **Forwarding is a move**: `{ ..a, to: pager }` is the same event with another `to`, so
//!   the event handed in is moved on, never copied.
//! - **Where an event goes, known when compiling, is a direct update or an `Outputs`
//!   method**: an `Alarm` goes to `pager`, outside (`out.alarm`); any other kind into the list
//!   `notices`, whose one reader counts it (`noticed += 1`).
//! - **Where it goes, chosen at run time, is a `match` on the `Entity`**: `r.room` is one of
//!   the things the program names (`Entity::Kitchen`, `Entity::Hall`, `Entity::Pager`) or one
//!   the host made (`Entity::Host`). A thing that hears events is a direct update of it (the
//!   thermometer keeps the newest reading's `celsius`); the rest goes out.
//! - **A `to` that is a field of the event sent is not passed twice**: a reading forwarded
//!   outside goes to its own `room`, so `out.reading(r)` takes no `to`.
//! - The thermometers and `notices` are handed into directly too (`In::Kitchen`,
//!   `In::Notices`), as `incoming` is.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Alarm:   { id, level: Int32 };
Reading: { id, room: Entity, celsius: Int32 };
Note:    { id, text: Str };
pager:   Entity: { id };

Thermometer: EventHandler: { receive: None | Reading, celsius: match receive { r: Reading => r.celsius, None => None } };
kitchen: Thermometer: { id };
hall:    Thermometer: { id };

notices: [Event; _];
noticed: notices.len;

incoming: [Event; _];
route: EventHandler: { received: incoming, send: match receive {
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

/// An event of the program: what a list of `Event`s takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Alarm(Alarm),
    Reading(Reading),
    Note(Note),
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `kitchen`.
    Kitchen(Reading),
    /// Into `hall`.
    Hall(Reading),
    /// Into `notices`.
    Notices(Event),
    /// Into `incoming`.
    Incoming(Event),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// An `Alarm`, to `pager`.
    fn alarm(&mut self, e: Alarm);
    /// A `Reading`, to its `room`: `Entity::Pager` or one the host made.
    fn reading(&mut self, e: Reading);
}

/// Every event sent outside, as one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Alarm(Alarm),
    Reading(Reading),
}

impl<F: FnMut(Out)> Outputs for F {
    fn alarm(&mut self, e: Alarm) {
        self(Out::Alarm(e));
    }
    fn reading(&mut self, e: Reading) {
        self(Out::Reading(e));
    }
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
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { kitchen_celsius: None, hall_celsius: None, noticed: 0 }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        match e {
            In::Kitchen(r) => self.kitchen_celsius = Some(r.celsius),
            In::Hall(r) => self.hall_celsius = Some(r.celsius),
            In::Notices(_) => self.noticed += 1,
            // `route`
            In::Incoming(Event::Alarm(a)) => out.alarm(a),
            In::Incoming(Event::Reading(r)) => match r.room {
                Entity::Kitchen => self.kitchen_celsius = Some(r.celsius),
                Entity::Hall => self.hall_celsius = Some(r.celsius),
                Entity::Pager | Entity::Host(_) => out.reading(r),
            },
            In::Incoming(Event::Note(_)) => self.noticed += 1,
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn reading(room: Entity, celsius: i32) -> Reading {
        Reading { room, celsius }
    }

    fn sent(app: &mut App, e: In) -> Vec<Out> {
        let mut out = Vec::new();
        app.handle(e, &mut |o| out.push(o));
        out
    }

    /// Each incoming event goes where its kind says: alarms to the pager, readings to their
    /// room, the rest to the notices.
    #[test]
    fn each_event_is_routed_by_its_kind() {
        let mut app = App::new();
        let incoming = In::Incoming;
        assert_eq!(sent(&mut app, incoming(Event::Alarm(Alarm { level: 3 }))), [Out::Alarm(Alarm { level: 3 })]);
        assert!(sent(&mut app, incoming(Event::Reading(reading(Entity::Kitchen, 21)))).is_empty());
        assert!(sent(&mut app, incoming(Event::Reading(reading(Entity::Hall, 18)))).is_empty());
        let outside = reading(Entity::Host(4), 30);
        assert_eq!(sent(&mut app, incoming(Event::Reading(outside))), [Out::Reading(outside)]);
        let paged = reading(Entity::Pager, 40);
        assert_eq!(sent(&mut app, incoming(Event::Reading(paged))), [Out::Reading(paged)]);
        assert!(sent(&mut app, incoming(Event::Note(Note { text: "hi".into() }))).is_empty());
        assert_eq!((app.kitchen_celsius, app.hall_celsius, app.noticed), (Some(21), Some(18), 1));
        // handed straight in
        sent(&mut app, In::Kitchen(reading(Entity::Hall, 5)));
        sent(&mut app, In::Notices(Event::Alarm(Alarm { level: 1 })));
        assert_eq!((app.kitchen_celsius, app.hall_celsius, app.noticed), (Some(5), Some(18), 2));
    }
}
