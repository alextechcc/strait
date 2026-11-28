//! Target: an HTTP endpoint that answers each request to the client that asked
//! (DESIGN_EVENTS.md, rewritten 2026-11-27, case 9). Hand-written first; the generator is to
//! be changed to match.
//!
//! - **An `EventMapping` over a topic is the topic's arm**: `hello` emits on each request `http`
//!   gains; nothing else reads `http`, so the topic keeps nothing, and `App` is a unit
//!   struct.
//! - **A `to` chosen at run time is carried by the `Out`**: `r.conn` is an `Entity` that came
//!   in with the request. Where an event to an entity goes is a `match` on it: into the input
//!   of a thing of the program, or out. No thing of this program has an id, so every entity
//!   is outside and the `match` has no arm to write: every `Reply` is `Out::Reply { to, … }`.
//!   An `Entity` is then the host's own number for a thing it made (a connection); a program
//!   whose things can be addressed gets a variant per thing (`router.rs`).
//! - **`Reply` is no struct**: it is no input's event and no field's type, so its fields are
//!   the `Out` variant's. `status` is `200` in every reply but stays a field: the host reads
//!   it.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Request: { id, conn: Entity, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };

http:  [Request; _];
hello: EventMapping: { each: http, send: match event {
    r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
    _          => None,
} };
"#;

/// An `Entity`: a thing the host made (a connection), by the host's own number for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entity(pub u64);

/// `Request`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Request {
    pub conn: Entity,
    pub method: String,
    pub path: String,
}

/// An event handed in: one variant per input and topic of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// A request into the topic `http`.
    Http(Request),
}

/// An event the program sends to the outside world.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `Reply: { to, status, body }`, to the client that asked.
    Reply { to: Entity, status: i32, body: String },
}

/// The program running: it keeps nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App;

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            In::Http(r) => vec![Out::Reply { to: r.conn, status: 200, body: format!("hello {}", r.path) }],
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// Each request is answered, to the connection that asked.
    #[test]
    fn each_request_is_answered_to_its_client() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        for (conn, path) in [(7, "/a"), (9, "/b?x=1"), (7, "")] {
            let request = Request { conn: Entity(conn), method: "GET".into(), path: path.into() };
            let out = app.handle(In::Http(request));
            assert_eq!(out, [Out::Reply { to: Entity(conn), status: 200, body: format!("hello {path}") }]);
        }
    }
}
