//! Target: a file viewer (the events design of 2026-11-28). Hand-written first; the generator
//! is to be changed to match.
//!
//! - **`send` is written in the handler's arm**: a `Load` sends `Read: { to: files, … }`, every
//!   other kind `None` (nothing).
//! - **What goes to an outside thing goes through `Outputs`**: `files` is outside, so the
//!   generated trait has `fn read(&mut self, e: Read)`, and `handle` calls it; nothing is
//!   collected. `Read` is a `pub struct`, the method's argument and the type of a reply's
//!   `request`: the host answers by moving the request it was sent into the reply.
//! - **A reply goes back to whoever sent the request**: only the viewer sends `Read`, so the
//!   host hands `ReadCompleted` and `ReadFailed` into the viewer (`In::Viewer`).
//! - **`match receive { l: Load => …, … }` keeps the event as the match reads it** (`Body`):
//!   which arm it chose, and only the fields that arm reads (`l.path`, `r.contents`,
//!   `f.error`; not the `request`). The text is worked out when read (`viewer_shown`):
//!   nothing reads it while the program runs, so no `format!` is paid per event.

use std::borrow::Cow;

/// The program this is the target of.
pub const PROGRAM: &str = r#"Load:          { id, path: Str };
Read:          { id, path: Str };
ReadCompleted: { id, request: Read, contents: Str };
ReadFailed:    { id, request: Read, error: Str };

Viewer: EventHandler: {
    receive: None | Load | ReadCompleted | ReadFailed,
    send:    match receive { l: Load => Read: { to: files, path: l.path }, _ => None },
    shown:   match receive {
        l: Load          => f"loading {l.path}",
        r: ReadCompleted => r.contents,
        f: ReadFailed    => f"could not read: {f.error}",
        None             => "",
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

/// `Load | ReadCompleted | ReadFailed`: what the viewer hears.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ViewerEvent {
    Load(Load),
    ReadCompleted(ReadCompleted),
    ReadFailed(ReadFailed),
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `viewer`; the host's replies to its `Read`s come here.
    Viewer(ViewerEvent),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `Read: { to: files, path }`, from the viewer.
    fn read(&mut self, e: Read);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    Read(Read),
}

impl<F: FnMut(Out)> Outputs for F {
    fn read(&mut self, e: Read) {
        self(Out::Read(e));
    }
}

/// The viewer's event, as its `shown` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
enum Body {
    /// `None`: no event yet.
    #[default]
    Nothing,
    Load { path: String },
    ReadCompleted { contents: String },
    ReadFailed { error: String },
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// The viewer's event, as its `shown` reads it.
    viewer: Body,
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { viewer: Body::Nothing }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, out: &mut impl Outputs) {
        let In::Viewer(e) = e;
        self.viewer = match e {
            ViewerEvent::Load(l) => {
                out.read(Read { path: l.path.clone() });
                Body::Load { path: l.path }
            }
            ViewerEvent::ReadCompleted(r) => Body::ReadCompleted { contents: r.contents },
            ViewerEvent::ReadFailed(f) => Body::ReadFailed { error: f.error },
        };
    }

    /// `viewer.shown`.
    fn viewer_shown(&self) -> Cow<'_, str> {
        match &self.viewer {
            Body::Nothing => Cow::Borrowed(""),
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
    /// the error.
    #[test]
    fn a_load_reads_and_the_reply_is_shown() {
        let mut app = App::new();
        assert_eq!(app.viewer_shown(), "");
        let script = [
            (ViewerEvent::Load(Load { path: "a.txt".into() }), vec![Out::Read(read("a.txt"))], "loading a.txt"),
            (ViewerEvent::ReadCompleted(ReadCompleted { request: read("a.txt"), contents: "hi".into() }), vec![], "hi"),
            (ViewerEvent::Load(Load { path: "b".into() }), vec![Out::Read(read("b"))], "loading b"),
            (ViewerEvent::ReadFailed(ReadFailed { request: read("b"), error: "gone".into() }), vec![], "could not read: gone"),
        ];
        for (e, sent, text) in script {
            let mut out = Vec::new();
            app.handle(In::Viewer(e), &mut |o| out.push(o));
            assert_eq!(out, sent);
            assert_eq!(app.viewer_shown(), text);
        }
    }

    /// A host's own boundary: one method per kind, no `enum`, nothing collected.
    #[test]
    fn a_host_implements_outputs() {
        struct Files(Vec<String>);
        impl Outputs for Files {
            fn read(&mut self, e: Read) {
                self.0.push(e.path);
            }
        }
        let mut files = Files(Vec::new());
        let mut app = App::new();
        app.handle(In::Viewer(ViewerEvent::Load(Load { path: "x".into() })), &mut files);
        assert_eq!(files.0, ["x"]);
    }
}
