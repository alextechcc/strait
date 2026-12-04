//! `cargo graph run <file> [argument…]`: a program on events, in a terminal (book, "State:
//! events in, events out").
//!
//! The program is started (each handler's first look), and each line read is one event handed
//! in, written as the program writes it (`OnClick: { to: panel }`). After each, what the
//! program sent outside is printed, one event a line, with who sent it. The host carries out
//! what it can, as any host does:
//!
//! - what the library's values ask of `files`, `env` and `args` (book, "The outside world";
//!   `graph_compiler::book::world`): files are read and written relative to the program's
//!   file, the environment is the terminal's, and the arguments are those after the file;
//!   each answer goes back to the value that asked;
//! - a `StartTimer` (to `clock`) is kept until a `StopTimer` from the same sender, and an
//!   `TickRequest` until it is answered or another `TickRequest` from the same sender replaces it;
//!   `:tick` answers each timer kept, and each `TickRequest` waiting (once), with a `Tick` (the
//!   terminal's clock moves only when told);
//! - anything else (a `Patch` for `browser`, a `Reply` to a client) is printed only.
//!
//! Lines that start with `:` are the host's own: `:log` (every event so far, with who sent
//! it), `:show <expression>` (a value now), `:tick`, `:env NAME=value` and `:env NAME` (sets
//! or unsets a variable for the program, as `setenv` would: each `EnvWatch` of it is
//! answered), `:help`.

use graph_compiler::book::events::{App, Sent};
use graph_compiler::book::include::Files;
use graph_compiler::book::world::{Access, World};
use std::io::{BufRead, Write};
use std::path::Path;

const HELP: &str = "\
each line is an event handed in, as the program writes it: `OnClick: { to: panel }`
  :log            every event so far, oldest first, with who sent it
  :show <expr>    a value now (`counter.count`)
  :tick           a `Tick` to every timer started (`StartTimer` to `clock`) and every
                  `TickRequest` waiting (once: it is forgotten)
  :env NAME=value sets an environment variable for the program (`:env NAME` unsets it):
                  each value watching it (`EnvWatch`) is answered
  :help           this";

/// What the host keeps: the timers running and the `TickRequest`s waiting, by who asked.
struct Host {
    app: App,
    world: World,
    timers: Vec<Sent>,
    afters: Vec<Sent>,
}

pub fn run(args: &[String], files: Files) -> i32 {
    let Some((file, given)) = args.split_first() else {
        eprintln!("usage: cargo graph run <file> [argument…]");
        return 2;
    };
    // (the program's arguments: those after the file, `--` before them taken away)
    let given: Vec<String> = match given.split_first() {
        Some((dashes, rest)) if dashes == "--" => rest.to_vec(),
        _ => given.to_vec(),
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
    let mut host = Host { app, world: World::new(Access::Real { dir }, given), timers: Vec::new(), afters: Vec::new() };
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
            (":env", setting) => {
                let (name, value) = match setting.split_once('=') {
                    Some((n, v)) => (n.trim(), Some(v.to_string())),
                    None => (setting, None),
                };
                for (s, answer) in host.world.set_env(name, value) {
                    match host.app.reply(&s, &answer) {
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
    /// Prints what was sent, and carries out what this host can: what is asked of the world
    /// (`World`), keeping a timer. Their answers are handed in, and what those cause is
    /// carried out the same way.
    fn carry_out(&mut self, sent: Vec<Sent>, out: &mut impl Write) {
        let mut todo = std::collections::VecDeque::from(sent);
        while let Some(s) = todo.pop_front() {
            let from = s.from.as_ref().and_then(|f| f.id_name()).unwrap_or_else(|| "host".into());
            let _ = writeln!(out, "{from} → {s}");
            // (what the library's values ask of the world: each answer handed back in order,
            // what each causes carried out after them all)
            if let Some(answers) = self.world.answer(&s) {
                for a in answers {
                    match self.app.reply(&s, &a) {
                        Ok(more) => todo.extend(more),
                        Err(e) => {
                            let _ = writeln!(out, "{e}");
                            break;
                        }
                    }
                }
                continue;
            }
            match (s.kind().as_str(), s.to().as_str()) {
                ("StartTimer", "clock") => {
                    self.timers.retain(|t| t.from != s.from);
                    self.timers.push(s.clone());
                }
                ("TickRequest", "clock") => {
                    self.afters.retain(|t| t.from != s.from);
                    self.afters.push(s.clone());
                }
                ("StopTimer", "clock") => self.timers.retain(|t| t.from != s.from),
                _ => {}
            }
        }
    }
}
