//! `cargo graph run <file>`: a program on events, in a terminal (book, "State: events in,
//! events out").
//!
//! The program is started (`Start` is handed in), and each line read is one event handed in,
//! written as the program writes it (`OnClick: { to: panel }`). After each, what the program
//! sent outside is printed, one event a line, with who sent it. The host carries out what it
//! can, as any host does:
//!
//! - a `Read` (to `files`, with a `path`) is read, relative to the program's file, and
//!   answered with `ReadCompleted: { request, contents }` or `ReadFailed: { request, error }`
//!   (the program's own kinds of those names);
//! - a `StartTimer` (to `clock`) is kept until a `StopTimer` from the same sender, and an
//!   `TickRequest` until it is answered or another `TickRequest` from the same sender replaces it;
//!   `:tick` answers each timer kept, and each `TickRequest` waiting (once), with a `Tick` (the
//!   terminal's clock moves only when told);
//! - anything else (a `Patch` for `browser`, a `Reply` to a client) is printed only.
//!
//! Lines that start with `:` are the host's own: `:log` (every event so far, with who sent
//! it), `:show <expression>` (a value now), `:tick`, `:help`.

use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const HELP: &str = "\
each line is an event handed in, as the program writes it: `OnClick: { to: panel }`
  :log            every event so far, oldest first, with who sent it
  :show <expr>    a value now (`counter.count`)
  :tick           a `Tick` to every timer started (`StartTimer` to `clock`) and every
                  `TickRequest` waiting (once: it is forgotten)
  :help           this";

/// What the host keeps: the timers running and the `TickRequest`s waiting, by who asked.
struct Host {
    app: App,
    dir: Option<PathBuf>,
    timers: Vec<Sent>,
    afters: Vec<Sent>,
}

pub fn run(args: &[String], files: Files) -> i32 {
    let [file] = args else {
        eprintln!("usage: cargo graph run <file>");
        return 2;
    };
    let source = match std::fs::read_to_string(file) {
        Ok(t) => crate::program_of(file, t),
        Err(e) => {
            eprintln!("{file}: {e}");
            return 1;
        }
    };
    let dir = Path::new(file).parent().map(Path::to_path_buf);
    let (app, first) = match App::with_files(&source, dir.clone(), files) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut host = Host { app, dir, timers: Vec::new(), afters: Vec::new() };
    let mut out = std::io::stdout();
    host.carry_out(first, &mut out);
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match line.split_once(' ').map_or((line, ""), |(a, b)| (a, b.trim())) {
            (":help", _) => println!("{HELP}"),
            (":log", _) => {
                for e in host.app.log() {
                    println!("{e}");
                }
            }
            (":show", expr) => match host.app.show(expr) {
                Ok(v) => println!("{v}"),
                Err(e) => println!("{e}"),
            },
            (":tick", _) => {
                let afters = std::mem::take(&mut host.afters);
                for t in host.timers.clone().into_iter().chain(afters) {
                    match host.app.reply(&t, "Tick") {
                        Ok(sent) => host.carry_out(sent, &mut out),
                        Err(e) => println!("{e}"),
                    }
                }
            }
            (c, _) if c.starts_with(':') => println!("no command `{c}`; :help lists them"),
            _ => match host.app.handle(line) {
                Ok(sent) => host.carry_out(sent, &mut out),
                Err(e) => println!("{e}"),
            },
        }
        let _ = out.flush();
    }
    0
}

impl Host {
    /// Prints what was sent, and carries out what this host can: reading a file, keeping a
    /// timer. Their answers are handed in, and what those cause is carried out the same way.
    fn carry_out(&mut self, sent: Vec<Sent>, out: &mut impl Write) {
        let mut todo = std::collections::VecDeque::from(sent);
        while let Some(s) = todo.pop_front() {
            let from = s.from.as_ref().and_then(|f| f.id_name()).unwrap_or_else(|| "host".into());
            let _ = writeln!(out, "{from} → {s}");
            let answer = match (s.kind().as_str(), s.to().as_str()) {
                ("Read", "files") => {
                    let path = s.field("path").and_then(|p| p.as_text()).unwrap_or("").to_string();
                    let full = match &self.dir {
                        Some(d) => d.join(&path),
                        None => PathBuf::from(&path),
                    };
                    Some(match std::fs::read_to_string(&full) {
                        Ok(text) => format!("ReadCompleted: {{ request, contents: {text:?} }}"),
                        Err(e) => format!("ReadFailed: {{ request, error: {:?} }}", e.to_string()),
                    })
                }
                ("StartTimer", "clock") => {
                    self.timers.retain(|t| t.from != s.from);
                    self.timers.push(s.clone());
                    None
                }
                ("TickRequest", "clock") => {
                    self.afters.retain(|t| t.from != s.from);
                    self.afters.push(s.clone());
                    None
                }
                ("StopTimer", "clock") => {
                    self.timers.retain(|t| t.from != s.from);
                    None
                }
                _ => None,
            };
            if let Some(answer) = answer {
                match self.app.reply(&s, &answer) {
                    Ok(more) => todo.extend(more),
                    Err(e) => {
                        let _ = writeln!(out, "{e}");
                    }
                }
            }
        }
    }
}
