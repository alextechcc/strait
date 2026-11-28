//! **Replaced** by `events/viewer.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a file viewer that asks `files` for a file and shows the answer (DESIGN_EVENTS.md,
//! case 7; `VIEWER` in `crates/graph-compiler/tests/events.rs`). Hand-written first; the
//! generator is to be changed to match.
//!
//! A request goes out, a reply comes in. The viewer sends `Read: { to: files, path }`:
//! `files` is no receiver of the program, so the `Read` is an `Out`. The host answers to who
//! sent it (its `from`), handing in `ReadCompleted` or `ReadFailed` with the request in it.
//! Only the viewer sends a `Read`, so `from` is known when compiling: it is not kept in the
//! `Out`, and `Out::from` gives it (a `const fn`). `Read` is also the type of a field
//! (`request: Read`), so it is a struct of its own, which the host passes back as it was sent.
//!
//! What it keeps: `shown` reads only the newest event the viewer heard, and something must
//! hold it between events, so the viewer keeps its `shown` text, worked out when an event
//! arrives (each event the viewer hears sets it, `""` for a kind with no arm). The events
//! themselves are not kept.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Open:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: Receiver: Sender: {
    events_out: match events_in[-1] {
        o: Open => [Read: { to: files, path: o.path }],
        _       => [],
    },
    shown: match events_in[-1] {
        o: Open          => f"loading {o.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        _                => "",
    },
};
viewer: Viewer: { id };
"#;

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Viewer,
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// `Read`: a request for a file, the type of `request` in the answers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Read {
    pub path: String,
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Open { to: To, path: String },
    Read { to: To, path: String },
    ReadCompleted { to: To, request: Read, contents: String },
    ReadFailed { to: To, request: Read, error: String },
}

/// An event the program sends outside.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `Read: { to: files, path }`.
    Read(Read),
}

impl Out {
    /// Who sent it: where the host's answer goes.
    #[must_use]
    pub const fn from(&self) -> To {
        match self {
            Out::Read(_) => To::Viewer,
        }
    }
}

/// The program running: what the viewer shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `viewer.shown`.
    viewer_shown: String,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            In::Open { to: To::Viewer, path } => {
                self.viewer_shown = format!("loading {path}");
                out.push(Out::Read(Read { path }));
            }
            In::ReadCompleted { to: To::Viewer, contents, .. } => self.viewer_shown = contents,
            In::ReadFailed { to: To::Viewer, error, .. } => self.viewer_shown = format!("could not read: {error}"),
            In::Read { to: To::Viewer, .. } => self.viewer_shown.clear(),
            // heard by nobody
            In::Open { to: To::Topic(_), .. }
            | In::Read { to: To::Topic(_), .. }
            | In::ReadCompleted { to: To::Topic(_), .. }
            | In::ReadFailed { to: To::Topic(_), .. } => {}
        }
        out
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};

    fn texts(out: &[Out]) -> Vec<String> {
        out.iter().map(|Out::Read(r)| format!("Read: {{ to: files, path: {:?} }}", r.path)).collect()
    }

    fn evaluated(out: &[Sent]) -> Vec<String> {
        out.iter().map(|s| s.to_string()).collect()
    }

    fn same_shown(app: &App, ev: &mut Evaluated, what: &str) {
        assert_eq!(format!("{:?}", app.viewer_shown), ev.show("viewer.shown").unwrap(), "{what}");
    }

    /// The Rust and the evaluator agree, event by event: what is sent, who sent it, and what
    /// the viewer shows. The host answers each `Read` to its `from`, as a host would.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());

        for (path, answer) in [("a.txt", Ok("hello")), ("b.txt", Err("no such file"))] {
            // a request out
            let sent = app.handle(In::Open { to: To::Viewer, path: path.into() });
            let text = format!("Open: {{ to: viewer, path: {path:?} }}");
            let e_sent = ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(texts(&sent), evaluated(&e_sent), "{text}");
            assert_eq!(sent.len(), 1);
            assert_eq!(sent[0].from(), To::Viewer);
            assert_eq!(e_sent[0].from.as_ref().and_then(|f| f.id_name()).as_deref(), Some("viewer"));
            same_shown(&app, &mut ev, &text);

            // the answer in, to whoever sent the request
            let to = sent[0].from();
            let Out::Read(request) = sent.into_iter().next().unwrap();
            let (rust, reply) = match answer {
                Ok(contents) => (
                    In::ReadCompleted { to, request, contents: contents.into() },
                    format!("ReadCompleted: {{ request, contents: {contents:?} }}"),
                ),
                Err(error) => (In::ReadFailed { to, request, error: error.into() }, format!("ReadFailed: {{ request, error: {error:?} }}")),
            };
            assert!(app.handle(rust).is_empty());
            assert!(ev.reply(&e_sent[0], &reply).unwrap_or_else(|e| panic!("{reply}: {e}")).is_empty());
            same_shown(&app, &mut ev, &reply);
        }

        // a kind with no arm of its own, and one heard by nobody
        let script = [
            (In::Read { to: To::Viewer, path: "q".into() }, "Read: { to: viewer, path: \"q\" }"),
            (In::Open { to: To::Topic("all".into()), path: "c".into() }, "Open: { to: \"all\", path: \"c\" }"),
        ];
        for (rust, text) in script {
            assert_eq!(texts(&app.handle(rust)), evaluated(&ev.handle(text).unwrap_or_else(|e| panic!("{text}: {e}"))), "{text}");
            same_shown(&app, &mut ev, text);
        }
    }
}
