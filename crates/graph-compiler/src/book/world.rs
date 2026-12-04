//! The host's side of the outside world (OPEN_QUESTIONS 140, 141; `events.graph`, "the outside
//! world"): what a host does with the requests the library's values send to `files`, `env`
//! and `args`, and the events it hands back. Everything about what a request means and how its
//! answers are folded is written in the language; this is only the carrying out, which no text
//! can do: reading and writing files, reading the environment, and remembering, by who asked,
//! what is held open (a file written to, a variable watched) until its `Close`.
//!
//! A host (`cargo graph run`, a notebook's page) gives each request the program sent to
//! [`World::answer`], which carries it out and gives the answers as events written as the
//! program writes them (`Chunk: { text: "…" }`), each to hand back with `App::reply`, in
//! order. A request that is none of these is `None`: the host's own (a clock's, a page's).
//!
//! What a host may touch is its choice ([`Access`]): `cargo graph run` reads and writes the
//! files beside the program and reads the real environment; a notebook reads only its own
//! tabs, writes nothing and has no environment (each answer a `Failed`).

use super::events::{Data, Sent};
use std::collections::HashMap;
use std::io::{BufRead, Write as _};
use std::path::PathBuf;

/// How big a `Chunk` of a file's text is at most, in bytes (cut where a character ends).
pub const CHUNK_BYTES: usize = 64 * 1024;

/// What a host lets the program reach.
pub enum Access {
    /// The computer's files (relative paths from `dir`) and environment.
    Real { dir: Option<PathBuf> },
    /// Only the texts `read` gives (a notebook's tabs); nothing is written, and the
    /// environment is empty.
    Texts { read: Box<dyn Fn(&str) -> Option<String>> },
}

/// What the host holds for the program: files open and variables watched, by who asked.
pub struct World {
    access: Access,
    args: Vec<String>,
    /// Variables set or unset while the program runs (`set_env`), over the real environment.
    env: HashMap<String, Option<String>>,
    /// Each file held open, by the value that opened it.
    open: Vec<(Option<Data>, std::fs::File)>,
    /// Each variable watched: the request, its name, and its value at the last answer.
    watches: Vec<(Sent, String, Option<String>)>,
}

/// A text as the language writes it.
fn quoted(s: &str) -> String {
    format!("{s:?}")
}

/// A failure of the system, as the library's `Failed` says it: its reason, and the system's
/// words.
fn failed(e: &std::io::Error) -> String {
    let reason = match e.kind() {
        std::io::ErrorKind::NotFound => "NotFound",
        std::io::ErrorKind::PermissionDenied => "Denied",
        _ => "IoError",
    };
    failed_as(reason, &e.to_string())
}

/// `Failed` for `reason`, with the words `message`.
fn failed_as(reason: &str, message: &str) -> String {
    format!("Failed: {{ reason: {reason}, message: {} }}", quoted(message))
}

/// `Failed` with an `IoError` saying `message`.
fn failed_with(message: &str) -> String {
    failed_as("IoError", message)
}

/// A text in parts of at most `CHUNK_BYTES` bytes, each ending where a character does.
fn chunks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut at = rest.len().min(CHUNK_BYTES);
        while !rest.is_char_boundary(at) {
            at -= 1;
        }
        out.push(&rest[..at]);
        rest = &rest[at..];
    }
    out
}

impl World {
    pub fn new(access: Access, args: Vec<String>) -> World {
        World { access, args, env: HashMap::new(), open: Vec::new(), watches: Vec::new() }
    }

    fn path(&self, p: &str) -> PathBuf {
        match &self.access {
            Access::Real { dir: Some(d) } => d.join(p),
            _ => PathBuf::from(p),
        }
    }

    /// A file's text, or the answer that says why there is none.
    fn text_of(&self, path: &str) -> Result<String, String> {
        match &self.access {
            Access::Real { .. } => std::fs::read_to_string(self.path(path)).map_err(|e| failed(&e)),
            Access::Texts { read } => read(path).ok_or_else(|| failed_as("NotFound", &format!("no file `{path}` here: a notebook reads its tabs and the libraries"))),
        }
    }

    /// An environment variable now.
    fn var(&self, name: &str) -> Option<String> {
        match &self.access {
            Access::Texts { .. } => self.env.get(name).cloned().flatten(),
            Access::Real { .. } => match self.env.get(name) {
                Some(v) => v.clone(),
                None => std::env::var(name).ok(),
            },
        }
    }

    fn found(v: &Option<String>) -> String {
        match v {
            Some(v) => format!("Found: {{ value: {} }}", quoted(v)),
            None => failed_as("Missing", ""),
        }
    }

