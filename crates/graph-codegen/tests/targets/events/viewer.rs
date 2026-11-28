//! Target: a file viewer (DESIGN_EVENTS.md, rewritten 2026-11-27, case 7). Hand-written
//! first; the generator is to be changed to match.
//!
//! - **An `EventMapping` is an arm of the input's `match`**: `read` emits on each event the viewer's
//!   input gains, worked out with that event newest, so it is written where the event is
//!   handed in: a `Load` pushes `Out::Read`, every other kind emits `None` (nothing).
//! - **What goes to a thing outside is an `Out`**: `Read: { to: files, … }` is `Out::Read`.
//!   `files` is known when compiling, so `Out` carries no `to`. `Read` is a `pub struct`
//!   because it is also a field's type (`request: Read`): the host answers by moving the
//!   request it was sent into the reply.
//! - **A reply goes back to whoever sent the request**: only the viewer sends `Read`, so the
//!   host hands `ReadCompleted` and `ReadFailed` into the viewer's input (`In::Viewer`),
//!   and `Out` carries no sender. (A kind sent out by several things would carry which.)
//! - **`match steps { [l: Load, ..] => …, … }` keeps the newest event as the match reads
//!   it** (`Body`): which arm it chose, and only the fields that arm reads (`l.path`,
//!   `r.contents`, `f.error`; not the `request`). The text is worked out when read
//!   (`viewer_text`): nothing reads it while the program runs, so no `format!` is paid per
//!   event. (On a page the text is watched, and kept as text: `page.rs`.)
//! - Waiting is a state: the newest event is a `Load`.
//! - (The design's viewer shows its text in a `view: pre: { body: … }`, a page part that needs
//!   `html.graph`; here it is the field `shown`, read the same way. The page is `page.rs`.)

use std::borrow::Cow;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Load:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: {
    steps: [Event; _],
    read:  EventMapping: { each: steps, send: match event { l: Load => Read: { to: files, path: l.path }, _ => None } },
    shown: match steps {
        [l: Load, ..]          => f"loading {l.path}",
        [r: ReadCompleted, ..] => r.contents,
        [f: ReadFailed, ..]    => f"could not read: {f.error}",
        _                      => "",
    },
};
viewer: Viewer: { id };
"#;

/// `Load`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Load {
    pub path: String,
}

/// `Read`: a request to `files`, and the type of a reply's `request`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Read {
    pub path: String,
}

/// `ReadCompleted`: the reply to a `Read`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadCompleted {
    pub request: Read,
    pub contents: String,
}

/// `ReadFailed`: the reply to a `Read` that could not be read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadFailed {
    pub request: Read,
    pub error: String,
}

/// An event of the program: what an input nobody narrows takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Load(Load),
    Read(Read),
    ReadCompleted(ReadCompleted),
    ReadFailed(ReadFailed),
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `viewer`'s input; the host's replies to its `Read`s come here.
    Viewer(Event),
}

/// An event the program sends to the outside world.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    /// `Read: { to: files, path }`, from the viewer.
    Read(Read),
}

/// The viewer's newest event, as its view's `match` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
enum Body {
    /// `_`: no event, or one no other arm takes.
    #[default]
    Other,
    Load { path: String },
    ReadCompleted { contents: String },
    ReadFailed { error: String },
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// The viewer's newest event, as its view reads it.
    viewer: Body,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let In::Viewer(e) = event;
        let mut out = Vec::new();
        self.viewer = match e {
            Event::Load(l) => {
                // `read`: a `Load` is newest
                out.push(Out::Read(Read { path: l.path.clone() }));
                Body::Load { path: l.path }
            }
            Event::ReadCompleted(r) => Body::ReadCompleted { contents: r.contents },
            Event::ReadFailed(f) => Body::ReadFailed { error: f.error },
            Event::Read(_) => Body::Other,
        };
        out
    }

    /// The text of the viewer's `pre`.
    fn viewer_text(&self) -> Cow<'_, str> {
        match &self.viewer {
            Body::Other => Cow::Borrowed(""),
            Body::Load { path } => Cow::Owned(format!("loading {path}")),
            Body::ReadCompleted { contents } => Cow::Borrowed(contents),
            Body::ReadFailed { error } => Cow::Owned(format!("could not read: {error}")),
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn read(path: &str) -> Read {
        Read { path: path.into() }
    }

    /// A `Load` sends a `Read` and shows that it is waiting; the reply shows the contents or
    /// the error; any other event shows nothing.
    #[test]
    fn a_load_reads_and_the_reply_is_shown() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        assert_eq!(app.viewer_text(), "");
        let script = [
            (Event::Load(Load { path: "a.txt".into() }), vec![Out::Read(read("a.txt"))], "loading a.txt"),
            (Event::ReadCompleted(ReadCompleted { request: read("a.txt"), contents: "hi".into() }), vec![], "hi"),
            (Event::Load(Load { path: "b".into() }), vec![Out::Read(read("b"))], "loading b"),
            (Event::ReadFailed(ReadFailed { request: read("b"), error: "gone".into() }), vec![], "could not read: gone"),
            (Event::Read(read("c")), vec![], ""),
        ];
        for (e, out, text) in script {
            assert_eq!(app.handle(In::Viewer(e)), out);
            assert_eq!(app.viewer_text(), text);
        }
    }
}
