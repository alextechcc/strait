//! `cargo graph`: the channel for what a macro cannot say (specification 17.2).
//!
//!     cargo graph lint <file>...     errors and lints for every unit in the files
//!     cargo graph dot <file>         the residual graph of every export, as Graphviz
//!     cargo graph expand <file>      the Rust the macro would generate
//!
//! A `.rs` file is searched for `graph! { … }` invocations; any other file is one unit.

use graph_compiler::graph::plan;
use graph_compiler::*;
use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;

fn units(ts: TokenStream, out: &mut Vec<TokenStream>) {
    let toks: Vec<TokenTree> = ts.into_iter().collect();
    for (i, t) in toks.iter().enumerate() {
        if let TokenTree::Group(g) = t {
            let is_macro = i >= 2
                && matches!(&toks[i - 1], TokenTree::Punct(p) if p.as_char() == '!')
                && matches!(&toks[i - 2], TokenTree::Ident(id) if id == "graph");
            if is_macro && g.delimiter() != Delimiter::None {
                out.push(g.stream());
            } else {
                units(g.stream(), out);
            }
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
        println!("digraph {} {{\n  rankdir=LR; node [shape=box, fontname=monospace];", g.rust_name);
        for (i, port) in g.ports.iter().enumerate() {
            println!("  port{i} [label=\"{}\", shape=ellipse];", port.name);
        }
        for t in &p.order {
            let label = match &c.cx.terms[*t as usize] {
                Term::Extern(f, _) => c.cx.extern_fns[*f].name.clone(),
                Term::Call(tp, _) => format!("call {}", c.cx.templates[*tp].name),
                Term::Each(k, ..) => format!("{k:?}").to_lowercase(),
                Term::SourceGet(s, _) => format!("read {}", g.ports[*s].name),
                other => format!("{other:?}").split('(').next().unwrap_or("").to_lowercase(),
            };
            let outs: Vec<_> = g.outputs.iter().filter(|o| o.term == *t).map(|o| format!(":{}", o.name)).collect();
            println!("  n{t} [label=\"{label} {}\\nlevel {}\"];", outs.join(" "), p.level[t]);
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
        eprintln!("usage: cargo graph <lint|dot|expand> <file>...");
        std::process::exit(2);
    };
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
        let dir = Path::new(file).parent().map(|p| p.to_path_buf());
        for u in us {
            match compile(u, dir.clone()) {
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
