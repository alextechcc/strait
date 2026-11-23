//! `cargo graph`: what a macro cannot show.
//!
//!     cargo graph lint <file>...     the errors (and any warning) of every program in the files
//!     cargo graph dot <file>         the graph of every struct Rust runs, as Graphviz
//!     cargo graph expand <file>      the Rust the macro would generate
//!     cargo graph repl [file]...     the REPL of book section 13, with the files loaded
//!     cargo graph test [file]...     the examples of the files' doc comments (section 2),
//!                                    run; with no file, the library's and those of every
//!                                    `.graph` file under the working directory
//!
//! A `.rs` file is searched for `graph! { … }`; any other file is one program. Both are read
//! in the book's notation.

use graph_compiler::graph::plan;
use graph_compiler::*;
use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;

/// The programs of a `.rs` file: the inside of each `graph! { … }`.
fn units(ts: TokenStream, out: &mut Vec<TokenStream>) {
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    for (i, t) in toks.iter().enumerate() {
        if let TokenTree::Group(g) = t {
            let name =
                if i >= 2 && matches!(&toks[i - 1], TokenTree::Punct(p) if p.as_char() == '!') {
                    match &toks[i - 2] {
                        TokenTree::Ident(id) => Some(id.to_string()),
                        _ => None,
                    }
                } else {
                    None
                };
            match name.as_deref() {
                Some("graph") if g.delimiter() != Delimiter::None => out.push(g.stream()),
                _ => units(g.stream(), out),
            }
        }
    }
}

fn repl(files: &[String]) {
    use std::io::{BufRead, IsTerminal};
    let mut texts = Vec::new();
    for f in files {
        match std::fs::read_to_string(f) {
            Ok(t) => texts.push((f.clone(), t)),
            Err(e) => {
                eprintln!("{f}: {e}");
                std::process::exit(1);
            }
        }
    }
    // `include`s are relative to the (first) file's directory, as for `cargo graph lint`
    let dir = files
        .first()
        .and_then(|f| std::path::Path::new(f).parent())
        .map(|p| p.to_path_buf());
    let mut r = match graph_repl::repl::Repl::with_files_at(
        &texts,
        // `include` reads files only when files were named on the command line
        if files.is_empty() {
            graph_repl::repl::Files::Refused
        } else {
            graph_repl::repl::Files::Read
        },
        dir,
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    // piped input (scripts, tests): plain lines, no prompt editing
    if !std::io::stdin().is_terminal() {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let out = r.line(&line);
            if !out.is_empty() {
                println!("{out}");
            }
        }
        return;
    }
    // a terminal: line editing, history kept across sessions, Ctrl-R search, and Tab
    // completion with a dim hint of the one word that fits (rustyline)
    let r = std::rc::Rc::new(std::cell::RefCell::new(r));
    let config = rustyline::Config::builder()
        .completion_type(rustyline::CompletionType::List)
        .build();
    let mut ed: rustyline::Editor<Completion, rustyline::history::DefaultHistory> =
        match rustyline::Editor::with_config(config) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("cannot start line editing: {e}");
                std::process::exit(1);
            }
        };
    ed.set_helper(Some(Completion { repl: r.clone() }));
    let history = history_file();
    if let Some(h) = &history {
        let _ = ed.load_history(h);
    }
    loop {
        match ed.readline("> ") {
            Ok(line) => {
                if !line.trim().is_empty() {
                    let _ = ed.add_history_entry(line.as_str());
                }
                let out = r.borrow_mut().line(&line);
                if !out.is_empty() {
                    println!("{out}");
                }
            }
            // Ctrl-C drops the line being typed; Ctrl-D (end of input) leaves
            Err(rustyline::error::ReadlineError::Interrupted) => continue,
            Err(rustyline::error::ReadlineError::Eof) => break,
            Err(e) => {
                eprintln!("{e}");
                break;
            }
        }
    }
    if let Some(h) = &history {
        if let Some(dir) = h.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = ed.save_history(h);
    }
}

