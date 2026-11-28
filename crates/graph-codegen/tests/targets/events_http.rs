//! **Replaced** by `events/http.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: an HTTP endpoint that answers each request to the client that asked
//! (DESIGN_EVENTS.md, case 9; `HELLO` in `crates/graph-compiler/tests/events.rs`).
//! Hand-written first; the generator is to be changed to match.
//!
//! The reply's `to` is chosen at run time: `r.conn`, an id that arrived inside the request.
//! An `Id` in Rust is one of the things the program names (`client`) or one the host made
//! while running (`Id::Host`, a number the host chose: a connection, a tab). Where an event
//! sent to an id goes is a `match` on the id: to a receiver of the program that hears it, or
//! out. Nothing in this program that has an id is a receiver (`client` is not one, `hello`
//! has no id), so every id is outside and the `match` has one arm: every `Reply` is an `Out`,
//! carrying its `to`. A program with a receiver among the ids would have an arm for it, a
//! direct update.
//!
//! `hello` keeps nothing: its `events_out` reads only the newest event. It has no id, so what
//! it sends has no `from`. `status` is `200` in every reply, but stays a field of `Out`:
//! the host reads it.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Request: { id, conn: Id, method: Str, path: Str };
Reply:   { id, status: Int32, body: Str };
client:  Entity: { id };

hello: Receiver: Sender: {
    listens_to: ["http"],
    events_out: match events_in[-1] {
        r: Request => [Reply: { to: r.conn, status: 200, body: f"hello {r.path}" }],
        _          => [],
    },
};
"#;

/// An id: of a thing the program names, or of one the host made while running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Client,
    /// Made by the host (a connection): the host's own number for it.
    Host(u64),
}

/// The things in the program an event can be handed to, and the channels: here only
/// channels (`hello` hears `"http"`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Request { to: To, conn: Id, method: String, path: String },
    Reply { to: To, status: i32, body: String },
}

/// An event the program sends outside.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `Reply: { to, status, body }`, to the client that asked.
    Reply { to: Id, status: i32, body: String },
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
            In::Request { to: To::Topic(topic), conn, path, .. } if topic == "http" => {
                vec![Out::Reply { to: conn, status: 200, body: format!("hello {path}") }]
            }
            // heard and answered with nothing, or heard by nobody
            In::Request { .. } | In::Reply { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter()
            .map(|Out::Reply { to, status, body }| {
                let to = match to {
                    Id::Client => "client".to_string(),
                    Id::Host(n) => format!("host {n}"),
                };
                format!("Reply: {{ to: {to}, status: {status}, body: {body:?} }}")
            })
            .collect()
    }

    /// The Rust and the evaluator agree, event by event. (The evaluator's host cannot make
    /// ids, so the requests come from `client`.)
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let http = || To::Topic("http".into());
        let script = [
            (
                In::Request { to: http(), conn: Id::Client, method: "GET".into(), path: "/x".into() },
                "Request: { to: \"http\", conn: client.id, method: \"GET\", path: \"/x\" }",
            ),
            (
                In::Request { to: http(), conn: Id::Client, method: "POST".into(), path: "/y".into() },
                "Request: { to: \"http\", conn: client.id, method: \"POST\", path: \"/y\" }",
            ),
            (In::Reply { to: http(), status: 1, body: "b".into() }, "Reply: { to: \"http\", status: 1, body: \"b\" }"),
            (
                In::Request { to: To::Topic("ftp".into()), conn: Id::Client, method: "GET".into(), path: "/x".into() },
                "Request: { to: \"ftp\", conn: client.id, method: \"GET\", path: \"/x\" }",
            ),
        ];
        for (rust, text) in script {
            let a = texts(&app.handle(rust));
            let b: Vec<String> = ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}")).iter().map(|s| s.to_string()).collect();
            assert_eq!(a, b, "{text}");
        }
        // a connection the host made
        let out = app.handle(In::Request { to: http(), conn: Id::Host(7), method: "GET".into(), path: "/".into() });
        assert_eq!(out, vec![Out::Reply { to: Id::Host(7), status: 200, body: "hello /".into() }]);
    }
}
