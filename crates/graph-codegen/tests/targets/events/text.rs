//! Target: a file's whole text, added to as it comes (OPEN_QUESTIONS 140: a request out, a
//! stream of events back). Hand-written first, as a Rust programmer would write it; the
//! generator is changed to match.
//!
//! - **The library's fold, `FileText`.** `settings` is a value of the library's `FileText`
//!   (`events.graph`): at its first look it asks `files` for the file (`ReadFile`), and the
//!   file answers into `settings`: `Opened`, a `Chunk` per piece of text, then `Ended`, or
//!   `Failed` at any point.
//! - **The text grows in place.** `text` is the text one step ago with the chunk after it
//!   (`f"{state.text}{c.text}"`): `push_str` on the kept `String`, which neither copies what
//!   came before nor makes a new text for each chunk; an answer that is no chunk leaves the
//!   text as it is (no clone of it).
//! - **The fold's state machine is an `enum`.** `status` is `Waiting`, then `Loaded` or
//!   `Missing`; `reason` is why the read failed (`None` while none did).
//! - **What the library declares is the Rust's own.** `ReadFile`, `Opened`, `Chunk` and
//!   `Failed` are the library's kinds, written here as the program's.
//! - **The first look is `start`**: it sends the request, a constant but for the path.

/// The program this is the target of.
pub const PROGRAM: &str = r#"settings: FileText: { id, path: "settings.toml" };
"#;

/// `settings.status`: `Waiting`, then `Loaded` or `Missing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Status {
    Missing,
    #[default]
    Waiting,
    Loaded,
}

/// Why a request failed (`Failed`'s `reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    Missing,
    NotFound,
    Denied,
    IoError,
}

/// `ReadFile`: the request `settings` sends to `files`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadFile {
    pub path: String,
}

/// `Opened`: the file was opened, with its size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Opened {
    pub size: i64,
}

/// `Chunk`: the next piece of the file's text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chunk {
    pub text: String,
}

/// `Failed`: why the read stopped, and what the system said.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Failed {
    pub reason: Reason,
    pub message: String,
}

/// What a `FileText` takes: the file's answers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FileTextEvent {
    Opened(Opened),
    Chunk(Chunk),
    Ended,
    Failed(Failed),
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `settings`: the answers to its `ReadFile`.
    Settings(FileTextEvent),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `ReadFile: { to: files, path }`, from `settings`.
    fn read_file(&mut self, e: ReadFile);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    ReadFile(ReadFile),
}

impl<F: FnMut(Out)> Outputs for F {
    fn read_file(&mut self, e: ReadFile) {
        self(Out::ReadFile(e));
    }
}

/// The program running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `settings.text`: what has come so far.
    settings_text: String,
    /// `settings.status`.
    settings_status: Status,
    /// `settings.reason`: why the read failed, if it did.
    settings_reason: Option<Reason>,
}

impl App {
    /// The program before any event: the file asked for, nothing come yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { settings_text: String::new(), settings_status: Status::Waiting, settings_reason: None }
    }

    /// The first look: `settings` asks for the file.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.read_file(ReadFile { path: "settings.toml".to_string() });
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Settings(e) = e;
        match e {
            FileTextEvent::Opened(_) => {}
            FileTextEvent::Chunk(c) => self.settings_text.push_str(&c.text),
            FileTextEvent::Ended => self.settings_status = Status::Loaded,
            FileTextEvent::Failed(f) => {
                self.settings_status = Status::Missing;
                self.settings_reason = Some(f.reason);
            }
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn answer(app: &mut App, e: FileTextEvent) {
        // (a `FileText` sends nothing as it is answered)
        app.handle(In::Settings(e), &mut |o: Out| panic!("sent {o:?}"));
    }

    /// The first look asks for the file; its chunks are added in order, and its end loads it.
    #[test]
    fn the_chunks_are_added_as_they_come() {
        let mut app = App::new();
        let mut asked = Vec::new();
        app.start(&mut |o: Out| asked.push(o));
        assert_eq!(asked, [Out::ReadFile(ReadFile { path: "settings.toml".into() })]);
        answer(&mut app, FileTextEvent::Opened(Opened { size: 5 }));
        for t in ["ab", "c", "de"] {
            answer(&mut app, FileTextEvent::Chunk(Chunk { text: t.into() }));
        }
        assert_eq!(app.settings_status, Status::Waiting);
        answer(&mut app, FileTextEvent::Ended);
        assert_eq!((app.settings_text.as_str(), app.settings_status, app.settings_reason), ("abcde", Status::Loaded, None));
    }

    /// A read that fails keeps what came and says why.
    #[test]
    fn a_failed_read_says_why() {
        let mut app = App::new();
        answer(&mut app, FileTextEvent::Chunk(Chunk { text: "ab".into() }));
        answer(&mut app, FileTextEvent::Failed(Failed { reason: Reason::Denied, message: "no".into() }));
        assert_eq!((app.settings_text.as_str(), app.settings_status, app.settings_reason), ("ab", Status::Missing, Some(Reason::Denied)));
    }
}