/// Tab completion for the terminal REPL: the session's own answer (`Repl::complete`).
struct Completion {
    repl: std::rc::Rc<std::cell::RefCell<graph_repl::repl::Repl>>,
}

impl rustyline::completion::Completer for Completion {
    type Candidate = String;
    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<String>)> {
        Ok(self.repl.borrow().complete(line, pos))
    }
}

impl rustyline::hint::Hinter for Completion {
    type Hint = String;
    /// The rest of the one word that fits, at the end of the line.
    fn hint(&self, line: &str, pos: usize, _: &rustyline::Context<'_>) -> Option<String> {
        if pos != line.len() || line.trim().is_empty() {
            return None;
        }
        let (start, cs) = self.repl.borrow().complete(line, pos);
        match cs.as_slice() {
            [one] if pos > start => one.get(pos - start..).map(|s| s.to_string()),
            _ => None,
        }
    }
}

impl rustyline::highlight::Highlighter for Completion {
    /// Texts, numbers, words of the language and comments; the holes of `f"…"` and `t"…"`
    /// as code.
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> std::borrow::Cow<'l, str> {
        std::borrow::Cow::Owned(graph_repl::highlight::highlight(line))
    }
    fn highlight_char(&self, _line: &str, _pos: usize, _forced: bool) -> bool {
        true
    }
    fn highlight_hint<'h>(&self, hint: &'h str) -> std::borrow::Cow<'h, str> {
        std::borrow::Cow::Owned(format!("\x1b[2m{hint}\x1b[0m"))
    }
}

impl rustyline::validate::Validator for Completion {}
impl rustyline::Helper for Completion {}

/// Where the REPL keeps its history: `$XDG_DATA_HOME/newlang/repl_history`, else
/// `~/.local/share/newlang/repl_history`.
fn history_file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
        })?;
    Some(base.join("newlang").join("repl_history"))
}

fn pos(s: Span) -> String {
    let st = s.start();
    format!("{}:{}", st.line, st.column + 1)
}

fn dot(c: &Compiled) {
    for e in &c.exports {
        let Export::Graph(g) = e else { continue };
        let roots: Vec<TermId> = g.outputs.iter().map(|o| o.term).collect();
        let p = plan(&c.cx, &roots, &BTreeSet::new());
        println!(
            "digraph {} {{\n  rankdir=LR; node [shape=box, fontname=monospace];",
            g.rust_name
        );
        for (i, port) in g.ports.iter().enumerate() {
            println!("  port{i} [label=\"{}\", shape=ellipse];", port.name);
        }
        for t in &p.order {
            let label = match &c.cx.terms[*t as usize] {
                Term::Extern(f, _) => c.cx.extern_fns[*f].name.clone(),
                Term::Call(tp, _) => format!("instance of {}", c.cx.templates[*tp].name),
                Term::Each(k, ..) => format!("{k:?}").to_lowercase(),
                other => format!("{other:?}")
                    .split('(')
                    .next()
                    .unwrap_or("")
                    .to_lowercase(),
            };
            let outs: Vec<_> = g
                .outputs
                .iter()
                .filter(|o| o.term == *t)
                .map(|o| format!(":{}", o.name))
                .collect();
            println!(
                "  n{t} [label=\"{label} {}\\nlevel {}\"];",
                outs.join(" "),
                p.level[t]
            );
            for port in &p.reads_ports[t] {
                println!("  port{port} -> n{t};");
            }
            for s in &p.reads_slots[t] {
                println!("  n{s} -> n{t};");
            }
        }
        println!("}}");
    }
}

