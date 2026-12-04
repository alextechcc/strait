//! `cargo graph`: what a macro cannot show.
//!
//!     cargo graph lint <file>...     the errors (and any warning) of every program in the files
//!     cargo graph dot <file>         the graph of every struct Rust runs, as Graphviz
//!     cargo graph expand <file>      the Rust the macro would generate
//!     cargo graph repl [file]...     the REPL of book section 13, with the files loaded
//!     cargo graph run <file>         a program on events: each line read is an event handed
//!                                    in, and what it sends is printed (book: State)
//!     cargo graph fmt [--check] <file>...
//!                                    lays out each program (book: Style); in a `.md` file,
//!                                    each ```graph block that is a program; in a notebook,
//!                                    each block of code
//!     cargo graph program [--check] <file.notebook>...
//!                                    writes the program each notebook stands for beside it
//!                                    (`x.notebook` gives `x.graph`)
//!
//! `--tuning <file>`, with `lint`, `dot`, `expand`, `repl` or `run`, names the program's
//! tuning file: the root reads it as more statements of the program (its `tuning.graph`:
//! `include ["main.graph", "tuning.graph"] as main;`), so its `App.build.memoize: Memoized;`
//! narrows the program's own `App`.
//!
//! A `.rs` file is searched for `graph! { … }`; a notebook (`.notebook`,
//! `graph_syntax::notebook`) is the program it stands for; any other file is one program. All
//! are read in the book's notation.

/// jemalloc in place of the system's allocator (the `jemalloc` feature, on by default).
#[cfg(feature = "jemalloc")]
#[global_allocator]
static ALLOC: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

use graph_compiler::graph::plan;
use graph_compiler::*;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;

mod run;
mod html_table;
mod tree_sitter;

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

/// The files a program reads: those on disk, with the program's `tuning.graph` at the path
/// `--tuning` names (taken out of `args`), when it names one.
fn files_of(args: &mut Vec<String>) -> Option<graph_compiler::book::include::Files> {
    let at = args.iter().position(|a| a == "--tuning")?;
    if at + 1 >= args.len() {
        eprintln!("`--tuning` is followed by the tuning file");
        std::process::exit(2);
    }
    let path = args.remove(at + 1);
    args.remove(at);
    let parts: &'static [(&'static str, &'static str)] =
        Box::leak(vec![("tuning.graph", &*Box::leak(path.into_boxed_str()))].into_boxed_slice());
    Some(graph_compiler::book::include::Files::ReadWith(parts))
}