    /// Carries out `s` when it is a request to `files`, `env` or `args`: gives the answers to
    /// hand back (`App::reply(s, …)`), in order (none: a `Close`). `None`: no request of these.
    pub fn answer(&mut self, s: &Sent) -> Option<Vec<String>> {
        let text = |name: &str| s.field(name).and_then(|d| d.as_text()).unwrap_or("").to_string();
        Some(match (s.kind().as_str(), s.to().as_str()) {
            ("ReadFile", "files") => match self.text_of(&text("path")) {
                Ok(t) => {
                    let mut out = vec![format!("Opened: {{ size: {} }}", t.len())];
                    out.extend(chunks(&t).into_iter().map(|c| format!("Chunk: {{ text: {} }}", quoted(c))));
                    out.push("Ended".into());
                    out
                }
                Err(f) => vec![f],
            },
            ("ReadLines", "files") => self.lines(&text("path")),
            ("WriteFile", "files") => vec![match &self.access {
                Access::Real { .. } => match std::fs::write(self.path(&text("path")), text("text")) {
                    Ok(()) => "Written".into(),
                    Err(e) => failed(&e),
                },
                Access::Texts { .. } => failed_as("Denied", "a notebook writes no files"),
            }],
            ("OpenRequest", "files") => vec![self.open(s, &text("path"))],
            ("Write", "files") => vec![match self.open.iter_mut().find(|(f, _)| *f == s.from) {
                Some((_, file)) => match file.write_all(text("text").as_bytes()) {
                    Ok(()) => "Written".into(),
                    Err(e) => failed(&e),
                },
                None => failed_with("no file is open for this value"),
            }],
            ("Close", "files") => {
                self.open.retain(|(f, _)| *f != s.from);
                Vec::new()
            }
            ("EnvGet", "env") => vec![World::found(&self.var(&text("name")))],
            ("WatchEnv", "env") => {
                let name = text("name");
                let now = self.var(&name);
                self.watches.retain(|(w, _, _)| w.from != s.from);
                self.watches.push((s.clone(), name, now.clone()));
                vec![World::found(&now)]
            }
            ("Close", "env") => {
                self.watches.retain(|(w, _, _)| w.from != s.from);
                Vec::new()
            }
            ("ArgsGet", "args") => {
                let list: Vec<String> = self.args.iter().map(|a| quoted(a)).collect();
                vec![format!("Arguments: {{ list: [{}] }}", list.join(", "))]
            }
            _ => return None,
        })
    }

    /// The answers to `ReadLines`: the file's lines read one at a time (`BufRead`), each
    /// without its end.
    fn lines(&self, path: &str) -> Vec<String> {
        let line = |l: &str| format!("Line: {{ text: {} }}", quoted(l));
        match &self.access {
            Access::Real { .. } => {
                let file = match std::fs::File::open(self.path(path)) {
                    Ok(f) => f,
                    Err(e) => return vec![failed(&e)],
                };
                let size = file.metadata().map_or(0, |m| m.len());
                let mut out = vec![format!("Opened: {{ size: {size} }}")];
                for l in std::io::BufReader::new(file).lines() {
                    match l {
                        Ok(l) => out.push(line(l.strip_suffix('\r').unwrap_or(&l))),
                        Err(e) => {
                            out.push(failed(&e));
                            return out;
                        }
                    }
                }
                out.push("Ended".into());
                out
            }
            Access::Texts { .. } => match self.text_of(path) {
                Ok(t) => {
                    let mut out = vec![format!("Opened: {{ size: {} }}", t.len())];
                    out.extend(t.lines().map(line));
                    out.push("Ended".into());
                    out
                }
                Err(f) => vec![f],
            },
        }
    }

    /// Opens a file for the value that sent `s` (`OpenRequest: { path, mode }`), keeping it
    /// until that value's `Close`.
    fn open(&mut self, s: &Sent, path: &str) -> String {
        if matches!(self.access, Access::Texts { .. }) {
            return failed_as("Denied", "a notebook writes no files");
        }
        let append = s.field("mode").is_some_and(|m| m.to_string() == "Append");
        let mut o = std::fs::OpenOptions::new();
        o.create(true);
        if append {
            o.append(true);
        } else {
            o.write(true).truncate(true);
        }
        match o.open(self.path(path)) {
            Ok(file) => {
                let size = file.metadata().map_or(0, |m| m.len());
                self.open.retain(|(f, _)| *f != s.from);
                self.open.push((s.from.clone(), file));
                format!("Opened: {{ size: {size} }}")
            }
            Err(e) => failed(&e),
        }
    }

    /// Sets (`Some`) or unsets (`None`) an environment variable for the program, as `setenv`
    /// would: each value watching it is answered with its new value. Gives each watch's
    /// request with the answer to hand back.
    pub fn set_env(&mut self, name: &str, value: Option<String>) -> Vec<(Sent, String)> {
        self.env.insert(name.to_string(), value);
        let mut out = Vec::new();
        for i in 0..self.watches.len() {
            if self.watches[i].1 != name {
                continue;
            }
            let now = self.var(name);
            if self.watches[i].2 != now {
                self.watches[i].2 = now.clone();
                out.push((self.watches[i].0.clone(), World::found(&now)));
            }
        }
        out
    }

    /// How many files are open and how many variables watched: what the program holds now.
    pub fn held(&self) -> (usize, usize) {
        (self.open.len(), self.watches.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_where_a_character_ends() {
        let t = "é".repeat(CHUNK_BYTES);
        let cs = chunks(&t);
        assert_eq!(cs.concat(), t);
        assert!(cs.iter().all(|c| c.len() <= CHUNK_BYTES));
        assert!(chunks("").is_empty());
    }
}
