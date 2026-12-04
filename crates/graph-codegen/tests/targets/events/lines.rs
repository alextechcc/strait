//! Target: a file's lines, counted as they come (OPEN_QUESTIONS 140: a request out, a stream of
//! events back). Hand-written first, as a Rust programmer would write it; the generator is
//! changed to match.
//!
//! - **The library's fold, `FileLines`.** `log` is a value of the library's `FileLines`
//!   (`events.graph`): at its first look it asks `files` for the file's lines (`ReadLines`),
//!   and the file answers into `log`: `Opened`, a `Line` per line, then `Ended`, or `Failed`
//!   at any point. Nothing reads a file as a member read: the request goes out through
//!   `Outputs`, and a host carries it out (`graph_compiler::book::world`, a `BufRead` loop).
//! - **A count keeps no line.** The program reads `log.count`, `log.status` and `log.reason`,
//!   not `log.lines`: the lines are never kept, so a file of any length is read in constant
//!   memory, one `Line` at a time.
//! - **The fold's state machine is an `enum`.** `status` is `Waiting`, then `Loaded` or
//!   `Missing`; `reason` is why the read failed (`None` while none did).
//! - **What the library declares is the Rust's own.** `ReadLines`, `Opened`, `Line` and
//!   `Failed` are the library's kinds, written here as the program's: one type each, with the
//!   fields the host gives (`size`, `text`, `reason`, `message`).
//! - **The first look is `start`**: it sends the request, a constant but for the path.

/// The program this is the target of.
pub const PROGRAM: &str = r#"log: FileLines: { id, path: "app.log" };
"#;

/// `log.status`: `Waiting`, then `Loaded` or `Missing`.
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

/// `ReadLines`: the request `log` sends to `files`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReadLines {
    pub path: String,
}

/// `Opened`: the file was opened, with its size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Opened {
    pub size: i64,
}

/// `Line`: the next line, without its end.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub text: String,
}

/// `Failed`: why the read stopped, and what the system said.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Failed {
    pub reason: Reason,
    pub message: String,
}

/// What a `FileLines` takes: the file's answers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FileLinesEvent {
    Opened(Opened),
    Line(Line),
    Ended,
    Failed(Failed),
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `log`: the answers to its `ReadLines`.
    Log(FileLinesEvent),
}

/// What the program sends to its outside things: one method per kind.
pub trait Outputs {
    /// `ReadLines: { to: files, path }`, from `log`.
    fn read_lines(&mut self, e: ReadLines);
}

/// Every event sent outside, as one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    ReadLines(ReadLines),
}

impl<F: FnMut(Out)> Outputs for F {
    fn read_lines(&mut self, e: ReadLines) {
        self(Out::ReadLines(e));
    }
}

/// The program running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `log.count`: the lines that came.
    log_count: i64,
    /// `log.status`.
    log_status: Status,
    /// `log.reason`: why the read failed, if it did.
    log_reason: Option<Reason>,
}

impl App {
    /// The program before any event: the file asked for, nothing come yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { log_count: 0, log_status: Status::Waiting, log_reason: None }
    }

    /// The first look: `log` asks for the file's lines.
    pub fn start(&mut self, out: &mut impl Outputs) {
        out.read_lines(ReadLines { path: "app.log".to_string() });
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        let In::Log(e) = e;
        match e {
            FileLinesEvent::Opened(_) => {}
            FileLinesEvent::Line(_) => self.log_count += 1,
            FileLinesEvent::Ended => self.log_status = Status::Loaded,
            FileLinesEvent::Failed(f) => {
                self.log_status = Status::Missing;
                self.log_reason = Some(f.reason);
            }
        }
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use std::io::BufRead;

    /// A host that reads files: each `ReadLines` is carried out with a `BufRead` loop, one
    /// `Line` handed in at a time, so nothing holds the whole file.
    struct Files<'a>(&'a std::path::Path, Vec<ReadLines>);

    impl Outputs for Files<'_> {
        fn read_lines(&mut self, e: ReadLines) {
            self.1.push(e);
        }
    }

    fn carry_out(app: &mut App, dir: &std::path::Path, asked: Vec<ReadLines>) {
        for r in asked {
            // (a `FileLines` sends nothing as it is answered)
            let answer = |app: &mut App, e: FileLinesEvent| app.handle(In::Log(e), &mut |_: Out| {});
            match std::fs::File::open(dir.join(&r.path)) {
                Err(e) => {
                    let reason = match e.kind() {
                        std::io::ErrorKind::NotFound => Reason::NotFound,
                        std::io::ErrorKind::PermissionDenied => Reason::Denied,
                        _ => Reason::IoError,
                    };
                    answer(app, FileLinesEvent::Failed(Failed { reason, message: e.to_string() }));
                }
                Ok(file) => {
                    let size = file.metadata().map_or(0, |m| m.len() as i64);
                    answer(app, FileLinesEvent::Opened(Opened { size }));
                    for line in std::io::BufReader::new(file).lines() {
                        match line {
                            Ok(text) => answer(app, FileLinesEvent::Line(Line { text })),
                            Err(e) => {
                                answer(app, FileLinesEvent::Failed(Failed { reason: Reason::IoError, message: e.to_string() }));
                                return;
                            }
                        }
                    }
                    answer(app, FileLinesEvent::Ended);
                }
            }
        }
    }

    /// The first look asks for the file; its lines are counted, and its end loads it.
    #[test]
    fn the_lines_are_counted_as_they_come() {
        let dir = std::env::temp_dir().join(format!("graph-lines-target-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.log"), "one\ntwo\nthree\n").unwrap();
        let mut app = App::new();
        let mut files = Files(&dir, Vec::new());
        app.start(&mut files);
        assert_eq!(files.1, [ReadLines { path: "app.log".into() }]);
        assert_eq!(app.log_status, Status::Waiting);
        let asked = std::mem::take(&mut files.1);
        carry_out(&mut app, files.0, asked);
        assert_eq!((app.log_count, app.log_status, app.log_reason), (3, Status::Loaded, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file that is not there fails the read: `Missing`, and why.
    #[test]
    fn a_missing_file_says_why() {
        let mut app = App::new();
        let mut asked = Vec::new();
        app.start(&mut |o: Out| match o {
            Out::ReadLines(r) => asked.push(r),
        });
        carry_out(&mut app, std::path::Path::new("/nonexistent-graph-dir"), asked);
        assert_eq!((app.log_count, app.log_status, app.log_reason), (0, Status::Missing, Some(Reason::NotFound)));
    }
}