fn repl(files: &[String], tuning: Option<graph_compiler::book::include::Files>) {
    use std::io::{BufRead, IsTerminal};
    let mut texts = Vec::new();
    for f in files {
        match std::fs::read_to_string(f) {
            Ok(t) => texts.push((f.clone(), program_of(f, t))),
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
        match tuning {
            Some(t) => t,
            None if files.is_empty() => graph_repl::repl::Files::Refused,
            None => graph_repl::repl::Files::Read,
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
    /// Texts, numbers, words of the language and comments; the holes of `f"…"`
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

fn main() {
    graph_compiler::guard::start();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "graph").unwrap_or(false) {
        args.remove(0);
    }
    let tuning = files_of(&mut args);
    let Some(cmd) = args.first().cloned() else {
        eprintln!("usage: cargo graph <lint|dot|expand|repl|run|fmt|program|lsp|tree-sitter|html-attributes> [--tuning <file>] <file>...");
        std::process::exit(2);
    };
    if cmd == "lsp" {
        // the language server, on standard input and output (`graph_lsp`)
        std::process::exit(graph_lsp::serve(std::io::stdin(), std::io::stdout()));
    }
    if cmd == "repl" {
        repl(&args[1..], tuning);
        return;
    }
    if cmd == "fmt" {
        std::process::exit(fmt(&args[1..]));
    }
    if cmd == "run" {
        std::process::exit(run::run(&args[1..], tuning.unwrap_or(graph_compiler::book::include::Files::Read)));
    }
    if cmd == "tree-sitter" {
        std::process::exit(tree_sitter::tree_sitter(&args[1..]));
    }
    if cmd == "html-attributes" {
        std::process::exit(html_table::html_attributes(&args[1..]));
    }
    if cmd == "program" {
        std::process::exit(programs(&args[1..]));
    }
    let mut failed = false;
    for file in &args[1..] {
        let text = match std::fs::read_to_string(file) {
            Ok(t) => program_of(file, t),
            Err(e) => {
                eprintln!("{file}: {e}");
                failed = true;
                continue;
            }
        };
        // a program file is read as a text (its errors say what the text gets wrong); the
        // `graph!` invocations of a Rust file as the tokens Rust reads
        let mut us = Vec::new();
        if file.ends_with(".rs") {
            let ts: TokenStream = match text.parse() {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{file}: cannot tokenize: {e}");
                    failed = true;
                    continue;
                }
            };
            units(ts, &mut us);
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
        let sources: Vec<graph_compiler::Source<'_>> = if file.ends_with(".rs") {
            us.into_iter().map(|u| graph_compiler::Source::tokens(u).with_text(&text)).collect()
        } else {
            vec![graph_compiler::Source::text(&text)]
        };
        let show = |d: &graph_compiler::Error| d.render(Some(file), Some(&text));
        for u in sources {
            let u = u.relative_to(dir.clone()).files(tuning.unwrap_or(graph_compiler::book::include::Files::Read));
            // (a program on events: the warnings the passes give while its `App` is written,
            // `W-KEEPS-ALL`; one the generator does not write yet is linted as before)
            let program = u.program().ok();
            let late = program.as_ref().and_then(|p| graph_codegen::app_warnings(p).ok()).unwrap_or_default();
            let r = u.lower();
            match r {
                Err(d) => {
                    println!("{}", show(&d));
                    failed = true;
                }
                Ok(mut c) => {
                    // (the generator read the text apart from the lowering: a warning of its is
                    // silenced by a comment on its line, and the `W-SILENCE-UNUSED` the
                    // lowering gave that comment is taken back, by line)
                    let silences = program.as_ref().map(|p| p.silences.clone()).unwrap_or_default();
                    let said = |w: &graph_compiler::Error| silences.iter().any(|s| !s.alone && s.line == w.line() && s.ids.iter().any(|id| id == w.code));
                    let (quiet, late): (Vec<_>, Vec<_>) = late.into_iter().partition(|w| said(w));
                    let mut warnings: Vec<graph_compiler::Error> = c
                        .items
                        .warnings
                        .iter()
                        .filter(|w| !(w.code == "W-SILENCE-UNUSED" && quiet.iter().any(|q| q.line() == w.line() && w.message.contains(&format!("`{}`", q.code)))))
                        .cloned()
                        .collect();
                    warnings.extend(late);
                    for w in &warnings {
                        println!("{}", show(w));
                    }
                    match cmd.as_str() {
                        "dot" => dot(&c),
                        "lint" | "expand" => {
                            match graph_codegen::generate(&mut c, graph_codegen::Tooling::Without) {
                                Ok(t) if cmd == "expand" => println!("{t}"),
                                Ok(_) => {}
                                Err(d) => {
                                    println!("{}", show(&d));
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

/// `cargo graph fmt [--check] <file>...`: each program laid out (`graph_syntax::format`), and
/// in a Markdown file each ```` ```graph ```` block that reads as a program. A text is only
/// written back when its laid out form means the same (`same_meaning`). With `--check`
/// nothing is written: the files that would change are named, and the exit code is 1.
fn fmt(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let mut code = 0;
    for file in args.iter().filter(|a| *a != "--check") {
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{file}: {e}");
                code = 1;
                continue;
            }
        };
        let out = if file.ends_with(".md") {
            fmt_markdown(&text)
        } else if file.ends_with(".notebook") {
            graph_syntax::notebook::format(&text)
        } else {
            fmt_program(&text)
        };
        let out = match out {
            Ok(o) => o,
            Err(why) => {
                eprintln!("{file}: not laid out: {why}");
                code = 1;
                continue;
            }
        };
        if out != text {
            if check {
                println!("{file}");
                code = 1;
            } else if let Err(e) = std::fs::write(file, &out) {
                eprintln!("{file}: {e}");
                code = 1;
            }
        }
    }
    code
}

/// The program a file's text stands for: a notebook's program (`graph_syntax::notebook`),
/// any other file's text as it is.
fn program_of(file: &str, text: String) -> String {
    if file.ends_with(".notebook") {
        graph_syntax::notebook::program(&text)
    } else {
        text
    }
}

/// `cargo graph program [--check] <file.notebook>...`: the program each notebook stands for,
/// written beside it (`x.notebook` gives `x.graph`) for the tools that read programs. With
/// `--check` nothing is written: the programs that are not up to date are named, and the
/// exit code is 1.
fn programs(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let mut code = 0;
    for file in args.iter().filter(|a| *a != "--check") {
        let Some(stem) = file.strip_suffix(".notebook") else {
            eprintln!("{file}: not a notebook (`.notebook`)");
            code = 1;
            continue;
        };
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{file}: {e}");
                code = 1;
                continue;
            }
        };
        let name = Path::new(file).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let out = graph_syntax::notebook::program_file(&name, &text);
        let target = format!("{stem}.graph");
        if std::fs::read_to_string(&target).ok().as_deref() == Some(out.as_str()) {
            continue;
        }
        if check {
            println!("{target}");
            code = 1;
        } else if let Err(e) = std::fs::write(&target, &out) {
            eprintln!("{target}: {e}");
            code = 1;
        }
    }
    code
}

/// A program laid out, or why it is left as it is.
fn fmt_program(text: &str) -> Result<String, String> {
    graph_syntax::book::parse_program_str(text).map_err(|e| e.message.clone())?;
    let out = graph_syntax::format::format(text);
    graph_syntax::format::same_meaning(text, &out)?;
    Ok(out)
}

/// The ```graph blocks of a Markdown text laid out, each at the indentation of its fence;
/// a block that is not a program (a part of one, an expression) is left as it is.
fn fmt_markdown(text: &str) -> Result<String, String> {
    let mut out = String::new();
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let indent = line.len() - line.trim_start().len();
        if line.trim() == "```graph" {
            out.push_str(line);
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim() != "```" {
                j += 1;
            }
            let body: String = lines[i + 1..j]
                .iter()
                .map(|l| if l.len() >= indent && l[..indent].trim().is_empty() { &l[indent..] } else { l.trim_start() })
                .collect();
            let laid = fmt_program(&body).unwrap_or_else(|_| body.clone());
            for l in laid.split_inclusive('\n') {
                if l.trim().is_empty() {
                    out.push_str(l.trim_start_matches(' '));
                } else {
                    out.push_str(&" ".repeat(indent));
                    out.push_str(l);
                }
            }
            if !laid.ends_with('\n') && !laid.is_empty() {
                out.push('\n');
            }
            if j < lines.len() {
                out.push_str(lines[j]);
            }
            i = j + 1;
            continue;
        }
        out.push_str(line);
        i += 1;
    }
    Ok(out)
}
