//! Target: an HTTP endpoint that answers each request to the client that asked (the events
//! design of 2026-11-28). Hand-written first; the generator is to be changed to match.
//!
//! - **A handler over a list no thing owns is that list's arm**: `hello`'s `received` is
//!   `http`; nothing else reads `http`, so it keeps nothing, and `App` is a unit struct.
//! - **A `to` chosen at run time is an argument of the method**: `r.conn` is an `Entity` that
//!   came in with the request, and no thing of this program has an id, so every entity is
//!   outside: `out.reply(r.conn, Reply { … })`. An `Entity` is then the host's own number for
//!   a thing it made (a connection).
//! - **Every kind sent outside is a struct**, the method's argument (`Reply`); `status` is
//!   `200` in every reply but stays a field: the host reads it.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Request: { id, conn: Entity, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };

http:  [Request; _];
hello: EventHandler: { received: http, send: match receive {
    r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
    None       => None,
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

/// `Reply`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reply {
    pub status: i32,
    pub body: String,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `http`.
    Http(Request),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// A `Reply`, to the client `to`.
    fn reply(&mut self, to: Entity, e: Reply);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Reply(Entity, Reply),
}

impl<F: FnMut(Out)> Outputs for F {
    fn reply(&mut self, to: Entity, e: Reply) {
        self(Out::Reply(to, e));
    }
}

/// The program running: it keeps nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App;

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        let In::Http(r) = e;
        out.reply(r.conn, Reply { status: 200, body: format!("hello {}", r.path) });
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    /// Each request is answered, to the connection that asked.
    #[test]
    fn each_request_is_answered_to_its_client() {
        let mut app = App::new();
        for (conn, path) in [(7, "/a"), (9, "/b?x=1"), (7, "")] {
            let request = Request { conn: Entity(conn), method: "GET".into(), path: path.into() };
            let mut out = Vec::new();
            app.handle(In::Http(request), &mut |o| out.push(o));
            assert_eq!(out, [Out::Reply(Entity(conn), Reply { status: 200, body: format!("hello {path}") })]);
        }
    }
}