/// `cargo graph test`: runs the examples of doc comments (`graph_repl::doctest`).
fn test(files: &[String]) -> bool {
    use graph_repl::doctest;
    let mut runs: Vec<(String, Result<Vec<doctest::Outcome>, String>)> = Vec::new();
    let mut paths: Vec<std::path::PathBuf> = files.iter().map(std::path::PathBuf::from).collect();
    if files.is_empty() {
        runs.push((
            "the library".into(),
            doctest::run_text(
                graph_compiler::book::library::LIBRARY_SOURCE,
                "",
                graph_repl::repl::Files::Refused,
                None,
            ),
        ));
        fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            let mut es: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            es.sort();
            for p in es {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_dir() && !name.starts_with('.') && name != "target" {
                    walk(&p, out);
                } else if name.ends_with(".graph") {
                    out.push(p);
                }
            }
        }
        walk(Path::new("."), &mut paths);
    }
    for p in paths {
        // `prelude.graph` is the library itself: its examples include nothing
        let library = p.file_name().is_some_and(|n| n == "prelude.graph");
        runs.push((p.display().to_string(), doctest::run_file(&p, library)));
    }
    let (mut passed, mut failed) = (0, 0);
    for (file, r) in &runs {
        match r {
            Err(e) => {
                println!("{file}: cannot read its docs: {e}");
                failed += 1;
            }
            Ok(outs) => {
                for o in outs {
                    match &o.failure {
                        None => {
                            println!("test {} ... ok", o.label(file));
                            passed += 1;
                        }
                        Some(why) => {
                            println!("test {} ... FAILED\n    {why}", o.label(file));
                            failed += 1;
                        }
                    }
                }
            }
        }
    }
    println!("\ndoc tests: {passed} passed; {failed} failed");
    failed == 0
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "graph").unwrap_or(false) {
        args.remove(0);
    }
    let Some(cmd) = args.first().cloned() else {
        eprintln!("usage: cargo graph <lint|dot|expand|repl|test> <file>...");
        std::process::exit(2);
    };
    if cmd == "repl" {
        repl(&args[1..]);
        return;
    }
    if cmd == "test" {
        std::process::exit(if test(&args[1..]) { 0 } else { 1 });
    }
    let mut failed = false;
    for file in &args[1..] {
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{file}: {e}");
                failed = true;
                continue;
            }
        };
        let ts: TokenStream = match text.parse() {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{file}: cannot tokenize: {e}");
                failed = true;
                continue;
            }
        };
        let mut us = Vec::new();
        if file.ends_with(".rs") {
            units(ts, &mut us);
        } else {
            us.push(ts);
        }
        // `include` paths are relative to the file for a program, and to the crate (the
        // directory holding `Cargo.toml`) for `graph!` in a `.rs` file, as for the macro.
        let parent = Path::new(file).parent().map(|p| p.to_path_buf());
        let dir = if file.ends_with(".rs") {
            let abs = std::fs::canonicalize(file).ok();
            let krate = abs.as_deref().and_then(|a| {
                a.ancestors()
                    .skip(1)
                    .find(|d| d.join("Cargo.toml").is_file())
                    .map(Path::to_path_buf)
            });
            krate.or(parent)
        } else {
            parent
        };
        for u in us {
            let r = graph_compiler::Source::tokens(u)
                .relative_to(dir.clone())
                .lower();
            match r {
                Err(d) => {
                    println!("{file}:{}: error {}: {}", pos(d.at), d.code, d.message);
                    failed = true;
                }
                Ok(mut c) => {
                    for w in &c.items.warnings {
                        println!("{file}:{}: warning {}: {}", pos(w.at), w.code, w.message);
                    }
                    match cmd.as_str() {
                        "dot" => dot(&c),
                        "lint" | "expand" => {
                            match graph_codegen::generate(&mut c, graph_codegen::Tooling::Without) {
                                Ok(t) if cmd == "expand" => println!("{t}"),
                                Ok(_) => {}
                                Err(d) => {
                                    println!(
                                        "{file}:{}: error {}: {}",
                                        pos(d.at),
                                        d.code,
                                        d.message
                                    );
                                    failed = true;
                                }
                            }
                        }
                        other => {
                            eprintln!("unknown command `{other}`");
                            std::process::exit(2);
                        }
                    }
                }
            }
        }
    }
    std::process::exit(if failed { 1 } else { 0 });
}
