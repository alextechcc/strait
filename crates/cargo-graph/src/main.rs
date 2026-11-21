//! `cargo graph`: the channel for what a macro cannot say (specification 17.2).
//!
//!     cargo graph lint <file>...     errors and lints for every unit in the files
//!     cargo graph dot <file>         the residual graph of every export, as Graphviz
//!     cargo graph expand <file>      the Rust the macro would generate
//!     cargo graph repl [file]...     the REPL of book section 13, with the files loaded
//!
//! A `.rs` file is searched for `graph! { … }` (the older notation) and `graph_book! { … }`
//! (the book's) invocations; any other file is one unit, read in the book's notation when it
//! parses as that, and in the older notation otherwise.

use graph_compiler::graph::plan;
use graph_compiler::*;
use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;

/// The units of a `.rs` file: (in the book's notation, tokens).
fn units(ts: TokenStream, out: &mut Vec<(bool, TokenStream)>) {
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
                Some("graph") if g.delimiter() != Delimiter::None => out.push((false, g.stream())),
                Some("graph_book") if g.delimiter() != Delimiter::None => {
                    out.push((true, g.stream()))
                }
                _ => units(g.stream(), out),
            }
        }
    }
}

fn repl(files: &[String]) {
    use std::io::{BufRead, Write};
    let mut src = String::new();
    for f in files {
        match std::fs::read_to_string(f) {
            Ok(t) => {
                src.push_str(&t);
                src.push('\n');
            }
            Err(e) => {
                eprintln!("{f}: {e}");
                std::process::exit(1);
            }
        }
    }
    let mut r = match cargo_graph::repl::Repl::with_source(&src) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let stdin = std::io::stdin();
    loop {
        print!("> ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let out = r.line(&line);
        if !out.is_empty() {
            println!("{out}");
        }
    }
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
                Term::Call(tp, _) => format!("call {}", c.cx.templates[*tp].name),
                Term::Each(k, ..) => format!("{k:?}").to_lowercase(),
                Term::SourceGet(s, _) => format!("read {}", g.ports[*s].name),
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
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "graph").unwrap_or(false) {
        args.remove(0);
    }
    let Some(cmd) = args.first().cloned() else {
        eprintln!("usage: cargo graph <lint|dot|expand|repl> <file>...");
        std::process::exit(2);
    };
    if cmd == "repl" {
        repl(&args[1..]);
        return;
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
            let book = graph_syntax::book::parse_program(ts.clone()).is_ok();
            us.push((book, ts));
        }
        let dir = Path::new(file).parent().map(|p| p.to_path_buf());
        for (book, u) in us {
            let r = if book {
                // a file that is not a `.rs` file may be in either notation: the book's first
                match graph_compiler::book::lower::compile_tokens(u.clone(), dir.clone()) {
                    Err(d) if !file.ends_with(".rs") => compile(u, dir.clone()).map_err(|_| d),
                    other => other,
                }
            } else {
                compile(u, dir.clone())
            };
            match r {
                Err(d) => {
                    println!("{file}:{}: error {}: {}", pos(d.span), d.code, d.msg);
                    failed = true;
                }
                Ok(mut c) => {
                    for l in &c.cx.lints {
                        println!("{file}:{}: lint {}: {}", pos(l.span), l.code, l.msg);
                    }
                    match cmd.as_str() {
                        "dot" => dot(&c),
                        "lint" | "expand" => match graph_codegen::generate(&mut c) {
                            Ok(t) if cmd == "expand" => println!("{t}"),
                            Ok(_) => {}
                            Err(d) => {
                                println!("{file}:{}: error {}: {}", pos(d.span), d.code, d.msg);
                                failed = true;
                            }
                        },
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
